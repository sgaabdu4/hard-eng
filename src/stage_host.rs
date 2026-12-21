use crate::decision::Found;
use crate::git::{self, GitError};
use crate::host::{Artifact, Host, Job, Run};
use crate::jobs;
use crate::record::{Kind, Outcome, Record};
use crate::stage::{Class, JobSpec, Prior, Stage, Witness, identity};
use crate::tools::sha256_hex;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::Path;

const MAX_RECORD: u64 = 8 * 1024 * 1024;

pub struct Ask<'a> {
    pub root: &'a Path,
    pub repo: &'a str,
    pub workflow: &'a str,
    pub tool_lock: &'a str,
    pub base_branch: &'a str,
    pub release_branch: &'a str,
    pub candidates: &'a [String],
    pub jobs: &'a [JobSpec],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub head: String,
    pub job: Option<String>,
    pub fact: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gathered {
    pub priors: BTreeMap<String, Vec<Prior>>,
    pub gaps: Vec<Gap>,
}

pub fn job_spec(
    root: &Path,
    tree: &str,
    workflow: &str,
    tool_lock: &str,
    name: &str,
    class: Class,
    scope: Vec<String>,
) -> Result<JobSpec, GitError> {
    Ok(JobSpec {
        name: name.to_owned(),
        class,
        definition: digest(root, tree, workflow)?,
        tools: digest(root, tree, tool_lock)?,
        scope,
    })
}

fn digest(root: &Path, tree: &str, path: &str) -> Result<String, GitError> {
    if git::files_at(root, tree, path)? != [path] {
        return Err(GitError(format!("{path} is not a file of tree {tree}")));
    }
    Ok(sha256_hex(format!("{tree}:{path}").as_bytes()))
}

struct Request {
    stage: Stage,
    tree: String,
    base: String,
}

pub fn gather(ask: &Ask, host: &Host) -> Gathered {
    let mut gathered = Gathered::default();
    let mut heads: Vec<&String> = ask.candidates.iter().collect();
    heads.sort_unstable();
    heads.dedup();
    for head in heads {
        gather_one(ask, host, head, &mut gathered);
    }
    gathered
}

fn gather_one(ask: &Ask, host: &Host, head: &str, gathered: &mut Gathered) {
    let gap = |fact| Gap {
        head: head.to_owned(),
        job: None,
        fact,
    };
    let run = match pick_run(ask, host, head) {
        Ok(run) => run,
        Err(fact) => return gathered.gaps.push(gap(fact)),
    };
    let request = match request_of(ask, &run) {
        Ok(request) => request,
        Err(fact) => return gathered.gaps.push(gap(fact)),
    };
    let Ok(host_jobs) = host.jobs(ask.repo, run.id, run.run_attempt) else {
        return gathered
            .gaps
            .push(gap("the job list is missing or cut short"));
    };
    let Ok(compared) = host.compare(ask.repo, &request.base, &run.head_sha) else {
        return gathered.gaps.push(gap("the merge base is missing"));
    };
    let merge_base = compared.merge_base_commit.sha;
    let Ok(artifacts) = host.artifacts(ask.repo, run.id) else {
        return gathered
            .gaps
            .push(gap("the artifact list is missing or cut short"));
    };
    let scope = git::changed_between(ask.root, &request.base, &run.head_sha, "").ok();
    if scope.is_none() {
        gathered
            .gaps
            .push(gap("the changed files of the request cannot be read"));
    }
    let mut wanted_hosts: Vec<&'static str> = ask
        .jobs
        .iter()
        .filter_map(|spec| jobs::host_job(&spec.name))
        .collect();
    wanted_hosts.sort_unstable();
    wanted_hosts.dedup();
    let archives: BTreeMap<&str, Result<Vec<u8>, Found>> = wanted_hosts
        .into_iter()
        .map(|host_job| (host_job, archive(ask, host, &run, &artifacts, host_job)))
        .collect();
    for spec in ask.jobs {
        let job_gap = |fact| Gap {
            head: head.to_owned(),
            job: Some(spec.name.clone()),
            fact,
        };
        let Some(host_job) = jobs::host_job(&spec.name) else {
            gathered.gaps.push(job_gap("no host job runs this job"));
            continue;
        };
        let facts = match job_facts(&host_jobs, host_job, &run.head_sha) {
            Ok(facts) => facts,
            Err(fact) => {
                gathered.gaps.push(job_gap(fact));
                continue;
            }
        };
        let inputs = run_inputs(ask, spec, &request);
        if inputs.is_none() {
            gathered.gaps.push(job_gap(
                "the definition or tool pin of the run tree cannot be read",
            ));
        }
        let found = match archives.get(host_job) {
            Some(Ok(bytes)) => open(bytes, &spec.name),
            Some(Err(found)) => found.clone(),
            None => Found::NoArtifact,
        };
        let record_scope = match &found {
            Found::Record(record) => record.subject.paths.clone(),
            Found::NoArtifact | Found::Expired | Found::Unreadable(_) | Found::Ambiguous => {
                Vec::new()
            }
        };
        let prior = Prior {
            witness: Witness {
                repo: ask.repo.to_owned(),
                stage: request.stage,
                workflow: run.path.clone(),
                run_id: run.id.to_string(),
                job: spec.name.clone(),
                tree: request.tree.clone(),
                inputs,
                head_holds_base: merge_base == request.base,
                attempt: facts.attempt,
                newest_attempt: run.run_attempt,
                job_conclusion: facts.conclusion,
                ran_steps: facts.ran_steps,
                scope: scope.clone(),
            },
            found,
            scope: record_scope,
        };
        gathered
            .priors
            .entry(spec.name.clone())
            .or_default()
            .push(prior);
    }
}

