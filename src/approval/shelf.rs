use super::question::{Kind, Question};
use super::reader::Verdict;
use crate::git;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::work::unique;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const LARGEST: u64 = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum By {
    Person,
    /// The program, by the standing answer or its end.
    Rule,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reply {
    pub id: String,
    pub act: String,
    pub scope: String,
    pub digest: String,
    pub verdict: Verdict,
    /// The exact words of the person, or none for an answer by rule.
    pub words: String,
    /// Milliseconds since 1970.
    pub at: u64,
    pub host: String,
    pub session: String,
    pub by: By,
}

/// A question with the time from which an answer to it counts.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Asked {
    pub question: Question,
    pub at: u64,
}

pub(super) enum State {
    Open,
    /// A later question on the same act and scope took its place.
    Replaced,
    Answered(Reply),
}

impl State {
    /// Whether a bare number or a yes can still answer the question.
    pub(super) fn is_open(&self) -> bool {
        match self {
            State::Open => true,
            State::Replaced => false,
            State::Answered(reply) => reply.verdict == Verdict::Unclear,
        }
    }
}

pub(super) fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(0))
}

fn data() -> Result<PathBuf, String> {
    let data = data_dir_from_env().map_err(|why| why.to_string())?;
    Ok(data.join("answers"))
}

