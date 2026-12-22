mod fake_host;
mod scratch;

use fake_host::{Reply, serve};
use hard_eng::host::Host;
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use hard_eng::stage_run::{Event, Fault, Place, Push, event, known_jobs, report, run};
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::error::Error;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

const REPO: &str = "owner/name";
const HEAD: &str = "1111111111111111111111111111111111111111";
const BRANCH: &str = "develop";
const EVENT_FILE: &str = "/event.json";
const B40: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const A40: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const Z40: &str = "0000000000000000000000000000000000000000";
const TOKEN: &str = "token-text-that-must-stay-hidden";

#[derive(Debug, PartialEq, Eq)]
enum Want {
    Push(&'static str, Option<&'static str>, &'static str),
    Other(&'static str),
    Faults(Vec<Fault>),
}

type Vars = BTreeMap<&'static str, String>;
type Edit = fn(&mut Vars, &mut Option<Vec<u8>>);

fn push_vars(after: &str) -> Vars {
    BTreeMap::from([
        ("GITHUB_ACTIONS", "true".to_owned()),
        ("GITHUB_EVENT_NAME", "push".to_owned()),
        ("GITHUB_REF", format!("refs/heads/{BRANCH}")),
        ("GITHUB_REPOSITORY", REPO.to_owned()),
        ("GITHUB_RUN_ID", "300".to_owned()),
        ("GITHUB_SHA", after.to_owned()),
        ("GITHUB_EVENT_PATH", EVENT_FILE.to_owned()),
    ])
}

fn ends(before: &str, after: &str) -> Option<Vec<u8>> {
    Some(
        json!({"before": before, "after": after})
            .to_string()
            .into_bytes(),
    )
}

fn judged(vars: &Vars, file: &Option<Vec<u8>>, branch: &str, base: &str) -> Want {
    let get = |name: &str| vars.get(name).cloned();
    let read = |path: &Path| file.clone().filter(|_| path == Path::new(EVENT_FILE));
    match event(&get, &read, branch, base) {
        Ok(Event::Push(push)) => Want::Push(
            named(push.after()),
            push.before().map(named),
            named(push.run_id()),
        ),
        Ok(Event::Other(word)) => Want::Other(word),
        Err(faults) => Want::Faults(faults),
    }
}

fn named(text: &str) -> &'static str {
    match text {
        A40 => A40,
        B40 => B40,
        "300" => "300",
        _ if text == "c".repeat(64) => "c64",
        _ if text == "d".repeat(64) => "d64",
        _ => "other",
    }
}

#[test]
fn a_push_to_the_base_branch_is_read_only_from_facts_in_their_one_form() {
    let rows: Vec<(&str, Edit, &str, String, Want)> = vec![
        (
            "a push",
            |_, _| {},
            BRANCH,
            B40.into(),
            Want::Push(A40, Some(B40), "300"),
        ),
        (
            "both hash lengths",
            |vars, file| {
                vars.insert("GITHUB_SHA", "c".repeat(64));
                *file = ends(&"d".repeat(64), &"c".repeat(64));
            },
            BRANCH,
            "d".repeat(64),
            Want::Push("c64", Some("d64"), "300"),
        ),
        (
            "a new branch",
            |_, file| *file = ends(Z40, A40),
            BRANCH,
            Z40.into(),
            Want::Push(A40, None, "300"),
        ),
        (
            "a new branch with a base",
            |_, file| *file = ends(Z40, A40),
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::BaseFlag]),
        ),
        (
            "another base",
            |_, _| {},
            BRANCH,
            A40.into(),
            Want::Faults(vec![Fault::BaseFlag]),
        ),
        (
            "an empty branch",
            |_, _| {},
            "",
            B40.into(),
            Want::Faults(vec![Fault::BaseBranch]),
        ),
        (
            "a branch that starts with a dash",
            |_, _| {},
            "-x",
            B40.into(),
            Want::Faults(vec![Fault::BaseBranch]),
        ),
        (
            "a branch with a space",
            |_, _| {},
            "a b",
            B40.into(),
            Want::Faults(vec![Fault::BaseBranch]),
        ),
        (
            "a branch with a tab",
            |_, _| {},
            "a\tb",
            B40.into(),
            Want::Faults(vec![Fault::BaseBranch]),
        ),
        (
            "a branch with a letter outside ASCII",
            |_, _| {},
            "dé",
            B40.into(),
            Want::Faults(vec![Fault::BaseBranch]),
        ),
        (
            "no actions",
            |vars, _| {
                vars.remove("GITHUB_ACTIONS");
            },
            BRANCH,
            B40.into(),
            Want::Other("not-actions"),
        ),
        (
            "actions false",
            |vars, _| {
                vars.insert("GITHUB_ACTIONS", "false".into());
            },
            BRANCH,
            B40.into(),
            Want::Other("not-actions"),
        ),
        (
            "actions in capitals",
            |vars, _| {
                vars.insert("GITHUB_ACTIONS", "TRUE".into());
            },
            BRANCH,
            B40.into(),
            Want::Other("not-actions"),
        ),
        (
            "a request",
            |vars, _| {
                vars.insert("GITHUB_EVENT_NAME", "pull_request".into());
            },
            BRANCH,
            B40.into(),
            Want::Other("pull-request"),
        ),
        (
            "no event",
            |vars, _| {
                vars.remove("GITHUB_EVENT_NAME");
            },
            BRANCH,
            B40.into(),
            Want::Other("other-event"),
        ),
        (
            "a dispatch",
            |vars, _| {
                vars.insert("GITHUB_EVENT_NAME", "workflow_dispatch".into());
            },
            BRANCH,
            B40.into(),
            Want::Other("other-event"),
        ),
        (
            "a push with a space",
            |vars, _| {
                vars.insert("GITHUB_EVENT_NAME", "push ".into());
            },
            BRANCH,
            B40.into(),
            Want::Other("other-event"),
        ),
        (
            "another branch",
            |vars, _| {
                vars.insert("GITHUB_REF", "refs/heads/main".into());
            },
            BRANCH,
            B40.into(),
            Want::Other("other-branch"),
        ),
        (
            "a tag of the name",
            |vars, _| {
                vars.insert("GITHUB_REF", "refs/tags/develop".into());
            },
            BRANCH,
            B40.into(),
            Want::Other("other-branch"),
        ),
        (
            "a branch below the name",
            |vars, _| {
                vars.insert("GITHUB_REF", "refs/heads/develop/x".into());
            },
            BRANCH,
            B40.into(),
            Want::Other("other-branch"),
        ),
        (
            "no ref",
            |vars, _| {
                vars.remove("GITHUB_REF");
            },
            BRANCH,
            B40.into(),
            Want::Other("other-branch"),
        ),
        (
            "a repository with no owner",
            |vars, _| {
                vars.insert("GITHUB_REPOSITORY", "name".into());
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Repository]),
        ),
        (
            "a repository of three parts",
            |vars, _| {
                vars.insert("GITHUB_REPOSITORY", "a/b/c".into());
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Repository]),
        ),
        (
            "no repository",
            |vars, _| {
                vars.remove("GITHUB_REPOSITORY");
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Repository]),
        ),
        (
            "run zero",
            |vars, _| {
                vars.insert("GITHUB_RUN_ID", "0".into());
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::RunId]),
        ),
        (
            "a run with a leading zero",
            |vars, _| {
                vars.insert("GITHUB_RUN_ID", "0300".into());
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::RunId]),
        ),
        (
            "a run that is a word",
            |vars, _| {
                vars.insert("GITHUB_RUN_ID", "x".into());
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::RunId]),
        ),
        (
            "no run",
            |vars, _| {
                vars.remove("GITHUB_RUN_ID");
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::RunId]),
        ),
        (
            "a commit in capitals",
            |vars, file| {
                vars.insert("GITHUB_SHA", A40.to_ascii_uppercase());
                *file = ends(B40, &A40.to_ascii_uppercase());
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Sha, Fault::After]),
        ),
        (
            "no commit",
            |vars, _| {
                vars.remove("GITHUB_SHA");
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Sha]),
        ),
        (
            "a commit of 39 digits",
            |vars, _| {
                vars.insert("GITHUB_SHA", "a".repeat(39));
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Sha]),
        ),
        (
            "no event file",
            |vars, _| {
                vars.remove("GITHUB_EVENT_PATH");
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::EventFile]),
        ),
        (
            "an event file elsewhere",
            |vars, _| {
                vars.insert("GITHUB_EVENT_PATH", "/other.json".into());
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::EventFile]),
        ),
        (
            "an event file that is not JSON",
            |_, file| *file = Some(b"{".to_vec()),
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::EventFile]),
        ),
        (
            "an event with no before",
            |_, file| *file = Some(json!({"after": A40}).to_string().into_bytes()),
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::EventFile]),
        ),
        (
            "a before in capitals",
            |_, file| *file = ends(&B40.to_ascii_uppercase(), A40),
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Before]),
        ),
        (
            "a before of 41 digits",
            |_, file| *file = ends(&format!("{B40}b"), A40),
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Before]),
        ),
        (
            "an after that is not the commit",
            |_, file| *file = ends(B40, &"e".repeat(40)),
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::After]),
        ),
        (
            "faults at the start, the middle and the end",
            |vars, file| {
                vars.insert("GITHUB_REPOSITORY", "name".into());
                vars.insert("GITHUB_RUN_ID", "x".into());
                *file = ends(B40, &"e".repeat(40));
            },
            BRANCH,
            A40.into(),
            Want::Faults(vec![
                Fault::Repository,
                Fault::RunId,
                Fault::After,
                Fault::BaseFlag,
            ]),
        ),
        (
            "a bad commit and no event file",
            |vars, _| {
                vars.insert("GITHUB_SHA", "x".into());
                vars.remove("GITHUB_EVENT_PATH");
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Sha, Fault::EventFile]),
        ),
    ];
    let mut wrong = Vec::new();
    for (case, edit, branch, base, want) in rows {
        let mut vars = push_vars(A40);
        let mut file = ends(B40, A40);
        edit(&mut vars, &mut file);
        let got = judged(&vars, &file, branch, &base);
        if got != want {
            wrong.push(format!("{case}: got {got:?}, want {want:?}"));
        }
    }
    let long = "a".repeat(129);
    let longest = "a".repeat(128);
    let file = ends(B40, A40);
    if judged(&push_vars(A40), &file, &long, B40) != Want::Faults(vec![Fault::BaseBranch]) {
        wrong.push("a branch of 129 letters passed".into());
    }
    if judged(&push_vars(A40), &file, &longest, B40) != Want::Other("other-branch") {
        wrong.push("a branch of 128 letters was refused".into());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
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

struct Repo {
    root: PathBuf,
    before: String,
    head: String,
    pushed: String,
    forced: String,
    tree: String,
}

fn repo(name: &str) -> Result<Repo, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    git(&root, &["init", "-q", "-b", BRANCH])?;
    let before = commit(
        &root,
        &[
            (".github/workflows/ci.yml", "name: ci\n"),
            ("tools.lock.json", "{}\n"),
            ("proj/a.txt", "one\n"),
        ],
        "before",
    )?;
    let head = commit(&root, &[("proj/a.txt", "two\n")], "head")?;
    let tree = git(&root, &["rev-parse", &format!("{head}^{{tree}}")])?;
    let pushed = git(
        &root,
        &["commit-tree", &tree, "-p", &before, "-m", "pushed"],
    )?;
    let lone = git(&root, &["commit-tree", &tree, "-m", "lone"])?;
    let forced = git(&root, &["commit-tree", &tree, "-p", &lone, "-m", "forced"])?;
    Ok(Repo {
        root,
        before,
        head,
        pushed,
        forced,
        tree,
    })
}

