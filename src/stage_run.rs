use crate::check::Keys;
use crate::decision::Found;
use crate::forms::{is_name, is_object_id};
use crate::git::{self, TreeHasher};
use crate::gitlab::is_project_path;
use crate::host::{CommitPull, Host, HostError, Limits, Run, RunRef};
use crate::install::gitlab::PIPELINE;
use crate::install::pin::LOCK;
use crate::jobs;
use crate::plain::one_line;
use crate::record::{Record, Unread, decimal, read_archive};
use crate::stage::{Class, Now, Prior, Verdict, plan};
use crate::stage_host::{Ask, Gap, gather, job_spec};
use crate::stage_source::{GitlabJobs, Source};
use crate::verify::Reports;
use std::cell::OnceCell;
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const TOOL_LOCK: &str = "tools.lock.json";
/// A project names the program and its tools with one lock file, and this repository only its tools.
fn tool_lock(top: &Path, tree: &str) -> &'static str {
    let is_pinned = git::files_at(top, tree, LOCK).is_ok_and(|files| files == [LOCK]);
    if is_pinned { LOCK } else { TOOL_LOCK }
}

const WALK: usize = 1000;
const UNPROVED: &str = "though the merged request was up to date, changed the project and passed";
pub(crate) const USAGE: &str =
    "usage: hard-eng stage --root <project> --base <commit> --base-branch <name> [--keep <dir>]";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    BaseBranch,
    Repository,
    RunId,
    Sha,
    EventFile,
    Before,
    After,
    BaseFlag,
    Project,
    Pipeline,
    Commit,
    CommitBefore,
}

impl Fault {
    pub fn word(self) -> &'static str {
        match self {
            Fault::BaseBranch => "--base-branch",
            Fault::Repository => "GITHUB_REPOSITORY",
            Fault::RunId => "GITHUB_RUN_ID",
            Fault::Sha => "GITHUB_SHA",
            Fault::EventFile => "GITHUB_EVENT_PATH",
            Fault::Before => "event.before",
            Fault::After => "event.after",
            Fault::BaseFlag => "--base",
            Fault::Project => "CI_PROJECT_PATH",
            Fault::Pipeline => "CI_PIPELINE_ID",
            Fault::Commit => "CI_COMMIT_SHA",
            Fault::CommitBefore => "CI_COMMIT_BEFORE_SHA",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    repo: String,
    /// The file that the jobs of the run come from.
    workflow: &'static str,
    pub run_id: String,
    pub before: Option<String>,
    pub after: String,
    base_branch: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Push(Push),
    Other(&'static str),
}

fn zero_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|byte| byte == b'0')
}

fn event_ends(
    read: &dyn Fn(&Path) -> Option<Vec<u8>>,
    path: Option<String>,
) -> Option<(String, String)> {
    let bytes = read(Path::new(&path?))?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let end = |key: &str| value.get(key)?.as_str().map(str::to_owned);
    Some((end("before")?, end("after")?))
}

pub fn event(
    get: &dyn Fn(&str) -> Option<String>,
    read: &dyn Fn(&Path) -> Option<Vec<u8>>,
    base_branch: &str,
    base: &str,
) -> Result<Event, Vec<Fault>> {
    if !is_name(base_branch) {
        return Err(vec![Fault::BaseBranch]);
    }
    if get("GITLAB_CI").as_deref() == Some("true") {
        return in_gitlab(get, base_branch, base);
    }
    if get("GITHUB_ACTIONS").as_deref() != Some("true") {
        return Ok(Event::Other("not-actions"));
    }
    match get("GITHUB_EVENT_NAME").as_deref() {
        Some("push") => {}
        Some("pull_request") => return Ok(Event::Other("pull-request")),
        _ => return Ok(Event::Other("other-event")),
    }
    if get("GITHUB_REF") != Some(format!("refs/heads/{base_branch}")) {
        return Ok(Event::Other("other-branch"));
    }
    let mut faults = Vec::new();
    let repo = get("GITHUB_REPOSITORY").filter(|repo| crate::host::is_repo_name(repo));
    if repo.is_none() {
        faults.push(Fault::Repository);
    }
    let run_id = get("GITHUB_RUN_ID").filter(|id| decimal(id).is_some_and(|number| number > 0));
    if run_id.is_none() {
        faults.push(Fault::RunId);
    }
    let sha = get("GITHUB_SHA").filter(|sha| is_object_id(sha) && !zero_id(sha));
    if sha.is_none() {
        faults.push(Fault::Sha);
    }
    let mut ends = None;
    match event_ends(read, get("GITHUB_EVENT_PATH")) {
        None => faults.push(Fault::EventFile),
        Some((before, after)) => {
            let parsed = if zero_id(&before) {
                Some(None)
            } else if is_object_id(&before) {
                Some(Some(before.clone()))
            } else {
                faults.push(Fault::Before);
                None
            };
            if !is_object_id(&after)
                || zero_id(&after)
                || sha.as_ref().is_some_and(|sha| *sha != after)
            {
                faults.push(Fault::After);
            }
            if parsed.is_some() && before != base {
                faults.push(Fault::BaseFlag);
            }
            ends = parsed.map(|before| (before, after));
        }
    }
    match (repo, run_id, ends) {
        (Some(repo), Some(run_id), Some((before, after))) if faults.is_empty() => {
            Ok(Event::Push(Push {
                repo,
                workflow: jobs::WORKFLOW,
                run_id,
                before,
                after,
                base_branch: base_branch.to_owned(),
            }))
        }
        _ => Err(faults),
    }
}

