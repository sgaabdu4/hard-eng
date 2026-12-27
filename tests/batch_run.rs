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
const BRANCH: &str = "release/next";
const SUM: &str = "packages/sum/index.ts";
const OLD_TEST: &str = "packages/app/old.test.ts";
const NEW_TEST: &str = "packages/app/new.test.ts";
const LONE_TEST: &str = "packages/lone/lone.test.ts";
const LOCK: &str = r#"{
  "lockfileVersion": 2,
  "configVersion": 1,
  "workspaces": {
    "": {
      "name": "t",
    },
    "packages/app": {
      "name": "@t/app",
      "version": "1.0.0",
      "dependencies": {
        "@t/sum": "workspace:*",
      },
    },
    "packages/lone": {
      "name": "@t/lone",
      "version": "1.0.0",
    },
    "packages/sum": {
      "name": "@t/sum",
      "version": "1.0.0",
    },
  },
  "packages": {
    "@t/app": ["@t/app@workspace:packages/app"],

    "@t/lone": ["@t/lone@workspace:packages/lone"],

    "@t/sum": ["@t/sum@workspace:packages/sum"],
  }
}
"#;
const SETTINGS: &str = r#"{"compilerOptions":{"target":"ES2022","module":"ESNext","moduleResolution":"bundler","types":[],"strict":true,"checkJs":true,"noEmit":true},"include":["."]}"#;
const BUN_TYPES: &str = "declare module \"bun:test\" {\n  export function test(name: string, run: () => void | Promise<void>): void;\n  export function expect(value: unknown): { toBe(other: unknown): void };\n}\ndeclare module \"node:fs\" {\n  export function readFileSync(path: string, form: string): string;\n  export function writeFileSync(path: string, text: string): void;\n}\ninterface ImportMeta {\n  dir: string;\n}\n";
const PLAIN_SUM: &str = "export const sum = (a: number, b: number): number => a + b;\n";

type Tested = Result<(), Box<dyn Error>>;
type Files<'a> = &'a [(&'a str, &'a str)];

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .env("GIT_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", text(&out.stderr)).into());
    }
    Ok(text(&out.stdout).trim().to_owned())
}

fn test_text(name: &str, check: &str) -> String {
    format!(
        "import {{ expect, test }} from \"bun:test\";\nimport {{ sum }} from \"@t/sum\";\ntest(\"{name}\", () => {{\n  {check}\n}});\n"
    )
}

fn lone_test(check: &str) -> String {
    format!(
        "import {{ expect, test }} from \"bun:test\";\ntest(\"is alone\", () => {{\n  {check}\n}});\n"
    )
}

#[derive(Clone)]
struct Pull {
    number: u64,
    head: String,
    base: String,
    branch: String,
    draft: bool,
    state: &'static str,
    conclusion: &'static str,
    archives: [Vec<u8>; 2],
}

struct Project {
    root: PathBuf,
    base: String,
}

impl Project {
    fn new(name: &str) -> Result<Project, Box<dyn Error>> {
        Project::with(name, &[])
    }

    fn with(name: &str, more: Files) -> Result<Project, Box<dyn Error>> {
        Project::inside(name, "", more)
    }

    fn inside(name: &str, folder: &str, more: Files) -> Result<Project, Box<dyn Error>> {
        let top = scratch::scratch(name)?;
        git(&top, &["init", "-q", "-b", "main"])?;
        let root = top.join(folder);
        fs::create_dir_all(&root)?;
        let mut project = Project {
            root,
            base: String::new(),
        };
        project.write(&[
            (WORKFLOW, "name: ci\non:\n  pull_request:\n"),
            (".gitignore", "node_modules\n"),
            (
                "package.json",
                "{\"name\":\"t\",\"private\":true,\"workspaces\":[\"packages/*\"]}\n",
            ),
            ("bun.lock", LOCK),
            (
                "packages/sum/package.json",
                "{\"name\":\"@t/sum\",\"version\":\"1.0.0\",\"main\":\"index.ts\"}\n",
            ),
            (SUM, PLAIN_SUM),
            (
                "packages/app/package.json",
                "{\"name\":\"@t/app\",\"version\":\"1.0.0\",\"dependencies\":{\"@t/sum\":\"workspace:*\"}}\n",
            ),
            (OLD_TEST, &test_text("is old", "expect(sum(0, 0)).toBe(0);")),
            (
                "packages/lone/package.json",
                "{\"name\":\"@t/lone\",\"version\":\"1.0.0\"}\n",
            ),
            (LONE_TEST, &lone_test("expect(1).toBe(1);")),
        ])?;
        for package in ["sum", "app", "lone"] {
            project.write(&[
                (&format!("packages/{package}/tsconfig.json"), SETTINGS),
                (&format!("packages/{package}/bun.d.ts"), BUN_TYPES),
            ])?;
        }
        project.base = project.commit(more)?;
        Ok(project)
    }

    fn write(&self, files: Files) -> Tested {
        for (path, body) in files {
            let path = self.root.join(path);
            if body.is_empty() {
                fs::remove_file(path)?;
                continue;
            }
            fs::create_dir_all(path.parent().ok_or("a file has a folder")?)?;
            fs::write(path, body)?;
        }
        Ok(())
    }

    fn commit(&self, files: Files) -> Result<String, Box<dyn Error>> {
        self.write(files)?;
        git(&self.root, &["add", "-A"])?;
        git(
            &self.root,
            &["commit", "-q", "--allow-empty", "-m", "change"],
        )?;
        git(&self.root, &["rev-parse", "HEAD"])
    }

