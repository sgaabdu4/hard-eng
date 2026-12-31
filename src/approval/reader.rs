use super::question::{Kind, Question};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// What the words of an answer mean for one question.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Verdict {
    Option(usize),
    Refusal,
}

const AGREE: [&str; 28] = [
    "sure",
    "yes thanks",
    "yes thank you",
    "yes",
    "y",
    "yep",
    "yeah",
    "yes please",
    "yes do it",
    "yes go ahead",
    "yes proceed",
    "yes approved",
    "yes i approve",
    "yes i agree",
    "ok",
    "okay",
    "ok go ahead",
    "ok do it",
    "go ahead",
    "please go ahead",
    "do it",
    "please do",
    "proceed",
    "approved",
    "approve",
    "i approve",
    "agreed",
    "i agree",
];

/// Phrases that can also mean agreement with a recommended no.
const LOOSE: [&str; 5] = ["ok", "okay", "agreed", "i agree", "yes i agree"];

const REFUSE: [&str; 20] = [
    "no",
    "n",
    "nope",
    "no thanks",
    "no thank you",
    "no do not",
    "no don't",
    "do not",
    "don't",
    "do not do it",
    "don't do it",
    "no don't do it",
    "no do not do it",
    "not approved",
    "i do not approve",
    "i don't approve",
    "declined",
    "decline",
    "rejected",
    "reject",
];

/// The words without case, commas, a closing sign and the kind of quote.
pub(crate) fn plain(words: &str) -> String {
    let words = words
        .to_lowercase()
        .replace('\u{2019}', "'")
        .replace(',', " ");
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    words.trim_end_matches(['.', '!']).trim_end().to_owned()
}

pub(crate) fn agrees(plain: &str) -> bool {
    AGREE.contains(&plain)
}

/// The number that stands alone, such as `2`, `2)`, `#2` or `option 2`.
pub(super) fn number(plain: &str) -> Option<usize> {
    let text = plain.strip_suffix(" please").unwrap_or(plain);
    let text = text.strip_prefix("option ").unwrap_or(text);
    let text = text.strip_prefix('#').unwrap_or(text);
    let text = text.strip_suffix(')').unwrap_or(text);
    let is_number = !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    is_number.then(|| text.parse().ok()).flatten()
}

/// Whether the words answer some question, whatever its labels are.
pub(super) fn is_answer(words: &str) -> bool {
    let words = plain(words);
    number(&words).is_some() || agrees(&words) || REFUSE.contains(&&*words)
}

/// The option whose label the words are, and nothing else.
pub(super) fn by_label(question: &Question, words: &str) -> Option<Verdict> {
    let words = plain(words);
    let mut options = question.options.iter();
    let at = options.position(|option| plain(&option.label) == words)?;
    Some(Verdict::Option(at + 1))
}

/// The answer, or none when the words are not clearly one.
pub(super) fn read(question: &Question, words: &str) -> Option<Verdict> {
    if let Some(verdict) = by_label(question, words) {
        return Some(verdict);
    }
    let words = plain(words);
    if let Some(number) = number(&words) {
        return question.option(number).map(|_| Verdict::Option(number));
    }
    if agrees(&words) {
        return match question.kind {
            Kind::Choice => Some(Verdict::Option(question.recommended)),
            Kind::Act if question.recommended != 1 && LOOSE.contains(&&*words) => None,
            Kind::Act => Some(Verdict::Option(1)),
        };
    }
    REFUSE.contains(&&*words).then_some(Verdict::Refusal)
}

/// The id of a question at the start of the words, with the words after it.
pub(super) fn named(words: &str) -> Option<(String, &str)> {
    const AROUND: [char; 8] = ['`', ':', ',', '"', '\'', '*', '(', ')'];
    let words = words.trim().trim_start_matches(['-', '*', ' ']);
    let (first, rest) = words.split_once(char::is_whitespace).unwrap_or((words, ""));
    let id = id(first.trim_matches(AROUND))?;
    Some((id, rest.trim().trim_end_matches(['`', '"', '\'', '*'])))
}

/// The word, when it has the form of an id.
pub(super) fn id(word: &str) -> Option<String> {
    let is_id = word.len() == 8 && word.chars().all(|c| c.is_ascii_hexdigit());
    is_id.then(|| word.to_lowercase())
}

const NOTICES: [&str; 9] = [
    "another claude session sent a message",
    "a message from another claude session",
    "this is from another claude session",
    "a peer session sent a message",
    "the coordinator sent a message",
    "activity was observed in the bound conversation",
    "activity in the bound conversation",
    "delegated task node:delegated-task:",
    "[request interrupted by user",
];

/// What a client says of the sender, in the brackets that open a message.
const SENDERS: [&str; 7] = [
    "not the user",
    "not user input",
    "not from the user",
    "sent this message",
    "sent to claude",
    "t3 code: scheduled task",
    "t3 code: the agent in t3 thread",
];

/// The first line of a harness's news about a pull request, which can hold the words of each comment.
fn is_news(start: &str) -> bool {
    let line = start.lines().next().unwrap_or_default();
    line.starts_with("update on pull request #")
        && line.ends_with(", which t3 code is watching for you:")
        || line.starts_with("pull request #") && line.ends_with(", so t3 code stopped watching it.")
}

/// The tags of a client. Each other tag is text of the person, such as markup.
const TAGS: [&str; 10] = [
    "task-notification",
    "cross-session-message",
    "system-reminder",
    "system-note",
    "coordinator-relay",
    "relay",
    "agent-message",
    "teammate-message",
    "channel",
    "wake",
];

/// Words that a client wrote around a message of another agent, a task or a tool.
pub(crate) fn is_notice(words: &str) -> bool {
    let words = words.trim_start().to_lowercase();
    let mut rest = words.as_str();
    if let Some((mark, after)) = words
        .strip_prefix('[')
        .and_then(|text| text.split_once(']'))
    {
        if SENDERS.iter().any(|sign| mark.contains(sign)) {
            return true;
        }
        rest = after.trim_start();
    }
    let tag = rest.strip_prefix('<').unwrap_or_default();
    let tag = tag.split(|c: char| c.is_whitespace() || c == '>').next();
    tag.is_some_and(|tag| TAGS.contains(&tag))
        || NOTICES.iter().any(|notice| words.starts_with(notice))
        || is_news(&words)
}

/// The prompts that the tool calls of one row of a session record gave.
pub(crate) fn prompts(row: &Value) -> impl Iterator<Item = &str> {
    let parts = row.pointer("/message/content").and_then(Value::as_array);
    parts
        .into_iter()
        .flatten()
        .filter(|part| part["type"] == "tool_use")
        .filter_map(|part| part.pointer("/input/prompt").and_then(Value::as_str))
}

/// Whether a tool call of this session gave the same words as a prompt, such as a scheduled task.
pub(super) fn is_scheduled(transcript: &Path, words: &str) -> bool {
    let Ok(file) = File::open(transcript) else {
        return false;
    };
    let is_same = |line: &[u8]| {
        let Ok(text) = std::str::from_utf8(line) else {
            return false;
        };
        if !(text.contains("\"tool_use\"") && text.contains("\"prompt\"")) {
            return false;
        }
        let entry: Value = serde_json::from_str(text).unwrap_or_default();
        prompts(&entry).any(|own| own.trim() == words.trim())
    };
    let lines = BufReader::new(file).split(b'\n');
    lines.map_while(Result::ok).any(|line| is_same(&line))
}
