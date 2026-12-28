mod scratch;

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

type Tested = Result<(), Box<dyn Error>>;

const REPO: &str = "owner/name";
const BRANCH: &str = "rebuild/from-scratch";
const PUSHED: &str = "1111111111111111111111111111111111111111";
const HEAD: &str = "2222222222222222222222222222222222222222";
const BEFORE: &str = "3333333333333333333333333333333333333333";
const TREE: &str = "4444444444444444444444444444444444444444";
const OTHER: &str = "5555555555555555555555555555555555555555";

const GH: &str = r#"#!/bin/sh
test "$1" = api || exit 9
name=$(printf '%s' "$2" | tr -c 'A-Za-z0-9' '_')
echo "$2" >> "$REPLIES/calls"
cat "$REPLIES/$name" || exit 1
"#;

struct World {
    dir: PathBuf,
    replies: Vec<(String, Value)>,
    caches: String,
}

fn at(path: &str) -> String {
    format!("repos/{REPO}/{path}")
}

fn pulls() -> String {
    at(&format!("commits/{PUSHED}/pulls?per_page=100"))
}

fn tree_of(commit: &str) -> String {
    at(&format!("git/commits/{commit}"))
}

fn compared() -> String {
    at(&format!("compare/{BEFORE}...{HEAD}?per_page=1"))
}

fn runs() -> String {
    at(&format!(
        "actions/workflows/ci.yml/runs?event=pull_request&head_sha={HEAD}&per_page=100"
    ))
}

fn artifacts() -> String {
    at(&format!(
        "actions/runs/7/artifacts?name=gate-tree-{TREE}-{BEFORE}&per_page=100"
    ))
}

fn caches(key: &str) -> String {
    at(&format!(
        "actions/caches?ref=refs/heads/{BRANCH}&key={key}&per_page=100"
    ))
}

fn run(id: u64, number: u64) -> Value {
    json!({
        "id": id, "run_number": number, "run_attempt": 1, "event": "pull_request",
        "status": "completed", "conclusion": "success", "head_sha": HEAD,
        "path": ".github/workflows/ci.yml", "head_repository": { "full_name": REPO },
    })
}

fn pull(number: u64) -> Value {
    json!({
        "number": number, "merged_at": "2026-01-02T03:04:05Z",
        "head": { "sha": HEAD, "repo": { "full_name": REPO } },
        "base": { "ref": BRANCH, "repo": { "full_name": REPO } },
    })
}

impl World {
    fn new(name: &str) -> Result<World, Box<dyn Error>> {
        let dir = scratch::scratch(name)?;
        let gh = dir.join("gh");
        fs::write(&gh, GH)?;
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755))?;
        let cache = |key: &str| json!({ "total_count": 1, "actions_caches": [{ "key": key }] });
        Ok(World {
            dir,
            caches: "lint-key tests-key".into(),
            replies: vec![
                (pulls(), json!([pull(3)])),
                (tree_of(PUSHED), json!({ "tree": { "sha": TREE } })),
                (tree_of(HEAD), json!({ "tree": { "sha": TREE } })),
                (
                    compared(),
                    json!({ "status": "ahead", "merge_base_commit": { "sha": BEFORE } }),
                ),
                (
                    runs(),
                    json!({ "total_count": 1, "workflow_runs": [run(7, 9)] }),
                ),
                (
                    artifacts(),
                    json!({ "total_count": 1, "artifacts": [{ "name": format!("gate-tree-{TREE}-{BEFORE}"), "expired": false }] }),
                ),
                (caches("lint-key"), cache("lint-key")),
                (caches("tests-key"), cache("tests-key")),
            ],
        })
    }

    fn put(&mut self, path: &str, value: Value) {
        for (named, reply) in &mut self.replies {
            if named == path {
                *reply = value.clone();
            }
        }
    }

    fn drop_reply(&mut self, path: &str) {
        self.replies.retain(|(named, _)| named != path);
    }

    fn proved(&self) -> Result<(bool, String), Box<dyn Error>> {
        let replies = self.dir.join("replies");
        if replies.exists() {
            fs::remove_dir_all(&replies)?;
        }
        fs::create_dir(&replies)?;
        for (path, value) in &self.replies {
            let name: String = path
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let text = match value {
                Value::String(raw) => raw.clone(),
                other => other.to_string(),
            };
            fs::write(replies.join(name), text)?;
        }
        let old = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(self.dir.clone()).chain(std::env::split_paths(&old)),
        )?;
        let out = Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("proved.sh"))
            .env("PATH", path)
            .env("REPLIES", &replies)
            .env("GITHUB_REPOSITORY", REPO)
            .env("GITHUB_REF_NAME", BRANCH)
            .env("GITHUB_SHA", PUSHED)
            .env("BEFORE", BEFORE)
            .env("CACHES", &self.caches)
            .output()?;
        assert!(out.status.success(), "the question never fails the run");
        let answer = String::from_utf8(out.stdout)?;
        assert!(
            ["proved=yes\n", "proved=no\n"].contains(&answer.as_str()),
            "GitHub refuses an output line of another form: {answer}"
        );
        Ok((answer == "proved=yes\n", String::from_utf8(out.stderr)?))
    }
}

