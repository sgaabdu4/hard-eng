use crate::decision::{self, Decision, Facts, Found, Reason, RunFact, about_all, is_green};
use crate::git::{self, DetachedCheckout};
use crate::host::{self, Host, Pull};
use crate::jobs;
use crate::look;
use crate::project;
use crate::project_checks;
use crate::real_time::{self, Pace};
use crate::record::{Kind, Record, read_archive};
use crate::settled_review::{Settled, settle};
use crate::signed;
use crate::work::{CheckError, TempFolder};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// What decides about a pull request: the workflows with their local actions, and the pinned program.
const JUDGES: [&str; 4] = [
    ".github/workflows/",
    ".github/actions/",
    ".he/",
    "hard-eng.lock",
];

/// The files that a request changes. What only the base changed is no change of the request.
pub(crate) fn changed_by_request(
    config: &Config,
    base: &str,
    head: &str,
) -> Result<Vec<String>, git::GitError> {
    let from = git::merge_base(&config.root, base, head).unwrap_or_else(|_| base.to_owned());
    git::changed_between(&config.root, &from, head, "")
}

pub struct Config {
    pub repo: String,
    pub pull: u64,
    pub root: PathBuf,
    pub wait: Duration,
    pub step: Duration,
}

pub type Read<T> = Result<Result<T, Reason>, CheckError>;

/// The runs of one head commit.
#[derive(Default)]
pub struct Ran {
    /// The newest run of the trusted workflow.
    pub run: Option<RunFact>,
    /// Its jobs, when it is completed.
    pub jobs: Vec<host::Job>,
    /// The project's other workflows that are red or not completed.
    pub others: Vec<Reason>,
    /// Every run that the host lists for it.
    pub all: Vec<host::Run>,
}

/// Whether a check of the project still runs, and none is red.
fn can_turn_green(checks: &[Reason]) -> bool {
    let is_red = |reason: &Reason| matches!(reason, Reason::ProjectRed { .. });
    !checks.is_empty() && !checks.iter().any(is_red)
}

impl Ran {
    /// Whether a wait can still change the answer.
    fn is_open(&self, config: &Config, host: &dyn Witness) -> Result<bool, CheckError> {
        let is_running = |run: &RunFact| run.is_named && run.status != "completed";
        let Some(run) = self.run.as_ref().filter(|run| !is_running(run)) else {
            return Ok(true);
        };
        // An answer that is no already stays no.
        let is_right = run.is_named && run.conclusion.as_deref().is_none_or(is_green);
        if !is_right || !(self.others.is_empty() || can_turn_green(&self.others)) {
            return Ok(false);
        }
        let outside = match host.pull(config)? {
            Ok(pull) => host.outside(config, &pull)?,
            Err(_) => return Ok(false),
        };
        Ok(can_turn_green(&outside) || (outside.is_empty() && !self.others.is_empty()))
    }
}

/// What a host tells about one pull request. An inner `Err` is a refusal that needs no further read.
pub trait Witness {
    fn pull(&self, config: &Config) -> Read<Pull>;
    /// The ref of the host that holds the head commit.
    fn head_ref(&self, number: u64) -> String;
    fn judge_changed(&self, config: &Config, base: &str, head: &str) -> Read<()>;
    fn run(&self, config: &Config, head: &str) -> Read<Ran>;
    /// What other services than the host's own workflows say against the head.
    fn outside(&self, _: &Config, _: &Pull) -> Result<Vec<Reason>, CheckError> {
        Ok(Vec::new())
    }
    /// Whether the checks of the head ran too long.
    fn slow(&self, _: &Config, _base: &str, _all: &[host::Run]) -> Result<Pace, CheckError> {
        Ok(Pace::Fine)
    }
    fn records(
        &self,
        config: &Config,
        run: &RunFact,
        expected: &[String],
        jobs_found: &[host::Job],
    ) -> Result<BTreeMap<String, Found>, CheckError>;
}

fn way_minutes(config: &Config, rev: &str) -> Result<Option<u64>, git::GitError> {
    let text = git::file_at(&config.root, rev, project::FILE)?;
    let text = text.and_then(|text| String::from_utf8(text).ok());
    Ok(text.and_then(|text| project::way_minutes(&text)))
}

