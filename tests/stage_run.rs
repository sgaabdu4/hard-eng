mod archives;
mod command;
mod fake_host;
mod own;
mod scratch;
mod sealed;

use fake_host::{Reply, serve};
use hard_eng::check::Keys;
use hard_eng::host::{Host, Limits, Stop};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use hard_eng::stage::{Class, Reason, Verdict};
use hard_eng::stage_host::Gap;
use hard_eng::stage_run::{
    Answer, Event, Fault, Listed, Owners, Parts, Place, Push, class_of, event, known_jobs, report,
    run,
};
use hard_eng::verify::Reports;
use hard_eng::work::Tool;
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

const REPO: &str = "owner/name";
const HEAD: &str = "1111111111111111111111111111111111111111";
const BRANCH: &str = "develop";
/// A time limit that a busy machine does not reach before its first call.
const SHORT: Duration = Duration::from_secs(1);
const SLOW: Duration = Duration::from_secs(2);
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
type Told = (Vec<String>, Vec<String>, Parts);
type Names = Option<Vec<&'static str>>;
type StateRow<'a> = (&'a str, Option<&'a [&'static str]>, bool, &'a str);
type PartRow<'a> = (String, World, Names, Option<&'a str>, &'a str);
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
        ("GITHUB_OUTPUT", "/output".to_owned()),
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
            named(&push.after),
            push.before.as_deref().map(named),
            named(&push.run_id),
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
            "a new branch with a base of 64 zeros",
            |_, file| *file = ends(Z40, A40),
            BRANCH,
            "0".repeat(64),
            Want::Faults(vec![Fault::BaseFlag]),
        ),
        (
            "a new branch of 64 zeros with a base of 40 zeros",
            |vars, file| {
                vars.insert("GITHUB_SHA", "c".repeat(64));
                *file = ends(&"0".repeat(64), &"c".repeat(64));
            },
            BRANCH,
            Z40.into(),
            Want::Faults(vec![Fault::BaseFlag]),
        ),
        (
            "a pushed commit of zeros",
            |vars, file| {
                vars.insert("GITHUB_SHA", Z40.into());
                *file = ends(B40, Z40);
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Sha, Fault::After]),
        ),
        (
            "a repository of dot parts",
            |vars, _| {
                vars.insert("GITHUB_REPOSITORY", "../..".into());
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Repository]),
        ),
        (
            "a repository named by one dot",
            |vars, _| {
                vars.insert("GITHUB_REPOSITORY", "owner/.".into());
            },
            BRANCH,
            B40.into(),
            Want::Faults(vec![Fault::Repository]),
        ),
        (
            "a repository named .github",
            |vars, _| {
                vars.insert("GITHUB_REPOSITORY", "owner/.github".into());
            },
            BRANCH,
            B40.into(),
            Want::Push(A40, Some(B40), "300"),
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
    let dir = scratch::scratch(&format!("stage-run-sealed-{}", std::process::id()))?;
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

#[test]
fn a_commit_that_the_sealed_git_writes_with_no_identity_logs_the_sealed_identity()
-> Result<(), Box<dyn Error>> {
    let dir = scratch::scratch("stage-run-sealed-identity")?;
    assert!(
        sealed::own_git(&dir)
            .args(["init", "-q"])
            .status()?
            .success()
    );
    let mut child = sealed::own_git(&dir)
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("no input")?
        .write_all(b"commit refs/heads/one\ncommitter f <f@example.invalid> 1 +0000\ndata 0\n\n")?;
    assert!(child.wait()?.success());
    let log = std::fs::read_to_string(dir.join(".git/logs/refs/heads/one"))?;
    assert!(
        log.contains(" Sealed Tester <sealed@example.invalid> "),
        "the reflog does not name the sealed identity"
    );
    Ok(())
}

#[test]
fn a_git_alias_of_the_sealed_git_sees_the_sealed_time_zone() -> Result<(), Box<dyn Error>> {
    let dir = scratch::scratch("stage-run-sealed-zone")?;
    let out = sealed::own_git(&dir)
        .args(["-c", "alias.zone=!printf %s \"$TZ\"", "zone"])
        .output()?;
    assert!(
        out.status.success() && out.stdout == b"UTC0",
        "{}{}",
        out.stdout.escape_ascii(),
        out.stderr.escape_ascii()
    );
    Ok(())
}

#[test]
fn a_clone_by_the_sealed_git_gives_a_fixed_agent_and_not_the_system_name()
-> Result<(), Box<dyn Error>> {
    let dir = scratch::scratch("stage-run-sealed-agent")?;
    let source = dir.join("source");
    std::fs::create_dir_all(&source)?;
    git(&source, &["init", "-q"])?;
    git(&source, &["commit", "-q", "--allow-empty", "-m", "one"])?;
    let packets = dir.join("packets");
    let cloned = sealed::own_git(&dir)
        .env("GIT_TRACE_PACKET", &packets)
        .args(["clone", "-q", "source", "copy"])
        .status()?;
    assert!(cloned.success());
    let agents: BTreeMap<String, usize> = std::fs::read_to_string(&packets)?
        .split_whitespace()
        .filter_map(|word| word.strip_prefix("agent="))
        .fold(BTreeMap::new(), |mut seen, agent| {
            *seen.entry(agent.to_owned()).or_default() += 1;
            seen
        });
    assert!(
        !agents.is_empty() && agents.keys().all(|agent| agent == "git/sealed"),
        "{agents:?}"
    );
    Ok(())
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

/// A merge into the release branch with the files of `files`.
fn release(
    root: &Path,
    files: &str,
    before: Option<&str>,
    head: &str,
) -> Result<String, Box<dyn Error>> {
    let files = git(root, &["rev-parse", &format!("{files}^{{tree}}")])?;
    let before = match before {
        Some(before) => before.to_owned(),
        None => git(root, &["commit-tree", &files, "-m", "start"])?,
    };
    let parents = ["-p", &before, "-p", head, "-m", "release"];
    git(
        root,
        &[&["commit-tree", files.as_str()], &parents[..]].concat(),
    )
}

/// The answer of the host about a head that lacks the merge of the last release.
fn lacking(before: &str, shared: &str) -> Value {
    json!({
        "status": "diverged",
        "behind_by": 1,
        "base_commit": {"sha": before},
        "merge_base_commit": {"sha": shared}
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
    jobs: Option<Value>,
    artifacts: Option<Value>,
    blob: Option<Vec<u8>>,
    verify: Option<Vec<u8>>,
    pause: Duration,
    limits: Limits,
    next: Vec<(&'static str, &'static str)>,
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
            "behind_by": 0,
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
        jobs: Some(json!({"total_count": 0, "jobs": []})),
        blob: Some(archive(repo)?),
        verify: None,
        pause: Duration::ZERO,
        limits: hard_eng::stage_run::limits(),
        next: Vec::new(),
    })
}

fn serve_world(world: World) -> std::io::Result<fake_host::Fake> {
    serve(move |seen, port| {
        let path = seen.target.split('?').next().unwrap_or("");
        let found = |value: &Option<Value>| value.as_ref().map_or_else(Reply::missing, Reply::json);
        let listed = |list: &str, value: &Option<Value>| {
            let mut reply = found(value);
            if let Some((_, link)) = world.next.iter().find(|(name, _)| *name == list) {
                reply.links = vec![link.replace("{port}", &port.to_string())];
            }
            reply
        };
        let zip = path
            .strip_prefix("/repos/owner/name/actions/artifacts/")
            .and_then(|rest| rest.strip_suffix("/zip"));
        let reply = if path.ends_with("/pulls") && path.starts_with("/repos/owner/name/commits/") {
            listed("pulls", &world.pulls)
        } else if path.starts_with("/repos/owner/name/compare/") {
            found(&world.compare)
        } else if path == "/repos/owner/name/actions/runs" {
            listed("runs", &world.runs)
        } else if path.starts_with("/repos/owner/name/actions/runs/200/attempts/")
            && path.ends_with("/jobs")
        {
            listed("jobs", &world.jobs)
        } else if path == "/repos/owner/name/actions/runs/200/artifacts" {
            listed("artifacts", &world.artifacts)
        } else if let Some(id) = zip {
            Reply::redirect(format!("http://127.0.0.1:{port}/blob/{id}"))
        } else if path.starts_with("/blob/") {
            let own = world.verify.clone().filter(|_| path == "/blob/12");
            own.or_else(|| world.blob.clone())
                .map_or_else(Reply::missing, Reply::bytes)
        } else {
            Reply::missing()
        };
        Reply {
            pause: world.pause,
            ..reply
        }
    })
}

fn reported(
    repo: &Repo,
    world: World,
    push: &Push,
    listed: Option<Vec<&'static str>>,
) -> Result<(Vec<String>, Vec<String>), Box<dyn Error>> {
    reported_in(repo, world, push, listed, &repo.root.join("proj"))
}

fn any_output(_: &Path, _: &str) -> bool {
    true
}

fn no_owner() -> Owners<'static> {
    const ABSENT: &str = "the owner is not given in this test";
    Owners {
        check: &|_, _| Err(ABSENT.to_owned()),
        verify: &|_, _, _| Err(ABSENT.to_owned()),
    }
}

fn reported_in(
    repo: &Repo,
    world: World,
    push: &Push,
    listed: Option<Vec<&'static str>>,
    project: &Path,
) -> Result<(Vec<String>, Vec<String>), Box<dyn Error>> {
    let (lines, seen, _) = told_in(repo, world, push, listed, project)?;
    Ok((lines, seen))
}

fn told_in(
    repo: &Repo,
    world: World,
    push: &Push,
    listed: Option<Vec<&'static str>>,
    project: &Path,
) -> Result<Told, Box<dyn Error>> {
    let keys = || {
        Ok(Keys {
            tree: repo.tree.clone(),
            jobs: PROJECT_JOBS
                .iter()
                .map(|job| ((*job).to_owned(), Ok(record_key(repo, job))))
                .collect(),
            refused: None,
        })
    };
    let owners = Owners {
        check: &|_, _| keys(),
        verify: &|_, _, _| keys(),
    };
    told(repo, world, push, listed, project, owners)
}

fn reported_with(
    repo: &Repo,
    world: World,
    push: &Push,
    listed: Option<Vec<&'static str>>,
    project: &Path,
    owners: Owners,
) -> Result<(Vec<String>, Vec<String>), Box<dyn Error>> {
    let (lines, seen, _) = told(repo, world, push, listed, project, owners)?;
    Ok((lines, seen))
}

fn told(
    repo: &Repo,
    world: World,
    push: &Push,
    listed: Option<Vec<&'static str>>,
    project: &Path,
    owners: Owners,
) -> Result<Told, Box<dyn Error>> {
    let limits = world.limits;
    let fake = serve_world(world)?;
    let host = Host::new(fake.address(), true, TOKEN.into()).limited(limits);
    let place = Place {
        top: &repo.root,
        project,
    };
    let (lines, parts) = report(push, &place, &host, Listed::of(listed), owners);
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
    Ok((lines, targets, parts))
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
            format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"),
            format!("candidate: {head}"),
            "compare of before and the request head: status ahead, merge base is before: yes".to_owned(),
            "runs of the request head: 1".to_owned(),
            "run 200 attempt 1: completed success, requests listed 0, tree equal, tree in local store yes".to_owned(),
            "jobs of run 200 attempt 1: 0".to_owned(),
            "archives of run 200: 3".to_owned(),
            "archive check attempt 1: read, 2 files, 1 records".to_owned(),
            "archive verify attempt 1: expired".to_owned(),
            "jobs: 2".to_owned(),
            "job js-lint: run no-prior".to_owned(),
            "job js-test: run no-prior".to_owned(),
            "key js-lint: no record, the job of a request run is not read".to_owned(),
            "key js-test: no record, the job of a request run is not read".to_owned(),
            format!("gap {head} js-lint jobs.jobs[].name"),
            format!("gap {head} js-test jobs.jobs[].name"),
            format!("proof: check is not covered, {PROOF}"),
            format!("proof: verify is not covered, {PROOF}"),
        ]
    );
    let pushed = &repo.pushed;
    assert_eq!(
        targets,
        vec![
            format!("/repos/owner/name/commits/{pushed}/pulls"),
            format!("/repos/owner/name/compare/{before}...{head}"),
            "/repos/owner/name/actions/runs".to_owned(),
            "/repos/owner/name/actions/runs/200/attempts/1/jobs".to_owned(),
            "/repos/owner/name/actions/runs/200/artifacts".to_owned(),
            "/repos/owner/name/actions/artifacts/11/zip".to_owned(),
            "/blob/11".to_owned(),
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
            "key js-lint: no record, the job of a request run is not read".into(),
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
        format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"),
        format!("candidate: {head}"),
        "runs of the request head: 1".into(),
        "run 200 attempt 1: completed success, requests listed 0, tree equal, tree in local store yes".into(),
        "jobs of run 200 attempt 1: 0".into(),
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
                "request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"
            ),
            format!(
                "request 8: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"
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
    let mut empty_time = pull(10, head, true, BRANCH, before);
    empty_time["merged_at"] = json!("");
    world.pulls = Some(json!([
        pull(7, head, false, BRANCH, before),
        pull(8, head, true, "main", before),
        pull(9, "not-a-commit", true, BRANCH, "x"),
        empty_time
    ]));
    let (lines, _) = reported(&repo, world, &push, Some(Vec::new()))?;
    check(
        "no request fits",
        lines,
        vec![
            "stage: base-push".into(),
            "pushed commits: 1, the first parent below them is before: yes".into(),
            format!("pushed tree: {}", repo.tree),
            "requests of the pushed commit: 4".into(),
            format!("request 7: head {head}, merged no, base branch asked, base {before}, head repository 1, base repository 1"),
            format!("request 8: head {head}, merged yes, base branch other, base {before}, head repository 1, base repository 1"),
            "request 9: head other-form, merged yes, base branch asked, base other-form, head repository 1, base repository 1".into(),
            format!("request 10: head {head}, merged no, base branch asked, base {before}, head repository 1, base repository 1"),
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
            absent(
                "requests of the pushed commit",
                &format!("/repos/owner/name/commits/{pushed}/pulls?per_page=100"),
            ),
            "jobs: 0".into(),
        ],
    );

    let mut world = whole.clone();
    world.compare = Some(json!({
        "status": "diverged",
        "behind_by": 1,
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
            "request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"
        ),
        format!("candidate: {head}"),
        "compare of before and the request head: status diverged, merge base is before: no".into(),
        absent(
            "runs of the request head",
            &format!(
                "/repos/owner/name/actions/runs?head_sha={head}&event=pull_request&per_page=100"
            ),
        ),
        "jobs: 1".into(),
        "job js-types: run no-prior".into(),
        "key js-types: no record, the job of a request run is not read".into(),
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
            format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"),
            format!("candidate: {head}"),
            "compare of before and the request head: not read".into(),
            "runs of the request head: 1".into(),
            "run 200 attempt 1: completed success, requests listed 0, tree equal, tree in local store yes".into(),
            "jobs of run 200 attempt 1: 0".into(),
            absent(
                "archives of run 200",
                "/repos/owner/name/actions/runs/200/artifacts?per_page=100",
            ),
            "jobs: not read".into(),
        ],
    );

    let mut world = whole.clone();
    world.blob = Some(b"not a zip".to_vec());
    world.artifacts = Some(json!({"total_count": 2, "artifacts": [
        {"id": 11, "name": "records-check-2", "expired": false,
         "workflow_run": {"id": 200, "head_sha": head}},
        {"id": 12, "name": "records-verify-1", "expired": true,
         "workflow_run": {"id": 200, "head_sha": head}}
    ]}));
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
            format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"),
            format!("candidate: {head}"),
            "compare of before and the request head: status ahead, merge base is before: yes".into(),
            "runs of the request head: 1".into(),
            "run 200 attempt 2: in_progress none, requests listed absent, tree other, tree in local store no".into(),
            "jobs of run 200 attempt 2: 0".into(),
            "archives of run 200: 2".into(),
            "archive check attempt 2: not a zip archive".into(),
            "archive verify attempt 1: not read, other attempt".into(),
            "jobs: not read".into(),
        ],
    );

    let mut world = whole.clone();
    world.artifacts = Some(json!({"total_count": 2, "artifacts": [
        {"id": 11, "name": "records-check-1", "expired": false,
         "workflow_run": {"id": 200, "head_sha": head}},
        {"id": 14, "name": "records-check-1", "expired": false,
         "workflow_run": {"id": 200, "head_sha": head}}
    ]}));
    let (lines, targets) = reported(&repo, world, &push, None)?;
    check(
        "two archives with one name",
        lines,
        vec![
            "stage: base-push".into(),
            "pushed commits: 1, the first parent below them is before: yes".into(),
            format!("pushed tree: {}", repo.tree),
            "requests of the pushed commit: 1".into(),
            format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"),
            format!("candidate: {head}"),
            "compare of before and the request head: status ahead, merge base is before: yes".into(),
            "runs of the request head: 1".into(),
            "run 200 attempt 1: completed success, requests listed 0, tree equal, tree in local store yes".into(),
            "jobs of run 200 attempt 1: 0".into(),
            "archives of run 200: 2".into(),
            "archive check attempt 1: not read, named twice".into(),
            "archive check attempt 1: not read, named twice".into(),
            "jobs: not read".into(),
        ],
    );
    check(
        "two archives with one name: no download",
        targets
            .into_iter()
            .filter(|target| target.ends_with("/zip") || target.starts_with("/blob/"))
            .collect(),
        Vec::new(),
    );

    let mut world = whole.clone();
    world.jobs = None;
    let (lines, _) = reported(&repo, world, &push, None)?;
    check(
        "the jobs of the newest attempt are not read",
        lines,
        vec![
            "stage: base-push".into(),
            "pushed commits: 1, the first parent below them is before: yes".into(),
            format!("pushed tree: {}", repo.tree),
            "requests of the pushed commit: 1".into(),
            format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"),
            format!("candidate: {head}"),
            "compare of before and the request head: status ahead, merge base is before: yes".into(),
            "runs of the request head: 1".into(),
            "run 200 attempt 1: completed success, requests listed 0, tree equal, tree in local store yes".into(),
            absent(
                "jobs of run 200 attempt 1",
                "/repos/owner/name/actions/runs/200/attempts/1/jobs?per_page=100",
            ),
            "archives of run 200: 3".into(),
            "archive check attempt 1: read, 2 files, 1 records".into(),
            "archive verify attempt 1: expired".into(),
            "jobs: not read".into(),
        ],
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

fn absent(list: &str, path: &str) -> String {
    format!(
        "{list}: not read, GET {path}: the host answered 404. Next step: check the token's rights (actions: read, pull-requests: read, and for the checks of other apps checks: read and statuses: read) and the repository name."
    )
}

fn run_entry(id: u64, path: &str, attempt: u32, head: &str, tree: &str) -> Value {
    json!({
        "id": id, "path": path, "head_sha": head, "event": "pull_request",
        "run_attempt": attempt, "status": "completed", "conclusion": "success",
        "head_branch": "task", "head_repository": {"id": 1, "full_name": REPO},
        "repository": {"id": 1, "full_name": REPO},
        "head_commit": {"id": head, "tree_id": tree}, "pull_requests": []
    })
}

#[test]
fn many_runs_attempts_and_archives_make_two_downloads_and_nine_calls() -> Result<(), Box<dyn Error>>
{
    let repo = repo("stage-run-many")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let (head, before, tree, pushed) = (&repo.head, &repo.before, &repo.tree, &repo.pushed);
    let mut world = whole_world(&repo)?;
    let mut pushed_run = run_entry(400, ".github/workflows/ci.yml", 2, head, tree);
    pushed_run["event"] = json!("push");
    world.runs = Some(json!({"total_count": 4, "workflow_runs": [
        run_entry(150, ".github/workflows/ci.yml", 4, head, "HEAD"),
        run_entry(300, ".github/workflows/other.yml", 1, head, tree),
        pushed_run,
        run_entry(200, ".github/workflows/ci.yml", 30, head, tree)
    ]}));
    let owned = |id: u64, name: String, owner: u64| {
        json!({"id": id, "name": name, "expired": false,
               "workflow_run": {"id": owner, "head_sha": head}})
    };
    let mut artifacts = vec![
        owned(1, "records-check-0".into(), 200),
        owned(2, "records-lint-30".into(), 200),
        owned(3, "records-check-31".into(), 999),
    ];
    let mut archives = vec![
        "archives of run 200: 63".to_owned(),
        "archive check attempt 31: not read, other run".to_owned(),
    ];
    for attempt in 1..=30_u64 {
        for (part, id) in [("check", 100 + attempt), ("verify", 200 + attempt)] {
            artifacts.push(owned(id, format!("records-{part}-{attempt}"), 200));
            archives.push(if attempt == 30 {
                format!("archive {part} attempt 30: read, 2 files, 1 records")
            } else {
                format!("archive {part} attempt {attempt}: not read, other attempt")
            });
        }
    }
    world.artifacts = Some(json!({"total_count": 63, "artifacts": artifacts}));
    let (lines, targets) = reported(&repo, world, &push, Some(vec!["js-lint"]))?;
    let mut want = vec![
        "stage: base-push".to_owned(),
        "pushed commits: 1, the first parent below them is before: yes".to_owned(),
        format!("pushed tree: {tree}"),
        "requests of the pushed commit: 1".to_owned(),
        format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"),
        format!("candidate: {head}"),
        "compare of before and the request head: status ahead, merge base is before: yes".to_owned(),
        "runs of the request head: 2".to_owned(),
        "run 150 attempt 4: completed success, requests listed 0, tree other, tree in local store no".to_owned(),
        "run 200 attempt 30: completed success, requests listed 0, tree equal, tree in local store yes".to_owned(),
        "jobs of run 200 attempt 30: 0".to_owned(),
    ];
    want.extend(archives);
    want.extend([
        "jobs: 1".to_owned(),
        "job js-lint: run no-prior".to_owned(),
        "key js-lint: no record, the job of a request run is not read".to_owned(),
        format!("gap {head} js-lint jobs.jobs[].name"),
        format!("proof: check is not covered, {PROOF}"),
    ]);
    assert_eq!(lines, want);
    assert_eq!(
        targets,
        vec![
            format!("/repos/owner/name/commits/{pushed}/pulls"),
            format!("/repos/owner/name/compare/{before}...{head}"),
            "/repos/owner/name/actions/runs".to_owned(),
            "/repos/owner/name/actions/runs/200/attempts/30/jobs".to_owned(),
            "/repos/owner/name/actions/runs/200/artifacts".to_owned(),
            "/repos/owner/name/actions/artifacts/130/zip".to_owned(),
            "/blob/130".to_owned(),
            "/repos/owner/name/actions/artifacts/230/zip".to_owned(),
            "/blob/230".to_owned(),
        ]
    );
    Ok(())
}

#[test]
fn a_cut_page_or_a_request_from_another_repository_names_no_candidate() -> Result<(), Box<dyn Error>>
{
    let repo = repo("stage-run-no-candidate")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let (head, before, tree, pushed) = (&repo.head, &repo.before, &repo.tree, &repo.pushed);
    let start = vec![
        "stage: base-push".to_owned(),
        "pushed commits: 1, the first parent below them is before: yes".to_owned(),
        format!("pushed tree: {tree}"),
    ];
    let mut world = whole_world(&repo)?;
    world.pulls = Some(Value::Array(
        (1..=100)
            .map(|number| pull(number, head, true, BRANCH, before))
            .collect(),
    ));
    let (lines, targets) = reported(&repo, world, &push, Some(Vec::new()))?;
    let mut want = start.clone();
    let pulls = format!("/repos/owner/name/commits/{pushed}/pulls?per_page=100");
    want.extend([
        format!("requests of the pushed commit: not read, GET {pulls}: the host gave 100 items, a full page, so the answer is not read in full. Next step: ask for a program that reads more than one page."),
        "jobs: 0".to_owned(),
    ]);
    assert_eq!(lines, want);
    assert_eq!(
        targets,
        vec![format!("/repos/owner/name/commits/{pushed}/pulls")]
    );

    for (link, cause) in [
        (
            "<http://127.0.0.1:{port}/?page=2>; rel=\"next\"",
            "the host gave 1 item and names a next page, so the answer is not read in full. Next step: ask for a program that reads more than one page.",
        ),
        (
            "<http://127.0.0.1:{port}/?page=2>; rel=\"next",
            "the Link header of the host cannot be read, so it is not known if a next page exists, and the answer is not read in full.",
        ),
    ] {
        let mut world = whole_world(&repo)?;
        world.next = vec![("pulls", link)];
        let (lines, targets) = reported(&repo, world, &push, Some(Vec::new()))?;
        let mut want = start.clone();
        want.extend([
            format!("requests of the pushed commit: not read, GET {pulls}: {cause}"),
            "jobs: 0".to_owned(),
        ]);
        assert_eq!(lines, want, "{link}");
        assert_eq!(
            targets,
            vec![format!("/repos/owner/name/commits/{pushed}/pulls")]
        );
    }

    let side = |number: u64, head_repo: Value, base_repo: Value| {
        json!({
            "number": number, "merged_at": "2026-12-22T01:34:10Z",
            "head": {"ref": "task", "sha": head, "repo": head_repo},
            "base": {"ref": BRANCH, "sha": before, "repo": base_repo}
        })
    };
    let mut world = whole_world(&repo)?;
    world.pulls = Some(json!([
        side(7, json!({"id": 2}), json!({"id": 1})),
        side(8, Value::Null, json!({"id": 1})),
        side(9, json!({}), json!({}))
    ]));
    let (lines, _) = reported(&repo, world, &push, Some(Vec::new()))?;
    let mut want = start;
    want.extend([
        "requests of the pushed commit: 3".to_owned(),
        format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 2, base repository 1"),
        format!("request 8: head {head}, merged yes, base branch asked, base {before}, head repository none, base repository 1"),
        format!("request 9: head {head}, merged yes, base branch asked, base {before}, head repository none, base repository none"),
        "candidate: none, 0 fit".to_owned(),
        "jobs: 0".to_owned(),
    ]);
    assert_eq!(lines, want);
    Ok(())
}

#[test]
fn the_kept_line_counts_each_reply_that_could_not_be_kept() -> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-keep-faults")?;
    let root = repo.root.to_str().ok_or("scratch path")?;
    let keep = repo.root.join("keep");
    std::os::unix::fs::symlink(repo.root.join("no-such-folder"), &keep)?;
    let keep_text = keep.to_str().ok_or("scratch path")?;
    let mut world = whole_world(&repo)?;
    world.pulls = None;
    let fake = serve_world(world)?;
    let connect = || Ok::<Host, String>(Host::new(fake.address(), true, TOKEN.into()));
    let vars = push_vars(&repo.pushed);
    let file = ends(&repo.before, &repo.pushed);
    let get = |name: &str| vars.get(name).cloned();
    let read = |path: &Path| file.clone().filter(|_| path == Path::new(EVENT_FILE));
    let words = [
        "--root",
        root,
        "--base",
        &repo.before,
        "--base-branch",
        BRANCH,
        "--keep",
        keep_text,
    ];
    let (lines, code) = run(&words, &get, &read, &any_output, &connect, no_owner());
    assert_eq!(code, 0);
    assert_eq!(
        lines.iter().rev().take(2).collect::<Vec<_>>(),
        vec![
            "parts: check run, verify run",
            "kept: 1 replies, 1 not kept"
        ],
        "{lines:#?}"
    );
    Ok(())
}

