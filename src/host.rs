use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::fmt;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const REAL_API: &str = "https://api.github.com";
const LOOPBACK: &str = "http://127.0.0.1:";
const MAX_BODY: u64 = 64 * 1024 * 1024;
pub const PAGE: u64 = 100;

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
        !text.is_empty()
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
}

struct Kept {
    dir: PathBuf,
    count: AtomicU32,
    faults: AtomicU32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RepoName {
    pub full_name: String,
    pub id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PullSide {
    pub sha: String,
    pub repo: Option<RepoName>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Pull {
    pub state: String,
    pub head: PullSide,
    pub base: PullSide,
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
    pub status: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Sha {
    pub sha: String,
}

#[derive(Debug, Deserialize)]
struct Artifacts {
    total_count: u64,
    artifacts: Vec<Artifact>,
}

impl Host {
    pub fn new(api: String, loopback: bool, token: String) -> Host {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .https_only(!loopback)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(120)))
            .user_agent(concat!("hard-eng/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        Host {
            api,
            token,
            loopback,
            agent,
            kept: None,
        }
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

    fn keep(&self, path: &str, status: u16, body: &[u8], kind: &str) {
        let Some(kept) = &self.kept else {
            return;
        };
        let number = kept.count.fetch_add(1, Ordering::SeqCst) + 1;
        let written = std::fs::create_dir_all(&kept.dir)
            .and_then(|()| std::fs::write(kept.dir.join(format!("{number:04}.{kind}")), body))
            .and_then(|()| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(kept.dir.join("index.tsv"))?
                    .write_all(format!("{number:04}\t{status}\t{kind}\t{path}\n").as_bytes())
            });
        if written.is_err() {
            kept.faults.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn get(
        &self,
        url: &str,
        with_token: bool,
    ) -> Result<ureq::http::Response<ureq::Body>, HostError> {
        let mut request = self
            .agent
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if with_token {
            request = request.header("Authorization", &format!("Bearer {}", self.token));
        }
        request
            .call()
            .map_err(|error| HostError(format!("GET {url} failed: {error}")))
    }

    fn json<T: DeserializeOwned>(&self, path: &str) -> Result<T, HostError> {
        let url = format!("{}{path}", self.api);
        let mut response = self.get(&url, true)?;
        let status = response.status().as_u16();
        let read = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_vec();
        self.keep(path, status, read.as_deref().unwrap_or_default(), "json");
        if status != 200 {
            return Err(HostError(format!(
                "GET {path}: the host answered {status}. Next step: check the token's rights (actions: read, pull-requests: read) and the repository name."
            )));
        }
        let bytes = read.map_err(|error| {
            HostError(format!("GET {path}: the answer cannot be read: {error}"))
        })?;
        serde_json::from_slice(&bytes).map_err(|error| {
            HostError(format!(
                "GET {path}: the answer is not in a shape the program knows: {error}"
            ))
        })
    }

    pub fn pull(&self, repo: &str, number: u64) -> Result<Pull, HostError> {
        self.json(&format!("/repos/{repo}/pulls/{number}"))
    }

    pub fn commit_pulls(&self, repo: &str, commit: &str) -> Result<Vec<CommitPull>, HostError> {
        self.json(&format!(
            "/repos/{repo}/commits/{commit}/pulls?per_page={PAGE}"
        ))
    }

    pub fn runs(&self, repo: &str, head_sha: &str) -> Result<Vec<Run>, HostError> {
        let path = format!(
            "/repos/{repo}/actions/runs?head_sha={head_sha}&event=pull_request&per_page={PAGE}"
        );
        let runs: Runs = self.json(&path)?;
        whole(&path, runs.total_count, runs.workflow_runs)
    }

    pub fn jobs(&self, repo: &str, run: u64, attempt: u32) -> Result<Vec<Job>, HostError> {
        let path =
            format!("/repos/{repo}/actions/runs/{run}/attempts/{attempt}/jobs?per_page={PAGE}");
        let jobs: Jobs = self.json(&path)?;
        whole(&path, jobs.total_count, jobs.jobs)
    }

    pub fn artifacts(&self, repo: &str, run: u64) -> Result<Vec<Artifact>, HostError> {
        let path = format!("/repos/{repo}/actions/runs/{run}/artifacts?per_page={PAGE}");
        let found: Artifacts = self.json(&path)?;
        whole(&path, found.total_count, found.artifacts)
    }

    pub fn compare(&self, repo: &str, base: &str, head: &str) -> Result<Compared, HostError> {
        self.json(&format!("/repos/{repo}/compare/{base}...{head}?per_page=1"))
    }

    pub fn download(&self, repo: &str, artifact: u64) -> Result<Vec<u8>, HostError> {
        let path = format!("/repos/{repo}/actions/artifacts/{artifact}/zip");
        let url = format!("{}{path}", self.api);
        let response = self.get(&url, true)?;
        let status = response.status().as_u16();
        self.keep(&path, status, &[], "redirect");
        if !matches!(status, 301 | 302 | 303 | 307 | 308) {
            return Err(HostError(format!(
                "GET {path}: the host answered {status}, and a redirect was expected"
            )));
        }
        let location = response
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| HostError(format!("GET {path}: the redirect has no location")))?
            .to_owned();
        let safe =
            location.starts_with("https://") || (self.loopback && location.starts_with(LOOPBACK));
        if !safe {
            return Err(HostError(format!(
                "GET {path}: the redirect leads to {location:?}, which is not an https address"
            )));
        }
        let mut blob = self.get(&location, false)?;
        let blob_status = blob.status().as_u16();
        let read = blob.body_mut().with_config().limit(MAX_BODY).read_to_vec();
        self.keep(
            &path,
            blob_status,
            read.as_deref().unwrap_or_default(),
            "zip",
        );
        if blob_status != 200 {
            return Err(HostError(format!(
                "GET {path}: the download answered {blob_status}"
            )));
        }
        read.map_err(|error| HostError(format!("GET {path}: the download failed: {error}")))
    }
}

fn whole<T>(path: &str, total: u64, items: Vec<T>) -> Result<Vec<T>, HostError> {
    if total != items.len() as u64 {
        return Err(HostError(format!(
            "GET {path}: the host lists {total} items and gave {}, so the answer is not read in full. Next step: reduce the items of the run, or ask for a program that reads more than one page.",
            items.len()
        )));
    }
    Ok(items)
}
