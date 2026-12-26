mod archives;
mod fake_host;
mod own;
mod scratch;
mod sealed;

use fake_host::{Fake, Reply, serve};
use hard_eng::decision::Found;
use hard_eng::host::{EndRepo, Host, RunRepository};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use hard_eng::stage::{Class, JobSpec, Now, Prior, Stage, Verdict, Witness, identity, plan};
use hard_eng::stage_host::{Ask, Gap, Gathered, gather, job_spec};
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
const PUSHED: &str = "5555555555555555555555555555555555555555";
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
    let out = sealed::own_git(dir)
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

#[test]
fn the_git_of_these_tests_does_not_read_the_home_settings_of_the_machine()
-> Result<(), Box<dyn Error>> {
    let test = "the_git_of_these_tests_does_not_read_the_home_settings_of_the_machine";
    let dir = scratch::scratch(&format!("stage-host-sealed-{}", std::process::id()))?;
    if std::env::var("SEALED_TEST").is_ok_and(|own| own == test) {
        git(&dir, &["init", "-q"])?;
        assert_ne!(git(&dir, &["symbolic-ref", "--short", "HEAD"])?, "hostile");
        return Ok(());
    }
    let home = dir.join("home");
    std::fs::create_dir_all(&home)?;
    std::fs::write(
        home.join(".gitconfig"),
        "[init]\n\tdefaultBranch = hostile\n",
    )?;
    let done = std::process::Command::new(std::env::current_exe()?)
        .args(["--exact", &own::name(module_path!(), test)])
        .env("SEALED_TEST", test)
        .env("HOME", &home)
        .output()?;
    let text = String::from_utf8(done.stdout)?;
    assert!(
        done.status.success() && text.contains("1 passed"),
        "{text}{}",
        done.stderr.escape_ascii()
    );
    Ok(())
}

struct Commits {
    root: PathBuf,
    base: String,
    head: String,
    other_base: String,
    changed_definition: String,
    changed_tool_pin: String,
    other_tree: String,
    same_tree: String,
    head_tree: String,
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
    let same_tree = git(
        &root,
        &[
            "commit-tree",
            &format!("{head}^{{tree}}"),
            "-p",
            &base,
            "-m",
            "same tree",
        ],
    )?;
    let head_tree = git(&root, &["rev-parse", &format!("{head}^{{tree}}")])?;
    Ok(Commits {
        root,
        base,
        head,
        other_base,
        changed_definition,
        changed_tool_pin,
        other_tree,
        same_tree,
        head_tree,
    })
}

fn tree(commits: &Commits, commit: &str) -> Result<String, Box<dyn Error>> {
    if commit == commits.head {
        return Ok(commits.head_tree.clone());
    }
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
        key: None,
        scope: Vec::new(),
    };
    identity(&spec, tree, base)
}

fn owner_key(name: &str, tree: &str, base: &str) -> String {
    sha256_hex(format!("owner {name} {tree} {base}").as_bytes())
}

fn planned(now: &Now, specs: &[JobSpec], priors: &BTreeMap<String, Vec<Prior>>) -> Vec<String> {
    let keyed: Vec<JobSpec> = specs
        .iter()
        .map(|spec| JobSpec {
            key: Some(owner_key(&spec.name, &now.tree, &now.base)),
            ..spec.clone()
        })
        .collect();
    words(&plan(now, &keyed, priors))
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
    commits: &Commits,
    facts: &Facts,
    result: Outcome,
) -> Result<Record, Box<dyn Error>> {
    let head_tree = commits.head_tree.clone();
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
        inputs: owner_key(job, &head_tree, &commits.base),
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
    before: String,
    pulls: Value,
    runs: Value,
    jobs: Value,
    compare: Value,
    artifacts: Value,
    blobs: BTreeMap<u64, Vec<u8>>,
    strays: Vec<String>,
    second: Option<(String, Box<World>)>,
    next: Vec<(&'static str, &'static str)>,
}

fn world(
    commits: &Commits,
    jobs: &[(&str, Class)],
    earlier: Earlier,
    shape: Shape,
    written_override: Option<Outcome>,
) -> Result<World, Box<dyn Error>> {
    let facts = facts_of(earlier);
    let head_tree = commits.head_tree.clone();
    let mut run = json!({
        "id": RUN,
        "path": WORKFLOW,
        "head_sha": commits.head,
        "event": "pull_request",
        "run_attempt": facts.newest,
        "status": "completed",
        "conclusion": facts.conclusion_word,
        "head_branch": "task",
        "head_repository": {"id": 1, "full_name": REPO},
        "repository": {"id": 1, "full_name": REPO},
        "referenced_workflows": [{
            "path": format!("{REPO}/.github/workflows/reuse.yml@{}", commits.head),
            "sha": commits.head
        }],
        "head_commit": {"id": commits.head, "tree_id": head_tree},
        "pull_requests": []
    });
    let pulls = json!([{
        "number": 3,
        "merged_at": "2026-12-22T01:34:10Z",
        "head": {"ref": "task", "sha": commits.head, "repo": {"id": 1, "url": "u", "name": "name"}},
        "base": {"ref": BASE_BRANCH, "sha": commits.base, "repo": {"id": 1, "url": "u", "name": "name"}}
    }]);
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
        "head_branch": "task",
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
        "head_branch": "task",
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
        for (job, _) in jobs {
            let record = written_record(job, commits, &facts, result)?;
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
             "workflow_run": {"id": RUN, "repository_id": 1, "head_repository_id": 1, "head_sha": commits.head, "head_branch": "task"}},
            {"id": VERIFY_ARCHIVE, "name": format!("records-verify-{}", facts.newest), "expired": false,
             "workflow_run": {"id": RUN, "repository_id": 1, "head_repository_id": 1, "head_sha": commits.head, "head_branch": "task"}}
        ]
    });
    Ok(World {
        before: commits.base.clone(),
        pulls,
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
        second: None,
        next: Vec::new(),
    })
}

const SECOND_RUN: u64 = 250;
const SECOND_ARCHIVES: [u64; 2] = [19, 20];

