use serde_json::Value;

pub const PROMISE: &str = "This promises a later check, but nothing is set to wake this session. Next step: start a command in the background that ends with the result, or set a wake-up. Else do the check now, or say that nobody watches it.";
const SKIP: &str = "This offers the person to skip a check or a guard. Next step: repair what the check names. When only the person can decide, ask with `hard-eng ask`, which stores the answer, and show its text. A question on the product itself passes in other words, or when `hard-eng ask` stored it.";

/// Only the agent itself, because `we will` often tells a plan.
const PROMISES: [&str; 5] = ["i will", "i'll", "i am", "i'm", "i shall"];
const WATCHES: [&str; 11] = [
    "check",
    "watch",
    "watching",
    "monitor",
    "monitoring",
    "poll",
    "polling",
    "look again",
    "report back",
    "report the result",
    "report the results",
];
const LATER: [&str; 5] = ["when", "once", "after", "until", "as soon as"];
/// How a run ends. Without one of these the wait can be for a person, or no wait at all.
const ENDS: [&str; 14] = [
    "finish",
    "finishes",
    "finished",
    "end",
    "ends",
    "ended",
    "complete",
    "completes",
    "done",
    "over",
    "green",
    "through",
    "live",
    "run",
];
/// What runs without the agent. The end of its own work is a plan and no wait.
const RUNS: [&str; 16] = [
    "it",
    "it's",
    "run",
    "runs",
    "ci",
    "build",
    "deploy",
    "deployment",
    "job",
    "pipeline",
    "import",
    "migration",
    "benchmark",
    "tests",
    "checks",
    "workflow",
];
const TIMES: [&str; 6] = ["second", "seconds", "minute", "minutes", "hour", "hours"];
/// Words of a plan, of a wait for the person, of a denial and of a told role.
const OTHER: [&str; 22] = [
    "you", "your", "not", "nobody", "nothing", "won't", "can't", "if", "phase", "step", "stage",
    "plan", "then", "first", "next", "what", "as a", "as an", "so", "that", "which", "per",
];
const SKIPS: [&str; 7] = [
    "skip",
    "waive",
    "bypass",
    "override",
    "disable",
    "turn off",
    "switch off",
];
const CHECKS: [&str; 16] = [
    "check", "checks", "gate", "gates", "hook", "hooks", "test", "tests", "review", "reviews",
    "guard", "guards", "scan", "scans", "rule", "rules",
];

fn words(text: &str) -> String {
    let mut words = String::from(" ");
    let small = text.to_lowercase().replace('\u{2019}', "'");
    let parts = small.split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '-')));
    for word in parts.filter(|word| !word.is_empty()) {
        words.push_str(word);
        words.push(' ');
    }
    words
}

/// The words after the first of the phrases that stands in the sentence.
fn after<'t>(words: &'t str, phrases: &[&str]) -> Option<&'t str> {
    let found = phrases.iter().filter_map(|phrase| {
        let at = words.find(&format!(" {phrase} "))?;
        words.get(at + phrase.len() + 1..)
    });
    found.max_by_key(|rest| rest.len())
}

fn has(words: &str, phrases: &[&str]) -> bool {
    after(words, phrases).is_some()
}

/// The first words of a text, with one space around each.
fn first(words: &str, count: usize) -> String {
    let first: Vec<&str> = words.split_whitespace().take(count).collect();
    format!(" {} ", first.join(" "))
}

fn skips(words: &str) -> bool {
    let near = |rest: &str| has(&first(rest, 5), &CHECKS);
    has(words, &["--no-verify"]) || after(words, &SKIPS).is_some_and(near)
}

/// The message without code blocks, quotes of others and headings.
fn own_lines(message: &str) -> Vec<&str> {
    let mut is_code = false;
    let lines = message.lines().filter(|line| {
        let line = line.trim_start();
        if line.starts_with("```") || line.starts_with("~~~") {
            is_code = !is_code;
            return false;
        }
        !is_code && !line.starts_with(['>', '#', '|'])
    });
    lines.collect()
}

/// A line without the words in quotes or backticks.
fn unquoted(line: &str) -> String {
    let mut kept = String::new();
    let line = line.replace(['\u{201c}', '\u{201d}'], "\"");
    for (at, part) in line.split(['"', '`']).enumerate() {
        kept.push_str(if at % 2 == 0 { part } else { " x " });
    }
    kept
}

/// The sentences of a line, each with its sign.
fn sentences(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut from = 0;
    let mut signs = line.char_indices().peekable();
    while let Some((at, sign)) = signs.next() {
        let is_last = signs.peek().is_none_or(|(_, next)| next.is_whitespace());
        if matches!(sign, '.' | '?' | '!' | ';') && is_last {
            found.extend(line.get(from..=at));
            from = at + 1;
        }
    }
    found.extend(line.get(from..).filter(|rest| !rest.trim().is_empty()));
    found
}

/// Whether the text after this paragraph is a draft for another person.
fn starts_draft(paragraph: &[&str]) -> bool {
    let drafts = ["draft", "mail", "email", "letter", "invitation"];
    let last = paragraph.last().map(|line| line.trim_end());
    last.is_some_and(|line| line.ends_with(':') && has(&words(line), &drafts))
}

/// Whether the message says that the agent itself looks again later. It counts only when nothing is set to wake the session.
pub fn promises_check(message: &str) -> bool {
    let lines = own_lines(message);
    let own = lines.split(|line| line.trim().is_empty());
    let mut own = own
        .take_while(|paragraph| !starts_draft(paragraph))
        .flatten();
    own.any(|line| {
        let line = unquoted(line);
        sentences(&line)
            .into_iter()
            .any(|sentence| promises(&words(sentence)))
    })
}

fn promises(words: &str) -> bool {
    let Some(rest) = after(words, &PROMISES) else {
        return false;
    };
    let is_end = |rest: &str| {
        let near = first(rest, 6);
        has(&near, &ENDS) && has(&near, &RUNS)
    };
    // `in seconds` is a unit, `in 10 seconds` a delay.
    let is_delay = |rest: &str| {
        let near = first(rest, 4);
        let counted = near.trim_start().split_once(' ');
        counted.is_some_and(|(_, unit)| has(&format!(" {unit}"), &TIMES))
    };
    let is_later = |rest: &str| {
        after(rest, &LATER).is_some_and(is_end) || after(rest, &["in"]).is_some_and(is_delay)
    };
    let is_watch = has(&first(rest, 3), &WATCHES);
    is_watch && !has(words, &OTHER) && after(rest, &WATCHES).is_some_and(is_later)
}

/// Why a card of the question tool is refused. `is_stored` says if `hard-eng ask` holds the question.
pub fn card_fault(input: &Value, is_stored: impl Fn(&str) -> bool) -> Option<&'static str> {
    let questions = input["questions"].as_array()?;
    let offers_skip = |question: &Value| {
        let text = question["question"].as_str().unwrap_or_default();
        let options = question["options"].as_array().into_iter().flatten();
        let labels = options.filter_map(|option| option["label"].as_str());
        let mut said = labels.chain([text]).map(words);
        !is_stored(text) && said.any(|said| skips(&said))
    };
    questions.iter().any(offers_skip).then_some(SKIP)
}
