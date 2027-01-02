mod command;
mod fake_host;
mod reviewed;
mod scratch;

use command::program;
use fake_host::{Fake, Reply, Seen, serve};
use hard_eng::host_write::{Put, WriteHost};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use reviewed::reviewed;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const WORKFLOW: &str = ".github/workflows/ci.yml";
const REPO: &str = "owner/name";
const BRANCH: &str = "release/next";
const RUN: u64 = 100;
const SOURCE: &str = "packages/money/src/money.ts";
const CODE_JOBS: [&str; 3] = ["js-test", "changed-lines-covered", "test-rules"];

type Tested = Result<(), Box<dyn Error>>;

const PROJECT: [(&str, &str); 6] = [
    (WORKFLOW, "name: ci\non:\n  pull_request:\n"),
    (
        "package.json",
        r#"{"name": "root", "private": true, "workspaces": ["packages/*"]}"#,
    ),
    (
        "packages/money/package.json",
        r#"{"name": "money", "version": "1.0.0"}"#,
    ),
    ("packages/money/tsconfig.json", "{}\n"),
    (SOURCE, "export const cents = 1;\n"),
    (
        "packages/money/src/money.test.ts",
        "import { cents } from \"./money\";\n",
    ),
];

struct Case {
    root: PathBuf,
    base: String,
    head: String,
    tree: String,
    jobs: Vec<String>,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", text(&out.stderr)).into());
    }
    Ok(text(&out.stdout).trim().to_owned())
}

fn case(name: &str) -> Result<Case, Box<dyn Error>> {
    let case = changed(name, &[(SOURCE, "export const cents = 2;\n")])?;
    reviewed(program()?, &case.root, &case.base, &case.head, "[]")?;
    Ok(case)
}

/// A judged pull request with no review.
fn changed(name: &str, files: &[(&str, &str)]) -> Result<Case, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    for (path, body) in PROJECT {
        let path = root.join(path);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, body)?;
    }
    git(&root, &["init", "-q"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    for (path, body) in files {
        fs::write(root.join(path), body)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "change"])?;
    let head = git(&root, &["rev-parse", "HEAD"])?;
    let tree = git(&root, &["rev-parse", "HEAD^{tree}"])?;
    let listed = program()?
        .args(["jobs", "--base", &base])
        .current_dir(&root)
        .output()?;
    let listed: Value = serde_json::from_slice(&listed.stdout)?;
    let jobs: Vec<String> = listed["jobs"]
        .as_array()
        .ok_or("no jobs list")?
        .iter()
        .filter_map(|item| item["job"].as_str().map(str::to_owned))
        .collect();
    assert!(jobs.len() >= 4, "{jobs:?}");
    git(&root, &["checkout", "-q", "--detach", &base])?;
    Ok(Case {
        root,
        base,
        head,
        tree,
        jobs,
    })
}

fn commit_id(digit: char) -> String {
    digit.to_string().repeat(40)
}

fn archive(case: &Case, host: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for job in &case.jobs {
        if CODE_JOBS.contains(&job.as_str()) != (host == "verify") {
            continue;
        }
        let record = Record {
            kind: Kind::CheckJob { job: job.clone() },
            writer: Writer::CiRun {
                workflow: WORKFLOW.into(),
                run_id: RUN.to_string(),
                attempt: 1,
            },
            subject: Subject {
                tree: case.tree.clone(),
                base: case.base.clone(),
                paths: vec![SOURCE.into()],
            },
            inputs: "key".into(),
            result: Outcome::Success,
            evidence: Evidence::ToolReport {
                path: "report".into(),
            },
        };
        writer.start_file(
            format!("{}/{job}.json", case.tree),
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )?;
        writer.write_all(record.to_json()?.as_bytes())?;
    }
    Ok(writer.finish()?.into_inner())
}

struct World {
    head: String,
    base: String,
    archives: [Vec<u8>; 2],
    conclusion: &'static str,
    draft: Value,
    tip: Value,
    tip_elsewhere: bool,
    put: (u16, Value),
    cut: bool,
    silent: bool,
    after: (u16, Value),
    commit: (u16, Value),
    extra: Value,
    /// The event and the end of each run of one more workflow on the head.
    siblings: Vec<(&'static str, &'static str)>,
    rules: Value,
    writers: Value,
    flaky: bool,
    /// How many reads of the runs still find the run in progress.
    running: usize,
    /// The file, the number and the end of each run that a clock started.
    nightly: Vec<(&'static str, u64, &'static str)>,
    /// The answer of the default branch for each workflow file.
    on_default: Vec<(&'static str, u16, &'static str)>,
}

