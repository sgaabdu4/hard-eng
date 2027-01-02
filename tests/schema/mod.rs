//! A repository with a base, one run of `check` in it, and what its `own-rules` job said.

use super::ws::{Repo, git, text};
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;

pub mod appwrite_rights;
pub mod definitions;
pub mod escapes;
pub mod folders;
pub mod guards;
pub mod longer;
pub mod open_tables;
pub mod repairs;
pub mod statements;
pub mod types;
pub mod uses;

pub type Fine = Result<(), Box<dyn Error>>;

pub struct Ran {
    pub said: String,
    pub result: Option<Outcome>,
}

impl Ran {
    /// The place and the rule of each finding of the job.
    pub fn findings(&self) -> Vec<&str> {
        let lines = self.said.lines();
        let found = lines.filter_map(|line| line.strip_suffix(" (own-rules)"));
        found
            .filter_map(|line| Some(line.split_once(": ")?.0))
            .collect()
    }

    pub fn line_of(&self, place: &str) -> &str {
        let start = format!("{place}: ");
        let mut lines = self.said.lines();
        lines.find(|line| line.starts_with(&start)).unwrap_or("")
    }

    pub fn notes(&self) -> Vec<&str> {
        let lines = self.said.lines();
        lines
            .filter_map(|line| line.strip_prefix("own-rules: "))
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

/// Code of the project that names these things, so their removal does not pass.
pub fn used(repo: &Repo, names: &str) -> Fine {
    put(repo, "app/uses.txt", names)
}

pub fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

pub fn check(repo: &Repo) -> Result<Ran, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    Ok(Ran {
        said: text(&out.stdout) + &text(&out.stderr),
        result: repo
            .records(&["own-rules"])?
            .remove("own-rules")
            .map(|record| record.result),
    })
}

pub fn assert_found(repo: &Repo, wanted: &[&str]) -> Result<Ran, Box<dyn Error>> {
    let ran = check(repo)?;
    let mut found = ran.findings();
    found.sort_unstable();
    let mut wanted = wanted.to_vec();
    wanted.sort_unstable();
    assert_eq!(found, wanted, "{}", ran.said);
    let result = if wanted.is_empty() {
        Outcome::Success
    } else {
        Outcome::Failure
    };
    assert_eq!(ran.result, Some(result), "{}", ran.said);
    Ok(ran)
}
