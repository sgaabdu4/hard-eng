mod fake_host;
mod scratch;

use fake_host::{Fake, Reply, serve};
use hard_eng::decision::Found;
use hard_eng::host::{EndRepo, Host, RunRepository};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use hard_eng::stage::{Class, JobSpec, Now, Prior, Stage, Verdict, Witness, identity, plan};
use hard_eng::stage_host::{Ask, Gap, gather, job_spec};
use hard_eng::tools::sha256_hex;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const REPO: &str = "owner/name";
const WORKFLOW: &str = ".github/workflows/ci.yml";
const TOOL_LOCK: &str = "tools.lock.json";
const BASE_BRANCH: &str = "develop";
const RELEASE_BRANCH: &str = "main";
const RUN: u64 = 200;
const LINT: &str = "js-lint";
const TYPES: &str = "js-types";
const TEST: &str = "js-test";
const CHECK_ARCHIVE: u64 = 9;
const VERIFY_ARCHIVE: u64 = 10;

fn host_at(address: String) -> Host {
    Host::new(address, true, "token".into())
}

#[test]
fn a_run_names_its_tree_and_request_and_a_job_its_steps() -> Result<(), Box<dyn Error>> {
    let fake = serve(|seen, _| {
        let path = seen.target.split('?').next().unwrap_or("");
        match path {
            "/repos/owner/name/actions/runs" => Reply::json(&json!({
                "total_count": 2,
                "workflow_runs": [
                    {
                        "id": 5, "path": ".github/workflows/ci.yml", "head_sha": "head-1",
                        "event": "pull_request", "run_attempt": 1, "status": "completed",
                        "conclusion": "success", "head_branch": "task",
                        "head_repository": {"full_name": REPO},
                        "head_commit": {"id": "head-1", "tree_id": "tree-1"},
                        "repository": {"id": 7, "full_name": REPO},
                        "pull_requests": [{
                            "number": 3,
                            "head": {"ref": "task", "sha": "head-1", "repo": {"id": 7, "url": "u", "name": "name"}},
                            "base": {"ref": "main", "sha": "base-1", "repo": {"id": 7, "url": "u", "name": "name"}}
                        }]
                    },
                    {
                        "id": 6, "path": ".github/workflows/ci.yml", "head_sha": "head-1",
                        "event": "pull_request", "run_attempt": 1, "status": "completed",
                        "conclusion": "success", "head_repository": {"full_name": REPO}
                    }
                ]
            })),
            "/repos/owner/name/actions/runs/5/attempts/1/jobs" => Reply::json(&json!({
                "total_count": 2,
                "jobs": [
                    {
                        "name": "check", "head_sha": "head-1", "run_attempt": 1, "run_id": 5,
                        "status": "completed", "conclusion": "success",
                        "steps": [
                            {"name": "Set up", "status": "completed", "conclusion": "success", "number": 1},
                            {"name": "Check", "status": "completed", "conclusion": "skipped", "number": 2}
                        ]
                    },
                    {
                        "name": "verify", "head_sha": "head-1", "run_attempt": 1,
                        "status": "completed", "conclusion": "success"
                    }
                ]
            })),
            "/repos/owner/name/compare/base-1...head-1" => Reply::json(&json!({
                "status": "ahead", "ahead_by": 1, "behind_by": 0, "total_commits": 1,
                "base_commit": {"sha": "base-1"},
                "merge_base_commit": {"sha": "base-1"},
                "commits": []
            })),
            _ => Reply::missing(),
        }
    })?;
    let host = host_at(fake.address());
    let runs = host.runs(REPO, "head-1")?;
    let first = &runs[0];
    assert_eq!(
        first
            .head_commit
            .as_ref()
            .map(|commit| commit.tree_id.as_str()),
        Some("tree-1")
    );
    let pulls = first.pull_requests.as_deref().unwrap_or_default();
    assert_eq!(pulls.len(), 1);
    assert_eq!(
        (pulls[0].base.git_ref.as_str(), pulls[0].base.sha.as_str()),
        ("main", "base-1")
    );
    assert_eq!(runs[1].head_commit, None);
    assert_eq!(runs[1].pull_requests, None);
    assert_eq!(
        first.repository,
        Some(RunRepository {
            id: Some(7),
            full_name: Some(REPO.into())
        })
    );
    assert_eq!(runs[1].repository, None);
    assert_eq!(
        first
            .head_commit
            .as_ref()
            .and_then(|commit| commit.id.as_deref()),
        Some("head-1")
    );
    assert_eq!(
        (pulls[0].head.repo.clone(), pulls[0].base.repo.clone()),
        (Some(EndRepo { id: Some(7) }), Some(EndRepo { id: Some(7) }))
    );
    let jobs = host.jobs(REPO, 5, 1)?;
    let steps = jobs[0].steps.as_deref().unwrap_or_default();
    assert_eq!(
        steps
            .iter()
            .map(|step| (step.status.as_str(), step.conclusion.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            ("completed", Some("success")),
            ("completed", Some("skipped"))
        ]
    );
    assert_eq!(jobs[1].steps, None);
    assert_eq!((jobs[0].run_id, jobs[1].run_id), (Some(5), None));
    let compared = host.compare(REPO, "base-1", "head-1")?;
    assert_eq!(
        (
            compared.base_commit.map(|commit| commit.sha),
            compared.merge_base_commit.sha
        ),
        (Some("base-1".to_owned()), "base-1".to_owned())
    );
    assert!(host.compare(REPO, "base-2", "head-1").is_err());
    Ok(())
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

struct Commits {
    root: PathBuf,
    base: String,
    head: String,
    other_base: String,
    changed_definition: String,
    changed_tool_pin: String,
    other_tree: String,
}

fn commit(root: &Path, files: &[(&str, &str)], message: &str) -> Result<String, Box<dyn Error>> {
    for (path, text) in files {
        let file = root.join(path);
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(file, text)?;
        git(root, &["add", "--", path])?;
    }
    git(root, &["commit", "-q", "-m", message])?;
    git(root, &["rev-parse", "HEAD"])
}

fn commits(name: &str) -> Result<Commits, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    git(&root, &["init", "-q", "-b", "develop"])?;
    let base = commit(
        &root,
        &[
            (WORKFLOW, "name: ci\n"),
            (TOOL_LOCK, "{\"tools\": 1}\n"),
            ("src/a.txt", "one\n"),
        ],
        "base",
    )?;
    let head = commit(&root, &[("src/a.txt", "two\n")], "head")?;
    let changed_definition = commit(&root, &[(WORKFLOW, "name: ci\n# changed\n")], "definition")?;
    git(&root, &["checkout", "-q", "--detach", &head])?;
    let changed_tool_pin = commit(&root, &[(TOOL_LOCK, "{\"tools\": 2}\n")], "tool pin")?;
    git(&root, &["checkout", "-q", "--detach", &head])?;
    let other_tree = commit(&root, &[("src/b.txt", "new\n")], "other tree")?;
    git(&root, &["checkout", "-q", "--detach", &base])?;
    let other_base = commit(&root, &[("src/z.txt", "base two\n")], "other base")?;
    git(&root, &["checkout", "-q", "--detach", &head])?;
    Ok(Commits {
        root,
        base,
        head,
        other_base,
        changed_definition,
        changed_tool_pin,
        other_tree,
    })
}

fn tree(commits: &Commits, commit: &str) -> Result<String, Box<dyn Error>> {
    git(&commits.root, &["rev-parse", &format!("{commit}^{{tree}}")])
}

fn digest_of(tree: &str, path: &str) -> String {
    sha256_hex(format!("{tree}:{path}").as_bytes())
}

fn earlier_identity(name: &str, class: Class, tree: &str, base: &str) -> String {
    let spec = JobSpec {
        name: name.into(),
        class,
        definition: digest_of(tree, WORKFLOW),
        tools: digest_of(tree, TOOL_LOCK),
        scope: Vec::new(),
    };
    identity(&spec, tree, base)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Earlier {
    Passed,
    Failed,
    Cancelled,
    Skipped,
    PassedOnOlderAttemptNewestFailed,
    PassedWithNoStepRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    Same,
    ChangedDefinition,
    ChangedToolPin,
    ChangedScope,
    AnotherTree,
    AnotherBase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Whole,
    MissingRun,
    MissingJob,
    CutList,
    AnotherRepository,
    AnotherWorkflow,
}

const EARLIER: [Earlier; 6] = [
    Earlier::Passed,
    Earlier::Failed,
    Earlier::Cancelled,
    Earlier::Skipped,
    Earlier::PassedOnOlderAttemptNewestFailed,
    Earlier::PassedWithNoStepRun,
];
const INPUTS: [Input; 6] = [
    Input::Same,
    Input::ChangedDefinition,
    Input::ChangedToolPin,
    Input::ChangedScope,
    Input::AnotherTree,
    Input::AnotherBase,
];
const SHAPES: [Shape; 6] = [
    Shape::Whole,
    Shape::MissingRun,
    Shape::MissingJob,
    Shape::CutList,
    Shape::AnotherRepository,
    Shape::AnotherWorkflow,
];

struct Facts {
    newest: u32,
    conclusion: Outcome,
    conclusion_word: &'static str,
    steps_ran: bool,
    written: Option<Outcome>,
}

fn facts_of(earlier: Earlier) -> Facts {
    let (newest, conclusion, word, steps_ran, written) = match earlier {
        Earlier::Passed => (1, Outcome::Success, "success", true, Some(Outcome::Success)),
        Earlier::Failed => (1, Outcome::Failure, "failure", true, Some(Outcome::Failure)),
        Earlier::Cancelled => (1, Outcome::Cancelled, "cancelled", true, None),
        Earlier::Skipped => (1, Outcome::Skipped, "skipped", false, None),
        Earlier::PassedOnOlderAttemptNewestFailed => {
            (2, Outcome::Failure, "failure", true, Some(Outcome::Failure))
        }
        Earlier::PassedWithNoStepRun => (
            1,
            Outcome::Success,
            "success",
            false,
            Some(Outcome::Success),
        ),
    };
    Facts {
        newest,
        conclusion,
        conclusion_word: word,
        steps_ran,
        written,
    }
}

fn written_record(
    job: &str,
    class: Class,
    commits: &Commits,
    facts: &Facts,
    result: Outcome,
) -> Result<Record, Box<dyn Error>> {
    let head_tree = tree(commits, &commits.head)?;
    Ok(Record {
        kind: Kind::CheckJob { job: job.into() },
        writer: Writer::CiRun {
            workflow: WORKFLOW.into(),
            run_id: RUN.to_string(),
            attempt: facts.newest,
        },
        subject: Subject {
            tree: head_tree.clone(),
            base: commits.base.clone(),
            paths: vec!["src/a.txt".into()],
        },
        inputs: earlier_identity(job, class, &head_tree, &commits.base),
        result,
        evidence: Evidence::ToolReport {
            path: "report".into(),
        },
    })
}

fn zip_of(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer.start_file(
            name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )?;
        writer.write_all(bytes)?;
    }
    Ok(writer.finish()?.into_inner())
}

#[derive(Default)]
struct World {
    runs: Value,
    jobs: Value,
    compare: Value,
    artifacts: Value,
    blobs: BTreeMap<u64, Vec<u8>>,
    strays: Vec<String>,
}

fn world(
    commits: &Commits,
    jobs: &[(&str, Class)],
    earlier: Earlier,
    shape: Shape,
    written_override: Option<Outcome>,
) -> Result<World, Box<dyn Error>> {
    let facts = facts_of(earlier);
    let head_tree = tree(commits, &commits.head)?;
    let mut run = json!({
        "id": RUN,
        "path": WORKFLOW,
        "head_sha": commits.head,
        "event": "pull_request",
        "run_attempt": facts.newest,
        "status": "completed",
        "conclusion": facts.conclusion_word,
        "head_branch": "task",
        "head_repository": {"full_name": REPO},
        "repository": {"id": 1, "full_name": REPO},
        "head_commit": {"id": commits.head, "tree_id": head_tree},
        "pull_requests": [{
            "number": 3,
            "head": {"ref": "task", "sha": commits.head, "repo": {"id": 1, "url": "u", "name": "name"}},
            "base": {"ref": BASE_BRANCH, "sha": commits.base, "repo": {"id": 1, "url": "u", "name": "name"}}
        }]
    });
    if shape == Shape::AnotherRepository {
        run["head_repository"] = json!({"full_name": "someone/name"});
    }
    if shape == Shape::AnotherWorkflow {
        run["path"] = json!(".github/workflows/other.yml");
    }
    let runs = if shape == Shape::MissingRun {
        json!({"total_count": 0, "workflow_runs": []})
    } else {
        json!({"total_count": 1, "workflow_runs": [run]})
    };
    let step = if facts.steps_ran {
        "success"
    } else {
        "skipped"
    };
    let check = json!({
        "name": "check",
        "run_id": RUN,
        "head_sha": commits.head,
        "run_attempt": facts.newest,
        "status": "completed",
        "conclusion": facts.conclusion_word,
        "steps": [
            {"name": "Set up", "status": "completed", "conclusion": step, "number": 1},
            {"name": "Check", "status": "completed", "conclusion": step, "number": 2}
        ]
    });
    let verify = json!({
        "name": "verify",
        "run_id": RUN,
        "head_sha": commits.head,
        "run_attempt": facts.newest,
        "status": "completed",
        "conclusion": facts.conclusion_word,
        "steps": [{"name": "Verify", "status": "completed", "conclusion": step, "number": 1}]
    });
    let jobs_reply = match shape {
        Shape::MissingJob => json!({"total_count": 0, "jobs": []}),
        Shape::CutList => json!({"total_count": 3, "jobs": [check, verify]}),
        _ => json!({"total_count": 2, "jobs": [check, verify]}),
    };
    let mut archives: BTreeMap<u64, Vec<(String, Vec<u8>)>> =
        BTreeMap::from([(CHECK_ARCHIVE, Vec::new()), (VERIFY_ARCHIVE, Vec::new())]);
    if let Some(result) = written_override.or(facts.written) {
        for (job, class) in jobs {
            let record = written_record(job, *class, commits, &facts, result)?;
            let id = if hard_eng::jobs::host_job(job) == Some("verify") {
                VERIFY_ARCHIVE
            } else {
                CHECK_ARCHIVE
            };
            archives.entry(id).or_default().push((
                format!("records/{job}.json"),
                record.to_json()?.into_bytes(),
            ));
        }
    }
    let mut blobs = BTreeMap::new();
    for (id, files) in archives {
        blobs.insert(id, zip_of(&files)?);
    }
    let artifacts = json!({
        "total_count": 2,
        "artifacts": [
            {"id": CHECK_ARCHIVE, "name": format!("records-check-{}", facts.newest), "expired": false,
             "workflow_run": {"id": RUN, "repository_id": 1, "head_repository_id": 1, "head_sha": commits.head}},
            {"id": VERIFY_ARCHIVE, "name": format!("records-verify-{}", facts.newest), "expired": false,
             "workflow_run": {"id": RUN, "repository_id": 1, "head_repository_id": 1, "head_sha": commits.head}}
        ]
    });
    Ok(World {
        runs,
        jobs: jobs_reply,
        compare: json!({
            "status": "ahead", "ahead_by": 1, "behind_by": 0, "total_commits": 1,
            "base_commit": {"sha": commits.base},
            "merge_base_commit": {"sha": commits.base}, "commits": []
        }),
        artifacts,
        blobs,
        strays: Vec::new(),
    })
}

fn stand_in(state: Arc<Mutex<World>>) -> Result<Fake, Box<dyn Error>> {
    Ok(serve(move |seen, port| {
        let Ok(mut world) = state.lock() else {
            return Reply::missing();
        };
        match answer_of(&world, &seen.target, port) {
            Some(reply) => reply,
            None => {
                world.strays.push(seen.target.clone());
                Reply::missing()
            }
        }
    })?)
}

fn commit_id(text: &str) -> bool {
    text.len() == 40
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn listed(world: &World, id: u64) -> bool {
    world.artifacts["artifacts"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["id"].as_u64() == Some(id)))
}

fn answer_of(world: &World, target: &str, port: u16) -> Option<Reply> {
    if let Some(id) = target.strip_prefix("/blob/") {
        let id: u64 = id.parse().ok()?;
        if !listed(world, id) {
            return None;
        }
        return Some(
            world
                .blobs
                .get(&id)
                .map_or_else(Reply::missing, |bytes| Reply::bytes(bytes.clone())),
        );
    }
    let rest = target.strip_prefix("/repos/owner/name")?;
    if let Some(query) = rest.strip_prefix("/actions/runs?") {
        let head = query
            .strip_prefix("head_sha=")?
            .strip_suffix("&event=pull_request&per_page=100")?;
        return commit_id(head).then(|| Reply::json(&world.runs));
    }
    for run in world.runs["workflow_runs"].as_array()? {
        let (Some(id), Some(attempt)) = (run["id"].as_u64(), run["run_attempt"].as_u64()) else {
            continue;
        };
        if rest == format!("/actions/runs/{id}/attempts/{attempt}/jobs?per_page=100") {
            return Some(Reply::json(&world.jobs));
        }
        if rest == format!("/actions/runs/{id}/artifacts?per_page=100") {
            return Some(Reply::json(&world.artifacts));
        }
        let base = run["pull_requests"][0]["base"]["sha"].as_str();
        let head = run["head_sha"].as_str();
        if let (Some(base), Some(head)) = (base, head)
            && rest == format!("/compare/{base}...{head}?per_page=1")
        {
            return Some(Reply::json(&world.compare));
        }
    }
    let id: u64 = rest
        .strip_prefix("/actions/artifacts/")?
        .strip_suffix("/zip")?
        .parse()
        .ok()?;
    listed(world, id).then(|| Reply::redirect(format!("http://127.0.0.1:{port}/blob/{id}")))
}

fn strays(state: &Arc<Mutex<World>>) -> Vec<String> {
    state
        .lock()
        .map(|world| world.strays.clone())
        .unwrap_or_else(|_| vec!["the stand-in state is poisoned".to_owned()])
}

fn wanted(
    commits: &Commits,
    now_commit: &str,
    name: &str,
    class: Class,
    scope: Vec<String>,
) -> Result<JobSpec, Box<dyn Error>> {
    let now_tree = tree(commits, now_commit)?;
    Ok(job_spec(
        &commits.root,
        &now_tree,
        WORKFLOW,
        TOOL_LOCK,
        name,
        class,
        scope,
    )?)
}

fn now_for(commits: &Commits, now_commit: &str, base: &str) -> Result<Now, Box<dyn Error>> {
    Ok(Now {
        repo: REPO.into(),
        stage: Stage::BasePush,
        workflow: WORKFLOW.into(),
        run_id: "300".into(),
        tree: tree(commits, now_commit)?,
        base: base.into(),
        source_holds_base: true,
    })
}

fn ask<'a>(commits: &'a Commits, candidates: &'a [String], jobs: &'a [JobSpec]) -> Ask<'a> {
    Ask {
        root: &commits.root,
        repo: REPO,
        workflow: WORKFLOW,
        tool_lock: TOOL_LOCK,
        base_branch: BASE_BRANCH,
        release_branch: RELEASE_BRANCH,
        candidates,
        jobs,
    }
}

