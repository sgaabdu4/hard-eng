//! The layers of a project: which part of its code may import which. The project keeps them as `boundaries` in its own settings of Fallow, and nothing else of that file counts.

use crate::dart_jobs::is_below;
use crate::git::{self, Change, GitError};
use crate::graph::join;
use crate::untrusted_types;
use crate::work::has_modules_folder;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;

const NAMES: [&str; 2] = [".fallowrc.json", ".fallowrc.jsonc"];
const COVERAGE: &str = "fallow/boundary-coverage";

/// The layers of one folder with its own settings.
struct Part {
    folder: String,
    zones: Vec<Value>,
    rules: Vec<Value>,
    /// Ready zones and rules of Fallow, by their name.
    preset: Option<Value>,
    /// Which files may stand in no layer. `None`: each file may.
    free: Option<Vec<String>>,
}

pub(crate) struct Layers {
    parts: Vec<Part>,
    /// The settings files whose layers cannot be read.
    pub(crate) unread: Vec<String>,
}

pub(crate) fn is_settings(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    NAMES.contains(&name) && !has_modules_folder(path)
}

pub(crate) fn parsed(text: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(text).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    jsonc_parser::parse_to_serde_value(text, &Default::default()).ok()
}

fn list(value: &Value, key: &str) -> Vec<Value> {
    let found = value.get(key).and_then(Value::as_array);
    found.cloned().unwrap_or_default()
}

fn named(folder: &str, name: &mut Value) {
    if let Some(old) = name.as_str() {
        *name = join(folder, old).into();
    }
}

impl Part {
    /// Each name and each pattern gets the folder of the settings, because all parts are judged in one run.
    fn read(folder: &str, settings: &Value) -> Option<Part> {
        let stated = settings.get("boundaries")?;
        let (mut zones, mut rules) = (list(stated, "zones"), list(stated, "rules"));
        for zone in &mut zones {
            named(folder, zone.get_mut("name")?);
            let own = zone.get("root").and_then(Value::as_str).unwrap_or_default();
            let own = own.trim_matches('/');
            let own = own.strip_prefix("./").unwrap_or(own);
            let root = join(folder, if own == "." { "" } else { own });
            let root = root.trim_end_matches('/');
            if !root.is_empty() {
                zone.as_object_mut()?.insert("root".into(), root.into());
            }
        }
        for rule in &mut rules {
            named(folder, rule.get_mut("from")?);
            for key in ["allow", "allowTypeOnly"] {
                let names = rule.get_mut(key).and_then(Value::as_array_mut);
                names
                    .into_iter()
                    .flatten()
                    .for_each(|name| named(folder, name));
            }
        }
        let coverage = stated.get("coverage").cloned().unwrap_or_default();
        let is_strict = coverage.get("requireAllFiles") == Some(&Value::Bool(true));
        let free = is_strict.then(|| {
            let both = [
                list(&coverage, "allowUnmatched"),
                list(settings, "ignorePatterns"),
            ];
            both.iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|pattern| !pattern.starts_with('!'))
                .map(|pattern| join(folder, pattern))
                .collect()
        });
        Some(Part {
            folder: folder.to_owned(),
            zones,
            rules,
            preset: stated.get("preset").cloned(),
            free,
        })
    }
}

/// Whether the settings state layers.
fn states(settings: &Value) -> bool {
    let stated = |key| settings.pointer(&format!("/boundaries/{key}"));
    stated("preset").is_some()
        || stated("zones").is_some_and(|zones| zones.as_array().is_none_or(|all| !all.is_empty()))
}

/// The part of a settings file that states layers.
pub(crate) fn stated(text: Option<Vec<u8>>) -> Option<Value> {
    let settings = parsed(&text?)?;
    let boundaries = settings.get("boundaries").cloned();
    boundaries.filter(|_| states(&settings))
}