fn second_world(commits: &Commits, jobs: &[(&str, Class)]) -> Result<World, Box<dyn Error>> {
    let head = commits.same_tree.as_str();
    let mut second = world(commits, jobs, Earlier::Passed, Shape::Whole, None)?;
    second.pulls[0]["head"]["sha"] = json!(head);
    second.pulls[0]["head"]["ref"] = json!("task-two");
    let run = &mut second.runs["workflow_runs"][0];
    run["id"] = json!(SECOND_RUN);
    run["head_sha"] = json!(head);
    run["head_branch"] = json!("task-two");
    run["head_commit"]["id"] = json!(head);
    run["referenced_workflows"][0]["path"] =
        json!(format!("{REPO}/.github/workflows/reuse.yml@{head}"));
    run["referenced_workflows"][0]["sha"] = json!(head);
    for job in second.jobs["jobs"].as_array_mut().ok_or("jobs")? {
        job["run_id"] = json!(SECOND_RUN);
        job["head_sha"] = json!(head);
        job["head_branch"] = json!("task-two");
    }
    let artifacts = second.artifacts["artifacts"]
        .as_array_mut()
        .ok_or("artifacts")?;
    for (artifact, id) in artifacts.iter_mut().zip(SECOND_ARCHIVES) {
        artifact["id"] = json!(id);
        artifact["workflow_run"]["id"] = json!(SECOND_RUN);
        artifact["workflow_run"]["head_sha"] = json!(head);
        artifact["workflow_run"]["head_branch"] = json!("task-two");
    }
    let mut archives: BTreeMap<u64, Vec<(String, Vec<u8>)>> =
        SECOND_ARCHIVES.map(|id| (id, Vec::new())).into();
    for (job, _) in jobs {
        let mut record =
            written_record(job, commits, &facts_of(Earlier::Passed), Outcome::Success)?;
        record.writer = Writer::CiRun {
            workflow: WORKFLOW.into(),
            run_id: SECOND_RUN.to_string(),
            attempt: 1,
        };
        let [check, verify] = SECOND_ARCHIVES;
        let id = if hard_eng::jobs::host_job(job) == Some("verify") {
            verify
        } else {
            check
        };
        archives.entry(id).or_default().push((
            format!("records/{job}.json"),
            record.to_json()?.into_bytes(),
        ));
    }
    second.blobs = BTreeMap::new();
    for (id, files) in archives {
        second.blobs.insert(id, zip_of(&files)?);
    }
    Ok(second)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beside {
    Alone,
    Clean,
    DoubledArtifact,
    TwoRecords,
    DoubledJob,
}

const BESIDE: [Beside; 5] = [
    Beside::Alone,
    Beside::Clean,
    Beside::DoubledArtifact,
    Beside::TwoRecords,
    Beside::DoubledJob,
];

fn doubled_first(list: &mut Value, key: &str) {
    if let Some(total) = list["total_count"].as_u64() {
        list["total_count"] = json!(total + 1);
    }
    if let Some(items) = list[key].as_array_mut()
        && let Some(first) = items.first().cloned()
    {
        items.insert(0, first);
    }
}

fn beside(
    world: &mut World,
    commits: &Commits,
    jobs: &[(&str, Class)],
    beside: Beside,
) -> Result<(), Box<dyn Error>> {
    match beside {
        Beside::Alone => return Ok(()),
        Beside::Clean => {}
        Beside::DoubledArtifact => doubled_first(&mut world.artifacts, "artifacts"),
        Beside::TwoRecords => {
            world.blobs.insert(
                CHECK_ARCHIVE,
                record_blob(
                    commits,
                    &[("records/js-lint.json", LINT), ("other/js-lint.json", LINT)],
                )?,
            );
        }
        Beside::DoubledJob => doubled_first(&mut world.jobs, "jobs"),
    }
    world.second = Some((
        commits.same_tree.clone(),
        Box::new(second_world(commits, jobs)?),
    ));
    Ok(())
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

fn requests_of(world: &World) -> Value {
    match (&world.pulls, &world.second) {
        (Value::Array(first), Some((_, second))) => Value::Array(
            first
                .iter()
                .chain(second.pulls.as_array().into_iter().flatten())
                .cloned()
                .collect(),
        ),
        _ => world.pulls.clone(),
    }
}

const NEXT_LINK: &str = "<https://example.invalid/2>; rel=\"next\"";
const DAMAGED_LINK: &str = "<https://example.invalid/2>; rel=\"next";

fn page(world: &World, list: &str, value: &Value) -> Reply {
    let mut reply = Reply::json(value);
    if let Some((_, link)) = world.next.iter().find(|(name, _)| *name == list) {
        reply.links = vec![(*link).to_owned()];
    }
    reply
}

fn answer_of(world: &World, target: &str, port: u16) -> Option<Reply> {
    if target == format!("/repos/owner/name/commits/{PUSHED}/pulls?per_page=100") {
        return Some(page(world, "pulls", &requests_of(world)));
    }
    if let Some((head, second)) = &world.second {
        if target.contains("/actions/runs?") {
            if target.contains(&format!("head_sha={head}&")) {
                return answer_of(second, target, port);
            }
        } else if let Some(reply) = answer_of(second, target, port) {
            return Some(reply);
        }
    }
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
        return commit_id(head).then(|| page(world, "runs", &world.runs));
    }
    for run in world.runs["workflow_runs"].as_array()? {
        let (Some(id), Some(attempt)) = (run["id"].as_u64(), run["run_attempt"].as_u64()) else {
            continue;
        };
        if rest == format!("/actions/runs/{id}/attempts/{attempt}/jobs?per_page=100") {
            return Some(page(world, "jobs", &world.jobs));
        }
        if rest == format!("/actions/runs/{id}/artifacts?per_page=100") {
            return Some(page(world, "artifacts", &world.artifacts));
        }
        let head = run["head_sha"].as_str();
        if let Some(head) = head
            && rest == format!("/compare/{}...{head}?per_page=1", world.before)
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
        pushed: PUSHED,
        before: &commits.base,
        prefix: "",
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
    Ok((planned(now, &specs, &gathered.priors), gathered.gaps))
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
fn a_record_written_for_a_closed_request_with_another_base_covers_no_job()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-closed-base")?;
    let head_tree = commits.head_tree.clone();
    for (class, want) in [
        (Class::Tree, format!("{LINT}: run other-inputs")),
        (Class::Diff, format!("{LINT}: run other-base")),
    ] {
        let spec = wanted(
            &commits,
            &commits.head,
            LINT,
            class,
            vec!["src/a.txt".into()],
        )?;
        let now = now_for(&commits, &commits.head, &commits.base)?;
        let mut open = world(
            &commits,
            &[(LINT, class)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        open.pulls[0]["number"] = json!(11);
        let mut closed =
            written_record(LINT, &commits, &facts_of(Earlier::Passed), Outcome::Success)?;
        closed.subject.base = commits.other_base.clone();
        closed.inputs = owner_key(LINT, &head_tree, &commits.other_base);
        open.blobs.insert(
            CHECK_ARCHIVE,
            zip_of(&[(
                "records/js-lint.json".into(),
                closed.to_json()?.into_bytes(),
            )])?,
        );
        assert_eq!(
            decide_through_host(&commits, open, &now, &spec)?,
            (vec![want], Vec::new()),
            "{class:?}"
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
                vec![format!("{LINT}: run not-success")],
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
const PULLS_UNREAD: &str = "pulls: the reply is missing, unreadable or cut short";
const NOT_LOCAL: &str = "the run tree is not in the local store";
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
    let head_tree = commits.head_tree.clone();
    let found = match facts.written {
        Some(result) => Found::Record(Box::new(written_record(name, commits, &facts, result)?)),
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
                    let got = planned(&now, &specs, &gathered.priors);
                    let mut oracle = BTreeMap::new();
                    if shape == Shape::Whole {
                        oracle.insert(
                            LINT.to_owned(),
                            vec![oracle_prior(&commits, LINT, class, earlier)?],
                        );
                    }
                    let expected = planned(&now, &specs, &oracle);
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
    assert_eq!(verdicts.get("covered"), Some(&2), "{verdicts:?}");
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
            planned(&now, &specs, &gathered.priors),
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
        counts.push((seen.len(), 1 + read * (4 + 2 * host_jobs) + refused));
    }
    for (seen, formula) in &counts {
        assert_eq!(seen, formula, "{counts:?}");
    }
    assert_eq!(
        counts.iter().map(|(seen, _)| *seen).collect::<Vec<_>>(),
        vec![7, 9, 9, 10, 8]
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
        let record = written_record(job, commits, &facts_of(Earlier::Passed), Outcome::Success)?;
        files.push(((*file).to_owned(), record.to_json()?.into_bytes()));
    }
    zip_of(&files)
}

fn fact_rows() -> Vec<FactRow> {
    vec![
        FactRow {
            fact: "the pushed commit has two requests with the head",
            edit: |w, _| {
                let pull = w.pulls[0].clone();
                w.pulls = json!([pull.clone(), pull]);
                Ok(())
            },
            then: Then::Gap(None, "pulls[].head.sha: named twice"),
        },
        FactRow {
            fact: "the pushed commit has no request",
            edit: |w, _| {
                w.pulls = json!([]);
                Ok(())
            },
            then: Then::Gap(None, "pulls[].head.sha"),
        },
        FactRow {
            fact: "the request names no base commit",
            edit: |w, _| {
                if let Some(base) = w.pulls[0]["base"].as_object_mut() {
                    base.remove("sha");
                }
                Ok(())
            },
            then: Then::Gap(None, PULLS_UNREAD),
        },
        FactRow {
            fact: "the requests of the pushed commit fill a whole page",
            edit: |w, _| {
                let first = w.pulls[0].clone();
                let mut page = vec![first.clone()];
                for number in 1..100_u64 {
                    let mut other = first.clone();
                    other["number"] = json!(number + 3);
                    other["head"]["sha"] = json!(format!("{number:040x}"));
                    page.push(other);
                }
                w.pulls = Value::Array(page);
                Ok(())
            },
            then: Then::Gap(None, PULLS_UNREAD),
        },
        FactRow {
            fact: "the request targets the release branch",
            edit: |w, _| {
                w.pulls[0]["base"]["ref"] = json!(RELEASE_BRANCH);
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
            then: Then::Both(Some(LINT), "jobs.jobs[].name: named twice", |p| {
                no_record(p, Found::Ambiguous);
            }),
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
            then: Then::Both(Some(LINT), "artifacts.artifacts[].name: named twice", |p| {
                no_record(p, Found::Ambiguous);
            }),
        },
        FactRow {
            fact: "the run is listed twice with one attempt",
            edit: |w, _| {
                doubled_first(&mut w.runs, "workflow_runs");
                Ok(())
            },
            then: Then::Both(None, "runs.workflow_runs[].id: named twice", |p| {
                p.witness.head_holds_base = false;
                p.witness.inputs = None;
                p.witness.scope = None;
            }),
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
                let record = written_record(LINT, c, &second, Outcome::Success)?;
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
                let record = written_record(LINT, c, &facts_of(Earlier::Passed), Outcome::Success)?;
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
            fact: "the archive holds a JSON file that is not a record beside the record",
            edit: |w, c| {
                let record = written_record(LINT, c, &facts_of(Earlier::Passed), Outcome::Success)?;
                w.blobs.insert(
                    CHECK_ARCHIVE,
                    zip_of(&[
                        (
                            "records/js-lint.json".into(),
                            record.to_json()?.into_bytes(),
                        ),
                        ("records/js-lint.evidence.json".into(), b"{}".to_vec()),
                    ])?,
                );
                Ok(())
            },
            then: Then::Prior(|_| {}),
        },
        FactRow {
            fact: "the record holds fewer paths than the request changed",
            edit: |w, c| {
                let mut record =
                    written_record(LINT, c, &facts_of(Earlier::Passed), Outcome::Success)?;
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
            fact: "the archive download fails",
            edit: |w, _| {
                w.blobs.clear();
                Ok(())
            },
            then: Then::Both(Some(LINT), DOWNLOAD, |p| {
                no_record(p, Found::Unreadable(String::new()));
            }),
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
                let record = written_record(LINT, c, &facts_of(Earlier::Passed), Outcome::Success)?;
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
                let record = written_record(LINT, c, &facts_of(Earlier::Passed), Outcome::Success)?;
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
        let got = planned(&now, &specs, &gathered.priors);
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
        let expected = planned(&now, &specs, &oracle);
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
    assert_eq!(rows.len(), 20);
    assert_eq!(
        covered,
        vec![
            "an older run of the commit came first in the list",
            "the run passed on its second attempt",
            "the archive holds a report beside the record",
            "the archive holds a JSON file that is not a record beside the record"
        ]
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_list_reply_is_whole_only_when_its_link_headers_prove_no_next_page()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-next")?;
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
    let run_verdict = format!("{LINT}: run ");
    let mut wrong = Vec::new();
    let mut cases = vec![(None, Vec::new())];
    for (list, gap) in [
        ("pulls", PULLS_UNREAD),
        ("runs", RUNS_UNREAD),
        ("jobs", JOBS_UNREAD),
        ("artifacts", ARTIFACTS_UNREAD),
    ] {
        for link in [NEXT_LINK, DAMAGED_LINK] {
            cases.push((Some((list, link)), vec![gap_of(&commits.head, None, gap)]));
        }
    }
    for (next, want_gaps) in cases {
        let mut changed = world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        changed.next = next.into_iter().collect();
        if let Ok(mut current) = state.lock() {
            *current = changed;
        }
        let gathered = gather(&ask(&commits, &candidates, &specs), &host);
        let got = planned(&now, &specs, &gathered.priors);
        let want = if want_gaps.is_empty() {
            vec![format!("{LINT}: covered by {RUN} attempt 1")]
        } else {
            got.iter()
                .filter(|word| word.starts_with(&run_verdict))
                .cloned()
                .collect()
        };
        if got.len() != 1 || got != want || gathered.gaps != want_gaps {
            wrong.push(format!(
                "{next:?}: got {got:?} {:?}, want {want:?} {want_gaps:?}",
                gathered.gaps
            ));
        }
        let stray = strays(&state);
        if !stray.is_empty() {
            wrong.push(format!("{next:?}: calls {stray:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn an_archive_that_is_too_large_doubled_or_damaged_gives_no_record() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-archives")?;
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
    let passed = facts_of(Earlier::Passed);
    let record = written_record(LINT, &commits, &passed, Outcome::Success)?;
    let failed = written_record(LINT, &commits, &passed, Outcome::Failure)?;
    let good = vec![(
        "records/js-lint.json".to_owned(),
        record.to_json()?.into_bytes(),
    )];
    let verdict = |found: Option<Found>| -> Result<Vec<String>, Box<dyn Error>> {
        let mut prior = oracle_prior(&commits, LINT, Class::Tree, Earlier::Passed)?;
        if let Some(found) = found {
            no_record(&mut prior, found);
        }
        Ok(planned(
            &now,
            &specs,
            &BTreeMap::from([(LINT.to_owned(), vec![prior])]),
        ))
    };
    let mut rows = vec![(
        "a stored record of exactly 8 MiB",
        archives::at_limit(&good)?,
        verdict(None)?,
        None,
    )];
    for (fact, blob, word) in archives::broken(&good, failed.to_json()?.as_bytes())? {
        rows.push((
            fact,
            blob,
            verdict(Some(Found::Unreadable(String::new())))?,
            Some(Found::Unreadable(format!(
                "the archive is not read: {word}"
            ))),
        ));
    }
    let mut wrong = Vec::new();
    for (fact, blob, want, found) in rows {
        let mut changed = world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        changed.blobs.insert(CHECK_ARCHIVE, blob);
        if let Ok(mut current) = state.lock() {
            *current = changed;
        }
        let gathered = gather(&ask(&commits, &candidates, &specs), &host);
        let got = planned(&now, &specs, &gathered.priors);
        if got != want || !gathered.gaps.is_empty() {
            wrong.push(format!(
                "{fact}: got {got:?} {:?}, want {want:?}",
                gathered.gaps
            ));
        }
        let read = gathered
            .priors
            .get(LINT)
            .and_then(|priors| priors.first())
            .map(|prior| &prior.found);
        if let Some(found) = &found
            && read != Some(found)
        {
            wrong.push(format!("{fact}: found {read:?}, want {found:?}"));
        }
    }
    assert_eq!(
        verdict(None)?,
        vec![format!("{LINT}: covered by {RUN} attempt 1")]
    );
    assert_eq!(strays(&state), Vec::<String>::new());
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
        planned(&now, &specs, &gathered.priors),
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
        planned(&now, &specs, &gathered.priors),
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
        current.pulls[0]["head"]["sha"] = json!(missing);
        current.runs["workflow_runs"][0]["head_commit"]["id"] = json!(missing);
        current.runs["workflow_runs"][0]["head_commit"]["tree_id"] = json!("3".repeat(40));
    }
    let candidates = vec![missing.clone()];
    let gathered = gather(&ask(&commits, &candidates, &specs), &host);
    assert_eq!(
        planned(&now, &specs, &gathered.priors),
        vec![format!("{LINT}: run no-prior")]
    );
    assert_eq!(gathered.gaps, vec![gap_of(&missing, None, NOT_LOCAL)]);
    git(
        &commits.root,
        &["tag", "-a", "stage-tag", "-m", "tag", &commits.base],
    )?;
    let tag = git(&commits.root, &["rev-parse", "stage-tag"])?;
    assert_ne!(tag, commits.base);
    let mut wrong = Vec::new();
    for (named, id) in [
        ("a local commit", commits.base.clone()),
        ("a local tag", tag),
    ] {
        if let Ok(mut current) = state.lock() {
            current.runs["workflow_runs"][0]["head_commit"]["tree_id"] = json!(id);
        }
        let gathered = gather(&ask(&commits, &candidates, &specs), &host);
        let got = (planned(&now, &specs, &gathered.priors), gathered.gaps);
        if got
            != (
                vec![format!("{LINT}: run no-prior")],
                vec![gap_of(&missing, None, NOT_LOCAL)],
            )
        {
            wrong.push(format!("{named}: {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let absent_before = "2".repeat(40);
    if let Ok(mut current) = state.lock() {
        *current = world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        current.before.clone_from(&absent_before);
        current.compare["base_commit"]["sha"] = json!(absent_before);
        current.compare["merge_base_commit"]["sha"] = json!(absent_before);
    }
    let candidates = vec![commits.head.clone()];
    let gathered = gather(
        &Ask {
            before: &absent_before,
            ..ask(&commits, &candidates, &specs)
        },
        &host,
    );
    assert_eq!(
        (planned(&now, &specs, &gathered.priors), gathered.gaps),
        (
            vec![format!("{LINT}: run scope-unknown")],
            vec![gap_of(
                &commits.head,
                None,
                "the changed files of the request cannot be read"
            )]
        )
    );
    assert_eq!(strays(&state), Vec::<String>::new());
    Ok(())
}

const SELF: &str = "";

const RUN_REQUESTS: &str = "the stage step prints how many requests the run lists; the reader takes the request from the requests of the pushed commit, so no part of this list reaches a witness";

const VERSIONS: &str = "only `hard-eng versions refresh` asks for the releases and tags of an action or a tool; no stage step does";

const NOT_A_SUBJECT_OR_STATE_FIELD: [(&str, &str); 24] = [
    (
        "pulls[].base.sha",
        "the base of a push is the commit before it, so the reader does not use the base that the request names; the host still needs the field to read the reply, as the fact row of a request with no base commit shows",
    ),
    (
        "pulls[].number",
        "it names the request, but no query of this path asks for a request number; the request is matched by its head, base and repositories",
    ),
    (
        "pulls[].merged_at",
        "the stage step takes as candidate only a merged request; the reader does not read it again",
    ),
    (
        "pulls[].body",
        "only the after-merge command and the closing lines of a release read the text of a request",
    ),
    ("runs.workflow_runs[].pull_requests", RUN_REQUESTS),
    ("runs.workflow_runs[].pull_requests[].number", RUN_REQUESTS),
    ("runs.workflow_runs[].pull_requests[].head", RUN_REQUESTS),
    (
        "runs.workflow_runs[].pull_requests[].head.ref",
        RUN_REQUESTS,
    ),
    (
        "runs.workflow_runs[].pull_requests[].head.sha",
        RUN_REQUESTS,
    ),
    (
        "runs.workflow_runs[].pull_requests[].head.repo",
        RUN_REQUESTS,
    ),
    (
        "runs.workflow_runs[].pull_requests[].head.repo.id",
        RUN_REQUESTS,
    ),
    ("runs.workflow_runs[].pull_requests[].base", RUN_REQUESTS),
    (
        "runs.workflow_runs[].pull_requests[].base.ref",
        RUN_REQUESTS,
    ),
    (
        "runs.workflow_runs[].pull_requests[].base.sha",
        RUN_REQUESTS,
    ),
    (
        "runs.workflow_runs[].pull_requests[].base.repo",
        RUN_REQUESTS,
    ),
    (
        "runs.workflow_runs[].pull_requests[].base.repo.id",
        RUN_REQUESTS,
    ),
    (
        "runs.workflow_runs[].referenced_workflows",
        "absent, null or empty means the run called no other workflow; each entry has its rows",
    ),
    ("releases[].tag_name", VERSIONS),
    ("releases[].draft", VERSIONS),
    ("releases[].prerelease", VERSIONS),
    ("releases[].published_at", VERSIONS),
    ("tag.object", VERSIONS),
    ("tag.object.type", VERSIONS),
    ("tag.object.sha", VERSIONS),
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
        FieldRow {
            path: "runs.workflow_runs[].head_commit.tree_id",
            other: |v| json!(v.other_tree),
            gap: SELF,
            empty: Some(NOT_LOCAL),
        },
        row("pulls[].head", |_| json!({}), PULLS_UNREAD),
        row("pulls[].head.sha", |v| json!(v.base), SELF),
        row("pulls[].head.repo", |_| json!({}), "pulls[].head.repo.id"),
        row("pulls[].head.repo.id", |_| json!(2), SELF),
        row("pulls[].base", |_| json!({}), PULLS_UNREAD),
        row("pulls[].base.ref", |_| json!("feature"), SELF),
        row("pulls[].base.repo", |_| json!({}), "pulls[].base.repo.id"),
        row("pulls[].base.repo.id", |_| json!(2), SELF),
        row(
            "runs.workflow_runs[].repository",
            |_| json!({}),
            "runs.workflow_runs[].repository.full_name",
        ),
        row(
            "runs.workflow_runs[].repository.id",
            |_| json!(2),
            "runs.workflow_runs[].head_repository.id",
        ),
        row(
            "runs.workflow_runs[].repository.full_name",
            |_| json!("someone/name"),
            SELF,
        ),
        FieldRow {
            path: "runs.workflow_runs[].head_branch",
            other: |_| json!("other"),
            gap: "pulls[].head.ref",
            empty: Some(SELF),
        },
        row("pulls[].head.ref", |_| json!("other"), SELF),
        row(
            "runs.workflow_runs[].head_repository.id",
            |_| json!(2),
            SELF,
        ),
        row(
            "runs.workflow_runs[].referenced_workflows[].path",
            |_| json!("someone/name/.github/workflows/reuse.yml@main"),
            "runs.workflow_runs[].referenced_workflows[].sha",
        ),
        row(
            "runs.workflow_runs[].referenced_workflows[].sha",
            |v| json!(v.base),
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
        row("jobs.jobs[].head_branch", |_| json!("other"), SELF),
        row("compare.base_commit", |_| json!({}), COMPARE_UNREAD),
        row("compare.base_commit.sha", |v| json!(v.other_base), SELF),
        row("compare.merge_base_commit", |_| json!({}), COMPARE_UNREAD),
        row(
            "compare.merge_base_commit.sha",
            |v| json!(v.other_base),
            SELF,
        ),
        row("compare.behind_by", |_| json!(1), SELF),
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
        row(
            "artifacts.artifacts[].workflow_run.head_branch",
            |_| json!("other"),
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
    walk(&structs, "CommitPull", "pulls[]", &mut out);
    walk(&structs, "Release", "releases[]", &mut out);
    walk(&structs, "Tag", "tag", &mut out);
    out
}

fn field_cases(
    row: &FieldRow,
    field: &Declared,
    values: &Values,
) -> Vec<(&'static str, Option<Value>, &'static str)> {
    let own = if row.gap == SELF { row.path } else { row.gap };
    let missing = if field.optional {
        row.path
    } else {
        unread_of(row.path)
    };
    let mut cases = vec![
        ("another value", Some((row.other)(values)), own),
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
    cases
}

fn unread_of(path: &str) -> &'static str {
    match path.split('.').next() {
        Some("pulls[]") => PULLS_UNREAD,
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
        "pulls[]" => world
            .pulls
            .get_mut(0)
            .ok_or_else(|| format!("{path}: pulls is empty"))?,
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
        (planned(&now, &specs, &gathered.priors), gathered.gaps),
        (
            vec![format!("{LINT}: covered by {RUN} attempt 1")],
            Vec::new()
        )
    );
    assert_eq!(strays(&state), Vec::<String>::new());
    let run_verdict = format!("{LINT}: run ");
    let mut worlds = 0;
    let mut wrong = Vec::new();
    let rows = field_rows();
    for row in &rows {
        let Some(field) = declared.get(row.path) else {
            wrong.push(format!("{}: src/host.rs reads no such field", row.path));
            continue;
        };
        for (case, value, gap) in field_cases(row, field, &values) {
            worlds += 1;
            let mut changed = good()?;
            change_at(&mut changed, row.path, value)?;
            if let Ok(mut current) = state.lock() {
                *current = changed;
            }
            let gathered = gather(&ask(&commits, &candidates, &specs), &host);
            let got = planned(&now, &specs, &gathered.priors);
            let want_gaps = vec![gap_of(&commits.head, job_of(gap), gap)];
            if got.len() != 1
                || !got.iter().all(|word| word.starts_with(&run_verdict))
                || gathered.gaps != want_gaps
            {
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
    assert_eq!((rows.len(), worlds), (59, 205));
    Ok(())
}

/// The calls of `hard-eng delivered` and the look at the scheduled runs. Their own tests judge the replies.
const ONLY_AFTER_A_MERGE: [&str; 8] = [
    "merged_pull",
    "changed_files",
    "pushes_of",
    "branch_pushes",
    "scheduled",
    "pull_commits",
    "default_branch",
    "issue",
];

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
    assert_eq!(declared.len(), 83);
    let methods: Vec<&str> = include_str!("../src/host.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub fn "))
        .filter_map(|rest| rest.split('(').next())
        .filter(|name| !ONLY_AFTER_A_MERGE.contains(name))
        .collect();
    let stage = include_str!("../src/stage_host.rs");
    for call in ONLY_AFTER_A_MERGE {
        assert!(!stage.contains(call), "{call} is a call of this path too");
    }
    assert_eq!(
        methods,
        vec![
            "is_repo_name",
            "api_address",
            "new",
            "word",
            "new",
            "limited",
            "stopped",
            "keeping",
            "kept",
            "pull",
            "commit_pulls",
            "runs",
            "jobs",
            "artifacts",
            "compare",
            "releases",
            "latest_release",
            "tag_commit",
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
        "pulls[].base.sha",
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
        (planned(&now, &specs, &gathered.priors), gathered.gaps),
        (
            vec![format!("{LINT}: covered by {RUN} attempt 1")],
            Vec::new()
        )
    );
    let seen: Vec<String> = fake.targets().into_iter().map(|call| call.target).collect();
    assert_eq!(seen.len(), 7, "{seen:?}");
    assert!(
        seen.iter()
            .all(|target| !target.contains("user") && !target.contains("../")),
        "{seen:?}"
    );
    assert!(
        seen.contains(&format!(
            "/repos/owner/name/compare/{}...{}?per_page=1",
            commits.base, commits.head
        )),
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
    assert_eq!(fake.targets().len(), 7);
    Ok(())
}

#[test]
fn a_failed_host_job_beside_a_passed_one_gets_its_download_for_the_decision_and_no_witness()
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
        (planned(&now, &specs, &gathered.priors), gathered.gaps),
        (
            vec![
                format!("{LINT}: run not-success"),
                format!("{TEST}: covered by {RUN} attempt 1")
            ],
            vec![gap_of(&commits.head, Some(LINT), "jobs.jobs[].conclusion")]
        )
    );
    let seen: Vec<String> = fake.targets().into_iter().map(|call| call.target).collect();
    assert_eq!(seen.len(), 9, "{seen:?}");
    assert!(
        seen.iter()
            .any(|target| target.contains(&format!("/artifacts/{CHECK_ARCHIVE}/"))),
        "{seen:?}"
    );
    assert_eq!(strays(&state), Vec::<String>::new());
    Ok(())
}

#[test]
fn a_host_job_that_cannot_give_a_witness_starts_no_comparison_call() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-no-download")?;
    let cases: [(&str, Edit, &str, &str, usize); 4] = [
        (
            "absent",
            |w, _| {
                let verify = w.jobs["jobs"][1].clone();
                w.jobs = json!({"total_count": 1, "jobs": [verify]});
                Ok(())
            },
            "jobs.jobs[].name",
            "no-prior",
            3,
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
            "record-ambiguous",
            3,
        ),
        (
            "not finished",
            |w, _| {
                w.jobs["jobs"][0]["status"] = json!("in_progress");
                Ok(())
            },
            "jobs.jobs[].status",
            "head-lacks-base",
            6,
        ),
        (
            "failed",
            |w, _| {
                w.jobs["jobs"][0]["conclusion"] = json!("failure");
                Ok(())
            },
            "jobs.jobs[].conclusion",
            "not-success",
            6,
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
    for (case, edit, gap, reason, calls) in cases {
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
            (planned(&now, &specs, &gathered.priors), gathered.gaps),
            (
                vec![format!("{LINT}: run {reason}")],
                vec![gap_of(&commits.head, Some(LINT), gap)]
            ),
            "{case}"
        );
        let seen: Vec<String> = fake.targets().into_iter().map(|call| call.target).collect();
        assert_eq!(seen.len(), calls, "{case}: {seen:?}");
        assert!(
            seen.iter().all(|target| !target.contains("/compare/")),
            "{case}: {seen:?}"
        );
        assert_eq!(strays(&state), Vec::<String>::new(), "{case}");
    }
    Ok(())
}

#[test]
fn a_folder_is_not_a_definition_or_tool_pin_file() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-folder")?;
    let head_tree = commits.head_tree.clone();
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

fn decide_beside(
    commits: &Commits,
    world_now: World,
    now: &Now,
    specs: &[JobSpec],
) -> Result<(Vec<String>, Vec<Gap>), Box<dyn Error>> {
    let state = Arc::new(Mutex::new(World::default()));
    let fake = stand_in(Arc::clone(&state))?;
    let host = host_at(fake.address());
    let gathered = gather_from(&state, &host, commits, world_now, specs);
    assert_eq!(strays(&state), Vec::<String>::new());
    Ok((planned(now, specs, &gathered.priors), gathered.gaps))
}

fn gather_from(
    state: &Arc<Mutex<World>>,
    host: &Host,
    commits: &Commits,
    world_now: World,
    specs: &[JobSpec],
) -> Gathered {
    let candidates: Vec<String> = std::iter::once(commits.head.clone())
        .chain(world_now.second.as_ref().map(|(head, _)| head.clone()))
        .collect();
    if let Ok(mut current) = state.lock() {
        *current = world_now;
    }
    gather(&ask(commits, &candidates, specs), host)
}

#[test]
fn a_newer_or_zero_attempt_on_any_entry_of_the_run_refuses_the_witness_of_an_older_attempt()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-attempts")?;
    let cases: [(&str, Edit, &str); 4] = [
        (
            "a sibling job failed on attempt 2",
            |w, _| {
                w.jobs["jobs"][1]["run_attempt"] = json!(2);
                w.jobs["jobs"][1]["conclusion"] = json!("failure");
                Ok(())
            },
            "older-attempt",
        ),
        (
            "an artifact of attempt 2 beside the one of attempt 1",
            |w, _| {
                let mut newer = w.artifacts["artifacts"][0].clone();
                newer["id"] = json!(11);
                newer["name"] = json!("records-check-2");
                if let Some(items) = w.artifacts["artifacts"].as_array_mut() {
                    items.push(newer);
                }
                w.artifacts["total_count"] = json!(3);
                Ok(())
            },
            "older-attempt",
        ),
        (
            "a sibling job on attempt 0",
            |w, _| {
                w.jobs["jobs"][1]["run_attempt"] = json!(0);
                Ok(())
            },
            "zero-attempt",
        ),
        (
            "two entries of the run, the unfinished attempt 2 first",
            |w, _| {
                let older = w.runs["workflow_runs"][0].clone();
                let mut newer = older.clone();
                newer["run_attempt"] = json!(2);
                newer["status"] = json!("in_progress");
                newer["conclusion"] = Value::Null;
                w.runs = json!({"total_count": 2, "workflow_runs": [newer, older]});
                Ok(())
            },
            "older-attempt",
        ),
    ];
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    let mut wrong = Vec::new();
    for (case, edit, reason) in cases {
        let mut changed = world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        edit(&mut changed, &commits)?;
        let (got, _) = decide_beside(&commits, changed, &now, &specs)?;
        let want = vec![format!("{LINT}: run {reason}")];
        if got != want {
            wrong.push(format!("{case}: got {got:?}, want {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn doubtful_evidence_on_one_candidate_reaches_the_decision_beside_a_clean_candidate()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-beside")?;
    let cases: [(&str, Edit); 7] = [
        ("two artifacts with the record name", |w, _| {
            doubled_first(&mut w.artifacts, "artifacts");
            Ok(())
        }),
        (
            "an expired and a live artifact with the record name",
            |w, _| {
                doubled_first(&mut w.artifacts, "artifacts");
                w.artifacts["artifacts"][0]["expired"] = json!(true);
                Ok(())
            },
        ),
        ("two host jobs with the name", |w, _| {
            doubled_first(&mut w.jobs, "jobs");
            Ok(())
        }),
        (
            "a failed job and two artifacts with the record name",
            |w, _| {
                w.jobs["jobs"][0]["conclusion"] = json!("failure");
                doubled_first(&mut w.artifacts, "artifacts");
                Ok(())
            },
        ),
        (
            "a failed run and two artifacts with the record name",
            |w, _| {
                w.runs["workflow_runs"][0]["conclusion"] = json!("failure");
                doubled_first(&mut w.artifacts, "artifacts");
                Ok(())
            },
        ),
        ("a failed job and two records in its archive", |w, c| {
            w.jobs["jobs"][0]["conclusion"] = json!("failure");
            w.blobs.insert(
                CHECK_ARCHIVE,
                record_blob(
                    c,
                    &[("records/js-lint.json", LINT), ("other/js-lint.json", LINT)],
                )?,
            );
            Ok(())
        }),
        (
            "two entries of the run and two artifacts with the record name",
            |w, _| {
                doubled_first(&mut w.runs, "workflow_runs");
                doubled_first(&mut w.artifacts, "artifacts");
                Ok(())
            },
        ),
    ];
    let jobs = [(LINT, Class::Tree)];
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    let mut clean = world(&commits, &jobs, Earlier::Passed, Shape::Whole, None)?;
    beside(&mut clean, &commits, &jobs, Beside::Clean)?;
    let (got, gaps) = decide_beside(&commits, clean, &now, &specs)?;
    assert_eq!(gaps, Vec::new());
    assert!(
        got.len() == 1 && got.iter().all(|word| word.contains(": covered by ")),
        "{got:?}"
    );
    let mut wrong = Vec::new();
    for (case, edit) in cases {
        let mut changed = world(&commits, &jobs, Earlier::Passed, Shape::Whole, None)?;
        edit(&mut changed, &commits)?;
        beside(&mut changed, &commits, &jobs, Beside::Clean)?;
        let (got, _) = decide_beside(&commits, changed, &now, &specs)?;
        let want = vec![format!("{LINT}: run record-ambiguous")];
        if got != want {
            wrong.push(format!("{case}: got {got:?}, want {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

const ROUND_ONE: &str = include_str!("stage_host_round1.txt");

fn code_of(words: &[String]) -> char {
    match words {
        [word] if word.contains(": covered by ") => 'c',
        [word] if word.contains(": refused ") => 'f',
        [word] if word.contains(": run ") => 'r',
        _ => '?',
    }
}

struct Compared {
    key: String,
    codes: String,
    gaps: Vec<Vec<Gap>>,
    strays: Vec<String>,
}

enum Item {
    Field(String, &'static str, Option<Value>),
    Table(Class, Earlier, Shape),
}

struct Inputs {
    class: Class,
    gather: Vec<JobSpec>,
    plans: Vec<(Now, Vec<JobSpec>)>,
}

fn inputs_of(commits: &Commits, class: Class) -> Result<Inputs, Box<dyn Error>> {
    let mut plans = Vec::new();
    for input in INPUTS {
        let (now_commit, base, scope) = match input {
            Input::Same => (&commits.head, &commits.base, vec!["src/a.txt"]),
            Input::ChangedDefinition => (
                &commits.changed_definition,
                &commits.base,
                vec!["src/a.txt"],
            ),
            Input::ChangedToolPin => (&commits.changed_tool_pin, &commits.base, vec!["src/a.txt"]),
            Input::ChangedScope => (&commits.head, &commits.base, vec!["src/a.txt", "src/c.txt"]),
            Input::AnotherTree => (&commits.other_tree, &commits.base, vec!["src/a.txt"]),
            Input::AnotherBase => (&commits.head, &commits.other_base, vec!["src/a.txt"]),
        };
        let scope = scope.into_iter().map(str::to_owned).collect();
        plans.push((
            now_for(commits, now_commit, base)?,
            vec![wanted(commits, now_commit, LINT, class, scope)?],
        ));
    }
    Ok(Inputs {
        class,
        gather: vec![wanted(
            commits,
            &commits.head,
            LINT,
            class,
            vec!["src/a.txt".into()],
        )?],
        plans,
    })
}

fn compare_item(
    commits: &Commits,
    state: &Arc<Mutex<World>>,
    host: &Host,
    inputs: &[Inputs],
    item: &Item,
) -> Result<Compared, Box<dyn Error>> {
    let (key, class, earlier, shape) = match item {
        Item::Field(path, case, _) => (
            format!("field {path} {case}"),
            Class::Tree,
            Earlier::Passed,
            Shape::Whole,
        ),
        Item::Table(class, earlier, shape) => (
            format!("table {class:?} {earlier:?} {shape:?}"),
            *class,
            *earlier,
            *shape,
        ),
    };
    let wanted_for = inputs
        .iter()
        .find(|inputs| inputs.class == class)
        .ok_or("no inputs for the class")?;
    let plans = match item {
        Item::Field(..) => wanted_for.plans.get(..1).ok_or("no plan")?,
        Item::Table(..) => &wanted_for.plans[..],
    };
    let jobs = [(LINT, class)];
    let mut compared = Compared {
        key,
        codes: String::new(),
        gaps: Vec::new(),
        strays: Vec::new(),
    };
    for side in BESIDE {
        let mut changed = world(commits, &jobs, earlier, shape, None)?;
        if let Item::Field(path, _, value) = item {
            change_at(&mut changed, path, value.clone())?;
        }
        beside(&mut changed, commits, &jobs, side)?;
        let gathered = gather_from(state, host, commits, changed, &wanted_for.gather);
        for (now, specs) in plans {
            compared
                .codes
                .push(code_of(&planned(now, specs, &gathered.priors)));
            compared.gaps.push(gathered.gaps.clone());
        }
        compared.strays.extend(strays(state));
    }
    Ok(compared)
}

const THREADS: usize = 4;

const AFTER_ROUND_ONE: [&str; 1] = ["compare.behind_by"];

fn comparison(commits: &Commits) -> Result<Vec<Compared>, Box<dyn Error>> {
    let values = Values {
        base: commits.base.clone(),
        other_base: commits.other_base.clone(),
        other_tree: tree(commits, &commits.other_tree)?,
    };
    let declared: BTreeMap<String, Declared> = declared_fields()
        .into_iter()
        .map(|field| (field.path.clone(), field))
        .collect();
    let mut items = Vec::new();
    for row in field_rows() {
        if AFTER_ROUND_ONE.contains(&row.path) {
            continue;
        }
        let field = declared
            .get(row.path)
            .ok_or_else(|| format!("{}: not declared", row.path))?;
        for (case, value, _) in field_cases(&row, field, &values) {
            items.push(Item::Field(row.path.to_owned(), case, value));
        }
    }
    for class in [Class::Tree, Class::Diff] {
        for earlier in EARLIER {
            for shape in SHAPES {
                items.push(Item::Table(class, earlier, shape));
            }
        }
    }
    let inputs = [
        inputs_of(commits, Class::Tree)?,
        inputs_of(commits, Class::Diff)?,
    ];
    let parts: Vec<Result<Vec<(usize, Compared)>, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..THREADS)
            .map(|part| {
                let (items, inputs) = (&items, &inputs);
                scope.spawn(move || {
                    let state = Arc::new(Mutex::new(World::default()));
                    let fake = stand_in(Arc::clone(&state)).map_err(|error| error.to_string())?;
                    let host = host_at(fake.address());
                    items
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| index % THREADS == part)
                        .map(|(index, item)| {
                            compare_item(commits, &state, &host, inputs, item)
                                .map(|compared| (index, compared))
                                .map_err(|error| error.to_string())
                        })
                        .collect()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| Err("a comparison part stopped".to_owned()))
            })
            .collect()
    });
    let mut rows = Vec::new();
    for part in parts {
        rows.extend(part?);
    }
    rows.sort_by_key(|(index, _)| *index);
    Ok(rows.into_iter().map(|(_, compared)| compared).collect())
}

const WORSE: [(&str, usize); 46] = [
    ("Alone artifacts.artifacts[].workflow_run.head_branch", 4),
    (
        "Alone artifacts.artifacts[].workflow_run.head_repository_id",
        3,
    ),
    ("Alone artifacts.artifacts[].workflow_run.repository_id", 3),
    ("Alone compare.base_commit", 2),
    ("Alone compare.base_commit.sha", 2),
    ("Alone compare.status", 4),
    ("Alone compare: the reply is missing or unreadable", 3),
    ("Alone jobs.jobs[].head_branch", 4),
    ("Alone jobs.jobs[].run_id", 3),
    ("Alone jobs.jobs[].status", 2),
    ("Alone jobs.jobs[].steps[].conclusion", 1),
    ("Alone runs.workflow_runs[].conclusion", 4),
    ("Alone runs.workflow_runs[].head_branch", 3),
    ("Alone runs.workflow_runs[].head_commit.id", 4),
    ("Alone runs.workflow_runs[].head_repository.id", 4),
    ("Alone pulls[].base.repo", 2),
    ("Alone pulls[].base.repo.id", 4),
    ("Alone pulls[].head.ref", 3),
    ("Alone pulls[].head.repo", 2),
    ("Alone pulls[].head.repo.id", 4),
    ("Alone runs.workflow_runs[].referenced_workflows[].path", 2),
    ("Alone runs.workflow_runs[].referenced_workflows[].sha", 6),
    ("Alone runs.workflow_runs[].repository", 2),
    ("Alone runs.workflow_runs[].repository.full_name", 5),
    ("Alone runs.workflow_runs[].repository.id", 2),
    (
        "DoubledArtifact compare: the reply is missing or unreadable",
        5,
    ),
    ("DoubledJob jobs.jobs[].name", 87),
    ("DoubledJob runs.workflow_runs[].conclusion", 12),
    ("DoubledJob runs.workflow_runs[].head_branch", 3),
    ("DoubledJob runs.workflow_runs[].head_commit.id", 4),
    ("DoubledJob runs.workflow_runs[].head_repository.id", 4),
    ("DoubledJob pulls[].base.repo", 2),
    ("DoubledJob pulls[].base.repo.id", 4),
    ("DoubledJob pulls[].head.ref", 3),
    ("DoubledJob pulls[].head.repo", 2),
    ("DoubledJob pulls[].head.repo.id", 4),
    (
        "DoubledJob runs.workflow_runs[].referenced_workflows[].path",
        2,
    ),
    (
        "DoubledJob runs.workflow_runs[].referenced_workflows[].sha",
        6,
    ),
    ("DoubledJob runs.workflow_runs[].repository", 2),
    ("DoubledJob runs.workflow_runs[].repository.full_name", 5),
    ("DoubledJob runs.workflow_runs[].repository.id", 2),
    ("TwoRecords compare: the reply is missing or unreadable", 5),
    (
        "Clean pulls: the reply is missing, unreadable or cut short",
        12,
    ),
    (
        "DoubledArtifact pulls: the reply is missing, unreadable or cut short",
        12,
    ),
    (
        "DoubledJob pulls: the reply is missing, unreadable or cut short",
        12,
    ),
    (
        "TwoRecords pulls: the reply is missing, unreadable or cut short",
        12,
    ),
];

#[test]
fn no_set_of_host_replies_gives_a_better_verdict_than_the_round_one_adapter()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-round-one")?;
    let stored: Vec<(&str, &str)> = ROUND_ONE
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.rsplit_once(": "))
        .collect();
    let alone = stored.iter().fold((0, 0), |(field, table), (key, codes)| {
        let first = if key.starts_with("field ") { 1 } else { 6 };
        let covered = codes
            .chars()
            .take(first)
            .filter(|code| *code == 'c')
            .count();
        if first == 1 {
            (field + covered, table)
        } else {
            (field, table + covered)
        }
    });
    assert_eq!(
        alone,
        (78, 3),
        "the stored values hold the covered rows of round one"
    );
    let rows = comparison(&commits)?;
    assert_eq!(
        rows.iter().map(|row| row.key.as_str()).collect::<Vec<_>>(),
        stored.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
        "the stored rows are the generated rows"
    );
    let values = Values {
        base: commits.base.clone(),
        other_base: commits.other_base.clone(),
        other_tree: tree(&commits, &commits.other_tree)?,
    };
    let declared: BTreeMap<String, Declared> = declared_fields()
        .into_iter()
        .map(|field| (field.path.clone(), field))
        .collect();
    let mut named: Vec<&str> = Vec::new();
    for row in field_rows() {
        named.push(row.path);
        if let Some(field) = declared.get(row.path) {
            named.extend(
                field_cases(&row, field, &values)
                    .into_iter()
                    .map(|(_, _, gap)| gap),
            );
        }
    }
    let mut better = Vec::new();
    let mut unnamed = Vec::new();
    let mut other_base = 0;
    let mut worse: BTreeMap<String, usize> = BTreeMap::new();
    let mut strays_seen = Vec::new();
    let mut size = 0;
    for (row, (_, round_one)) in rows.iter().zip(&stored) {
        assert_eq!(row.codes.len(), round_one.len(), "{}", row.key);
        strays_seen.extend(
            row.strays
                .iter()
                .map(|stray| format!("{}: {stray}", row.key)),
        );
        let width = row.codes.len() / BESIDE.len();
        for (index, ((now_code, then_code), gaps)) in row
            .codes
            .chars()
            .zip(round_one.chars())
            .zip(&row.gaps)
            .enumerate()
        {
            size += 1;
            let side = BESIDE
                .get(index / width.max(1))
                .copied()
                .unwrap_or(Beside::Alone);
            if now_code == 'c' && then_code != 'c' {
                better.push(format!("{}: {}, round one {round_one}", row.key, row.codes));
            }
            let input = INPUTS.get(index % width).filter(|_| width == INPUTS.len());
            if then_code == 'c' && input == Some(&Input::AnotherBase) {
                assert_eq!(now_code, 'r', "{}: the owner key names the base", row.key);
                other_base += 1;
                continue;
            }
            if then_code == 'c' && now_code != 'c' {
                let facts: Vec<&str> = gaps
                    .iter()
                    .flat_map(|gap| [gap.fact, gap.fact.split(": ").next().unwrap_or(gap.fact)])
                    .filter(|fact| named.contains(fact))
                    .collect();
                match facts.first() {
                    Some(fact) => *worse.entry(format!("{side:?} {fact}")).or_default() += 1,
                    None => unnamed.push(format!("{}: {gaps:?}", row.key)),
                }
            }
        }
    }
    assert!(better.is_empty(), "{} better: {better:#?}", better.len());
    assert!(
        unnamed.is_empty(),
        "{} worse with no field gap: {unnamed:#?}",
        unnamed.len()
    );
    assert_eq!(
        other_base, 133,
        "the rows of a tree job over another base that round one covered"
    );
    assert!(strays_seen.is_empty(), "{strays_seen:#?}");
    assert_eq!(size, 3170);
    assert_eq!(
        worse,
        WORSE
            .iter()
            .map(|(key, count)| ((*key).to_owned(), *count))
            .collect::<BTreeMap<_, _>>(),
        "the rows worse than round one, by side and gap"
    );
    Ok(())
}

fn on_branch(world: &mut World, branch: &str) {
    world.runs["workflow_runs"][0]["head_branch"] = json!(branch);
    world.pulls[0]["head"]["ref"] = json!(branch);
    for index in 0..2 {
        world.jobs["jobs"][index]["head_branch"] = json!(branch);
        world.artifacts["artifacts"][index]["workflow_run"]["head_branch"] = json!(branch);
    }
}

#[test]
fn the_branch_binds_the_run_its_request_its_jobs_and_its_artifact() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-branch")?;
    let cases: [(&str, Edit, Option<&str>, &str); 6] = [
        (
            "the run on one branch and its request on another",
            |w, _| {
                on_branch(w, "feat-a");
                w.pulls[0]["head"]["ref"] = json!("feat-b");
                Ok(())
            },
            None,
            "pulls[].head.ref",
        ),
        (
            "a request with an empty branch",
            |w, _| {
                on_branch(w, "feat-a");
                w.pulls[0]["head"]["ref"] = json!("");
                Ok(())
            },
            None,
            "pulls[].head.ref",
        ),
        (
            "the artifact of another branch",
            |w, _| {
                on_branch(w, "feat-a");
                w.artifacts["artifacts"][0]["workflow_run"]["head_branch"] = json!("feat-b");
                Ok(())
            },
            Some(LINT),
            "artifacts.artifacts[].workflow_run.head_branch",
        ),
        (
            "the job of another branch",
            |w, _| {
                on_branch(w, "feat-a");
                w.jobs["jobs"][0]["head_branch"] = json!("feat-b");
                Ok(())
            },
            Some(LINT),
            "jobs.jobs[].head_branch",
        ),
        (
            "a called workflow of another repository on a moving branch",
            |w, c| {
                w.runs["workflow_runs"][0]["referenced_workflows"][0] = json!({
                    "path": "someone/shared/.github/workflows/check.yml@main",
                    "sha": c.base,
                    "ref": "refs/heads/main"
                });
                Ok(())
            },
            None,
            "runs.workflow_runs[].referenced_workflows[].sha",
        ),
        (
            "a head repository with another id",
            |w, _| {
                w.runs["workflow_runs"][0]["head_repository"]["id"] = json!(2);
                Ok(())
            },
            None,
            "runs.workflow_runs[].head_repository.id",
        ),
    ];
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    let mut pinned = world(
        &commits,
        &[(LINT, Class::Tree)],
        Earlier::Passed,
        Shape::Whole,
        None,
    )?;
    on_branch(&mut pinned, "feat-a");
    pinned.runs["workflow_runs"][0]["referenced_workflows"][0] = json!({
        "path": format!("someone/shared/.github/workflows/check.yml@{}", commits.base),
        "sha": commits.base,
        "ref": commits.base
    });
    assert_eq!(
        decide_beside(&commits, pinned, &now, &specs)?,
        (
            vec![format!("{LINT}: covered by {RUN} attempt 1")],
            Vec::new()
        ),
        "one branch on every reply and a called workflow pinned by its commit"
    );
    let mut wrong = Vec::new();
    for (case, edit, job, fact) in cases {
        let mut changed = world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        edit(&mut changed, &commits)?;
        let (got, gaps) = decide_beside(&commits, changed, &now, &specs)?;
        let want_gaps = vec![gap_of(&commits.head, job, fact)];
        if got.len() != 1
            || !got
                .iter()
                .all(|word| word.starts_with(&format!("{LINT}: run ")))
            || gaps != want_gaps
        {
            wrong.push(format!(
                "{case}: got {got:?} {gaps:?}, want run {want_gaps:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

fn called_rows(head: &str, base: &str) -> Vec<(String, String, String, bool)> {
    let here = format!("{REPO}/.github/workflows/reuse.yml");
    let shared = "someone/shared/.github/workflows/check.yml".to_owned();
    let row = |path: String, sha: &str, covers| (path.clone(), path, sha.to_owned(), covers);
    let short: String = head.chars().take(39).collect();
    let long = format!("{head}{}", "a".repeat(24));
    let upper = head.to_ascii_uppercase();
    let mut rows = vec![
        row(format!("{here}@main"), head, false),
        row(format!("{here}@v1"), head, false),
        row(format!("{here}@refs/heads/other"), head, false),
        row(format!("{REPO}/"), head, false),
        row(format!("{shared}@refs/heads/x@{base}"), base, false),
        row(format!("@{base}"), base, false),
        row(format!("{shared}@{short}"), &short, false),
        row(format!("{shared}@{head}0"), &format!("{head}0"), false),
        row(format!("{shared}@{long}"), &long, false),
        row(format!("{shared}@{upper}"), &upper, false),
        row(format!("{here}@{upper}"), head, false),
        row(format!("{here}@{head}"), base, false),
        row(format!("{here}@{base}"), base, false),
        row(
            format!("Owner/Name/.github/workflows/x.yml@{base}"),
            base,
            false,
        ),
        row(format!("{here}@@{head}"), head, false),
        row(format!("{here}@{head}@"), head, false),
        row(format!("{here}@{head}"), head, true),
        row(
            format!("Owner/Name/.github/workflows/x.yml@{head}"),
            head,
            true,
        ),
        row(format!("{shared}@{base}"), base, true),
        row(format!("{shared}@{head}"), head, true),
    ];
    for text in [&here, &shared] {
        for hex in [head, base] {
            for ats in 0..=2 {
                for place in 0..=ats + 1 {
                    let path = (0..=ats)
                        .map(|at| if at == place { hex } else { text.as_str() })
                        .collect::<Vec<_>>()
                        .join("@");
                    let covers = ats == 1 && place == 1 && (text == &shared || hex == head);
                    rows.push((
                        format!("{ats} @, hex at {place}, {text} at {hex}"),
                        path,
                        hex.to_owned(),
                        covers,
                    ));
                }
            }
        }
    }
    rows
}

#[test]
fn a_called_workflow_covers_only_when_its_path_ends_in_its_own_forty_digit_commit()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-called")?;
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    let rows = called_rows(&commits.head, &commits.base);
    let mut wrong = Vec::new();
    for (case, path, sha, covers) in &rows {
        let mut changed = world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        changed.runs["workflow_runs"][0]["referenced_workflows"] =
            json!([{"path": path, "sha": sha}]);
        let (got, gaps) = decide_beside(&commits, changed, &now, &specs)?;
        let held = if *covers {
            got == [format!("{LINT}: covered by {RUN} attempt 1")] && gaps.is_empty()
        } else {
            got.len() == 1
                && got
                    .iter()
                    .all(|word| word.starts_with(&format!("{LINT}: run ")))
                && gaps
                    == [gap_of(
                        &commits.head,
                        None,
                        "runs.workflow_runs[].referenced_workflows[].sha",
                    )]
        };
        if !held {
            wrong.push(format!(
                "{case} ({path} {sha}): got {got:?} {gaps:?}, covers {covers}"
            ));
        }
    }
    assert_eq!(
        (rows.len(), rows.iter().filter(|row| row.3).count()),
        (56, 7)
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_step_that_is_not_good_at_any_position_ends_in_run() -> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-steps")?;
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let now = now_for(&commits, &commits.head, &commits.base)?;
    let bad = [
        ("status", json!("in_progress"), "jobs.jobs[].steps[].status"),
        (
            "conclusion",
            json!("failure"),
            "jobs.jobs[].steps[].conclusion",
        ),
        (
            "conclusion",
            json!("skipped"),
            "jobs.jobs[].steps[].conclusion",
        ),
        ("conclusion", Value::Null, "jobs.jobs[].steps[].conclusion"),
    ];
    let mut wrong = Vec::new();
    for position in 0..2 {
        for (field, value, fact) in &bad {
            let mut changed = world(
                &commits,
                &[(LINT, Class::Tree)],
                Earlier::Passed,
                Shape::Whole,
                None,
            )?;
            changed.jobs["jobs"][0]["steps"][position][*field] = value.clone();
            let (got, gaps) = decide_beside(&commits, changed, &now, &specs)?;
            let want_gaps = vec![gap_of(&commits.head, Some(LINT), fact)];
            if got.len() != 1
                || !got
                    .iter()
                    .all(|word| word.starts_with(&format!("{LINT}: run ")))
                || gaps != want_gaps
            {
                wrong.push(format!(
                    "step {position} {field} {value}: got {got:?} {gaps:?}, want run {want_gaps:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

fn not_commit_ids(head: &str) -> Vec<(&'static str, String)> {
    let long: String = head.chars().chain(head.chars()).take(64).collect();
    vec![
        ("upper case", head.to_ascii_uppercase()),
        ("39 digits", head.chars().take(39).collect()),
        ("41 digits", format!("{head}0")),
        ("63 digits", long.chars().take(63).collect()),
        ("65 digits", format!("{long}0")),
        (
            "a letter outside hex",
            format!("g{}", head.chars().skip(1).collect::<String>()),
        ),
    ]
}

#[test]
fn a_candidate_or_request_base_that_is_not_a_lowercase_commit_id_reaches_no_call()
-> Result<(), Box<dyn Error>> {
    let commits = commits("stage-host-commit-id")?;
    let specs = vec![wanted(
        &commits,
        &commits.head,
        LINT,
        Class::Tree,
        vec!["src/a.txt".into()],
    )?];
    let forms = not_commit_ids(&commits.head);
    assert!(
        forms.iter().all(|(_, form)| *form != commits.head),
        "{forms:?}"
    );
    let mut wrong = Vec::new();
    for (case, form) in &forms {
        let state = Arc::new(Mutex::new(world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?));
        let fake = stand_in(Arc::clone(&state))?;
        let host = host_at(fake.address());
        let candidates = vec![form.clone()];
        let gathered = gather(&ask(&commits, &candidates, &specs), &host);
        let calls = fake.targets().len();
        if gathered.gaps != vec![gap_of(form, None, "the candidate is not a commit id")]
            || calls != 0
            || !gathered.priors.is_empty()
        {
            wrong.push(format!(
                "candidate {case}: {calls} calls, gaps {:?}",
                gathered.gaps
            ));
        }
        let mut changed = world(
            &commits,
            &[(LINT, Class::Tree)],
            Earlier::Passed,
            Shape::Whole,
            None,
        )?;
        change_at(&mut changed, "pulls[].base.sha", Some(json!(form)))?;
        let state = Arc::new(Mutex::new(changed));
        let fake = stand_in(Arc::clone(&state))?;
        let host = host_at(fake.address());
        let candidates = vec![commits.head.clone()];
        let gathered = gather(&ask(&commits, &candidates, &specs), &host);
        let seen: Vec<String> = fake.targets().into_iter().map(|call| call.target).collect();
        if !gathered.gaps.is_empty()
            || seen
                .iter()
                .any(|target| target.contains(&format!("/compare/{form}...")))
        {
            wrong.push(format!(
                "request base {case}: gaps {:?}, calls {seen:?}",
                gathered.gaps
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

fn walkable(structs: &BTreeMap<String, Vec<(String, String)>>, text: &str) -> bool {
    let plain = |inner: &str| {
        matches!(inner, "String" | "u64" | "u32" | "bool") || structs.contains_key(inner)
    };
    let wrapped = ["Option<Vec<", "Option<", "Vec<"]
        .into_iter()
        .find_map(|open| {
            let close = ">".repeat(open.matches('<').count());
            text.strip_prefix(open)
                .and_then(|rest| rest.strip_suffix(close.as_str()))
        });
    plain(wrapped.unwrap_or(text))
}

fn field_line(line: &str) -> bool {
    let renamed = line
        .strip_prefix("#[serde(rename = \"")
        .and_then(|rest| rest.strip_suffix("\")]"))
        .is_some_and(|name| !name.contains(['"', ',']));
    let field = line
        .strip_prefix("pub ")
        .unwrap_or(line)
        .strip_suffix(',')
        .and_then(|rest| rest.split_once(": "))
        .is_some_and(|(key, kind)| {
            !key.is_empty()
                && key
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
                && !kind.is_empty()
        });
    renamed || field
}

#[test]
fn every_reply_type_is_one_the_field_parser_walks() {
    let source = include_str!("../src/host.rs");
    let structs = struct_fields(source);
    let mut reachable: Vec<String> = ["Runs", "Jobs", "Compared", "Artifacts"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let mut wrong = Vec::new();
    let mut index = 0;
    while let Some(name) = reachable.get(index).cloned() {
        index += 1;
        let Some(fields) = structs.get(&name) else {
            wrong.push(format!("{name}: no struct that the field parser reads"));
            continue;
        };
        for (key, text) in fields {
            if !walkable(&structs, text) {
                wrong.push(format!(
                    "{name}.{key}: {text} is not a type the field parser walks"
                ));
            }
            let inner = text
                .trim_start_matches("Option<")
                .trim_start_matches("Vec<")
                .trim_end_matches('>');
            if structs.contains_key(inner) && !reachable.iter().any(|seen| seen == inner) {
                reachable.push(inner.to_owned());
            }
        }
    }
    let mut current: Option<&str> = None;
    for line in source.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix("pub struct ")
            .or_else(|| line.strip_prefix("struct "))
            .and_then(|rest| rest.strip_suffix(" {"))
        {
            current = Some(name);
            continue;
        }
        let Some(name) = current else {
            continue;
        };
        if line == "}" {
            current = None;
        } else if reachable.iter().any(|seen| seen == name) && !field_line(line) {
            wrong.push(format!(
                "{name}: the field parser cannot read the line {line:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(reachable.len(), 17, "{reachable:?}");
}