#[test]
fn a_push_whose_request_passed_the_gate_on_the_same_tree_is_proved() -> Tested {
    let world = World::new("proved-same")?;
    let (proved, text) = world.proved()?;
    assert!(proved, "{text}");
    Ok(())
}

#[test]
fn one_changed_byte_starts_the_gate_again() -> Tested {
    let mut world = World::new("proved-byte")?;
    world.put(&tree_of(PUSHED), json!({ "tree": { "sha": OTHER } }));
    let (proved, text) = world.proved()?;
    assert!(!proved);
    assert!(text.contains("not the tree of the request"), "{text}");
    Ok(())
}

#[test]
fn a_run_that_judged_another_tree_or_did_not_pass_proves_nothing() -> Tested {
    let edits: [(&str, &str, Value); 8] = [
        ("another head", "head_sha", json!(OTHER)),
        ("failed", "conclusion", json!("failure")),
        ("cancelled", "conclusion", json!("cancelled")),
        ("running", "status", json!("in_progress")),
        ("no end", "conclusion", Value::Null),
        ("a push run", "event", json!("push")),
        (
            "another workflow",
            "path",
            json!(".github/workflows/other.yml"),
        ),
        (
            "a fork",
            "head_repository",
            json!({ "full_name": "other/name" }),
        ),
    ];
    for (case, field, value) in edits {
        let mut world = World::new("proved-run")?;
        let mut changed = run(7, 9);
        changed[field] = value;
        world.put(
            &runs(),
            json!({ "total_count": 1, "workflow_runs": [changed] }),
        );
        assert!(!world.proved()?.0, "{case}");
    }
    let mut world = World::new("proved-run")?;
    world.put(&artifacts(), json!({ "total_count": 0, "artifacts": [] }));
    assert!(
        !world.proved()?.0,
        "the run judged a merge with another base"
    );
    world.put(
        &artifacts(),
        json!({ "total_count": 1, "artifacts": [{ "name": format!("gate-tree-{TREE}-{BEFORE}"), "expired": true }] }),
    );
    assert!(!world.proved()?.0, "the note of the tree expired");
    Ok(())
}

#[test]
fn a_run_on_another_base_proves_nothing() -> Tested {
    let mut world = World::new("proved-retargeted")?;
    for name in [
        format!("gate-tree-{TREE}-{OTHER}"),
        format!("gate-tree-{TREE}"),
    ] {
        world.put(
            &artifacts(),
            json!({ "total_count": 1, "artifacts": [{ "name": name, "expired": false }] }),
        );
        let (proved, text) = world.proved()?;
        assert!(!proved);
        assert!(text.contains("on this base"), "{text}");
    }
    Ok(())
}

#[test]
fn a_reply_of_two_documents_and_no_named_cache_prove_nothing() -> Tested {
    let asked = World::new("proved-double")?.replies;
    for (path, value) in asked {
        let mut world = World::new("proved-double")?;
        world.put(&path, Value::String(format!("{{}}{value}")));
        assert!(!world.proved()?.0, "{path}");
    }
    let mut world = World::new("proved-double")?;
    for blank in ["", " "] {
        world.caches = blank.into();
        assert!(!world.proved()?.0, "no cache");
    }
    Ok(())
}

#[test]
fn only_the_newest_run_of_the_request_counts() -> Tested {
    let mut world = World::new("proved-newest")?;
    let mut failed = run(8, 10);
    failed["conclusion"] = json!("failure");
    world.put(
        &runs(),
        json!({ "total_count": 2, "workflow_runs": [run(7, 9), failed] }),
    );
    assert!(!world.proved()?.0);
    let mut early = run(6, 8);
    early["conclusion"] = json!("failure");
    world.put(
        &runs(),
        json!({ "total_count": 2, "workflow_runs": [run(7, 9), early] }),
    );
    assert!(world.proved()?.0, "an older run that failed");
    let mut unnumbered = run(8, 9);
    unnumbered["run_number"] = Value::Null;
    unnumbered["conclusion"] = json!("failure");
    world.put(
        &runs(),
        json!({ "total_count": 2, "workflow_runs": [run(7, 9), unnumbered] }),
    );
    assert!(!world.proved()?.0, "a run with no number");
    let mut twin = run(8, 9);
    twin["conclusion"] = json!("failure");
    for twins in [json!([twin, run(7, 9)]), json!([run(7, 9), twin])] {
        world.put(&runs(), json!({ "total_count": 2, "workflow_runs": twins }));
        assert!(!world.proved()?.0, "two newest runs");
    }
    world.put(
        &runs(),
        json!({ "total_count": 101, "workflow_runs": [run(7, 9)] }),
    );
    assert!(!world.proved()?.0, "a list that was not read to its end");
    Ok(())
}

