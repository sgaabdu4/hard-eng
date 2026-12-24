//! Lints that a change takes away from the folders that already have them.

use super::OPTIONS;
use super::packages::list;
use crate::git::{self, Change};
use crate::graph;
use crate::unjudged;
use crate::work::{CheckError, has_dot_folder, has_modules_folder};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use yaml_serde::Value;

const STRICT: [&str; 3] = ["strict-casts", "strict-inference", "strict-raw-types"];
const RULES: &str = "the rules under linter";

/// The settings files of the base or of the change.
struct Side<'a> {
    root: &'a Path,
    base: Option<&'a str>,
    changed: &'a BTreeSet<&'a str>,
    known: RefCell<BTreeMap<String, Option<Value>>>,
}

fn has_rule(settings: &Value) -> bool {
    match settings.get("linter").and_then(|one| one.get("rules")) {
        Some(Value::Sequence(rules)) => !rules.is_empty(),
        Some(Value::Mapping(rules)) => rules.values().any(|on| on.as_bool() != Some(false)),
        _ => false,
    }
}

fn folder(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(dir, _)| dir)
}

impl Side<'_> {
    /// A file that is no YAML holds no settings, as for Dart.
    fn settings(&self, file: &str) -> Result<Option<Value>, CheckError> {
        if let Some(known) = self.known.borrow().get(file) {
            return Ok(known.clone());
        }
        let bytes = match self.base.filter(|_| self.changed.contains(file)) {
            Some(base) => git::file_at(self.root, base, file)?,
            None => git::read_project_file(self.root, file),
        };
        let settings = bytes.map(|bytes| yaml_serde::from_slice(&bytes).unwrap_or_default());
        let mut known = self.known.borrow_mut();
        known.insert(file.to_owned(), settings.clone());
        Ok(settings)
    }

    /// What the settings that count in a folder ask for.
    fn asked(&self, dir: &str) -> Result<BTreeSet<String>, CheckError> {
        let mut found = BTreeSet::new();
        let mut pending = Vec::new();
        for above in Path::new(dir).ancestors().filter_map(Path::to_str) {
            let file = graph::join(above, OPTIONS);
            if self.settings(&file)?.is_some() {
                pending.push(file);
                break;
            }
        }
        let mut seen = BTreeSet::new();
        while let Some(file) = pending.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            let Some(settings) = self.settings(&file)? else {
                found.insert(file);
                continue;
            };
            let language = settings.get("analyzer").and_then(|one| one.get("language"));
            let is_on = |name: &&str| {
                language.and_then(|language| language.get(name)) == Some(&Value::Bool(true))
            };
            found.extend(
                STRICT
                    .iter()
                    .filter(|name| is_on(name))
                    .map(|&name| name.to_owned()),
            );
            if has_rule(&settings) {
                found.insert(RULES.to_owned());
            }
            for uri in list(settings.get("include"))
                .iter()
                .filter_map(Value::as_str)
            {
                match graph::local(Path::new(folder(&file)), uri) {
                    Some(path) if !uri.starts_with("package:") => pending.push(path),
                    _ => {
                        found.insert(uri.to_owned());
                    }
                }
            }
        }
        Ok(found)
    }
}

/// One line for each set of lints that folders with Dart files had at the base and lose in the change.
pub(crate) fn lost_lints(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<String>, CheckError> {
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    let is_hidden = |file: &str| has_dot_folder("", file) || has_modules_folder(file);
    if !changed
        .iter()
        .any(|file| file.ends_with(".yaml") && !is_hidden(file))
    {
        return Ok(Vec::new());
    }
    let side = |base| Side {
        root,
        base,
        changed: &changed,
        known: RefCell::default(),
    };
    let (before, now) = (side(Some(base)), side(None));
    let listed = git::tree_paths(root, ".")?;
    let all = listed
        .iter()
        .map(String::as_str)
        .chain(changed.iter().copied());
    let is_settings = |file: &&str| file.rsplit('/').next() == Some(OPTIONS) && !is_hidden(file);
    let mut found: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for file in all.filter(is_settings).collect::<BTreeSet<_>>() {
        let dir = folder(file);
        let has_dart = listed.iter().any(|file| {
            file.ends_with(".dart") && (dir.is_empty() || file.starts_with(&format!("{dir}/")))
        });
        if !has_dart {
            continue;
        }
        let now = now.asked(dir)?;
        let lost: Vec<String> = before.asked(dir)?.difference(&now).cloned().collect();
        if !lost.is_empty() {
            found.entry(lost.join(", ")).or_default().insert(file);
        }
    }
    let lines = found
        .iter()
        .filter_map(|(lost, files)| unjudged::lost_lints(lost, files));
    Ok(lines.collect())
}
