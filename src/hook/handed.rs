//! Who hands in the answer of a review or a look. It is only named, because no program on this machine can prove
//! that a reader read: it stops nothing.

use super::state::Slot;
use crate::approval::own_session;
use crate::git::{self, GitError};
use crate::guard;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use std::fs;
use std::path::{Path, PathBuf};

const HELPER: &str = "helper";
const APART: &str = "apart";
const WRITER: &str = "writer";

/// The two answers that a reader gives.
#[derive(Clone, Copy)]
pub(crate) enum Answer {
    Review,
    Look,
}

impl Answer {
    fn word(self) -> &'static str {
        match self {
            Answer::Review => "review",
            Answer::Look => "look",
        }
    }

    fn name(self, head: &str) -> String {
        format!("{}-{head}", self.word())
    }
}

/// The notes of one repository, one file for each answer and commit.
fn folder(root: &Path) -> Result<PathBuf, String> {
    let data = data_dir_from_env().map_err(|error| error.to_string())?;
    let common = git::common_dir(root).map_err(|GitError(why)| why)?;
    let project = sha256_hex(common.as_os_str().as_encoded_bytes());
    Ok(data.join("handed-in").join(project))
}

fn edits(session: &str, helper: Option<&str>) -> Slot {
    match helper {
        // Both ids are words of the client without a space.
        Some(helper) => Slot::edits(&format!("{session} {helper}")),
        None => Slot::edits(session),
    }
}

/// Keeps that the session or its helper changes a file of a repository.
pub(super) fn edited(session: &str, helper: Option<&str>, file: &Path) {
    let slot = edits(session, helper);
    let is_in_repository = || file.ancestors().skip(1).any(|at| at.join(".git").exists());
    if slot.read().is_none() && is_in_repository() {
        slot.keep("edited");
    }
}

/// Keeps who starts a command that hands in an answer.
pub(super) fn starts(session: &str, helper: Option<&str>, command: &str) {
    if !command.contains("--reply") {
        return;
    }
    let hands_in = |words: &Vec<String>| {
        let has = |wanted: &str| words.iter().any(|word| word == wanted);
        has("--reply") && (has("review") || has("look"))
    };
    if !guard::programs(command).iter().any(hands_in) {
        return;
    }
    let who = match (edits(session, helper).read(), helper) {
        (Some(_), _) => WRITER,
        (None, Some(_)) => HELPER,
        (None, None) => APART,
    };
    Slot::hands_in(session).keep(who);
}

/// Whether the session that hands an answer in is known to have changed files itself.
pub(crate) fn is_by_writer() -> bool {
    let who = own_session().and_then(|session| Slot::hands_in(&session).read());
    who.as_deref() == Some(WRITER)
}

/// Keeps for `head` who handed the answer in, and says it when that is the one who changed files.
pub(crate) fn note(root: &Path, answer: Answer, head: &str) -> Result<String, String> {
    let Some(session) = own_session() else {
        return Ok(String::new());
    };
    let slot = Slot::hands_in(&session);
    let Some(who) = slot.read() else {
        return Ok(String::new());
    };
    slot.forget();
    let file = folder(root)?.join(answer.name(head));
    Store::save_stats(&file, who.as_bytes())
        .map_err(|error| format!("who handed the {} in is not kept: {error}", answer.word()))?;
    Ok(match who.as_str() {
        WRITER => format!(
            "{} `hard-eng decide` names this, and it stops nothing.\n",
            sentence(answer, WRITER).unwrap_or_default()
        ),
        _ => String::new(),
    })
}

fn sentence(answer: Answer, who: &str) -> Option<String> {
    let who = match who {
        HELPER => "a helper that changed no file with an edit tool",
        APART => "a session that changed no file with an edit tool",
        WRITER => {
            "a session that changed files itself, so it is not known whether another one read"
        }
        _ => return None,
    };
    Some(format!("The {} was handed in by {who}.", answer.word()))
}

/// The last known sentence on each of the two answers for the commits of a change.
pub(crate) fn told(root: &Path, start: &str, head: &str) -> Result<Vec<String>, String> {
    let folder = folder(root)?;
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let commits = git::commits(root, Some(start), head).map_err(|GitError(why)| why)?;
    let of = |answer: Answer| {
        let mut newest = commits.iter().rev();
        newest.find_map(|(commit, _)| {
            let who = fs::read_to_string(folder.join(answer.name(commit))).ok()?;
            sentence(answer, &who)
        })
    };
    Ok([Answer::Review, Answer::Look]
        .into_iter()
        .filter_map(of)
        .collect())
}