fn in_gitlab(
    get: &dyn Fn(&str) -> Option<String>,
    base_branch: &str,
    base: &str,
) -> Result<Event, Vec<Fault>> {
    match get("CI_PIPELINE_SOURCE").as_deref() {
        Some("push") => {}
        Some("merge_request_event") => return Ok(Event::Other("pull-request")),
        _ => return Ok(Event::Other("other-event")),
    }
    if get("CI_COMMIT_BRANCH").as_deref() != Some(base_branch) {
        return Ok(Event::Other("other-branch"));
    }
    let mut faults = Vec::new();
    let mut given = |name: &str, fault: Fault, holds: &dyn Fn(&str) -> bool| {
        let value = get(name).filter(|value| holds(value));
        if value.is_none() {
            faults.push(fault);
        }
        value
    };
    let repo = given("CI_PROJECT_PATH", Fault::Project, &is_project_path);
    let number = |id: &str| decimal(id).is_some_and(|number| number > 0);
    let run_id = given("CI_PIPELINE_ID", Fault::Pipeline, &number);
    let commit = |id: &str| is_object_id(id) && !zero_id(id);
    let after = given("CI_COMMIT_SHA", Fault::Commit, &commit);
    let before = given("CI_COMMIT_BEFORE_SHA", Fault::CommitBefore, &is_object_id);
    if before.as_deref().is_some_and(|before| before != base) {
        faults.push(Fault::BaseFlag);
    }
    match (repo, run_id, after, before) {
        (Some(repo), Some(run_id), Some(after), Some(before)) if faults.is_empty() => {
            Ok(Event::Push(Push {
                repo,
                workflow: PIPELINE,
                run_id,
                before: (!zero_id(&before)).then_some(before),
                after,
                base_branch: base_branch.to_owned(),
            }))
        }
        _ => Err(faults),
    }
}

fn yes(held: bool) -> &'static str {
    if held { "yes" } else { "no" }
}

fn shown_commit(text: &str) -> &str {
    if is_object_id(text) {
        text
    } else {
        "other-form"
    }
}

fn walk(top: &Path, after: &str, before: &str) -> (String, bool) {
    let mut at = after.to_owned();
    for count in 0..=WALK {
        if at == before {
            return (count.to_string(), true);
        }
        match git::resolve(top, &format!("{at}^1")) {
            Ok(parent) => at = parent,
            Err(_) => return ((count + 1).to_string(), false),
        }
    }
    (format!("more than {WALK}"), false)
}

fn merged(pull: &CommitPull) -> bool {
    pull.merged_at
        .as_deref()
        .is_some_and(|time| !time.is_empty())
}

fn repository_id(side: &RunRef) -> String {
    side.repo
        .as_ref()
        .and_then(|repo| repo.id)
        .map_or_else(|| "none".to_owned(), |id| id.to_string())
}

fn status_word(status: Option<&str>) -> &'static str {
    match status {
        Some("ahead") => "ahead",
        Some("identical") => "identical",
        Some("behind") => "behind",
        Some("diverged") => "diverged",
        Some(_) => "other",
        None => "none",
    }
}

fn run_status(status: &str) -> &'static str {
    match status {
        "completed" => "completed",
        "in_progress" => "in_progress",
        "queued" => "queued",
        "waiting" => "waiting",
        "requested" => "requested",
        "pending" => "pending",
        _ => "other",
    }
}

fn conclusion_word(conclusion: Option<&str>) -> &'static str {
    match conclusion {
        Some("success") => "success",
        Some("failure") => "failure",
        Some("cancelled") => "cancelled",
        Some("skipped") => "skipped",
        Some("neutral") => "neutral",
        Some("timed_out") => "timed_out",
        Some("action_required") => "action_required",
        Some("stale") => "stale",
        Some("startup_failure") => "startup_failure",
        Some(_) => "other",
        None => "none",
    }
}

