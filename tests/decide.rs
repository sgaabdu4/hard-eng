mod archives;
mod fake_host;
mod scratch;
mod ws;

use fake_host::{Fake, Reply, serve};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use ws::{Repo, git, hard_eng, program, ready, repo, text};

const WORKFLOW: &str = ".github/workflows/ci.yml";
const REPO: &str = "owner/name";
const RUN: u64 = 100;
const ADDITION: &str =
    "\nexport function negateCents(value: Cents): Cents {\n  return -value;\n}\n";

struct Case {
    repo: Repo,
    project: PathBuf,
    head: String,
    tree: String,
    jobs: Vec<String>,
}

fn case_from(
    mut repo: Repo,
    folder: &str,
    change: impl FnOnce(&Repo) -> Result<(), Box<dyn Error>>,
) -> Result<Case, Box<dyn Error>> {
    fs::create_dir_all(repo.root.join(".github/workflows"))?;
    fs::write(repo.root.join(WORKFLOW), "name: ci\non:\n  pull_request:\n")?;
    git(&repo.root, &["add", WORKFLOW])?;
    git(&repo.root, &["commit", "-q", "-m", "workflow"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    change(&repo)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "change"])?;
    let head = git(&repo.root, &["rev-parse", "HEAD"])?;
    let tree = git(&repo.root, &["rev-parse", "HEAD^{tree}"])?;
    let project = repo.root.join(folder);
    let jobs = job_names_in(&project, &repo.base)?;
    Ok(Case {
        project,
        repo,
        head,
        tree,
        jobs,
    })
}

fn case(name: &str) -> Result<Case, Box<dyn Error>> {
    let case = case_from(repo(name, false)?, "", |repo| {
        repo.append("packages/shared/src/money.ts", ADDITION)
    })?;
    let base = case.repo.base.clone();
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    assert!(case.jobs.len() >= 4, "{:?}", case.jobs);
    Ok(case)
}

fn pull(head: &str, base: &str) -> Value {
    json!({
        "state": "open",
        "head": {"sha": head, "repo": {"full_name": REPO}},
        "base": {"sha": base, "repo": {"full_name": REPO}},
    })
}

fn run_json(head: &str, attempt: u32, status: &str) -> Value {
    json!({
        "id": RUN,
        "path": WORKFLOW,
        "head_sha": head,
        "event": "pull_request",
        "run_attempt": attempt,
        "status": status,
        "conclusion": "success",
        "head_repository": {"full_name": REPO},
    })
}

fn job_json(name: &str, head: &str, attempt: u32, conclusion: &str) -> Value {
    json!({
        "name": name,
        "head_sha": head,
        "run_attempt": attempt,
        "status": "completed",
        "conclusion": conclusion,
    })
}

fn record(job: &str, tree: &str, base: &str, writer: Writer, result: Outcome) -> Record {
    Record {
        kind: Kind::CheckJob { job: job.into() },
        writer,
        subject: Subject {
            tree: tree.into(),
            base: base.into(),
            paths: vec!["packages/shared/src/money.ts".into()],
        },
        inputs: "key".into(),
        result,
        evidence: Evidence::ToolReport {
            path: "report".into(),
        },
    }
}

fn ci_writer(run: u64, attempt: u32) -> Writer {
    Writer::CiRun {
        workflow: WORKFLOW.into(),
        run_id: run.to_string(),
        attempt,
    }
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

struct World {
    pulls: Vec<Value>,
    runs: Vec<Value>,
    runs_later: Option<Vec<Value>>,
    runs_link: Option<&'static str>,
    attempt: u32,
    jobs: Vec<Value>,
    artifacts: Vec<Value>,
    blobs: BTreeMap<u64, Vec<u8>>,
}

const HOSTS: [&str; 2] = ["check", "verify"];

fn host_of(job: &str) -> &'static str {
    if job == "js-test" || job == "changed-lines-covered" {
        "verify"
    } else {
        "check"
    }
}

fn artifact_json(id: u64, host: &str, run: u64, head: &str, expired: bool) -> Value {
    artifact_for(id, host, 1, run, head, expired)
}

fn artifact_for(id: u64, host: &str, attempt: u32, run: u64, head: &str, expired: bool) -> Value {
    json!({
        "id": id,
        "name": format!("records-{host}-{attempt}"),
        "expired": expired,
        "workflow_run": {"id": run, "head_sha": head},
    })
}

fn host_archive(
    case: &Case,
    host: &str,
    writer: &Writer,
    base: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut files = Vec::new();
    for job in case.jobs.iter().filter(|job| host_of(job) == host) {
        let body = record(job, &case.tree, base, writer.clone(), Outcome::Success).to_json()?;
        files.push((format!("{}/{job}.json", case.tree), body.into_bytes()));
    }
    zip_of(&files)
}

