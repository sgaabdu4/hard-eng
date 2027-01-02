//! Rule `appwrite-cli-deletes`: no change brings a version of the Appwrite CLI whose `push tables --force` deletes each database and table that the config file does not name.
//! Seen in the published packages and tried on Appwrite 2.8.2, 28 and 29 Dec 2026: 10.2.2 to 28.11.0 delete, and from 28.12.0 only `--prune` does.

use crate::git::{self, Change};
use crate::recordings::{Finding, Found};
use crate::schema_step;
use crate::work::{CheckError, TempFolder, base_name, has_modules_folder, is_yaml};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) const RULE: &str = "appwrite-cli-deletes";
const PACKAGE: &str = "appwrite-cli";
const FILES: [&str; 8] = [
    ".mise.toml",
    "Dockerfile",
    "Makefile",
    "bun.lock",
    "mise.toml",
    "package-lock.json",
    "package.json",
    "yarn.lock",
];
/// A command with one of these takes the tool away.
const GONE: [&str; 4] = [" remove ", " rm ", " un ", " uninstall "];

fn is_read(path: &str) -> bool {
    let name = base_name(path);
    !has_modules_folder(path) && (FILES.contains(&name) || is_yaml(path) || name.ends_with(".sh"))
}

pub(crate) fn reads(changes: &[Change]) -> bool {
    let mut left = changes.iter().filter(|change| !change.deleted);
    left.any(|change| is_read(&change.path))
}

/// The number of a version that is written with a sign.
fn bare(version: &str) -> &str {
    version.trim_start_matches(['^', '~', '=', 'v'])
}

/// The version that the text after the name of the package brings, when it deletes.
fn deletes(after: &str) -> Option<&str> {
    let quote = ['"', '\''];
    // `name@1`, `"name": "1"`, `"name" = "1"`, or the address `name-1.tgz` in a lock.
    let version = if let Some(rest) = after.strip_prefix('@') {
        rest.strip_prefix("npm:").unwrap_or(rest)
    } else if let Some(rest) = after.strip_prefix('-') {
        rest.split_once(".tgz")?.0
    } else {
        let rest = after.strip_prefix(quote).unwrap_or(after).trim_start();
        rest.strip_prefix([':', '='])?
            .trim_start()
            .strip_prefix(quote)?
    };
    let start = bare(version);
    let (is_newest, is_near) = (version.starts_with('^'), version.starts_with('~'));
    let end = start.find(|sign: char| !sign.is_ascii_digit() && sign != '.');
    let number = start.get(..end.unwrap_or(start.len()))?;
    let mut parts = number.split('.').map(|part| part.parse::<u32>().ok());
    let is_old = match (parts.next()??, parts.next()) {
        (11..28, _) => true,
        // `10`, `10.x` and `^10.0.0` give 10.2.3, the newest 10, and so do `10.2` and `~10.2.0`.
        (10, minor) => minor.flatten().is_none_or(|minor| {
            let patch = parts.next().flatten();
            is_newest || minor == 2 && (is_near || patch.is_none_or(|patch| patch >= 2))
        }),
        // `28` and `^28.2.0` give the newest 28.
        (28, Some(Some(minor))) => minor < 12 && !is_newest,
        _ => false,
    };
    let written = version.len() - start.len() + number.len();
    is_old.then(|| version.get(..written)).flatten()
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
        // The first line of an entry of yarn.lock holds the wish, not what is installed.
        let is_wish = base_name(path) == "yarn.lock" && line.len() == start.len();
        if start.starts_with('#') || start.starts_with("//") || is_wish {
            continue;
        }
        let number = u32::try_from(at + 1).unwrap_or(u32::MAX);
        let version = line
            .split(['&', '|', ';'])
            .filter(|command| !GONE.iter().any(|word| command.contains(word)))
            .find_map(|command| command.split(PACKAGE).skip(1).find_map(deletes));
        all.extend(version.map(|version| (number, version)));
    }
    all
}

/// The versions that the base holds, in whatever file. `None` when its files cannot be read.
pub(crate) type Held = Option<BTreeSet<String>>;

/// If this change can need the versions of the base.
fn asks(changed: &[String], listed: &BTreeSet<String>) -> bool {
    changed.iter().any(|path| is_read(path)) && has_config(listed)
}

fn held(files: git::Read) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for (path, bytes) in files {
        let text = String::from_utf8(bytes).unwrap_or_default();
        all.extend(
            versions(&path, &text)
                .into_iter()
                .map(|(_, version)| bare(version).to_owned()),
        );
    }
    all
}

/// Writes the manifests of the base, and reads its versions with the same starts of Git.
pub(crate) fn write_base_manifests(
    root: &Path,
    base: &str,
    into: &Path,
    changed: &[String],
    listed: &BTreeSet<String>,
) -> Result<(Vec<String>, Held), git::GitError> {
    let is_asked = asks(changed, listed);
    let (paths, files) =
        git::write_base_manifests_reading(root, base, into, |path| is_asked && is_read(path))?;
    Ok((paths, files.map(held)))
}

/// For a project that the other jobs refuse, whose manifests nobody wrote.
pub(crate) fn at_base(
    root: &Path,
    base: &str,
    changes: &[Change],
    listed: &BTreeSet<String>,
) -> Result<Held, CheckError> {
    let into = TempFolder::create("hard-eng-base-cli")?;
    let changed: Vec<String> = changes.iter().map(|change| change.path.clone()).collect();
    let read = write_base_manifests(root, base, into.path(), &changed, listed);
    Ok(read.ok().and_then(|(_, held)| held))
}

/// Without a config file the tool pushes nothing. One that names no database loses them all.
fn has_config(listed: &BTreeSet<String>) -> bool {
    let is_config = |path: &String| schema_step::is_config(base_name(path));
    let mut own = listed.iter().filter(|path| !has_modules_folder(path));
    own.any(is_config)
}

pub(crate) fn judge(
    root: &Path,
    held: &Held,
    changes: &[Change],
    listed: &BTreeSet<String>,
) -> Found {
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
    if found.findings.is_empty() || !has_config(listed) {
        return Found::default();
    }
    // With a base that cannot be read it is not sure that a version is new.
    let Some(held) = held else {
        return Found::default();
    };
    let all = found.findings.len();
    found.findings.retain(|one| {
        let version = one.message.split(' ').nth(1).unwrap_or_default();
        !held.contains(bare(version))
    });
    found.old = all - found.findings.len();
    found
}