fn words(verdicts: &[Verdict]) -> Vec<String> {
    verdicts
        .iter()
        .map(|verdict| match verdict {
            Verdict::Run { job, why } => format!("{job}: run {}", why.word()),
            Verdict::Covered {
                job,
                run_id,
                attempt,
            } => format!("{job}: covered by {run_id} attempt {attempt}"),
            Verdict::Refused { job, reason } => format!("{job}: refused {}", reason.word()),
        })
        .collect()
}

fn decide_through_host(
    commits: &Commits,
    world_now: World,
    now: &Now,
    spec: &JobSpec,
) -> Result<(Vec<String>, Vec<Gap>), Box<dyn Error>> {
    let state = Arc::new(Mutex::new(world_now));
    let fake = stand_in(Arc::clone(&state))?;
    let host = host_at(fake.address());
    let candidates = vec![commits.head.clone()];
    let specs = vec![spec.clone()];
    let gathered = gather(&ask(commits, &candidates, &specs), &host);
    assert_eq!(strays(&state), Vec::<String>::new());
    Ok((words(&plan(now, &specs, &gathered.priors)), gathered.gaps))
}

#[test]
fn a_saved_passed_job_on_an_equal_tree_with_equal_inputs_is_covered() -> Result<(), Box<dyn Error>>
{
    let commits = commits("stage-host-covered")?;
    for class in [Class::Tree, Class::Diff] {
        let spec = wanted(
            &commits,
            &commits.head,
            LINT,
            class,
            vec!["src/a.txt".into()],
        )?;
        let now = now_for(&commits, &commits.head, &commits.base)?;
        let world = world(
            &commits,
            &[(LINT, class)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        assert_eq!(
            decide_through_host(&commits, world, &now, &spec)?,
            (
                vec![format!("{LINT}: covered by {RUN} attempt 1")],
                Vec::new()
            ),
            "{class:?}"
        );
    }
    Ok(())
}

#[test]
fn a_changed_input_gives_run_with_the_reason_that_names_it() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-changed")?;
    let cases = [
        (
            Class::Diff,
            commits.head.clone(),
            commits.other_base.clone(),
            "other-inputs",
        ),
        (
            Class::Tree,
            commits.changed_definition.clone(),
            commits.base.clone(),
            "other-tree",
        ),
        (
            Class::Tree,
            commits.changed_tool_pin.clone(),
            commits.base.clone(),
            "other-tree",
        ),
    ];
    for (class, now_commit, base, reason) in cases {
        let spec = wanted(&commits, &now_commit, LINT, class, vec!["src/a.txt".into()])?;
        let now = now_for(&commits, &now_commit, &base)?;
        let world = world(
            &commits,
            &[(LINT, class)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        assert_eq!(
            decide_through_host(&commits, world, &now, &spec)?,
            (vec![format!("{LINT}: run {reason}")], Vec::new()),
            "{class:?} {reason}"
        );
    }
    Ok(())
}

#[test]
fn a_failed_earlier_run_is_never_covered_even_when_its_record_says_success()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-failed")?;
    for earlier in [Earlier::Failed, Earlier::PassedOnOlderAttemptNewestFailed] {
        let spec = wanted(
            &commits,
            &commits.head,
            LINT,
            Class::Tree,
            vec!["src/a.txt".into()],
        )?;
        let now = now_for(&commits, &commits.head, &commits.base)?;
        let world = world(
            &commits,
            &[(LINT, Class::Tree)],
            earlier,
            Shape::Whole,
            Some(Outcome::Success),
        )?;
        assert_eq!(
            decide_through_host(&commits, world, &now, &spec)?,
            (
                vec![format!("{LINT}: run no-prior")],
                vec![gap_of(&commits.head, None, RUN_CONCLUSION)]
            ),
            "{earlier:?}"
        );
    }
    Ok(())
}

const RUNS_UNREAD: &str = "runs: the reply is missing, unreadable or cut short";
const JOBS_UNREAD: &str = "jobs: the reply is missing, unreadable or cut short";
const COMPARE_UNREAD: &str = "compare: the reply is missing or unreadable";
const ARTIFACTS_UNREAD: &str = "artifacts: the reply is missing, unreadable or cut short";
const NO_RUN: &str = "runs.workflow_runs[]: no request run of the workflow";
const DOWNLOAD: &str = "the archive cannot be downloaded";
const RUN_CONCLUSION: &str = "runs.workflow_runs[].conclusion";

fn first_gap(earlier: Earlier, shape: Shape) -> Option<(Option<&'static str>, &'static str)> {
    let run_first = match shape {
        Shape::MissingRun | Shape::AnotherWorkflow => Some(NO_RUN),
        Shape::AnotherRepository => Some("runs.workflow_runs[].head_repository.full_name"),
        Shape::Whole | Shape::MissingJob | Shape::CutList => None,
    };
    if let Some(fact) = run_first {
        return Some((None, fact));
    }
    if !matches!(earlier, Earlier::Passed | Earlier::PassedWithNoStepRun) {
        return Some((None, RUN_CONCLUSION));
    }
    match shape {
        Shape::CutList => Some((None, JOBS_UNREAD)),
        Shape::MissingJob => Some((Some(LINT), "jobs.jobs[].name")),
        _ if earlier == Earlier::PassedWithNoStepRun => {
            Some((Some(LINT), "jobs.jobs[].steps[].conclusion"))
        }
        _ => None,
    }
}

fn oracle_prior(
    commits: &Commits,
    name: &str,
    class: Class,
    earlier: Earlier,
) -> Result<Prior, Box<dyn Error>> {
    let facts = facts_of(earlier);
    let head_tree = tree(commits, &commits.head)?;
    let found = match facts.written {
        Some(result) => Found::Record(Box::new(written_record(
            name, class, commits, &facts, result,
        )?)),
        None => Found::NoArtifact,
    };
    let scope = match &found {
        Found::Record(_) => vec!["src/a.txt".to_owned()],
        _ => Vec::new(),
    };
    Ok(Prior {
        witness: Witness {
            repo: REPO.into(),
            stage: Stage::TaskRequest,
            workflow: WORKFLOW.into(),
            run_id: RUN.to_string(),
            job: name.into(),
            tree: head_tree.clone(),
            inputs: Some(earlier_identity(name, class, &head_tree, &commits.base)),
            head_holds_base: true,
            attempt: facts.newest,
            newest_attempt: facts.newest,
            job_conclusion: facts.conclusion,
            ran_steps: facts.steps_ran,
            scope: Some(vec!["src/a.txt".into()]),
        },
        found,
        scope,
    })
}

#[test]
fn the_host_table_gives_the_verdict_of_the_stage_rules_in_every_row() -> Result<(), Box<dyn Error>>
{
    let commits = commits("stage-host-table")?;
    let state = Arc::new(Mutex::new(World::default()));
    let fake = stand_in(Arc::clone(&state))?;
    let host = host_at(fake.address());
    let candidates = vec![commits.head.clone()];
    let mut rows = 0;
    let mut wrong = Vec::new();
    let mut verdicts: BTreeMap<String, usize> = BTreeMap::new();
    for class in [Class::Tree, Class::Diff] {
        for earlier in EARLIER {
            for input in INPUTS {
                for shape in SHAPES {
                    rows += 1;
                    let (now_commit, base, scope) = match input {
                        Input::Same => (&commits.head, &commits.base, vec!["src/a.txt".to_owned()]),
                        Input::ChangedDefinition => (
                            &commits.changed_definition,
                            &commits.base,
                            vec!["src/a.txt".to_owned()],
                        ),
                        Input::ChangedToolPin => (
                            &commits.changed_tool_pin,
                            &commits.base,
                            vec!["src/a.txt".to_owned()],
                        ),
                        Input::ChangedScope => (
                            &commits.head,
                            &commits.base,
                            vec!["src/a.txt".to_owned(), "src/c.txt".to_owned()],
                        ),
                        Input::AnotherTree => (
                            &commits.other_tree,
                            &commits.base,
                            vec!["src/a.txt".to_owned()],
                        ),
                        Input::AnotherBase => (
                            &commits.head,
                            &commits.other_base,
                            vec!["src/a.txt".to_owned()],
                        ),
                    };
                    let spec = wanted(&commits, now_commit, LINT, class, scope)?;
                    let now = now_for(&commits, now_commit, base)?;
                    let specs = vec![spec.clone()];
                    if let Ok(mut current) = state.lock() {
                        *current = world(&commits, &[(LINT, class)], earlier, shape, None)?;
                    }
                    let gathered = gather(&ask(&commits, &candidates, &specs), &host);
                    let got = words(&plan(&now, &specs, &gathered.priors));
                    let mut oracle = BTreeMap::new();
                    if shape == Shape::Whole && earlier == Earlier::Passed {
                        oracle.insert(
                            LINT.to_owned(),
                            vec![oracle_prior(&commits, LINT, class, earlier)?],
                        );
                    }
                    let expected = words(&plan(&now, &specs, &oracle));
                    let want_gaps: Vec<Gap> = first_gap(earlier, shape)
                        .into_iter()
                        .map(|(job, fact)| gap_of(&commits.head, job, fact))
                        .collect();
                    if gathered.gaps != want_gaps {
                        wrong.push(format!(
                            "{class:?} {earlier:?} {input:?} {shape:?}: gaps {:?}, want {want_gaps:?}",
                            gathered.gaps
                        ));
                    }
                    if got != expected {
                        wrong.push(format!("{class:?} {earlier:?} {input:?} {shape:?}: got {got:?}, want {expected:?}"));
                    }
                    let stray = strays(&state);
                    if !stray.is_empty() {
                        wrong.push(format!(
                            "{class:?} {earlier:?} {input:?} {shape:?}: calls {stray:?}"
                        ));
                    }
                    for word in got {
                        let kind = word.split_once(": ").map_or(word.clone(), |(_, rest)| {
                            rest.split(" by ").next().unwrap_or(rest).to_owned()
                        });
                        *verdicts.entry(kind).or_default() += 1;
                    }
                }
            }
        }
    }
    assert_eq!(rows, 432);
    assert!(
        wrong.is_empty(),
        "{} of {rows} rows wrong: {wrong:#?}",
        wrong.len()
    );
    assert_eq!(verdicts.get("covered"), Some(&3), "{verdicts:?}");
    for reason in [
        "run no-prior",
        "run other-tree",
        "run other-inputs",
        "run scope-not-held",
    ] {
        assert!(
            verdicts.contains_key(reason),
            "{reason} never seen: {verdicts:?}"
        );
    }
    Ok(())
}

#[test]
fn host_calls_grow_with_earlier_stages_and_not_with_jobs() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-count")?;
    let head = commits.head.clone();
    let cases = [
        (vec![LINT], vec![head.clone()], 1, 0),
        (vec![LINT, TYPES, TEST], vec![head.clone()], 1, 0),
        (
            vec![LINT, TYPES, TEST],
            vec![head.clone(), head.clone()],
            1,
            0,
        ),
        (
            vec![LINT, TYPES, TEST],
            vec![head.clone(), commits.other_tree.clone()],
            1,
            1,
        ),
        (
            vec![LINT],
            vec![head.clone(), commits.other_tree.clone(), head.clone()],
            1,
            1,
        ),
    ];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    let mut counts = Vec::new();
    for (names, heads, read, refused) in cases {
        let jobs: Vec<(&str, Class)> = names.iter().map(|name| (*name, Class::Tree)).collect();
        let state = Arc::new(Mutex::new(world(
            &commits,
            &jobs,
            Earlier::Passed,
            Shape::Whole,
            None,
        )?));
        let fake = stand_in(Arc::clone(&state))?;
        let host = host_at(fake.address());
        let specs = names
            .iter()
            .map(|name| {
                wanted(
                    &commits,
                    &commits.head,
                    name,
                    Class::Tree,
                    vec!["src/a.txt".into()],
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let gathered = gather(&ask(&commits, &heads, &specs), &host);
        assert_eq!(
            words(&plan(&now, &specs, &gathered.priors)),
            names
                .iter()
                .map(|name| format!("{name}: covered by {RUN} attempt 1"))
                .collect::<Vec<_>>(),
            "{heads:?}"
        );
        assert_eq!(gathered.gaps.len(), refused, "{:?}", gathered.gaps);
        assert_eq!(strays(&state), Vec::<String>::new());
        let host_jobs = if names.len() == 1 { 1 } else { 2 };
        let seen = fake.targets();
        for call in &seen {
            let token = if call.target.starts_with("/blob/") {
                None
            } else {
                Some("Bearer token")
            };
            assert_eq!(call.authorization.as_deref(), token, "{call:?}");
        }
        counts.push((seen.len(), read * (4 + 2 * host_jobs) + refused));
    }
    for (seen, formula) in &counts {
        assert_eq!(seen, formula, "{counts:?}");
    }
    assert_eq!(
        counts.iter().map(|(seen, _)| *seen).collect::<Vec<_>>(),
        vec![6, 8, 8, 9, 7]
    );
    Ok(())
}

fn gap_of(head: &str, job: Option<&str>, fact: &'static str) -> Gap {
    Gap {
        head: head.to_owned(),
        job: job.map(str::to_owned),
        fact,
    }
}

type Edit = fn(&mut World, &Commits) -> Result<(), Box<dyn Error>>;

enum Then {
    Gap(Option<&'static str>, &'static str),
    Prior(fn(&mut Prior)),
    Both(Option<&'static str>, &'static str, fn(&mut Prior)),
}

struct FactRow {
    fact: &'static str,
    edit: Edit,
    then: Then,
}

fn no_record(prior: &mut Prior, found: Found) {
    prior.found = found;
    prior.scope = Vec::new();
}

fn record_blob(commits: &Commits, names: &[(&str, &str)]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut files = Vec::new();
    for (file, job) in names {
        let record = written_record(
            job,
            Class::Tree,
            commits,
            &facts_of(Earlier::Passed),
            Outcome::Success,
        )?;
        files.push(((*file).to_owned(), record.to_json()?.into_bytes()));
    }
    zip_of(&files)
}

fn fact_rows() -> Vec<FactRow> {
    vec![
        FactRow {
            fact: "the run names two requests",
            edit: |w, _| {
                let pull = w.runs["workflow_runs"][0]["pull_requests"][0].clone();
                w.runs["workflow_runs"][0]["pull_requests"] = json!([pull.clone(), pull]);
                Ok(())
            },
            then: Then::Gap(None, "runs.workflow_runs[].pull_requests"),
        },
        FactRow {
            fact: "the request targets the release branch",
            edit: |w, _| {
                w.runs["workflow_runs"][0]["pull_requests"][0]["base"]["ref"] =
                    json!(RELEASE_BRANCH);
                Ok(())
            },
            then: Then::Prior(|p| p.witness.stage = Stage::ReleaseRequest),
        },
        FactRow {
            fact: "the host job is named twice",
            edit: |w, _| {
                let check = w.jobs["jobs"][0].clone();
                let verify = w.jobs["jobs"][1].clone();
                w.jobs = json!({"total_count": 3, "jobs": [check.clone(), check, verify]});
                Ok(())
            },
            then: Then::Gap(Some(LINT), "jobs.jobs[].name: named twice"),
        },
        FactRow {
            fact: "two record artifacts have the name",
            edit: |w, _| {
                let first = w.artifacts["artifacts"][0].clone();
                let second = w.artifacts["artifacts"][1].clone();
                w.artifacts =
                    json!({"total_count": 3, "artifacts": [first.clone(), first, second]});
                Ok(())
            },
            then: Then::Gap(Some(LINT), "artifacts.artifacts[].name: named twice"),
        },
        FactRow {
            fact: "an older run of the commit came first in the list",
            edit: |w, _| {
                let mut older = w.runs["workflow_runs"][0].clone();
                older["id"] = json!(RUN - 1);
                let newest = w.runs["workflow_runs"][0].clone();
                w.runs = json!({"total_count": 2, "workflow_runs": [older, newest]});
                Ok(())
            },
            then: Then::Prior(|_| {}),
        },
        FactRow {
            fact: "the run passed on its second attempt",
            edit: |w, c| {
                let second = Facts {
                    newest: 2,
                    ..facts_of(Earlier::Passed)
                };
                let record = written_record(LINT, Class::Tree, c, &second, Outcome::Success)?;
                w.runs["workflow_runs"][0]["run_attempt"] = json!(2);
                w.jobs["jobs"][0]["run_attempt"] = json!(2);
                w.artifacts["artifacts"][0]["name"] = json!("records-check-2");
                w.blobs.insert(
                    CHECK_ARCHIVE,
                    zip_of(&[(
                        "records/js-lint.json".into(),
                        record.to_json()?.into_bytes(),
                    )])?,
                );
                Ok(())
            },
            then: Then::Prior(|p| {
                p.witness.attempt = 2;
                p.witness.newest_attempt = 2;
                if let Found::Record(record) = &mut p.found {
                    record.writer = Writer::CiRun {
                        workflow: WORKFLOW.into(),
                        run_id: RUN.to_string(),
                        attempt: 2,
                    };
                }
            }),
        },
        FactRow {
            fact: "the archive is not a zip",
            edit: |w, _| {
                w.blobs.insert(CHECK_ARCHIVE, b"not a zip".to_vec());
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Unreadable(String::new()))),
        },
        FactRow {
            fact: "the job file holds a record of another job",
            edit: |w, c| {
                w.blobs.insert(
                    CHECK_ARCHIVE,
                    record_blob(c, &[("records/js-lint.json", TYPES)])?,
                );
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::NoArtifact)),
        },
        FactRow {
            fact: "the archive holds a report beside the record",
            edit: |w, c| {
                let record = written_record(
                    LINT,
                    Class::Tree,
                    c,
                    &facts_of(Earlier::Passed),
                    Outcome::Success,
                )?;
                w.blobs.insert(
                    CHECK_ARCHIVE,
                    zip_of(&[
                        (
                            "records/js-lint.json".into(),
                            record.to_json()?.into_bytes(),
                        ),
                        ("records/report".into(), b"lint report".to_vec()),
                    ])?,
                );
                Ok(())
            },
            then: Then::Prior(|_| {}),
        },
        FactRow {
            fact: "the record holds fewer paths than the request changed",
            edit: |w, c| {
                let mut record = written_record(
                    LINT,
                    Class::Tree,
                    c,
                    &facts_of(Earlier::Passed),
                    Outcome::Success,
                )?;
                record.subject.paths = vec!["src/other.txt".into()];
                w.blobs.insert(
                    CHECK_ARCHIVE,
                    zip_of(&[(
                        "records/js-lint.json".into(),
                        record.to_json()?.into_bytes(),
                    )])?,
                );
                Ok(())
            },
            then: Then::Prior(|p| {
                if let Found::Record(record) = &mut p.found {
                    record.subject.paths = vec!["src/other.txt".into()];
                }
                p.scope = vec!["src/other.txt".into()];
            }),
        },
        FactRow {
            fact: "the request base is not in the local store",
            edit: |w, _| {
                let missing = "2".repeat(40);
                w.runs["workflow_runs"][0]["pull_requests"][0]["base"]["sha"] = json!(missing);
                w.compare["base_commit"]["sha"] = json!(missing);
                w.compare["merge_base_commit"]["sha"] = json!(missing);
                Ok(())
            },
            then: Then::Both(
                None,
                "the changed files of the request cannot be read",
                |p| p.witness.scope = None,
            ),
        },
        FactRow {
            fact: "the archive download fails",
            edit: |w, _| {
                w.blobs.clear();
                Ok(())
            },
            then: Then::Gap(Some(LINT), DOWNLOAD),
        },
        FactRow {
            fact: "the job file is not a record",
            edit: |w, _| {
                w.blobs.insert(
                    CHECK_ARCHIVE,
                    zip_of(&[("records/js-lint.json".into(), b"{}".to_vec())])?,
                );
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Unreadable(String::new()))),
        },
        FactRow {
            fact: "the archive holds two records of the job",
            edit: |w, c| {
                w.blobs.insert(
                    CHECK_ARCHIVE,
                    record_blob(
                        c,
                        &[("records/js-lint.json", LINT), ("other/js-lint.json", LINT)],
                    )?,
                );
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Ambiguous)),
        },
        FactRow {
            fact: "the record entry is longer than the record limit",
            edit: |w, c| {
                let record = written_record(
                    LINT,
                    Class::Tree,
                    c,
                    &facts_of(Earlier::Passed),
                    Outcome::Success,
                )?;
                let mut text = vec![b' '; 8 * 1024 * 1024 + 1];
                text.extend(record.to_json()?.into_bytes());
                w.blobs.insert(
                    CHECK_ARCHIVE,
                    zip_of(&[("records/js-lint.json".into(), text)])?,
                );
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Unreadable(String::new()))),
        },
        FactRow {
            fact: "the job file is a link entry",
            edit: |w, c| {
                let record = written_record(
                    LINT,
                    Class::Tree,
                    c,
                    &facts_of(Earlier::Passed),
                    Outcome::Success,
                )?;
                let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
                writer.add_symlink(
                    "records/js-lint.json",
                    record.to_json()?,
                    zip::write::SimpleFileOptions::default(),
                )?;
                w.blobs.insert(CHECK_ARCHIVE, writer.finish()?.into_inner());
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::NoArtifact)),
        },
    ]
}

