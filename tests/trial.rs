mod command;
mod fake_host;
mod scratch;

use fake_host::{Fake, Reply, Seen, serve};
use hard_eng::git::path_text;
use scratch::scratch;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::Instant;

type Tested = Result<(), Box<dyn Error>>;

const REPO: &str = "owner/name";
const PULL: &str = "7";
const RUN: &str = "100";
const BASE: &str = "origin/main";
const PUSH: &str = "git push origin task";

/// What the change of the shared package must reach, stated before any command runs. `app-one` uses the package, `consumer` uses `app-one`, and `app-two` uses neither.
const JOBS: [&str; 11] = [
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
const PACKAGES: [&str; 3] = ["packages/app-one", "packages/consumer", "packages/shared"];
const TESTS: [&str; 5] = [
    "packages/app-one/src/invoice.test.ts",
    "packages/consumer/src/summary.test.ts",
    "packages/shared/src/clock.test.ts",
    "packages/shared/src/money.test.ts",
    "packages/shared/src/round.test.ts",
];
const UNITS: [&str; 1] = ["app-one"];

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ts-workspace");
const WORKFLOW: &str = ".github/workflows/ci.yml";
const WORKFLOW_HEAD: &str = "name: ci
on:
  pull_request:
permissions:
  contents: read
concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: true
jobs:
";
const CHECK_JOB: &str = "  check:
    name: check
    runs-on: ubuntu-24.04
    steps:
      - run: hard-eng check --base \"$BASE_SHA\" --records \"$RUNNER_TEMP\"
";
const VERIFY_JOB: &str = "  verify:
    name: verify
    runs-on: ubuntu-24.04
    steps:
      - run: hard-eng verify --base \"$BASE_SHA\" --records \"$RUNNER_TEMP\"
";

const CRITERIA: &str = "packages/shared/features/half-cent/criteria.json";
const MONEY_TEST: &str = "packages/shared/src/money.test.ts";
const MONEY: &str = "packages/shared/src/money.ts";
const CLOCK: &str = "packages/shared/src/clock.ts";
const LIST: &str = "packages/shared/src/list.ts";
const ROUND: &str = "export function roundHalf(value: number): number {
  return Math.sign(value) * Math.round(Math.abs(value) * (1 + Number.EPSILON));
}
";
const ROUND_TEST: &str = "import { expect, test } from \"bun:test\";
import { roundHalf } from \"./round\";

test(\"a half that a product lost still rounds away from zero\", () => {
  expect(roundHalf(1.005 * 100)).toBe(101);
  expect(roundHalf(-1.005 * 100)).toBe(-101);
});
";
const USE_ROUND: &str = "import { roundHalf } from \"./round\";\n\n";

/// The amount of the regression test. The old code makes 100 cents of it.
const HALF_CENT: &str = "1.005";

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

/// One start of the program.
#[derive(Debug)]
struct Said {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Said {
    fn passed(self) -> Result<Said, Box<dyn Error>> {
        if self.code == Some(0) {
            Ok(self)
        } else {
            Err(format!("{self:?}").into())
        }
    }

    fn all(&self) -> String {
        format!("{}{}", self.out, self.err)
    }
}

/// Runs one step of the path and prints its cost, for `--nocapture`.
fn step(name: &str, command: &mut Command, input: &str) -> Result<Said, Box<dyn Error>> {
    let start = Instant::now();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input.as_bytes())?;
    }
    let Output {
        status,
        stdout,
        stderr,
    } = child.wait_with_output()?;
    let said = Said {
        code: status.code(),
        out: text(&stdout),
        err: text(&stderr),
    };
    println!(
        "step\t{name}\texit {}\t{} ms\t{} out\t{} err",
        said.code.unwrap_or(-1),
        start.elapsed().as_millis(),
        said.out.chars().count(),
        said.err.chars().count(),
    );
    Ok(said)
}

/// One machine: its programs, its data folder, and a home folder whose Bun settings allow no network.
struct Machine {
    top: PathBuf,
}

impl Machine {
    fn new(top: &Path) -> Result<Machine, Box<dyn Error>> {
        let machine = Machine {
            top: top.to_owned(),
        };
        command::link_tools(&machine.data().join("hard-eng/tools"))?;
        // The compiled rules of the scanner, which `tools install` makes on a real machine.
        let scanner = Path::new(command::SCANNERS.1).join("kingfisher");
        let rules = hard_eng::secrets::rules_folder(&machine.data().join("hard-eng"), &scanner);
        fs::create_dir_all(&rules)?;
        fs::write(rules.join("rules.vscdb"), "")?;
        let bun = machine.bun()?;
        let cache = Command::new(&bun)
            .args(["pm", "cache"])
            .env_remove("BUN_OPTIONS")
            .current_dir(FIXTURE)
            .output()?;
        let cache = json!(text(&cache.stdout).trim());
        fs::create_dir_all(machine.home())?;
        fs::write(
            machine.home().join(".bunfig.toml"),
            format!("[install]\noffline = true\n[install.cache]\ndir = {cache}\n"),
        )?;
        Ok(machine)
    }

