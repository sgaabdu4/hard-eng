mod command;
mod fake_host;
mod reviewed;
mod scratch;

use command::program;
use fake_host::{Fake, Reply, Seen, serve};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use reviewed::reviewed;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

const WORKFLOW: &str = ".github/workflows/ci.yml";
const REPO: &str = "owner/name";
const RUN: u64 = 100;
const FLAG: &str = "--proofs-from-ci";
const CRITERIA: &str = "features/total/criteria.json";
const SECOND: &str = "features/sum/criteria.json";

type Tested = Result<(), Box<dyn Error>>;

struct Case {
    root: PathBuf,
    base: String,
    head: String,
    tree: String,
    jobs: Vec<String>,
}

impl Case {
    fn has_verify_job(&self) -> bool {
        let is_verify = |job: &String| hard_eng::jobs::host_job(job) == Some("verify");
        self.jobs.iter().any(is_verify)
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    assert!(out.status.success(), "{args:?} {out:?}");
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn write_all(root: &Path, files: &[(&str, &str)]) -> Tested {
    for (path, body) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, body)?;
    }
    Ok(())
}

fn row(id: &str, proof: &Value) -> Value {
    json!({"id": id, "text": "The total is the sum", "proof": proof})
}

fn criteria(rows: &[Value]) -> String {
    json!({
        "schema_version": 1, "outcome": "The total is right", "scope": "sum", "undo": "revert",
        "criteria": rows,
    })
    .to_string()
}

fn regression(test: &str, fix: &str) -> Value {
    row(
        "total",
        &json!({
            "kind": "regression", "file": test, "test": "keeps the total",
            "fixes": [fix], "same_cause": ["secret-words"],
        }),
    )
}

/// A fix of `sum` with its test and a criteria file, reviewed, with no stored run. Without `packages`
/// the project has no package file, so no job of `verify` is expected.
fn case(name: &str, packages: bool, more: &[(&str, &str)]) -> Result<Case, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    let folder = if packages { "packages/sum/" } else { "" };
    let (sum, test) = (format!("{folder}index.ts"), format!("{folder}sum.test.ts"));
    let code =
        |sign: &str| format!("export const sum = (a: number, b: number): number => a {sign} b;\n");
    write_all(
        &root,
        &[
            (WORKFLOW, "name: ci\non:\n  pull_request:\n"),
            (".gitignore", "node_modules\n"),
            (&sum, &code("-")),
        ],
    )?;
    if packages {
        write_all(
            &root,
            &[
                (
                    "package.json",
                    r#"{"name":"t","private":true,"workspaces":["packages/*"]}"#,
                ),
                (
                    "packages/sum/package.json",
                    r#"{"name":"@t/sum","version":"1.0.0","main":"index.ts"}"#,
                ),
                ("packages/sum/tsconfig.json", "{}\n"),
            ],
        )?;
    }
    git(&root, &["init", "-q"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    let body = "import { expect, test } from \"bun:test\";\nimport { sum } from \"./index\";\ntest(\"keeps the total\", () => {\n  expect(sum(2, 3)).toBe(5);\n});\n";
    let plan = criteria(&[regression(&test, &sum)]);
    write_all(
        &root,
        &[(&sum, &code("+")), (&test, body), (CRITERIA, &plan)],
    )?;
    write_all(&root, more)?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "change"])?;
    let head = git(&root, &["rev-parse", "HEAD"])?;
    let tree = git(&root, &["rev-parse", "HEAD^{tree}"])?;
    let listed = program()?
        .args(["jobs", "--base", &base])
        .current_dir(&root)
        .output()?;
    let listed: Value = serde_json::from_slice(&listed.stdout)?;
    let jobs = listed["jobs"]
        .as_array()
        .ok_or("no jobs list")?
        .iter()
        .filter_map(|item| item["job"].as_str().map(str::to_owned))
        .collect();
    git(&root, &["checkout", "-q", "--detach", &base])?;
    reviewed(program()?, &root, &base, &head, "[]")?;
    Ok(Case {
        root,
        base,
        head,
        tree,
        jobs,
    })
}

