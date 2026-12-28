use super::ws::{Repo, text};
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;

pub type Fine = Result<(), Box<dyn Error>>;

pub const RULE: &str = "no-failure-recording";

pub struct Said(pub String);

impl Said {
    pub fn findings(&self) -> Vec<&str> {
        let lines = self.0.lines();
        lines.filter(|line| line.contains(RULE)).collect()
    }

    pub fn places(&self) -> Vec<&str> {
        let findings = self.findings().into_iter();
        findings
            .filter_map(|line| line.split_once(RULE))
            .map(|(place, _)| place.trim_end_matches([':', ' ']))
            .collect()
    }

    pub fn at(&self, place: &str) -> Result<&str, String> {
        let start = format!("{place} {RULE}: ");
        let mut lines = self.findings().into_iter();
        lines
            .find(|line| line.starts_with(&start))
            .ok_or_else(|| format!("no finding at {place}\n{}", self.0))
    }

    pub fn names(&self, place: &str, words: &[&str]) -> Fine {
        let line = self.at(place)?;
        let missing: Vec<&&str> = words.iter().filter(|word| !line.contains(**word)).collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!("{line} does not hold {missing:?}").into())
        }
    }

    pub fn notes(&self) -> Vec<&str> {
        let lines = self.0.lines();
        lines
            .filter(|line| line.starts_with("own-rules: "))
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

pub fn check(repo: &Repo) -> Result<Said, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    Ok(Said(text(&out.stdout) + &text(&out.stderr)))
}

pub fn settings(body: &str) -> String {
    format!(
        "import {{ defineConfig, devices }} from \"@playwright/test\";\n\nexport default defineConfig({{\n{body}}});\n"
    )
}

pub const UPLOAD: &str = "      - uses: actions/upload-artifact@v7\n";

pub fn workflow(jobs: &str) -> String {
    format!("name: e2e\non: push\njobs:\n{jobs}")
}

/// A job with the steps before and after the step that runs the suite.
pub fn job(name: &str, run: &str, after: &str) -> String {
    format!(
        "  {name}:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v5\n      - run: {run}\n{after}    timeout-minutes: 10\n"
    )
}

pub fn upload(when: &str, path: &str) -> String {
    format!("{UPLOAD}        if: {when}\n        with:\n          path: {path}\n")
}

/// The line of the key of a job in a workflow file.
pub fn line_of(text: &str, job: &str) -> usize {
    let key = format!("{job}:");
    let mut lines = text.lines();
    lines
        .position(|line| line.trim() == key)
        .map_or(0, |at| at + 1)
}

/// The result in the record of the own job.
pub fn outcome(repo: &Repo) -> Result<Option<Outcome>, Box<dyn Error>> {
    let mut records = repo.records(&["own-rules"])?;
    Ok(records.remove("own-rules").map(|record| record.result))
}

/// Puts the good form in the place of the bad one.
pub fn mend(repo: &Repo, path: &str, bad: &str, good: &str) -> Fine {
    repo.edit(path, |text| text.replace(bad, good))
}

pub fn add(repo: &Repo, path: &str, lines: &str) -> Fine {
    repo.append(path, lines)
}