fn push_of(repo: &Repo, after: &str, before: Option<&str>) -> Result<Push, Box<dyn Error>> {
    let vars = push_vars(after);
    let file = ends(before.unwrap_or(Z40), after);
    let get = |name: &str| vars.get(name).cloned();
    let read = |path: &Path| file.clone().filter(|_| path == Path::new(EVENT_FILE));
    match event(&get, &read, BRANCH, before.unwrap_or(Z40)) {
        Ok(Event::Push(push)) => Ok(push),
        other => Err(format!("{other:?} for {}", repo.root.exists()).into()),
    }
}

fn archive(repo: &Repo) -> Result<Vec<u8>, Box<dyn Error>> {
    let record = Record {
        kind: Kind::CheckJob {
            job: "js-lint".into(),
        },
        writer: Writer::CiRun {
            workflow: ".github/workflows/ci.yml".into(),
            run_id: "200".into(),
            attempt: 1,
        },
        subject: Subject {
            tree: repo.tree.clone(),
            base: repo.before.clone(),
            paths: vec!["a.txt".into()],
        },
        inputs: "1".repeat(64),
        result: Outcome::Success,
        evidence: Evidence::ToolReport {
            path: "report".into(),
        },
    };
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    writer.start_file(format!("{}/js-lint.json", repo.tree), options)?;
    writer.write_all(record.to_json()?.as_bytes())?;
    writer.start_file(format!("{}/js-lint.settings.json", repo.tree), options)?;
    writer.write_all(b"{}")?;
    Ok(writer.finish()?.into_inner())
}