#[test]
fn the_archive_print_says_not_read_for_a_failed_download_and_counts_json_records_of_files()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-archive-rows")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let archive_lines = |lines: Vec<String>| -> Vec<String> {
        lines
            .into_iter()
            .filter(|line| line.starts_with("archive "))
            .collect()
    };
    let mut world = whole_world(&repo)?;
    world.blob = None;
    let (lines, _) = reported(&repo, world, &push, None)?;
    assert_eq!(
        archive_lines(lines),
        vec![
            "archive check attempt 1: not read",
            "archive verify attempt 1: expired"
        ]
    );
    let record = earlier_record(&repo, "js-lint", &RECORDS_PATHS)?.to_json()?;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    writer.add_directory("records/", options)?;
    writer.start_file("records/js-lint.json", options)?;
    writer.write_all(record.as_bytes())?;
    writer.start_file("records/js-lint.txt", options)?;
    writer.write_all(record.as_bytes())?;
    let mut world = whole_world(&repo)?;
    world.blob = Some(writer.finish()?.into_inner());
    let (lines, _) = reported(&repo, world, &push, None)?;
    assert_eq!(
        archive_lines(lines),
        vec![
            "archive check attempt 1: read, 2 files, 1 records",
            "archive verify attempt 1: expired"
        ]
    );
    Ok(())
}

/// Commits one on the other above `before`, the oldest first. One process makes all of them.
fn chain(repo: &Repo, count: usize) -> Result<Vec<String>, Box<dyn Error>> {
    let step =
        "commit refs/heads/chain\ncommitter fixture <fixture@example.invalid> now\ndata 4\nstep\n";
    let first = format!("{step}from {}\nM 040000 {} \"\"\n", repo.before, repo.tree);
    let stream = first + &step.repeat(count - 1);
    let mut child = sealed::own_git(&repo.root)
        .args(["fast-import", "--quiet", "--date-format=now"])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut to = child.stdin.take().ok_or("no input of git")?;
    to.write_all(stream.as_bytes())?;
    drop(to);
    let status = child.wait()?;
    if !status.success() {
        return Err(format!("git fast-import: {status}").into());
    }
    let span = format!("{}..refs/heads/chain", repo.before);
    let made = git(&repo.root, &["rev-list", "--reverse", &span])?;
    git(&repo.root, &["update-ref", "-d", "refs/heads/chain"])?;
    Ok(made.lines().map(str::to_owned).collect())
}

#[test]
fn a_push_of_more_than_1000_commits_says_more_than_1000() -> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-walk")?;
    let tips = chain(&repo, 1001)?;
    let mut world = whole_world(&repo)?;
    world.pulls = None;
    for (count, line) in [
        (
            1000,
            "pushed commits: 1000, the first parent below them is before: yes",
        ),
        (
            1001,
            "pushed commits: more than 1000, the first parent below them is before: no",
        ),
    ] {
        let after = tips.get(count - 1).ok_or("a tip of the chain")?;
        let push = push_of(&repo, after, Some(&repo.before))?;
        let (lines, _) = reported(&repo, world.clone(), &push, None)?;
        assert_eq!(lines.get(1).map(String::as_str), Some(line), "{count}");
    }
    Ok(())
}

fn record_key(repo: &Repo, job: &str) -> String {
    let text = format!("owner {job} {} {}", repo.tree, repo.before);
    hard_eng::tools::sha256_hex(text.as_bytes())
}

fn earlier_record(repo: &Repo, job: &str, paths: &[&str]) -> Result<Record, Box<dyn Error>> {
    Ok(Record {
        kind: Kind::CheckJob { job: job.into() },
        writer: Writer::CiRun {
            workflow: ".github/workflows/ci.yml".into(),
            run_id: "200".into(),
            attempt: 1,
        },
        subject: Subject {
            tree: repo.tree.clone(),
            base: repo.before.clone(),
            paths: paths.iter().map(|path| (*path).to_owned()).collect(),
        },
        inputs: record_key(repo, job),
        result: Outcome::Success,
        evidence: Evidence::ToolReport {
            path: "report".into(),
        },
    })
}

fn covering_world(repo: &Repo, head: &str, paths: &[&str]) -> Result<World, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for job in BOTH {
        writer.start_file(format!("{}/{job}.json", repo.tree), options)?;
        writer.write_all(earlier_record(repo, job, paths)?.to_json()?.as_bytes())?;
    }
    let job = |name: &str| {
        json!({
            "name": name, "run_id": 200, "head_sha": head, "head_branch": "task",
            "run_attempt": 1, "status": "completed", "conclusion": "success",
            "steps": [{"name": "Run the command", "status": "completed", "conclusion": "success", "number": 1}]
        })
    };
    let owner = json!({
        "id": 200, "head_sha": head, "head_branch": "task",
        "repository_id": 1, "head_repository_id": 1
    });
    Ok(World {
        pulls: Some(json!([pull(7, head, true, BRANCH, &repo.before)])),
        compare: Some(json!({
            "status": "ahead",
            "behind_by": 0,
            "base_commit": {"sha": repo.before},
            "merge_base_commit": {"sha": repo.before}
        })),
        runs: Some(json!({"total_count": 1, "workflow_runs": [{
            "id": 200, "path": ".github/workflows/ci.yml", "head_sha": head,
            "event": "pull_request", "run_attempt": 1, "status": "completed",
            "conclusion": "success", "head_branch": "task",
            "head_repository": {"id": 1, "full_name": REPO},
            "repository": {"id": 1, "full_name": REPO},
            "head_commit": {"id": head, "tree_id": repo.tree},
            "pull_requests": []
        }]})),
        jobs: Some(json!({"total_count": 2, "jobs": [job("check"), job("verify")]})),
        artifacts: Some(json!({"total_count": 2, "artifacts": [
            {"id": 11, "name": "records-check-1", "expired": false, "workflow_run": owner},
            {"id": 12, "name": "records-verify-1", "expired": false, "workflow_run": owner}
        ]})),
        blob: Some(writer.finish()?.into_inner()),
        verify: None,
        pause: Duration::ZERO,
        limits: hard_eng::stage_run::limits(),
        next: Vec::new(),
    })
}

const BOTH: [&str; 2] = ["js-lint", "js-test"];
const PROJECT_JOBS: [&str; 11] = [
    "js-format",
    "js-lint",
    "switch-offs-added",
    "own-rules",
    "js-types",
    "secrets",
    "risky-code",
    "dead-code",
    "js-test",
    "changed-lines-covered",
    "test-rules",
];
const RECORDS_PATHS: [&str; 1] = ["proj/a.txt"];

fn padded_archive(repo: &Repo, pads: usize, filler: u64) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_level(Some(1));
    for job in BOTH {
        writer.start_file(format!("{}/{job}.json", repo.tree), options)?;
        writer.write_all(
            earlier_record(repo, job, &RECORDS_PATHS)?
                .to_json()?
                .as_bytes(),
        )?;
    }
    for index in 0..pads {
        writer.start_file(format!("pad/{index}.txt"), options)?;
    }
    if filler > 0 {
        writer.start_file("filler.bin", options)?;
        std::io::copy(
            &mut std::io::Read::take(std::io::repeat(0), filler),
            &mut writer,
        )?;
    }
    Ok(writer.finish()?.into_inner())
}

