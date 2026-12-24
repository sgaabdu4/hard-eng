//! The Bun that a project pins, against the Bun that Hard Eng runs its tests with.

use crate::setup::Change;
use crate::work::CheckError;
use crate::{git, tools};
use jsonc_parser::ast;
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

const MANIFEST: &str = "package.json";
const VERSION_FILE: &str = ".bun-version";
const TOOL_VERSIONS: &str = ".tool-versions";
const MISE: [&str; 2] = ["mise.toml", ".mise.toml"];
const FILES: [&str; 5] = [MANIFEST, VERSION_FILE, TOOL_VERSIONS, MISE[0], MISE[1]];
const BUN: &str = "bun";
const PREFIX: &str = "bun@";

/// One place that names a version of Bun, and where the version stands in the text of its file.
struct Pin {
    name: String,
    /// What the place holds before the version.
    prefix: &'static str,
    at: Range<usize>,
    version: String,
}

impl Pin {
    fn new(name: impl Into<String>, at: Range<usize>, version: &str) -> Pin {
        Pin {
            name: name.into(),
            prefix: "",
            at,
            version: version.to_owned(),
        }
    }
}

fn pinned() -> Result<String, CheckError> {
    let lock = tools::embedded_lock().map_err(|error| CheckError(error.to_string()))?;
    let bun = lock.tools.get(BUN);
    let bun = bun.ok_or_else(|| CheckError("this program pins no Bun".into()))?;
    Ok(bun.version.clone())
}

/// The version that a text names when it names exactly one, and no range.
fn exact(text: &str) -> Option<&str> {
    let version = text.strip_prefix('=').unwrap_or(text);
    let version = version.strip_prefix("bun-").unwrap_or(version);
    let version = version.strip_prefix('v').unwrap_or(version);
    let numbers = version
        .split_once('-')
        .map_or(version, |(numbers, _)| numbers);
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let is_one = numbers.split('.').count() == 3 && numbers.split('.').all(is_number);
    (is_one && !version.contains(char::is_whitespace)).then_some(version)
}

fn text_of(root: &Path, file: &str) -> Option<String> {
    git::read_project_file(root, file).and_then(|bytes| String::from_utf8(bytes).ok())
}

/// The one version inside a word, with its place.
fn pin_in(name: impl Into<String>, word: &str, start: usize) -> Option<Pin> {
    let version = exact(word)?;
    let at = start + (word.len() - version.len());
    Some(Pin::new(name, at..at + version.len(), version))
}

/// The text between the quotes of a value, and its start.
fn inside(text: &str, quoted: Range<usize>) -> Option<(&str, usize)> {
    let word = text.get(quoted.clone())?;
    let inner = word.get(1..word.len().checked_sub(1)?)?;
    Some((inner, quoted.start + 1))
}

fn in_manifest(text: &str) -> Vec<Pin> {
    let start = text.len() - text.strip_prefix('\u{feff}').unwrap_or(text).len();
    let body = text.get(start..).unwrap_or_default();
    let parsed = jsonc_parser::parse_to_ast(body, &Default::default(), &Default::default());
    let Some(ast::Value::Object(top)) = parsed.ok().and_then(|parsed| parsed.value) else {
        return Vec::new();
    };
    let word = |held: &ast::StringLit| {
        let (word, at) = inside(body, held.range.start..held.range.end)?;
        Some((word, at + start))
    };
    let mut found = Vec::new();
    let manager = top.get_string("packageManager").and_then(word);
    if let Some((word, at)) = manager
        && let Some(named) = word.strip_prefix(PREFIX)
    {
        let version = named.split_once('+').map_or(named, |(one, _)| one);
        if exact(version) == Some(version) {
            let at = at + PREFIX.len();
            let mut pin = Pin::new("packageManager", at..at + named.len(), version);
            pin.prefix = PREFIX;
            found.push(pin);
        }
    }
    let engine = top.get_object("engines");
    let engine = engine
        .and_then(|engines| engines.get_string(BUN))
        .and_then(word);
    found.extend(engine.and_then(|(word, at)| pin_in("engines.bun", word, at)));
    let engines = top.get_object("devEngines");
    for key in ["packageManager", "runtime"] {
        let held = engines.and_then(|engines| engines.get(key));
        let all: Vec<&ast::Object> = match held.map(|held| &held.value) {
            Some(ast::Value::Object(one)) => vec![one],
            Some(ast::Value::Array(all)) => {
                let all = all.elements.iter();
                all.filter_map(|one| one.as_object()).collect()
            }
            _ => Vec::new(),
        };
        let is_bun = |one: &&ast::Object| one.get_string("name").is_some_and(|it| it.value == BUN);
        for one in all.into_iter().filter(is_bun) {
            let version = one.get_string("version").and_then(word);
            let name = format!("devEngines.{key}");
            found.extend(version.and_then(|(word, at)| pin_in(name, word, at)));
        }
    }
    found
}

