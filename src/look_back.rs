//! What repeats in the record that a client keeps of a thread, counted without a model. No input or output.

use crate::guard;
use crate::hook;
use crate::packages::unix_seconds;
use crate::tools::sha256_hex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FORMAT: u32 = 1;
/// Read on real threads: from 5 threads on 16 of 20 repeats were lessons, with 3 or 4 only 6 of 12, so those are listed.
const ASKED_FROM: usize = 5;
/// From this number on a repeat is told.
const LEAST: u32 = 3;
const MOST_FAILURES: usize = 300;
const MOST_CALLS: usize = 200;
const MOST_TOLD: usize = 10;
const MOST_AT_ONCE: usize = 3;
const LONGEST: usize = 120;
const LONGEST_COMMAND: usize = 4096;
/// A longer message is a brief and no word against the last work.
const LONGEST_WORD: usize = 200;

/// One row of a record of Claude Code or Codex, with its large parts unread.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Row<'a> {
    #[serde(borrow, rename = "type")]
    kind: Cow<'a, str>,
    #[serde(borrow)]
    message: Option<Message<'a>>,
    #[serde(borrow)]
    payload: Option<Payload<'a>>,
    #[serde(borrow)]
    attachment: Option<&'a RawValue>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Message<'a> {
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Part<'a> {
    #[serde(borrow, rename = "type")]
    kind: Cow<'a, str>,
    #[serde(borrow)]
    id: Cow<'a, str>,
    #[serde(borrow)]
    name: Cow<'a, str>,
    #[serde(borrow)]
    input: Option<&'a RawValue>,
    #[serde(borrow)]
    tool_use_id: Cow<'a, str>,
    is_error: Option<bool>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}

/// An event of Codex.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Payload<'a> {
    #[serde(borrow, rename = "type")]
    kind: Cow<'a, str>,
    #[serde(borrow)]
    reason: Cow<'a, str>,
    #[serde(borrow)]
    item: Option<&'a RawValue>,
}

/// A command that Codex ran, or a message.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum Item {
    CommandExecution {
        id: String,
        command: Vec<String>,
        aggregated_output: Option<String>,
        exit_code: Option<i32>,
    },
    UserMessage {
        content: Value,
    },
    #[serde(other)]
    Other,
}

enum Event {
    Call {
        id: String,
        tool: String,
        command: Option<String>,
    },
    /// The answer of a call that failed.
    Failed {
        id: String,
        text: String,
    },
    Done {
        id: String,
        text: String,
    },
    /// The person ended a turn, or refused a call of the agent.
    Stopped,
    Said(String),
}

fn events(line: &[u8]) -> Vec<Event> {
    let Ok(row) = serde_json::from_slice::<Row>(line) else {
        return Vec::new();
    };
    let content = row.message.and_then(|message| message.content);
    match (&*row.kind, content, row.payload) {
        ("assistant" | "user", Some(content), _) => {
            let parts: Vec<Part> = serde_json::from_str(content.get()).unwrap_or_default();
            let is_said =
                row.kind == "user" && !parts.iter().any(|part| part.kind == "tool_result");
            if is_said {
                return said(line).into_iter().collect();
            }
            parts.into_iter().filter_map(of_claude).collect()
        }
        ("attachment", ..)
            if row
                .attachment
                .is_some_and(|raw| raw.get().contains("queued_command")) =>
        {
            said(line).into_iter().collect()
        }
        ("event_msg", _, Some(payload)) => of_codex(&payload),
        _ => Vec::new(),
    }
}

/// When the client wrote the row, or 0 when it does not say.
fn second_of(line: &[u8]) -> u64 {
    #[derive(Deserialize)]
    struct Stamp {
        timestamp: String,
    }
    let stamp = serde_json::from_slice::<Stamp>(line).ok();
    let second = stamp.and_then(|stamp| unix_seconds(&stamp.timestamp));
    second.and_then(|at| at.try_into().ok()).unwrap_or(0)
}