impl Witness for Host {
    fn pull(&self, config: &Config) -> Read<Pull> {
        Ok(Ok(Host::pull(self, &config.repo, config.pull)?))
    }

    fn head_ref(&self, number: u64) -> String {
        format!("refs/pull/{number}/head")
    }

    fn judge_changed(&self, config: &Config, base: &str, head: &str) -> Read<()> {
        let mut changed = changed_by_request(config, base, head)?;
        let at = |rev: &str| way_minutes(config, rev);
        // The base can have moved since.
        let from = git::merge_base(&config.root, base, head).unwrap_or_else(|_| base.to_owned());
        // The names start at the top of the repository, and the project can stand below it.
        let folder = git::prefix(&config.root)?;
        let own = |path: &str| path.strip_prefix(&folder).map(str::to_owned);
        let is_file = |path: &String| own(path).as_deref() == Some(project::FILE);
        let is_time = changed.iter().any(is_file) && at(&from)? != at(head)?;
        changed.retain(|path| {
            let is_judge = |name: &str| JUDGES.iter().any(|judge| name.starts_with(judge));
            is_judge(path)
                || own(path).is_some_and(|name| is_judge(&name))
                || (is_time && is_file(path))
        });
        if changed.is_empty() {
            Ok(Ok(()))
        } else {
            Ok(Err(Reason::WorkflowChanged(changed)))
        }
    }

    fn run(&self, config: &Config, head: &str) -> Read<Ran> {
        let all = self.all_runs(&config.repo, head)?;
        let (found, others) = latest_runs(config, &all);
        let jobs = match found
            .as_ref()
            .filter(|run| run.is_named && run.status == "completed")
        {
            Some(run) => self.all_jobs(&config.repo, run.id, run.attempt)?,
            None => Vec::new(),
        };
        Ok(Ok(Ran {
            run: found,
            jobs,
            others,
            all,
        }))
    }

    fn outside(&self, config: &Config, last: &Pull) -> Result<Vec<Reason>, CheckError> {
        // The host calls a request clean only when no check of any app is red or running.
        if last.mergeable_state.as_deref() == Some("clean") {
            return Ok(Vec::new());
        }
        let suites = self.suites(&config.repo, &last.head.sha)?;
        let states = self.states(&config.repo, &last.head.sha)?;
        Ok(project_checks::outside(suites, states))
    }

    fn slow(&self, config: &Config, base: &str, all: &[host::Run]) -> Result<Pace, CheckError> {
        let allowed = way_minutes(config, base)?;
        let recent = || self.recent_runs(&config.repo);
        let jobs = |run: &host::Run, attempt| self.all_jobs(&config.repo, run.id, attempt);
        // It measures the speed alone, so an answer that is missing says nothing about the change.
        let pace = real_time::judge(all, allowed, recent, &jobs);
        Ok(pace.unwrap_or_else(|error| {
            Pace::Told(format!(
                " The time of the checks was not compared: {}",
                error.0
            ))
        }))
    }

    fn records(
        &self,
        config: &Config,
        run: &RunFact,
        expected: &[String],
        jobs_found: &[host::Job],
    ) -> Result<BTreeMap<String, Found>, CheckError> {
        fetch_records(config, self, run, expected, jobs_found)
    }
}

pub struct Outcome {
    pub decision: Decision,
    pub head: String,
    pub base: String,
    pub jobs: Vec<String>,
    pub settled: Settled,
}

impl From<host::HostError> for CheckError {
    fn from(error: host::HostError) -> Self {
        CheckError(error.0)
    }
}

fn early(reason: Reason, settled: Settled, head: &str, base: &str) -> Outcome {
    let reasons = [&[reason], &settled.unsettled[..]].concat();
    Outcome {
        decision: Decision::Refuse(reasons.into_iter().map(about_all).collect()),
        head: head.to_owned(),
        base: base.to_owned(),
        jobs: Vec::new(),
        settled,
    }
}

