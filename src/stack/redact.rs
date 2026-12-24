//! What a failed Compose call must not repeat: the values of the env and compose files.
use super::compose;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

const ENV_FILES: [&str; 2] = [".env", ".env.example"];
/// Values that tell nothing and stand in many messages.
const PLAIN: [&str; 9] = [
    "true",
    "false",
    "yes",
    "off",
    "enabled",
    "disabled",
    "localhost",
    "http",
    "https",
];
const SHORTEST: usize = 3;
/// A number of fewer digits is a port or a count.
const LONG_NUMBER: usize = 6;
const READ: &str = "failed to read ";
const INTERPOLATION: &str = "invalid interpolation format for ";

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The value and each form in which Compose can quote a part of it.
fn forms(value: &str, found: &mut Vec<String>) {
    let value = value.trim();
    let bare = value.split_once(" #").map_or(value, |(bare, _)| bare);
    for value in [value, bare.trim_end()] {
        let unquoted = value
            .strip_prefix(['"', '\''])
            .map(|rest| rest.strip_suffix(['"', '\'']).unwrap_or(rest));
        for value in std::iter::once(value).chain(unquoted) {
            found.push(value.to_owned());
            found.push(value.replace('\\', "\\\\").replace('"', "\\\""));
            found.extend(value.lines().map(str::to_owned));
            for part in value.split('$').filter(|_| value.contains('$')) {
                let Some(inside) = part.strip_prefix('{') else {
                    found.push(part.to_owned());
                    continue;
                };
                let inside = inside.split('}').next().unwrap_or(inside);
                let default = inside
                    .split_once('-')
                    .filter(|(name, _)| is_name(name.trim_end_matches(':')));
                found.extend(default.map(|(_, default)| default.to_owned()));
            }
        }
    }
}

/// `files` are the compose files as path and text, and `folder` holds them.
pub(super) fn values(folder: &Path, files: &[(String, String)]) -> Result<Vec<String>, String> {
    let held = compose::environment(files)?;
    let mut found = Vec::new();
    for value in &held.values {
        forms(value, &mut found);
    }
    for name in ENV_FILES {
        let text = match fs::read(folder.join(name)) {
            Ok(bytes) => String::from_utf8(bytes).map_err(|_| {
                format!(
                    "{name} is not UTF-8 text, so its values cannot be hidden. Next step: save it as UTF-8."
                )
            })?,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{name}: {error}")),
        };
        let lines = text.lines().map(str::trim);
        for line in lines.filter(|line| !line.starts_with('#')) {
            // A line with no `=` is broken or goes on with a value, and Compose quotes it whole.
            let value = line.split_once('=').map_or(line, |(_, value)| value);
            forms(value, &mut found);
        }
    }
    found.retain(|value| {
        let is_number = value.chars().all(|c| c.is_ascii_digit());
        value.chars().count() >= SHORTEST
            && !(is_number && value.len() < LONG_NUMBER)
            && !PLAIN.contains(&value.to_ascii_lowercase().as_str())
            && !held.names.contains(value)
    });
    found.sort_unstable();
    found.dedup();
    Ok(found)
}

/// The part of a message that may be shown when the rest quotes a file.
pub(super) fn without_quote(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        if let Some((before, after)) = line.split_once(": line ")
            && (before.contains(READ) || before.contains(".env"))
        {
            let number: String = after.chars().take_while(char::is_ascii_digit).collect();
            return Some(format!(
                "{before}: line {number} (the rest is not shown, because it quotes the file)"
            ));
        }
        let (before, after) = line.split_once(INTERPOLATION)?;
        let place = after.split(": ").next().unwrap_or_default();
        Some(format!(
            "{before}{INTERPOLATION}{place} (the value is not shown)"
        ))
    })
}