impl Layers {
    pub(crate) fn read(root: &Path, files: &BTreeSet<String>) -> Layers {
        let (mut parts, mut unread) = (Vec::new(), Vec::new());
        for file in files.iter().filter(|file| is_settings(file)) {
            let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
            let Some(text) = git::read_project_file(root, file) else {
                continue;
            };
            let part = match parsed(&text) {
                Some(settings) if !states(&settings) => continue,
                Some(settings) => Part::read(folder, &settings),
                None => None,
            };
            match part {
                Some(part) => parts.push((file, part)),
                None => unread.push(file.clone()),
            }
        }
        // Fallow makes the zones of a preset by itself, with no room for a folder or a second part.
        let is_alone = parts.len() == 1;
        parts.retain(|(file, part)| {
            let is_read = part.preset.is_none() || is_alone && part.folder.is_empty();
            if !is_read {
                unread.push((*file).clone());
            }
            is_read
        });
        let mut parts: Vec<Part> = parts.into_iter().map(|(_, part)| part).collect();
        // The program writes this file itself, so no layer has to hold it.
        if let Some(own) = untrusted_types::place(root) {
            let strict = parts.iter_mut().filter_map(|part| part.free.as_mut());
            strict.for_each(|free| free.push(own.to_owned()));
        }
        // A file takes the first layer that holds it, and the nearest settings count.
        parts.sort_by_key(|part| std::cmp::Reverse(part.folder.len()));
        Layers { parts, unread }
    }

    /// The setting of Fallow for all parts. A part says nothing about what it imports from another one.
    pub(crate) fn setting(&self) -> Option<Value> {
        if self.parts.is_empty() {
            return None;
        }
        let name = |zone: &Value| zone.get("name").cloned();
        let mut rules = Vec::new();
        for part in &self.parts {
            let others = self.parts.iter().filter(|one| one.folder != part.folder);
            let others: Vec<Value> = others
                .flat_map(|one| one.zones.iter().filter_map(name))
                .collect();
            rules.extend(part.rules.iter().cloned().map(|mut rule| {
                let mut allow = list(&rule, "allow");
                allow.extend(others.iter().cloned());
                if let Some(rule) = rule.as_object_mut() {
                    rule.insert("allow".into(), allow.into());
                }
                rule
            }));
        }
        let zones: Vec<&Value> = self.parts.iter().flat_map(|part| &part.zones).collect();
        let mut setting = Map::new();
        setting.insert("zones".into(), json!(zones));
        setting.insert("rules".into(), rules.into());
        if let Some(preset) = self.parts.iter().find_map(|part| part.preset.clone()) {
            setting.insert("preset".into(), preset);
        }
        let free = self.parts.iter().filter_map(|part| part.free.as_ref());
        let free: Vec<&Vec<String>> = free.collect();
        if !free.is_empty() {
            let free: Vec<&String> = free.into_iter().flatten().collect();
            let coverage = json!({ "requireAllFiles": true, "allowUnmatched": free });
            setting.insert("coverage".into(), coverage);
        }
        Some(setting.into())
    }

    /// Fallow asks for a layer of each file of the project, also where no settings ask for it.
    pub(crate) fn is_asked(&self, file: &str, rule: &str) -> bool {
        let holds = |part: &&Part| is_below(&part.folder, file);
        rule != COVERAGE
            || self
                .parts
                .iter()
                .find(holds)
                .is_some_and(|part| part.free.is_some())
    }
}

/// The settings whose layers are other ones than at the base, are gone or are new. New ones take the files of their folder away from the layers above.
pub(crate) fn changed<Stated: PartialEq>(
    root: &Path,
    base: &str,
    changes: &[Change],
    is_settings: fn(&str) -> bool,
    stated: fn(Option<Vec<u8>>) -> Stated,
) -> Result<Vec<String>, GitError> {
    let mut found = Vec::new();
    for change in changes.iter().filter(|change| is_settings(&change.path)) {
        let before = stated(git::file_at(root, base, &change.path)?);
        if before != stated(git::read_project_file(root, &change.path)) {
            found.push(change.path.clone());
        }
    }
    Ok(found)
}
