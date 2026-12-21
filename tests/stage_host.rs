mod fake_host;
mod scratch;

use fake_host::{Fake, Reply, serve};
use hard_eng::decision::Found;
use hard_eng::host::Host;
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
                        "pull_requests": [{
                            "number": 3,
                            "head": {"ref": "task", "sha": "head-1"},
                            "base": {"ref": "main", "sha": "base-1"}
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
                        "name": "check", "head_sha": "head-1", "run_attempt": 1,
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
    assert_eq!(host.merge_base(REPO, "base-1", "head-1")?, "base-1");
    assert!(host.merge_base(REPO, "base-2", "head-1").is_err());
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
    blob: Vec<u8>,
    no_blob: bool,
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
        "head_commit": {"id": commits.head, "tree_id": head_tree},
        "pull_requests": [{
            "number": 3,
            "head": {"ref": "task", "sha": commits.head},
            "base": {"ref": BASE_BRANCH, "sha": commits.base}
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
    let mut files = Vec::new();
    if let Some(result) = written_override.or(facts.written) {
        for (job, class) in jobs {
            let record = written_record(job, *class, commits, &facts, result)?;
            files.push((
                format!("records/{job}.json"),
                record.to_json()?.into_bytes(),
            ));
        }
    }
    let artifacts = json!({
        "total_count": 2,
        "artifacts": [
            {"id": 9, "name": format!("records-check-{}", facts.newest), "expired": false,
             "workflow_run": {"id": RUN, "head_sha": commits.head}},
            {"id": 10, "name": format!("records-verify-{}", facts.newest), "expired": false,
             "workflow_run": {"id": RUN, "head_sha": commits.head}}
        ]
    });
    Ok(World {
        runs,
        jobs: jobs_reply,
        compare: json!({
            "status": "ahead", "ahead_by": 1, "behind_by": 0, "total_commits": 1,
            "merge_base_commit": {"sha": commits.base}, "commits": []
        }),
        artifacts,
        blob: zip_of(&files)?,
        no_blob: false,
    })
}

fn stand_in(state: Arc<Mutex<World>>) -> Result<Fake, Box<dyn Error>> {
    Ok(serve(move |seen, port| {
        let Ok(world) = state.lock() else {
            return Reply::missing();
        };
        let path = seen.target.split('?').next().unwrap_or("");
        let Some(rest) = path.strip_prefix("/repos/owner/name") else {
            return if path.starts_with("/blob/") && !world.no_blob {
                Reply::bytes(world.blob.clone())
            } else {
                Reply::missing()
            };
        };
        if rest == "/actions/runs" {
            return Reply::json(&world.runs);
        }
        let run = &world.runs["workflow_runs"][0];
        let newest = run["run_attempt"].as_u64().unwrap_or(0);
        if rest == format!("/actions/runs/{RUN}/attempts/{newest}/jobs") {
            return Reply::json(&world.jobs);
        }
        let base = run["pull_requests"][0]["base"]["sha"]
            .as_str()
            .unwrap_or("");
        let head = run["head_sha"].as_str().unwrap_or("");
        if rest == format!("/compare/{base}...{head}") {
            return Reply::json(&world.compare);
        }
        if rest == format!("/actions/runs/{RUN}/artifacts") {
            return Reply::json(&world.artifacts);
        }
        if let Some(id) = rest
            .strip_prefix("/actions/artifacts/")
            .and_then(|tail| tail.strip_suffix("/zip"))
        {
            return Reply::redirect(format!("http://127.0.0.1:{port}/blob/{id}"));
        }
        Reply::missing()
    })?)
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
) -> Result<Vec<String>, Box<dyn Error>> {
    let state = Arc::new(Mutex::new(world_now));
    let fake = stand_in(state)?;
    let host = host_at(fake.address());
    let candidates = vec![commits.head.clone()];
    let specs = vec![spec.clone()];
    let gathered = gather(&ask(commits, &candidates, &specs), &host);
    Ok(words(&plan(now, &specs, &gathered.priors)))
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
            vec![format!("{LINT}: covered by {RUN} attempt 1")],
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
            vec![format!("{LINT}: run {reason}")],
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
            vec![format!("{LINT}: run not-success")],
            "{earlier:?}"
        );
    }
    Ok(())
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
                    if shape == Shape::Whole {
                        oracle.insert(
                            LINT.to_owned(),
                            vec![oracle_prior(&commits, LINT, class, earlier)?],
                        );
                    }
                    let expected = words(&plan(&now, &specs, &oracle));
                    let want_gaps = match shape {
                        Shape::Whole => Vec::new(),
                        Shape::MissingRun | Shape::AnotherWorkflow => vec![gap_of(
                            &commits.head,
                            None,
                            "no request run of the workflow names this commit",
                        )],
                        Shape::MissingJob => {
                            vec![gap_of(&commits.head, Some(LINT), "the host job is missing")]
                        }
                        Shape::CutList => vec![gap_of(
                            &commits.head,
                            None,
                            "the job list is missing or cut short",
                        )],
                        Shape::AnotherRepository => vec![gap_of(
                            &commits.head,
                            None,
                            "the run head is in another repository",
                        )],
                    };
                    if gathered.gaps != want_gaps {
                        wrong.push(format!(
                            "{class:?} {earlier:?} {input:?} {shape:?}: gaps {:?}, want {want_gaps:?}",
                            gathered.gaps
                        ));
                    }
                    if got != expected {
                        wrong.push(format!("{class:?} {earlier:?} {input:?} {shape:?}: got {got:?}, want {expected:?}"));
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
        "run not-success",
        "run no-work",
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
        let fake = stand_in(state)?;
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
        vec![6, 8, 8, 9]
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
            fact: "the run list is cut short",
            edit: |w, _| {
                w.runs["total_count"] = json!(2);
                Ok(())
            },
            then: Then::Gap(None, "the run list is missing or cut short"),
        },
        FactRow {
            fact: "the run names another commit",
            edit: |w, c| {
                w.runs["workflow_runs"][0]["head_sha"] = json!(c.base);
                Ok(())
            },
            then: Then::Gap(None, "the run names another commit"),
        },
        FactRow {
            fact: "the run is a push run",
            edit: |w, _| {
                w.runs["workflow_runs"][0]["event"] = json!("push");
                Ok(())
            },
            then: Then::Gap(None, "no request run of the workflow names this commit"),
        },
        FactRow {
            fact: "the run is not complete",
            edit: |w, _| {
                w.runs["workflow_runs"][0]["status"] = json!("in_progress");
                Ok(())
            },
            then: Then::Gap(None, "the run is not complete"),
        },
        FactRow {
            fact: "the run names no request",
            edit: |w, _| {
                w.runs["workflow_runs"][0]["pull_requests"] = Value::Null;
                Ok(())
            },
            then: Then::Gap(None, "the run names no single request"),
        },
        FactRow {
            fact: "the run names two requests",
            edit: |w, _| {
                let pull = w.runs["workflow_runs"][0]["pull_requests"][0].clone();
                w.runs["workflow_runs"][0]["pull_requests"] = json!([pull.clone(), pull]);
                Ok(())
            },
            then: Then::Gap(None, "the run names no single request"),
        },
        FactRow {
            fact: "the request head is another commit",
            edit: |w, c| {
                w.runs["workflow_runs"][0]["pull_requests"][0]["head"]["sha"] = json!(c.base);
                Ok(())
            },
            then: Then::Gap(None, "the request head is another commit"),
        },
        FactRow {
            fact: "the request targets another branch",
            edit: |w, _| {
                w.runs["workflow_runs"][0]["pull_requests"][0]["base"]["ref"] = json!("feature");
                Ok(())
            },
            then: Then::Gap(None, "the request targets another branch"),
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
            fact: "the run names no tree",
            edit: |w, _| {
                w.runs["workflow_runs"][0]["head_commit"] = Value::Null;
                Ok(())
            },
            then: Then::Gap(None, "the run names no tree"),
        },
        FactRow {
            fact: "the run tree is not the tree of its commit",
            edit: |w, c| {
                w.runs["workflow_runs"][0]["head_commit"]["tree_id"] =
                    json!(tree(c, &c.other_tree)?);
                Ok(())
            },
            then: Then::Gap(None, "the run tree is not the tree of its commit"),
        },
        FactRow {
            fact: "the host job is named twice",
            edit: |w, _| {
                let check = w.jobs["jobs"][0].clone();
                w.jobs = json!({"total_count": 3, "jobs": [check.clone(), check, w.jobs["jobs"][1].clone()]});
                Ok(())
            },
            then: Then::Gap(Some(LINT), "the host job is named twice"),
        },
        FactRow {
            fact: "the host job names another commit",
            edit: |w, c| {
                w.jobs["jobs"][0]["head_sha"] = json!(c.base);
                Ok(())
            },
            then: Then::Gap(Some(LINT), "the host job names another commit"),
        },
        FactRow {
            fact: "the host job names no attempt",
            edit: |w, _| {
                if let Some(job) = w.jobs["jobs"][0].as_object_mut() {
                    job.remove("run_attempt");
                }
                Ok(())
            },
            then: Then::Gap(Some(LINT), "the host job names no attempt"),
        },
        FactRow {
            fact: "the host job ran an older attempt than the run",
            edit: |w, _| {
                w.runs["workflow_runs"][0]["run_attempt"] = json!(2);
                Ok(())
            },
            then: Then::Prior(|p| {
                p.witness.newest_attempt = 2;
                no_record(p, Found::NoArtifact);
            }),
        },
        FactRow {
            fact: "the host job has no conclusion",
            edit: |w, _| {
                w.jobs["jobs"][0]["conclusion"] = Value::Null;
                Ok(())
            },
            then: Then::Gap(Some(LINT), "the host job has no known conclusion"),
        },
        FactRow {
            fact: "the host job has an unknown conclusion",
            edit: |w, _| {
                w.jobs["jobs"][0]["conclusion"] = json!("stale");
                Ok(())
            },
            then: Then::Gap(Some(LINT), "the host job has no known conclusion"),
        },
        FactRow {
            fact: "the host job timed out",
            edit: |w, _| {
                w.jobs["jobs"][0]["conclusion"] = json!("timed_out");
                Ok(())
            },
            then: Then::Prior(|p| p.witness.job_conclusion = Outcome::Failure),
        },
        FactRow {
            fact: "the host job waits for an action",
            edit: |w, _| {
                w.jobs["jobs"][0]["conclusion"] = json!("action_required");
                Ok(())
            },
            then: Then::Prior(|p| p.witness.job_conclusion = Outcome::Failure),
        },
        FactRow {
            fact: "the host job is neutral",
            edit: |w, _| {
                w.jobs["jobs"][0]["conclusion"] = json!("neutral");
                Ok(())
            },
            then: Then::Prior(|p| p.witness.job_conclusion = Outcome::Neutral),
        },
        FactRow {
            fact: "the host job lists no steps",
            edit: |w, _| {
                if let Some(job) = w.jobs["jobs"][0].as_object_mut() {
                    job.remove("steps");
                }
                Ok(())
            },
            then: Then::Gap(Some(LINT), "the host job lists no steps"),
        },
        FactRow {
            fact: "the host job has an empty step list",
            edit: |w, _| {
                w.jobs["jobs"][0]["steps"] = json!([]);
                Ok(())
            },
            then: Then::Prior(|p| p.witness.ran_steps = false),
        },
        FactRow {
            fact: "a step is still in progress",
            edit: |w, _| {
                w.jobs["jobs"][0]["steps"][1]["status"] = json!("in_progress");
                Ok(())
            },
            then: Then::Prior(|p| p.witness.ran_steps = false),
        },
        FactRow {
            fact: "a step has no conclusion",
            edit: |w, _| {
                w.jobs["jobs"][0]["steps"][1]["conclusion"] = Value::Null;
                Ok(())
            },
            then: Then::Prior(|p| p.witness.ran_steps = false),
        },
        FactRow {
            fact: "the merge base is another commit",
            edit: |w, c| {
                w.compare["merge_base_commit"]["sha"] = json!(c.other_base);
                Ok(())
            },
            then: Then::Prior(|p| p.witness.head_holds_base = false),
        },
        FactRow {
            fact: "the compare reply names no merge base",
            edit: |w, _| {
                if let Some(compare) = w.compare.as_object_mut() {
                    compare.remove("merge_base_commit");
                }
                Ok(())
            },
            then: Then::Gap(None, "the merge base is missing"),
        },
        FactRow {
            fact: "the artifact list is cut short",
            edit: |w, _| {
                w.artifacts["total_count"] = json!(3);
                Ok(())
            },
            then: Then::Gap(None, "the artifact list is missing or cut short"),
        },
        FactRow {
            fact: "the record artifact is expired",
            edit: |w, _| {
                w.artifacts["artifacts"][0]["expired"] = json!(true);
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Expired)),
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
            then: Then::Prior(|p| no_record(p, Found::Ambiguous)),
        },
        FactRow {
            fact: "the record artifact belongs to another run",
            edit: |w, _| {
                w.artifacts["artifacts"][0]["workflow_run"]["id"] = json!(RUN + 1);
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Unreadable(String::new()))),
        },
        FactRow {
            fact: "the record artifact names another commit",
            edit: |w, c| {
                w.artifacts["artifacts"][0]["workflow_run"]["head_sha"] = json!(c.base);
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Unreadable(String::new()))),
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
                w.blob = zip_of(&[(
                    "records/js-lint.json".into(),
                    record.to_json()?.into_bytes(),
                )])?;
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
            fact: "the record artifact names another attempt",
            edit: |w, _| {
                w.artifacts["artifacts"][0]["name"] = json!("records-check-2");
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::NoArtifact)),
        },
        FactRow {
            fact: "the archive is not a zip",
            edit: |w, _| {
                w.blob = b"not a zip".to_vec();
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Unreadable(String::new()))),
        },
        FactRow {
            fact: "the job file holds a record of another job",
            edit: |w, c| {
                w.blob = record_blob(c, &[("records/js-lint.json", TYPES)])?;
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
                w.blob = zip_of(&[
                    (
                        "records/js-lint.json".into(),
                        record.to_json()?.into_bytes(),
                    ),
                    ("records/report".into(), b"lint report".to_vec()),
                ])?;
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
                w.blob = zip_of(&[(
                    "records/js-lint.json".into(),
                    record.to_json()?.into_bytes(),
                )])?;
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
                w.no_blob = true;
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Unreadable(String::new()))),
        },
        FactRow {
            fact: "the job file is not a record",
            edit: |w, _| {
                w.blob = zip_of(&[("records/js-lint.json".into(), b"{}".to_vec())])?;
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Unreadable(String::new()))),
        },
        FactRow {
            fact: "the archive holds two records of the job",
            edit: |w, c| {
                w.blob = record_blob(
                    c,
                    &[("records/js-lint.json", LINT), ("other/js-lint.json", LINT)],
                )?;
                Ok(())
            },
            then: Then::Prior(|p| no_record(p, Found::Ambiguous)),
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
    }
    assert_eq!(rows.len(), 42);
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
    let fake = stand_in(state)?;
    let host = host_at(fake.address());
    let candidates = vec![commits.head.clone()];
    let gathered = gather(&ask(&commits, &candidates, &specs), &host);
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
    Ok(())
}
