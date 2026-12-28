//! Rule `appwrite-cli-deletes`: no change brings a version of the Appwrite CLI whose `push tables --force` deletes each database and table that the config file does not name.
//! Tried on Appwrite 2.8.2 on 28 Dec 2026: 10.0.0 deletes nothing, 11.0.0 to 28.11.0 delete, and from 28.12.0 only `--prune` does.

use crate::git::{self, Change};
use crate::recordings::{Finding, Found};
use crate::schema_step;
use crate::work::{CheckError, base_name, has_modules_folder, is_yaml};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) const RULE: &str = "appwrite-cli-deletes";
const PACKAGE: &str = "appwrite-cli";
const FILES: [&str; 7] = [
    ".mise.toml",
    "Dockerfile",
    "Makefile",
    "bun.lock",
    "mise.toml",
    "package-lock.json",
    "package.json",
];
/// A line with one of these takes the tool away.
const GONE: [&str; 4] = [" remove ", " rm ", " un ", " uninstall "];

fn is_read(path: &str) -> bool {
    let name = base_name(path);
    !has_modules_folder(path) && (FILES.contains(&name) || is_yaml(path) || name.ends_with(".sh"))
}

pub(crate) fn reads(changes: &[Change]) -> bool {
    let mut left = changes.iter().filter(|change| !change.deleted);
    left.any(|change| is_read(&change.path))
}

/// The version that the text after the name of the package brings, when it deletes.
fn deletes(after: &str) -> Option<&str> {
    let quote = ['"', '\''];
    // `name@1`, `"name": "1"`, `"name" = "1"`, or the address `name-1.tgz` in a lock.
    let version = if let Some(rest) = after.strip_prefix('@') {
        rest
    } else if let Some(rest) = after.strip_prefix('-') {
        rest.split_once(".tgz")?.0
    } else {
        let rest = after.strip_prefix(quote).unwrap_or(after).trim_start();
        rest.strip_prefix([':', '='])?
            .trim_start()
            .strip_prefix(quote)?
    };
    let start = version.trim_start_matches(['^', '~', '=', 'v']);
    let is_newest = version.starts_with('^');
    let end = start.find(|sign: char| !sign.is_ascii_digit() && sign != '.');
    let number = start.get(..end.unwrap_or(start.len()))?;
    let mut parts = number.split('.').map(|part| part.parse::<u32>().ok());
    let is_old = match (parts.next()??, parts.next()) {
        (11..28, _) => true,
        // `28` and `^28.2.0` give the newest 28.
        (28, Some(Some(minor))) => minor < 12 && !is_newest,
        _ => false,
    };
    is_old.then_some(number)
}

/// Each such version of a file with the number of its line.
fn versions<'t>(path: &str, text: &'t str) -> Vec<(u32, &'t str)> {
    let mut all = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line = if path.ends_with(".json") {
            line
        } else {
            line.split(" #").next().unwrap_or(line)
        };
        let start = line.trim_start();
        if start.starts_with('#')
            || start.starts_with("//")
            || GONE.iter().any(|word| line.contains(word))
        {
            continue;
        }
        let number = u32::try_from(at + 1).unwrap_or(u32::MAX);
        let version = line.split(PACKAGE).skip(1).find_map(deletes);
        all.extend(version.map(|version| (number, version)));
    }
    all
}

/// The versions that the base holds, in whatever file.
fn before(root: &Path, base: &str) -> Result<BTreeSet<String>, CheckError> {
    let failed = |error: git::GitError| CheckError(error.0);
    let mut all = BTreeSet::new();
    let paths = git::files_at(root, base, ".").map_err(failed)?;
    for path in paths.iter().filter(|path| is_read(path)) {
        let bytes = git::file_at(root, base, path).map_err(failed)?;
        let text = String::from_utf8(bytes.unwrap_or_default()).unwrap_or_default();
        all.extend(
            versions(path, &text)
                .into_iter()
                .map(|(_, version)| version.to_owned()),
        );
    }
    Ok(all)
}

fn states_tables(root: &Path) -> bool {
    let files = git::tree_files(root, ".").unwrap_or_default();
    files.iter().any(|path| {
        schema_step::is_config(base_name(path))
            && git::project_text(root, path).is_some_and(|text| {
                [
                    "\"tablesDB\"",
                    "\"tables\"",
                    "\"databases\"",
                    "\"collections\"",
                ]
                .iter()
                .any(|name| text.contains(name))
            })
    })
}

pub(crate) fn judge(root: &Path, base: &str, changes: &[Change]) -> Result<Found, CheckError> {
    let mut found = Found::default();
    let left = changes.iter().filter(|change| !change.deleted);
    for path in left
        .map(|change| change.path.as_str())
        .filter(|path| is_read(path))
    {
        let text = git::project_text(root, path).unwrap_or_default();
        for (line, version) in versions(path, &text) {
            found.findings.push(Finding {
                file: path.to_owned(),
                line,
                rule: RULE,
                message: format!(
                    "{PACKAGE} {version} deletes each database and table that the config file does not name when it pushes with --force. Take 28.12.0 or later"
                ),
            });
        }
    }
    if found.findings.is_empty() || !states_tables(root) {
        return Ok(Found::default());
    }
    let held = before(root, base)?;
    let all = found.findings.len();
    found.findings.retain(|one| {
        let version = one.message.split(' ').nth(1).unwrap_or_default();
        !held.contains(version)
    });
    found.old = all - found.findings.len();
    Ok(found)
}
