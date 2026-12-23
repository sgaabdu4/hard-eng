use crate::git;
use crate::guard;
use crate::install::START;
use crate::project::Project;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::work::Summary;
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const KEPT: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Deserialize)]
struct Input {
    hook_event_name: String,
    cwd: PathBuf,
    #[serde(default)]
    session_id: String,
    #[serde(default)]
    stop_hook_active: bool,
    #[serde(default)]
    tool_name: String,
    #[serde(default)]
    tool_input: Value,
}

pub fn command(check: impl Fn(PathBuf, String) -> Result<Summary, String>) -> ExitCode {
    let mut text = String::new();
    let read = std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| error.to_string());
    match read.and_then(|_| answer(&text, check)) {
        Ok(reply) => {
            if let Some(reply) = reply {
                println!("{reply}");
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!(
                "hard-eng hook: the input is not the hook JSON of Claude Code or Codex: {why}. An agent client starts this command. Next step: run `hard-eng check --base <commit>` to check by hand."
            );
            ExitCode::from(2)
        }
    }
}

fn answer(
    text: &str,
    check: impl Fn(PathBuf, String) -> Result<Summary, String>,
) -> Result<Option<Value>, String> {
    let input: Input = serde_json::from_str(text).map_err(|error| error.to_string())?;
    match input.hook_event_name.as_str() {
        "PreToolUse" if input.tool_name == "Bash" => {
            let command = input
                .tool_input
                .get("command")
                .and_then(Value::as_str)
                .ok_or("tool_input.command is not text")?;
            let base = || {
                let root = project(&input)?;
                base_branch(&root).ok().flatten()
            };
            Ok(guard::refusal(command, &base).map(|reason| {
                json!({ "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": reason,
                }})
            }))
        }
        "Stop" => Ok(turn_end(&input, check)),
        _ => Ok(None),
    }
}

/// `CLAUDE_PROJECT_DIR` stays at the first checkout when the agent enters a worktree, and `cwd` follows.
fn start(input: &Input) -> PathBuf {
    let Some(named) = std::env::var_os("CLAUDE_PROJECT_DIR").filter(|value| !value.is_empty())
    else {
        return input.cwd.clone();
    };
    let named = PathBuf::from(named);
    let worktree = git::common_dir(&named)
        .is_ok_and(|common| git::common_dir(&input.cwd).is_ok_and(|other| other == common))
        && git::repository(&named) != git::repository(&input.cwd);
    if worktree { input.cwd.clone() } else { named }
}

fn project(input: &Input) -> Option<PathBuf> {
    let start = fs::canonicalize(start(input)).ok()?;
    let top = fs::canonicalize(git::repository(&start).ok()?).ok()?;
    start
        .ancestors()
        .take_while(|folder| folder.starts_with(&top))
        .find(|folder| {
            fs::read(folder.join("AGENTS.md")).is_ok_and(|text| text.starts_with(START.as_bytes()))
        })
        .map(Path::to_path_buf)
}

fn base_branch(root: &Path) -> Result<Option<String>, String> {
    match Project::base_branch(root).map_err(|error| error.to_string())? {
        Some(branch) => Ok(Some(branch)),
        None => git::origin_default(root).map_err(|error| error.to_string()),
    }
}

fn base_commit(root: &Path) -> Result<String, String> {
    let branch = base_branch(root)?.ok_or(
        "The base branch of this project is not known. Next step: run `git remote set-head origin --auto`, or name the branch in hard-eng.json: {\"schema_version\": 1, \"base_branch\": \"<branch>\"}.",
    )?;
    let remote = git::resolve(root, &format!("refs/remotes/origin/{branch}")).map_err(|_| {
        format!("This clone has no commit of `origin/{branch}`. Next step: run `git fetch origin`. If the remote has no such branch, repair `base_branch` in hard-eng.json or run `git remote set-head origin --auto`.")
    })?;
    let head = git::resolve(root, "HEAD")
        .map_err(|error| format!("HEAD names no commit: {error}. Next step: make a commit."))?;
    git::merge_base(root, &head, &remote).map_err(|error| match error {
        git::MergeBaseError::Several => format!("HEAD and `origin/{branch}` have more than one merge base. Next step: rebase your branch onto `origin/{branch}`."),
        git::MergeBaseError::Git(error) => format!("{error}. Next step: repair that fault."),
        _ => format!("HEAD and `origin/{branch}` share no commit in this clone. Next step: run `git fetch --unshallow origin`, or start your branch from `origin/{branch}`."),
    })
}

