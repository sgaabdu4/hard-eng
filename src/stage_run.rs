use crate::git;
use crate::host::{CommitPull, Host, Limits, PAGE, Run, RunRef};
use crate::jobs;
use crate::record::{Record, decimal};
use crate::stage::{Class, Now, Stage, Verdict, plan};
use crate::stage_host::{Ask, gather, job_spec};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const TOOL_LOCK: &str = "tools.lock.json";
const WALK: usize = 1000;
const MAX_RECORD: u64 = 8 * 1024 * 1024;
const USAGE: &str =
    "usage: hard-eng stage --root <project> --base <commit> --base-branch <name> [--keep <dir>]";
const KNOWN: [&str; 7] = [
    jobs::FORMAT,
    jobs::LINT,
    jobs::SWITCH_OFFS,
    jobs::TYPES,
    jobs::ANALYZE,
    jobs::TEST,
    jobs::COVERED,
];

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
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    repo: String,
    run_id: String,
    before: Option<String>,
    after: String,
    base_branch: String,
}

impl Push {
    pub fn repo(&self) -> &str {
        &self.repo
    }

    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    pub fn after(&self) -> &str {
        &self.after
    }

    pub fn base_branch(&self) -> &str {
        &self.base_branch
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Push(Push),
    Other(&'static str),
}

fn commit_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64)
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn zero_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|byte| byte == b'0')
}

