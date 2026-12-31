//! A proposed change of a screen is shown from the real app. A free mockup needs the person's own words.

use super::event::Reply;
use crate::approval;
use crate::tools::sha256_hex;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

const MOST_PAGE: u64 = 16 * 1024 * 1024;
const MIN_WORDS: usize = 3;
const MIN_SIGNS: usize = 6;
const QUESTION: &str = "Do you want a free redesign mockup?";

const RULE: &str = "Hard Eng: if this page shows a proposed change to a screen that the app of this project already has, do not publish a hand-made mock. Build the change in the real app in a separate checkout, capture it before and after with the browser or device tools of the project, and show those captures in the conversation. Before you show them, run `hard-eng screen` on that page and repair what it finds, so the person does not approve a fault. One exception: the person asked, in their own words, for a redesign, a new look or design ideas to choose from. Then a free mockup may use other components, colours and layout. Put this line in the page with the person's exact words: `<!-- redesign: \"their words\" -->`. Code checks that the person typed them, and your own view that a change is a redesign does not count. For anything else, carry on.";
const FREE: &str = "Hard Eng: the person typed these words, so this mockup may use other components, colours and layout. Put the word Mockup in its title and keep its file out of the source of the app. It settles the direction only. Build the direction that the person picks with the real components and tokens of the app, under each rule of the project, and show before and after captures of the real app.";

pub(super) fn reply(input: &Value, cwd: &Path, transcript: Option<&Path>) -> Option<Reply> {
    let action = input["action"].as_str().unwrap_or("publish");
    if !["publish", "quickstart"].contains(&action) {
        return None;
    }
    let rule = |more: String| Some(Reply::Context("PreToolUse", format!("{RULE}{more}")));
    let Some(named) = input["file_path"].as_str().filter(|path| !path.is_empty()) else {
        return rule(String::new());
    };
    let page = match page(&cwd.join(named)) {
        Ok(page) => page,
        Err(why) => {
            return rule(format!(
                " The page {named:?} could not be read ({why}), so no redesign line in it counts."
            ));
        }
    };
    let quote = match claim(&page) {
        Claim::Words(quote) => quote,
        Claim::None => return rule(String::new()),
        Claim::OtherForm => {
            return rule(
                " The page holds a redesign comment in another form, so it does not count.".into(),
            );
        }
    };
    let known = Known::of(cwd, named, &page, quote);
    let is_proved = match proved(quote, transcript) {
        Ok(()) => {
            known.iter().for_each(Known::keep);
            Ok(())
        }
        Err(_) if known.as_ref().is_some_and(Known::is_kept) => Ok(()),
        Err(why) => Err(why),
    };
    Some(match is_proved {
        Ok(()) => Reply::Context("PreToolUse", FREE.into()),
        Err(why) => Reply::Deny(format!(
            "Hard Eng refused this page: it says that the person asked for a redesign, but {why}. Next step: quote {MIN_WORDS} or more of the person's exact words that ask for it. If there are none, ask \"{QUESTION}\" and quote the answer \"yes\". Or remove the redesign line, make the change in the real app and show before and after captures."
        )),
    })
}

/// A mockup that the person asked for in an earlier session of this project: its file name and the quoted words.
struct Known<'c> {
    cwd: &'c Path,
    name: String,
}