#[test]
fn each_reply_fact_the_adapter_reads_gives_a_named_gap_or_the_verdict_of_the_stage_rules()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-facts")?;
    let state = Arc::new(Mutex::new(World::default()));
    let fake = stand_in(Arc::clone(&state))?;
    let host = host_at(fake.address());
    let candidates = vec![commits.head.clone()];
    let spec = wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?;
    let specs = vec![spec];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    let mut wrong = Vec::new();
    let mut covered = Vec::new();
    let rows = fact_rows();
    for row in &rows {
        let mut changed = world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        (row.edit)(&mut changed, &commits)?;
        if let Ok(mut current) = state.lock() {
            *current = changed;
        }
        let gathered = gather(&ask(&commits, &candidates, &specs), &host);
        let got = words(&plan(&now, &specs, &gathered.priors));
        let mut oracle = BTreeMap::new();
        let (gap, change) = match row.then {
            Then::Gap(job, fact) => (Some((job, fact)), None),
            Then::Prior(change) => (None, Some(change)),
            Then::Both(job, fact, change) => (Some((job, fact)), Some(change)),
        };
        if let Some(change) = change {
            let mut prior = oracle_prior(&commits, LINT, Class::Tree, Earlier::Passed)?;
            change(&mut prior);
            oracle.insert(LINT.to_owned(), vec![prior]);
        }
        let want_gaps: Vec<Gap> = gap
            .into_iter()
            .map(|(job, fact)| gap_of(&commits.head, job, fact))
            .collect();
        let expected = words(&plan(&now, &specs, &oracle));
        if gathered.gaps != want_gaps {
            wrong.push(format!(
                "{}: gaps {:?}, want {want_gaps:?}",
                row.fact, gathered.gaps
            ));
        }
        if got != expected {
            wrong.push(format!("{}: got {got:?}, want {expected:?}", row.fact));
        }
        if expected.iter().any(|word| word.contains("covered")) {
            covered.push(row.fact);
        }
        let stray = strays(&state);
        if !stray.is_empty() {
            wrong.push(format!("{}: calls {stray:?}", row.fact));
        }
    }
    assert_eq!(rows.len(), 16);
    assert_eq!(
        covered,
        vec![
            "an older run of the commit came first in the list",
            "the run passed on its second attempt",
            "the archive holds a report beside the record"
        ]
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_job_the_adapter_cannot_judge_from_its_record_alone_runs() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-unread")?;
    let analyze = hard_eng::jobs::ANALYZE;
    let mut specs = Vec::new();
    for name in [analyze, "unknown-job"] {
        specs.push(wanted(
            &commits,
            &commits.head,
            name,
            Class::Tree,
            vec!["src/a.txt".into()],
        )?);
    }
    let state = Arc::new(Mutex::new(world(
        &commits,
        &[(analyze, Class::Tree)],
        Earlier::Passed,
        Shape::Whole,
        None,
    )?));
    let fake = stand_in(Arc::clone(&state))?;
    let host = host_at(fake.address());
    let candidates = vec![commits.head.clone()];
    let gathered = gather(&ask(&commits, &candidates, &specs), &host);
    assert_eq!(strays(&state), Vec::<String>::new());
    let now = now_for(&commits, &commits.head, &commits.base)?;
    assert_eq!(
        words(&plan(&now, &specs, &gathered.priors)),
        vec![
            format!("{analyze}: run record-unreadable"),
            "unknown-job: run no-prior".to_owned()
        ]
    );
    assert_eq!(
        gathered
            .gaps
            .iter()
            .map(|gap| gap.job.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("unknown-job")]
    );
    Ok(())
}