#[derive(Clone)]
struct World {
    pulls: Option<Value>,
    compare: Option<Value>,
    runs: Option<Value>,
    artifacts: Option<Value>,
    blob: Option<Vec<u8>>,
}

fn pull(number: u64, head: &str, merged: bool, base_ref: &str, base: &str) -> Value {
    json!({
        "number": number,
        "merged_at": if merged { json!("2026-12-22T01:34:10Z") } else { Value::Null },
        "head": {"ref": "task", "sha": head, "repo": {"id": 1}},
        "base": {"ref": base_ref, "sha": base, "repo": {"id": 1}}
    })
}

fn whole_world(repo: &Repo) -> Result<World, Box<dyn Error>> {
    Ok(World {
        pulls: Some(json!([pull(7, &repo.head, true, BRANCH, &repo.before)])),
        compare: Some(json!({
            "status": "ahead",
            "base_commit": {"sha": repo.before},
            "merge_base_commit": {"sha": repo.before}
        })),
        runs: Some(json!({"total_count": 1, "workflow_runs": [{
            "id": 200, "path": ".github/workflows/ci.yml", "head_sha": repo.head,
            "event": "pull_request", "run_attempt": 1, "status": "completed",
            "conclusion": "success", "head_branch": "task",
            "head_repository": {"id": 1, "full_name": REPO},
            "repository": {"id": 1, "full_name": REPO},
            "head_commit": {"id": repo.head, "tree_id": repo.tree},
            "pull_requests": []
        }]})),
        artifacts: Some(json!({"total_count": 3, "artifacts": [
            {"id": 11, "name": "records-check-1", "expired": false,
             "workflow_run": {"id": 200, "head_sha": repo.head}},
            {"id": 12, "name": "records-verify-1", "expired": true,
             "workflow_run": {"id": 200, "head_sha": repo.head}},
            {"id": 13, "name": "rule-cases", "expired": false,
             "workflow_run": {"id": 200, "head_sha": repo.head}}
        ]})),
        blob: Some(archive(repo)?),
    })
}

fn reported(
    repo: &Repo,
    world: World,
    push: &Push,
    listed: Option<Vec<&'static str>>,
) -> Result<(Vec<String>, Vec<String>), Box<dyn Error>> {
    let fake = serve(move |seen, port| {
        let path = seen.target.split('?').next().unwrap_or("");
        let found = |value: &Option<Value>| value.as_ref().map_or_else(Reply::missing, Reply::json);
        if path.ends_with("/pulls") && path.starts_with("/repos/owner/name/commits/") {
            found(&world.pulls)
        } else if path.starts_with("/repos/owner/name/compare/") {
            found(&world.compare)
        } else if path == "/repos/owner/name/actions/runs" {
            found(&world.runs)
        } else if path == "/repos/owner/name/actions/runs/200/artifacts" {
            found(&world.artifacts)
        } else if path == "/repos/owner/name/actions/artifacts/11/zip" {
            Reply::redirect(format!("http://127.0.0.1:{port}/blob/11"))
        } else if path == "/blob/11" {
            world.blob.clone().map_or_else(Reply::missing, Reply::bytes)
        } else {
            Reply::missing()
        }
    })?;
    let host = Host::new(fake.address(), true, TOKEN.into());
    let place = Place {
        top: &repo.root,
        project: &repo.root.join("proj"),
    };
    let lines = report(push, &place, &host, listed);
    assert!(
        lines.iter().all(|line| !line.contains(TOKEN)),
        "a printed line holds the token"
    );
    assert!(
        fake.targets()
            .iter()
            .filter(|seen| !seen.target.starts_with("/blob/"))
            .all(|seen| seen.authorization.as_deref() == Some(&format!("Bearer {TOKEN}")))
    );
    let targets = fake
        .targets()
        .into_iter()
        .map(|seen| seen.target.split('?').next().unwrap_or("").to_owned())
        .collect();
    Ok((lines, targets))
}

