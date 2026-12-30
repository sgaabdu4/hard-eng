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
    /// The `Link` header and the runs of the page of the branch, in place of each run.
    branch_page: Option<(&'static str, Vec<Value>)>,
    /// The commit of each job, in place of the commit of its run.
    job_commit: Option<&'static str>,
    /// The status of each job, in place of `completed`.
    job_status: Option<&'static str>,
    /// The list for a commit also holds runs of other commits.
    unfiltered: bool,
    /// The `Link` header and the files of each page, in place of one page with both files.
    file_pages: Vec<(Option<&'static str>, Value)>,
    /// Answers each list of runs in place of the list itself.
    odd: Option<&'static str>,
    /// Each issue number with its state, and if it is a pull request.
    issues: Vec<(u64, &'static str, bool)>,
    /// The pages of the commits of the pull request.
    commit_pages: Vec<(Option<&'static str>, Vec<&'static str>)>,
    /// The `Link` header and the requests that brought each commit.
    brought: Vec<(&'static str, Option<&'static str>, Value)>,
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
        branch_page: None,
        job_commit: None,
        job_status: None,
        unfiltered: false,
        file_pages: Vec::new(),
        odd: None,
        issues: Vec::new(),
        commit_pages: Vec::new(),
        brought: Vec::new(),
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
    let page = query
        .split('&')
        .find_map(|one| one.strip_prefix("page="))
        .and_then(|page| page.parse::<usize>().ok())
        .unwrap_or(1);
    match parts.as_slice() {
        [""] => Reply::json(&json!({"default_branch": "main"})),
        ["", "pulls", "7"] => Reply::json(&world.pull),
        ["", "pulls", "7", "commits"] if !world.commit_pages.is_empty() => {
            let (link, shas) = &world.commit_pages[(page - 1).min(world.commit_pages.len() - 1)];
            let shas: Vec<Value> = shas.iter().map(|sha| json!({"sha": sha})).collect();
            let mut reply = Reply::json(&json!(shas));
            reply.links.extend(link.map(str::to_owned));
            reply
        }
        ["", "commits", sha, "pulls"] => {
            match world.brought.iter().find(|(commit, ..)| commit == sha) {
                Some((_, link, pulls)) => {
                    let mut reply = Reply::json(pulls);
                    reply.links.extend(link.map(str::to_owned));
                    reply
                }
                None => Reply::missing(),
            }
        }
        ["", "issues", number] => {
            let found = world.issues.iter().find(|(n, ..)| n.to_string() == *number);
            found.map_or_else(Reply::missing, |(n, state, is_pull)| {
                let mut issue = json!({"number": n, "state": state});
                if *is_pull {
                    issue["pull_request"] = json!({});
                }
                Reply::json(&issue)
            })
        }
        ["", "pulls", "7", "files"] if !world.file_pages.is_empty() => {
            let (link, files) = &world.file_pages[(page - 1).min(world.file_pages.len() - 1)];
            let mut reply = Reply::json(files);
            reply.links.extend(link.map(str::to_owned));
            reply
        }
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
                    own.filter(|run| world.unfiltered || run["head_sha"] == commit)
                        .cloned()
                        .collect(),
                )
            } else {
                let page = world.branch_page.clone();
                let (link, mut all) = match page {
                    Some((link, runs)) => (Some(link), runs),
                    None => (None, now().cloned().unwrap_or_default()),
                };
                all.sort_by_key(|run| std::cmp::Reverse(run["id"].as_u64()));
                let mut reply = listed(all);
                reply.links.extend(link.map(str::to_owned));
                reply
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
            let commit = world.job_commit.map(|other| json!(other)).or(commit);
            let status = world.job_status.unwrap_or("completed");
            let jobs: Vec<Value> = jobs
                .iter()
                .map(|(name, conclusion)| {
                    json!({"name": name, "head_sha": commit, "run_attempt": 1,
                        "status": status, "conclusion": conclusion})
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
    let words = [&["delivered", "--repo", REPO, "--pr", "7"], more].concat();
    told(root, world, &words)
}

fn told(root: &Path, world: World, words: &[&str]) -> Result<Answer, Box<dyn Error>> {
    let asked = AtomicUsize::new(0);
    let fake = serve(move |call, _| answer(&world, &asked, &call.target))?;
    let out = program()?
        .args(words)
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
    for call in fake.targets() {
        assert!(call.request.starts_with("GET "), "{}", call.request);
    }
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
            "not-looked-at: pull request 7 of owner/name",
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
fn a_cancelled_run_is_told_and_a_later_commit_that_judged_its_files_again_stands_for_it() -> Tested
{
    let (root, merge) = merged("delivered-cancelled")?;
    let later = commit(&root, &[("a.txt", "3\n"), ("b.txt", "3\n")])?;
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
    let green = commit(&root, &[("a.txt", "3\n"), ("b.txt", "3\n")])?;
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

/// The run of a push judges the change of that push alone.
#[test]
fn a_later_run_that_judged_other_files_is_no_proof() -> Tested {
    let (root, merge) = merged("delivered-narrow")?;
    let other = commit(&root, &[("c.txt", "1\n")])?;
    let first = commit(&root, &[("a.txt", "3\n")])?;
    for (red, word) in [
        (failed(100, &merge), "failed: "),
        (cancelled(100, &merge), "cancelled: "),
    ] {
        let mut runs = vec![red, passed(101, &other)];
        ask(&root, world(&merge, runs.clone()), &[])?
            .is(1, &[word, "a.txt, b.txt", "hard-eng check --base"])
            .lacks("is delivered");
        runs.push(passed(102, &first));
        ask(&root, world(&merge, runs), &[])?
            .is(1, &[word, "not judged again: b.txt"])
            .lacks("is delivered");
    }

    let second = commit(&root, &[("b.txt", "3\n")])?;
    let both = vec![
        failed(100, &merge),
        passed(102, &first),
        passed(103, &second),
    ];
    ask(&root, world(&merge, both), &[])?.is(0, &["not-looked-at: ", &second]);
    let again = commit(&root, &[("a.txt", "4\n")])?;
    let third = commit(&root, &[("b.txt", "4\n")])?;
    let broken = vec![
        failed(100, &merge),
        passed(102, &first),
        failed(103, &again),
        passed(104, &third),
    ];
    ask(&root, world(&merge, broken), &[])?.is(1, &["failed: ", "not judged again: a.txt"]);

    // The last commit of a push hides the commits that came with it, and one of these broke `b.txt`.
    commit(&root, &[("b.txt", "bad\n")])?;
    let red = commit(&root, &[("c.txt", "2\n")])?;
    let last = commit(&root, &[("a.txt", "5\n")])?;
    for between in [vec![failed(105, &red)], vec![]] {
        let mut runs = vec![failed(100, &merge), passed(104, &third)];
        runs.extend(between);
        runs.push(passed(106, &last));
        ask(&root, world(&merge, runs), &[])?.is(1, &["failed: ", "not judged again: b.txt"]);
    }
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
    told.is(0, &["not-looked-at: "]);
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

#[test]
fn a_pull_request_run_or_job_of_elsewhere_is_no_pass() -> Tested {
    let (root, merge) = merged("delivered-elsewhere")?;
    let mut given = world(&merge, vec![passed(100, &merge)]);
    given.pull["base"]["repo"]["full_name"] = json!("other/name");
    ask(&root, given, &[])?.is(1, &["other-repository: "]);
    let mut given = world(&merge, vec![passed(100, &merge)]);
    given.pull["merge_commit_sha"] = json!("HEAD");
    ask(&root, given, &[])?.is(1, &["merged-not-read: "]);
    let mut foreign = passed(100, &merge);
    foreign["head_repository"]["full_name"] = json!("other/name");
    ask(&root, world(&merge, vec![foreign]), &[])?.is(1, &["waiting: ", "no push run"]);
    let mut given = world(&merge, vec![passed(100, &merge)]);
    given.job_commit = Some("0000000000000000000000000000000000000000");
    ask(&root, given, &[])?.is(1, &["failed: ", "ran for another commit"]);
    Ok(())
}

#[test]
fn a_list_that_does_not_reach_far_enough_is_no_judgement() -> Tested {
    let (root, merge) = merged("delivered-short")?;
    let later = commit(&root, &[("c.txt", "1\n")])?;
    let runs = vec![failed(100, &merge), passed(101, &later)];
    let mut given = world(&merge, runs.clone());
    given.pull["changed_files"] = json!(3);
    ask(&root, given, &[])?.is(1, &["files-not-read: "]);
    let mut given = world(&merge, runs.clone());
    given.branch_page = Some(("no link", runs.clone()));
    ask(&root, given, &[])?.is(1, &["not read in full"]);
    let mut given = world(&merge, runs);
    given.branch_page = Some((
        "<http://127.0.0.1:9/?page=2>; rel=\"next\"",
        vec![passed(101, &later)],
    ));
    ask(&root, given, &[])?.is(1, &["not read in full"]);
    Ok(())
}

const NEXT: &str = "<http://127.0.0.1:9/?page=2>; rel=\"next\"";

/// A failed run of the merged commit and a passing one of a commit that takes both files back.
fn taken_back(name: &str) -> Result<(PathBuf, World), Box<dyn Error>> {
    let (root, merge) = merged(name)?;
    let reverted = commit(&root, &[("a.txt", "1\n"), ("b.txt", "1\n")])?;
    let runs = vec![failed(100, &merge), passed(101, &reverted)];
    Ok((root, world(&merge, runs)))
}

#[test]
fn the_files_of_each_page_count_and_a_list_that_is_cut_is_refused() -> Tested {
    let (root, mut given) = taken_back("delivered-pages")?;
    let a = json!([{"filename": "a.txt"}]);
    let b = json!([{"filename": "b.txt"}]);
    given.file_pages = vec![(Some(NEXT), a.clone()), (None, b)];
    let told = ask(&root, given.clone(), &[])?;
    told.is(1, &["reverted: "]).lacks("files-not-read");
    let both = json!([{"filename": "a.txt"}, {"filename": "b.txt"}]);
    given.file_pages = vec![(Some("<http://127.0.0.1:9/?page=2>; rel=\"next"), both)];
    ask(&root, given.clone(), &[])?.is(1, &["not read in full"]);
    given.file_pages = vec![(Some(NEXT), a)];
    let told = ask(&root, given, &[])?;
    told.is(1, &["more than 30 pages"]);
    Ok(())
}

#[test]
fn only_the_newest_run_of_a_later_commit_counts() -> Tested {
    let (root, merge) = merged("delivered-newest")?;
    let later = commit(&root, &[("c.txt", "1\n")])?;
    let runs = vec![
        failed(100, &merge),
        passed(101, &later),
        failed(102, &later),
    ];
    ask(&root, world(&merge, runs), &[])?
        .is(1, &["failed: ", "run 102"])
        .lacks("passed: ");
    Ok(())
}

#[test]
fn a_job_that_did_not_end_is_no_pass() -> Tested {
    let (root, merge) = merged("delivered-job-open")?;
    let mut given = world(&merge, vec![passed(100, &merge)]);
    given.job_status = Some("in_progress");
    ask(&root, given, &[])?.is(1, &["failed: ", "did not end"]);
    Ok(())
}

#[test]
fn a_run_of_another_commit_in_the_list_of_the_merged_one_is_not_its_run() -> Tested {
    let (root, merge) = merged("delivered-other-commit")?;
    let later = commit(&root, &[("c.txt", "1\n")])?;
    let mut given = world(&merge, vec![passed(101, &later)]);
    given.unfiltered = true;
    ask(&root, given, &[])?.is(1, &["waiting: ", "no push run"]);
    Ok(())
}

#[test]
fn a_content_from_before_the_commits_of_the_request_is_not_a_revert() -> Tested {
    let root = scratch::scratch("delivered-older")?;
    git(&root, &["init", "-q"])?;
    let oldest = [("a.txt", "0\n"), ("b.txt", "0\n")];
    commit(&root, &oldest)?;
    commit(&root, &[("a.txt", "1\n"), ("b.txt", "1\n")])?;
    let merge = commit(&root, &[("a.txt", "2\n"), ("b.txt", "2\n")])?;
    let later = commit(&root, &oldest)?;
    let runs = vec![failed(100, &merge), passed(101, &later)];
    ask(&root, world(&merge, runs), &[])?
        .is(0, &["not-looked-at: ", &later])
        .lacks("reverted");
    Ok(())
}

/// A merged release into the default branch with this body, whose push run passed.
fn released(name: &str, body: &str) -> Result<(PathBuf, World), Box<dyn Error>> {
    let (root, merge) = merged(name)?;
    let mut run = passed(100, &merge);
    run["head_branch"] = json!("main");
    let mut given = world(&merge, vec![run]);
    given.pull["base"]["ref"] = json!("main");
    given.pull["body"] = json!(body);
    Ok((root, given))
}

#[test]
fn a_release_with_an_issue_of_its_closing_lines_still_open_is_not_delivered() -> Tested {
    let body = "Closes #3\nfixes: #4\nRefs #5\n\n`Closes #6`\n";
    let (root, mut given) = released("delivered-issues", body)?;
    given.issues = vec![(3, "open", false), (4, "closed", false)];
    ask(&root, given.clone(), &[])?
        .is(1, &["issues-open: ", "#3", "Next step: "])
        .lacks("#4")
        .lacks("passed: ");
    given.issues[0].1 = "closed";
    let told = ask(&root, given, &[])?;
    told.is(0, &["not-looked-at: "]);
    let read: Vec<&String> = told
        .calls
        .iter()
        .filter(|call| call.contains("/issues/"))
        .collect();
    assert_eq!(
        read,
        ["/repos/owner/name/issues/3", "/repos/owner/name/issues/4"]
    );
    Ok(())
}

#[test]
fn an_issue_that_cannot_be_read_is_a_refusal_with_the_cause() -> Tested {
    let (root, given) = released("delivered-issue-unread", "Closes #3\n")?;
    ask(&root, given, &[])?
        .is(1, &["GET /repos/owner/name/issues/3", "404"])
        .lacks("passed: ");
    Ok(())
}

#[test]
fn a_body_that_closes_nothing_or_goes_to_another_branch_reads_no_issue() -> Tested {
    let (root, given) = released("delivered-closes-nothing", "Refs #3\nIt closes #4 later.\n")?;
    let told = ask(&root, given, &[])?;
    told.is(0, &["not-looked-at: "]);
    let extra = |call: &String| call == "/repos/owner/name" || call.contains("/issues/");
    assert!(!told.calls.iter().any(extra), "{:?}", told.calls);
    let (root, merge) = merged("delivered-closes-work-base")?;
    let mut given = world(&merge, vec![passed(100, &merge)]);
    given.pull["body"] = json!("Closes #3\n");
    let told = ask(&root, given, &[])?;
    told.is(0, &["not-looked-at: "]);
    assert!(
        !told.calls.iter().any(|call| call.contains("/issues/")),
        "{:?}",
        told.calls
    );
    Ok(())
}

const ADDRESS: &str = "https://github.com/owner/name/pull/7";

fn brought(number: u64, merged: bool, body: &str) -> Value {
    let end = json!({"ref": "develop", "sha": "d".repeat(40), "repo": {"id": 1}});
    let merged_at = merged.then_some("2026-01-02T03:04:05Z");
    json!({"number": number, "merged_at": merged_at, "head": end, "base": end, "body": body})
}

/// An open release of three commits into the default branch, the last with no request of its own.
fn release(name: &str) -> Result<(PathBuf, World), Box<dyn Error>> {
    let (root, mut given) = released(name, "Closes #99\n")?;
    given.pull["merged"] = json!(false);
    given.pull["state"] = json!("open");
    given.pull["commits"] = json!(3);
    given.pull["base"]["repo"]["id"] = json!(1);
    given.commit_pages = vec![(Some(NEXT), vec!["c1", "c2"]), (None, vec!["c3"])];
    let first = brought(11, true, "Refs #5\r\nCloses #3\r\n");
    let second = brought(
        12,
        true,
        "fixes: #3\n\n- Resolves owner/name#9\n- [x] Closed GH-2\n- [ ] Closes #16\n- See #17\n\nRefs https://github.com/owner/name/issues/12\n\
         Closes other/name#4\n`Closes #6`\n\n```\nCloses #7\n```\n\n> Closes #8\n\n<!--\nCloses #13\n-->\n\n\
         This closes #10 today.\n\n## Refs #14\n",
    );
    given.brought = vec![
        ("c1", None, json!([first])),
        (
            "c2",
            None,
            json!([first, second, brought(15, false, "Closes #15\n")]),
        ),
        ("c3", None, json!([brought(7, true, "Closes #99\n")])),
    ];
    given.issues = vec![
        (2, "open", false),
        (3, "closed", false),
        (5, "open", false),
        (9, "open", true),
        (12, "open", false),
        (16, "open", false),
        (17, "open", false),
    ];
    Ok((root, given))
}

#[test]
fn a_release_gets_one_closing_line_for_each_issue_of_its_merged_requests() -> Tested {
    let (root, given) = release("closes-release")?;
    let told = told(&root, given, &["request", "closes", ADDRESS])?;
    told.is(0, &["1 of 3 commits"]);
    assert_eq!(told.out, "Closes #2\nCloses #3\nCloses #5\nCloses #12\n");
    Ok(())
}

#[test]
fn a_release_that_is_not_read_whole_gets_no_line() -> Tested {
    let (root, given) = release("closes-unread")?;
    let ask = |given: World| told(&root, given, &["request", "closes", ADDRESS]);
    let mut other = given.clone();
    other.pull["base"]["ref"] = json!("develop");
    ask(other)?.is(1, &["not-default: ", "`main`"]);
    let mut short = given.clone();
    short.pull["commits"] = json!(251);
    ask(short)?.is(1, &["commits-not-read: ", "251"]);
    let mut paged = given.clone();
    paged.brought[1].1 = Some(NEXT);
    ask(paged)?.is(1, &["/commits/c2/pulls", "not read in full"]);
    let mut lost = given.clone();
    lost.brought.remove(2);
    ask(lost)?.is(1, &["/commits/c3/pulls", "404"]);
    let mut unknown = given;
    unknown.issues.retain(|(number, ..)| *number != 5);
    ask(unknown)?.is(1, &["/issues/5", "404"]);
    Ok(())
}

#[test]
fn an_address_that_is_no_pull_request_of_github_asks_the_host_nothing() -> Tested {
    let (root, given) = release("closes-address")?;
    for words in [
        &["request", "closes"][..],
        &["request", "closes", "7"],
        &[
            "request",
            "closes",
            "https://example.invalid/owner/name/pull/7",
        ],
        &[
            "request",
            "closes",
            "https://github.com/owner/name/issues/7",
        ],
    ] {
        let told = told(&root, given.clone(), words)?;
        told.is(2, &["usage: hard-eng request closes"]);
        assert_eq!(told.calls.len(), 0, "{:?}", told.calls);
    }
    Ok(())
}

/// The project says with this script which commit is live.
fn looks(root: &Path, script: &str, more: &str) -> Tested {
    let own = format!(
        r#"{{"schema_version": 1, "base_branch": "{BRANCH}", "delivery": [{{"name": "production", "command": ["sh", "live.sh"]{more}}}]}}"#
    );
    fs::write(root.join("hard-eng.json"), own)?;
    fs::write(root.join("live.sh"), script)?;
    Ok(())
}

fn live(commit: &str) -> String {
    format!("echo '{{\"status\": \"passed\", \"revision\": \"{commit}\"}}'\n")
}

#[test]
fn a_merge_is_delivered_only_when_the_live_version_holds_it() -> Tested {
    let (root, merge) = merged("delivered-live")?;
    let old = git(&root, &["rev-parse", "HEAD^"])?;
    let pass = || world(&merge, vec![passed(100, &merge)]);
    ask(&root, pass(), &[])?
        .is(0, &["delivered: not-looked-at: pull request 7"])
        .lacks("passed: ")
        .lacks("is delivered");

    let own = "printf '{\"status\": \"passed\", \"revision\": \"%s\"}' \"$HE_SHIP_REVISION\"\n";
    looks(&root, own, "")?;
    ask(&root, pass(), &[])?
        .is(0, &["passed: ", &format!("production sees {merge} live")])
        .lacks("not-looked-at");
    looks(&root, &live(&old), "")?;
    ask(&root, pass(), &[])?.is(1, &["failed: ", "not proved by production", &old]);
    for (script, word) in [
        ("echo down >&2; exit 3\n", "down"),
        ("echo live\n", "it did not print"),
        (
            "echo '{\"status\": \"passed\", \"revision\": \"abc\"}'\n",
            "it did not print",
        ),
        (
            "echo '{\"status\": \"old\", \"revision\": \"abc\"}'\n",
            "its status is old",
        ),
    ] {
        looks(&root, script, "")?;
        ask(&root, pass(), &[])?.is(1, &["failed: ", word]);
    }
    // A command for another branch says nothing about this merge.
    looks(&root, &live(&old), r#", "branch": "main""#)?;
    ask(&root, pass(), &[])?
        .is(0, &["delivered: not-looked-at: pull request 7"])
        .lacks("passed: ")
        .lacks("is delivered");
    looks(&root, "", r#", "branch": """#)?;
    ask(&root, pass(), &[])?.is(1, &["settings-not-read: "]);
    Ok(())
}

#[test]
fn a_later_live_commit_counts_when_the_base_holds_it_and_it_keeps_the_merge() -> Tested {
    let (root, merge) = merged("delivered-live-later")?;
    let pass = || world(&merge, vec![passed(100, &merge)]);
    let tip = format!("refs/remotes/origin/{BRANCH}");
    let later = commit(&root, &[("c.txt", "1\n")])?;
    looks(&root, &live(&later), "")?;
    ask(&root, pass(), &[])?.is(1, &["failed: ", "git fetch origin"]);
    git(&root, &["update-ref", &tip, "HEAD"])?;
    ask(&root, pass(), &[])?.is(0, &["passed: ", &format!("sees {later} live")]);
    let reverted = commit(&root, &[("a.txt", "1\n"), ("b.txt", "1\n")])?;
    git(&root, &["update-ref", &tip, "HEAD"])?;
    looks(&root, &live(&reverted), "")?;
    ask(&root, pass(), &[])?.is(1, &["failed: ", "as they were before the merge"]);
    Ok(())
}