fn pick_run(ask: &Ask, host: &Host, head: &str) -> Result<Run, &'static str> {
    let runs = host
        .runs(ask.repo, head)
        .map_err(|_| "the run list is missing or cut short")?;
    let run = runs
        .into_iter()
        .filter(|run| run.path == ask.workflow && run.event == "pull_request")
        .max_by_key(|run| run.id)
        .ok_or("no request run of the workflow names this commit")?;
    if run.head_sha != head {
        return Err("the run names another commit");
    }
    let own = run
        .head_repository
        .as_ref()
        .is_some_and(|named| named.full_name.eq_ignore_ascii_case(ask.repo));
    if !own {
        return Err("the run head is in another repository");
    }
    if run.status != "completed" {
        return Err("the run is not complete");
    }
    Ok(run)
}

fn request_of(ask: &Ask, run: &Run) -> Result<Request, &'static str> {
    let Some([pull]) = run.pull_requests.as_deref() else {
        return Err("the run names no single request");
    };
    if pull.head.sha != run.head_sha {
        return Err("the request head is another commit");
    }
    let stage = if pull.base.git_ref == ask.base_branch {
        Stage::TaskRequest
    } else if pull.base.git_ref == ask.release_branch {
        Stage::ReleaseRequest
    } else {
        return Err("the request targets another branch");
    };
    let tree = run
        .head_commit
        .as_ref()
        .map(|commit| commit.tree_id.clone())
        .ok_or("the run names no tree")?;
    let local = git::tree_of(ask.root, &run.head_sha).map_err(|_| "the run commit is not local")?;
    if local != tree {
        return Err("the run tree is not the tree of its commit");
    }
    Ok(Request {
        stage,
        tree,
        base: pull.base.sha.clone(),
    })
}

struct JobFacts {
    attempt: u32,
    conclusion: Outcome,
    ran_steps: bool,
}