fn write(folder: &Path, name: &str, text: &str) -> Result<(), String> {
    let fault = |why: std::io::Error| {
        format!(
            "{} cannot be written: {why}. Next step: make the folder writable, then do it again.",
            git::shown(&folder.join(name))
        )
    };
    let mut maker = DirBuilder::new();
    maker.recursive(true).mode(0o700);
    maker.create(folder).map_err(fault)?;
    let temp = folder.join(format!(".writing-{}-{}", std::process::id(), unique()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true).mode(0o600);
    let written = options
        .open(&temp)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .and_then(|()| fs::rename(&temp, folder.join(name)));
    written.map_err(|why| {
        fs::remove_file(&temp).ok();
        fault(why)
    })
}

fn names(folder: &Path) -> Result<Vec<String>, String> {
    let entries = match fs::read_dir(folder) {
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries,
    };
    let names = entries.and_then(|entries| {
        let names = entries.map(|entry| Ok(entry?.file_name().into_string().ok()));
        names.collect::<Result<Vec<_>, std::io::Error>>()
    });
    let fault = |why| {
        format!(
            "{} cannot be read: {why}. Next step: make the folder readable, then do it again.",
            git::shown(folder)
        )
    };
    Ok(names.map_err(fault)?.into_iter().flatten().collect())
}

/// The questions and answers of one project, for each of its worktrees and sessions.
pub(super) struct Shelf {
    pub project: String,
    folder: PathBuf,
    names: Vec<String>,
}

/// The questions that one session asked.
pub(super) struct Session(PathBuf);

impl Session {
    pub(super) fn of(id: &str) -> Result<Session, String> {
        Ok(Session(
            data()?.join("open").join(sha256_hex(id.as_bytes())),
        ))
    }

    pub(super) fn add(&self, shelf: &Shelf, id: &str) -> Result<(), String> {
        write(&self.0, &format!("{}.{id}", shelf.project), "")
    }

    /// Each question that is still open, with its shelf.
    pub(super) fn open(&self) -> Result<Vec<(Shelf, Asked)>, String> {
        let mut open = Vec::new();
        for name in names(&self.0)? {
            let Some((project, id)) = name.split_once('.').filter(|(first, _)| !first.is_empty())
            else {
                continue;
            };
            let shelf = Shelf::named(project)?;
            let asked = shelf.asked(id)?;
            match asked {
                Some(asked) if shelf.state(&asked)?.is_open() => open.push((shelf, asked)),
                _ => {
                    fs::remove_file(self.0.join(&name)).ok();
                }
            }
        }
        Ok(open)
    }
}

impl Shelf {
    pub(super) fn named(project: &str) -> Result<Shelf, String> {
        let folder = data()?.join(project);
        Ok(Shelf {
            project: project.to_owned(),
            names: names(&folder)?,
            folder,
        })
    }

    pub(super) fn of(root: &Path) -> Result<Shelf, String> {
        let common = git::common_dir(root).map_err(|why| {
            format!("the project is not known: {why}. Next step: run the command in the project folder, a Git repository.")
        })?;
        let common = fs::canonicalize(&common).unwrap_or(common);
        Shelf::named(&sha256_hex(common.as_os_str().as_encoded_bytes()))
    }

    fn damaged(&self, name: &str, why: &str) -> String {
        format!(
            "{} is damaged ({why}), so it approves nothing. Next step: ask the person to remove that file, then ask the question again.",
            git::shown(&self.folder.join(name))
        )
    }

    fn load<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, String> {
        let mut text = String::new();
        let read = File::open(self.folder.join(name))
            .and_then(|file| file.take(LARGEST).read_to_string(&mut text));
        match read {
            Err(why) if why.kind() == ErrorKind::NotFound => return Ok(None),
            Err(why) => return Err(self.damaged(name, &why.to_string())),
            Ok(_) => {}
        }
        let read = serde_json::from_str(&text);
        read.map(Some)
            .map_err(|why| self.damaged(name, &why.to_string()))
    }

    pub(super) fn asked(&self, id: &str) -> Result<Option<Asked>, String> {
        let name = format!("{id}.question");
        let asked: Option<Asked> = self.load(&name)?;
        match asked {
            Some(asked) if asked.question.id() != id => {
                Err(self.damaged(&name, "its text is not the one that was asked"))
            }
            asked => Ok(asked),
        }
    }

    pub(super) fn ask(&self, question: &Question) -> Result<Asked, String> {
        let asked = Asked {
            question: question.clone(),
            at: now(),
        };
        let name = format!("{}.question", question.id());
        write(&self.folder, &name, &serde_json::json!(asked).to_string())?;
        Ok(asked)
    }

    pub(super) fn keep(&self, reply: &Reply) -> Result<(), String> {
        let name = format!("{}.{}-{}.answer", reply.id, reply.at, unique());
        write(&self.folder, &name, &serde_json::json!(reply).to_string())
    }

    /// Each question, or the fault of its file.
    pub(super) fn all(&self) -> Vec<Result<Asked, String>> {
        let names = self.names.iter();
        let ids = names.filter_map(|name| name.strip_suffix(".question"));
        ids.filter_map(|id| self.asked(id).transpose()).collect()
    }

    /// The answers to a question, the oldest first, without those to another text, act or scope.
    pub(super) fn replies(&self, question: &Question) -> Result<Vec<Reply>, String> {
        let start = format!("{}.", question.id());
        let digest = question.digest();
        let mut replies = Vec::new();
        for name in &self.names {
            if !(name.starts_with(&start) && name.ends_with(".answer")) {
                continue;
            }
            let Some(reply) = self.load::<Reply>(name)? else {
                continue;
            };
            let is_whole = match (reply.by, reply.verdict) {
                (_, Verdict::Option(number)) if question.option(number).is_none() => false,
                (By::Person, _) | (By::Rule, Verdict::Refusal) => true,
                (By::Rule, Verdict::Option(number)) => {
                    question.kind == Kind::Choice && number == question.recommended
                }
                (By::Rule, Verdict::Unclear) => false,
            };
            if !is_whole {
                return Err(self.damaged(name, "the question has no such answer"));
            }
            if (&reply.digest, &reply.act, &reply.scope)
                == (&digest, &question.act, &question.scope)
            {
                replies.push(reply);
            }
        }
        replies.sort_by_key(|reply| reply.at);
        Ok(replies)
    }

    fn last(&self, asked: &Asked) -> Result<Option<Reply>, String> {
        let last = self.replies(&asked.question)?.pop();
        Ok(last.filter(|reply| reply.at >= asked.at))
    }

    pub(super) fn state(&self, asked: &Asked) -> Result<State, String> {
        let newest = self.newest(&asked.question.act, &asked.question.scope)?;
        Ok(match newest {
            Some((other, _)) if other.question != asked.question => State::Replaced,
            Some((_, Some(reply))) => State::Answered(reply),
            _ => State::Open,
        })
    }

    /// The question on this act and scope that was asked or answered last.
    pub(super) fn newest(
        &self,
        act: &str,
        scope: &str,
    ) -> Result<Option<(Asked, Option<Reply>)>, String> {
        let mut newest: Option<(Asked, Option<Reply>)> = None;
        let mut at = 0;
        for asked in self.all() {
            let asked = asked?;
            if asked.question.act != act || asked.question.scope != scope {
                continue;
            }
            let last = self.last(&asked)?;
            let time = last.as_ref().map_or(asked.at, |reply| reply.at);
            if newest.is_none() || time > at {
                at = time;
                newest = Some((asked, last));
            }
        }
        Ok(newest)
    }
}