fn request_line(pull: &CommitPull, base_branch: &str) -> String {
    let branch = if pull.base.git_ref == base_branch {
        "asked"
    } else {
        "other"
    };
    format!(
        "request {}: head {}, merged {}, base branch {branch}, base {}, head repository {}, base repository {}",
        pull.number,
        shown_commit(&pull.head.sha),
        yes(merged(pull)),
        shown_commit(&pull.base.sha),
        repository_id(&pull.head),
        repository_id(&pull.base),
    )
}

fn run_line(run: &Run, top: &Path, pushed_tree: Option<&str>) -> String {
    let tree = run
        .head_commit
        .as_ref()
        .map(|commit| commit.tree_id.as_str());
    let equal = match (tree, pushed_tree) {
        (Some(tree), Some(pushed)) if tree == pushed => "equal",
        (Some(_), Some(_)) => "other",
        _ => "unknown",
    };
    let stored = tree.is_some_and(|tree| is_object_id(tree) && git::tree_of(top, tree).is_ok());
    let listed = run
        .pull_requests
        .as_ref()
        .map_or_else(|| "absent".to_owned(), |list| list.len().to_string());
    format!(
        "run {} attempt {}: {} {}, requests listed {listed}, tree {equal}, tree in local store {}",
        run.id,
        run.run_attempt,
        run_status(&run.status),
        conclusion_word(run.conclusion.as_deref()),
        yes(stored),
    )
}

fn records_name(name: &str) -> Option<(&'static str, u32)> {
    let rest = name.strip_prefix("records-")?;
    let (part, attempt) = rest.rsplit_once('-')?;
    let part = match part {
        "check" => jobs::CHECK_HOST,
        "verify" => jobs::VERIFY_HOST,
        _ => return None,
    };
    let attempt = u32::try_from(decimal(attempt)?)
        .ok()
        .filter(|attempt| *attempt > 0)?;
    Some((part, attempt))
}

fn count(bytes: &[u8]) -> Result<(usize, usize), String> {
    let archive = read_archive(bytes).map_err(|unread| match unread {
        Unread::NotZip => unread.word().to_owned(),
        _ => format!("not read, {}", unread.word()),
    })?;
    let records = archive
        .records
        .iter()
        .filter(|(_, text)| Record::from_json(text).is_ok())
        .count();
    Ok((archive.files, records))
}

fn unread(asked: &str, error: &HostError) -> String {
    format!("{asked}: not read, {}", error.0)
}

fn archives(host: &dyn Source, repo: &str, run: &Run, lines: &mut Vec<String>) {
    let list = match host.artifacts(repo, run.id) {
        Ok(list) => list,
        Err(error) => return lines.push(unread(&format!("archives of run {}", run.id), &error)),
    };
    lines.push(format!("archives of run {}: {}", run.id, list.len()));
    for artifact in &list {
        let Some((part, attempt)) = records_name(&artifact.name) else {
            continue;
        };
        let state = if artifact
            .workflow_run
            .as_ref()
            .is_none_or(|owner| owner.id != run.id)
        {
            "not read, other run".to_owned()
        } else if attempt != run.run_attempt {
            "not read, other attempt".to_owned()
        } else if artifact.expired {
            "expired".to_owned()
        } else if list
            .iter()
            .filter(|other| other.name == artifact.name)
            .nth(1)
            .is_some()
        {
            "not read, named twice".to_owned()
        } else {
            match host.download(repo, artifact.id) {
                Err(_) => "not read".to_owned(),
                Ok(bytes) => match count(&bytes) {
                    Ok((files, records)) => format!("read, {files} files, {records} records"),
                    Err(state) => state,
                },
            }
        };
        lines.push(format!("archive {part} attempt {attempt}: {state}"));
    }
}

pub fn class_of(job: &str) -> Option<Class> {
    match job {
        jobs::FORMAT | jobs::TYPES | jobs::ANALYZE => Some(Class::Tree),
        jobs::LINT
        | jobs::SWITCH_OFFS
        | jobs::OWN_RULES
        | jobs::DESIGN
        | jobs::SECRETS
        | jobs::PACKAGES
        | jobs::PY_FORMAT
        | jobs::PY_LINT
        | jobs::PY_TYPES
        | jobs::PY_WHOLE
        | jobs::PY_TEST
        | jobs::PY_COVERED
        | jobs::DENO_TYPES
        | jobs::DENO_TEST
        | jobs::DENO_COVERED
        | jobs::WORKFLOWS
        | jobs::SHELL
        | jobs::STYLES
        | jobs::RISKY_CODE
        | jobs::DEAD_CODE
        | jobs::REACT
        | jobs::TEST
        | jobs::COVERED
        | jobs::TEST_RULES
        | jobs::DART_FORMAT
        | jobs::DART_DEAD_CODE
        | jobs::DART_LINT
        | jobs::DART_TEST
        | jobs::DART_COVERED
        | jobs::SCREENS
        | jobs::DATABASE_CALLS
        | jobs::APPLE => Some(Class::Diff),
        _ => None,
    }
}

