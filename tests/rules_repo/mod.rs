use super::support::write;
use super::ws::{Repo, git, ready, text};
use std::error::Error;
use std::fs;
use std::process::Output;

pub type Fine = Result<(), Box<dyn Error>>;

pub const JOB: &str = "test-rules";
pub const BIG_TEST: &str = "packages/app-two/src/big.test.ts";

pub fn said(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

/// The lines of the findings of this job.
pub fn found(out: &Output) -> Vec<String> {
    let end = format!(" ({JOB})");
    said(out)
        .lines()
        .filter(|line| line.ends_with(&end))
        .map(str::to_owned)
        .collect()
}

/// The fixture with `app-two` made of the given files alone, as the base.
pub fn app_two(name: &str, files: &[(&str, String)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    let source = repo.root.join("packages/app-two/src");
    fs::remove_dir_all(&source)?;
    fs::create_dir(&source)?;
    for (file, body) in files {
        write(&source, file, body)?;
    }
    commit(&mut repo)?;
    Ok(repo)
}

pub fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "planted"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// A change that edits no production line.
pub fn touch(repo: &Repo, test: &str) -> Fine {
    repo.append(test, "\n// touched\n")
}

/// The fixture with `app-two` made of one function whose branch only its last test case tells.
pub fn decided(name: &str) -> Result<(Repo, String), Box<dyn Error>> {
    let code = "export function isBig(a: number): boolean {\n  return a > 10;\n}\n";
    let kept = "import { expect, test } from \"bun:test\";\nimport { isBig } from \"./big\";\n\n\
                test(\"far\", () => {\n  expect(isBig(99)).toBe(true);\n});\n";
    let edge = "\ntest(\"edge\", () => {\n  expect(isBig(10)).toBe(false);\n});\n";
    let whole = format!("{kept}{edge}");
    let repo = app_two(name, &[("big.ts", code.to_owned()), ("big.test.ts", whole)])?;
    Ok((repo, edge.to_owned()))
}