fn standard(case: &Case) -> Result<World, Box<dyn Error>> {
    let mut world = World {
        pulls: vec![pull(&case.head, &case.repo.base)],
        runs: vec![run_json(&case.head, 1, "completed")],
        runs_later: None,
        runs_link: None,
        attempt: 1,
        jobs: Vec::new(),
        artifacts: Vec::new(),
        blobs: BTreeMap::new(),
    };
    for (number, host) in HOSTS.iter().enumerate() {
        let id = 1000 + number as u64;
        world.jobs.push(job_json(host, &case.head, 1, "success"));
        world
            .artifacts
            .push(artifact_json(id, host, RUN, &case.head, false));
        world.blobs.insert(
            id,
            host_archive(case, host, &ci_writer(RUN, 1), &case.repo.base)?,
        );
    }
    Ok(world)
}

fn archive(case: &Case, job: &str, writer: Writer) -> Result<Vec<u8>, Box<dyn Error>> {
    archive_with(
        case,
        job,
        writer,
        &case.tree,
        &case.repo.base,
        Outcome::Success,
    )
}

fn archive_with(
    case: &Case,
    job: &str,
    writer: Writer,
    tree: &str,
    base: &str,
    result: Outcome,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let body = record(job, tree, base, writer, result).to_json()?;
    zip_of(&[(format!("{}/{job}.json", case.tree), body.into_bytes())])
}

fn route(world: &World, counts: &(AtomicUsize, AtomicUsize), target: &str, port: u16) -> Reply {
    let count = &counts.0;
    let path = target.split('?').next().unwrap_or(target);
    let prefix = format!("/repos/{REPO}");
    let Some(rest) = path.strip_prefix(&prefix) else {
        return match path
            .strip_prefix("/blob/")
            .and_then(|id| id.parse::<u64>().ok())
        {
            Some(id) => world
                .blobs
                .get(&id)
                .map_or_else(Reply::missing, |bytes| Reply::bytes(bytes.clone())),
            None => Reply::missing(),
        };
    };
    let jobs_path = format!("/actions/runs/{RUN}/attempts/{}/jobs", world.attempt);
    if rest == "/pulls/7" {
        let at = count
            .fetch_add(1, Ordering::SeqCst)
            .min(world.pulls.len() - 1);
        return Reply::json(&world.pulls[at]);
    }
    if rest == "/actions/runs" {
        let later = counts.1.fetch_add(1, Ordering::SeqCst) > 0;
        let runs = match (&world.runs_later, later) {
            (Some(next), true) => next,
            _ => &world.runs,
        };
        return Reply {
            links: world
                .runs_link
                .iter()
                .map(|link| (*link).to_owned())
                .collect(),
            ..Reply::json(&json!({"total_count": runs.len(), "workflow_runs": runs}))
        };
    }
    if rest == jobs_path {
        return Reply::json(&json!({"total_count": world.jobs.len(), "jobs": world.jobs}));
    }
    if rest == format!("/actions/runs/{RUN}/artifacts") {
        return Reply::json(
            &json!({"total_count": world.artifacts.len(), "artifacts": world.artifacts}),
        );
    }
    if let Some(id) = rest
        .strip_prefix("/actions/artifacts/")
        .and_then(|tail| tail.strip_suffix("/zip"))
    {
        return Reply::redirect(format!("http://127.0.0.1:{port}/blob/{id}"));
    }
    Reply::missing()
}

fn start(world: World) -> Result<Fake, Box<dyn Error>> {
    let counts = (AtomicUsize::new(0), AtomicUsize::new(0));
    Ok(serve(move |seen, port| {
        route(&world, &counts, &seen.target, port)
    })?)
}

struct Answer {
    code: Option<i32>,
    out: String,
    err: String,
}

fn ask(case: &Case, fake: &Fake, extra: &[&str]) -> Result<Answer, Box<dyn Error>> {
    ask_env(case, fake, extra, &[])
}

fn ask_env(
    case: &Case,
    fake: &Fake,
    extra: &[&str],
    env: &[(&str, &str)],
) -> Result<Answer, Box<dyn Error>> {
    let root = hard_eng::git::path_text(&case.project)?.to_owned();
    let mut command = program()?;
    command
        .args(["decide", "--repo", REPO, "--pr", "7", "--root", &root])
        .args(extra)
        .current_dir(&case.repo.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token")
        .envs(env.iter().copied());
    let out = command.output()?;
    Ok(Answer {
        code: out.status.code(),
        out: text(&out.stdout),
        err: text(&out.stderr),
    })
}

fn refused(answer: &Answer, word: &str, job: Option<&str>) {
    assert_eq!(answer.code, Some(1), "{}{}", answer.out, answer.err);
    let wanted = job.map_or_else(
        || format!("{word}: "),
        |name| format!("{word}: job {name}: "),
    );
    assert!(
        answer.err.lines().any(|line| line.starts_with(&wanted)),
        "{wanted:?} not in {}",
        answer.err
    );
}

#[test]
fn a_run_that_the_host_witnesses_with_matching_records_is_allowed() -> Result<(), Box<dyn Error>> {
    let case = case("decide-allow")?;
    let fake = start(standard(&case)?)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(
        answer.out.starts_with("hard-eng decide: allow"),
        "{}",
        answer.out
    );
    let seen = fake.targets();
    assert!(seen.len() >= 5, "{seen:?}");
    for call in &seen {
        if call.target.starts_with("/blob/") {
            assert_eq!(call.authorization, None, "{call:?}");
        } else {
            assert_eq!(
                call.authorization.as_deref(),
                Some("Bearer test-token"),
                "{call:?}"
            );
        }
    }
    let paths: Vec<&str> = seen
        .iter()
        .map(|call| call.target.split('?').next().unwrap_or(""))
        .collect();
    for wanted in [
        "/repos/owner/name/pulls/7",
        "/repos/owner/name/actions/runs",
        "/repos/owner/name/actions/runs/100/attempts/1/jobs",
        "/repos/owner/name/actions/runs/100/artifacts",
        "/repos/owner/name/actions/artifacts/1000/zip",
    ] {
        assert!(paths.contains(&wanted), "{wanted} not in {paths:?}");
    }
    assert_eq!(
        paths
            .iter()
            .filter(|path| **path == "/repos/owner/name/pulls/7")
            .count(),
        2
    );
    Ok(())
}

#[test]
fn a_record_that_claims_a_ci_writer_does_not_pass_when_the_host_says_the_job_failed()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-claim")?;
    let mut world = standard(&case)?;
    world.jobs[0] = job_json("check", &case.head, 1, "failure");
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "job-failed", Some(&case.jobs[0]));
    Ok(())
}

