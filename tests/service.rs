#[path = "command/mod.rs"]
mod command;
mod scratch;

use scratch::scratch;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};

type Tested = Result<(), Box<dyn Error>>;

const CRITERIA: &str = "features/pay/criteria.json";
const SCRIPT: &str = "live/create-order.ts";
const LIB: &str = "live/lib.ts";
const TOOL: &str = "mcp__shop__execute_sql";

const RUNS: &str = r#"import { createOrder } from "./lib";

const calls = [await createOrder(process.env.PAYMENTS_URL!, process.env.HARD_ENG_SERVICE_ENVIRONMENT!)];
for (let line = 1; line <= 30; line += 1) console.log(`line ${line} of the run`);
await Bun.write(process.env.HARD_ENG_SERVICE_REPORT!, JSON.stringify(calls));
"#;

const CALLS: &str = r#"export async function createOrder(url: string, environment: string) {
  const answer = await fetch(`${url}/orders?environment=${environment}`, { method: "POST", body: "private-order-body" });
  return { call: "create order", status: answer.status, ok: answer.status === 201 };
}
"#;

fn script_row(id: &str) -> Value {
    json!({"id": id, "text": "An order reaches the payment service", "proof": {
        "kind": "service", "service": "payments", "environment": "staging", "script": SCRIPT,
    }})
}

fn tool_row(id: &str) -> Value {
    json!({"id": id, "text": "The orders table holds the order", "proof": {
        "kind": "service", "service": "shop", "environment": "staging", "tool": TOOL,
        "input": {"project": "staging-ref", "options": {"read_only": true}},
    }})
}

fn with(mut row: Value, key: &str, value: Value) -> Value {
    row["proof"][key] = value;
    row
}

fn without(mut row: Value, key: &str) -> Value {
    if let Some(proof) = row["proof"].as_object_mut() {
        proof.remove(key);
    }
    row
}

fn criteria(rows: &[Value]) -> String {
    json!({"schema_version": 1, "outcome": "Orders are paid", "scope": "pay", "undo": "revert", "flow": "Orders are paid the same way.", "criteria": rows})
        .to_string()
}

struct Told {
    code: Option<i32>,
    out: String,
}

impl Told {
    fn says(&self, code: i32, texts: &[&str]) {
        assert_eq!(self.code, Some(code), "{}", self.out);
        for text in texts {
            assert!(self.out.contains(text), "no {text:?} in:\n{}", self.out);
        }
    }

    fn lacks(&self, texts: &[&str]) {
        for text in texts {
            assert!(!self.out.contains(text), "{text:?} in:\n{}", self.out);
        }
    }

    fn of(out: Output) -> Result<Told, Box<dyn Error>> {
        Ok(Told {
            code: out.status.code(),
            out: String::from_utf8([out.stdout, out.stderr].concat())?,
        })
    }

    /// The first command in backticks.
    fn command(&self) -> Result<&str, Box<dyn Error>> {
        let found = self.out.split('`').skip(1).step_by(2).next();
        Ok(found.ok_or_else(|| format!("no command in:\n{}", self.out))?)
    }
}

/// A payment service on a loopback port that answers each request with `status`.
struct Service {
    address: String,
    status: Arc<AtomicU16>,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Service {
    fn start() -> Result<Service, Box<dyn Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let service = Service {
            address: format!("http://{}", listener.local_addr()?),
            status: Arc::new(AtomicU16::new(201)),
            seen: Arc::default(),
        };
        let (status, seen) = (Arc::clone(&service.status), Arc::clone(&service.seen));
        std::thread::spawn(move || {
            for mut stream in listener.incoming().map_while(Result::ok) {
                let mut request = [0; 4096];
                let length = stream.read(&mut request).unwrap_or_default();
                let text = String::from_utf8(request[..length].to_vec()).unwrap_or_default();
                let target = text.split_whitespace().nth(1).unwrap_or_default();
                if let Ok(mut seen) = seen.lock() {
                    seen.push(target.to_owned());
                }
                let body = "private-answer-body";
                let _ = write!(
                    stream,
                    "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    status.load(Ordering::SeqCst),
                    body.len()
                );
            }
        });
        Ok(service)
    }

    fn requests(&self) -> Vec<String> {
        self.seen
            .lock()
            .map(|seen| seen.clone())
            .unwrap_or_default()
    }
}

struct Project {
    /// The project folder, which is the top of the repository or a folder in it.
    root: PathBuf,
    base: String,
    service: Service,
}

impl Project {
    /// The base holds no criteria file; the head holds the rows, the script and the file that it imports.
    fn new(name: &str, rows: &[Value]) -> Result<Project, Box<dyn Error>> {
        let project = Project::at_base(name, &[])?;
        project.commit(&[(CRITERIA, &criteria(rows)), (SCRIPT, RUNS), (LIB, CALLS)])?;
        Ok(project)
    }

    fn at_base(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
        Project::inside(name, "", files)
    }