fn verdict_line(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Run { job, why } => format!("job {job}: run {}", why.word()),
        Verdict::Covered {
            job,
            run_id,
            attempt,
        } => format!("job {job}: covered by run {run_id} attempt {attempt}"),
    }
}

/// What the stage says about one host job of the workflow. Only `Run` lets it start.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Answer {
    #[default]
    Run,
    Covered,
    Nothing,
}

impl Answer {
    fn word(self) -> &'static str {
        match self {
            Answer::Run => "run",
            Answer::Covered => "covered",
            Answer::Nothing => "nothing",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Jobs {
    Unread,
    Empty,
    Named(Vec<&'static str>),
}

impl Jobs {
    fn names(&self) -> &[&'static str] {
        match self {
            Jobs::Unread | Jobs::Empty => &[],
            Jobs::Named(names) => names,
        }
    }
}

/// The expected jobs of the push, by the host job that runs them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    check: Jobs,
    verify: Jobs,
}

impl Listed {
    /// A name that no host job runs makes the whole list unread.
    pub fn of(names: Option<Vec<&'static str>>) -> Listed {
        let names = names.filter(|names| names.iter().all(|name| jobs::host_job(name).is_some()));
        let part = |host: &str| match &names {
            None => Jobs::Unread,
            Some(names) => {
                let own = |name: &&&'static str| jobs::host_job(name) == Some(host);
                let own: Vec<&'static str> = names.iter().filter(own).copied().collect();
                if own.is_empty() {
                    Jobs::Empty
                } else {
                    Jobs::Named(own)
                }
            }
        };
        Listed {
            check: part(jobs::CHECK_HOST),
            verify: part(jobs::VERIFY_HOST),
        }
    }

    /// With no installed packages `verify` fails, also when its list is empty.
    fn refuse_empty_verify(&mut self) {
        if self.verify == Jobs::Empty {
            self.verify = Jobs::Unread;
        }
    }

    fn names(&self) -> Vec<&'static str> {
        [self.check.names(), self.verify.names()].concat()
    }

    fn holds(&self, state: &Jobs) -> bool {
        self.check == *state || self.verify == *state
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Parts {
    pub check: Answer,
    pub verify: Answer,
}

impl Parts {
    /// `same_tree` says that the list was read from the pushed tree. An empty list counts only then.
    pub fn of(listed: &Listed, same_tree: bool, verdicts: &[Verdict], gaps: &[Gap]) -> Parts {
        let answer = |part: &Jobs| match part {
            Jobs::Empty if same_tree => Answer::Nothing,
            Jobs::Named(own) if covered(own, verdicts, gaps) => Answer::Covered,
            Jobs::Unread | Jobs::Empty | Jobs::Named(_) => Answer::Run,
        };
        Parts {
            check: answer(&listed.check),
            verify: answer(&listed.verify),
        }
    }
}

impl fmt::Display for Parts {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{} {}, {} {}",
            jobs::CHECK_HOST,
            self.check.word(),
            jobs::VERIFY_HOST,
            self.verify.word()
        )
    }
}

fn covered(own: &[&str], verdicts: &[Verdict], gaps: &[Gap]) -> bool {
    let gap = gaps.iter().any(|gap| {
        let job = gap.job.as_deref();
        job.is_none_or(|job| own.contains(&job))
    });
    let held = |name: &&str| {
        verdicts
            .iter()
            .any(|verdict| matches!(verdict, Verdict::Covered { job, .. } if job == name))
    };
    !gap && own.iter().all(held)
}

pub fn limits() -> Limits {
    Limits::new(Duration::from_secs(120), 10, 64 * 1024 * 1024)
}

pub fn known_jobs(names: &[String]) -> Option<Vec<&'static str>> {
    names
        .iter()
        .map(|name| jobs::ALL.into_iter().find(|known| known == name))
        .collect()
}

pub struct Place<'a> {
    pub top: &'a Path,
    pub project: &'a Path,
}

fn same_repository(pull: &CommitPull) -> bool {
    let id = |side: &RunRef| side.repo.as_ref().and_then(|repo| repo.id);
    id(&pull.head).is_some() && id(&pull.head) == id(&pull.base)
}