    fn pull(&self, number: u64, files: Files) -> Result<Pull, Box<dyn Error>> {
        let pull = self.unread(number, files)?;
        if !files.is_empty() {
            reviewed(program()?, &self.root, &pull.base, &pull.head, "[]")?;
        }
        Ok(pull)
    }

    /// A criteria file of the pull request, with a row that asks for no run.
    fn plan(&self, number: u64) -> Tested {
        let proof = json!({"kind": "rule", "rule": "hot-path-regex-in-function"});
        let plan = json!({
            "schema_version": 1, "outcome": "The sum is right", "scope": "sum", "undo": "revert",
            "criteria": [{"id": "sum", "text": "No call compiles a pattern again", "proof": proof}],
        });
        let file = format!("features/pull-{number}/criteria.json");
        self.write(&[(&file, &plan.to_string())])
    }

    /// A judged pull request with no review.
    fn unread(&self, number: u64, files: Files) -> Result<Pull, Box<dyn Error>> {
        let base = &self.base;
        let root = &self.root;
        git(root, &["checkout", "-q", "--detach", base])?;
        if !files.is_empty() {
            self.plan(number)?;
        }
        let head = self.commit(files)?;
        let listed = program()?
            .args(["jobs", "--base", base])
            .current_dir(root)
            .output()?;
        let listed: Value = serde_json::from_slice(&listed.stdout)?;
        let jobs: Vec<String> = listed["jobs"]
            .as_array()
            .ok_or("no jobs list")?
            .iter()
            .filter_map(|item| item["job"].as_str().map(str::to_owned))
            .collect();
        let tree = git(root, &["rev-parse", "HEAD^{tree}"])?;
        git(root, &["checkout", "-q", "--detach", base])?;
        let packed = |host: &str| archive(number, base, &tree, &jobs, host);
        Ok(Pull {
            number,
            head,
            base: base.to_owned(),
            branch: BRANCH.to_owned(),
            draft: false,
            state: "open",
            conclusion: "success",
            archives: [packed("check")?, packed("verify")?],
        })
    }

    fn batch(&self, pulls: &[Pull]) -> Result<Told, Box<dyn Error>> {
        self.batch_on(&self.base, pulls)
    }

    fn batch_on(&self, tip: &str, pulls: &[Pull]) -> Result<Told, Box<dyn Error>> {
        self.batch_with(tip, pulls, &[])
    }

    fn early(&self, pulls: &[Pull]) -> Result<Told, Box<dyn Error>> {
        self.batch_with(&self.base, pulls, &["--early"])
    }

    fn batch_with(&self, tip: &str, pulls: &[Pull], more: &[&str]) -> Result<Told, Box<dyn Error>> {
        let before = self.names()?;
        let fake = start(tip, pulls)?;
        let mut command = program()?;
        command.args(["batch", "--repo", REPO]);
        for pull in pulls {
            command.args(["--pr", &pull.number.to_string()]);
        }
        let out = command
            .args(more)
            .current_dir(&self.root)
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_API_URL", fake.address())
            .env("GITHUB_TOKEN", "test-token")
            .output()?;
        let told = Told {
            code: out.status.code(),
            out: text(&out.stdout),
            err: text(&out.stderr),
        };
        for call in fake.targets() {
            assert!(call.request.starts_with("GET "), "{}", call.request);
        }
        assert_eq!(self.names()?, before, "a name or a worktree stayed");
        let all = format!("{}{}", told.out, told.err);
        assert!(all.contains("No pull request was merged."), "{all}");
        assert!(!all.contains("test-token"), "{all}");
        Ok(told)
    }

    fn names(&self) -> Result<String, Box<dyn Error>> {
        Ok(format!(
            "{}\n{}",
            git(&self.root, &["for-each-ref"])?,
            git(&self.root, &["worktree", "list", "--porcelain"])?
        ))
    }
}

fn archive(
    number: u64,
    base: &str,
    tree: &str,
    jobs: &[String],
    host: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for job in jobs {
        let is_verify = ["js-test", "changed-lines-covered", "test-rules"].contains(&job.as_str());
        if is_verify != (host == "verify") {
            continue;
        }
        let record = Record {
            kind: Kind::CheckJob { job: job.clone() },
            writer: Writer::CiRun {
                workflow: WORKFLOW.into(),
                run_id: number.to_string(),
                attempt: 1,
            },
            subject: Subject {
                tree: tree.to_owned(),
                base: base.to_owned(),
                paths: vec![SUM.into()],
            },
            inputs: "key".into(),
            result: Outcome::Success,
            evidence: Evidence::ToolReport {
                path: "report".into(),
            },
        };
        writer.start_file(
            format!("{tree}/{job}.json"),
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )?;
        writer.write_all(record.to_json()?.as_bytes())?;
    }
    Ok(writer.finish()?.into_inner())
}

fn start(tip: &str, pulls: &[Pull]) -> Result<Fake, Box<dyn Error>> {
    let (tip, pulls) = (tip.to_owned(), pulls.to_vec());
    Ok(serve(move |call, port| {
        route(&tip, &pulls, call, port).unwrap_or_else(Reply::missing)
    })?)
}

