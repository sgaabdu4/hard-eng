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
const INSTRUCTIONS: &str = "agent.md agents.local.md agents.md agents.override.md claude.local.md claude.md conventions.md \
    crush.md design.md gemini.md qwen.md skill.md warp.md";
/// Claude and Gemini take in the file after `@`, and Cursor also the one after `mdc:`.
const NAMED_AFTER: [&str; 2] = ["@", "mdc:"];
/// A link can point below itself. Linux follows as many links of one name.
const LINK_STEPS: usize = 40;
const INSTRUCTION_FOLDERS: &str = "agents commands instructions prompts rules skills steering text";
const PLANNED_FOLDERS: &str = "drizzle environments migrations";
const PLANNED_NAMES: &str = "package.json pubspec.yaml pyproject.toml go.mod go.sum package-lock.json \
    pnpm-lock.yaml deno.json deno.jsonc hard-eng.json schema.prisma schema.rb appwrite.json \
    appwrite.config.json .gitlab-ci.yml";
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

pub(crate) fn is_test(path: &str) -> bool {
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

/// Code of the product: no test, no settings and no text.
pub(crate) fn is_code(path: &str) -> bool {
    let path_in_small = path.to_lowercase();
    let name = path_in_small.rsplit('/').next().unwrap_or_default();
    let kind = name.rsplit_once('.').map_or("", |(_, kind)| kind);
    kind != "md" && holds(SOURCES, kind) && !is_test(path)
}

/// The parts of a project whose Markdown can be more than a text for people.
#[derive(Debug, Default)]
pub struct Parts {
    /// The folders that hold a package. The top of the repository is the empty name.
    pub packages: BTreeSet<String>,
    /// The files and folders that an instruction file takes in, in small letters.
    pub taken_in: BTreeSet<String>,
}

impl Parts {
    fn takes_in(&self, path: &str) -> bool {
        let path = path.to_lowercase();
        self.taken_in.iter().any(|one| is_at_or_below(&path, one))
    }
}

/// Markdown that neither an agent nor a program takes as instructions, by its name and its folders.
pub(crate) fn is_text_for_people(path: &str) -> bool {
    is_markdown(path) && !is_protected(path)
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
        && !parts.takes_in(&edit.path)
}

/// The parts of the project at `head` that tell whether these edits are documents.
pub(crate) fn parts(root: &Path, head: &str, edits: &[Edit]) -> Result<Parts, GitError> {
    if !edits.iter().any(|edit| is_markdown(&edit.path)) {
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
    let taken_in = taken_in(&top, head)?;
    Ok(Parts { packages, taken_in })
}

/// What the files with instructions at `head` take in: by a name in their text, or as the target of a link.
/// Names are in small letters, because a Mac finds a file in either case.
fn taken_in(top: &Path, head: &str) -> Result<BTreeSet<String>, GitError> {
    let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, line) in git::text_lines_with(top, head, &NAMED_AFTER)? {
        let names = texts.entry(path.to_lowercase()).or_default();
        names.extend(named(&line));
    }
    let lower = |path: &[u8]| git::plain_path(path).to_lowercase();
    let links = git::link_targets(top, head)?.into_iter();
    let links: BTreeMap<String, String> = links
        .map(|(link, target)| (lower(link.as_bytes()), lower(&target)))
        .collect();
    // Each file with instructions, and the folder that its names start from.
    let is_read = |path: &&String| is_protected(path);
    let mut open: Vec<(String, String)> = texts
        .keys()
        .filter(is_read)
        .map(|path| (path.clone(), folder_of(path)))
        .collect();
    let instructed = links.keys().filter(|link| is_instruction(link));
    let mut found: Vec<(String, String, usize)> = instructed
        .map(|link| (link.clone(), folder_of(link), 0))
        .collect();
    let (mut taken, mut seen) = (BTreeSet::new(), BTreeSet::new());
    loop {
        while let Some((name, folder, steps)) = found.pop() {
            if !seen.insert((name.clone(), folder.clone())) {
                continue;
            }
            // Each folder of the name can be a link too.
            let place = links.iter().find(|(link, _)| is_at_or_below(&name, link));
            if let Some((link, target)) = place.filter(|_| steps < LINK_STEPS) {
                let rest = name.get(link.len()..).unwrap_or_default();
                if let Some(real) = joined(&folder_of(link), &format!("{target}{rest}")) {
                    found.push((real, folder.clone(), steps + 1));
                }
            }
            for path in texts.keys().filter(|path| is_at_or_below(path, &name)) {
                open.extend([
                    (path.clone(), folder_of(path)),
                    (path.clone(), folder.clone()),
                ]);
            }
            taken.insert(name);
        }
        let Some((path, folder)) = open.pop() else {
            break;
        };
        // Claude reads a name from the folder of the file, and Cursor and Gemini read it from the top.
        for name in texts.get(&path).into_iter().flatten() {
            let places = [folder.as_str(), ""].into_iter();
            let names = places.filter_map(|from| joined(from, name));
            found.extend(names.map(|name| (name, folder.clone(), 0)));
        }
    }
    // A name without a path is the top itself.
    taken.remove("");
    Ok(taken)
}

fn folder_of(path: &str) -> String {
    path.rsplit_once('/')
        .map_or("", |(folder, _)| folder)
        .to_owned()
}

fn is_at_or_below(path: &str, place: &str) -> bool {
    path.strip_prefix(place)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A link with such a name, or in such a folder, gives an agent its target as instructions.
fn is_instruction(path: &str) -> bool {
    path.split('/').any(|part| {
        part.starts_with('.') || holds(INSTRUCTIONS, part) || holds(INSTRUCTION_FOLDERS, part)
    })
}

/// The file names that a line takes in, in the form of plain paths.
fn named(line: &str) -> Vec<String> {
    const SPACE: char = '\u{0}';
    let line = line.replace("\\ ", &SPACE.to_string());
    let is_end = |c: char| c.is_whitespace() || "`'\"()[]<>{},;|".contains(c);
    let starts = NAMED_AFTER
        .iter()
        .flat_map(|mark| line.match_indices(mark).map(|(at, mark)| at + mark.len()));
    let mut names = Vec::new();
    for start in starts {
        let rest = line.get(start..).unwrap_or_default();
        let name = match rest.strip_prefix(['"', '{']) {
            Some(quoted) => quoted.split(['"', '}']).next(),
            None => rest.split(is_end).next(),
        };
        let name = name.unwrap_or_default().replace(SPACE, " ");
        let name = name.split('#').next().unwrap_or_default();
        let name = name.trim().trim_end_matches(['.', ':', '*', '_', '!', '?']);
        if !name.is_empty() {
            names.push(git::plain_path(name.as_bytes()).to_lowercase());
        }
    }
    names
}

/// Whether a manifest at the top is that of a package, not that of a workspace or of settings for tools.
fn is_package(top: &Path, head: &str, name: &str) -> Result<bool, GitError> {
    let text = git::file_at(top, head, name)?.unwrap_or_default();
    let Ok(text) = String::from_utf8(text) else {
        return Ok(true);
    };
    let has_line = |start: &str| text.lines().any(|line| line.starts_with(start));
    let has_table = |path: &[&str]| {
        let mut at = text.parse::<toml::Table>().ok().map(toml::Value::Table);
        for name in path {
            at = at.and_then(|table| table.get(name).cloned());
        }
        at.is_some()
    };
    let is_toml = text.parse::<toml::Table>().is_ok();
    Ok(match name {
        // A text that is no JSON object can be of a package.
        "package.json" => serde_json::from_str::<serde_json::Value>(&text)
            .map_or(true, |manifest| manifest.get("workspaces").is_none()),
        "pubspec.yaml" => !has_line("workspace:"),
        "pyproject.toml" => !is_toml || has_table(&["project"]) || has_table(&["tool", "poetry"]),
        "setup.cfg" => has_line("[metadata]"),
        _ => true,
    })
}

/// The path from the top of the repository, or none for a path that leaves it.
fn joined(folder: &str, name: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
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

fn is_guarded(edit: &Edit, parts: &Parts) -> bool {
    is_protected(&edit.path) || parts.takes_in(&edit.path)
}

/// Files that build, run or steer more than their own lines show: one line of them needs a plan.
/// Another settings file or script counts with its lines, although it always gets a review.
fn needs_plan_alone(edit: &Edit, parts: &Parts) -> bool {
    let path = edit.path.to_lowercase();
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
    let kind = name.rsplit_once('.').map_or("", |(_, kind)| kind);
    let mut folders = folder.split('/');
    let has_folder = folders.any(|one| one.starts_with('.') || holds(PLANNED_FOLDERS, one));
    let is_supabase = folder == "supabase" || folder.ends_with("/supabase");
    let is_requirements = name.starts_with("requirements") && kind == "txt";
    has_folder
        || is_requirements
        || is_supabase && matches!(name, "config.toml" | "config.jsonc")
        || matches!(kind, "sql" | "lock" | "lockb")
        || holds(PLANNED_NAMES, name)
        || kind == "md" && is_protected(&edit.path)
        || parts.takes_in(&edit.path)
}

/// Nothing for a change that is small beside its documents and its new test lines, or else what makes it big.
pub(crate) fn small_beside_tests(edits: &[Edit], parts: &Parts) -> Result<(), String> {
    let (mut files, mut lines) = (0, 0);
    for edit in edits.iter().filter(|edit| !is_document(edit, parts)) {
        let path = git::shown(Path::new(&edit.path));
        let Some((added, removed)) = edit.lines.filter(|_| edit.is_plain) else {
            return Err(format!("it changes {path}, which is not a text file"));
        };
        if needs_plan_alone(edit, parts) {
            return Err(format!(
                "it changes {path}, which can change more than its own lines"
            ));
        }
        if is_test(&edit.path) && removed == 0 {
            continue;
        }
        if !edit.is_edit {
            return Err(format!("it adds, deletes or renames {path}"));
        }
        if is_test(&edit.path) && removed > added {
            return Err(format!("it makes the test file {path} shorter"));
        }
        files += 1;
        lines += added + removed;
    }
    if files > MOST_FILES || lines > MOST_LINES {
        return Err(format!("it changes {files} files and {lines} lines"));
    }
    Ok(())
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
        if !edit.is_edit || !edit.is_plain || is_guarded(edit, parts) || is_smaller_test {
            return None;
        }
        lines += added + removed;
    }
    let is_small = edits.len() <= MOST_FILES && lines <= MOST_LINES;
    is_small.then(|| format!("a small change ({} files, {lines} lines)", edits.len()))
}
