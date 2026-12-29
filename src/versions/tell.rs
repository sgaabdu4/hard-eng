use super::age::Ages;
use super::holds::{self, Hold, Holds, Judged};
use super::rule::{DAY, Known, Next, Verdict};
use super::store::{self, Copy, Stored};
use super::tree::{Bar, Found, From, Held, Kind, Tree};
use super::{Asked, now, program};
use crate::git;
use crate::plain::first_of;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// In seconds. An older copy hides what came out since.
const LIFE: u64 = 7 * DAY;

/// The words of a line, the most urgent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Word {
    Fault,
    Overdue,
    Due,
    Soon,
    Held,
    Differs,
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
            Word::Held => "held",
            Word::Differs => "pin and comment differ",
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

pub(super) fn date(day: u64) -> String {
    let whole = crate::approval::date(day * DAY * 1000);
    whole.split(' ').next().unwrap_or_default().to_owned()
}

pub(super) fn stored(root: &Path, asked: &Asked) -> Result<Copy, String> {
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
    let holds = holds::read(&root, copy.read / DAY);
    Ok(verdict(
        &copy,
        &here,
        base.as_ref(),
        (&holds, &Ages::read(&root, &here), &asked.repair()),
    ))
}

/// The lines that differ only in their place are one line with all places.
type Rows = BTreeMap<(Word, String, String), Vec<String>>;

fn verdict(
    copy: &Copy,
    here: &Found,
    base: Option<&Found>,
    (holds, ages, repair): (&Holds, &Ages<'_>, &str),
) -> Said {
    let mut rows = Rows::new();
    let mut is_late = false;
    let mut unjudged = BTreeSet::new();
    let mut dates = Vec::new();
    for held in &here.held {
        let key = held.key();
        let mut add = |word: Word, detail: String| {
            is_late |= matches!(word, Word::Fault | Word::Overdue) && !program::is_own(held);
            let places = rows.entry((word, key.clone(), detail)).or_default();
            let place = held.place();
            if !places.contains(&place) {
                places.push(place);
            }
        };
        let known = match copy.names.get(&key) {
            None => {
                add(
                    Word::NotKnown,
                    format!(": the last refresh did not ask for it. {repair}"),
                );
                continue;
            }
            Some(Err(why)) => {
                add(Word::NotKnown, format!(": {why}"));
                continue;
            }
            Some(Ok(known)) => known,
        };
        dates.extend(program::age(held, known));
        let Judged {
            verdict,
            kept,
            hold,
            fault,
        } = holds.judge(held, known, (ages, copy.read));
        if let Some(kept) = kept {
            add(Word::Held, stops(held, kept));
        }
        if let Some(hold) = hold {
            add(Word::Held, waits(held, hold));
        }
        // Beside the fault only another release counts, that the hold does not touch.
        let is_offer = matches!(verdict, Verdict::Due { .. } | Verdict::Soon(_));
        let rest = (fault.is_none() || is_offer).then_some(verdict);
        let mut is_open = false;
        for verdict in fault.into_iter().chain(rest) {
            let (word, mut detail) = told(held, verdict, known);
            if matches!(word, Word::Fault | Word::Overdue | Word::Due | Word::Soon) {
                detail.push_str(base.map_or("", |base| advice(held, base)));
            }
            is_open |= word == Word::NotKnown && known.faults.contains_key(&held.version);
            if word != Word::Newest || hold.is_none() && kept.is_none() {
                add(word, detail);
            }
        }
        if let Some(detail) = differs(held, known) {
            add(Word::Differs, detail);
        }
        is_late |= is_open || known.malware.contains(&held.version);
        if held.kind == Kind::Package && !known.judged.contains(&held.version) {
            unjudged.insert(format!("{key} {}", held.version));
        }
    }
    let mut counts: BTreeMap<Word, usize> = BTreeMap::new();
    let mut lines = Vec::new();
    for ((word, key, detail), places) in rows {
        *counts.entry(word).or_default() += 1;
        if word != Word::Newest {
            let places = places.join(", ");
            lines.push(format!("{} {key} in {places}{detail}", word.text()));
        }
    }
    lines.extend(dates);
    lines.extend(here.notes.iter().chain(&holds.notes).cloned());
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

fn waits(held: &Held, hold: &Hold) -> String {
    let Hold {
        version,
        until,
        reason,
        ..
    } = hold;
    format!(
        ": {} -> {version} waits until {until}: {reason}",
        held.version
    )
}

fn stops(held: &Held, (release, bar): (&str, Bar<'_>)) -> String {
    let why = match bar {
        Bar::User(need) => format!(
            "{} asks for {} and gets this version by an override",
            need.owner, need.range
        ),
        Bar::Key(versions) => format!("its override is for {versions} alone"),
    };
    format!(": {} -> {release} waits, because {why}", held.version)
}

/// The line for a known fault that a move leaves behind, because the users of an override do not take its repair.
pub(super) fn left(held: &Held, kept: (&str, Bar<'_>)) -> String {
    let (key, version) = (held.key(), &held.version);
    format!(
        "fault {key} stays{}. {version} has a known fault, so move it again when that has changed",
        stops(held, kept)
    )
}

/// The line for a name that a person wants to move and that is not due.
pub(super) fn stays(
    held: &Held,
    Judged {
        verdict,
        kept,
        hold,
        ..
    }: Judged<'_>,
    known: &Known,
) -> String {
    let (word, detail) = match (hold, kept) {
        (Some(hold), _) => (Word::Held, waits(held, hold)),
        (None, Some(kept)) => (Word::Held, stops(held, kept)),
        (None, None) => told(held, verdict, known),
    };
    format!("{} {}{detail}", word.text(), held.key())
}

/// A pin whose comment names another commit, or none that is there.
fn differs(held: &Held, known: &Known) -> Option<String> {
    let From::Host { commit } = &held.from else {
        return None;
    };
    let tag = &held.version;
    match known.commits.get(tag) {
        Some(named) if named.eq_ignore_ascii_case(commit) => None,
        Some(named) => Some(format!(
            ": {tag} is the commit {named}, and the pin is {commit}"
        )),
        None => Some(format!(
            ": the commit of {tag} is not known, because the tag is gone or came after the last refresh, and the pin is {commit}"
        )),
    }
}

fn told(held: &Held, verdict: Verdict, known: &Known) -> (Word, String) {
    let from = &held.version;
    let commit = |tag: &str| {
        let commit = known.commits.get(tag);
        commit.map_or_else(String::new, |commit| format!(" ({commit})"))
    };
    let stays = known.faults.get(from).map_or_else(String::new, |faults| {
        format!(", and {from} has the known fault {}", listed(faults))
    });
    match verdict {
        Verdict::Newest => (Word::Newest, String::new()),
        Verdict::Soon(Next { to, day }) => (
            Word::Soon,
            format!(
                ": {from} -> {to}{}, due from {}{stays}",
                commit(&to),
                date(day)
            ),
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
                format!(
                    ": {from} -> {to}{}, due since {}{next}{stays}",
                    commit(&to),
                    date(since)
                ),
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
        Verdict::NotKnown(why) => (Word::NotKnown, format!(": {why}{stays}")),
    }
}

fn listed(faults: &BTreeSet<String>) -> String {
    const NAMED: usize = 3;
    first_of(&Vec::from_iter(faults), NAMED)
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
