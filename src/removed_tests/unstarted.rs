//! Removed cases that did not start, because a step before them such as `beforeAll` fails against the new code.
use super::{Case, Failing, Judge, Lines, Unjudged, Wanted, git, place, same_lines};
use crate::planted;
use crate::planted_run::{Bench, Tested};
use crate::report::{CaseEnd, Ended};
use crate::work::CheckError;
use std::collections::{BTreeMap, BTreeSet};

/// How Bun names a step that fails. It gives no line for it.
const STEP: &str = "(unnamed)";

/// The cases that did not start. None when no step fails, or when Bun reports a case at a line that is none of `wanted`, such as
/// one in a loop: then nobody knows which case that was.
pub(super) fn unstarted(tested: &Tested, wanted: &[Case]) -> Vec<Case> {
    let (steps, cases): (Vec<_>, Vec<_>) = tested
        .cases
        .iter()
        .partition(|case| case.name == STEP && case.line.is_none());
    let is_failed = |case: &&Ended| matches!(case.end, CaseEnd::Failed(_));
    let reported: BTreeSet<Option<u32>> = cases.iter().map(|case| case.line).collect();
    let known: BTreeSet<Option<u32>> = wanted.iter().map(|case| Some(case.line)).collect();
    if !steps.iter().any(is_failed) || !reported.is_subset(&known) {
        return Vec::new();
    }
    let mut cases = wanted.to_vec();
    cases.retain(|case| !reported.contains(&Some(case.line)));
    cases
}

/// Without the indent, so that another one makes no other line.
pub(super) fn trimmed(text: &str) -> String {
    let lines = text.lines().map(|line| line.trim().to_owned() + "\n");
    lines.collect()
}

/// The new lines in the place of one old line, each with how much it is like it, from 0 to 1.
pub(super) struct Instead {
    pub(super) file: String,
    lines: BTreeMap<u32, f64>,
}

/// From here on a new line is taken for the old one with a small change.
const LIKE: f64 = 0.6;

fn pairs(line: &str) -> BTreeSet<(char, char)> {
    let letters = || line.chars().filter(|letter| !letter.is_whitespace());
    letters().zip(letters().skip(1)).collect()
}

fn likeness(one: &BTreeSet<(char, char)>, two: &BTreeSet<(char, char)>) -> f64 {
    let count = |number: usize| f64::from(u32::try_from(number).unwrap_or(u32::MAX));
    let all = one.len() + two.len();
    if all == 0 {
        return 0.0;
    }
    2.0 * count(one.intersection(two).count()) / count(all)
}

fn in_place(places: &BTreeMap<u32, u32>, text: &str, old: u32, was: &str) -> BTreeMap<u32, f64> {
    let was = pairs(was);
    let before = places.iter().rev().find(|(_, was)| **was < old);
    let after = places.iter().find(|(_, was)| **was > old);
    let first = before.map_or(1, |(line, _)| line + 1);
    let all = (1..).zip(text.lines());
    all.skip_while(|(line, _)| *line < first)
        .take_while(|(line, _)| after.is_none_or(|(end, _)| line < end))
        .map(|(line, text)| (line, likeness(&was, &pairs(text))))
        .collect()
}