    fn data(&self) -> PathBuf {
        self.top.join("data")
    }

    fn home(&self) -> PathBuf {
        self.top.join("home")
    }

    /// Every start gets one `PATH` and `TMPDIR`, because the program counts them as inputs of a job.
    fn set(&self, command: &mut Command) -> Tested {
        let programs = Path::new(env!("CARGO_BIN_EXE_hard-eng"))
            .parent()
            .ok_or("no folder")?;
        let path = std::env::var("PATH")?;
        command
            .env("PATH", format!("{}:{path}", path_text(programs)?))
            .env("XDG_DATA_HOME", self.data())
            .env(command::SCANNERS.0, command::SCANNERS.1)
            .env("HOME", self.home())
            .env("TMPDIR", std::env::temp_dir())
            .env_remove("XDG_CONFIG_HOME");
        Ok(())
    }

    fn hard_eng(&self, dir: &Path, words: &[&str]) -> Result<Command, Box<dyn Error>> {
        let mut command = command::program()?;
        self.set(command.args(words).current_dir(dir))?;
        Ok(command)
    }

    /// A shell that finds `hard-eng` on its `PATH`, as an agent client and a CI step do.
    fn shell(&self, dir: &Path, line: &str) -> Result<Command, Box<dyn Error>> {
        let mut command = Command::new("sh");
        command.args(["-c", line]).current_dir(dir).env_clear();
        self.set(&mut command)?;
        Ok(command)
    }

    fn bun(&self) -> Result<PathBuf, Box<dyn Error>> {
        let out = self
            .hard_eng(Path::new(FIXTURE), &["tools", "path", "bun"])?
            .output()?;
        if !out.status.success() {
            return Err(
                format!("run `hard-eng tools install` first: {}", text(&out.stderr)).into(),
            );
        }
        Ok(PathBuf::from(text(&out.stdout).trim()))
    }

    /// Installs the locked packages from the cache of the machine.
    fn install_packages(&self, project: &Path) -> Tested {
        let mut install = Command::new(self.bun()?);
        install
            .args(["install", "--frozen-lockfile", "--ignore-scripts"])
            .arg("--backend=copyfile")
            .env_clear()
            .current_dir(project);
        self.set(&mut install)?;
        let out = install.output()?;
        if !out.status.success() {
            let why = text(&out.stderr);
            return Err(format!(
                "run `bun install --frozen-lockfile` in {FIXTURE} once, which fills the cache: {why}"
            )
            .into());
        }
        Ok(())
    }
}

fn copy_tree(from: &Path, to: &Path) -> Tested {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_name() == "node_modules" {
            continue;
        }
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// The remote of an installed project, made once for every case of this file.
fn installed_remote() -> Result<&'static Path, Box<dyn Error>> {
    static MADE: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    match MADE.get_or_init(|| install_project().map_err(|error| error.to_string())) {
        Ok(remote) => Ok(remote),
        Err(why) => Err(why.clone().into()),
    }
}

fn install_project() -> Result<PathBuf, Box<dyn Error>> {
    let top = scratch("trial-remote")?;
    let machine = Machine::new(&top)?;
    let (project, remote) = (top.join("project"), top.join("remote.git"));
    copy_tree(Path::new(FIXTURE), &project)?;
    write(
        &project,
        WORKFLOW,
        &format!("{WORKFLOW_HEAD}{CHECK_JOB}{VERIFY_JOB}"),
    )?;
    write(&project, "tools.lock.json", "{}\n")?;
    let said = step(
        "install",
        &mut machine.hard_eng(&project, &["install"])?,
        "",
    )?
    .passed()?;
    let wrote = "hard-eng install: wrote AGENTS.md, .claude/settings.json, .codex/hooks.json, .agents/hooks.json";
    assert_eq!(said.out.lines().next(), Some(wrote));
    let agents = fs::read_to_string(project.join("AGENTS.md"))?;
    assert!(agents.contains(include_str!("../text/block.md").trim()));
    git(&project, &["init", "-q", "-b", "main"])?;
    git(&project, &["add", "-A"])?;
    git(&project, &["commit", "-q", "-m", "project"])?;
    git(&top, &["clone", "-q", "--bare", "project", "remote.git"])?;
    Ok(remote)
}

fn write(root: &Path, relative: &str, body: &str) -> Tested {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    Ok(fs::write(path, body)?)
}

fn criteria() -> String {
    let proof = json!({
        "kind": "regression",
        "file": MONEY_TEST,
        "test": "an amount keeps half a cent",
        "fixes": [MONEY],
        "same_cause": ["float-money"],
    });
    json!({
        "schema_version": 1,
        "outcome": "An amount never loses half a cent",
        "scope": "The shared package",
        "undo": "Revert the two commits",
        "criteria": [{"id": "half-cent-is-kept", "text": "1.005 becomes 101 cents", "proof": proof}],
    })
    .to_string()
}

