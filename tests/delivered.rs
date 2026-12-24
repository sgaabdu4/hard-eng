mod command;
mod fake_host;
mod scratch;

use command::program;
use fake_host::{Reply, serve};
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const WORKFLOW: &str = ".github/workflows/ci.yml";
const REPO: &str = "owner/name";
const BRANCH: &str = "release/next";

type Tested = Result<(), Box<dyn Error>>;

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn commit(root: &Path, files: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
    for (path, body) in files {
        fs::write(root.join(path), body)?;
    }
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "--allow-empty", "-m", "step"])?;
    git(root, &["rev-parse", "HEAD"])
}

/// The base holds `a` and `b` with 1, and the merged commit of the pull request sets both to 2.
fn merged(name: &str) -> Result<(PathBuf, String), Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    git(&root, &["init", "-q"])?;
    commit(&root, &[("a.txt", "1\n"), ("b.txt", "1\n")])?;
    let merge = commit(&root, &[("a.txt", "2\n"), ("b.txt", "2\n")])?;
    Ok((root, merge))
}

fn run(id: u64, commit: &str, status: &str, conclusion: Option<&str>) -> Value {
    json!({
        "id": id, "path": WORKFLOW, "head_sha": commit, "event": "push", "run_attempt": 1,
        "status": status, "conclusion": conclusion, "head_branch": BRANCH,
        "head_repository": {"full_name": REPO},
    })
}

fn passed(id: u64, commit: &str) -> Value {
    run(id, commit, "completed", Some("success"))
}

fn failed(id: u64, commit: &str) -> Value {
    run(id, commit, "completed", Some("failure"))
}

fn cancelled(id: u64, commit: &str) -> Value {
    run(id, commit, "completed", Some("cancelled"))
}

#[derive(Clone)]
struct World {
    pull: Value,
    /// One list of runs for each question about the merged commit; the last one stays.
    runs: Vec<Vec<Value>>,
    jobs: Vec<(u64, Vec<(&'static str, &'static str)>)>,
    next_page: bool,
    /// Answers each list of runs in place of the list itself.
    odd: Option<&'static str>,
}

fn world(merge: &str, runs: Vec<Value>) -> World {
    World {
        pull: json!({
            "state": "closed", "merged": true, "merge_commit_sha": merge,
            "commits": 1, "changed_files": 2,
            "base": {"ref": BRANCH, "repo": {"full_name": REPO}},
        }),
        runs: vec![runs],
        jobs: Vec::new(),
        next_page: false,
        odd: None,
    }
}