impl<'c> Known<'c> {
    /// `None` for a plain yes on a page with no title, because nothing tells its design from another one.
    fn of(cwd: &'c Path, file: &str, page: &str, quote: &str) -> Option<Known<'c>> {
        let words = read_quote(quote);
        let title = if is_yes(&words) {
            title(page)?
        } else {
            String::new()
        };
        let file = Path::new(file).file_name().unwrap_or_default();
        let parts = [file.as_encoded_bytes(), words.as_bytes(), title.as_bytes()];
        let name = format!("{}.mockup", sha256_hex(&parts.join(&b'\n')));
        Some(Known { cwd, name })
    }

    /// A note that cannot be written costs the next session one question, and this one nothing.
    fn keep(&self) {
        approval::keep_note(self.cwd, &self.name).ok();
    }

    fn is_kept(&self) -> bool {
        approval::has_note(self.cwd, &self.name).unwrap_or(false)
    }
}

/// The words of the first title of a page, in any case and with any attributes.
fn title(page: &str) -> Option<String> {
    let small = page.to_ascii_lowercase();
    let mut starts = small
        .match_indices("<title")
        .map(|(at, tag)| at + tag.len());
    let from = starts.find(|at| {
        let next = small.get(*at..).and_then(|rest| rest.chars().next());
        next.is_some_and(|sign| sign == '>' || sign.is_whitespace())
    })?;
    let start = from + small.get(from..)?.find('>')? + 1;
    let end = start + small.get(start..)?.find("</title")?;
    let title = folded(page.get(start..end)?);
    (!title.is_empty()).then_some(title)
}

/// The quoted words as they are compared: with no HTML escapes and no sign at the end.
fn read_quote(quote: &str) -> String {
    let decoded = quick_xml::escape::unescape(quote).map_or_else(|_| quote.into(), String::from);
    folded(&decoded)
        .trim_end_matches(['.', '!', '?', ' '])
        .to_owned()
}

fn opened(path: &Path) -> Result<File, String> {
    let found = fs::metadata(path).map_err(|error| error.to_string())?;
    if !found.is_file() {
        return Err("it is not a plain file".into());
    }
    File::open(path).map_err(|error| error.to_string())
}

fn page(path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    let read = opened(path)?.take(MOST_PAGE + 1).read_to_end(&mut bytes);
    if read.map_err(|error| error.to_string())? as u64 > MOST_PAGE {
        return Err(format!("it has more than {MOST_PAGE} bytes"));
    }
    String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".into())
}

enum Claim<'p> {
    None,
    OtherForm,
    Words(&'p str),
}

/// The first comment of the form `<!-- redesign: "words" -->`.
fn claim(page: &str) -> Claim<'_> {
    let mut found = Claim::None;
    for part in page.split("<!--").skip(1) {
        let (body, is_closed) = match part.split_once("-->") {
            Some((body, _)) => (body.trim(), true),
            None => (part.trim(), false),
        };
        let mark = "redesign:";
        let is_marked = body
            .get(..mark.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(mark));
        let Some(rest) = body.get(mark.len()..).filter(|_| is_marked) else {
            continue;
        };
        let quoted = rest.trim().strip_prefix('"');
        match quoted.and_then(|rest| rest.strip_suffix('"')) {
            Some(words) if is_closed => return Claim::Words(words),
            _ => found = Claim::OtherForm,
        }
    }
    found
}

/// Words with no difference in case, spaces or curly signs.
fn folded(text: &str) -> String {
    let straight: String = text
        .chars()
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            '\u{2013}' | '\u{2014}' => '-',
            c => c,
        })
        .collect();
    let words: Vec<&str> = straight.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// A sign of a script that writes no space between words.
fn is_spaceless(c: char) -> bool {
    matches!(c, '\u{e00}'..='\u{eff}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17ff}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')
}

/// Whether the message holds the words, with no part of a longer word at an end.
fn holds(message: &str, words: &str) -> bool {
    let joins = |edge: Option<char>, beside: Option<char>| {
        edge.is_some_and(|c| c.is_alphanumeric() && !is_spaceless(c))
            && beside.is_some_and(char::is_alphanumeric)
    };
    message.match_indices(words).any(|(at, _)| {
        let before = message.get(..at).and_then(|text| text.chars().next_back());
        let after = message.get(at + words.len()..);
        !joins(words.chars().next(), before)
            && !joins(
                words.chars().next_back(),
                after.and_then(|text| text.chars().next()),
            )
    })
}

/// The words that can follow a yes and take nothing back.
const AFTER_YES: [&str; 22] = [
    "a", "ahead", "do", "free", "go", "good", "great", "i", "it", "make", "mockup", "new", "of",
    "one", "please", "redesign", "show", "me", "sure", "thanks", "that", "want",
];

fn is_yes(answer: &str) -> bool {
    let answer = approval::plain(answer);
    let mut words = answer
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| !word.is_empty());
    approval::agrees(&answer)
        || words.next() == Some("yes") && words.all(|word| AFTER_YES.contains(&word))
}

/// Whether the text ends with `QUESTION`, asks nothing else and does not say what a yes means.
fn asks(text: &str) -> bool {
    let text = folded(text);
    let text = text.trim_end_matches(['*', '_', '"', '`', ' ']);
    text.strip_suffix(&folded(QUESTION)).is_some_and(|before| {
        !before.contains('?')
            && !before
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| word == "yes")
    })
}

