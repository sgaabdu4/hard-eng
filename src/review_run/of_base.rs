use super::{Act, Change, Life, Refusal, refuse};
use crate::git::{self, Between, GitError};
use crate::review::{Finding, OF_BASE, Point};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

/// A shorter line, such as `return null;`, can stand in new code too.
const OWN_TEXT: usize = 16;

/// In small letters. The start of the reason when the reader was wrong, so there is nothing to record.
const NO_FAULT: &str = "no fault: ";

/// The code without the change. For a part, or a branch on another one, that is what landed.
pub(super) fn commit(change: &Change) -> Result<String, GitError> {
    git::landed_start(&change.top, &change.start, &change.asked)
}

/// The first finding that is no fault of the base, though the reader told it as one, and why.
pub(super) fn fault(
    change: &Change,
    findings: &[Finding],
) -> Result<Option<(usize, String)>, GitError> {
    let mut before = None;
    for (at, finding) in (1..).zip(findings) {
        if let Some(why) = fault_of(change, finding, &mut before)? {
            return Ok(Some((at, why)));
        }
    }
    Ok(None)
}

fn fault_of(
    change: &Change,
    finding: &Finding,
    before: &mut Option<Counts>,
) -> Result<Option<String>, GitError> {
    if !finding.is_of_base() {
        return Ok(finding.nearly_of_base().then(|| {
            format!("speaks of the base, and its claim does not start with `{OF_BASE}`")
        }));
    }
    let mut told = finding.claim().split('`').skip(1);
    let has_word =
        |text: Option<&str>| text.is_some_and(|text| text.contains(char::is_alphanumeric));
    if !(has_word(told.next()) && has_word(told.next())) {
        return Ok(Some(format!(
            "names no run there: after `{OF_BASE}` write the command in backticks and what it gave"
        )));
    }
    let Change { top, head, .. } = change;
    let base = commit(change)?;
    let places = || std::iter::once(finding.place()).chain(finding.other_places());
    let named: BTreeSet<&str> = places().map(|place| place.file()).collect();
    let added = git::added_between_matching(top, &base, head, |path| named.contains(path))?;
    for place in places() {
        let file = place.file();
        let Some(line) = place.line() else {
            return Ok(Some(format!("names no line of {file}")));
        };
        let text = match git::name_of(file) {
            Some(name) => git::file_at(top, head, &name)?.unwrap_or_default(),
            None => vec![],
        };
        let at = usize::try_from(line.get()).unwrap_or(usize::MAX) - 1;
        let whole = text.strip_suffix(b"\n").unwrap_or(&text);
        let Some(row) = whole
            .split(|byte| *byte == b'\n')
            .nth(at)
            .filter(|_| !text.is_empty())
        else {
            return Ok(Some(format!(
                "names line {line} of {file}, which does not exist"
            )));
        };
        let is_new = match added.get(file) {
            None => false,
            Some(Between::Added(lines)) => lines.iter().any(|(number, _)| *number == line.get()),
            Some(Between::Deleted | Between::Unknown) => true,
        };
        if !is_new {
            continue;
        }
        let has_moved = row
            .iter()
            .filter(|byte| byte.is_ascii_alphanumeric())
            .count()
            >= OWN_TEXT
            && match before {
                Some(before) => before,
                None => before.insert(counts(change, &base)?),
            }
            .is_moved(row.trim_ascii());
        if !has_moved {
            return Ok(Some(format!(
                "names line {line} of {file}, which this change writes"
            )));
        }
    }
    Ok(None)
}

/// Each line that the changed files had before the change.
/// How often each line stands in the changed files, before and after the change.
struct Counts {
    before: BTreeMap<Vec<u8>, usize>,
    after: BTreeMap<Vec<u8>, usize>,
}

impl Counts {
    /// Moved, not copied: the change took the text away where it stood as often as it wrote it.
    fn is_moved(&self, row: &[u8]) -> bool {
        let before = self.before.get(row).copied().unwrap_or(0);
        before > 0 && self.after.get(row).copied().unwrap_or(0) <= before
    }
}

fn counts(change: &Change, base: &str) -> Result<Counts, GitError> {
    let mut sides = [
        (base, BTreeMap::new()),
        (change.head.as_str(), BTreeMap::new()),
    ];
    for path in git::paths_between(&change.top, base, &change.head)? {
        for (commit, lines) in &mut sides {
            let text = git::file_at(&change.top, commit, &path)?.unwrap_or_default();
            for row in text.split(|byte| *byte == b'\n') {
                *lines.entry(row.trim_ascii().to_owned()).or_insert(0) += 1;
            }
        }
    }
    let [(_, before), (_, after)] = sides;
    Ok(Counts { before, after })
}

/// The next reader can leave such a point out, so it is recorded before another round or a case.
pub(super) fn refuse_unrecorded(life: &Life, change: &Change, act: &Act) -> Result<(), Refusal> {
    let is_next = match act {
        Act::Decline { .. } => false,
        Act::Case(_) => true,
        Act::Show | Act::Reply(_) => !life.has_read(change),
    };
    let points = life.blocking();
    let points: Vec<&Point> = points
        .iter()
        .filter(|one| one.finding.is_of_base())
        .collect();
    if !is_next || points.is_empty() {
        return Ok(());
    }
    let told: Vec<String> = points
        .iter()
        .map(|one| format!("{} ({})", one.number, one.finding.place().file()))
        .collect();
    refuse(
        format!(
            "a fault of the base is not recorded yet: point {}",
            told.join(", ")
        ),
        &recorded(&change.again),
    )
}

pub(super) fn refuse_no_record(
    life: &Life,
    point: NonZeroU32,
    reason: &str,
    again: &str,
) -> Result<(), Refusal> {
    let mut points = life.blocking().into_iter();
    if !points.any(|one| one.number == point && one.finding.is_of_base())
        || names_a_record(reason)
        || reason.to_ascii_lowercase().starts_with(NO_FAULT)
    {
        return Ok(());
    }
    refuse(
        format!(
            "point {point} is a fault of the base, and the reason does not name the place where it is recorded"
        ),
        &recorded(again),
    )
}

/// The address or the number of an issue or a request, or a card.
fn names_a_record(reason: &str) -> bool {
    let reason = reason.to_ascii_lowercase();
    let is_number = |rest: &str| rest.starts_with(|c: char| ('1'..='9').contains(&c));
    let after = |word: &str| {
        let mut rests = reason.split(word).skip(1);
        rests.any(|rest| is_number(rest.trim_start_matches([' ', ':', '#'])))
    };
    let mut addresses = reason.split("://").skip(1);
    addresses
        .any(|rest| rest.contains('/') && rest.starts_with(|c: char| c.is_ascii_alphanumeric()))
        || ["#", "card", "issue"].into_iter().any(after)
}

pub(super) fn recorded(again: &str) -> String {
    format!(
        "do not repair a fault of the base in this branch. Record it now as work of its own, with its trigger: an issue of the project (`gh issue create`) or a card. Then run `{again} --decline <point> --reason \"recorded in <address, issue 12 or card 12>\"`. When the reader was wrong, the reason starts with `{NO_FAULT}` and says what you ran and saw."
    )
}

#[test]
fn a_record_is_an_address_or_a_number() {
    for reason in [
        "recorded in #12",
        "card: 138",
        "Issue 45",
        "https://host.test/o/p/issues/3",
    ] {
        assert!(names_a_record(reason), "{reason}");
    }
    for reason in [
        "It is old.",
        "#0",
        "not recorded, see https://",
        "a card later",
        "in 138",
    ] {
        assert!(!names_a_record(reason), "{reason}");
    }
}