/// The stages of the path, in the order in which a change meets them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Guard,
    TurnEnd,
    Check,
    Verify,
    Plan,
    Review,
    Decide,
}

#[derive(Debug)]
struct Refusal {
    stage: Stage,
    why: String,
}

/// The host that allowed the change, or the first refusal.
type Walked = Result<Host, Refusal>;

/// One change on its way from the first edit to the base branch.
struct Trial {
    machine: Machine,
    project: PathBuf,
    remote: PathBuf,
    base: String,
}

impl Trial {
    fn new(name: &str) -> Result<Trial, Box<dyn Error>> {
        let shared = installed_remote()?;
        let top = scratch(name)?;
        let (project, remote) = (top.join("project"), top.join("remote.git"));
        git(
            &top,
            &["clone", "-q", "--bare", path_text(shared)?, "remote.git"],
        )?;
        git(&top, &["clone", "-q", "remote.git", "project"])?;
        git(&project, &["switch", "-q", "-c", "task"])?;
        let machine = Machine::new(&top)?;
        machine.install_packages(&project)?;
        let base = git(&project, &["rev-parse", BASE])?;
        Ok(Trial {
            machine,
            project,
            remote,
            base,
        })
    }

    fn edit(&self, file: &str, from: &str, to: &str) -> Tested {
        let old = fs::read_to_string(self.project.join(file))?;
        let new = old.replacen(from, to, 1);
        assert_ne!(old, new, "{from:?} is not in {file}");
        write(&self.project, file, &new)
    }

    fn append(&self, file: &str, more: &str) -> Tested {
        let old = fs::read_to_string(self.project.join(file))?;
        write(&self.project, file, &format!("{old}{more}"))
    }

    fn commit(&self, message: &str) -> Tested {
        git(&self.project, &["add", "-A"])?;
        git(&self.project, &["commit", "-q", "-m", message])?;
        Ok(())
    }

    /// The change: a test that fails on the old code, then the fix in four files of the shared package.
    fn change(&self, amount: &str) -> Tested {
        write(&self.project, CRITERIA, &criteria())?;
        self.hard_eng("plan, before the work", &self.plan_words("plan"))?
            .passed()?;
        self.append(
            MONEY_TEST,
            &format!(
                "\ntest(\"an amount keeps half a cent\", () => {{\n  expect(toCents({amount})).toBe(101);\n}});\n"
            ),
        )?;
        self.commit("Test: an amount keeps half a cent")?;
        write(&self.project, "packages/shared/src/round.ts", ROUND)?;
        write(
            &self.project,
            "packages/shared/src/round.test.ts",
            ROUND_TEST,
        )?;
        self.edit(MONEY, "Math.round(", "roundHalf(")?;
        self.edit(MONEY, "", USE_ROUND)?;
        self.edit(CLOCK, "Math.round(", "roundHalf(")?;
        self.edit(CLOCK, "", USE_ROUND)?;
        self.append(
            "packages/shared/src/index.ts",
            "export { roundHalf } from \"./round\";\n",
        )?;
        self.commit("Fix: a half that floating point lost is kept")
    }

    fn hard_eng(&self, name: &str, words: &[&str]) -> Result<Said, Box<dyn Error>> {
        step(name, &mut self.machine.hard_eng(&self.project, words)?, "")
    }

