use super::ws::{self, Repo, git, text};
use hard_eng::record::Outcome;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::process::Stdio;

pub type Fine = Result<(), Box<dyn Error>>;

pub struct Ran {
    pub said: String,
    /// The result of the job `design`, or none when it did not run.
    pub design: Option<Outcome>,
}

impl Ran {
    /// The findings of the job, without their words.
    pub fn found(&self) -> Vec<String> {
        let found = self.said.lines().filter_map(|line| {
            let (place, rest) = line.strip_suffix(" (design)")?.split_once(' ')?;
            let (rule, _) = rest.split_once(": ")?;
            Some(format!("{place} {rule}"))
        });
        let mut found: Vec<String> = found.collect();
        found.sort();
        found
    }

    /// The finding lines and the lines of the job's own notes.
    pub fn told(&self) -> String {
        let is_own = |line: &&str| line.ends_with(" (design)") || line.starts_with("design: ");
        self.said
            .lines()
            .filter(is_own)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The records that the job prints for `hard-eng ask`.
    pub fn records(&self) -> Vec<Value> {
        let records = self.said.lines().filter(|line| line.starts_with('{'));
        records
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }
}

pub fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, body)?;
    Ok(())
}

pub fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

pub fn project(screens: &Value) -> String {
    let units = json!([{"name": "app-one", "path": "packages/app-one"}]);
    json!({"schema_version": 1, "deploy_units": units, "screens": screens}).to_string()
}

/// A project whose base names these screen folders and holds these files, on the branch `task/screens`.
pub fn based(name: &str, screens: &Value, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ws::ready(name)?;
    put(&repo, "hard-eng.json", &project(screens))?;
    for (path, body) in files {
        put(&repo, path, body)?;
    }
    commit(&mut repo)?;
    git(&repo.root, &["checkout", "-q", "-b", "task/screens"])?;
    Ok(repo)
}

pub fn check_with(repo: &Repo, env: &[(&str, &str)]) -> Result<Ran, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = if env.is_empty() {
        repo.run("check")?
    } else {
        repo.run_with_env("check", env)?
    };
    Ok(Ran {
        said: text(&out.stdout) + &text(&out.stderr),
        design: repo
            .records(&["design"])?
            .remove("design")
            .map(|record| record.result),
    })
}

pub fn check(repo: &Repo) -> Result<Ran, Box<dyn Error>> {
    check_with(repo, &[])
}

/// Runs the program as an agent session of the project does.
pub fn hard_eng(repo: &Repo, args: &[&str], input: &str) -> Result<(String, bool), Box<dyn Error>> {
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