fn answer(world: &World, asked: &AtomicUsize, target: &str) -> Reply {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let Some(rest) = path.strip_prefix("/repos/owner/name") else {
        return Reply::missing();
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let now = || {
        let at = asked.load(Ordering::SeqCst).saturating_sub(1);
        world.runs.get(at.min(world.runs.len() - 1))
    };
    let listed = |runs: Vec<Value>| {
        let mut reply = Reply::json(&json!({"total_count": runs.len(), "workflow_runs": runs}));
        if world.next_page {
            reply.links = vec!["<http://127.0.0.1:9/?page=2>; rel=\"next\"".into()];
        }
        reply
    };
    match parts.as_slice() {
        ["", "pulls", "7"] => Reply::json(&world.pull),
        ["", "pulls", "7", "files"] => {
            Reply::json(&json!([{"filename": "a.txt"}, {"filename": "b.txt"}]))
        }
        ["", "actions", "runs"] if world.odd == Some("redirect") => {
            Reply::redirect("http://127.0.0.1:9/elsewhere".into())
        }
        ["", "actions", "runs"] if world.odd.is_some() => Reply::bytes(b"<html>".to_vec()),
        ["", "actions", "runs"] => {
            if let Some(commit) = query
                .split('&')
                .find_map(|one| one.strip_prefix("head_sha="))
            {
                asked.fetch_add(1, Ordering::SeqCst);
                let own = now().into_iter().flatten();
                listed(
                    own.filter(|run| run["head_sha"] == commit)
                        .cloned()
                        .collect(),
                )
            } else {
                let mut all: Vec<Value> = now().cloned().unwrap_or_default();
                all.sort_by_key(|run| std::cmp::Reverse(run["id"].as_u64()));
                listed(all)
            }
        }
        ["", "actions", "runs", id, "attempts", _, "jobs"] => {
            let named = world.jobs.iter().find(|(run, _)| run.to_string() == *id);
            let jobs = named.map_or_else(
                || {
                    vec![
                        ("check", "success"),
                        ("verify", "success"),
                        ("stage", "skipped"),
                    ]
                },
                |(_, jobs)| jobs.clone(),
            );
            let commit = world
                .runs
                .iter()
                .flatten()
                .find(|run| run["id"].as_u64() == id.parse().ok())
                .map(|run| run["head_sha"].clone());
            let jobs: Vec<Value> = jobs
                .iter()
                .map(|(name, conclusion)| {
                    json!({"name": name, "head_sha": commit, "run_attempt": 1,
                        "status": "completed", "conclusion": conclusion})
                })
                .collect();
            Reply::json(&json!({"total_count": jobs.len(), "jobs": jobs}))
        }
        _ => Reply::missing(),
    }
}

struct Answer {
    code: Option<i32>,
    out: String,
    err: String,
    calls: Vec<String>,
}

impl Answer {
    fn all(&self) -> String {
        format!("{}{}", self.out, self.err)
    }

    fn is(&self, code: i32, words: &[&str]) -> &Answer {
        assert_eq!(self.code, Some(code), "{}", self.all());
        for part in words {
            assert!(self.all().contains(part), "{part:?} not in {}", self.all());
        }
        if code != 0 {
            assert_eq!(self.out, "", "{}", self.err);
        }
        self
    }

    fn lacks(&self, part: &str) -> &Answer {
        assert!(!self.all().contains(part), "{part:?} in {}", self.all());
        self
    }
}

fn ask(root: &Path, world: World, more: &[&str]) -> Result<Answer, Box<dyn Error>> {
    let asked = AtomicUsize::new(0);
    let fake = serve(move |call, _| answer(&world, &asked, &call.target))?;
    let out = program()?
        .args(["delivered", "--repo", REPO, "--pr", "7"])
        .args(more)
        .current_dir(root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token")
        .output()?;
    let answer = Answer {
        code: out.status.code(),
        out: String::from_utf8(out.stdout)?,
        err: String::from_utf8(out.stderr)?,
        calls: fake.targets().into_iter().map(|call| call.target).collect(),
    };
    assert!(!answer.all().contains("test-token"));
    Ok(answer)
}

#[test]
fn a_merged_pull_request_with_a_passing_push_run_is_delivered() -> Tested {
    let (root, merge) = merged("delivered-pass")?;
    let mut again = passed(101, &merge);
    again["run_attempt"] = json!(2);
    let mut given = world(&merge, vec![failed(100, &merge), again]);
    given.jobs = vec![];
    let told = ask(&root, given, &[])?;
    told.is(
        0,
        &[
            "passed: pull request 7 of owner/name",
            "run 101 attempt 2",
            &merge,
            "job check succeeded",
            "job verify succeeded",
        ],
    );
    assert!(
        told.calls
            .iter()
            .any(|call| call.contains("/101/attempts/2/jobs")),
        "{:?}",
        told.calls
    );
    Ok(())
}

#[test]
fn a_pull_request_that_is_not_merged_is_refused_with_the_next_step() -> Tested {
    let (root, merge) = merged("delivered-open")?;
    for (state, words) in [
        ("open", "hard-eng merge"),
        ("closed", "closed and not merged"),
    ] {
        let mut given = world(&merge, vec![passed(100, &merge)]);
        given.pull["state"] = json!(state);
        given.pull["merged"] = json!(false);
        ask(&root, given, &[])?.is(1, &["not-merged: ", words, "Next step: "]);
    }
    Ok(())
}

#[test]
fn a_run_of_another_pull_request_on_the_merge_commit_is_neither_proof_nor_failure() -> Tested {
    let (root, merge) = merged("delivered-other-event")?;
    let other = |id: u64, conclusion: &str| {
        let mut run = run(id, &merge, "completed", Some(conclusion));
        run["event"] = json!("pull_request");
        run
    };
    let mut branch = failed(103, &merge);
    branch["head_branch"] = json!("main");
    let mut workflow = failed(104, &merge);
    workflow["path"] = json!(".github/workflows/other.yml");
    let given = world(
        &merge,
        vec![passed(100, &merge), other(102, "failure"), branch, workflow],
    );
    ask(&root, given, &[])?.is(0, &["run 100 attempt 1"]);
    let given = world(&merge, vec![other(102, "success")]);
    ask(&root, given, &[])?
        .is(1, &["waiting: ", "no push run"])
        .lacks("passed");
    Ok(())
}

#[test]
fn a_run_that_has_not_ended_is_waiting_and_never_failed() -> Tested {
    let (root, merge) = merged("delivered-pending")?;
    for (runs, words) in [
        (vec![], "no push run"),
        (vec![run(100, &merge, "queued", None)], "queued"),
        (vec![run(100, &merge, "in_progress", None)], "in_progress"),
    ] {
        ask(&root, world(&merge, runs), &[])?
            .is(1, &["waiting: ", words])
            .lacks("failed");
    }
    Ok(())
}

#[test]
fn a_skipped_host_job_passes_only_when_the_stage_job_succeeded() -> Tested {
    let (root, merge) = merged("delivered-skipped")?;
    let given = |jobs: Vec<(&'static str, &'static str)>| {
        let mut given = world(&merge, vec![passed(100, &merge)]);
        given.jobs = vec![(100, jobs)];
        given
    };
    let covered = vec![
        ("check", "skipped"),
        ("verify", "success"),
        ("stage", "success"),
    ];
    ask(&root, given(covered), &[])?.is(
        0,
        &["job check skipped, which the workflow does only when job stage said covered or nothing"],
    );
    for (jobs, words) in [
        (
            vec![
                ("check", "skipped"),
                ("verify", "success"),
                ("stage", "failure"),
            ],
            "job check was skipped",
        ),
        (
            vec![("check", "success"), ("verify", "skipped")],
            "job verify was skipped",
        ),
        (vec![("check", "success")], "no job verify"),
        (
            vec![
                ("check", "success"),
                ("check", "success"),
                ("verify", "success"),
            ],
            "two jobs",
        ),
        (
            vec![("check", "failure"), ("verify", "success")],
            "job check ended in failure",
        ),
    ] {
        ask(&root, given(jobs), &[])?
            .is(1, &["failed: ", words])
            .lacks("passed");
    }
    Ok(())
}

#[test]
fn a_cancelled_run_is_told_and_a_later_commit_that_holds_the_merge_stands_for_it() -> Tested {
    let (root, merge) = merged("delivered-cancelled")?;
    let later = commit(&root, &[("c.txt", "1\n")])?;
    let given = world(&merge, vec![cancelled(100, &merge), passed(101, &later)]);
    ask(&root, given, &[])?.is(0, &["run 100", "was cancelled", "later commit", &later]);
    git(&root, &["checkout", "-q", "--orphan", "lone"])?;
    let lone = commit(&root, &[("c.txt", "2\n")])?;
    let given = world(&merge, vec![cancelled(100, &merge), passed(101, &lone)]);
    ask(&root, given, &[])?
        .is(1, &["cancelled: ", "does not hold the merge commit"])
        .lacks("passed");
    Ok(())
}

#[test]
fn a_failed_later_commit_does_not_end_the_search() -> Tested {
    let (root, merge) = merged("delivered-later")?;
    let red = commit(&root, &[("c.txt", "1\n")])?;
    let green = commit(&root, &[("c.txt", "2\n")])?;
    for first in [failed(100, &merge), cancelled(100, &merge)] {
        let runs = vec![first, failed(101, &red), passed(102, &green)];
        ask(&root, world(&merge, runs), &[])?.is(0, &["run 101", &red, "run 102", &green]);
    }
    let running = run(102, &green, "in_progress", None);
    let runs = vec![failed(100, &merge), failed(101, &red), running];
    ask(&root, world(&merge, runs), &[])?.is(1, &["waiting: ", "in_progress", &green]);
    let runs = vec![failed(100, &merge), failed(101, &red)];
    ask(&root, world(&merge, runs), &[])?.is(1, &["failed: ", &red]);
    Ok(())
}

#[test]
fn a_later_commit_that_reverts_every_path_does_not_count_and_a_partly_back_path_is_named() -> Tested
{
    let (root, merge) = merged("delivered-revert")?;
    let reverted = commit(&root, &[("a.txt", "1\n"), ("b.txt", "1\n")])?;
    let runs = vec![failed(100, &merge), passed(101, &reverted)];
    ask(&root, world(&merge, runs.clone()), &[])?
        .is(1, &["failed: ", "reverted: ", &reverted])
        .lacks("passed");
    let partly = commit(&root, &[("b.txt", "2\n")])?;
    let runs = vec![runs[0].clone(), runs[1].clone(), passed(102, &partly)];
    ask(&root, world(&merge, runs), &[])?.is(0, &["partly-back: ", "a.txt", &partly]);
    Ok(())
}

#[test]
fn a_cancelled_run_with_no_newer_run_is_not_waited_for() -> Tested {
    let (root, merge) = merged("delivered-no-newer")?;
    let started = Instant::now();
    let given = world(&merge, vec![cancelled(100, &merge)]);
    ask(&root, given, &["--wait", "600"])?.is(1, &["cancelled: ", "no newer push run"]);
    assert!(started.elapsed() < Duration::from_secs(60));
    Ok(())
}

#[test]
fn a_wait_prints_one_line_for_each_new_reason() -> Tested {
    let (root, merge) = merged("delivered-wait")?;
    let mut given = world(&merge, vec![]);
    let queued = vec![run(100, &merge, "queued", None)];
    given.runs = vec![queued.clone(), queued, vec![passed(100, &merge)]];
    let told = ask(&root, given, &["--wait", "90"])?;
    told.is(0, &["passed: "]);
    assert_eq!(told.err.matches("waiting: ").count(), 1, "{}", told.err);
    assert!(told.err.contains("queued"), "{}", told.err);
    Ok(())
}

#[test]
fn a_release_into_the_default_branch_is_judged_by_its_own_push_run() -> Tested {
    let (root, merge) = merged("delivered-release")?;
    let mut on_main = passed(100, &merge);
    on_main["head_branch"] = json!("main");
    let mut given = world(&merge, vec![on_main, failed(101, &merge)]);
    given.pull["base"]["ref"] = json!("main");
    ask(&root, given, &[])?.is(0, &["on main", "run 100"]);
    Ok(())
}

#[test]
fn a_list_of_runs_that_is_cut_is_refused_by_name() -> Tested {
    let (root, merge) = merged("delivered-cut")?;
    let mut given = world(&merge, vec![passed(100, &merge)]);
    given.next_page = true;
    ask(&root, given, &[])?.is(
        1,
        &["GET /repos/owner/name/actions/runs", "not read in full"],
    );
    Ok(())
}

#[test]
fn a_reply_that_moves_or_cannot_be_read_is_never_a_pass() -> Tested {
    let (root, merge) = merged("delivered-odd")?;
    for (odd, words) in [("redirect", "answered 302"), ("garbled", "not in a shape")] {
        let mut given = world(&merge, vec![passed(100, &merge)]);
        given.odd = Some(odd);
        ask(&root, given, &[])?.is(1, &[words]).lacks("passed");
    }
    Ok(())
}

#[test]
fn a_later_commit_that_the_checkout_lacks_is_told_with_the_fetch_step() -> Tested {
    let (root, merge) = merged("delivered-unfetched")?;
    let absent = "c".repeat(40);
    let runs = vec![failed(100, &merge), passed(101, &absent)];
    ask(&root, world(&merge, runs), &["--wait", "600"])?.is(
        1,
        &[
            "not-in-checkout: ",
            &absent,
            "git fetch origin release/next",
        ],
    );
    Ok(())
}

#[test]
fn a_wrong_delivered_command_line_asks_the_host_nothing() -> Tested {
    let (root, merge) = merged("delivered-words")?;
    for (more, words) in [
        (
            &["--method", "merge"][..],
            "--method is not a flag of delivered",
        ),
        (&["--wait", "-1"], "--wait is"),
    ] {
        let told = ask(&root, world(&merge, vec![]), more)?;
        told.is(2, &[words, "usage: hard-eng"]);
        assert_eq!(told.calls.len(), 0, "{:?}", told.calls);
    }
    Ok(())
}
