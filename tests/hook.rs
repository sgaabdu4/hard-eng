mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use scratch::scratch;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::{Duration, SystemTime};
use support::write;
use ws::{Repo, git, link_tree, program, ready, text};

type Tested = Result<(), Box<dyn Error>>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Client {
    Claude,
    Codex,
}

const CLIENTS: [Client; 2] = [Client::Claude, Client::Codex];

/// One session of a client in one project.
struct Session {
    client: Client,
    root: PathBuf,
    cwd: PathBuf,
    data: PathBuf,
    id: String,
}

impl Session {
    fn new(client: Client, root: &Path, data: &Path) -> Session {
        Session {
            client,
            root: root.to_owned(),
            cwd: root.to_owned(),
            data: data.to_owned(),
            id: format!("session-{client:?}"),
        }
    }

    fn stop(&self, active: bool) -> Value {
        let mut input = json!({
            "session_id": self.id,
            "transcript_path": "/transcripts/abc123.jsonl",
            "cwd": self.cwd,
            "permission_mode": "default",
            "hook_event_name": "Stop",
            "stop_hook_active": active,
            "last_assistant_message": "Done.",
        });
        let own = match self.client {
            Client::Claude => json!({ "background_tasks": [], "session_crons": [] }),
            Client::Codex => json!({ "model": "gpt-5", "turn_id": "turn-1" }),
        };
        if let (Some(input), Value::Object(own)) = (input.as_object_mut(), own) {
            input.extend(own);
        }
        input
    }

    fn send(&self, input: &str) -> Result<Output, Box<dyn Error>> {
        let mut program = program()?;
        program
            .arg("hook")
            .current_dir(&self.cwd)
            .env("XDG_DATA_HOME", &self.data)
            .env_remove("CLAUDE_PROJECT_DIR");
        if self.client == Client::Claude {
            program.env("CLAUDE_PROJECT_DIR", &self.root);
        }
        let mut child = program
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        stdin.write_all(input.as_bytes())?;
        drop(stdin);
        Ok(child.wait_with_output()?)
    }

    /// The reply to an accepted input; no reply is null.
    fn reply(&self, input: &Value) -> Result<Value, Box<dyn Error>> {
        let out = self.send(&input.to_string())?;
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        if out.stdout.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_slice(&out.stdout)?)
    }

    fn turn_end(&self) -> Result<Value, Box<dyn Error>> {
        self.reply(&self.stop(false))
    }

    fn blocked(&self) -> Result<String, Box<dyn Error>> {
        let reply = self.turn_end()?;
        let reason = reply["reason"].as_str().unwrap_or_default().to_owned();
        assert_eq!(reply, json!({ "decision": "block", "reason": reason }));
        Ok(reason)
    }

    fn told(&self) -> Result<String, Box<dyn Error>> {
        let reply = self.turn_end()?;
        let message = reply["systemMessage"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert_eq!(reply, json!({ "systemMessage": message }));
        Ok(message)
    }

    fn kept(&self) -> usize {
        fs::read_dir(self.data.join("hard-eng/turn-ends")).map_or(0, Iterator::count)
    }
}

fn name_the_base(root: &Path) -> Tested {
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    let head = "refs/remotes/origin/HEAD";
    git(root, &["symbolic-ref", head, "refs/remotes/origin/main"])?;
    Ok(())
}

/// A project that no check can run in, so each turn end fails fast.
fn plain(name: &str) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let top = scratch(name)?;
    let root = top.join("project");
    write(&root, "AGENTS.md", &hard_eng::install::marked_block())?;
    git(&root, &["init", "-q", "-b", "work"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    name_the_base(&root)?;
    Ok((root, top.join("data")))
}

fn workspace(name: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    write(&repo.root, "AGENTS.md", &hard_eng::install::marked_block())?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "install"])?;
    name_the_base(&repo.root)?;
    let bun = repo.xdg.join("hard-eng/tools/bun");
    link_tree(&ws::command::bun_dir()?, &bun)?;
    Ok(repo)
}

const LIST: &str = "packages/shared/src/list.ts";

