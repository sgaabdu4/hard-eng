mod scratch;
mod support;
mod ws;

use std::error::Error;
use std::fs;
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
    git(
        &repo.root,
        &["commit", "-q", "--allow-empty", "-m", "start"],
    )?;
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

fn commit(repo: &Repo, message: &str) -> Result<(), Box<dyn Error>> {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", message])?;
    Ok(())
}

fn commit_and_prove(repo: &Repo, message: &str) -> Result<(), Box<dyn Error>> {
    commit(repo, message)?;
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
    commit(&repo, "a row with no test")?;
    // Whether the jobs pass with such a row is not what this proves.
    for job in ["check", "verify"] {
        repo.run(job)?;
    }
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
    let broken = "def total(a: int, b: int) -> int:\n    return a - b\n";
    let repo = branch("push-runs-no-test", |repo| {
        let python = "[project]\nname = \"tools\"\nversion = \"0\"\nrequires-python = \">=3.12\"\n";
        write(&repo.root, "pyproject.toml", python)?;
        write(&repo.root, total, broken)?;
        Ok(())
    })?;
    let marker = repo.root.with_file_name("test-ran");
    let at = hard_eng::git::path_text(&marker)?;
    let test = "tools/test_total.py";
    let body = format!(
        "from pathlib import Path\n\nfrom total import total\n\nMARKER = (\n    \"{at}\"\n)\n\n\ndef test_adds() -> None:\n    with Path(MARKER).open(\"a\") as ran:\n        ran.write(\"ran\\n\")\n    assert total(2, 3) == 5\n"
    );
    write(&repo.root, test, &body)?;
    write(&repo.root, FILE, &rows(test, "test_adds", total))?;
    write(&repo.root, total, &broken.replace("a - b", "a + b"))?;
    commit_and_prove(&repo, "fix")?;
    let before = fs::read_to_string(&marker)?;
    let pushed = push(&repo)?;
    let told = said(&pushed);
    assert_eq!(fs::read_to_string(&marker)?, before, "{told}");
    assert!(pushed.status.success(), "{told}");
    let named = format!("not proved yet: no stored run proves the regression rows of {FILE}");
    assert!(told.contains(&named), "{told}");
    Ok(())
}

fn pin(test: &str, name: &str) -> String {
    format!(
        r#"{{"schema_version":1,"outcome":"The sum is right","scope":"money","undo":"revert","criteria":[{{"id":"sum","text":"It adds","proof":{{"kind":"pin","file":"{test}","test":"{name}"}}}}]}}"#
    )
}

fn adds(name: &str) -> String {
    format!(
        "import {{ expect, test }} from \"bun:test\";\nimport {{ addCents, toCents }} from \"./money\";\n\ntest(\"{name}\", () => {{\n  expect(addCents(toCents(1), toCents(2))).toBe(toCents(3));\n}});\n"
    )
}

#[test]
fn a_push_that_takes_away_the_test_of_a_landed_row_is_refused() -> Result<(), Box<dyn Error>> {
    let test = "packages/shared/src/landed.test.ts";
    let landed = "features/landed/criteria.json";
    let repo = branch("push-gone-test", |repo| {
        write(&repo.root, test, &adds("is landed"))?;
        write(&repo.root, landed, &pin(test, "is landed"))?;
        Ok(())
    })?;
    write(&repo.root, test, &adds("is renamed"))?;
    commit(&repo, "rename")?;
    for job in ["check", "verify"] {
        repo.run(job)?;
    }
    let refused = push(&repo)?;
    let all = said(&refused);
    assert_eq!(refused.status.code(), Some(1), "{all}");
    let named = format!(
        "refused, not proved: {landed} does not hold: row 1 (sum): {test} holds its test no more. Next step: name the test that proves the row now in that file, or bring the test back."
    );
    assert!(all.contains(&named), "{all}");
    Ok(())
}

#[test]
fn a_commit_that_only_this_clone_knows_stops_no_push() -> Result<(), Box<dyn Error>> {
    let test = "packages/shared/src/added.test.ts";
    let repo = branch("push-lost-name", |_| Ok(()))?;
    let lost = git(
        &repo.root,
        &["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "lost"],
    )?;
    write(&repo.root, test, &adds("is added"))?;
    let named = pin(test, "is added")
        .replace("\"pin\"", "\"test\"")
        .replace("It adds", &format!("It adds since {lost}"));
    write(&repo.root, FILE, &named)?;
    commit_and_prove(&repo, "name a commit")?;
    let pushed = push(&repo)?;
    let all = said(&pushed);
    assert!(pushed.status.success(), "{all}");
    let told = format!("not proved yet: {FILE} does not hold: ");
    assert!(all.contains(&told) && all.contains(&lost), "{all}");
    assert!(!all.contains("refused"), "{all}");
    Ok(())
}

#[test]
fn a_hotfix_may_pin_a_test_that_only_the_default_branch_holds() -> Result<(), Box<dyn Error>> {
    let test = "packages/shared/src/landed.test.ts";
    let repo = branch("push-hotfix", |repo| {
        let named = fs::read_to_string(repo.root.join("hard-eng.json"))?.replacen(
            '{',
            r#"{"base_branch":"develop","#,
            1,
        );
        write(&repo.root, "hard-eng.json", &named)?;
        Ok(())
    })?;
    git(&repo.root, &["push", "-q", "origin", "main:develop"])?;
    git(&repo.root, &["fetch", "-q", "origin"])?;
    // The default branch takes a fix that has not come back to develop.
    git(&repo.root, &["switch", "-q", "main"])?;
    write(&repo.root, test, &adds("is landed"))?;
    commit(&repo, "the first hotfix")?;
    git(&repo.root, &["push", "-q", "origin", "main"])?;
    git(&repo.root, &["switch", "-q", "-C", "feature"])?;
    write(&repo.root, FILE, &pin(test, "is landed"))?;
    commit_and_prove(&repo, "pin it")?;
    let pushed = push(&repo)?;
    let all = said(&pushed);
    assert!(pushed.status.success(), "{all}");
    let told = format!("not proved yet: {FILE} does not hold: row 1: proof.file names {test}");
    assert!(all.contains(&told), "{all}");
    assert!(!all.contains("refused, not proved"), "{all}");
    Ok(())
}
