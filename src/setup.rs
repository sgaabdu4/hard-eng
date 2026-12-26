use crate::booking::Hashing;
use crate::bun_pin;
use crate::check::{self, Options};
use crate::git;
use crate::own_format::Split;
use crate::reformatted::{Texts, formatted};
use crate::report::Outcome;
use crate::whole::some;
use crate::work::{CheckError, Summary, TempFolder, io};
use crate::{jobs, tsc, unlisted, untrusted_types, work};
use jsonc_parser::cst::{CstInputValue, CstObject, CstRootNode};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const MESSAGE: &str = "chore: format all files and set the type settings (hard-eng setup)";
const NAMED: usize = 20;
const DART: &str = "hard-eng setup: there is nothing for setup to do in a Dart app, because it formats JavaScript and TypeScript files and sets their type settings. To judge the app, run hard-eng check --base <commit>.";

type Places = BTreeSet<(String, String)>;

/// The text of a file before and after setup. A file that setup writes first has no old text.
pub(crate) struct Change {
    pub old: Option<Vec<u8>>,
    pub new: Vec<u8>,
}

/// The merge button of the host, a phone and a push go around each hook of this machine.
const HOST_RULES: &str = "hard-eng setup: not checked here: if GitHub itself takes a request only with its checks passed. Next step: run `hard-eng branch-rules --repo <owner>/<name>`, which names each gap with the command that closes it.";

/// Formats every file and corrects the type settings in one commit, so that a first change is judged on its own work.
pub(crate) fn run(options: &Options) -> Result<Summary, CheckError> {
    let root = options.root.canonicalize().map_err(io)?;
    if git::is_project_file(&root, "pubspec.yaml") && !root.join("package.json").exists() {
        return Ok(Summary {
            passed: true,
            lines: vec![DART.into()],
        });
    }
    ready(&root)?;
    let mut lines = Vec::new();
    let mut changes = BTreeMap::new();
    bun_pin::repair(&root, &mut changes, &mut lines)?;
    untrusted_types::repair(&root, &mut changes, &mut lines)?;
    let before = types(options)?;
    for (file, keys) in before.iter().flat_map(wanted) {
        let old = git::read_project_file(&root, &file)
            .ok_or_else(|| CheckError(format!("{file} is no regular file of the project")))?;
        let held = changes.get(&file).map_or(&old, |change| &change.new);
        let new = std::str::from_utf8(held)
            .map_err(|_| "it is no UTF-8 text".to_owned())
            .and_then(|text| with_settings(text, &keys))
            .map_err(|why| CheckError(format!("{file} cannot be changed: {why}")))?
            .into_bytes();
        let keys: Vec<String> = keys
            .iter()
            .map(|(key, on)| format!("{key}: {on}"))
            .collect();
        lines.push(format!("{file}: {}", keys.join(", ")));
        let old = Some(old);
        changes.insert(file, Change { old, new });
    }
    if before
        .iter()
        .flatten()
        .any(|(_, why)| unlisted::can_repair(why))
    {
        unlisted::repair(options, &mut changes, &mut lines)?;
    }
    let sources: Vec<String> = git::tree_files(&root, "")?
        .into_iter()
        .filter(|file| work::is_own_source(&root, file))
        .collect();
    let split = Split::of(&root, git::EMPTY_TREE, &sources)?;
    let note = split.note();
    let texts: Texts = split
        .judged
        .into_iter()
        .filter_map(|file| Some((git::read_project_file(&root, &file)?, file)))
        .map(|(old, file)| (file, old))
        .collect();
    let (tidy, mut heard) = formatted(&options.tools.bun, &texts)?;
    let is_formatted = heard.is_empty();
    lines.append(&mut heard);
    lines.extend(note);
    let pairs = texts.into_iter().zip(tidy);
    changes.extend(pairs.filter(|((_, old), (_, new))| old != new).map(
        |((file, old), (_, new))| {
            let old = Some(old);
            (file, Change { old, new })
        },
    ));
    for file in only_line_ends(&root, &changes)? {
        changes.remove(&file);
    }
    if before.is_none() {
        lines.push("hard-eng setup: no type job applies to this project.".into());
    }
    if changes.is_empty() {
        lines.push("hard-eng setup: nothing to change, so there is no commit.".into());
    } else {
        put(&root, &changes)?;
        lines.push(format!(
            "hard-eng setup: {} in one commit.",
            counted(changes.len(), "file")
        ));
    }
    // With no change the types are as the first run of the job found them.
    let known = if changes.is_empty() { before } else { None };
    let judged = judged(options, &root, &changes, known, &mut lines);
    let (is_kept, is_done) = judged.unwrap_or_else(|error| {
        lines.push(format!(
            "The files are ready, but they were not judged after that: {error}"
        ));
        (false, false)
    });
    if root.join(".github").is_dir() {
        lines.push(HOST_RULES.into());
    }
    Ok(Summary {
        passed: is_formatted && is_kept && is_done,
        lines,
    })
}