fn in_mise(file: &str, text: &str) -> Vec<Pin> {
    let Ok(table) = DeTable::parse(text) else {
        return Vec::new();
    };
    let tools = table.get_ref().get("tools").map(Spanned::get_ref);
    let Some(DeValue::Table(tools)) = tools else {
        return Vec::new();
    };
    let Some(mut held) = tools.get(BUN) else {
        return Vec::new();
    };
    if let DeValue::Array(all) = held.get_ref()
        && let Some(first) = all.first()
    {
        held = first;
    }
    if let DeValue::Table(fields) = held.get_ref()
        && let Some(version) = fields.get("version")
    {
        held = version;
    }
    let is_text = held.get_ref().as_str().is_some();
    let word = is_text.then(|| inside(text, held.span())).flatten();
    let pin = word.and_then(|(word, at)| pin_in(format!("bun in {file}"), word, at));
    pin.into_iter().collect()
}

/// The first version after the name counts, and the others are stand-ins.
fn in_tool_versions(text: &str) -> Vec<Pin> {
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let mut words = line.split_whitespace();
        if words.next() == Some(BUN)
            && let Some(word) = words.next()
        {
            let after = line.find(BUN).map_or(0, |at| at + BUN.len());
            let at = line.get(after..).and_then(|rest| rest.find(word));
            let at = start + after + at.unwrap_or_default();
            let pin = pin_in(format!("bun in {TOOL_VERSIONS}"), word, at);
            return pin.into_iter().collect();
        }
        start += line.len();
    }
    Vec::new()
}

/// The places of one file of the project root that name another Bun than `pinned`.
fn others_in(file: &str, text: &str, pinned: &str) -> Vec<Pin> {
    let mut found = match file {
        MANIFEST => in_manifest(text),
        TOOL_VERSIONS => in_tool_versions(text),
        VERSION_FILE => {
            let start = text.len() - text.trim_start().len();
            pin_in(VERSION_FILE, text.trim(), start)
                .into_iter()
                .collect()
        }
        _ => in_mise(file, text),
    };
    found.retain(|pin| pin.version != pinned);
    found
}

fn others(root: &Path, pinned: &str) -> Vec<(&'static str, String, Vec<Pin>)> {
    let read = FILES.into_iter().filter_map(|file| {
        let text = text_of(root, file)?;
        // One that Git ignores is of a person, and no commit can hold it.
        let mut found = others_in(file, &text, pinned);
        if git::is_ignored(root, Path::new(file)).unwrap_or(false) {
            found.clear();
        }
        (!found.is_empty()).then_some((file, text, found))
    });
    read.collect()
}

/// Why `verify` starts no test, in one line. A test can pass with one Bun and fail with another.
pub(crate) fn refusal(root: &Path) -> Result<Option<String>, CheckError> {
    let pinned = pinned()?;
    let files = others(root, &pinned);
    let found: Vec<&Pin> = files.iter().flat_map(|(_, _, found)| found).collect();
    let Some(first) = found.first() else {
        return Ok(None);
    };
    let set: Vec<String> = found
        .iter()
        .map(|pin| format!("{} to {}{pinned}", pin.name, pin.prefix))
        .collect();
    Ok(Some(format!(
        "this project pins Bun {} and Hard Eng runs its tests with Bun {pinned}, so a result can differ; next step: run hard-eng setup, or set {}, and use that version in CI too.",
        first.version,
        set.join(" and ")
    )))
}

/// Writes the Bun of Hard Eng into each place that pins another one.
pub(crate) fn repair(
    root: &Path,
    changes: &mut BTreeMap<String, Change>,
    lines: &mut Vec<String>,
) -> Result<(), CheckError> {
    let pinned = pinned()?;
    let files = others(root, &pinned);
    let is_same = files.is_empty();
    for (file, old, mut found) in files {
        for pin in &found {
            let told = format!("{} is {}{pinned}", pin.name, pin.prefix);
            lines.push(if file == MANIFEST {
                format!("{file}: {told}")
            } else {
                told
            });
        }
        found.sort_by_key(|pin| std::cmp::Reverse(pin.at.start));
        let mut new = old.clone();
        for pin in found {
            new.replace_range(pin.at, &pinned);
        }
        let (old, new) = (Some(old.into_bytes()), new.into_bytes());
        changes.insert(file.to_owned(), Change { old, new });
    }
    if !is_same {
        lines.push(format!(
            "Hard Eng runs the tests with Bun {pinned}. Use that version in CI too."
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::exact;

    #[test]
    fn only_a_whole_version_is_a_pin_and_a_range_is_none() {
        for (text, version) in [
            ("1.4.5", Some("1.4.5")),
            ("=1.4.5", Some("1.4.5")),
            ("v1.4.5", Some("1.4.5")),
            ("1.4.5-canary.1", Some("1.4.5-canary.1")),
            ("bun-v1.4.5", Some("1.4.5")),
            ("1.4", None),
            ("1", None),
            ("^1.4.5", None),
            (">=1.4.5", None),
            ("1.4.x", None),
            ("1.4.5 || 1.5.0", None),
            ("latest", None),
        ] {
            assert_eq!(exact(text), version, "{text}");
        }
    }
}
