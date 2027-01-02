//! If a change only moves versions, from the content of its files.

pub(crate) mod bun_lock;
mod cargo;
mod dart;
mod deno;
mod graph_lock;
mod hash;
mod native_locks;
pub(crate) use native_locks::is_member;
pub mod number;
pub(crate) mod overrides;
mod package_json;
mod python;
mod requirements;
pub(crate) mod sdk;
mod sets;
pub(crate) mod tables;
mod toml_file;
pub(crate) mod yaml;

use crate::cli;
use crate::git::{self, Edit, TreeHasher};
use crate::install::pin::LOCK as PROGRAM_LOCK;
use crate::old;
use crate::old_tools;
use crate::pin;
use crate::plain::{self, Object};
use crate::review_run::written_by_install;
use crate::stack::find::split;
use crate::versions::actions;
use crate::work::{CheckError, has_modules_folder};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) const USAGE: &str = "usage: hard-eng version-only --base <commit> [--root <dir>]";
const MANIFEST: &str = "package.json";
const LOCK: &str = "bun.lock";
const DENO_LOCK: &str = "deno.lock";

/// One file of the change with its text on both sides. A lock that stands for a changed package
/// file is one too when it does not change.
#[derive(Debug, Clone)]
pub struct File {
    pub edit: Edit,
    pub before: String,
    pub after: String,
}

