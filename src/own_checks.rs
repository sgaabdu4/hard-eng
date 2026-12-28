//! If a change brings a check that neither the program nor the list `own_checks` of the project knows.

mod agents;
mod lists;

use crate::deploy_change::pipelines;
use crate::deploy_start::own::{self, Own, Parsed, Place};
use crate::deploy_start::{Project as Pipelines, line_of};
use crate::git::{self, Change, GitError};
use crate::guard;
use crate::project::{self, OwnCheck};
use crate::work::CheckError;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub(crate) const UNKNOWN: &str = "own-check-unknown";
pub(crate) const REPEATS: &str = "own-check-repeats";
pub(crate) const GONE: &str = "own-check-gone";
pub(crate) const LIMIT: &str = "own-check-limit";
pub(crate) const RULES: [&str; 4] = [GONE, LIMIT, REPEATS, UNKNOWN];

const WORKFLOWS: &str = ".github/workflows/";
const ACTIONS: &str = ".github/actions/";
const HOOK_FOLDERS: [&str; 2] = [".githooks", ".husky"];
/// The hooks that can stop a commit or a push.
const HOOKS: [&str; 6] = [
    "commit-msg",
    "pre-commit",
    "pre-merge-commit",
    "pre-push",
    "pre-rebase",
    "prepare-commit-msg",
];
const HOOK_LISTS: [&str; 8] = [
    ".config/lefthook.yml",
    ".lefthook.yaml",
    ".lefthook.yml",
    ".overcommit.yml",
    ".pre-commit-config.yaml",
    "lefthook.json",
    "lefthook.yaml",
    "lefthook.yml",
];
/// What a hook runs beside the program that is no check.
const PLAIN: [&str; 27] = [
    ".", ":", "[", "[[", "cat", "cd", "command", "dirname", "echo", "env", "exec", "exit",
    "export", "false", "mktemp", "nice", "nohup", "printf", "pwd", "read", "rm", "set", "shift",
    "test", "timeout", "true", "unset",
];
/// The start and the mark of the line that the program writes into a push hook.
const WRITTEN: (&str, &str) = ("hard_eng=", "# hard-eng pre-push");
/// A limit above this many times the listed minutes says that the list is wrong, but a short job may have the smallest limit.
const TIMES: u64 = 3;
const SMALLEST: u64 = 10;

