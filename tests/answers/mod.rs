use super::screens::{Fine, Ran};
use super::ws::{self, Repo, git, text};
use serde_json::{Value, json};
use std::error::Error;
use std::io::Write;
use std::process::Stdio;

/// The records that the job prints for `hard-eng ask`.
pub fn records(ran: &Ran) -> Vec<Value> {
    let records = ran.said.lines().filter(|line| line.starts_with('{'));
    records
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// Runs the program as an agent session of the project does.
fn hard_eng(repo: &Repo, args: &[&str], input: &str) -> Result<(String, bool), Box<dyn Error>> {
    let mut program = ws::program()?;
    program
        .args(args)
        .current_dir(&repo.root)
        .env("XDG_DATA_HOME", &repo.xdg)
        .env("CLAUDE_CODE_SESSION_ID", "s1")
        .env_remove("CODEX_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = program.spawn()?;
    let mut stdin = child.stdin.take().ok_or("no input")?;
    stdin.write_all(input.as_bytes())?;
    drop(stdin);
    let out = child.wait_with_output()?;
    Ok((text(&out.stdout) + &text(&out.stderr), out.status.success()))
}

/// Asks with the record that the job printed, and lets the person answer with the number.
pub fn answer(repo: &Repo, record: &Value, number: u8) -> Fine {
    let (printed, _) = hard_eng(repo, &["ask"], &record.to_string())?;
    let id = if let Some((_, after)) = printed.split_once("not asked again. ") {
        after.split(':').next().ok_or("no id")?
    } else {
        assert!(printed.contains(" is open."), "{printed}");
        printed.split_whitespace().nth(3).ok_or("no id")?
    };
    let message = json!({
        "session_id": "s1",
        "prompt_id": "550e8400-e29b-41d4-a716-446655440000",
        "transcript_path": repo.xdg.join("transcript.jsonl"),
        "cwd": repo.root,
        "permission_mode": "default",
        "hook_event_name": "UserPromptSubmit",
        "prompt": format!("{id} {number}"),
    });
    let (said, heard) = hard_eng(repo, &["hook"], &message.to_string())?;
    assert!(heard && said.contains("stored the answer"), "{said}");
    Ok(())
}

/// The acts of the printed records, in their order.
pub fn acts(ran: &Ran) -> Vec<String> {
    let records = records(ran);
    let acts = records.iter().filter_map(|record| record["act"].as_str());
    acts.map(str::to_owned).collect()
}

/// Commits the files of the work tree on a branch as one new commit, as a squash does.
pub fn land(repo: &Repo, branch: &str) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    let tree = git(&repo.root, &["write-tree"])?;
    let landed = format!("refs/remotes/origin/{branch}");
    let commit = git(
        &repo.root,
        &["commit-tree", &tree, "-p", &landed, "-m", "landed"],
    )?;
    git(&repo.root, &["update-ref", &landed, &commit])?;
    git(&repo.root, &["checkout", "-q", "-B", branch, &commit])?;
    Ok(())
}
