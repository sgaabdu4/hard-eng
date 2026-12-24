use super::rule::{Next, Verdict, judge};
use super::store::{self, Copy, Stored};
use super::tree::{Found, Held, Tree};
use super::{Asked, now};
use crate::git;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const DAY: u64 = 86_400;
/// In seconds. An older copy hides what came out since.
const LIFE: u64 = 7 * DAY;

/// The words of a line, the most urgent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Word {
    Fault,
    Overdue,
    Due,
    Soon,
    NoRepair,
    NotKnown,
    Newest,
}

impl Word {
    fn text(self) -> &'static str {
        match self {
            Word::Fault => "fault",
            Word::Overdue => "overdue",
            Word::Due => "due",
            Word::Soon => "soon",
            Word::NoRepair => "no repair",
            Word::NotKnown => "not known",
            Word::Newest => "newest",
        }
    }
}

pub(super) struct Said {
    pub(super) lines: Vec<String>,
    pub(super) is_late: bool,
}

fn date(day: u64) -> String {
    let whole = crate::approval::date(day * DAY * 1000);
    whole.split(' ').next().unwrap_or_default().to_owned()
}

fn stored(root: &Path, asked: &Asked) -> Result<Copy, String> {
    let repair = asked.repair();
    let copy = match store::read(&store::file(root)?) {
        Stored::Copy(copy) => copy,
        Stored::None => {
            return Err(format!(
                "there is no copy of what the registries say for this project. {repair}"
            ));
        }
        Stored::Damaged(why) => {
            return Err(format!(
                "the stored copy of the versions is damaged: {why}. {repair}"
            ));
        }
    };
    match now()?.checked_sub(copy.read) {
        None => Err(format!(
            "the stored copy of the versions is from later than the clock of this machine says. {repair}"
        )),
        Some(age) if age > LIFE => Err(format!(
            "the stored copy of the versions is older than 7 days. {repair}"
        )),
        Some(_) => Ok(copy),
    }
}

pub(super) fn run(asked: &Asked) -> Result<Said, String> {
    let root = asked
        .root
        .canonicalize()
        .map_err(|error| format!("the project folder cannot be read: {error}"))?;
    let base = match &asked.base {
        None => None,
        Some(base) => {
            let commit = git::compared(&root, base).map_err(|error| error.0)?.from;
            Some(Tree::at(&root, commit)?.read())
        }
    };
    let copy = stored(&root, asked)?;
    let here = Tree::present(&root)?.read();
    Ok(verdict(&copy, &here, base.as_ref(), &asked.repair()))
}

fn verdict(copy: &Copy, here: &Found, base: Option<&Found>, repair: &str) -> Said {
    let mut rows: BTreeSet<(Word, String)> = BTreeSet::new();
    let mut counts: BTreeMap<Word, usize> = BTreeMap::new();
    let mut is_late = false;
    let mut unjudged = BTreeSet::new();
    for held in &here.held {
        let key = held.key();
        let (word, detail) = match copy.names.get(&key) {
            None => (
                Word::NotKnown,
                format!(": the last refresh did not ask for it. {repair}"),
            ),
            Some(Err(why)) => (Word::NotKnown, format!(": {why}")),
            Some(Ok(known)) => {
                is_late |= known.malware.contains(&held.version);
                if !known.judged.contains(&held.version) {
                    unjudged.insert(format!("{key} {}", held.version));
                }
                let verdict = judge(&held.version, known, &BTreeSet::new(), copy.read);
                let open = known.faults.get(&held.version);
                told(held, verdict, open)
            }
        };
        is_late |= matches!(word, Word::Fault | Word::Overdue);
        *counts.entry(word).or_default() += 1;
        if word != Word::Newest {
            let advice = match word {
                Word::NoRepair | Word::NotKnown => "",
                _ => base.map_or("", |base| advice(held, base)),
            };
            let line = format!("{} {key} in {}{detail}{advice}", word.text(), held.file);
            rows.insert((word, line));
        }
    }
    let mut lines: Vec<String> = rows.into_iter().map(|(_, line)| line).collect();
    lines.extend(here.unread.iter().map(|line| format!("not read {line}")));
    if let Some(why) = &copy.no_faults {
        lines.push(format!("the known faults are not read: {why}"));
    } else if let Some(first) = unjudged.first() {
        let count = unjudged.len();
        let word = if count == 1 { "version" } else { "versions" };
        lines.push(format!(
            "the known faults of {count} {word} in use are not known, and the first is {first}. {repair}"
        ));
    }
    let counts: Vec<String> = counts
        .into_iter()
        .map(|(word, count)| format!("{count} {}", word.text()))
        .collect();
    let counts = if counts.is_empty() {
        "no version in use is read".to_owned()
    } else {
        counts.join(", ")
    };
    lines.push(format!(
        "hard-eng versions: by the copy of {}: {counts}",
        date(copy.read / DAY)
    ));
    Said { lines, is_late }
}

fn told(held: &Held, verdict: Verdict, open: Option<&BTreeSet<String>>) -> (Word, String) {
    let from = &held.version;
    let stays = open.map_or_else(String::new, |faults| {
        format!(", and {from} has the known fault {}", listed(faults))
    });
    match verdict {
        Verdict::Newest => (Word::Newest, String::new()),
        Verdict::Soon(Next { to, day }) => (
            Word::Soon,
            format!(": {from} -> {to}, due from {}{stays}", date(day)),
        ),
        Verdict::Due {
            to,
            since,
            is_late,
            next,
        } => {
            let word = if is_late { Word::Overdue } else { Word::Due };
            let next = next.map_or_else(String::new, |Next { to, day }| {
                format!(", and {to} is due from {}", date(day))
            });
            (
                word,
                format!(": {from} -> {to}, due since {}{next}{stays}", date(since)),
            )
        }
        Verdict::Fault { to, faults } => (
            Word::Fault,
            format!(
                ": {from} -> {to}, due at once, because {from} has the known fault {}",
                listed(&faults)
            ),
        ),
        Verdict::NoRepair(faults) => (
            Word::NoRepair,
            format!(
                ": {from} has the known fault {}, and no newer release is without it",
                listed(&faults)
            ),
        ),
        Verdict::NotKnown(why) => (Word::NotKnown, format!(": {why}")),
    }
}

fn listed(faults: &BTreeSet<String>) -> String {
    const NAMED: usize = 3;
    let named: Vec<&str> = faults.iter().take(NAMED).map(String::as_str).collect();
    let end = match faults.len().saturating_sub(NAMED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!("{}{end}", named.join(", "))
}

fn advice(held: &Held, base: &Found) -> &'static str {
    let is_old = base
        .held
        .iter()
        .any(|one| (one.kind, &one.name, &one.version) == (held.kind, &held.name, &held.version));
    if is_old {
        "; the base holds it: move it in a change of its own"
    } else {
        "; this branch added it: move it in this change"
    }
}