/// A failed turn end: what failed, and the state that a repeated block is compared by.
struct Failure {
    lines: Vec<String>,
    state: String,
}

fn failure(
    input: &Input,
    check: impl Fn(PathBuf, String) -> Result<Summary, String>,
) -> Option<Failure> {
    let Some(root) = project(input) else {
        let at = git::shown(&start(input));
        return Some(Failure {
            state: format!("no project {at}"),
            lines: vec![format!(
                "Nothing was checked: no folder from {at} up to the top of its Git repository holds an AGENTS.md with the Hard Eng block. Next step: run `hard-eng install --root <project folder>`."
            )],
        });
    };
    let tree = git::TreeHasher::new(&root)
        .hash()
        .unwrap_or_else(|_| "no tree".into());
    let base = match base_commit(&root) {
        Ok(base) => base,
        Err(why) => {
            return Some(Failure {
                state: format!("no base {tree} {why}"),
                lines: vec![format!("Nothing was checked. {why}")],
            });
        }
    };
    let (lines, kind) = match check(root, base.clone()) {
        Ok(summary) if summary.passed => return None,
        Ok(summary) => {
            let first = summary.lines.first();
            let stopped = first.is_some_and(|line| line.starts_with("hard-eng: "));
            (summary.lines, if stopped { "stopped" } else { "findings" })
        }
        Err(why) => (vec![format!("Nothing was checked: {why}")], "not run"),
    };
    Some(Failure {
        lines,
        state: format!("{kind} {base} {tree}"),
    })
}

fn turn_end(
    input: &Input,
    check: impl Fn(PathBuf, String) -> Result<Summary, String>,
) -> Option<Value> {
    let blocks = Blocks::of(&input.session_id);
    let Some(failure) = failure(input, check) else {
        blocks.forget();
        return None;
    };
    let repeated = blocks.last().as_ref() == Some(&failure.state);
    let kept = repeated || blocks.keep(&failure.state);
    if repeated || !kept && input.stop_hook_active {
        let first = failure.lines.first().map_or("", String::as_str);
        return Some(json!({ "systemMessage": format!(
            "hard-eng check still fails, and no file changed since the last report: {first}"
        )}));
    }
    Some(json!({ "decision": "block", "reason": failure.lines.join("\n") }))
}

/// The state of the last block of one session.
struct Blocks(Option<PathBuf>);

impl Blocks {
    fn of(session: &str) -> Blocks {
        let folder = data_dir_from_env().ok().filter(|_| !session.is_empty());
        Blocks(folder.map(|data| data.join("turn-ends").join(sha256_hex(session.as_bytes()))))
    }

    fn last(&self) -> Option<String> {
        fs::read_to_string(self.0.as_ref()?).ok()
    }

    fn keep(&self, state: &str) -> bool {
        let Some(path) = &self.0 else {
            return false;
        };
        if let Some(folder) = path.parent() {
            remove_old(folder);
        }
        Store::save_stats(path, state.as_bytes()).is_ok()
    }

    fn forget(&self) {
        if let Some(path) = &self.0 {
            fs::remove_file(path).ok();
        }
    }
}

fn remove_old(folder: &Path) {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    for entry in entries {
        let changed = entry.metadata().and_then(|found| found.modified());
        if changed.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > KEPT)) {
            fs::remove_file(entry.path()).ok();
        }
    }
}
