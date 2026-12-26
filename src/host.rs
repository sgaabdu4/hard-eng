use crate::host_write::url_path;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::fmt;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const REAL_API: &str = "https://api.github.com";
const LOOPBACK: &str = "http://127.0.0.1:";
const MAX_BODY: u64 = 64 * 1024 * 1024;
const CALL_TIME: Duration = Duration::from_secs(120);
pub const PAGE: u64 = 100;
pub(crate) const READ_AGAIN: Duration = Duration::from_millis(500);
const LIST_PAGES: u64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostError(pub String);

impl fmt::Display for HostError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}", self.0)
    }
}

impl std::error::Error for HostError {}

pub fn is_repo_name(name: &str) -> bool {
    let part = |text: &str| {
        !matches!(text, "" | "." | "..")
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    name.split_once('/')
        .is_some_and(|(owner, repo)| part(owner) && part(repo))
}

pub fn api_address(in_actions: bool, from_env: Option<&str>) -> Result<(String, bool), HostError> {
    let Some(given) = from_env.filter(|_| in_actions) else {
        return Ok((REAL_API.to_owned(), false));
    };
    if given == REAL_API {
        return Ok((REAL_API.to_owned(), false));
    }
    let port = given.strip_prefix(LOOPBACK).unwrap_or("");
    if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok((given.to_owned(), true));
    }
    Err(HostError(format!(
        "GITHUB_API_URL is {given:?}, and only {REAL_API} is understood. Next step: run the command from a job on github.com."
    )))
}

pub struct Host {
    api: String,
    token: String,
    loopback: bool,
    agent: ureq::Agent,
    kept: Option<Kept>,
    bound: Option<Bound>,
}

struct Kept {
    dir: PathBuf,
    count: AtomicU32,
    faults: AtomicU32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    time: Duration,
    calls: u32,
    bytes: u64,
}

impl Limits {
    pub fn new(time: Duration, calls: u32, bytes: u64) -> Limits {
        Limits { time, calls, bytes }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Calls,
    Time,
    Bytes,
}

impl Stop {
    pub fn word(self) -> &'static str {
        match self {
            Stop::Calls => "call-limit",
            Stop::Time => "time-limit",
            Stop::Bytes => "byte-limit",
        }
    }
}

struct Bound {
    start: Instant,
    limits: Limits,
    spent: Mutex<Spent>,
}

#[derive(Default)]
struct Spent {
    calls: u32,
    bytes: u64,
    stop: Option<Stop>,
    answers: BTreeMap<String, Answer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    No,
    Yes,
    Unread,
}

#[derive(Clone)]
enum Answer {
    Reply {
        status: u16,
        body: Vec<u8>,
        next: Next,
    },
    Unkept {
        status: u16,
        location: Option<String>,
    },
    Failed(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Api,
    Signed,
}

#[derive(Clone, Copy)]
enum Failure {
    NoConnection,
    TimeLimit,
    Unknown,
    Cut,
    OverCap,
}

impl Failure {
    fn word(self) -> &'static str {
        match self {
            Failure::NoConnection => "no-connection",
            Failure::TimeLimit => "time-limit",
            Failure::Unknown => "other-failure",
            Failure::Cut => "cut",
            Failure::OverCap => "over-cap",
        }
    }