#[test]
fn a_fact_missing_from_the_local_store_runs_with_a_named_gap() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-local")?;
    let state = Arc::new(Mutex::new(world(
        &commits,
        &[(LINT, Class::Tree)],
        Earlier::Passed,
        Shape::Whole,
        None,
    )?));
    let fake = stand_in(Arc::clone(&state))?;
    let host = host_at(fake.address());
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    let candidates = vec![commits.head.clone()];
    let absent_pin = Ask {
        tool_lock: "absent.lock.json",
        ..ask(&commits, &candidates, &specs)
    };
    let gathered = gather(&absent_pin, &host);
    assert_eq!(
        words(&plan(&now, &specs, &gathered.priors)),
        vec![format!("{LINT}: run inputs-unknown")]
    );
    assert_eq!(
        gathered.gaps,
        vec![gap_of(
            &commits.head,
            Some(LINT),
            "the definition or tool pin of the run tree cannot be read"
        )]
    );
    let missing = "1".repeat(40);
    if let Ok(mut current) = state.lock() {
        current.runs["workflow_runs"][0]["head_sha"] = json!(missing);
        current.runs["workflow_runs"][0]["pull_requests"][0]["head"]["sha"] = json!(missing);
        current.runs["workflow_runs"][0]["head_commit"]["id"] = json!(missing);
    }
    let candidates = vec![missing.clone()];
    let gathered = gather(&ask(&commits, &candidates, &specs), &host);
    assert_eq!(
        words(&plan(&now, &specs, &gathered.priors)),
        vec![format!("{LINT}: run no-prior")]
    );
    assert_eq!(
        gathered.gaps,
        vec![gap_of(&missing, None, "the run commit is not local")]
    );
    assert_eq!(strays(&state), Vec::<String>::new());
    Ok(())
}

