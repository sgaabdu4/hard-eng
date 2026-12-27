//! What a change takes away from the checks themselves: the hooks of Hard Eng, its block for agents and the stricter type settings of the project.

use crate::git::{self, Change};
use crate::work::Loaded;
use crate::{install, plain, tsc, unjudged};
use serde_json::Value;
use std::collections::BTreeSet;

const PROGRAM: &str = "hard-eng";
const HOOKS_OFF: &str = "disableAllHooks";
/// Settings that the types job does not set itself, with the value that asks for more.
const STRICTER: [(&str, bool); 8] = [
    ("allowUnreachableCode", false),
    ("allowUnusedLabels", false),
    ("exactOptionalPropertyTypes", true),
    ("noFallthroughCasesInSwitch", true),
    ("noImplicitOverride", true),
    ("noImplicitReturns", true),
    ("noPropertyAccessFromIndexSignature", true),
    ("noUncheckedIndexedAccess", true),
];

/// The names of the events with a hook that starts the program.
fn events(value: &Value, found: &mut BTreeSet<String>) {
    for (name, one) in value.as_object().into_iter().flatten() {
        if one.is_array() && one.to_string().contains(PROGRAM) {
            found.insert(name.clone());
        }
        events(one, found);
    }
}

/// The folder that a file speaks for. The files of the hooks have a folder of their own in it.
fn project_of(path: &str) -> &str {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let is_hook =
        path.ends_with("pre-push") || install::HOOK_FILES.iter().any(|file| path.ends_with(file));
    if let Some(project) = path.strip_suffix(install::CODEX_RULES) {
        project.trim_end_matches('/')
    } else if is_hook {
        folder.rsplit_once('/').map_or("", |(above, _)| above)
    } else {
        folder
    }
}

/// `None`: the change leaves the file at least as it was for Hard Eng.
fn lost_in(path: &str, old: &str, new: &str) -> Option<String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if install::HOOK_FILES.iter().any(|file| path.ends_with(file)) {
        let read = |text: &str| plain::object(text).map(Value::Object).unwrap_or_default();
        let (old, new) = (read(old), read(new));
        let (mut before, mut after) = (BTreeSet::new(), BTreeSet::new());
        events(&old, &mut before);
        events(&new, &mut after);
        let gone: Vec<&str> = before.difference(&after).map(String::as_str).collect();
        if !gone.is_empty() {
            return Some(format!("the hooks of Hard Eng for {}", gone.join(", ")));
        }
        let is_off = |value: &Value| value[HOOKS_OFF] == true;
        let is_new = is_off(&new) && !is_off(&old) && !before.is_empty();
        return is_new.then(|| format!("each hook, by {HOOKS_OFF}"));
    }
    if path.ends_with(install::CODEX_RULES) {
        let is_own =
            |text: &str| install::text_of(install::CODEX_RULES, Some(text), None).is_some();
        let is_gone = !old.trim().is_empty() && is_own(old) && {
            let rules = |text: &str| text.matches("prefix_rule(").count();
            !is_own(new) || rules(new) < rules(old)
        };
        return is_gone.then(|| "rules of Hard Eng for Codex".to_owned());
    }
    let is_lost = |mark: &str| old.contains(mark) && !new.contains(mark);
    match name {
        "pre-push" | "lefthook.yml" if is_lost(PROGRAM) => {
            Some("the push hook of Hard Eng".to_owned())
        }
        "AGENTS.md" if is_lost(install::START) => Some("the block of Hard Eng".to_owned()),
        _ => None,
    }
}

fn stricter(text: &str) -> BTreeSet<&'static str> {
    let settings = plain::object(text).map(Value::Object).unwrap_or_default();
    let is_on = |(name, on): &(&'static str, bool)| settings["compilerOptions"][*name] == *on;
    let found = STRICTER.into_iter().filter(is_on);
    found.map(|(name, _)| name).collect()
}

pub(crate) fn lines(loaded: &Loaded) -> Vec<String> {
    let is_read = |change: &&Change| {
        let name = change.path.rsplit('/').next().unwrap_or(&change.path);
        tsc::is_settings(name)
            || ["pre-push", "lefthook.yml", "AGENTS.md"].contains(&name)
            || install::HOOK_FILES
                .iter()
                .chain(&[install::CODEX_RULES])
                .any(|file| change.path.ends_with(file))
    };
    let mut lines = Vec::new();
    let (mut before, mut after) = (Vec::new(), BTreeSet::new());
    for change in loaded.changes.iter().filter(is_read) {
        let path = change.path.as_str();
        let new = loaded.text(path).unwrap_or_default();
        let old = git::file_at(&loaded.root, &loaded.base, path).unwrap_or_default();
        let old = old
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .unwrap_or_default();
        let folder = project_of(path);
        let is_left = |file: &String| {
            file.strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/'))
        };
        if change.deleted && !folder.is_empty() && !loaded.listed.iter().any(is_left) {
            continue;
        }
        if tsc::is_settings(path) {
            after.extend(stricter(&new));
            before.push((path, stricter(&old)));
        } else if let Some(lost) = lost_in(path, &old, &new) {
            lines.push(told(path, &lost));
        }
    }
    for (path, held) in before {
        // A setting can move into another file of the same change.
        let gone: Vec<&str> = held.difference(&after).copied().collect();
        if !gone.is_empty() {
            let what = format!("the stricter setting {}", gone.join(", "));
            lines.push(told(path, &what));
        }
    }
    lines
}

fn told(path: &str, what: &str) -> String {
    let path = plain::one_line(path);
    let (start, job) = (unjudged::START, unjudged::NO_JOB);
    format!("{start}{job}: the change takes out of {path}: {what}")
}