/// The files whose new text HEAD holds already: Git writes CRLF into the checkout and LF into a commit.
fn only_line_ends(
    root: &Path,
    changes: &BTreeMap<String, Change>,
) -> Result<Vec<String>, CheckError> {
    let has_crlf = |text: &Vec<u8>| text.windows(2).any(|two| two == b"\r\n");
    let mut found = Vec::new();
    for (file, change) in changes {
        if change.old.as_ref().is_some_and(has_crlf)
            && git::file_at(root, "HEAD", file)?.as_ref() == Some(&change.new)
        {
            found.push(file.clone());
        }
    }
    Ok(found)
}

fn counted(count: usize, one: &str) -> String {
    some(u64::try_from(count).unwrap_or(u64::MAX), one)
}

/// Whether the hooks of the project kept the format, and whether no finding of the types is left.
fn judged(
    options: &Options,
    root: &Path,
    changes: &BTreeMap<String, Change>,
    known: Option<Places>,
    lines: &mut Vec<String>,
) -> Result<(bool, bool), CheckError> {
    let mut by_hook = Texts::new();
    for (file, change) in changes.iter().filter(|(file, _)| tsc::is_source(file)) {
        match git::file_at(root, "HEAD", file)? {
            Some(held) if held != change.new => {
                by_hook.insert(file.clone(), held);
            }
            _ => {}
        }
    }
    let (tidy, _) = formatted(&options.tools.bun, &by_hook)?;
    let untidy: Vec<&str> = by_hook
        .iter()
        .filter(|(file, held)| tidy.get(*file) != Some(*held))
        .map(|(file, _)| file.as_str())
        .collect();
    if !untidy.is_empty() {
        lines.push(format!(
            "a hook of the project gave {} another format: {}. check wants the format of hard-eng format, so change the hook first.",
            counted(untidy.len(), "file"),
            untidy.join(", ")
        ));
    }
    let left = match known {
        Some(left) => left,
        None => types(options)?.unwrap_or_default(),
    };
    if !left.is_empty() {
        lines.push(format!(
            "{} of js-types {} left. Each one stops the request that brings new type settings, so repair them first:",
            counted(left.len(), "finding"),
            if left.len() == 1 { "is" } else { "are" }
        ));
        let named = left.iter().take(NAMED);
        lines.extend(named.map(|(place, why)| format!("{place} {why}")));
        if left.len() > NAMED {
            lines.push("Run hard-eng whole to see all of them.".into());
        }
    }
    Ok((untidy.is_empty(), left.is_empty()))
}