const SELF: &str = "";

const NOT_A_SUBJECT_OR_STATE_FIELD: [(&str, &str); 2] = [
    (
        "runs.workflow_runs[].pull_requests[].number",
        "it names the request, but no query of this path asks for a request number; the request is matched by its head, base and repositories",
    ),
    (
        "runs.workflow_runs[].pull_requests[].head.ref",
        "the head branch name is free text; the head commit and the head repository are checked",
    ),
];

struct Values {
    base: String,
    other_base: String,
    other_tree: String,
}

struct FieldRow {
    path: &'static str,
    other: fn(&Values) -> Value,
    gap: &'static str,
    empty: Option<&'static str>,
}

fn row(path: &'static str, other: fn(&Values) -> Value, gap: &'static str) -> FieldRow {
    FieldRow {
        path,
        other,
        gap,
        empty: None,
    }
}

fn field_rows() -> Vec<FieldRow> {
    vec![
        row("runs.total_count", |_| json!(2), RUNS_UNREAD),
        row("runs.workflow_runs", |_| json!([]), RUNS_UNREAD),
        row(
            "runs.workflow_runs[].id",
            |_| json!(RUN + 1),
            "jobs.jobs[].run_id",
        ),
        row(
            "runs.workflow_runs[].path",
            |_| json!(".github/workflows/other.yml"),
            NO_RUN,
        ),
        row("runs.workflow_runs[].head_sha", |v| json!(v.base), SELF),
        row("runs.workflow_runs[].event", |_| json!("push"), NO_RUN),
        row(
            "runs.workflow_runs[].run_attempt",
            |_| json!(2),
            "jobs.jobs[].run_attempt",
        ),
        row(
            "runs.workflow_runs[].status",
            |_| json!("in_progress"),
            SELF,
        ),
        row(
            "runs.workflow_runs[].conclusion",
            |_| json!("failure"),
            SELF,
        ),
        row(
            "runs.workflow_runs[].head_repository",
            |_| json!({}),
            RUNS_UNREAD,
        ),
        row(
            "runs.workflow_runs[].head_repository.full_name",
            |_| json!("someone/name"),
            SELF,
        ),
        row(
            "runs.workflow_runs[].head_commit",
            |_| json!({}),
            RUNS_UNREAD,
        ),
        row(
            "runs.workflow_runs[].head_commit.id",
            |v| json!(v.base),
            SELF,
        ),
        row(
            "runs.workflow_runs[].head_commit.tree_id",
            |v| json!(v.other_tree),
            SELF,
        ),
        row("runs.workflow_runs[].pull_requests", |_| json!([]), SELF),
        row(
            "runs.workflow_runs[].pull_requests[].head",
            |_| json!({}),
            RUNS_UNREAD,
        ),
        row(
            "runs.workflow_runs[].pull_requests[].head.sha",
            |v| json!(v.base),
            SELF,
        ),
        row(
            "runs.workflow_runs[].pull_requests[].head.repo",
            |_| json!({}),
            "runs.workflow_runs[].pull_requests[].head.repo.id",
        ),
        row(
            "runs.workflow_runs[].pull_requests[].head.repo.id",
            |_| json!(2),
            SELF,
        ),
        row(
            "runs.workflow_runs[].pull_requests[].base",
            |_| json!({}),
            RUNS_UNREAD,
        ),
        row(
            "runs.workflow_runs[].pull_requests[].base.ref",
            |_| json!("feature"),
            SELF,
        ),
        FieldRow {
            path: "runs.workflow_runs[].pull_requests[].base.sha",
            other: |v| json!(v.other_base),
            gap: "compare.base_commit.sha",
            empty: Some(SELF),
        },
        row(
            "runs.workflow_runs[].pull_requests[].base.repo",
            |_| json!({}),
            "runs.workflow_runs[].pull_requests[].base.repo.id",
        ),
        row(
            "runs.workflow_runs[].pull_requests[].base.repo.id",
            |_| json!(2),
            SELF,
        ),
        row(
            "runs.workflow_runs[].repository",
            |_| json!({}),
            "runs.workflow_runs[].repository.full_name",
        ),
        row(
            "runs.workflow_runs[].repository.id",
            |_| json!(2),
            "runs.workflow_runs[].pull_requests[].head.repo.id",
        ),
        row(
            "runs.workflow_runs[].repository.full_name",
            |_| json!("someone/name"),
            SELF,
        ),
        row("jobs.total_count", |_| json!(3), JOBS_UNREAD),
        row("jobs.jobs", |_| json!([]), JOBS_UNREAD),
        row("jobs.jobs[].name", |_| json!("other"), SELF),
        row("jobs.jobs[].head_sha", |v| json!(v.base), SELF),
        row("jobs.jobs[].run_attempt", |_| json!(2), SELF),
        row("jobs.jobs[].status", |_| json!("in_progress"), SELF),
        row("jobs.jobs[].conclusion", |_| json!("failure"), SELF),
        row("jobs.jobs[].steps", |_| json!([]), SELF),
        row("jobs.jobs[].steps[].status", |_| json!("in_progress"), SELF),
        row("jobs.jobs[].steps[].conclusion", |_| json!("skipped"), SELF),
        row("jobs.jobs[].run_id", |_| json!(RUN - 1), SELF),
        row("compare.base_commit", |_| json!({}), COMPARE_UNREAD),
        row("compare.base_commit.sha", |v| json!(v.other_base), SELF),
        row("compare.merge_base_commit", |_| json!({}), COMPARE_UNREAD),
        row(
            "compare.merge_base_commit.sha",
            |v| json!(v.other_base),
            SELF,
        ),
        row("compare.status", |_| json!("diverged"), SELF),
        row("artifacts.total_count", |_| json!(3), ARTIFACTS_UNREAD),
        row("artifacts.artifacts", |_| json!([]), ARTIFACTS_UNREAD),
        row("artifacts.artifacts[].id", |_| json!(99), DOWNLOAD),
        row(
            "artifacts.artifacts[].name",
            |_| json!("records-check-2"),
            SELF,
        ),
        row("artifacts.artifacts[].expired", |_| json!(true), SELF),
        row(
            "artifacts.artifacts[].workflow_run",
            |_| json!({}),
            ARTIFACTS_UNREAD,
        ),
        row(
            "artifacts.artifacts[].workflow_run.id",
            |_| json!(RUN + 1),
            SELF,
        ),
        row(
            "artifacts.artifacts[].workflow_run.head_sha",
            |v| json!(v.base),
            SELF,
        ),
        row(
            "artifacts.artifacts[].workflow_run.repository_id",
            |_| json!(2),
            SELF,
        ),
        row(
            "artifacts.artifacts[].workflow_run.head_repository_id",
            |_| json!(2),
            SELF,
        ),
    ]
}