    fn inside(name: &str, folder: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
        let top = scratch(name)?.join("repo");
        let mut project = Project {
            root: top.join(folder),
            base: String::new(),
            service: Service::start()?,
        };
        project.write(&[("AGENTS.md", &hard_eng::install::marked_block())])?;
        project.write(files)?;
        hard_eng::work::tool_command(Path::new("git"), &top)
            .args(["init", "-q", "-b", "main"])
            .output()?;
        project.base = project.commit(&[])?;
        Ok(project)
    }

    fn write(&self, files: &[(&str, &str)]) -> Tested {
        for (path, text) in files {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().ok_or("a file has a folder")?)?;
            fs::write(path, text)?;
        }
        Ok(())
    }

    fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = hard_eng::work::tool_command(Path::new("git"), &self.root)
            .args(["-c", "user.name=fixture"])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(args)
            .output()?;
        if !out.status.success() {
            return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    fn commit(&self, files: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
        self.write(files)?;
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "--allow-empty", "-m", "change"])?;
        self.git(&["rev-parse", "HEAD"])
    }

    fn program(&self) -> Result<Command, Box<dyn Error>> {
        let mut program = command::program()?;
        program
            .current_dir(&self.root)
            .env("PAYMENTS_URL", &self.service.address);
        Ok(program)
    }

    fn ask(&self, words: &[&str]) -> Result<Told, Box<dyn Error>> {
        Told::of(self.program()?.args(words).output()?)
    }

    fn plan(&self, moment: &str) -> Result<Told, Box<dyn Error>> {
        let base = self.base.as_str();
        self.ask(&[
            "plan", "--base", base, "--file", CRITERIA, "--moment", moment,
        ])
    }

    fn verify(&self) -> Result<Told, Box<dyn Error>> {
        self.plan("verify")
    }

    fn service(&self, row: &str) -> Result<Told, Box<dyn Error>> {
        let base = self.base.as_str();
        self.ask(&["service", "--base", base, "--file", CRITERIA, "--row", row])
    }

    /// Runs a printed command word for word, from a folder outside the project.
    fn follow(&self, command: &str) -> Result<Told, Box<dyn Error>> {
        let binary = Path::new(env!("CARGO_BIN_EXE_hard-eng"));
        let folder = hard_eng::git::path_text(binary.parent().ok_or("no folder")?)?;
        let mut shell = Command::new("sh");
        for (name, value) in self.program()?.get_envs() {
            match value {
                Some(value) => shell.env(name, value),
                None => shell.env_remove(name),
            };
        }
        let out = shell
            .args(["-c", command])
            .env("PATH", format!("{folder}:{}", std::env::var("PATH")?))
            .current_dir(self.root.parent().ok_or("no parent")?)
            .output()?;
        Told::of(out)
    }

    /// Each record of a run in the data folder of this test, as its file and its text.
    fn records(&self) -> Result<Vec<(PathBuf, String)>, Box<dyn Error>> {
        let program = self.program()?;
        let data = program
            .get_envs()
            .find(|(name, _)| *name == "XDG_DATA_HOME")
            .and_then(|(_, value)| value)
            .ok_or("no data folder")?;
        let mut found = Vec::new();
        let services = Path::new(data).join("hard-eng/services");
        if !services.is_dir() {
            return Ok(found);
        }
        for folder in fs::read_dir(services)? {
            for entry in fs::read_dir(folder?.path())? {
                let path = entry?.path();
                let text = fs::read_to_string(&path)?;
                found.push((path, text));
            }
        }
        found.sort();
        Ok(found)
    }

    fn hook(&self, input: &Value) -> Result<Told, Box<dyn Error>> {
        let mut child = self
            .program()?
            .arg("hook")
            .env_remove("CLAUDE_PROJECT_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        stdin.write_all(input.to_string().as_bytes())?;
        drop(stdin);
        Told::of(child.wait_with_output()?)
    }

    fn called(&self, tool: &str, input: &Value, response: &Value) -> Value {
        json!({
            "session_id": "session-1", "transcript_path": "/transcripts/one.jsonl",
            "cwd": self.root, "permission_mode": "default", "hook_event_name": "PostToolUse",
            "tool_name": tool, "tool_input": input, "tool_response": response, "tool_use_id": "toolu_1",
        })
    }
}

fn sent() -> Value {
    json!({"project": "staging-ref", "query": "select id from orders", "options": {"read_only": true, "limit": 1}})
}

fn answered() -> Value {
    json!([{"type": "text", "text": "private-row-of-a-customer"}])
}