#[test]
fn a_turn_end_passes_in_silence_and_a_failed_check_blocks_with_its_lines() -> Tested {
    for client in CLIENTS {
        let repo = workspace(&format!("hook-check-{client:?}"))?;
        let (root, data) = (&repo.root, &repo.xdg);
        let session = Session::new(client, root, data);
        assert_eq!(session.turn_end()?, Value::Null);
        assert_eq!(session.kept(), 0);

        repo.append(LIST, "\nexport const   dirty = 1;\n")?;
        let reason = session.blocked()?;
        let base = git(root, &["rev-parse", "HEAD"])?;
        let mut check = program()?;
        let check = check
            .args(["check", "--base", &base, "--root"])
            .arg(root)
            .env("XDG_DATA_HOME", data)
            .output()?;
        assert_eq!(check.status.code(), Some(1));
        assert!(reason.contains("list.ts format"), "{reason}");
        let said = text(&check.stderr);
        assert!(said.trim_end().ends_with(&reason), "{reason}\n---\n{said}");
        assert_eq!(session.kept(), 1);

        let first = reason.lines().next().unwrap_or_default();
        assert_eq!(
            session.told()?,
            format!(
                "hard-eng check still fails, and no file changed since the last report: {first}"
            )
        );

        repo.append(LIST, "\nexport const   more = 1;\n")?;
        assert!(session.blocked()?.contains("list.ts format"));
        git(root, &["checkout", "--", LIST])?;
        assert_eq!(session.turn_end()?, Value::Null);
        assert_eq!(session.kept(), 0, "a pass removes the state");
        repo.append(LIST, "\nexport const   dirty = 1;\n")?;
        session.blocked()?;
    }
    Ok(())
}

#[test]
fn committed_work_of_the_branch_is_checked_too() -> Tested {
    let repo = workspace("hook-committed")?;
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "work"])?;
    let session = Session::new(Client::Codex, &repo.root, &repo.xdg);
    assert!(session.blocked()?.contains("list.ts format"));
    assert_eq!(repo.run("check")?.status.code(), Some(1));
    let records = repo.records(&["js-format"])?;
    assert_eq!(records["js-format"].result, Outcome::Failure);
    Ok(())
}

#[test]
fn a_failure_of_another_kind_on_the_same_tree_blocks_once_more() -> Tested {
    let repo = workspace("hook-kinds")?;
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    let bun = repo.xdg.join("hard-eng/tools/bun");
    let away = repo.xdg.join("bun-away");
    fs::rename(&bun, &away)?;
    let reason = session.blocked()?;
    assert!(reason.contains("hard-eng tools install"), "{reason}");
    session.told()?;
    fs::rename(&away, &bun)?;
    assert!(session.blocked()?.contains("list.ts format"));
    session.told()?;
    Ok(())
}

#[test]
fn each_session_is_blocked_for_itself() -> Tested {
    let (root, data) = plain("hook-sessions")?;
    for client in CLIENTS {
        let session = Session::new(client, &root, &data);
        assert!(session.blocked()?.contains("no package was found"));
        assert!(session.told()?.contains("no package was found"));
    }
    assert_eq!(Session::new(Client::Claude, &root, &data).kept(), 2);
    Ok(())
}

#[test]
fn a_state_older_than_a_week_is_removed_by_the_next_block() -> Tested {
    let (root, data) = plain("hook-old-state")?;
    let mut session = Session::new(Client::Codex, &root, &data);
    let folder = data.join("hard-eng/turn-ends");
    for (name, days) in [("old", 8), ("new", 6)] {
        write(&folder, name, "x")?;
        let at = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
        fs::File::options()
            .write(true)
            .open(folder.join(name))?
            .set_modified(at)?;
    }
    session.id = "../../out".into();
    session.blocked()?;
    assert!(!folder.join("old").exists());
    assert!(folder.join("new").exists());
    assert_eq!(session.kept(), 2, "the id of a session is no path");
    Ok(())
}

#[test]
fn a_state_that_cannot_be_kept_blocks_only_the_first_stop_of_a_turn() -> Tested {
    let (root, data) = plain("hook-no-state")?;
    write(&data, "hard-eng/turn-ends", "a file is in the way")?;
    let mut session = Session::new(Client::Claude, &root, &data);
    for id in ["session", ""] {
        session.id = id.into();
        session.blocked()?;
        let again = session.reply(&session.stop(true))?;
        assert!(again["systemMessage"].is_string(), "{again}");
        assert_eq!(again["decision"], Value::Null);
    }
    Ok(())
}