fn standard(case: &Case) -> Result<World, Box<dyn Error>> {
    let landed = commit_id('a');
    Ok(World {
        head: case.head.clone(),
        base: case.base.clone(),
        archives: [archive(case, "check")?, archive(case, "verify")?],
        conclusion: "success",
        draft: json!(false),
        tip: tip(BRANCH, &case.base),
        tip_elsewhere: false,
        put: (200, json!({"merged": true, "sha": landed, "message": "ok"})),
        cut: false,
        silent: false,
        after: (200, json!({"merged": true, "merge_commit_sha": landed})),
        commit: (200, json!({"sha": landed, "tree": {"sha": case.tree}})),
        extra: json!({}),
        siblings: Vec::new(),
        rules: json!([]),
        writers: json!([]),
        flaky: false,
        running: 0,
        on_default: Vec::new(),
        nightly: Vec::new(),
    })
}

fn tip(branch: &str, commit: &str) -> Value {
    json!({
        "ref": format!("refs/heads/{branch}"),
        "object": {"type": "commit", "sha": commit},
    })
}

fn reply(answer: &(u16, Value)) -> Reply {
    Reply {
        status: answer.0,
        ..Reply::json(&answer.1)
    }
}

fn is_put(call: &Seen) -> bool {
    call.request.starts_with("PUT ")
}

fn pull(world: &World) -> Value {
    json!({
        "state": "open",
        "draft": world.draft,
        "merged": false,
        "merge_commit_sha": commit_id('b'),
        "head": {"ref": "work", "sha": world.head, "repo": {"full_name": REPO}},
        "base": {"ref": BRANCH, "sha": world.base, "repo": {"full_name": REPO}},
        "user": {"login": "author"},
        "mergeable_state": "clean",
    })
}

fn with(mut value: Value, more: &Value) -> Value {
    if let (Some(all), Some(new)) = (value.as_object_mut(), more.as_object()) {
        all.extend(new.clone());
    }
    value
}

fn after(world: &World) -> Reply {
    reply(&(world.after.0, with(pull(world), &world.after.1)))
}

fn route(world: &World, asked: &AtomicBool, call: &Seen, port: u16, time: usize) -> Reply {
    let path = call.target.split('?').next().unwrap_or_default();
    if let Some(at) = path.strip_prefix("/blob/") {
        return Reply::bytes(world.archives[usize::from(at == "1")].clone());
    }
    let Some(rest) = path.strip_prefix("/repos/owner/name") else {
        return Reply::missing();
    };
    if is_put(call) {
        if rest != "/pulls/7/merge" {
            return Reply::missing();
        }
        asked.store(true, Ordering::SeqCst);
        return Reply {
            short: world.cut,
            silent: world.silent,
            location: (world.put.0 == 307).then(|| call.target.clone()),
            ..reply(&world.put)
        };
    }
    let (status, conclusion) = match world.running {
        0 => ("completed", json!("success")),
        running if time > running => ("completed", json!(world.conclusion)),
        _ => ("in_progress", Value::Null),
    };
    let run = json!({
        "id": RUN, "path": WORKFLOW, "head_sha": world.head, "event": "pull_request",
        "run_attempt": 1, "status": status, "conclusion": conclusion,
        "head_repository": {"full_name": REPO},
        "pull_requests": [{
            "number": 7,
            "head": {"ref": "work", "sha": world.head},
            "base": {"ref": BRANCH, "sha": world.base},
        }],
    });
    let job = |name: &str| {
        json!({
            "name": name, "head_sha": world.head, "run_attempt": 1,
            "status": "completed", "conclusion": world.conclusion,
        })
    };
    let artifact = |id: u64, host: &str| {
        json!({
            "id": id, "name": format!("records-{host}-1"), "expired": false,
            "workflow_run": {"id": RUN, "head_sha": world.head},
        })
    };
    if call.target.contains("event=schedule") {
        let runs = world.nightly.iter().map(|(file, id, end)| {
            json!({
                "id": id, "path": file, "head_sha": world.head, "event": "schedule",
                "run_attempt": 1, "status": "completed", "conclusion": end,
            })
        });
        let runs: Vec<Value> = runs.collect();
        let page = call
            .target
            .split_once("&page=")
            .map_or("1", |(_, page)| page);
        let before = 100 * (page.parse().unwrap_or(1_usize) - 1);
        let shown: Vec<&Value> = runs.iter().skip(before).take(100).collect();
        if shown.iter().any(|run| run["conclusion"] == "unreadable") {
            return Reply {
                status: 502,
                ..Reply::bytes(Vec::new())
            };
        }
        return Reply::json(&json!({"total_count": runs.len(), "workflow_runs": shown}));
    }
    if let Some(file) = rest.strip_prefix("/contents/") {
        return match world.on_default.iter().find(|(path, ..)| *path == file) {
            Some((_, 200, text)) => Reply::bytes(text.as_bytes().to_vec()),
            Some((_, status, _)) => reply(&(*status, json!({}))),
            None => Reply::missing(),
        };
    }
    match rest {
        "/pulls/7" if asked.load(Ordering::SeqCst) => after(world),
        "/pulls/7" => Reply::json(&with(pull(world), &world.extra)),
        "/rules/branches/release/next" => Reply::json(&world.rules),
        "/collaborators" => Reply::json(&world.writers),
        "/git/ref/heads/release/next" if world.tip_elsewhere => Reply::redirect(format!(
            "http://127.0.0.1:{port}/repos/owner/name/elsewhere"
        )),
        "/git/ref/heads/release/next" | "/elsewhere" => Reply::json(&world.tip),
        "/actions/runs" => {
            let siblings = world.siblings.iter().zip(200..).map(|((event, end), id)| {
                json!({
                    "id": id, "path": ".github/workflows/site.yml", "head_sha": world.head,
                    "event": event, "run_attempt": 1, "status": "completed", "conclusion": end,
                })
            });
            let runs: Vec<Value> = std::iter::once(run).chain(siblings).collect();
            Reply::json(&json!({"total_count": runs.len(), "workflow_runs": runs}))
        }
        "/actions/runs/100/attempts/1/jobs" => {
            Reply::json(&json!({"total_count": 2, "jobs": [job("check"), job("verify")]}))
        }
        "/actions/runs/100/artifacts" => Reply::json(
            &json!({"total_count": 2, "artifacts": [artifact(0, "check"), artifact(1, "verify")]}),
        ),
        "/actions/artifacts/0/zip" => Reply::redirect(format!("http://127.0.0.1:{port}/blob/0")),
        "/actions/artifacts/1/zip" => Reply::redirect(format!("http://127.0.0.1:{port}/blob/1")),
        _ if rest.ends_with("/check-suites") => {
            Reply::json(&json!({"total_count": 0, "check_suites": []}))
        }
        _ if rest.ends_with("/status") => Reply::json(&json!({"total_count": 0, "statuses": []})),
        _ if rest == format!("/git/commits/{}", commit_id('a')) => reply(&world.commit),
        _ => Reply::missing(),
    }
}