#[test]
fn a_record_written_by_a_person_or_a_developer_machine_or_another_workflow_is_a_forged_writer()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-forged")?;
    let job = case.jobs[0].clone();
    for writer in [
        Writer::DeveloperMachine {},
        Writer::Person {
            login: "someone".into(),
        },
        Writer::CiRun {
            workflow: ".github/workflows/other.yml".into(),
            run_id: RUN.to_string(),
            attempt: 1,
        },
    ] {
        let mut world = standard(&case)?;
        world.blobs.insert(1000, archive(&case, &job, writer)?);
        let fake = start(world)?;
        refused(&ask(&case, &fake, &[])?, "forged-writer", Some(&job));
    }
    Ok(())
}

#[test]
fn a_record_from_another_run_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-other-run")?;
    let job = case.jobs[0].clone();
    let mut world = standard(&case)?;
    world
        .blobs
        .insert(1000, archive(&case, &job, ci_writer(99, 1))?);
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "other-run", Some(&job));
    Ok(())
}

#[test]
fn a_record_of_an_older_attempt_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-older")?;
    let job = case.jobs[0].clone();
    let mut world = second_attempt(&case)?;
    world
        .blobs
        .insert(2000, archive(&case, &job, ci_writer(RUN, 1))?);
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    refused(&answer, "older-attempt", Some(&job));
    assert_eq!(
        answer.err.matches("older-attempt").count(),
        1,
        "{}",
        answer.err
    );
    Ok(())
}

#[test]
fn a_job_that_the_host_did_not_end_in_success_is_refused_with_its_own_word()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-conclusions")?;
    let job = case.jobs[0].clone();
    for (conclusion, word) in [
        ("skipped", "job-skipped"),
        ("cancelled", "job-cancelled"),
        ("neutral", "job-neutral"),
        ("failure", "job-failed"),
        ("timed_out", "job-failed"),
        ("surprise", "job-unknown-result"),
    ] {
        let mut world = standard(&case)?;
        world.jobs[0] = job_json("check", &case.head, 1, conclusion);
        let fake = start(world)?;
        refused(&ask(&case, &fake, &[])?, word, Some(&job));
    }
    Ok(())
}

#[test]
fn a_job_that_the_run_does_not_list_is_missing() -> Result<(), Box<dyn Error>> {
    let case = case("decide-missing-job")?;
    let mut world = standard(&case)?;
    world.jobs.remove(0);
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "job-missing", Some(&case.jobs[0]));
    Ok(())
}

#[test]
fn a_missing_or_expired_record_artifact_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-artifact")?;
    let job = case.jobs[0].clone();
    let mut missing = standard(&case)?;
    missing.artifacts.remove(0);
    let fake = start(missing)?;
    refused(&ask(&case, &fake, &[])?, "no-record", Some(&job));

    let mut expired = standard(&case)?;
    expired.artifacts[0] = artifact_json(1000, "check", RUN, &case.head, true);
    let fake = start(expired)?;
    refused(&ask(&case, &fake, &[])?, "record-expired", Some(&job));

    let mut other = standard(&case)?;
    other.artifacts[0] = artifact_json(1000, "check", 55, &case.head, false);
    let fake = start(other)?;
    refused(&ask(&case, &fake, &[])?, "record-unreadable", Some(&job));
    Ok(())
}