#[test]
fn a_row_with_no_run_is_refused_and_the_printed_command_proves_it() -> Tested {
    let project = Project::new("service-run", &[script_row("pay")])?;
    project.plan("plan")?.says(0, &["is in form"]);
    let refused = project.verify()?;
    refused.says(
        1,
        &[
            "row 1 (pay): no run against payments (staging) is on record",
            "not verified",
        ],
    );
    assert!(project.service.requests().is_empty());
    let command = refused.command()?.to_owned();
    assert!(command.starts_with("hard-eng service --base "), "{command}");

    let run = project.follow(&command)?;
    run.says(
        0,
        &[
            "passed",
            "1 call",
            "create order",
            "line 11 of the run",
            "line 30 of the run",
        ],
    );
    run.lacks(&["line 10 of the run", "private-answer-body"]);
    assert_eq!(project.service.requests(), ["/orders?environment=staging"]);

    project.verify()?.says(
        0,
        &[
            "row 1 (pay): proved",
            "payments (staging)",
            "verified 1 rows",
        ],
    );
    let records = project.records()?;
    assert_eq!(records.len(), 1, "{records:?}");
    let text = &records[0].1;
    assert!(text.contains("create order"), "{text}");
    for never in ["of the run", "private-order-body", "private-answer-body"] {
        assert!(!text.contains(never), "{text}");
    }

    project.verify()?.says(0, &["stored result"]);
    fs::remove_file(&records[0].0)?;
    project
        .verify()?
        .says(1, &["no run against payments (staging) is on record"]);
    Ok(())
}

#[test]
fn a_later_failed_run_is_never_hidden_by_a_stored_result() -> Tested {
    let project = Project::new("service-failed-later", &[script_row("pay")])?;
    project.service("pay")?.says(0, &["passed"]);
    project.verify()?.says(0, &["verified 1 rows"]);
    project.service.status.store(500, Ordering::SeqCst);
    project
        .service("pay")?
        .says(1, &["the call \"create order\" is not ok"]);
    project.verify()?.says(
        1,
        &[
            "the last run against payments (staging)",
            "failed",
            "create order",
            "`hard-eng service --base ",
        ],
    );
    project.service.status.store(201, Ordering::SeqCst);
    project.service("pay")?.says(0, &["passed"]);
    project.verify()?.says(0, &["verified 1 rows"]);
    Ok(())
}

