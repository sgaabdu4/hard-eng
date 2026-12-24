mod question;
mod reader;
mod shelf;

use question::{Kind, Question, shown};
use reader::Verdict;
use serde_json::Value;
use shelf::{Asked, By, Reply, Session, Shelf, State, now};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MOST_INPUT: u64 = 16 * 1024;
const MOST_WORDS: usize = 4000;
/// How many unclear messages one question keeps.
const MOST_UNCLEAR: usize = 20;

/// The answer to one question.
pub struct Given {
    pub id: String,
    pub question: String,
    /// The label of the chosen option.
    pub option: Option<String>,
    /// The exact words of the person; empty for an answer by rule.
    pub words: String,
    /// Milliseconds since 1970.
    pub at: u64,
    pub by_rule: bool,
}

/// What is known of one act in one scope. Only `Yes` approves.
pub enum Answer {
    NotAsked,
    Open(String),
    Unclear(Given),
    No(Given),
    Yes(Given),
}

/// The answer to the question on this act and scope that was asked or answered last.
pub fn find(root: &Path, act: &str, scope: &str) -> Result<Answer, String> {
    let found = Shelf::of(root)?.newest(act, scope)?;
    Ok(match found {
        None => Answer::NotAsked,
        Some((asked, None)) => Answer::Open(asked.question.id()),
        Some((asked, Some(reply))) => answer(&asked.question, reply),
    })
}

fn answer(question: &Question, reply: Reply) -> Answer {
    let option = match reply.verdict {
        Verdict::Option(number) => question.option(number),
        _ => None,
    };
    let given = Given {
        id: reply.id,
        question: question.question.clone(),
        option: option.map(|option| option.label.clone()),
        words: reply.words,
        at: reply.at,
        by_rule: reply.by == By::Rule,
    };
    match reply.verdict {
        Verdict::Unclear => Answer::Unclear(given),
        Verdict::Option(number) if number == 1 || question.kind == Kind::Choice => {
            Answer::Yes(given)
        }
        _ => Answer::No(given),
    }
}