pub fn run(config: &Config, host: &dyn Witness) -> Result<Outcome, CheckError> {
    let first = match host.pull(config)? {
        Ok(first) => first,
        Err(reason) => return Ok(early(reason, Settled::default(), "", "")),
    };
    if let Some(reason) = decision::pull_gate(&config.repo, &first) {
        let settled = Settled::default();
        return Ok(early(reason, settled, &first.head.sha, &first.base.sha));
    }
    let head = git::resolve(&config.root, &first.head.sha).map_err(|error| {
        CheckError(format!(
            "the head commit {} is not in the checkout ({error}). Next step: fetch it with git fetch origin {}, then run the command again.",
            first.head.sha,
            host.head_ref(config.pull)
        ))
    })?;
    let base = git::resolve(&config.root, &first.base.sha)?;
    let head_tree = git::tree_of(&config.root, &head)?;
    if let Err(reason) = host.judge_changed(config, &base, &head)? {
        let settled = settle_request(config, &first, &base, &head)?;
        return Ok(early(reason, settled, &head, &base));
    }
    let expected = expected_jobs(config, &head, &base)?;

    let started = Instant::now();
    let ran = loop {
        if expected.is_empty() {
            break Ran::default();
        }
        let found = match host.run(config, &head)? {
            Ok(read) => read,
            Err(reason) => {
                let settled = settle_request(config, &first, &base, &head)?;
                return Ok(early(reason, settled, &head, &base));
            }
        };
        let left = config.wait.saturating_sub(started.elapsed());
        if left.is_zero() || !found.is_open(config, host)? {
            break found;
        }
        std::thread::sleep(config.step.min(left));
    };
    let Ran {
        run,
        jobs: jobs_found,
        others,
        all,
    } = ran;

    let records = match &run {
        Some(run) if run.is_named && run.status == "completed" => {
            host.records(config, run, &expected, &jobs_found)?
        }
        _ => BTreeMap::new(),
    };
    let mut settled = settle_request(config, &first, &base, &head)?;
    if expected.iter().any(|job| job == jobs::SCREENS) {
        settled
            .unsettled
            .extend(look::unsettled(&config.root, &base, &head)?);
    }
    let last = match host.pull(config)? {
        Ok(last) => last,
        Err(reason) => return Ok(early(reason, settled, &head, &base)),
    };
    if !expected.is_empty() {
        settled.unsettled.extend(others);
        settled.unsettled.extend(host.outside(config, &last)?);
        match host.slow(config, &base, &all)? {
            Pace::Fine => {}
            Pace::Told(time) => settled.time = time,
            Pace::Slow(reason) => settled.unsettled.push(reason),
        }
    }
    let facts = Facts {
        repo: &config.repo,
        workflow: jobs::WORKFLOW,
        first: &first,
        last: &last,
        expected: &expected,
        head_tree: &head_tree,
        run: run.as_ref(),
        jobs: &jobs_found,
        records: &records,
        unsettled: &settled.unsettled,
    };
    Ok(Outcome {
        decision: decision::decide(&facts),
        head,
        base,
        jobs: expected,
        settled,
    })
}

/// What this machine and the texts of the request tell about it.
fn settle_request(
    config: &Config,
    first: &Pull,
    base: &str,
    head: &str,
) -> Result<Settled, CheckError> {
    let mut settled = settle(&config.root, base, head, first.head.git_ref.as_deref())?;
    let text = first.body.as_deref().unwrap_or_default();
    let named = [
        signed::at(&config.root, Some(base), head)?,
        signed::in_request(&config.root, head, text)?,
    ];
    settled
        .unsettled
        .extend(named.into_iter().flatten().map(Reason::Worded));
    Ok(settled)
}

fn expected_jobs(config: &Config, head: &str, base: &str) -> Result<Vec<String>, CheckError> {
    let folder = TempFolder::create("hard-eng-head")?;
    let checkout = DetachedCheckout::new(&config.root, &folder.path().join("tree"), head)?;
    let prefix = git::prefix(&config.root)?;
    let project = checkout.path().join(prefix.trim_end_matches('/'));
    Ok(jobs::at(&project, base)?
        .into_iter()
        .map(|item| item.job)
        .collect())
}

