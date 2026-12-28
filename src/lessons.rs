//! What a project was asked to learn: each repeat, the threads that were asked, and the answer. No word of a thread is stored, only the reason that an agent gave.

use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

const FORMAT: u32 = 1;
/// The time that the first thread that is asked has for its answer, before another one is asked too.
const TURN: u64 = 24 * 60 * 60;
const MOST_REASONS: usize = 10;

/// Where the check of an answer was when the repeat came.
#[derive(Clone, Copy)]
pub(crate) enum Check {
    There,
    Missing,
    /// It had no chance yet, or nobody can say.
    Unknown,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Answer {
    /// The second of the answer.
    pub at: u64,
    /// The test, by its path from the top of the repository, or the rule that makes the repeat impossible, or none where nothing has to change.
    pub by: Option<String>,
    /// The id of that file as Git counts it, or none for a rule.
    pub blob: Option<String>,
    pub reason: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lesson {
    /// The threads that were asked.
    asked: BTreeSet<String>,
    /// The second of the last question.
    asked_at: u64,
    answer: Option<Answer>,
    /// The repeat came after the answer all the same.
    is_open_again: bool,
}

impl Lesson {
    fn is_open(&self) -> bool {
        self.answer.is_none() || self.is_open_again
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lessons {
    format: u32,
    all: BTreeMap<String, Lesson>,
}

fn id(name: &str) -> &str {
    name.get(..8).unwrap_or(name)
}

impl Lessons {
    /// A broken file holds no answer, so its repeats are asked once more. None for the file of a newer version, which has to stay.
    pub(crate) fn of(bytes: &[u8]) -> Option<Lessons> {
        #[derive(Deserialize)]
        struct Named {
            format: u32,
        }
        let named = serde_json::from_slice::<Named>(bytes);
        if named.is_ok_and(|named| named.format > FORMAT) {
            return None;
        }
        let read = serde_json::from_slice(bytes).ok();
        let read = read.filter(|lessons: &Lessons| lessons.format == FORMAT);
        Some(read.unwrap_or(Lessons {
            format: FORMAT,
            all: BTreeMap::new(),
        }))
    }

    /// A thread is asked one time, whatever comes after it.
    pub(crate) fn has_asked(&self, thread: &str) -> bool {
        self.all
            .values()
            .any(|lesson| lesson.asked.contains(thread))
    }

    /// What the question adds on the last answer, or none when it is not to be asked: right work never, another thread was just asked, or the check had no chance.
    pub(crate) fn added(
        &self,
        name: &str,
        now: u64,
        check: impl Fn(&Answer, &str) -> Check,
    ) -> Option<String> {
        let Some(lesson) = self.all.get(name) else {
            return Some(String::new());
        };
        if lesson.is_open() && now < lesson.asked_at + TURN {
            return None;
        }
        let Some(answer) = &lesson.answer else {
            return Some(String::new());
        };
        let by = answer.by.as_ref()?;
        match check(answer, by) {
            Check::There => Some(format!(
                " ({by} was there and did not stop it, so widen it)"
            )),
            Check::Missing => Some(format!(
                " ({by} was not there, so land it or give another answer)"
            )),
            Check::Unknown => None,
        }
    }

    /// Keeps that the thread is asked, and gives the line with its id.
    pub(crate) fn ask(&mut self, name: &str, thread: &str, line: &str, now: u64) -> String {
        let lesson = self.all.entry(name.to_owned()).or_default();
        lesson.asked.insert(thread.to_owned());
        lesson.asked_at = now;
        lesson.is_open_again = lesson.answer.is_some();
        let line = line.strip_prefix("- ").unwrap_or(line);
        format!("- {}: {line}", id(name))
    }

    /// The whole name of the lesson with this id.
    pub(crate) fn named(&self, wanted: &str) -> Result<String, String> {
        let found = self.all.keys().find(|name| id(name) == wanted);
        found.cloned().ok_or_else(|| {
            let known: Vec<&str> = self.open().collect();
            let known = match &known[..] {
                [] => "none is open".to_owned(),
                known => format!("open are {}", known.join(", ")),
            };
            format!("no lesson has the id {wanted:?}: {known}. Next step: take the id from the question at the turn end.")
        })
    }

    fn open(&self) -> impl Iterator<Item = &str> {
        let open = self.all.iter().filter(|(_, one)| one.is_open());
        open.map(|(name, _)| id(name))
    }

    pub(crate) fn answer(&mut self, name: &str, answer: Answer) {
        let lesson = self.all.entry(name.to_owned()).or_default();
        lesson.answer = Some(answer);
        lesson.is_open_again = false;
    }

    /// The counts, with each reason why nothing had to change, or none when nothing was ever asked.
    pub(crate) fn told(&self) -> Option<String> {
        let ended = || self.all.iter().filter(|(_, one)| !one.is_open());
        let answers = || ended().filter_map(|(name, one)| Some((name, one.answer.as_ref()?)));
        let checks = answers().filter(|(_, one)| one.by.is_some()).count();
        let mut right: Vec<_> = answers()
            .filter_map(|(name, one)| Some((one.at, id(name), one.reason.as_ref()?)))
            .collect();
        right.sort_by_key(|(at, ..)| Reverse(*at));
        let open: Vec<&str> = self.open().collect();
        let names = match &open[..] {
            [] => String::new(),
            open => format!(" ({})", open.join(", ")),
        };
        let mut told = format!(
            "Lessons: {} asked, {checks} became a check, {} needed none, {} open{names}.",
            self.all.len(),
            right.len(),
            open.len()
        );
        for (_, id, reason) in right.iter().take(MOST_REASONS) {
            told.push_str(&format!("\n- {id} needed none: {reason}"));
        }
        (!self.all.is_empty()).then_some(told)
    }
}