/// With no old version the package came, and with no new one it went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub file: String,
    pub package: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl fmt::Display for Move {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Move { file, package, .. } = self;
        match (&self.from, &self.to) {
            (Some(from), Some(to)) => write!(out, "{file}: {package} {from} -> {to}"),
            (Some(from), None) => write!(out, "{file}: {package} {from} is gone"),
            (None, Some(to)) => write!(out, "{file}: {package} {to} is new"),
            (None, None) => write!(out, "{file}: {package}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Yes(Vec<Move>),
    No { file: String, why: String },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Manifest,
    BunLock,
    Pubspec,
    PubLock,
    /// The lock of a project whose SDK moves too.
    PubLockOfSdk,
    Requirements,
    CargoSpec,
    CargoLock,
    Pyproject,
    UvLock,
    DenoSpec,
    DenoLock,
    Actions,
    /// `hard-eng.json`, of which only the version of the SDK can move.
    Settings,
    /// A file that names the SDK version of the settings beside it.
    Follower,
}

fn format_of(path: &str) -> Option<Format> {
    if has_modules_folder(path) {
        return None;
    }
    match split(path).1 {
        MANIFEST => Some(Format::Manifest),
        LOCK => Some(Format::BunLock),
        "pubspec.yaml" => Some(Format::Pubspec),
        "pubspec.lock" => Some(Format::PubLock),
        "Cargo.toml" => Some(Format::CargoSpec),
        "Cargo.lock" => Some(Format::CargoLock),
        "pyproject.toml" => Some(Format::Pyproject),
        "uv.lock" => Some(Format::UvLock),
        "deno.json" | "deno.jsonc" => Some(Format::DenoSpec),
        "deno.lock" => Some(Format::DenoLock),
        name if name.starts_with("requirements") && name.ends_with(".txt") => {
            Some(Format::Requirements)
        }
        _ if sdk::is_settings(path) => Some(Format::Settings),
        _ if sdk::is_follower(path) => Some(Format::Follower),
        _ if actions::is_read(path) => Some(Format::Actions),
        _ => None,
    }
}

fn is_changed(file: &File) -> bool {
    file.before != file.after
}

/// The first file that can be no move of a version by its name or its kind of change.
fn refused<'a>(edits: impl IntoIterator<Item = &'a Edit>) -> Option<Answer> {
    edits.into_iter().find_map(|edit| {
        let why = if format_of(&edit.path).is_none() {
            "is no package file or lock file that the program can judge"
        } else if !edit.is_edit {
            "is added, deleted or has another mode"
        } else if !edit.is_plain {
            "is no regular file"
        } else {
            return None;
        };
        Some(no(&edit.path, why))
    })
}

fn no(file: &str, why: &str) -> Answer {
    Answer::No {
        file: file.to_owned(),
        why: why.to_owned(),
    }
}

/// If the files hold a move of versions and nothing else.
pub fn judge(files: &[File]) -> Answer {
    if let Some(no) = refused(files.iter().map(|file| &file.edit)) {
        return no;
    }
    match moves(files) {
        Ok(moves) if moves.is_empty() => match files.iter().find(|file| is_changed(file)) {
            Some(file) => no(&file.edit.path, "moves no version"),
            None => no(".", "no file changes"),
        },
        Ok(moves) => Answer::Yes(moves),
        Err((file, why)) => no(&file, &why),
    }
}

type Named<T> = Result<T, (String, String)>;

fn moves(files: &[File]) -> Named<Vec<Move>> {
    let mut all = Vec::new();
    let mut sdks: Vec<(&str, tables::Moved)> = Vec::new();
    for file in files {
        let path = &file.edit.path;
        if format_of(path) == Some(Format::Settings) {
            let moved = Format::Settings.moves(&file.before, &file.after);
            let moved = moved.map_err(|why| (path.clone(), why))?;
            sdks.extend(moved.into_iter().map(|one| (split(path).0, one)));
        }
    }
    for file in files {
        let path = &file.edit.path;
        let beside = sdks
            .iter()
            .filter(|(folder, _)| is_changed(file) && sdk::is_beside(folder, path));
        let beside: Vec<&tables::Moved> = beside.map(|(_, one)| one).collect();
        let with_sdk = sdk::all_moved(path, (&file.before, &file.after), &beside);
        let mut folders = sdks.iter().map(|(folder, _)| *folder);
        let is_of_sdk = folders.any(|folder| sdk::are_nested(folder, split(path).0));
        let moved = match with_sdk {
            Some(moved) => moved,
            None => format_of(path)
                .map(|format| match format {
                    Format::PubLock if is_of_sdk => Format::PubLockOfSdk,
                    format => format,
                })
                .ok_or_else(|| "has an unknown name".to_owned())
                .and_then(|format| format.moves(&file.before, &file.after))
                .map_err(|why| (path.clone(), why))?,
        };
        let version = |text: String| Some(text).filter(|text| !text.is_empty());
        all.extend(moved.into_iter().map(|(package, from, to)| Move {
            file: path.clone(),
            package,
            from: version(from),
            to: version(to),
        }));
    }
    follow(files)?;
    Ok(all)
}

type Texts<'a> = (&'a str, &'a str);
type Read = Result<(Object, Vec<String>), String>;
type Moves = Result<Vec<tables::Moved>, String>;

/// Reads both sides with the same reader and compares their comments.
fn both<T>(
    (before, after): Texts<'_>,
    read: impl Fn(&str) -> Result<(T, Vec<String>), String>,
) -> Result<(T, T), String> {
    let ((old, old_notes), (new, new_notes)) = (read(before)?, read(after)?);
    if old_notes != new_notes {
        return Err("changes a comment".into());
    }
    Ok((old, new))
}

fn json(text: &str) -> Read {
    let object = plain::object(text).map_err(|why| format!("cannot be read: {why}"))?;
    Ok((object, comments(text)?))
}

impl Format {
    fn moves(self, before: &str, after: &str) -> Moves {
        let judge = |read: fn(&str) -> Read, judge: fn(&Object, &Object) -> Moves| {
            let (old, new) = both((before, after), read)?;
            judge(&old, &new)
        };
        match self {
            Format::Manifest => judge(json, package_json::moves),
            Format::BunLock => judge(json, bun_lock::moves),
            Format::Pubspec => judge(yaml::read, dart::spec),
            Format::PubLock => judge(yaml::read, dart::lock),
            Format::PubLockOfSdk => judge(yaml::read, dart::lock_of_sdk),
            Format::CargoSpec => judge(toml_file::read, cargo::spec),
            Format::CargoLock => judge(toml_file::read, cargo::lock),
            Format::Pyproject => judge(toml_file::read, python::spec),
            Format::UvLock => judge(toml_file::read, python::lock),
            Format::DenoSpec => judge(json, deno::spec),
            Format::DenoLock => judge(json, deno::lock),
            Format::Requirements => requirements::moves(before, after),
            Format::Actions => actions::moves(before, after),
            Format::Settings => judge(json, sdk::settings),
            Format::Follower => {
                Err("changes more than the version of an SDK that hard-eng.json moves too".into())
            }
        }
    }
}

fn comments(text: &str) -> Result<Vec<String>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    use jsonc_parser::{CollectOptions, CommentCollectionStrategy, ParseOptions, parse_to_ast};
    let collect = CollectOptions {
        comments: CommentCollectionStrategy::Separate,
        tokens: false,
    };
    let parsed = parse_to_ast(text, &collect, &ParseOptions::default())
        .map_err(|why| format!("cannot be read: {why}"))?;
    let mut found: Vec<(usize, String)> = Vec::new();
    for list in parsed
        .comments
        .into_iter()
        .flat_map(|all| all.into_values())
    {
        for comment in list.iter() {
            use jsonc_parser::common::Ranged;
            found.push((comment.range().start, comment.text().trim().to_owned()));
        }
    }
    found.sort();
    found.dedup();
    Ok(found.into_iter().map(|(_, text)| text).collect())
}