#[test]
fn a_record_for_another_tree_or_base_or_with_a_failed_result_is_refused()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-subject")?;
    let job = case.jobs[0].clone();
    let base = case.repo.base.clone();
    for (tree, base, result, word) in [
        ("0".repeat(40), base.clone(), Outcome::Success, "other-tree"),
        (
            case.tree.clone(),
            "1".repeat(40),
            Outcome::Success,
            "other-base",
        ),
        (
            case.tree.clone(),
            base,
            Outcome::Failure,
            "record-not-success",
        ),
    ] {
        let mut world = standard(&case)?;
        world.blobs.insert(
            1000,
            archive_with(&case, &job, ci_writer(RUN, 1), &tree, &base, result)?,
        );
        let fake = start(world)?;
        refused(&ask(&case, &fake, &[])?, word, Some(&job));
    }
    Ok(())
}

#[test]
fn a_change_to_a_workflow_file_is_left_to_a_person_and_names_the_file() -> Result<(), Box<dyn Error>>
{
    for (name, file) in [
        ("decide-ci-edit", WORKFLOW),
        ("decide-new-workflow", ".github/workflows/decide.yml"),
    ] {
        let case = case_from(repo(name, false)?, "", |repo| {
            repo.append("packages/shared/src/money.ts", ADDITION)?;
            fs::write(
                repo.root.join(file),
                "name: changed\non:\n  pull_request:\n",
            )?;
            Ok(())
        })?;
        let base = case.repo.base.clone();
        git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
        let fake = start(standard(&case)?)?;
        let answer = ask(&case, &fake, &[])?;
        refused(&answer, "workflow-changed", None);
        assert!(answer.err.contains("a person decides"), "{}", answer.err);
        assert!(answer.err.contains(file), "{}", answer.err);
    }
    Ok(())
}

#[test]
fn a_head_that_moved_after_the_run_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-head-moved")?;
    let mut world = standard(&case)?;
    world.pulls.push(pull(&"2".repeat(40), &case.repo.base));
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "head-moved", None);
    Ok(())
}

#[test]
fn a_base_that_moved_is_refused_in_the_host_and_in_the_record() -> Result<(), Box<dyn Error>> {
    let case = case("decide-base-moved")?;
    let mut world = standard(&case)?;
    world.pulls.push(pull(&case.head, &"3".repeat(40)));
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "base-moved", None);

    let again = world_with_other_base(&case)?;
    let fake = start(again)?;
    refused(&ask(&case, &fake, &[])?, "other-base", Some(&case.jobs[0]));
    Ok(())
}

fn world_with_other_base(case: &Case) -> Result<World, Box<dyn Error>> {
    let mut world = standard(case)?;
    for (number, host) in HOSTS.iter().enumerate() {
        world.blobs.insert(
            1000 + number as u64,
            host_archive(case, host, &ci_writer(RUN, 1), &"4".repeat(40))?,
        );
    }
    Ok(world)
}

#[test]
fn a_pull_request_from_a_fork_is_refused_before_anything_of_it_is_read()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-fork")?;
    let mut fork = pull(&"5".repeat(40), &case.repo.base);
    fork["head"]["repo"] = json!({"full_name": "someone/name"});
    let mut world = standard(&case)?;
    world.pulls = vec![fork];
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    refused(&answer, "fork", None);
    assert!(answer.err.contains("someone/name"), "{}", answer.err);
    assert_eq!(fake.targets().len(), 1, "{:?}", fake.targets());

    let mut gone = pull(&"5".repeat(40), &case.repo.base);
    gone["head"]["repo"] = Value::Null;
    let mut world = standard(&case)?;
    world.pulls = vec![gone];
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "fork", None);
    Ok(())
}

#[test]
fn a_closed_pull_request_a_pending_run_and_a_pull_request_with_no_run_are_refused()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-states")?;
    let mut closed = standard(&case)?;
    closed.pulls[0]["state"] = json!("closed");
    let fake = start(closed)?;
    refused(&ask(&case, &fake, &[])?, "not-open", None);

    let mut running = standard(&case)?;
    running.runs = vec![run_json(&case.head, 1, "in_progress")];
    let fake = start(running)?;
    refused(
        &ask(&case, &fake, &["--wait", "0"])?,
        "run-not-finished",
        None,
    );

    let mut none = standard(&case)?;
    none.runs = Vec::new();
    let fake = start(none)?;
    refused(&ask(&case, &fake, &[])?, "no-run", None);

    let mut other = standard(&case)?;
    other.runs[0]["path"] = json!(".github/workflows/other.yml");
    let fake = start(other)?;
    refused(&ask(&case, &fake, &[])?, "no-run", None);
    Ok(())
}

#[test]
fn a_missing_token_a_foreign_api_address_and_an_unknown_shape_are_refused_by_name()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-config")?;
    let fake = start(standard(&case)?)?;
    let mut command = program()?;
    let no_token = command
        .args(["decide", "--repo", REPO, "--pr", "7"])
        .current_dir(&case.repo.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .output()?;
    assert_eq!(no_token.status.code(), Some(1));
    assert!(text(&no_token.stderr).contains("GITHUB_TOKEN"));

    for address in [
        "https://evil.example",
        "http://127.0.0.1.evil.example:80",
        "http://localhost:80",
    ] {
        let answer = ask_env(&case, &fake, &[], &[("GITHUB_API_URL", address)])?;
        assert_eq!(answer.code, Some(1), "{address}");
        assert!(
            answer.err.contains("GITHUB_API_URL"),
            "{address}: {}",
            answer.err
        );
    }

    let mut odd = standard(&case)?;
    odd.pulls = vec![json!({"state": 5})];
    let fake = start(odd)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(1));
    assert!(answer.err.contains("/pulls/7"), "{}", answer.err);
    assert!(answer.err.contains("shape"), "{}", answer.err);
    Ok(())
}