    fn plan_words<'a>(&self, moment: &'a str) -> [&'a str; 7] {
        [
            "plan", "--base", BASE, "--file", CRITERIA, "--moment", moment,
        ]
    }

    /// Starts the command that `install` wrote for this event, as the agent client does.
    fn hook(&self, event: &str, more: Value) -> Result<Value, Box<dyn Error>> {
        let settings = fs::read(self.project.join(".claude/settings.json"))?;
        let settings: Value = serde_json::from_slice(&settings)?;
        let line = settings["hooks"][event][0]["hooks"][0]["command"]
            .as_str()
            .ok_or("install wrote no hook")?;
        let mut input = json!({
            "hook_event_name": event,
            "cwd": self.project,
            "session_id": "one",
            "stop_hook_active": false,
        });
        if let (Some(input), Value::Object(more)) = (input.as_object_mut(), more) {
            input.extend(more);
        }
        let mut shell = self.machine.shell(&self.project, line)?;
        shell.env("CLAUDE_PROJECT_DIR", &self.project);
        let said = step(event, &mut shell, &input.to_string())?.passed()?;
        if said.out.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_str(&said.out)?)
    }

    /// The words that the guard gives for a command that it refuses.
    fn guard(&self, line: &str) -> Result<Option<String>, Box<dyn Error>> {
        let input = json!({"tool_name": "Bash", "tool_input": {"command": line}});
        let answer = self.hook("PreToolUse", input)?;
        if answer.is_null() {
            return Ok(None);
        }
        let answer = &answer["hookSpecificOutput"];
        assert_eq!(answer["permissionDecision"], "deny", "{answer}");
        let reason = answer["permissionDecisionReason"].as_str();
        Ok(Some(reason.ok_or("no reason")?.to_owned()))
    }

    /// The words that block the turn end.
    fn turn_end(&self) -> Result<Option<String>, Box<dyn Error>> {
        let answer = self.hook("Stop", json!({}))?;
        if let Some(told) = answer["systemMessage"].as_str() {
            assert!(
                told.contains(" Still owed: js-test, ")
                    && told.contains("`hard-eng verify --base "),
                "{told}"
            );
            return Ok(None);
        }
        if answer.is_null() {
            return Ok(None);
        }
        assert_eq!(answer["decision"], "block", "{answer}");
        let reason = answer["reason"].as_str();
        Ok(Some(reason.ok_or("no reason")?.to_owned()))
    }

    /// A recorded reply with no finding, for the diff that the brief of HEAD names.
    fn reviewed(&self) -> Result<PathBuf, Box<dyn Error>> {
        let brief = self.hard_eng("review, the brief", &["review", "--base", BASE])?;
        assert!(brief.out.starts_with("Review brief: "), "{brief:?}");
        let head = git(&self.project, &["rev-parse", "HEAD"])?;
        let diff = format!("{}..{head}", self.base);
        assert!(brief.out.contains(&format!("\"diff\":\"{diff}\"")));
        let (_, file) = brief
            .out
            .split_once("\nChanged files:\n  ")
            .ok_or("no changed file")?;
        let file = file.lines().next().ok_or("no name")?;
        let line = changed_line(&git(&self.project, &["diff", "-U0", &diff, "--", file])?)?;
        let reply = self.machine.top.join("reply.json");
        let end = hard_eng::tools::sha256_hex(format!("end of {diff}").as_bytes());
        let end = end.chars().take(12).collect::<String>();
        fs::write(
            &reply,
            json!({"diff": diff, "end": end, "findings": [], "checked": [format!("{file}:{line}")]})
                .to_string(),
        )?;
        Ok(reply)
    }

    fn hand_in(&self, reply: &Path) -> Result<Said, Box<dyn Error>> {
        let words = ["review", "--base", BASE, "--reply", path_text(reply)?];
        self.hard_eng("review, the reply", &words)
    }

    /// Takes the change through each stage up to `decide` and stops at the first refusal.
    fn walk(&self, command: &str, reply: Option<&Path>) -> Result<Walked, Box<dyn Error>> {
        let refused = |stage: Stage, why: String| Ok(Err(Refusal { stage, why }));
        if let Some(why) = self.guard(command)? {
            return refused(Stage::Guard, why);
        }
        if let Some(why) = self.turn_end()? {
            return refused(Stage::TurnEnd, why);
        }
        for (stage, words) in [
            (Stage::Check, &["check", "--base", BASE][..]),
            (Stage::Verify, &["verify", "--base", BASE]),
            (Stage::Plan, &self.plan_words("verify")),
        ] {
            let said = self.hard_eng(words[0], words)?;
            if said.code != Some(0) {
                return refused(stage, said.all());
            }
        }
        let made = match reply {
            Some(reply) => reply.to_owned(),
            None => self.reviewed()?,
        };
        let said = self.hand_in(&made)?;
        if said.code != Some(0) {
            return refused(Stage::Review, said.all());
        }
        assert!(said.out.starts_with("hard-eng review: clean\n"), "{said:?}");
        let host = self.host()?;
        let said = self.decide(&host)?;
        if said.code != Some(0) {
            return refused(Stage::Decide, said.all());
        }
        Ok(Ok(host))
    }

    /// Pushes the branch, runs its workflow and serves the answers of the host.
    fn host(&self) -> Result<Host, Box<dyn Error>> {
        git(&self.project, &["push", "-q", "--force", "origin", "task"])?;
        let head = git(&self.remote, &["rev-parse", "refs/heads/task"])?;
        let workflow = git(&self.remote, &["show", &format!("{head}:{WORKFLOW}")])?;
        let workflow: Value = yaml_serde::from_str(&workflow)?;
        let jobs = workflow["jobs"].as_object().ok_or("no jobs")?;
        let jobs: Result<Vec<HostJob>, _> = jobs
            .iter()
            .map(|(name, job)| self.ci_job(name, job, &head))
            .collect();
        Ok(Host {
            remote: self.remote.clone(),
            base: self.base.clone(),
            head,
            jobs: jobs?,
        })
    }

    /// A clean clone of the remote at one commit, with its packages, as a CI job makes it.
    fn runner(&self, name: &str, commit: &str) -> Result<PathBuf, Box<dyn Error>> {
        let checkout = self.machine.top.join(format!("runner-{name}"));
        fs::create_dir(&checkout)?;
        git(&checkout, &["clone", "-q", path_text(&self.remote)?, "."])?;
        git(&checkout, &["checkout", "-q", "--detach", commit])?;
        self.machine.install_packages(&checkout)?;
        Ok(checkout)
    }

    fn ci_job(&self, name: &str, job: &Value, head: &str) -> Result<HostJob, Box<dyn Error>> {
        let line = job["steps"][0]["run"].as_str().ok_or("no run step")?;
        let records = self.machine.top.join(format!("records-{name}"));
        let mut shell = self.machine.shell(&self.runner(name, head)?, line)?;
        shell
            .env("CI", "true")
            .env("GITHUB_ACTIONS", "true")
            .env(
                "GITHUB_WORKFLOW_REF",
                format!("{REPO}/{WORKFLOW}@refs/pull/{PULL}/merge"),
            )
            .env("GITHUB_RUN_ID", RUN)
            .env("GITHUB_RUN_ATTEMPT", "1")
            .env("GITHUB_SHA", head)
            .env("BASE_SHA", &self.base)
            .env("RUNNER_TEMP", &records);
        step(&format!("CI job {name}"), &mut shell, "")?.passed()?;
        Ok(HostJob {
            name: name.to_owned(),
            archive: archive(&records)?,
        })
    }

    /// A command that asks the host, with the token of the person.
    fn ask(&self, dir: &Path, words: &[&str], fake: &Fake) -> Result<Command, Box<dyn Error>> {
        let mut command = self.machine.hard_eng(dir, words)?;
        command
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_API_URL", fake.address())
            .env("GITHUB_TOKEN", "test-token");
        Ok(command)
    }

    /// The stage list of the push to the base branch, printed in a CI job.
    fn stage(&self, landed: &str, fake: &Fake) -> Result<String, Box<dyn Error>> {
        let event = self.machine.top.join("event.json");
        let ends = json!({"before": self.base, "after": landed});
        fs::write(&event, ends.to_string())?;
        let words = [
            "stage",
            "--root",
            ".",
            "--base",
            &self.base,
            "--base-branch",
            "main",
        ];
        let mut stage = self.ask(&self.runner("stage", landed)?, &words, fake)?;
        stage
            .env("CI", "true")
            .env("GITHUB_EVENT_NAME", "push")
            .env("GITHUB_EVENT_PATH", &event)
            .env("GITHUB_REF", "refs/heads/main")
            .env("GITHUB_REPOSITORY", REPO)
            .env("GITHUB_RUN_ID", "200")
            .env("GITHUB_SHA", landed);
        Ok(step("stage", &mut stage, "")?.passed()?.out)
    }

    fn decide(&self, host: &Host) -> Result<Said, Box<dyn Error>> {
        let fake = host.start()?;
        let words = ["decide", "--repo", REPO, "--pr", PULL];
        let said = step("decide", &mut self.ask(&self.project, &words, &fake)?, "")?;
        assert!(fake.targets().iter().all(|call| !is_put(call)));
        Ok(said)
    }
}