struct Declared {
    path: String,
    optional: bool,
    string: bool,
}

fn struct_fields(source: &str) -> BTreeMap<String, Vec<(String, String)>> {
    let mut found = BTreeMap::new();
    let mut current: Option<String> = None;
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut rename: Option<String> = None;
    for line in source.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix("pub struct ")
            .or_else(|| line.strip_prefix("struct "))
            .and_then(|rest| rest.strip_suffix(" {"))
        {
            current = Some(name.to_owned());
            fields = Vec::new();
            continue;
        }
        let Some(name) = &current else {
            continue;
        };
        if line == "}" {
            found.insert(name.clone(), std::mem::take(&mut fields));
            current = None;
            continue;
        }
        if let Some(json_name) = line
            .strip_prefix("#[serde(rename = \"")
            .and_then(|rest| rest.strip_suffix("\")]"))
        {
            rename = Some(json_name.to_owned());
            continue;
        }
        let field = line.strip_prefix("pub ").unwrap_or(line);
        if let Some((key, kind)) = field
            .strip_suffix(',')
            .and_then(|rest| rest.split_once(": "))
        {
            let key = rename.take().unwrap_or_else(|| key.to_owned());
            fields.push((key, kind.to_owned()));
        }
    }
    found
}

fn walk(
    structs: &BTreeMap<String, Vec<(String, String)>>,
    kind: &str,
    prefix: &str,
    out: &mut Vec<Declared>,
) {
    for (key, text) in structs.get(kind).into_iter().flatten() {
        let inner = text
            .trim_start_matches("Option<")
            .trim_start_matches("Vec<")
            .trim_end_matches('>');
        let path = format!("{prefix}.{key}");
        out.push(Declared {
            path: path.clone(),
            optional: text.starts_with("Option<"),
            string: inner == "String",
        });
        if structs.contains_key(inner) {
            let list = if text.contains("Vec<") { "[]" } else { "" };
            walk(structs, inner, &format!("{path}{list}"), out);
        }
    }
}