/// The folder of the nearest lock at or above the package file, with the folder inside it.
pub(crate) fn above<'a>(
    path: &'a str,
    name: &str,
    is_lock: impl Fn(&str) -> bool,
) -> Option<(String, &'a str)> {
    let (folder, _) = split(path);
    let mut top = folder;
    loop {
        let lock = joined(top, name);
        if is_lock(&lock) {
            let inner = folder.strip_prefix(top).unwrap_or(folder);
            return Some((lock, inner.trim_start_matches('/')));
        }
        if top.is_empty() {
            return None;
        }
        top = split(top).0;
    }
}

pub(crate) fn joined(folder: &str, name: &str) -> String {
    match (folder, name) {
        ("", only) | (only, "") => only.to_owned(),
        _ => format!("{folder}/{name}"),
    }
}

/// Each lock says what its package files say, and no workspace moves only in the lock.
fn follow(files: &[File]) -> Named<()> {
    let mut objects: BTreeMap<&str, (Object, Object)> = BTreeMap::new();
    let is_paired = |file: &&File| {
        let name = split(&file.edit.path).1;
        name == LOCK || name == DENO_LOCK || lock_name(&file.edit.path).is_some()
    };
    for file in files.iter().filter(is_paired) {
        let path = file.edit.path.as_str();
        let read = |text: &str| {
            plain::object(text).map_err(|why| (path.to_owned(), format!("cannot be read: {why}")))
        };
        objects.insert(path, (read(&file.before)?, read(&file.after)?));
    }
    for (path, (_, manifest)) in &objects {
        if split(path).1 != MANIFEST {
            continue;
        }
        let Some((lock, folder)) = above(path, LOCK, |lock| objects.contains_key(lock)) else {
            continue;
        };
        if let Some((_, held)) = objects.get(lock.as_str())
            && let Some(why) = bun_lock::disagrees(held, folder, manifest)
        {
            return Err((lock, why));
        }
    }
    for (path, lock) in objects
        .iter()
        .filter(|(path, _)| split(path).1 == DENO_LOCK)
    {
        let settings: Vec<_> = objects
            .iter()
            .filter(|(own, _)| lock_name(own) == Some(DENO_LOCK))
            .filter(|(own, _)| {
                let lock = above(own, DENO_LOCK, |lock| objects.contains_key(lock));
                lock.is_some_and(|(lock, _)| lock == **path)
            })
            .map(|(own, both)| (*own, both))
            .collect();
        if let Some(why) = deno::disagrees(lock, &settings) {
            return Err(((*path).to_owned(), why));
        }
    }
    for (path, (old, new)) in &objects {
        if split(path).1 != LOCK {
            continue;
        }
        for folder in bun_lock::changed_spaces(old, new) {
            let manifest = joined(&joined(split(path).0, folder), MANIFEST);
            if !objects.contains_key(manifest.as_str()) {
                let why = format!("changes a range of {manifest}, and that file does not change");
                return Err(((*path).to_owned(), why));
            }
        }
    }
    Ok(())
}

