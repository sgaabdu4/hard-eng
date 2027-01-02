mod scratch;
mod support;
mod ws;

use std::error::Error;
use std::io::Write;
use std::process::{Command, Output, Stdio};
use support::write;
use ws::command::{SCANNERS, bun_dir, link_tree};
use ws::{Repo, git, link_verify_tools, program, ready, text};

const FILE: &str = "features/sign/criteria.json";
const TEST: &str = "packages/shared/src/negate.test.ts";
const MONEY: &str = "packages/shared/src/money.ts";
const NONE: &str = "0000000000000000000000000000000000000000";

fn said(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

fn command(repo: &Repo, words: &[&str]) -> Result<Command, Box<dyn Error>> {
    let mut command = program()?;
    command
        .args(words)
        .current_dir(&repo.root)
        .env("XDG_DATA_HOME", &repo.xdg)
        .env(SCANNERS.0, SCANNERS.1)
        .env_remove("CI")
        .env_remove("GITHUB_ACTIONS");
    Ok(command)
}

fn push(repo: &Repo) -> Result<Output, Box<dyn Error>> {
    let head = git(&repo.root, &["rev-parse", "HEAD"])?;
    let mut child = command(repo, &["push", "origin", "../origin.git"])?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().ok_or("no input")?;
    input.write_all(format!("HEAD {head} refs/heads/feature {NONE}\n").as_bytes())?;
    drop(input);
    Ok(child.wait_with_output()?)
}

/// A branch `feature` off a published `main` that holds what `base` writes.
fn branch(
    name: &str,
    base: impl FnOnce(&Repo) -> Result<(), Box<dyn Error>>,
) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    repo.records = repo.xdg.join("hard-eng/records");
    link_verify_tools(&repo.xdg)?;
    let installed = bun_dir()?.with_file_name("kingfisher");
    link_tree(&installed, &repo.xdg.join("hard-eng/tools/kingfisher"))?;
    base(&repo)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "start"])?;
    let bare = ["init", "-q", "--bare", "-b", "main", "../origin.git"];
    git(&repo.root, &bare)?;
    git(&repo.root, &["remote", "add", "origin", "../origin.git"])?;
    git(&repo.root, &["checkout", "-q", "-B", "main"])?;
    git(&repo.root, &["push", "-q", "origin", "main"])?;
    git(&repo.root, &["remote", "set-head", "origin", "main"])?;
    git(&repo.root, &["switch", "-q", "-c", "feature"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(repo)
}

fn rows(test: &str, name: &str, fix: &str) -> String {
    format!(
        r#"{{"schema_version":1,"outcome":"The sign is right","scope":"money","undo":"revert","criteria":[{{"id":"sign","text":"The sign changes","proof":{{"kind":"regression","file":"{test}","test":"{name}","fixes":["{fix}"],"same_cause":["no other place"]}}}}]}}"#
    )
}

fn commit_and_prove(repo: &Repo, message: &str) -> Result<(), Box<dyn Error>> {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", message])?;
    for job in ["check", "verify"] {
        let out = repo.run(job)?;
        assert!(out.status.success(), "{}", said(&out));
    }
    Ok(())
}

#[test]
fn a_push_with_a_row_whose_test_is_not_there_is_refused() -> Result<(), Box<dyn Error>> {
    let wrong = "\nexport function negateCents(value: Cents): Cents {\n  return value;\n}\n";
    let repo = branch("push-broken-proof", |repo| repo.append(MONEY, wrong))?;
    repo.edit(MONEY, |text| {
        text.replace("return value;", "return -value;")
    })?;
    let test = "import { expect, test } from \"bun:test\";\nimport { negateCents } from \"./money\";\n\ntest(\"changes the sign\", () => {\n  expect(negateCents(1)).toBe(-1);\n});\n";
    write(&repo.root, TEST, test)?;
    write(&repo.root, FILE, &rows(TEST, "changes the sign", MONEY))?;
    commit_and_prove(&repo, "right rows")?;
    assert_eq!(repo.records(&["js-test"])?.len(), 1);
    let words = [
        "plan", "--base", &repo.base, "--file", FILE, "--moment", "verify",
    ];
    let stored = command(&repo, &words)?.output()?;
    assert!(stored.status.success(), "{}", said(&stored));
    let passed = push(&repo)?;
    assert!(passed.status.success(), "{}", said(&passed));

    let late = "features/late/criteria.json";
    let none = "packages/shared/src/none.test.ts";
    write(&repo.root, late, &rows(none, "changes the sign", MONEY))?;
    commit_and_prove(&repo, "a row with no test")?;
    let refused = push(&repo)?;
    let all = said(&refused);
    assert_eq!(refused.status.code(), Some(1), "{all}");
    let named = format!("refused, not proved: {late} does not hold: row 1");
    assert!(all.contains(&named), "{all}");
    Ok(())
}

#[test]
fn a_push_runs_no_test_for_a_row_that_only_a_run_can_prove() -> Result<(), Box<dyn Error>> {
    let total = "tools/total.py";
    let broken = "def total(a, b):\n    return a - b\n";
    let repo = branch("push-runs-no-test", |repo| write(&repo.root, total, broken))?;
    let test = "tools/test_total.py";
    let body = "from total import total\n\n\ndef test_adds():\n    assert total(2, 3) == 5\n";
    write(&repo.root, test, body)?;
    write(&repo.root, FILE, &rows(test, "test_adds", total))?;
    write(&repo.root, total, &broken.replace("a - b", "a + b"))?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "fix"])?;
    let told = said(&push(&repo)?);
    let named = format!("not proved yet: no stored run proves the regression rows of {FILE}");
    assert!(told.contains(&named), "{told}");
    Ok(())
}