struct Answer {
    code: Option<i32>,
    out: String,
    err: String,
    calls: Vec<Seen>,
}

impl Answer {
    fn puts(&self) -> Vec<&Seen> {
        self.calls.iter().filter(|call| is_put(call)).collect()
    }

    fn stopped(&self, words: &str, puts: usize) {
        assert_eq!(self.code, Some(1), "{}{}", self.out, self.err);
        assert_eq!(self.out, "");
        assert!(self.err.contains(words), "{words:?} not in {}", self.err);
        assert_eq!(self.puts().len(), puts, "{:?}", self.calls);
    }
}

fn start(world: World) -> Result<Fake, Box<dyn Error>> {
    let asked = AtomicBool::new(false);
    let times = Mutex::new(BTreeMap::<String, usize>::new());
    Ok(serve(move |call, port| {
        let time = times.lock().map_or(1, |mut times| {
            let time = times.entry(call.target.clone()).or_default();
            *time += 1;
            *time
        });
        if world.flaky && !is_put(call) && time % 2 == 1 {
            return reply(&(504, json!({})));
        }
        route(&world, &asked, call, port, time)
    })?)
}

fn ask_as(case: &Case, world: World, method: &str) -> Result<Answer, Box<dyn Error>> {
    ask_with(case, world, &["--method", method])
}

