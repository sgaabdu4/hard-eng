mod question;
mod reader;
mod shelf;

use crate::guard;
pub(crate) use question::shows_nothing;
use question::{Kind, Question};
use reader::Verdict;
pub(crate) use reader::{agrees, is_notice, plain, prompts};
use serde_json::Value;
pub(crate) use shelf::now;
use shelf::{Asked, Reply, Session, Shelf, State};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MOST_INPUT: u64 = 16 * 1024;
const MOST_WORDS: usize = 4000;

/// The answer to one question.
pub struct Given {
    pub id: String,
    pub question: String,
    /// The label of the chosen option.
    pub option: Option<String>,
    /// The exact words of the person.
    pub words: String,
    /// Milliseconds since 1970.
    pub at: u64,
}

/// What is known of one act in one scope. Only `Yes` approves.
pub enum Answer {
    NotAsked,
    Open(String),
    No(Given),
    /// The chosen option of a `choice`, which approves no act.
    Chosen(Given),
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

/// An answer that stands.
pub(crate) struct Answered {
    pub is_yes: bool,
    pub given: Given,
}

/// Each answer of the project on an act that is wanted, in each scope, the oldest first.
pub(crate) fn answered(
    root: &Path,
    wanted: &dyn Fn(&str) -> bool,
) -> Result<Vec<Answered>, String> {
    let shelf = Shelf::of(root)?;
    let mut found = Vec::new();
    for asked in shelf.all() {
        let asked = asked?;
        if wanted(&asked.question.act)
            && let State::Answered(reply) = shelf.state(&asked)?
        {
            let (is_yes, given) = match answer(&asked.question, reply) {
                Answer::Yes(given) => (true, given),
                Answer::No(given) | Answer::Chosen(given) => (false, given),
                Answer::NotAsked | Answer::Open(_) => continue,
            };
            found.push(Answered { is_yes, given });
        }
    }
    found.sort_by_key(|one| one.given.at);
    Ok(found)
}

/// Keeps a mark in the answers of the project, for a later session.
pub(crate) fn keep_note(root: &Path, name: &str) -> Result<(), String> {
    Shelf::of(root)?.mark(name)
}

pub(crate) fn has_note(root: &Path, name: &str) -> Result<bool, String> {
    Ok(Shelf::of(root)?.is_marked(name))
}

fn answer(question: &Question, reply: Reply) -> Answer {
    let option = match reply.verdict {
        Verdict::Option(number) => question.option(number),
        Verdict::Refusal => None,
    };
    let given = Given {
        id: reply.id,
        question: question.question.clone(),
        option: option.map(|option| option.label.clone()),
        words: reply.words,
        at: reply.at,
    };
    match reply.verdict {
        Verdict::Option(_) if question.kind == Kind::Choice => Answer::Chosen(given),
        Verdict::Option(1) => Answer::Yes(given),
        _ => Answer::No(given),
    }
}

/// The id of a question, which stands for its act, its scope and each of its words.
pub(crate) fn id_of(record: &str) -> Result<String, String> {
    Ok(Question::read(record)?.id())
}

/// The time in UTC, by the calendar of the years 1970 and later.
pub(crate) fn date(at: u64) -> String {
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

/// The data folder that holds the store of the answers.
pub(crate) fn data() -> Result<String, String> {
    let store = shelf::data()?;
    let above = store.parent().unwrap_or(&store);
    let above = above.to_str();
    above
        .map(str::to_owned)
        .ok_or_else(|| "the data folder is no text".to_owned())
}

/// Whether a file stands in the store of the answers, also when nothing is there yet.
pub(crate) fn holds(file: &Path) -> bool {
    let Ok(store) = shelf::data() else {
        return false;
    };
    let plain = guard::plain(file);
    let store = real(&store);
    [file, &*plain]
        .iter()
        .any(|path| real(path).starts_with(&store))
}

/// The path with each link in the part of it that is there followed.
fn real(path: &Path) -> PathBuf {
    let mut above = path.ancestors();
    let found = above.find_map(|above| Some((above, fs::canonicalize(above).ok()?)));
    let Some((above, real)) = found else {
        return path.to_owned();
    };
    path.strip_prefix(above)
        .map_or_else(|_| path.to_owned(), |rest| real.join(rest))
}

pub(crate) const USAGE: &str = "usage: hard-eng ask < <record> | ask --id <id> | ask --standing | ask --standing-off | answers [--find <words>] | answers --id <id> | answers --act <act> --scope <scope>";

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let done = match words {
        ["ask"] => read(std::io::stdin()).and_then(|text| ask(&Question::read(&text)?)),
        ["ask", "--standing"] => ask(&Question::standing()),
        ["ask", "--standing-off"] => standing_off(),
        ["ask", "--id", id] => stored(id).and_then(|(_, asked)| ask(&asked.question)),
        ["answers"] => list(""),
        ["answers", "--find", words @ ..] if !words.is_empty() => list(&words.join(" ")),
        ["answers", "--id", id] => stored(id).and_then(|(shelf, asked)| {
            Ok(match shelf.state(&asked)? {
                State::Answered(reply) => {
                    let answer = answer(&asked.question, reply);
                    let is_chosen = matches!(answer, Answer::Chosen(_));
                    let (line, passed) = told(&answer);
                    (line, passed || is_chosen)
                }
                State::Open => match shelf.ended(&asked.question) {
                    Some(why) => (format!("{id}: ended, {why}. Next step: ask again when the work goes on."), false),
                    None => told(&Answer::Open(asked.question.id())),
                },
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
        format!("this project has no question {id:?}. Next step: run `hard-eng answers`, which names each question.")
    })?;
    Ok((shelf, asked))
}

/// What one answer says, and the step after it.
fn parts(answer: &Answer) -> (String, String) {
    let source = |given: &Given| {
        let option = given.option.as_ref().map(|label| format!("{label:?}, "));
        let option = option.unwrap_or_default();
        format!("{option}in the words {:?}, {}", given.words, date(given.at))
    };
    let change = |given: &Given| {
        format!(
            "To change the answer, the person writes `{} <number>`.",
            given.id
        )
    };
    match answer {
        Answer::Yes(given) => (
            format!("{}: yes: {}", given.id, source(given)),
            format!(
                "do what the question names, and nothing more. {}",
                change(given)
            ),
        ),
        Answer::Chosen(given) => (
            format!("{}: chosen: {}", given.id, source(given)),
            format!("do that option. {}", change(given)),
        ),
        Answer::No(given) => (
            format!("{}: no: {}", given.id, source(given)),
            format!("leave it undone. {}", change(given)),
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
pub(crate) fn own_session() -> Option<String> {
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
    if let Some(State::Answered(reply)) = state {
        let answer = answer(question, reply);
        let (text, _) = told(&answer);
        let is_no = matches!(answer, Answer::No(_));
        return Ok((format!("The question is not asked again. {text}"), !is_no));
    }
    let standing = Question::standing();
    if question.kind == Kind::Choice
        && let Answer::Yes(yes) = find(Path::new("."), &standing.act, &standing.scope)?
    {
        let option = question.option(question.recommended);
        return Ok((
            format!(
                "taken: recommended, by the standing answer of {}. Option {}, {:?}. The person did not choose it, and nothing is stored. Next step: do it, and name it in your report.",
                date(yes.at),
                question.recommended,
                option.map_or("", |option| &option.label)
            ),
            true,
        ));
    }
    if !matches!(state, Some(State::Open)) {
        shelf.ask(question)?;
    }
    shelf.place(question, Path::new("."))?;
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
        shelf.ask(&question)?;
    }
    Ok((
        "The standing answer is off. The person is asked each new choice.".into(),
        true,
    ))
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
            let ended = shelf.ended(question).map(|why| format!("ended, {why}"));
            let state = ended.unwrap_or_else(|| "open".into());
            lines.push((
                asked.at,
                format!(
                    "{}: {state}, asked {}. {what}",
                    question.id(),
                    date(asked.at)
                ),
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

/// Whether the text is a question that `hard-eng ask` stored for the project.
pub(crate) fn is_question(root: &Path, text: &str) -> bool {
    Shelf::of(root).is_ok_and(|shelf| {
        let mut all = shelf.all().into_iter().flatten();
        all.any(|asked| asked.question.is_shown_as(text))
    })
}

/// Whether a client that gets these words as a message can take them as an answer. A bare answer counts only in a session that goes on.
pub(crate) fn reads_as_answer(words: &str, goes_on: bool) -> bool {
    let is_answer = |words: &str| {
        let words = reader::plain(words);
        reader::number(&words).is_some() || reader::agrees(&words)
    };
    reader::named(words).is_some_and(|(_, rest)| is_answer(rest)) || goes_on && is_answer(words)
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

/// The line on questions that wait for an answer with the id.
fn left(open: &[(Shelf, Asked)], is_left: impl Fn(&str) -> bool) -> Option<String> {
    let live = open
        .iter()
        .filter(|(shelf, asked)| shelf.ended(&asked.question).is_none());
    let ids = live.map(|(_, asked)| asked.question.id());
    let ids: Vec<String> = ids.filter(|id| is_left(id)).collect();
    ids.first()?;
    let count = match ids.len() {
        1 => "1 question is".to_owned(),
        many => format!("{many} questions are"),
    };
    Some(format!(
        "Hard Eng: {count} still open ({}). If you still need an answer, show the person only the one you need now with `hard-eng ask --id <id>`, and the next answer counts for it.",
        ids.join(", ")
    ))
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

    /// Each message of the person ends the time in which a bare answer counts.
    fn answered(&self, words: &str) -> Result<Option<String>, String> {
        let open = Session::of(self.session)?.close()?;
        let lines = words.lines().filter(|line| !line.trim().is_empty());
        let named: Option<Vec<_>> = lines.map(reader::named).collect();
        let named = named.filter(|named| named.len() > 1);
        let named = named.or_else(|| Some(vec![reader::named(words)?]));
        let mut told = Vec::new();
        for (at, (id, rest)) in named.iter().flatten().enumerate() {
            let same = |(own, _): &&(String, &str)| own == id;
            if named.iter().flatten().take(at).any(|own| same(&own)) {
                continue;
            }
            let line = if named.iter().flatten().filter(same).count() > 1 {
                Err(format!(
                    "the message answers question {id} more than once. Next step: {}",
                    again(id)
                ))
            } else {
                self.by_id(&open, id, rest, words)
            };
            told.extend(line.unwrap_or_else(|why| Some(unstored(&why))));
        }
        if !told.is_empty() {
            let is_left = |id: &str| !named.iter().flatten().any(|(own, _)| own == id);
            told.extend(left(&open, is_left));
            return Ok(Some(told.join("\n")));
        }
        for id in self.mentioned(words)? {
            if !open.iter().any(|(_, asked)| asked.question.id() == id) {
                told.push(format!(
                    "Hard Eng: the person's message names question {id} and is no clear answer to it, so its state stays. Follow the message. If the person meant an answer, they write `{id} <number>`."
                ));
            }
        }
        if !told.is_empty() {
            told.extend(left(&open, |_| true));
            return Ok(Some(told.join("\n")));
        }
        if let [(shelf, asked)] = &*open {
            let verdict = reader::read(&asked.question, words);
            if verdict.is_none() && shelf.ended(&asked.question).is_some() {
                return Ok(None);
            }
            return self.store(shelf, asked, verdict, words);
        }
        // A bare yes, no or number fits each question alike.
        let is_bare = reader::is_answer(words);
        let mut labelled = open
            .iter()
            .filter(|_| !is_bare)
            .filter_map(|(shelf, asked)| {
                Some((shelf, asked, reader::by_label(&asked.question, words)?))
            });
        if let (Some((shelf, asked, verdict)), None) = (labelled.next(), labelled.next()) {
            return self.store(shelf, asked, Some(verdict), words);
        }
        Ok(left(&open, |_| true).map(|line| {
            format!(
                "{line} The person's message is the label of no single one of them. Follow the message."
            )
        }))
    }

    /// The questions of the project whose id stands somewhere in the words.
    fn mentioned(&self, words: &str) -> Result<Vec<String>, String> {
        let words = words.split(|c: char| !c.is_ascii_alphanumeric());
        let mut ids: Vec<String> = words.filter_map(reader::id).collect();
        ids.sort();
        ids.dedup();
        if ids.is_empty() {
            return Ok(ids);
        }
        let Ok(shelf) = Shelf::of(self.cwd) else {
            return Ok(Vec::new());
        };
        let mut known = Vec::new();
        for id in ids {
            known.extend(shelf.asked(&id)?.map(|_| id));
        }
        Ok(known)
    }

    /// The line on an answer with the id, or nothing when no question has it.
    fn by_id(
        &self,
        open: &[(Shelf, Asked)],
        id: &str,
        rest: &str,
        words: &str,
    ) -> Result<Option<String>, String> {
        let own = open.iter().find(|(_, asked)| asked.question.id() == id);
        if let Some((shelf, asked)) = own {
            return self.store(shelf, asked, reader::read(&asked.question, rest), words);
        }
        if let Ok(shelf) = Shelf::of(self.cwd)
            && let Some(asked) = shelf.asked(id)?
        {
            return self.store(&shelf, &asked, reader::read(&asked.question, rest), words);
        }
        if reader::is_answer(rest) || Shelf::is_known(id)? {
            return Err(format!(
                "this project has no question {id}. Next step: ask the person to write it in a session of the project that asked."
            ));
        }
        Ok(None)
    }

    fn store(
        &self,
        shelf: &Shelf,
        asked: &Asked,
        verdict: Option<Verdict>,
        words: &str,
    ) -> Result<Option<String>, String> {
        let question = &asked.question;
        let id = question.id();
        let Some(verdict) = verdict else {
            return Ok(Some(format!(
                "Hard Eng: the person's message is no clear answer to question {id}, so it approves nothing. Follow the message. If you still need the answer, {}",
                again(&id)
            )));
        };
        if self
            .transcript
            .is_some_and(|path| reader::is_scheduled(path, words))
        {
            return Err(format!(
                "a tool call of this session gave the same words as a prompt, so question {id} is still open. Next step: {}",
                again(&id)
            ));
        }
        if matches!(shelf.state(asked)?, State::Replaced) {
            return Err(format!(
                "a later question on the same act and scope took the place of question {id}. Next step: {}",
                again(&id)
            ));
        }
        let mut kept: String = words.chars().take(MOST_WORDS).collect();
        if kept.len() < words.len() {
            kept.push('…');
        }
        let reply = Reply {
            id,
            digest: question.digest(),
            verdict,
            words: kept,
            at: now(),
            host: self.host.to_owned(),
            session: self.session.to_owned(),
        };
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
        let mut lines: Vec<String> = lines.collect();
        if !answers.is_empty() {
            let open = Session::of(self.session).and_then(|session| session.close());
            let is_left =
                |asked: &Asked| !answers.keys().any(|text| asked.question.is_shown_as(text));
            match open {
                Ok(mut open) => {
                    open.retain(|(_, asked)| is_left(asked));
                    lines.extend(left(&open, |_| true));
                }
                Err(why) => lines.push(unstored(&why)),
            }
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The projects of the folder and of the questions that this session printed.
    fn shelves(&self) -> Result<Vec<Shelf>, String> {
        let mut projects = Session::of(self.session)?.projects()?;
        projects.extend(Shelf::of(self.cwd).map(|shelf| shelf.project));
        projects.sort();
        projects.dedup();
        projects
            .iter()
            .map(|project| Shelf::named(project))
            .collect()
    }

    fn picked(
        &self,
        text: &str,
        labels: &[&str],
        words: &str,
        notes: Option<&str>,
    ) -> Result<Option<String>, String> {
        let shelves = self.shelves()?;
        let (mut same, mut replaced, mut fault) = (Vec::new(), Vec::new(), None);
        for shelf in &shelves {
            for asked in shelf.all() {
                let asked = match asked {
                    Ok(asked) => asked,
                    Err(why) => {
                        fault = Some(why);
                        continue;
                    }
                };
                if !asked.question.is_shown_as(text) {
                    continue;
                }
                if matches!(shelf.state(&asked)?, State::Replaced) {
                    replaced.push((shelf, asked));
                } else {
                    same.push((shelf, asked));
                }
            }
        }
        if same.is_empty() {
            same.extend(replaced.pop());
        }
        if same.len() > 1 {
            let mut open = Vec::new();
            for (shelf, asked) in &same {
                open.push(matches!(shelf.state(asked)?, State::Open));
            }
            if open.contains(&true) {
                let mut open = open.into_iter();
                same.retain(|_| open.next() == Some(true));
            }
        }
        let (shelf, asked) = match &*same {
            [] => return fault.map_or(Ok(None), Err),
            [(shelf, asked)] => (*shelf, asked),
            many => {
                let ids: Vec<String> = many.iter().map(|(_, asked)| asked.question.id()).collect();
                return Err(format!(
                    "questions {} have that text. Next step: ask the person to answer with the id, such as `{} <number>`.",
                    ids.join(" and "),
                    ids.first().map_or("", |id| id)
                ));
            }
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
        let verdict = reader::read(&asked.question, words).filter(|_| notes.is_none());
        self.store(shelf, asked, verdict, words)
    }
}