fn declared_fields() -> Vec<Declared> {
    let structs = struct_fields(include_str!("../src/host.rs"));
    let mut out = Vec::new();
    for (root, kind) in [
        ("runs", "Runs"),
        ("jobs", "Jobs"),
        ("compare", "Compared"),
        ("artifacts", "Artifacts"),
    ] {
        walk(&structs, kind, root, &mut out);
    }
    out
}

fn unread_of(path: &str) -> &'static str {
    match path.split('.').next() {
        Some("runs") => RUNS_UNREAD,
        Some("jobs") => JOBS_UNREAD,
        Some("compare") => COMPARE_UNREAD,
        _ => ARTIFACTS_UNREAD,
    }
}

fn job_of(gap: &str) -> Option<&'static str> {
    (gap.starts_with("jobs.jobs[]") || gap.starts_with("artifacts.artifacts[]") || gap == DOWNLOAD)
        .then_some(LINT)
}

fn change_at(world: &mut World, path: &str, value: Option<Value>) -> Result<(), Box<dyn Error>> {
    let (root, rest) = path.split_once('.').ok_or("a path has a root")?;
    let mut node = match root {
        "runs" => &mut world.runs,
        "jobs" => &mut world.jobs,
        "compare" => &mut world.compare,
        "artifacts" => &mut world.artifacts,
        _ => return Err(format!("{path}: unknown root").into()),
    };
    let parts: Vec<&str> = rest.split('.').collect();
    let (last, between) = parts.split_last().ok_or("a path has a field")?;
    for part in between {
        let (key, list) = match part.strip_suffix("[]") {
            Some(key) => (key, true),
            None => (*part, false),
        };
        node = node
            .get_mut(key)
            .ok_or_else(|| format!("{path}: no {key}"))?;
        if list {
            node = node
                .get_mut(0)
                .ok_or_else(|| format!("{path}: {key} is empty"))?;
        }
    }
    let object = node
        .as_object_mut()
        .ok_or_else(|| format!("{path}: not an object"))?;
    match value {
        Some(value) => object.insert((*last).to_owned(), value),
        None => object.remove(*last),
    };
    Ok(())
}