#[test]
fn a_runs_reply_with_an_unread_link_header_is_refused_with_its_own_words()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-link")?;
    let mut world = standard(&case)?;
    world.runs_link = Some("<https://example.invalid/2>; rel=\"next");
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(1), "{}{}", answer.out, answer.err);
    assert!(
        answer
            .err
            .contains("the Link header of the host cannot be read"),
        "{}",
        answer.err
    );
    assert!(!answer.err.contains("names a next page"), "{}", answer.err);
    assert!(!answer.err.contains("reduce the items"), "{}", answer.err);
    Ok(())
}

#[test]
fn the_old_form_with_a_record_file_path_is_not_a_command_any_more() -> Result<(), Box<dyn Error>> {
    let case = case("decide-usage")?;
    let out = hard_eng(
        &case.repo.root,
        &["decide", "--records", "x", "--base", "y"],
    )?;
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("usage: "));
    Ok(())
}

#[test]
fn a_number_that_is_not_in_plain_decimal_spelling_is_refused_by_the_name_of_its_flag()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-numbers")?;
    for (flag, value) in [
        ("--pr", "+7"),
        ("--pr", "007"),
        ("--pr", "0"),
        ("--pr", "7x"),
        ("--pr", "-7"),
        ("--wait", "+00"),
        ("--wait", "00"),
        ("--wait", "1.5"),
    ] {
        let mut args = vec!["decide", "--repo", REPO, "--pr", "7"];
        if flag == "--pr" {
            args[4] = value;
        } else {
            args.extend(["--wait", value]);
        }
        let out = hard_eng(&case.repo.root, &args)?;
        assert_eq!(out.status.code(), Some(2), "{flag} {value}");
        assert!(
            text(&out.stderr).contains(flag),
            "{flag} {value}: {}",
            text(&out.stderr)
        );
    }
    Ok(())
}

#[test]
fn a_run_path_with_a_ref_suffix_is_not_the_supported_workflow_path() -> Result<(), Box<dyn Error>> {
    let case = case("decide-path-suffix")?;
    let mut world = standard(&case)?;
    world.runs[0]["path"] = json!(".github/workflows/ci.yml@refs/pull/7/merge");
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "no-run", None);
    Ok(())
}