type Read<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// The place in the file, the rule, and what a repeated program is called.
type Key = (String, String, &'static str, String);

pub(crate) struct Finding {
    pub(crate) file: String,
    pub(crate) line: u32,
    pub(crate) rule: &'static str,
    pub(crate) said: String,
}

struct Told {
    line: u32,
    body: String,
    said: String,
}

/// If the words start the program, also through Python as its old version does.
fn is_program(words: &[String]) -> bool {
    let names = ["$hard_eng", "hard-eng", "hard-eng.py", "hard_eng"];
    let name = |word: &String| word.rsplit('/').next().unwrap_or(word).to_owned();
    let is_starter = |word: &&String| ["npx", "--no-install", "--no"].contains(&word.as_str());
    let mut words = words.iter().skip_while(is_starter).map(name);
    let first = words.next().unwrap_or_default();
    let second = words.next().unwrap_or_default();
    names.contains(&&*first) || first.starts_with("python") && names.contains(&&*second)
}

fn is_plain(words: &[String]) -> bool {
    let [first, rest @ ..] = words else {
        return true;
    };
    let is_husky = |word: &String| word.ends_with("husky.sh");
    match first.as_str() {
        "." => rest.iter().all(is_husky),
        "git" => rest.first().is_some_and(|word| word == "rev-parse"),
        first => {
            let is_set = first.split_once('=').is_some_and(|(name, _)| {
                name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
            PLAIN.contains(&first) || is_set
        }
    }
}

/// If a text for the shell runs only the program, and what a shell needs around it.
fn is_ours(text: &str) -> bool {
    let is_written = |line: &&str| line.starts_with(WRITTEN.0) && line.contains(WRITTEN.1);
    let left = text.lines().map(str::trim);
    let left: Vec<&str> = left
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !is_written(line))
        .collect();
    let programs = guard::programs(&left.join("\n"));
    left.is_empty()
        || !programs.is_empty()
            && programs
                .iter()
                .all(|words| is_program(words) || is_plain(words))
}

fn is_hook(path: &str) -> bool {
    let name = |folder: &&str| Some(path.strip_prefix(*folder)?.strip_prefix('/')?.to_owned());
    let in_folder = HOOK_FOLDERS.iter().find_map(name);
    in_folder.is_some_and(|name| HOOKS.contains(&&*name)) || HOOK_LISTS.contains(&path)
}

pub(crate) fn is_read(path: &str) -> bool {
    path == project::FILE
        || path.starts_with(WORKFLOWS)
        || is_hook(path)
        || agents::FILES.iter().any(|(file, _)| *file == path)
}

/// If a change of this file can change what is judged: the workflows, the hooks and what they start.
fn can_reach(root: &Path, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    is_read(path)
        || path.starts_with(ACTIONS)
        || ["action.yml", "action.yaml", "package.json"].contains(&name)
        || git::project_text(root, path).is_some_and(|text| own::may_tell(path, &text))
}

pub(crate) fn reads(changes: &[Change]) -> bool {
    changes.iter().any(|change| is_read(&change.path))
}

fn hook_files(root: &Path) -> Vec<String> {
    let folders = HOOK_FOLDERS.iter().flat_map(|folder| {
        let files = fs::read_dir(root.join(folder)).into_iter().flatten();
        files.filter_map(move |entry| {
            Some(format!("{folder}/{}", entry.ok()?.file_name().to_str()?))
        })
    });
    let lists = HOOK_LISTS.iter().map(|path| (*path).to_owned());
    folders.chain(lists).filter(|path| is_hook(path)).collect()
}

/// The hooks that the program did not write, by the name that the list gives them.
fn hooks(files: &[String], read: &Read<'_>) -> BTreeSet<Place> {
    let mut found = BTreeSet::new();
    for path in files.iter().filter(|path| is_hook(path)) {
        let Some(text) = read(path) else { continue };
        let is_own = match HOOK_LISTS.contains(&path.as_str()) {
            true => lists::is_our_list(path, &text),
            false => is_ours(&text),
        };
        if !is_own {
            found.insert((path.clone(), String::new()));
        }
    }
    for (path, stops) in agents::FILES {
        let all = read(path).map(|text| agents::commands(path, stops, &text));
        let own = all.into_iter().flatten().filter(|one| !is_ours(one));
        found.extend(own.map(|command| (path.to_owned(), command)));
    }
    found
}

fn name(place: &Place) -> String {
    let (file, job) = place;
    if job.is_empty() {
        file.clone()
    } else {
        format!("{file}#{job}")
    }
}

/// What is wrong with the checks at one state of the project, old or new.
fn judged(files: &[String], read: &Read<'_>, parsed: &mut Parsed) -> BTreeMap<Key, Told> {
    let texts: BTreeMap<String, String> = files
        .iter()
        .filter(|path| path.starts_with(WORKFLOWS))
        .filter_map(|path| Some((path.clone(), read(path)?)))
        .collect();
    let settings = read(project::FILE);
    let base = settings.as_deref().and_then(project::named_base);
    let pipelines = Pipelines {
        texts: &texts,
        base_branch: base.as_deref(),
    };
    let mut all = own::jobs(&pipelines, read, parsed);
    for hook in hooks(files, read) {
        let own = Own {
            is_waited_for: true,
            ..Own::default()
        };
        all.insert(hook, own);
    }
    let listed = settings.as_deref().map(project::own_checks);
    let listed = listed.unwrap_or_default();
    let entry = |place: &Place| listed.iter().find(|one| one.check == name(place));
    let mut found = BTreeMap::new();
    for (place, own) in &all {
        let (file, job) = place;
        let line = texts.get(file).map_or(1, |text| line_of(text, job, file));
        let mut tell = |rule, more: &str, said| {
            let key = (file.clone(), job.clone(), rule, more.to_owned());
            let body = own.body.clone();
            found.insert(key, Told { line, body, said });
        };
        let shown = name(place);
        if let Some(entry) = entry(place) {
            if let Some(said) = far(entry, own, texts.contains_key(file)) {
                tell(LIMIT, "", said);
            }
            continue;
        }
        for program in &own.repeats {
            let other = match own::is_done_by_another(program) {
                true => ", and the program does the same work with its own tool",
                false => "",
            };
            tell(
                REPEATS,
                program,
                format!("`{shown}` runs `{program}`{other}"),
            );
        }
        if own.is_waited_for {
            tell(UNKNOWN, "", format!("`{shown}` is new"));
        }
    }
    let names: BTreeSet<String> = all.keys().map(name).collect();
    for one in listed.iter().filter(|one| !names.contains(&one.check)) {
        let key = (
            project::FILE.to_owned(),
            one.check.clone(),
            GONE,
            String::new(),
        );
        let said = format!("`{}` is listed and is not there", one.check);
        let body = String::new();
        let line = 1;
        found.insert(key, Told { line, body, said });
    }
    found
}

fn far(entry: &OwnCheck, own: &Own, is_job: bool) -> Option<String> {
    let most = SMALLEST.max(entry.minutes.saturating_mul(TIMES));
    let (check, listed) = (&entry.check, entry.minutes);
    match own.minutes {
        _ if !is_job || own.is_limited_elsewhere => None,
        None => Some(format!("`{check}` has no `timeout-minutes`")),
        Some(limit) => (limit > most)
            .then(|| format!("`{check}` can take {limit} minutes, and the list says {listed}")),
    }
}

/// If a check only has another name or place than before. Its old place must be gone, or hold something else.
fn is_moved((old, was): (&Key, &Told), (key, told): (&Key, &Told), is_gone: bool) -> bool {
    let name = |file: &str| {
        let name = file.rsplit('/').next().unwrap_or(file);
        let name = name.trim_start_matches('.');
        name.split('.').next().unwrap_or(name).to_owned()
    };
    let is_same = if key.1.is_empty() {
        is_gone && old.1.is_empty() && name(&old.0) == name(&key.0)
    } else {
        (is_gone && old.1 == key.1) || (!told.body.is_empty() && was.body == told.body)
    };
    is_same && (old.2, &old.3) == (key.2, &key.3)
}

/// What this change brings. An old check is not told, because that line would come with each check for ever.
pub(crate) fn weigh(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<Finding>, CheckError> {
    if !changes.iter().any(|change| can_reach(root, &change.path)) {
        return Ok(Vec::new());
    }
    let mut parsed = Parsed::default();
    let seen = RefCell::new(BTreeSet::new());
    let now = |path: &str| {
        seen.borrow_mut().insert(path.to_owned());
        git::project_text(root, path)
    };
    let mut files = pipelines(root);
    files.extend(hook_files(root));
    let found = judged(&files, &now, &mut parsed);
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    let gone: Vec<&&str> = changed
        .iter()
        .filter(|path| path.starts_with(WORKFLOWS) || is_hook(path))
        .collect();
    let is_reached = changed.iter().any(|path| seen.borrow().contains(*path));
    if gone.is_empty() && !is_reached {
        return Ok(Vec::new());
    }
    let before_files: BTreeSet<String> = files
        .iter()
        .cloned()
        .chain(gone.into_iter().map(|path| (*path).to_owned()))
        .collect();
    let before_files: Vec<String> = before_files.into_iter().collect();
    let fault: RefCell<Option<GitError>> = RefCell::new(None);
    let kept: RefCell<BTreeMap<String, Option<String>>> = RefCell::new(BTreeMap::new());
    let before = |path: &str| {
        if !changed.contains(path) {
            return git::project_text(root, path);
        }
        if let Some(text) = kept.borrow().get(path) {
            return text.clone();
        }
        let text = match git::file_at(root, base, path) {
            Ok(text) => text.and_then(|text| String::from_utf8(text).ok()),
            Err(why) => {
                fault.borrow_mut().get_or_insert(why);
                None
            }
        };
        kept.borrow_mut().insert(path.to_owned(), text.clone());
        text
    };
    let was = judged(&before_files, &before, &mut parsed);
    if let Some(why) = fault.into_inner() {
        return Err(why.into());
    }
    let mut new = Vec::new();
    let mut left: Vec<(&Key, &Told)> = was
        .iter()
        .filter(|(key, was)| found.get(*key).is_none_or(|now| now.body != was.body))
        .collect();
    for (key, told) in &found {
        let moved = left
            .iter()
            .position(|(old, was)| is_moved((*old, *was), (key, told), !found.contains_key(*old)));
        let is_old = was.contains_key(key);
        if !is_old && let Some(at) = moved {
            left.remove(at);
        } else if !is_old {
            new.push(Finding {
                file: key.0.clone(),
                line: told.line,
                rule: key.2,
                said: told.said.clone(),
            });
        }
    }
    Ok(new)
}