fn route(tip: &str, pulls: &[Pull], call: &Seen, port: u16) -> Option<Reply> {
    let (path, query) = call.target.split_once('?').unwrap_or((&call.target, ""));
    let numbered = |text: &str| pulls.iter().find(|pull| pull.number.to_string() == text);
    if let Some((number, host)) = path
        .strip_prefix("/blob/")
        .and_then(|rest| rest.split_once('/'))
    {
        let [check, verify] = &numbered(number)?.archives;
        let bytes = if host == "1" { check } else { verify };
        return Some(Reply::bytes(bytes.clone()));
    }
    let rest = path.strip_prefix("/repos/owner/name")?;
    if rest == format!("/git/ref/heads/{BRANCH}") {
        return Some(Reply::json(&json!({
            "ref": format!("refs/heads/{BRANCH}"),
            "object": {"type": "commit", "sha": tip},
        })));
    }
    if let Some(number) = rest.strip_prefix("/pulls/") {
        let pull = numbered(number)?;
        return Some(Reply::json(&json!({
            "state": pull.state, "draft": pull.draft, "merged": false, "merge_commit_sha": null,
            "mergeable_state": "clean",
            "head": {"ref": "work", "sha": pull.head, "repo": {"full_name": REPO}},
            "base": {"ref": pull.branch, "sha": pull.base, "repo": {"full_name": REPO}},
        })));
    }
    if rest == "/actions/runs" {
        let pull = pulls.iter().find(|pull| query.contains(&pull.head))?;
        let named: Vec<Value> = pulls
            .iter()
            .filter(|other| other.head == pull.head)
            .map(|other| {
                json!({
                    "number": other.number,
                    "head": {"ref": "work", "sha": other.head},
                    "base": {"ref": other.branch, "sha": other.base},
                })
            })
            .collect();
        return Some(Reply::json(&json!({"total_count": 1, "workflow_runs": [{
            "id": pull.number, "path": WORKFLOW, "head_sha": pull.head, "event": "pull_request",
            "run_attempt": 1, "status": "completed", "conclusion": "success",
            "head_repository": {"full_name": REPO}, "pull_requests": named,
        }]})));
    }
    if let Some((id, "zip")) = rest
        .strip_prefix("/actions/artifacts/")
        .and_then(|rest| rest.split_once('/'))
    {
        let id: u64 = id.parse().ok()?;
        return Some(Reply::redirect(format!(
            "http://127.0.0.1:{port}/blob/{}/{}",
            id / 10,
            id % 10
        )));
    }
    let (number, what) = rest.strip_prefix("/actions/runs/")?.split_once('/')?;
    let pull = numbered(number)?;
    let hosts = ["check", "verify"];
    let list: Vec<Value> = match what {
        "attempts/1/jobs" => hosts
            .iter()
            .map(|name| {
                json!({
                    "name": name, "head_sha": pull.head, "run_attempt": 1,
                    "status": "completed", "conclusion": pull.conclusion,
                })
            })
            .collect(),
        "artifacts" => (1..)
            .zip(hosts)
            .map(|(place, host)| {
                json!({
                    "id": pull.number * 10 + place, "name": format!("records-{host}-1"),
                    "expired": false,
                    "workflow_run": {"id": pull.number, "head_sha": pull.head},
                })
            })
            .collect(),
        _ => return None,
    };
    let field = if what == "artifacts" {
        "artifacts"
    } else {
        "jobs"
    };
    Some(Reply::json(&json!({"total_count": 2, field: list})))
}

struct Told {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Told {
    fn stays(&self, texts: &[&str]) {
        assert_eq!(self.code, Some(0), "{}{}", self.out, self.err);
        has(&self.out, texts);
    }

    fn stops(&self, texts: &[&str]) {
        assert_eq!(self.code, Some(1), "{}{}", self.out, self.err);
        assert_eq!(self.out, "");
        has(&self.err, texts);
        assert!(self.err.contains("Next step: "), "{}", self.err);
    }

    fn lacks(&self, texts: &[&str]) {
        for text in texts {
            let all = format!("{}{}", self.out, self.err);
            assert!(!all.contains(text), "{text:?} in:\n{all}");
        }
    }

    fn line(&self, word: &str) -> Result<&str, Box<dyn Error>> {
        let mut lines = self.out.lines();
        let found = lines.find(|line| line.starts_with(word));
        Ok(found.ok_or_else(|| format!("no {word} line in:\n{}", self.out))?)
    }
}

fn has(all: &str, texts: &[&str]) {
    for text in texts {
        assert!(all.contains(text), "no {text:?} in:\n{all}");
    }
}

fn breaking_sum() -> &'static str {
    "export const sum = (a: number, b: number): number => a + b + b;\n"
}

fn five() -> String {
    test_text("is five", "expect(sum(2, 3)).toBe(5);")
}

#[test]
fn members_that_pass_together_stay_and_the_printed_command_makes_their_commit() -> Tested {
    let project = Project::new("batch-pass")?;
    let first = project.pull(7, &[(NEW_TEST, &five())])?;
    let second = project.pull(8, &[(SUM, &format!("{PLAIN_SUM}export const none = 0;\n"))])?;
    let told = project.batch(&[first.clone(), second.clone()])?;
    let objects = || {
        let all = ["cat-file", "--batch-all-objects", "--batch-check"];
        git(&project.root, &all)
    };
    let before = objects()?;
    let again = project.batch(&[first.clone(), second.clone()])?;
    assert_eq!(again.out, told.out);
    assert_eq!(objects()?, before, "a second run made another commit");
    told.stays(&["stays: pull requests 7, 8."]);
    told.lacks(&["set-aside", "no-test"]);
    let line = told.line("Next step: ")?;
    let (_, rest) = line.split_once("run git ").ok_or("no command")?;
    let (command, _) = rest.split_once(" in this repository").ok_or("no end")?;
    let (words, message) = command.split_once(" -m ").ok_or("no message")?;
    assert_eq!(message, "'Join pull requests 7, 8'");
    let mut words: Vec<&str> = words.split(' ').collect();
    words.extend(["-m", "join"]);
    let commit = git(&project.root, &words)?;
    let show = |form: &str| {
        git(
            &project.root,
            &["show", "-s", &format!("--format={form}"), &commit],
        )
    };
    assert_eq!(
        show("%P")?,
        format!("{} {} {}", project.base, first.head, second.head)
    );
    assert!(told.line("stays: ")?.contains(&show("%T")?));
    let read = |path: &str| git(&project.root, &["show", &format!("{commit}:{path}")]);
    assert_eq!(read(NEW_TEST)?, five().trim());
    assert!(read(SUM)?.contains("none"));
    Ok(())
}

