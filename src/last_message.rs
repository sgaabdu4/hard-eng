use serde_json::Value;

pub const PROMISE: &str = "This promises a later check, but nothing is set to wake this session. Next step: start a command in the background that ends with the result, or set a wake-up. Else do the check now, or say that nobody watches it.";
pub const HELPER: &str = "Only the session that the person talks to asks them. Next step: report the question, the options and your recommendation to the session that started you, and go on with work that does not need the answer.";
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

fn offers(words: &str) -> bool {
    let near = |rest: &str| has(&first(rest, 5), &CHECKS);
    after(words, &SKIPS).is_some_and(near)
}

fn skips(words: &str) -> bool {
    has(words, &["--no-verify"]) || offers(words)
}

/// The column of the first character that is no space. A tab goes to the next fourth column.
fn indent(line: &str) -> usize {
    let spaces = line.chars().take_while(|c| matches!(c, ' ' | '\t'));
    spaces.fold(0, |at, c| at + if c == '\t' { 4 - at % 4 } else { 1 })
}

/// The column of the text after the marker of a list item, counted from the marker, and that text.
fn item(text: &str) -> Option<(usize, &str)> {
    let number = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = text.len() - number.len();
    let after = match digits {
        0 => text.strip_prefix(['-', '*', '+'])?,
        1..=9 => number.strip_prefix(['.', ')'])?,
        _ => return None,
    };
    let rest = after.trim_start();
    let gap = indent(after);
    let gap = if rest.is_empty() || gap > 4 { 1 } else { gap };
    (rest.len() < after.len() || after.is_empty()).then_some((text.len() - after.len() + gap, rest))
}

/// An open code block, as Markdown draws it.
struct Fence {
    mark: char,
    length: usize,
    /// The column of the list item that holds the block.
    inside: usize,
}

impl Fence {
    fn opens(text: &str, inside: usize) -> Option<Fence> {
        let mark = text.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let info = text.trim_start_matches(mark);
        let length = text.len() - info.len();
        let is_fence = length >= 3 && !(mark == '`' && info.contains('`'));
        is_fence.then_some(Fence {
            mark,
            length,
            inside,
        })
    }

    fn is_closed_by(&self, column: usize, text: &str) -> bool {
        let rest = text.trim_start_matches(self.mark);
        column < self.inside + 4 && text.len() - rest.len() >= self.length && rest.trim().is_empty()
    }
}

/// The message without code blocks, quotes of others and headings.
fn own_lines(message: &str) -> Vec<&str> {
    let mut fence: Option<Fence> = None;
    let mut items: Vec<usize> = Vec::new();
    let (mut after_blank, mut is_indented) = (true, false);
    let mut own = Vec::new();
    for line in message.lines() {
        let mut column = indent(line);
        let mut text = line.trim_start();
        if let Some(open) = &fence {
            if text.is_empty() || column >= open.inside {
                if open.is_closed_by(column, text) {
                    fence = None;
                }
                continue;
            }
            fence = None;
        }
        if text.is_empty() {
            after_blank = true;
            own.push(line);
            continue;
        }
        if after_blank || item(text).is_some() || Fence::opens(text, 0).is_some() {
            items.retain(|&at| at <= column);
        }
        let mut inside = items.iter().copied().rfind(|&at| at <= column).unwrap_or(0);
        is_indented = column >= inside + 4 && (after_blank || is_indented);
        if is_indented {
            continue;
        }
        after_blank = false;
        if column < inside + 4 {
            // One line can hold items in items, and a span or a quote ends with its item.
            while column < inside + 4
                && let Some((width, rest)) = item(text)
            {
                column += width;
                inside = column;
                items.push(inside);
                text = rest;
                own.push("");
            }
            fence = Fence::opens(text, inside);
        }
        if fence.is_none() && !line.trim_start().starts_with(['>', '#', '|']) {
            own.push(line);
        }
    }
    own
}

/// The text in a code span that starts here, and the text after it.
fn code_span(text: &str) -> Option<(&str, &str)> {
    let body = text.trim_start_matches('`');
    let run = text.len() - body.len();
    let mut from = 0;
    while let Some(found) = body.get(from..)?.find('`') {
        let at = from + found;
        let after = body.get(at..)?.trim_start_matches('`');
        let closing = body.len() - at - after.len();
        if closing == run {
            return Some((body.get(..at)?, after));
        }
        from = at + closing;
    }
    None
}

