//! A last message that is too long for a person is told to the agent with the next message of the person. It stops nothing.

use super::state::Slot;
use crate::approval;

/// Counted in real sessions: after a longer text people ask for simpler words many times more often than after a short one.
const MOST_WORDS: usize = 400;

/// Keeps the count of words of the message that ends the turn. Code in it is no text to read.
pub(super) fn keep(session: &str, message: &str) {
    let mut is_code = false;
    let count: usize = message
        .lines()
        .filter(|line| {
            let is_fence = line.trim_start().starts_with("```");
            is_code ^= is_fence;
            !is_code && !is_fence
        })
        .map(|line| line.split_whitespace().count())
        .sum();
    let slot = Slot::long(session);
    if count > MOST_WORDS {
        slot.keep(&count.to_string());
    } else {
        slot.forget();
    }
}

/// The line for the agent, one time and only beside words of the person.
pub(super) fn told(session: &str, words: &str) -> Option<String> {
    if approval::is_notice(words) {
        return None;
    }
    let slot = Slot::long(session);
    let count = slot.read()?;
    slot.forget();
    Some(format!(
        "Hard Eng: your last message had {count} words. People often ask again after such a long one. Give the answer first, in a few plain sentences, unless this person wants a long text."
    ))
}