#[test]
fn a_member_that_breaks_the_joined_tree_is_set_aside_with_its_job() -> Tested {
    let project = Project::new("batch-breaks")?;
    let sum = project.pull(7, &[(SUM, breaking_sum())])?;
    let test = project.pull(8, &[(NEW_TEST, &five())])?;
    let told = project.batch(&[sum, test])?;
    told.stays(&[
        "stays: pull requests 7. ",
        "set-aside: pull request 8 makes js-test fail when it is joined with pull request 7.",
    ]);
    let wider = "export const sum = (a: number, b: number, c: number): number => a + b + c;\n";
    let sum = project.pull(
        7,
        &[
            (SUM, wider),
            (
                OLD_TEST,
                &test_text("is old", "expect(sum(0, 0, 0)).toBe(0);"),
            ),
        ],
    )?;
    let use_it = "import { sum } from \"@t/sum\";\nexport const five = (): number => sum(2, 3);\n";
    let caller = project.pull(8, &[("packages/app/five.ts", use_it)])?;
    project.batch(&[sum, caller])?.stays(&[
        "stays: pull requests 7. ",
        "set-aside: pull request 8 makes js-types fail when it is joined with pull request 7.",
    ]);
    Ok(())
}

#[test]
fn a_member_in_conflict_is_set_aside_with_its_path() -> Tested {
    let project = Project::new("batch-conflict")?;
    let first = project.pull(
        7,
        &[(
            SUM,
            "export const sum = (a: number, b: number): number => b + a;\n",
        )],
    )?;
    let second = project.pull(
        8,
        &[(
            SUM,
            "export const sum = (a: number, b: number): number => a - -b;\n",
        )],
    )?;
    let third = project.pull(9, &[(NEW_TEST, &five())])?;
    project.batch(&[first, second, third])?.stays(&[
        "stays: pull requests 7, 9. ",
        "set-aside: pull request 8 conflicts in packages/sum/index.ts with pull request 7.",
    ]);
    Ok(())
}

#[test]
fn an_early_join_takes_requests_that_nobody_approved_and_runs_no_check_here() -> Tested {
    let project = Project::new("batch-early")?;
    let sum = Pull {
        draft: true,
        ..project.unread(7, &[(SUM, breaking_sum())])?
    };
    let test = Pull {
        conclusion: "failure",
        ..project.unread(8, &[(NEW_TEST, &five())])?
    };
    let clash = project.unread(9, &[(SUM, PLAIN_SUM.trim_end())])?;
    let clash = Pull {
        head: project.commit(&[(SUM, "export const sum = 1;\n")])?,
        ..clash
    };
    let told = project.early(&[sum.clone(), test.clone(), clash])?;
    told.stays(&[
        "set-aside: pull request 9 conflicts in packages/sum/index.ts with pull request 7.",
        "joined: pull requests 7, 8. ",
        "Nothing in it is checked or approved yet.",
        "Next step: run git commit-tree ",
        &format!(" -p {} -p {} -p {} ", project.base, sum.head, test.head),
    ]);
    told.lacks(&["stays:", "js-test and js-types"]);
    Ok(())
}

#[test]
fn an_early_join_refuses_a_request_that_is_not_open_or_goes_into_another_branch() -> Tested {
    let project = Project::new("batch-early-refused")?;
    let good = project.unread(7, &[(NEW_TEST, &five())])?;
    let closed = Pull {
        state: "closed",
        ..project.unread(8, &[(SUM, breaking_sum())])?
    };
    let elsewhere = Pull {
        branch: "main".into(),
        ..project.unread(9, &[(SUM, breaking_sum())])?
    };
    project.early(&[good, closed, elsewhere])?.stops(&[
        "pull request 8: not-open: ",
        "pull request 9: other-base-branch: ",
    ]);
    Ok(())
}

#[test]
fn every_member_that_may_not_join_is_told_in_one_run_and_nothing_is_checked() -> Tested {
    let project = Project::new("batch-refused")?;
    let good = project.pull(7, &[(NEW_TEST, &five())])?;
    let change = |number: u64| project.pull(number, &[(SUM, &format!("{PLAIN_SUM}// {number}\n"))]);
    let failed = Pull {
        conclusion: "failure",
        ..change(8)?
    };
    let draft = Pull {
        draft: true,
        ..change(9)?
    };
    let elsewhere = Pull {
        branch: "main".into(),
        ..change(10)?
    };
    let nothing = project.pull(11, &[])?;
    let absent = Pull {
        head: "c".repeat(40),
        ..change(12)?
    };
    let unread = project.unread(13, &[("packages/app/six.test.ts", &five())])?;
    let told = project.batch(&[good, failed, draft, elsewhere, nothing, absent, unread])?;
    told.stops(&[
        "pull request 8: refused: job-failed (job js-format), ",
        "hard-eng decide --repo owner/name --pr 8 tells the whole reason",
        "pull request 9: draft: ",
        "pull request 10: other-base-branch: it does not have the base branch of pull request 7.",
        "pull request 11: no-check: ",
        "pull request 12: undecided: ",
        "pull request 13: refused: review-missing. Next step: hard-eng decide --repo owner/name --pr 13 ",
    ]);
    told.lacks(&["pull request 7: ", "stays", "memory booking"]);
    Ok(())
}