/// Writes the files and makes the commit. When one of both fails, each file gets its old text back.
fn put(root: &Path, changes: &BTreeMap<String, Change>) -> Result<(), CheckError> {
    // A signal waits until the files are in a commit or as they were.
    let _hold = Hashing::begin().map_err(io)?;
    ready_for_commit(root)?;
    if let Some((file, _)) = changes
        .iter()
        .find(|(file, change)| !holds(root, file, change.old.as_deref()))
    {
        return Err(CheckError(format!(
            "{file} changed during the run, so setup wrote nothing. Next step: commit your work, then run hard-eng setup again."
        )));
    }
    let folder = TempFolder::create("hard-eng-setup")?;
    let list =
        |name: &str, is_wanted: fn(&Change) -> bool| -> Result<Option<PathBuf>, CheckError> {
            let wanted = changes.iter().filter(|(_, change)| is_wanted(change));
            let names: String = wanted.map(|(file, _)| format!("{file}\0")).collect();
            let path = folder.path().join(name);
            fs::write(&path, &names).map_err(io)?;
            Ok((!names.is_empty()).then_some(path))
        };
    let changed = list("changed", |change| change.old.is_some())?;
    let added = list("added", |change| change.old.is_none())?;
    let written = changes
        .iter()
        .try_for_each(|(file, change)| write(&root.join(file), change))
        .map_err(|error| error.to_string())
        .and_then(|()| {
            git::commit_files(root, MESSAGE, changed.as_deref(), added.as_deref())
                .map_err(|error| error.to_string())
        });
    let Err(why) = written else {
        return Ok(());
    };
    let mut kept: Vec<&str> = Vec::new();
    for (file, change) in changes {
        let is_back = holds(root, file, change.old.as_deref())
            || holds(root, file, Some(&change.new))
                && match &change.old {
                    Some(old) => fs::write(root.join(file), old).is_ok(),
                    None => fs::remove_file(root.join(file)).is_ok(),
                };
        if !is_back {
            kept.push(file);
        }
    }
    let list = folder.path().join("files");
    let names: String = changes.keys().map(|file| format!("{file}\0")).collect();
    fs::write(&list, names).map_err(io)?;
    let state = match (git::take_from_index(root, &list), kept.is_empty()) {
        (Err(error), _) => format!("The files are still in the index: {error}."),
        (Ok(()), true) => "Each file is as it was before.".to_owned(),
        (Ok(()), false) => format!(
            "Each file is as it was before, but not these, which someone changed after setup wrote them: {}.",
            kept.join(", ")
        ),
    };
    Err(CheckError(format!("setup made no commit: {why}. {state}")))
}

/// Whether the file has this text now, or with no text whether nothing is at its place.
fn holds(root: &Path, file: &str, text: Option<&[u8]>) -> bool {
    match text {
        Some(text) => git::read_project_file(root, file).is_some_and(|held| held == text),
        None => fs::symlink_metadata(root.join(file))
            .is_err_and(|error| error.kind() == ErrorKind::NotFound),
    }
}

fn write(path: &Path, change: &Change) -> std::io::Result<()> {
    if change.old.is_some() {
        return fs::write(path, &change.new);
    }
    let mut file = fs::File::create_new(path)?;
    file.write_all(&change.new)
}

/// The state of Git in which a commit holds nothing but the files that setup adds to it.
fn ready_for_commit(root: &Path) -> Result<(), CheckError> {
    let refuse = |why: &str| Err(CheckError(format!("{why} Then run hard-eng setup again.")));
    if let Some(work) = git::in_progress(root)? {
        return refuse(&format!(
            "{work} is in progress, and setup makes a commit of its own. Next step: finish or stop it."
        ));
    }
    let Some(on) = git::branch(root)? else {
        return refuse(
            "this checkout is on no branch, so the commit would be lost. Next step: make a branch.",
        );
    };
    match git::origin_default(root)? {
        Some(default) if default == on => {
            return refuse(
                "this is the default branch, and setup makes a commit. Next step: make a branch.",
            );
        }
        None if ["main", "master"].contains(&on.as_str()) => {
            return refuse(&format!(
                "the default branch of the project is not known, and this one is {on}. Next step: make a branch."
            ));
        }
        _ => {}
    }
    if !git::staged(root)?.is_empty() {
        return refuse("the index holds changes that are not in a commit. Next step: commit them.");
    }
    Ok(())
}

fn ready(root: &Path) -> Result<(), CheckError> {
    ready_for_commit(root)?;
    if !git::uncommitted(root)?.is_empty() {
        return Err(CheckError(
            "the project has changes that are not in a commit. Next step: commit them, then run hard-eng setup again.".into(),
        ));
    }
    Ok(())
}