fn name_form(text: &str) -> bool {
    (1..=128).contains(&text.len())
        && text
            .bytes()
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
        && text.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'.' | b'_' | b'-' | b'/' | b'+' | b'@' | b'#' | b'=')
        })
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
    if !name_form(base_branch) {
        return Err(vec![Fault::BaseBranch]);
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
    let sha = get("GITHUB_SHA").filter(|sha| commit_id(sha));
    if sha.is_none() {
        faults.push(Fault::Sha);
    }
    let mut ends = None;
    match event_ends(read, get("GITHUB_EVENT_PATH")) {
        None => faults.push(Fault::EventFile),
        Some((before, after)) => {
            let before = if zero_id(&before) {
                Some(None)
            } else if commit_id(&before) {
                Some(Some(before.clone()))
            } else {
                faults.push(Fault::Before);
                None
            };
            if !commit_id(&after) || sha.as_ref().is_some_and(|sha| *sha != after) {
                faults.push(Fault::After);
            }
            if let Some(before) = &before {
                let given = match before {
                    Some(before) => before == base,
                    None => zero_id(base),
                };
                if !given {
                    faults.push(Fault::BaseFlag);
                }
            }
            ends = before.map(|before| (before, after));
        }
    }
    match (repo, run_id, ends) {
        (Some(repo), Some(run_id), Some((before, after))) if faults.is_empty() => {
            Ok(Event::Push(Push {
                repo,
                run_id,
                before,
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
    if commit_id(text) { text } else { "other-form" }
}

fn walk(top: &Path, after: &str, before: &str) -> (usize, bool) {
    let mut at = after.to_owned();
    for count in 0..=WALK {
        if at == before {
            return (count, true);
        }
        match git::resolve(top, &format!("{at}^1")) {
            Ok(parent) => at = parent,
            Err(_) => return (count + 1, false),
        }
    }
    (WALK, false)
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
    let head_repo = pull
        .head
        .repo
        .as_ref()
        .and_then(|repo| repo.id)
        .map_or_else(|| "none".to_owned(), |id| id.to_string());
    let branch = if pull.base.git_ref == base_branch {
        "asked"
    } else {
        "other"
    };
    format!(
        "request {}: head {}, merged {}, base branch {branch}, base {}, head repository {head_repo}",
        pull.number,
        shown_commit(&pull.head.sha),
        yes(pull.merged_at.is_some()),
        shown_commit(&pull.base.sha),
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
    let stored = tree.is_some_and(|tree| commit_id(tree) && git::tree_of(top, tree).is_ok());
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

fn count(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let (mut files, mut records) = (0, 0);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).ok()?;
        if !entry.is_file() {
            continue;
        }
        files += 1;
        let json = entry.name().is_ok_and(|name| name.ends_with(".json"));
        let mut text = String::new();
        if json
            && (&mut entry)
                .take(MAX_RECORD)
                .read_to_string(&mut text)
                .is_ok()
            && Record::from_json(&text).is_ok()
        {
            records += 1;
        }
    }
    Some((files, records))
}

fn archives(host: &Host, repo: &str, run: &Run, lines: &mut Vec<String>) {
    let Ok(list) = host.artifacts(repo, run.id) else {
        return lines.push(format!("archives of run {}: not read", run.id));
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
                Ok(bytes) => count(&bytes).map_or_else(
                    || "not a zip archive".to_owned(),
                    |(files, records)| format!("read, {files} files, {records} records"),
                ),
            }
        };
        lines.push(format!("archive {part} attempt {attempt}: {state}"));
    }
}

fn class_of(job: &str) -> Option<Class> {
    match job {
        jobs::FORMAT | jobs::LINT | jobs::TYPES | jobs::ANALYZE => Some(Class::Tree),
        jobs::SWITCH_OFFS | jobs::TEST | jobs::COVERED => Some(Class::Diff),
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
        Verdict::Refused { job, reason } => format!("job {job}: refused {}", reason.word()),
    }
}

pub fn limits() -> Limits {
    Limits::new(Duration::from_secs(120), 10, 64 * 1024 * 1024)
}

pub fn known_jobs(names: &[String]) -> Option<Vec<&'static str>> {
    names
        .iter()
        .map(|name| KNOWN.into_iter().find(|known| known == name))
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

fn request_head(host: &Host, push: &Push, lines: &mut Vec<String>) -> Option<String> {
    let base_branch = push.base_branch();
    let Ok(pulls) = host.commit_pulls(push.repo(), push.after()) else {
        lines.push("requests of the pushed commit: not read".to_owned());
        return None;
    };
    let cut = pulls.len() as u64 >= PAGE;
    lines.push(format!(
        "requests of the pushed commit: {}{}",
        pulls.len(),
        if cut { ", cut" } else { "" }
    ));
    lines.extend(pulls.iter().map(|pull| request_line(pull, base_branch)));
    if cut {
        return None;
    }
    let fitting: Vec<&CommitPull> = pulls
        .iter()
        .filter(|pull| {
            pull.merged_at.is_some()
                && pull.base.git_ref == base_branch
                && commit_id(&pull.head.sha)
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
    host: &Host,
    push: &Push,
    head: &str,
    place: &Place,
    pushed_tree: Option<&str>,
    lines: &mut Vec<String>,
) {
    let repo = push.repo();
    if let Some(before) = push.before() {
        lines.push(match host.compare(repo, before, head) {
            Ok(compared) => format!(
                "compare of before and the request head: status {}, merge base is before: {}",
                status_word(compared.status.as_deref()),
                yes(compared.merge_base_commit.sha == before)
            ),
            Err(_) => "compare of before and the request head: not read".to_owned(),
        });
    }
    let Ok(runs) = host.runs(repo, head) else {
        return lines.push("runs of the request head: not read".to_owned());
    };
    let ours: Vec<&Run> = runs
        .iter()
        .filter(|run| run.path == jobs::WORKFLOW && run.event == "pull_request")
        .collect();
    lines.push(format!("runs of the request head: {}", ours.len()));
    lines.extend(ours.iter().map(|run| run_line(run, place.top, pushed_tree)));
    if let Some(newest) = ours.iter().max_by_key(|run| run.id) {
        let asked = format!("jobs of run {} attempt {}", newest.id, newest.run_attempt);
        lines.push(match host.jobs(repo, newest.id, newest.run_attempt) {
            Ok(found) => format!("{asked}: {}", found.len()),
            Err(_) => format!("{asked}: not read"),
        });
        archives(host, repo, newest, lines);
    }
}

pub fn report(
    push: &Push,
    place: &Place,
    host: &Host,
    listed: Option<Vec<&'static str>>,
) -> Vec<String> {
    let mut lines = judged(push, place, host, listed);
    if let Some(stop) = host.stopped() {
        lines.push(format!("stage: refused, {}", stop.word()));
    }
    lines
}

fn judged(
    push: &Push,
    place: &Place,
    host: &Host,
    listed: Option<Vec<&'static str>>,
) -> Vec<String> {
    let mut lines = vec!["stage: base-push".to_owned()];
    let held = match push.before() {
        None => {
            lines.push("pushed: no earlier commit".to_owned());
            false
        }
        Some(before) => {
            let (count, held) = walk(place.top, push.after(), before);
            lines.push(format!(
                "pushed commits: {count}, the first parent below them is before: {}",
                yes(held)
            ));
            held
        }
    };
    let pushed_tree = git::tree_of(place.top, push.after()).ok();
    lines.push(match &pushed_tree {
        Some(tree) => format!("pushed tree: {tree}"),
        None => "pushed tree: not read".to_owned(),
    });
    let head = request_head(host, push, &mut lines);
    if let Some(head) = &head {
        probe(host, push, head, place, pushed_tree.as_deref(), &mut lines);
    }
    let (Some(before), Some(tree)) = (push.before(), &pushed_tree) else {
        lines.push("jobs: not judged".to_owned());
        return lines;
    };
    let Some(names) = listed else {
        lines.push("jobs: not read".to_owned());
        return lines;
    };
    let scope = git::prefix(place.project).and_then(|prefix| {
        Ok(git::changes(place.project, before)?
            .into_iter()
            .map(|change| format!("{prefix}{}", change.path))
            .collect::<Vec<String>>())
    });
    let Ok(scope) = scope else {
        lines.push("jobs: not judged, the changed files are not read".to_owned());
        return lines;
    };
    lines.push(format!("jobs: {}", names.len()));
    let mut specs = Vec::new();
    for name in names {
        let spec = class_of(name).and_then(|class| {
            job_spec(
                place.top,
                tree,
                jobs::WORKFLOW,
                TOOL_LOCK,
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
    let candidates: Vec<String> = head.into_iter().collect();
    let gathered = gather(
        &Ask {
            root: place.top,
            repo: push.repo(),
            workflow: jobs::WORKFLOW,
            tool_lock: TOOL_LOCK,
            base_branch: push.base_branch(),
            release_branch: "",
            candidates: &candidates,
            jobs: &specs,
        },
        host,
    );
    let now = Now {
        repo: push.repo().to_owned(),
        stage: Stage::BasePush,
        workflow: jobs::WORKFLOW.to_owned(),
        run_id: push.run_id().to_owned(),
        tree: tree.clone(),
        base: before.to_owned(),
        source_holds_base: held,
    };
    lines.extend(
        plan(&now, &specs, &gathered.priors)
            .iter()
            .map(verdict_line),
    );
    lines.extend(gathered.gaps.iter().map(|gap| {
        format!(
            "gap {} {} {}",
            gap.head,
            gap.job.as_deref().unwrap_or("-"),
            gap.fact
        )
    }));
    lines
}

struct Flags<'a> {
    root: &'a str,
    base: &'a str,
    base_branch: &'a str,
    keep: Option<&'a str>,
}

fn flags<'a>(words: &[&'a str]) -> Option<Flags<'a>> {
    let (mut root, mut base, mut base_branch, mut keep) = (None, None, None, None);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--base-branch" => &mut base_branch,
            "--keep" => &mut keep,
            _ => return None,
        };
        if slot.replace(*rest.next()?).is_some() {
            return None;
        }
    }
    Some(Flags {
        root: root?,
        base: base?,
        base_branch: base_branch?,
        keep,
    })
}

pub fn run(
    words: &[&str],
    get: &dyn Fn(&str) -> Option<String>,
    read: &dyn Fn(&Path) -> Option<Vec<u8>>,
    connect: &dyn Fn() -> Result<Host, String>,
) -> (Vec<String>, u8) {
    let Some(flags) = flags(words) else {
        return (vec![USAGE.to_owned()], 2);
    };
    let (mut lines, code) = match event(get, read, flags.base_branch, flags.base) {
        Err(faults) => (
            faults
                .iter()
                .map(|fault| format!("stage: refused, {} is not valid", fault.word()))
                .collect(),
            0,
        ),
        Ok(Event::Other(word)) => (vec![format!("stage: none, {word}")], 0),
        Ok(Event::Push(push)) => pushed(&push, &flags, connect),
    };
    lines.push("parts: check run, verify run".to_owned());
    (lines, code)
}

fn empty_or_missing(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

fn pushed(
    push: &Push,
    flags: &Flags,
    connect: &dyn Fn() -> Result<Host, String>,
) -> (Vec<String>, u8) {
    let project = Path::new(flags.root);
    let Ok(top) = git::repository(project) else {
        return (
            vec!["stage: refused, the project is not in a repository".to_owned()],
            0,
        );
    };
    if let Some(dir) = flags.keep
        && !empty_or_missing(Path::new(dir))
    {
        return (
            vec!["stage: refused, the keep folder is not empty".to_owned()],
            0,
        );
    }
    let Ok(host) = connect() else {
        return (vec!["stage: refused, no host connection".to_owned()], 0);
    };
    let host = host.limited(limits());
    let host = match flags.keep {
        Some(dir) => host.keeping(PathBuf::from(dir)),
        None => host,
    };
    let listed = push.before().and_then(|before| {
        let found = jobs::at(project, before).ok()?;
        known_jobs(&found.into_iter().map(|item| item.job).collect::<Vec<_>>())
    });
    let place = Place { top: &top, project };
    let mut lines = report(push, &place, &host, listed);
    if let Some((kept, faults)) = host.kept() {
        lines.push(format!("kept: {kept} replies, {faults} not kept"));
    }
    (lines, 0)
}

pub fn command(words: &[&str], connect: impl Fn() -> Result<Host, String>) -> ExitCode {
    let get = |name: &str| std::env::var(name).ok();
    let read = |path: &Path| std::fs::read(path).ok();
    let (lines, code) = run(words, &get, &read, &connect);
    for line in &lines {
        if code == 0 {
            println!("{line}");
        } else {
            eprintln!("{line}");
        }
    }
    ExitCode::from(code)
}
