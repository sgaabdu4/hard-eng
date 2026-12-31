//! A last message that says Hard Eng was wrong and names no issue of it: the agent files one, once in a session.

use super::state::Slot;

const NAMES: [&str; 3] = ["hard eng", "hard-eng", "hardeng"];
/// Words after the name, or after its owner form and one more word, that tell of a fault of Hard Eng.
const AFTER_NAME: [&str; 6] = [
    " was wrong",
    " is wrong",
    " wrongly",
    " limitation",
    " has a bug",
    " gave a false",
];
/// Words before the name that tell of a fault of Hard Eng.
const BEFORE_NAME: [&str; 6] = [
    "worked around ",
    "work around ",
    "workaround for ",
    "false positive of ",
    "false positive from ",
    "fault of ",
];
const ISSUES: &str = "github.com/sgaabdu4/hard-eng/issues/";

/// The words of the block, when the message tells of a fault of Hard Eng with no link to an issue. Only one block in a
/// session, and none in a turn that a block started, so that it never costs more than one turn.
pub(super) fn reminder(session: &str, message: &str, is_continued: bool) -> Option<String> {
    if is_continued || !tells(message) {
        return None;
    }
    let slot = Slot::own_fault(session);
    if slot.read().is_some() || !slot.keep("told") {
        return None;
    }
    Some("Hard Eng: your last message says that Hard Eng was wrong, or that you worked around it, and links no issue. Run `hard-eng read learn` and file the issue it names, with made-up steps and no path, code, name or error text of this project, then link it in your answer.".into())
}

/// The prose of the message, in small letters, with the text in backticks and code blocks left out. After a mark
/// that nothing closes, the rest is prose.
fn prose(message: &str) -> String {
    let outside = |text: &str, mark: &str| -> Vec<String> {
        let parts: Vec<&str> = text.split(mark).collect();
        let is_open = parts.len().is_multiple_of(2);
        let last = parts.len() - 1;
        let kept = parts.iter().enumerate();
        let kept = kept.filter(|(place, _)| place.is_multiple_of(2) || is_open && *place == last);
        kept.map(|(_, part)| (*part).to_owned()).collect()
    };
    let mut out = String::new();
    for part in outside(message, "```") {
        outside(&part, "`")
            .iter()
            .for_each(|words| out.push_str(words));
    }
    out.to_lowercase().replace('\u{2019}', "'")
}

/// Words that end at `at`: no letter, digit or `-` follows them.
fn ends(text: &str, at: usize) -> bool {
    text.get(at..)
        .and_then(|rest| rest.chars().next())
        .is_none_or(|next| !next.is_alphanumeric() && next != '-')
}

/// A no, not or n't in the three words before `at`.
fn is_denied(text: &str, at: usize) -> bool {
    let before = text.get(..at).unwrap_or_default();
    before.split_whitespace().rev().take(3).any(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'');
        word == "no" || word == "not" || word.ends_with("n't")
    })
}

fn tells(message: &str) -> bool {
    let raw = message.to_lowercase();
    let is_linked = raw
        .split(ISSUES)
        .skip(1)
        .any(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    let text = prose(message);
    let found = |name: &str| {
        text.match_indices(name).any(|(at, _)| {
            let end = at + name.len();
            let rest = text.get(end..).unwrap_or_default();
            // The name is a whole word: not "hard engine", not a file such as "hard-eng.json".
            let starts = text
                .get(..at)
                .and_then(|head| head.chars().next_back())
                .is_none_or(|last| !last.is_alphanumeric() && last != '-' && last != '_');
            let is_file = rest
                .strip_prefix('.')
                .and_then(|more| more.chars().next())
                .is_some_and(char::is_alphanumeric);
            if !starts || !ends(&text, end) || is_file {
                return false;
            }
            // The owner form names a part of Hard Eng first: "hard eng's guard was wrong", or "hard eng's limitation".
            // Only there may one more word stand between the name and the words of a fault.
            let (rest, end, is_owner) = match rest.strip_prefix("'s ") {
                Some(part) => (part, end + 3, true),
                None => (rest, end, false),
            };
            let after = |rest: &str, end: usize| {
                AFTER_NAME.iter().any(|words| {
                    let words = words.trim_start();
                    let skip = rest.len() - rest.trim_start().len();
                    rest.trim_start().starts_with(words) && ends(&text, end + skip + words.len())
                })
            };
            let next_word = rest
                .split_once(' ')
                .filter(|_| is_owner)
                .map(|(word, more)| (more, end + word.len() + 1));
            let is_after =
                after(rest, end) || next_word.is_some_and(|(more, end)| after(more, end));
            let is_before = BEFORE_NAME.iter().any(|words| {
                let head = text.get(..at).unwrap_or_default();
                head.ends_with(words) && !is_denied(&text, at - words.len())
            });
            is_after && !is_denied(&text, at) || is_before
        })
    };
    !is_linked && NAMES.iter().any(|name| found(name))
}

#[cfg(test)]
mod tests {
    use super::tells;

    #[test]
    fn a_fault_of_hard_eng_with_no_issue_is_found_in_the_prose_of_the_message() {
        for said in [
            "Done. Hard Eng was wrong about the answer, so I went on.",
            "I worked around hard-eng's guard.",
            "Hard Eng\u{2019}s guard wrongly blocked the push.",
            "This is a limitation of hard eng: hard eng limitation noted.",
            "Hard Eng's limitation stopped me.",
            "I ran `cargo test and then Hard Eng was wrong about X.",
        ] {
            assert!(tells(said), "{said}");
        }
        for said in [
            "Hard Eng was wrong: https://github.com/sgaabdu4/hard-eng/issues/2104",
            "Hard Eng was wrong, see https://github.com/sgaabdu4/hard-eng/issues/new?title=x",
            "Hard Eng found a bug in the login page.",
            "Hard Eng couldn't find any fault; all checks pass.",
            "I worked around hard-coded paths.",
            "The log says `hard-eng was wrong` there.",
            "```\nhard eng is wrong\n```",
            "Hard Eng was wrong, filed `https://github.com/sgaabdu4/hard-eng/issues/2104`.",
            "Hard Eng has a bug-finding job.",
            "This is no fault of Hard Eng.",
            "There is no need to work around Hard Eng.",
            "It is not that Hard Eng was wrong.",
            "The not_judged entry in hard-eng.json was wrong, so I fixed it.",
            "The hard engine was wrong about the load.",
            "A hard engineering choice was wrong.",
            "Hard Eng output was wrong here.",
        ] {
            let is_told = said.contains("issues/new");
            assert_eq!(tells(said), is_told, "{said}");
        }
    }
}
