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

#[test]
fn a_proof_made_against_the_tip_of_the_target_counts_at_the_push_until_the_rows_change()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("proof-key-fork")?;
    repo.records = repo.xdg.join("hard-eng/records");
    link_verify_tools(&repo.xdg)?;
    let installed = bun_dir()?.with_file_name("kingfisher");
    link_tree(&installed, &repo.xdg.join("hard-eng/tools/kingfisher"))?;
    let wrong = "\nexport function negateCents(value: Cents): Cents {\n  return value;\n}\n";
    repo.append(MONEY, wrong)?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "wrong"])?;
    let bare = ["init", "-q", "--bare", "-b", "main", "../origin.git"];
    git(&repo.root, &bare)?;
    git(&repo.root, &["remote", "add", "origin", "../origin.git"])?;
    git(&repo.root, &["checkout", "-q", "-B", "main"])?;
    git(&repo.root, &["push", "-q", "origin", "main"])?;
    git(&repo.root, &["remote", "set-head", "origin", "main"])?;
    git(&repo.root, &["switch", "-q", "-c", "feature"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;

    let test = "import { expect, test } from \"bun:test\";\nimport { negateCents } from \"./money\";\n\ntest(\"changes the sign\", () => {\n  expect(negateCents(1)).toBe(-1);\n});\n";
    write(&repo.root, TEST, test)?;
    let plan = format!(
        r#"{{"schema_version":1,"outcome":"The sign is right","scope":"money","undo":"revert","criteria":[{{"id":"sign","text":"The sign changes","proof":{{"kind":"regression","file":"{TEST}","test":"changes the sign","fixes":["{MONEY}"],"same_cause":["no other place"]}}}}]}}"#
    );
    write(&repo.root, FILE, &plan)?;
    repo.edit(MONEY, |text| {
        text.replace("return value;", "return -value;")
    })?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "fix"])?;
    for job in ["check", "verify"] {
        let out = repo.run(job)?;
        assert!(out.status.success(), "{}", said(&out));
    }
    assert_eq!(repo.records(&["js-test"])?.len(), 1);

    let tree = git(&repo.root, &["rev-parse", "main^{tree}"])?;
    let tip = git(
        &repo.root,
        &["commit-tree", &tree, "-p", "main", "-m", "next"],
    )?;
    let words = ["plan", "--base", &tip, "--file", FILE, "--moment", "verify"];
    let stored = command(&repo, &words)?.output()?;
    assert!(stored.status.success(), "{}", said(&stored));
    let counted = push(&repo)?;
    let all = said(&counted);
    assert!(counted.status.success(), "{all}");
    assert!(!all.contains("not proved"), "{all}");

    repo.edit(FILE, |text| {
        text.replace("The sign changes", "The sign turns")
    })?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "rows"])?;
    let planted = said(&push(&repo)?);
    let named = format!("not proved yet: no stored run proves the regression rows of {FILE}");
    assert!(planted.contains(&named), "{planted}");
    Ok(())
}