#[test]
fn a_project_without_the_block_is_told_to_install() -> Tested {
    let (root, data) = plain("hook-no-project")?;
    write(&root, "AGENTS.md", "Our own rules.\n")?;
    for client in CLIENTS {
        let session = Session::new(client, &root, &data);
        let reason = session.blocked()?;
        assert!(
            reason.starts_with("Nothing was checked: no folder from "),
            "{reason}"
        );
        assert!(reason.contains("hard-eng install --root"), "{reason}");
        session.told()?;
    }
    Ok(())
}

#[test]
fn the_project_is_the_nearest_folder_with_the_block_inside_the_repository() -> Tested {
    let (root, data) = plain("hook-nearest")?;
    let mut session = Session::new(Client::Codex, &root, &data);
    session.cwd = root.join("app/src");
    fs::create_dir_all(&session.cwd)?;
    assert!(session.blocked()?.contains("no package was found"));

    let block = hard_eng::install::marked_block();
    write(&root, "app/AGENTS.md", &block)?;
    write(
        &root,
        "app/hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"gone\"}",
    )?;
    assert!(session.blocked()?.contains("`origin/gone`"));

    let inner = root.join("vendor");
    fs::create_dir_all(&inner)?;
    git(&inner, &["init", "-q"])?;
    session.cwd = inner;
    assert!(session.blocked()?.contains("no folder from"));
    Ok(())
}

#[test]
fn claude_code_in_another_worktree_checks_that_worktree() -> Tested {
    let (root, data) = plain("hook-worktree")?;
    let other = root.with_file_name("other");
    git(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            hard_eng::git::path_text(&other)?,
        ],
    )?;
    write(
        &other,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"gone\"}",
    )?;
    let mut session = Session::new(Client::Claude, &root, &data);
    session.cwd = other;
    assert!(session.blocked()?.contains("`origin/gone`"));

    let elsewhere = plain("hook-worktree-elsewhere")?.0;
    write(
        &elsewhere,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"gone\"}",
    )?;
    session.cwd = elsewhere;
    assert!(session.blocked()?.contains("no package was found"));
    Ok(())
}

#[test]
fn an_unknown_base_blocks_and_each_named_repair_works() -> Tested {
    let (root, data) = plain("hook-base")?;
    let remote = root.with_file_name("remote.git");
    let remote = hard_eng::git::path_text(&remote)?;
    git(&root, &["clone", "-q", "--bare", ".", remote])?;
    git(&root, &["remote", "add", "origin", remote])?;
    git(&root, &["update-ref", "-d", "refs/remotes/origin/main"])?;
    git(&root, &["fetch", "-q", "origin"])?;
    git(
        &root,
        &["update-ref", "--no-deref", "-d", "refs/remotes/origin/HEAD"],
    )?;
    let session = Session::new(Client::Claude, &root, &data);

    let reason = session.blocked()?;
    assert!(
        reason.contains("`git remote set-head origin --auto`"),
        "{reason}"
    );
    git(&root, &["remote", "set-head", "origin", "--auto"])?;
    assert!(session.blocked()?.contains("no package was found"));

    git(
        &root,
        &["symbolic-ref", "--delete", "refs/remotes/origin/HEAD"],
    )?;
    session.blocked()?;
    let field = reason.split_once("hard-eng.json: ").ok_or("no field")?.1;
    let field = field.trim_end_matches('.').replace("<branch>", "work");
    write(&root, "hard-eng.json", &field)?;
    assert!(session.blocked()?.contains("no package was found"));
    Ok(())
}

#[test]
fn a_fault_in_the_base_blocks_with_its_own_step() -> Tested {
    let (root, data) = plain("hook-base-faults")?;
    let session = Session::new(Client::Codex, &root, &data);
    for (file, part) in [
        (
            "{\"schema_version\": 1, \"base_branch\": \"release\"}",
            "run `git fetch origin`",
        ),
        (
            "{\"schema_version\": 1, \"base_branch\": \"../x\"}",
            "base_branch \"../x\"",
        ),
        (
            "{\"schema_version\": 1, \"base_branch\": 5}",
            "hard-eng.json is not valid",
        ),
        ("{", "hard-eng.json is not valid"),
        (
            "{\"schema_version\": 1, \"base\": \"main\"}",
            "unknown field `base`",
        ),
    ] {
        write(&root, "hard-eng.json", file)?;
        let reason = session.blocked()?;
        assert!(reason.starts_with("Nothing was checked. "), "{reason}");
        assert!(reason.contains(part), "{file}: {reason}");
    }
    fs::remove_file(root.join("hard-eng.json"))?;
    git(&root, &["checkout", "-q", "--orphan", "alone"])?;
    let reason = session.blocked()?;
    assert!(reason.contains("Next step: make a commit."), "{reason}");
    git(&root, &["commit", "-q", "-m", "alone"])?;
    let reason = session.blocked()?;
    assert!(reason.contains("share no commit"), "{reason}");
    Ok(())
}

