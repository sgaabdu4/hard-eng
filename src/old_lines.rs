//! Findings that a change did not bring, for each job that judges a whole file: they are counted
//! and told, and they stop nothing.
pub(crate) mod places;

use crate::git::{self, Change};
use crate::report::Location;
use crate::work::{CheckError, TempFolder, io};
use places::Places;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::rc::Rc;

/// How many of the findings to name, so a person can look at them.
pub(crate) const NAMED: usize = 3;

/// A file, a line of it, a rule and what the finding says.
type Key<'a> = (&'a str, u32, &'a str, &'a str);

/// A file on the base commit, and where the lines of the present one stood there.
struct Was {
    file: String,
    text: String,
    now: String,
    places: Places,
}

fn counted<'a>(all: impl Iterator<Item = &'a Location>) -> BTreeMap<Key<'a>, usize> {
    let mut found = BTreeMap::new();
    for at in all {
        if let (Some(line), Some(rule), Some(said)) = (at.line, &at.rule, &at.message) {
            let key = (at.file.as_str(), line, rule.as_str(), said.as_str());
            *found.entry(key).or_default() += 1;
        }
    }
    found
}

/// The numbers of the old findings in `now`. One is old when the base commit has the same rule
/// with the same words on that very line, at least as often. When it is not clear which line it
/// was, each one that it can be must have it.
fn weigh<'a>(
    now: &'a [Location],
    before: &[Location],
    was: &'a BTreeMap<String, Was>,
) -> BTreeSet<usize> {
    let had = counted(before.iter());
    let have = counted(now.iter());
    // Lines that share their places share the answer. The places stay, so no other gets their address.
    let all_there = RefCell::new(HashMap::new());
    let is_old = |at: &'a Location| {
        let line = at.line?;
        let (rule, said) = (at.rule.as_deref()?, at.message.as_deref()?);
        let count = have.get(&(at.file.as_str(), line, rule, said))?;
        let Was { file, places, .. } = was.get(&at.file)?;
        let old = places.of(line);
        let is_there = |old: &u32| had.get(&(file.as_str(), *old, rule, said)) >= Some(count);
        let key = (Rc::as_ptr(&old), file.as_str(), rule, said, *count);
        let mut all = all_there.borrow_mut();
        let (_, answer) = all.entry(key).or_insert_with(|| {
            let answer = !old.is_empty() && old.iter().all(is_there);
            (old, answer)
        });
        Some(*answer)
    };
    let all = now.iter().enumerate();
    all.filter(|(_, at)| is_old(at) == Some(true))
        .map(|(number, _)| number)
        .collect()
}

/// The place on the base commit of each file that the change only renames, with the same bytes. One
/// deleted file stands for one new file, so a copy brings its findings again.
fn renamed(
    root: &Path,
    base: &str,
    changes: &[Change],
    named: &BTreeSet<&str>,
) -> Result<BTreeMap<String, String>, CheckError> {
    let mut found = BTreeMap::new();
    if !changes.iter().any(|change| change.deleted) {
        return Ok(found);
    }
    let was = git::blobs_at(root, base)?;
    let is_new = |file: &&&str| !was.contains_key(**file);
    let new: Vec<String> = named
        .iter()
        .filter(is_new)
        .map(|file| (*file).to_owned())
        .collect();
    let mut gone: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for change in changes.iter().filter(|change| change.deleted) {
        if let Some(blob) = was.get(&change.path) {
            gone.entry(blob).or_default().push(&change.path);
        }
    }
    for (file, blob) in git::blobs_here(root, &new)? {
        if let Some(from) = gone.get_mut(blob.as_str()).and_then(Vec::pop) {
            found.insert(file, from.to_owned());
        }
    }
    Ok(found)
}

/// The files with a finding as they were on the base commit, in a folder of their own.
pub(crate) struct Before {
    folder: TempFolder,
    was: BTreeMap<String, Was>,
}

