use crate::analyzer;
use crate::git::{self, GitError};
use crate::guard;
use crate::install::START;
use crate::project::Project;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::work::{self, Summary};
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
                let root = project(&input).ok()?;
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

fn stepped(why: &str) -> String {
    if why.contains("Next step: ") {
        return why.to_owned();
    }
    format!("{why}\nNext step: repair what Git reports.")
}

fn is_outside(error: &GitError) -> bool {
    ["not a git repository (or any", "must be run in a work tree"]
        .iter()
        .any(|words| error.0.contains(words))
}

fn real(folder: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(folder).map_err(|error| {
        format!(
            "The folder {} cannot be read: {error}. Next step: start the client in the project folder.",
            git::shown(folder)
        )
    })
}

/// The top of the work tree with `folder`, with links resolved.
fn top(folder: &Path) -> Result<PathBuf, String> {
    let top = git::repository(folder).map_err(|error| {
        if is_outside(&error) {
            format!("The folder {} is in no work tree of a Git repository. Next step: start the client in the project folder. If it is the project folder, run `git init` there.", git::shown(folder))
        } else {
            stepped(&error.0)
        }
    })?;
    real(&top)
}

/// The folders to search from. `CLAUDE_PROJECT_DIR` stays at the first checkout when the agent enters a worktree, and `cwd` follows.
fn starts(input: &Input) -> Result<Vec<PathBuf>, String> {
    let Some(named) = std::env::var_os("CLAUDE_PROJECT_DIR").filter(|value| !value.is_empty())
    else {
        return Ok(vec![real(&input.cwd)?]);
    };
    let named = real(Path::new(&named))?;
    let named_top = top(&named)?;
    let Ok(cwd) = real(&input.cwd) else {
        return Ok(vec![named]);
    };
    let cwd_top = match git::repository(&cwd) {
        Ok(top) => real(&top)?,
        Err(error) if is_outside(&error) => return Ok(vec![named]),
        Err(error) => return Err(stepped(&error.0)),
    };
    let common = |folder: &Path| git::common_dir(folder).map_err(|error| stepped(&error.0));
    if cwd_top == named_top || common(&cwd)? != common(&named)? {
        return Ok(vec![named]);
    }
    let below = named.strip_prefix(&named_top).unwrap_or(Path::new(""));
    let same = fs::canonicalize(cwd_top.join(below));
    Ok(same.into_iter().chain([cwd]).collect())
}

fn project(input: &Input) -> Result<PathBuf, String> {
    let starts = starts(input)?;
    for start in &starts {
        let top = top(start)?;
        let found = start
            .ancestors()
            .take_while(|folder| folder.starts_with(&top))
            .find(|folder| {
                fs::read(folder.join("AGENTS.md"))
                    .is_ok_and(|text| text.starts_with(START.as_bytes()))
            });
        if let Some(found) = found {
            return Ok(found.to_owned());
        }
    }
    let at = starts.first().map(|start| git::shown(start));
    Err(format!(
        "No folder from {} up to the top of its Git repository holds an AGENTS.md with the Hard Eng block. Next step: run `hard-eng install --root <project folder>`.",
        at.unwrap_or_default()
    ))
}

fn base_branch(root: &Path) -> Result<Option<String>, String> {
    match Project::base_branch(root).map_err(|error| error.to_string())? {
        Some(branch) => Ok(Some(branch)),
        None => git::origin_default(root).map_err(|error| stepped(&error.0)),
    }
}

/// Why the base commit is not known.
enum NoBase {
    NoOrigin,
    Because(String),
}

impl From<String> for NoBase {
    fn from(why: String) -> NoBase {
        NoBase::Because(why)
    }
}

const NO_ORIGIN: &str = "This project has no remote with the name `origin`, so its base commit is not known. Next step: run `git remote add origin <url>` and `git fetch origin`. When you do not know the address, ask the person for it.";
const NO_BRANCH: &str = "The base branch of this project is not known. Next step: run `git ls-remote --symref origin HEAD`, which names it, then `git fetch origin +refs/heads/<branch>:refs/remotes/origin/<branch>` and `git remote set-head origin <branch>`. Or name the branch in hard-eng.json: {\"schema_version\": 1, \"base_branch\": \"<branch>\"}.";

fn fetch_step(branch: &str) -> String {
    let refspec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    if git::shell_word(Path::new(branch)) == branch {
        format!("git fetch origin {refspec}")
    } else {
        format!("git fetch origin {}", git::shell_word(Path::new(&refspec)))
    }
}