/// The findings of the types job for all files, as place and reason, or `None` with no type job.
fn types(options: &Options) -> Result<Option<Places>, CheckError> {
    let Some(outcome) = check::types_alone(options)? else {
        return Ok(None);
    };
    match outcome {
        Outcome::Invalid(why) => Err(CheckError(format!("{}: {why}", jobs::TYPES))),
        Outcome::Pass => Ok(Some(Places::new())),
        Outcome::Findings { locations, .. } => Ok(Some(
            locations
                .into_iter()
                .map(|at| {
                    let place = at
                        .line
                        .map_or(at.file.clone(), |line| format!("{}:{line}", at.file));
                    (place, at.rule.unwrap_or_default())
                })
                .collect(),
        )),
    }
}

fn wanted(found: &Places) -> BTreeMap<String, Vec<(&'static str, bool)>> {
    let mut wanted: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (file, why) in found {
        if let Some(repair) = tsc::repair(why) {
            wanted.entry(file.clone()).or_default().push(repair);
        }
    }
    wanted
}

/// The own value of a file wins over each file that it extends, so only this file changes.
fn with_settings(text: &str, keys: &[(&'static str, bool)]) -> Result<String, String> {
    in_object(text, |object| set_flags(object, keys))
}

/// Changes a JSON file in place, so that its comments and layout stay.
pub(crate) fn in_object(
    text: &str,
    change: impl FnOnce(&CstObject) -> Result<(), String>,
) -> Result<String, String> {
    const MARK: &str = "\u{feff}";
    let (mark, text) = match text.strip_prefix(MARK) {
        Some(rest) => (MARK, rest),
        None => ("", text),
    };
    let root = CstRootNode::parse(text, &Default::default()).map_err(|error| error.to_string())?;
    let object = root.object_value().ok_or("it holds no object")?;
    change(&object)?;
    Ok(format!("{mark}{root}"))
}

fn set_flags(object: &CstObject, keys: &[(&'static str, bool)]) -> Result<(), String> {
    let compiler = object
        .object_value_or_create("compilerOptions")
        .ok_or("its compilerOptions is no object")?;
    for (key, on) in keys {
        match compiler.get(key) {
            Some(held) => held.set_value(CstInputValue::Bool(*on)),
            None => {
                compiler.append(key, CstInputValue::Bool(*on));
            }
        }
    }
    Ok(())
}

#[test]
fn the_commit_holds_only_the_files_of_setup_when_other_work_is_open() -> Result<(), CheckError> {
    let folder = TempFolder::create("setup-own-files")?;
    let root = folder.path().canonicalize().map_err(io)?;
    let run = |args: &[&str]| -> Result<String, CheckError> {
        let output = crate::work::tool_command(Path::new("git"), &root)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .output()
            .map_err(io)?;
        assert!(output.status.success(), "{args:?}: {output:?}");
        String::from_utf8(output.stdout).map_err(|error| CheckError(error.to_string()))
    };
    run(&["init", "-q", "-b", "prepare"])?;
    run(&["config", "user.name", "t"])?;
    run(&["config", "user.email", "t@t"])?;
    for file in ["a.ts", "notes.txt"] {
        fs::write(root.join(file), "old\n").map_err(io)?;
    }
    run(&["add", "a.ts", "notes.txt"])?;
    run(&["commit", "-q", "-m", "old"])?;
    for file in ["new.txt", "notes.txt"] {
        fs::write(root.join(file), "mine\n").map_err(io)?;
    }
    let change = Change {
        old: Some(b"old\n".to_vec()),
        new: b"new\n".to_vec(),
    };
    put(&root, &BTreeMap::from([("a.ts".to_owned(), change)]))?;
    assert_eq!(
        run(&["show", "--name-only", "--format=", "HEAD"])?,
        "a.ts\n"
    );
    assert_eq!(
        run(&["status", "--porcelain"])?,
        " M notes.txt\n?? new.txt\n"
    );
    Ok(())
}