#[test]
fn an_archive_is_read_up_to_512_entries_and_64_mib_unpacked() -> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-caps")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let mut records = 0;
    for job in BOTH {
        records += earlier_record(&repo, job, &RECORDS_PATHS)?.to_json()?.len() as u64;
    }
    let cap = 64 * 1024 * 1024;
    let mut good = Vec::new();
    for job in BOTH {
        let record = earlier_record(&repo, job, &RECORDS_PATHS)?;
        good.push((
            format!("{}/{job}.json", repo.tree),
            record.to_json()?.into_bytes(),
        ));
    }
    let failed = Record {
        result: Outcome::Failure,
        ..earlier_record(&repo, "js-lint", &RECORDS_PATHS)?
    }
    .to_json()?;
    let mut rows = vec![
        (
            "512 entries",
            padded_archive(&repo, 510, 0)?,
            "read, 512 files, 2 records".to_owned(),
            true,
        ),
        (
            "513 entries",
            padded_archive(&repo, 511, 0)?,
            "not read, more than 512 entries".to_owned(),
            false,
        ),
        (
            "64 MiB unpacked",
            padded_archive(&repo, 0, cap - records)?,
            "read, 3 files, 2 records".to_owned(),
            true,
        ),
        (
            "one byte over 64 MiB unpacked",
            padded_archive(&repo, 0, cap - records + 1)?,
            "not read, more than 64 MiB unpacked".to_owned(),
            false,
        ),
        (
            "a stored record of exactly 8 MiB",
            archives::at_limit(&good)?,
            "read, 2 files, 2 records".to_owned(),
            true,
        ),
    ];
    // `check` keeps the run over the whole project there, for the old findings.
    rows.push((
        "the same names in the folder of the whole project",
        with_whole(&padded_archive(&repo, 0, 0)?)?,
        "read, 4 files, 2 records".to_owned(),
        true,
    ));
    for (case, blob, word) in archives::broken(&good, failed.as_bytes())? {
        rows.push((case, blob, format!("not read, {word}"), false));
    }
    let mut wrong = Vec::new();
    for (case, blob, state, covers) in rows {
        let mut world = covering_world(&repo, &repo.head, &RECORDS_PATHS)?;
        world.blob = Some(blob);
        let (lines, _) = reported_in(
            &repo,
            world,
            &push,
            Some(vec!["js-lint", "js-test"]),
            &repo.root,
        )?;
        let got: Vec<String> = lines
            .into_iter()
            .filter(|line| {
                line.starts_with("archive ") || line.starts_with("job ") || line.starts_with("gap ")
            })
            .collect();
        let verdict = if covers {
            "covered by run 200 attempt 1"
        } else {
            "run record-unreadable"
        };
        let want = vec![
            format!("archive check attempt 1: {state}"),
            format!("archive verify attempt 1: {state}"),
            format!("job js-lint: {verdict}"),
            format!("job js-test: {verdict}"),
        ];
        if got != want {
            wrong.push(format!("{case}: got {got:#?}, want {want:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

fn with_whole(archive: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut read = zip::ZipArchive::new(Cursor::new(archive))?;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for place in ["", "whole/"] {
        for index in 0..read.len() {
            let mut entry = read.by_index(index)?;
            writer.start_file(format!("{place}{}", entry.name()?), options)?;
            std::io::copy(&mut entry, &mut writer)?;
        }
    }
    Ok(writer.finish()?.into_inner())
}

fn judged_lines(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .filter(|line| line.starts_with("job ") || line.starts_with("gap "))
        .collect()
}

#[test]
fn a_merged_request_of_the_pushed_commit_is_judged_against_before_and_the_run_tree()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-covered")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let covered = vec![
        "job js-lint: covered by run 200 attempt 1".to_owned(),
        "job js-test: covered by run 200 attempt 1".to_owned(),
    ];
    let judge_in = |world: World, project: &Path| -> Result<Vec<String>, Box<dyn Error>> {
        let (lines, _) = reported_in(
            &repo,
            world,
            &push,
            Some(vec!["js-lint", "js-test"]),
            project,
        )?;
        Ok(judged_lines(lines))
    };
    let judge = |world: World| judge_in(world, &repo.root);
    let mut wrong = Vec::new();
    let mut check = |case: &str, got: Vec<String>, want: &[String]| {
        if got != want {
            wrong.push(format!("{case}: got {got:#?}, want {want:#?}"));
        }
    };
    let paths = ["proj/a.txt"];
    check(
        "the run lists no request",
        judge(covering_world(&repo, &repo.head, &paths)?)?,
        &covered,
    );

    let (lines, _) = reported_in(
        &repo,
        covering_world(&repo, &repo.head, &paths)?,
        &push_of(&repo, &repo.forced, Some(&repo.before))?,
        Some(vec!["js-lint", "js-test"]),
        &repo.root,
    )?;
    check(
        "a forced push whose first parent below is not before",
        judged_lines(lines),
        &[
            "job js-lint: run base-not-in-source".to_owned(),
            "job js-test: run base-not-in-source".to_owned(),
        ],
    );

    let absent = "9".repeat(40);
    check(
        "the request head commit is not in the local store",
        judge(covering_world(&repo, &absent, &paths)?)?,
        &covered,
    );

    let mut world = covering_world(&repo, &repo.head, &paths)?;
    world.pulls = Some(json!([pull(7, &repo.head, true, BRANCH, A40)]));
    check(
        "the request names an older base than before",
        judge(world)?,
        &covered,
    );

    let mut world = covering_world(&repo, &absent, &paths)?;
    if let Some(runs) = world.runs.as_mut() {
        runs["workflow_runs"][0]["head_commit"]["tree_id"] = json!("c".repeat(40));
    }
    check(
        "the run tree is not in the local store",
        judge(world)?,
        &[
            "job js-lint: run no-prior".to_owned(),
            "job js-test: run no-prior".to_owned(),
            format!("gap {absent} - the run tree is not in the local store"),
        ],
    );

    let mut world = covering_world(&repo, &repo.head, &paths)?;
    if let Some(compare) = world.compare.as_mut() {
        compare["behind_by"] = json!(1);
    }
    check(
        "the compare says the request head is one commit behind before",
        judge(world)?,
        &[
            "job js-lint: run head-lacks-base".to_owned(),
            "job js-test: run head-lacks-base".to_owned(),
            format!("gap {} - compare.behind_by", repo.head),
        ],
    );

    check(
        "the project is a folder below the top, and its records name paths from the project",
        judge_in(
            covering_world(&repo, &repo.head, &["a.txt"])?,
            &repo.root.join("proj"),
        )?,
        &covered,
    );

    std::fs::write(repo.root.join("tools.lock.json"), "{\"changed\": true}\n")?;
    check(
        "a file changed in the work tree and not pushed",
        judge(covering_world(&repo, &repo.head, &paths)?)?,
        &covered,
    );

    let outside = commit(&repo.root, &[("outside.txt", "new\n")], "outside")?;
    let moved = Repo {
        root: repo.root.clone(),
        before: repo.before.clone(),
        tree: git(&repo.root, &["rev-parse", &format!("{outside}^{{tree}}")])?,
        head: outside,
        pushed: String::new(),
        forced: String::new(),
    };
    let pushed = git(
        &repo.root,
        &[
            "commit-tree",
            &moved.tree,
            "-p",
            &moved.before,
            "-m",
            "pushed",
        ],
    )?;
    let (lines, _) = reported_in(
        &moved,
        covering_world(&moved, &moved.head, &["a.txt"])?,
        &push_of(&moved, &pushed, Some(&moved.before))?,
        Some(vec!["js-lint", "js-test"]),
        &moved.root.join("proj"),
    )?;
    check(
        "a pushed change outside the project folder",
        judged_lines(lines),
        &covered,
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

fn key_lines(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|line| line.starts_with("key "))
        .cloned()
        .collect()
}

fn keys_in_place(lines: &[String]) -> bool {
    let key = lines.iter().position(|line| line.starts_with("key "));
    let last_job = lines.iter().rposition(|line| line.starts_with("job "));
    let first_gap = lines.iter().position(|line| line.starts_with("gap "));
    key.is_some_and(|at| {
        last_job.is_none_or(|job| job < at) && first_gap.is_none_or(|gap| at < gap)
    })
}

fn records_archive(repo: &Repo, folders: &[&str]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for folder in folders {
        for job in BOTH {
            writer.start_file(format!("{folder}/{job}.json"), options)?;
            writer.write_all(
                earlier_record(repo, job, &RECORDS_PATHS)?
                    .to_json()?
                    .as_bytes(),
            )?;
        }
    }
    Ok(writer.finish()?.into_inner())
}

#[test]
fn each_job_of_the_list_prints_one_key_line_for_its_record_side() -> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-key-records")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let covering = || covering_world(&repo, &repo.head, &RECORDS_PATHS);
    let mut rows = vec![(
        "the jobs of the run name no host job of ours",
        whole_world(&repo)?,
        "no record, the job of a request run is not read",
    )];
    let mut world = covering()?;
    world.blob = Some(records_archive(&repo, &[])?);
    rows.push(("the archive holds no record of the job", world, "no record"));
    let mut world = covering()?;
    if let Some(artifacts) = world.artifacts.as_mut() {
        for at in [0, 1] {
            artifacts["artifacts"][at]["expired"] = json!(true);
        }
    }
    rows.push((
        "the archive expired",
        world,
        "no record, the archive expired",
    ));
    let mut world = covering()?;
    world.blob = Some(b"not a zip".to_vec());
    rows.push(("the archive is not read", world, "record not read"));
    let mut world = covering()?;
    let kept = format!("hard-eng-records/{}", repo.tree);
    world.blob = Some(records_archive(&repo, &[&repo.tree, &kept])?);
    rows.push((
        "the archive holds two records of the job",
        world,
        "record not read, named twice",
    ));
    let mut wrong = Vec::new();
    for (case, world, said) in rows {
        let (lines, _) = reported_in(
            &repo,
            world,
            &push,
            Some(vec!["js-lint", "js-test"]),
            &repo.root,
        )?;
        let want = BOTH.map(|job| format!("key {job}: {said}"));
        if key_lines(&lines) != want || !keys_in_place(&lines) {
            wrong.push(format!("{case}: got {lines:#?}, want {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

fn one_record_world(repo: &Repo, job: &str, record: &Record) -> Result<World, Box<dyn Error>> {
    let mut world = covering_world(repo, &repo.head, &RECORDS_PATHS)?;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file(
        format!("{}/{job}.json", repo.tree),
        zip::write::SimpleFileOptions::default(),
    )?;
    writer.write_all(record.to_json()?.as_bytes())?;
    world.blob = Some(writer.finish()?.into_inner());
    Ok(world)
}

fn keys_of(tree: &str, jobs: &[(&str, Result<&str, &str>)], refused: Option<&str>) -> Keys {
    Keys {
        tree: tree.to_owned(),
        jobs: jobs
            .iter()
            .map(|(name, key)| {
                (
                    (*name).to_owned(),
                    key.map(str::to_owned).map_err(str::to_owned),
                )
            })
            .collect(),
        refused: refused.map(str::to_owned),
    }
}

#[test]
fn the_key_line_of_a_job_with_a_record_compares_it_with_the_key_of_its_owner()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-key-owner")?;
    let mut wrong = Vec::new();
    for job in BOTH {
        wrong.extend(owner_rows(&repo, job)?);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

fn owner_rows(repo: &Repo, job: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let push = push_of(repo, &repo.pushed, Some(&repo.before))?;
    let diff = class_of(job) == Some(Class::Diff);
    let record = earlier_record(repo, job, &RECORDS_PATHS)?;
    let key = record.inputs.clone();
    let other = "2".repeat(64);
    let tree = repo.tree.clone();
    let moved = |tree: Option<&str>, base: Option<&str>| Record {
        subject: Subject {
            tree: tree.map_or_else(|| record.subject.tree.clone(), str::to_owned),
            base: base.map_or_else(|| record.subject.base.clone(), str::to_owned),
            paths: record.subject.paths.clone(),
        },
        ..record.clone()
    };
    let rows: Vec<(&str, Record, Result<Keys, String>, &str)> = vec![
        (
            "the owner key is the key of the record",
            record.clone(),
            Ok(keys_of(&tree, &[(job, Ok(&key))], None)),
            "key equal: yes",
        ),
        (
            "the record names another tree",
            moved(Some(&"c".repeat(40)), None),
            Ok(keys_of(&tree, &[(job, Ok(&other))], None)),
            "key equal: no, other tree",
        ),
        (
            "the record names another base",
            moved(None, Some(A40)),
            Ok(keys_of(&tree, &[(job, Ok(&other))], None)),
            "key equal: no, other base",
        ),
        (
            "the record names another tree and the owner key",
            moved(Some(&"c".repeat(40)), None),
            Ok(keys_of(&tree, &[(job, Ok(&key))], None)),
            "key equal: no, other tree",
        ),
        (
            "the record names another base and the owner key",
            moved(None, Some(A40)),
            Ok(keys_of(&tree, &[(job, Ok(&key))], None)),
            if diff {
                "key equal: no, other base"
            } else {
                "key equal: yes"
            },
        ),
        (
            "the record names the same tree and base and another key",
            record.clone(),
            Ok(keys_of(&tree, &[(job, Ok(&other))], None)),
            "key equal: no, other inputs",
        ),
        (
            "the owner cannot read the project",
            record.clone(),
            Err("the project cannot be read".to_owned()),
            "not computed, the project cannot be read",
        ),
        (
            "the cause holds line ends",
            record.clone(),
            Err("git failed: hint\nerror: bad tree\r\n".to_owned()),
            "not computed, git failed: hint error: bad tree",
        ),
        (
            "the owner refuses the key of the job",
            record.clone(),
            Ok(keys_of(
                &tree,
                &[(job, Err("the settings cannot be read"))],
                None,
            )),
            "not computed, the settings cannot be read",
        ),
        (
            "the owner makes no key for the job",
            record.clone(),
            Ok(keys_of(&tree, &[], None)),
            "not computed, the owner makes no key for this job on this tree",
        ),
        (
            "the owner refuses every job of the project",
            record.clone(),
            Ok(keys_of(&"d".repeat(40), &[], Some("nothing is installed"))),
            "not computed, nothing is installed",
        ),
        (
            "the owner read a work tree that is not the pushed tree",
            record.clone(),
            Ok(keys_of(&"d".repeat(40), &[(job, Ok(&key))], None)),
            "not computed, the work tree is not the pushed tree",
        ),
    ];
    let mut wrong = Vec::new();
    for (case, written, answer, want) in rows {
        let asked = std::cell::RefCell::new(Vec::new());
        let owner = |name: &'static str, project: &Path, before: &str| {
            asked.borrow_mut().push(name);
            if project == repo.root && before == repo.before {
                answer.clone()
            } else {
                Err(format!("asked for {before}"))
            }
        };
        let (lines, _) = reported_with(
            repo,
            one_record_world(repo, job, &written)?,
            &push,
            Some(vec!["js-lint", "js-test"]),
            &repo.root,
            Owners {
                check: &|project, before| owner("js-lint", project, before),
                verify: &|project, before, _| owner("js-test", project, before),
            },
        )?;
        let verdict = match want {
            "key equal: yes" => "covered by run 200 attempt 1",
            "key equal: no, other tree" => "run other-tree",
            "key equal: no, other base" if diff => "run other-base",
            "key equal: no, other base" | "key equal: no, other inputs" => "run other-inputs",
            _ => "run inputs-unknown",
        };
        let verdict = format!("job {job}: {verdict}");
        let want = BOTH.map(|name| {
            let said = if name == job { want } else { "no record" };
            format!("key {name}: {said}")
        });
        if key_lines(&lines) != want
            || !keys_in_place(&lines)
            || !lines.contains(&verdict)
            || *asked.borrow() != [job]
        {
            wrong.push(format!(
                "{job}, {case}: asked {:?}, got {lines:#?}, want {want:?} and {verdict}",
                asked.borrow()
            ));
        }
    }
    Ok(wrong)
}

#[test]
fn no_owner_is_asked_when_no_job_has_a_record_and_each_is_asked_once_for_all_its_jobs()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-key-asked")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let jobs = [
        "js-format",
        "js-lint",
        "js-test",
        "changed-lines-covered",
        "test-rules",
    ];
    let mut full = covering_world(&repo, &repo.head, &RECORDS_PATHS)?;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for job in jobs {
        let record = earlier_record(&repo, job, &RECORDS_PATHS)?;
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file(format!("{}/{job}.json", repo.tree), options)?;
        writer.write_all(record.to_json()?.as_bytes())?;
    }
    full.blob = Some(writer.finish()?.into_inner());
    for (world, times) in [(whole_world(&repo)?, 0), (full, 1)] {
        let (check, verify) = (Cell::new(0), Cell::new(0));
        let ask = |count: &Cell<u32>| {
            count.set(count.get() + 1);
            Err("asked".to_owned())
        };
        let (lines, _) = reported_with(
            &repo,
            world,
            &push,
            Some(jobs.to_vec()),
            &repo.root,
            Owners {
                check: &|_, _| ask(&check),
                verify: &|_, _, _| ask(&verify),
            },
        )?;
        assert_eq!((check.get(), verify.get()), (times, times), "{lines:#?}");
        assert_eq!(key_lines(&lines).len(), 5, "{lines:#?}");
    }
    Ok(())
}

#[test]
fn the_owner_of_the_verify_keys_gets_the_reports_of_the_run_tree_from_the_verify_archive()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-key-reports")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let archive = |entries: &[(String, &[u8])]| -> Result<Vec<u8>, Box<dyn Error>> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            writer.start_file(name.as_str(), options)?;
            writer.write_all(bytes)?;
        }
        Ok(writer.finish()?.into_inner())
    };
    let record = earlier_record(&repo, "js-test", &RECORDS_PATHS)?.to_json()?;
    let named = |tree: &str, folder: &str| format!("{tree}/{folder}/lcov.info");
    let mut world = covering_world(&repo, &repo.head, &RECORDS_PATHS)?;
    world.blob = Some(archive(&[(
        named(&repo.tree, "js-test.2.coverage"),
        b"of the check archive",
    )])?);
    world.verify = Some(archive(&[
        (format!("{}/js-test.json", repo.tree), record.as_bytes()),
        (named(&repo.tree, "js-test.coverage"), b"first"),
        (named(&repo.tree, "js-test.1.coverage"), b"\xffsecond"),
        (named(&"c".repeat(40), "js-test.3.coverage"), b"other tree"),
        (named(&repo.tree, "other.coverage"), b"other name"),
    ])?);
    let given = std::cell::RefCell::new(Vec::new());
    let (lines, targets) = reported_with(
        &repo,
        world,
        &push,
        Some(vec!["js-lint", "js-test"]),
        &repo.root,
        Owners {
            check: &|_, _| Err("asked".to_owned()),
            verify: &|_, _, reports| {
                given.borrow_mut().push(reports.clone());
                Err("asked".to_owned())
            },
        },
    )?;
    let want = Reports::from([(0, b"first".to_vec()), (1, b"\xffsecond".to_vec())]);
    assert_eq!(*given.borrow(), [want], "{lines:#?}");
    assert_eq!(
        targets.iter().filter(|path| path.ends_with("/zip")).count(),
        2,
        "{targets:#?}"
    );
    Ok(())
}

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ts-workspace");

fn copy_tree(from: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(entry.path())?, &target)?;
        } else if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn files_below(folder: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            found.extend(files_below(&entry.path())?);
        } else {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}

fn archived(records: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for file in files_below(records)? {
        let name = file.strip_prefix(records)?.to_str().ok_or("a name")?;
        if name.ends_with(".json") || name.ends_with("/lcov.info") {
            writer.start_file(name, options)?;
            writer.write_all(&std::fs::read(&file)?)?;
        }
    }
    Ok(writer.finish()?.into_inner())
}

struct Request {
    repo: Repo,
    project: PathBuf,
    world: World,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// One commit that the host squashed.
    One,
    /// The base commit is the merge of an earlier release, which the head lacks.
    Release,
    /// Two commits wrote one file, and the host squashed, rebased or merged them.
    TwoSquashed,
    TwoRebased,
    TwoMerged,
    /// The base branch got another first text than the request had.
    OtherFirstText,
}

fn request_run(way: Way, name: &str) -> Result<Request, Box<dyn Error>> {
    let top = scratch::scratch(name)?;
    let project = top.join("ws");
    copy_tree(Path::new(FIXTURE), &project)?;
    git(&top, &["init", "-q", "-b", BRANCH])?;
    git(&top, &["add", "ws"])?;
    let shared = commit(
        &top,
        &[
            (".github/workflows/ci.yml", "name: ci\n"),
            (".gitignore", "/target\n"),
            ("tools.lock.json", "{}\n"),
        ],
        "before",
    )?;
    let text = project.join("packages/shared/src/text.ts");
    let start = std::fs::read_to_string(&text)?;
    let first_text = |value: u8| -> Result<String, Box<dyn Error>> {
        let source = format!("{start}\nexport const stageKey = {value};\n");
        commit(
            &top,
            &[("ws/packages/shared/src/text.ts", &source)],
            "first",
        )
    };
    let tree_of = |one: &str| git(&top, &["rev-parse", &format!("{one}^{{tree}}")]);
    let mut first = None;
    if !matches!(way, Way::One | Way::Release) {
        first = Some(tree_of(&first_text(3)?)?);
    }
    if way == Way::OtherFirstText {
        first = Some(tree_of(&first_text(4)?)?);
        git(&top, &["reset", "-q", "--hard", "HEAD~1"])?;
    }
    let source = format!("{start}\nexport const stageKey = 1;\n");
    let head = commit(&top, &[("ws/packages/shared/src/text.ts", &source)], "head")?;
    let tree = tree_of(&head)?;
    let on = |tree: &str, parents: &[&str]| {
        let parents = parents.iter().flat_map(|parent| ["-p", *parent]);
        let words = ["commit-tree", tree, "-m", "pushed"].into_iter();
        git(&top, &words.chain(parents).collect::<Vec<_>>())
    };
    let (before, pushed) = match (way, first) {
        (Way::Release, _) => {
            let before = release(&top, &shared, None, &shared)?;
            let pushed = release(&top, &head, Some(&before), &head)?;
            (before, pushed)
        }
        (Way::TwoMerged, _) => (shared.clone(), on(&tree, &[&shared, &head])?),
        (Way::TwoRebased | Way::OtherFirstText, Some(first)) => {
            let first = on(&first, &[&shared])?;
            (shared.clone(), on(&tree, &[&first])?)
        }
        _ => (shared.clone(), on(&tree, &[&shared])?),
    };
    git(
        &top,
        &["update-ref", "refs/remotes/origin/develop", &before],
    )?;
    let mut archives = Vec::new();
    for part in ["check", "verify"] {
        let records = scratch::scratch(&format!("{name}-{part}"))?;
        let out = command::program()?
            .args([part, "--base", &before, "--root"])
            .arg(&project)
            .arg("--records")
            .arg(&records)
            .env("CI", "true")
            .env("GITHUB_ACTIONS", "true")
            .env(
                "GITHUB_WORKFLOW_REF",
                format!("{REPO}/.github/workflows/ci.yml@refs/heads/{BRANCH}"),
            )
            .env("GITHUB_RUN_ID", "200")
            .env("GITHUB_RUN_ATTEMPT", "1")
            .env("GITHUB_SHA", &head)
            .output()?;
        assert!(
            out.status.success(),
            "{part}: {}",
            out.stderr.escape_ascii()
        );
        archives.push(archived(&records)?);
    }
    let repo = Repo {
        root: top,
        before,
        head,
        pushed,
        forced: String::new(),
        tree,
    };
    let mut world = covering_world(&repo, &repo.head, &[])?;
    git(&repo.root, &["checkout", "-q", "--detach", &repo.pushed])?;
    git(
        &repo.root,
        &["update-ref", "refs/remotes/origin/develop", &repo.pushed],
    )?;
    if way == Way::Release {
        world.compare = Some(lacking(&repo.before, &shared));
    }
    world.verify = archives.pop();
    world.blob = archives.pop();
    Ok(Request {
        repo,
        project,
        world,
    })
}

#[test]
fn the_inputs_that_a_real_check_run_writes_are_the_owner_keys_of_the_pushed_tree()
-> Result<(), Box<dyn Error>> {
    let lock = hard_eng::tools::embedded_lock()?;
    let platform = hard_eng::tools::platform().ok_or("this platform has no pinned tools")?;
    let pin = hard_eng::tools::pin(&lock, "bun", platform)?.content_sha256;
    let Request {
        repo,
        project,
        world,
    } = request_run(Way::One, "stage-run-key-real")?;
    let asked = Cell::new(0);
    let owner = |project: &Path, before: &str| {
        asked.set(asked.get() + 1);
        let pin = pin.clone();
        let bun = Tool::pinned(|| Err("not started".into()), move || Ok(pin.clone()));
        hard_eng::check::keys(project, before, &bun).map_err(|error| error.0)
    };
    let jobs = [
        "dead-code",
        "js-format",
        "js-lint",
        "js-types",
        "own-rules",
        "risky-code",
        "secrets",
        "switch-offs-added",
    ];
    let (lines, _) = reported_with(
        &repo,
        world,
        &push_of(&repo, &repo.pushed, Some(&repo.before))?,
        Some(jobs.to_vec()),
        &project,
        Owners {
            check: &owner,
            ..no_owner()
        },
    )?;
    let want: Vec<String> = jobs
        .iter()
        .map(|job| format!("key {job}: key equal: yes"))
        .collect();
    assert_eq!(key_lines(&lines), want, "{lines:#?}");
    assert_eq!(asked.get(), 1);
    let unhashed =
        hard_eng::check::keys(&project, &repo.before, &PathBuf::from("/absent/bun").into())?;
    let hashed: Vec<(&str, bool)> = unhashed
        .jobs
        .iter()
        .map(|(job, key)| (job.as_str(), key.is_ok()))
        .collect();
    assert_eq!(
        (unhashed.refused, hashed),
        (
            None,
            vec![
                ("dead-code", true),
                ("js-format", false),
                ("js-lint", false),
                ("js-types", false),
                ("own-rules", true),
                ("risky-code", true),
                ("secrets", true),
                ("switch-offs-added", true)
            ]
        )
    );
    Ok(())
}

fn fixture_repo(name: &str) -> Result<(PathBuf, PathBuf, String), Box<dyn Error>> {
    let top = scratch::scratch(name)?;
    let project = top.join("ws");
    copy_tree(Path::new(FIXTURE), &project)?;
    git(&top, &["init", "-q", "-b", BRANCH])?;
    git(&top, &["add", "ws"])?;
    let before = commit(&top, &[("tools.lock.json", "{}\n")], "before")?;
    Ok((top, project, before))
}

#[test]
fn the_owner_refuses_an_unchanged_tree_of_scripts_or_dart_and_a_project_with_nothing_installed()
-> Result<(), Box<dyn Error>> {
    let bun: hard_eng::work::Tool = PathBuf::from("/absent/bun").into();
    let (_, project, before) = fixture_repo("stage-run-key-unchanged")?;
    let unchanged = hard_eng::check::keys(&project, &before, &bun)?;
    let (top, bare, bare_before) = fixture_repo("stage-run-key-bare")?;
    for folder in ["", "packages/app-one/", "packages/consumer/"] {
        std::fs::remove_dir_all(bare.join(format!("{folder}node_modules")))?;
    }
    let text = bare.join("packages/shared/src/text.ts");
    let source = std::fs::read_to_string(&text)? + "\nexport const stageKey = 1;\n";
    commit(&top, &[("ws/packages/shared/src/text.ts", &source)], "head")?;
    let bare = hard_eng::check::keys(&bare, &bare_before, &bun)?;
    let app = scratch::scratch("stage-run-key-app")?;
    git(&app, &["init", "-q", "-b", BRANCH])?;
    let app_before = commit(&app, &[("pubspec.yaml", "name: app\n")], "before")?;
    let app = hard_eng::check::keys(&app, &app_before, &bun)?;
    let got: Vec<(Option<String>, bool)> = [unchanged, bare, app]
        .into_iter()
        .map(|keys| (keys.refused, keys.jobs.is_empty()))
        .collect();
    let want = [
        "no file changed, so check writes no record",
        "nothing is installed",
        "no file changed, so check writes no record",
    ]
    .map(|cause| (Some(cause.to_owned()), true));
    assert_eq!(got, want);
    Ok(())
}

#[test]
fn a_job_whose_inputs_are_not_read_also_prints_its_key_line() -> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-key-unread")?;
    git(&repo.root, &["rm", "-q", "--", "tools.lock.json"])?;
    git(&repo.root, &["commit", "-q", "-m", "drop"])?;
    let tree = git(&repo.root, &["rev-parse", "HEAD^{tree}"])?;
    let pushed = git(
        &repo.root,
        &["commit-tree", &tree, "-p", &repo.before, "-m", "pushed"],
    )?;
    let (lines, _) = reported_in(
        &repo,
        whole_world(&repo)?,
        &push_of(&repo, &pushed, Some(&repo.before))?,
        Some(vec!["js-lint", "js-test"]),
        &repo.root,
    )?;
    assert!(
        lines.contains(&"job js-lint: run inputs-not-read".to_owned())
            && key_lines(&lines)
                == BOTH.map(|job| {
                    format!("key {job}: no record, the job of a request run is not read")
                })
            && keys_in_place(&lines),
        "{lines:#?}"
    );
    Ok(())
}

#[test]
fn the_lock_file_of_a_project_stands_for_its_tools() -> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-pin")?;
    git(&repo.root, &["rm", "-q", "--", "tools.lock.json"])?;
    commit(
        &repo.root,
        &[(".he/hard-eng.lock", "hard-eng-lock 1\n")],
        "pin",
    )?;
    let tree = git(&repo.root, &["rev-parse", "HEAD^{tree}"])?;
    let pushed = git(
        &repo.root,
        &["commit-tree", &tree, "-p", &repo.before, "-m", "pushed"],
    )?;
    let (lines, _) = reported_in(
        &repo,
        whole_world(&repo)?,
        &push_of(&repo, &pushed, Some(&repo.before))?,
        Some(vec!["js-lint", "js-test"]),
        &repo.root,
    )?;
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("job js-lint: run "))
            && !lines.iter().any(|line| line.contains("inputs-not-read")),
        "{lines:#?}"
    );
    Ok(())
}

#[test]
fn a_slow_host_or_a_large_body_ends_the_step_with_a_refused_line() -> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-limits")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let want = |cause: &str, word: &str| {
        vec![
            "stage: base-push".to_owned(),
            "pushed commits: 1, the first parent below them is before: yes".to_owned(),
            format!("pushed tree: {}", repo.tree),
            format!(
                "requests of the pushed commit: not read, GET /repos/owner/name/commits/{}/pulls?per_page=100: no whole answer was read ({cause}).",
                repo.pushed
            ),
            "jobs: 0".to_owned(),
            format!("stage: refused, {word}"),
        ]
    };
    let mut slow = whole_world(&repo)?;
    slow.pause = SLOW;
    slow.limits = Limits::new(SHORT, 10, 1024 * 1024);
    let (lines, targets) = reported(&repo, slow, &push, Some(Vec::new()))?;
    assert_eq!(lines, want("time-limit", "time-limit"));
    assert_eq!(targets.len(), 1);
    let mut large = whole_world(&repo)?;
    large.limits = Limits::new(Duration::from_secs(60), 10, 64);
    let (lines, targets) = reported(&repo, large, &push, Some(Vec::new()))?;
    assert_eq!(lines, want("over-cap", "byte-limit"));
    assert_eq!(targets.len(), 1);
    Ok(())
}