/// The JSON files of a records folder, as the upload step of a workflow keeps them.
fn archive(records: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for tree in fs::read_dir(records)? {
        let tree = tree?.path();
        for file in fs::read_dir(&tree)? {
            let path = file?.path();
            if path.extension().is_some_and(|end| end == "json") {
                let name = path_text(path.strip_prefix(records)?)?.to_owned();
                writer.start_file(name, zip::write::SimpleFileOptions::default())?;
                writer.write_all(&fs::read(&path)?)?;
            }
        }
    }
    Ok(writer.finish()?.into_inner())
}

#[derive(Clone)]
struct HostJob {
    name: String,
    archive: Vec<u8>,
}

/// A stand-in for the REST answers of the host. The bare remote is its memory: the request is merged once `main` moved.
#[derive(Clone)]
struct Host {
    remote: PathBuf,
    base: String,
    head: String,
    jobs: Vec<HostJob>,
}

fn is_put(call: &Seen) -> bool {
    call.request.starts_with("PUT ")
}

impl Host {
    fn start(&self) -> Result<Fake, Box<dyn Error>> {
        let host = self.clone();
        Ok(serve(move |call, port| {
            host.answer(call, port).unwrap_or_else(|_| Reply::missing())
        })?)
    }

    fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        git(&self.remote, args)
    }

    fn tree(&self, commit: &str) -> Result<String, Box<dyn Error>> {
        self.git(&["rev-parse", &format!("{commit}^{{tree}}")])
    }

    /// The squash merge of the host: one commit with the tree of the head on the base.
    fn land(&self, call: &Seen) -> Result<Reply, Box<dyn Error>> {
        let (_, body) = call.request.split_once("\r\n\r\n").ok_or("no body")?;
        let asked: Value = serde_json::from_str(body)?;
        assert_eq!(asked, json!({"sha": self.head, "merge_method": "squash"}));
        let tree = self.tree(&self.head)?;
        let landed = self.git(&["commit-tree", &tree, "-p", &self.base, "-m", "Fix (#7)"])?;
        self.git(&["update-ref", "refs/heads/main", &landed, &self.base])?;
        Ok(Reply::json(&json!({"merged": true, "sha": landed})))
    }

    fn answer(&self, call: &Seen, port: u16) -> Result<Reply, Box<dyn Error>> {
        let path = call.target.split('?').next().unwrap_or_default();
        if let Some(at) = path.strip_prefix("/blob/") {
            let job = self.jobs.get(at.parse::<usize>()?).ok_or("no archive")?;
            return Ok(Reply::bytes(job.archive.clone()));
        }
        let rest = path
            .strip_prefix(&format!("/repos/{REPO}"))
            .ok_or("another repository")?;
        if is_put(call) {
            assert_eq!(rest, format!("/pulls/{PULL}/merge"));
            return self.land(call);
        }
        let tip = self.git(&["rev-parse", "refs/heads/main"])?;
        let is_merged = tip != self.base;
        let run: u64 = RUN.parse()?;
        let repo = json!({"id": 1, "full_name": REPO});
        let pull = json!({
            "number": PULL.parse::<u64>()?,
            "state": if is_merged { "closed" } else { "open" },
            "draft": false,
            "merged": is_merged,
            "mergeable_state": "clean",
            "merged_at": is_merged.then_some("2026-01-01T00:00:00Z"),
            "merge_commit_sha": tip,
            "head": {"ref": "task", "sha": self.head, "repo": repo},
            "base": {"ref": "main", "sha": self.base, "repo": repo},
        });
        if let Some(asked) = rest.strip_prefix("/git/commits/") {
            let tree = self.tree(asked)?;
            return Ok(Reply::json(&json!({"sha": asked, "tree": {"sha": tree}})));
        }
        if rest == format!("/commits/{tip}/pulls") {
            return Ok(Reply::json(&json!([pull])));
        }
        if let Some(id) = rest
            .strip_prefix("/actions/artifacts/")
            .and_then(|rest| rest.strip_suffix("/zip"))
        {
            let to = format!("http://127.0.0.1:{port}/blob/{id}");
            return Ok(Reply::redirect(to));
        }
        if rest == format!("/compare/{}...{}", self.base, self.head) {
            let shared = self.git(&["merge-base", &self.base, &self.head])?;
            let compared = json!({
                "status": "ahead",
                "behind_by": 0,
                "base_commit": {"sha": self.base},
                "merge_base_commit": {"sha": shared},
            });
            return Ok(Reply::json(&compared));
        }
        let list = |name: &str, items: Vec<Value>| {
            Reply::json(&json!({"total_count": items.len(), name: items}))
        };
        Ok(match rest {
            "/pulls/7" => Reply::json(&pull),
            "/git/ref/heads/main" => Reply::json(&json!({
                "ref": "refs/heads/main",
                "object": {"type": "commit", "sha": tip},
            })),
            "/actions/runs" => list(
                "workflow_runs",
                vec![json!({
                    "id": run, "path": WORKFLOW, "event": "pull_request", "run_attempt": 1,
                    "head_sha": self.head, "head_branch": "task",
                    "status": "completed", "conclusion": "success",
                    "repository": repo, "head_repository": repo,
                    "head_commit": {"id": self.head, "tree_id": self.tree(&self.head)?},
                    "pull_requests": if is_merged { Vec::new() } else { vec![json!({
                        "number": PULL.parse::<u64>()?,
                        "head": {"ref": "task", "sha": self.head},
                        "base": {"ref": "main", "sha": self.base},
                    })] },
                })],
            ),
            "/actions/runs/100/attempts/1/jobs" => list(
                "jobs",
                self.jobs
                    .iter()
                    .map(|job| {
                        json!({
                            "name": job.name, "run_id": run, "run_attempt": 1,
                            "head_sha": self.head, "head_branch": "task",
                            "status": "completed", "conclusion": "success",
                            "steps": [{"name": "Run", "number": 1, "status": "completed", "conclusion": "success"}],
                        })
                    })
                    .collect(),
            ),
            "/actions/runs/100/artifacts" => list(
                "artifacts",
                self.jobs
                    .iter()
                    .enumerate()
                    .map(|(id, job)| {
                        json!({
                            "id": id, "name": format!("records-{}-1", job.name), "expired": false,
                            "workflow_run": {
                                "id": run, "head_sha": self.head, "head_branch": "task",
                                "repository_id": 1, "head_repository_id": 1,
                            },
                        })
                    })
                    .collect(),
            ),
            _ => Reply::missing(),
        })
    }
}