fn archive(case: &Case, host: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let of_host = |job: &&String| hard_eng::jobs::host_job(job) == Some(host);
    for job in case.jobs.iter().filter(of_host) {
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
                paths: vec!["index.ts".into()],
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

/// A host with a completed run of both host jobs and their records. `verify` is the end of that job.
fn host(case: &Case, verify: &'static str) -> Result<Fake, Box<dyn Error>> {
    let archives = [archive(case, "check")?, archive(case, "verify")?];
    let (head, base) = (case.head.clone(), case.base.clone());
    let landed = "a".repeat(40);
    let tree = case.tree.clone();
    let merged = std::sync::atomic::AtomicBool::new(false);
    Ok(serve(move |call, port| {
        let path = call.target.split('?').next().unwrap_or_default();
        if let Some(at) = path.strip_prefix("/blob/") {
            return Reply::bytes(archives[usize::from(at == "1")].clone());
        }
        let Some(rest) = path.strip_prefix("/repos/owner/name") else {
            return Reply::missing();
        };
        let pull = json!({
            "state": "open", "draft": false, "merged": false, "mergeable_state": "clean",
            "head": {"ref": "work", "sha": head, "repo": {"full_name": REPO}},
            "base": {"ref": "main", "sha": base, "repo": {"full_name": REPO}},
            "user": {"login": "author"},
        });
        let job = |name: &str, end: &str| {
            json!({"name": name, "head_sha": head, "run_attempt": 1, "status": "completed",
                "conclusion": end})
        };
        let artifact = |id: u64, host: &str| {
            json!({"id": id, "name": format!("records-{host}-1"), "expired": false,
                "workflow_run": {"id": RUN, "head_sha": head}})
        };
        match rest {
            "/pulls/7/merge" => {
                merged.store(true, std::sync::atomic::Ordering::SeqCst);
                Reply::json(&json!({"merged": true, "sha": landed, "message": "ok"}))
            }
            "/pulls/7" if merged.load(std::sync::atomic::Ordering::SeqCst) => Reply::json(&json!({
                "state": "closed", "merged": true, "merge_commit_sha": landed,
                "head": pull["head"], "base": pull["base"],
            })),
            "/pulls/7" => Reply::json(&pull),
            "/git/ref/heads/main" => Reply::json(&json!({
                "ref": "refs/heads/main", "object": {"type": "commit", "sha": base},
            })),
            "/rules/branches/main" | "/collaborators" => Reply::json(&json!([])),
            "/actions/runs" => Reply::json(&json!({"total_count": 1, "workflow_runs": [{
                "id": RUN, "path": WORKFLOW, "head_sha": head, "event": "pull_request",
                "run_attempt": 1, "status": "completed", "conclusion": "success",
                "head_repository": {"full_name": REPO},
                "pull_requests": [{"number": 7, "head": {"ref": "work", "sha": head},
                    "base": {"ref": "main", "sha": base}}],
            }]})),
            "/actions/runs/100/attempts/1/jobs" => Reply::json(&json!({
                "total_count": 2, "jobs": [job("check", "success"), job("verify", verify)],
            })),
            "/actions/runs/100/artifacts" => Reply::json(&json!({
                "total_count": 2, "artifacts": [artifact(0, "check"), artifact(1, "verify")],
            })),
            "/actions/artifacts/0/zip" => {
                Reply::redirect(format!("http://127.0.0.1:{port}/blob/0"))
            }
            "/actions/artifacts/1/zip" => {
                Reply::redirect(format!("http://127.0.0.1:{port}/blob/1"))
            }
            _ if rest.ends_with("/check-suites") => {
                Reply::json(&json!({"total_count": 0, "check_suites": []}))
            }
            _ if rest.ends_with("/status") => {
                Reply::json(&json!({"total_count": 0, "statuses": []}))
            }
            _ if rest == format!("/git/commits/{landed}") => {
                Reply::json(&json!({"sha": landed, "tree": {"sha": tree}}))
            }
            _ => Reply::missing(),
        }
    })?)
}

struct Answer {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Answer {
    fn allows(&self, words: &str) {
        assert_eq!(self.code, Some(0), "{}{}", self.out, self.err);
        assert!(self.out.contains(words), "{words:?} not in {}", self.out);
    }

    fn refuses(&self, start: &str) {
        assert_eq!(self.code, Some(1), "{}{}", self.out, self.err);
        let is_told = self.err.lines().any(|line| line.starts_with(start));
        assert!(is_told, "{start:?} not in {}", self.err);
    }
}

fn ask(case: &Case, fake: &Fake, command: &str, more: &[&str]) -> Result<Answer, Box<dyn Error>> {
    let out = program()?
        .args([command, "--repo", REPO, "--pr", "7"])
        .args(more)
        .current_dir(&case.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token")
        .output()?;
    Ok(Answer {
        code: out.status.code(),
        out: String::from_utf8(out.stdout)?,
        err: String::from_utf8(out.stderr)?,
    })
}

#[test]
fn a_criteria_file_counts_as_proved_by_the_host_verify_with_proofs_from_ci() -> Tested {
    let case = case("ci-proofs", true, &[])?;
    assert!(case.has_verify_job(), "{:?}", case.jobs);
    let fake = host(&case, "success")?;
    ask(&case, &fake, "decide", &[])?.refuses("proof-missing: ");
    ask(&case, &fake, "decide", &[FLAG])?
        .allows("Proof: 1 criteria file of this change was judged by the host job verify.");
    // A second file, which this machine judges itself, and the flag before the other words.
    let rule = criteria(&[row(
        "waits",
        &json!({"kind": "rule", "rule": "fixed-waits-tests"}),
    )]);
    let two = self::case("ci-proofs-two", true, &[(SECOND, &rule)])?;
    let fake = host(&two, "success")?;
    let out = program()?
        .args(["decide", FLAG, "--repo", REPO, "--pr", "7"])
        .current_dir(&two.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token")
        .output()?;
    let told = String::from_utf8(out.stdout)?;
    let wanted = "Proof: 1 criteria file of this change is verified. 1 criteria file of this change was judged by the host job verify.";
    assert!(told.contains(wanted), "{told}");
    Ok(())
}

#[test]
fn a_service_row_still_needs_the_persons_run_with_proofs_from_ci() -> Tested {
    let service = criteria(&[row(
        "live",
        &json!({"kind": "service", "service": "sums", "environment": "staging",
            "script": "live/sum.ts"}),
    )]);
    let more = [(SECOND, service.as_str()), ("live/sum.ts", "export {};\n")];
    let case = case("ci-proofs-service", true, &more)?;
    assert!(case.has_verify_job(), "{:?}", case.jobs);
    let fake = host(&case, "success")?;
    let answer = ask(&case, &fake, "decide", &[FLAG])?;
    answer.refuses(&format!("proof-failed: the criteria file {SECOND} "));
    assert!(answer.err.contains("is on record"), "{}", answer.err);
    assert!(!answer.err.contains("proof-missing: "), "{}", answer.err);
    Ok(())
}

#[test]
fn proofs_from_ci_refuses_when_no_expected_job_is_judged_by_verify() -> Tested {
    let case = case("ci-proofs-check-only", false, &[])?;
    assert!(
        !case.jobs.is_empty() && !case.has_verify_job(),
        "{:?}",
        case.jobs
    );
    let fake = host(&case, "success")?;
    ask(&case, &fake, "decide", &[FLAG])?.refuses("proof-missing: ");
    Ok(())
}

#[test]
fn a_failed_verify_run_refuses_with_proofs_from_ci() -> Tested {
    let case = case("ci-proofs-red", true, &[])?;
    let fake = host(&case, "failure")?;
    ask(&case, &fake, "decide", &[FLAG])?.refuses("job-failed: job js-test: ");
    Ok(())
}

#[test]
fn merge_passes_proofs_from_ci_to_its_decision() -> Tested {
    let case = case("ci-proofs-merge", true, &[])?;
    let words = ["--method", "rebase"];
    let fake = host(&case, "success")?;
    let stopped = ask(&case, &fake, "merge", &words)?;
    stopped.refuses("proof-missing: ");
    let is_put = |call: &Seen| call.request.starts_with("PUT ");
    assert!(!fake.targets().iter().any(is_put));
    // The flag stands before a pair of words, so it has to be taken out before the pairs.
    for more in [&[FLAG, words[0], words[1]], &[words[0], words[1], FLAG]] {
        let fake = host(&case, "success")?;
        let merged = ask(&case, &fake, "merge", more)?;
        merged.allows("pull request 7 of owner/name is merged as ");
        merged.allows("Proof: 1 criteria file of this change was judged by the host job verify.");
        assert_eq!(fake.targets().iter().filter(|call| is_put(call)).count(), 1);
    }
    Ok(())
}

/// A fix with its stored review and no stored run, and a journey row whose test Playwright runs.
fn with_a_journey(name: &str) -> Result<Case, Box<dyn Error>> {
    let spec = "import { test } from \"@playwright/test\";\ntest(\"walks\", async () => {});\n";
    let package = r#"{"name":"e2e","private":true,"keywords":["@playwright/test"]}"#;
    let plan = criteria(&[
        regression("packages/sum/sum.test.ts", "packages/sum/index.ts"),
        row(
            "walk",
            &json!({"kind": "journey", "file": "e2e/walk.spec.ts", "test": "walks"}),
        ),
    ]);
    let more = [
        (CRITERIA, plan.as_str()),
        ("e2e/walk.spec.ts", spec),
        ("e2e/package.json", package),
    ];
    case(name, true, &more)
}

/// What both commands tell of such a head: who judged the file, and then the row that nobody ran.
fn judged_and_not_run() -> String {
    format!(
        "Proof: 1 criteria file of this change was judged by the host job verify. No command of hard-eng ran the test of row 2 (walk) of {CRITERIA}."
    )
}

#[test]
fn a_row_that_no_command_runs_is_still_named_with_proofs_from_ci() -> Tested {
    let case = with_a_journey("ci-proofs-unrun")?;
    let fake = host(&case, "success")?;
    let answer = ask(&case, &fake, "decide", &[FLAG])?;
    answer.allows(&judged_and_not_run());
    assert!(!answer.out.contains("verified"), "{}", answer.out);
    Ok(())
}

#[test]
fn merge_names_the_row_that_no_command_runs_with_proofs_from_ci() -> Tested {
    let case = with_a_journey("ci-proofs-unrun-merge")?;
    let fake = host(&case, "success")?;
    ask(&case, &fake, "merge", &["--method", "rebase", FLAG])?.allows(&judged_and_not_run());
    Ok(())
}

#[test]
fn proofs_from_ci_is_refused_with_gitlab_and_when_given_twice() -> Tested {
    let root = scratch::scratch("ci-proofs-words")?;
    let gitlab = ["--gitlab", "https://gitlab.example"];
    for (command, more, wanted) in [
        (
            "decide",
            &[FLAG, gitlab[0], gitlab[1]][..],
            "is for GitHub only",
        ),
        (
            "decide",
            &[gitlab[0], gitlab[1], FLAG],
            "is for GitHub only",
        ),
        (
            "merge",
            &["--method", "rebase", gitlab[0], gitlab[1], FLAG],
            "is for GitHub only",
        ),
        ("decide", &[FLAG, FLAG], "is given twice"),
    ] {
        let out = program()?
            .args([command, "--repo", "group/name", "--pr", "7"])
            .args(more)
            .current_dir(&root)
            .output()?;
        let told = String::from_utf8(out.stderr)?;
        assert_eq!(out.status.code(), Some(2), "{told}");
        assert!(told.contains(&format!("{FLAG} {wanted}")), "{told}");
        assert!(
            told.contains(&format!("usage: hard-eng {command} ")),
            "{told}"
        );
    }
    Ok(())
}