#[test]
fn records_that_the_real_commands_write_in_actions_pass_the_decision() -> Result<(), Box<dyn Error>>
{
    let case = case_from(ready("decide-real")?, "", |repo| {
        fs::write(repo.root.join("NOTES.md"), "words, not code\n")?;
        Ok(())
    })?;
    let workflow_ref = format!("{REPO}/{WORKFLOW}@refs/pull/7/merge");
    let env = [
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_WORKFLOW_REF", workflow_ref.as_str()),
        ("GITHUB_RUN_ID", "100"),
        ("GITHUB_RUN_ATTEMPT", "1"),
        ("GITHUB_SHA", case.head.as_str()),
    ];
    let names: Vec<&str> = case.jobs.iter().map(String::as_str).collect();
    let base = case.repo.base.clone();

    let by_hand = case
        .repo
        .run_with_env("check", &[("GITHUB_ACTIONS", "false")])?;
    assert!(by_hand.status.success(), "{}", text(&by_hand.stderr));
    let by_hand_verify = case.repo.run("verify")?;
    assert!(
        by_hand_verify.status.success(),
        "{}",
        text(&by_hand_verify.stderr)
    );
    let written = case.repo.records(&names)?;
    assert_eq!(written.len(), names.len(), "{:?}", written.keys());
    let mut files = Vec::new();
    collect(
        &case.repo.records.join(&case.tree),
        &case.repo.records.join(&case.tree),
        &mut files,
    )?;
    let mut forged = standard(&case)?;
    for number in 0..HOSTS.len() {
        forged.blobs.insert(1000 + number as u64, zip_of(&files)?);
    }
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let fake = start(forged)?;
    refused(
        &ask(&case, &fake, &[])?,
        "forged-writer",
        Some(&case.jobs[0]),
    );
    drop(fake);

    git(&case.repo.root, &["checkout", "-q", "--detach", &case.head])?;
    let mut world = standard(&case)?;
    let root = hard_eng::git::path_text(&case.project)?.to_owned();
    for (number, command) in ["check", "verify"].into_iter().enumerate() {
        let folder = scratch::scratch(&format!("decide-real-records-{command}"))?;
        let out = program()?
            .args([
                command,
                "--base",
                &base,
                "--root",
                &root,
                "--records",
                hard_eng::git::path_text(&folder)?,
            ])
            .envs(env.iter().copied())
            .current_dir(&case.repo.root)
            .output()?;
        assert!(
            out.status.success(),
            "{}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
        let mut files = Vec::new();
        collect(&folder, &folder, &mut files)?;
        assert!(
            files
                .iter()
                .any(|(name, _)| name.ends_with(".evidence.json")),
            "no evidence file was written"
        );
        world.blobs.insert(1000 + number as u64, zip_of(&files)?);
    }
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    Ok(())
}

fn moved_repo(name: &str) -> Result<Repo, Box<dyn Error>> {
    let flat = repo(name, false)?;
    let moved = fs::read_dir(&flat.root)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<Vec<_>, _>>()?;
    fs::create_dir_all(flat.root.join("project"))?;
    for name in moved {
        if name != ".git" && name != "project" {
            git(
                &flat.root,
                &[
                    "mv",
                    name.to_str().ok_or("a name that is not UTF-8")?,
                    "project/",
                ],
            )?;
        }
    }
    git(&flat.root, &["commit", "-q", "-m", "move the project"])?;
    Ok(flat)
}

#[test]
fn a_project_in_a_folder_of_the_repository_is_judged_by_its_own_jobs() -> Result<(), Box<dyn Error>>
{
    let case = case_from(moved_repo("decide-folder")?, "project", |repo| {
        repo.append("project/packages/shared/src/money.ts", ADDITION)
    })?;
    let base = case.repo.base.clone();
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let fake = start(standard(&case)?)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    Ok(())
}

#[test]
fn a_pull_request_that_reaches_no_project_file_gets_its_own_result_and_exit_zero()
-> Result<(), Box<dyn Error>> {
    let case = case_from(moved_repo("decide-outside")?, "project", |repo| {
        fs::write(repo.root.join("OUTSIDE.md"), "not the project\n")?;
        Ok(())
    })?;
    assert!(case.jobs.is_empty(), "{:?}", case.jobs);
    let base = case.repo.base.clone();
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let fake = start(standard(&case)?)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(
        answer
            .out
            .contains("no check job is expected for these paths"),
        "{}",
        answer.out
    );
    assert!(!answer.out.contains("allow"), "{}", answer.out);
    let calls: Vec<String> = fake
        .targets()
        .iter()
        .map(|call| call.target.clone())
        .collect();
    assert!(
        calls
            .iter()
            .all(|call| call.starts_with("/repos/owner/name/pulls/7")),
        "{calls:?}"
    );
    Ok(())
}

#[test]
fn a_pull_request_that_reaches_no_project_file_is_still_refused_when_the_head_moved()
-> Result<(), Box<dyn Error>> {
    let case = case_from(moved_repo("decide-outside-moved")?, "project", |repo| {
        fs::write(repo.root.join("OUTSIDE.md"), "not the project\n")?;
        Ok(())
    })?;
    let base = case.repo.base.clone();
    git(&case.repo.root, &["checkout", "-q", "--detach", &base])?;
    let mut world = standard(&case)?;
    world.pulls.push(pull(&"2".repeat(40), &case.repo.base));
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "head-moved", None);
    Ok(())
}

fn job_names_in(project: &std::path::Path, base: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let out = hard_eng(project, &["jobs", "--base", base])?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let value: Value = serde_json::from_slice(&out.stdout)?;
    Ok(value
        .get("jobs")
        .and_then(Value::as_array)
        .ok_or("no jobs list")?
        .iter()
        .filter_map(|item| item.get("job").and_then(Value::as_str).map(str::to_owned))
        .collect())
}

#[test]
fn a_run_that_ends_while_the_program_waits_is_judged_when_it_ends() -> Result<(), Box<dyn Error>> {
    let case = case("decide-wait")?;
    let mut world = standard(&case)?;
    world.runs = vec![run_json(&case.head, 1, "in_progress")];
    world.runs_later = Some(vec![run_json(&case.head, 1, "completed")]);
    let fake = start(world)?;
    let config = hard_eng::decide::Config {
        repo: REPO.into(),
        pull: 7,
        root: case.project.clone(),
        wait: std::time::Duration::from_secs(30),
        step: std::time::Duration::from_millis(20),
    };
    let host = hard_eng::host::Host::new(fake.address(), true, "test-token".into());
    let outcome = hard_eng::decide::run(&config, &host)?;
    assert_eq!(outcome.decision, hard_eng::decision::Decision::Allow);
    let runs = fake
        .targets()
        .iter()
        .filter(|call| call.target.starts_with("/repos/owner/name/actions/runs?"))
        .count();
    assert_eq!(runs, 2);
    Ok(())
}

fn second_attempt(case: &Case) -> Result<World, Box<dyn Error>> {
    let mut world = standard(case)?;
    world.attempt = 2;
    world.runs = vec![run_json(&case.head, 2, "completed")];
    world.jobs = HOSTS
        .iter()
        .map(|host| job_json(host, &case.head, 2, "success"))
        .collect();
    let first = world.artifacts.clone();
    world.artifacts = Vec::new();
    for (number, host) in HOSTS.iter().enumerate() {
        let id = 2000 + number as u64;
        world
            .artifacts
            .push(artifact_for(id, host, 2, RUN, &case.head, false));
        world.blobs.insert(
            id,
            host_archive(case, host, &ci_writer(RUN, 2), &case.repo.base)?,
        );
    }
    world.artifacts.extend(first);
    Ok(world)
}