/// The time in UTC, by the calendar of the years 1970 and later.
fn date(at: u64) -> String {
    let seconds = at / 1000;
    let days = seconds / 86_400 + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let rest = day - (365 * year + year / 4 - year / 100);
    let part = (5 * rest + 2) / 153;
    let month = if part < 10 { part + 3 } else { part - 9 };
    let year = year + era * 400 + u64::from(month <= 2);
    let day = rest - (153 * part + 2) / 5 + 1;
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

const USAGE: &str = "usage: hard-eng ask [<file>] | ask --id <id> | ask --standing | ask --standing-off | answers [--find <words>] | answers --id <id> | answers --act <act> --scope <scope>";

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let done = match words {
        ["ask"] => read(std::io::stdin()).and_then(|text| ask(&Question::read(&text)?)),
        ["ask", "--standing"] => ask(&Question::standing()),
        ["ask", "--standing-off"] => standing_off(),
        ["ask", "--id", id] => stored(id).and_then(|(_, asked)| ask(&asked.question)),
        ["ask", file] if !file.starts_with('-') => std::fs::File::open(file)
            .map_err(|why| {
                format!("{} cannot be read: {why}. Next step: name a file with the record, or give the record on standard input.", shown(file))
            })
            .and_then(read)
            .and_then(|text| ask(&Question::read(&text)?)),
        ["answers"] => list(""),
        ["answers", "--find", words] => list(words),
        ["answers", "--id", id] => stored(id).and_then(|(shelf, asked)| {
            Ok(match shelf.state(&asked)? {
                State::Answered(reply) => told(&answer(&asked.question, reply)),
                State::Open => told(&Answer::Open(asked.question.id())),
                State::Replaced => (format!("{id}: no answer counts, because a later question on the same act and scope took its place. Next step: {}", again(id)), false),
            })
        }),
        ["answers", "--act", act, "--scope", scope] => {
            find(Path::new("."), act, scope).map(|answer| told(&answer))
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok((text, passed)) => {
            println!("{text}");
            if passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(why) => {
            eprintln!("hard-eng: {why}");
            ExitCode::FAILURE
        }
    }
}

fn read(from: impl Read) -> Result<String, String> {
    let mut text = String::new();
    let read = from.take(MOST_INPUT + 1).read_to_string(&mut text);
    match read {
        Ok(size) if size as u64 <= MOST_INPUT => Ok(text),
        Ok(_) => Err(format!(
            "the question has more than {MOST_INPUT} bytes. {}",
            question::FORM
        )),
        Err(why) => Err(format!(
            "the question cannot be read: {why}. {}",
            question::FORM
        )),
    }
}

fn again(id: &str) -> String {
    format!("run `hard-eng ask --id {id}` and show the person its text.")
}

fn stored(id: &str) -> Result<(Shelf, Asked), String> {
    let shelf = Shelf::of(Path::new("."))?;
    let named = reader::named(id).filter(|(_, rest)| rest.is_empty());
    let asked = named.map(|(id, _)| shelf.asked(&id)).transpose()?;
    let asked = asked.flatten().ok_or_else(|| {
        format!("this project has no question {:?}. Next step: run `hard-eng answers`, which names each question.", shown(id))
    })?;
    Ok((shelf, asked))
}

/// What one answer says, and the step after it.
fn parts(answer: &Answer) -> (String, String) {
    let source = |given: &Given| {
        let words = if given.by_rule {
            "by the rule of the standing answer, not in words of the person".into()
        } else {
            format!("in the words {:?}", shown(&given.words))
        };
        let option = given.option.as_ref().map(|label| format!("{label:?}, "));
        format!("{}{words}, {}", option.unwrap_or_default(), date(given.at))
    };
    match answer {
        Answer::Yes(given) => (
            format!("{}: yes: {}", given.id, source(given)),
            "do what the question names, and nothing more.".into(),
        ),
        Answer::No(given) => (
            format!("{}: no: {}", given.id, source(given)),
            "leave the act undone.".into(),
        ),
        Answer::Unclear(given) => (
            format!(
                "{}: unclear, so it approves nothing: {}",
                given.id,
                source(given)
            ),
            again(&given.id),
        ),
        Answer::Open(id) => (format!("{id}: open, with no answer yet"), again(id)),
        Answer::NotAsked => (
            "not asked: this project has no question on that act and scope".into(),
            "ask it with `hard-eng ask`.".into(),
        ),
    }
}

/// The line on one answer, and whether it is a yes.
fn told(answer: &Answer) -> (String, bool) {
    let (what, step) = parts(answer);
    (
        format!("{what}. Next step: {step}"),
        matches!(answer, Answer::Yes(_)),
    )
}

/// The client session that this command runs in, when exactly one client names it.
fn own_session() -> Option<String> {
    let named = |name: &str| std::env::var(name).ok().filter(|id| !id.is_empty());
    let claude = named("CLAUDE_CODE_SESSION_ID");
    let codex = named("CODEX_SESSION_ID").or_else(|| named("CODEX_THREAD_ID"));
    match (claude, codex) {
        (Some(_), Some(_)) => None,
        (claude, codex) => claude.or(codex),
    }
}

fn ask(question: &Question) -> Result<(String, bool), String> {
    let shelf = Shelf::of(Path::new("."))?;
    let id = question.id();
    let stored = shelf.asked(&id)?;
    let state = stored
        .as_ref()
        .map(|asked| shelf.state(asked))
        .transpose()?;
    let is_standing = *question == Question::standing();
    match &state {
        Some(State::Answered(reply))
            if reply.verdict != Verdict::Unclear && !(is_standing && reply.by == By::Rule) =>
        {
            let (text, _) = told(&answer(question, reply.clone()));
            let taken = if reply.by == By::Rule {
                "taken: recommended. "
            } else {
                ""
            };
            return Ok((
                format!("{taken}The question is not asked again. {text}"),
                true,
            ));
        }
        _ => {}
    }
    let standing = Question::standing();
    let rule = if question.kind == Kind::Choice {
        shelf.newest(&standing.act, &standing.scope)?
    } else {
        None
    };
    if !state.is_some_and(|state| state.is_open()) {
        shelf.ask(question)?;
    }
    if let Some((_, Some(yes))) = rule
        && yes.by == By::Person
        && yes.verdict == Verdict::Option(1)
    {
        let verdict = Verdict::Option(question.recommended);
        shelf.keep(&reply(question, verdict, By::Rule, "", ("", "")))?;
        let label = question
            .option(question.recommended)
            .map_or("", |option| &option.label);
        return Ok((
            format!(
                "taken: recommended, by the standing answer of {}. Question {id}: option {}, {label:?}. The person did not choose it. Next step: do it, and name it in your report.",
                date(yes.at),
                question.recommended
            ),
            true,
        ));
    }
    let session = own_session();
    if let Some(session) = &session {
        Session::of(session)?.add(&shelf, &id)?;
    }
    let how = if session.is_some() {
        "Show the person the text below as it is, and end your turn."
    } else {
        "Show the person the text below as it is, and end your turn. This session is not known, so only an answer with the id counts."
    };
    Ok((
        format!(
            "hard-eng ask: question {id} is open. {how} Then run `hard-eng answers --id {id}`.\n\n{}",
            question.text()
        ),
        true,
    ))
}

fn standing_off() -> Result<(String, bool), String> {
    let shelf = Shelf::of(Path::new("."))?;
    let question = Question::standing();
    if shelf.asked(&question.id())?.is_some() {
        shelf.keep(&reply(&question, Verdict::Refusal, By::Rule, "", ("", "")))?;
    }
    Ok((
        "The standing answer is off. Each choice is asked again.".into(),
        true,
    ))
}

fn reply(question: &Question, verdict: Verdict, by: By, words: &str, from: (&str, &str)) -> Reply {
    let mut kept: String = words.chars().take(MOST_WORDS).collect();
    if kept.len() < words.len() {
        kept.push('…');
    }
    Reply {
        id: question.id(),
        act: question.act.clone(),
        scope: question.scope.clone(),
        digest: question.digest(),
        verdict,
        words: kept,
        at: now(),
        host: from.0.to_owned(),
        session: from.1.to_owned(),
        by,
    }
}

/// Each question and answer with the words in it, the newest first.
fn list(words: &str) -> Result<(String, bool), String> {
    let shelf = Shelf::of(Path::new("."))?;
    let words = words.to_lowercase();
    let mut lines = Vec::new();
    let mut faults = Vec::new();
    for asked in shelf.all() {
        let found = asked.and_then(|asked| Ok((shelf.replies(&asked.question)?, asked)));
        let (replies, asked) = match found {
            Ok(found) => found,
            Err(why) => {
                faults.push(why);
                continue;
            }
        };
        let question = &asked.question;
        let what = format!(
            "{:?} ({}, for {})",
            question.question, question.act, question.scope
        );
        if replies.is_empty() {
            lines.push((
                asked.at,
                format!("{}: open, asked {}. {what}", question.id(), date(asked.at)),
            ));
        }
        for reply in replies {
            let void = if reply.at < asked.at {
                ", void since it was asked again"
            } else {
                ""
            };
            let at = reply.at;
            let (text, _) = parts(&answer(question, reply));
            lines.push((at, format!("{text}{void}. {what}")));
        }
    }
    lines.retain(|(_, line)| {
        let line = line.to_lowercase();
        words.split_whitespace().all(|word| line.contains(word))
    });
    lines.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let mut lines: Vec<String> = lines.into_iter().map(|(_, line)| line).collect();
    if lines.is_empty() {
        lines.push("No question and no answer of this project holds these words.".into());
    }
    let is_whole = faults.is_empty();
    lines.extend(faults);
    Ok((lines.join("\n"), is_whole))
}

/// Whether a client that gets these words as a message can take them as an answer.
pub(crate) fn reads_as_answer(words: &str) -> bool {
    reader::named(words).is_some() || reader::agrees(&reader::plain(words))
}

/// An event of a client with words of the person.
pub(crate) struct Heard<'h> {
    pub cwd: &'h Path,
    pub host: &'static str,
    pub session: &'h str,
    pub transcript: Option<&'h PathBuf>,
}

fn unstored(why: &str) -> String {
    format!("Hard Eng did not store an answer of the person: {why}")
}

impl Heard<'_> {
    /// Stores a message that answers a question. Gives the line for the agent.
    pub(crate) fn message(&self, words: &str) -> Option<String> {
        if words.trim().is_empty() || reader::is_notice(words) {
            return None;
        }
        self.answered(words)
            .unwrap_or_else(|why| Some(unstored(&why)))
    }

    fn answered(&self, words: &str) -> Result<Option<String>, String> {
        let open = Session::of(self.session)?.open()?;
        if let Some((id, rest)) = reader::named(words) {
            let own = open.iter().find(|(_, asked)| asked.question.id() == id);
            if let Some((shelf, asked)) = own {
                return self.store(shelf, asked, reader::read(&asked.question, rest), words);
            }
            if let Ok(shelf) = Shelf::of(self.cwd)
                && let Some(asked) = shelf.asked(&id)?
            {
                return self.store(&shelf, &asked, reader::read(&asked.question, rest), words);
            }
        }
        if let [(shelf, asked)] = &*open {
            let verdict = reader::read(&asked.question, words);
            return self.store(shelf, asked, verdict, words);
        }
        let is_answer = open
            .iter()
            .any(|(_, asked)| reader::read(&asked.question, words) != Verdict::Unclear);
        let ids: Vec<String> = open.iter().map(|(_, asked)| asked.question.id()).collect();
        Ok(is_answer.then(|| {
            format!("Hard Eng: {} questions are open ({}), so the person's {:?} answers none of them. Next step: ask the person to answer with the id, such as `{} 1`.", ids.len(), ids.join(", "), shown(words.trim()), ids.first().map_or("", String::as_str))
        }))
    }

    fn store(
        &self,
        shelf: &Shelf,
        asked: &Asked,
        verdict: Verdict,
        words: &str,
    ) -> Result<Option<String>, String> {
        let question = &asked.question;
        let id = question.id();
        if self
            .transcript
            .is_some_and(|path| reader::is_scheduled(path, words))
        {
            return Ok(Some(unstored(&format!(
                "a tool call of this session gave the same words as a prompt, so question {id} is still open. Next step: ask the person to answer with `{id} <number>`."
            ))));
        }
        if verdict == Verdict::Unclear {
            let replies = shelf.replies(question)?;
            let unclear = replies
                .iter()
                .filter(|reply| reply.verdict == Verdict::Unclear);
            let is_first = replies
                .last()
                .is_none_or(|reply| reply.verdict != Verdict::Unclear || reply.at < asked.at);
            if !is_first && unclear.count() >= MOST_UNCLEAR {
                return Ok(None);
            }
            shelf.keep(&reply(
                question,
                verdict,
                By::Person,
                words,
                (self.host, self.session),
            ))?;
            return Ok(is_first.then(|| format!("Hard Eng: the person's message is no clear answer to question {id}, so it approves nothing. Follow the message. If you still need the answer, {}", again(&id))));
        }
        let reply = reply(
            question,
            verdict,
            By::Person,
            words,
            (self.host, self.session),
        );
        shelf.keep(&reply)?;
        let (text, _) = told(&answer(question, reply));
        Ok(Some(format!(
            "Hard Eng stored the answer of the person to {:?}. {text}",
            question.question
        )))
    }

    /// Stores the answers that the person gave in the question tool of Claude Code.
    pub(crate) fn chosen(&self, response: &Value) -> Option<String> {
        let answers = response["answers"].as_object()?;
        let lines = answers.iter().filter_map(|(text, words)| {
            let words = words.as_str()?;
            let notes = response["annotations"][text]["notes"].as_str();
            let notes = notes.filter(|notes| !notes.trim().is_empty());
            let shown = response["questions"]
                .as_array()?
                .iter()
                .find(|own| own["question"] == **text)?;
            let labels = shown["options"]
                .as_array()?
                .iter()
                .map(|own| own["label"].as_str());
            let labels: Option<Vec<&str>> = labels.collect();
            self.picked(text, &labels?, words, notes)
                .unwrap_or_else(|why| Some(unstored(&why)))
        });
        let lines: Vec<String> = lines.collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    fn picked(
        &self,
        text: &str,
        labels: &[&str],
        words: &str,
        notes: Option<&str>,
    ) -> Result<Option<String>, String> {
        let shelf = Shelf::of(self.cwd)?;
        let mut same = Vec::new();
        for asked in shelf.all() {
            let asked = asked?;
            if asked.question.question == text.trim() {
                let is_replaced = matches!(shelf.state(&asked)?, State::Replaced);
                same.extend((!is_replaced).then_some(asked));
            }
        }
        let asked = match &*same {
            [] => return Ok(None),
            [asked] => asked,
            _ => return Err("this project has more than one question with that text. Next step: ask the person to answer with `<id> <number>`.".into()),
        };
        let id = asked.question.id();
        if !asked
            .question
            .options
            .iter()
            .map(|option| &*option.label)
            .eq(labels.iter().copied())
        {
            return Err(format!(
                "the tool showed other labels than question {id} has. Next step: ask again with exactly the labels of `hard-eng ask --id {id}`."
            ));
        }
        match notes {
            Some(notes) => self.store(
                &shelf,
                asked,
                Verdict::Unclear,
                &format!("{words}\n{notes}"),
            ),
            None => self.store(&shelf, asked, reader::read(&asked.question, words), words),
        }
    }
}