#[test]
fn only_a_report_with_calls_that_are_all_ok_and_exit_zero_passes() -> Tested {
    let project = Project::new("service-report", &[script_row("pay")])?;
    let write =
        |body: &str| format!("await Bun.write(process.env.HARD_ENG_SERVICE_REPORT!, {body});\n");
    let good = r#"JSON.stringify([{call: "a", status: "created", ok: true}])"#;
    let long = r#"JSON.stringify([{call: "x".repeat(201), status: 1, ok: true}])"#;
    for (script, fault) in [
        ("process.exit(0);\n".to_owned(), "wrote no report"),
        (write("\"[]\""), "names no call"),
        (write("\"{}\""), "not a JSON list of calls"),
        (
            write(r#"JSON.stringify([{call: "a", status: 1}])"#),
            "not a JSON list of calls",
        ),
        (
            write(r#"JSON.stringify([{call: "a", status: 1, ok: true, body: "secret-body"}])"#),
            "not a JSON list of calls",
        ),
        (write(long), "longer than 200 characters"),
        (
            write(r#"JSON.stringify([{call: "a\nb", status: 1, ok: true}])"#),
            "a line end",
        ),
        (
            write(
                r#"JSON.stringify([{call: "a", status: 1, ok: true}, {call: "b", status: 2, ok: false}])"#,
            ),
            "the call \"b\" is not ok",
        ),
        (
            format!("{}process.exit(3);\n", write(good)),
            "ended with exit code 3",
        ),
        (
            "throw new Error(\"boom\");\n".to_owned(),
            "ended with exit code 1",
        ),
    ] {
        project.commit(&[(SCRIPT, &script)])?;
        let run = project.service("pay")?;
        run.says(1, &[fault, "Next step:"]);
        run.lacks(&["passed", "secret-body"]);
        project.verify()?.says(1, &["failed"]);
    }
    project.commit(&[(SCRIPT, &write(good))])?;
    project.service("pay")?.says(0, &["passed"]);
    project.verify()?.says(0, &["verified 1 rows"]);
    Ok(())
}

#[test]
fn a_record_holds_for_a_later_commit_only_while_what_the_script_reads_is_the_same() -> Tested {
    let project = Project::new("service-stale", &[script_row("pay")])?;
    project.service("pay")?.says(0, &["passed"]);
    let work = project.git(&["rev-parse", "HEAD"])?;

    project.commit(&[("notes/unrelated.md", "late\n")])?;
    project.verify()?.says(0, &["row 1 (pay): proved"]);

    project.git(&["checkout", "-q", "-b", "other", &project.base])?;
    let other = project.commit(&[("other.ts", "export const other = 1;\n")])?;
    project.git(&["checkout", "-q", "-b", "rebased", &work])?;
    project.git(&["rebase", "-q", &other])?;
    project
        .ask(&[
            "plan", "--base", &other, "--file", CRITERIA, "--moment", "verify",
        ])?
        .says(0, &["row 1 (pay): proved"]);
    project.git(&["checkout", "-q", "main"])?;

    project.commit(&[(LIB, &format!("{CALLS}// now another field\n"))])?;
    let stale = project.verify()?;
    stale.says(
        1,
        &["is stale", "live/lib.ts changed", "`hard-eng service "],
    );
    project.follow(stale.command()?)?.says(0, &["passed"]);
    project.verify()?.says(0, &["verified 1 rows"]);

    project.commit(&[(SCRIPT, &format!("{RUNS}// another order\n"))])?;
    project
        .verify()?
        .says(1, &["is stale", "live/create-order.ts changed"]);
    Ok(())
}

#[test]
fn a_package_of_the_project_and_a_node_module_are_followed_and_an_unreadable_import_widens()
-> Tested {
    let project = Project::at_base(
        "service-imports",
        &[
            (".gitignore", "node_modules\n"),
            (
                "package.json",
                r#"{"name":"t","private":true,"workspaces":["packages/*"],"dependencies":{"pay-sdk":"1.0.0"}}"#,
            ),
            (
                "packages/money/package.json",
                r#"{"name":"@t/money","version":"1.0.0"}"#,
            ),
            ("packages/money/index.ts", "export const cents = 1;\n"),
        ],
    )?;
    project.write(&[
        ("node_modules/pay-sdk/index.js", "export const sdk = 1;\n"),
        (
            "node_modules/pay-sdk/package.json",
            r#"{"name":"pay-sdk","version":"1.0.0","type":"module"}"#,
        ),
    ])?;
    let script = format!(
        "import {{ join }} from \"path\";\nimport {{ sdk }} from \"pay-sdk\";\nimport {{ cents }} from \"../packages/money/index\";\njoin(\"a\", String(sdk + cents));\n{RUNS}"
    );
    project.commit(&[
        (CRITERIA, &criteria(&[script_row("pay")])),
        (SCRIPT, &script),
        (LIB, CALLS),
    ])?;
    project.service("pay")?.says(0, &["passed"]);
    project.commit(&[("notes/unrelated.md", "late\n")])?;
    project.verify()?.says(0, &["row 1 (pay): proved"]);
    project.commit(&[("packages/money/index.ts", "export const cents = 2;\n")])?;
    project
        .verify()?
        .says(1, &["packages/money/index.ts changed"]);

    let hidden = format!("const name = \"./lib\";\nawait import(name);\n{RUNS}");
    project.commit(&[(SCRIPT, &hidden)])?;
    project.service("pay")?.says(0, &["passed"]);
    project.verify()?.says(0, &["row 1 (pay): proved"]);
    project.commit(&[("notes/unrelated.md", "later\n")])?;
    project.verify()?.says(
        1,
        &[
            "is stale",
            "the imports of live/create-order.ts cannot be followed",
        ],
    );
    Ok(())
}

#[test]
fn production_and_a_row_out_of_form_are_refused_at_the_plan() -> Tested {
    let project = Project::new("service-form", &[script_row("pay")])?;
    let row = || script_row("pay");
    let tool = || tool_row("pay");
    let environment = |name: &str| with(row(), "environment", json!(name));
    for (row, fault) in [
        (
            environment("production"),
            "proof.environment means production",
        ),
        (environment("prod"), "proof.environment means production"),
        (environment("PRD"), "proof.environment means production"),
        (environment("live"), "proof.environment means production"),
        (
            without(row(), "environment"),
            "proof.environment is missing",
        ),
        (without(row(), "service"), "proof.service is missing"),
        (
            with(row(), "due", json!("2027-02-30")),
            "proof.due is not a date",
        ),
        (
            with(row(), "due", json!("next week")),
            "proof.due is not a date",
        ),
        (
            with(row(), "script", json!("../up.ts")),
            "proof.script is not a plain path",
        ),
        (
            with(row(), "script", json!("live/run.sh")),
            "proof.script is not a JavaScript",
        ),
        (
            without(row(), "script"),
            "proof.script or proof.tool is needed",
        ),
        (
            with(row(), "tool", json!(TOOL)),
            "has proof.script and proof.tool",
        ),
        (
            with(row(), "input", json!({})),
            "proof.input goes only with proof.tool",
        ),
        (without(tool(), "input"), "proof.input is missing"),
        (
            with(tool(), "input", json!("select")),
            "proof.input is not a JSON object",
        ),
        (
            with(tool(), "tool", json!("execute_sql")),
            "proof.tool is not the name of an MCP tool",
        ),
        (with(row(), "url", json!("x")), "is not a key of the form"),
    ] {
        project.commit(&[(CRITERIA, &criteria(&[row]))])?;
        project
            .plan("plan")?
            .says(1, &["row 1", fault, "Next step:"]);
    }
    for good in [
        environment("preprod"),
        environment("sandbox-eu"),
        with(row(), "due", json!("2028-02-29")),
        tool(),
    ] {
        project.commit(&[(CRITERIA, &criteria(&[good]))])?;
        project.plan("plan")?.says(0, &["is in form"]);
    }
    project.commit(&[(
        CRITERIA,
        &criteria(&[with(row(), "script", json!("live/not-yet.ts"))]),
    )])?;
    project
        .plan("plan")?
        .says(0, &["waiting: proof.script names live/not-yet.ts"]);
    project
        .verify()?
        .says(1, &["live/not-yet.ts", "this tree does not hold it"]);
    Ok(())
}

#[test]
fn a_due_date_changes_only_the_words_and_check_asks_for_no_record() -> Tested {
    let rows = [
        with(script_row("later"), "due", json!("2999-01-10")),
        with(script_row("late"), "due", json!("2000-01-10")),
    ];
    // The scripts are in the base, so that the check judges only the criteria file.
    let project = Project::at_base("service-due", &[(SCRIPT, RUNS), (LIB, CALLS)])?;
    let pretty = format!("{:#}\n", serde_json::from_str::<Value>(&criteria(&rows))?);
    project.commit(&[(CRITERIA, &pretty)])?;
    project.plan("plan")?.says(0, &["is in form"]);
    let refused = project.verify()?;
    refused.says(
        1,
        &[
            "row 1 (later): no run against payments (staging) is on record; it is due on 2999-01-10",
            "row 2 (late): the run against payments (staging) was due on 2000-01-10, and none is on record",
            "--row later",
            "--row late",
        ],
    );
    let check = project.ask(&["check", "--base", &project.base])?;
    check.says(0, &[]);
    check.lacks(&["payments", "hard-eng service"]);
    project.service("later")?.says(0, &["passed"]);
    project.service("late")?.says(0, &["passed"]);
    project.verify()?.says(0, &["verified 2 rows"]);
    Ok(())
}

#[test]
fn a_row_that_the_base_holds_unchanged_needs_no_run() -> Tested {
    let rows = criteria(&[script_row("pay"), tool_row("orders")]);
    let project = Project::at_base(
        "service-base",
        &[(CRITERIA, &rows), (SCRIPT, RUNS), (LIB, CALLS)],
    )?;
    project.commit(&[(LIB, &format!("{CALLS}// a later change\n"))])?;
    project.verify()?.says(
        0,
        &[
            "row 1 (pay): unchanged since the base, no run needed",
            "row 2 (orders): unchanged since the base, no run needed",
        ],
    );
    let other = with(script_row("pay"), "environment", json!("sandbox"));
    project.commit(&[(CRITERIA, &criteria(&[other, tool_row("orders")]))])?;
    let refused = project.verify()?;
    refused.says(
        1,
        &["row 1 (pay): no run against payments (sandbox) is on record"],
    );
    refused.lacks(&["row 2 (orders): no"]);
    assert!(project.service.requests().is_empty());
    Ok(())
}

#[test]
fn a_record_written_by_hand_for_another_row_or_digest_does_not_count() -> Tested {
    let other = with(script_row("refund"), "environment", json!("sandbox"));
    let project = Project::new("service-forged", &[script_row("pay"), other])?;
    project.service("pay")?.says(0, &["passed"]);
    let of_pay = project.records()?.remove(0);
    project.service("refund")?.says(0, &["passed"]);
    project.verify()?.says(0, &["verified 2 rows"]);
    let of_refund = project
        .records()?
        .into_iter()
        .find(|(path, _)| *path != of_pay.0)
        .ok_or("no second record")?;

    fs::write(&of_refund.0, &of_pay.1)?;
    project
        .verify()?
        .says(1, &["row 2 (refund)", "cannot be read"]);

    let mut record: Value = serde_json::from_str(&of_refund.1)?;
    record["inputs"]["files"][LIB] = json!("0".repeat(64));
    fs::write(&of_refund.0, record.to_string())?;
    project
        .verify()?
        .says(1, &["row 2 (refund)", "is stale", "live/lib.ts changed"]);

    let mut record: Value = serde_json::from_str(&of_refund.1)?;
    record["calls"] = json!([]);
    fs::write(&of_refund.0, record.to_string())?;
    project
        .verify()?
        .says(1, &["row 2 (refund)", "cannot be read"]);

    fs::write(&of_refund.0, "Passed")?;
    project
        .verify()?
        .says(1, &["row 2 (refund)", "cannot be read"]);
    fs::write(&of_refund.0, &of_refund.1)?;
    project.verify()?.says(0, &["verified 2 rows"]);
    Ok(())
}

#[test]
fn the_command_refuses_what_it_cannot_run() -> Tested {
    let pinned = json!({"id": "shown", "text": "Shown", "proof": {"kind": "test", "file": "a.test.ts", "test": "a"}});
    let project = Project::new(
        "service-refusals",
        &[script_row("pay"), tool_row("orders"), pinned],
    )?;
    project
        .service("nope")?
        .says(1, &["holds no row with the ID nope", "Next step:"]);
    project
        .service("shown")?
        .says(1, &["is not a service row", "Next step:"]);
    project.service("orders")?.says(
        1,
        &[
            TOOL,
            "Next step:",
            "agent client",
            "the folder that holds this row",
        ],
    );
    project.write(&[(LIB, "changed and not committed")])?;
    project.service("pay")?.says(
        1,
        &["the working tree is not the tree of HEAD", "Next step:"],
    );
    project
        .ask(&["service", "--row", "pay"])?
        .says(2, &["usage: hard-eng service "]);
    project
        .ask(&["service", "--row", "--base", "HEAD", "--file", CRITERIA])?
        .says(2, &["--row has no value"]);
    assert!(project.service.requests().is_empty());
    assert!(project.records()?.is_empty());
    Ok(())
}

#[test]
fn only_a_finished_call_of_the_tool_with_the_input_of_the_row_is_a_record() -> Tested {
    let project = Project::new("service-tool", &[tool_row("orders")])?;
    let refused = project.verify()?;
    refused.says(
        1,
        &[
            "row 1 (orders): no call of mcp__shop__execute_sql with the input of the row is on record",
            "Next step:",
        ],
    );
    let other = json!({"project": "another-ref", "options": {"read_only": true}});
    project
        .hook(&project.called(TOOL, &other, &answered()))?
        .says(0, &["another input", "no record"]);
    let narrow = json!({"project": "staging-ref", "options": {}});
    project
        .hook(&project.called(TOOL, &narrow, &answered()))?
        .says(0, &["another input"]);
    let error = json!({"content": [], "isError": true});
    project
        .hook(&project.called(TOOL, &sent(), &error))?
        .says(0, &["failed", "no record"]);
    project
        .hook(&project.called(TOOL, &sent(), &Value::Null))?
        .says(0, &["no answer", "no record"]);
    let mut failure = project.called(TOOL, &sent(), &Value::Null);
    failure["hook_event_name"] = json!("PostToolUseFailure");
    failure["error"] = json!("the server said no");
    let told = project.hook(&failure)?;
    told.says(0, &[]);
    assert_eq!(told.out, "");
    let told = project.hook(&project.called("mcp__shop__list_tables", &sent(), &answered()))?;
    told.says(0, &[]);
    assert_eq!(told.out, "");
    assert!(project.records()?.is_empty());
    project.verify()?.says(1, &["no call of"]);

    project
        .hook(&project.called(TOOL, &sent(), &answered()))?
        .says(0, &["PostToolUse", "recorded for row orders"]);
    project
        .verify()?
        .says(0, &["row 1 (orders): proved", TOOL, "verified 1 rows"]);
    let records = project.records()?;
    assert_eq!(records.len(), 1, "{records:?}");
    for never in ["private-row-of-a-customer", "select id"] {
        assert!(!records[0].1.contains(never), "{}", records[0].1);
    }
    project.commit(&[("notes/unrelated.md", "late\n")])?;
    project.verify()?.says(0, &["verified 1 rows"]);
    Ok(())
}

#[test]
fn a_call_from_codex_counts_and_a_row_of_the_base_takes_no_record() -> Tested {
    let project = Project::new("service-codex", &[tool_row("orders")])?;
    let mut call = project.called(
        TOOL,
        &sent(),
        &json!({"content": [{"type": "text", "text": "ok"}], "isError": false}),
    );
    call["turn_id"] = json!("turn-1");
    call["model"] = json!("gpt-5");
    project.hook(&call)?.says(0, &["recorded for row orders"]);
    project.verify()?.says(0, &["verified 1 rows"]);

    let rows = criteria(&[tool_row("orders")]);
    let settled = Project::at_base("service-codex-base", &[(CRITERIA, &rows)])?;
    settled.git(&["update-ref", "refs/remotes/origin/main", &settled.base])?;
    settled.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ])?;
    let before = settled.records()?.len();
    let told = settled.hook(&settled.called(TOOL, &sent(), &answered()))?;
    told.says(0, &[]);
    assert_eq!(told.out, "");
    assert_eq!(settled.records()?.len(), before);
    Ok(())
}

#[test]
fn a_project_in_a_folder_of_the_repository_is_proved_from_its_own_folder() -> Tested {
    let rows = criteria(&[script_row("pay"), tool_row("orders")]);
    let project = Project::inside("service-folder", "apps/shop", &[])?;
    project.commit(&[(CRITERIA, &rows), (SCRIPT, RUNS), (LIB, CALLS)])?;
    project.service("pay")?.says(0, &["passed"]);
    project
        .hook(&project.called(TOOL, &sent(), &answered()))?
        .says(0, &["recorded for row orders"]);
    project.verify()?.says(0, &["verified 2 rows"]);
    let other = json!({"project": "another-ref"});
    let told = project.hook(&project.called(TOOL, &other, &answered()))?;
    told.says(0, &[]);
    assert_eq!(told.out, "");
    project.commit(&[(LIB, &format!("{CALLS}// later\n"))])?;
    project
        .verify()?
        .says(1, &["row 1 (pay)", "live/lib.ts changed"]);
    Ok(())
}

#[test]
fn a_later_failed_call_takes_back_the_record_of_an_earlier_one() -> Tested {
    let project = Project::new("service-tool-failed-later", &[tool_row("orders")])?;
    let done = project.called(TOOL, &sent(), &answered());
    let error = json!({"content": [], "isError": true});
    project.hook(&done)?.says(0, &["recorded for row orders"]);
    project.verify()?.says(0, &["verified 1 rows"]);
    let other = json!({"project": "another-ref", "options": {"read_only": true}});
    let told = project.hook(&project.called(TOOL, &other, &error))?;
    told.says(0, &[]);
    assert_eq!(told.out, "");
    project.verify()?.says(0, &["verified 1 rows"]);

    project
        .hook(&project.called(TOOL, &sent(), &error))?
        .says(0, &["PostToolUse", "failed", "row orders"]);
    project.verify()?.says(
        1,
        &[
            "the last run against shop (staging)",
            "failed",
            "agent client",
            "the folder that holds this row",
        ],
    );
    project.hook(&done)?.says(0, &["recorded for row orders"]);
    project.verify()?.says(0, &["verified 1 rows"]);

    let mut failure = project.called(TOOL, &sent(), &Value::Null);
    failure["hook_event_name"] = json!("PostToolUseFailure");
    failure["error"] = json!("private-reason-of-the-server");
    failure["is_interrupt"] = json!(false);
    if let Some(fields) = failure.as_object_mut() {
        fields.remove("tool_response");
    }
    let told = project.hook(&failure)?;
    told.says(0, &["PostToolUseFailure", "failed", "row orders"]);
    told.lacks(&["private-reason-of-the-server"]);
    project
        .verify()?
        .says(1, &["the last run against shop (staging)", "failed"]);
    Ok(())
}

#[test]
fn a_failed_run_takes_the_place_of_a_pass_also_when_it_writes_a_file_or_spoils_the_report() -> Tested
{
    let script = format!(
        "import {{ appendFileSync, mkdirSync }} from \"node:fs\";\n{RUNS}\
         if (calls[0].status === 500) {{\n  appendFileSync(\"{LIB}\", \"// touched\\n\");\n  process.exit(1);\n}}\n\
         if (calls[0].status === 502) {{\n  const report = process.env.HARD_ENG_SERVICE_REPORT!;\n  require(\"node:fs\").rmSync(report);\n  mkdirSync(report);\n  process.exit(1);\n}}\n"
    );
    let project = Project::new("service-failed-run", &[script_row("pay")])?;
    project.commit(&[(SCRIPT, &script)])?;
    for status in [500, 502] {
        project.service.status.store(201, Ordering::SeqCst);
        project.service("pay")?.says(0, &["passed"]);
        project.verify()?.says(0, &["verified 1 rows"]);
        project.service.status.store(status, Ordering::SeqCst);
        project.service("pay")?.says(1, &["failed"]);
        project.git(&["checkout", "-q", "--", "."])?;
        project
            .verify()?
            .says(1, &["the last run against payments (staging)", "failed"]);
    }
    Ok(())
}

#[test]
fn a_change_of_an_imported_file_that_git_ignores_makes_the_record_stale() -> Tested {
    const GENERATED: &str = "live/generated/client.ts";
    let project = Project::at_base("service-ignored", &[(".gitignore", "live/generated/\n")])?;
    project.write(&[(GENERATED, "export const version = 1;\n")])?;
    let no_text = std::ffi::OsStr::from_bytes(b"live/generated/caf\xe9.png");
    fs::write(project.root.join(no_text), "")?;
    let script =
        format!("import {{ version }} from \"./generated/client\";\nString(version);\n{RUNS}");
    project.commit(&[
        (CRITERIA, &criteria(&[script_row("pay")])),
        (SCRIPT, &script),
        (LIB, CALLS),
    ])?;
    project.service("pay")?.says(0, &["passed"]);
    project.verify()?.says(0, &["verified 1 rows"]);
    project.verify()?.says(0, &["stored result"]);

    project.write(&[(GENERATED, "export const version = 2;\n")])?;
    let stale = project.verify()?;
    stale.says(1, &["is stale", "live/generated/client.ts changed"]);
    project.follow(stale.command()?)?.says(0, &["passed"]);
    project.verify()?.says(0, &["verified 1 rows"]);

    fs::remove_file(project.root.join(GENERATED))?;
    project
        .verify()?
        .says(1, &["is stale", "live/generated/client.ts changed"]);
    project.write(&[(GENERATED, "export const version = 2;\n")])?;
    project.verify()?.says(0, &["verified 1 rows"]);
    Ok(())
}

#[test]
fn a_row_that_only_the_default_branch_holds_is_not_told_as_a_row_of_the_base() -> Tested {
    let project = Project::at_base("service-elsewhere", &[(SCRIPT, RUNS), (LIB, CALLS)])?;
    let landed = project.commit(&[(CRITERIA, &criteria(&[script_row("pay")]))])?;
    project.git(&["update-ref", "refs/remotes/origin/main", &landed])?;
    project.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ])?;
    let told = project.verify()?;
    told.says(
        0,
        &["row 1 (pay): unchanged on the default branch or the base branch of the project, no run needed"],
    );
    told.lacks(&["since the base"]);
    Ok(())
}