fn said(line: &[u8]) -> Option<Event> {
    let row: Value = serde_json::from_slice(line).ok()?;
    let content = &row["message"]["content"];
    let first = content.as_str().or_else(|| content[0]["text"].as_str());
    if first.is_some_and(|text| text.starts_with("[Request interrupted by user")) {
        return Some(Event::Stopped);
    }
    hook::typed(&row).map(Event::Said)
}

fn of_claude(part: Part) -> Option<Event> {
    match &*part.kind {
        "tool_use" => {
            #[derive(Deserialize)]
            struct Input {
                command: String,
            }
            let input = part.input.map_or("", RawValue::get);
            let input = serde_json::from_str::<Input>(input).ok();
            Some(Event::Call {
                id: part.id.into_owned(),
                tool: part.name.into_owned(),
                command: input.map(|input| input.command),
            })
        }
        "tool_result" if part.is_error == Some(true) => {
            let text = part.content.map(text_of).unwrap_or_default();
            if text.starts_with("The user doesn't want to ") {
                return Some(Event::Stopped);
            }
            let id = part.tool_use_id.into_owned();
            // The client ends the calls beside one that failed.
            let is_cancelled = text.contains("Sibling tool call errored")
                || text.contains("Cancelled: parallel tool call");
            Some(if is_cancelled {
                let text = String::new();
                Event::Done { id, text }
            } else {
                Event::Failed { id, text }
            })
        }
        "tool_result" => Some(Event::Done {
            id: part.tool_use_id.into_owned(),
            text: part.content.map(text_of).unwrap_or_default(),
        }),
        _ => None,
    }
}

