use crate::git::{self, Edit, GitError};
use std::collections::BTreeSet;
use std::path::Path;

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
/// A path with one of these words between its signs or capitals is a test.
const TEST_WORDS: &str = "acceptance conftest cy cypress e2e fixtures integration mocks playwright snap \
    snapshots spec specs test testdata testing tests unit";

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
    let mut words = String::new();
    let mut is_after_small = false;
    for c in path.chars() {
        if c.is_uppercase() && is_after_small {
            words.push(' ');
        }
        is_after_small = c.is_lowercase() || c.is_ascii_digit();
        words.push(if c.is_alphanumeric() { c } else { ' ' });
    }
    let mut words = words.split(' ');
    words.any(|word| word == "IT" || holds(TEST_WORDS, &word.to_lowercase()))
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

/// The folders below the top that hold a package at `head`.
pub(crate) fn package_folders(root: &Path, head: &str) -> Result<BTreeSet<String>, GitError> {
    let top = git::repository(root)?;
    Ok(git::files_at(&top, head, ".")?
        .iter()
        .filter_map(|file| file.strip_suffix("/package.json"))
        .map(|folder| git::plain_path(folder.as_bytes()))
        .collect())
}

/// Whether every file of a change is a text for people. A change with no file is none.
pub fn is_documents(edits: &[Edit], packages: &BTreeSet<String>) -> bool {
    !edits.is_empty() && edits.iter().all(|edit| is_document(edit, packages))
}

/// Why a change needs no review, or none for a change that needs one. `packages` are the folders below the top that hold a package.
pub fn small(edits: &[Edit], packages: &BTreeSet<String>) -> Option<String> {
    if edits.is_empty() {
        return Some("no changed file".into());
    }
    if is_documents(edits, packages) {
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
