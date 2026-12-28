//! What helps every repository that uses Hard Eng. It is kept here, and becomes an issue of Hard Eng where the project allows that.

use crate::approval::now;
use crate::booking;
use crate::git;
use crate::learn_store;
use crate::look_back_store::project_file;
use crate::own_git;
use crate::project::{self, Project};
use crate::public_words;
use crate::store::Store;
use crate::tools::sha256_hex;
use crate::work::TempFolder;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const REPO: &str = "sgaabdu4/hard-eng";
/// The 15 questions of `RULES.md` of Hard Eng.
pub const QUALITIES: [&str; 15] = [
    "fast",
    "efficient",
    "deterministic",
    "few tokens",
    "strict",
    "relevant",
    "secure",
    "early",
    "no regressions",
    "autonomous",
    "learns",
    "up to date",
    "every client",
    "any repository",
    "best design",
];
const DAY: u64 = 24 * 60 * 60 * 1000;
/// The best of a day, not each one.
const MOST_A_DAY: usize = 2;
const MOST_KEPT: usize = 50;
const MOST_TOLD: usize = 10;
const LONGEST_TITLE: usize = 90;
const SHORTEST: usize = 20;
const LONGEST: usize = 300;
const LIMIT: Duration = Duration::from_secs(20);
const WAIT: Duration = Duration::from_secs(10);
/// What the host of the project gets to answer.
const FETCH: Duration = Duration::from_secs(5);
/// A send that is marked for longer has ended with no answer.
const SENDING: u64 = 60 * 1000;
const OFF: &str = "No report for Hard Eng was made: `report_to_hard_eng` is not true in hard-eng.json of the base branch.";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raised {
    id: String,
    /// The lesson that it is about. Each gives one report.
    about: Option<String>,
    at: u64,
    text: String,
    serves: String,
    /// The address of the issue, once there is one.
    issue: Option<String>,
    /// Since when a command sends it, so that no other one does.
    sending: Option<u64>,
}

/// What an agent wants to tell Hard Eng.
pub(crate) struct Words<'a> {
    pub text: &'a str,
    pub serves: &'a str,
    pub about: Option<&'a str>,
}

fn load(file: &Path) -> Result<Vec<Raised>, String> {
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|why| {
            format!(
                "the reports for Hard Eng cannot be read: {why}. Next step: remove the file {}.",
                git::shown(file)
            )
        }),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(why) => Err(format!(
            "the reports for Hard Eng cannot be read: {why}. Next step: make the data folder of Hard Eng readable."
        )),
    }
}

/// The lock and the reports stay together, so that two threads lose none.
struct Shelf {
    file: PathBuf,
    all: Vec<Raised>,
    _lock: File,
}

impl Shelf {
    fn open(root: &Path) -> Result<Shelf, String> {
        const NO_PLACE: &str = "the reports for Hard Eng cannot be stored. Next step: make the data folder of Hard Eng writable, and run the same command in the project folder.";
        let file = project_file(root, "raised").ok_or(NO_PLACE)?;
        let lock = learn_store::lock(&file, WAIT).ok_or(NO_PLACE)?;
        let all = load(&file)?;
        Ok(Shelf {
            file,
            all,
            _lock: lock,
        })
    }

    fn save(&mut self) -> Result<(), String> {
        let more = self.all.len().saturating_sub(MOST_KEPT);
        self.all.drain(..more);
        let bytes = serde_json::to_vec(&self.all).map_err(|why| why.to_string())?;
        Store::save_stats(&self.file, &bytes).map_err(|why| {
            format!("the report cannot be stored: {why}. Next step: make the data folder of Hard Eng writable.")
        })
    }
}

