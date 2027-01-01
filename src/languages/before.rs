//! What the programs say about the files as they were on the base commit. A fault that stood on the same line stops no change.

use super::{NAMED, Run, Told, text_of};
use crate::git::{self, EMPTY_TREE};
use crate::old_lines::places::Places;
use crate::plain::first_of;
use crate::private::PrivateFolder;
use crate::report::Location;
use crate::work::{CheckError, io};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// A larger file is linked into the copy, because no program here reads its settings from one.
const COPIED: u64 = 256 * 1024;

/// A file of now, and the text that is asked for its old findings.
pub(super) struct Was {
    pub(super) path: String,
    pub(super) text: String,
    pub(super) now: String,
    /// The change touches the file, so its place in the copy holds no link.
    pub(super) is_changed: bool,
}

/// The changed files as the base commit has them. The first job that needs them asks Git, for each other one too.
#[derive(Default)]
pub(crate) struct OldTexts(Mutex<Option<Arc<Texts>>>);

pub(super) struct Texts {
    pub(super) held: BTreeMap<String, Vec<u8>>,
    /// Each new file that took the text of one that left its place, with the path and the text of that one.
    pub(super) moved: BTreeMap<String, (String, Option<String>)>,
}

/// The old texts, when a job has read them already.
pub(super) fn read_already(run: &Run<'_>) -> Option<Arc<Texts>> {
    let held = run.old.0.lock().unwrap_or_else(PoisonError::into_inner);
    held.as_ref().map(Arc::clone)
}

pub(super) fn old_texts(run: &Run<'_>) -> Result<Arc<Texts>, CheckError> {
    let mut held = run.old.0.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(texts) = &*held {
        return Ok(Arc::clone(texts));
    }
    let paths: Vec<String> = run.changes.iter().map(|one| one.path.clone()).collect();
    let mut held_there = BTreeMap::new();
    for part in paths.chunks(500) {
        held_there.extend(git::texts_at(run.root, run.base, part)?);
    }
    let is_new = |path: &&String| !held_there.contains_key(*path);
    let fresh: BTreeSet<&str> = paths.iter().filter(is_new).map(String::as_str).collect();
    let is_moved = !fresh.is_empty() && run.changes.iter().any(|change| change.deleted);
    let mut moved = if is_moved {
        git::renamed(run.root, run.base, run.tree, &fresh)?
    } else {
        BTreeMap::new()
    };
    let is_left = |path: &&&str| !moved.contains_key(**path);
    let left: BTreeSet<&str> = fresh.iter().filter(is_left).copied().collect();
    let aside = git::moved_aside(run.root, run.base, &held_there, &left)?;
    moved.extend(aside);
    let texts = Arc::new(Texts {
        held: held_there,
        moved,
    });
    *held = Some(Arc::clone(&texts));
    Ok(texts)
}

/// The project as it was: the changed files hold their old text, and the rest leads to the files of now.
pub(super) struct Before {
    _folder: PrivateFolder,
    pub(super) root: PathBuf,
    pub(super) files: BTreeMap<String, Was>,
}

/// Writes a file of the copy. A link there leads into the project, so nothing is written through one.
pub(super) fn put(root: &Path, path: &str, text: &[u8]) -> Result<(), CheckError> {
    let is_link = |above: &Path| root.join(above).is_symlink();
    if Path::new(path).ancestors().any(is_link) {
        return Ok(());
    }
    let place = root.join(path);
    // A file of the base commit can be a folder now.
    if place.is_dir() {
        fs::remove_dir_all(&place).map_err(io)?;
    }
    if let Some(above) = place.parent() {
        fs::create_dir_all(above).map_err(io)?;
    }
    fs::write(place, text).map_err(io)
}

fn fill(run: &Run<'_>, into: &Path, changed: &BTreeSet<&str>) -> Result<(), CheckError> {
    let open: BTreeSet<&Path> = changed
        .iter()
        .flat_map(|path| Path::new(*path).ancestors().skip(1))
        .collect();
    let mut left = vec![PathBuf::new()];
    while let Some(folder) = left.pop() {
        fs::create_dir_all(into.join(&folder)).map_err(io)?;
        let entries = fs::read_dir(run.root.join(&folder)).into_iter().flatten();
        for entry in entries.flatten() {
            let path = folder.join(entry.file_name());
            let kind = entry.file_type().map_err(io)?;
            if kind.is_dir() && open.contains(path.as_path()) {
                left.push(path);
                continue;
            }
            // A name that is no text is in no list.
            let name = path.to_str().unwrap_or_default();
            // A folder of the base commit can be a file or a link now.
            if changed.contains(name) || open.contains(path.as_path()) {
                continue;
            }
            let is_small = || entry.metadata().is_ok_and(|about| about.len() <= COPIED);
            if kind.is_file() && run.listed.contains(name) && is_small() {
                fs::copy(entry.path(), into.join(&path)).map_err(io)?;
            } else {
                symlink(entry.path(), into.join(&path)).map_err(io)?;
            }
        }
    }
    Ok(())
}