fn request_head(host: &dyn Source, push: &Push, lines: &mut Vec<String>) -> Option<String> {
    let base_branch = push.base_branch.as_str();
    let pulls = match host.commit_pulls(&push.repo, &push.after) {
        Ok(pulls) => pulls,
        Err(error) => {
            lines.push(unread("requests of the pushed commit", &error));
            return None;
        }
    };
    lines.push(format!("requests of the pushed commit: {}", pulls.len()));
    lines.extend(pulls.iter().map(|pull| request_line(pull, base_branch)));
    let fitting: Vec<&CommitPull> = pulls
        .iter()
        .filter(|pull| {
            merged(pull)
                && pull.base.git_ref == base_branch
                && is_object_id(&pull.head.sha)
                && same_repository(pull)
        })
        .collect();
    if let [one] = fitting.as_slice() {
        lines.push(format!("candidate: {}", one.head.sha));
        return Some(one.head.sha.clone());
    }
    lines.push(format!("candidate: none, {} fit", fitting.len()));
    None
}

fn probe(
    host: &dyn Source,
    push: &Push,
    head: &str,
    place: &Place,
    pushed_tree: Option<&str>,
    lines: &mut Vec<String>,
) -> bool {
    let repo = &push.repo;
    let mut fresh = false;
    if let Some(before) = push.before.as_deref() {
        lines.push(match host.compare(repo, before, head) {
            Ok(compared) => {
                let on_before = compared.merge_base_commit.sha == before;
                fresh = on_before && compared.behind_by == 0;
                format!(
                    "compare of before and the request head: status {}, merge base is before: {}",
                    status_word(compared.status.as_deref()),
                    yes(on_before)
                )
            }
            Err(_) => "compare of before and the request head: not read".to_owned(),
        });
    }
    let runs = match host.runs(repo, head) {
        Ok(runs) => runs,
        Err(error) => {
            lines.push(unread("runs of the request head", &error));
            return false;
        }
    };
    let ours: Vec<&Run> = runs
        .iter()
        .filter(|run| run.path == push.workflow && run.event == "pull_request")
        .collect();
    lines.push(format!("runs of the request head: {}", ours.len()));
    lines.extend(ours.iter().map(|run| run_line(run, place.top, pushed_tree)));
    let Some(newest) = ours.iter().max_by_key(|run| run.id) else {
        return false;
    };
    let asked = format!("jobs of run {} attempt {}", newest.id, newest.run_attempt);
    lines.push(match host.jobs(repo, newest.id, newest.run_attempt) {
        Ok(found) => format!("{asked}: {}", found.len()),
        Err(error) => unread(&asked, &error),
    });
    archives(host, repo, newest, lines);
    fresh && newest.conclusion.as_deref() == Some("success")
}

/// Who computes the keys of the jobs of each host job, for a project and a base.
#[derive(Clone, Copy)]
pub struct Owners<'a> {
    pub check: &'a dyn Fn(&Path, &str) -> Result<Keys, String>,
    pub verify: &'a dyn Fn(&Path, &str, &Reports) -> Result<Keys, String>,
}

fn owner_key(job: &str, owner: &Result<Keys, String>, tree: &str) -> Result<String, String> {
    let keys = owner.as_ref().map_err(String::clone)?;
    if let Some(cause) = &keys.refused {
        return Err(cause.clone());
    }
    if keys.tree != tree {
        return Err("the work tree is not the pushed tree".to_owned());
    }
    keys.jobs
        .get(job)
        .cloned()
        .unwrap_or_else(|| Err("the owner makes no key for this job on this tree".to_owned()))
}

fn compared(
    job: &str,
    record: &Record,
    key: &Result<String, String>,
    tree: &str,
    before: &str,
) -> String {
    let other_base = record.subject.base != before;
    match key {
        Err(cause) => format!("not computed, {cause}"),
        Ok(_) if record.subject.tree != tree => "key equal: no, other tree".to_owned(),
        Ok(_) if other_base && class_of(job) == Some(Class::Diff) => {
            "key equal: no, other base".to_owned()
        }
        Ok(key) if *key == record.inputs => "key equal: yes".to_owned(),
        Ok(key) if crate::check::proves(job, &record.inputs, key) => {
            "key equal: yes, and the request also read replaced texts".to_owned()
        }
        Ok(_) if other_base => "key equal: no, other base".to_owned(),
        Ok(_) => "key equal: no, other inputs".to_owned(),
    }
}

fn holds_record(priors: &[Prior]) -> bool {
    priors
        .iter()
        .any(|prior| matches!(prior.found, Found::Record(_)))
}

fn key_line(
    job: &str,
    priors: Option<&Vec<Prior>>,
    key: &dyn Fn(&str) -> Result<String, String>,
    tree: &str,
    before: &str,
) -> String {
    let said = match priors.map(Vec::as_slice) {
        Some([prior]) => match &prior.found {
            Found::Record(record) => compared(job, record, &key(job), tree, before),
            Found::NoArtifact => "no record".to_owned(),
            Found::Expired => "no record, the archive expired".to_owned(),
            Found::Unreadable(_) => "record not read".to_owned(),
            Found::Ambiguous => "record not read, named twice".to_owned(),
        },
        _ => "no record, the job of a request run is not read".to_owned(),
    };
    format!("key {job}: {}", one_line(&said).trim_end())
}

