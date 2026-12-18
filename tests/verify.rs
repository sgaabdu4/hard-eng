mod scratch;
mod ws;

use hard_eng::record::{Evidence, Kind, Outcome, Writer};
use hard_eng::report::junit_ran_files;
use hard_eng::verify::{Options, run};
use scratch::scratch;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use ws::{FIXTURE, hard_eng, ready, repo, text};

#[derive(Deserialize)]
struct Expected {
    change: Change,
    tests: BTreeSet<String>,
}

#[derive(Deserialize)]
struct Change {
    edited: Vec<String>,
}

fn expected() -> Result<Expected, Box<dyn Error>> {
    Ok(serde_json::from_str(&fs::read_to_string(
        Path::new(FIXTURE).join("expected.json"),
    )?)?)
}

fn evidence_of(record: &hard_eng::record::Record) -> Result<&Path, Box<dyn Error>> {
    match &record.evidence {
        Evidence::ToolReport { path } => Ok(Path::new(path)),
        Evidence::HostRun { .. } => Err("the evidence is not a tool report".into()),
    }
}

#[test]
fn the_stated_change_runs_exactly_the_expected_test_files_and_writes_one_record()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-clean")?;
    let expected = expected()?;
    for (number, path) in expected.change.edited.iter().enumerate() {
        repo.append(
            path,
            &format!("\nexport const touched{number} = {number};\n"),
        )?;
    }
    let out = repo.run("verify")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let line = text(&out.stdout);
    assert_eq!(line.lines().count(), 1, "{line}");
    assert!(line.starts_with("hard-eng verify: pass"), "{line}");

    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(
        record.kind,
        Kind::CheckJob {
            job: "js-test".into()
        }
    );
    assert_eq!(record.writer, Writer::DeveloperMachine {});
    assert_eq!(record.result, Outcome::Success);
    assert_eq!(record.subject.base, repo.base);
    let mut paths = expected.change.edited.clone();
    paths.sort();
    assert_eq!(record.subject.paths, paths);
    assert_eq!(record.inputs.len(), 64);
    let ran = junit_ran_files(evidence_of(record)?)?;
    assert_eq!(ran, expected.tests);
    assert!(!ran.iter().any(|file| file.contains("app-two")), "{ran:?}");
    Ok(())
}

#[test]
fn a_failing_test_in_a_dependent_package_is_refused_by_verify_and_turn_end_does_not_run_it()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-dependent")?;
    repo.edit("packages/shared/src/text.ts", |text| {
        text.replace(
            ".replace(/^-+|-+$/g, \"\");",
            ".replace(/^-+|-+$/g, \"\")\n    .slice(0, 20);",
        )
    })?;
    let before = fs::read_to_string(repo.root.join("packages/consumer/src/summary.test.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/consumer/src/summary.test.ts",
        "\ntest(\"a long line name keeps its whole slug\", () => {\n  const text = summarize([{ name: \"Quarterly Maintenance Agreement\", amount: 1 }]);\n  expect(text).toContain(\"quarterly-maintenance-agreement: 1.00\");\n});\n",
    )?;

    let turn_end = repo.run("check")?;
    assert!(
        turn_end.status.success(),
        "{}{}",
        text(&turn_end.stdout),
        text(&turn_end.stderr)
    );
    assert!(repo.records(&["js-test"])?.is_empty());

    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    let wanted = format!(
        "packages/consumer/src/summary.test.ts:{} (js-test)",
        before + 2
    );
    assert!(errors.contains(&wanted), "{errors}");
    assert!(!errors.contains("packages/shared/"), "{errors}");
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(record.result, Outcome::Failure);
    Ok(())
}

#[test]
fn a_test_file_that_cannot_load_is_refused_and_named() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-broken")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    fs::write(
        repo.root.join("packages/shared/src/broken.test.ts"),
        "import { test } from \"bun:test\";\nconst x = ;\ntest(\"a\", () => {});\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("js-test: the result cannot be trusted"),
        "{errors}"
    );
    assert!(
        errors.contains("packages/shared/src/broken.test.ts"),
        "{errors}"
    );
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(record.result, Outcome::Failure);
    Ok(())
}

#[test]
fn a_project_setting_that_hides_a_test_file_is_refused() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-hidden")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    repo.append(
        "bunfig.toml",
        "\n[test]\npathIgnorePatterns = [\"**/money.test.ts\"]\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("js-test: the result cannot be trusted"),
        "{errors}"
    );
    assert!(
        errors.contains("packages/shared/src/money.test.ts"),
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_widened_pick_runs_the_tests_of_every_package() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-widened")?;
    fs::write(
        repo.root.join("NOTES.md"),
        "a root file that no package owns\n",
    )?;
    let out = repo.run("verify")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    let ran = junit_ran_files(evidence_of(record)?)?;
    assert_eq!(ran.len(), 8, "{ran:?}");
    assert!(ran.contains("packages/app-two/src/counter.test.ts"));
    Ok(())
}

#[test]
fn a_run_that_exits_zero_with_no_report_is_invalid_and_an_old_report_does_not_count()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-stale")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let first = repo.run("verify")?;
    assert!(first.status.success(), "{}", text(&first.stderr));

    let stub = scratch("verify-stub")?.join("bun");
    fs::write(&stub, "#!/bin/sh\nexit 0\n")?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let summary = run(&Options {
        root: repo.root.clone(),
        base: repo.base.clone(),
        records: repo.records.clone(),
        bun: stub,
    })?;
    assert!(!summary.passed, "{summary:?}");
    let lines = summary.lines.join("\n");
    assert!(
        lines.contains("js-test: the result cannot be trusted"),
        "{lines}"
    );
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(record.result, Outcome::Failure);
    Ok(())
}

#[test]
fn a_change_with_no_file_passes_and_runs_nothing() -> Result<(), Box<dyn Error>> {
    let repo = repo("verify-nothing", false)?;
    let out = repo.run("verify")?;
    assert!(out.status.success());
    assert!(text(&out.stdout).contains("no file changed"));
    assert!(!repo.records.exists());
    Ok(())
}

#[test]
fn missing_packages_are_refused_with_the_commands_to_run() -> Result<(), Box<dyn Error>> {
    let repo = repo("verify-no-tools", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("hard-eng tools install"), "{errors}");
    assert!(errors.contains("bun install --frozen-lockfile"), "{errors}");
    Ok(())
}

#[test]
fn verify_needs_a_base() -> Result<(), Box<dyn Error>> {
    let out = hard_eng(Path::new(FIXTURE), &["verify"])?;
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).starts_with("usage: "));
    Ok(())
}