fn base_commit(root: &Path) -> Result<String, NoBase> {
    let fault = |error: GitError| stepped(&error.0);
    let branch = base_branch(root)?;
    let remote = branch
        .as_ref()
        .and_then(|branch| git::resolve(root, &format!("refs/remotes/origin/{branch}")).ok());
    let (Some(branch), Some(remote)) = (&branch, remote) else {
        if !git::has_origin(root).map_err(fault)? {
            return Err(NoBase::NoOrigin);
        }
        let Some(branch) = branch else {
            return Err(NO_BRANCH.to_owned().into());
        };
        let named = Project::base_branch(root).is_ok_and(|named| named.is_some());
        let repair = if named {
            "correct `base_branch` in hard-eng.json"
        } else {
            "run `git remote set-head origin --delete`"
        };
        return Err(format!(
            "This clone has no commit of `origin/{branch}`. Next step: run `{}`. If the remote has no branch `{branch}`, {repair}.",
            fetch_step(&branch)
        )
        .into());
    };
    let head = git::resolve(root, "HEAD")
        .map_err(|error| format!("HEAD names no commit: {error}. Next step: make a commit."))?;
    let base = git::shell_word(Path::new(&format!("origin/{branch}")));
    Ok(git::merge_base(root, &head, &remote).map_err(|error| match error {
        git::MergeBaseError::Several => format!("HEAD and `origin/{branch}` have more than one merge base. Next step: commit your changes, then run `git rebase {base}`."),
        git::MergeBaseError::Git(error) => stepped(&error.0),
        _ if git::is_shallow(root) => format!("HEAD and `origin/{branch}` share no commit in this shallow clone. Next step: run `git fetch --unshallow origin`."),
        _ => format!("HEAD and `origin/{branch}` share no commit. Next step: start your branch from the base with `git switch -c <your branch> {base}`, and bring your changes to it."),
    })?)
}

/// A digest of what failed, without the parts that vary from run to run.
fn digest(lines: &[String], is_report: bool) -> String {
    let temp = git::shown(&git::temp_dir());
    let mut kept: Vec<String> = lines
        .iter()
        .take_while(|line| !line.starts_with("Next step: "))
        .map(|line| {
            let words = line.split_whitespace().map(|word| {
                if word.contains(&temp) || is_time(word) || !is_report && varies(word) {
                    word.replace(|c: char| c.is_ascii_digit(), "")
                } else {
                    word.to_owned()
                }
            });
            words.collect::<Vec<_>>().join(" ")
        })
        .collect();
    kept.sort();
    sha256_hex(kept.join("\n").as_bytes())
}

fn is_time(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let number = word.strip_suffix("ms").or_else(|| word.strip_suffix('s'));
    number.is_some_and(|number| number.parse::<f64>().is_ok())
}

/// A plain number, such as a size, or a word with the number of a process or a time in it.
fn varies(word: &str) -> bool {
    const LONG: usize = 6;
    let plain = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    plain
        .chars()
        .all(|c| c.is_ascii_digit() || !c.is_alphanumeric())
        || word
            .split(|c: char| !c.is_ascii_digit())
            .any(|digits| digits.len() >= LONG)
}

/// A manifest that `check` picks packages from, or a broken one. Without workspaces the root is the one package, if the project holds source.
fn is_checked(
    manifest: &[u8],
    files: impl FnOnce() -> Result<Vec<String>, GitError>,
) -> Result<bool, GitError> {
    let fields: Result<serde_json::Map<String, Value>, _> = serde_json::from_slice(manifest);
    if fields.map_or(true, |fields| fields.contains_key("workspaces")) {
        return Ok(true);
    }
    Ok(files()?.iter().any(|file| work::is_own_source(file)))
}

fn has_check(root: &Path) -> bool {
    if fs::symlink_metadata(root.join("package.json")).is_err() {
        return analyzer::app(root);
    }
    let manifest = git::read_project_file(root, "package.json").unwrap_or_default();
    is_checked(&manifest, || git::tree_paths(root, ".")).unwrap_or(true)
}

/// The answer at the base, so that a change that breaks the project is not a project of another kind.
fn had_check(root: &Path, base: &str) -> Result<bool, GitError> {
    match git::file_at(root, base, "package.json")? {
        Some(manifest) => is_checked(&manifest, || git::files_at(root, base, ".")),
        None => Ok(!git::files_at(root, base, "pubspec.yaml")?.is_empty()),
    }
}