pub fn report(
    push: &Push,
    place: &Place,
    host: &dyn Source,
    listed: Listed,
    owners: Owners,
) -> (Vec<String>, Parts) {
    let Judged {
        mut lines,
        mut parts,
        hoped,
    } = judged(push, place, host, listed, owners);
    if let Some(stop) = host.stopped() {
        lines.push(format!("stage: refused, {}", stop.word()));
        parts = Parts::default();
    }
    for (part, hoped, answer) in [
        (jobs::CHECK_HOST, hoped.0, parts.check),
        (jobs::VERIFY_HOST, hoped.1, parts.verify),
    ] {
        if hoped && answer == Answer::Run {
            lines.push(format!("proof: {part} is not covered, {UNPROVED}"));
        }
    }
    (lines, parts)
}

#[derive(Default)]
struct Judged {
    lines: Vec<String>,
    parts: Parts,
    /// Whether `check` and `verify` have a job that the merged request should have covered.
    hoped: (bool, bool),
}

impl Judged {
    fn none(lines: Vec<String>) -> Judged {
        Judged {
            lines,
            ..Judged::default()
        }
    }
}

fn judged(push: &Push, place: &Place, host: &dyn Source, listed: Listed, owners: Owners) -> Judged {
    let mut lines = vec!["stage: base-push".to_owned()];
    let held = match push.before.as_deref() {
        None => {
            lines.push("pushed: no earlier commit".to_owned());
            false
        }
        Some(before) => {
            let (count, held) = walk(place.top, &push.after, before);
            lines.push(format!(
                "pushed commits: {count}, the first parent below them is before: {}",
                yes(held)
            ));
            held
        }
    };
    let pushed_tree = git::tree_of(place.top, &push.after).ok();
    lines.push(match &pushed_tree {
        Some(tree) => format!("pushed tree: {tree}"),
        None => "pushed tree: not read".to_owned(),
    });
    let head = request_head(host, push, &mut lines);
    let passed = head
        .as_ref()
        .is_some_and(|head| probe(host, push, head, place, pushed_tree.as_deref(), &mut lines));
    let (Some(before), Some(tree)) = (push.before.as_deref(), &pushed_tree) else {
        lines.push("jobs: not judged".to_owned());
        return Judged::none(lines);
    };
    let names = listed.names();
    if names.is_empty() && !listed.holds(&Jobs::Empty) {
        lines.push("jobs: not read".to_owned());
        return Judged::none(lines);
    }
    let scope = git::prefix(place.project).and_then(|prefix| {
        let paths = git::changed_between(place.top, before, &push.after, &prefix)?;
        Ok((prefix, paths))
    });
    let Ok((prefix, scope)) = scope else {
        lines.push("jobs: not judged, the changed files are not read".to_owned());
        return Judged::none(lines);
    };
    lines.push(format!("jobs: {}", names.len()));
    let same_tree = listed.holds(&Jobs::Empty) && {
        let work_tree = TreeHasher::new(place.project).hash();
        let same = work_tree.is_ok_and(|hash| hash == *tree);
        if !same {
            lines.push("jobs: the work tree is not the pushed tree".to_owned());
        }
        same
    };
    let tool_lock = tool_lock(place.top, tree);
    let mut specs = Vec::new();
    for name in names.iter().copied() {
        let spec = class_of(name).and_then(|class| {
            job_spec(
                place.top,
                tree,
                push.workflow,
                tool_lock,
                name,
                class,
                scope.clone(),
            )
            .ok()
        });
        match spec {
            Some(spec) => specs.push(spec),
            None => lines.push(format!("job {name}: run inputs-not-read")),
        }
    }
    let gathered = gather(
        &Ask {
            root: place.top,
            repo: &push.repo,
            workflow: push.workflow,
            tool_lock,
            base_branch: &push.base_branch,
            pushed: &push.after,
            before,
            prefix: &prefix,
            head: head.as_deref(),
            jobs: &specs,
        },
        host,
    );
    let none = Reports::new();
    let (check, verify) = (OnceCell::new(), OnceCell::new());
    let from = gathered.shared.as_deref().unwrap_or(before);
    let key = |job: &str| {
        let keys = if jobs::host_job(job) == Some(jobs::VERIFY_HOST) {
            verify.get_or_init(|| {
                (owners.verify)(
                    place.project,
                    from,
                    gathered.reports.as_ref().unwrap_or(&none),
                )
            })
        } else {
            check.get_or_init(|| (owners.check)(place.project, from))
        };
        owner_key(job, keys, tree)
    };
    for spec in &mut specs {
        let held = gathered.priors.get(&spec.name);
        if held.is_some_and(|priors| holds_record(priors)) {
            spec.key = key(&spec.name).ok();
        }
    }
    let now = Now {
        repo: push.repo.clone(),
        workflow: push.workflow.to_owned(),
        run_id: push.run_id.clone(),
        tree: tree.clone(),
        base: before.to_owned(),
        source_holds_base: held,
    };
    let verdicts = plan(&now, &specs, &gathered.priors);
    lines.extend(verdicts.iter().map(verdict_line));
    lines.extend(
        names
            .iter()
            .map(|name| key_line(name, gathered.priors.get(*name), &key, tree, before)),
    );
    lines.extend(gathered.gaps.iter().map(|gap| {
        format!(
            "gap {} {} {}",
            gap.head,
            gap.job.as_deref().unwrap_or("-"),
            gap.fact
        )
    }));
    let hope = |part: &Jobs| held && passed && !part.names().is_empty();
    Judged {
        lines,
        parts: Parts::of(&listed, same_tree, &verdicts, &gathered.gaps),
        hoped: (hope(&listed.check), hope(&listed.verify)),
    }
}