fn job_facts(host_jobs: &[Job], host_job: &str, head: &str) -> Result<JobFacts, &'static str> {
    let mut named = host_jobs.iter().filter(|job| job.name == host_job);
    let job = match (named.next(), named.next()) {
        (Some(job), None) => job,
        (None, _) => return Err("the host job is missing"),
        (Some(_), Some(_)) => return Err("the host job is named twice"),
    };
    if job.head_sha != head {
        return Err("the host job names another commit");
    }
    let attempt = job.run_attempt.ok_or("the host job names no attempt")?;
    let conclusion = match job.conclusion.as_deref() {
        Some("success") => Outcome::Success,
        Some("failure" | "timed_out" | "action_required") => Outcome::Failure,
        Some("cancelled") => Outcome::Cancelled,
        Some("skipped") => Outcome::Skipped,
        Some("neutral") => Outcome::Neutral,
        _ => return Err("the host job has no known conclusion"),
    };
    let steps = job.steps.as_deref().ok_or("the host job lists no steps")?;
    let ran_steps = !steps.is_empty()
        && steps.iter().all(|step| {
            step.status == "completed"
                && step
                    .conclusion
                    .as_deref()
                    .is_some_and(|word| word != "skipped")
        });
    Ok(JobFacts {
        attempt,
        conclusion,
        ran_steps,
    })
}

fn run_inputs(ask: &Ask, spec: &JobSpec, request: &Request) -> Option<String> {
    let earlier = job_spec(
        ask.root,
        &request.tree,
        ask.workflow,
        ask.tool_lock,
        &spec.name,
        spec.class,
        Vec::new(),
    )
    .ok()?;
    Some(identity(&earlier, &request.tree, &request.base))
}

fn archive(
    ask: &Ask,
    host: &Host,
    run: &Run,
    artifacts: &[Artifact],
    host_job: &str,
) -> Result<Vec<u8>, Found> {
    let wanted = format!("records-{host_job}-{}", run.run_attempt);
    let mut named = artifacts.iter().filter(|artifact| artifact.name == wanted);
    let artifact = match (named.next(), named.next()) {
        (None, _) => return Err(Found::NoArtifact),
        (Some(_), Some(_)) => return Err(Found::Ambiguous),
        (Some(artifact), None) => artifact,
    };
    if artifact.expired {
        return Err(Found::Expired);
    }
    let own = artifact
        .workflow_run
        .as_ref()
        .is_some_and(|owner| owner.id == run.id && owner.head_sha == run.head_sha);
    if !own {
        return Err(Found::Unreadable(
            "the artifact belongs to another run".into(),
        ));
    }
    host.download(ask.repo, artifact.id)
        .map_err(|error| Found::Unreadable(format!("the artifact cannot be read: {error}")))
}

fn open(bytes: &[u8], job: &str) -> Found {
    if job == jobs::ANALYZE {
        return Found::Unreadable("the analyzer report is not read by the stage adapter".into());
    }
    let mut archive = match zip::ZipArchive::new(Cursor::new(bytes)) {
        Ok(archive) => archive,
        Err(error) => return Found::Unreadable(format!("not a zip archive: {error}")),
    };
    let own = format!("{job}.json");
    let mut records = Vec::new();
    for index in 0..archive.len() {
        let mut entry = match archive.by_index(index) {
            Ok(entry) => entry,
            Err(error) => return Found::Unreadable(format!("an entry cannot be opened: {error}")),
        };
        let name = match entry.name() {
            Ok(name) => name.into_owned(),
            Err(error) => return Found::Unreadable(format!("an entry name is not valid: {error}")),
        };
        if !entry.is_file() || name.rsplit('/').next() != Some(own.as_str()) {
            continue;
        }
        let mut text = String::new();
        if let Err(error) = (&mut entry).take(MAX_RECORD).read_to_string(&mut text) {
            return Found::Unreadable(format!("{name} cannot be read: {error}"));
        }
        match Record::from_json(&text) {
            Ok(record) => records.push(record),
            Err(error) => return Found::Unreadable(format!("{name} is not a record: {error}")),
        }
    }
    let mut mine = records
        .into_iter()
        .filter(|record| matches!(&record.kind, Kind::CheckJob { job: named } if named == job));
    match (mine.next(), mine.next()) {
        (Some(record), None) => Found::Record(Box::new(record)),
        (None, _) => Found::NoArtifact,
        _ => Found::Ambiguous,
    }
}