fn listed(said: &Said, list: &str, key: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let value: Value = serde_json::from_str(&said.out)?;
    let items = value[list].as_array().ok_or("no list")?;
    Ok(items
        .iter()
        .filter_map(|item| item[key].as_str().map(str::to_owned))
        .collect())
}

#[test]
fn one_change_goes_from_the_first_edit_to_the_base_branch() -> Tested {
    let trial = Trial::new("trial-clean")?;
    trial.change(HALF_CENT)?;

    let jobs = trial.hard_eng("jobs", &["jobs", "--base", BASE])?;
    assert_eq!(listed(&jobs, "jobs", "job")?, JOBS);
    let units = trial.hard_eng("units", &["units", "--base", BASE])?;
    assert_eq!(listed(&units, "units", "name")?, UNITS);

    let host = trial.walk(PUSH, None)?.map_err(|no| format!("{no:?}"))?;

    let again = trial.hard_eng("check, unchanged", &["check", "--base", BASE])?;
    let reach = format!("7 changed files, {} packages)", PACKAGES.len());
    assert!(again.out.contains(&reach), "{again:?}");

    let tree = git(&trial.project, &["rev-parse", "HEAD^{tree}"])?;
    let records = trial.machine.data().join("hard-eng/records").join(&tree);
    let ran = hard_eng::report::junit_ran_files(&records.join("js-test.junit.xml"))?;
    assert_eq!(ran, TESTS.map(str::to_owned).into());
    let owners: BTreeSet<&str> = ran
        .iter()
        .filter_map(|file| file.split_once("/src/").map(|(package, _)| package))
        .collect();
    assert_eq!(owners, PACKAGES.into());

    let fake = host.start()?;
    let words = ["merge", "--repo", REPO, "--pr", PULL, "--method", "squash"];
    let mut merge = trial.ask(&trial.project, &words, &fake)?;
    let merged = step("merge", &mut merge, "")?.passed()?;
    assert_eq!(fake.targets().iter().filter(|call| is_put(call)).count(), 1);
    let landed = git(&trial.remote, &["rev-parse", "main"])?;
    assert_ne!(landed, trial.base);
    assert_eq!(host.tree("main")?, tree);
    assert!(merged.out.contains(&landed), "{merged:?}");

    let stage = trial.stage(&landed, &fake)?;
    assert!(
        stage.contains(&format!("\npushed tree: {tree}\n")),
        "{stage}"
    );
    let stage_jobs: Vec<&str> = stage
        .lines()
        .filter_map(|line| line.strip_prefix("job ")?.split_once(": "))
        .map(|(job, _)| job)
        .collect();
    assert_eq!(stage_jobs, JOBS);
    for job in [
        "js-format",
        "js-lint",
        "switch-offs-added",
        "own-rules",
        "js-types",
        "secrets",
        "risky-code",
    ] {
        let line = format!("\nkey {job}: key equal: yes\n");
        assert!(stage.contains(&line), "{line} is not in {stage}");
    }
    Ok(())
}