#[test]
fn one_wrong_member_stops_the_batch() -> Tested {
    let project = Project::new("batch-one-wrong")?;
    let good = project.pull(7, &[(NEW_TEST, &five())])?;
    let other = project.pull(8, &[(SUM, &format!("{PLAIN_SUM}// 8\n"))])?;
    let wrong = [
        (
            Pull {
                conclusion: "failure",
                ..other.clone()
            },
            "refused: ",
        ),
        (
            Pull {
                draft: true,
                ..other.clone()
            },
            "draft: ",
        ),
        (
            Pull {
                branch: "main".into(),
                ..other.clone()
            },
            "other-base-branch: ",
        ),
        (project.pull(8, &[])?, "no-check: "),
        (
            Pull {
                head: "c".repeat(40),
                ..other
            },
            "undecided: ",
        ),
    ];
    for (pull, word) in wrong {
        let told = project.batch(&[good.clone(), pull])?;
        told.stops(&[&format!("pull request 8: {word}")]);
        told.lacks(&["stays"]);
    }
    let fake = start(&project.base, &[good])?;
    let unread = program()?
        .args(["batch", "--repo", REPO, "--pr", "7", "--pr", "8"])
        .current_dir(&project.root)
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", fake.address())
        .env("GITHUB_TOKEN", "test-token")
        .output()?;
    assert_eq!(unread.status.code(), Some(1));
    has(&text(&unread.stderr), &["pull request 8: unread: "]);
    Ok(())
}

#[test]
fn an_install_that_fails_gives_no_answer_and_blames_no_member() -> Tested {
    let project = Project::new("batch-install")?;
    let lock = project.pull(7, &[("bun.lock", "{\n")])?;
    let test = project.pull(8, &[(NEW_TEST, &five())])?;
    let told = project.batch(&[lock, test])?;
    told.stops(&["no-answer: the checkout or the install of its packages failed for the tree "]);
    told.lacks(&["set-aside", "stays", "fails-alone"]);
    Ok(())
}

#[test]
fn a_run_that_stops_or_gives_no_record_is_no_answer_and_blames_no_member() -> Tested {
    let project = Project::new("batch-no-record")?;
    let writes = "import { test } from \"bun:test\";\nimport { writeFileSync } from \"node:fs\";\ntest(\"writes\", () => {\n  writeFileSync(`${import.meta.dir}/made.txt`, \"made\");\n});\n";
    let test = project.pull(7, &[(NEW_TEST, &five())])?;
    let writer = project.pull(8, &[("packages/app/write.test.ts", writes)])?;
    let told = project.batch(&[test.clone(), writer])?;
    told.stops(&["no-answer: the run gave no record of js-test for the tree "]);
    told.lacks(&["set-aside", "stays", "fails-alone"]);
    let nested = LOCK
        .replace(
            "    \"packages/lone\": {",
            "    \"packages/app/inner\": {\n      \"name\": \"@t/inner\",\n      \"version\": \"1.0.0\",\n    },\n    \"packages/lone\": {",
        )
        .replace(
            "    \"@t/lone\": [",
            "    \"@t/inner\": [\"@t/inner@workspace:packages/app/inner\"],\n\n    \"@t/lone\": [",
        );
    let own_settings = project.pull(7, &[("packages/app/bunfig.toml", "[test]\n")])?;
    let inner = project.pull(
        8,
        &[
            (
                "package.json",
                "{\"name\":\"t\",\"private\":true,\"workspaces\":[\"packages/*\",\"packages/app/inner\"]}\n",
            ),
            ("bun.lock", &nested),
            (
                "packages/app/inner/package.json",
                "{\"name\":\"@t/inner\",\"version\":\"1.0.0\"}\n",
            ),
            ("packages/app/inner/tsconfig.json", SETTINGS),
            ("packages/app/inner/index.ts", "export const inner = 1;\n"),
        ],
    )?;
    let told = project.batch(&[own_settings, inner])?;
    told.stops(&["no-answer: the run of its checks stopped for the tree "]);
    told.lacks(&["set-aside", "stays", "fails-alone"]);
    Ok(())
}

#[test]
fn a_failure_in_a_package_that_no_member_touches_is_a_failure_of_the_base() -> Tested {
    let broken = lone_test("expect(1).toBe(2);");
    let project = Project::with("batch-base-fails", &[(LONE_TEST, &broken)])?;
    let sum = |number, body: &str| project.pull(number, &[(SUM, body)]);
    let first = sum(
        7,
        "export const sum = (a: number, b: number): number => b + a;\n",
    )?;
    let test = project.pull(8, &[(NEW_TEST, &five())])?;
    let told = project.batch(&[first.clone(), test])?;
    told.stops(&["base-fails: js-test over every package fails on the base branch itself"]);
    told.lacks(&["set-aside", "stays"]);
    let conflict = sum(
        9,
        "export const sum = (a: number, b: number): number => a - -b;\n",
    )?;
    let told = project.batch(&[first, conflict])?;
    told.stops(&["base-fails: js-test over every package fails on the base branch itself"]);
    told.lacks(&["stays"]);
    Ok(())
}

