mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use std::process::Output;
use support::write;
use ws::{git, program, ready, text};

const FILE: &str = "features/sign/criteria.json";
const TEST: &str = "packages/shared/src/negate.test.ts";
const MONEY: &str = "packages/shared/src/money.ts";

fn said(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

#[test]
fn a_run_of_the_host_proves_a_row_again_that_has_a_stored_pass() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("host-stored-proof")?;
    let wrong = "\nexport function negateCents(value: Cents): Cents {\n  return value;\n}\n";
    repo.append(MONEY, wrong)?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "wrong"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let marker = repo.root.with_file_name("old-code-passes");
    let at = hard_eng::git::path_text(&marker)?;
    let test = format!(
        "import {{ existsSync }} from \"node:fs\";\nimport {{ expect, test }} from \"bun:test\";\nimport {{ negateCents }} from \"./money\";\n\nconst MARKER =\n  \"{at}\";\n\ntest(\"changes the sign\", () => {{\n  const value = negateCents(1);\n  expect(existsSync(MARKER) ? -1 : value).toBe(-1);\n}});\n"
    );
    write(&repo.root, TEST, &test)?;
    let plan = format!(
        r#"{{"schema_version":1,"outcome":"The sign is right","scope":"money","undo":"revert","criteria":[{{"id":"sign","text":"The sign changes","proof":{{"kind":"regression","file":"{TEST}","test":"changes the sign","fixes":["{MONEY}"],"same_cause":["no other place"]}}}}]}}"#
    );
    write(&repo.root, FILE, &plan)?;
    repo.edit(MONEY, |text| {
        text.replace("return value;", "return -value;")
    })?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "fix"])?;
    let head = git(&repo.root, &["rev-parse", "HEAD"])?;
    let hosted = [
        ("CI", "true"),
        ("GITHUB_ACTIONS", "true"),
        (
            "GITHUB_WORKFLOW_REF",
            "owner/name/.github/workflows/ci.yml@refs/heads/base",
        ),
        ("GITHUB_RUN_ID", "100"),
        ("GITHUB_RUN_ATTEMPT", "1"),
        ("GITHUB_SHA", head.as_str()),
        ("GITHUB_EVENT_NAME", "pull_request"),
    ];

    let honest = repo.run_with_env("verify", &hosted)?;
    assert!(honest.status.success(), "{}", said(&honest));

    let stored = program()?
        .args(["plan", "--base", &repo.base, "--file", FILE])
        .args(["--moment", "verify"])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    assert!(stored.status.success(), "{}", said(&stored));
    fs::write(&marker, "")?;
    let local = repo.run("verify")?;
    assert!(local.status.success(), "{}", said(&local));
    let planted = repo.run_with_env("verify", &hosted)?;
    let all = said(&planted);
    assert_eq!(planted.status.code(), Some(1), "{all}");
    assert!(
        all.contains(&format!("proof-failed: the criteria file {FILE}")),
        "{all}"
    );
    let jobs = repo.records(&["js-test", "changed-lines-covered"])?;
    assert_eq!(jobs.len(), 2, "{all}");
    assert!(
        jobs.values().all(|job| job.result == Outcome::Success),
        "{all}"
    );
    Ok(())
}