/// The first refusal of a change that must not pass.
fn refusal(walked: Walked) -> Result<(Stage, String), Box<dyn Error>> {
    match walked {
        Ok(_) => Err("no stage refused the planted fault".into()),
        Err(Refusal { stage, why }) => {
            println!("{why}");
            Ok((stage, why))
        }
    }
}

#[test]
fn a_hook_skip_is_refused_by_the_guard() -> Tested {
    let trial = Trial::new("trial-guard")?;
    trial.change(HALF_CENT)?;
    let (stage, why) = refusal(trial.walk("git push --no-verify origin task", None)?)?;
    assert_eq!(stage, Stage::Guard);
    assert!(why.contains("--no-verify"), "{why}");
    Ok(())
}

#[test]
fn a_bad_added_line_is_refused_at_the_turn_end() -> Tested {
    let trial = Trial::new("trial-turn-end")?;
    trial.change(HALF_CENT)?;
    for (line, found) in [
        (
            "export const   wide = 1;",
            "list.ts format: not in the standard format. `hard-eng format` with the same --base repairs it (js-format)",
        ),
        (
            "export const loose: any = 1;",
            "list.ts:24 typescript(no-explicit-any): ",
        ),
        (
            "export const wrong: number = \"one\";",
            "list.ts:24 TS2322: Type 'string' is not assignable to type 'number'. (js-types)",
        ),
    ] {
        trial.append(LIST, &format!("{line}\n"))?;
        let (stage, why) = refusal(trial.walk(PUSH, None)?)?;
        assert_eq!(stage, Stage::TurnEnd);
        assert!(why.contains(found), "{found:?} is not in {why}");
        git(&trial.project, &["checkout", "-q", "--", LIST])?;
    }
    Ok(())
}

