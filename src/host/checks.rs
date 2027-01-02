//! What the host says about the other checks of a commit.
use super::{Host, HostError, LIST_PAGES, Next, PAGE, PullSide, Run, Runs, listed};
use crate::host_write::url_path;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Suite {
    pub id: u64,
    pub app: Option<App>,
    pub status: Option<String>,
    pub conclusion: Option<String>,
    pub latest_check_runs_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct App {
    pub slug: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Suites {
    total_count: u64,
    check_suites: Vec<Suite>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct State {
    pub context: String,
    pub state: String,
}

#[derive(Debug, Deserialize)]
struct States {
    total_count: u64,
    statuses: Vec<State>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CheckRun {
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub check_suite: SuiteId,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SuiteId {
    pub id: u64,
}

#[derive(Debug, Deserialize)]
struct CheckRuns {
    check_runs: Vec<CheckRun>,
}

#[derive(Debug, Deserialize)]
struct Closed {
    merged_at: Option<String>,
    head: PullSide,
}

#[derive(Debug, Deserialize)]
struct Entry {
    path: String,
}

/// How many merged requests are judged.
const HEADS: usize = 10;

impl Host {
    /// The heads of the newest merged requests into `base`.
    pub fn merged_heads(&self, repo: &str, base: &str) -> Result<Vec<String>, HostError> {
        let base = url_path(base);
        let path = format!(
            "/repos/{repo}/pulls?state=closed&base={base}&sort=updated&direction=desc&per_page=30"
        );
        let closed: Vec<Closed> = self.json(&path)?;
        let merged = closed.into_iter().filter(|pull| pull.merged_at.is_some());
        Ok(merged.take(HEADS).map(|pull| pull.head.sha).collect())
    }

    /// The newest check runs of every app for one commit.
    pub fn check_runs(&self, repo: &str, commit: &str) -> Result<Vec<CheckRun>, HostError> {
        let list = format!("/repos/{repo}/commits/{commit}/check-runs");
        let mut all = Vec::new();
        for page in 1..=LIST_PAGES {
            let path = format!("{list}?filter=latest&per_page={PAGE}&page={page}");
            let (found, next): (CheckRuns, Next) = self.page(&path)?;
            all.extend(found.check_runs);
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

    /// The workflow files that `reference` holds.
    pub fn workflow_files(&self, repo: &str, reference: &str) -> Result<Vec<String>, HostError> {
        let reference = url_path(reference);
        let path = format!("/repos/{repo}/contents/.github/workflows?ref={reference}");
        let (status, body, _) = self.reply(&path)?;
        let told = |why: String| HostError(format!("GET {path}: {why}."));
        match status {
            404 => Ok(Vec::new()),
            200 => {
                let entries: Vec<Entry> =
                    serde_json::from_slice(&body).map_err(|error| told(error.to_string()))?;
                let files = entries.into_iter().map(|entry| entry.path);
                Ok(files
                    .filter(|file| file.ends_with(".yml") || file.ends_with(".yaml"))
                    .collect())
            }
            status => Err(told(format!("the host answered {status}"))),
        }
    }

    /// The runs of every event for one commit.
    pub fn all_runs(&self, repo: &str, head_sha: &str) -> Result<Vec<Run>, HostError> {
        let path = format!("/repos/{repo}/actions/runs?head_sha={head_sha}&per_page={PAGE}");
        let (runs, next): (Runs, Next) = self.page(&path)?;
        listed(&path, Some(runs.total_count), runs.workflow_runs, next)
    }

    /// What each app of the host reported for a commit.
    pub fn suites(&self, repo: &str, commit: &str) -> Result<Vec<Suite>, HostError> {
        let path = format!("/repos/{repo}/commits/{commit}/check-suites?per_page={PAGE}");
        let (found, next): (Suites, Next) = self.page(&path)?;
        listed(&path, Some(found.total_count), found.check_suites, next)
    }

    /// The newest state of each name that another service gave a commit.
    pub fn states(&self, repo: &str, commit: &str) -> Result<Vec<State>, HostError> {
        let path = format!("/repos/{repo}/commits/{commit}/status?per_page={PAGE}");
        let (found, next): (States, Next) = self.page(&path)?;
        listed(&path, Some(found.total_count), found.statuses, next)
    }
}