#[test]
fn a_keep_folder_that_is_not_empty_is_refused_before_the_host_connection()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-keep-full")?;
    let root = repo.root.to_str().ok_or("scratch path")?;
    let keep = repo.root.join("keep");
    std::fs::create_dir_all(&keep)?;
    std::fs::write(keep.join("old"), "x")?;
    let keep_text = keep.to_str().ok_or("scratch path")?;
    let calls = Cell::new(0);
    let connect = || {
        calls.set(calls.get() + 1);
        Err::<Host, String>("no host".into())
    };
    let vars = push_vars(&repo.pushed);
    let file = ends(&repo.before, &repo.pushed);
    let get = |name: &str| vars.get(name).cloned();
    let read = |path: &Path| file.clone().filter(|_| path == Path::new(EVENT_FILE));
    let words = [
        "--root",
        root,
        "--base",
        &repo.before,
        "--base-branch",
        BRANCH,
        "--keep",
        keep_text,
    ];
    let refused = (
        vec![
            "stage: refused, the keep folder is not empty".to_owned(),
            "parts: check run, verify run".to_owned(),
        ],
        0,
    );
    assert_eq!(
        run(&words, &get, &read, &any_output, &connect, no_owner()),
        refused
    );
    let not_a_folder = repo.root.join("proj/a.txt");
    let not_a_folder = not_a_folder.to_str().ok_or("scratch path")?;
    let mut file_words = words;
    file_words[7] = not_a_folder;
    assert_eq!(
        run(&file_words, &get, &read, &any_output, &connect, no_owner()),
        refused
    );
    assert_eq!(calls.get(), 0);
    std::fs::remove_file(keep.join("old"))?;
    assert_eq!(
        run(&words, &get, &read, &any_output, &connect, no_owner()),
        (
            vec![
                "stage: refused, no host connection".to_owned(),
                "parts: check run, verify run".to_owned()
            ],
            0
        )
    );
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[test]
fn only_the_known_jobs_are_named() {
    let known = [
        "js-format",
        "js-lint",
        "switch-offs-added",
        "own-rules",
        "js-types",
        "secrets",
        "packages",
        "dart-analyze",
        "js-test",
        "changed-lines-covered",
        "test-rules",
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
fn a_job_whose_answer_depends_on_the_base_is_a_diff_job_and_every_other_known_job_is_a_tree_job() {
    let classes = [
        ("js-format", Class::Tree),
        ("js-lint", Class::Diff),
        ("switch-offs-added", Class::Diff),
        ("own-rules", Class::Diff),
        ("js-types", Class::Tree),
        ("secrets", Class::Diff),
        ("packages", Class::Diff),
        ("risky-code", Class::Diff),
        ("dead-code", Class::Diff),
        ("react", Class::Diff),
        ("dart-analyze", Class::Tree),
        ("js-test", Class::Diff),
        ("changed-lines-covered", Class::Diff),
        ("test-rules", Class::Diff),
    ];
    for (job, class) in classes {
        assert_eq!(class_of(job), Some(class), "{job}");
        assert!(known_jobs(&[job.to_owned()]).is_some(), "{job}");
    }
    assert_eq!(class_of("gate"), None);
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
        run(&words, &get, &read, &any_output, &connect, no_owner()),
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
        run(&faulty, &get, &read, &any_output, &connect, no_owner()),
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
        run(&in_repo, &get, &read, &any_output, &connect, no_owner()),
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
        run(&nowhere, &get, &read, &any_output, &connect, no_owner()),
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
        let (lines, code) = run(&bad, &get, &read, &any_output, &connect, no_owner());
        assert_eq!((lines.len(), code), (1, 2), "{bad:?}");
    }
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    Next,
    Last,
    Moved,
    Client,
    Server,
    Cut,
    OverCap,
    Closed,
    Slow,
}

const OUTCOMES: [Ending; 9] = [
    Ending::Next,
    Ending::Last,
    Ending::Moved,
    Ending::Client,
    Ending::Server,
    Ending::Cut,
    Ending::OverCap,
    Ending::Closed,
    Ending::Slow,
];

const SERVED: &[u8] = br#"{"x":1}"#;
const NOT_FOUND: &[u8] = br#"{"message":"Not Found"}"#;
const BAD_GATEWAY: &[u8] = b"bad gateway";
const ZIP: &str = "/repos/owner/name/actions/artifacts/9/zip";

fn outcome_reply(outcome: Ending, port: u16) -> Reply {
    match outcome {
        Ending::Next => Reply {
            links: vec![format!(
                "<http://127.0.0.1:{port}/?page=2>; rel=\"next\", <http://127.0.0.1:{port}/?page=9>; rel=\"last\""
            )],
            ..Reply::bytes(SERVED.to_vec())
        },
        Ending::Last | Ending::Closed => Reply::bytes(SERVED.to_vec()),
        Ending::Moved => Reply {
            body: b"moved-secret-body".to_vec(),
            ..Reply::redirect(format!("http://127.0.0.1:{port}/moved-secret"))
        },
        Ending::Client => Reply {
            status: 404,
            ..Reply::bytes(NOT_FOUND.to_vec())
        },
        Ending::Server => Reply {
            status: 502,
            ..Reply::bytes(BAD_GATEWAY.to_vec())
        },
        Ending::Cut => Reply {
            short: true,
            ..Reply::bytes(SERVED.to_vec())
        },
        Ending::OverCap => Reply::bytes(vec![b'a'; 100]),
        Ending::Slow => Reply {
            pause: SLOW,
            ..Reply::bytes(SERVED.to_vec())
        },
    }
}

fn api_row(outcome: Ending) -> (&'static str, Option<&'static [u8]>) {
    match outcome {
        Ending::Next => ("200\tnext yes", Some(SERVED)),
        Ending::Last => ("200\tnext no", Some(SERVED)),
        Ending::Moved => ("302\tnext no", None),
        Ending::Client => ("404\tnext no", Some(NOT_FOUND)),
        Ending::Server => ("502\tnext no", Some(BAD_GATEWAY)),
        Ending::Cut => ("cut\t-", None),
        Ending::OverCap => ("over-cap\t-", None),
        Ending::Closed => ("no-connection\t-", None),
        Ending::Slow => ("time-limit\t-", None),
    }
}

fn signed_row(outcome: Ending) -> (&'static str, Option<&'static [u8]>) {
    match outcome {
        Ending::Next | Ending::Last => ("200\t-", Some(SERVED)),
        Ending::Moved => ("302\t-", None),
        Ending::Client => ("404\t-", None),
        Ending::Server => ("502\t-", None),
        Ending::Cut => ("cut\t-", None),
        Ending::OverCap => ("over-cap\t-", None),
        Ending::Closed => ("no-connection\t-", None),
        Ending::Slow => ("time-limit\t-", None),
    }
}

/// Nothing listens on port 1, and the system gives it to no other test. A port that a test opened and
/// closed again can belong to the fake host of a test beside it.
const CLOSED_ADDRESS: &str = "http://127.0.0.1:1";

fn bounded(address: String, outcome: Ending) -> Host {
    let time = if outcome == Ending::Slow {
        SHORT
    } else {
        Duration::from_secs(60)
    };
    Host::new(address, true, TOKEN.into()).limited(Limits::new(time, 10, 64))
}

type Call = fn(&Host) -> bool;

fn kept_rows(dir: &Path, want: &[(String, Option<&[u8]>)]) -> Result<Vec<String>, Box<dyn Error>> {
    let mut wrong = Vec::new();
    let index = std::fs::read_to_string(dir.join("index.tsv"))?;
    let mut names = vec!["index.tsv".to_owned()];
    let mut rows = Vec::new();
    for (number, (row, body)) in (1..).zip(want) {
        let file = body.map(|_| format!("{number:04}.body"));
        rows.push(format!(
            "{number:04}\t{row}\t{}",
            file.as_deref().unwrap_or("-")
        ));
        if let (Some(file), Some(body)) = (file, body) {
            if std::fs::read(dir.join(&file))? != *body {
                wrong.push(format!("{file} is not the body the host sent"));
            }
            names.push(file);
        }
    }
    if index.lines().collect::<Vec<_>>() != rows {
        wrong.push(format!("index {index:?}, want {rows:?}"));
    }
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let bytes = std::fs::read(entry.path())?;
        let holds = |part: &[u8]| bytes.windows(part.len()).any(|window| window == part);
        if holds(b"secret") || holds(b"/blob/") || holds(TOKEN.as_bytes()) {
            wrong.push("a kept file holds an address, a moved body or the token".into());
        }
        found.push(entry.file_name().into_string().map_err(|_| "a file name")?);
    }
    found.sort();
    names.sort();
    if found != names {
        wrong.push(format!("files {found:?}, want {names:?}"));
    }
    Ok(wrong)
}

