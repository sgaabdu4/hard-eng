//! What the host says about the other checks of a commit.
use super::{Host, HostError, Next, PAGE, Run, Runs, listed};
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

impl Host {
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