#[test]
fn a_request_that_is_not_the_one_merged_here_proves_nothing() -> Tested {
    let edits: [(&str, &str, Value); 5] = [
        (
            "a base elsewhere",
            "/base/repo/full_name",
            json!("other/name"),
        ),
        ("not merged", "/merged_at", Value::Null),
        ("another base", "/base/ref", json!("main")),
        ("a fork", "/head/repo/full_name", json!("other/name")),
        ("a deleted fork", "/head/repo", Value::Null),
    ];
    for (case, field, value) in edits {
        let mut world = World::new("proved-pull")?;
        let mut changed = pull(3);
        *changed.pointer_mut(field).ok_or("no field")? = value;
        world.put(&pulls(), json!([changed]));
        assert!(!world.proved()?.0, "{case}");
    }
    let mut world = World::new("proved-pull")?;
    world.put(&pulls(), json!([]));
    assert!(!world.proved()?.0, "a push with no request");
    world.put(&pulls(), json!([pull(3), pull(4)]));
    assert!(!world.proved()?.0, "two merged requests");
    let mut open = pull(4);
    open["merged_at"] = Value::Null;
    world.put(&pulls(), json!([open, pull(3)]));
    assert!(world.proved()?.0, "an open request beside it");
    Ok(())
}

#[test]
fn a_head_that_lacks_the_base_before_the_push_proves_nothing() -> Tested {
    for status in ["behind", "diverged", "identical"] {
        let mut world = World::new("proved-base")?;
        world.put(
            &compared(),
            json!({ "status": status, "merge_base_commit": { "sha": BEFORE } }),
        );
        assert!(!world.proved()?.0, "{status}");
    }
    let mut world = World::new("proved-base")?;
    world.put(
        &compared(),
        json!({ "status": "ahead", "merge_base_commit": { "sha": OTHER } }),
    );
    assert!(!world.proved()?.0, "another merge base");
    Ok(())
}

#[test]
fn a_missing_cache_of_the_base_branch_starts_the_gate_that_makes_it() -> Tested {
    for (key, near) in [("lint-key", "lint-key-2"), ("tests-key", "tests-key-2")] {
        let mut world = World::new("proved-cache")?;
        world.put(
            &caches(key),
            json!({ "total_count": 1, "actions_caches": [{ "key": near }] }),
        );
        assert!(!world.proved()?.0, "{key}");
    }
    Ok(())
}

#[test]
fn a_question_with_no_answer_or_a_strange_one_proves_nothing() -> Tested {
    let asked: Vec<String> = World::new("proved-lost")?
        .replies
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    assert_eq!(asked.len(), 8);
    for path in asked {
        let mut world = World::new("proved-lost")?;
        for strange in [json!({}), json!([]), json!("x"), json!(""), Value::Null] {
            world.put(&path, strange.clone());
            assert!(!world.proved()?.0, "{path} {strange}");
        }
        world.drop_reply(&path);
        assert!(!world.proved()?.0, "{path}");
    }
    Ok(())
}

#[test]
fn the_workflow_leaves_out_only_the_gate_parts_of_a_proved_push() -> Tested {
    let file: Value = yaml_serde::from_str(include_str!("../.github/workflows/ci.yml"))?;
    let jobs = &file["jobs"];
    assert_eq!(
        jobs["proved"]["if"],
        json!(
            "github.event_name == 'push' && (github.ref == 'refs/heads/main' || github.ref == 'refs/heads/rebuild/from-scratch')"
        )
    );
    for part in ["lint", "build"] {
        assert_eq!(jobs[part]["needs"], json!("proved"), "{part}");
        assert_eq!(
            jobs[part]["if"],
            json!("${{ !cancelled() && needs.proved.outputs.proved != 'yes' }}"),
            "{part}"
        );
    }
    assert_eq!(jobs["tests"]["needs"], json!(["proved", "build"]));
    assert_eq!(
        jobs["tests"]["if"],
        json!(
            "${{ !cancelled() && needs.proved.outputs.proved != 'yes' && needs.build.result == 'success' }}"
        )
    );
    let steps = |job: &str| jobs[job]["steps"].as_array().cloned().unwrap_or_default();
    let asks = steps("proved")
        .into_iter()
        .find(|step| step["id"] == json!("ask"))
        .ok_or("no question")?;
    assert_eq!(asks["run"], json!("./proved.sh >> \"$GITHUB_OUTPUT\""));
    let caches = asks["env"]["CACHES"].as_str().ok_or("no caches")?;
    for part in ["lint", "build"] {
        let key = steps(part)
            .iter()
            .find_map(|step| step["with"]["key"].as_str().map(str::to_owned))
            .ok_or("no key")?;
        assert!(caches.contains(&key), "{key}");
    }
    let note = steps("lint")
        .into_iter()
        .find(|step| {
            step["with"]["name"]
                .as_str()
                .is_some_and(|name| name.starts_with("gate-tree-"))
        })
        .ok_or("the request does not say which tree it judged")?;
    assert_eq!(note["with"]["if-no-files-found"], json!("error"));
    assert_eq!(note["if"], json!("github.event_name == 'pull_request'"));
    for step in steps("proved") {
        assert_eq!(
            step["continue-on-error"],
            json!(true),
            "a lost question only starts the parts"
        );
    }
    let gate = steps("gate");
    let first = &gate.first().ok_or("no steps")?["env"];
    assert_eq!(first["PROVED"], json!("${{ needs.proved.outputs.proved }}"));
    assert_eq!(first["EVENT"], json!("${{ github.event_name }}"));
    assert_eq!(gate.len(), 3);
    for step in gate.iter().skip(1) {
        assert_eq!(step["if"], json!("needs.proved.outputs.proved != 'yes'"));
    }
    assert!(
        note["with"]["name"]
            .as_str()
            .is_some_and(|name| name.contains("github.event.pull_request.base.sha"))
    );
    Ok(())
}