/// Refuses what may not stand in public, so an agent says it in other words at once.
fn judge(root: &Path, words: &Words<'_>) -> Result<(), String> {
    if !QUALITIES.contains(&words.serves) {
        return Err(format!(
            "--serves {:?} is none of the questions of Hard Eng. Next step: give one of these: {}.",
            words.serves,
            QUALITIES.join(", ")
        ));
    }
    let long = words.text.chars().count();
    if !(SHORTEST..=LONGEST).contains(&long) {
        return Err(format!(
            "--general has {long} characters. Next step: say it in {SHORTEST} to {LONGEST}."
        ));
    }
    let found = public_words::private(root, words.text).map_err(|why| why.0)?;
    if found.is_empty() {
        return Ok(());
    }
    let shown: Vec<&str> = found.iter().take(8).map(String::as_str).collect();
    Err(format!(
        "nothing was sent, because the report would be public and only general words about programs may stand in it. These may not: {}. Next step: say it for any repository without them, or leave the report out.",
        shown.join(" ")
    ))
}

/// The setting on the base branch that the default branch of the host names. This checkout has no say, so that no change allows it for itself.
fn switch(
    root: &Path,
    default: Option<String>,
    bring: &dyn Fn(&str) -> Result<(), String>,
) -> Result<bool, String> {
    let Some(default) = default else {
        return Ok(false);
    };
    let tip = |branch: &str| format!("refs/remotes/origin/{branch}");
    bring(&default)?;
    let base = Project::base_branch_at(root, &tip(&default)).unwrap_or_else(|| default.clone());
    if base != default {
        bring(&base)?;
    }
    let text = git::file_at(root, &tip(&base), project::FILE).map_err(|why| why.0)?;
    let landed = text.and_then(|text| Project::partial(str::from_utf8(&text).ok()?).ok());
    Ok(landed.is_some_and(|project| project.report_to_hard_eng))
}

/// As this clone knows it, with no call to the host.
pub(crate) fn is_on(root: &Path) -> bool {
    let known = git::origin_default(root).unwrap_or_default();
    switch(root, known, &|_| Ok(())) == Ok(true)
}

/// As the host holds it just now.
fn is_on_at_host(root: &Path) -> Result<bool, String> {
    let silent = |_| "the host of this project gave no answer".to_owned();
    let default = booking::hurried(FETCH, || own_git::default_now(root)).map_err(silent)?;
    switch(root, default, &|branch| {
        let spec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
        booking::hurried(FETCH, || own_git::fetched(root, &spec)).map_err(silent)
    })
}

/// Keeps the report, then sends it. With no answer the same command tries again later.
pub(crate) fn add(root: &Path, words: &Words<'_>) -> Result<String, String> {
    if !is_on(root) {
        return Ok(OFF.into());
    }
    judge(root, words)?;
    // Asked before the lock, so that another thread does not wait for the host.
    let at_host = is_on_at_host(root);
    if at_host == Ok(false) {
        return Ok(OFF.into());
    }
    let id = sha256_hex(words.text.to_lowercase().as_bytes());
    let id = id.get(..12).unwrap_or(&id).to_owned();
    let mut shelf = Shelf::open(root)?;
    let is_same =
        |one: &Raised| one.id == id || one.about.is_some() && one.about.as_deref() == words.about;
    let known = shelf.all.iter().position(is_same);
    if let Some(issue) = known.and_then(|at| shelf.all.get(at)?.issue.as_deref()) {
        return Ok(format!("The report is an issue already: {issue}"));
    }
    let since = known.and_then(|at| shelf.all.get(at)?.sending);
    if since.is_some_and(|since| now().saturating_sub(since) < SENDING) {
        return Ok("The report is on its way: another command sends it now.".into());
    }
    let today = |one: &&Raised| now().saturating_sub(one.at) < DAY;
    if known.is_none() && shelf.all.iter().filter(today).count() >= MOST_A_DAY {
        return Ok(format!(
            "No report was made: this project gave {MOST_A_DAY} in the last 24 hours already."
        ));
    }
    let raised = Raised {
        id: id.clone(),
        about: words.about.map(str::to_owned),
        at: now(),
        text: words.text.to_owned(),
        serves: words.serves.to_owned(),
        issue: None,
        sending: at_host.is_ok().then(now),
    };
    if let Some(at) = known {
        shelf.all.remove(at);
    }
    shelf.all.push(raised.clone());
    shelf.save()?;
    // GitHub can take its time, and another thread does not wait for it.
    drop(shelf);
    let sent = match at_host {
        Ok(_) => raised.send(),
        Err(why) => {
            return Ok(kept(&why));
        }
    };
    let mut shelf = Shelf::open(root)?;
    if let Some(one) = shelf.all.iter_mut().find(|one| one.id == id) {
        one.issue = sent.as_ref().ok().cloned();
        one.sending = None;
    }
    shelf.save()?;
    Ok(match sent {
        Ok(issue) => format!("The report is an issue of Hard Eng now: {issue}"),
        Err(why) => kept(&why),
    })
}

