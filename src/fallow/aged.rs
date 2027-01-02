//! Which findings the base has too.

use super::{COMPLEX, Mark, Marked, Place, Places, UNUSED_FILE, is_of_package, plain};
use crate::design_parts;
use crate::git::{self, Change, GitError};
use crate::removed_tests::exported_names;
use crate::test_calls::parsed;
use crate::work::CheckError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const CIRCLE: &str = "fallow/circular-dependency";
const STEP: &str = " → ";
/// What a file that nothing uses holds: none of these is used either.
const IN_UNUSED: [&str; 4] = [
    "fallow/unused-class-member",
    "fallow/unused-enum-member",
    "fallow/unused-export",
    "fallow/unused-type",
];

/// The project at the base and now.
pub(crate) struct Ages<'a> {
    root: &'a Path,
    base: &'a str,
    changes: &'a [Change],
    /// The older path of each file that moved.
    moved: BTreeMap<String, String>,
    /// The plain code of a file, at the base and now.
    codes: BTreeMap<String, [String; 2]>,
}

/// A finding without the names that a move gives it.
type Known<'a> = (&'a Place, Mark);
type Groups<'a> = BTreeMap<(String, &'a str), Vec<Known<'a>>>;

impl<'a> Ages<'a> {
    pub(crate) fn new(
        root: &'a Path,
        base: &'a str,
        tree: &str,
        changes: &'a [Change],
    ) -> Result<Ages<'a>, GitError> {
        let there: BTreeSet<&str> = changes
            .iter()
            .filter(|change| !change.deleted)
            .map(|change| change.path.as_str())
            .collect();
        let moved = if there.len() < changes.len() {
            git::renamed(root, base, tree, &there)?
        } else {
            BTreeMap::new()
        };
        Ok(Ages {
            root,
            base,
            changes,
            moved: moved
                .into_iter()
                .map(|(to, (from, _))| (to, from))
                .collect(),
            codes: BTreeMap::new(),
        })
    }

    fn from(&self, file: &str) -> String {
        self.moved.get(file).map_or(file, String::as_str).to_owned()
    }

    /// Reads all these files together, so that no file costs its own starts of Git.
    fn load<'f>(&mut self, files: impl IntoIterator<Item = &'f str>) -> Result<(), GitError> {
        let files: BTreeSet<&str> = files
            .into_iter()
            .filter(|file| !self.codes.contains_key(*file))
            .collect();
        if files.is_empty() {
            return Ok(());
        }
        let from: Vec<String> = files.iter().map(|file| self.from(file)).collect();
        let from: Vec<&str> = from.iter().map(String::as_str).collect();
        let olds = git::texts_of(self.root, self.base, &from)?;
        for (file, old) in files.into_iter().zip(olds) {
            let both = [old, git::read_project_file(self.root, file)];
            let both = both.map(|bytes| {
                let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
                text.map_or(String::new(), |text| plain(&text))
            });
            self.codes.insert(file.to_owned(), both);
        }
        Ok(())
    }

    fn codes(&mut self, file: &str) -> Result<&[String; 2], GitError> {
        self.load([file])?;
        Ok(&self.codes[file])
    }

    /// How many times more the file holds the copied text than at the base.
    fn more(&mut self, file: &str, copy: &str) -> Result<usize, GitError> {
        let [old, new] = self.codes(file)?;
        Ok(match new.matches(copy).count() {
            // Fallow shows it in another form, so nothing proves that it is old.
            0 => usize::MAX,
            now => now.saturating_sub(old.matches(copy).count()),
        })
    }

    /// How many times less the changed files hold it. So often it can stand in another file.
    fn lost(&mut self, copy: &str) -> Result<usize, GitError> {
        let from: BTreeSet<&String> = self.moved.values().collect();
        let files: Vec<String> = self
            .changes
            .iter()
            .filter(|change| crate::tsc::is_source(&change.path) && !from.contains(&change.path))
            .map(|change| change.path.clone())
            .collect();
        self.load(files.iter().map(String::as_str))?;
        let mut lost = 0;
        for file in files {
            let [old, new] = self.codes(&file)?;
            lost += old
                .matches(copy)
                .count()
                .saturating_sub(new.matches(copy).count());
        }
        Ok(lost)
    }

    /// The findings of now with the paths of the base.
    fn group<'m>(&self, marked: &'m Marked, is_now: bool) -> Groups<'m> {
        let mut groups = Groups::new();
        let from = |file: &str| {
            if is_now {
                self.from(file)
            } else {
                file.to_owned()
            }
        };
        for (place, told) in marked {
            let rule = place.2.as_str();
            let file = if rule == CIRCLE {
                String::new()
            } else {
                from(&place.0)
            };
            let marks = told.marks.iter().map(|mark| match mark {
                Mark::Said(words) => (place, Mark::Said(same(rule, words, &from))),
                other => (place, other.clone()),
            });
            groups.entry((file, rule)).or_default().extend(marks);
        }
        groups
    }

    /// The places of `now` that `before` does not have.
    pub(crate) fn fresh(mut self, now: &Marked, before: &Marked) -> Result<Places, CheckError> {
        let copied = now.iter().filter(|(_, told)| {
            told.marks
                .iter()
                .any(|mark| matches!(mark, Mark::Copied(_)))
        });
        self.load(copied.map(|(place, _)| place.0.as_str()))?;
        let mut olds = self.group(before, false);
        let mut fresh = Places::new();
        let mut moved_in: Vec<Known<'_>> = Vec::new();
        let mut copies: BTreeMap<String, Vec<(usize, Vec<&Place>)>> = BTreeMap::new();
        for ((file, rule), marks) in self.group(now, true) {
            let was_unused = IN_UNUSED.contains(&rule)
                && before
                    .keys()
                    .any(|old| old.0 == file && old.2 == UNUSED_FILE);
            let mut pieces: BTreeMap<(&str, String), Vec<&Place>> = BTreeMap::new();
            let mut none = Vec::new();
            let held = olds.get_mut(&(file.clone(), rule)).unwrap_or(&mut none);
            for (place, mark) in marks {
                // One old copy can now be in several pieces or in another group, so a copy is counted by its text.
                if let Mark::Copied(text) = mark {
                    pieces.entry((&place.0, text)).or_default().push(place);
                    continue;
                }
                if was_unused && self.had(&file, &mark)? || take(held, &mark) {
                    continue;
                }
                if rule.starts_with(COMPLEX) {
                    moved_in.push((place, mark));
                } else {
                    fresh.insert(place.clone());
                }
            }
            for ((file, text), places) in pieces {
                let more = self.more(file, &text)?;
                if more > 0 {
                    copies.entry(text).or_default().push((more, places));
                }
            }
        }
        // A function that left another file is old, when nothing of it grew.
        for (place, mark) in moved_in {
            let mut others = olds
                .iter_mut()
                .filter(|((_, rule), _)| *rule == place.2.as_str());
            // Many functions have no name, so there only the same code shows that it is the old one.
            let is_known = !is_nameless(&mark) || self.has_left(place)?;
            if !is_known || !others.any(|(_, held)| take(held, &mark)) {
                fresh.insert(place.clone());
            }
        }
        for (text, all) in copies {
            let mut lost = self.lost(&text)?;
            for (more, places) in all {
                let still = more.min(places.len());
                let old = lost.min(still);
                lost -= old;
                fresh.extend(places.into_iter().rev().take(still - old).cloned());
            }
        }
        Ok(fresh)
    }

    /// Whether the changed files lost the code of the function that starts at this place.
    fn has_left(&mut self, place: &Place) -> Result<bool, GitError> {
        let code = git::project_text(self.root, &place.0)
            .and_then(|text| function_at(&place.0, &text, place.1?));
        match code {
            Some(code) => Ok(self.lost(&code)? > 0),
            None => Ok(false),
        }
    }

    /// Whether the base has the name of the finding in this file.
    fn had(&self, file: &str, mark: &Mark) -> Result<bool, GitError> {
        let Mark::Said(words) = mark else {
            return Ok(false);
        };
        let Some(name) = words.split('\'').nth(1) else {
            return Ok(false);
        };
        let text = git::file_at(self.root, self.base, file)?;
        let text = text.and_then(|bytes| String::from_utf8(bytes).ok());
        let exported = name.split('.').next().unwrap_or(name);
        Ok(text.is_some_and(|text| {
            exported_names(file, &text).is_some_and(|names| names.contains(exported))
        }))
    }
}

