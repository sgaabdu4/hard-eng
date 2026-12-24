use serde_json::Value;

pub const HELPER: &str = "Only the session that the person talks to asks them. Next step: report the question, the options and your recommendation to the session that started you, and go on with work that does not need the answer.";
const SKIP: &str = "This offers the person to skip a check or a guard. Next step: repair what the check names. When only the person can decide, ask with `hard-eng ask`, which stores the answer, and show its text. A question on the product itself passes in other words, or when `hard-eng ask` stored it.";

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

/// The words of a part of a card, without a skip that a code span in it only names.
fn without_named_skips(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some((before, _)) = rest.split_once('`') {
        kept.push_str(before);
        let ticks = rest.get(before.len()..).unwrap_or_default();
        rest = match code_span(ticks) {
            Some((span, after)) => {
                let said = words(span);
                let is_name = offers(&said) && !has(&said, &["--no-verify"]) && said != words(text);
                kept.push_str(if is_name { " x " } else { span });
                after
            }
            None => {
                kept.push(' ');
                ticks.trim_start_matches('`')
            }
        };
    }
    kept.push_str(rest);
    words(&kept)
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