/// The lock that has to say what this package file says.
fn lock_name(path: &str) -> Option<&'static str> {
    match split(path).1 {
        MANIFEST => Some(LOCK),
        "deno.json" | "deno.jsonc" => Some(DENO_LOCK),
        _ => None,
    }
}

/// Reads the changed files at both commits or trees and judges them. A change that has another
/// file is judged by the names alone.
pub(crate) fn between(
    root: &Path,
    edits: Vec<Edit>,
    from: &str,
    to: &str,
) -> Result<Answer, CheckError> {
    if let Some(no) = refused(&edits) {
        return Ok(no);
    }
    let top = git::repository(root)?;
    let mut edits = edits;
    let has = |lock: &str| edits.iter().any(|edit| edit.path == lock);
    if edits.iter().any(|edit| lock_name(&edit.path).is_some()) {
        let there: BTreeSet<String> = git::files_at(&top, to, ".")?.into_iter().collect();
        let locks: BTreeSet<String> = edits
            .iter()
            .filter_map(|edit| {
                above(&edit.path, lock_name(&edit.path)?, |lock| {
                    there.contains(lock)
                })
            })
            .map(|(lock, _)| lock)
            .filter(|lock| !has(lock))
            .collect();
        edits.extend(locks.into_iter().map(|path| Edit {
            path,
            is_plain: true,
            is_edit: true,
            lines: None,
        }));
    }
    let mut files = Vec::new();
    for edit in edits {
        let read = |side: &str| -> Result<Option<String>, CheckError> {
            let bytes = git::file_at(&top, side, &edit.path)?;
            Ok(bytes.and_then(|bytes| String::from_utf8(bytes).ok()))
        };
        let (Some(before), Some(after)) = (read(from)?, read(to)?) else {
            return Ok(no(&edit.path, "cannot be read as text on both sides"));
        };
        files.push(File {
            edit,
            before,
            after,
        });
    }
    Ok(judge(&files))
}

/// If the job `packages` of this project judges each package that the files can bring: it reads
/// the lock at the top of the project and that of each folder of `packages`, and each package file
/// belongs to one of those.
pub(crate) fn is_judged_by_packages(
    root: &Path,
    edits: &[Edit],
    to: &str,
) -> Result<bool, CheckError> {
    let is_named = |edit: &Edit| matches!(split(&edit.path).1, MANIFEST | LOCK);
    if !edits.iter().all(is_named) {
        return Ok(false);
    }
    let prefix = git::prefix(root)?;
    let own = format!("{prefix}{LOCK}");
    let listed = crate::graph::separate(root).into_iter();
    let judged: BTreeSet<String> = listed
        .map(|folder| format!("{prefix}{folder}/{LOCK}"))
        .chain([own.clone()])
        .collect();
    let there: BTreeSet<String> = git::files_at(&git::repository(root)?, to, ".")?
        .into_iter()
        .collect();
    let has_manifest = there.contains(&joined(split(&own).0, MANIFEST));
    let is_judged = |edit: &Edit| {
        let lock = above(&edit.path, LOCK, |lock| there.contains(lock));
        lock.is_some_and(|(lock, _)| {
            judged.contains(&lock) && (edit.path == lock || split(&edit.path).1 == MANIFEST)
        })
    };
    Ok(has_manifest && there.contains(&own) && edits.iter().all(is_judged))
}

/// The packages that the locks did not hold before.
pub(crate) fn brought(moves: &[Move]) -> u64 {
    let of_lock = moves.iter().filter(|one| split(&one.file).1 == LOCK);
    of_lock.filter(|one| one.to.is_some()).map(|_| 1).sum()
}