fn ask_with(case: &Case, world: World, more: &[&str]) -> Result<Answer, Box<dyn Error>> {
    let fake = start(world)?;
    let out = program()?
        .args(["merge", "--repo", REPO, "--pr", "7"])
        .args(more)
        .current_dir(&case.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token")
        .output()?;
    let answer = Answer {
        code: out.status.code(),
        out: text(&out.stdout),
        err: text(&out.stderr),
        calls: fake.targets(),
    };
    assert!(!answer.out.contains("test-token") && !answer.err.contains("test-token"));
    Ok(answer)
}

fn ask(case: &Case, world: World) -> Result<Answer, Box<dyn Error>> {
    ask_as(case, world, "rebase")
}

#[test]
fn a_judged_pull_request_is_merged_one_time_with_its_head_and_method() -> Tested {
    let case = case("merge-done")?;
    for method in ["rebase", "merge", "squash"] {
        let answer = ask_as(&case, standard(&case)?, method)?;
        assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
        assert_eq!(
            answer.out,
            format!(
                "hard-eng merge: pull request 7 of owner/name is merged as {}; its tree {} is the tree that the checks judged. The run of the base branch release/next on it is still to come: `hard-eng delivered --repo owner/name --pr 7`\n",
                commit_id('a'),
                case.tree
            )
        );
        let [put] = answer.puts()[..] else {
            return Err(format!("not one PUT: {:?}", answer.calls).into());
        };
        assert_eq!(put.target, "/repos/owner/name/pulls/7/merge");
        assert_eq!(put.authorization.as_deref(), Some("Bearer test-token"));
        let (_, body) = put.request.split_once("\r\n\r\n").ok_or("no body")?;
        assert_eq!(
            serde_json::from_str::<Value>(body)?,
            json!({"sha": case.head, "merge_method": method})
        );
    }
    Ok(())
}

#[test]
fn a_pull_request_that_the_decision_refuses_is_not_merged() -> Tested {
    let case = case("merge-refused")?;
    let world = World {
        conclusion: "failure",
        ..standard(&case)?
    };
    let answer = ask(&case, world)?;
    answer.stopped("Nothing was merged", 0);
    for job in &case.jobs {
        let line = format!("job-failed: job {job}: ");
        assert!(answer.err.contains(&line), "{line:?} not in {}", answer.err);
    }
    Ok(())
}

#[test]
fn an_unstable_request_with_a_cancelled_sibling_run_merges() -> Tested {
    let case = case("merge-sibling")?;
    for (end, merges) in [("success", true), ("cancelled", false)] {
        let world = World {
            extra: json!({"mergeable_state": "unstable"}),
            siblings: vec![("push", "cancelled"), ("pull_request", end)],
            ..standard(&case)?
        };
        let answer = ask(&case, world)?;
        if merges {
            assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
            assert_eq!(answer.puts().len(), 1, "{:?}", answer.calls);
        } else {
            answer.stopped(".github/workflows/site.yml", 0);
        }
    }
    Ok(())
}

/// #1402
#[test]
fn a_merge_names_each_scheduled_workflow_that_is_red() -> Tested {
    let case = case("merge-nightly")?;
    let [safety, links, tools] = [
        ".github/workflows/safety.yml",
        ".github/workflows/links.yml",
        ".github/workflows/tools.yml",
    ];
    let world = World {
        nightly: vec![
            (safety, 9, "failure"),
            (links, 8, "success"),
            (safety, 7, "timed_out"),
            (links, 6, "failure"),
            (tools, 5, "cancelled"),
            (safety, 4, "success"),
            (safety, 3, "failure"),
        ],
        on_default: vec![(safety, 200, "on:\n  schedule: [{cron: '0 1 * * *'}]\n")],
        ..standard(&case)?
    };
    let answer = ask(&case, world)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    let red: Vec<&str> = answer
        .out
        .lines()
        .filter(|line| line.contains("scheduled"))
        .collect();
    let wanted = format!(
        "The scheduled workflow {safety} is red: its last 2 runs in a row failed, the newest is run 9. Next step: `gh run view 9 --repo {REPO} --log-failed`"
    );
    assert_eq!(red, [wanted]);
    Ok(())
}

/// #1402
#[test]
fn a_red_schedule_behind_a_page_of_newer_runs_is_still_named() -> Tested {
    let case = case("merge-nightly-pages")?;
    let [hourly, weekly] = [
        ".github/workflows/hourly.yml",
        ".github/workflows/weekly.yml",
    ];
    let mut nightly: Vec<_> = (10..130).rev().map(|id| (hourly, id, "success")).collect();
    nightly.push((weekly, 5, "failure"));
    let world = World {
        nightly,
        on_default: vec![(weekly, 200, "on:\n  schedule: [{cron: '0 1 * * 0'}]\n")],
        ..standard(&case)?
    };
    let answer = ask(&case, world)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(
        answer.out.contains(&format!("{weekly} is red")),
        "{}",
        answer.out
    );
    Ok(())
}

#[test]
fn a_page_that_cannot_be_read_does_not_hide_a_red_schedule_before_it() -> Tested {
    let case = case("merge-nightly-unread")?;
    let [hourly, nightly] = [
        ".github/workflows/hourly.yml",
        ".github/workflows/nightly.yml",
    ];
    let mut runs = vec![(nightly, 300, "failure")];
    runs.extend((10..120).rev().map(|id| (hourly, id, "success")));
    runs.push((hourly, 5, "unreadable"));
    let world = World {
        nightly: runs,
        on_default: vec![(nightly, 200, "on:\n  schedule: [{cron: '0 1 * * *'}]\n")],
        ..standard(&case)?
    };
    let answer = ask(&case, world)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(
        answer.out.contains(&format!("{nightly} is red")),
        "{}",
        answer.out
    );
    assert!(
        answer.out.contains("not checked: the scheduled workflows"),
        "{}",
        answer.out
    );
    Ok(())
}

/// #2085
#[test]
fn only_a_schedule_of_the_default_branch_is_named_as_red() -> Tested {
    let case = case("merge-retired")?;
    let [active, gone, unscheduled, closed] = [
        ".github/workflows/current.yml",
        ".github/workflows/retired.yml",
        ".github/workflows/by-hand.yml",
        ".github/workflows/closed.yml",
    ];
    let world = World {
        nightly: vec![
            (active, 9, "failure"),
            (gone, 8, "failure"),
            (unscheduled, 7, "failure"),
            (closed, 6, "failure"),
        ],
        on_default: vec![
            (active, 200, "on:\n  schedule: [{cron: '0 1 * * *'}]\n"),
            (unscheduled, 200, "on: [push]\n"),
            (closed, 403, ""),
        ],
        ..standard(&case)?
    };
    let answer = ask(&case, world)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    let named = |file: &str| answer.out.lines().find(|line| line.contains(file));
    assert!(named(active).is_some_and(|line| !line.contains("not known")));
    assert_eq!([named(gone), named(unscheduled)], [None, None]);
    let doubt = "It is not known if the default branch still has this schedule: ";
    assert!(
        named(closed).is_some_and(|line| line.contains(doubt) && line.contains("403")),
        "{}",
        answer.out
    );
    Ok(())
}

#[test]
fn a_run_that_ends_while_merge_waits_is_judged_and_then_merged_or_not() -> Tested {
    let case = case("merge-wait")?;
    let wait = ["--method", "rebase", "--wait", "60"];
    for conclusion in ["success", "failure"] {
        let world = World {
            running: 1,
            conclusion,
            ..standard(&case)?
        };
        let answer = ask_with(&case, world, &wait)?;
        let runs = answer.calls.iter();
        let runs = runs.filter(|call| call.target.contains("/actions/runs?head_sha"));
        assert_eq!(runs.count(), 2, "{:?}", answer.calls);
        if conclusion == "success" {
            assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
            assert!(answer.out.contains(" is merged as "), "{}", answer.out);
            assert_eq!(answer.puts().len(), 1, "{:?}", answer.calls);
        } else {
            answer.stopped("job-failed: ", 0);
        }
    }
    Ok(())
}

#[test]
fn a_pull_request_with_no_expected_check_is_not_merged() -> Tested {
    let case = nothing_expected("merge-no-check")?;
    assert_eq!(case.jobs, Vec::<String>::new());
    ask(&case, standard(&case)?)?.stopped("no-check: ", 0);
    Ok(())
}

fn nothing_expected(name: &str) -> Result<Case, Box<dyn Error>> {
    let mut case = case(name)?;
    let root = &case.root;
    git(root, &["commit", "-q", "--allow-empty", "-m", "nothing"])?;
    case.head = git(root, &["rev-parse", "HEAD"])?;
    case.tree = git(root, &["rev-parse", "HEAD^{tree}"])?;
    case.jobs.clear();
    Ok(case)
}

#[test]
fn a_draft_is_not_merged_and_a_draft_state_that_is_not_given_stops_the_merge() -> Tested {
    let case = case("merge-draft")?;
    for (draft, words) in [(json!(true), "draft: "), (json!(null), "GET /repos/")] {
        let world = World {
            draft,
            ..standard(&case)?
        };
        let answer = ask(&case, world)?;
        answer.stopped(words, 0);
        assert!(answer.err.contains("Nothing was merged"), "{}", answer.err);
    }
    Ok(())
}

#[test]
fn a_base_branch_that_moved_after_the_checks_is_not_merged_into() -> Tested {
    let case = case("merge-moved")?;
    let moved = World {
        tip: tip(BRANCH, &commit_id('c')),
        ..standard(&case)?
    };
    let answer = ask(&case, moved)?;
    answer.stopped("base-moved: ", 0);
    assert!(answer.err.contains(&commit_id('c')), "{}", answer.err);
    let other = World {
        tip: tip("release/next-2", &case.base),
        ..standard(&case)?
    };
    ask(&case, other)?.stopped("GET /repos/", 0);
    let elsewhere = World {
        tip_elsewhere: true,
        ..standard(&case)?
    };
    ask(&case, elsewhere)?.stopped("GET /repos/", 0);
    Ok(())
}

#[test]
fn a_head_that_does_not_hold_the_base_commit_is_not_merged() -> Tested {
    let mut case = case("merge-behind")?;
    let root = &case.root;
    git(root, &["commit", "-q", "--allow-empty", "-m", "newer base"])?;
    case.base = git(root, &["rev-parse", "HEAD"])?;
    ask(&case, standard(&case)?)?.stopped("behind: ", 0);
    Ok(())
}

#[test]
fn a_merge_that_the_host_refuses_tells_its_status_its_words_and_a_step() -> Tested {
    let case = case("merge-host-no")?;
    for (status, step) in REFUSED {
        let world = World {
            put: (status, json!({"message": "No\nway \u{1b}[2J"})),
            after: (200, json!({})),
            ..standard(&case)?
        };
        let answer = ask(&case, world)?;
        answer.stopped("the pull request then said that it is not merged", 1);
        let told = format!("the host answered {status} with the message \"No\\nway \\u{{1b}}[2J\"");
        assert!(answer.err.contains(&told), "{told} not in {}", answer.err);
        assert!(answer.err.contains(step), "{step} not in {}", answer.err);
    }
    Ok(())
}

const REFUSED: [(u16, &str); 6] = [
    (403, "contents: write"),
    (404, "--repo"),
    (405, "already in progress"),
    (409, "the head commit"),
    (422, "the pull request's page"),
    (418, "the pull request's page"),
];

#[test]
fn a_refusal_of_a_merge_that_another_request_made_is_told_by_the_landed_tree() -> Tested {
    let case = case("merge-host-other")?;
    for (status, _) in REFUSED {
        let refused = || -> Result<World, Box<dyn Error>> {
            Ok(World {
                put: (status, json!({"message": "Merge already in progress"})),
                ..standard(&case)?
            })
        };
        let answer = ask(&case, refused()?)?;
        assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
        assert_eq!(answer.puts().len(), 1, "{:?}", answer.calls);
        let other = World {
            commit: (
                200,
                json!({"sha": commit_id('a'), "tree": {"sha": commit_id('d')}}),
            ),
            ..refused()?
        };
        ask(&case, other)?.stopped("no check judged", 1);
        let unread = World {
            after: (500, json!({})),
            ..refused()?
        };
        ask(&case, unread)?.stopped("is not known", 1);
    }
    Ok(())
}

#[test]
fn a_landed_tree_that_no_check_judged_is_told_as_a_merge_that_happened() -> Tested {
    let case = case("merge-tree")?;
    let other = commit_id('d');
    let world = World {
        commit: (200, json!({"sha": commit_id('a'), "tree": {"sha": other}})),
        ..standard(&case)?
    };
    let answer = ask(&case, world)?;
    answer.stopped("The merge happened", 1);
    for part in ["no check judged", &other, &case.tree] {
        assert!(answer.err.contains(part), "{part} not in {}", answer.err);
    }
    for commit in [
        (500, json!({})),
        (
            200,
            json!({"sha": commit_id('b'), "tree": {"sha": case.tree}}),
        ),
    ] {
        let world = World {
            commit,
            ..standard(&case)?
        };
        let answer = ask(&case, world)?;
        answer.stopped("The merge happened", 1);
        assert!(answer.err.contains("not known"), "{}", answer.err);
    }
    Ok(())
}

fn unclear(case: &Case) -> Result<Vec<World>, Box<dyn Error>> {
    let mut worlds = vec![
        World {
            cut: true,
            ..standard(case)?
        },
        World {
            silent: true,
            ..standard(case)?
        },
    ];
    for put in [
        (502, json!({"message": "Bad gateway"})),
        (408, json!({"message": "Slow"})),
        (202, json!({})),
        (307, json!({})),
        (200, json!({"merged": false, "sha": commit_id('e')})),
        (200, json!({"merged": true, "sha": "short"})),
        (200, json!([])),
    ] {
        worlds.push(World {
            put,
            ..standard(case)?
        });
    }
    Ok(worlds)
}

#[test]
fn an_unclear_answer_is_settled_by_the_pull_request_and_never_by_a_second_try() -> Tested {
    let case = case("merge-unclear")?;
    for world in unclear(&case)? {
        let answer = ask(&case, world)?;
        assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
        assert!(answer.out.contains(&commit_id('a')), "{}", answer.out);
        assert_eq!(answer.puts().len(), 1, "{:?}", answer.calls);
    }
    for (after, words) in [
        ((200, json!({})), "says that it is not merged"),
        ((500, json!({})), "is not known"),
        ((200, json!({"merged": null})), "is not known"),
        (
            (200, json!({"merged": true, "merge_commit_sha": null})),
            "The merge happened",
        ),
        (
            (200, json!({"merged": true, "merge_commit_sha": "../x"})),
            "names no merged commit",
        ),
    ] {
        for world in unclear(&case)? {
            let world = World {
                after: after.clone(),
                ..world
            };
            ask(&case, world)?.stopped(words, 1);
        }
    }
    Ok(())
}

#[test]
fn a_wrong_command_line_asks_the_host_nothing() -> Tested {
    let case = case("merge-words")?;
    let good = ["--repo", REPO, "--pr", "7"];
    for (extra, words) in [
        (&[][..], "--method"),
        (&["--method"], "--method has no value"),
        (&["--method", "fast"], "\"fast\""),
        (
            &["--method", "merge", "--method", "merge"],
            "--method is given twice",
        ),
        (
            &["--method", "merge", "--pull", "7"],
            "--pull is not a flag of merge",
        ),
    ] {
        let fake = start(standard(&case)?)?;
        let out = program()?
            .arg("merge")
            .args(good)
            .args(extra)
            .current_dir(&case.root)
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_API_URL", fake.address())
            .env("GITHUB_TOKEN", "test-token")
            .output()?;
        assert_eq!(out.status.code(), Some(2));
        let err = text(&out.stderr);
        assert!(err.contains(words), "{words:?} not in {err}");
        assert!(err.contains("usage: hard-eng"), "{err}");
        assert_eq!(fake.targets().len(), 0);
    }
    Ok(())
}

#[test]
fn a_host_with_no_loopback_mark_is_never_asked_over_plain_http() -> Tested {
    let case = case("merge-https")?;
    let fake = start(standard(&case)?)?;
    for (loopback, calls) in [(false, 0), (true, 2)] {
        let host = WriteHost::new(fake.address(), loopback, "test-token".into());
        assert_eq!(host.tip(REPO, BRANCH).is_ok(), loopback);
        let put = host.merge(REPO, 7, &case.head, "merge");
        assert_eq!(matches!(put, Put::Merged(_)), loopback, "{put:?}");
        assert_eq!(fake.targets().len(), calls);
    }
    Ok(())
}

#[test]
fn a_head_with_no_review_is_not_merged_and_a_small_one_says_that_none_was_needed() -> Tested {
    let more = "packages/money/src/more.ts";
    let unread = changed("merge-no-review", &[(more, "export const more = 1;\n")])?;
    let answer = ask(&unread, standard(&unread)?)?;
    answer.stopped("review-missing: ", 0);
    assert!(answer.err.contains("Nothing was merged."), "{}", answer.err);
    let small = changed("merge-small", &[(SOURCE, "export const cents = 2;\n")])?;
    let answer = ask(&small, standard(&small)?)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    let words = "Review: not needed for a small change (1 files, 2 lines).\n";
    assert!(answer.out.ends_with(words), "{}", answer.out);
    Ok(())
}

#[test]
fn a_stack_with_another_base_is_named_with_the_step_that_leaves_it() -> Tested {
    let case = case("merge-stack")?;
    let stacked = |base: &str| -> Result<World, Box<dyn Error>> {
        Ok(World {
            extra: json!({"stack": {"number": 3, "base": {"ref": base}}}),
            ..standard(&case)?
        })
    };
    let answer = ask(&case, stacked("main")?)?;
    answer.stopped("stack: ", 0);
    for part in [
        "\"main\"",
        "repos/owner/name/stacks/3/unstack",
        "Nothing was merged.",
    ] {
        assert!(answer.err.contains(part), "{part} not in {}", answer.err);
    }
    let answer = ask(&case, stacked(BRANCH)?)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    Ok(())
}

fn review_rule(count: u64) -> Value {
    json!([{"type": "pull_request", "parameters": {
        "required_approving_review_count": count, "require_code_owner_review": true,
    }}])
}

#[test]
fn a_review_that_only_the_author_could_give_stops_with_the_step_for_a_person() -> Tested {
    let case = case("merge-only-owner")?;
    let asked =
        |state: Value, put: u16, count: u64, writers: Value| -> Result<World, Box<dyn Error>> {
            Ok(World {
                extra: json!({"mergeable_state": state}),
                put: (put, json!({"message": "Repository rule violations found"})),
                after: (200, json!({})),
                rules: review_rule(count),
                writers,
                ..standard(&case)?
            })
        };
    let alone = json!([{"login": "author"}]);
    for (state, puts) in [(json!("blocked"), 0), (json!("clean"), 1)] {
        let answer = ask(&case, asked(state, 405, 1, alone.clone())?)?;
        answer.stopped("review-only-owner: ", puts);
        assert!(
            answer.err.contains("Next step for a person"),
            "{}",
            answer.err
        );
        assert!(!answer.err.contains("not proved"), "{}", answer.err);
    }
    for (count, writers) in [
        (0, alone.clone()),
        (1, json!([{"login": "author"}, {"login": "second"}])),
        (1, json!([])),
        (1, json!([{"login": "second"}])),
    ] {
        let answer = ask(&case, asked(json!("blocked"), 405, count, writers.clone())?)?;
        answer.stopped("blocked: ", 0);
        assert!(answer.err.contains("not proved"), "{}", answer.err);
        let answer = ask(&case, asked(json!("clean"), 405, count, writers)?)?;
        answer.stopped("Repository rule violations found", 1);
        assert!(answer.err.contains("not proved"), "{}", answer.err);
    }
    ask(&case, asked(json!("unknown"), 405, 1, alone.clone())?)?.stopped("not-computed: ", 0);
    ask(&case, asked(json!(null), 405, 1, alone.clone())?)?.stopped("not-computed: ", 0);
    ask(&case, asked(json!("new-word"), 405, 1, alone.clone())?)?
        .stopped("state-unknown: the host gives the state \"new-word\"", 0);
    let answer = ask(&case, asked(json!("clean"), 409, 1, alone)?)?;
    answer.stopped("merge-refused: ", 1);
    assert!(!answer.err.contains("review-only-owner"), "{}", answer.err);
    Ok(())
}

#[test]
fn a_review_nobody_can_give_tells_to_ask_for_0_approvals_and_names_the_base() -> Tested {
    let case = case("merge-only-owner-repair")?;
    // The default branch needs no `--base`, whatever its name is.
    for (default, base_words) in [
        ("main", format!(" --base {BRANCH}")),
        (BRANCH, String::new()),
    ] {
        let mut world = World {
            rules: review_rule(1),
            writers: json!([{"login": "author"}]),
            ..standard(&case)?
        };
        let repo = json!({"full_name": REPO, "default_branch": default});
        let base = json!({"ref": BRANCH, "sha": world.base, "repo": repo});
        world.extra = json!({"mergeable_state": "blocked", "base": base});
        let answer = ask(&case, world)?;
        answer.stopped("review-only-owner: ", 0);
        let step = "set the required approvals of that branch to 0, and keep its required checks";
        assert!(answer.err.contains(step), "{default}: {}", answer.err);
        let shows = format!("`hard-eng branch-rules --repo {REPO}{base_words}`");
        assert!(answer.err.contains(&shows), "{default}: {}", answer.err);
    }
    Ok(())
}

#[test]
fn a_read_that_fails_once_with_a_server_error_is_asked_again_and_the_merge_is_sent_once() -> Tested
{
    let case = case("merge-flaky")?;
    let world = World {
        flaky: true,
        ..standard(&case)?
    };
    let answer = ask(&case, world)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert_eq!(answer.puts().len(), 1, "{:?}", answer.calls);
    let down = World {
        after: (504, json!({})),
        put: (504, json!({})),
        ..standard(&case)?
    };
    let answer = ask(&case, down)?;
    answer.stopped("is not known", 1);
    let after_put = answer.calls.iter().skip_while(|call| !is_put(call)).skip(1);
    assert_eq!(after_put.count(), 2, "{:?}", answer.calls);
    Ok(())
}

#[test]
fn a_prototype_branch_is_not_merged_and_a_name_that_only_holds_the_word_is() -> Tested {
    let case = case("merge-proto")?;
    let named = |branch: &str| -> Result<World, Box<dyn Error>> {
        let head = json!({"ref": branch, "sha": case.head, "repo": {"full_name": REPO}});
        Ok(World {
            extra: json!({"head": head}),
            ..standard(&case)?
        })
    };
    let answer = ask(&case, named("proto/x")?)?;
    answer.stopped("prototype: ", 0);
    assert!(answer.err.contains("task branch"), "{}", answer.err);
    for branch in ["fix/proto-x", "prototype/x", "proto"] {
        let answer = ask(&case, named(branch)?)?;
        assert_eq!(
            answer.code,
            Some(0),
            "{branch}: {}{}",
            answer.out,
            answer.err
        );
    }
    Ok(())
}

#[test]
fn a_proxy_of_the_environment_gets_no_read_and_no_merge_of_this_machine() -> Tested {
    let case = case("merge-proxy")?;
    let fake = start(standard(&case)?)?;
    let proxy = serve(|_, _| Reply::missing())?;
    let mut command = program()?;
    command
        .args(["merge", "--repo", REPO, "--pr", "7", "--method", "rebase"])
        .current_dir(&case.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token");
    for name in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY"] {
        command
            .env(name, proxy.address())
            .env(name.to_lowercase(), proxy.address());
    }
    command.env("NO_PROXY", "").env("no_proxy", "");
    let out = command.output()?;
    assert_eq!(proxy.targets().len(), 0, "{:?}", proxy.targets());
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    Ok(())
}

#[test]
fn a_merge_from_a_linked_worktree_says_that_it_is_done_and_what_keeps_it() -> Tested {
    let case = case("merge-worktree")?;
    let root = &case.root;
    fs::write(
        root.join(".git/info/exclude"),
        ".env.local\nnode_modules/\n",
    )?;
    let tree = root.with_file_name("merge-worktree-linked");
    if tree.exists() {
        fs::remove_dir_all(&tree)?;
    }
    let path = tree.to_str().ok_or("no path")?;
    git(
        root,
        &["worktree", "add", "-q", "--detach", path, &case.head],
    )?;
    fs::create_dir_all(tree.join("node_modules"))?;
    fs::write(tree.join("node_modules/made.js"), "")?;
    let linked = Case {
        root: tree.clone(),
        base: case.base.clone(),
        head: case.head.clone(),
        tree: case.tree.clone(),
        jobs: case.jobs.clone(),
    };
    let main = hard_eng::git::shell_word(&root.canonicalize()?);
    let answer = ask(&linked, standard(&linked)?)?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    let [merged, done] = answer.out.lines().collect::<Vec<_>>()[..] else {
        return Err(format!("not two lines: {}", answer.out).into());
    };
    assert!(merged.contains("is merged as"), "{merged}");
    for words in ["this worktree is done", &main, "hard-eng tidy"] {
        assert!(done.contains(words), "{words:?} not in {done}");
    }
    assert!(!done.contains("node_modules"), "{done}");
    fs::write(tree.join(".env.local"), "KEY=1\n")?;
    let answer = ask(&linked, standard(&linked)?)?;
    assert!(answer.out.contains(".env.local"), "{}", answer.out);
    git(&tree, &["checkout", "-q", "--detach", &case.base])?;
    let answer = ask(&linked, standard(&linked)?)?;
    assert_eq!(answer.out.lines().count(), 1, "{}", answer.out);
    git(&tree, &["checkout", "-q", "--detach", &case.head])?;
    git(&tree, &["commit", "-q", "--allow-empty", "-m", "more"])?;
    let answer = ask(&linked, standard(&linked)?)?;
    assert_eq!(answer.out.lines().count(), 1, "{}", answer.out);
    // A bare repository has no checkout to run `tidy` from.
    git(&tree, &["checkout", "-q", "--detach", &case.head])?;
    git(root, &["config", "core.bare", "true"])?;
    let answer = ask(&linked, standard(&linked)?)?;
    git(root, &["config", "core.bare", "false"])?;
    assert_eq!(answer.code, Some(0), "{}{}", answer.out, answer.err);
    assert!(!answer.out.contains("tidy"), "{}", answer.out);
    let answer = ask(&case, standard(&case)?)?;
    assert_eq!(answer.out.lines().count(), 1, "{}", answer.out);
    Ok(())
}