#[test]
fn a_rerun_reads_the_artifacts_of_its_own_attempt_and_ignores_the_earlier_ones()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-rerun")?;
    let fake = start(second_attempt(&case)?)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    Ok(())
}

#[test]
fn a_job_that_a_failed_only_rerun_carries_over_from_attempt_one_is_refused()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-carried")?;
    let mut world = second_attempt(&case)?;
    world.jobs[0] = job_json("check", &case.head, 1, "success");
    let fake = start(world)?;
    refused(
        &ask(&case, &fake, &[])?,
        "older-attempt",
        Some(&case.jobs[0]),
    );
    Ok(())
}

#[test]
fn a_ci_record_with_an_empty_run_id_and_attempt_zero_does_not_pass_on_its_own_claim()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-claim-empty")?;
    let job = case.jobs[0].clone();
    let mut forged = serde_json::to_value(record(
        &job,
        &case.tree,
        &case.repo.base,
        ci_writer(RUN, 1),
        Outcome::Success,
    ))?;
    forged["writer"]["run_id"] = json!("");
    forged["writer"]["attempt"] = json!(0);
    forged["inputs"] = json!("");
    let mut world = standard(&case)?;
    world.blobs.insert(
        1000,
        zip_of(&[(
            format!("{}/{job}.json", case.tree),
            forged.to_string().into_bytes(),
        )])?,
    );
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "record-unreadable", Some(&job));
    Ok(())
}

fn collect(
    root: &std::path::Path,
    dir: &std::path::Path,
    into: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(root, &path, into)?;
        } else {
            let name = hard_eng::git::path_text(path.strip_prefix(root)?)?.to_owned();
            into.push((name, fs::read(&path)?));
        }
    }
    Ok(())
}

#[test]
fn a_host_job_that_is_skipped_refuses_all_four_check_jobs_by_name() -> Result<(), Box<dyn Error>> {
    let case = case("decide-skipped-host")?;
    let mut world = standard(&case)?;
    world.jobs[0] = job_json("check", &case.head, 1, "skipped");
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    let checks: Vec<&String> = case
        .jobs
        .iter()
        .filter(|job| host_of(job) == "check")
        .collect();
    assert_eq!(checks.len(), 4, "{:?}", case.jobs);
    for job in checks {
        refused(&answer, "job-skipped", Some(job));
    }
    assert_eq!(
        answer.err.matches("job-skipped").count(),
        4,
        "{}",
        answer.err
    );
    Ok(())
}

#[test]
fn a_record_of_a_verify_job_found_in_the_check_artifact_is_refused() -> Result<(), Box<dyn Error>> {
    let case = case("decide-wrong-artifact")?;
    let mut world = standard(&case)?;
    let mut files = Vec::new();
    for job in case.jobs.iter().filter(|job| host_of(job) == "check") {
        let body = record(
            job,
            &case.tree,
            &case.repo.base,
            ci_writer(RUN, 1),
            Outcome::Success,
        )
        .to_json()?;
        files.push((format!("{}/{job}.json", case.tree), body.into_bytes()));
    }
    files.push((
        format!("{}/js-test.json", case.tree),
        record(
            "js-test",
            &case.tree,
            &case.repo.base,
            ci_writer(RUN, 1),
            Outcome::Success,
        )
        .to_json()?
        .into_bytes(),
    ));
    world.blobs.insert(1000, zip_of(&files)?);
    world.blobs.insert(1001, zip_of(&[])?);
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    refused(&answer, "no-record", Some("js-test"));
    refused(&answer, "no-record", Some("changed-lines-covered"));
    assert_eq!(answer.err.matches("no-record").count(), 2, "{}", answer.err);
    Ok(())
}