#[test]
fn a_job_behind_the_question_starts_also_when_nobody_asked_it() -> Tested {
    let file: Value = yaml_serde::from_str(include_str!("../.github/workflows/ci.yml"))?;
    let jobs = file["jobs"].as_object().ok_or("no jobs")?;
    let needs = |job: &Value| -> Vec<String> {
        match &job["needs"] {
            Value::String(one) => vec![one.clone()],
            Value::Array(many) => many
                .iter()
                .filter_map(|name| name.as_str().map(str::to_owned))
                .collect(),
            _ => Vec::new(),
        }
    };
    let mut behind = vec!["proved".to_owned()];
    let mut next = 0;
    while let Some(name) = behind.get(next).cloned() {
        next += 1;
        for (job, body) in jobs {
            if needs(body).contains(&name) && !behind.contains(job) {
                behind.push(job.clone());
            }
        }
    }
    behind.remove(0);
    behind.sort();
    assert_eq!(
        behind,
        [
            "alone",
            "build",
            "fixture",
            "gate",
            "lint",
            "optimized",
            "packed",
            "reference",
            "tests",
            "timed",
            "versions"
        ]
    );
    for job in behind {
        let condition = jobs[&job]["if"].as_str().unwrap_or_default();
        assert!(
            condition.contains("always()") || condition.contains("!cancelled()"),
            "{job}: GitHub skips a job behind a skipped one"
        );
    }
    let reference = jobs["reference"]["if"].as_str().unwrap_or_default();
    assert!(reference.contains("needs.gate.result == 'success'"));
    Ok(())
}

#[test]
fn every_file_that_the_program_holds_starts_the_comparison() -> Tested {
    let file: Value = yaml_serde::from_str(include_str!("../.github/workflows/ci.yml"))?;
    let steps = file["jobs"]["build"]["steps"]
        .as_array()
        .ok_or("no steps")?;
    let asks = steps.iter().filter_map(|step| step["run"].as_str());
    let asks: Vec<&str> = asks.filter(|run| run.contains("version=same")).collect();
    let [ask] = asks[..] else {
        return Err(format!("{asks:?}").into());
    };
    let listed = ask.split(" -- ").nth(1).ok_or("no list")?;
    let listed = listed.split(';').next().ok_or("no end")?;
    let listed: BTreeSet<&str> = listed.split_whitespace().collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let held = hard_eng::work::tool_command(Path::new("git"), root)
        .args([
            "grep",
            "-hoE",
            "include_(str|bytes|dir)!\\([^)]*",
            "--",
            "src",
            "build.rs",
        ])
        .output()?;
    let mut held: BTreeSet<String> = String::from_utf8(held.stdout)?
        .lines()
        .filter_map(|line| line.split('"').nth(1))
        .filter_map(|path| path.strip_prefix("../"))
        .map(|path| path.trim_start_matches("../"))
        .filter_map(|path| path.split('/').next())
        .filter(|top| root.join(top).exists() && *top != "tests")
        .map(str::to_owned)
        .collect();
    assert!(
        held.contains("release") && held.contains("text"),
        "{held:?}"
    );
    held.extend(
        [
            "src",
            "build.rs",
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
        ]
        .map(str::to_owned),
    );
    let missing: Vec<&String> = held
        .iter()
        .filter(|top| !listed.contains(top.as_str()))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    Ok(())
}