    fn stop(self) -> Option<Stop> {
        match self {
            Failure::TimeLimit => Some(Stop::Time),
            Failure::OverCap => Some(Stop::Bytes),
            Failure::NoConnection | Failure::Unknown | Failure::Cut => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RepoName {
    pub full_name: String,
    pub id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PullSide {
    #[serde(rename = "ref")]
    pub git_ref: Option<String>,
    pub sha: String,
    pub repo: Option<RepoName>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Pull {
    pub state: String,
    pub head: PullSide,
    pub base: PullSide,
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MergedPull {
    pub state: String,
    pub merged: bool,
    pub merge_commit_sha: Option<String>,
    pub commits: Option<u64>,
    pub changed_files: Option<u64>,
    pub base: BaseSide,
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BaseSide {
    #[serde(rename = "ref")]
    pub git_ref: String,
    pub repo: Option<RepoName>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ChangedFile {
    pub filename: String,
    pub previous_filename: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Run {
    pub id: u64,
    pub path: String,
    pub head_sha: String,
    pub event: String,
    pub run_attempt: u32,
    pub status: String,
    pub conclusion: Option<String>,
    pub head_repository: Option<RepoName>,
    pub head_commit: Option<HeadCommit>,
    pub pull_requests: Option<Vec<RunPull>>,
    pub repository: Option<RunRepository>,
    pub head_branch: Option<String>,
    pub referenced_workflows: Option<Vec<ReferencedWorkflow>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReferencedWorkflow {
    pub path: Option<String>,
    pub sha: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RunRepository {
    pub id: Option<u64>,
    pub full_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct HeadCommit {
    pub id: Option<String>,
    pub tree_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CommitPull {
    pub number: u64,
    pub merged_at: Option<String>,
    pub head: RunRef,
    pub base: RunRef,
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Issue {
    pub state: String,
    pub pull_request: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct Repository {
    default_branch: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RunPull {
    pub number: u64,
    pub head: RunRef,
    pub base: RunRef,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RunRef {
    #[serde(rename = "ref")]
    pub git_ref: String,
    pub sha: String,
    pub repo: Option<EndRepo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct EndRepo {
    pub id: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct Runs {
    total_count: u64,
    workflow_runs: Vec<Run>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Job {
    pub name: String,
    pub head_sha: String,
    pub run_attempt: Option<u32>,
    pub status: String,
    pub conclusion: Option<String>,
    pub steps: Option<Vec<Step>>,
    pub run_id: Option<u64>,
    pub head_branch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Step {
    pub status: String,
    pub conclusion: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Jobs {
    total_count: u64,
    jobs: Vec<Job>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ArtifactRun {
    pub id: u64,
    pub head_sha: String,
    pub repository_id: Option<u64>,
    pub head_repository_id: Option<u64>,
    pub head_branch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Artifact {
    pub id: u64,
    pub name: String,
    pub expired: bool,
    pub workflow_run: Option<ArtifactRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Compared {
    pub base_commit: Option<Sha>,
    pub merge_base_commit: Sha,
    pub behind_by: u64,
    pub status: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Sha {
    pub sha: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub draft: bool,
    pub prerelease: bool,
    pub published_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Tag {
    object: TagTarget,
}

#[derive(Debug, Deserialize)]
struct TagTarget {
    #[serde(rename = "type")]
    kind: String,
    sha: String,
}

/// More pages of releases than this are not read.
const RELEASE_PAGES: u64 = 10;

#[derive(Debug, Deserialize)]
struct Artifacts {
    total_count: u64,
    artifacts: Vec<Artifact>,
}

impl Host {
    pub fn new(api: String, loopback: bool, token: String) -> Host {
        let mut config = ureq::Agent::config_builder()
            .https_only(!loopback)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(CALL_TIME))
            .user_agent(concat!("hard-eng/", env!("CARGO_PKG_VERSION")));
        if loopback {
            config = config.proxy(None);
        }
        let agent: ureq::Agent = config.build().into();
        Host {
            api,
            token,
            loopback,
            agent,
            kept: None,
            bound: None,
        }
    }

    pub fn limited(mut self, limits: Limits) -> Host {
        self.bound = Some(Bound {
            start: Instant::now(),
            limits,
            spent: Mutex::new(Spent::default()),
        });
        self
    }

    pub fn stopped(&self) -> Option<Stop> {
        self.bound.as_ref()?.spent.lock().ok()?.stop
    }

    pub fn keeping(mut self, dir: PathBuf) -> Host {
        self.kept = Some(Kept {
            dir,
            count: AtomicU32::new(0),
            faults: AtomicU32::new(0),
        });
        self
    }

    pub fn kept(&self) -> Option<(u32, u32)> {
        self.kept.as_ref().map(|kept| {
            (
                kept.count.load(Ordering::SeqCst),
                kept.faults.load(Ordering::SeqCst),
            )
        })
    }

    fn keep(&self, shown: &str, result: &str, next: &str, body: Option<&[u8]>) {
        let Some(kept) = &self.kept else {
            return;
        };
        let number = kept.count.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        let file = body.map(|_| format!("{number:04}.body"));
        let written = std::fs::create_dir_all(&kept.dir)
            .and_then(|()| match (&file, body) {
                (Some(file), Some(body)) => std::fs::write(kept.dir.join(file), body),
                _ => Ok(()),
            })
            .and_then(|()| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(kept.dir.join("index.tsv"))?
                    .write_all(
                        format!(
                            "{number:04}\t{shown}\t{result}\t{next}\t{}\n",
                            file.as_deref().unwrap_or("-")
                        )
                        .as_bytes(),
                    )
            });
        if written.is_err() {
            kept.faults.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn admit(&self) -> Result<(Duration, u64), &'static str> {
        let Some(bound) = &self.bound else {
            return Ok((CALL_TIME, MAX_BODY));
        };
        let Ok(mut spent) = bound.spent.lock() else {
            return Err(Failure::Unknown.word());
        };
        let left = bound.limits.time.saturating_sub(bound.start.elapsed());
        let stop = spent.stop.or(if spent.calls >= bound.limits.calls {
            Some(Stop::Calls)
        } else if left.is_zero() {
            Some(Stop::Time)
        } else {
            None
        });
        if let Some(stop) = stop {
            spent.stop = Some(stop);
            return Err(stop.word());
        }
        spent.calls = spent.calls.saturating_add(1);
        let room = bound.limits.bytes.saturating_sub(spent.bytes);
        Ok((left.min(CALL_TIME), room.min(MAX_BODY)))
    }

    fn settle(&self, bytes: usize, stop: Option<Stop>) {
        let Some(spent) = self
            .bound
            .as_ref()
            .and_then(|bound| bound.spent.lock().ok())
        else {
            return;
        };
        let mut spent = spent;
        spent.bytes = spent
            .bytes
            .saturating_add(u64::try_from(bytes).unwrap_or(u64::MAX));
        spent.stop = spent.stop.or(stop);
    }

    fn failed(&self, shown: &str, failure: Failure) -> Answer {
        self.settle(0, failure.stop());
        self.keep(shown, failure.word(), "-", None);
        Answer::Failed(failure.word())
    }

    fn call(&self, url: &str, shown: &str, side: Side) -> Answer {
        let (time, room) = match self.admit() {
            Ok(given) => given,
            Err(word) => return Answer::Failed(word),
        };
        let mut request = self.agent.get(url);
        if side == Side::Api {
            request = request
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .header("Authorization", &format!("Bearer {}", self.token));
        }
        let mut response = match request.config().timeout_global(Some(time)).build().call() {
            Ok(response) => response,
            Err(ureq::Error::Timeout(_)) => return self.failed(shown, Failure::TimeLimit),
            Err(ureq::Error::ConnectionFailed | ureq::Error::HostNotFound | ureq::Error::Io(_)) => {
                return self.failed(shown, Failure::NoConnection);
            }
            Err(_) => return self.failed(shown, Failure::Unknown),
        };
        let status = response.status().as_u16();
        let links: Vec<Option<bool>> = match side {
            Side::Signed => Vec::new(),
            Side::Api => response
                .headers()
                .get_all("link")
                .iter()
                .map(|value| link_next(value.as_bytes()))
                .collect(),
        };
        let next = if links.contains(&None) {
            Next::Unread
        } else if links.contains(&Some(true)) {
            Next::Yes
        } else {
            Next::No
        };
        let column = match (side, next) {
            (Side::Signed, _) => "-",
            (Side::Api, Next::Unread) => "next unread",
            (Side::Api, Next::Yes) => "next yes",
            (Side::Api, Next::No) => "next no",
        };
        let kept =
            !(300..400).contains(&status) && (side == Side::Api || (200..300).contains(&status));
        if !kept {
            self.keep(shown, &status.to_string(), column, None);
            let location = response
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            return Answer::Unkept { status, location };
        }
        match response.body_mut().with_config().limit(room).read_to_vec() {
            Ok(body) => {
                self.settle(body.len(), None);
                self.keep(shown, &status.to_string(), column, Some(&body));
                Answer::Reply { status, body, next }
            }
            Err(ureq::Error::BodyExceedsLimit(_)) => self.failed(shown, Failure::OverCap),
            Err(ureq::Error::Timeout(_)) => self.failed(shown, Failure::TimeLimit),
            Err(_) => self.failed(shown, Failure::Cut),
        }
    }

    fn fetch(&self, url: &str, shown: String, side: Side) -> Answer {
        let Some(bound) = &self.bound else {
            let first = self.call(url, &shown, side);
            if !matches!(
                first,
                Answer::Reply {
                    status: 500..=599,
                    ..
                } | Answer::Unkept {
                    status: 500..=599,
                    ..
                }
            ) {
                return first;
            }
            std::thread::sleep(READ_AGAIN);
            return self.call(url, &shown, side);
        };
        let known = bound
            .spent
            .lock()
            .ok()
            .and_then(|spent| spent.answers.get(&shown).cloned());
        if let Some(answer) = known {
            return answer;
        }
        let answer = self.call(url, &shown, side);
        if let Ok(mut spent) = bound.spent.lock() {
            spent.answers.insert(shown, answer.clone());
        }
        answer
    }

    fn json<T: DeserializeOwned>(&self, path: &str) -> Result<T, HostError> {
        self.page(path).map(|(value, _)| value)
    }

    fn page<T: DeserializeOwned>(&self, path: &str) -> Result<(T, Next), HostError> {
        let url = format!("{}{path}", self.api);
        Self::read(path, self.fetch(&url, path.to_owned(), Side::Api))
    }

    fn read<T: DeserializeOwned>(path: &str, answer: Answer) -> Result<(T, Next), HostError> {
        match answer {
            Answer::Failed(word) => Err(HostError(format!(
                "GET {path}: no whole answer was read ({word})."
            ))),
            Answer::Reply {
                status: 200,
                body,
                next,
            } => serde_json::from_slice(&body)
                .map(|value| (value, next))
                .map_err(|error| {
                    HostError(format!(
                        "GET {path}: the answer is not in a shape the program knows: {error}"
                    ))
                }),
            Answer::Reply { status, .. } | Answer::Unkept { status, .. } => {
                Err(HostError(format!(
                    "GET {path}: the host answered {status}. Next step: check the token's rights (actions: read, pull-requests: read) and the repository name."
                )))
            }
        }
    }

    /// The status and the body as they came, for a reader that takes a 403 or a 404 as an answer.
    pub(crate) fn reply(&self, path: &str) -> Result<(u16, Vec<u8>, Next), HostError> {
        let url = format!("{}{path}", self.api);
        match self.fetch(&url, path.to_owned(), Side::Api) {
            Answer::Failed(word) => Err(HostError(format!(
                "GET {path}: no whole answer was read ({word})."
            ))),
            Answer::Reply { status, body, next } => Ok((status, body, next)),
            Answer::Unkept { status, .. } => Ok((status, Vec::new(), Next::No)),
        }
    }

    pub fn pull(&self, repo: &str, number: u64) -> Result<Pull, HostError> {
        self.json(&format!("/repos/{repo}/pulls/{number}"))
    }

    pub fn commit_pulls(&self, repo: &str, commit: &str) -> Result<Vec<CommitPull>, HostError> {
        let path = format!("/repos/{repo}/commits/{commit}/pulls?per_page={PAGE}");
        let (pulls, next): (Vec<CommitPull>, Next) = self.page(&path)?;
        listed(&path, None, pulls, next)
    }

    pub fn runs(&self, repo: &str, head_sha: &str) -> Result<Vec<Run>, HostError> {
        let path = format!(
            "/repos/{repo}/actions/runs?head_sha={head_sha}&event=pull_request&per_page={PAGE}"
        );
        let (runs, next): (Runs, Next) = self.page(&path)?;
        listed(&path, Some(runs.total_count), runs.workflow_runs, next)
    }

    pub fn merged_pull(&self, repo: &str, number: u64) -> Result<MergedPull, HostError> {
        self.json(&format!("/repos/{repo}/pulls/{number}"))
    }

    pub fn changed_files(&self, repo: &str, number: u64) -> Result<Vec<ChangedFile>, HostError> {
        self.pages(&format!("/repos/{repo}/pulls/{number}/files"))
    }

    pub fn pull_commits(&self, repo: &str, number: u64) -> Result<Vec<Sha>, HostError> {
        self.pages(&format!("/repos/{repo}/pulls/{number}/commits"))
    }

    fn pages<T: DeserializeOwned>(&self, list: &str) -> Result<Vec<T>, HostError> {
        let mut all = Vec::new();
        for page in 1..=LIST_PAGES {
            let path = format!("{list}?per_page={PAGE}&page={page}");
            let (items, next): (Vec<T>, Next) = self.page(&path)?;
            all.extend(items);
            match next {
                Next::No => return Ok(all),
                Next::Yes => {}
                Next::Unread => return listed(&path, None, all, next),
            }
        }
        Err(HostError(format!(
            "GET {list}: the host names more than {LIST_PAGES} pages, so the answer is not read in full."
        )))
    }

    pub fn default_branch(&self, repo: &str) -> Result<String, HostError> {
        let found: Repository = self.json(&format!("/repos/{repo}"))?;
        Ok(found.default_branch)
    }

    pub fn issue(&self, repo: &str, number: u64) -> Result<Issue, HostError> {
        self.json(&format!("/repos/{repo}/issues/{number}"))
    }

    pub fn pushes_of(&self, repo: &str, head_sha: &str) -> Result<Vec<Run>, HostError> {
        let path =
            format!("/repos/{repo}/actions/runs?head_sha={head_sha}&event=push&per_page={PAGE}");
        let (runs, next): (Runs, Next) = self.page(&path)?;
        listed(&path, Some(runs.total_count), runs.workflow_runs, next)
    }

    /// The host lists the newest run first, so one page that reaches `since` holds each newer run.
    pub fn branch_pushes(
        &self,
        repo: &str,
        branch: &str,
        since: u64,
    ) -> Result<Vec<Run>, HostError> {
        let branch = url_path(branch);
        let path = format!("/repos/{repo}/actions/runs?branch={branch}&event=push&per_page={PAGE}");
        let (runs, next): (Runs, Next) = self.page(&path)?;
        if next != Next::Unread && runs.workflow_runs.iter().any(|run| run.id <= since) {
            return Ok(runs.workflow_runs);
        }
        listed(&path, Some(runs.total_count), runs.workflow_runs, next)
    }

    /// The newest runs that a clock started. The host starts these only on the default branch.
    pub fn scheduled(&self, repo: &str) -> Result<Vec<Run>, HostError> {
        let path =
            format!("/repos/{repo}/actions/runs?event=schedule&status=completed&per_page={PAGE}");
        let (runs, _): (Runs, Next) = self.page(&path)?;
        Ok(runs.workflow_runs)
    }

    pub fn jobs(&self, repo: &str, run: u64, attempt: u32) -> Result<Vec<Job>, HostError> {
        let path =
            format!("/repos/{repo}/actions/runs/{run}/attempts/{attempt}/jobs?per_page={PAGE}");
        let (jobs, next): (Jobs, Next) = self.page(&path)?;
        listed(&path, Some(jobs.total_count), jobs.jobs, next)
    }

    pub fn artifacts(&self, repo: &str, run: u64) -> Result<Vec<Artifact>, HostError> {
        let path = format!("/repos/{repo}/actions/runs/{run}/artifacts?per_page={PAGE}");
        let (found, next): (Artifacts, Next) = self.page(&path)?;
        listed(&path, Some(found.total_count), found.artifacts, next)
    }

    pub fn compare(&self, repo: &str, base: &str, head: &str) -> Result<Compared, HostError> {
        self.json(&format!("/repos/{repo}/compare/{base}...{head}?per_page=1"))
    }

    pub fn releases(&self, repo: &str) -> Result<Vec<Release>, HostError> {
        let mut all = Vec::new();
        for number in 1..=RELEASE_PAGES {
            let path = format!("/repos/{repo}/releases?per_page={PAGE}&page={number}");
            let (releases, next): (Vec<Release>, Next) = self.page(&path)?;
            all.extend(releases);
            match next {
                Next::No => return Ok(all),
                Next::Yes => {}
                Next::Unread => {
                    return Err(HostError(format!(
                        "GET {path}: the link to the next page cannot be read"
                    )));
                }
            }
        }
        Err(HostError(format!(
            "{repo} has more than {} releases, and the program reads no more",
            RELEASE_PAGES * PAGE
        )))
    }

    pub fn latest_release(&self, repo: &str) -> Result<Release, HostError> {
        self.json(&format!("/repos/{repo}/releases/latest"))
    }

    /// The commit that a tag names, `None` when the repository has no such tag.
    pub fn tag_commit(&self, repo: &str, tag: &str) -> Result<Option<String>, HostError> {
        let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._".contains(&byte);
        if tag.is_empty() || !tag.bytes().all(is_plain) {
            return Err(HostError(format!(
                "the tag {tag:?} of {repo} has a character that the program does not send"
            )));
        }
        let path = format!("/repos/{repo}/git/ref/tags/{tag}");
        let url = format!("{}{path}", self.api);
        let answer = self.fetch(&url, path.clone(), Side::Api);
        if matches!(answer, Answer::Reply { status: 404, .. }) {
            return Ok(None);
        }
        let mut target = Self::read::<Tag>(&path, answer)?.0.object;
        if target.kind == "tag" {
            let path = format!("/repos/{repo}/git/tags/{}", target.sha);
            target = self.json::<Tag>(&path)?.object;
        }
        if target.kind != "commit" {
            return Err(HostError(format!(
                "the tag {tag} of {repo} names no commit"
            )));
        }
        Ok(Some(target.sha))
    }

    pub fn download(&self, repo: &str, artifact: u64) -> Result<Vec<u8>, HostError> {
        let path = format!("/repos/{repo}/actions/artifacts/{artifact}/zip");
        let url = format!("{}{path}", self.api);
        let location = match self.fetch(&url, path.clone(), Side::Api) {
            Answer::Failed(word) => {
                return Err(HostError(format!(
                    "GET {path}: no whole answer was read ({word})."
                )));
            }
            Answer::Unkept {
                status: 301 | 302 | 303 | 307 | 308,
                location,
            } => location
                .ok_or_else(|| HostError(format!("GET {path}: the redirect has no location")))?,
            Answer::Reply { status, .. } | Answer::Unkept { status, .. } => {
                return Err(HostError(format!(
                    "GET {path}: the host answered {status}, and a redirect was expected"
                )));
            }
        };
        if !safe_redirect(&location, self.loopback) {
            return Err(HostError(format!(
                "GET {path}: the redirect leads to an address that is not https"
            )));
        }
        match self.fetch(&location, format!("signed:{path}"), Side::Signed) {
            Answer::Failed(word) => Err(HostError(format!(
                "GET {path}: the download was not read whole ({word})."
            ))),
            Answer::Reply {
                status: 200, body, ..
            } => Ok(body),
            Answer::Reply { status, .. } | Answer::Unkept { status, .. } => Err(HostError(
                format!("GET {path}: the download answered {status}"),
            )),
        }
    }
}

pub(crate) fn link_next(value: &[u8]) -> Option<bool> {
    let mut at = 0;
    let mut next = false;
    loop {
        next |= link(value, &mut at)?;
        if at == value.len() {
            return Some(next);
        }
        ows(value, &mut at);
        expect(value, &mut at, b',')?;
        ows(value, &mut at);
    }
}

fn link(value: &[u8], at: &mut usize) -> Option<bool> {
    expect(value, at, b'<')?;
    if span(value, at, target_char).is_empty() {
        return None;
    }
    expect(value, at, b'>')?;
    let mut rel = None;
    let mut anchor = false;
    loop {
        let mut ahead = *at;
        ows(value, &mut ahead);
        if value.get(ahead) != Some(&b';') {
            break;
        }
        *at = ahead + 1;
        ows(value, at);
        let name = span(value, at, token_char);
        if name.is_empty() {
            return None;
        }
        let given = if expect(value, at, b'=').is_some() {
            parameter(value, at)?
        } else {
            &[]
        };
        anchor |= name.eq_ignore_ascii_case(b"anchor");
        if name.eq_ignore_ascii_case(b"rel") {
            if rel.is_some() {
                return None;
            }
            rel = Some(
                given
                    .split(|c| *c == b' ')
                    .any(|kind| kind.eq_ignore_ascii_case(b"next")),
            );
        }
    }
    let next = rel.unwrap_or(false);
    (!(next && anchor)).then_some(next)
}

fn parameter<'a>(value: &'a [u8], at: &mut usize) -> Option<&'a [u8]> {
    if expect(value, at, b'"').is_none() {
        let token = span(value, at, token_char);
        return (!token.is_empty()).then_some(token);
    }
    let quoted = span(value, at, quoted_char);
    expect(value, at, b'"')?;
    Some(quoted)
}

fn expect(value: &[u8], at: &mut usize, wanted: u8) -> Option<()> {
    (value.get(*at) == Some(&wanted)).then(|| *at += 1)
}

fn ows(value: &[u8], at: &mut usize) {
    span(value, at, |c| c == b' ' || c == b'\t');
}

fn span<'a>(value: &'a [u8], at: &mut usize, wanted: fn(u8) -> bool) -> &'a [u8] {
    let start = *at;
    while value.get(*at).is_some_and(|c| wanted(*c)) {
        *at += 1;
    }
    value.get(start..*at).unwrap_or_default()
}

fn target_char(c: u8) -> bool {
    (0x21..=0x7E).contains(&c) && !matches!(c, b'<' | b'>' | b'"')
}

fn token_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c)
}

fn quoted_char(c: u8) -> bool {
    (0x20..=0x7E).contains(&c) && !matches!(c, b'"' | b'\\')
}

fn safe_redirect(location: &str, loopback: bool) -> bool {
    location.starts_with("https://") || (loopback && location.starts_with(LOOPBACK))
}

fn whole(total: Option<u64>, count: usize, next: Next) -> bool {
    let count = count as u64;
    next == Next::No && total.map_or(count < PAGE, |total| total == count)
}

fn listed<T>(
    path: &str,
    total: Option<u64>,
    items: Vec<T>,
    next: Next,
) -> Result<Vec<T>, HostError> {
    if next == Next::Unread {
        return Err(HostError(format!(
            "GET {path}: the Link header of the host cannot be read, so it is not known if a next page exists, and the answer is not read in full."
        )));
    }
    if !whole(total, items.len(), next) {
        let counted = |count: u64| match count {
            1 => "1 item".to_owned(),
            count => format!("{count} items"),
        };
        let gave = match total {
            Some(total) => format!("lists {}, gave {}", counted(total), items.len()),
            None => format!("gave {}", counted(items.len() as u64)),
        };
        let more = match (next, total) {
            (Next::Yes, _) => " and names a next page",
            (_, None) => ", a full page",
            (_, Some(_)) => "",
        };
        let reduce = if total.is_some() {
            "reduce the items of the run, or "
        } else {
            ""
        };
        return Err(HostError(format!(
            "GET {path}: the host {gave}{more}, so the answer is not read in full. Next step: {reduce}ask for a program that reads more than one page."
        )));
    }
    Ok(items)
}

#[cfg(test)]
#[test]
fn only_a_loopback_host_follows_a_redirect_to_a_loopback_http_address() {
    let rows = [
        ("https://example.invalid/blob/9", false, true),
        ("https://example.invalid/blob/9", true, true),
        ("http://127.0.0.1:9/blob/9", false, false),
        ("http://127.0.0.1:9/blob/9", true, true),
        ("http://example.invalid/blob/9", true, false),
        ("http://example.invalid/blob/9", false, false),
    ];
    let wrong: Vec<_> = rows
        .iter()
        .filter(|(location, loopback, safe)| safe_redirect(location, *loopback) != *safe)
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}