#[test]
fn the_decision_downloads_one_artifact_for_each_host_job_and_no_more() -> Result<(), Box<dyn Error>>
{
    let case = case("decide-two-hosts")?;
    let fake = start(standard(&case)?)?;
    assert_eq!(ask(&case, &fake, &[])?.code, Some(0));
    let downloads = fake
        .targets()
        .iter()
        .filter(|call| call.target.ends_with("/zip"))
        .count();
    assert_eq!(downloads, 2);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_temp_folder_that_is_not_valid_utf8_is_refused_by_its_bytes_before_a_folder_is_made()
-> Result<(), Box<dyn Error>> {
    use std::os::unix::ffi::OsStrExt;
    let case = case("decide-bad-tmp")?;
    let bad = std::ffi::OsStr::from_bytes(b"tmp-\xff");
    let parent = scratch::scratch("decide-bad-tmp-parent")?;
    let tmp = parent.join(bad);
    fs::create_dir_all(&tmp)?;
    let fake = start(standard(&case)?)?;
    let root = hard_eng::git::path_text(&case.project)?.to_owned();
    let out = program()?
        .args(["decide", "--repo", REPO, "--pr", "7", "--root", &root])
        .current_dir(&case.repo.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token")
        .env("TMPDIR", &tmp)
        .output()?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    let errors = text(&out.stderr);
    assert!(errors.contains("not valid UTF-8"), "{errors}");
    assert!(errors.contains("\\xff"), "{errors}");
    assert_eq!(fs::read_dir(&tmp)?.count(), 0);
    Ok(())
}

#[test]
fn a_pull_request_that_is_open_at_the_first_read_and_closed_at_the_second_is_refused()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-closed-late")?;
    let mut world = standard(&case)?;
    let mut closed = pull(&case.head, &case.repo.base);
    closed["state"] = json!("closed");
    world.pulls.push(closed);
    let fake = start(world)?;
    refused(&ask(&case, &fake, &[])?, "not-open", None);

    let mut forked = standard(&case)?;
    let mut moved = pull(&case.head, &case.repo.base);
    moved["head"]["repo"] = json!({"full_name": "someone/name"});
    forked.pulls.push(moved);
    let fake = start(forked)?;
    refused(&ask(&case, &fake, &[])?, "fork", None);
    Ok(())
}

#[test]
fn a_wait_ends_when_its_time_is_over_and_asks_for_no_jobs_of_an_unfinished_run()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-wait-over")?;
    let mut world = standard(&case)?;
    world.runs = vec![run_json(&case.head, 1, "in_progress")];
    let fake = start(world)?;
    let started = std::time::Instant::now();
    let answer = ask(&case, &fake, &["--wait", "1"])?;
    let took = started.elapsed();
    refused(&answer, "run-not-finished", None);
    assert!(took < std::time::Duration::from_secs(6), "{took:?}");
    assert!(
        fake.targets()
            .iter()
            .all(|call| !call.target.contains("/jobs")),
        "{:?}",
        fake.targets()
    );
    Ok(())
}

#[test]
fn analyzer_report_is_required_by_the_merge_decision() -> Result<(), Box<dyn Error>> {
    let case = case_from(repo("analyzer-decision", false)?, "app", |repo| {
        fs::create_dir_all(repo.root.join("app/lib"))?;
        fs::write(repo.root.join("app/pubspec.yaml"), "name: app\n")?;
        fs::write(repo.root.join("app/lib/app.dart"), "int value = 1;\n")?;
        Ok(())
    })?;
    assert_eq!(case.jobs, ["dart-analyze"]);
    let clean = br#"{"version":1,"diagnostics":[]}"#;
    let record = record(
        "dart-analyze",
        &case.tree,
        &case.repo.base,
        ci_writer(RUN, 1),
        Outcome::Success,
    );
    for body in [
        None,
        Some(&b"{"[..]),
        Some(&br#"{"version":1,"diagnostics":[{}]}"#[..]),
        Some(&clean[..]),
    ] {
        let mut world = standard(&case)?;
        let mut files = vec![("dart-analyze.json".into(), record.to_json()?.into_bytes())];
        if let Some(bytes) = body {
            files.push(("dart-analyze.report.json".into(), bytes.to_vec()));
        }
        world.blobs.insert(1000, zip_of(&files)?);
        let fake = start(world)?;
        let answer = ask(&case, &fake, &[])?;
        assert_eq!(
            answer.code,
            Some(if body == Some(&clean[..]) { 0 } else { 1 }),
            "{}{}",
            answer.out,
            answer.err
        );
    }
    Ok(())
}

#[test]
fn an_archive_that_is_too_large_doubled_or_damaged_is_refused_as_unreadable()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-archives")?;
    let checks: Vec<&String> = case
        .jobs
        .iter()
        .filter(|job| host_of(job) == "check")
        .collect();
    let job = (*checks.first().ok_or("a job of the check host")?).clone();
    let written = |name: &str, result: Outcome| {
        record(name, &case.tree, &case.repo.base, ci_writer(RUN, 1), result).to_json()
    };
    let mut good = Vec::new();
    for name in &checks {
        good.push((
            format!("{}/{name}.json", case.tree),
            written(name, Outcome::Success)?.into_bytes(),
        ));
    }
    let failed = written(&job, Outcome::Failure)?;
    let mut world = standard(&case)?;
    world.blobs.insert(1000, archives::at_limit(&good)?);
    let fake = start(world)?;
    let answer = ask(&case, &fake, &[])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    drop(fake);
    let wanted = format!("record-unreadable: job {job}: ");
    let mut wrong = Vec::new();
    for (fact, blob, word) in archives::broken(&good, failed.as_bytes())? {
        let mut world = standard(&case)?;
        world.blobs.insert(1000, blob);
        let fake = start(world)?;
        let answer = ask(&case, &fake, &[])?;
        let reason = format!("the archive is not read: {word}");
        if answer.code != Some(1)
            || !answer
                .err
                .lines()
                .any(|line| line.starts_with(&wanted) && line.ends_with(&reason))
        {
            wrong.push(format!(
                "{fact} ({word}): {:?} {}{}",
                answer.code, answer.out, answer.err
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}
