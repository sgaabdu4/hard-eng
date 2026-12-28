//! Rule `appwrite-cli-deletes`: no change brings a version of the Appwrite CLI whose `push tables --force` deletes each database and table that the config file does not name.
//! Tried on Appwrite 2.8.2 on 28 Dec 2026: 10.0.0 deletes nothing, 11.0.0 to 28.11.0 delete, and from 28.12.0 only `--prune` does.

use crate::git::{self, Change};
use crate::recordings::{Finding, Found};
use crate::schema_step;
use crate::work::{base_name, has_modules_folder, is_yaml};
use std::path::Path;

pub(crate) const RULE: &str = "appwrite-cli-deletes";
const PACKAGE: &str = "appwrite-cli";
const FILES: [&str; 5] = [
    "Dockerfile",
    "Makefile",
    "mise.toml",
    ".mise.toml",
    "package.json",
];

fn is_read(path: &str) -> bool {
    let name = base_name(path);
    !has_modules_folder(path) && (FILES.contains(&name) || is_yaml(path) || name.ends_with(".sh"))
}

pub(crate) fn reads(changes: &[Change]) -> bool {
    let mut left = changes.iter().filter(|change| !change.deleted);
    left.any(|change| is_read(&change.path))
}

/// The lowest version that the text after the name of the package allows, when it deletes.
fn deletes(after: &str) -> Option<&str> {
    let start = after.trim_start_matches(|sign: char| " \t\"'@:=^~>".contains(sign));
    // `appwrite-cli-linux` and `appwrite-cli and 12 more` name no version.
    let has_sign = after.starts_with(['@', '"', '\'', ':', '=', ' ']) && start.len() < after.len();
    let end = start.find(|sign: char| !sign.is_ascii_digit() && sign != '.');
    let version = start.get(..end.unwrap_or(start.len()))?;
    let mut parts = version.split('.').map(|part| part.parse::<u32>().ok());
    let major = parts.next()??;
    // `28` alone gives the newest 28.
    let is_old = match (major, parts.next()) {
        (11..28, _) => true,
        (28, Some(Some(minor))) => minor < 12,
        _ => false,
    };
    let is_version = after.starts_with('@') || version.contains('.');
    (has_sign && is_version && is_old).then_some(version)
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

pub(crate) fn judge(
    root: &Path,
    changes: &[Change],
    is_fresh: impl Fn(&str, u32) -> bool,
) -> Found {
    let mut found = Found::default();
    let left = changes.iter().filter(|change| !change.deleted);
    for path in left
        .map(|change| change.path.as_str())
        .filter(|path| is_read(path))
    {
        let text = git::project_text(root, path).unwrap_or_default();
        for (at, line) in text.lines().enumerate() {
            let is_comment = line.trim_start().starts_with(['#', '/']);
            let version = line
                .split_once(PACKAGE)
                .and_then(|(_, after)| deletes(after));
            let Some(version) = version.filter(|_| !is_comment) else {
                continue;
            };
            let number = u32::try_from(at + 1).unwrap_or(u32::MAX);
            if !is_fresh(path, number) {
                found.old += 1;
                continue;
            }
            found.findings.push(Finding {
                file: path.to_owned(),
                line: number,
                rule: RULE,
                message: format!(
                    "{PACKAGE} {version} deletes each database and table that the config file does not name when it pushes with --force. Take 28.12.0 or later"
                ),
            });
        }
    }
    if !found.findings.is_empty() && !states_tables(root) {
        found.findings.clear();
    }
    found
}
