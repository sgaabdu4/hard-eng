//! Path aliases of TypeScript that point type checks and tests at the live settings.

use crate::git::{self, Change};
use crate::work::{CheckError, has_modules_folder};
use jsonc_parser::ast;
use jsonc_parser::common::Ranged;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) const RULE: &str = "settings-alias-live";
pub(crate) const BROKEN: &str = "not judged, TypeScript settings that do not parse";
const LIVE: &str = "environments/production.json";
const LOCAL: &str = "environments/local.json";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Found {
    pub(crate) file: String,
    pub(crate) line: u32,
    alias: String,
    target: String,
}

#[derive(Default)]
pub(crate) struct Weighed {
    pub(crate) new: Vec<Found>,
    pub(crate) old: usize,
    pub(crate) broken: Vec<String>,
}

impl Weighed {
    pub(crate) fn notes(&self) -> Vec<String> {
        let line = |found: &Found| {
            format!(
                "{}: the alias `{}` points at {}",
                found.file, found.alias, found.target
            )
        };
        self.new.iter().map(line).collect()
    }
}

fn is_settings(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let is_named = ["tsconfig", "jsconfig"]
        .iter()
        .any(|stem| name.starts_with(stem));
    is_named && name.ends_with(".json") && !has_modules_folder(path)
}

/// The aliases to the live settings that the change adds, in a project that has local settings too.
pub(crate) fn weigh(root: &Path, base: &str, changes: &[Change]) -> Result<Weighed, CheckError> {
    let changed: Vec<&str> = changes
        .iter()
        .filter(|change| !change.deleted && is_settings(&change.path))
        .map(|change| change.path.as_str())
        .collect();
    if changed.is_empty() || ![LIVE, LOCAL].iter().all(|file| root.join(file).is_file()) {
        return Ok(Weighed::default());
    }
    let mut weighed = Weighed::default();
    let mut now = Vec::new();
    for path in &changed {
        let text =
            git::read_project_file(root, path).and_then(|bytes| String::from_utf8(bytes).ok());
        match text.and_then(|text| aliases(path, &text)) {
            Some(found) => now.extend(found),
            None => weighed.broken.push((*path).to_owned()),
        }
    }
    let ids = git::blob_ids(root, base)?;
    let held: Vec<(&str, &str)> = changed
        .iter()
        .filter_map(|path| Some((*path, ids.get(*path)?.as_str())))
        .collect();
    let bytes = git::blobs(root, &held.iter().map(|(_, id)| *id).collect::<Vec<_>>())?;
    let mut before = BTreeSet::new();
    for ((path, _), bytes) in held.into_iter().zip(bytes) {
        let text = String::from_utf8(bytes).ok();
        let found = text
            .and_then(|text| aliases(path, &text))
            .unwrap_or_default();
        before.extend(found.into_iter().map(|one| (one.file, one.alias)));
    }
    for found in now {
        if before.contains(&(found.file.clone(), found.alias.clone())) {
            weighed.old += 1;
        } else {
            weighed.new.push(found);
        }
    }
    Ok(weighed)
}

fn line_at(text: &str, at: usize) -> u32 {
    let before = text.get(..at).unwrap_or_default();
    u32::try_from(before.matches('\n').count() + 1).unwrap_or(u32::MAX)
}

/// `None`: the file does not parse.
fn aliases(path: &str, text: &str) -> Option<Vec<Found>> {
    let text = crate::plain::without_mark(text);
    let parsed = jsonc_parser::parse_to_ast(text, &Default::default(), &Default::default()).ok()?;
    let Some(ast::Value::Object(top)) = parsed.value else {
        return None;
    };
    let paths = top
        .get_object("compilerOptions")
        .and_then(|options| options.get_object("paths"));
    let entries = paths.iter().flat_map(|paths| &paths.properties);
    let mut found = Vec::new();
    for entry in entries {
        let ast::Value::Array(targets) = &entry.value else {
            continue;
        };
        for target in &targets.elements {
            if let ast::Value::StringLit(word) = target
                && word.value.ends_with(LIVE)
            {
                found.push(Found {
                    file: path.to_owned(),
                    line: line_at(text, target.range().start),
                    alias: entry.name.as_str().to_owned(),
                    target: word.value.to_string(),
                });
            }
        }
    }
    Some(found)
}