/// A text, or the blocks of text that stand for one.
fn text_of(raw: &RawValue) -> String {
    match serde_json::from_str(raw.get()) {
        Ok(Value::String(text)) => text,
        Ok(Value::Array(parts)) => {
            let texts = parts.iter().filter_map(|part| part["text"].as_str());
            texts.collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    }
}

fn of_codex(payload: &Payload) -> Vec<Event> {
    if payload.kind == "turn_aborted" {
        let is_stop = payload.reason == "interrupted";
        return is_stop.then_some(Event::Stopped).into_iter().collect();
    }
    let item = payload.item.filter(|_| payload.kind == "item_completed");
    match item.and_then(|item| serde_json::from_str(item.get()).ok()) {
        Some(Item::CommandExecution {
            id,
            mut command,
            aggregated_output,
            exit_code,
        }) => {
            let answer = match exit_code {
                Some(code) if code != 0 => Event::Failed {
                    id: id.clone(),
                    text: aggregated_output.unwrap_or_default(),
                },
                _ => Event::Done {
                    id: id.clone(),
                    text: aggregated_output.unwrap_or_default(),
                },
            };
            // The words of a shell call end with its text.
            let command = command.pop();
            let tool = "shell".to_owned();
            vec![Event::Call { id, tool, command }, answer]
        }
        Some(Item::UserMessage { content }) => {
            let said = hook::said(&content).map(Event::Said);
            said.into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// A name stands after one of these.
const KINDS: [&str; 10] = [
    "column", "table", "relation", "field", "function", "argument", "option", "property", "tool",
    "method",
];

/// The kind of a fault: its line without numbers, paths and names.
fn shape(line: &str) -> String {
    let mut follows_kind = false;
    let words = line.split_whitespace().map(|word| {
        let inner = word.trim_matches(|c: char| !c.is_alphanumeric());
        let is_name = word.contains(['/', '"', '\'', '`', '_'])
            || inner.contains('.')
            || word.contains(|c: char| c.is_ascii_digit());
        let is_masked = is_name || follows_kind;
        follows_kind = KINDS.contains(&word.to_lowercase().as_str());
        if is_masked { "*" } else { word }
    });
    words.collect::<Vec<_>>().join(" ")
}

/// The whole answer of a call without its times.
fn answer(text: &str) -> String {
    let words = text.split_whitespace();
    let words = words.map(|word| if hook::is_time(word) { "*" } else { word });
    words.collect::<Vec<_>>().join(" ")
}

/// What opens the line of a fault, or stands in one that opens with the name of its program.
const FAULTS: [&str; 14] = [
    "error",
    "fatal",
    "failed",
    "failure",
    "usage",
    "invalid",
    "unknown",
    "unexpected",
    "unrecognized",
    "cannot",
    "can't",
    "denied",
    "refused",
    "not found",
];

/// Faults that say how things stand: a look at what may be missing, or a service that does not answer.
const EXPECTED: [&str; 13] = [
    "no such file",
    "no such process",
    "file does not exist",
    "path does not exist",
    "already",
    "timed out",
    "timeout",
    "not ready",
    "could not resolve",
    "connection",
    "unavailable",
    "temporarily",
    "rate limit",
];

/// The line that names the fault. The answer of a command that ended with 1 can be plain output, so there the line has to look like a fault.
fn fault(text: &str, is_command: bool) -> Option<&str> {
    let mut lines = text.lines().map(str::trim).filter(|line| {
        let is_word = line.contains(|c: char| c.is_alphabetic());
        is_word && !line.starts_with("Exit code ")
    });
    let found = lines.find(|line| !is_command || is_fault(line))?;
    let plain = found.to_lowercase();
    let is_expected = EXPECTED.iter().any(|word| plain.contains(word));
    (!is_expected).then_some(found)
}

fn is_fault(line: &str) -> bool {
    // A point of a list, as in a guide.
    if line.starts_with(['-', '*', '\u{2022}']) {
        return false;
    }
    let line = line.to_lowercase();
    let start = line.trim_start_matches(|c: char| !c.is_alphanumeric());
    let has = |text: &str| FAULTS.iter().any(|word| text.contains(word));
    // `12: error` and `a.ts:12: error` are lines of a file that was searched.
    let of_a_program = start.split_once(": ").is_some_and(|(name, rest)| {
        let is_name = |c: char| c.is_alphanumeric() || "-_./ ".contains(c);
        !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(is_name) && has(rest)
    });
    let opens = FAULTS.iter().any(|word| start.starts_with(word));
    opens || of_a_program
}

/// The programs that a command starts. The reader of commands takes long for a very long one.
fn programs(command: &str) -> Vec<Vec<String>> {
    if command.len() > LONGEST_COMMAND {
        return Vec::new();
    }
    guard::programs(command)
}

/// The words of the first program, without one that only starts it.
fn first_program(programs: &[Vec<String>]) -> Option<&Vec<String>> {
    let mut programs = programs.iter().skip_while(|words| {
        let first = words.first().map_or("", String::as_str);
        first.is_empty() || first.contains('=') || first == "cd"
    });
    let mut words = programs.next()?;
    for inner in programs {
        if inner.is_empty() || !words.ends_with(inner) {
            break;
        }
        words = inner;
    }
    Some(words)
}

/// Runs that fail while the work goes on as it should.
const RUNS: [&str; 21] = [
    "test",
    "tests",
    "nextest",
    "make",
    "vet",
    "verify",
    "eslint",
    "biome",
    "ruff",
    "mypy",
    "check",
    "build",
    "lint",
    "analyze",
    "clippy",
    "tsc",
    "pytest",
    "jest",
    "vitest",
    "playwright",
    "typecheck",
];

fn name(words: &[String]) -> &str {
    let first = words.first().map_or("", String::as_str);
    first.rsplit('/').next().unwrap_or(first)
}

/// Whether the words start Hard Eng, whose findings have a record of their own.
fn is_own(words: &[String]) -> bool {
    let is_launcher = matches!(
        name(words),
        "npx" | "bunx" | "pnpx" | "pnpm" | "yarn" | "bun"
    );
    let looked_at = if is_launcher { 4 } else { 1 };
    words
        .iter()
        .take(looked_at)
        .any(|word| word.ends_with("hard-eng"))
}

fn is_run(words: &[String]) -> bool {
    let is_word = |word: &String| {
        let mut parts = word.split([':', '-']);
        parts.any(|part| RUNS.contains(&part))
    };
    RUNS.contains(&name(words)) || words.iter().take(4).any(is_word)
}

/// The first program with its subcommand. None where a failure in many threads is no slip: a test in a chain can be the part that failed.
fn program(programs: &[Vec<String>]) -> Option<String> {
    if programs.iter().any(|words| is_run(words)) {
        return None;
    }
    let words = first_program(programs)?;
    let is_plain = |word: &&String| word.chars().all(|c| c.is_ascii_alphabetic() || c == '-');
    let next = words.get(1).filter(is_plain);
    let next = next.filter(|word| !word.starts_with('-'));
    Some(format!(
        "{} {}",
        name(words),
        next.map_or("", String::as_str)
    ))
}

/// Whether the command hands work over: a push that sends something.
fn delivers(command: &str, programs: &[Vec<String>]) -> bool {
    let is_other = |words: &Vec<String>| {
        let sends_nothing = |word: &String| matches!(&**word, "--help" | "-h" | "--delete" | "-d");
        name(words) == "git" && words.iter().any(sends_nothing)
    };
    command.contains("push")
        && !programs.is_empty()
        && !programs.iter().any(is_other)
        && !guard::pushed_from(command, Path::new("")).is_empty()
}

/// A push behind a pipe ends well although the other side refused it.
fn is_refused(text: &str) -> bool {
    ["rejected]", "failed to push"]
        .iter()
        .any(|words| text.contains(words))
}

/// Words that open a message against the last work. In a labelled sample 4 of 5 hits were one.
const AGAINST: [&str; 15] = [
    "no",
    "nope",
    "stop",
    "wrong",
    "why",
    "wtf",
    "still",
    "again",
    "i said",
    "i told",
    "not",
    "don't",
    "you didn't",
    "that's not",
    "what the",
];

/// Friendly words that open the same way.
const FRIENDLY: [&str; 14] = [
    "no problem",
    "no worries",
    "no thanks",
    "no need",
    "not bad",
    "why not",
    "no rush",
    "no idea",
    "no that's all",
    "no that's fine",
    "not yet",
    "not sure",
    "don't worry",
    "still good",
];

fn is_against(message: &str) -> bool {
    let message = message.trim().to_lowercase().replace('\u{2019}', "'");
    let is_part = |c: char| c.is_alphanumeric() || c == '_';
    let start = message.trim_start_matches(|c| !is_part(c));
    let opens = |word: &str| {
        let rest = start.strip_prefix(word);
        rest.is_some_and(|rest| !rest.starts_with(is_part))
    };
    let plain = start.replace([',', '\''], "");
    let is_friendly = |words: &str| plain.starts_with(&words.replace('\'', ""));
    // A bare `no` answers a question.
    let is_bare = start.trim_end_matches(|c| !is_part(c)) == "no";
    message.chars().count() <= LONGEST_WORD
        && !is_bare
        && !FRIENDLY.iter().any(|words| is_friendly(words))
        && AGAINST
            .iter()
            .any(|word| opens(word) || opens(&word.replace('\'', "")))
}

/// What a call is, without its words.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kind {
    /// The digest of its program, where a failure in many threads is a slip.
    program: Option<String>,
    /// It starts Hard Eng.
    is_own: bool,
    delivers: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    /// Where its row starts in the record.
    row: u64,
    /// The digest of its tool and command.
    command: String,
    is_command: bool,
    /// Kept for a call whose answer is not in the record yet.
    kind: Option<Kind>,
    #[serde(skip)]
    text: (String, Option<String>),
}

impl Call {
    fn kind(&self) -> Kind {
        self.kind.clone().unwrap_or_else(|| match &self.text {
            (tool, None) => Kind {
                program: Some(digest(&[tool])),
                is_own: false,
                delivers: false,
            },
            (_, Some(command)) => {
                let programs = programs(command);
                Kind {
                    program: program(&programs).map(|name| digest(&[&name])),
                    is_own: programs.iter().any(|words| is_own(words)),
                    delivers: delivers(command, &programs),
                }
            }
        })
    }
}

/// A failure by the digest of its command and of its words.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Failure {
    times: u32,
    /// The digest of its program and of the kind of its fault.
    slip: Option<String>,
    asked: u64,
    answered: u64,
    /// The second of its last answer as the client wrote it, or 0.
    #[serde(default)]
    when: u64,
}

/// What is kept of one thread: counts, digests and places, and no word of it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Seen {
    format: u32,
    pub project: String,
    pub record: String,
    /// Up to here the record was read.
    pub place: u64,
    /// When it was read last.
    pub at: u64,
    /// The digest of the id of its first call. A copy, or a thread that goes on in another record, has the same.
    origin: Option<String>,
    /// By the digest of their id.
    calls: BTreeMap<String, Call>,
    failures: BTreeMap<String, Failure>,
    steered: u32,
    /// The rows of the last words against the work.
    against: Vec<u64>,
    /// The last event was a stop, which the client can write in two rows.
    is_stopped: bool,
    /// Work was handed over since the last look at all threads.
    pub is_delivered: bool,
    /// A failure or a word against the work came since then.
    #[serde(default)]
    pub has_news: bool,
}

fn digest(parts: &[&str]) -> String {
    let digest = sha256_hex(parts.join("\0").as_bytes());
    digest.get(..16).unwrap_or(&digest).to_owned()
}

impl Seen {
    /// The counts of one project from a place of the record on.
    pub(crate) fn new(project: &str, record: &str, place: u64) -> Seen {
        Seen {
            format: FORMAT,
            project: project.to_owned(),
            record: record.to_owned(),
            place,
            at: 0,
            origin: None,
            calls: BTreeMap::new(),
            failures: BTreeMap::new(),
            steered: 0,
            against: Vec::new(),
            is_stopped: false,
            is_delivered: false,
            has_news: false,
        }
    }

    pub(crate) fn is_of(&self, record: &str) -> bool {
        self.format == FORMAT && self.record == record
    }

    pub(crate) fn origin(&self) -> &str {
        self.origin.as_ref().unwrap_or(&self.record)
    }

    /// Whole rows that follow `place`.
    pub(crate) fn read(&mut self, rows: &[u8]) {
        for line in rows.split_inclusive(|byte| *byte == b'\n') {
            for event in events(line) {
                self.see(event, line);
            }
            self.place += line.len() as u64;
        }
        self.trim();
    }

    fn see(&mut self, event: Event, line: &[u8]) {
        match event {
            Event::Call { id, tool, command } => {
                self.is_stopped = false;
                let id = digest(&[&id]);
                self.origin.get_or_insert_with(|| id.clone());
                let call = Call {
                    row: self.place,
                    command: digest(&[&tool, command.as_deref().unwrap_or_default()]),
                    is_command: command.is_some(),
                    kind: None,
                    text: (tool, command),
                };
                self.calls.insert(id, call);
            }
            Event::Done { id, text } => {
                let call = self.calls.remove(&digest(&[&id]));
                let delivers = call.is_some_and(|call| call.kind().delivers);
                self.is_delivered |= delivers && !is_refused(&text);
            }
            Event::Failed { id, text } => {
                if let Some(call) = self.calls.remove(&digest(&[&id])) {
                    self.fail(&call, &text, second_of(line));
                }
            }
            Event::Stopped => {
                self.has_news = true;
                self.steered += u32::from(!self.is_stopped);
                self.is_stopped = true;
            }
            Event::Said(words) => {
                if is_against(&words) {
                    self.has_news = true;
                    self.steered += u32::from(!self.is_stopped);
                    if self.against.len() == LEAST as usize {
                        self.against.remove(0);
                    }
                    self.against.push(self.place);
                }
                self.is_stopped = false;
            }
        }
    }

    fn fail(&mut self, call: &Call, text: &str, when: u64) {
        let Some(fault) = fault(text, call.is_command) else {
            return;
        };
        let kind = call.kind();
        if kind.is_own {
            return;
        }
        let slip = |program: String| digest(&[&program, &shape(fault)]);
        let failure = self
            .failures
            .entry(key(&call.command, text))
            .or_insert(Failure {
                times: 0,
                slip: kind.program.map(slip),
                asked: 0,
                answered: 0,
                when: 0,
            });
        self.has_news = true;
        failure.times += 1;
        failure.asked = call.row;
        failure.answered = self.place;
        failure.when = when;
    }

    /// What was seen least often, and longest ago, goes first.
    fn trim(&mut self) {
        let mut calls: Vec<_> = self.calls.values().map(|call| call.row).collect();
        calls.sort_unstable();
        let from = calls.len().checked_sub(MOST_CALLS);
        let from = from.and_then(|at| calls.get(at)).copied();
        self.calls
            .retain(|_, call| from.is_none_or(|from| call.row >= from));
        for call in self.calls.values_mut() {
            call.kind = Some(call.kind());
        }
        let mut ages: Vec<_> = self.failures.values().map(Failure::age).collect();
        ages.sort_unstable();
        let from = ages.len().checked_sub(MOST_FAILURES);
        let from = from.and_then(|at| ages.get(at)).copied();
        self.failures
            .retain(|_, failure| from.is_none_or(|from| failure.age() >= from));
    }
}

impl Failure {
    fn age(&self) -> (u32, u64) {
        (self.times, self.answered)
    }
}

fn key(command: &str, text: &str) -> String {
    digest(&[command, &answer(text)])
}

/// The rows of a record that start at a place.
pub(crate) type Rows<'a> = &'a dyn Fn(&Seen, u64) -> Option<Vec<u8>>;

fn cut(text: &str) -> String {
    let mut short: String = text.chars().take(LONGEST).collect();
    if short.len() < text.len() {
        short.push_str("...");
    }
    short
}

struct One<'a> {
    seen: &'a Seen,
    key: &'a str,
    failure: &'a Failure,
}