#[test]
fn the_folder_of_the_report_is_closed_to_other_users() -> Tested {
    let script = r#"import { statSync } from "node:fs";
import { dirname } from "node:path";

const report = process.env.HARD_ENG_SERVICE_REPORT!;
const mode = (statSync(dirname(report)).mode & 0o777).toString(8);
await Bun.write(report, JSON.stringify([{ call: `mode ${mode}`, status: 1, ok: true }]));
"#;
    let project = Project::new("service-report-folder", &[script_row("pay")])?;
    project.commit(&[(SCRIPT, script)])?;
    project.service("pay")?.says(0, &["passed", "mode 700"]);
    Ok(())
}

/// A script that loads `live/other.cjs` in the given way and reports the value.
fn loading(load: &str) -> String {
    format!(
        "{load}\nawait Bun.write(process.env.HARD_ENG_SERVICE_REPORT!, JSON.stringify([{{ call: `value ${{value}}`, status: 1, ok: true }}]));\n"
    )
}

/// A passed run of the script, then another content of `live/other.cjs` in a later commit.
fn after_a_change_of_the_loaded_file(name: &str, load: &str) -> Result<Told, Box<dyn Error>> {
    let project = Project::new(name, &[script_row("pay")])?;
    let script = loading(load);
    project.commit(&[
        (SCRIPT, script.as_str()),
        ("live/other.cjs", "module.exports = { value: 1 };\n"),
    ])?;
    project.service("pay")?.says(0, &["passed", "value 1"]);
    project.verify()?.says(0, &["verified 1 rows"]);
    project.commit(&[("live/other.cjs", "module.exports = { value: 2 };\n")])?;
    project.verify()
}

