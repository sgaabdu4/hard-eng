use crate::decision::{self, Decision, Facts, Found, Reason, RunFact, about_all};
use crate::git::{self, DetachedCheckout};
use crate::host::{self, Host};
use crate::jobs;
use crate::record::{Kind, Record, read_archive};
use crate::settled_review::{Settled, settle};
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

pub struct Config {
    pub repo: String,
    pub pull: u64,
    pub root: PathBuf,
    pub wait: Duration,
    pub step: Duration,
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

pub fn run(config: &Config, host: &Host) -> Result<Outcome, CheckError> {
    let first = host.pull(&config.repo, config.pull)?;
    if let Some(reason) = decision::pull_gate(&config.repo, &first) {
        let settled = Settled::default();
        return Ok(early(reason, settled, &first.head.sha, &first.base.sha));
    }
    let head = git::resolve(&config.root, &first.head.sha).map_err(|error| {
        CheckError(format!(
            "the head commit {} is not in the checkout ({error}). Next step: fetch it with git fetch origin refs/pull/{}/head, then run the command again.",
            first.head.sha, config.pull
        ))
    })?;
    let base = git::resolve(&config.root, &first.base.sha)?;
    let head_tree = git::tree_of(&config.root, &head)?;
    // What only the base changed is no change of the pull request.
    let from = git::merge_base(&config.root, &base, &head).unwrap_or_else(|_| base.clone());
    let mut changed_workflows = git::changed_between(&config.root, &from, &head, "")?;
    changed_workflows.retain(|path| JUDGES.iter().any(|judge| path.starts_with(judge)));
    if !changed_workflows.is_empty() {
        return Ok(early(
            Reason::WorkflowChanged(changed_workflows),
            settle(&config.root, &base, &head, first.head.git_ref.as_deref())?,
            &head,
            &base,
        ));
    }
    let expected = expected_jobs(config, &head, &base)?;

    if expected.is_empty() {
        let settled = settle(&config.root, &base, &head, first.head.git_ref.as_deref())?;
        let last = host.pull(&config.repo, config.pull)?;
        let facts = Facts {
            repo: &config.repo,
            workflow: jobs::WORKFLOW,
            first: &first,
            last: &last,
            changed_workflows: &changed_workflows,
            expected: &expected,
            head_tree: &head_tree,
            run: None,
            jobs: &[],
            records: &BTreeMap::new(),
            unsettled: &settled.unsettled,
        };
        return Ok(Outcome {
            decision: decision::decide(&facts),
            head,
            base,
            jobs: expected,
            settled,
        });
    }

    let started = Instant::now();
    let (run, jobs_found) = loop {
        let found = latest_run(config, host, &head)?;
        if let Some(run) = found.as_ref().filter(|run| run.status == "completed") {
            let jobs = host.jobs(&config.repo, run.id, run.attempt)?;
            break (found, jobs);
        }
        let left = config.wait.saturating_sub(started.elapsed());
        if left.is_zero() {
            break (found, Vec::new());
        }
        std::thread::sleep(config.step.min(left));
    };

    let records = match &run {
        Some(run) if run.status == "completed" => {
            fetch_records(config, host, run, &expected, &jobs_found)?
        }
        _ => BTreeMap::new(),
    };
    let settled = settle(&config.root, &base, &head, first.head.git_ref.as_deref())?;
    let last = host.pull(&config.repo, config.pull)?;
    let facts = Facts {
        repo: &config.repo,
        workflow: jobs::WORKFLOW,
        first: &first,
        last: &last,
        changed_workflows: &changed_workflows,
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

fn latest_run(config: &Config, host: &Host, head: &str) -> Result<Option<RunFact>, CheckError> {
    let runs = host.runs(&config.repo, head)?;
    Ok(runs
        .into_iter()
        .filter(|run| run.path == jobs::WORKFLOW && run.event == "pull_request")
        .max_by_key(|run| run.id)
        .map(|run| RunFact {
            id: run.id,
            path: run.path,
            head_sha: run.head_sha,
            attempt: run.run_attempt,
            status: run.status,
            head_repo: run.head_repository.map(|repo| repo.full_name),
        }))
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

fn open(bytes: &[u8], job: &str) -> Found {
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