impl One<'_> {
    /// The command and the error in the words of the record. None when the record is gone or another one.
    fn words(&self, rows: Rows) -> Option<String> {
        let asked = events(&rows(self.seen, self.failure.asked)?);
        let answered = events(&rows(self.seen, self.failure.answered)?);
        let answers = |wanted: &str| {
            answered.iter().find_map(|event| match event {
                Event::Failed { id, text } if id == wanted => Some(text.as_str()),
                _ => None,
            })
        };
        asked.into_iter().find_map(|event| {
            let Event::Call { id, tool, command } = event else {
                return None;
            };
            let text = answers(&id)?;
            let fault = fault(text, command.is_some())?;
            let name = digest(&[&tool, command.as_deref().unwrap_or_default()]);
            let shown = command.unwrap_or(tool);
            (key(&name, text) == self.key)
                .then(|| format!("{:?} failed with {:?}", cut(&shown), cut(fault)))
        })
    }
}

/// What repeated in the threads of one project.
enum Repeat<'a> {
    /// One kind of failure in more than one thread, the newest first.
    Across {
        threads: usize,
        all: Vec<One<'a>>,
    },
    Within(One<'a>),
    Steered(&'a Seen),
}

impl Repeat<'_> {
    /// None when no record has the words any more.
    /// The words of another thread can hold what this one must not see, so a line for one thread has only its own.
    fn line(&self, rows: Rows, origin: Option<&str>) -> Option<String> {
        Some(match self {
            Repeat::Across { threads, all } => {
                let is_shown = |one: &&One| origin.is_none_or(|origin| one.seen.origin() == origin);
                let mut shown = all.iter().filter(is_shown);
                let words = shown.find_map(|one| one.words(rows))?;
                let place = if origin.is_some() {
                    "in this one"
                } else {
                    "the last time"
                };
                format!("- in {threads} threads, {place}: {words}")
            }
            Repeat::Within(one) => {
                format!(
                    "- {} times in one thread: {}",
                    one.failure.times,
                    one.words(rows)?
                )
            }
            Repeat::Steered(seen) => {
                let said = seen.against.iter().filter_map(|place| {
                    let mut found = events(&rows(seen, *place)?).into_iter();
                    found.find_map(|event| match event {
                        Event::Said(words) if is_against(&words) => {
                            Some(format!("{:?}", cut(&words)))
                        }
                        _ => None,
                    })
                });
                let said = said.collect::<Vec<_>>().join(", ");
                let gap = if said.is_empty() { "" } else { ": " };
                format!(
                    "- {} times in one thread the person stopped the agent or spoke against its work{gap}{said}",
                    seen.steered
                )
            }
        })
    }

    /// What a turn end may tell of the thread that it ends, by a name that holds no word. A repeat in one thread is right work too often.
    fn name(&self, origin: &str) -> Option<String> {
        match self {
            Repeat::Across { threads, all } => {
                let is_here =
                    *threads >= ASKED_FROM && all.iter().any(|one| one.seen.origin() == origin);
                let slip = all.first()?.failure.slip.clone();
                slip.filter(|_| is_here)
            }
            Repeat::Within(_) => None,
            Repeat::Steered(seen) => {
                (seen.origin() == origin).then(|| digest(&["steered", origin]))
            }
        }
    }

    /// The second of the last failure of the thread, or 0.
    fn when(&self, origin: &str) -> u64 {
        let Repeat::Across { all, .. } = self else {
            return 0;
        };
        let here = all.iter().filter(|one| one.seen.origin() == origin);
        here.map(|one| one.failure.when).max().unwrap_or(0)
    }
}