impl Before {
    /// `tidied` holds the base text of a file as the format tool writes it, for a file that the
    /// change only brought into the format. None when no file with a finding was there.
    pub(crate) fn of(
        root: &Path,
        base: &str,
        changes: &[Change],
        found: &[Location],
        tidied: &BTreeMap<String, String>,
    ) -> Result<Option<Before>, CheckError> {
        let named: BTreeSet<&str> = found.iter().map(|at| at.file.as_str()).collect();
        let moved = renamed(root, base, changes, &named)?;
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).ok();
        let mut was = BTreeMap::new();
        let folder = TempFolder::create("hard-eng-before")?;
        for file in named {
            let from = moved.get(file).map_or(file, String::as_str);
            let now = git::read_project_file(root, file).and_then(text);
            let before = match tidied.get(file) {
                Some(tidy) => Some(tidy.clone()),
                None => git::file_at(root, base, from)?.and_then(text),
            };
            if let (Some(now), Some(before)) = (now, before) {
                let copy = folder.path().join(from);
                fs::create_dir_all(copy.parent().unwrap_or(folder.path())).map_err(io)?;
                fs::write(copy, &before).map_err(io)?;
                let places = Places::new(&before, &now);
                let from = from.to_owned();
                let one = Was {
                    file: from,
                    text: before,
                    now,
                    places,
                };
                was.insert(file.to_owned(), one);
            }
        }
        Ok((!was.is_empty()).then_some(Before { folder, was }))
    }

    /// Where the files are, so that the tool can judge them there.
    pub(crate) fn folder(&self) -> &Path {
        self.folder.path()
    }

    /// The files by their path on the base commit.
    pub(crate) fn files(&self) -> Vec<String> {
        self.was.values().map(|was| was.file.clone()).collect()
    }

    /// Each file by its path now, with its text on the base commit and that of now.
    pub(crate) fn texts(&self) -> impl Iterator<Item = (&String, &str, &str)> {
        let all = self.was.iter();
        all.map(|(file, was)| (file, was.text.as_str(), was.now.as_str()))
    }

    /// The lines of now, of these, that the change added or that were not in `before`.
    pub(crate) fn new_lines(
        &self,
        file: &str,
        now: &BTreeSet<u32>,
        before: &BTreeSet<u32>,
    ) -> BTreeSet<u32> {
        let Some(was) = self.was.get(file) else {
            return now.clone();
        };
        let mut answers = HashMap::new();
        let mut is_new = |line: &u32| {
            let old = was.places.of(*line);
            let (_, is_new) = answers.entry(Rc::as_ptr(&old)).or_insert_with(|| {
                let is_new = old.is_empty() || !old.iter().all(|line| before.contains(line));
                (old, is_new)
            });
            *is_new
        };
        now.iter().copied().filter(|line| is_new(line)).collect()
    }

    /// If this line of now and the next one stood one behind the other on the base commit too.
    pub(crate) fn has_pair(&self, file: &str, line: u32) -> bool {
        self.was.get(file).is_some_and(|was| {
            let (one, next) = (was.places.of(line), was.places.of(line + 1));
            !one.is_empty() && one.iter().map(|line| line + 1).eq(next.iter().copied())
        })
    }

    /// The numbers of the old ones in `now`. `before` holds the findings of the tool in `folder`.
    pub(crate) fn old(&self, now: &[Location], before: &[Location]) -> BTreeSet<usize> {
        weigh(now, before, &self.was)
    }
}

/// The first of the old findings, for the line about them.
pub(crate) fn named(found: &[Location], old: &BTreeSet<usize>) -> Vec<String> {
    let places = old.iter().filter_map(|number| found.get(*number));
    let one = |at: &Location| {
        let (line, rule) = (at.line.unwrap_or_default(), at.rule.as_deref());
        format!("{}:{line} {}", at.file, rule.unwrap_or_default())
    };
    places.take(NAMED).map(one).collect()
}