/// Only `consumer` shows an amount without cents, and it uses the shared package through `app-one`.
#[test]
fn a_failing_test_of_a_dependent_package_is_refused_by_verify() -> Tested {
    let trial = Trial::new("trial-verify")?;
    trial.change(HALF_CENT)?;
    trial.edit(
        MONEY,
        "return `${sign}${whole}.${fraction}`;",
        "return fraction === \"00\" ? `${sign}${whole}` : `${sign}${whole}.${fraction}`;",
    )?;
    trial.commit("Whole amounts show no cents")?;
    let (stage, why) = refusal(trial.walk(PUSH, None)?)?;
    assert_eq!(stage, Stage::Verify);
    let found = "packages/consumer/src/summary.test.ts:4 failed test: a summary lists each line, the count and the total: expect(";
    assert!(why.contains(found), "{why}");
    assert!(why.contains(" 1 failed: js-test"), "{why}");
    Ok(())
}

#[test]
fn a_regression_test_that_passes_before_the_fix_is_refused_by_plan() -> Tested {
    let trial = Trial::new("trial-plan")?;
    trial.change("1.006")?;
    let (stage, why) = refusal(trial.walk(PUSH, None)?)?;
    assert_eq!(stage, Stage::Plan);
    assert!(
        why.contains("the test passes, so it does not catch the fault"),
        "{why}"
    );
    Ok(())
}

#[test]
fn code_that_changes_after_the_review_is_refused_by_review_and_by_decide() -> Tested {
    let trial = Trial::new("trial-review")?;
    trial.change(HALF_CENT)?;
    trial
        .hard_eng("check, before the review", &["check", "--base", BASE])?
        .passed()?;
    let reply = trial.reviewed()?;
    trial.hand_in(&reply)?.passed()?;
    trial.edit(LIST, "size must be", "the size must be")?;
    trial.commit("Say it better")?;
    let (stage, why) = refusal(trial.walk(PUSH, Some(&reply))?)?;
    assert_eq!(stage, Stage::Review);
    assert!(why.contains("it is for another diff"), "{why}");
    let again = trial.hard_eng("review, once more", &["review", "--base", BASE])?;
    assert_eq!(again.code, Some(0));
    assert!(again.out.starts_with("Review brief: round 2 "), "{again:?}");
    let said = trial.decide(&trial.host()?)?;
    assert_eq!(said.code, Some(1), "{said:?}");
    assert!(said.all().contains("review-outdated: "), "{said:?}");
    Ok(())
}

#[test]
fn a_removed_ci_job_is_refused_by_decide() -> Tested {
    let trial = Trial::new("trial-decide")?;
    trial.change(HALF_CENT)?;
    trial.edit(WORKFLOW, VERIFY_JOB, "")?;
    trial.commit("Fewer jobs")?;
    let (stage, why) = refusal(trial.walk(PUSH, None)?)?;
    assert_eq!(stage, Stage::Decide);
    assert!(why.starts_with("workflow-changed: "), "{why}");
    assert!(why.contains(WORKFLOW), "{why}");
    Ok(())
}

/// The base branch lost the job before, so the change itself touches no workflow file.
#[test]
fn a_ci_job_that_the_host_did_not_run_is_refused_by_decide() -> Tested {
    let mut trial = Trial::new("trial-decide-base")?;
    trial.edit(WORKFLOW, VERIFY_JOB, "")?;
    trial.commit("Fewer jobs")?;
    git(&trial.project, &["push", "-q", "origin", "task:main"])?;
    trial.base = git(&trial.project, &["rev-parse", BASE])?;
    trial.change(HALF_CENT)?;
    let (stage, why) = refusal(trial.walk(PUSH, None)?)?;
    assert_eq!(stage, Stage::Decide);
    let refused: Vec<&str> = why.lines().filter(|line| line.contains(": job ")).collect();
    let missing = ["js-test", "changed-lines-covered", "test-rules"]
        .map(|job| format!("job-missing: job {job}: "));
    assert_eq!(refused.len(), missing.len(), "{why}");
    for line in missing {
        assert!(why.contains(&line), "{line} is not in {why}");
    }
    Ok(())
}

/// The first line that a diff added, or where it adds none, the first line it takes out.
fn changed_line(diff: &str) -> Result<u32, Box<dyn Error>> {
    let side = |text: &str| -> (u32, u32) {
        let text = text.split(' ').next().unwrap_or_default();
        let (at, count) = text.split_once(',').unwrap_or((text, "1"));
        (at.parse().unwrap_or(0), count.parse().unwrap_or(0))
    };
    let hunks: Vec<_> = diff
        .lines()
        .filter_map(|line| line.strip_prefix("@@ -")?.split_once(" +"))
        .map(|(old, new)| (side(old), side(new)))
        .collect();
    let added = hunks
        .iter()
        .find(|(_, (_, count))| *count > 0)
        .map(|(_, (at, _))| *at);
    let taken = hunks.first().map(|((at, _), _)| *at);
    added.or(taken).ok_or_else(|| "no hunk".into())
}
