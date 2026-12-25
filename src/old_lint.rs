//! Lint findings that a change did not bring: counted and told, never a stop.
mod places;

use crate::git::{self, Change};
use crate::jobs;
use crate::report::{Location, Outcome};
use crate::work::{CheckError, TempFolder, io};
use places::Places;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// The entry of the report with the old findings.
const COUNT: &str = "old_findings";

/// How many of the findings to name, so a person can look at them.
const NAMED: usize = 3;

/// A file, a line of it, a rule and what the finding says.
type Key<'a> = (&'a str, u32, &'a str, &'a str);

/// A file on the base commit, and where the lines of the present one stood there.
struct Was {
    file: String,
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
fn weigh(now: &[Location], before: &[Location], was: &BTreeMap<String, Was>) -> BTreeSet<usize> {
    let had = counted(before.iter());
    let have = counted(now.iter());
    let is_old = |at: &Location| {
        let line = at.line?;
        let (rule, said) = (at.rule.as_deref()?, at.message.as_deref()?);
        let count = have.get(&(at.file.as_str(), line, rule, said))?;
        let Was { file, places } = was.get(&at.file)?;
        let old = places.of(line);
        let is_there = |old: &u32| had.get(&(file.as_str(), *old, rule, said)) >= Some(count);
        Some(!old.is_empty() && old.iter().all(is_there))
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

/// The lint report without the old findings, which it only counts. `lint` judges these files in
/// another folder. None leaves the report as it is.
pub(crate) fn without_old(
    root: &Path,
    base: &str,
    changes: &[Change],
    (report, found): (&[u8], &[Location]),
    lint: impl FnOnce(&Path, &[String]) -> Result<Outcome, CheckError>,
) -> Result<Option<Vec<u8>>, CheckError> {
    let named: BTreeSet<&str> = found.iter().map(|at| at.file.as_str()).collect();
    let moved = renamed(root, base, changes, &named)?;
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).ok();
    let mut was = BTreeMap::new();
    let folder = TempFolder::create("hard-eng-lint")?;
    for file in named {
        let from = moved.get(file).map_or(file, String::as_str);
        let now = git::read_project_file(root, file).and_then(text);
        let before = git::file_at(root, base, from)?.and_then(text);
        if let (Some(now), Some(before)) = (now, before) {
            let copy = folder.path().join(from);
            fs::create_dir_all(copy.parent().unwrap_or(folder.path())).map_err(io)?;
            fs::write(copy, &before).map_err(io)?;
            let places = Places::new(&before, &now);
            let file = file.to_owned();
            let from = from.to_owned();
            was.insert(file, Was { file: from, places });
        }
    }
    if was.is_empty() {
        return Ok(None);
    }
    let files: Vec<String> = was.values().map(|was| was.file.clone()).collect();
    let Outcome::Findings { locations, .. } = lint(folder.path(), &files)? else {
        return Ok(None);
    };
    let old = weigh(found, &locations, &was);
    let read = |error: serde_json::Error| CheckError(format!("the lint report: {error}"));
    let mut body: serde_json::Value = serde_json::from_slice(report).map_err(read)?;
    let Some(all) = body["diagnostics"].as_array_mut() else {
        return Ok(None);
    };
    if old.is_empty() || all.len() != found.len() {
        return Ok(None);
    }
    let mut number = 0..;
    all.retain(|_| number.next().is_none_or(|number| !old.contains(&number)));
    let places: Vec<String> = old
        .iter()
        .filter_map(|number| found.get(*number))
        .take(NAMED)
        .map(|at| {
            let (line, rule) = (at.line.unwrap_or_default(), at.rule.as_deref());
            format!("{}:{line} {}", at.file, rule.unwrap_or_default())
        })
        .collect();
    body[COUNT] = serde_json::json!({ "count": old.len(), "places": places });
    Ok(Some(serde_json::to_vec(&body).map_err(read)?))
}

/// The line about the findings that the report only counts. It is in the report, so a stored report
/// tells it again.
pub(crate) fn note(report: &Path) -> Option<String> {
    let body: serde_json::Value = serde_json::from_slice(&fs::read(report).ok()?).ok()?;
    let told = body.get(COUNT)?;
    let count = told.get("count")?.as_u64()?;
    let places: Vec<&str> = told
        .get("places")?
        .as_array()?
        .iter()
        .filter_map(|one| one.as_str())
        .collect();
    let more = count.saturating_sub(places.len().try_into().ok()?);
    Some(crate::plain::one_line(&format!(
        "{}: {} on lines that this change did not add, with the same finding there on the base commit: {}{}",
        jobs::LINT,
        crate::whole::some(count, "old finding"),
        places.join(", "),
        if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        }
    )))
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
    fn a_second_equal_finding_on_one_line_is_not_old() {
        let line = "a(b, b);\n";
        assert_eq!(old((line, &[at(1)]), (line, &[at(1)])).len(), 1);
        assert!(old((line, &[at(1)]), (line, &[at(1), at(1)])).is_empty());
    }
}