#[test]
fn a_member_that_fails_alone_over_every_package_is_not_blamed_on_another() -> Tested {
    let reads = "import { expect, test } from \"bun:test\";\nimport { readFileSync } from \"node:fs\";\ntest(\"reads\", () => {\n  expect(readFileSync(`${import.meta.dir}/../sum/index.ts`, \"utf8\").includes(\"a + b\")).toBe(true);\n});\n";
    let project = Project::with("batch-alone", &[(LONE_TEST, reads)])?;
    let other = "export const sum = (a: number, b: number): number => b + a;\n";
    let bad = project.pull(7, &[(SUM, other)])?;
    let good = project.pull(8, &[(NEW_TEST, &five())])?;
    let told = project.batch(&[bad.clone(), good])?;
    told.stops(&["pull request 7: fails-alone: js-test over every package fails in its own tree"]);
    told.lacks(&["set-aside", "stays", "base-fails"]);
    let no_part = project.pull(8, &[("packages/lone/note.txt", "note\n")])?;
    let repairs = project.pull(9, &[(LONE_TEST, &lone_test("expect(1).toBe(1);"))])?;
    let wrong = test_text("is wrong", "expect(sum(2, 3)).toBe(6);");
    let breaks = project.pull(10, &[(NEW_TEST, &wrong)])?;
    let told = project.batch(&[bad, no_part, repairs, breaks])?;
    told.stops(&["pull request 7: fails-alone: "]);
    told.lacks(&["pull request 8", "stays"]);
    Ok(())
}

#[test]
fn a_member_that_fails_alone_is_told_in_every_place_of_the_list() -> Tested {
    let reads = "import { expect, test } from \"bun:test\";\nimport { readFileSync } from \"node:fs\";\ntest(\"reads\", () => {\n  expect(readFileSync(`${import.meta.dir}/../sum/index.ts`, \"utf8\").includes(\"a + b\")).toBe(true);\n});\n";
    let project = Project::with("batch-alone-last", &[(LONE_TEST, reads)])?;
    let good = project.pull(7, &[(NEW_TEST, &five())])?;
    let other = "export const sum = (a: number, b: number): number => b + a;\n";
    let bad = project.pull(8, &[(SUM, other)])?;
    git(
        &project.root,
        &["checkout", "-q", "--detach", &project.base],
    )?;
    let moved = project.commit(&[("packages/lone/note.txt", "note\n")])?;
    for tip in [&project.base, &moved] {
        let told = project.batch_on(tip, &[good.clone(), bad.clone()])?;
        told.stops(&["pull request 8: fails-alone: js-test over every package"]);
        told.lacks(&["set-aside", "stays"]);
    }
    Ok(())
}

#[test]
fn a_member_in_conflict_that_also_fails_alone_stops_no_batch() -> Tested {
    let project = Project::new("batch-conflict-alone")?;
    let breaks = project.pull(7, &[(SUM, breaking_sum())])?;
    let other = "export const sum = (a: number, b: number): number => b + a;\n";
    let wrong = lone_test("expect(1).toBe(2);");
    let bad = project.pull(8, &[(SUM, other), (LONE_TEST, &wrong)])?;
    let harmless = project.pull(9, &[("packages/lone/note.txt", "note\n")])?;
    let needs = project.pull(10, &[(NEW_TEST, &five())])?;
    let conflict = "set-aside: pull request 8 conflicts";
    let told = project.batch(&[breaks.clone(), bad.clone(), harmless])?;
    told.stays(&["stays: pull requests 7, 9. ", conflict]);
    let told = project.batch(&[breaks, bad, needs])?;
    told.stays(&[
        "stays: pull requests 7. ",
        conflict,
        "set-aside: pull request 10 makes js-test fail",
    ]);
    told.lacks(&["fails-alone"]);
    Ok(())
}

#[test]
fn a_member_that_breaks_two_jobs_with_one_of_several_is_told_with_both_and_as_possible() -> Tested {
    let project = Project::new("batch-possible")?;
    let first = project.pull(7, &[("packages/lone/note.txt", "note\n")])?;
    let caller = format!(
        "{}export const text: number = sum(1, 1);\n",
        test_text("is five", "expect(sum(2, 3)).toBe(5);")
    );
    let second = project.pull(8, &[(NEW_TEST, &caller)])?;
    let text = "export const sum = (a: number, b: number): string => a + b + \"\";\n";
    let old = test_text("is old", "expect(typeof sum(0, 0)).toBe(\"string\");");
    let third = project.pull(9, &[(SUM, text), (OLD_TEST, &old)])?;
    project.batch(&[first, second, third])?.stays(&[
        "stays: pull requests 7, 8. ",
        "set-aside: pull request 9 makes js-test and js-types fail when it is joined with one or more of these, which is possible and not proved: pull request 7, pull request 8.",
    ]);
    Ok(())
}

#[test]
fn a_kept_head_that_is_the_base_itself_is_one_parent() -> Tested {
    let project = Project::new("batch-landed")?;
    let landed = project.pull(7, &[("packages/lone/note.txt", "note\n")])?;
    let next = project.pull(8, &[(NEW_TEST, &five())])?;
    let tip = landed.head.clone();
    let told = project.batch_on(&tip, &[landed, next.clone()])?;
    told.stays(&[&format!(" -p {tip} -p {} -m ", next.head)]);
    Ok(())
}