#[test]
fn a_file_that_a_script_loads_through_another_form_of_require_makes_the_record_stale() -> Tested {
    let forms = [
        (
            "create",
            "import { createRequire } from \"node:module\";\nconst load = createRequire(import.meta.url);\nconst { value } = load(\"./other.cjs\");",
        ),
        (
            "namespace",
            "import * as tools from \"node:module\";\nconst { value } = tools[\"createRequire\"](import.meta.url)(\"./other.cjs\");",
        ),
        (
            "meta",
            "const { value } = import.meta.require(\"./other.cjs\");",
        ),
        (
            "module",
            "const { value } = module.require(\"./other.cjs\");",
        ),
        (
            "alias",
            "const load = require;\nconst { value } = load(\"./other.cjs\");",
        ),
        (
            "taken",
            "import * as tools from \"node:module\";\nconst { createRequire: make } = tools;\nconst { value } = make(import.meta.url)(\"./other.cjs\");",
        ),
    ];
    for (name, load) in forms {
        let told = after_a_change_of_the_loaded_file(&format!("service-load-{name}"), load)?;
        told.says(
            1,
            &[
                "is stale",
                "the imports of live/create-order.ts cannot be followed",
            ],
        );
    }
    Ok(())
}

#[test]
fn a_require_that_loads_nothing_else_is_followed_to_its_file() -> Tested {
    let load = "declare const require: any;\nconst options = { require: true };\nif (typeof require === \"function\" && require.main === module) String(options.constructor);\nconst where = require.resolve(\"./other.cjs\");\nconst { value } = require(\"./other.cjs\");";
    let told = after_a_change_of_the_loaded_file("service-load-plain", load)?;
    told.says(1, &["is stale", "live/other.cjs changed"]);

    let project = Project::new("service-load-unrelated", &[script_row("pay")])?;
    project.commit(&[
        (SCRIPT, loading(load).as_str()),
        ("live/other.cjs", "module.exports = { value: 1 };\n"),
    ])?;
    project.service("pay")?.says(0, &["passed"]);
    project.commit(&[("notes/unrelated.md", "late\n")])?;
    project.verify()?.says(0, &["verified 1 rows"]);
    Ok(())
}

