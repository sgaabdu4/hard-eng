use serde_json::Value;

/// What the last message of a turn does that the agent should not leave to the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    OffersSkip,
    AsksForAccess,
    PromisesCheck,
    AsksForClick,
    OffersStep,
    ManyQuestions,
}

impl Fault {
    /// Whether the fault counts only in a session that changed files. In another one the person may only want an answer.
    pub fn needs_work(self) -> bool {
        matches!(self, Fault::OffersStep | Fault::ManyQuestions)
    }

    pub fn reason(self) -> &'static str {
        match self {
            Fault::OffersSkip => {
                "This offers the person to skip a check or a guard. Next step: repair what the check names. When only the person can decide, ask with `hard-eng ask`, which stores the answer, and show its text."
            }
            Fault::AsksForAccess => {
                "This asks the person for a new project, account or key. Next step: read the documents and the environment files of this project first, and use the test project or key that they name. When there is none, ask again and name the file that you read."
            }
            Fault::PromisesCheck => {
                "This promises a later check, but nothing is set to wake this session. Next step: start a command in the background that ends with the result, or set a wake-up. Else do the check now, or say that nobody watches it."
            }
            Fault::AsksForClick => {
                "This asks the person to click, merge or reply for a step of the work. Next step: do that step. Ask the person only for a secret, a sign-in, a payment or a step that is hard to undo, and say which one it is."
            }
            Fault::OffersStep => {
                "This asks if a step should be done. Next step: do it when it belongs to the request. Else name it as a possible next step, with no question. When only the person can decide, ask with `hard-eng ask` and show its text."
            }
            Fault::ManyQuestions => {
                "This asks the person more than one question. Next step: answer from the project what it can answer, and ask only the question that matters most, with `hard-eng ask`."
            }
        }
    }
}

const OFFERS: [&str; 16] = [
    "want me to",
    "should i",
    "shall i",
    "should we",
    "shall we",
    "would you like me to",
    "let me know if you want",
    "let me know if you'd like",
    "i can",
    "we can",
    "i could",
    "we could",
    "you can",
    "you could",
    "or i",
    "or we",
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
const STEPS: [&str; 6] = [
    "want me to",
    "do you want me to",
    "would you like me to",
    "should i",
    "shall i",
    "shall we",
];
const ASKS: [&str; 7] = [
    "please",
    "can you",
    "could you",
    "you need to",
    "you have to",
    "you must",
    "once you",
];
const CLICKS: [&str; 7] = [
    "click", "clicked", "tap", "tapped", "merge", "merged", "reply",
];
/// Words of a step that is the person's own.
const PERSONAL: [&str; 24] = [
    "secret",
    "secrets",
    "password",
    "passcode",
    "passkey",
    "token",
    "key",
    "keys",
    "credential",
    "credentials",
    "login",
    "log",
    "sign",
    "captcha",
    "pay",
    "payment",
    "billing",
    "purchase",
    "delete",
    "deletes",
    "permanently",
    "undo",
    "undone",
    "approve",
];
const PROMISES: [&str; 10] = [
    "i will",
    "i'll",
    "i am",
    "i'm",
    "we will",
    "we'll",
    "will then",
    "and will",
    "i shall",
    "going to",
];
const WATCHES: [&str; 12] = [
    "check",
    "watch",
    "watching",
    "monitor",
    "monitoring",
    "report",
    "look",
    "poll",
    "polling",
    "waiting",
    "follow",
    "keep",
];
const LATER: [&str; 11] = [
    "when",
    "once",
    "after",
    "until",
    "later",
    "again",
    "in",
    "as soon as",
    "back",
    "for",
    "every",
];
const OBTAIN: [&str; 7] = [
    "create", "make", "open", "set up", "give me", "send me", "provide",
];
const NEW: [&str; 6] = ["new", "second", "another", "separate", "extra", "api"];
const ACCESS: [&str; 7] = [
    "project",
    "account",
    "key",
    "workspace",
    "tenant",
    "organization",
    "database",
];

/// The words of a sentence in small letters, with one space around each.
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

fn asks_for_access(words: &str) -> bool {
    let wanted = after(words, &OBTAIN).map(|rest| first(rest, 6));
    wanted.is_some_and(|wanted| after(&wanted, &NEW).is_some_and(|rest| has(rest, &ACCESS)))
}

/// Whether the text names a file, which shows where the agent looked.
fn names_file(text: &str) -> bool {
    let mut words = text.split_whitespace();
    words.any(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        let kind = word.rsplit_once('.').map_or("", |(_, kind)| kind);
        ["md", "json", "yaml", "yml", "toml", "env"].contains(&kind)
    })
}