#[test]
fn a_file_with_only_a_base_branch_is_no_deploy_map() -> Tested {
    let (root, _) = plain("hook-no-map")?;
    write(&root, "package.json", "{\"workspaces\": [\"a\"]}")?;
    write(&root, "a/package.json", "{\"name\": \"a\"}")?;
    write(
        &root,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"main\"}",
    )?;
    for command in ["units", "impact"] {
        let out = ws::hard_eng(&root, &[command, "--base", "HEAD"])?;
        assert_ne!(out.status.code(), Some(0), "{command}");
        assert!(
            text(&out.stderr).contains("deploy_units"),
            "{}",
            text(&out.stderr)
        );
    }
    Ok(())
}

#[test]
fn input_that_is_no_hook_json_ends_with_two_and_the_reason() -> Tested {
    let (root, data) = plain("hook-input")?;
    let session = Session::new(Client::Codex, &root, &data);
    for input in [
        "",
        "check",
        "{}",
        "[]",
        "{\"hook_event_name\": \"Stop\"}",
        "{\"cwd\": \"/\"}",
        "{\"hook_event_name\": \"PreToolUse\", \"cwd\": \"/\", \"tool_name\": \"Bash\"}",
        "{\"hook_event_name\": \"PreToolUse\", \"cwd\": \"/\", \"tool_name\": \"Bash\", \"tool_input\": {\"command\": 5}}",
    ] {
        let out = session.send(input)?;
        assert_eq!(out.status.code(), Some(2), "{input}");
        assert!(out.stdout.is_empty(), "{input}");
        let said = text(&out.stderr);
        assert!(
            said.starts_with(
                "hard-eng hook: the input is not the hook JSON of Claude Code or Codex: "
            ) && said.contains("Next step: "),
            "{said}"
        );
    }
    Ok(())
}

#[test]
fn another_event_or_tool_gets_no_answer() -> Tested {
    let (root, data) = plain("hook-others")?;
    for client in CLIENTS {
        let session = Session::new(client, &root, &data);
        for event in ["SubagentStop", "PostToolUse", "SessionStart", "stop"] {
            let mut input = session.stop(false);
            input["hook_event_name"] = event.into();
            assert_eq!(session.reply(&input)?, Value::Null, "{event}");
        }
        for tool in ["Write", "apply_patch", "mcp__a__b"] {
            let input = json!({
                "session_id": "a", "cwd": root, "hook_event_name": "PreToolUse",
                "tool_name": tool, "tool_input": { "command": "git push --no-verify" },
            });
            assert_eq!(session.reply(&input)?, Value::Null, "{tool}");
        }
    }
    Ok(())
}

#[test]
fn a_command_without_a_force_push_starts_no_program() -> Tested {
    let (root, data) = plain("hook-no-read")?;
    let bin = root.with_file_name("bin");
    let mark = root.with_file_name("ran");
    let script = format!(
        "#!/bin/sh\necho ran >> {}\nexit 1\n",
        hard_eng::git::shell_word(&mark)
    );
    write(&bin, "git", &script)?;
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(bin.join("git"), mode)?;
    let mut ran = Vec::new();
    for command in ["ls -la && cargo test", "git push --force origin feature"] {
        let input = json!({
            "session_id": "a", "cwd": root, "hook_event_name": "PreToolUse",
            "tool_name": "Bash", "tool_input": { "command": command },
        });
        let mut program = program()?;
        let mut child = program
            .arg("hook")
            .env("PATH", &bin)
            .env("XDG_DATA_HOME", &data)
            .env_remove("CLAUDE_PROJECT_DIR")
            .stdin(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .ok_or("stdin")?
            .write_all(input.to_string().as_bytes())?;
        assert!(child.wait()?.success());
        ran.push(mark.exists());
    }
    assert_eq!(ran, [false, true]);
    Ok(())
}