#[test]
fn a_new_ignored_file_that_an_import_can_mean_makes_the_record_stale() -> Tested {
    let project = Project::new("service-new-ignored", &[script_row("pay")])?;
    project.commit(&[(".gitignore", "*.tsx\nnotes/\n")])?;
    project.service("pay")?.says(0, &["passed"]);
    project.write(&[("notes/later.ts", "export const n = 1;\n")])?;
    project.verify()?.says(0, &["verified 1 rows"]);

    let other = "export async function createOrder() { return { call: \"other file\", status: 500, ok: false }; }\n";
    project.write(&[("live/lib.tsx", other)])?;
    let stale = project.verify()?;
    stale.says(1, &["is stale", "live/lib.tsx changed"]);
    fs::remove_file(project.root.join("live/lib.tsx"))?;
    project.verify()?.says(0, &["verified 1 rows"]);
    Ok(())
}

#[test]
fn an_import_of_a_folder_follows_the_file_that_its_manifest_names() -> Tested {
    let project = Project::new("service-folder-main", &[script_row("pay")])?;
    let script = format!("import {{ cents }} from \"./money\";\nString(cents);\n{RUNS}");
    project.commit(&[
        (SCRIPT, script.as_str()),
        ("live/money/index.ts", "export const cents = 0;\n"),
        ("live/money/package.json", "{\"main\": \"real.ts\"}\n"),
        ("live/money/real.ts", "export const cents = 1;\n"),
    ])?;
    project.service("pay")?.says(0, &["passed"]);
    project.commit(&[("notes/unrelated.md", "late\n")])?;
    project.verify()?.says(0, &["verified 1 rows"]);
    project.commit(&[("live/money/real.ts", "export const cents = 2;\n")])?;
    project
        .verify()?
        .says(1, &["is stale", "live/money/real.ts changed"]);
    Ok(())
}