struct Flags<'a> {
    root: &'a str,
    base: &'a str,
    base_branch: &'a str,
    keep: Option<&'a str>,
}

fn flags<'a>(words: &[&'a str]) -> Option<Flags<'a>> {
    let names = ["--root", "--base", "--base-branch", "--keep"];
    let [root, base, base_branch, keep] =
        crate::cli::flag_values(words, "stage", names, |_| false).ok()?;
    Some(Flags {
        root: root?,
        base: base?,
        base_branch: base_branch?,
        keep,
    })
}

fn output(part: &str, answer: Answer) -> String {
    format!("{part}={}\n", answer.word())
}

/// The step output first says run for both parts, so a stop at any later place lets both start.
fn starts(path: Option<&Path>, append: &dyn Fn(&Path, &str) -> bool) -> bool {
    let text = [jobs::CHECK_HOST, jobs::VERIFY_HOST].map(|part| output(part, Answer::Run));
    path.is_some_and(|path| append(path, &text.concat()))
}

fn written(parts: Parts, path: Option<&Path>, append: &dyn Fn(&Path, &str) -> bool) -> Parts {
    let write = |part: &str, answer: Answer| {
        let kept =
            answer != Answer::Run && path.is_some_and(|path| append(path, &output(part, answer)));
        if kept { answer } else { Answer::Run }
    };
    Parts {
        check: write(jobs::CHECK_HOST, parts.check),
        verify: write(jobs::VERIFY_HOST, parts.verify),
    }
}

pub fn run(
    words: &[&str],
    get: &dyn Fn(&str) -> Option<String>,
    read: &dyn Fn(&Path) -> Option<Vec<u8>>,
    append: &dyn Fn(&Path, &str) -> bool,
    connect: &dyn Fn() -> Result<Host, String>,
    owners: Owners,
) -> (Vec<String>, u8) {
    let Some(flags) = flags(words) else {
        return (vec![USAGE.to_owned()], 2);
    };
    let output = get("GITHUB_OUTPUT").map(PathBuf::from);
    let output = output.as_deref();
    let actions = get("GITHUB_ACTIONS").as_deref() == Some("true");
    let open = actions && starts(output, append);
    let (mut lines, parts, from) = match event(get, read, flags.base_branch, flags.base) {
        Err(faults) => (
            faults
                .iter()
                .map(|fault| format!("stage: refused, {} is not valid", fault.word()))
                .collect(),
            Parts::default(),
            From::Green,
        ),
        Ok(Event::Other(word)) => (
            vec![format!("stage: none, {word}")],
            Parts::default(),
            From::Green,
        ),
        Ok(Event::Push(push)) => pushed(&push, &flags, get, connect, owners),
    };
    // The jobs of GitLab read the last line.
    let shown = if get("GITLAB_CI").as_deref() == Some("true") {
        parts
    } else {
        written(parts, output.filter(|_| open), append)
    };
    let is_told = match &from {
        From::Older(Some(base)) => {
            output.is_some_and(|path| open && append(path, &format!("base={base}\n")))
        }
        From::Green | From::Older(None) | From::Unread => true,
    };
    if actions && (!open || shown != parts || !is_told) {
        lines.push("stage: the step output is not written".to_owned());
    }
    let is_unknown = matches!(from, From::Unread);
    if actions && is_unknown {
        lines.push("stage: the last green push is not known, so this run stays red and the next push is judged from it. Next step: run it again".to_owned());
    }
    lines.push(format!("parts: {shown}"));
    (lines, u8::from(actions && (is_unknown || !is_told)))
}