fn is_nameless(mark: &Mark) -> bool {
    matches!(mark, Mark::Complex { function, .. } if function == "default" || function.starts_with('<'))
}

/// The plain code of the outermost function that starts on this line.
fn function_at(file: &str, source: &str, line: u32) -> Option<String> {
    let tree = parsed(file, source).ok()?;
    for node in design_parts::nodes(tree.root_node()) {
        let is_function = node.kind().contains("function") || node.kind() == "method_definition";
        let row = u32::try_from(node.start_position().row).ok()?;
        if node.is_named() && is_function && row + 1 == line {
            return source.get(node.byte_range()).map(plain);
        }
    }
    None
}

/// Takes the smallest old finding that covers this one.
fn take(held: &mut Vec<Known<'_>>, mark: &Mark) -> bool {
    let covering = held.iter().enumerate();
    let covering = covering.filter(|(_, (_, old))| covers(old, mark));
    let Some((at, _)) = covering.min_by(|(_, one), (_, other)| one.1.cmp(&other.1)) else {
        return false;
    };
    held.swap_remove(at);
    true
}

/// The words with older paths and without what a file elsewhere changes in them.
fn same(rule: &str, words: &str, from: &dyn Fn(&str) -> String) -> String {
    if is_of_package(rule) {
        return words.split(';').next().unwrap_or(words).to_owned();
    }
    let is_end = |letter: char| " '(),;".contains(letter);
    let words: String = words
        .split_inclusive(is_end)
        .map(|part| {
            let path = part.trim_end_matches(is_end);
            let end = part.get(path.len()..).unwrap_or_default();
            from(path) + end
        })
        .collect();
    if rule == CIRCLE {
        turned(&words).unwrap_or(words)
    } else {
        words
    }
}

/// The same circle can start at another file when one of them has a new name.
fn turned(words: &str) -> Option<String> {
    let (start, path) = words.split_once(": ")?;
    let mut steps: Vec<&str> = path.split(STEP).collect();
    if steps.len() < 2 || steps.pop() != steps.first().copied() {
        return None;
    }
    let first = steps.iter().enumerate().min_by_key(|(_, step)| **step)?.0;
    steps.rotate_left(first);
    Some(format!("{start}: {}", steps.join(STEP)))
}

fn covers(old: &Mark, now: &Mark) -> bool {
    match (old, now) {
        (Mark::Said(old), Mark::Said(now)) => old == now,
        (
            Mark::Complex {
                function: old,
                cyclomatic: most,
                cognitive: deepest,
            },
            Mark::Complex {
                function,
                cyclomatic,
                cognitive,
            },
        ) => old == function && cyclomatic <= most && cognitive <= deepest,
        _ => false,
    }
}