/// What came back in more threads stands first.
fn repeats<'a>(all: &[&'a Seen]) -> Vec<Repeat<'a>> {
    let mut slips: BTreeMap<&str, Vec<One>> = BTreeMap::new();
    // A copy, or a thread that goes on in another record, holds the same failures: the largest count stands for all.
    let mut single: BTreeMap<(&str, &str), One> = BTreeMap::new();
    let mut steered: BTreeMap<&str, &Seen> = BTreeMap::new();
    for seen in all.iter().copied() {
        for (key, failure) in &seen.failures {
            let one = || One { seen, key, failure };
            if let Some(slip) = &failure.slip {
                slips.entry(slip).or_default().push(one());
            }
            let known = single.entry((seen.origin(), key)).or_insert_with(one);
            if failure.times > known.failure.times {
                *known = one();
            }
        }
        let known = steered.entry(seen.origin()).or_insert(seen);
        if seen.steered > known.steered {
            *known = seen;
        }
    }
    let threads = |found: &[One]| {
        let origins = found.iter().map(|one| one.seen.origin());
        origins.collect::<BTreeSet<_>>().len()
    };
    slips.retain(|_, found| threads(found) >= LEAST as usize);
    let mut within: Vec<_> = single.into_values().collect();
    within.retain(|one| {
        let is_slip = |slip: &String| slips.contains_key(slip.as_str());
        one.failure.times >= LEAST && !one.failure.slip.as_ref().is_some_and(is_slip)
    });
    within.sort_by_key(|one| Reverse(one.failure.times));
    let mut across: Vec<_> = slips
        .into_values()
        .map(|mut all| {
            all.sort_by_key(|one| Reverse(one.seen.at));
            (threads(&all), all)
        })
        .collect();
    across.sort_by_key(|(threads, _)| Reverse(*threads));
    let across = across
        .into_iter()
        .map(|(threads, all)| Repeat::Across { threads, all });
    let mut steered: Vec<_> = steered.into_values().collect();
    steered.retain(|seen| seen.steered >= LEAST);
    steered.sort_by_key(|seen| Reverse(seen.at));
    let steered = steered.into_iter().map(Repeat::Steered);
    across
        .chain(steered)
        .chain(within.into_iter().map(Repeat::Within))
        .collect()
}

pub(crate) fn told(all: &[&Seen], rows: Rows) -> Vec<String> {
    let lines = repeats(all);
    let lines = lines.iter().filter_map(|repeat| repeat.line(rows, None));
    lines.take(MOST_TOLD).collect()
}

/// The lines on the thread `of`, each with its name. `added` gets the name and the second of the last failure in it, and gives the end of the line, or none to leave it out.
pub(crate) fn untold(
    all: &[&Seen],
    of: &Seen,
    added: &dyn Fn(&str, u64) -> Option<String>,
    rows: Rows,
) -> Vec<(String, String)> {
    let lines = repeats(all);
    let lines = lines.iter().filter_map(|repeat| {
        let name = repeat.name(of.origin())?;
        let end = added(&name, repeat.when(of.origin()))?;
        Some((name, repeat.line(rows, Some(of.origin()))? + &end))
    });
    lines.take(MOST_AT_ONCE).collect()
}