impl Before {
    /// None when the base has none of the files.
    pub(super) fn of(run: &Run<'_>, wanted: &BTreeSet<&str>) -> Result<Option<Before>, CheckError> {
        if wanted.is_empty() || run.base == EMPTY_TREE {
            return Ok(None);
        }
        let changed: BTreeSet<&str> = run.changes.iter().map(|one| one.path.as_str()).collect();
        let own: BTreeSet<&str> = wanted.intersection(&changed).copied().collect();
        let old = old_texts(run)?;
        let mut files = BTreeMap::new();
        for file in wanted {
            let Some(now) = text_of(run.root, file) else {
                continue;
            };
            let was = if let Some(bytes) = old.held.get(*file) {
                let text = String::from_utf8(bytes.clone()).ok();
                text.map(|text| ((*file).to_owned(), text))
            } else if own.contains(file) {
                let moved = old.moved.get(*file);
                moved.and_then(|(path, text)| Some((path.clone(), text.clone()?)))
            } else {
                Some(((*file).to_owned(), now.clone()))
            };
            if let Some((path, text)) = was {
                let is_changed = own.contains(file);
                let was = Was {
                    path,
                    text,
                    now,
                    is_changed,
                };
                files.insert((*file).to_owned(), was);
            }
        }
        if files.is_empty() {
            return Ok(None);
        }
        let folder = PrivateFolder::create(&git::temp_dir(), "hard-eng-before").map_err(io)?;
        let root = folder.path().canonicalize().map_err(io)?;
        fill(run, &root, &changed)?;
        for (path, bytes) in &old.held {
            put(&root, path, bytes)?;
        }
        Ok(Some(Before {
            _folder: folder,
            root,
            files,
        }))
    }

    pub(super) fn paths(&self) -> Vec<String> {
        // A file that was split has its old place in two files.
        let paths: BTreeSet<&String> = self.files.values().map(|was| &was.path).collect();
        paths.into_iter().cloned().collect()
    }

    /// The same run in the copy.
    pub(super) fn run<'a>(&'a self, run: &Run<'a>) -> Run<'a> {
        Run {
            root: &self.root,
            ..*run
        }
    }

    pub(super) fn write(&self, path: &str, text: &str) -> Result<(), CheckError> {
        put(&self.root, path, text.as_bytes())
    }

    /// Takes each finding out of `found` that `known` has on the line where its own line stood. When
    /// a file took lines of another one, each old finding counts for one of the two, first for the
    /// one that took the lines.
    pub(super) fn take_old(&self, found: &mut Vec<Location>, known: &[Location]) -> Vec<Location> {
        let mut had: BTreeMap<(&str, u32), Vec<&Location>> = BTreeMap::new();
        let texts: BTreeMap<&str, &str> = self
            .files
            .values()
            .map(|was| (was.path.as_str(), was.text.as_str()))
            .collect();
        for one in known {
            let text = texts.get(one.file.as_str()).copied().unwrap_or_default();
            if let Some(line) = line_of(one, text) {
                had.entry((&one.file, line)).or_default().push(one);
            }
        }
        let mut places: BTreeMap<&str, Places> = BTreeMap::new();
        let mut seen: Vec<(usize, u32)> = Vec::new();
        let mut used: Vec<(usize, &str, u32)> = Vec::new();
        let mut old = BTreeSet::new();
        let is_own_place = |file: &str| self.files.get(file).is_some_and(|was| was.path == file);
        let mut order: Vec<(usize, &Location)> = found.iter().enumerate().collect();
        order.sort_by_key(|(_, one)| is_own_place(&one.file));
        // The words that did not change go first, so that the new one of two is the one that stays.
        for is_exact in [true, false] {
            for &(at, one) in &order {
                let Some(was) = self.files.get(&one.file).filter(|_| !old.contains(&at)) else {
                    continue;
                };
                let Some(line) = line_of(one, &was.now) else {
                    continue;
                };
                let lines = places
                    .entry(&one.file)
                    .or_insert_with(|| Places::new(&was.text, &was.now))
                    .of(line);
                let is_like = |other: &Location| {
                    if is_exact {
                        other.rule == one.rule && other.message == one.message
                    } else {
                        is_same_fault(one, other)
                    }
                };
                let before = seen.iter().filter(|(other, on)| {
                    let other = found.get(*other);
                    *on == line
                        && other.is_some_and(|other| {
                            other.file == one.file && is_same_fault(other, one)
                        })
                });
                let taken = before.count();
                let has = |line: &u32| {
                    let all = had.get(&(was.path.as_str(), *line));
                    let like = all.into_iter().flatten().filter(|other| is_like(other));
                    let is_used = |(other, path, on): &&(usize, &str, u32)| {
                        *path == was.path
                            && on == line
                            && found.get(*other).is_some_and(|other| {
                                other.file != one.file && is_same_fault(other, one)
                            })
                    };
                    like.count() > taken + used.iter().filter(is_used).count()
                };
                if !lines.is_empty() && lines.iter().all(has) {
                    seen.push((at, line));
                    used.extend(lines.iter().map(|line| (at, was.path.as_str(), *line)));
                    old.insert(at);
                }
            }
        }
        let mut number = 0..;
        let (gone, left) = std::mem::take(found)
            .into_iter()
            .partition(|_| number.next().is_some_and(|at| old.contains(&at)));
        *found = left;
        gone
    }
}