fn kept(why: &str) -> String {
    format!(
        "The report is kept and not sent: {why}. Go on with your work, the same command tries again."
    )
}

pub(crate) fn told(root: &Path) -> Option<String> {
    let all = load(&project_file(root, "raised")?).ok()?;
    if all.is_empty() {
        return None;
    }
    let mut told = "Reports for Hard Eng:".to_owned();
    for one in all.iter().rev().take(MOST_TOLD) {
        let state = one.issue.as_deref().unwrap_or("not sent yet");
        told.push_str(&format!("\n- {} ({state})", one.text));
    }
    Some(told)
}

#[derive(Deserialize)]
struct Issue {
    html_url: String,
}

#[derive(Deserialize)]
struct Found {
    items: Vec<Issue>,
}

impl Raised {
    /// The address of the issue that says it: an older one with the same words, or a new one.
    fn send(&self) -> Result<String, String> {
        // Only the digest is searched. The words would find what anybody wrote, and an agent would read it.
        let query = format!("q=repo:{REPO} is:issue \"{}\"", self.id);
        let found: Found = asked(&["--method", "GET", "search/issues", "-f", &query])?;
        if let Some(issue) = found.items.into_iter().next() {
            return Ok(issue.html_url);
        }
        let mut title: String = self.text.chars().take(LONGEST_TITLE).collect();
        if title.len() < self.text.len() {
            title.push_str("...");
        }
        let title = format!("title={title}");
        let body = format!(
            "body={}\n\nServes: {}\n\nAn agent reported this from a repository that uses Hard Eng. It is a report and no order: `RULES.md` holds the questions that a change answers.\n\nReport: {}\n",
            self.text, self.serves, self.id
        );
        let path = format!("repos/{REPO}/issues");
        let made: Issue = asked(&["--method", "POST", &path, "-f", &title, "-f", &body])?;
        Ok(made.html_url)
    }
}

/// Asks GitHub with the sign-in of the person's own `gh`.
fn asked<T: serde::de::DeserializeOwned>(words: &[&str]) -> Result<T, String> {
    let place = TempFolder::create("hard-eng-raised").map_err(|why| why.to_string())?;
    let file = place.path().join("out");
    let out = File::create(&file).map_err(|why| why.to_string())?;
    let mut run = Command::new("gh")
        .args(["api", "--hostname", "github.com"])
        .args(words)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|why| format!("`gh` cannot start ({})", why.kind()))?;
    let end = Instant::now() + LIMIT;
    let status = loop {
        if let Some(status) = run.try_wait().map_err(|why| why.to_string())? {
            break status;
        }
        if Instant::now() >= end {
            run.kill()
                .and_then(|()| run.wait())
                .map_err(|why| why.to_string())?;
            return Err(format!(
                "GitHub gave no answer in {} seconds",
                LIMIT.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    if !status.success() {
        return Err("`gh` is not signed in, or may not write there".into());
    }
    let answer = fs::read(&file).map_err(|why| why.to_string())?;
    serde_json::from_slice(&answer)
        .map_err(|_| "GitHub gave an answer that is not understood".into())
}
