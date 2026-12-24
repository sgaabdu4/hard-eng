use crate::git::Edit;
use crate::verify::is_test_file;
use std::collections::BTreeSet;

const MOST_FILES: usize = 3;
const MOST_LINES: usize = 20;
/// A file of another kind, such as settings, a lock file or a script, always gets a review.
const SOURCES: &str = "c cc cjs cpp cs css dart go h html java js jsx kt less md mjs php py rb rs scss \
    svelte swift ts tsx vue";
const PROTECTED_FOLDERS: &str = "ci drizzle environments migrations scripts";
const PROTECTED_NAMES: &str = "build.rs gruntfile.js gulpfile.js schema.rb setup.py";
/// Markdown that agents or the program itself read as instructions.
const INSTRUCTIONS: &str =
    "agents.md agents.override.md claude.local.md claude.md design.md gemini.md skill.md";
const INSTRUCTION_FOLDERS: &str = "agents commands instructions prompts rules skills steering text";
const TEST_FOLDERS: &str = "__fixtures__ __snapshots__ __tests__ cypress e2e fixtures integration_test spec \
    test testdata tests";

fn holds(list: &str, name: &str) -> bool {
    list.split(' ').any(|one| one == name)
}

fn is_protected(path: &str) -> bool {
    let path = path.to_lowercase();
    let mut parts: Vec<&str> = path.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    let kind = name.rsplit_once('.').map_or("", |(_, kind)| kind);
    let has = |list| parts.iter().any(|folder| holds(list, folder));
    !holds(SOURCES, kind)
        || path.split('/').any(|part| part.starts_with('.'))
        || name.contains(".config.")
        || holds(PROTECTED_NAMES, name)
        || has(PROTECTED_FOLDERS)
        || kind == "md" && (holds(INSTRUCTIONS, name) || has(INSTRUCTION_FOLDERS))
}

fn is_test(path: &str) -> bool {
    let own = path.rsplit('/').next().unwrap_or_default();
    let own = own.rsplit_once('.').map_or(own, |(stem, _)| stem);
    let lower = path.to_lowercase();
    let mut parts: Vec<&str> = lower.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let ends = ["_test", "_spec", ".cy"];
    is_test_file(&lower)
        || ends.iter().any(|end| stem.ends_with(end))
        || own.ends_with("Test")
        || own.ends_with("Tests")
        || stem.starts_with("test_")
        || stem == "conftest"
        || stem == "spec_helper"
        || parts
            .iter()
            .any(|folder| holds(TEST_FOLDERS, folder) || folder.ends_with(".tests"))
}

/// A site can be built from the Markdown inside a package.
fn is_document(edit: &Edit, packages: &BTreeSet<String>) -> bool {
    let is_inside = |folder: &String| {
        edit.path
            .strip_prefix(folder.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    };
    edit.is_plain
        && edit.path.to_lowercase().ends_with(".md")
        && !is_protected(&edit.path)
        && !packages.iter().any(is_inside)
}

/// Why a change needs no review, or none for a change that needs one. `packages` are the folders below the top that hold a package.
pub fn small(edits: &[Edit], packages: &BTreeSet<String>) -> Option<String> {
    if edits.is_empty() {
        return Some("no changed file".into());
    }
    if edits.iter().all(|edit| is_document(edit, packages)) {
        return Some("a change of documents only".into());
    }
    let mut lines = 0;
    for edit in edits {
        let (added, removed) = edit.lines?;
        let is_smaller_test = removed > 0 && is_test(&edit.path);
        if !edit.is_edit || !edit.is_plain || is_protected(&edit.path) || is_smaller_test {
            return None;
        }
        lines += added + removed;
    }
    let is_small = edits.len() <= MOST_FILES && lines <= MOST_LINES;
    is_small.then(|| format!("a small change ({} files, {lines} lines)", edits.len()))
}
