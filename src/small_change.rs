use crate::git::{self, Edit, GitError};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MOST_FILES: usize = 3;
const MOST_LINES: usize = 20;
/// A file of another kind, such as settings, a lock file or a script, always gets a review.
const SOURCES: &str = "c cc cjs cpp cs css dart go h html java js jsx kt less md mjs php py rb rs scss \
    svelte swift ts tsx vue";
const MANIFESTS: &str = "package.json pubspec.yaml pyproject.toml setup.cfg setup.py";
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

/// The parts of a project whose Markdown can be more than a text for people.
#[derive(Debug, Default)]
pub struct Parts {
    /// The folders that hold a package. The top of the repository is the empty name.
    pub packages: BTreeSet<String>,
    /// The Markdown that an instruction file takes in with `@path`.
    pub taken_in: BTreeSet<String>,
}

fn is_markdown(path: &str) -> bool {
    path.to_lowercase().ends_with(".md")
}

/// A site can be built from the Markdown inside a package, and a program can load it.
fn is_document(edit: &Edit, parts: &Parts) -> bool {
    let is_inside = |folder: &String| {
        if folder.is_empty() {
            return edit.path.contains('/') && !edit.path.starts_with("docs/");
        }
        edit.path
            .strip_prefix(folder.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    };
    edit.is_plain
        && is_markdown(&edit.path)
        && !is_protected(&edit.path)
        && !parts.packages.iter().any(is_inside)
        && !parts.taken_in.contains(&edit.path)
}

/// The parts of the project at `head` that tell whether these edits are documents.
pub(crate) fn parts(root: &Path, head: &str, edits: &[Edit]) -> Result<Parts, GitError> {
    // One file of another kind already makes it no change of documents.
    if !edits.iter().all(|edit| is_markdown(&edit.path)) {
        return Ok(Parts::default());
    }
    let top = git::repository(root)?;
    let files = git::files_at(&top, head, ".")?;
    let mut packages = BTreeSet::new();
    for file in &files {
        let (folder, name) = file.rsplit_once('/').unwrap_or(("", file));
        if holds(MANIFESTS, name) && (!folder.is_empty() || is_package(&top, head, name)?) {
            packages.insert(git::plain_path(folder.as_bytes()));
        }
    }
    let mut links: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, line) in git::markdown_lines_with(&top, head, "@")? {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let named = line.split(|c: char| c.is_whitespace() || "`'\"()[]<>,;".contains(c));
        let named = named.filter_map(|word| word.strip_prefix('@'));
        let named = named.filter_map(|name| joined(folder, name.trim_end_matches(['.', ':'])));
        links.entry(path.clone()).or_default().extend(named);
    }
    let mut taken_in = BTreeSet::new();
    let is_instruction = |path: &&String| is_protected(path);
    let mut open: Vec<String> = links.keys().filter(is_instruction).cloned().collect();
    while let Some(path) = open.pop() {
        for name in links.remove(&path).unwrap_or_default() {
            open.push(name.clone());
            taken_in.insert(name);
        }
    }
    Ok(Parts { packages, taken_in })
}

/// Whether a manifest at the top is that of a package, not that of a workspace or of settings for tools.
fn is_package(top: &Path, head: &str, name: &str) -> Result<bool, GitError> {
    let text = git::file_at(top, head, name)?.unwrap_or_default();
    let Ok(text) = String::from_utf8(text) else {
        return Ok(true);
    };
    let has_line = |start: &str| text.lines().any(|line| line.starts_with(start));
    Ok(match name {
        // A text that is no JSON object can be of a package.
        "package.json" => serde_json::from_str::<serde_json::Value>(&text)
            .map_or(true, |manifest| manifest.get("workspaces").is_none()),
        "pubspec.yaml" => !has_line("workspace:"),
        "pyproject.toml" => has_line("[project]") || has_line("[tool.poetry]"),
        "setup.cfg" => has_line("[metadata]"),
        _ => true,
    })
}

/// The path from the top of the repository, or none for a path that leaves it.
fn joined(folder: &str, name: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let name = name.split('#').next()?;
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Whether every file of a change is a text for people. A change with no file is none.
pub fn is_documents(edits: &[Edit], parts: &Parts) -> bool {
    !edits.is_empty() && edits.iter().all(|edit| is_document(edit, parts))
}

/// Why a change needs no review, or none for a change that needs one.
pub fn small(edits: &[Edit], parts: &Parts) -> Option<String> {
    if edits.is_empty() {
        return Some("no changed file".into());
    }
    if is_documents(edits, parts) {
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