#[test]
fn a_missing_tool_or_tip_and_a_refusal_from_another_folder_have_a_step_that_helps() -> Tested {
    let project = Project::inside("batch-steps", "site one", &[])?;
    let first = project.pull(7, &[(NEW_TEST, &five())])?;
    let mut second = project.pull(8, &[("packages/lone/note.txt", "note\n")])?;
    let empty = scratch::scratch("batch-steps-no-tools")?;
    for pull in [&first, &second] {
        let mut elsewhere = program()?;
        elsewhere.env("XDG_DATA_HOME", &empty);
        reviewed(elsewhere, &project.root, &pull.base, &pull.head, "[]")?;
    }
    let asked = |fake: &Fake, dir: &Path, more: &[&str]| -> Result<_, Box<dyn Error>> {
        let mut command = program()?;
        command
            .args(["batch", "--repo", REPO, "--pr", "7", "--pr", "8"])
            .args(more)
            .current_dir(dir)
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_API_URL", fake.address())
            .env("GITHUB_TOKEN", "test-token");
        if more.is_empty() {
            command.env("XDG_DATA_HOME", &empty);
        }
        let out = command.output()?;
        assert_eq!(out.status.code(), Some(1));
        Ok(text(&out.stderr))
    };
    let pulls = [first.clone(), second.clone()];
    let fake = start(&project.base, &pulls)?;
    has(
        &asked(&fake, &project.root, &[])?,
        &["no-bun: ", "hard-eng tools install"],
    );
    let elsewhere = pulls.clone().map(|pull| Pull {
        branch: "gone".into(),
        ..pull
    });
    let fake = start(&project.base, &elsewhere)?;
    has(&asked(&fake, &project.root, &[])?, &["no-tip: "]);
    second.conclusion = "failure";
    let fake = start(&project.base, &[first, second])?;
    let root = hard_eng::git::path_text(&project.root)?;
    let step = format!("hard-eng decide --repo {REPO} --pr 8 --root '{root}' tells");
    has(&asked(&fake, &empty, &["--root", root])?, &[&step]);
    Ok(())
}

#[test]
fn a_joined_tree_with_no_test_file_stays_by_its_types_and_says_so() -> Tested {
    let project = Project::with("batch-no-test", &[(OLD_TEST, ""), (LONE_TEST, "")])?;
    let sum = project.pull(7, &[(SUM, &format!("{PLAIN_SUM}export const none = 0;\n"))])?;
    let use_it = "import { sum } from \"@t/sum\";\nexport const five = (): number => sum(2, 3);\n";
    let caller = project.pull(8, &[("packages/app/five.ts", use_it)])?;
    project.batch(&[sum, caller.clone()])?.stays(&[
        "stays: pull requests 7, 8.",
        "no-test: no package of the joined tree has a test file",
    ]);
    let narrow = "export const sum = (a: number): number => a;\n";
    let narrow = project.pull(7, &[(SUM, narrow)])?;
    project
        .batch(&[narrow, caller])?
        .stays(&["set-aside: pull request 8 makes js-types fail"]);
    Ok(())
}

#[test]
fn a_joined_tree_of_packages_with_no_types_is_judged_by_its_tests() -> Tested {
    const JS_SUM: &str = "packages/sum/index.js";
    const JS_TEST: &str = "packages/app/old.test.js";
    let mut project = Project::with(
        "batch-untyped",
        &[
            (SUM, ""),
            (OLD_TEST, ""),
            (LONE_TEST, ""),
            (
                "packages/sum/package.json",
                "{\"name\":\"@t/sum\",\"version\":\"1.0.0\",\"main\":\"index.js\"}\n",
            ),
            (JS_SUM, "export const sum = (a, b) => a + b;\n"),
            (JS_TEST, &test_text("is old", "expect(sum(0, 0)).toBe(0);")),
        ],
    )?;
    let gone: Vec<String> = ["sum", "app", "lone"]
        .iter()
        .flat_map(|package| {
            ["tsconfig.json", "bun.d.ts"].map(|file| format!("packages/{package}/{file}"))
        })
        .collect();
    let gone: Vec<(&str, &str)> = gone.iter().map(|file| (file.as_str(), "")).collect();
    project.base = project.commit(&gone)?;
    let five = "packages/app/new.test.js";
    let caller = project.pull(
        7,
        &[(five, &test_text("is five", "expect(sum(2, 3)).toBe(5);"))],
    )?;
    let note = project.pull(8, &[("packages/lone/note.txt", "note\n")])?;
    project
        .batch(&[caller.clone(), note.clone()])?
        .stays(&["stays: pull requests 7, 8."]);
    let wrong = project.pull(8, &[(JS_SUM, "export const sum = (a, b) => a * b;\n")])?;
    project
        .batch(&[caller, wrong])?
        .stays(&["set-aside: pull request 8 makes js-test fail"]);
    let empty = project.commit(&[(JS_TEST, "")])?;
    let nothing = Project {
        root: project.root.clone(),
        base: empty,
    };
    let one = nothing.pull(7, &[("packages/app/a.js", "export const a = 1;\n")])?;
    let two = nothing.pull(8, &[("packages/lone/note.txt", "note\n")])?;
    nothing
        .batch(&[one, two])?
        .stops(&["no-answer: the run gave no record of js-types"]);
    Ok(())
}

#[test]
fn the_base_is_the_present_tip_of_the_base_branch() -> Tested {
    let project = Project::new("batch-tip")?;
    let first = project.pull(7, &[(NEW_TEST, &five())])?;
    let second = project.pull(8, &[("packages/lone/note.txt", "note\n")])?;
    git(
        &project.root,
        &["checkout", "-q", "--detach", &project.base],
    )?;
    let tip = project.commit(&[(SUM, breaking_sum())])?;
    let pulls = [first, second];
    let told = project.batch_on(&tip, &pulls)?;
    told.stays(&[
        "stays: pull requests 8. ",
        "set-aside: pull request 7 makes js-test fail when it is joined with the base branch.",
        &format!(" -p {tip} -p {} ", pulls[1].head),
    ]);
    project.batch_on(&"c".repeat(40), &pulls)?.stops(&[
        "not-read: the base branch: git reads no commit by the id of the base commit",
        "Next step: fetch that commit with git fetch",
    ]);
    Ok(())
}