/// Whether the quote sign here, after `before`, can start a quote.
fn opens_quote(before: char, rest: &str) -> bool {
    let body = rest.strip_prefix('"').unwrap_or_default();
    !before.is_alphanumeric() && !body.starts_with(char::is_whitespace)
}

/// The text in double quotes that start here, and the text after them.
fn quotation(text: &str) -> Option<(&str, &str)> {
    let body = text.strip_prefix('"')?;
    let (mut rest, mut before) = (body, '"');
    while let Some(sign) = rest.chars().next() {
        if sign == '"' && !before.is_whitespace() {
            return Some((body.get(..body.len() - rest.len())?, rest.get(1..)?));
        }
        let after = if sign == '`' {
            code_span(rest).map_or(rest.trim_start_matches('`'), |(_, after)| after)
        } else {
            rest.get(sign.len_utf8()..)?
        };
        (rest, before) = (after, sign);
    }
    None
}

/// The text with `x` for each part in backticks or double quotes that `hides` names. A sign with no partner is text.
fn unquoted(text: &str, hides: impl Fn(&str) -> bool) -> String {
    let text = text.replace(['\u{201c}', '\u{201d}'], "\"");
    let mut kept = String::new();
    let (mut rest, mut before) = (text.as_str(), ' ');
    // After one quote with no end, no later one has an end either.
    let mut quotes_end = true;
    while let Some(sign) = rest.chars().next() {
        let span = match sign {
            '`' => code_span(rest),
            '"' if quotes_end && opens_quote(before, rest) => {
                let found = quotation(rest);
                quotes_end = found.is_some();
                found
            }
            _ => None,
        };
        let after = match span {
            Some((inner, after)) => {
                kept.push_str(if hides(inner) { " x " } else { inner });
                after
            }
            None => {
                let ticks = rest.len() - rest.trim_start_matches('`').len();
                let length = ticks.max(sign.len_utf8());
                kept.push_str(rest.get(..length).unwrap_or(rest));
                rest.get(length..).unwrap_or_default()
            }
        };
        let taken = rest.get(..rest.len() - after.len()).unwrap_or_default();
        before = taken.chars().next_back().unwrap_or(' ');
        rest = after;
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
    let mut own = own.take_while(|paragraph| !starts_draft(paragraph));
    own.any(|paragraph| {
        let text = unquoted(&paragraph.join("\n"), |_| true);
        let mut found = text.lines().flat_map(sentences);
        found.any(|sentence| promises(&words(sentence)))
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

/// The words of a part of a card, without a skip that a code span in it only names.
fn without_named_skips(text: &str) -> String {
    let is_name = |span: &str| {
        let said = words(span);
        offers(&said) && !has(&said, &["--no-verify"]) && said != words(text)
    };
    words(&unquoted(
        &text.replace(['"', '\u{201c}', '\u{201d}'], " "),
        is_name,
    ))
}

/// Why a card of the question tool is refused. `is_stored` says if `hard-eng ask` holds the question.
pub fn card_fault(input: &Value, is_stored: impl Fn(&str) -> bool) -> Option<&'static str> {
    let questions = input["questions"].as_array()?;
    let offers_skip = |question: &Value| {
        let text = question["question"].as_str().unwrap_or_default();
        let options = question["options"].as_array().into_iter().flatten();
        let labels = options.filter_map(|option| option["label"].as_str());
        let mut said = labels.chain([text]).map(without_named_skips);
        let options = question["options"].as_array().into_iter().flatten();
        let mut told = options.filter_map(|option| option["description"].as_str());
        // A description tells the effect of a choice, so only one that starts with the skip offers it.
        let starts = |told: &str| {
            let told = without_named_skips(told);
            let is_offer = |verb: &str| told.starts_with(&format!(" {verb} "));
            has(&told, &["--no-verify"]) || SKIPS.iter().any(|verb| is_offer(verb)) && offers(&told)
        };
        let is_told = told.any(|told| told.lines().flat_map(sentences).any(starts));
        !is_stored(text) && (is_told || said.any(|said| skips(&said)))
    };
    questions.iter().any(offers_skip).then_some(SKIP)
}