#[test]
fn every_reply_field_world_ends_in_run_with_the_gap_of_its_field() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-fields")?;
    let values = Values {
        base: commits.base.clone(),
        other_base: commits.other_base.clone(),
        other_tree: tree(&commits, &commits.other_tree)?,
    };
    let declared: BTreeMap<String, Declared> = declared_fields()
        .into_iter()
        .map(|field| (field.path.clone(), field))
        .collect();
    let state = Arc::new(Mutex::new(World::default()));
    let fake = stand_in(Arc::clone(&state))?;
    let host = host_at(fake.address());
    let candidates = vec![commits.head.clone()];
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    let good = || {
        world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )
    };
    if let Ok(mut current) = state.lock() {
        *current = good()?;
    }
    let gathered = gather(&ask(&commits, &candidates, &specs), &host);
    assert_eq!(
        (words(&plan(&now, &specs, &gathered.priors)), gathered.gaps),
        (
            vec![format!("{LINT}: covered by {RUN} attempt 1")],
            Vec::new()
        )
    );
    assert_eq!(strays(&state), Vec::<String>::new());
    let run_verdict = words(&plan(&now, &specs, &BTreeMap::new()));
    let mut worlds = 0;
    let mut wrong = Vec::new();
    let rows = field_rows();
    for row in &rows {
        let Some(field) = declared.get(row.path) else {
            wrong.push(format!("{}: src/host.rs reads no such field", row.path));
            continue;
        };
        let own = if row.gap == SELF { row.path } else { row.gap };
        let missing = if field.optional {
            row.path
        } else {
            unread_of(row.path)
        };
        let mut cases = vec![
            ("another value", Some((row.other)(&values)), own),
            ("absent", None, missing),
            ("null", Some(Value::Null), missing),
        ];
        if field.string {
            let empty = match row.empty {
                Some(SELF) => row.path,
                Some(gap) => gap,
                None => own,
            };
            cases.push(("empty", Some(json!("")), empty));
        }
        for (case, value, gap) in cases {
            worlds += 1;
            let mut changed = good()?;
            change_at(&mut changed, row.path, value)?;
            if let Ok(mut current) = state.lock() {
                *current = changed;
            }
            let gathered = gather(&ask(&commits, &candidates, &specs), &host);
            let got = words(&plan(&now, &specs, &gathered.priors));
            let want_gaps = vec![gap_of(&commits.head, job_of(gap), gap)];
            if got != run_verdict || gathered.gaps != want_gaps {
                wrong.push(format!(
                    "{} {case}: got {got:?} {:?}, want {run_verdict:?} {want_gaps:?}",
                    row.path, gathered.gaps
                ));
            }
            let stray = strays(&state);
            if !stray.is_empty() {
                wrong.push(format!("{} {case}: calls {stray:?}", row.path));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
    assert_eq!((rows.len(), worlds), (53, 182));
    Ok(())
}

#[test]
fn every_reply_field_that_host_reads_for_this_path_has_a_row_or_a_reason() {
    let declared: Vec<String> = declared_fields()
        .into_iter()
        .map(|field| field.path)
        .collect();
    let mut listed: Vec<String> = field_rows().iter().map(|row| row.path.to_owned()).collect();
    for (path, reason) in NOT_A_SUBJECT_OR_STATE_FIELD {
        assert!(!reason.is_empty(), "{path}");
        listed.push(path.to_owned());
    }
    let mut declared_sorted = declared.clone();
    declared_sorted.sort();
    let mut listed_sorted = listed.clone();
    listed_sorted.sort();
    listed_sorted.dedup();
    assert_eq!(listed_sorted.len(), listed.len(), "a field is listed twice");
    assert_eq!(declared_sorted, listed_sorted);
    assert_eq!(declared.len(), 55);
    let methods: Vec<&str> = include_str!("../src/host.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub fn "))
        .filter_map(|rest| rest.split('(').next())
        .collect();
    assert_eq!(
        methods,
        vec![
            "is_repo_name",
            "api_address",
            "new",
            "pull",
            "runs",
            "jobs",
            "artifacts",
            "compare",
            "download"
        ],
        "a new host call needs its reply type among the roots of the field table"
    );
}

#[test]
fn a_request_base_shaped_like_a_path_reaches_no_host_call() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-path-base")?;
    let mut changed = world(
        &commits,
        &[(LINT, Class::Tree)],
        Earlier::Passed,
        Shape::Whole,
        None,
    )?;
    change_at(
        &mut changed,
        "runs.workflow_runs[].pull_requests[].base.sha",
        Some(json!("../../../../user#")),
    )?;
    let state = Arc::new(Mutex::new(changed));
    let fake = stand_in(Arc::clone(&state))?;
    let host = host_at(fake.address());
    let candidates = vec![commits.head.clone()];
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let gathered = gather(&ask(&commits, &candidates, &specs), &host);
    let now = now_for(&commits, &commits.head, &commits.base)?;
    assert_eq!(
        (words(&plan(&now, &specs, &gathered.priors)), gathered.gaps),
        (
            vec![format!("{LINT}: run no-prior")],
            vec![gap_of(
                &commits.head,
                None,
                "runs.workflow_runs[].pull_requests[].base.sha"
            )]
        )
    );
    let seen: Vec<String> = fake.targets().into_iter().map(|call| call.target).collect();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert!(
        seen.iter()
            .all(|target| !target.contains("user") && !target.contains("..")),
        "{seen:?}"
    );
    let path_shaped = vec!["../../../../user#".to_owned()];
    let gathered = gather(&ask(&commits, &path_shaped, &specs), &host);
    assert_eq!(
        gathered.gaps,
        vec![gap_of(
            "../../../../user#",
            None,
            "the candidate is not a commit id"
        )]
    );
    assert_eq!(fake.targets().len(), 1);
    Ok(())
}

#[test]
fn a_failed_host_job_beside_a_passed_one_gets_no_download_and_no_witness()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-mixed")?;
    let mut changed = world(
        &commits,
        &[(LINT, Class::Tree), (TEST, Class::Tree)],
        Earlier::Passed,
        Shape::Whole,
        None,
    )?;
    change_at(
        &mut changed,
        "jobs.jobs[].conclusion",
        Some(json!("failure")),
    )?;
    let state = Arc::new(Mutex::new(changed));
    let fake = stand_in(Arc::clone(&state))?;
    let host = host_at(fake.address());
    let candidates = vec![commits.head.clone()];
    let specs = [LINT, TEST]
        .into_iter()
        .map(|name| {
            wanted(
                &commits,
                &commits.head,
                name,
                Class::Tree,
                vec!["src/a.txt".into()],
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let gathered = gather(&ask(&commits, &candidates, &specs), &host);
    let now = now_for(&commits, &commits.head, &commits.base)?;
    assert_eq!(
        (words(&plan(&now, &specs, &gathered.priors)), gathered.gaps),
        (
            vec![
                format!("{LINT}: run no-prior"),
                format!("{TEST}: covered by {RUN} attempt 1")
            ],
            vec![gap_of(&commits.head, Some(LINT), "jobs.jobs[].conclusion")]
        )
    );
    let seen: Vec<String> = fake.targets().into_iter().map(|call| call.target).collect();
    assert_eq!(seen.len(), 6, "{seen:?}");
    assert!(
        seen.iter()
            .all(|target| !target.contains(&format!("/artifacts/{CHECK_ARCHIVE}/"))),
        "{seen:?}"
    );
    assert_eq!(strays(&state), Vec::<String>::new());
    Ok(())
}

#[test]
fn a_host_job_that_cannot_give_a_witness_starts_no_comparison_or_artifact_call()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-no-download")?;
    let cases: [(&str, Edit, &str); 4] = [
        (
            "absent",
            |w, _| {
                let verify = w.jobs["jobs"][1].clone();
                w.jobs = json!({"total_count": 1, "jobs": [verify]});
                Ok(())
            },
            "jobs.jobs[].name",
        ),
        (
            "doubled",
            |w, _| {
                let check = w.jobs["jobs"][0].clone();
                let verify = w.jobs["jobs"][1].clone();
                w.jobs = json!({"total_count": 3, "jobs": [check.clone(), check, verify]});
                Ok(())
            },
            "jobs.jobs[].name: named twice",
        ),
        (
            "not finished",
            |w, _| {
                w.jobs["jobs"][0]["status"] = json!("in_progress");
                Ok(())
            },
            "jobs.jobs[].status",
        ),
        (
            "failed",
            |w, _| {
                w.jobs["jobs"][0]["conclusion"] = json!("failure");
                Ok(())
            },
            "jobs.jobs[].conclusion",
        ),
    ];
    let candidates = vec![commits.head.clone()];
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    for (case, edit, gap) in cases {
        let mut changed = world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        edit(&mut changed, &commits)?;
        let state = Arc::new(Mutex::new(changed));
        let fake = stand_in(Arc::clone(&state))?;
        let host = host_at(fake.address());
        let gathered = gather(&ask(&commits, &candidates, &specs), &host);
        assert_eq!(
            (words(&plan(&now, &specs, &gathered.priors)), gathered.gaps),
            (
                vec![format!("{LINT}: run no-prior")],
                vec![gap_of(&commits.head, Some(LINT), gap)]
            ),
            "{case}"
        );
        let seen: Vec<String> = fake.targets().into_iter().map(|call| call.target).collect();
        assert_eq!(seen.len(), 2, "{case}: {seen:?}");
        assert!(
            seen.iter()
                .all(|target| !target.contains("/compare/") && !target.contains("artifacts")),
            "{case}: {seen:?}"
        );
        assert_eq!(strays(&state), Vec::<String>::new(), "{case}");
    }
    Ok(())
}

#[test]
fn a_folder_is_not_a_definition_or_tool_pin_file() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-folder")?;
    let head_tree = tree(&commits, &commits.head)?;
    let spec = |workflow: &str, lock: &str| {
        job_spec(
            &commits.root,
            &head_tree,
            workflow,
            lock,
            LINT,
            Class::Tree,
            Vec::new(),
        )
    };
    assert!(spec(WORKFLOW, TOOL_LOCK).is_ok());
    assert!(spec(".github/workflows", TOOL_LOCK).is_err());
    assert!(spec(WORKFLOW, "src").is_err());
    Ok(())
}