/// The text in pieces: digits, and what stands between them.
fn pieces(text: &str) -> Vec<&str> {
    let is_digit = |one: char| one.is_ascii_digit();
    let mut left = text;
    let mut found = Vec::new();
    while let Some(first) = left.chars().next() {
        let rest = left.trim_start_matches(|one| is_digit(one) == is_digit(first));
        found.extend(left.strip_suffix(rest));
        left = rest;
    }
    found
}

/// The same rule in the same words. A place in the file can be another one, and so can the measure in `(12 > 10)`: a function that was too long already stops no line in it.
fn is_same_fault(now: &Location, was: &Location) -> bool {
    let text = |one: &Location| one.message.clone().unwrap_or_default();
    let (new, old) = (text(now), text(was));
    let (new, old) = (pieces(&new), pieces(&old));
    let mut before = "";
    let mut all = new.iter().zip(&old).zip(1..);
    now.rule == was.rule
        && new.len() == old.len()
        && all.all(|((one, other), next)| {
            let is_place = before.ends_with("line ") || before.ends_with(':');
            let is_measure =
                before.ends_with('(') && new.get(next).is_some_and(|sign| *sign == " > ");
            let is_number = one.starts_with(|sign: char| sign.is_ascii_digit())
                && other.starts_with(|sign: char| sign.is_ascii_digit());
            before = one;
            one == other || is_number && (is_place || is_measure)
        })
}

/// The line of the fault. For a step of a workflow the report names the line of `run`, and its words name the line below it.
fn line_of(one: &Location, text: &str) -> Option<u32> {
    let line = one.line?;
    let said = one.message.as_deref().unwrap_or_default();
    let Some(said) = said.strip_prefix("shellcheck reported issue in this script: ") else {
        return Some(line);
    };
    let index = usize::try_from(line).ok()?.checked_sub(1)?;
    let head = text.lines().nth(index).unwrap_or_default().trim_end();
    let is_block = head
        .rsplit(' ')
        .next()
        .is_some_and(|last| last.starts_with(['|', '>']));
    let inside = said
        .split(':')
        .nth(2)
        .and_then(|part| part.parse::<u32>().ok());
    Some(if is_block { line + inside? } else { line })
}

/// Asks for the findings of the base commit, only when there is one of now, and leaves the old ones out.
pub(super) fn leave_old(
    run: &Run<'_>,
    told: &mut Told,
    ask: impl FnOnce(&Run<'_>, &mut Before) -> Result<Vec<Location>, CheckError>,
) -> Result<(), CheckError> {
    let wanted: BTreeSet<&str> = told.findings.iter().map(|one| one.file.as_str()).collect();
    let Some(mut before) = Before::of(run, &wanted)? else {
        return Ok(());
    };
    let known = ask(run, &mut before)?;
    let old = before.take_old(&mut told.findings, &known);
    told.old.extend(old);
    Ok(())
}

pub(super) fn note(old: &[Location]) -> Option<String> {
    let named: Vec<String> = old
        .iter()
        .map(|one| {
            let line = one.line.map(|line| format!(":{line}")).unwrap_or_default();
            format!(
                "{}{line} {}",
                one.file,
                one.rule.as_deref().unwrap_or_default()
            )
        })
        .collect();
    (!old.is_empty()).then(|| {
        format!(
            "{} on lines that this change does not touch, left out: {}",
            super::some(old.len(), "old finding"),
            first_of(&named, NAMED)
        )
    })
}
