//! Functions that start each other: each one writes to a source of the next, and the last to one of the first.

use super::code::Write;
use super::events::{Event, Fit};
use super::is_below;
use std::collections::BTreeSet;

/// What one function listens to and what it writes.
pub(super) struct Part {
    pub(super) id: String,
    pub(super) folder: String,
    /// The server project of the function, when a settings file tells it.
    pub(super) server: Option<String>,
    pub(super) events: Vec<(String, Event)>,
    pub(super) writes: Vec<Write>,
}

/// Functions that share a folder share its code, so no write there belongs to one of them.
/// Functions of two servers never start each other.
fn is_apart(one: &Part, other: &Part) -> bool {
    let is_elsewhere = one.server.is_some() && other.server.is_some() && one.server != other.server;
    !is_elsewhere
        && !is_below(&one.folder, &other.folder)
        && !is_below(&other.folder, &one.folder)
        && one.folder != other.folder
}

/// `guesses`: also a table counts that the project names beside others.
fn starts<'a>(write: &Write, next: &'a Part, guesses: bool) -> Option<&'a str> {
    let fits = |event: &Event| event.fit(write.kind, write.action, write.ids.as_ref());
    if write.is_guess && !guesses {
        return None;
    }
    let found = next.events.iter().find(|(_, one)| fits(one) == Fit::Yes)?;
    Some(&found.0)
}

fn reaches(
    all: &[Part],
    from: usize,
    to: usize,
    seen: &mut BTreeSet<usize>,
    guesses: bool,
) -> bool {
    if from == to {
        return true;
    }
    let Some(part) = all.get(from).filter(|_| seen.insert(from)) else {
        return false;
    };
    all.iter().enumerate().any(|(at, next)| {
        is_apart(part, next)
            && part
                .writes
                .iter()
                .any(|write| starts(write, next, guesses).is_some())
            && reaches(all, at, to, seen, guesses)
    })
}

/// For each write of the function `at` that starts another one which leads back to it: the write, that function and the event.
/// A write that starts its own function again has a finding of its own.
pub(super) fn find(all: &[Part], at: usize, guesses: bool) -> Vec<(&Write, &str, &str)> {
    let mut found = Vec::new();
    let Some(first) = all.get(at) else {
        return found;
    };
    for write in first
        .writes
        .iter()
        .filter(|write| starts(write, first, guesses).is_none())
    {
        let next = all.iter().enumerate().find_map(|(next, part)| {
            let event = starts(write, part, guesses).filter(|_| is_apart(first, part))?;
            reaches(all, next, at, &mut BTreeSet::new(), guesses)
                .then_some((part.id.as_str(), event))
        });
        if let Some((id, event)) = next {
            found.push((write, id, event));
        }
    }
    found
}