fn proved(quote: &str, transcript: Option<&Path>) -> Result<(), String> {
    let as_written = folded(quote)
        .trim_end_matches(['.', '!', '?', ' '])
        .to_owned();
    let forms = [as_written, read_quote(quote)];
    let is_answer = forms
        .iter()
        .any(|form| approval::agrees(&approval::plain(form)));
    let is_enough = |form: &String| {
        let words = form.split_whitespace();
        let words = words.filter(|word| word.chars().any(char::is_alphanumeric));
        words.count() >= MIN_WORDS || form.chars().filter(|c| is_spaceless(*c)).count() >= MIN_SIGNS
    };
    let forms: Vec<&String> = forms.iter().filter(|form| is_enough(form)).collect();
    if !is_answer && forms.is_empty() {
        return Err(format!(
            "{quote:?} is too short to show what the person asked for"
        ));
    }
    let record = transcript
        .ok_or_else(|| "the client names no record of this session".to_owned())
        .and_then(Record::read)
        .map_err(|why| {
            format!("the record of this session cannot be read, so nothing shows who typed the words: {why}")
        })?;
    let is_said = record
        .said
        .iter()
        .any(|message| forms.iter().any(|form| holds(message, form)));
    if is_said || is_answer && record.agreed {
        return Ok(());
    }
    Err(if forms.is_empty() {
        format!("the person did not answer yes to \"{QUESTION}\" in this session")
    } else {
        format!("no message of the person in this session holds the words {quote:?}")
    })
}

/// Tags that a client puts at the start of a row of its own in the session record.
const LOG_TAGS: [&str; 16] = [
    "bash-input",
    "bash-stdout",
    "bash-stderr",
    "bash-exit-code",
    "local-command-stdout",
    "local-command-stderr",
    "local-command-caveat",
    "command-name",
    "command-message",
    "command-args",
    "ide_selection",
    "ide_opened_file",
    "terminal",
    "browser",
    "browser_instruction",
    "user-prompt-submit-hook",
];

/// The text without the reminders that a client puts into a message.
fn without_reminders(text: &str) -> String {
    let mut parts = text.split("<system-reminder>");
    let mut kept = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        if let Some((_, after)) = part.split_once("</system-reminder>") {
            kept.push_str(after);
        }
    }
    kept
}

fn is_client(text: &str) -> bool {
    let start = text.trim_start();
    let tag = start.strip_prefix('<').unwrap_or_default();
    let tag = tag.split(|c: char| c.is_whitespace() || c == '>').next();
    approval::is_notice(text) || tag.is_some_and(|tag| LOG_TAGS.contains(&tag))
}

/// The words after a slash command that the person typed.
fn command_words(text: &str) -> Option<&str> {
    let text = text.trim_start().strip_prefix("<command-")?;
    let (_, words) = text.split_once("<command-args>")?;
    let (words, _) = words.rsplit_once("</command-args>")?;
    Some(words)
}

/// Whether the client marks a message as one that the person did not type.
fn is_of_the_client(row: &Value) -> bool {
    let marks = ["isMeta", "isCompactSummary", "isVisibleInTranscriptOnly"];
    let origin = &row["origin"];
    marks.iter().any(|mark| row[*mark] == true)
        || !row["planContent"].is_null()
        || !row["sourceToolUseID"].is_null()
        || !origin.is_null() && origin["kind"] != "human"
}

/// The message of a row, when the client does not mark it as its own.
fn message(row: &Value) -> Option<&Value> {
    if row["isSidechain"] == true || is_of_the_client(row) {
        return None;
    }
    let queued = &row["attachment"];
    match row["type"].as_str()? {
        "user" => Some(&row["message"]["content"]),
        "attachment" => (queued["type"] == "queued_command"
            && queued["commandMode"] == "prompt"
            && !is_of_the_client(queued))
        .then(|| &queued["prompt"]),
        _ => None,
    }
}

/// The words of a message, and whether they follow a slash command. None for words of the client.
fn words(content: &Value) -> Option<(String, bool)> {
    let parts = content.as_array().into_iter().flatten();
    let parts = parts.filter_map(|part| part["text"].as_str());
    let parts: Vec<&str> = content.as_str().into_iter().chain(parts).collect();
    let command = parts.first().and_then(|first| command_words(first));
    let text = match command {
        Some(words) => words.to_owned(),
        None => {
            let own = parts.into_iter().filter(|part| !is_client(part));
            own.collect::<Vec<_>>().join(" ")
        }
    };
    let text = without_reminders(&text).trim().to_owned();
    (!text.is_empty() && !is_client(&text)).then_some((text, command.is_some()))
}

/// What the person typed in a row that holds no answer of a tool.
pub(crate) fn typed(row: &Value) -> Option<String> {
    said(message(row)?)
}