#[test]
fn the_index_has_one_true_row_for_each_host_call_and_each_outcome() -> Result<(), Box<dyn Error>> {
    let calls: [(&str, String, Call); 6] = [
        (
            "requests of a commit",
            format!("/repos/owner/name/commits/{HEAD}/pulls?per_page=100"),
            |host| host.commit_pulls(REPO, HEAD).is_ok(),
        ),
        (
            "runs",
            format!(
                "/repos/owner/name/actions/runs?head_sha={HEAD}&event=pull_request&per_page=100"
            ),
            |host| host.runs(REPO, HEAD, "pull_request").is_ok(),
        ),
        (
            "jobs",
            "/repos/owner/name/actions/runs/200/attempts/3/jobs?per_page=100".to_owned(),
            |host| host.jobs(REPO, 200, 3).is_ok(),
        ),
        (
            "artifacts",
            "/repos/owner/name/actions/runs/200/artifacts?per_page=100".to_owned(),
            |host| host.artifacts(REPO, 200).is_ok(),
        ),
        (
            "compare",
            format!("/repos/owner/name/compare/{B40}...{A40}?per_page=1"),
            |host| host.compare(REPO, B40, A40).is_ok(),
        ),
        ("download address", ZIP.to_owned(), |host| {
            host.download(REPO, 9).is_ok()
        }),
    ];
    let mut wrong = Vec::new();
    for (name, path, call) in &calls {
        for outcome in OUTCOMES {
            if *name == "download address" && outcome == Ending::Moved {
                continue;
            }
            let fake = serve(move |_, port| outcome_reply(outcome, port))?;
            let address = if outcome == Ending::Closed {
                CLOSED_ADDRESS.to_owned()
            } else {
                fake.address()
            };
            let dir = scratch::scratch(&format!("stage-run-row-{name}-{outcome:?}"))?.join("keep");
            let host = bounded(address, outcome).keeping(dir.clone());
            call(&host);
            let (row, body) = api_row(outcome);
            for fault in kept_rows(&dir, &[(format!("{path}\t{row}"), body)])? {
                wrong.push(format!("{name} {outcome:?}: {fault}"));
            }
        }
    }
    for outcome in OUTCOMES {
        let fake = serve(move |seen, port| {
            if seen.target == ZIP {
                let place = if outcome == Ending::Closed {
                    CLOSED_ADDRESS.to_owned()
                } else {
                    format!("http://127.0.0.1:{port}")
                };
                Reply::redirect(format!("{place}/blob/9?sig=secret-signature"))
            } else {
                outcome_reply(outcome, port)
            }
        })?;
        let dir = scratch::scratch(&format!("stage-run-row-signed-{outcome:?}"))?.join("keep");
        let host = bounded(fake.address(), outcome).keeping(dir.clone());
        assert_eq!(
            host.download(REPO, 9).is_ok(),
            matches!(outcome, Ending::Next | Ending::Last),
            "{outcome:?}"
        );
        let (row, body) = signed_row(outcome);
        let want = [
            (format!("{ZIP}\t302\tnext no"), None),
            (format!("signed:{ZIP}\t{row}"), body),
        ];
        for fault in kept_rows(&dir, &want)? {
            wrong.push(format!("signed {outcome:?}: {fault}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn a_reply_is_fetched_once_and_a_limit_stops_every_later_call() -> Result<(), Box<dyn Error>> {
    let fake = serve(|seen, _| {
        if seen.target.contains("/slow/") {
            Reply {
                pause: SLOW,
                ..Reply::bytes(SERVED.to_vec())
            }
        } else {
            Reply::bytes(vec![b'b'; 40])
        }
    })?;
    let host = Host::new(fake.address(), true, TOKEN.into()).limited(Limits::new(
        Duration::from_secs(60),
        3,
        1000,
    ));
    assert!(host.artifacts(REPO, 1).is_err());
    assert!(host.artifacts(REPO, 1).is_err());
    assert!(host.artifacts(REPO, 2).is_err());
    assert!(host.artifacts(REPO, 3).is_err());
    assert_eq!(host.stopped(), None);
    assert!(host.artifacts(REPO, 4).is_err());
    assert_eq!(host.stopped(), Some(Stop::Calls));
    assert_eq!(fake.targets().len(), 3);

    let dir = scratch::scratch("stage-run-deadline")?.join("keep");
    let host = Host::new(fake.address(), true, TOKEN.into())
        .limited(Limits::new(SHORT, 10, 1000))
        .keeping(dir.clone());
    assert!(host.artifacts(REPO, 6).is_err());
    assert_eq!(host.stopped(), None);
    std::thread::sleep(SHORT);
    let before = fake.targets().len();
    assert!(host.artifacts(REPO, 7).is_err());
    assert_eq!(host.stopped(), Some(Stop::Time));
    assert_eq!(fake.targets().len(), before);
    assert_eq!(
        std::fs::read_to_string(dir.join("index.tsv"))?,
        "0001\t/repos/owner/name/actions/runs/6/artifacts?per_page=100\t200\tnext no\t0001.body\n"
    );

    let dir = scratch::scratch("stage-run-byte-cap")?.join("keep");
    let host = Host::new(fake.address(), true, TOKEN.into())
        .limited(Limits::new(Duration::from_secs(60), 10, 64))
        .keeping(dir.clone());
    assert!(host.artifacts(REPO, 1).is_err());
    assert_eq!(host.stopped(), None);
    assert!(host.artifacts(REPO, 2).is_err());
    assert_eq!(host.stopped(), Some(Stop::Bytes));
    assert!(host.artifacts(REPO, 3).is_err());
    assert_eq!(
        std::fs::read_to_string(dir.join("index.tsv"))?,
        "0001\t/repos/owner/name/actions/runs/1/artifacts?per_page=100\t200\tnext no\t0001.body\n0002\t/repos/owner/name/actions/runs/2/artifacts?per_page=100\tover-cap\t-\t-\n"
    );

    let host = Host::new(fake.address(), true, TOKEN.into()).limited(Limits::new(SHORT, 10, 1000));
    assert!(host.compare("owner/slow", B40, A40).is_err());
    assert_eq!(host.stopped(), Some(Stop::Time));
    let before = fake.targets().len();
    assert!(host.artifacts(REPO, 5).is_err());
    assert_eq!(fake.targets().len(), before);
    assert_eq!(
        (Stop::Calls.word(), Stop::Time.word(), Stop::Bytes.word()),
        ("call-limit", "time-limit", "byte-limit")
    );
    Ok(())
}

#[test]
fn the_step_limits_are_120_seconds_10_calls_and_64_mib() {
    assert_eq!(
        hard_eng::stage_run::limits(),
        Limits::new(Duration::from_secs(120), 10, 64 * 1024 * 1024)
    );
}

struct Signed {
    index: String,
    stop: Option<Stop>,
    dir: PathBuf,
}

struct Release(Option<Sender<()>>);

impl Release {
    fn now(&mut self) -> bool {
        self.0.take().is_none_or(|release| release.send(()).is_ok())
    }
}

fn signed_then_api(
    name: &str,
    blob: impl Fn() -> Reply + Send + 'static,
    api: Option<Vec<u8>>,
    release: Option<Sender<()>>,
) -> Result<Signed, Box<dyn Error>> {
    let fake = serve(move |seen, port| {
        if seen.target == ZIP {
            Reply::redirect(format!("http://127.0.0.1:{port}/blob/9"))
        } else if seen.target.starts_with("/blob/") {
            blob()
        } else {
            api.clone().map_or_else(Reply::missing, Reply::bytes)
        }
    })?;
    let mut release = Release(release);
    let dir = scratch::scratch(&format!("stage-run-signed-{name}"))?.join("keep");
    let host = Host::new(fake.address(), true, TOKEN.into())
        .limited(Limits::new(Duration::from_secs(60), 10, 64))
        .keeping(dir.clone());
    let _ = host.download(REPO, 9);
    if !release.now() {
        return Err("the stand-in held a body for its whole hold limit, so the download kept waiting for it".into());
    }
    let _ = host.artifacts(REPO, 5);
    Ok(Signed {
        index: std::fs::read_to_string(dir.join("index.tsv"))?,
        stop: host.stopped(),
        dir,
    })
}

#[test]
fn a_signed_reply_outside_2xx_is_not_read_and_costs_no_bytes() -> Result<(), Box<dyn Error>> {
    let redirect = format!("0001\t{ZIP}\t302\tnext no\t-\n");
    let api = "/repos/owner/name/actions/runs/5/artifacts?per_page=100";
    let mut wrong = Vec::new();
    let mut row = |case: &str, holds: bool, seen: &Signed| {
        if !holds {
            wrong.push(format!(
                "{case}: index {:?}, stop {:?}",
                seen.index, seen.stop
            ));
        }
    };

    let refused = signed_then_api(
        "403-large",
        || Reply {
            status: 403,
            ..Reply::bytes(vec![b'e'; 100])
        },
        Some(vec![b'a'; 64]),
        None,
    )?;
    row(
        "1. a signed 403 of 100 bytes under a 64-byte limit",
        refused.index
            == format!(
                "{redirect}0002\tsigned:{ZIP}\t403\t-\t-\n0003\t{api}\t200\tnext no\t0003.body\n"
            )
            && refused.stop.is_none()
            && std::fs::read(refused.dir.join("0003.body")).ok() == Some(vec![b'a'; 64]),
        &refused,
    );

    let cut = signed_then_api(
        "403-cut",
        || Reply {
            status: 403,
            short: true,
            ..Reply::bytes(vec![b'e'; 10])
        },
        None,
        None,
    )?;
    row(
        "2. a signed 403 with a cut body",
        cut.index
            .starts_with(&format!("{redirect}0002\tsigned:{ZIP}\t403\t-\t-\n")),
        &cut,
    );

    let (release, held) = channel();
    let held = Mutex::new(Some(held));
    let stalled = signed_then_api(
        "500-stall",
        move || Reply {
            status: 500,
            release: held.lock().ok().and_then(|mut held| held.take()),
            ..Reply::bytes(vec![b'e'; 10])
        },
        None,
        Some(release),
    )?;
    row(
        "3. a signed 500 whose body is held until the download returns",
        stalled
            .index
            .starts_with(&format!("{redirect}0002\tsigned:{ZIP}\t500\t-\t-\n"))
            && stalled.stop.is_none(),
        &stalled,
    );

    let small = signed_then_api(
        "403-small",
        || Reply {
            status: 403,
            ..Reply::bytes(vec![b'e'; 50])
        },
        Some(vec![b'a'; 20]),
        None,
    )?;
    row(
        "4. a signed 403 of 50 bytes, then an API reply of 20 bytes",
        small.index
            == format!(
                "{redirect}0002\tsigned:{ZIP}\t403\t-\t-\n0003\t{api}\t200\tnext no\t0003.body\n"
            )
            && std::fs::read(small.dir.join("0003.body")).ok() == Some(vec![b'a'; 20]),
        &small,
    );

    let large = signed_then_api(
        "200-large",
        || Reply::bytes(vec![b'z'; 100]),
        Some(vec![b'a'; 20]),
        None,
    )?;
    row(
        "5. a signed 200 over the byte limit",
        large.index == format!("{redirect}0002\tsigned:{ZIP}\tover-cap\t-\t-\n")
            && large.stop == Some(Stop::Bytes),
        &large,
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn the_signed_request_carries_no_header_of_the_api_side() -> Result<(), Box<dyn Error>> {
    let fake = serve(|seen, port| {
        if seen.target == ZIP {
            Reply::redirect(format!("http://127.0.0.1:{port}/blob/9"))
        } else {
            Reply::bytes(b"PK".to_vec())
        }
    })?;
    let host = Host::new(fake.address(), true, TOKEN.into());
    assert_eq!(host.download(REPO, 9)?, b"PK".to_vec());
    let seen = fake.targets();
    let [api, blob] = seen.as_slice() else {
        return Err(format!("{} requests", seen.len()).into());
    };
    let api_headers = |call: &fake_host::Seen| {
        [
            call.header("authorization"),
            call.header("accept")
                .filter(|value| value == "application/vnd.github+json"),
            call.header("x-github-api-version"),
        ]
    };
    assert_eq!(api.target, ZIP);
    assert_eq!(
        api_headers(api),
        [
            Some(format!("Bearer {TOKEN}")),
            Some("application/vnd.github+json".to_owned()),
            Some("2022-11-28".to_owned())
        ]
    );
    assert_eq!(blob.target, "/blob/9");
    assert_eq!(api_headers(blob), [None, None, None]);
    Ok(())
}

#[test]
fn a_stalled_body_a_failure_before_a_status_and_a_signed_203_each_give_their_own_row()
-> Result<(), Box<dyn Error>> {
    let mut wrong = Vec::new();
    let fake = serve(|_, _| Reply {
        stall: SLOW,
        ..Reply::bytes(SERVED.to_vec())
    })?;
    let dir = scratch::scratch("stage-run-row-stalled-body")?.join("keep");
    let host = Host::new(fake.address(), true, TOKEN.into())
        .limited(Limits::new(SHORT, 10, 64))
        .keeping(dir.clone());
    assert!(host.artifacts(REPO, 5).is_err());
    let index = std::fs::read_to_string(dir.join("index.tsv"))?;
    if index != "0001\t/repos/owner/name/actions/runs/5/artifacts?per_page=100\ttime-limit\t-\t-\n"
        || host.stopped() != Some(Stop::Time)
    {
        wrong.push(format!("a body that stalls past the deadline: {index:?}"));
    }

    let fake = serve(|seen, port| {
        if seen.target == ZIP {
            Reply::redirect(format!("http://127.0.0.1:{port}/blob 9"))
        } else {
            Reply::bytes(SERVED.to_vec())
        }
    })?;
    let dir = scratch::scratch("stage-run-row-no-status")?.join("keep");
    let host = Host::new(fake.address(), true, TOKEN.into())
        .limited(Limits::new(Duration::from_secs(60), 10, 64))
        .keeping(dir.clone());
    assert!(host.download(REPO, 9).is_err());
    let index = std::fs::read_to_string(dir.join("index.tsv"))?;
    if index != format!("0001\t{ZIP}\t302\tnext no\t-\n0002\tsigned:{ZIP}\tother-failure\t-\t-\n") {
        wrong.push(format!(
            "a download address that is not a valid address: {index:?}"
        ));
    }

    let fake = serve(|seen, port| {
        if seen.target == ZIP {
            Reply::redirect(format!("http://127.0.0.1:{port}/blob/9"))
        } else {
            Reply {
                status: 203,
                ..Reply::bytes(b"PK203".to_vec())
            }
        }
    })?;
    let dir = scratch::scratch("stage-run-row-signed-203")?.join("keep");
    let host = Host::new(fake.address(), true, TOKEN.into())
        .limited(Limits::new(Duration::from_secs(60), 10, 64))
        .keeping(dir.clone());
    assert!(host.download(REPO, 9).is_err());
    let index = std::fs::read_to_string(dir.join("index.tsv"))?;
    if index != format!("0001\t{ZIP}\t302\tnext no\t-\n0002\tsigned:{ZIP}\t203\t-\t0002.body\n")
        || std::fs::read(dir.join("0002.body")).ok() != Some(b"PK203".to_vec())
    {
        wrong.push(format!("a signed 203 keeps its body: {index:?}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn a_download_follows_each_redirect_status_and_only_to_a_safe_address() -> Result<(), Box<dyn Error>>
{
    for status in [301, 302, 303, 307, 308] {
        let fake = serve(move |seen, port| {
            if seen.target == ZIP {
                Reply {
                    status,
                    ..Reply::redirect(format!("http://127.0.0.1:{port}/blob/9"))
                }
            } else {
                Reply::bytes(b"PK".to_vec())
            }
        })?;
        let host = Host::new(fake.address(), true, TOKEN.into());
        assert_eq!(
            host.download(REPO, 9).ok(),
            Some(b"PK".to_vec()),
            "{status}"
        );
    }
    let fake = serve(|_, _| Reply::redirect("http://example.invalid/blob/9".to_owned()))?;
    let dir = scratch::scratch("stage-run-unsafe-address")?.join("keep");
    let host = Host::new(fake.address(), true, TOKEN.into()).keeping(dir.clone());
    assert!(host.download(REPO, 9).is_err());
    assert_eq!(
        std::fs::read_to_string(dir.join("index.tsv"))?,
        format!("0001\t{ZIP}\t302\tnext no\t-\n")
    );
    Ok(())
}

#[test]
fn a_host_that_is_not_on_loopback_sends_no_plain_http_call() -> Result<(), Box<dyn Error>> {
    let fake = serve(|_, port| Reply::redirect(format!("http://127.0.0.1:{port}/blob/9")))?;
    let host = Host::new(fake.address(), false, TOKEN.into());
    assert!(host.download(REPO, 9).is_err());
    assert!(host.artifacts(REPO, 5).is_err());
    assert_eq!(fake.targets().len(), 0);
    Ok(())
}

#[test]
fn an_unread_link_header_and_a_named_next_page_print_their_own_cause_on_every_list()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-list-causes")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let mut wrong = Vec::new();
    for (list, asked) in [
        ("pulls", "requests of the pushed commit: "),
        ("runs", "runs of the request head: "),
        ("jobs", "jobs of run 200 attempt 1: "),
        ("artifacts", "archives of run 200: "),
    ] {
        let mut seen = Vec::new();
        for (link, cause) in [
            (
                "<http://127.0.0.1:{port}/?page=2>; rel=\"next",
                "the Link header of the host cannot be read",
            ),
            (
                "<http://127.0.0.1:{port}/?page=2>; rel=\"next\"",
                "names a next page",
            ),
        ] {
            let mut world = whole_world(&repo)?;
            world.next = vec![(list, link)];
            let (lines, _) = reported(&repo, world, &push, None)?;
            let line = lines
                .into_iter()
                .find(|line| line.starts_with(asked))
                .unwrap_or_default();
            if !line.contains(cause) {
                wrong.push(format!("{list}: {line:?} does not hold {cause:?}"));
            }
            seen.push(line);
        }
        if seen.first() == seen.get(1) {
            wrong.push(format!("{list}: one line for both causes {seen:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

const LINK_ROWS: [(&str, &[&str], bool); 67] = [
    (
        "next in the first header",
        &["<https://example.invalid/2>; rel=\"next\", <https://example.invalid/9>; rel=\"last\""],
        true,
    ),
    (
        "next only in the second header",
        &[
            "<https://example.invalid/9>; rel=\"last\"",
            "<https://example.invalid/2>; rel=\"next\"",
        ],
        true,
    ),
    (
        "next only inside the address",
        &["<https://example.invalid/?rel=\"next\">; rel=\"prev\""],
        false,
    ),
    (
        "next only inside another parameter",
        &["<https://example.invalid/2>; title=\"rel=\\\"next\\\"\"; rel=\"last\""],
        false,
    ),
    (
        "next among several relation types",
        &["<https://example.invalid/2>; rel=\"prev next\""],
        true,
    ),
    (
        "next as a bare word in other letter case",
        &["<https://example.invalid/2>; REL=Next"],
        true,
    ),
    (
        "a comma inside the address",
        &["<https://example.invalid/a,b>; rel=\"next\""],
        true,
    ),
    (
        "a second rel parameter of one link",
        &["<https://example.invalid/2>; rel=\"prev\"; rel=\"next\""],
        false,
    ),
    (
        "a longer relation type",
        &["<https://example.invalid/2>; rel=\"nextpage\""],
        false,
    ),
    (
        "an escaped quote in another parameter",
        &["<https://example.invalid/2>; title=\"a\\\"b\"; rel=\"next\""],
        false,
    ),
    (
        "text after the address that is not a parameter",
        &["<https://example.invalid/2> x; rel=\"next\""],
        false,
    ),
    (
        "an anchor before rel",
        &["<https://example.invalid/2>; anchor=\"https://example.invalid/other\"; rel=\"next\""],
        false,
    ),
    (
        "an anchor after rel",
        &["<https://example.invalid/2>; rel=\"next\"; anchor=\"/other\""],
        false,
    ),
    (
        "an anchored link, then a next link with no anchor",
        &[
            "<https://example.invalid/1>; anchor=\"/other\"; rel=\"next\", <https://example.invalid/2>; rel=\"next\"",
        ],
        false,
    ),
    (
        "a bare next before a second link",
        &["<https://example.invalid/2>; rel=next, <https://example.invalid/9>; rel=\"last\""],
        true,
    ),
    (
        "next in the second link of one header",
        &["<https://example.invalid/1>; rel=\"prev\", <https://example.invalid/2>; rel=\"next\""],
        true,
    ),
    (
        "spaces around the equals sign",
        &["<https://example.invalid/2>; rel = \"next\""],
        false,
    ),
    (
        "tabs around the equals sign",
        &["<https://example.invalid/2>; rel\t=\t\"next\""],
        false,
    ),
    (
        "a parameter with no value before rel",
        &["<https://example.invalid/2>; crossorigin; rel=\"next\""],
        true,
    ),
    (
        "a leading comma",
        &[", <https://example.invalid/2>; rel=\"next\""],
        false,
    ),
    (
        "two commas in a row",
        &["<https://example.invalid/1>; rel=\"prev\", , <https://example.invalid/2>; rel=\"next\""],
        false,
    ),
    (
        "a semicolon and a comma inside a quoted value before rel",
        &["<https://example.invalid/2>; title=\"a;b,c\"; rel=\"next\""],
        true,
    ),
    (
        "a space before the semicolon",
        &["<https://example.invalid/2> ; rel=\"next\""],
        true,
    ),
    (
        "text before the address",
        &["x <https://example.invalid/2>; rel=\"next\""],
        false,
    ),
    (
        "a badly formed link before a next link",
        &["<https://example.invalid/1> x, <https://example.invalid/2>; rel=\"next\""],
        false,
    ),
    (
        "a quote in a parameter name",
        &["<https://example.invalid/2>; x\"; rel=\"next\""],
        false,
    ),
    (
        "a byte outside ASCII in another parameter",
        &["<https://example.invalid/2>; title=\"caf\u{e9}\"; rel=\"next\""],
        false,
    ),
    (
        "an anchor in other letter case",
        &["<https://example.invalid/2>; ANCHOR=\"/other\"; rel=\"next\""],
        false,
    ),
    (
        "an unclosed quoted value on rel",
        &["<https://example.invalid/2>; rel=\"next"],
        false,
    ),
    (
        "an unclosed quoted value on a parameter after rel",
        &["<https://example.invalid/2>; rel=\"next\"; title=\"unclosed"],
        false,
    ),
    (
        "an unclosed quoted value on rel that ends in a backslash",
        &["<https://example.invalid/2>; rel=\"next\\"],
        false,
    ),
    (
        "an unclosed quoted value after rel that ends in a backslash",
        &["<https://example.invalid/2>; rel=\"next\"; title=\"unclosed\\"],
        false,
    ),
    (
        "an earlier link with no parameter",
        &["<https://example.invalid/1>, <https://example.invalid/2>; rel=\"next\""],
        true,
    ),
    (
        "an earlier link with only another parameter",
        &[
            "<https://example.invalid/1>; title=\"first\", <https://example.invalid/2>; rel=\"next\"",
        ],
        true,
    ),
    (
        "an anchor with no value",
        &["<https://example.invalid/2>; anchor; rel=\"next\""],
        false,
    ),
    (
        "the word anchor inside a quoted value",
        &["<https://example.invalid/2>; title=\"anchor\"; rel=\"next\""],
        true,
    ),
    (
        "the word anchor inside the address",
        &["<https://example.invalid/anchor=1>; rel=\"next\""],
        true,
    ),
    (
        "an address with no closing bracket",
        &["<https://example.invalid/2; rel=\"next\""],
        false,
    ),
    (
        "an address with no closing bracket before a last link",
        &["<https://example.invalid/1; rel=\"next\", <https://example.invalid/9>; rel=\"last\""],
        false,
    ),
    (
        "an address with no closing bracket before a bare address",
        &["<https://example.invalid/1; rel=\"next\", <https://example.invalid/9>"],
        false,
    ),
    (
        "an opening bracket inside the address",
        &["<https://example.invalid/1 <https://example.invalid/9>; rel=\"last\""],
        false,
    ),
    (
        "a link joined to a bare value",
        &["<https://example.invalid/1>; rel=next<https://example.invalid/9>; rel=\"last\""],
        false,
    ),
    (
        "an anchor after a next rel",
        &["<https://example.invalid/1>; rel=\"next\"; anchor=\"#x\""],
        false,
    ),
    (
        "the documented form",
        &[
            "<https://example.invalid/r?page=1>; rel=\"prev\", <https://example.invalid/r?page=3>; rel=\"next\", <https://example.invalid/r?page=5>; rel=\"last\", <https://example.invalid/r?page=1>; rel=\"first\"",
        ],
        true,
    ),
    (
        "only a last link",
        &["<https://example.invalid/9>; rel=\"last\""],
        false,
    ),
    (
        "a slash in a bare value",
        &["<https://example.invalid/2>; rel=next/x"],
        false,
    ),
    (
        "an anchor on a last link",
        &["<https://example.invalid/9>; rel=\"last\"; anchor=\"#x\""],
        false,
    ),
    ("an empty address", &["<>; rel=\"next\""], false),
    (
        "a tab inside a quoted value",
        &["<https://example.invalid/2>; title=\"a\tb\"; rel=\"next\""],
        false,
    ),
    ("an empty header value", &[""], false),
    (
        "a bare value with every mark that a token allows",
        &["<https://example.invalid/2>; rel=!#$%&'*+-.^_`|~09AZaz"],
        false,
    ),
    (
        "a next link and a damaged second header",
        &[
            "<https://example.invalid/2>; rel=\"next\"",
            "<https://example.invalid/3",
        ],
        false,
    ),
    (
        "a parameter name with marks",
        &["<https://example.invalid/2>; x-y.z=1; rel=\"next\""],
        true,
    ),
    (
        "an empty quoted rel",
        &["<https://example.invalid/2>; rel=\"\""],
        false,
    ),
    (
        "an empty bare value",
        &["<https://example.invalid/2>; title=; rel=\"next\""],
        false,
    ),
    (
        "an empty parameter name",
        &["<https://example.invalid/2>; =x; rel=\"next\""],
        false,
    ),
    (
        "a space before a comma between links",
        &["<https://example.invalid/1>; rel=\"prev\" , <https://example.invalid/2>; rel=\"next\""],
        true,
    ),
    (
        "a trailing semicolon",
        &["<https://example.invalid/2>; rel=\"next\";"],
        false,
    ),
    (
        "a trailing comma",
        &["<https://example.invalid/2>; rel=\"next\","],
        false,
    ),
    (
        "a space inside the address",
        &["<https://example.invalid/a b>; rel=\"next\""],
        false,
    ),
    (
        "a quote inside a bare value",
        &["<https://example.invalid/2>; rel=ne\"xt\""],
        false,
    ),
    (
        "a backslash inside a quoted rel",
        &["<https://example.invalid/2>; rel=\"a\\b next\""],
        false,
    ),
    (
        "marks at both ends of the quoted range",
        &["<https://example.invalid/2>; title=\" ~\"; rel=\"next\""],
        true,
    ),
    (
        "marks at both ends of the address range",
        &["<https://example.invalid/!~>; rel=\"next\""],
        true,
    ),
    (
        "a tab before a parameter",
        &["<https://example.invalid/2>;\trel=\"next\""],
        true,
    ),
    (
        "an opening bracket right inside the address",
        &["<https://example.invalid/1<https://example.invalid/9>; rel=\"next\""],
        false,
    ),
    (
        "an address with no opening bracket",
        &["https://example.invalid/2>; rel=\"next\""],
        false,
    ),
];

#[test]
fn the_next_column_reads_the_rel_parameter_of_every_link_header() -> Result<(), Box<dyn Error>> {
    let fake = serve(|seen, _| {
        let row = seen
            .target
            .strip_prefix("/repos/owner/name/actions/runs/")
            .and_then(|rest| rest.split('/').next())
            .and_then(|run| run.parse::<usize>().ok())
            .and_then(|run| LINK_ROWS.get(run));
        Reply {
            links: row.map_or_else(Vec::new, |(_, links, _)| {
                links.iter().map(|link| (*link).to_owned()).collect()
            }),
            ..Reply::json(&json!({"total_count": 0, "artifacts": []}))
        }
    })?;
    let dir = scratch::scratch("stage-run-link-rows")?.join("keep");
    let host = Host::new(fake.address(), true, TOKEN.into()).keeping(dir.clone());
    let mut read = Vec::new();
    for run in 0..LINK_ROWS.len() {
        read.push(host.artifacts(REPO, u64::try_from(run)?).is_ok());
    }
    let index = std::fs::read_to_string(dir.join("index.tsv"))?;
    let lines: Vec<&str> = index.lines().collect();
    assert_eq!(lines.len(), LINK_ROWS.len(), "{index}");
    for name in UNREAD_LINKS {
        assert!(
            LINK_ROWS.iter().any(|(row, _, next)| *row == name && !next),
            "{name}"
        );
    }
    let wrong: Vec<&str> = LINK_ROWS
        .iter()
        .zip(&lines)
        .zip(&read)
        .filter(|(((name, _, next), line), read)| {
            let unread = UNREAD_LINKS.contains(name);
            let column = match (unread, *next) {
                (true, _) => "\tnext unread\t",
                (false, true) => "\tnext yes\t",
                (false, false) => "\tnext no\t",
            };
            !line.contains(column) || **read != (!next && !unread)
        })
        .map(|(((name, _, _), _), _)| *name)
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    Ok(())
}

#[test]
fn a_list_reply_tells_an_unread_link_header_apart_from_a_named_next_page()
-> Result<(), Box<dyn Error>> {
    let mut wrong = Vec::new();
    for (link, said, unsaid) in [
        (
            "<https://example.invalid/2>; rel=\"next",
            "the Link header of the host cannot be read",
            ["names a next page", "reduce the items"],
        ),
        (
            "<https://example.invalid/2>; rel=\"next\"",
            "names a next page",
            ["Link header", "cannot be read"],
        ),
    ] {
        let fake = serve(move |seen, _| {
            let body = if seen.target.contains("/jobs") {
                json!({"total_count": 0, "jobs": []})
            } else if seen.target.contains("/artifacts") {
                json!({"total_count": 0, "artifacts": []})
            } else {
                json!({"total_count": 0, "workflow_runs": []})
            };
            Reply {
                links: vec![link.to_owned()],
                ..Reply::json(&body)
            }
        })?;
        let host = Host::new(fake.address(), true, TOKEN.into());
        for (list, error) in [
            ("runs", host.runs(REPO, HEAD, "pull_request").err()),
            ("jobs", host.jobs(REPO, 1, 1).err()),
            ("artifacts", host.artifacts(REPO, 1).err()),
        ] {
            let text = error.map(|error| error.0).unwrap_or_default();
            if !text.contains(said) || unsaid.iter().any(|word| text.contains(word)) {
                wrong.push(format!("{list} with {link}: {text:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_list_that_states_more_items_than_it_gives_names_both_counts_and_both_next_steps()
-> Result<(), Box<dyn Error>> {
    let mut wrong = Vec::new();
    for (total, lists) in [(3, "3 items"), (1, "1 item")] {
        let fake = serve(move |seen, _| {
            let body = if seen.target.contains("/jobs") {
                json!({"total_count": total, "jobs": []})
            } else if seen.target.contains("/artifacts") {
                json!({"total_count": total, "artifacts": []})
            } else {
                json!({"total_count": total, "workflow_runs": []})
            };
            Reply::json(&body)
        })?;
        let host = Host::new(fake.address(), true, TOKEN.into());
        for (path, error) in [
            (
                format!(
                    "/repos/{REPO}/actions/runs?head_sha={HEAD}&event=pull_request&per_page=100"
                ),
                host.runs(REPO, HEAD, "pull_request").err(),
            ),
            (
                format!("/repos/{REPO}/actions/runs/1/attempts/1/jobs?per_page=100"),
                host.jobs(REPO, 1, 1).err(),
            ),
            (
                format!("/repos/{REPO}/actions/runs/1/artifacts?per_page=100"),
                host.artifacts(REPO, 1).err(),
            ),
        ] {
            let want = format!(
                "GET {path}: the host lists {lists}, gave 0, so the answer is not read in full. Next step: reduce the items of the run, or ask for a program that reads more than one page."
            );
            let text = error.map(|error| error.0).unwrap_or_default();
            if text != want {
                wrong.push(format!("{text:?} is not {want:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

const UNREAD_LINKS: [&str; 42] = [
    "an address with no opening bracket",
    "an opening bracket right inside the address",
    "next only inside the address",
    "next only inside another parameter",
    "a second rel parameter of one link",
    "an escaped quote in another parameter",
    "an anchor before rel",
    "an anchor after rel",
    "an anchored link, then a next link with no anchor",
    "spaces around the equals sign",
    "tabs around the equals sign",
    "a leading comma",
    "two commas in a row",
    "an anchor in other letter case",
    "an anchor with no value",
    "an address with no closing bracket before a last link",
    "an address with no closing bracket before a bare address",
    "an opening bracket inside the address",
    "a link joined to a bare value",
    "an anchor after a next rel",
    "a slash in a bare value",
    "an empty address",
    "a tab inside a quoted value",
    "an empty header value",
    "a next link and a damaged second header",
    "an empty bare value",
    "an empty parameter name",
    "a trailing semicolon",
    "a trailing comma",
    "a space inside the address",
    "a quote inside a bare value",
    "a backslash inside a quoted rel",
    "an address with no closing bracket",
    "text after the address that is not a parameter",
    "text before the address",
    "a badly formed link before a next link",
    "a quote in a parameter name",
    "a byte outside ASCII in another parameter",
    "an unclosed quoted value on rel",
    "an unclosed quoted value on a parameter after rel",
    "an unclosed quoted value on rel that ends in a backslash",
    "an unclosed quoted value after rel that ends in a backslash",
];

#[test]
fn a_host_that_keeps_nothing_writes_nothing() -> Result<(), Box<dyn Error>> {
    let fake = serve(|_, _| Reply::json(&json!({"total_count": 0, "workflow_runs": []})))?;
    let host = Host::new(fake.address(), true, "token".into());
    assert_eq!(host.runs(REPO, HEAD, "pull_request")?, Vec::new());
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
const CACHED: &str = "~/.cargo/registry\n/home/runner/target\n";
const BUN_INSTALL: &str = "\"$(cargo run --locked --quiet --manifest-path \"$GITHUB_WORKSPACE/Cargo.toml\" -- tools path bun)\" install --frozen-lockfile --ignore-scripts";
const PACKAGES: &str =
    "\"$(\"$RUNNER_TEMP/hard-eng\" tools path bun)\" install --frozen-lockfile --ignore-scripts";
const STAGE_LINE: &str = "\"$RUNNER_TEMP/hard-eng\" stage --root . --base \"$BEFORE\" --base-branch \"$GITHUB_REF_NAME\" --keep \"$RUNNER_TEMP/stage-replies\"";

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
    let tools = json!({
        "name": "Install the pinned tools",
        "run": "if [ \"$COMMAND\" = check ]; then cargo run --locked -- tools install; else for tool in bun agent-browser dart-decimate fallow flutter_skill_lints react-doctor; do cargo run --locked -- tools install \"$tool\"; done; fi"
    });
    let download = json!({
        "uses": "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333",
        "with": {"name": "rule-cases", "path": "${{ runner.temp }}/rule-changes"}
    });
    let keep = json!({
        "name": "Keep only the built packages for the next run",
        "if": "steps.cache.outputs.cache-hit != 'true'",
        "working-directory": "${{ env.CARGO_TARGET_DIR }}",
        "run": "rm -rf debug/build/hard-eng debug/incremental debug/*hard?eng* tmp"
    });
    let keep_always = json!({
        "name": "Keep only the built packages for the next run",
        "env": {"CACHE_HIT": "${{ steps.cache.outputs.cache-hit }}"},
        "working-directory": "${{ env.CARGO_TARGET_DIR }}",
        "run": "test \"$CACHE_HIT\" = true || rm -rf debug/build/hard-eng debug/incremental debug/*hard?eng* tmp"
    });
    let cache = |kind: &str| {
        json!({
            "uses": "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9",
            "id": "cache",
            "with": {
                "path": CACHED,
                "key": format!("{kind}-${{{{ runner.os }}}}-${{{{ hashFiles('rust-toolchain.toml') }}}}-${{{{ hashFiles('Cargo.lock', 'Cargo.toml') }}}}"),
                "restore-keys": format!("{kind}-${{{{ runner.os }}}}-${{{{ hashFiles('rust-toolchain.toml') }}}}-")
            }
        })
    };
    let mut file = json!({
        "name": "ci",
        "on": {
            "push": {"branches": ["main", "rebuild/from-scratch"]},
            "pull_request": {"branches": ["main", "rebuild/**"]},
            "workflow_dispatch": {"inputs": {"BASE_SHA": {
                "description": "Comparison commit before the selected revision",
                "required": true,
                "type": "string"
            }}}
        },
        "permissions": {"contents": "read"},
        "concurrency": {
            "group": "ci-${{ github.event_name }}-${{ github.event.pull_request.number || github.run_id }}",
            "cancel-in-progress": "${{ github.event_name == 'pull_request' }}"
        },
        "env": {
            "CARGO_INCREMENTAL": 0,
            "CARGO_TARGET_DIR": "/home/runner/target",
            "CARGO_PROFILE_DEV_OPT_LEVEL": 0
        },
        "jobs": {
            "proved": {
                "if": "github.event_name == 'push' && (github.ref == 'refs/heads/main' || github.ref == 'refs/heads/rebuild/from-scratch')",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 3,
                "outputs": {
                    "proved": "${{ steps.ask.outputs.proved }}"
                },
                "permissions": {
                    "contents": "read",
                    "actions": "read",
                    "pull-requests": "read"
                },
                "steps": [
                    {
                        "uses": "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
                        "continue-on-error": true,
                        "with": {
                            "persist-credentials": false
                        }
                    },
                    {
                        "name": "Ask if the merged request passed the gate on this tree",
                        "id": "ask",
                        "timeout-minutes": 1,
                        "continue-on-error": true,
                        "env": {
                            "BEFORE": "${{ github.event.before }}",
                            "CACHES": "lint-${{ runner.os }}-${{ hashFiles('rust-toolchain.toml') }}-${{ hashFiles('Cargo.lock', 'Cargo.toml') }} tests-${{ runner.os }}-${{ hashFiles('rust-toolchain.toml') }}-${{ hashFiles('Cargo.lock', 'Cargo.toml') }}",
                            "GH_TOKEN": "${{ github.token }}"
                        },
                        "run": "./proved.sh >> \"$GITHUB_OUTPUT\""
                    }
                ]
            },
            "lint": {
                "needs": "proved",
                "if": "${{ !cancelled() && needs.proved.outputs.proved != 'yes' }}",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 10,
                "steps": [
                    checkout.clone(),
                    toolchain.clone(),
                    cache("lint"),
                    {"name": "Format, lints and switch-offs", "run": "./gate.sh lint"},
                    {"name": "Tests inside the program", "run": "./gate.sh library"},
                    {
                        "name": "Name the judged tree",
                        "if": "github.event_name == 'pull_request'",
                        "id": "tree",
                        "run": "tree=$(git rev-parse 'HEAD^{tree}')\necho \"$tree\" > \"$RUNNER_TEMP/gate-tree\"\necho \"tree=$tree\" >> \"$GITHUB_OUTPUT\"\n"
                    },
                    {
                        "uses": UPLOAD,
                        "if": "github.event_name == 'pull_request'",
                        "with": {
                            "name": "gate-tree-${{ steps.tree.outputs.tree }}-${{ github.event.pull_request.base.sha }}",
                            "path": "${{ runner.temp }}/gate-tree",
                            "if-no-files-found": "error",
                            "overwrite": true,
                            "retention-days": 14
                        }
                    },
                    keep.clone()
                ]
            },
            "build": {
                "needs": "proved",
                "if": "${{ !cancelled() && needs.proved.outputs.proved != 'yes' }}",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 15,
                "steps": [
                    {
                        "uses": "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
                        "with": {
                            "persist-credentials": false
                        }
                    },
                    {
                        "name": "Install the pinned toolchain",
                        "run": "rustup toolchain install"
                    },
                    {
                        "uses": "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9",
                        "id": "cache",
                        "with": {
                            "path": "~/.cargo/registry\n/home/runner/target\n",
                            "key": "tests-${{ runner.os }}-${{ hashFiles('rust-toolchain.toml') }}-${{ hashFiles('Cargo.lock', 'Cargo.toml') }}",
                            "restore-keys": "tests-${{ runner.os }}-${{ hashFiles('rust-toolchain.toml') }}-"
                        }
                    },
                    {
                        "name": "Build the programs that the test parts start",
                        "run": "./gate.sh build \"$RUNNER_TEMP/programs\"\ncp \"$CARGO_TARGET_DIR/debug/hard-eng\" \"$RUNNER_TEMP/programs/hard-eng\"\n"
                    },
                    {
                        "uses": "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9",
                        "with": {
                            "name": "programs",
                            "path": "${{ runner.temp }}/programs/",
                            "if-no-files-found": "error",
                            "overwrite": true,
                            "compression-level": 1,
                            "retention-days": 1
                        }
                    },
                    {
                        "name": "Keep only the built packages for the next run",
                        "if": "steps.cache.outputs.cache-hit != 'true'",
                        "working-directory": "${{ env.CARGO_TARGET_DIR }}",
                        "run": "rm -rf debug/build/hard-eng debug/incremental debug/*hard?eng* tmp"
                    }
                ]
            },
            "optimized": {
                "needs": "proved",
                "if": "${{ !cancelled() && needs.proved.outputs.proved != 'yes' }}",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 15,
                "env": {
                    "CARGO_PROFILE_DEV_OPT_LEVEL": 1
                },
                "steps": [
                    {
                        "uses": "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
                        "with": {
                            "persist-credentials": false
                        }
                    },
                    {
                        "name": "Install the pinned toolchain",
                        "run": "rustup toolchain install"
                    },
                    {
                        "uses": "actions/cache/restore@55cc8345863c7cc4c66a329aec7e433d2d1c52a9",
                        "with": {
                            "path": "~/.cargo/registry\n/home/runner/target\n",
                            "key": "tests-${{ runner.os }}-${{ hashFiles('rust-toolchain.toml') }}-${{ hashFiles('Cargo.lock', 'Cargo.toml') }}",
                            "restore-keys": "tests-${{ runner.os }}-${{ hashFiles('rust-toolchain.toml') }}-"
                        }
                    },
                    {
                        "name": "Build the program",
                        "run": "cargo build --locked"
                    },
                    {
                        "uses": "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9",
                        "with": {
                            "name": "optimized",
                            "path": "/home/runner/target/debug/hard-eng",
                            "if-no-files-found": "error",
                            "overwrite": true,
                            "compression-level": 1,
                            "retention-days": 1
                        }
                    }
                ]
            },
            "tests": {
                "needs": [
                    "proved",
                    "build"
                ],
                "if": "${{ !cancelled() && needs.proved.outputs.proved != 'yes' && needs.build.result == 'success' }}",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 15,
                "strategy": {
                    "fail-fast": false,
                    "matrix": {
                        "part": (1..=32).collect::<Vec<u8>>()
                    }
                },
                "steps": [
                    {
                        "uses": "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
                        "with": {
                            "fetch-depth": 0,
                            "persist-credentials": false
                        }
                    },
                    {
                        "uses": "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333",
                        "with": {
                            "name": "programs",
                            "path": "${{ runner.temp }}/programs"
                        }
                    },
                    {
                        "name": "Put the program where the tests start it",
                        "run": "chmod 755 \"$RUNNER_TEMP/programs/\"*\nmkdir -p \"$CARGO_TARGET_DIR/debug\" \"$CARGO_TARGET_DIR/tmp\"\nmv \"$RUNNER_TEMP/programs/hard-eng\" \"$CARGO_TARGET_DIR/debug/hard-eng\"\n"
                    },
                    {
                        "name": "Install the tools that the tests start",
                        "run": "for tool in bun agent-browser dart-decimate fallow flutter_skill_lints react-doctor ruff pyrefly actionlint zizmor shellcheck opengrep semgrep-rules click coverage deno deptry iniconfig jscpd packaging pluggy pygments pytest requirements-parser vulture; do \"$CARGO_TARGET_DIR/debug/hard-eng\" tools install \"$tool\"; done"
                    },
                    {
                        "name": "Install the engine of Safari where a test of this part starts it",
                        "run": "./gate.sh files ${{ matrix.part }}/32 \"$RUNNER_TEMP/programs\" > \"$RUNNER_TEMP/files\"\nif grep -qx screen_safari \"$RUNNER_TEMP/files\"; then\n  program=$(\"$CARGO_TARGET_DIR/debug/hard-eng\" tools install webkit > /dev/null && \"$CARGO_TARGET_DIR/debug/hard-eng\" tools path webkit)\n  sudo bash \"${program%/bin/*}/install-dependencies.sh\" --autoinstall\nfi\n"
                    },
                    {
                        "name": "Install the fixture's locked packages",
                        "working-directory": "tests/fixtures/ts-workspace",
                        "run": "\"$(\"$CARGO_TARGET_DIR/debug/hard-eng\" tools path bun)\" install --frozen-lockfile --ignore-scripts"
                    },
                    {
                        "name": "Install the packages of the Python fixture",
                        "working-directory": "tests/fixtures/python",
                        "run": "python3 -m venv --without-pip .venv\npython3 -m pip --python .venv install --quiet --require-hashes --only-binary :all: --no-compile -r requirements.txt\n"
                    },
                    {
                        "name": "Fetch the browser of the page tests",
                        "env": {
                            "BROWSER": "https://storage.googleapis.com/chrome-for-testing-public/161.0.8219.4/linux64/chrome-headless-shell-linux64.zip",
                            "BROWSER_SHA256": "5a72bbd73f9031eaca95a604d8e0c2a88286bf35109f2036928ca28c0152a430"
                        },
                        "run": "curl --fail --silent --show-error --retry 3 --output \"$RUNNER_TEMP/browser.zip\" \"$BROWSER\"\necho \"$BROWSER_SHA256  $RUNNER_TEMP/browser.zip\" | sha256sum -c\nunzip -q \"$RUNNER_TEMP/browser.zip\" -d \"$RUNNER_TEMP\"\n# Ubuntu lets only a named program start the sandbox of a browser.\nprintf 'abi <abi/4.0>,\\nprofile page-tests %s flags=(unconfined) {\\n  userns,\\n}\\n' \\\n  \"$RUNNER_TEMP/chrome-headless-shell-linux64/chrome-headless-shell\" | sudo apparmor_parser --replace\n"
                    },
                    {
                        "name": "Tests of this part",
                        "env": {
                            "BASE_SHA": "${{ github.event.pull_request.base.sha || github.event.before || inputs.BASE_SHA }}",
                            "RULE_CHANGES": "${{ runner.temp }}/rule-changes",
                            "HARD_ENG_TEST_BROWSER": "${{ runner.temp }}/chrome-headless-shell-linux64/chrome-headless-shell"
                        },
                        "run": "./gate.sh tests ${{ matrix.part }}/32 \"$RUNNER_TEMP/programs\""
                    },
                    {
                        "uses": "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9",
                        "with": {
                            "name": "rule-cases",
                            "path": "${{ runner.temp }}/rule-changes/",
                            "if-no-files-found": "ignore",
                            "overwrite": true,
                            "retention-days": 1
                        }
                    }
                ]
            },
            "timed": {
                "needs": [
                    "proved",
                    "build",
                    "optimized"
                ],
                "if": "${{ !cancelled() && needs.proved.outputs.proved != 'yes' && needs.build.result == 'success' && needs.optimized.result == 'success' }}",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 10,
                "steps": [
                    {
                        "uses": "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
                        "with": {
                            "fetch-depth": 0,
                            "persist-credentials": false
                        }
                    },
                    {
                        "uses": "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333",
                        "with": {
                            "name": "programs",
                            "path": "${{ runner.temp }}/programs"
                        }
                    },
                    {
                        "uses": "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333",
                        "with": {
                            "name": "optimized",
                            "path": "${{ runner.temp }}/programs"
                        }
                    },
                    {
                        "name": "Put the program where the tests start it",
                        "run": "chmod 755 \"$RUNNER_TEMP/programs/\"*\nmkdir -p \"$CARGO_TARGET_DIR/debug\" \"$CARGO_TARGET_DIR/tmp\"\nmv \"$RUNNER_TEMP/programs/hard-eng\" \"$CARGO_TARGET_DIR/debug/hard-eng\"\n"
                    },
                    {
                        "name": "Install the tools that the tests start",
                        "run": "for tool in bun agent-browser dart-decimate fallow flutter_skill_lints react-doctor ruff pyrefly actionlint zizmor shellcheck opengrep semgrep-rules click coverage deno deptry iniconfig jscpd packaging pluggy pygments pytest requirements-parser vulture; do \"$CARGO_TARGET_DIR/debug/hard-eng\" tools install \"$tool\"; done"
                    },
                    {
                        "name": "Install the fixture's locked packages",
                        "working-directory": "tests/fixtures/ts-workspace",
                        "run": "\"$(\"$CARGO_TARGET_DIR/debug/hard-eng\" tools path bun)\" install --frozen-lockfile --ignore-scripts"
                    },
                    {
                        "name": "Install the packages of the Python fixture",
                        "working-directory": "tests/fixtures/python",
                        "run": "python3 -m venv --without-pip .venv\npython3 -m pip --python .venv install --quiet --require-hashes --only-binary :all: --no-compile -r requirements.txt\n"
                    },
                    {
                        "name": "Tests that hold the program to a time",
                        "env": {
                            "BASE_SHA": "${{ github.event.pull_request.base.sha || github.event.before || inputs.BASE_SHA }}"
                        },
                        "run": "./gate.sh timed \"$RUNNER_TEMP/programs\""
                    }
                ]
            },
            "alone": Value::Null,
            "gate": {
                "needs": ["proved", "stage", "lint", "build", "tests", "timed", "alone", "fixture", "check", "verify"],
                "if": "always()",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 5,
                "outputs": {
                    "replay": "${{ steps.cases.outputs.replay }}"
                },
                "steps": [
                    {
                        "name": "Every part passed",
                        "env": {
                            "LINT": "${{ needs.lint.result }}",
                            "BUILD": "${{ needs.build.result }}",
                            "TESTS": "${{ needs.tests.result }}",
                            "TIMED": "${{ needs.timed.result }}",
                            "ALONE": "${{ needs.alone.result }}",
                            "FIXTURE": "${{ needs.fixture.result }}",
                            "CHECK": "${{ needs.check.result }}",
                            "VERIFY": "${{ needs.verify.result }}",
                            "STAGE": "${{ needs.stage.result }}",
                            "STAGE_CHECK": "${{ needs.stage.outputs.check }}",
                            "STAGE_VERIFY": "${{ needs.stage.outputs.verify }}",
                            "PROVED": "${{ needs.proved.outputs.proved }}",
                            "EVENT": "${{ github.event_name }}"
                        },
                        "run": "echo \"proved ${PROVED:-not asked}, lint $LINT, build $BUILD, tests $TESTS, timed $TIMED, alone $ALONE, fixture $FIXTURE, check $CHECK, verify $VERIFY\"\nwanted=success\nif test \"$EVENT\" = push && test \"$PROVED\" = yes; then wanted=skipped; fi\ntest \"$LINT\" = \"$wanted\"\ntest \"$BUILD\" = \"$wanted\"\ntest \"$TESTS\" = \"$wanted\"\ntest \"$TIMED\" = \"$wanted\"\ntest \"$ALONE\" = \"$wanted\"\ntest \"$FIXTURE\" = \"$wanted\"\n# The host counts a skipped job as passed. Only a push may skip these two, when the stage job covers them.\ncovered() {\n  test \"$EVENT\" = push && test \"$1\" = skipped && test \"$STAGE\" = success || return 1\n  test \"$2\" = covered || test \"$2\" = nothing\n}\ntest \"$CHECK\" = success || covered \"$CHECK\" \"$STAGE_CHECK\"\ntest \"$VERIFY\" = success || covered \"$VERIFY\" \"$STAGE_VERIFY\"\n"
                    },
                    {
                        "uses": "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333",
                        "if": "needs.proved.outputs.proved != 'yes'",
                        "with": {
                            "name": "rule-cases",
                            "path": "${{ runner.temp }}/rule-changes"
                        }
                    },
                    {
                        "name": "List changed reference cases",
                        "if": "needs.proved.outputs.proved != 'yes'",
                        "id": "cases",
                        "run": "cd \"$RUNNER_TEMP/rule-changes\"\nwc -l requests removed\nif test -s requests || test -s removed; then echo 'replay=true' >> \"$GITHUB_OUTPUT\"; fi\n"
                    }
                ]
            },
            "reference": {
                "needs": "gate",
                "if": "${{ !cancelled() && needs.gate.result == 'success' && needs.gate.outputs.replay == 'true' }}",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 15,
                "steps": [
                    checkout,
                    download,
                    {
                        "name": "Check changed answers against the pinned reference",
                        "run": "venv=\"$RUNNER_TEMP/reference\"\ncases=\"$RUNNER_TEMP/rule-changes\"\ncat \"$cases/requests\" \"$cases/removed\" > \"$cases/replay\"\npython3.12 -m venv \"$venv\"\n\"$venv/bin/python\" -m pip install semgrep==1.187.0 pyyaml==6.0.5\ncore=$(find \"$venv/lib\" -name semgrep-core -type f)\n\"$venv/bin/python\" -B tests/rule_reference.py \"$cases/replay\" \"$cases/results\" \"$cases/delta\" \\\n  --semgrep \"$venv/bin/semgrep\" --semgrep-core \"$core\" --check-reference\n"
                    }
                ]
            },
            "fixture": fixture_job(&toolchain, &cache("tests"), &tools, &keep_always),
            "night": {
                "if": "github.event_name == 'schedule' && github.event.repository.default_branch != 'main'",
                "runs-on": "ubuntu-24.04",
                "timeout-minutes": 5,
                "outputs": {"head": "${{ steps.due.outputs.head }}"},
                "steps": [{"id": "due", "run": "echo \"head=\" >> \"$GITHUB_OUTPUT\""}]
            },
            "check": own_job("check"),
            "verify": own_job("verify")
        }
    });
    file["jobs"]["alone"] = alone_job(&file["jobs"]["timed"]);
    file
}

/// The timed job without the optimized program, and with the whole browser.
fn alone_job(timed: &Value) -> Value {
    let mut steps = timed["steps"].as_array().cloned().unwrap_or_default();
    steps.retain(|step| step["with"]["name"] != "optimized");
    steps.pop();
    steps.push(json!({
        "name": "The slowest test, and the page faults in the whole browser",
        "env": {
            "BASE_SHA": "${{ github.event.pull_request.base.sha || github.event.before || inputs.BASE_SHA }}",
            "HARD_ENG_TEST_BROWSER": "/opt/google/chrome/chrome"
        },
        "run": "./gate.sh alone \"$RUNNER_TEMP/programs\""
    }));
    json!({
        "needs": ["proved", "build"],
        "if": "${{ !cancelled() && needs.proved.outputs.proved != 'yes' && needs.build.result == 'success' }}",
        "runs-on": "ubuntu-24.04",
        "timeout-minutes": 10,
        "steps": steps
    })
}

type NamedSteps<'a> = (&'a String, &'a Vec<Value>);

/// The host jobs that keep records, by the name of their archive.
fn record_jobs(file: &Value) -> Result<Vec<NamedSteps<'_>>, Box<dyn Error>> {
    let jobs = file["jobs"].as_object().ok_or("no jobs")?;
    let steps = jobs
        .iter()
        .filter_map(|(name, job)| Some((name, job["steps"].as_array()?)));
    Ok(steps
        .filter(|(_, steps)| {
            steps.iter().any(|step| {
                let kept = step["with"]["name"].as_str();
                kept.is_some_and(|name| name.starts_with("records-"))
            })
        })
        .collect())
}

#[test]
fn no_step_of_a_job_that_keeps_records_is_skipped_in_a_passed_run() -> Result<(), Box<dyn Error>> {
    let file = workflow()?;
    let jobs = record_jobs(&file)?;
    assert_eq!(
        jobs.iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["check", "verify"]
    );
    for (name, steps) in jobs {
        for step in steps {
            let condition = &step["if"];
            assert!(
                condition.is_null() || condition == "success()",
                "{name}: {step}"
            );
        }
    }
    Ok(())
}

#[test]
fn the_clean_up_of_the_fixture_job_removes_the_program_only_without_a_cache_hit()
-> Result<(), Box<dyn Error>> {
    let file = workflow()?;
    let steps = file["jobs"]["fixture"]["steps"]
        .as_array()
        .ok_or("no job")?;
    let step = steps.last().ok_or("no steps")?;
    let line = step["run"].as_str().ok_or("no clean-up line")?;
    assert_eq!(
        step["env"],
        json!({"CACHE_HIT": "${{ steps.cache.outputs.cache-hit }}"})
    );
    for (hit, left) in [("true", true), ("false", false), ("", false)] {
        let dir = scratch::scratch("stage-run-clean-up")?;
        let built = dir.join("debug/hard-eng");
        std::fs::create_dir_all(dir.join("debug"))?;
        std::fs::write(&built, "built")?;
        let ended = std::process::Command::new("bash")
            .args(["-e", "-c", line])
            .env("CACHE_HIT", hit)
            .current_dir(&dir)
            .status()?;
        assert!(ended.success(), "{hit:?}");
        assert_eq!(built.exists(), left, "{hit:?}");
    }
    Ok(())
}

/// Fills each `${{ }}` of a text: a compare gives true or false, and else the first fact that is not empty counts.
fn filled(text: &str, facts: &BTreeMap<&str, &str>) -> Result<String, Box<dyn Error>> {
    let mut parts = text.split("${{");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (inner, after) = part.split_once("}}").ok_or("an open expression")?;
        let fact = |name: &str| {
            let found = facts.get(name.trim());
            found.copied().ok_or_else(|| format!("unknown fact {name}"))
        };
        if let Some((name, wanted)) = inner.split_once("==") {
            let wanted = wanted.trim().trim_matches('\'');
            out.push_str(&(fact(name)? == wanted).to_string());
        } else {
            let found = inner.split("||").map(fact).collect::<Result<Vec<_>, _>>()?;
            out.push_str(
                found
                    .into_iter()
                    .find(|text| !text.is_empty())
                    .unwrap_or(""),
            );
        }
        out.push_str(after);
    }
    Ok(out)
}

#[test]
fn only_a_later_run_of_the_same_request_cancels_a_run_and_each_push_has_its_own_group()
-> Result<(), Box<dyn Error>> {
    let file = workflow()?;
    let read = |event: &str, request: &str, run: &str| -> Result<_, Box<dyn Error>> {
        let facts = BTreeMap::from([
            ("github.event_name", event),
            ("github.event.pull_request.number", request),
            ("github.run_id", run),
            ("github.ref", "refs/heads/rebuild/from-scratch"),
        ]);
        let rule = &file["concurrency"];
        let cancels = match &rule["cancel-in-progress"] {
            Value::Bool(cancels) => cancels.to_string(),
            text => filled(text.as_str().ok_or("no cancel rule")?, &facts)?,
        };
        let group = filled(rule["group"].as_str().ok_or("no group")?, &facts)?;
        Ok((group, cancels))
    };
    let request = read("pull_request", "7", "100")?;
    assert_eq!(request.1, "true");
    assert_eq!(request, read("pull_request", "7", "101")?);
    let others = [
        read("pull_request", "8", "102")?,
        read("push", "", "7")?,
        read("push", "", "103")?,
        read("push", "", "104")?,
        read("workflow_dispatch", "", "105")?,
        read("workflow_dispatch", "", "106")?,
    ];
    let groups: BTreeSet<&String> = others.iter().map(|(group, _)| group).collect();
    assert_eq!(groups.len(), others.len(), "{others:?}");
    assert!(!groups.contains(&request.0), "{others:?}");
    for (group, cancels) in others.iter().skip(1) {
        assert_eq!(cancels, "false", "{group}");
    }
    Ok(())
}

fn fixture_job(toolchain: &Value, cache: &Value, tools: &Value, keep: &Value) -> Value {
    json!({
        "needs": "proved",
        "if": "${{ !cancelled() && needs.proved.outputs.proved != 'yes' }}",
        "runs-on": "ubuntu-24.04",
        "timeout-minutes": 30,
        "strategy": {"fail-fast": false, "matrix": {"command": ["check", "verify"]}},
        "env": {
            "COMMAND": "${{ matrix.command }}",
            "BASE_SHA": "${{ github.event.pull_request.base.sha || github.event.before || inputs.BASE_SHA }}",
            "PROJECT": "tests/fixtures/ts-workspace"
        },
        "steps": [
            {
                "uses": CHECKOUT,
                "with": {
                    "ref": "${{ github.event.pull_request.head.sha || github.sha }}",
                    "fetch-depth": 0,
                    "persist-credentials": false
                }
            },
            toolchain,
            cache,
            {
                "uses": "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9",
                "with": {
                    "path": "~/.local/share/hard-eng/secret-rules",
                    "key": "secret-rules-${{ runner.os }}-${{ hashFiles('tools.lock.json', 'src/secret-rules.yml') }}"
                }
            },
            tools,
            {
                "name": "Install the project's locked packages without lifecycle scripts",
                "working-directory": "tests/fixtures/ts-workspace",
                "run": BUN_INSTALL
            },
            {
                "name": "Name the day",
                "id": "day",
                "run": "echo \"day=$(date -u +%F)\" >> \"$GITHUB_OUTPUT\""
            },
            {
                "uses": "actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9",
                "with": {
                    "path": "~/.local/share/hard-eng/advisories",
                    "key": "advisories-${{ runner.os }}-${{ steps.day.outputs.day }}"
                }
            },
            {
                "name": "Fetch the fault list and release times that check needs",
                "run": "test \"$COMMAND\" != check || cargo run --locked --quiet -- packages refresh --base \"$BASE_SHA\" --root \"$PROJECT\""
            },
            {
                "name": "Run the command",
                "run": "cargo run --locked --quiet -- \"$COMMAND\" --base \"$BASE_SHA\" --root \"$PROJECT\" --records \"$RUNNER_TEMP/records\""
            },
            {
                "name": "Keep the records",
                "if": "success()",
                "uses": UPLOAD,
                "with": {
                    "name": "fixture-${{ matrix.command }}-${{ github.run_attempt }}",
                    "path": "${{ runner.temp }}/records/**/*.json\n${{ runner.temp }}/records/**/lcov.info\n",
                    "if-no-files-found": "ignore",
                    "retention-days": 14
                }
            },
            keep
        ]
    })
}

fn public_program() -> Value {
    json!({
        "name": "Fetch the pinned public program",
        "timeout-minutes": 1,
        "env": {
            "PROGRAM": "https://github.com/sgaabdu4/hard-eng/releases/download/hard-eng-0.1.2/hard-eng-0.1.2-linux-x64.gz",
            "PROGRAM_SHA256": "1ae4d53ec3b6e54ff0153753e21b29f2af7889c12981eebd67204e34e15a3ea8"
        },
        "run": "curl --fail --silent --show-error --location --retry 3 --output \"$RUNNER_TEMP/hard-eng.gz\" \"$PROGRAM\"\necho \"$PROGRAM_SHA256  $RUNNER_TEMP/hard-eng.gz\" | sha256sum -c\ngunzip \"$RUNNER_TEMP/hard-eng.gz\"\nchmod +x \"$RUNNER_TEMP/hard-eng\"\n"
    })
}

fn fixture_packages() -> Value {
    json!({
        "name": "Install the project's locked packages without lifecycle scripts",
        "timeout-minutes": 1,
        "working-directory": "tests/fixtures/ts-workspace",
        "run": PACKAGES
    })
}

fn own_job(part: &str) -> Value {
    json!({
        "needs": ["stage", "night"],
        "if": format!("${{{{ !cancelled() && (github.event_name != 'schedule' || needs.night.outputs.head != '') && (github.event_name != 'push' || needs.stage.result != 'success' || (needs.stage.outputs.{part} != 'covered' && needs.stage.outputs.{part} != 'nothing')) }}}}"),
        "runs-on": "ubuntu-24.04",
        "timeout-minutes": 15,
        "env": {
            "BASE_SHA": "${{ github.event.pull_request.base.sha || github.event.before || inputs.BASE_SHA }}",
            "COMMAND": "${{ github.job }}"
        },
        "steps": [
            {
                "uses": CHECKOUT,
                "with": {
                    "ref": "${{ github.event.pull_request.head.sha || needs.night.outputs.head || github.sha }}",
                    "fetch-depth": 0,
                    "persist-credentials": false
                }
            },
            public_program(),
            {
                "name": "Install the pinned tools",
                "run": "\"$RUNNER_TEMP/hard-eng\" tools install"
            },
            fixture_packages(),
            {
                "name": "Fetch the fault list and release times that check needs",
                "run": "test \"$COMMAND\" != check || \"$RUNNER_TEMP/hard-eng\" packages refresh --base \"$BASE_SHA\""
            },
            {
                "name": "Run the command",
                "run": "PATH=\"$(dirname \"$(\"$RUNNER_TEMP/hard-eng\" tools path bun)\"):$PATH\" \"$RUNNER_TEMP/hard-eng\" \"$COMMAND\" --base \"$BASE_SHA\" --records \"$RUNNER_TEMP/records\""
            },
            {
                "name": "Keep the records",
                "if": "success()",
                "uses": UPLOAD,
                "with": {
                    "name": "records-${{ github.job }}-${{ github.run_attempt }}",
                    "path": "${{ runner.temp }}/records/**/*.json\n${{ runner.temp }}/records/**/lcov.info\n",
                    "if-no-files-found": "ignore",
                    "retention-days": 14
                }
            }
        ]
    })
}

/// Reads the few forms that the `if` lines of this workflow use, and refuses every other one.
struct Condition<'a> {
    rest: &'a str,
    facts: &'a BTreeMap<&'a str, &'a str>,
    cancelled: bool,
}

impl Condition<'_> {
    fn eat(&mut self, word: &str) -> bool {
        let Some(rest) = self.rest.trim_start().strip_prefix(word) else {
            return false;
        };
        self.rest = rest;
        true
    }

    fn either(&mut self) -> Result<bool, String> {
        let mut held = self.both()?;
        while self.eat("||") {
            held |= self.both()?;
        }
        Ok(held)
    }

    fn both(&mut self) -> Result<bool, String> {
        let mut held = self.one()?;
        while self.eat("&&") {
            held &= self.one()?;
        }
        Ok(held)
    }

    fn one(&mut self) -> Result<bool, String> {
        if self.eat("!cancelled()") {
            return Ok(!self.cancelled);
        }
        if self.eat("(") {
            let held = self.either()?;
            return if self.eat(")") {
                Ok(held)
            } else {
                Err(format!("no end at {}", self.rest))
            };
        }
        let left = self.text()?;
        let equal = if self.eat("==") {
            true
        } else if self.eat("!=") {
            false
        } else {
            return Err(format!("no compare at {}", self.rest));
        };
        let right = self.text()?;
        Ok(left.eq_ignore_ascii_case(&right) == equal)
    }

    fn text(&mut self) -> Result<String, String> {
        if self.eat("'") {
            let (text, rest) = self.rest.split_once('\'').ok_or("an open quote")?;
            self.rest = rest;
            return Ok(text.to_owned());
        }
        let from = self.rest.trim_start();
        let rest = from.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || "._".contains(c));
        let name = from.strip_suffix(rest).unwrap_or_default();
        self.rest = rest;
        let fact = self.facts.get(name);
        fact.map(|text| (*text).to_owned())
            .ok_or_else(|| format!("unknown fact {name:?}"))
    }
}

fn starts(
    condition: &Value,
    facts: &BTreeMap<&str, &str>,
    cancelled: bool,
) -> Result<bool, Box<dyn Error>> {
    let text = condition.as_str().ok_or("no if line")?;
    let inner = text
        .strip_prefix("${{")
        .and_then(|text| text.strip_suffix("}}"));
    let mut condition = Condition {
        rest: inner.unwrap_or(text),
        facts,
        cancelled,
    };
    let held = condition.either()?;
    if condition.rest.trim().is_empty() {
        Ok(held)
    } else {
        Err(format!("unread: {}", condition.rest).into())
    }
}

#[test]
fn a_project_job_is_left_out_only_on_a_base_push_whose_stage_job_passed_and_said_covered_or_nothing()
-> Result<(), Box<dyn Error>> {
    let file = workflow()?;
    let jobs = &file["jobs"];
    let bases = ["refs/heads/main", "refs/heads/rebuild/from-scratch"];
    for (part, other) in [("check", "verify"), ("verify", "check")] {
        let mut left_out = Vec::new();
        let mut rows = 0;
        for event in ["pull_request", "push", "workflow_dispatch", "schedule"] {
            for branch in [bases[0], bases[1], "refs/heads/other", "refs/pull/7/merge"] {
                for result in ["success", "failure", "cancelled", "skipped", ""] {
                    for own in [
                        "covered",
                        "nothing",
                        "run",
                        "",
                        "covered run",
                        "nothing run",
                        "true",
                    ] {
                        for others in ["covered", "run"] {
                            let night = if event == "schedule" { B40 } else { "" };
                            let mut facts = BTreeMap::from([
                                ("github.event_name", event),
                                ("github.ref", branch),
                                ("needs.night.outputs.head", night),
                            ]);
                            let stage = starts(&jobs["stage"]["if"], &facts, false)?;
                            let (result, own, others) = if stage {
                                (result, own, others)
                            } else {
                                ("skipped", "", "")
                            };
                            let outputs =
                                [part, other].map(|name| format!("needs.stage.outputs.{name}"));
                            facts.insert("needs.stage.result", result);
                            facts.insert(&outputs[0], own);
                            facts.insert(&outputs[1], others);
                            rows += 1;
                            if !starts(&jobs[part]["if"], &facts, false)? {
                                left_out.push([event, branch, result, own, others]);
                            }
                            assert!(!starts(&jobs[part]["if"], &facts, true)?, "{facts:?}");
                        }
                    }
                }
            }
        }
        assert_eq!(rows, 1120);
        let words = [
            ["covered", "covered"],
            ["covered", "run"],
            ["nothing", "covered"],
            ["nothing", "run"],
        ];
        let wanted: Vec<_> = bases
            .iter()
            .flat_map(|base| words.map(|[own, others]| ["push", base, "success", own, others]))
            .collect();
        assert_eq!(left_out, wanted, "{part}");
        let names = [part, other].map(|name| format!("needs.stage.outputs.{name}"));
        let quiet_night = BTreeMap::from([
            ("github.event_name", "schedule"),
            ("github.ref", bases[0]),
            ("needs.night.outputs.head", ""),
            ("needs.stage.result", "skipped"),
            (names[0].as_str(), ""),
            (names[1].as_str(), ""),
        ]);
        assert!(!starts(&jobs[part]["if"], &quiet_night, false)?, "{part}");
    }
    Ok(())
}

#[test]
fn on_a_push_the_stage_job_and_the_project_jobs_compare_with_the_same_commit()
-> Result<(), Box<dyn Error>> {
    let file = workflow()?;
    let facts = BTreeMap::from([
        ("github.event.pull_request.base.sha", ""),
        ("github.event.before", B40),
        ("inputs.BASE_SHA", ""),
    ]);
    let read = |text: &Value| filled(text.as_str().ok_or("no base")?, &facts);
    let stage = file["jobs"]["stage"]["steps"]
        .as_array()
        .ok_or("no stage steps")?
        .iter()
        .find(|step| step["id"] == "stage")
        .ok_or("no stage step")?;
    assert_eq!(read(&stage["env"]["BEFORE"])?, B40);
    for part in ["check", "verify"] {
        assert_eq!(read(&file["jobs"][part]["env"]["BASE_SHA"])?, B40, "{part}");
    }
    Ok(())
}

#[test]
fn the_reader_of_the_if_lines_refuses_a_form_that_it_does_not_know() {
    let facts = BTreeMap::from([("github.ref", "a")]);
    for text in [
        "success()",
        "github.ref",
        "github.head_ref == 'a'",
        "(github.ref == 'a'",
        "github.ref == 'a",
        "github.ref == 'a' github.ref",
        "",
    ] {
        assert!(starts(&json!(text), &facts, false).is_err(), "{text}");
    }
}

#[test]
fn the_outputs_of_the_stage_job_are_the_two_words_that_the_stage_step_writes()
-> Result<(), Box<dyn Error>> {
    let file = workflow()?;
    let stage = &file["jobs"]["stage"];
    let step = stage["steps"]
        .as_array()
        .ok_or("no stage steps")?
        .iter()
        .find(|step| step["run"] == json!(STAGE_LINE))
        .ok_or("no stage line")?;
    let id = step["id"].as_str().ok_or("the stage step has no id")?;
    let parts = Parts::default().to_string();
    let words: Vec<&str> = parts
        .split(", ")
        .filter_map(|part| part.split(' ').next())
        .collect();
    let wanted: BTreeMap<&str, String> = words
        .iter()
        .map(|part| (*part, format!("${{{{ steps.{id}.outputs.{part} }}}}")))
        .collect();
    assert_eq!(stage["outputs"], json!(wanted));
    assert_eq!(stage["continue-on-error"], Value::Null);
    Ok(())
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
fn the_stage_job_runs_only_on_a_base_push_with_read_rights_a_time_limit_and_two_outputs()
-> Result<(), Box<dyn Error>> {
    assert_eq!(
        workflow()?["jobs"]["stage"],
        json!({
            "if": "github.event_name == 'push' && (github.ref == 'refs/heads/main' || github.ref == 'refs/heads/rebuild/from-scratch')",
            "runs-on": "ubuntu-24.04",
            "timeout-minutes": 12,
            "outputs": {
                "check": "${{ steps.stage.outputs.check }}",
                "verify": "${{ steps.stage.outputs.verify }}"
            },
            "permissions": {"contents": "read", "actions": "read", "pull-requests": "read"},
            "steps": [
                {
                    "uses": CHECKOUT,
                    "timeout-minutes": 1,
                    "with": {"fetch-depth": 0, "persist-credentials": false}
                },
                public_program(),
                {
                    "name": "Install the pinned tools",
                    "timeout-minutes": 2,
                    "run": "\"$RUNNER_TEMP/hard-eng\" tools install bun"
                },
                fixture_packages(),
                {
                    "name": "Say which part is covered",
                    "id": "stage",
                    "timeout-minutes": 5,
                    "env": {
                        "BEFORE": "${{ github.event.before }}",
                        "GITHUB_TOKEN": "${{ github.token }}"
                    },
                    "run": STAGE_LINE
                },
                {
                    "uses": UPLOAD,
                    "if": "${{ !cancelled() }}",
                    "timeout-minutes": 1,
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
fn each_stage_step_has_its_own_time_limit_and_the_step_limits_sum_strictly_under_the_job_limit()
-> Result<(), Box<dyn Error>> {
    let file = workflow()?;
    let job = &file["jobs"]["stage"];
    let limits: Vec<Option<u64>> = job["steps"]
        .as_array()
        .ok_or("no stage steps")?
        .iter()
        .map(|step| step["timeout-minutes"].as_u64())
        .collect();
    assert_eq!(limits, [1, 1, 2, 1, 5, 1].map(Some));
    let sum: u64 = limits.iter().flatten().sum();
    let job_limit = job["timeout-minutes"].as_u64().ok_or("no job limit")?;
    assert_eq!(job_limit, 12);
    assert!(
        sum < job_limit,
        "the step limits sum to {sum}, which is not strictly under the job limit {job_limit}"
    );
    Ok(())
}

#[test]
fn the_stage_words_of_the_workflow_pass_the_flag_reader() -> Result<(), Box<dyn Error>> {
    let file = workflow()?;
    let line = file["jobs"]["stage"]["steps"]
        .as_array()
        .ok_or("no stage steps")?
        .iter()
        .filter_map(|step| step["run"].as_str())
        .find(|line| line.contains("hard-eng\" stage "))
        .ok_or("no stage line")?
        .replace("$GITHUB_REF_NAME", "main");
    let words: Vec<&str> = line.split(' ').map(|word| word.trim_matches('"')).collect();
    let start = words
        .iter()
        .position(|word| *word == "stage")
        .ok_or("no stage word")?;
    let flags: Vec<&str> = words.into_iter().skip(start + 1).collect();
    let connect = || Err::<Host, String>("no host".into());
    assert_eq!(
        run(
            &flags,
            &|_| None,
            &|_| None,
            &any_output,
            &connect,
            no_owner()
        ),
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
    use std::os::unix::process::CommandExt;
    let dir = scratch::scratch("stage-run-usage")?;
    let output = dir.join("output");
    let out = hard_eng::work::tool_command(Path::new(env!("CARGO_BIN_EXE_hard-eng")), &dir)
        .arg0("hard-eng")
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

fn stage_binary(
    repo: &Repo,
    world: World,
    dir: &Path,
    keep: &str,
) -> Result<(Option<i32>, String, String), Box<dyn Error>> {
    let program = hard_eng::work::tool_command(Path::new(env!("CARGO_BIN_EXE_hard-eng")), dir);
    stage_program(program, repo, &repo.root.join("proj"), world, dir, keep)
}

fn output_of(dir: &Path, keep: &str) -> PathBuf {
    dir.join(format!("{keep}.output"))
}

fn stage_program(
    mut command: std::process::Command,
    repo: &Repo,
    project: &Path,
    world: World,
    dir: &Path,
    keep: &str,
) -> Result<(Option<i32>, String, String), Box<dyn Error>> {
    let fake = serve_world(world)?;
    let event = dir.join("event.json");
    std::fs::write(
        &event,
        json!({"before": repo.before, "after": repo.pushed}).to_string(),
    )?;
    command
        .current_dir(&repo.root)
        .args(["stage", "--root"])
        .arg(project.strip_prefix(&repo.root).unwrap_or(project))
        .args(["--base", &repo.before, "--base-branch", BRANCH, "--keep"])
        .arg(dir.join(keep))
        .env("GITHUB_EVENT_PATH", &event)
        .env("GITHUB_OUTPUT", output_of(dir, keep))
        .env("XDG_DATA_HOME", dir.join("data"));
    for (name, value) in [
        ("GITHUB_ACTIONS", "true".to_owned()),
        ("GITHUB_EVENT_NAME", "push".to_owned()),
        ("GITHUB_REF", format!("refs/heads/{BRANCH}")),
        ("GITHUB_REPOSITORY", REPO.to_owned()),
        ("GITHUB_RUN_ID", "300".to_owned()),
        ("GITHUB_SHA", repo.pushed.clone()),
        ("GITHUB_API_URL", fake.address()),
        ("GITHUB_TOKEN", TOKEN.to_owned()),
    ] {
        command.env(name, value);
    }
    let out = command.output()?;
    Ok((
        out.status.code(),
        String::from_utf8(out.stdout)?,
        String::from_utf8(out.stderr)?,
    ))
}

#[test]
fn a_push_through_the_binary_keeps_one_row_for_each_call_and_stops_at_the_byte_cap()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-binary-push")?;
    let (head, before, tree, pushed) = (&repo.head, &repo.before, &repo.tree, &repo.pushed);
    let dir = scratch::scratch("stage-run-binary-push-files")?;
    let (code, out, err) = stage_binary(&repo, whole_world(&repo)?, &dir, "keep")?;
    assert_eq!((code, err.as_str()), (Some(0), ""));
    let want = [
        "stage: base-push".to_owned(),
        "pushed commits: 1, the first parent below them is before: yes".to_owned(),
        format!("pushed tree: {tree}"),
        "requests of the pushed commit: 1".to_owned(),
        format!("request 7: head {head}, merged yes, base branch asked, base {before}, head repository 1, base repository 1"),
        format!("candidate: {head}"),
        "compare of before and the request head: status ahead, merge base is before: yes".to_owned(),
        "runs of the request head: 1".to_owned(),
        "run 200 attempt 1: completed success, requests listed 0, tree equal, tree in local store yes".to_owned(),
        "jobs of run 200 attempt 1: 0".to_owned(),
        "archives of run 200: 3".to_owned(),
        "archive check attempt 1: read, 2 files, 1 records".to_owned(),
        "archive verify attempt 1: expired".to_owned(),
        "jobs: 2".to_owned(),
        "job switch-offs-added: run no-prior".to_owned(),
        "job secrets: run no-prior".to_owned(),
        "key switch-offs-added: no record, the job of a request run is not read".to_owned(),
        "key secrets: no record, the job of a request run is not read".to_owned(),
        format!("gap {head} switch-offs-added jobs.jobs[].name"),
        format!("gap {head} secrets jobs.jobs[].name"),
        format!("proof: check is not covered, {PROOF}"),
        "kept: 7 replies, 0 not kept".to_owned(),
        "parts: check run, verify run".to_owned(),
    ];
    assert_eq!(out, format!("{}\n", want.join("\n")));
    let zip = "/repos/owner/name/actions/artifacts/11/zip";
    assert_eq!(
        std::fs::read_to_string(dir.join("keep/index.tsv"))?,
        [
            format!("0001\t/repos/owner/name/commits/{pushed}/pulls?per_page=100\t200\tnext no\t0001.body"),
            format!("0002\t/repos/owner/name/compare/{before}...{head}?per_page=1\t200\tnext no\t0002.body"),
            format!("0003\t/repos/owner/name/actions/runs?head_sha={head}&event=pull_request&per_page=100\t200\tnext no\t0003.body"),
            "0004\t/repos/owner/name/actions/runs/200/attempts/1/jobs?per_page=100\t200\tnext no\t0004.body".to_owned(),
            "0005\t/repos/owner/name/actions/runs/200/artifacts?per_page=100\t200\tnext no\t0005.body".to_owned(),
            format!("0006\t{zip}\t302\tnext no\t-"),
            format!("0007\tsigned:{zip}\t200\t-\t0007.body"),
            String::new(),
        ]
        .join("\n")
    );
    assert_eq!(std::fs::read(dir.join("keep/0007.body"))?, archive(&repo)?);
    for entry in std::fs::read_dir(dir.join("keep"))? {
        let bytes = std::fs::read(entry?.path())?;
        let holds = |part: &[u8]| bytes.windows(part.len()).any(|window| window == part);
        assert!(!holds(TOKEN.as_bytes()) && !holds(b"/blob/"));
    }

    let mut large = whole_world(&repo)?;
    large.pulls = Some(Value::String("a".repeat(64 * 1024 * 1024)));
    let (code, out, err) = stage_binary(&repo, large, &dir, "keep-large")?;
    assert_eq!((code, err.as_str()), (Some(0), ""));
    let want = [
        "stage: base-push".to_owned(),
        "pushed commits: 1, the first parent below them is before: yes".to_owned(),
        format!("pushed tree: {tree}"),
        format!(
            "requests of the pushed commit: not read, GET /repos/owner/name/commits/{pushed}/pulls?per_page=100: no whole answer was read (over-cap)."
        ),
        "jobs: 2".to_owned(),
        "job switch-offs-added: run no-prior".to_owned(),
        "job secrets: run no-prior".to_owned(),
        "key switch-offs-added: no record, the job of a request run is not read".to_owned(),
        "key secrets: no record, the job of a request run is not read".to_owned(),
        "stage: refused, byte-limit".to_owned(),
        "kept: 1 replies, 0 not kept".to_owned(),
        "parts: check run, verify run".to_owned(),
    ];
    assert_eq!(out, format!("{}\n", want.join("\n")));
    assert_eq!(
        std::fs::read_to_string(dir.join("keep-large/index.tsv"))?,
        format!("0001\t/repos/owner/name/commits/{pushed}/pulls?per_page=100\tover-cap\t-\t-\n")
    );
    Ok(())
}

#[test]
fn the_program_prints_an_equal_key_for_each_job_of_a_real_request_run_and_none_with_a_build_folder_in_the_checkout()
-> Result<(), Box<dyn Error>> {
    let Request {
        repo,
        project,
        world,
    } = request_run(Way::One, "stage-run-key-program")?;
    let dir = scratch::scratch("stage-run-key-program-files")?;
    let printed = |keep: &str| -> Result<Vec<String>, Box<dyn Error>> {
        let program = command::program()?;
        let (code, out, err) = stage_program(program, &repo, &project, world.clone(), &dir, keep)?;
        assert_eq!(code, Some(0), "{err}");
        Ok(out
            .lines()
            .filter(|line| line.starts_with("job ") || line.starts_with("key "))
            .map(str::to_owned)
            .collect())
    };
    let said = |verdict: &str, word: &str| {
        let verdicts = PROJECT_JOBS.map(|job| format!("job {job}: {verdict}"));
        let keys = PROJECT_JOBS.map(|job| format!("key {job}: key equal: {word}"));
        [verdicts, keys].concat()
    };
    assert_eq!(
        printed("first")?,
        said("covered by run 200 attempt 1", "yes")
    );
    std::fs::create_dir_all(repo.root.join("target/debug"))?;
    std::fs::write(repo.root.join("target/debug/program"), "built")?;
    assert_eq!(
        printed("second")?,
        said("run other-inputs", "no, other inputs")
    );
    let written = |keep: &str| std::fs::read_to_string(output_of(&dir, keep));
    assert_eq!(
        written("first")?,
        "check=run\nverify=run\ncheck=covered\nverify=covered\n"
    );
    assert_eq!(written("second")?, "check=run\nverify=run\n");
    Ok(())
}

fn all_jobs_world(repo: &Repo, left_out: &[&str]) -> Result<World, Box<dyn Error>> {
    let mut world = covering_world(repo, &repo.head, &RECORDS_PATHS)?;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for job in PROJECT_JOBS.iter().filter(|job| !left_out.contains(job)) {
        writer.start_file(
            format!("{}/{job}.json", repo.tree),
            zip::write::SimpleFileOptions::default(),
        )?;
        let record = earlier_record(repo, job, &RECORDS_PATHS)?;
        writer.write_all(record.to_json()?.as_bytes())?;
    }
    world.blob = Some(writer.finish()?.into_inner());
    Ok(world)
}

fn lines_with(lines: &[String], start: &str) -> Vec<String> {
    let found = lines.iter().filter(|line| line.starts_with(start));
    found.cloned().collect()
}

const PROOF: &str = "though the merged request was up to date, changed the project and passed";

#[test]
fn a_part_with_jobs_is_covered_only_when_each_is_and_a_part_with_none_says_nothing()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-parts")?;
    let (check, verify) = PROJECT_JOBS.split_at(8);
    let whole = || all_jobs_world(&repo, &[]);
    let mut rows: Vec<PartRow> = vec![
        (
            "every job is covered".into(),
            whole()?,
            Some(PROJECT_JOBS.to_vec()),
            Some(&repo.before),
            "check covered, verify covered",
        ),
        (
            "the list of verify is empty".into(),
            whole()?,
            Some(check.to_vec()),
            Some(&repo.before),
            "check covered, verify nothing",
        ),
        (
            "the list of check is empty".into(),
            whole()?,
            Some(verify.to_vec()),
            Some(&repo.before),
            "check nothing, verify covered",
        ),
        (
            "both lists are empty".into(),
            whole()?,
            Some(Vec::new()),
            Some(&repo.before),
            "check nothing, verify nothing",
        ),
        (
            "the list is not read".into(),
            whole()?,
            None,
            Some(&repo.before),
            "check run, verify run",
        ),
        (
            "a listed name has no host job".into(),
            whole()?,
            Some(vec!["js-lint", "gate"]),
            Some(&repo.before),
            "check run, verify run",
        ),
        (
            "a new branch".into(),
            whole()?,
            Some(PROJECT_JOBS.to_vec()),
            None,
            "check run, verify run",
        ),
        (
            "a new branch with empty lists".into(),
            whole()?,
            Some(Vec::new()),
            None,
            "check run, verify run",
        ),
    ];
    for job in PROJECT_JOBS {
        rows.push((
            format!("{job} has no record"),
            all_jobs_world(&repo, &[job])?,
            Some(PROJECT_JOBS.to_vec()),
            Some(&repo.before),
            if check.contains(&job) {
                "check run, verify covered"
            } else {
                "check covered, verify run"
            },
        ));
    }
    let mut late = whole()?;
    if let Some(compare) = late.compare.as_mut() {
        compare["behind_by"] = json!(1);
    }
    rows.push((
        "the request head was behind".into(),
        late,
        Some(PROJECT_JOBS.to_vec()),
        Some(&repo.before),
        "check run, verify run",
    ));
    let mut slow = whole()?;
    slow.limits = Limits::new(Duration::from_secs(60), 8, 64 * 1024 * 1024);
    rows.push((
        "a limit of the host stopped the step".into(),
        slow,
        Some(PROJECT_JOBS.to_vec()),
        Some(&repo.before),
        "check run, verify run",
    ));
    let mut wrong = Vec::new();
    for (case, world, listed, before, want) in rows {
        let push = push_of(&repo, &repo.pushed, before)?;
        let (lines, _, parts) = told_in(&repo, world, &push, listed, &repo.root)?;
        if parts.to_string() != want {
            wrong.push(format!("{case}: got {parts}, want {want}: {lines:#?}"));
        }
    }
    let push = push_of(&repo, &repo.forced, Some(&repo.before))?;
    let (_, _, parts) = told_in(
        &repo,
        whole()?,
        &push,
        Some(PROJECT_JOBS.to_vec()),
        &repo.root,
    )?;
    assert_eq!(parts, Parts::default(), "a forced push");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn a_release_merge_is_covered_by_its_request_when_the_last_release_brought_no_change_of_its_own()
-> Result<(), Box<dyn Error>> {
    let name = "stage-run-release";
    let Request {
        repo,
        project,
        world,
    } = request_run(Way::Release, name)?;
    let dir = scratch::scratch("stage-run-release-files")?;
    let program = command::program()?;
    let (code, out, err) = stage_program(program, &repo, &project, world, &dir, "keep")?;
    assert_eq!(code, Some(0), "{err}");
    assert!(
        out.ends_with("parts: check covered, verify covered\n"),
        "{out}"
    );
    Ok(())
}

#[test]
fn a_text_that_a_later_commit_replaced_keeps_the_base_push_covered_only_when_the_request_had_it()
-> Result<(), Box<dyn Error>> {
    for (way, name, check) in [
        (Way::TwoSquashed, "squashed", "covered"),
        (Way::TwoRebased, "rebased", "covered"),
        (Way::TwoMerged, "merged", "covered"),
        (Way::OtherFirstText, "other", "run"),
    ] {
        let name = format!("stage-run-two-{name}");
        let Request {
            repo,
            project,
            world,
        } = request_run(way, &name)?;
        let dir = scratch::scratch(&format!("{name}-files"))?;
        let program = command::program()?;
        let (code, out, err) = stage_program(program, &repo, &project, world, &dir, "keep")?;
        assert_eq!(code, Some(0), "{name}: {err}");
        let end = format!("parts: check {check}, verify covered\n");
        assert!(out.ends_with(&end), "{name}: {out}");
    }
    Ok(())
}

#[test]
fn a_release_merge_runs_every_job_when_the_last_release_brought_a_change_of_its_own()
-> Result<(), Box<dyn Error>> {
    let first = repo("stage-run-release-fix")?;
    let root = &first.root;
    git(root, &["checkout", "-q", "--detach", &first.before])?;
    let fix = commit(root, &[("proj/fix.txt", "fix\n")], "fix")?;
    git(root, &["checkout", "-q", BRANCH])?;
    let before = release(root, &fix, None, &first.before)?;
    let pushed = release(root, &first.head, Some(&before), &first.head)?;
    let shared = first.before.clone();
    let repo = Repo {
        before,
        pushed,
        ..first
    };
    let mut world = all_jobs_world(&repo, &[])?;
    world.compare = Some(lacking(&repo.before, &shared));
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let listed = Some(PROJECT_JOBS.to_vec());
    let (lines, _, parts) = told_in(&repo, world, &push, listed, &repo.root)?;
    assert_eq!(parts, Parts::default(), "{lines:#?}");
    Ok(())
}

#[test]
fn an_uncovered_part_after_a_fresh_passed_request_that_changed_the_project_prints_its_proof_line()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-proof")?;
    let push = push_of(&repo, &repo.pushed, Some(&repo.before))?;
    let said = |part: &str| format!("proof: {part} is not covered, {PROOF}");
    let lacking = || all_jobs_world(&repo, &["js-lint", "js-test"]);
    let edited = |edit: fn(&mut World)| -> Result<World, Box<dyn Error>> {
        let mut world = lacking()?;
        edit(&mut world);
        Ok(world)
    };
    let all = || Some(PROJECT_JOBS.to_vec());
    let rows = [
        ("covered", all_jobs_world(&repo, &[])?, all(), vec![]),
        (
            "both parts run",
            lacking()?,
            all(),
            vec![said("check"), said("verify")],
        ),
        (
            "one part has no job",
            lacking()?,
            Some(vec!["js-lint"]),
            vec![said("check")],
        ),
        (
            "the project did not change",
            lacking()?,
            Some(Vec::new()),
            vec![],
        ),
        ("the list is not read", lacking()?, None, vec![]),
        (
            "the request failed",
            edited(|world| {
                if let Some(runs) = world.runs.as_mut() {
                    runs["workflow_runs"][0]["conclusion"] = json!("failure");
                }
            })?,
            all(),
            vec![],
        ),
        (
            "the request was behind",
            edited(|world| {
                if let Some(compare) = world.compare.as_mut() {
                    compare["behind_by"] = json!(1);
                }
            })?,
            all(),
            vec![],
        ),
        (
            "the request started from another commit",
            edited(|world| {
                if let Some(compare) = world.compare.as_mut() {
                    compare["merge_base_commit"]["sha"] = json!(A40);
                }
            })?,
            all(),
            vec![],
        ),
        (
            "no request is merged",
            edited(|world| world.pulls = Some(json!([])))?,
            all(),
            vec![],
        ),
    ];
    let mut wrong = Vec::new();
    for (case, world, listed, want) in rows {
        let (lines, _) = reported_in(&repo, world, &push, listed, &repo.root)?;
        if lines_with(&lines, "proof: ") != want {
            wrong.push(format!("{case}: got {lines:#?}, want {want:?}"));
        }
    }
    let forced = push_of(&repo, &repo.forced, Some(&repo.before))?;
    let (lines, _) = reported_in(&repo, lacking()?, &forced, all(), &repo.root)?;
    assert_eq!(lines_with(&lines, "proof: "), Vec::<String>::new());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn the_step_output_says_run_for_both_parts_before_the_host_is_asked() -> Result<(), Box<dyn Error>>
{
    let repo = repo("stage-run-output")?;
    let root = repo.root.to_str().ok_or("scratch path")?;
    let set = |vars: &mut Vars, name: &'static str, value: &str| {
        vars.insert(name, value.to_owned());
    };
    let plain = push_vars(&repo.pushed);
    let mut outside = plain.clone();
    outside.remove("GITHUB_ACTIONS");
    let mut request = plain.clone();
    set(&mut request, "GITHUB_EVENT_NAME", "pull_request");
    let mut other = plain.clone();
    set(&mut other, "GITHUB_REF", "refs/heads/other");
    let mut nameless = plain.clone();
    nameless.remove("GITHUB_OUTPUT");
    let file = ends(&repo.before, &repo.pushed);
    let words = [
        "--root",
        root,
        "--base",
        &repo.before,
        "--base-branch",
        BRANCH,
    ];
    let first = "write /output check=run\nverify=run\n";
    let unwritten = "stage: the step output is not written";
    for (case, vars, writes, steps, printed) in [
        ("a push", &plain, true, vec![first, "connect"], false),
        (
            "a push, not written",
            &plain,
            false,
            vec![first, "connect"],
            true,
        ),
        ("a request", &request, true, vec![first], false),
        ("another branch", &other, true, vec![first], false),
        ("not in Actions", &outside, true, vec![], false),
        ("no output file", &nameless, true, vec!["connect"], true),
    ] {
        let seen = std::cell::RefCell::new(Vec::new());
        let append = |path: &Path, text: &str| {
            seen.borrow_mut()
                .push(format!("write {} {text}", hard_eng::git::shown(path)));
            writes
        };
        let connect = || {
            seen.borrow_mut().push("connect".to_owned());
            Err::<Host, String>("no host".into())
        };
        let get = |name: &str| vars.get(name).cloned();
        let read = |path: &Path| file.clone().filter(|_| path == Path::new(EVENT_FILE));
        let (lines, code) = run(&words, &get, &read, &append, &connect, no_owner());
        assert_eq!(code, 0, "{case}");
        assert_eq!(*seen.borrow(), steps, "{case}");
        assert_eq!(
            lines.iter().any(|line| line == unwritten),
            printed,
            "{case}: {lines:?}"
        );
        assert_eq!(
            lines.last().map(String::as_str),
            Some("parts: check run, verify run"),
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn a_part_whose_covered_output_is_not_written_is_printed_as_run() -> Result<(), Box<dyn Error>> {
    let Request {
        repo,
        project,
        world,
    } = request_run(Way::One, "stage-run-output-lost")?;
    let fake = serve_world(world)?;
    let mut vars = push_vars(&repo.pushed);
    vars.insert("GITHUB_REPOSITORY", REPO.to_owned());
    let file = ends(&repo.before, &repo.pushed);
    let get = |name: &str| vars.get(name).cloned();
    let read = |path: &Path| file.clone().filter(|_| path == Path::new(EVENT_FILE));
    let connect = || Ok(Host::new(fake.address(), true, TOKEN.into()));
    let root = project.to_str().ok_or("scratch path")?;
    let words = [
        "--root",
        root,
        "--base",
        &repo.before,
        "--base-branch",
        BRANCH,
    ];
    let records = |part: &str| {
        let folder = scratch::path(&format!("stage-run-output-lost-{part}"));
        let keys = files_below(&folder)?
            .into_iter()
            .filter_map(|path| {
                let job = path
                    .file_name()?
                    .to_str()?
                    .strip_suffix(".json")?
                    .to_owned();
                let record = Record::from_json(&std::fs::read_to_string(&path).ok()?).ok()?;
                Some((job, Ok(record.inputs)))
            })
            .collect();
        Ok::<_, Box<dyn Error>>(Keys {
            tree: repo.tree.clone(),
            jobs: keys,
            refused: None,
        })
    };
    let (check, verify) = (records("check")?, records("verify")?);
    let owners = Owners {
        check: &|_, _| Ok(check.clone()),
        verify: &|_, _, _| Ok(verify.clone()),
    };
    for (lost, want) in [
        (
            "none",
            Parts {
                check: Answer::Covered,
                verify: Answer::Covered,
            },
        ),
        ("check=run\nverify=run\n", Parts::default()),
        (
            "check=covered\n",
            Parts {
                check: Answer::Run,
                verify: Answer::Covered,
            },
        ),
        (
            "verify=covered\n",
            Parts {
                check: Answer::Covered,
                verify: Answer::Run,
            },
        ),
    ] {
        let append = |_: &Path, text: &str| text != lost;
        let (lines, _) = run(&words, &get, &read, &append, &connect, owners);
        assert_eq!(
            lines.last(),
            Some(&format!("parts: {want}")),
            "{lost}: {lines:#?}"
        );
    }
    Ok(())
}

#[test]
fn one_gap_one_run_or_one_refusal_takes_its_part_and_a_gap_without_a_job_takes_both() {
    let covered = |job: &str| Verdict::Covered {
        job: job.to_owned(),
        run_id: "200".to_owned(),
        attempt: 1,
    };
    let gap = |job: Option<&str>| Gap {
        head: A40.to_owned(),
        job: job.map(str::to_owned),
        fact: "fact",
    };
    let names = ["js-lint", "js-test"];
    let both = || names.map(covered).to_vec();
    let run = |job: &str| Verdict::Run {
        job: job.to_owned(),
        why: Reason::NoRecord,
    };
    let rows = [
        ("whole", both(), vec![], (true, true)),
        ("a gap of a head", both(), vec![gap(None)], (false, false)),
        (
            "a gap of a check job",
            both(),
            vec![gap(Some("js-lint"))],
            (false, true),
        ),
        (
            "a gap of a verify job",
            both(),
            vec![gap(Some("js-test"))],
            (true, false),
        ),
        (
            "one runs",
            vec![covered("js-lint"), run("js-test")],
            vec![],
            (true, false),
        ),
        (
            "one has no verdict",
            vec![covered("js-lint")],
            vec![],
            (true, false),
        ),
    ];
    let word = |covered| {
        if covered {
            Answer::Covered
        } else {
            Answer::Run
        }
    };
    for (case, verdicts, gaps, (check, verify)) in rows {
        assert_eq!(
            Parts::of(&Listed::of(Some(names.to_vec())), true, &verdicts, &gaps),
            Parts {
                check: word(check),
                verify: word(verify)
            },
            "{case}"
        );
    }
}

#[test]
fn a_list_that_is_not_read_an_empty_list_and_a_list_with_jobs_are_three_states_of_each_part() {
    let covered = |job: &str| Verdict::Covered {
        job: job.to_owned(),
        run_id: "200".to_owned(),
        attempt: 1,
    };
    let all = [covered("js-lint"), covered("js-test")];
    let gap = Gap {
        head: A40.to_owned(),
        job: None,
        fact: "fact",
    };
    let (both, lint, test) = (["js-lint", "js-test"], ["js-lint"], ["js-test"]);
    let rows: [StateRow; 9] = [
        ("not read", None, true, "check run, verify run"),
        ("empty", Some(&[]), true, "check nothing, verify nothing"),
        (
            "empty, another work tree",
            Some(&[]),
            false,
            "check run, verify run",
        ),
        ("jobs", Some(&both), true, "check covered, verify covered"),
        (
            "no verify job",
            Some(&lint),
            true,
            "check covered, verify nothing",
        ),
        (
            "no verify job, another work tree",
            Some(&lint),
            false,
            "check covered, verify run",
        ),
        (
            "no check job",
            Some(&test),
            true,
            "check nothing, verify covered",
        ),
        (
            "a name with no host job",
            Some(&["js-lint", "gate"]),
            true,
            "check run, verify run",
        ),
        (
            "only a name with no host job",
            Some(&["gate"]),
            true,
            "check run, verify run",
        ),
    ];
    for (case, names, same_tree, want) in rows {
        let listed = Listed::of(names.map(<[_]>::to_vec));
        let parts = Parts::of(&listed, same_tree, &all, &[]);
        assert_eq!(parts.to_string(), want, "{case}");
        let parts = Parts::of(&listed, same_tree, &all, std::slice::from_ref(&gap));
        assert_eq!(
            parts.to_string(),
            want.replace("covered", "run"),
            "{case}, with a gap"
        );
        assert_eq!(
            Parts::of(&listed, same_tree, &[], &[]).to_string(),
            want.replace("covered", "run"),
            "{case}, with no verdict"
        );
    }
}

/// A pushed commit whose work tree is checked out, and what the stage program and the two real commands say about it.
struct Pushed {
    repo: Repo,
    project: PathBuf,
    dir: PathBuf,
}

impl Pushed {
    fn new(name: &str, project: &Path, files: &[(&str, &str)]) -> Result<Pushed, Box<dyn Error>> {
        let root = scratch::scratch(name)?;
        copy_tree(project, &root.join("ws"))?;
        git(&root, &["init", "-q", "-b", BRANCH])?;
        git(&root, &["add", "ws"])?;
        let before = commit(
            &root,
            &[
                (".github/workflows/ci.yml", "name: ci\n"),
                ("tools.lock.json", "{}\n"),
            ],
            "before",
        )?;
        let head = commit(&root, files, "head")?;
        let tree = git(&root, &["rev-parse", &format!("{head}^{{tree}}")])?;
        Ok(Pushed {
            project: root.join("ws"),
            dir: scratch::scratch(&format!("{name}-files"))?,
            repo: Repo {
                root,
                before,
                pushed: head.clone(),
                forced: String::new(),
                head,
                tree,
            },
        })
    }

    fn says(&self, keep: &str) -> Result<(String, String), Box<dyn Error>> {
        let mut world = covering_world(&self.repo, &self.repo.head, &[])?;
        world.pulls = Some(json!([]));
        let program = command::program()?;
        let (code, out, err) =
            stage_program(program, &self.repo, &self.project, world, &self.dir, keep)?;
        assert_eq!(code, Some(0), "{err}");
        Ok((out, std::fs::read_to_string(output_of(&self.dir, keep))?))
    }

    fn command(&self, part: &str) -> Result<(bool, String), Box<dyn Error>> {
        let records = self.dir.join(format!("records-{part}"));
        let out = command::program()?
            .args([part, "--base", &self.repo.before, "--root"])
            .arg(&self.project)
            .arg("--records")
            .arg(&records)
            .output()?;
        let said = [out.stdout, out.stderr].concat();
        Ok((out.status.success(), String::from_utf8(said)?))
    }
}

#[test]
fn a_part_that_says_nothing_is_one_whose_real_command_passes_with_no_job()
-> Result<(), Box<dyn Error>> {
    let app = scratch::scratch("stage-run-nothing-app-files")?;
    std::fs::write(app.join("pubspec.yaml"), "name: app\n")?;
    let packages = Path::new(FIXTURE);
    let untested = scratch::scratch("stage-run-nothing-untested")?;
    copy_tree(packages, &untested)?;
    for test in ["counter", "words"] {
        std::fs::remove_file(untested.join(format!("packages/app-two/src/{test}.test.ts")))?;
    }
    let bare = scratch::scratch("stage-run-nothing-bare")?;
    copy_tree(&untested, &bare)?;
    std::fs::remove_dir_all(bare.join("node_modules"))?;
    let none = "pass, no file changed";
    let rows = [
        (
            "stage-run-nothing-not-installed",
            bare.as_path(),
            ("ws/packages/app-two/notes.md", "new\n"),
            "",
            vec![],
        ),
        (
            "stage-run-nothing-outside",
            packages,
            ("notes.md", "new\n"),
            "check=nothing\nverify=nothing\n",
            vec![("check", none), ("verify", none)],
        ),
        (
            "stage-run-nothing-verify",
            untested.as_path(),
            ("ws/packages/app-two/notes.md", "new\n"),
            "verify=nothing\n",
            vec![("verify", "(2 jobs, 0 test files, 1 packages)")],
        ),
        (
            "stage-run-nothing-app",
            app.as_path(),
            ("notes.md", "new\n"),
            "check=nothing\n",
            vec![("check", none), ("verify", none)],
        ),
    ];
    for (name, project, file, want, commands) in rows {
        let pushed = Pushed::new(name, project, &[file])?;
        let (out, written) = pushed.says("keep")?;
        assert_eq!(written, format!("check=run\nverify=run\n{want}"), "{out}");
        for part in ["check", "verify"] {
            let (passed, said) = pushed.command(part)?;
            let wanted = commands.iter().find(|(named, _)| *named == part);
            if let Some((_, words)) = wanted {
                assert!(passed && said.contains(words), "{name}, {part}: {said}");
            } else if project == bare {
                assert!(!passed, "{name}, {part}: {said}");
            }
        }
    }
    Ok(())
}

#[test]
fn an_empty_list_of_another_work_tree_or_another_base_does_not_say_nothing()
-> Result<(), Box<dyn Error>> {
    let mut pushed = Pushed::new(
        "stage-run-nothing-tree",
        Path::new(FIXTURE),
        &[("notes.md", "new\n")],
    )?;
    let run = "check=run\nverify=run\n";
    let nothing = format!("{run}check=nothing\nverify=nothing\n");
    assert_eq!(pushed.says("equal")?.1, nothing);
    std::fs::write(pushed.repo.root.join("notes.md"), "edited\n")?;
    let (out, written) = pushed.says("edited")?;
    assert_eq!(written, run, "{out}");
    let cause = "jobs: the work tree is not the pushed tree";
    assert!(out.lines().any(|line| line == cause), "{out}");
    std::fs::write(pushed.repo.root.join("notes.md"), "new\n")?;
    assert_eq!(pushed.says("back")?.1, nothing);

    let event = Path::new(EVENT_FILE);
    let file = ends(&pushed.repo.before, &pushed.repo.pushed);
    let vars = push_vars(&pushed.repo.pushed);
    let root = pushed.project.to_str().ok_or("scratch path")?;
    let (lines, _) = run_words(
        &[
            "--root",
            root,
            "--base",
            &pushed.repo.head,
            "--base-branch",
            BRANCH,
        ],
        &vars,
        &|path| file.clone().filter(|_| path == event),
    );
    assert_eq!(
        lines,
        [
            "stage: refused, --base is not valid",
            "parts: check run, verify run"
        ]
    );
    pushed.repo.before = A40.to_owned();
    let (out, written) = pushed.says("absent")?;
    assert_eq!(written, run, "{out}");
    Ok(())
}

fn run_words(
    words: &[&str],
    vars: &Vars,
    read: &dyn Fn(&Path) -> Option<Vec<u8>>,
) -> (Vec<String>, u8) {
    let get = |name: &str| vars.get(name).cloned();
    let connect = || Err::<Host, String>("no host".into());
    run(words, &get, read, &|_, _| true, &connect, no_owner())
}

#[test]
fn a_push_through_the_binary_reads_a_request_job_whose_cache_step_was_skipped_and_whose_record_stands_three_times()
-> Result<(), Box<dyn Error>> {
    let repo = repo("stage-run-binary-skipped")?;
    let dir = scratch::scratch("stage-run-binary-skipped-files")?;
    let jobs = ["switch-offs-added", "secrets"];
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for place in [
        String::new(),
        "whole/".to_owned(),
        format!("whole/pin/{}/", repo.before),
    ] {
        for job in jobs {
            writer.start_file(format!("{place}{}/{job}.json", repo.tree), options)?;
            writer.write_all(
                earlier_record(&repo, job, &RECORDS_PATHS)?
                    .to_json()?
                    .as_bytes(),
            )?;
        }
    }
    let job = |name: &str| {
        json!({
            "name": name, "run_id": 200, "head_sha": repo.head, "head_branch": "task",
            "run_attempt": 1, "status": "completed", "conclusion": "success",
            "steps": [
                {"name": "Run actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9", "status": "completed", "conclusion": "skipped", "number": 1},
                {"name": "Run the command", "status": "completed", "conclusion": "success", "number": 2}
            ]
        })
    };
    let mut world = whole_world(&repo)?;
    world.jobs = Some(json!({"total_count": 2, "jobs": [job("check"), job("verify")]}));
    let owner = json!({
        "id": 200, "head_sha": repo.head, "head_branch": "task",
        "repository_id": 1, "head_repository_id": 1
    });
    world.artifacts = Some(json!({"total_count": 2, "artifacts": [
        {"id": 11, "name": "records-check-1", "expired": false, "workflow_run": owner},
        {"id": 12, "name": "records-verify-1", "expired": true, "workflow_run": owner}
    ]}));
    world.blob = Some(writer.finish()?.into_inner());
    let (code, out, err) = stage_binary(&repo, world, &dir, "keep")?;
    assert_eq!((code, err.as_str()), (Some(0), ""));
    println!("{out}");
    let refused: Vec<&str> = out
        .lines()
        .filter(|line| {
            line.starts_with("gap ") || line.contains("no record") || line.contains("ambiguous")
        })
        .collect();
    assert_eq!(refused, Vec::<&str>::new(), "{out}");
    Ok(())
}