#[test]
fn a_push_prints_the_request_its_run_its_archives_and_a_line_for_each_job()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-whole")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let (lines, targets) = reported(
        &repo,
        whole_world(&repo)?,
        &push,
        Some(vec!["js-lint", "js-test"]),
    )?;
    let (head, before, tree) = (&repo.head, &repo.before, &repo.tree);
    assert_eq!(
        lines,
        vec![
            "stage: base-push".to_owned(),
            "pushed commits: 1, the first parent below them is before: yes".to_owned(),
            format!("pushed tree: {tree}"),
            "requests of the pushed commit: 1".to_owned(),
            format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1"),
            format!("candidate: {head}"),
            "compare of before and the request head: status ahead, merge base is before: yes".to_owned(),
            "runs of the request head: 1".to_owned(),
            "run 200 attempt 1: completed success, requests listed 0, tree equal, tree in local store yes".to_owned(),
            "archives of run 200: 3".to_owned(),
            "archive check attempt 1: read, 2 files, 1 records".to_owned(),
            "archive verify attempt 1: expired".to_owned(),
            "jobs: 2".to_owned(),
            "job js-lint: run no-prior".to_owned(),
            "job js-test: run no-prior".to_owned(),
            format!("gap {head} - runs.workflow_runs[].pull_requests"),
        ]
    );
    let pushed = &repo.pushed;
    assert_eq!(
        targets,
        vec![
            format!("/repos/owner/name/commits/{pushed}/pulls"),
            format!("/repos/owner/name/compare/{before}...{head}"),
            "/repos/owner/name/actions/runs".to_owned(),
            "/repos/owner/name/actions/runs/200/artifacts".to_owned(),
            "/repos/owner/name/actions/artifacts/11/zip".to_owned(),
            "/blob/11".to_owned(),
            "/repos/owner/name/actions/runs".to_owned(),
        ]
    );
    Ok(())
}