const NO_CHECK: &str = "Hard Eng has no check for a project of this kind yet, so nothing was checked. Nothing has to be changed.";

const GONE: &str = "With this change the project is no longer of a kind that Hard Eng checks, so nothing was checked.";
const GONE_STEP: &str = "Next step: if you did not mean that, restore the root package.json or pubspec.yaml. Else tell the person that this project has no check any more.";

/// A turn end that does not pass, and the state that a repeated one is compared by.
struct Failure {
    lines: Vec<String>,
    state: String,
    /// The state names the files.
    same_files: bool,
    blocks: bool,
}

fn failure(
    input: &Input,
    check: impl Fn(PathBuf, String) -> Result<Summary, String>,
) -> Option<Failure> {
    let root = match project(input) {
        Ok(root) => root,
        Err(why) => {
            return Some(Failure {
                state: format!("no project {why}"),
                lines: vec![format!("Nothing was checked. {why}")],
                same_files: false,
                blocks: true,
            });
        }
    };
    let tree = git::TreeHasher::new(&root)
        .hash()
        .unwrap_or_else(|_| "no tree".into());
    let base = base_commit(&root);
    let before = base.as_ref().map(|base| had_check(&root, base));
    if !matches!(before, Ok(Err(_))) && !has_check(&root) {
        let is_gone = matches!(before, Ok(Ok(true)));
        return Some(Failure {
            state: if is_gone {
                "gone".into()
            } else {
                format!("no check {tree}")
            },
            lines: if is_gone {
                vec![GONE.into(), GONE_STEP.into()]
            } else {
                vec![NO_CHECK.into()]
            },
            same_files: !is_gone,
            blocks: is_gone,
        });
    }
    let base = match base {
        Ok(base) => base,
        Err(NoBase::NoOrigin) => {
            return Some(Failure {
                state: "no origin".into(),
                lines: vec![format!("Nothing was checked. {NO_ORIGIN}")],
                same_files: false,
                blocks: true,
            });
        }
        Err(NoBase::Because(why)) => {
            return Some(Failure {
                state: format!("no base {tree} {why}"),
                lines: vec![format!("Nothing was checked. {why}")],
                same_files: true,
                blocks: true,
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
    let found = digest(&lines, kind == "findings");
    Some(Failure {
        lines,
        state: format!("{kind} {base} {tree} {found}"),
        same_files: true,
        blocks: true,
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
    if !failure.blocks {
        return (!repeated).then(|| json!({ "systemMessage": failure.lines.join("\n") }));
    }
    if repeated || !kept && input.stop_hook_active {
        let first = failure.lines.first().map_or("", String::as_str);
        if first == GONE {
            return Some(json!({ "systemMessage": GONE }));
        }
        let same = if repeated && failure.same_files {
            ", and no file changed since the last report"
        } else {
            ""
        };
        return Some(json!({ "systemMessage": format!(
            "hard-eng check still fails{same}: {first}"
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

#[cfg(test)]
mod tests {
    use super::digest;
    use crate::git;

    fn of(line: &str, is_report: bool) -> String {
        digest(&[line.to_owned(), "Next step: anything".into()], is_report)
    }

    #[test]
    fn a_digest_leaves_out_what_varies_from_run_to_run_and_keeps_the_rest() {
        let temp = git::shown(&git::temp_dir());
        let place = |at: &str| format!("{temp}/base-{at}/a.json cannot be read");
        assert_eq!(of(&place("12-34"), true), of(&place("56-7"), true));
        assert_eq!(of("failed [1.20ms]", true), of("failed [13.4ms]", true));
        assert_eq!(of("failed after 2s", true), of("failed after 3s", true));
        assert_eq!(of("used 5 KiB", false), of("used 71 KiB", false));
        assert_eq!(of("x-1234567.txt", false), of("x-7654321.txt", false));
        assert_ne!(of("no file a1", false), of("no file a2", false));
        assert_eq!(
            digest(&["a".into(), "b".into()], true),
            digest(&["b".into(), "a".into()], true)
        );
        assert_ne!(
            of("a.ts:4 TS1 (js-types)", true),
            of("a.ts:5 TS1 (js-types)", true)
        );
        assert_eq!(
            digest(&["a".into(), "Next step: one".into()], true),
            digest(&["a".into(), "Next step: two".into()], true)
        );
        assert_ne!(
            of("a tool is missing", false),
            of("a file is missing", false)
        );
        assert_ne!(of("a.ts tests", true), of("b.ts tests", true));
    }
}
