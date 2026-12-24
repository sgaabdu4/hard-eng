//! Runs `docker` and the CLI of a backend, and tells why one failed with no secret in it.
use super::redact;
use crate::booking::Hashing;
use crate::plain;
use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::process::{Command, Output};

const SHOWN_LINES: usize = 5;
const SHOWN_CHARS: usize = 300;
const HIDDEN: &str = "[hidden]";
/// Forms of a key or a password in the output of a backend tool.
const SECRET_FORMS: [&str; 3] = ["sb_secret_", "sb_publishable_", "eyJ"];

/// The text with each known secret and each word of a secret form taken out, on one line.
pub(crate) fn hidden(text: &str, secrets: &[&str]) -> String {
    let mut text = text.to_owned();
    let mut secrets = secrets.to_vec();
    // The longest first, so that a part of one does not leave the rest of it to be read.
    secrets.sort_unstable_by_key(|secret| std::cmp::Reverse(secret.len()));
    for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
        text = text.replace(secret, HIDDEN);
    }
    let words: Vec<&str> = text
        .split_whitespace()
        .map(|word| {
            let is_address_with_login = word.contains("://") && word.contains('@');
            let is_key = SECRET_FORMS.iter().any(|form| word.contains(form));
            if is_address_with_login || is_key {
                HIDDEN
            } else {
                word
            }
        })
        .collect();
    let line: String = words.join(" ").chars().take(SHOWN_CHARS).collect();
    plain::one_line(&line)
}

pub(crate) fn text(bytes: &[u8]) -> Result<&str, &'static str> {
    std::str::from_utf8(bytes).map_err(|_| "it wrote output that is not UTF-8 text")
}

fn last_lines(output: &Output, secrets: &[&str]) -> String {
    let (out, problems) = match (text(&output.stdout), text(&output.stderr)) {
        (Ok(out), Ok(problems)) => (out, problems),
        (Err(why), _) | (_, Err(why)) => return why.into(),
    };
    let text = format!("{out}\n{problems}");
    let text = redact::without_quote(&text).unwrap_or(text);
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let skipped = lines.len().saturating_sub(SHOWN_LINES);
    let shown: Vec<String> = lines
        .iter()
        .skip(skipped)
        .map(|line| hidden(line, secrets))
        .collect();
    if shown.is_empty() {
        "it wrote no output".into()
    } else {
        shown.join(" / ")
    }
}

fn cannot_start(name: &str, error: &std::io::Error) -> String {
    if error.kind() == ErrorKind::Interrupted {
        "the run was interrupted".into()
    } else {
        format!("{name} cannot start: {error}. Next step: install the program, or add it to PATH.")
    }
}

/// The output of a command that may fail. A signal for this program stops it too.
pub(crate) fn output(command: Command, name: &str) -> Result<Output, String> {
    Hashing::output(command).map_err(|error| cannot_start(name, &error))
}

/// The standard output of a command that has to pass. `name` is the call as a person knows it.
pub(crate) fn passed(command: Command, name: &str, secrets: &[&str]) -> Result<String, String> {
    let output = output(command, name)?;
    if !output.status.success() {
        return Err(format!(
            "{name} failed ({}): {}",
            output.status,
            last_lines(&output, secrets)
        ));
    }
    text(&output.stdout)
        .map(str::to_owned)
        .map_err(|why| format!("{name}: {why}"))
}

/// Runs a command that takes the stack down. It also runs after a signal, so no signal stops it.
pub(crate) fn cleanup(mut command: Command, name: &str, secrets: &[&str]) -> Result<(), String> {
    let output = command
        .process_group(0)
        .output()
        .map_err(|error| cannot_start(name, &error))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "{name} failed ({}), so the stack can still run: {}",
        output.status,
        last_lines(&output, secrets)
    ))
}