/// The words of the person in a message.
pub(crate) fn said(content: &Value) -> Option<String> {
    words(content).map(|(text, _)| text)
}

/// What the person typed and answered, by the session record of Claude Code.
#[derive(Default)]
struct Record {
    said: Vec<String>,
    /// The person said yes to `QUESTION`.
    agreed: bool,
    prompts: Vec<String>,
    /// The questions of each call of the question tool, with their labels.
    asked: HashMap<String, Vec<(String, Vec<String>)>>,
    /// The id and the text of the last message of the agent, until the person writes.
    last: Option<(String, String)>,
}

impl Record {
    fn read(path: &Path) -> Result<Record, String> {
        let mut record = Record::default();
        for line in BufReader::new(opened(path)?).split(b'\n') {
            let line = line.map_err(|error| error.to_string())?;
            if let Ok(row) = serde_json::from_slice::<Value>(&line) {
                record.row(&row);
            }
        }
        Ok(record)
    }

    fn row(&mut self, row: &Value) {
        if row["type"] == "assistant" {
            return self.agent(row);
        }
        if row["isSidechain"] == true {
            return;
        }
        let parts = row["message"]["content"].as_array().into_iter().flatten();
        let mut results = parts
            .filter(|part| part["type"] == "tool_result")
            .peekable();
        if row["type"] == "user" && results.peek().is_some() {
            results.for_each(|result| self.answered(row, result));
        } else if let Some(content) = message(row) {
            self.person(content);
        }
    }

    fn agent(&mut self, row: &Value) {
        self.prompts
            .extend(approval::prompts(row).map(|prompt| prompt.trim().to_owned()));
        if row["isSidechain"] == true {
            return;
        }
        let id = row["message"]["id"].as_str().unwrap_or_default();
        let parts = row["message"]["content"].as_array().into_iter().flatten();
        for part in parts {
            if part["type"] == "tool_use" && part["name"] == "AskUserQuestion" {
                let call = part["id"].as_str().unwrap_or_default();
                self.asked
                    .insert(call.into(), offered(&part["input"]["questions"]));
            }
            let Some(text) = part["text"].as_str().filter(|_| part["type"] == "text") else {
                continue;
            };
            match &mut self.last {
                Some((last, said)) if !id.is_empty() && last == id => {
                    said.push(' ');
                    said.push_str(text);
                }
                _ => self.last = Some((id.into(), text.into())),
            }
        }
    }

    /// One message: its text, or its blocks of text.
    fn person(&mut self, content: &Value) {
        let Some((text, is_command)) = words(content) else {
            return;
        };
        let is_prompt = |prompt: &String| {
            *prompt == text || is_command && prompt.starts_with('/') && prompt.ends_with(&text)
        };
        if self.prompts.iter().any(is_prompt) {
            return;
        }
        let asked = self.last.take();
        self.agreed |= asked.is_some_and(|(_, question)| asks(&question)) && is_yes(&text);
        self.said.push(folded(&text));
    }

    fn answered(&mut self, row: &Value, result: &Value) {
        let call = result["tool_use_id"].as_str().unwrap_or_default();
        let Some(questions) = self.asked.get(call) else {
            return;
        };
        let answers = row["toolUseResult"]["answers"].as_object();
        for (question, answer) in answers.into_iter().flatten() {
            let own = questions.iter().find(|(own, _)| own == question);
            let Some((answer, (_, labels))) = answer.as_str().zip(own) else {
                continue;
            };
            self.agreed |= asks(question) && is_yes(answer);
            if !is_labels(answer, labels) {
                self.said.push(folded(answer));
            }
        }
    }
}

/// Each question of a call of the question tool, with the labels of its options.
fn offered(questions: &Value) -> Vec<(String, Vec<String>)> {
    let questions = questions.as_array().into_iter().flatten();
    let labels = |question: &Value| {
        let options = question["options"].as_array().into_iter().flatten();
        let labels = options.filter_map(|option| option["label"].as_str());
        labels.map(str::to_owned).collect()
    };
    questions
        .filter_map(|own| Some((own["question"].as_str()?.to_owned(), labels(own))))
        .collect()
}

/// Whether the answer is only labels that the person chose, which are words of the agent.
fn is_labels(answer: &str, labels: &[String]) -> bool {
    labels.iter().any(|label| {
        let rest = answer.strip_prefix(label.as_str());
        rest.is_some_and(|rest| {
            rest.is_empty()
                || rest
                    .strip_prefix(", ")
                    .is_some_and(|rest| is_labels(rest, labels))
        })
    })
}