/// The line about the old findings of a job.
pub(crate) fn told(job: &str, count: usize, places: &[&str]) -> String {
    let more = count.saturating_sub(places.len());
    crate::plain::one_line(&format!(
        "{job}: {} on lines that this change did not add, with the same finding there on the base commit: {}{}",
        crate::whole::some(u64::try_from(count).unwrap_or(u64::MAX), "old finding"),
        places.join(", "),
        if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 4] = ["one", "two", "three", "four"];
    /// A function is not there, is clean, or has a variable that never changes.
    const STATES: [Option<bool>; 3] = [None, Some(false), Some(true)];

    fn at(line: usize) -> Location {
        Location {
            file: "a.ts".into(),
            line: u32::try_from(line).ok(),
            rule: Some("prefer-const".into()),
            message: Some("'count' is never reassigned.".into()),
        }
    }

    /// The text and the line of the finding of each function.
    fn text(states: [Option<bool>; 4], is_turned: bool) -> (String, BTreeMap<&'static str, usize>) {
        let (mut text, mut found) = ("import { a } from \"./a\";\n\n".to_owned(), BTreeMap::new());
        let mut all: Vec<_> = NAMES.into_iter().zip(states).collect();
        if is_turned {
            all.reverse();
        }
        for (name, has_fault) in all {
            let Some(has_fault) = has_fault else {
                continue;
            };
            if has_fault {
                found.insert(name, text.lines().count() + 2);
            }
            let step = if has_fault { "" } else { "  count += 1;\n" };
            text.push_str(&format!(
                "function {name}() {{\n  let count = 1;\n{step}  return count;\n}}\n\n"
            ));
        }
        (text + "a();\n", found)
    }

    fn old(before: (&str, &[Location]), now: (&str, &[Location])) -> BTreeSet<usize> {
        let was = Was {
            file: "a.ts".into(),
            text: String::new(),
            now: String::new(),
            places: Places::new(before.0, now.0),
        };
        weigh(now.1, before.1, &BTreeMap::from([("a.ts".into(), was)]))
    }

    fn all() -> Vec<[Option<bool>; 4]> {
        let state = |number: usize| STATES.into_iter().cycle().nth(number).flatten();
        let all = 0..81;
        all.map(|number| [1, 3, 9, 27].map(|step| state(number / step)))
            .collect()
    }

    #[test]
    fn a_finding_is_old_in_the_function_that_had_it_and_not_in_one_that_had_none() {
        for before in all() {
            for (now, is_turned) in all()
                .into_iter()
                .flat_map(|now| [(now, false), (now, true)])
            {
                let ((was, had), (is, have)) = (text(before, false), text(now, is_turned));
                let places = |found: &BTreeMap<&str, usize>| -> Vec<(String, Location)> {
                    let one = |(name, line): (&&str, &usize)| ((*name).to_owned(), at(*line));
                    found.iter().map(one).collect()
                };
                let (had, have) = (places(&had), places(&have));
                let only = |all: &[(String, Location)]| -> Vec<Location> {
                    all.iter().map(|(_, at)| at.clone()).collect()
                };
                let found = old((&was, &only(&had)), (&is, &only(&have)));
                let told = || format!("{before:?} {now:?} {found:?}\n{was}---\n{is}");
                assert!(found.len() <= had.len(), "{}", told());
                // A function that comes while another goes can be the same one with a new name.
                for (number, (name, _)) in have.iter().enumerate() {
                    let mut states = NAMES.into_iter().zip(before);
                    let state = states.find_map(|(one, state)| state.filter(|_| one == name));
                    // One that moved to another place can stop, and a new finding never passes.
                    if let Some(has_fault) = state.filter(|fault| !is_turned || !fault) {
                        assert_eq!(found.contains(&number), has_fault, "{name}: {}", told());
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_that_can_be_more_than_one_is_old_only_when_each_had_the_finding() {
        let block = "<div\n>\n</div>\n";
        let (was, is) = (block.repeat(3), format!("<p>\n{block}</p>\n"));
        let all = [at(1), at(4), at(7)];
        assert_eq!(old((&was, &all), (&is, &[at(2)])).len(), 1);
        for left_out in 0..3 {
            let some: Vec<Location> = (0..3)
                .filter(|number| *number != left_out)
                .filter_map(|number| all.get(number).cloned())
                .collect();
            assert!(old((&was, &some), (&is, &[at(2)])).is_empty());
        }
    }

    #[test]
    fn a_line_that_the_change_writes_a_second_time_is_not_old() {
        let was = "function one() {\n  let count = 1;\n  return count;\n}\n";
        let line = "  let count = 1;\n";
        let is = was.replace(line, &line.repeat(2));
        assert_eq!(old((was, &[at(2)]), (was, &[at(2)])).len(), 1);
        assert!(old((was, &[at(2)]), (&is, &[at(2), at(3)])).is_empty());
    }

    #[test]
    fn an_equal_block_more_in_an_edited_row_is_not_old() {
        let block = "<div\n>\n</div>\n";
        let row = |count: usize, tag: &str| format!("<{tag}>\n{}</{tag}>\n", block.repeat(count));
        let places = |count: usize| -> Vec<Location> {
            (0..count).map(|number| at(2 + 3 * number)).collect()
        };
        let (three, four) = (places(3), places(4));
        assert_eq!(
            old((&row(3, "ul"), &three), (&row(3, "ol"), &three)).len(),
            3
        );
        assert!(old((&row(3, "ul"), &three), (&row(4, "ol"), &four)).is_empty());
    }

    #[test]
    fn a_second_equal_finding_on_one_line_is_not_old() {
        let line = "a(b, b);\n";
        assert_eq!(old((line, &[at(1)]), (line, &[at(1)])).len(), 1);
        assert!(old((line, &[at(1)]), (line, &[at(1), at(1)])).is_empty());
    }

    #[test]
    fn a_line_that_the_format_adds_is_a_place_and_no_line() {
        let (lines, places) = git::other_lines("a\nb\nc\n", "a\nnew\nb\nc\n");
        assert_eq!((lines, places), (BTreeSet::new(), BTreeSet::from([1])));
    }

    /// The repaired function keeps its first line, so the one with its old line is another one.
    #[test]
    fn a_line_that_stands_once_is_not_old_below_the_first_line_of_a_new_block() {
        let block = |name: &str, line: &str| format!("function {name}() {{\n  {line}\n}}\n\n");
        let was = block("size", "return value;");
        let (repaired, new) = (
            block("size", "return value.length;"),
            block("width", "return value;"),
        );
        for (is, line) in [
            (format!("{repaired}{new}"), 6),
            (format!("{new}{repaired}"), 2),
        ] {
            assert!(old((&was, &[at(2)]), (&is, &[at(line)])).is_empty(), "{is}");
        }
        // A line of another indent above it begins no block that anybody knows.
        let is = was.replace("  return", " size;\n  return");
        assert_eq!(old((&was, &[at(2)]), (&is, &[at(3)])).len(), 1);
        // The first line of the block changed, and no other block has it.
        for name in ["sizes", "size"] {
            let is = format!("start();\n{}", block(name, "return value;"));
            assert_eq!(old((&was, &[at(2)]), (&is, &[at(3)])).len(), 1, "{is}");
        }
    }

    /// Each finding once read each line, so this took minutes.
    #[test]
    fn a_long_file_of_few_texts_with_a_finding_on_each_line_is_judged_in_a_moment() {
        const LINES: usize = 40_000;
        let texts = ["a;", "b;", "c;"].into_iter().cycle();
        let mut lines: Vec<&str> = texts.take(LINES).collect();
        let base = lines.join("\n") + "\n";
        let changed = [90, LINES - 90];
        for index in changed {
            if let Some(line) = lines.get_mut(index) {
                *line = "z;";
            }
        }
        let head = lines.join("\n") + "\n";
        let all: Vec<Location> = (1..=LINES).map(at).collect();
        let start = std::time::Instant::now();
        let found = old((&base, &all), (&head, &all));
        assert_eq!(found.len(), LINES - changed.len());
        assert!(!changed.iter().any(|index| found.contains(index)));
        let time = start.elapsed();
        assert!(time < std::time::Duration::from_secs(20), "{time:?}");
    }
}