#[test]
fn a_batch_in_which_no_member_stays_is_no_success() -> Tested {
    let project = Project::new("batch-none")?;
    let first = project.pull(7, &[(NEW_TEST, &five())])?;
    let more = test_text("is six", "expect(sum(2, 4)).toBe(6);");
    let second = project.pull(8, &[("packages/app/six.test.ts", &more)])?;
    git(
        &project.root,
        &["checkout", "-q", "--detach", &project.base],
    )?;
    let tip = project.commit(&[(SUM, breaking_sum())])?;
    project.batch_on(&tip, &[first, second])?.stops(&[
        "set-aside: pull request 7 makes js-test fail",
        "set-aside: pull request 8 makes js-test fail",
        "nothing-stays: ",
    ]);
    Ok(())
}

#[test]
fn two_pull_requests_with_one_head_are_told() -> Tested {
    let project = Project::new("batch-same-head")?;
    let first = project.pull(7, &[(NEW_TEST, &five())])?;
    let second = Pull {
        number: 8,
        ..first.clone()
    };
    project
        .batch(&[first, second])?
        .stops(&["pull request 7: same-head: ", "pull request 8: same-head: "]);
    Ok(())
}

#[test]
fn a_project_in_a_folder_of_the_repository_is_judged_too() -> Tested {
    let project = Project::inside("batch-folder", "site one", &[])?;
    let first = project.pull(7, &[(NEW_TEST, &five())])?;
    let second = project.pull(8, &[("packages/lone/note.txt", "note\n")])?;
    project
        .batch(&[first, second])?
        .stays(&["stays: pull requests 7, 8."]);
    Ok(())
}

#[test]
fn wrong_words_print_the_usage_of_batch_and_ask_the_host_nothing() -> Tested {
    let fake = start("", &[])?;
    let two = ["--repo", REPO, "--pr", "7", "--pr", "8"];
    let rows: [(&[&str], &str); 10] = [
        (&[], "--repo must be <owner>/<name>"),
        (&["--repo", REPO], "a batch needs two or more --pr"),
        (
            &["--repo", REPO, "--pr", "7"],
            "a batch needs two or more --pr",
        ),
        (
            &["--repo", REPO, "--pr", "7", "--pr", "7"],
            "--pr 7 is given twice",
        ),
        (
            &["--repo", REPO, "--pr", "7", "--pr", "08"],
            "--pr is \"08\"",
        ),
        (&["--repo", REPO, "--pr", "7", "--pr", "0"], "--pr is \"0\""),
        (
            &["--repo", "name", "--pr", "7", "--pr", "8"],
            "--repo must be <owner>/<name>",
        ),
        (&["--root"], "--root has no value"),
        (
            &["--root", "--repo", REPO, "--pr", "7", "--pr", "8"],
            "--root has no value",
        ),
        (&["--wait", "5"], "--wait is not a flag of batch"),
    ];
    let twice = [&two[..], &["--repo", REPO]].concat();
    for (words, wanted) in rows
        .into_iter()
        .chain([(twice.as_slice(), "--repo is given twice")])
    {
        let out = program()?
            .arg("batch")
            .args(words)
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_API_URL", fake.address())
            .env("GITHUB_TOKEN", "test-token")
            .output()?;
        assert_eq!(out.status.code(), Some(2), "{words:?}");
        let err = text(&out.stderr);
        has(
            &err,
            &[
                wanted,
                "usage: hard-eng batch --repo <owner>/<name> --pr <number>",
            ],
        );
    }
    assert_eq!(fake.targets().len(), 0);
    Ok(())
}

#[test]
fn a_failure_beside_ignored_source_files_names_them_and_none_of_them_hides_it() -> Tested {
    let sum = "import { zero } from \"./generated/zero\";\nexport const sum = (a: number, b: number): number => a + b + zero;\n";
    let project = Project::with(
        "batch-generated",
        &[(".gitignore", "node_modules\ngenerated/\n"), (SUM, sum)],
    )?;
    let first = project.pull(7, &[(NEW_TEST, &five())])?;
    let second = project.pull(8, &[(SUM, &format!("{sum}export const none = 0;\n"))])?;
    let pulls = [first, second];
    let fails = "base-fails: js-test and js-types over every package";
    let told = project.batch(&pulls)?;
    told.stops(&[fails]);
    told.lacks(&["ignored-files"]);
    project.write(&[("packages/sum/generated/zero.ts", "export const zero = 0;\n")])?;
    project.batch(&pulls)?.stops(&[
        fails,
        "ignored-files: this working tree holds 1 source file that Git ignores, packages/sum/generated/zero.ts, and the judged trees had none.",
    ]);

    let calc = "packages/lone/calc.ts";
    let source = "export const twice = (a: number): number => a * 2;\n";
    let test = "import { expect, test } from \"bun:test\";\nimport { twice } from \"./calc.js\";\ntest(\"is alone\", () => {\n  expect(twice(2)).toBe(4);\n});\n";
    let project = Project::with(
        "batch-old-output",
        &[
            (".gitignore", "node_modules\n*.js\n"),
            (calc, source),
            (LONE_TEST, test),
        ],
    )?;
    let first = project.pull(7, &[(NEW_TEST, &five())])?;
    let wrong = project.pull(8, &[(calc, &source.replace("* 2", "* 3"))])?;
    project.write(&[(
        "packages/lone/calc.js",
        "export const twice = (a) => a * 2;\n",
    )])?;
    project
        .batch(&[first, wrong])?
        .stops(&["pull request 8: fails-alone: js-test", "ignored-files: "]);
    Ok(())
}