fn empty_or_missing(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

/// The commit that a push is judged from.
enum From {
    /// The commit before the push, which is green.
    Green,
    /// An older one, or the one before when no push is known.
    Older(Option<String>),
    /// The host did not say it. The run must not end green then, or what a red push left would be forgotten.
    Unread,
}

/// A red push can leave something that no later request reaches, so all that came after the last green one is judged
/// again, until a push is green.
fn judged_from(push: &Push, top: &Path, host: &Host, lines: &mut Vec<String>) -> From {
    let Some(before) = push.before.as_deref() else {
        return From::Older(None);
    };
    let (repo, branch) = (&push.repo, &push.base_branch);
    let is_below = |commit: &str| {
        is_object_id(commit)
            && git::merge_base(top, commit, before).is_ok_and(|base| base == commit)
    };
    let read = || {
        let green = host.pushes(repo, branch, push.workflow, true)?;
        if let Some(last) = green.into_iter().find(|commit| is_below(commit)) {
            return Ok(Some(last));
        }
        let mut all = host.pushes(repo, branch, push.workflow, false)?;
        all.retain(|commit| is_below(commit));
        let first = all.pop();
        Ok(first.and_then(|first| git::resolve(top, &format!("{first}~1")).ok()))
    };
    match read() {
        Ok(Some(last)) if last == before => From::Green,
        Ok(last) => {
            lines.push(format!(
                "the push before this one is not green, so all is judged from {}",
                last.as_deref().unwrap_or(before)
            ));
            From::Older(last)
        }
        Err(error) => {
            lines.push(unread("green pushes", &error));
            From::Unread
        }
    }
}

fn pushed(
    push: &Push,
    flags: &Flags,
    get: &dyn Fn(&str) -> Option<String>,
    connect: &dyn Fn() -> Result<Host, String>,
    owners: Owners,
) -> (Vec<String>, Parts, From) {
    let none = Parts::default();
    let project = Path::new(flags.root);
    let Ok(top) = git::repository(project) else {
        return (
            vec!["stage: refused, the project is not in a repository".to_owned()],
            none,
            From::Unread,
        );
    };
    if let Some(dir) = flags.keep
        && !empty_or_missing(Path::new(dir))
    {
        return (
            vec!["stage: refused, the keep folder is not empty".to_owned()],
            none,
            From::Unread,
        );
    }
    let no_host = || {
        (
            vec!["stage: refused, no host connection".to_owned()],
            none,
            From::Unread,
        )
    };
    let real = project.canonicalize();
    let listed = push.before.as_deref().and_then(|before| {
        let found = jobs::at(project, before).ok()?;
        known_jobs(&found.into_iter().map(|item| item.job).collect::<Vec<_>>())
    });
    let mut listed = Listed::of(listed);
    // Git gives `top` as a real path, and CI names the project from the repository.
    if !real.is_ok_and(|real| crate::key::installed(&real, &top)) {
        listed.refuse_empty_verify();
    }
    let place = Place { top: &top, project };
    if push.workflow == PIPELINE {
        let (address, token) = (get("CI_SERVER_URL"), get("CI_JOB_TOKEN"));
        let host = address
            .zip(token)
            .and_then(|(address, token)| GitlabJobs::new(&address, token, &top, &push.after).ok());
        return host.map_or_else(no_host, |host| {
            let (lines, parts) = report(push, &place, &host, listed, owners);
            (lines, parts, From::Green)
        });
    }
    let Ok(host) = connect() else {
        return no_host();
    };
    let host = host.limited(limits());
    let host = match flags.keep {
        Some(dir) => host.keeping(PathBuf::from(dir)),
        None => host,
    };
    let mut told = Vec::new();
    // The first question, so that no limit of the calls stops it.
    let from = judged_from(push, &top, &host, &mut told);
    let (mut lines, mut parts) = report(push, &place, &host, listed, owners);
    lines.extend(told);
    if !matches!(from, From::Green) {
        parts = Parts::default();
    }
    if let Some((kept, faults)) = host.kept() {
        lines.push(format!("kept: {kept} replies, {faults} not kept"));
    }
    (lines, parts, from)
}

pub fn command(
    words: &[&str],
    connect: impl Fn() -> Result<Host, String>,
    owners: Owners,
) -> ExitCode {
    let get = |name: &str| std::env::var(name).ok();
    let read = |path: &Path| std::fs::read(path).ok();
    let append = |path: &Path, text: &str| {
        let file = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path);
        file.and_then(|mut file| file.write_all(text.as_bytes()))
            .is_ok()
    };
    let (lines, code) = run(words, &get, &read, &append, &connect, owners);
    for line in &lines {
        if code == 0 {
            println!("{line}");
        } else {
            eprintln!("{line}");
        }
    }
    ExitCode::from(code)
}
