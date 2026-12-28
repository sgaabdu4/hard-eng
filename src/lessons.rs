//! What a project was asked to learn: each repeat, the threads that were asked, and the answer. No word of a thread is stored.

use crate::approval::now;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Answer {
    at: u64,
    /// The test or rule that makes the repeat impossible, or none where nothing has to change.
    by: Option<String>,
    reason: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lesson {
    /// The threads that were asked.
    asked: BTreeSet<String>,
    answer: Option<Answer>,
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
    /// A file that cannot be read holds no answer, so its repeats are asked once more.
    pub(crate) fn of(bytes: &[u8]) -> Lessons {
        let read = serde_json::from_slice(bytes).ok();
        let read = read.filter(|lessons: &Lessons| lessons.format == FORMAT);
        read.unwrap_or(Lessons {
            format: FORMAT,
            all: BTreeMap::new(),
        })
    }

    /// A thread is asked one time, whatever comes after it.
    pub(crate) fn has_asked(&self, thread: &str) -> bool {
        self.all
            .values()
            .any(|lesson| lesson.asked.contains(thread))
    }

    /// Right work is asked never again, and a repeat that has a check only when a thread makes it that began after the answer.
    pub(crate) fn is_ended(&self, name: &str, born: u64) -> bool {
        let answer = self.all.get(name).and_then(|lesson| lesson.answer.as_ref());
        answer.is_some_and(|answer| answer.by.is_none() || born <= answer.at)
    }

    /// Keeps that the thread is asked, and gives the line with its id and with the check that did not hold.
    pub(crate) fn ask(&mut self, name: &str, thread: &str, line: &str) -> String {
        let lesson = self.all.entry(name.to_owned()).or_default();
        lesson.asked.insert(thread.to_owned());
        let failed = lesson.answer.take().and_then(|answer| answer.by);
        let failed = failed.map(|by| format!(" ({by} was to stop this and did not, so widen it)"));
        let line = line.strip_prefix("- ").unwrap_or(line);
        format!("- {}: {line}{}", id(name), failed.unwrap_or_default())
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
        let open = self.all.iter().filter(|(_, one)| one.answer.is_none());
        open.map(|(name, _)| id(name))
    }

    pub(crate) fn answer(&mut self, name: &str, by: Option<&str>, reason: Option<&str>) {
        let lesson = self.all.entry(name.to_owned()).or_default();
        lesson.answer = Some(Answer {
            at: now(),
            by: by.map(str::to_owned),
            reason: reason.map(str::to_owned),
        });
    }

    /// One line with the counts, or none when nothing was ever asked.
    pub(crate) fn told(&self) -> Option<String> {
        let answers = || self.all.values().filter_map(|one| one.answer.as_ref());
        let checks = answers().filter(|answer| answer.by.is_some()).count();
        let right = answers().count() - checks;
        let open: Vec<&str> = self.open().collect();
        let names = match &open[..] {
            [] => String::new(),
            open => format!(" ({})", open.join(", ")),
        };
        (!self.all.is_empty()).then(|| {
            format!(
                "Lessons: {} asked, {checks} became a check, {right} needed none, {} open{names}.",
                self.all.len(),
                open.len()
            )
        })
    }
}
