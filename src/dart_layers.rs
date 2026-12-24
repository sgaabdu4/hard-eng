//! The layers of the Dart code: which folder may not import which. The project keeps them as `boundaries` in its own settings of Dart Decimate, and nothing else of that file counts.

use crate::git::{self, Change, GitError};
use crate::graph::join;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

const NAMES: [&str; 5] = [
    ".dart-decimaterc",
    ".dart-decimaterc.json",
    ".dart-decimaterc.jsonc",
    "dart-decimate.toml",
    ".dart-decimate.toml",
];

#[derive(Default)]
pub(crate) struct Layers {
    rules: Vec<Value>,
    presets: Vec<Value>,
    /// Files that may stand in no layer.
    free: Vec<String>,
    /// The folders in which each file must stand in a layer.
    whole: Vec<String>,
    /// The settings files whose layers are not read.
    pub(crate) unread: Vec<String>,
}

pub(crate) fn is_settings(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|name| NAMES.contains(&name))
}

fn parsed(text: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(text).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.trim_start().starts_with(['{', '/']) {
        jsonc_parser::parse_to_serde_value(text, &Default::default()).ok()
    } else {
        toml::from_str(text).ok()
    }
}

/// What the settings say about layers, at each place that the tool reads.
fn stated(settings: &Value) -> Vec<Value> {
    let both = [Some(settings), settings.get("cli")];
    let places = both.into_iter().flatten();
    places
        .flat_map(|place| ["boundaries", "boundary"].map(|key| place.get(key).cloned()))
        .flatten()
        .collect()
}

fn list<'a>(value: &'a Value, keys: &'a [&str]) -> impl Iterator<Item = &'a Value> {
    let found = keys.iter().filter_map(|key| value.get(key)?.as_array());
    found.flatten()
}

impl Layers {
    pub(crate) fn read(root: &Path, listed: &BTreeSet<String>) -> Self {
        let mut all = Self::default();
        for file in listed.iter().filter(|file| is_settings(file)) {
            let settings = git::read_project_file(root, file).and_then(|text| parsed(&text));
            let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
            let is_read = settings.is_some_and(|settings| {
                let mut parts = stated(&settings).into_iter();
                parts.all(|part| all.add(folder, &part).is_some())
            });
            if !is_read {
                all.unread.push(file.clone());
            }
        }
        all
    }

    /// Each path counts from the folder of the settings.
    fn add(&mut self, folder: &str, part: &Value) -> Option<()> {
        let rules: Vec<&Value> = match part {
            Value::Array(rules) => rules.iter().collect(),
            _ => list(part, &["rules", "rule", "boundary"]).collect(),
        };
        let mut read = Vec::new();
        for rule in rules {
            let (from, to) = match rule {
                Value::String(rule) => rule.split_once(':')?,
                _ => (rule.get("from")?.as_str()?, rule.get("disallow")?.as_str()?),
            };
            if from.is_empty() || to.is_empty() {
                return None;
            }
            read.push(json!({ "from": join(folder, from), "disallow": join(folder, to) }));
        }
        let presets = list(part, &["presets"]).chain(part.get("preset"));
        let presets: Vec<Value> = presets.cloned().collect();
        if !presets.is_empty() && !folder.is_empty() {
            return None;
        }
        let coverage = part.get("coverage").unwrap_or(&Value::Null);
        let names = ["allowUnmatched", "allow_unmatched"];
        let free = list(part, &names).chain(list(coverage, &names));
        self.free
            .extend(free.filter_map(Value::as_str).map(|one| join(folder, one)));
        let is_whole = ["requireAllFiles", "require_all_files"];
        if is_whole
            .iter()
            .any(|key| coverage.get(key) == Some(&Value::Bool(true)))
        {
            self.whole.push(folder.to_owned());
        }
        self.rules.extend(read);
        self.presets.extend(presets);
        Some(())
    }

    /// The setting for the tool, or none when no layers are stated.
    pub(crate) fn setting(&self) -> Option<Value> {
        let is_stated = !self.rules.is_empty() || !self.presets.is_empty();
        is_stated.then(|| {
            json!({
                "rules": self.rules,
                "presets": self.presets,
                "coverage": { "requireAllFiles": !self.whole.is_empty(), "allowUnmatched": self.free },
            })
        })
    }

    /// Whether the settings of its folder ask for a layer of this file.
    pub(crate) fn needs_one(&self, file: &str) -> bool {
        let is_inside = |folder: &String| {
            let inside = file.strip_prefix(folder.as_str());
            inside.is_some_and(|rest| folder.is_empty() || rest.starts_with('/'))
        };
        self.whole.iter().any(is_inside)
    }
}

/// The settings files whose layers differ from the base.
pub(crate) fn changed(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<String>, GitError> {
    let mut found = Vec::new();
    for change in changes.iter().filter(|change| is_settings(&change.path)) {
        let before = git::file_at(root, base, &change.path)?;
        let after = git::read_project_file(root, &change.path);
        let [before, after] = [before, after].map(|text| {
            let settings = text.and_then(|text| parsed(&text));
            settings.map_or_else(Vec::new, |settings| stated(&settings))
        });
        if before != after {
            found.push(change.path.clone());
        }
    }
    Ok(found)
}