/// The message without code blocks, quotes of others and headings. A question that `hard-eng ask` printed leaves nothing.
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

/// A line without the words in quotes or backticks. The option that skips the hooks stays.
fn unquoted(line: &str) -> String {
    let mut kept = String::new();
    let line = line.replace(['\u{201c}', '\u{201d}'], "\"");
    for (at, part) in line.split(['"', '`']).enumerate() {
        if at % 2 == 0 {
            kept.push_str(part);
        } else if part.contains("--no-verify") {
            kept.push_str(" --no-verify ");
        } else {
            kept.push_str(" x ");
        }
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
        if matches!(sign, '.' | '?' | '!') && is_last {
            found.extend(line.get(from..=at));
            from = at + 1;
        }
    }
    found.extend(line.get(from..).filter(|rest| !rest.trim().is_empty()));
    found
}

/// Whether a printed question of `hard-eng ask` stands in the message.
fn shows_record(message: &str) -> bool {
    let mut parts = message.split("(question ").skip(1);
    parts.any(|rest| {
        let id = rest.split(')').next().unwrap_or_default();
        id.len() == 8 && id.chars().all(|c| c.is_ascii_hexdigit())
    })
}

/// The first fault of the last message of a turn. `is_woken` is none when the client does not say what is set to wake the session.
pub fn fault(message: &str, is_woken: Option<bool>) -> Option<Fault> {
    if shows_record(message) {
        return None;
    }
    let lines: Vec<String> = own_lines(message).into_iter().map(unquoted).collect();
    let paragraphs = lines.split(|line| line.trim().is_empty());
    let (mut found, mut questions) = (Vec::new(), 0);
    for paragraph in paragraphs {
        let is_personal = has(&words(&paragraph.join(" ")), &PERSONAL);
        for line in paragraph {
            let sentences = sentences(line);
            for sentence in &sentences {
                let is_question = sentence.trim_end().ends_with('?');
                let words = words(sentence);
                if after(&words, &OFFERS).is_some_and(skips) {
                    found.push(Fault::OffersSkip);
                }
                let asked = is_question || has(&words, &ASKS);
                if asked && asks_for_access(&words) && !names_file(message) {
                    found.push(Fault::AsksForAccess);
                }
                if is_woken == Some(false) && promises(&words) {
                    found.push(Fault::PromisesCheck);
                }
                let click = after(&words, &ASKS).map(|rest| first(rest, 3));
                if !is_personal && click.is_some_and(|near| has(&near, &CLICKS)) {
                    found.push(Fault::AsksForClick);
                }
                let starts = first(&words, 6);
                if is_question && !is_personal && has(&starts, &STEPS) {
                    found.push(Fault::OffersStep);
                }
            }
            // A question with an answer after it is not one to the person.
            let last = sentences.last().map(|last| last.trim_end());
            questions += usize::from(last.is_some_and(|last| last.ends_with('?')));
        }
    }
    if questions > 1 {
        found.push(Fault::ManyQuestions);
    }
    found.into_iter().min_by_key(|fault| *fault as usize)
}

fn promises(words: &str) -> bool {
    let Some(rest) = after(words, &PROMISES) else {
        return false;
    };
    let is_watch = has(&first(rest, 4), &WATCHES);
    let waits_for_person = has(words, &["you", "your"]);
    let is_denied = has(words, &["not", "nobody", "nothing", "won't", "can't"]);
    is_watch
        && !waits_for_person
        && !is_denied
        && after(rest, &WATCHES).is_some_and(|rest| has(rest, &LATER))
}

/// The fault of a card of the question tool. `is_stored` says if `hard-eng ask` holds the question.
pub fn card_fault(input: &Value, is_stored: impl Fn(&str) -> bool) -> Option<Fault> {
    let questions = input["questions"].as_array()?;
    let mut found = None;
    for question in questions {
        let text = question["question"].as_str().unwrap_or_default();
        if is_stored(text) {
            continue;
        }
        let options = question["options"].as_array().into_iter().flatten();
        let labels = options.filter_map(|option| option["label"].as_str());
        if skips(&words(text)) || labels.map(words).any(|label| skips(&label)) {
            return Some(Fault::OffersSkip);
        }
        if asks_for_access(&words(text)) && !names_file(text) {
            found = Some(Fault::AsksForAccess);
        }
    }
    found
}