fn latest_runs(config: &Config, runs: &[host::Run]) -> (Option<RunFact>, Vec<Reason>) {
    let others = project_checks::others(&config.repo, runs);
    let listed = |run: &host::Run| run.pull_requests.clone().unwrap_or_default();
    let is_named = |run: &host::Run| listed(run).iter().any(|one| one.number == config.pull);
    let newest = runs
        .iter()
        .filter(|run| run.path == jobs::WORKFLOW && run.event == "pull_request")
        .filter(|run| is_named(run) || listed(run).is_empty())
        .max_by_key(|run| run.id)
        .map(|run| RunFact {
            is_named: is_named(run),
            id: run.id,
            head_sha: run.head_sha.clone(),
            attempt: run.run_attempt,
            status: run.status.clone(),
            conclusion: run.conclusion.clone(),
            head_repo: run
                .head_repository
                .as_ref()
                .map(|repo| repo.full_name.clone()),
            job_ids: None,
        });
    (newest, others)
}

fn fetch_records(
    config: &Config,
    host: &Host,
    run: &RunFact,
    expected: &[String],
    jobs_found: &[host::Job],
) -> Result<BTreeMap<String, Found>, CheckError> {
    let artifacts = host.artifacts(&config.repo, run.id)?;
    let mut hosts: Vec<&'static str> = expected
        .iter()
        .filter_map(|name| jobs::host_job(name))
        .collect();
    hosts.sort_unstable();
    hosts.dedup();
    let mut found = BTreeMap::new();
    for host_job in hosts {
        let succeeded = jobs_found
            .iter()
            .any(|job| job.name == host_job && job.conclusion.as_deref() == Some("success"));
        if !succeeded {
            continue;
        }
        let wanted = format!("records-{host_job}-{}", run.attempt);
        let mut named = artifacts.iter().filter(|artifact| artifact.name == wanted);
        let archive: Result<Vec<u8>, Found> = match (named.next(), named.next()) {
            (None, _) => Err(Found::NoArtifact),
            (Some(_), Some(_)) => Err(Found::Ambiguous),
            (Some(artifact), None) if artifact.expired => Err(Found::Expired),
            (Some(artifact), None) => {
                let own = artifact
                    .workflow_run
                    .as_ref()
                    .is_some_and(|owner| owner.id == run.id && owner.head_sha == run.head_sha);
                if own {
                    Ok(host.download(&config.repo, artifact.id)?)
                } else {
                    Err(Found::Unreadable(
                        "the artifact belongs to another run".into(),
                    ))
                }
            }
        };
        for name in expected
            .iter()
            .filter(|name| jobs::host_job(name) == Some(host_job))
        {
            let outcome = match &archive {
                Ok(bytes) => open(bytes, name),
                Err(problem) => problem.clone(),
            };
            found.insert(name.clone(), outcome);
        }
    }
    Ok(found)
}

pub(crate) fn open(bytes: &[u8], job: &str) -> Found {
    let archive = match read_archive(bytes) {
        Ok(archive) => archive,
        Err(unread) => {
            return Found::Unreadable(format!("the archive is not read: {}", unread.word()));
        }
    };
    let mut records = Vec::new();
    let mut report = None;
    for (name, text) in archive.records {
        if job == jobs::ANALYZE && name.rsplit('/').next() == Some(crate::analyzer::REPORT) {
            if report.is_some() {
                return Found::Ambiguous;
            }
            if !crate::report::analyzer_passes(&text) {
                return Found::Unreadable(
                    "the analyzer report is incomplete or has diagnostics".into(),
                );
            }
            report = Some(name);
            continue;
        }
        let own = format!("{job}.json");
        if name.rsplit('/').next() != Some(own.as_str()) {
            continue;
        }
        match Record::from_json(&text) {
            Ok(record) => records.push((name, record)),
            Err(error) => return Found::Unreadable(format!("{name} is not a record: {error}")),
        }
    }
    let mut mine = records.into_iter().filter(
        |(_, record)| matches!(&record.kind, Kind::CheckJob { job: named } if named == job),
    );
    match (mine.next(), mine.next()) {
        (Some((name, record)), None) => {
            if job == jobs::ANALYZE
                && report.as_deref().map(std::path::Path::new)
                    != Some(
                        std::path::Path::new(&name)
                            .with_file_name(crate::analyzer::REPORT)
                            .as_path(),
                    )
            {
                return Found::Unreadable("no analyzer report beside the record".into());
            }
            Found::Record(Box::new(record))
        }
        (None, _) => Found::NoArtifact,
        _ => Found::Ambiguous,
    }
}