#[test]
fn each_missing_or_doubtful_fact_of_a_push_prints_its_own_line() -> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-faults")?;
    let (head, before, pushed) = (&repo.head, &repo.before, &repo.pushed);
    let whole = whole_world(&repo)?;
    let mut wrong = Vec::new();
    let mut check = |case: &str, got: Vec<String>, want: Vec<String>| {
        if got != want {
            wrong.push(format!("{case}: got {got:#?}, want {want:#?}"));
        }
    };

    let forced = push_of(&repo, &repo.forced, Some(before))?;
    let mut world = whole.clone();
    world.pulls = Some(json!([]));
    let (lines, targets) = reported(&repo, world, &forced, Some(vec!["js-lint"]))?;
    check(
        "a forced push with no request",
        lines,
        vec![
            "stage: base-push".into(),
            "pushed commits: 2, the first parent below them is before: no".into(),
            format!("pushed tree: {}", repo.tree),
            "requests of the pushed commit: 0".into(),
            "candidate: none, 0 fit".into(),
            "jobs: 1".into(),
            "job js-lint: run no-prior".into(),
        ],
    );
    check(
        "a forced push with no request: calls",
        targets,
        vec![format!("/repos/owner/name/commits/{}/pulls", repo.forced)],
    );

    let fresh = push_of(&repo, pushed, None)?;
    let (lines, _) = reported(&repo, whole.clone(), &fresh, Some(vec!["js-lint"]))?;
    let mut want: Vec<String> = vec![
        "stage: base-push".into(),
        "pushed: no earlier commit".into(),
        format!("pushed tree: {}", repo.tree),
        "requests of the pushed commit: 1".into(),
        format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1"),
        format!("candidate: {head}"),
        "runs of the request head: 1".into(),
        "run 200 attempt 1: completed success, requests listed 0, tree equal, tree in local store yes".into(),
        "archives of run 200: 3".into(),
        "archive check attempt 1: read, 2 files, 1 records".into(),
        "archive verify attempt 1: expired".into(),
        "jobs: not judged".into(),
    ];
    check("a new branch", lines, want.clone());

    let push = push_of(&repo, pushed, Some(before))?;
    let mut world = whole.clone();
    world.pulls = Some(json!([
        pull(7, head, true, BRANCH, before),
        pull(8, head, true, BRANCH, before)
    ]));
    let (lines, targets) = reported(&repo, world, &push, None)?;
    check(
        "two fitting requests",
        lines,
        vec![
            "stage: base-push".into(),
            "pushed commits: 1, the first parent below them is before: yes".into(),
            format!("pushed tree: {}", repo.tree),
            "requests of the pushed commit: 2".into(),
            format!(
                "request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1"
            ),
            format!(
                "request 8: head {head}, merged yes, base branch asked, base {before}, head repository 1"
            ),
            "candidate: none, 2 fit".into(),
            "jobs: not read".into(),
        ],
    );
    check(
        "two fitting requests: calls",
        targets,
        vec![format!("/repos/owner/name/commits/{pushed}/pulls")],
    );

    let mut world = whole.clone();
    world.pulls = Some(json!([
        pull(7, head, false, BRANCH, before),
        pull(8, head, true, "main", before),
        pull(9, "not-a-commit", true, BRANCH, "x")
    ]));
    let (lines, _) = reported(&repo, world, &push, Some(Vec::new()))?;
    check(
        "no request fits",
        lines,
        vec![
            "stage: base-push".into(),
            "pushed commits: 1, the first parent below them is before: yes".into(),
            format!("pushed tree: {}", repo.tree),
            "requests of the pushed commit: 3".into(),
            format!("request 7: head {head}, merged no, base branch asked, base {before}, head repository 1"),
            format!("request 8: head {head}, merged yes, base branch other, base {before}, head repository 1"),
            "request 9: head other-form, merged yes, base branch asked, base other-form, head repository 1".into(),
            "candidate: none, 0 fit".into(),
            "jobs: 0".into(),
        ],
    );

    let mut world = whole.clone();
    world.pulls = None;
    let (lines, _) = reported(&repo, world, &push, Some(Vec::new()))?;
    check(
        "the requests are not read",
        lines,
        vec![
            "stage: base-push".into(),
            "pushed commits: 1, the first parent below them is before: yes".into(),
            format!("pushed tree: {}", repo.tree),
            "requests of the pushed commit: not read".into(),
            "jobs: 0".into(),
        ],
    );

    let mut world = whole.clone();
    world.compare = Some(json!({
        "status": "diverged",
        "base_commit": {"sha": before},
        "merge_base_commit": {"sha": repo.forced}
    }));
    world.runs = None;
    let (lines, _) = reported(&repo, world, &push, Some(vec!["js-types"]))?;
    want = vec![
        "stage: base-push".into(),
        "pushed commits: 1, the first parent below them is before: yes".into(),
        format!("pushed tree: {}", repo.tree),
        "requests of the pushed commit: 1".into(),
        format!(
            "request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1"
        ),
        format!("candidate: {head}"),
        "compare of before and the request head: status diverged, merge base is before: no".into(),
        "runs of the request head: not read".into(),
        "jobs: 1".into(),
        "job js-types: run no-prior".into(),
        format!("gap {head} - runs: the reply is missing, unreadable or cut short"),
    ];
    check("a diverged request whose runs are not read", lines, want);

    let mut world = whole.clone();
    world.compare = None;
    world.artifacts = None;
    let (lines, _) = reported(&repo, world, &push, None)?;
    check(
        "no compare and no archive list",
        lines,
        vec![
            "stage: base-push".into(),
            "pushed commits: 1, the first parent below them is before: yes".into(),
            format!("pushed tree: {}", repo.tree),
            "requests of the pushed commit: 1".into(),
            format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1"),
            format!("candidate: {head}"),
            "compare of before and the request head: not read".into(),
            "runs of the request head: 1".into(),
            "run 200 attempt 1: completed success, requests listed 0, tree equal, tree in local store yes".into(),
            "archives of run 200: not read".into(),
            "jobs: not read".into(),
        ],
    );

    let mut world = whole.clone();
    world.blob = Some(b"not a zip".to_vec());
    world.runs = Some(json!({"total_count": 1, "workflow_runs": [{
        "id": 200, "path": ".github/workflows/ci.yml", "head_sha": head,
        "event": "pull_request", "run_attempt": 2, "status": "in_progress",
        "conclusion": null, "head_repository": {"full_name": REPO},
        "head_commit": {"id": head, "tree_id": "c".repeat(40)}
    }]}));
    let (lines, _) = reported(&repo, world, &push, None)?;
    check(
        "a run of another tree with an archive that is not a zip",
        lines,
        vec![
            "stage: base-push".into(),
            "pushed commits: 1, the first parent below them is before: yes".into(),
            format!("pushed tree: {}", repo.tree),
            "requests of the pushed commit: 1".into(),
            format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1"),
            format!("candidate: {head}"),
            "compare of before and the request head: status ahead, merge base is before: yes".into(),
            "runs of the request head: 1".into(),
            "run 200 attempt 2: in_progress none, requests listed absent, tree other, tree in local store no".into(),
            "archives of run 200: 3".into(),
            "archive check attempt 1: not a zip archive".into(),
            "archive verify attempt 1: expired".into(),
            "jobs: not read".into(),
        ],
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn only_the_known_jobs_are_named() {
    let known = [
        "js-format",
        "js-lint",
        "switch-offs-added",
        "js-types",
        "dart-analyze",
        "js-test",
        "changed-lines-covered",
    ];
    let names: Vec<String> = known.iter().map(|name| (*name).to_owned()).collect();
    assert_eq!(known_jobs(&names), Some(known.to_vec()));
    for other in ["js-lint ", "JS-LINT", "", "gate"] {
        let mut names = names.clone();
        names.insert(1, other.to_owned());
        assert_eq!(known_jobs(&names), None, "{other:?}");
    }
}

#[test]
fn a_step_that_is_not_a_push_to_the_base_branch_makes_no_host_call_and_says_run_for_both_parts()
-> Result<(), Box<dyn Error>> {
    let calls = Cell::new(0);
    let connect = || {
        calls.set(calls.get() + 1);
        Err::<Host, String>("no host".into())
    };
    let words = ["--root", ".", "--base", B40, "--base-branch", BRANCH];
    let mut vars = push_vars(A40);
    vars.insert("GITHUB_EVENT_NAME", "pull_request".into());
    let file = ends(B40, A40);
    let get = |name: &str| vars.get(name).cloned();
    let read = |path: &Path| file.clone().filter(|_| path == Path::new(EVENT_FILE));
    assert_eq!(
        run(&words, &get, &read, &connect),
        (
            vec![
                "stage: none, pull-request".to_owned(),
                "parts: check run, verify run".to_owned()
            ],
            0
        )
    );
    let faulty = ["--root", ".", "--base", A40, "--base-branch", BRANCH];
    let push = push_vars(A40);
    let get = |name: &str| push.get(name).cloned();
    assert_eq!(
        run(&faulty, &get, &read, &connect),
        (
            vec![
                "stage: refused, --base is not valid".to_owned(),
                "parts: check run, verify run".to_owned()
            ],
            0
        )
    );
    let repo = repo("stage-run-no-host")?;
    let root = repo.root.to_str().ok_or("scratch path")?;
    let in_repo = ["--root", root, "--base", B40, "--base-branch", BRANCH];
    assert_eq!(
        run(&in_repo, &get, &read, &connect),
        (
            vec![
                "stage: refused, no host connection".to_owned(),
                "parts: check run, verify run".to_owned()
            ],
            0
        )
    );
    assert_eq!(calls.get(), 1);
    let missing = repo.root.join("missing");
    let missing = missing.to_str().ok_or("scratch path")?;
    let nowhere = ["--root", missing, "--base", B40, "--base-branch", BRANCH];
    assert_eq!(
        run(&nowhere, &get, &read, &connect),
        (
            vec![
                "stage: refused, the project is not in a repository".to_owned(),
                "parts: check run, verify run".to_owned()
            ],
            0
        )
    );
    assert_eq!(calls.get(), 1);
    for bad in [
        vec!["--root", "."],
        vec![
            "--root",
            ".",
            "--base",
            B40,
            "--base-branch",
            BRANCH,
            "--root",
            ".",
        ],
        vec![
            "--root",
            ".",
            "--base",
            B40,
            "--base-branch",
            BRANCH,
            "--other",
            "x",
        ],
        vec!["--root", ".", "--base", B40, "--base-branch"],
    ] {
        let (lines, code) = run(&bad, &get, &read, &connect);
        assert_eq!((lines.len(), code), (1, 2), "{bad:?}");
    }
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[test]
fn the_host_keeps_each_reply_with_its_status_and_never_the_download_address()
-> Result<(), Box<dyn Error>> {
    let runs = json!({"total_count": 0, "workflow_runs": []}).to_string();
    let refused = br#"{"message":"Resource not accessible by integration"}"#.to_vec();
    let blob = b"PK archive bytes".to_vec();
    let served = (runs.clone(), refused.clone(), blob.clone());
    let fake = serve(move |seen, port| {
        let path = seen.target.split('?').next().unwrap_or("");
        match path {
            "/repos/owner/name/actions/runs" => Reply::bytes(served.0.clone().into_bytes()),
            "/repos/owner/name/commits/1111111111111111111111111111111111111111/pulls" => Reply {
                status: 403,
                location: None,
                body: served.1.clone(),
            },
            "/repos/owner/name/actions/artifacts/9/zip" => Reply::redirect(format!(
                "http://127.0.0.1:{port}/blob/9?sig=secret-signature"
            )),
            "/blob/9" => Reply::bytes(served.2.clone()),
            _ => Reply::missing(),
        }
    })?;
    let dir = scratch::scratch("stage-run-keep")?.join("replies");
    let host = Host::new(fake.address(), true, TOKEN.into()).keeping(dir.clone());
    assert_eq!(host.runs(REPO, HEAD)?, Vec::new());
    assert!(host.commit_pulls(REPO, HEAD).is_err());
    assert_eq!(host.download(REPO, 9)?, blob);
    assert_eq!(host.kept(), Some((4, 0)));
    let index = std::fs::read_to_string(dir.join("index.tsv"))?;
    assert_eq!(
        index.lines().collect::<Vec<_>>(),
        vec![
            format!(
                "0001\t200\tjson\t/repos/owner/name/actions/runs?head_sha={HEAD}&event=pull_request&per_page=100"
            ),
            format!("0002\t403\tjson\t/repos/owner/name/commits/{HEAD}/pulls?per_page=100"),
            "0003\t302\tredirect\t/repos/owner/name/actions/artifacts/9/zip".to_owned(),
            "0004\t200\tzip\t/repos/owner/name/actions/artifacts/9/zip".to_owned(),
        ]
    );
    assert_eq!(std::fs::read(dir.join("0001.json"))?, runs.into_bytes());
    assert_eq!(std::fs::read(dir.join("0002.json"))?, refused);
    assert_eq!(std::fs::read(dir.join("0003.redirect"))?, Vec::<u8>::new());
    assert_eq!(std::fs::read(dir.join("0004.zip"))?, blob);
    let mut files = 0;
    for entry in std::fs::read_dir(&dir)? {
        let bytes = std::fs::read(entry?.path())?;
        let holds = |part: &[u8]| bytes.windows(part.len()).any(|window| window == part);
        assert!(
            !holds(b"secret-signature") && !holds(b"/blob/") && !holds(TOKEN.as_bytes()),
            "a kept file holds the download address or the token"
        );
        files += 1;
    }
    assert_eq!(files, 5);
    Ok(())
}

#[test]
fn a_host_that_keeps_nothing_writes_nothing() -> Result<(), Box<dyn Error>> {
    let fake = serve(|_, _| Reply::json(&json!({"total_count": 0, "workflow_runs": []})))?;
    let host = Host::new(fake.address(), true, "token".into());
    assert_eq!(host.runs(REPO, HEAD)?, Vec::new());
    assert_eq!(host.kept(), None);
    Ok(())
}

#[test]
fn the_requests_of_a_commit_are_read_with_their_heads_bases_and_merge_times()
-> Result<(), Box<dyn Error>> {
    let fake = serve(|seen, _| {
        let path = seen.target.split('?').next().unwrap_or("");
        match path {
            "/repos/owner/name/commits/1111111111111111111111111111111111111111/pulls" => {
                Reply::json(&json!([
                    {
                        "number": 7, "state": "closed", "merged_at": "2026-12-22T01:34:10Z",
                        "head": {"ref": "task", "sha": HEAD, "repo": {"id": 5}},
                        "base": {"ref": "develop", "sha": "2222222222222222222222222222222222222222", "repo": {"id": 5}}
                    },
                    {
                        "number": 8, "state": "open", "merged_at": null,
                        "head": {"ref": "other", "sha": HEAD, "repo": null},
                        "base": {"ref": "main", "sha": "3333333333333333333333333333333333333333", "repo": {"id": 5}}
                    }
                ]))
            }
            "/repos/owner/name/commits/4444444444444444444444444444444444444444/pulls" => {
                Reply::json(&json!([{"number": 9}]))
            }
            _ => Reply::missing(),
        }
    })?;
    let host = Host::new(fake.address(), true, "token".into());
    let pulls = host.commit_pulls(REPO, HEAD)?;
    let read: Vec<_> = pulls
        .iter()
        .map(|pull| {
            (
                pull.number,
                pull.merged_at.is_some(),
                pull.head.git_ref.as_str(),
                pull.head.sha.as_str(),
                pull.head.repo.as_ref().and_then(|repo| repo.id),
                pull.base.git_ref.as_str(),
                pull.base.sha.as_str(),
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            (
                7,
                true,
                "task",
                HEAD,
                Some(5),
                "develop",
                "2222222222222222222222222222222222222222"
            ),
            (
                8,
                false,
                "other",
                HEAD,
                None,
                "main",
                "3333333333333333333333333333333333333333"
            ),
        ]
    );
    assert!(
        host.commit_pulls(REPO, "4444444444444444444444444444444444444444")
            .is_err()
    );
    assert!(
        host.commit_pulls(REPO, "5555555555555555555555555555555555555555")
            .is_err()
    );
    let seen = fake.targets();
    assert!(
        seen.iter()
            .all(|call| call.authorization.as_deref() == Some("Bearer token"))
    );
    let targets: Vec<String> = seen.into_iter().map(|call| call.target).collect();
    assert_eq!(
        targets,
        vec![
            format!("/repos/owner/name/commits/{HEAD}/pulls?per_page=100"),
            "/repos/owner/name/commits/4444444444444444444444444444444444444444/pulls?per_page=100"
                .to_owned(),
            "/repos/owner/name/commits/5555555555555555555555555555555555555555/pulls?per_page=100"
                .to_owned(),
        ]
    );
    Ok(())
}

const CHECKOUT: &str = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1";
const UPLOAD: &str = "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9";
const STAGE_LINE: &str = "cargo run --locked --quiet -- stage --root tests/fixtures/ts-workspace --base \"$BEFORE\" --base-branch rebuild/from-scratch --keep \"$RUNNER_TEMP/stage-replies\"";

fn workflow() -> Result<Value, Box<dyn Error>> {
    Ok(yaml_serde::from_str(include_str!(
        "../.github/workflows/ci.yml"
    ))?)
}

fn base_workflow() -> Value {
    let checkout =
        json!({"uses": CHECKOUT, "with": {"fetch-depth": 0, "persist-credentials": false}});
    let toolchain =
        json!({"name": "Install the pinned toolchain", "run": "rustup toolchain install"});
    let tools =
        json!({"name": "Install the pinned tools", "run": "cargo run --locked -- tools install"});
    let bun = "\"$(cargo run --locked --quiet --manifest-path \"$GITHUB_WORKSPACE/Cargo.toml\" -- tools path bun)\" install --frozen-lockfile --ignore-scripts";
    json!({
        "name": "ci",
        "on": {
            "push": {"branches": ["rebuild/from-scratch"]},
            "pull_request": {"branches": ["rebuild/**"]},
            "workflow_dispatch": {"inputs": {"BASE_SHA": {
                "description": "Comparison commit before the selected revision",
                "required": true,
                "type": "string"
            }}}
        },
        "permissions": {"contents": "read"},
        "concurrency": {
            "group": "ci-${{ github.event.pull_request.number || github.ref }}",
            "cancel-in-progress": true
        },
        "jobs": {
            "gate": {
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 15,
                "outputs": {"replay": "${{ steps.cases.outputs.replay }}"},
                "steps": [
                    checkout.clone(),
                    toolchain.clone(),
                    tools.clone(),
                    {
                        "name": "Install the fixture's locked packages",
                        "working-directory": "tests/fixtures/ts-workspace",
                        "run": bun
                    },
                    {
                        "name": "Gate",
                        "env": {
                            "BASE_SHA": "${{ github.event.pull_request.base.sha || github.event.before || inputs.BASE_SHA }}",
                            "RULE_CHANGES": "${{ runner.temp }}/rule-changes"
                        },
                        "run": "./gate.sh"
                    },
                    {
                        "name": "List changed reference cases",
                        "id": "cases",
                        "run": "cd \"$RUNNER_TEMP/rule-changes\"\nwc -l requests removed\ncat requests removed > replay\nif test -s replay; then echo 'replay=true' >> \"$GITHUB_OUTPUT\"; fi\n"
                    },
                    {
                        "uses": UPLOAD,
                        "if": "steps.cases.outputs.replay == 'true'",
                        "with": {
                            "name": "rule-cases",
                            "path": "${{ runner.temp }}/rule-changes/",
                            "if-no-files-found": "error",
                            "retention-days": 1
                        }
                    }
                ]
            },
            "reference": {
                "needs": "gate",
                "if": "needs.gate.outputs.replay == 'true'",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 15,
                "steps": [
                    checkout,
                    {
                        "uses": "actions/download-artifact@3e5f45b2cfb9172054b4087a40e8e0b5a5461e7c",
                        "with": {"name": "rule-cases", "path": "${{ runner.temp }}/rule-changes"}
                    },
                    {
                        "name": "Check changed answers against the pinned reference",
                        "run": "venv=\"$RUNNER_TEMP/reference\"\ncases=\"$RUNNER_TEMP/rule-changes\"\npython3.12 -m venv \"$venv\"\n\"$venv/bin/python\" -m pip install semgrep==1.187.0 pyyaml==6.0.5\ncore=$(find \"$venv/lib\" -name semgrep-core -type f)\n\"$venv/bin/python\" -B tests/rule_reference.py \"$cases/replay\" \"$cases/results\" \"$cases/delta\" \\\n  --semgrep \"$venv/bin/semgrep\" --semgrep-core \"$core\" --check-reference\n"
                    }
                ]
            },
            "project": {
                "if": "github.event_name == 'pull_request'",
                "name": "${{ matrix.command }}",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 30,
                "strategy": {"fail-fast": false, "matrix": {"command": ["check", "verify"]}},
                "env": {
                    "BASE_SHA": "${{ github.event.pull_request.base.sha }}",
                    "PROJECT": "tests/fixtures/ts-workspace"
                },
                "steps": [
                    {
                        "uses": CHECKOUT,
                        "with": {
                            "ref": "${{ github.event.pull_request.head.sha }}",
                            "fetch-depth": 0,
                            "persist-credentials": false
                        }
                    },
                    toolchain,
                    tools,
                    {
                        "name": "Install the project's locked packages without lifecycle scripts",
                        "working-directory": "tests/fixtures/ts-workspace",
                        "run": bun
                    },
                    {
                        "name": "Run the command",
                        "run": "cargo run --locked --quiet -- ${{ matrix.command }} --base \"$BASE_SHA\" --root \"$PROJECT\" --records \"$RUNNER_TEMP/records\""
                    },
                    {
                        "name": "Keep the records",
                        "if": "success()",
                        "uses": UPLOAD,
                        "with": {
                            "name": "records-${{ matrix.command }}-${{ github.run_attempt }}",
                            "path": "${{ runner.temp }}/records/**/*.json",
                            "if-no-files-found": "ignore",
                            "retention-days": 14
                        }
                    }
                ]
            }
        }
    })
}

#[test]
fn every_job_but_the_stage_job_is_the_base_job_in_every_key() -> Result<(), Box<dyn Error>> {
    let mut file = workflow()?;
    file["jobs"]
        .as_object_mut()
        .ok_or("no jobs")?
        .remove("stage")
        .ok_or("no stage job")?;
    assert_eq!(file, base_workflow());
    Ok(())
}

#[test]
fn the_stage_job_runs_only_on_a_base_push_with_read_rights_ten_minutes_and_no_power_to_fail()
-> Result<(), Box<dyn Error>> {
    assert_eq!(
        workflow()?["jobs"]["stage"],
        json!({
            "if": "github.event_name == 'push' && github.ref == 'refs/heads/rebuild/from-scratch'",
            "runs-on": "ubuntu-24.04",
            "timeout-minutes": 10,
            "continue-on-error": true,
            "permissions": {"contents": "read", "actions": "read", "pull-requests": "read"},
            "steps": [
                {"uses": CHECKOUT, "with": {"fetch-depth": 0, "persist-credentials": false}},
                {"name": "Install the pinned toolchain", "run": "rustup toolchain install"},
                {
                    "name": "Print the stage list",
                    "env": {
                        "BEFORE": "${{ github.event.before }}",
                        "GITHUB_TOKEN": "${{ github.token }}"
                    },
                    "run": STAGE_LINE
                },
                {
                    "uses": UPLOAD,
                    "if": "${{ !cancelled() }}",
                    "with": {
                        "name": "stage-replies-${{ github.run_attempt }}",
                        "path": "${{ runner.temp }}/stage-replies/",
                        "if-no-files-found": "ignore",
                        "retention-days": 7
                    }
                }
            ]
        })
    );
    Ok(())
}

#[test]
fn the_stage_words_of_the_workflow_pass_the_flag_reader() -> Result<(), Box<dyn Error>> {
    let file = workflow()?;
    let line = file["jobs"]["stage"]["steps"][2]["run"]
        .as_str()
        .ok_or("no stage line")?;
    let words: Vec<&str> = line.split(' ').map(|word| word.trim_matches('"')).collect();
    let start = words
        .iter()
        .position(|word| *word == "stage")
        .ok_or("no stage word")?;
    let flags: Vec<&str> = words.into_iter().skip(start + 1).collect();
    let connect = || Err::<Host, String>("no host".into());
    assert_eq!(
        run(&flags, &|_| None, &|_| None, &connect),
        (
            vec![
                "stage: none, not-actions".to_owned(),
                "parts: check run, verify run".to_owned()
            ],
            0
        )
    );
    Ok(())
}

fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || ".-_/+@#=".contains(c)
}

#[test]
fn a_base_branch_name_is_refused_for_each_character_outside_the_closed_set_at_each_place() {
    let vars = push_vars(A40);
    let file = ends(B40, A40);
    let mut wrong = Vec::new();
    for c in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
        for (place, name) in [
            ("alone", c.to_string()),
            ("first", format!("{c}ab")),
            ("middle", format!("a{c}b")),
            ("last", format!("ab{c}")),
        ] {
            let first = name
                .chars()
                .next()
                .is_some_and(|first| first.is_ascii_alphanumeric());
            let passes = first && name.chars().all(name_char);
            let got = judged(&vars, &file, &name, B40);
            let want = if passes {
                Want::Other("other-branch")
            } else {
                Want::Faults(vec![Fault::BaseBranch])
            };
            if got != want {
                wrong.push(format!("{:#x} {place}: got {got:?}", u32::from(c)));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong: {:?}",
        wrong.len(),
        wrong.iter().take(20).collect::<Vec<_>>()
    );
}

#[test]
fn the_stage_command_with_keep_outside_actions_says_none_and_writes_no_step_output()
-> Result<(), Box<dyn Error>> {
    let dir = scratch::scratch("stage-run-command")?;
    let output = dir.join("output");
    let out = hard_eng::work::tool_command(Path::new(env!("CARGO_BIN_EXE_hard-eng")), &dir)
        .args(["stage", "--root", "proj", "--base", B40, "--base-branch"])
        .args([BRANCH, "--keep", "replies"])
        .env("GITHUB_OUTPUT", &output)
        .output()?;
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout)?,
        "stage: none, not-actions\nparts: check run, verify run\n"
    );
    assert_eq!(String::from_utf8(out.stderr)?, "");
    assert!(!output.exists());
    assert!(!dir.join("replies").exists());
    Ok(())
}

#[test]
fn a_wrong_flag_gives_the_usage_on_stderr_alone_and_exit_2() -> Result<(), Box<dyn Error>> {
    let dir = scratch::scratch("stage-run-usage")?;
    let output = dir.join("output");
    let out = hard_eng::work::tool_command(Path::new(env!("CARGO_BIN_EXE_hard-eng")), &dir)
        .args(["stage", "--root", "proj", "--base", B40, "--base-branch"])
        .args([BRANCH, "--bogus", "x"])
        .env("GITHUB_OUTPUT", &output)
        .output()?;
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(String::from_utf8(out.stdout)?, "");
    assert_eq!(
        String::from_utf8(out.stderr)?,
        "usage: hard-eng stage --root <project> --base <commit> --base-branch <name> [--keep <dir>]\n"
    );
    assert!(!output.exists());
    Ok(())
}
