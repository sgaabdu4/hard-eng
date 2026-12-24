use super::ws::{self, Repo, git, text};
use hard_eng::record::Outcome;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;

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
