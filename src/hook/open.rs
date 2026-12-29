//! What a turn end left open and only the person saw is told to the agent beside the person's next words, before it
//! writes the next answer. It stops nothing.

use super::state::Slot;
use crate::approval;
use crate::tools::sha256_hex;

const MOST_SIGNS: usize = 400;
const FAILED: &str = "If you told the person that this work passes or is done and did not name this, correct that first.";
const OWED: &str = "Do not call this work tested before they ran.";

pub(super) enum Open {
    /// A pass with nothing owed.
    Nothing,
    /// Nothing was judged, so what was open stays open.
    Unjudged,
    /// The block itself tells the agent.
    Heard,
    /// A pass with tests that did not run.
    Owed(Words),
    Failed(Words),
}

#[derive(Clone)]
pub(super) struct Words {
    /// The same until a turn end finds something else.
    pub state: String,
    pub text: String,
}

/// Keeps the newest one of the session. Each state is told one time until a pass ends it.
pub(super) fn keep(session: &str, open: Open) {
    let waits = Slot::open(session);
    let (failed, owed) = (Slot::told_failed(session), Slot::told_owed(session));
    let (words, told, kind, end) = match open {
        Open::Unjudged => return,
        Open::Heard => return waits.forget(),
        Open::Nothing => {
            failed.forget();
            owed.forget();
            return waits.forget();
        }
        Open::Owed(words) => {
            failed.forget();
            (words, owed, "owed", OWED)
        }
        Open::Failed(words) => (words, failed, "failed", FAILED),
    };
    let state = sha256_hex(words.state.as_bytes());
    if told.read().as_ref() == Some(&state) {
        return waits.forget();
    }
    waits.keep(&format!("{kind} {state}\n{} {end}", short(&words.text)));
}

/// The first finding of a list with it, and no command: the agent has those of the checks from its rules.
fn short(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(|line| line.split("Next step: ").next().unwrap_or_default().trim())
        .filter(|line| !line.is_empty())
        .take(2)
        .collect();
    let line = lines.join(" ");
    match line.char_indices().nth(MOST_SIGNS) {
        Some((at, _)) => format!("{} (cut).", line.get(..at).unwrap_or_default()),
        None if line.ends_with('.') => line,
        None => format!("{line}."),
    }
}

/// The line for the agent, only beside words of the person.
pub(super) fn told(session: &str, words: &str) -> Option<String> {
    if approval::is_notice(words) {
        return None;
    }
    let waits = Slot::open(session);
    let kept = waits.read()?;
    waits.forget();
    let (head, line) = kept.split_once('\n')?;
    let (kind, state) = head.split_once(' ')?;
    let told = match kind {
        "owed" => Slot::told_owed(session),
        _ => Slot::told_failed(session),
    };
    told.keep(state);
    Some(format!(
        "Hard Eng, at the last turn end that it judged: {line}"
    ))
}