/// The answer for the present files against the commit that the branch started from.
pub(crate) fn of_work(root: &Path, base: &str) -> Result<Answer, CheckError> {
    let from = git::compared(root, base)?.from;
    let tree = TreeHasher::new(root).hash()?;
    let mut edits = git::edits_between(root, &from, &tree)?;
    if pin::is_moved(root, &from) != Ok(true) {
        return between(root, edits, &from, &tree);
    }
    let folder = git::prefix(root)?;
    let written = written_by_install(&git::repository(root)?, root, (&from, &tree))?;
    let is_own = |name: &str| [PROGRAM_LOCK, old::FILE].contains(&name);
    // Only a run over the base commit knows whether these counts are right.
    let counts = format!("{folder}{}", old::FILE);
    let has_counts = edits.iter().any(|edit| edit.path == counts);
    let removal = old_tools::exact(root, (&from, &tree), &edits)?;
    let removed = removal.map(|removal| removal.paths()).unwrap_or_default();
    edits.retain(|edit| {
        let is_written = written.contains(&edit.path) || removed.contains(&edit.path);
        !is_written && !edit.path.strip_prefix(&folder).is_some_and(is_own)
    });
    let (was, is) = pin::versions(root, &from).unwrap_or_default();
    let of_program = Move {
        file: format!("{folder}{PROGRAM_LOCK}"),
        package: "hard-eng".to_owned(),
        from: was,
        to: is,
    };
    let mut own = vec![of_program];
    if has_counts {
        own.push(Move {
            file: counts,
            package: "first counts, which hard-eng old judges".to_owned(),
            from: None,
            to: None,
        });
    }
    if edits.is_empty() {
        return Ok(Answer::Yes(own));
    }
    Ok(match between(root, edits, &from, &tree)? {
        Answer::Yes(moves) => Answer::Yes([own, moves].concat()),
        no => no,
    })
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let names = ["--root", "--base"];
    let Ok([root, Some(base)]) = cli::flag_values(words, "version-only", names, |_| true) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let asked = PathBuf::from(root.unwrap_or("."));
    let answer = asked
        .canonicalize()
        .map_err(crate::work::io)
        .and_then(|root| of_work(&root, base));
    let code = match answer {
        Ok(Answer::Yes(moves)) => {
            println!("hard-eng version-only: yes, this change only moves versions");
            for one in moves {
                println!("  {}", plain::one_line(&one.to_string()));
            }
            ExitCode::SUCCESS
        }
        Ok(Answer::No { file, why }) => {
            println!(
                "hard-eng version-only: no. {}",
                plain::one_line(&format!("{file} {why}"))
            );
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("hard-eng: not known: {error}");
            return ExitCode::from(2);
        }
    };
    tell_native_locks(&asked, base, false);
    code
}

/// Tells which lock files of iOS and macOS stayed behind `pubspec.lock`. No exit code follows it.
pub(crate) fn tell_native_locks(asked: &Path, base: &str, is_project: bool) {
    for line in said(native_locks::told(asked, base, is_project)) {
        println!("{line}");
    }
}

/// The same lines for what a push brings from `base` to `commit` in the project folder `root`.
/// `changed` are the paths of that change. With no `pubspec.lock` among them nothing is read.
pub(crate) fn pushed_native_locks<'a>(
    asked: &Path,
    root: &Path,
    between: (&str, &str),
    changed: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    if !changed.into_iter().any(native_locks::is_lock) {
        return Vec::new();
    }
    said(native_locks::between(asked, root, between, true))
}

fn said(found: Result<Vec<String>, CheckError>) -> Vec<String> {
    let lines = found.unwrap_or_else(|error| {
        vec![format!(
            "it is not known if a {PODS} or a {SWIFT} stayed behind: {error}",
            PODS = native_locks::PODS,
            SWIFT = native_locks::SWIFT
        )]
    });
    lines.iter().map(|line| plain::one_line(line)).collect()
}
