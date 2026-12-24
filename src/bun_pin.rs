//! The Bun that a project pins, against the Bun that Hard Eng runs its tests with.

use crate::setup::{Change, in_object};
use crate::work::CheckError;
use crate::{git, tools};
use jsonc_parser::cst::{CstInputValue, CstObject};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

const MANIFEST: &str = "package.json";
const VERSION_FILE: &str = ".bun-version";
const MANAGER: &str = "packageManager";
const ENGINES: &str = "engines";
const BUN: &str = "bun";
const PREFIX: &str = "bun@";

/// One place that pins another Bun.
struct Other {
    place: Place,
    version: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Manager,
    Engine,
    File,
}

impl Place {
    fn name(self) -> &'static str {
        match self {
            Place::Manager => MANAGER,
            Place::Engine => "engines.bun",
            Place::File => VERSION_FILE,
        }
    }

    fn value(self, pinned: &str) -> String {
        match self {
            Place::Manager => format!("{PREFIX}{pinned}"),
            Place::Engine | Place::File => pinned.to_owned(),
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

fn manifest(text: &str) -> Option<Value> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    jsonc_parser::parse_to_serde_value(text, &Default::default()).ok()
}

/// The places of the project root that name another Bun than `pinned`.
fn others(root: &Path, pinned: &str) -> Vec<Other> {
    let mut found = Vec::new();
    let mut add = |place, version: Option<&str>| {
        if let Some(version) = version.filter(|version| *version != pinned) {
            let version = version.to_owned();
            found.push(Other { place, version });
        }
    };
    if let Some(manifest) = text_of(root, MANIFEST).and_then(|text| manifest(&text)) {
        let manager = manifest.get(MANAGER).and_then(Value::as_str);
        let version = manager.and_then(|value| value.strip_prefix(PREFIX));
        add(
            Place::Manager,
            version.map(|version| version.split_once('+').map_or(version, |(one, _)| one)),
        );
        let engine = manifest.get(ENGINES).and_then(|engines| engines.get(BUN));
        add(
            Place::Engine,
            engine.and_then(Value::as_str).and_then(exact),
        );
    }
    let file = text_of(root, VERSION_FILE);
    add(
        Place::File,
        file.as_deref().and_then(|text| exact(text.trim())),
    );
    found
}

/// Why `verify` starts no test, in one line. A test can pass with one Bun and fail with another.
pub(crate) fn refusal(root: &Path) -> Result<Option<String>, CheckError> {
    let pinned = pinned()?;
    let found = others(root, &pinned);
    let Some(first) = found.first() else {
        return Ok(None);
    };
    let set: Vec<String> = found
        .iter()
        .map(|other| format!("{} to {}", other.place.name(), other.place.value(&pinned)))
        .collect();
    Ok(Some(format!(
        "this project pins Bun {} and Hard Eng runs its tests with Bun {pinned}, so a result can differ; next step: run hard-eng setup, or set {}, and use that version in CI too.",
        first.version,
        set.join(" and ")
    )))
}

fn set(object: &CstObject, place: Place, old: &str, pinned: &str) {
    let held = match place {
        Place::Manager => object.get(MANAGER),
        Place::Engine => object
            .object_value(ENGINES)
            .and_then(|engines| engines.get(BUN)),
        Place::File => None,
    };
    let Some(held) = held else {
        return;
    };
    let new = match place {
        Place::Engine => {
            let value = held.value().and_then(|value| value.as_string_lit());
            let value = value.and_then(|value| value.decoded_value().ok());
            value.map_or_else(|| pinned.to_owned(), |value| value.replacen(old, pinned, 1))
        }
        Place::Manager | Place::File => place.value(pinned),
    };
    held.set_value(CstInputValue::String(new));
}

/// Writes the Bun of Hard Eng into each place that pins another one.
pub(crate) fn repair(
    root: &Path,
    changes: &mut BTreeMap<String, Change>,
    lines: &mut Vec<String>,
) -> Result<(), CheckError> {
    let pinned = pinned()?;
    let found = others(root, &pinned);
    for file in [MANIFEST, VERSION_FILE] {
        let here: Vec<&Other> = found
            .iter()
            .filter(|other| (other.place == Place::File) == (file == VERSION_FILE))
            .collect();
        if here.is_empty() {
            continue;
        }
        let cannot = |why: String| CheckError(format!("{file} cannot be changed: {why}"));
        let old = text_of(root, file).ok_or_else(|| cannot("it cannot be read".into()))?;
        let new = if file == VERSION_FILE {
            here.iter().fold(old.clone(), |text, other| {
                text.replacen(&other.version, &pinned, 1)
            })
        } else {
            in_object(&old, |object| {
                for other in &here {
                    set(object, other.place, &other.version, &pinned);
                }
                Ok(())
            })
            .map_err(cannot)?
        };
        for other in here {
            let value = other.place.value(&pinned);
            let told = format!("{} is {value}", other.place.name());
            lines.push(match other.place {
                Place::File => told,
                Place::Manager | Place::Engine => format!("{file}: {told}"),
            });
        }
        let (old, new) = (Some(old.into_bytes()), new.into_bytes());
        changes.insert(file.to_owned(), Change { old, new });
    }
    if !found.is_empty() {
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