impl Judge<'_> {
    /// Takes the cases that did not start out of `kept`. `Err`: their step fails with the old code too, after it ran lines of the
    /// project.
    pub(super) fn behind_a_step(
        &mut self,
        wanted: &Wanted,
        tested: &Tested,
        kept: &mut Vec<Case>,
    ) -> Result<Result<Option<Failing>, Unjudged>, CheckError> {
        let cases = unstarted(tested, &wanted.cases);
        if cases.is_empty() {
            return Ok(Ok(None));
        }
        let lines: BTreeSet<u32> = cases.iter().map(|case| case.line).collect();
        kept.retain(|case| !lines.contains(&case.line));
        // The check never judged the cases of a step that breaks before it runs code of the project.
        if !self.runs_code(&wanted.file, &tested.lines) {
            self.unproven.extend(cases.iter().map(place));
            return Ok(Ok(None));
        }
        let mut one = Failing {
            file: wanted.file.clone(),
            ran: self.production(&self.base_run(wanted, &lines)?.lines),
            cases,
            instead: Vec::new(),
            has_started: false,
        };
        if self.add_base_lines(&mut one)? {
            return Ok(Ok(Some(one)));
        }
        Ok(Err(Unjudged(format!(
            "a step before the removed tests of {} fails in the copy also with the old code, so they prove nothing",
            wanted.file
        ))))
    }

    /// Adds what the cases ran at the base, in the lines that it has now. `false`: the step fails there too, so the copy
    /// is the cause and not the change.
    pub(super) fn add_base_lines(&self, one: &mut Failing) -> Result<bool, CheckError> {
        let Some(before) = self.run_at_base(one)? else {
            return Ok(false);
        };
        let base = &self.loaded.base;
        let moved: BTreeMap<String, String> = git::renames(&self.bench.root, base, "HEAD")?
            .into_iter()
            .collect();
        let mut kept = Lines::new();
        let mut instead = Vec::new();
        for (file, lines) in before {
            let now = moved.get(&file).unwrap_or(&file);
            let Some(new) = self.bench.text(now) else {
                continue;
            };
            let Ok(old) = String::from_utf8(git::blob_at(&self.loaded.root, base, &file)?) else {
                continue;
            };
            let places = same_lines(&trimmed(&old), &trimmed(&new));
            let olds: BTreeMap<u32, &str> = (1..).zip(old.lines()).collect();
            let now_at: BTreeMap<u32, u32> = places.iter().map(|(new, old)| (*old, *new)).collect();
            let asked = kept.entry(now.clone()).or_default();
            for line in lines {
                match now_at.get(&line) {
                    Some(line) => {
                        asked.insert(*line);
                    }
                    None => instead.push(Instead {
                        file: now.clone(),
                        lines: in_place(&places, &new, line, olds.get(&line).unwrap_or(&"")),
                    }),
                }
            }
        }
        for (file, lines) in self.production(&kept) {
            one.ran.entry(file).or_default().extend(lines);
        }
        instead.retain(|one| {
            let lines = Lines::from([(one.file.clone(), one.lines.keys().copied().collect())]);
            !self.production(&lines).is_empty()
        });
        one.instead = instead;
        Ok(true)
    }
}

impl Failing {
    /// Of the new lines in the place of an old one, the one that is most like it. When none is, one that a test that stays
    /// runs. A line that no such test runs counts only when it can hold a fault.
    pub(super) fn ask_instead(&mut self, bench: &Bench<'_>, stay: &Lines) {
        let mut faulty: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
        for one in &self.instead {
            let lines = one.lines.keys().copied();
            faulty.entry(one.file.clone()).or_default().extend(lines);
        }
        for (file, lines) in &mut faulty {
            let text = bench.text(file);
            let faults = text.and_then(|text| planted::faults(file, &text, lines).ok());
            *lines = faults
                .into_iter()
                .flatten()
                .map(|fault| fault.line)
                .collect();
        }
        for Instead { file, lines } in std::mem::take(&mut self.instead) {
            let is_in =
                |all: &Lines, line: &u32| all.get(&file).is_some_and(|all| all.contains(line));
            let most = |is_one: &dyn Fn(&u32) -> bool| {
                let all = lines.iter().filter(|(line, _)| is_one(line));
                all.max_by(|one, two| one.1.total_cmp(two.1).then(two.0.cmp(one.0)))
            };
            let asked = most(&|line| is_in(stay, line) || is_in(&faulty, line));
            let asked = match asked {
                Some((_, like)) if *like < LIKE => most(&|line| is_in(stay, line)).or(asked),
                _ => asked,
            };
            if let Some((line, _)) = asked {
                self.ran.entry(file.clone()).or_default().insert(*line);
            }
        }
    }

    pub(super) fn in_words(&self, message: String) -> String {
        let of_step = "a step before it fails against the new code, so it did not start";
        match self.has_started {
            true => message,
            false => message.replacen("it fails against the new code", of_step, 1),
        }
    }
}
