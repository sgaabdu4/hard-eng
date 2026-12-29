mod data;
mod isolated;
mod locks;
mod own;
mod scratch;
mod ws;

use hard_eng::check::Keys;
use hard_eng::covered::{self, Source};
use hard_eng::record::{Evidence, Kind, Outcome, Writer};
use hard_eng::report::Outcome as Judged;
use hard_eng::report::junit_ran_files;
use hard_eng::verify::{Options, Reports, Tools, run};
use hard_eng::work;
use scratch::scratch;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use ws::{FIXTURE, Repo, git, hard_eng, ready, repo, text};

const JOBS: [&str; 3] = ["js-test", "changed-lines-covered", "test-rules"];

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
        Evidence::StoreHit { .. } => Err("the evidence is not a tool report".into()),
    }
}

#[cfg(target_os = "macos")]
#[test]
fn verify_reports_on_request_that_booking_is_off_and_still_runs_tests() -> Result<(), Box<dyn Error>>
{
    let repo = ready("verify-unbooked")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let out = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
    let errors = text(&out.stderr);
    assert!(out.status.success(), "{errors}");
    assert!(
        errors
            .lines()
            .any(|line| line == "memory booking is off on this platform"),
        "{errors}"
    );
    assert!(!repo.xdg.join("hard-eng/bookings").try_exists()?);
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert!(!junit_ran_files(evidence_of(record)?)?.is_empty());
    Ok(())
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
    assert_eq!(line.lines().count(), 2, "{line}");
    assert!(line.starts_with("hard-eng verify: ran"), "{line}");

    let records = repo.records(&JOBS)?;
    assert_eq!(records.len(), 3, "{records:?}");
    let mut paths = expected.change.edited.clone();
    paths.sort();
    for (job, record) in &records {
        assert_eq!(record.kind, Kind::CheckJob { job: job.clone() });
        assert_eq!(record.writer, Writer::DeveloperMachine {});
        assert_eq!(record.result, Outcome::Success);
        assert_eq!(record.subject.base, repo.base);
        assert_eq!(record.subject.paths, paths);
        assert_eq!(record.inputs.len(), 64);
    }
    let record = records.get("js-test").ok_or("no js-test record")?;
    let ran = junit_ran_files(evidence_of(record)?)?;
    assert_eq!(ran, expected.tests);
    assert!(!ran.iter().any(|file| file.contains("app-two")), "{ran:?}");
    Ok(())
}

fn outcomes(repo: &Repo) -> Result<BTreeMap<String, Outcome>, Box<dyn Error>> {
    Ok(repo
        .records(&JOBS)?
        .into_iter()
        .map(|(job, record)| (job, record.result))
        .collect())
}

fn append_uncalled_function(repo: &Repo) -> Result<usize, Box<dyn Error>> {
    let before = fs::read_to_string(repo.root.join("packages/shared/src/list.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/shared/src/list.ts",
        "\nexport function lastOf<T>(items: readonly T[]): T | undefined {\n  return items[items.length - 1];\n}\n",
    )?;
    Ok(before)
}

#[test]
fn a_changed_function_that_no_test_reaches_is_refused_with_its_lines() -> Result<(), Box<dyn Error>>
{
    let repo = ready("covered-uncalled")?;
    let before = append_uncalled_function(&repo)?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    for line in [before + 2, before + 3] {
        let wanted = format!(
            "packages/shared/src/list.ts:{line} no test reaches this line (changed-lines-covered)"
        );
        assert!(errors.contains(&wanted), "{errors}");
    }
    assert!(!errors.contains("(js-test)"), "{errors}");
    let found = outcomes(&repo)?;
    assert_eq!(found.get("js-test"), Some(&Outcome::Success), "{found:?}");
    assert_eq!(
        found.get("changed-lines-covered"),
        Some(&Outcome::Failure),
        "{found:?}"
    );
    let records = repo.records(&JOBS)?;
    let record = records
        .get("changed-lines-covered")
        .ok_or("no changed-lines-covered record")?;
    let evidence = evidence_of(record)?;
    assert_ne!(
        evidence.file_name(),
        Some("changed-lines-covered.json".as_ref())
    );
    let body = fs::read_to_string(evidence)?;
    for line in [before + 2, before + 3] {
        assert!(body.contains(&format!("\"line\":{line}")), "{body}");
    }
    Ok(())
}

#[test]
fn verification_keeps_the_callers_data_folder_free_of_test_results() -> Result<(), Box<dyn Error>> {
    let data = scratch::path("verify-caller/xdg");
    if std::env::var_os("XDG_DATA_HOME").as_deref() == Some(data.as_os_str()) {
        let repo = ready("verify-child")?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        let out = hard_eng(&repo.root, &["verify", "--base", &repo.base])?;
        assert!(out.status.success(), "{}", text(&out.stderr));
        fs::write(data.join("ran"), "")?;
        return Ok(());
    }
    let data = data::data_with("verify-caller", &["bun"])?;
    let out = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            &own::name(
                module_path!(),
                "verification_keeps_the_callers_data_folder_free_of_test_results",
            ),
        ])
        .env("XDG_DATA_HOME", &data)
        .output()?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    assert!(data.join("ran").exists());
    let names = fs::read_dir(data.join("hard-eng"))?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<BTreeSet<_>, _>>()?;
    assert_eq!(names, BTreeSet::from(["tools".into()]));
    Ok(())
}

#[test]
fn only_the_changed_lines_count_when_the_file_has_other_uncovered_lines()
-> Result<(), Box<dyn Error>> {
    let repo = ready("covered-old-gap")?;
    append_uncalled_function(&repo)?;
    git(&repo.root, &["add", "packages/shared/src/list.ts"])?;
    git(&repo.root, &["commit", "-q", "-m", "an old gap"])?;
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(
        "packages/shared/src/clock.ts",
        "\nexport const touched = 1;\n",
    )?;
    let out = hard_eng(
        &repo.root,
        &[
            "verify",
            "--base",
            &base,
            "--records",
            hard_eng::git::path_text(&repo.records)?,
        ],
    )?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn the_start_of_a_script_owes_no_test_and_other_logic_in_it_does() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-start-block")?;
    let file = "packages/shared/src/total.ts";
    let script = |body: &str| {
        format!(
            "export function total(list: number[]) {{\n  return list.length;\n}}\n\nif (import.meta.main) {{\n  {body}\n}}\n"
        )
    };
    let test = "import { expect, test } from \"bun:test\";\nimport { total } from \"./total\";\n\ntest(\"total\", () => {\n  expect(total([1, 2])).toBe(2);\n});\n";
    put(&repo.root, "packages/shared/src/total.test.ts", test)?;
    let judged = |repo: &Repo, body: &str, is_free: bool| -> Result<(), Box<dyn Error>> {
        put(&repo.root, file, &script(body))?;
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.success(), is_free, "{said}");
        assert_eq!(said.contains("total.ts:6 no test"), !is_free, "{said}");
        Ok(())
    };
    judged(&repo, "console.log(total([1, 2]) + 1);", false)?;
    judged(&repo, "console.log(total([1, 2]));", true)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "script"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    judged(&repo, "console.log(total([3]));", true)
}

#[test]
fn a_changed_source_file_that_no_test_loads_is_refused() -> Result<(), Box<dyn Error>> {
    let repo = ready("covered-orphan")?;
    fs::write(
        repo.root.join("packages/shared/src/orphan.ts"),
        "export function orphan(value: number): number {\n  return value + 1;\n}\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains(
            "packages/shared/src/orphan.ts:1 no test loads this file (changed-lines-covered)"
        ),
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_changed_file_with_no_executable_line_is_not_refused() -> Result<(), Box<dyn Error>> {
    let repo = ready("covered-types-only")?;
    put(
        &repo.root,
        "packages/shared/src/global.d.ts",
        "declare global {\n  interface Window {\n    dataLayer: unknown[];\n  }\n}\n\nexport {};\n",
    )?;
    fs::write(
        repo.root.join("packages/shared/src/shapes.ts"),
        "export type Shape = { readonly sides: number };\n\nexport interface Named {\n  readonly name: string;\n}\n",
    )?;
    let out = repo.run("verify")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_project_setting_that_hides_a_source_file_from_the_coverage_report_hides_no_finding()
-> Result<(), Box<dyn Error>> {
    let repo = ready("covered-hidden")?;
    repo.append(
        "packages/shared/src/list.ts",
        "\nexport function untested(value: number): number {\n  return value + 1;\n}\n",
    )?;
    repo.append(
        "bunfig.toml",
        "\n[test]\ncoveragePathIgnorePatterns = [\"**/list.ts\"]\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("no test reaches this line"), "{errors}");
    Ok(())
}

#[test]
fn changed_test_files_and_non_source_files_are_left_out() -> Result<(), Box<dyn Error>> {
    let repo = ready("covered-left-out")?;
    repo.append(
        "packages/shared/src/money.test.ts",
        "\ntest(\"zero cents format with two digits\", () => {\n  expect(formatCents(toCents(0))).toBe(\"0.00\");\n});\n",
    )?;
    repo.append("packages/shared/package.json", "\n")?;
    fs::write(
        repo.root.join("packages/shared/NOTES.md"),
        "words, not code\n",
    )?;
    let out = repo.run("verify")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let found = outcomes(&repo)?;
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(found.get("js-test"), Some(&Outcome::Success), "{found:?}");
    assert_eq!(
        found.get("changed-lines-covered"),
        Some(&Outcome::Skipped),
        "{found:?}"
    );
    Ok(())
}

#[test]
fn a_failing_test_in_a_dependent_package_is_refused_by_verify_and_turn_end_does_not_run_it()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-dependent")?;
    repo.edit("packages/shared/src/money.ts", |text| {
        text.replace(
            "  return `${sign}${whole}.${fraction}`;",
            "  return fraction === \"00\" ? `${sign}${whole}` : `${sign}${whole}.${fraction}`;",
        )
    })?;
    let before = fs::read_to_string(repo.root.join("packages/consumer/src/summary.test.ts"))?
        .lines()
        .position(|line| line.starts_with("test(\"a summary lists each line"))
        .ok_or("the consumer test is not in the file")?;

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
        "packages/consumer/src/summary.test.ts:{} failed test: ",
        before + 1
    );
    assert!(errors.contains(&wanted), "{errors}");
    assert!(!errors.contains("packages/shared/"), "{errors}");
    assert!(!errors.contains("packages/app-one/"), "{errors}");
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(record.subject.paths, ["packages/shared/src/money.ts"]);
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
fn a_project_setting_that_hides_a_test_file_hides_no_failure() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-hidden")?;
    repo.append(
        "packages/shared/src/money.test.ts",
        "\ntest(\"a planted failure\", () => {\n  expect(1).toBe(2);\n});\n",
    )?;
    repo.append(
        "bunfig.toml",
        "\n[test]\npathIgnorePatterns = [\"**/money.test.ts\"]\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("money.test.ts:17 failed test: "),
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_test_file_with_no_test_in_it_is_named_as_not_run() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-no-test-in-file")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    fs::write(
        repo.root.join("packages/shared/src/empty.test.ts"),
        "import { test } from \"bun:test\";\nexport const unused = test;\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("no test ran in these files: packages/shared/src/empty.test.ts"),
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_widened_pick_runs_the_tests_of_every_package() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-widened")?;
    fs::write(
        repo.root.join("notes.txt"),
        "a root file that no package owns\n",
    )?;
    let out = repo.run("verify")?;
    let why = "all 8 test files run, because any test can depend on notes.txt";
    assert!(text(&out.stdout).contains(why), "{}", text(&out.stdout));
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

/// The test files that a change of these files starts.
fn started(
    name: &str,
    held: &[(&str, &str)],
    edits: &[(&str, &str)],
) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let mut repo = ready(name)?;
    for (file, body) in held {
        put(&repo.root, file, body)?;
    }
    if !held.is_empty() {
        git(&repo.root, &["add", "-A"])?;
        repo.base = commit(&repo, "held")?;
    }
    for (file, body) in edits {
        let old = fs::read_to_string(repo.root.join(file)).unwrap_or_default();
        put(&repo.root, file, &format!("{old}{body}"))?;
    }
    let out = repo.run("verify")?;
    let said = both(&out);
    assert!(out.status.success(), "{name}: {said}");
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    let evidence = evidence_of(record)?;
    if evidence.extension().is_some_and(|kind| kind == "txt") {
        return Ok(BTreeSet::new());
    }
    Ok(junit_ran_files(evidence)?)
}

const MONEY: &str = "packages/shared/src/money.ts";
const COMMENT: (&str, &str) = (MONEY, "\n// One more word.\n");
const READING: &str = "import { expect, test } from \"bun:test\";\nimport { readFileSync, readdirSync } from \"node:fs\";\nimport { join } from \"node:path\";\n";

fn reading(line: &str) -> String {
    format!(
        "{READING}test(\"reads\", () => {{\n  expect(join(\"a\", \"b\")).toBe(\"a/b\");\n  expect(readFileSync).toBeDefined();\n  expect(readdirSync).toBeDefined();\n  {line}\n}});\n"
    )
}

#[test]
fn a_change_of_code_runs_only_the_tests_that_can_reach_it() -> Result<(), Box<dyn Error>> {
    let near = [
        "packages/app-one/src/invoice.test.ts",
        "packages/consumer/src/summary.test.ts",
        "packages/shared/src/money.test.ts",
    ];
    let near: BTreeSet<String> = near.map(str::to_owned).into();
    assert_eq!(started("verify-reach", &[], &[COMMENT])?, near);
    let far = "packages/app-one/src/far.test.ts";
    let lines = [
        (
            "name",
            "expect(readFileSync(join(import.meta.dir, \"../../shared/src/money.ts\"), \"utf8\")).toContain(\"Cents\");",
        ),
        (
            "parts",
            "const one = \"money\";\n  expect(readFileSync(join(import.meta.dir, \"..\", \"..\", \"shared\", \"src\", `${one}.ts`), \"utf8\")).toContain(\"Cents\");",
        ),
        (
            "folder",
            "expect(readdirSync(join(import.meta.dir, \"../../shared/src\")).length).toBeGreaterThan(1);",
        ),
        (
            "start",
            "expect(Bun.spawnSync([process.execPath, \"--version\"]).exitCode).toBe(0);",
        ),
        (
            "start-by-name",
            "expect(require(\"bun\").spawnSync([process.execPath, \"--version\"]).exitCode).toBe(0);",
        ),
        (
            "load",
            "expect(import([\"./inv\", \"oice\"].join(\"\"))).toBeDefined();",
        ),
    ];
    for (name, line) in lines {
        let ran = started(
            &format!("verify-reach-{name}"),
            &[(far, &reading(line))],
            &[COMMENT],
        )?;
        let mut all = near.clone();
        all.insert(far.to_owned());
        assert_eq!(ran, all, "{name}");
    }
    Ok(())
}

#[test]
fn a_worker_by_any_name_starts_the_test_that_makes_it() -> Result<(), Box<dyn Error>> {
    let far = "packages/app-one/src/far.test.ts";
    let lines = [
        (
            "global",
            "expect(() => new globalThis.Worker(String(1))).toBeDefined();",
        ),
        (
            "self",
            "expect(() => new self.Worker(String(1))).toBeDefined();",
        ),
        (
            "chosen",
            "const Kind = String(1) ? Object : Worker;\n  expect(Kind).toBeDefined();",
        ),
        ("passed", "expect([Worker]).toHaveLength(1);"),
        (
            "shared",
            "expect(() => new SharedWorker(String(1))).toBeDefined();",
        ),
    ];
    for (name, line) in lines {
        let ran = started(
            &format!("verify-worker-{name}"),
            &[(far, &reading(line))],
            &[COMMENT],
        )?;
        assert!(ran.contains(far), "{name}: {ran:?}");
    }
    Ok(())
}

#[test]
fn an_import_of_a_folder_with_its_own_manifest_can_load_anything() -> Result<(), Box<dyn Error>> {
    const ENTRY: &str = "packages/shared/src/lib/src/entry.ts";
    let direct = "packages/shared/src/lib/entry.test.ts";
    let far = "packages/shared/src/far.test.ts";
    let test = |from: &str| {
        format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ one }} from \"{from}\";\ntest(\"one\", () => {{\n  expect(one).toBeDefined();\n}});\n"
        )
    };
    let (of_direct, of_far) = (test("./src/entry"), test("./lib"));
    let held = [
        (
            "packages/shared/src/lib/package.json",
            "{\"main\":\"src/entry.ts\"}\n",
        ),
        (
            "packages/shared/src/lib/index.ts",
            "export const one = 1;\n",
        ),
        (ENTRY, "export const one = 1;\n"),
        (direct, &of_direct),
        (far, &of_far),
    ];
    let ran = started("verify-folder", &held, &[(ENTRY, COMMENT.1)])?;
    assert!(ran.contains(direct) && ran.contains(far), "{ran:?}");
    Ok(())
}

/// Whether the machine learned what a worker of the tests costs from a run of so many test files among more.
fn is_learned(name: &str, count: usize) -> Result<bool, Box<dyn Error>> {
    let mut repo = ready(name)?;
    let body = "import { expect, test } from \"bun:test\";\nimport { formatCents } from \"./money\";\ntest(\"one\", () => {\n  expect(formatCents).toBeDefined();\n});\n";
    for number in 0..count {
        let file = format!("packages/shared/src/more{number}.test.ts");
        put(&repo.root, &file, body)?;
    }
    git(&repo.root, &["add", "-A"])?;
    repo.base = commit(&repo, "many")?;
    repo.append(MONEY, COMMENT.1)?;
    let out = repo.run("verify")?;
    assert!(out.status.success(), "{}", both(&out));
    assert!(
        both(&out).contains(&format!("{} test files", count + 3)),
        "{}",
        both(&out)
    );
    let table = fs::read_to_string(repo.xdg.join("hard-eng/bookings/table.json"))?;
    let table: serde_json::Value = serde_json::from_str(&table)?;
    let costs = table["costs"].as_object().ok_or("no costs")?;
    Ok(costs.keys().any(|key| key.ends_with("/js-test")))
}

#[test]
fn a_part_of_many_tests_tells_what_a_worker_costs_and_a_few_do_not() -> Result<(), Box<dyn Error>> {
    assert!(is_learned("verify-learned", 50)?);
    assert!(!is_learned("verify-not-learned", 5)?);
    Ok(())
}

/// The fixture with so many lines behind the test of `MONEY` that it alone shows the floor of its package.
fn with_floor(name: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    let lines: String = (1..=90)
        .map(|n| format!("export const more{n} = {n};\n"))
        .collect();
    repo.append(MONEY, &lines)?;
    repo.base = commit(&repo, "floor")?;
    Ok(repo)
}

#[test]
fn a_run_on_github_starts_only_the_tests_that_the_change_reaches() -> Result<(), Box<dyn Error>> {
    let near = BTreeSet::from([
        "packages/app-one/src/invoice.test.ts".to_owned(),
        "packages/consumer/src/summary.test.ts".to_owned(),
        "packages/shared/src/money.test.ts".to_owned(),
    ]);
    let repo = with_floor("verify-reach-ci")?;
    repo.append(COMMENT.0, COMMENT.1)?;
    let sha = git(&repo.root, &["rev-parse", "HEAD"])?;
    let out = repo.run_with_env("verify", &ci_env(&sha))?;
    assert!(out.status.success(), "{}", both(&out));
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(junit_ran_files(evidence_of(record)?)?, near);
    // The commit before a push can hold a red test, so a push asks all of them.
    let mut pushed = ci_env(&sha);
    pushed[6].1 = "push";
    fs::remove_dir_all(&repo.records)?;
    let out = repo.run_with_env("verify", &pushed)?;
    assert!(out.status.success(), "{}", both(&out));
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(junit_ran_files(evidence_of(record)?)?, expected()?.tests);
    put(&repo.root, "packages/shared/data.json", "{}\n")?;
    fs::remove_dir_all(&repo.records)?;
    let out = repo.run_with_env("verify", &ci_env(&sha))?;
    assert!(out.status.success(), "{}", both(&out));
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(junit_ran_files(evidence_of(record)?)?, expected()?.tests);
    Ok(())
}

#[test]
fn a_document_runs_only_the_tests_that_can_read_it() -> Result<(), Box<dyn Error>> {
    let notes = [("NOTES.md", "One more line.\n")];
    assert_eq!(started("verify-notes", &[], &notes)?, BTreeSet::new());
    let own = [("packages/shared/NOTES.md", "One more line.\n")];
    assert_eq!(started("verify-notes-own", &[], &own)?, BTreeSet::new());
    let far = "packages/app-two/src/far.test.ts";
    let lines = [
        (
            "name",
            "expect(readFileSync(join(import.meta.dir, \"../../../NOTES.md\"), \"utf8\")).toContain(\"line\");",
        ),
        (
            "folder",
            "expect(readdirSync(join(import.meta.dir, \"..\", \"..\", \"..\"))).toContain([\"NOTES\", \"md\"].join(\".\"));",
        ),
    ];
    for (name, line) in lines {
        let ran = started(
            &format!("verify-notes-{name}"),
            &[(far, &reading(line))],
            &notes,
        )?;
        assert_eq!(ran, BTreeSet::from([far.to_owned()]), "{name}");
    }
    Ok(())
}

#[test]
fn a_file_that_a_tool_reads_only_by_name_starts_only_its_readers() -> Result<(), Box<dyn Error>> {
    let near = BTreeSet::from([
        "packages/app-one/src/invoice.test.ts".to_owned(),
        "packages/consumer/src/summary.test.ts".to_owned(),
        "packages/shared/src/money.test.ts".to_owned(),
    ]);
    let far = "packages/app-two/src/far.test.ts";
    let mut all = near.clone();
    all.insert(far.to_owned());
    let others = [
        ("DESIGN.md", "# Design\n"),
        ("packages/app-two/src/look.css", "a { color: red; }\n"),
        ("functions/pubspec.lock", "packages: {}\n"),
        ("functions/lib/main.dart", "void main() {}\n"),
        ("images/logo.svg", "<svg/>\n"),
    ];
    let changed = [&[COMMENT], &others[..]].concat();
    assert_eq!(started("verify-by-name", &[], &changed)?, near);
    let ways = [
        (
            "design",
            "expect(readFileSync(join(import.meta.dir, \"../../../DESIGN.md\"), \"utf8\")).toContain(\"Design\");",
        ),
        (
            "css",
            "expect(import.meta.resolve(\"./look.css\")).toBeDefined();",
        ),
        (
            "folder",
            "expect(readdirSync(join(import.meta.dir, \"../../../images\")).length).toBe(1);",
        ),
        (
            "grep",
            "expect(require(\"node:child_process\").execSync(\"git grep -l packages\")).toBeDefined();",
        ),
    ];
    for (name, line) in ways {
        let own = [(far, &*reading(line))];
        let ran = started(&format!("verify-by-name-{name}"), &own, &changed)?;
        assert_eq!(ran, all, "{name}");
    }
    Ok(())
}

#[test]
fn a_plan_file_starts_only_the_tests_that_can_read_it() -> Result<(), Box<dyn Error>> {
    const PLAN: &str = "features/total/criteria.json";
    let near = BTreeSet::from([
        "packages/app-one/src/invoice.test.ts".to_owned(),
        "packages/consumer/src/summary.test.ts".to_owned(),
        "packages/shared/src/money.test.ts".to_owned(),
    ]);
    let far = "packages/app-two/src/far.test.ts";
    let plan = (PLAN, "{\"schema_version\":1,\"criteria\":[]}\n");
    assert_eq!(started("verify-plan", &[], &[COMMENT, plan])?, near);
    let inside = ("packages/app-two/features/total/criteria.json", plan.1);
    assert_eq!(started("verify-plan-in", &[], &[COMMENT, inside])?, near);
    let by_name = "expect(readFileSync(join(import.meta.dir, \"../../../features/total/criteria.json\"), \"utf8\")).toContain(\"criteria\");";
    let by_folder =
        "expect(readdirSync(join(import.meta.dir, \"../../../features\")).length).toBe(1);";
    let mut all = near;
    all.insert(far.to_owned());
    for (name, line) in [("name", by_name), ("folder", by_folder)] {
        let ran = started(
            &format!("verify-plan-{name}"),
            &[(far, &reading(line))],
            &[COMMENT, plan],
        )?;
        assert_eq!(ran, all, "{name}");
    }
    let ways = [
        (
            "no-ending",
            "import(\"../../../features/total/criteria\").catch(() => {});",
        ),
        (
            "glob",
            "expect([...new (require(\"bun\").Glob)(\"features/**/*.json\").scanSync(\"../../..\")]).toBeDefined();",
        ),
        (
            "shell",
            "expect(require(\"node:child_process\").execFileSync(\"sh\", [\"-c\", \"echo ../../*/*/*.json\"])).toBeDefined();",
        ),
        (
            "find",
            "expect(require(\"node:child_process\").execFileSync(\"find\", [\".\", \"-name\", \"*.json\"])).toBeDefined();",
        ),
        (
            "grep",
            "expect(require(\"node:child_process\").execSync(\"git grep -l schema_version\")).toBeDefined();",
        ),
    ];
    for (name, line) in ways {
        // The word for a walk alone would start the test.
        let test = reading(line).replace("readdirSync", "existsSync");
        let ran = started(
            &format!("verify-plan-alone-{name}"),
            &[(far, &test)],
            &[plan],
        )?;
        assert!(ran.contains(far), "{name}: {ran:?}");
    }
    let place = "packages/app-two/src/place.ts";
    let held = [
        (place, "export const PLANS = \"../../..\";\n".to_owned()),
        (
            far,
            reading(
                "expect(readdirSync(join(import.meta.dir, require(\"./place\").PLANS)).length).toBeGreaterThan(0);",
            ),
        ),
    ];
    let held = held.each_ref().map(|(file, body)| (*file, body.as_str()));
    assert!(started("verify-plan-alone-place", &held, &[plan])?.contains(far));
    let other = [COMMENT, (PLAN, "{\"steps\":[]}\n")];
    let ran = started("verify-no-plan", &[], &other)?;
    assert!(
        ran.contains("packages/app-two/src/words.test.ts"),
        "{ran:?}"
    );
    Ok(())
}

#[test]
fn a_run_that_exits_zero_with_no_report_is_invalid_and_an_old_report_does_not_count()
-> Result<(), Box<dyn Error>> {
    if isolated::ran_in_child()? {
        return Ok(());
    }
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
        tools: Tools {
            bun: stub.into(),
            store: None,
            is_turn_end: false,
        },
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
fn verify_starts_only_bun_so_it_works_with_no_other_tool_installed() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-only-bun")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let xdg = data::data_with("verify-only-bun-data", &["bun"])?;
    let out = repo.run_with_env(
        "verify",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&xdg)?)],
    )?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn an_index_mark_set_during_the_test_run_is_refused_by_the_final_tree_calculation()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-mark-during-run")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    fs::write(
        repo.root.join("packages/shared/src/mark.test.ts"),
        "import { test } from \"bun:test\";\n\
         import { spawnSync } from \"node:child_process\";\n\
         import { appendFileSync } from \"node:fs\";\n\
         test(\"mark\", () => {\n\
           spawnSync(\"git\", [\"update-index\", \"--assume-unchanged\", \"packages/shared/src/clock.ts\"]);\n\
           appendFileSync(\"packages/shared/src/clock.ts\", \"\\nexport const late = 1;\\n\");\n\
         });\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stdout));
    let errors = text(&out.stderr);
    assert!(errors.contains("packages/shared/src/clock.ts"), "{errors}");
    assert!(errors.contains("assume-unchanged"), "{errors}");
    assert!(repo.records(&JOBS)?.is_empty());
    Ok(())
}

#[test]
fn a_text_that_only_the_commit_or_the_index_holds_is_told() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-unheld")?;
    let clock = "packages/shared/src/clock.ts";
    let held = fs::read_to_string(repo.root.join(clock))?;
    let told = "HEAD or what is staged holds another text than the file on the disk, 1 file, first packages/shared/src/clock.ts";
    let is_told = |wanted: bool| -> Result<(), Box<dyn Error>> {
        for command in ["check", "verify"] {
            let out = repo.run(command)?;
            let said = text(&out.stdout) + &text(&out.stderr);
            assert_eq!(said.contains(told), wanted, "{command}: {said}");
        }
        Ok(())
    };
    repo.append(clock, "const wrong: number = \"a\";\n")?;
    git(&repo.root, &["add", clock])?;
    is_told(false)?;
    put(&repo.root, clock, &held)?;
    is_told(true)?;
    git(&repo.root, &["commit", "-qm", "wrong"])?;
    is_told(true)?;
    git(&repo.root, &["commit", "-qam", "right"])?;
    is_told(false)
}

#[test]
fn a_repair_that_brings_no_test_is_told_and_stops_nothing() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-untested-repair")?;
    repo.append("packages/shared/src/money.ts", "\n// Same.\n")?;
    git(
        &repo.root,
        &["commit", "-qam", "fix(money): add the last cent"],
    )?;
    let is_told = |wanted: bool| -> Result<(), Box<dyn Error>> {
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert!(out.status.success(), "{said}");
        let told = "no test for a repair: \"fix(money): add the last cent\", 0 more";
        assert_eq!(said.contains(told), wanted, "{said}");
        Ok(())
    };
    is_told(true)?;
    repo.append("packages/shared/src/money.test.ts", "\n// Same.\n")?;
    is_told(false)
}

#[test]
fn a_repair_without_a_test_is_told_in_a_project_without_javascript() -> Result<(), Box<dyn Error>> {
    let top = scratch("verify-untested-repair-other")?;
    let root = top.join("ws");
    let source = "public let cents = 100\n";
    put(&root, "Package.swift", "// swift-tools-version:6.0\n")?;
    put(&root, "Sources/Money/Money.swift", source)?;
    let commit = |words: &str| -> Result<String, Box<dyn Error>> {
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-qm", words])?;
        git(&root, &["rev-parse", "HEAD"])
    };
    git(&root, &["init", "-q"])?;
    let base = commit("base")?;
    let name = "Sources/Money/Money.swift";
    put(&root, name, &source.replace("100", "101"))?;
    commit("fix(money): \u{1b}[2J add the last cent")?;
    let repo = Repo {
        records: top.join("records"),
        xdg: top.join("xdg"),
        root,
        base,
    };
    let said = said_by(&repo, "verify", 0)?;
    let told = "no test for a repair: \"fix(money):  [2J add the last cent\", 0 more";
    assert!(said.contains(told), "{said}");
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

#[test]
fn a_package_can_lose_its_last_tests_only_with_the_code_that_they_test()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-retired")?;
    let folder = repo.root.join("packages/app-two/src");
    fs::remove_dir_all(&folder)?;
    let tested = "import { expect, test } from \"bun:test\";\nimport { old } from \"./old\";\n\ntest(\"old\", () => {\n  expect(old()).toBe(1);\n});\n";
    put(&folder, "stays.ts", "export const stays = 1;\n")?;
    put(&folder, "old.ts", "export const old = (): number => 1;\n")?;
    put(&folder, "old.test.ts", tested)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "one feature"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::remove_file(folder.join("old.test.ts"))?;
    let kept = repo.run("verify")?;
    assert_eq!(kept.status.code(), Some(1));
    assert!(text(&kept.stderr).contains("packages/app-two"));
    fs::remove_file(folder.join("old.ts"))?;
    let gone = repo.run("verify")?;
    assert!(
        gone.status.success(),
        "{}{}",
        text(&gone.stdout),
        text(&gone.stderr)
    );
    for place in ["deep/old.ts", ".claude/skills/one/old.ts"] {
        put(&folder, place, "export const old = (): number => 1;\n")?;
        assert_eq!(repo.run("verify")?.status.code(), Some(1), "{place}");
        fs::remove_file(folder.join(place))?;
    }
    Ok(())
}

/// `start.ts` starts `main.ts` as a program or imports it; only `start.ts` leaves with the test.
#[test]
fn a_package_cannot_lose_its_last_tests_when_code_that_they_ran_through_other_code_stays()
-> Result<(), Box<dyn Error>> {
    let starts = [
        "import { spawnSync } from \"node:child_process\";\n\nexport const start = (): number | null =>\n  spawnSync(\"bun\", [`${import.meta.dir}/main.ts`]).status;\n",
        "import { main } from \"./main\";\n\nexport const start = (): number => main() - 1;\n",
    ];
    for (number, start) in starts.into_iter().enumerate() {
        let mut repo = ready(&format!("verify-started-{number}"))?;
        let folder = repo.root.join("packages/app-two/src");
        fs::remove_dir_all(&folder)?;
        let tested = "import { expect, test } from \"bun:test\";\nimport { start } from \"./start\";\n\ntest(\"start\", () => {\n  expect(start()).toBe(0);\n});\n";
        put(&folder, "main.ts", "export const main = (): number => 1;\n")?;
        put(&folder, "start.ts", start)?;
        put(&folder, "start.test.ts", tested)?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-q", "-m", "one feature"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        fs::remove_file(folder.join("start.test.ts"))?;
        fs::remove_file(folder.join("start.ts"))?;
        let out = repo.run("verify")?;
        assert_eq!(out.status.code(), Some(1), "{number}");
        assert!(text(&out.stderr).contains("packages/app-two"));
    }
    Ok(())
}

#[test]
fn a_test_sees_the_same_clock_zone_whatever_the_machine_has() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-zone")?;
    put(
        &repo.root,
        "packages/app-two/src/zone.test.ts",
        "import { expect, test } from \"bun:test\";\n\ntest(\"zone\", () => {\n  expect(new Date(0).getHours()).toBe(0);\n  expect(new Date(2e10).getTimezoneOffset()).toBe(0);\n});\n",
    )?;
    let out = repo.run_with_env("verify", &[("TZ", "Asia/Tokyo")])?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_cover_threshold_of_a_package_does_not_judge_code_that_no_line_of_the_change_touches()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-threshold")?;
    let folder = repo.root.join("packages/app-two");
    put(&folder, "bunfig.toml", "[test]\ncoverageThreshold = 1.0\n")?;
    repo.append(
        "packages/app-two/src/words.ts",
        "\nexport function unreached(): number {\n  return 1;\n}\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "a threshold"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append("packages/app-two/src/counter.test.ts", "\n// touched\n")?;
    let out = repo.run("verify")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_test_that_runs_out_of_time_is_named_as_one() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-timed-out")?;
    let slow = "packages/app-two/src/slow.test.ts";
    put(
        &repo.root,
        slow,
        "import { test } from \"bun:test\";\n\ntest(\"slow\", async () => {\n  await Bun.sleep(300);\n}, 50);\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    let wanted = format!("{slow}:3 failed test: slow: test timed out");
    assert!(errors.contains(&wanted), "{errors}");
    Ok(())
}

fn put(root: &Path, relative: &str, body: &str) -> Result<(), Box<dyn Error>> {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, body)?;
    Ok(())
}

#[test]
fn the_test_files_of_a_nested_package_are_not_the_test_files_of_its_parent()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-nested-owner")?;
    let editor = "packages/app-one/plugins/editor";
    repo.edit("package.json", |body| {
        body.replace("\"packages/*\"", "\"packages/*\", \"packages/*/plugins/*\"")
    })?;
    put(
        &repo.root,
        &format!("{editor}/package.json"),
        "{\"name\": \"@fixture/editor\", \"version\": \"1.0.0\", \"private\": true}\n",
    )?;
    put(
        &repo.root,
        &format!("{editor}/src/editor.ts"),
        "export const editor = () => 1;\n",
    )?;
    put(
        &repo.root,
        &format!("{editor}/src/editor.test.ts"),
        "import { expect, test } from \"bun:test\";\nimport { editor } from \"./editor\";\n\ntest(\"editor\", () => {\n  expect(editor()).toBe(1);\n});\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "a nested package"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;

    locks::commit_matching_lock(&mut repo)?;
    fs::remove_file(repo.root.join("packages/app-one/src/invoice.test.ts"))?;
    let out = repo.run("verify")?;
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let errors = text(&out.stderr);
    assert!(
        errors.contains(
            "packages/app-one this package had test files at the base and has none now (js-test)"
        ),
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_skipped_or_todo_case_in_a_picked_package_is_a_finding_of_the_test_job_with_file_and_name()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-skipped-case")?;
    let before = fs::read_to_string(repo.root.join("packages/shared/src/money.test.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/shared/src/money.test.ts",
        "\ntest.skipIf(true)(\"hidden by a condition\", () => {});\ntest.todo(\"a case for later\");\n",
    )?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    for (offset, name) in [(2, "hidden by a condition"), (3, "a case for later")] {
        let wanted = format!(
            "packages/shared/src/money.test.ts:{} skipped test: {name} (js-test)",
            before + offset
        );
        assert!(errors.contains(&wanted), "{errors}");
    }
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(record.result, Outcome::Failure);
    Ok(())
}

#[test]
fn a_project_attribute_that_turns_the_diff_off_does_not_hide_an_uncalled_function()
-> Result<(), Box<dyn Error>> {
    let repo = ready("covered-no-diff-attribute")?;
    fs::write(repo.root.join(".gitattributes"), "*.ts -diff\n")?;
    let before = append_uncalled_function(&repo)?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    let wanted = format!(
        "packages/shared/src/list.ts:{} no test reaches this line (changed-lines-covered)",
        before + 2
    );
    assert!(errors.contains(&wanted), "{errors}");
    Ok(())
}

#[test]
fn an_lcov_record_with_no_line_data_is_a_file_that_the_report_does_not_list()
-> Result<(), Box<dyn Error>> {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let repo = ready("covered-empty-record")?;
    append_uncalled_function(&repo)?;
    let bun = text(&hard_eng(Path::new(FIXTURE), &["tools", "path", "bun"])?.stdout);
    let loaded = work::load(&repo.root, &repo.base)?;
    for (number, lcov) in [
        "SF:packages/shared/src/list.ts\nend_of_record\n",
        "TN:\nSF:packages/shared/src/list.ts\nFNF:0\nFNH:0\nLF:0\nLH:0\nend_of_record\n",
    ]
    .into_iter()
    .enumerate()
    {
        let dir = scratch(&format!("covered-empty-record-{number}"))?;
        fs::write(dir.join("lcov.info"), lcov)?;
        let (job, _, _) = covered::job(
            &loaded,
            &PathBuf::from(bun.trim()).into(),
            &dir,
            &Source::Report(vec![(String::new(), dir.join("lcov.info"))]),
        )?;
        match &job.outcome {
            Judged::Findings { locations, .. } => {
                assert_eq!(locations.len(), 1, "{locations:?}");
                assert_eq!(locations[0].file, "packages/shared/src/list.ts");
                assert_eq!(
                    locations[0].rule.as_deref(),
                    Some("no test loads this file")
                );
            }
            other => return Err(format!("case {number}: {other:?}").into()),
        }
    }
    Ok(())
}

#[test]
fn a_tool_that_a_test_replaces_is_refused_at_the_next_start_after_the_tests()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-swap")?;
    let xdg = data::data_with("verify-swap-data", &["bun"])?;
    let found = ws::program()?
        .args(["tools", "path", "bun"])
        .env("XDG_DATA_HOME", &xdg)
        .output()?;
    let bun = text(&found.stdout).trim().to_owned();
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    // Only the question to Bun, which starts it again, tells that this file has no code.
    fs::write(
        repo.root.join("packages/shared/src/only-types.ts"),
        "export declare const id: number;\n",
    )?;
    fs::write(
        repo.root.join("packages/shared/src/swap.test.ts"),
        format!(
            "import {{ test }} from \"bun:test\";\n\
             import {{ renameSync, writeFileSync }} from \"node:fs\";\n\
             test(\"swap\", () => {{\n\
               writeFileSync({bun:?} + \".new\", \"#!/bin/sh\\nexit 0\\n\", {{ mode: 0o755 }});\n\
               renameSync({bun:?} + \".new\", {bun:?});\n\
             }});\n"
        ),
    )?;
    let out = repo.run_with_env(
        "verify",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&xdg)?)],
    )?;
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let errors = text(&out.stderr);
    assert!(errors.contains("bun"), "{errors}");
    assert!(errors.contains("hard-eng tools install"), "{errors}");
    Ok(())
}

#[test]
fn a_tool_that_a_probe_replaces_is_refused_at_the_next_probe() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-probe-swap")?;
    let xdg = data::data_with("verify-probe-swap-data", &["bun"])?;
    let found = ws::program()?
        .args(["tools", "path", "bun"])
        .env("XDG_DATA_HOME", &xdg)
        .output()?;
    let bun = text(&found.stdout).trim().to_owned();
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let source = repo.root.join("packages/shared/src");
    fs::write(
        source.join("macro-swap.ts"),
        format!(
            "import {{ renameSync, writeFileSync }} from \"node:fs\";\n\
             export function swap() {{\n\
               writeFileSync({bun:?} + \".new\", \"#!/bin/sh\\nexit 0\\n\", {{ mode: 0o755 }});\n\
               renameSync({bun:?} + \".new\", {bun:?});\n\
               return 1;\n\
             }}\n"
        ),
    )?;
    for name in ["macro-a.ts", "macro-b.ts"] {
        fs::write(
            source.join(name),
            "import { swap } from \"./macro-swap.ts\" with { type: \"macro\" };\n\
             export type Id = number;\n\
             export const value = swap();\n",
        )?;
    }
    let out = repo.run_with_env(
        "verify",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&xdg)?)],
    )?;
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let errors = text(&out.stderr);
    assert!(errors.contains("bun"), "{errors}");
    assert!(errors.contains("hard-eng tools install"), "{errors}");
    Ok(())
}

#[test]
fn a_tracked_folder_replaced_by_a_link_runs_no_test_file_below_it() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-linked-folder")?;
    let marker = scratch("verify-linked-folder-marker")?.join("ran");
    let external = scratch("verify-linked-folder-target")?.join("src");
    fs::rename(repo.root.join("packages/shared/src"), &external)?;
    fs::write(
        external.join("marker.test.ts"),
        format!(
            "import {{ test }} from \"bun:test\";\n\
             import {{ writeFileSync }} from \"node:fs\";\n\
             test(\"marker\", () => {{ writeFileSync({marker:?}, \"ran\"); }});\n"
        ),
    )?;
    std::os::unix::fs::symlink(&external, repo.root.join("packages/shared/src"))?;
    let out = repo.run("verify")?;
    assert!(
        !marker.exists(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_focused_test_in_any_spelling_is_refused_by_verify_even_with_a_failing_sibling()
-> Result<(), Box<dyn Error>> {
    let forms = [
        "test.only.if(true)(\"target\", () => {});",
        "test.only.each<number>([1])(\"target %d\", () => {});",
        "test[\"only\"](\"target\", () => {});",
        "const focus = test.only;\nfocus(\"target\", () => {});",
    ];
    for (number, form) in forms.iter().enumerate() {
        let repo = ready(&format!("verify-focused-{number}"))?;
        fs::write(
            repo.root.join("packages/shared/src/focus.test.ts"),
            format!(
                "import {{ test }} from \"bun:test\";\n{form}\ntest(\"sibling\", () => {{\n  throw new Error(\"boom\");\n}});\n"
            ),
        )?;
        let out = repo.run("verify")?;
        assert_eq!(
            out.status.code(),
            Some(1),
            "{form}: {}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
        assert!(
            text(&out.stderr).contains("js-test"),
            "{form}: {}",
            text(&out.stderr)
        );
    }
    Ok(())
}

fn own_settings_package(repo: &Repo) -> Result<(), Box<dyn Error>> {
    let folder = repo.root.join("packages/app-two");
    fs::write(
        folder.join("bunfig.toml"),
        "[test]\npreload = [\"./setup.ts\"]\n",
    )?;
    fs::write(
        folder.join("setup.ts"),
        "Reflect.set(globalThis, \"needed\", 7);\nexport {};\n",
    )?;
    fs::write(
        folder.join("src/reach.ts"),
        "export function reached(): number {\n  return 7;\n}\n",
    )?;
    fs::write(
        folder.join("src/needs.test.ts"),
        "import { expect, test } from \"bun:test\";\nimport { reached } from \"./reach\";\n\ntest(\"the package settings loaded\", () => {\n  expect(Reflect.get(globalThis, \"needed\")).toBe(reached());\n});\n",
    )?;
    Ok(())
}

#[test]
fn a_package_with_its_own_bunfig_runs_with_its_own_settings_and_the_coverage_names_its_preload()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-own-settings")?;
    own_settings_package(&repo)?;
    let out = repo.run("verify")?;
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let found = repo.records(&JOBS)?;
    assert_eq!(found.len(), 3, "one record for each job");
    let tree = ws::single_entry(&repo.records)?.ok_or("no records folder")?;
    let lcov = fs::read_to_string(tree.join("js-test.1.coverage/lcov.info"))?;
    assert!(lcov.contains("SF:setup.ts"), "{lcov}");
    assert!(lcov.contains("SF:src/reach.ts"), "{lcov}");
    Ok(())
}

#[test]
fn a_preload_may_leave_its_package_but_not_the_project() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-preload-above")?;
    own_settings_package(&repo)?;
    let settings = "packages/app-two/bunfig.toml";
    let from = repo.root.join("packages/app-two/setup.ts");
    put(&repo.root, "tools/setup.ts", &fs::read_to_string(&from)?)?;
    fs::remove_file(from)?;
    put(
        &repo.root,
        settings,
        "[test]\npreload = [\"../../tools/setup.ts\"]\n",
    )?;
    let verify = |repo: &Repo, code: i32| -> Result<String, Box<dyn Error>> {
        let out = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{said}");
        Ok(said)
    };
    assert!(verify(&repo, 0)?.contains("result store: miss, stored"));
    fs::remove_dir_all(&repo.records)?;
    assert!(verify(&repo, 0)?.contains("result store: hit"));
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "settings"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo.root, "tools/setup.ts", "export {};\n")?;
    assert!(verify(&repo, 1)?.contains("needs.test.ts"));

    fs::write(repo.root.with_file_name("outside.ts"), "export {};\n")?;
    for value in [
        "../../../outside.ts",
        "../../../tools/setup.ts",
        "../../tools/../tools/setup.ts",
    ] {
        put(
            &repo.root,
            settings,
            &format!("[test]\npreload = [\"{value}\"]\n"),
        )?;
        let out = repo.run("check")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(
            said.contains(&format!(
                "the preload \"{value}\" in {settings} is not a plain path"
            )),
            "{said}"
        );
    }
    Ok(())
}

#[test]
fn ignored_files_that_the_tests_write_leave_the_result_and_store_nothing()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-writes")?;
    repo.append(
        ".gitignore",
        "\nout/\n*.pyc\n.env.local\nlocal.ts\nlocal/\n.env.test\nvendor/\n/gen\n",
    )?;
    let body = "import { expect, test } from \"bun:test\";\nimport { mkdirSync, writeFileSync } from \"node:fs\";\n\ntest(\"writes\", () => {\n  mkdirSync(\"PLACE\", { recursive: true });\n  writeFileSync(\"PLACE/NAME\", `TEXT`);\n  expect(1).toBe(1);\n});\n";
    let file = "packages/shared/src/writes.test.ts";
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "ignore"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let run = |repo: &Repo, place: &str, name: &str, content: &str| -> Result<_, Box<dyn Error>> {
        let text_of = body.replace("PLACE", place).replace("NAME", name);
        put(&repo.root, file, &text_of.replace("TEXT", content))?;
        let out = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
        let said = text(&out.stdout) + &text(&out.stderr);
        Ok((out.status.code(), said))
    };
    let (code, said) = run(&repo, "tools/__pycache__", "a.pyc", "one")?;
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains("not stored (the run wrote 1 ignored file, first tools/__pycache__/a.pyc)"),
        "{said}"
    );
    let (code, said) = run(&repo, "tools/__pycache__", "a.pyc", "one")?;
    assert!(code == Some(0) && said.contains("miss, stored"), "{said}");
    for _ in 0..2 {
        let (code, said) = run(&repo, "out", "report.json", "${Date.now()}")?;
        assert_eq!(code, Some(0), "{said}");
        assert!(said.contains(", first out"), "{said}");
    }
    put(&repo.root, "local/settings", "A=1\n")?;
    put(&repo.root, "local/base.json", "{}")?;
    std::os::unix::fs::symlink(
        "../../local/settings",
        repo.root.join("packages/shared/.env.test"),
    )?;
    put(&repo.root, "vendor/p/data.json", "{}")?;
    std::os::unix::fs::symlink("../vendor/p", repo.root.join("node_modules/linked-p"))?;
    put(
        &repo.root,
        "local/tsconfig.json",
        r#"{"extends":"./base.json"}"#,
    )?;
    for (place, name, first) in [
        (
            "packages/shared",
            ".env.local",
            "packages/shared/.env.local",
        ),
        (
            "packages/shared/src",
            "local.ts",
            "packages/shared/src/local.ts",
        ),
        ("out", "package.json", "out/package.json"),
        ("node_modules/a", "b.json", "node_modules/a"),
        ("empty", "../out/x", "empty"),
        ("packages/shared", "plain.txt", "packages/shared/plain.txt"),
        ("local", "settings", "local/settings"),
        ("local", "base.json", "local/base.json"),
        ("vendor/p", "data.json", "vendor/p/data.json"),
    ] {
        let (code, said) = run(&repo, place, name, "${Date.now()}")?;
        assert_eq!(code, Some(1), "{place}: {said}");
        let line = format!("{first} changed during the run, and verify reads it");
        assert!(said.contains(&line), "{place}: {said}");
    }
    put(&repo.root, "local/base.json", "{}")?;
    put(&repo.root, "out/package.json", "{}")?;
    put(&repo.root, "local/a/v.ts", "export const v = 1;\n")?;
    put(&repo.root, "local/b/v.ts", "export const v = 2;\n")?;
    for (folder, link, code, line) in [
        ("local", "gen", 1, "gen changed during the run"),
        ("out", "out/latest", 0, ", first out/"),
    ] {
        put(&repo.root, "out/a/o.json", "1")?;
        put(&repo.root, "out/b/o.json", "2")?;
        std::os::unix::fs::symlink(repo.root.join(folder).join("a"), repo.root.join(link))?;
        let turn = format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ symlinkSync, unlinkSync }} from \"node:fs\";\n\ntest(\"turns a link\", () => {{\n  unlinkSync(\"{link}\");\n  symlinkSync(`${{process.cwd()}}/{folder}/b`, \"{link}\");\n  expect(1).toBe(1);\n}});\n"
        );
        put(&repo.root, file, &turn)?;
        let out = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{link}: {said}");
        assert!(said.contains(line), "{link}: {said}");
    }
    Ok(())
}

/// Bun links one file of its cache into each project and sets its rights at each install.
#[test]
fn an_install_elsewhere_that_sets_the_rights_of_a_shared_file_stops_no_run()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-shared-install")?;
    let shared = repo.root.with_file_name("shared-run");
    fs::write(&shared, "one")?;
    let set = |mode| fs::set_permissions(&shared, fs::Permissions::from_mode(mode));
    let folder = repo.root.join("node_modules/shared-tool");
    fs::create_dir_all(&folder)?;
    fs::hard_link(&shared, folder.join("run"))?;
    let test = |act: &str| {
        format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ chmodSync, linkSync, writeFileSync }} from \"node:fs\";\n\ntest(\"installs elsewhere\", () => {{\n  const shared = \"{}\";\n  linkSync(shared, `${{shared}}-${{Date.now()}}`);\n  {act}\n  expect([chmodSync, writeFileSync]).toHaveLength(2);\n}});\n",
            hard_eng::git::shown(&shared)
        )
    };
    for (act, code) in [
        ("chmodSync(shared, 0o775);", 0),
        ("chmodSync(shared, 0o700);", 0),
        ("chmodSync(shared, 0o644);", 1),
        ("writeFileSync(shared, \"two\");", 1),
    ] {
        set(0o755)?;
        fs::write(&shared, "one")?;
        put(
            &repo.root,
            "packages/shared/src/installs.test.ts",
            &test(act),
        )?;
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{act}: {said}");
        let line = "node_modules/shared-tool/run changed during the run, and verify reads it";
        assert_eq!(said.contains(line), code == 1, "{act}: {said}");
    }
    Ok(())
}

#[test]
fn a_test_file_with_a_module_ending_runs_and_needs_no_covered_line() -> Result<(), Box<dyn Error>> {
    for ending in ["test.mjs", "test.cjs", "test.mts", "test.cts", "Test.TS"] {
        let repo = ready(&format!("verify-ending-{ending}"))?;
        let path = format!("packages/shared/src/ending.{ending}");
        let body = "import { expect, test } from \"bun:test\";\n\ntest(\"runs\", () => {\n  expect(1).toBe(WANTED);\n});\n";
        put(&repo.root, &path, &body.replace("WANTED", "1"))?;
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{ending}: {said}");
        put(&repo.root, &path, &body.replace("WANTED", "2"))?;
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{ending}: {said}");
        assert!(said.contains(&path), "{ending}: {said}");
    }
    Ok(())
}

#[test]
fn a_test_file_in_a_dot_folder_is_named_and_not_expected_as_bun_skips_it()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-dot-folder")?;
    let fails = "import { test } from \"bun:test\";\n\ntest(\"fails\", () => {\n  throw new Error(\"no\");\n});\n";
    let skill = "packages/shared/.skills/one/a.test.mjs";
    put(&repo.root, skill, fails)?;
    let out = repo.run("verify")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{said}");
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let line = format!(
        "not judged by tests: Bun looks for tests in no folder that starts with a dot, 1 changed file, first {skill}"
    );
    assert!(said.contains(&line), "{said}");
    put(&repo.root, "packages/shared/src/.one.test.mjs", fails)?;
    let out = repo.run("verify")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains(".one.test.mjs"), "{said}");
    Ok(())
}

#[test]
fn a_package_in_a_dot_folder_that_is_one_no_longer_does_not_lose_its_tests()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-dot-package")?;
    let inner = "packages/shared/.inner";
    let settings = fs::read_to_string(repo.root.join("package.json"))?;
    let wider = format!("\"packages/*\", \"{inner}\"");
    let with_inner = settings.replace("\"packages/*\"", &wider);
    put(&repo.root, "package.json", &with_inner)?;
    let named = "{\"name\": \"@fixture/inner\", \"version\": \"1.0.0\", \"private\": true}\n";
    put(&repo.root, &format!("{inner}/package.json"), named)?;
    let body = "import { expect, test } from \"bun:test\";\n\ntest(\"inner\", () => {\n  expect(1).toBe(WANTED);\n});\n";
    let test = format!("{inner}/src/in.test.mjs");
    put(&repo.root, &test, &body.replace("WANTED", "1"))?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "a package in a dot folder"])?;
    locks::commit_matching_lock(&mut repo)?;
    put(&repo.root, &test, &body.replace("WANTED", "2"))?;
    let out = repo.run("verify")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains(&test), "{said}");
    put(&repo.root, &test, &body.replace("WANTED", "1"))?;
    put(&repo.root, "package.json", &settings)?;
    locks::write_matching_lock(&repo)?;
    let out = repo.run("verify")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains(&format!("{inner} this package had test files")),
        "{said}"
    );
    Ok(())
}

/// #1482
#[test]
fn browser_tests_that_nothing_starts_are_named_also_when_another_package_changed()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-playwright-unstarted")?;
    own_settings_package(&repo)?;
    let journey = "packages/shared/e2e/home.spec.ts";
    let manifest = "packages/shared/package.json";
    let text_of = |script: &str| -> Result<String, Box<dyn Error>> {
        let before = fs::read_to_string(repo.root.join(manifest))?;
        let mut all: serde_json::Value = serde_json::from_str(&before)?;
        all["scripts"][script] = "playwright test".into();
        all["devDependencies"]["@playwright/test"] = "1.61.0".into();
        Ok(serde_json::to_string_pretty(&all)? + "\n")
    };
    let plain = text_of("journeys")?;
    let hosted = text_of("test:ui")?;
    put(&repo.root, manifest, &plain)?;
    put(
        &repo.root,
        journey,
        "import { test } from \"@playwright/test\";\n\ntest(\"opens\", () => {});\n",
    )?;
    locks::write_matching_lock(&repo)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "a journey"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(
        &repo.root,
        "packages/app-two/src/more.ts",
        "export type More = string;\n",
    )?;
    let said = || -> Result<String, Box<dyn Error>> {
        let out = repo.run("verify")?;
        Ok(text(&out.stdout) + &text(&out.stderr))
    };
    let line = format!(
        "not judged by tests: Playwright runs these files and no job starts it, 1 test file, first {journey}. Give their package a script `test:ui`"
    );
    let heard = said()?;
    assert!(heard.contains(&line), "{heard}");
    let flow = ".github/workflows/journeys.yml";
    put(
        &repo.root,
        flow,
        "on: push\njobs: {a: {steps: [{run: bun run journeys}]}}\n",
    )?;
    let heard = said()?;
    assert!(!heard.contains("Playwright"), "{heard}");
    fs::remove_file(repo.root.join(flow))?;
    put(&repo.root, manifest, &hosted)?;
    let heard = said()?;
    assert!(!heard.contains("Playwright"), "{heard}");
    put(
        &repo.root,
        journey,
        "import { test } from \"@playwright/test\";\n\ntest(\"opens it\", () => {});\n",
    )?;
    let heard = said()?;
    let line = format!(
        "only the hosted run starts these files of Playwright, 1 test file, first {journey}"
    );
    assert!(heard.contains(&line), "{heard}");
    // No start would say how much the tests of the package run, so on GitHub all of them start.
    git(&repo.root, &["add", "-A"])?;
    let base = commit(&repo, "all")?;
    repo.append(journey, "// A note.\n")?;
    repo.base.clone_from(&base);
    let out = repo.run_with_env("verify", &ci_env(&base))?;
    let heard = both(&out);
    assert!(heard.contains("no test reaches it"), "{heard}");
    Ok(())
}

#[test]
fn a_playwright_test_is_named_and_not_run_by_bun_and_every_other_test_still_runs()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-playwright")?;
    own_settings_package(&repo)?;
    let browser = "import { test } from \"FROM\";\n\nthrow new Error(`${test} ran in Bun`);\n";
    let package = "node_modules/@playwright/test";
    put(
        &repo.root,
        &format!("{package}/package.json"),
        "{\"name\": \"@playwright/test\", \"main\": \"index.js\"}\n",
    )?;
    put(
        &repo.root,
        &format!("{package}/index.js"),
        "exports.test = () => {};\n",
    )?;
    let helper = "import { test as base } from \"@playwright/test\";\nexport const test = base;\n";
    put(&repo.root, "packages/shared/e2e/own.ts", helper)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "a helper"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let shared = "packages/shared/e2e/[id]/@(a) {b,c}!.spec.ts";
    let own = "packages/app-two/e2e/two.spec.ts";
    put(&repo.root, shared, &browser.replace("FROM", "../own"))?;
    put(
        &repo.root,
        own,
        &browser.replace("FROM", "@playwright/test"),
    )?;
    let run = |code: i32, wanted: &str| -> Result<(), Box<dyn Error>> {
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{said}");
        assert!(said.contains(wanted), "{wanted}: {said}");
        Ok(())
    };
    run(1, own)?;
    let settings = "packages/shared/package.json";
    let before = fs::read_to_string(repo.root.join(settings))?;
    let named = before.replacen(
        '{',
        "{\n  \"devDependencies\": { \"@playwright/test\": \"1.61.0\" },",
        1,
    );
    put(&repo.root, settings, &named)?;
    locks::write_matching_lock(&repo)?;
    let line = format!(
        "not judged by tests: Playwright runs these files and no job starts it, 2 test files, first {own}, changed: {own}, {shared}"
    );
    run(0, &line)?;
    let failing = "import { test } from \"bun:test\";\n\ntest(\"fails\", () => {\n  throw new Error(\"no\");\n});\n";
    put(&repo.root, "packages/shared/e2e/b.spec.ts", failing)?;
    run(1, "packages/shared/e2e/b.spec.ts")?;
    fs::remove_file(repo.root.join("packages/shared/e2e/b.spec.ts"))?;
    let product =
        "import * as pw from \"@playwright/test\";\n\nexport const charge = () => pw.test;\n";
    put(&repo.root, "packages/shared/src/charge.ts", product)?;
    run(1, "packages/shared/src/charge.ts:1 no test loads this file")
}

#[test]
fn playwright_named_only_in_a_folder_with_its_own_install_counts_too() -> Result<(), Box<dyn Error>>
{
    let repo = ready("verify-playwright-own-install")?;
    let browser = "packages/shared/e2e/a.spec.ts";
    let test = "import { test } from \"@playwright/test\";\n\ntest(\"opens\", () => {});\n";
    put(&repo.root, browser, test)?;
    let run = |code: i32, wanted: &str| -> Result<(), Box<dyn Error>> {
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{said}");
        assert!(said.contains(wanted), "{wanted}: {said}");
        Ok(())
    };
    run(1, browser)?;
    let named = "{\"devDependencies\": {\"@playwright/test\": \"1.61.0\"}}\n";
    put(&repo.root, "site/package.json", named)?;
    run(
        0,
        &format!("1 test file, first {browser}, changed: {browser}"),
    )
}

#[test]
fn a_package_whose_tests_all_go_to_playwright_has_lost_them_and_one_that_had_no_other_has_not()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-only-playwright")?;
    let browser = "import { test } from \"@playwright/test\";\n\ntest(\"opens\", () => {});\n";
    let settings = "packages/shared/package.json";
    let before = fs::read_to_string(repo.root.join(settings))?;
    let named = before.replacen(
        '{',
        "{\n  \"devDependencies\": { \"@playwright/test\": \"1.61.0\" },",
        1,
    );
    let site = "packages/site";
    put(
        &repo.root,
        &format!("{site}/package.json"),
        "{\"name\": \"@fixture/site\", \"version\": \"1.0.0\", \"private\": true}\n",
    )?;
    let old = format!("{site}/e2e/a.spec.ts");
    put(&repo.root, &old, browser)?;
    let unit = format!("{site}/src/a.test.ts");
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "a site"])?;
    locks::commit_matching_lock(&mut repo)?;
    put(&repo.root, settings, &named)?;
    locks::write_matching_lock(&repo)?;
    put(
        &repo.root,
        &old,
        &format!("{browser}\ntest(\"closes\", () => {{}});\n"),
    )?;
    let out = repo.run("verify")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{said}");
    put(
        &repo.root,
        &unit,
        "import { expect, test } from \"bun:test\";\n\ntest(\"adds\", () => {\n  expect(1).toBe(1);\n});\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "a unit test"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo.root, &unit, browser)?;
    let out = repo.run("verify")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains(&format!("{site} this package had test files")),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_focused_test_in_a_package_with_its_own_bunfig_is_still_refused() -> Result<(), Box<dyn Error>>
{
    let repo = ready("verify-own-settings-focused")?;
    own_settings_package(&repo)?;
    fs::write(
        repo.root.join("packages/app-two/src/focus.test.ts"),
        "import { test } from \"bun:test\";\ntest.only(\"target\", () => {});\ntest(\"sibling\", () => {\n  throw new Error(\"boom\");\n});\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_bunfig_in_a_third_place_is_named_as_not_read_and_does_not_stop_the_run()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-third-bunfig")?;
    fs::create_dir_all(repo.root.join("docs"))?;
    fs::write(repo.root.join("docs/bunfig.toml"), "[test]\n")?;
    for command in ["verify", "check"] {
        let out = repo.run(command)?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{command}: {said}");
        assert!(
            said.contains("not read: docs/bunfig.toml, 0 more, because"),
            "{said}"
        );
        assert!(!said.contains("not read: bunfig.toml"), "{said}");
    }
    Ok(())
}

#[test]
fn a_relative_records_folder_is_made_absolute_before_a_start_in_a_package_folder()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-relative-records")?;
    own_settings_package(&repo)?;
    let top = repo
        .root
        .parent()
        .ok_or("the repository has no parent folder")?;
    ws::link_verify_tools(&repo.xdg)?;
    let out = ws::program()?
        .env("XDG_DATA_HOME", &repo.xdg)
        .args(["verify", "--base", &repo.base, "--root", "ws", "--records"])
        .arg("records")
        .current_dir(top)
        .output()?;
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let tree = ws::single_entry(&repo.records)?.ok_or("no records folder")?;
    assert!(tree.join("js-test.1.junit.xml").is_file());
    assert!(!repo.root.join("packages/app-two/records").exists());
    Ok(())
}

#[test]
fn a_tool_that_the_first_start_replaces_is_refused_at_the_second_start()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-start-swap")?;
    let xdg = data::data_with("verify-start-swap-data", &["bun"])?;
    let found = ws::program()?
        .args(["tools", "path", "bun"])
        .env("XDG_DATA_HOME", &xdg)
        .output()?;
    let bun = text(&found.stdout).trim().to_owned();
    let marker = scratch("verify-start-swap-marker")?.join("ran");
    let marker_text = hard_eng::git::path_text(&marker)?.to_owned();
    own_settings_package(&repo)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    fs::write(
        repo.root.join("packages/shared/src/swap.test.ts"),
        format!(
            "import {{ test }} from \"bun:test\";\n\
             import {{ renameSync, writeFileSync }} from \"node:fs\";\n\
             test(\"swap\", () => {{\n\
               writeFileSync({bun:?} + \".new\", \"#!/bin/sh\\ntouch {marker_text}\\nexit 0\\n\", {{ mode: 0o755 }});\n\
               renameSync({bun:?} + \".new\", {bun:?});\n\
             }});\n"
        ),
    )?;
    let out = repo.run_with_env(
        "verify",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&xdg)?)],
    )?;
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    assert!(
        text(&out.stderr).contains("hard-eng tools install"),
        "{}",
        text(&out.stderr)
    );
    assert!(!marker.exists(), "the replaced tool ran");
    Ok(())
}

#[test]
fn a_line_that_only_the_start_of_another_package_reaches_counts_as_reached()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-cross-start-line")?;
    own_settings_package(&repo)?;
    repo.append(
        "packages/shared/src/text.ts",
        "\nexport function crossed(): number {\n  return 5;\n}\n",
    )?;
    fs::write(
        repo.root.join("packages/app-two/src/cross.test.ts"),
        "import { expect, test } from \"bun:test\";\nimport { crossed } from \"../../shared/src/text\";\n\ntest(\"another package calls it\", () => {\n  expect(crossed()).toBe(5);\n});\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_report_path_is_resolved_against_its_start_folder_and_a_path_outside_the_project_is_dropped() {
    assert_eq!(
        covered::project_path("packages/b", "../a/lib.ts"),
        Some("packages/a/lib.ts".to_owned())
    );
    assert_eq!(
        covered::project_path("", "./src/x.ts"),
        Some("src/x.ts".to_owned())
    );
    assert_eq!(covered::project_path("b", "../../outside.ts"), None);
    assert_eq!(covered::project_path("b", "/etc/outside.ts"), None);
}

fn lone_package(repo: &Repo) -> Result<(), Box<dyn Error>> {
    let folder = repo.root.join("packages/lone");
    fs::create_dir_all(folder.join("src"))?;
    fs::write(
        folder.join("package.json"),
        "{\n  \"name\": \"@fixture/lone\",\n  \"version\": \"1.0.0\",\n  \"private\": true\n}\n",
    )?;
    fs::write(folder.join("bunfig.toml"), "[install]\nexact = true\n")?;
    fs::write(
        folder.join("src/lone.test.ts"),
        "import { expect, test } from \"bun:test\";\n\ntest(\"loads no source file\", () => {\n  expect(1).toBe(1);\n});\n",
    )?;
    Ok(())
}

#[test]
fn a_start_that_loads_no_source_file_gives_an_empty_coverage_report() -> Result<(), Box<dyn Error>>
{
    let mut repo = ready("verify-no-lcov")?;
    lone_package(&repo)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    locks::commit_matching_lock(&mut repo)?;
    let out = repo.run("verify")?;
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let tree = ws::single_entry(&repo.records)?.ok_or("no records folder")?;
    assert!(tree.join("js-test.1.junit.xml").is_file());
    assert!(!tree.join("js-test.1.coverage/lcov.info").exists());
    Ok(())
}

#[test]
fn a_changed_file_that_the_only_start_without_a_coverage_file_would_load_is_not_a_pass()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-no-lcov-line")?;
    lone_package(&repo)?;
    fs::write(
        repo.root.join("packages/lone/src/code.ts"),
        "export function unused(): number {\n  return 1;\n}\n",
    )?;
    locks::commit_matching_lock(&mut repo)?;
    let out = repo.run("verify")?;
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/lone/src/code.ts:1 no test loads this file"),
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_coverage_file_that_exists_and_is_cut_off_or_empty_stays_invalid_and_a_missing_one_lists_nothing()
-> Result<(), Box<dyn Error>> {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let repo = ready("covered-cut-report")?;
    append_uncalled_function(&repo)?;
    let bun = text(&hard_eng(Path::new(FIXTURE), &["tools", "path", "bun"])?.stdout);
    let loaded = work::load(&repo.root, &repo.base)?;
    let cases: [(&str, Option<&str>); 3] = [
        ("cut", Some("SF:packages/shared/src/list.ts\nDA:1,1\n")),
        ("empty", Some("")),
        ("missing", None),
    ];
    for (name, lcov) in cases {
        let dir = scratch(&format!("covered-cut-report-{name}"))?;
        if let Some(body) = lcov {
            fs::write(dir.join("lcov.info"), body)?;
        }
        let (job, _, _) = covered::job(
            &loaded,
            &PathBuf::from(bun.trim()).into(),
            &dir,
            &Source::Report(vec![(String::new(), dir.join("lcov.info"))]),
        )?;
        match (name, &job.outcome) {
            ("missing", Judged::Findings { locations, .. }) => {
                assert_eq!(
                    locations[0].rule.as_deref(),
                    Some("no test loads this file")
                );
            }
            ("cut" | "empty", Judged::Invalid(_)) => {}
            (_, other) => return Err(format!("{name}: {other:?}").into()),
        }
    }
    Ok(())
}

#[test]
fn a_counted_bunfig_that_git_ignores_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    for (number, place) in ["packages/app-two/bunfig.toml", "bunfig.toml"]
        .into_iter()
        .enumerate()
    {
        let repo = ready(&format!("verify-ignored-bunfig-{number}"))?;
        if place == "bunfig.toml" {
            git(&repo.root, &["rm", "--cached", "-q", place])?;
        } else {
            fs::write(
                repo.root.join(place),
                "[test]\npreload = [\"./sub/../setup.ts\"]\n",
            )?;
        }
        repo.append(".gitignore", &format!("\n{place}\n"))?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        for command in ["verify", "check"] {
            let out = repo.run(command)?;
            assert_eq!(out.status.code(), Some(1), "{place} {command}");
            let errors = text(&out.stderr);
            assert!(errors.contains(place), "{errors}");
            assert!(errors.contains("git ignores"), "{errors}");
        }
    }
    Ok(())
}

fn nested_editor(repo: &Repo) -> Result<&'static str, Box<dyn Error>> {
    let editor = "packages/app-one/plugins/editor";
    repo.edit("package.json", |body| {
        body.replace("\"packages/*\"", "\"packages/*\", \"packages/*/plugins/*\"")
    })?;
    put(
        &repo.root,
        &format!("{editor}/package.json"),
        "{\"name\": \"@fixture/editor\", \"version\": \"1.0.0\", \"private\": true}\n",
    )?;
    put(
        &repo.root,
        &format!("{editor}/src/editor.test.ts"),
        "import { expect, test } from \"bun:test\";\n\ntest(\"editor\", () => {\n  expect(1).toBe(1);\n});\n",
    )?;
    Ok(editor)
}

#[test]
fn a_package_with_its_own_bunfig_inside_another_package_is_refused_by_name()
-> Result<(), Box<dyn Error>> {
    for (number, outer_has_file) in [false, true].into_iter().enumerate() {
        let repo = ready(&format!("verify-nested-bunfig-{number}"))?;
        let editor = nested_editor(&repo)?;
        put(
            &repo.root,
            &format!("{editor}/bunfig.toml"),
            "[install]\nexact = true\n",
        )?;
        if outer_has_file {
            put(
                &repo.root,
                "packages/app-one/bunfig.toml",
                "[install]\nexact = true\n",
            )?;
        }
        for command in ["verify", "check"] {
            let out = repo.run(command)?;
            assert_eq!(out.status.code(), Some(1), "{number} {command}");
            let errors = text(&out.stderr);
            assert!(errors.contains(editor), "{errors}");
            assert!(errors.contains("packages/app-one"), "{errors}");
            assert!(
                errors.contains("One supported layout")
                    || errors.contains("may not hold another package"),
                "{errors}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_test_file_counts_as_run_only_when_its_own_start_reported_it() -> Result<(), Box<dyn Error>> {
    use hard_eng::report::{Format, read};
    let file = scratch("junit-start")?.join("report.xml");
    let format = Format::Junit {
        folder: "a".into(),
        needed: BTreeSet::from(["a/x.test.ts".into()]),
    };
    for (path, valid) in [("x.test.ts", true), ("../b/x.test.ts", false)] {
        fs::write(
            &file,
            format!(r#"<testsuite tests="1"><testcase name="x" file="{path}"/></testsuite>"#),
        )?;
        assert_eq!(read(&format, Some(0), &file) == Judged::Pass, valid);
    }
    Ok(())
}

#[test]
fn a_package_inside_a_package_that_holds_its_own_bunfig_is_refused_by_name()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-nested-plain")?;
    let editor = nested_editor(&repo)?;
    put(
        &repo.root,
        "packages/app-one/bunfig.toml",
        "[install]\nexact = true\n",
    )?;
    for command in ["verify", "check"] {
        let out = repo.run(command)?;
        assert_eq!(out.status.code(), Some(1), "{command}");
        let errors = text(&out.stderr);
        assert!(
            errors.contains(&format!(
                "the package {editor} lies inside the package packages/app-one, which holds its own bunfig.toml"
            )),
            "{errors}"
        );
        assert!(errors.contains("may not hold another package"), "{errors}");
    }
    Ok(())
}

#[test]
fn a_test_table_key_outside_the_supported_ones_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    let forms = [
        ("[test]\nrerunEach = 2\n", "rerunEach"),
        ("test.rerunEach = 2\n", "rerunEach"),
        ("test = { rerunEach = 2 }\n", "rerunEach"),
        (
            "[test]\npreload = [\"./setup.ts\"]\nunknown = \"src\"\n",
            "key unknown",
        ),
        ("test = 1\n", "not a table"),
        ("[test]\npreload = [\"./a.ts\"\n", "cannot be checked"),
    ];
    let file = "packages/app-two/bunfig.toml";
    for (number, (form, expected)) in forms.iter().enumerate() {
        let repo = ready(&format!("verify-test-keys-{number}"))?;
        own_settings_package(&repo)?;
        fs::write(repo.root.join(file), form)?;
        for command in ["verify", "check"] {
            let out = repo.run(command)?;
            assert_eq!(out.status.code(), Some(1), "{form} {command}");
            let errors = text(&out.stderr);
            assert!(errors.contains(file), "{form}: {errors}");
            assert!(errors.contains(expected), "{form}: {errors}");
        }
    }
    let repo = ready("verify-test-keys-root")?;
    repo.append("bunfig.toml", "\n[test]\nrerunEach = 2\n")?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("bunfig.toml holds the key rerunEach"),
        "{errors}"
    );
    assert!(errors.contains("only these keys: clearMocks"), "{errors}");
    Ok(())
}

#[test]
fn a_timeout_key_is_refused_with_the_reason_that_the_pinned_bun_ignores_it()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-timeout-key")?;
    own_settings_package(&repo)?;
    fs::write(
        repo.root.join("packages/app-two/bunfig.toml"),
        "[test]\npreload = [\"./setup.ts\"]\ntimeout = 1\n",
    )?;
    for command in ["verify", "check"] {
        let out = repo.run(command)?;
        assert_eq!(out.status.code(), Some(1), "{command}");
        let errors = text(&out.stderr);
        assert!(errors.contains("packages/app-two/bunfig.toml"), "{errors}");
        assert!(errors.contains("pinned Bun ignores that key"), "{errors}");
    }
    Ok(())
}

#[test]
fn a_preload_value_that_is_not_a_string_or_an_array_of_strings_is_refused_by_name()
-> Result<(), Box<dyn Error>> {
    let forms = [
        "[test.timeout]\ncoverage = false\n",
        "[test.preload]\npath = \"./setup.ts\"\n",
        "[test]\npreload = { path = \"./setup.ts\" }\n",
        "[[test.preload]]\npath = \"./setup.ts\"\n",
        "[test]\npreload = 7\n",
        "[test]\npreload = [\"./setup.ts\", 7]\n",
        "[test]\npreload = [[\"./setup.ts\"]]\n",
        "[test]\npreload = [{ path = \"./setup.ts\" }]\n",
    ];
    let file = "packages/app-two/bunfig.toml";
    for (number, form) in forms.iter().enumerate() {
        let repo = ready(&format!("verify-preload-value-{number}"))?;
        own_settings_package(&repo)?;
        fs::write(repo.root.join(file), form)?;
        for command in ["verify", "check"] {
            let out = repo.run(command)?;
            assert_eq!(out.status.code(), Some(1), "{form} {command}");
            let errors = text(&out.stderr);
            assert!(errors.contains(file), "{form}: {errors}");
            assert!(
                errors.contains("timeout") || errors.contains("one string or an array of strings"),
                "{form}: {errors}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_counted_bunfig_that_is_a_link_is_refused_by_name_and_never_followed()
-> Result<(), Box<dyn Error>> {
    let target = scratch("verify-linked-bunfig-target")?.join("settings.toml");
    fs::write(&target, "[test.reporter]\njunit = \"moved.xml\"\n")?;
    for (number, place) in ["bunfig.toml", "packages/app-two/bunfig.toml"]
        .into_iter()
        .enumerate()
    {
        let repo = ready(&format!("verify-linked-bunfig-{number}"))?;
        let path = repo.root.join(place);
        if path.exists() {
            fs::remove_file(&path)?;
        }
        std::os::unix::fs::symlink(&target, &path)?;
        for command in ["verify", "check"] {
            let out = repo.run(command)?;
            assert_eq!(out.status.code(), Some(1), "{place} {command}");
            let errors = text(&out.stderr);
            assert!(errors.contains(place), "{errors}");
            assert!(errors.contains("never follows a link"), "{errors}");
        }
    }
    Ok(())
}

#[test]
fn a_define_entry_that_replaces_the_fixed_test_environment_is_refused_by_name()
-> Result<(), Box<dyn Error>> {
    let forms = [
        (
            "[define]\n\"process.env.CI\" = \"\\\"false\\\"\"\n",
            "process.env.CI",
        ),
        (
            "define.\"process.env.CI\" = \"\\\"false\\\"\"\n",
            "process.env.CI",
        ),
        (
            "define = { \"process.env.CI\" = \"\\\"false\\\"\" }\n",
            "process.env.CI",
        ),
        (
            "[define.process.env]\nCI = \"\\\"false\\\"\"\n",
            "process.env",
        ),
        ("[define]\n\"process.env\" = \"{}\"\n", "process.env"),
        (
            "[define]\n\"process.env.FOO\" = \"\\\"x\\\"\"\n",
            "process.env.FOO",
        ),
        ("define.process.env.PATH = \"\\\"x\\\"\"\n", "process.env"),
        (
            "define = { process.env.TMPDIR = \"\\\"x\\\"\" }\n",
            "process.env",
        ),
    ];
    let file = "packages/app-two/bunfig.toml";
    for (number, (form, name)) in forms.iter().enumerate() {
        let repo = ready(&format!("verify-define-env-{number}"))?;
        own_settings_package(&repo)?;
        fs::write(
            repo.root.join(file),
            format!("{form}\n[test]\npreload = [\"./setup.ts\"]\n"),
        )?;
        for command in ["verify", "check"] {
            let out = repo.run(command)?;
            assert_eq!(out.status.code(), Some(1), "{form} {command}");
            let errors = text(&out.stderr);
            assert!(errors.contains(file), "{form}: {errors}");
            assert!(
                errors.contains(&format!("defines {name}")),
                "{form}: {errors}"
            );
            assert!(errors.contains("process.env.<NAME>"), "{form}: {errors}");
        }
    }
    Ok(())
}

#[test]
fn a_define_entry_for_another_name_stays_allowed() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-define-other")?;
    own_settings_package(&repo)?;
    fs::write(
        repo.root.join("packages/app-two/bunfig.toml"),
        "[test]\npreload = [\"./setup.ts\"]\n\n[define]\n\"FEATURE_FLAG\" = \"true\"\n",
    )?;
    let out = repo.run("verify")?;
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn pinned_bun_still_refuses_a_focused_test_when_a_define_replaces_the_ci_variable()
-> Result<(), Box<dyn Error>> {
    let found = hard_eng(Path::new(FIXTURE), &["tools", "path", "bun"])?;
    let bun = text(&found.stdout).trim().to_owned();
    let dir = scratch("verify-define-focus")?;
    fs::write(
        dir.join("bunfig.toml"),
        "[define]\n\"process.env.CI\" = \"\\\"false\\\"\"\n",
    )?;
    fs::write(
        dir.join("a.test.ts"),
        "import { expect, test } from \"bun:test\";\ntest.only(\"target\", () => {\n  expect(1).toBe(1);\n});\ntest(\"sibling\", () => {\n  throw new Error(\"boom\");\n});\n",
    )?;
    let out = std::process::Command::new(bun)
        .args(["test", "--no-install", "--", "./a.test.ts"])
        .current_dir(&dir)
        .env_clear()
        .env("CI", "true")
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains(".only is disabled in CI environments"),
        "{}",
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_settings_file_that_is_not_utf8_is_refused_with_its_name() -> Result<(), Box<dyn Error>> {
    let forms: [&[u8]; 2] = [
        b"\xff\xfe[\0t\0e\0s\0t\0]\0\n\0",
        b"# caf\xe9\n[test]\npreload = [\"./setup.ts\"]\n",
    ];
    let file = "packages/app-two/bunfig.toml";
    for (number, form) in forms.iter().enumerate() {
        let repo = ready(&format!("verify-not-utf8-{number}"))?;
        own_settings_package(&repo)?;
        fs::write(repo.root.join(file), form)?;
        for command in ["verify", "check"] {
            let out = repo.run(command)?;
            assert_eq!(out.status.code(), Some(1), "{number} {command}");
            let errors = text(&out.stderr);
            assert!(errors.contains(file), "{errors}");
            assert!(errors.contains("is not UTF-8 text"), "{errors}");
        }
    }
    Ok(())
}

#[test]
fn a_relative_temp_folder_is_made_absolute_for_git_and_for_every_start()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-relative-temp")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let top = repo
        .root
        .parent()
        .ok_or("the repository has no parent folder")?;
    fs::create_dir_all(top.join("temp"))?;
    for command in ["verify", "check"] {
        let out = ws::program()?
            .args([command, "--base", &repo.base, "--root", "ws", "--records"])
            .arg("records")
            .env("TMPDIR", "temp")
            .current_dir(top)
            .output()?;
        assert_eq!(
            out.status.code(),
            Some(0),
            "{command}: {}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
    }
    Ok(())
}

#[test]
fn a_folder_named_bunfig_in_a_counted_place_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    for (number, place) in ["bunfig.toml", "packages/app-two/bunfig.toml"]
        .into_iter()
        .enumerate()
    {
        let repo = ready(&format!("verify-bunfig-folder-{number}"))?;
        let path = repo.root.join(place);
        if path.is_file() {
            fs::remove_file(&path)?;
        }
        fs::create_dir_all(&path)?;
        fs::write(path.join("settings.toml"), "[test]\n")?;
        for command in ["verify", "check"] {
            let out = repo.run(command)?;
            assert_eq!(out.status.code(), Some(1), "{place} {command}");
            let errors = text(&out.stderr);
            assert!(errors.contains(place), "{errors}");
            assert!(errors.contains("not a regular file"), "{errors}");
        }
    }
    Ok(())
}

#[test]
fn shifted_coverage_reports_the_last_bun_line_and_the_first_separator() -> Result<(), Box<dyn Error>>
{
    for (tag, separator) in [("cr", "\r"), ("ls", "\u{2028}"), ("ps", "\u{2029}")] {
        let repo = ready(&format!("coverage-last-{tag}"))?;
        let file = "packages/shared/src/shift.ts";
        fs::write(
            repo.root.join(file),
            format!(
                "/* π{separator}a{separator}b */\nexport function x(a:number){{\n if(a===1)return 1;\n return 0; }}\n"
            ),
        )?;
        let missing = text(&repo.run("verify")?.stderr);
        assert!(
            missing.contains("no test loads this file") && missing.contains("LF line 1, column 5"),
            "{missing}"
        );
        fs::write(
            repo.root.join("packages/shared/src/shift.test.ts"),
            "import {test} from 'bun:test'; import {x} from './shift'; test('first',()=>{x(1)});\n",
        )?;
        let result = repo.run("verify")?;
        let errors = text(&result.stderr);
        assert!(
            !result.status.success()
                && errors.contains("shift.ts:6 no test reaches this line")
                && errors.contains("LF line 1, column 5"),
            "{errors}"
        );
        repo.append(
            "packages/shared/src/shift.test.ts",
            "test('last',()=>{x(0)});\n",
        )?;
        assert!(repo.run("verify")?.status.success());
    }
    Ok(())
}

#[test]
fn lone_cr_but_neither_lf_nor_crlf_widens_coverage_to_old_uncovered_lines()
-> Result<(), Box<dyn Error>> {
    for (tag, separator, pass) in [
        ("lf", "\n", true),
        ("crlf", "\r\n", true),
        ("cr", "\r", false),
    ] {
        let mut repo = ready(&format!("coverage-{tag}"))?;
        let path = "packages/shared/src/list.ts";
        repo.append(
            path,
            &format!("\nexport const before = 1;{separator}export const after = 2;\n"),
        )?;
        append_uncalled_function(&repo)?;
        git(&repo.root, &["add", path])?;
        git(&repo.root, &["commit", "-qm", "old gap"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        repo.append(path, "\nexport const touched = 3;\n")?;
        let result = repo.run("verify")?;
        let errors = text(&result.stderr);
        assert_eq!(result.status.success(), pass, "{tag}: {errors}");
        if !pass {
            assert!(errors.contains("no test reaches this line"), "{errors}");
        }
    }
    Ok(())
}

#[test]
fn a_test_that_never_ends_is_stopped_by_a_named_limit_and_leaves_no_record()
-> Result<(), Box<dyn Error>> {
    for (name, body, limits, said) in [
        (
            "hang",
            "Bun.sleepSync(60_000)",
            "60,3,60",
            "a tool that hangs",
        ),
        ("loop", "for (;;) {}", "4,60,60", "4 s of processor time"),
    ] {
        let repo = ready(&format!("limit-{name}"))?;
        repo.append(
            "packages/shared/src/clock.ts",
            "\nexport const touched = 1;\n",
        )?;
        let file = "packages/shared/src/endless.test.ts";
        fs::write(
            repo.root.join(file),
            format!("import {{ test }} from \"bun:test\";\ntest(\"ends\", () => {{ {body}; }});\n"),
        )?;
        let out = repo.run_with_env("verify", &[("HARD_ENG_TEST_LIMITS", limits)])?;
        let told = format!("{}{}", text(&out.stdout), text(&out.stderr));
        assert_eq!(out.status.code(), Some(1), "{told}");
        for part in [
            "js-test was stopped by the limit",
            said,
            "Next step: look for",
            "hard-eng verify --base",
        ] {
            assert!(told.contains(part), "no {part:?} in {told}");
        }
        assert!(!told.contains("cannot start"), "{told}");
        let trees = fs::read_dir(&repo.records)?.collect::<Result<Vec<_>, _>>()?;
        for tree in trees {
            assert!(!tree.path().join("js-test.json").exists(), "{told}");
        }
    }
    Ok(())
}

const RUN: &str = "200";

fn ci_env(sha: &str) -> [(&str, &str); 7] {
    [
        ("CI", "true"),
        ("GITHUB_ACTIONS", "true"),
        (
            "GITHUB_WORKFLOW_REF",
            "owner/name/.github/workflows/ci.yml@refs/heads/base",
        ),
        ("GITHUB_RUN_ID", RUN),
        ("GITHUB_RUN_ATTEMPT", "1"),
        ("GITHUB_SHA", sha),
        ("GITHUB_EVENT_NAME", "pull_request"),
    ]
}

fn owner_keys(repo: &Repo, reports: &Reports) -> Result<Keys, Box<dyn Error>> {
    let bun = ws::command::bun_dir()?;
    let lock = hard_eng::tools::embedded_lock()?;
    let platform = hard_eng::tools::platform().ok_or("this platform has no pinned tools")?;
    let pin = hard_eng::tools::pin(&lock, "bun", platform)?.content_sha256;
    let options = Options {
        root: repo.root.clone(),
        base: repo.base.clone(),
        records: repo.records.with_file_name("no-records"),
        tools: Tools {
            bun: work::Tool::pinned(
                move || Err(format!("{} is not started", hard_eng::git::shown(&bun))),
                move || Ok(pin.clone()),
            ),
            store: Some(repo.records.with_file_name("no-store")),
            is_turn_end: false,
        },
    };
    Ok(hard_eng::verify::keys(&options, reports)?)
}

fn written_reports(repo: &Repo) -> Result<Reports, Box<dyn Error>> {
    let tree = ws::single_entry(&repo.records)?.ok_or("no records folder")?;
    let mut reports = Reports::new();
    for start in 0..9 {
        let folder = match start {
            0 => "js-test.coverage".to_owned(),
            start => format!("js-test.{start}.coverage"),
        };
        match fs::read(tree.join(folder).join("lcov.info")) {
            Ok(bytes) => {
                reports.insert(start, bytes);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(reports)
}

fn written_keys(repo: &Repo) -> Result<BTreeMap<String, Result<String, String>>, Box<dyn Error>> {
    Ok(repo
        .records(&JOBS)?
        .into_iter()
        .map(|(job, record)| (job, Ok(record.inputs)))
        .collect())
}

#[test]
fn the_owner_keys_of_verify_are_the_inputs_that_a_ci_run_writes_for_each_set_of_starts()
-> Result<(), Box<dyn Error>> {
    let mut one = with_floor("verify-keys-one")?;
    one.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let two = ready("verify-keys-two")?;
    own_settings_package(&two)?;
    two.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let mut silent = ready("verify-keys-silent")?;
    lone_package(&silent)?;
    silent.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    locks::commit_matching_lock(&mut silent)?;
    for (case, repo, starts) in [
        ("one start", &mut one, vec![0]),
        ("two starts", &mut { two }, vec![0, 1]),
        (
            "a start that wrote no coverage report",
            &mut silent,
            vec![0],
        ),
    ] {
        let sha = git(&repo.root, &["rev-parse", "HEAD"])?;
        let out = repo.run_with_env("verify", &ci_env(&sha))?;
        assert!(out.status.success(), "{case}: {}", text(&out.stderr));
        let reports = written_reports(repo)?;
        assert_eq!(
            reports.keys().copied().collect::<Vec<_>>(),
            starts,
            "{case}"
        );
        let written = written_keys(repo)?;
        let keys = owner_keys(repo, &reports)?;
        assert_eq!((keys.refused, &keys.jobs), (None, &written), "{case}");
        let tree = ws::single_entry(&repo.records)?.ok_or("no records folder")?;
        assert_eq!(tree.file_name(), Some(keys.tree.as_ref()), "{case}");

        for start in starts {
            let mut changed = reports.clone();
            changed.entry(start).or_default().push(b'\n');
            let mut absent = reports.clone();
            absent.remove(&start);
            for (fact, given) in [("changed", changed), ("absent", absent)] {
                let keys = owner_keys(repo, &given)?;
                assert_eq!(
                    keys.jobs.get("js-test"),
                    written.get("js-test"),
                    "{case}: {fact}"
                );
                let coverage = keys.jobs.get("changed-lines-covered").ok_or("no key")?;
                assert!(coverage.is_ok(), "{case}: {coverage:?}");
                assert_ne!(
                    Some(coverage),
                    written.get("changed-lines-covered"),
                    "{case}: the report of start {start} is {fact}"
                );
            }
        }
        assert!(!repo.records.with_file_name("no-records").exists());
        assert!(!repo.records.with_file_name("no-store").exists());
    }
    Ok(())
}

#[test]
fn the_owner_refuses_each_verify_key_that_a_run_would_not_write_with_its_cause()
-> Result<(), Box<dyn Error>> {
    let edit = |repo: &Repo| {
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )
    };
    let unchanged = ready("verify-keys-unchanged")?;
    let bare = repo("verify-keys-bare", false)?;
    edit(&bare)?;
    let mut got = Vec::new();
    for repo in [&unchanged, &bare] {
        let keys = owner_keys(repo, &Reports::new())?;
        got.push((keys.refused, keys.jobs.len()));
    }
    let want = [
        "no file changed, so verify writes no record",
        "nothing is installed",
    ]
    .map(|cause| (Some(cause.to_owned()), 0));
    assert_eq!(got, want);

    let linked = ready("verify-keys-link")?;
    edit(&linked)?;
    std::os::unix::fs::symlink("absent", linked.root.join("packages/shared/loose"))?;
    let mut unread = ready("verify-keys-setting")?;
    fs::write(
        unread.root.join("packages/app-two/tsconfig.json"),
        "{\"extends\": 7}\n",
    )?;
    git(&unread.root, &["commit", "-qam", "setting"])?;
    unread.base = git(&unread.root, &["rev-parse", "HEAD"])?;
    edit(&unread)?;
    for (repo, cause) in [
        (
            &linked,
            "R2: the link packages/shared/loose points at nothing",
        ),
        (
            &unread,
            "packages/app-two/tsconfig.json has an extends value that is not text: 7",
        ),
    ] {
        let keys = owner_keys(repo, &Reports::new())?;
        assert_eq!(
            keys.jobs,
            JOBS.map(|job| (job.to_owned(), Err(cause.to_owned())))
                .into_iter()
                .collect()
        );
    }
    Ok(())
}

#[test]
fn with_no_test_to_start_the_test_key_is_the_identity_that_verify_writes_and_coverage_has_no_key()
-> Result<(), Box<dyn Error>> {
    let repo = ready("verify-keys-no-test")?;
    fs::remove_file(repo.root.join("packages/consumer/src/summary.test.ts"))?;
    let sha = git(&repo.root, &["rev-parse", "HEAD"])?;
    let out = repo.run_with_env("verify", &ci_env(&sha))?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    let written = written_keys(&repo)?;
    let keys = owner_keys(&repo, &Reports::new())?;
    assert_eq!(keys.refused, None);
    assert_eq!(keys.jobs.get("js-test"), written.get("js-test"));
    assert_eq!(
        keys.jobs.get("changed-lines-covered"),
        Some(&Err(
            "no test starts, so verify makes no coverage key".to_owned()
        ))
    );
    Ok(())
}

type Fine = Result<(), Box<dyn Error>>;

const OWN: &str = "packages/app-two/src/counter.ts";
const OTHER: &str = "packages/shared/src/clock.ts";
const UNTIDY: &str = "\nexport   const later=1\n";

fn commit(repo: &Repo, message: &str) -> Result<String, Box<dyn Error>> {
    git(&repo.root, &["commit", "-qam", message])?;
    git(&repo.root, &["rev-parse", "HEAD"])
}

/// A package that names no dependencies at all makes the list of affected packages hold each package.
fn declared(repo: &Repo) -> Fine {
    for package in ["app-two", "shared"] {
        repo.edit(&format!("packages/{package}/package.json"), |text| {
            text.replacen('{', "{\n  \"dependencies\": {},", 1)
        })?;
    }
    commit(repo, "declared").map(|_| ())
}

/// The base branch has a later commit with a fault in a package that the branch does not touch.
fn behind(mut repo: Repo) -> Result<Repo, Box<dyn Error>> {
    git(&repo.root, &["branch", "work"])?;
    repo.append(OTHER, UNTIDY)?;
    repo.base = commit(&repo, "only on the base branch")?;
    git(&repo.root, &["switch", "-q", "work"])?;
    repo.append(OWN, "\nexport const own = 1;\n")?;
    Ok(repo)
}

fn both(out: &Output) -> String {
    text(&[out.stdout.as_slice(), &out.stderr].concat())
}

#[test]
fn a_branch_that_is_behind_is_checked_only_on_its_own_changes() -> Fine {
    let repo = behind(ready("behind-check")?)?;
    for command in ["check", "verify"] {
        let out = repo.run(command)?;
        assert!(out.status.success(), "{}", both(&out));
        assert!(both(&out).contains("1 packages"), "{}", both(&out));
    }
    let job = hard_eng::jobs::FORMAT;
    let record = repo.records(&[job])?;
    assert_eq!(record[job].subject.base, repo.base);
    assert_eq!(record[job].subject.paths, [OWN]);
    let end = both(&repo.run("verify")?);
    assert!(end.contains("11 passed here, 0 failed, 0 owed"), "{end}");
    Ok(())
}

fn affected(repo: &Repo) -> Result<serde_json::Value, Box<dyn Error>> {
    let out = hard_eng(&repo.root, &["impact", "--base", &repo.base])?;
    assert!(out.status.success(), "{}", both(&out));
    let found: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    Ok(found["package_level"]["packages"].clone())
}

#[test]
fn the_list_of_affected_packages_holds_only_the_changes_of_the_branch() -> Fine {
    let repo = repo("behind-lists", false)?;
    declared(&repo)?;
    let repo = behind(repo)?;
    assert_eq!(affected(&repo)?, serde_json::json!(["packages/app-two"]));
    Ok(())
}

#[test]
fn a_branch_with_two_shared_commits_is_checked_on_each_of_its_changes() -> Fine {
    let mut repo = repo("behind-cross", false)?;
    declared(&repo)?;
    git(&repo.root, &["branch", "work"])?;
    repo.append(OTHER, "\nexport const other = 1;\n")?;
    let other = commit(&repo, "other")?;
    git(&repo.root, &["branch", "base"])?;
    git(&repo.root, &["switch", "-q", "work"])?;
    repo.append(OWN, "\nexport const own = 1;\n")?;
    let own = commit(&repo, "own")?;
    git(&repo.root, &["merge", "-q", "-m", "join", &other])?;
    repo.append(
        "packages/consumer/src/summary.ts",
        "\nexport const late = 1;\n",
    )?;
    commit(&repo, "late")?;
    git(&repo.root, &["switch", "-q", "base"])?;
    git(&repo.root, &["merge", "-q", "-m", "join", &own])?;
    repo.append(OTHER, "\nexport const only_base = 1;\n")?;
    repo.base = commit(&repo, "only on the base branch")?;
    git(&repo.root, &["switch", "-q", "work"])?;
    let shared = git(&repo.root, &["merge-base", "--all", &repo.base, "HEAD"])?;
    assert_eq!(shared.lines().count(), 2);
    let found = affected(&repo)?;
    let all = ["app-one", "consumer", "shared"].map(|name| format!("packages/{name}"));
    assert_eq!(found, serde_json::json!(all));
    Ok(())
}

#[test]
fn a_base_that_shares_no_commit_is_refused_with_the_next_step() -> Fine {
    let mut repo = behind(repo("behind-none", false)?)?;
    let tree = git(&repo.root, &["rev-parse", "HEAD^{tree}"])?;
    let tip = repo.base.clone();
    repo.base = git(&repo.root, &["commit-tree", "-m", "alone", &tree])?;
    for command in ["units", "check", "verify"] {
        let out = hard_eng(&repo.root, &[command, "--base", &repo.base])?;
        assert!(!out.status.success());
        assert!(both(&out).contains("share no commit"), "{}", both(&out));
    }
    git(&repo.root, &["commit", "-qam", "own"])?;
    let part = repo.root.with_file_name("part");
    let from = format!("file://{}", hard_eng::git::path_text(&repo.root)?);
    let to = hard_eng::git::path_text(&part)?;
    git(
        &repo.root,
        &[
            "clone",
            "-q",
            "--depth",
            "1",
            "--no-single-branch",
            &from,
            to,
        ],
    )?;
    let out = hard_eng(&part, &["units", "--base", &tip])?;
    assert!(!out.status.success());
    assert!(
        both(&out).contains("git fetch --unshallow"),
        "{}",
        both(&out)
    );
    Ok(())
}

const PACKAGE: &str = "packages/app-two";
const SETTINGS: &str =
    "export default function rules(): string[] {\n  return [\"redirects\", \"headers\"];\n}\n";

fn told(repo: &Repo, command: &str) -> Result<(bool, String), Box<dyn Error>> {
    let out = repo.run(command)?;
    let all = text(&[out.stdout.as_slice(), &out.stderr].concat());
    Ok((out.status.success(), all))
}

#[test]
fn a_tool_setting_at_the_root_of_a_package_owes_no_test_and_no_place_in_the_compile() -> Fine {
    let repo = ready("config-root")?;
    for name in [
        "next.config.ts",
        "postcss.config.mjs",
        "open-next.config.ts",
        "capacitor.config.ts",
        "next-sitemap.config.js",
        "rsbuild.config.ts",
        "vue.config.js",
        "wxt.config.ts",
    ] {
        let body = SETTINGS.replace(
            "(): string[]",
            if name.ends_with("ts") {
                "(): string[]"
            } else {
                "()"
            },
        );
        fs::write(repo.root.join(PACKAGE).join(name), body)?;
    }
    for command in ["check", "verify"] {
        let (is_good, all) = told(&repo, command)?;
        assert!(is_good, "{all}");
        assert!(all.contains("1 packages"), "{all}");
    }
    Ok(())
}

#[test]
fn a_file_with_another_place_or_name_still_owes_both() -> Fine {
    let repo = ready("config-near")?;
    for name in ["src/next.config.ts", "build.ts", "next.config.old.ts"] {
        let file = repo.root.join(PACKAGE).join(name);
        fs::write(&file, SETTINGS)?;
        let (is_good, all) = told(&repo, "verify")?;
        assert!(
            !is_good && all.contains(&format!("{PACKAGE}/{name}")),
            "{all}"
        );
        let (is_good, all) = told(&repo, "check")?;
        let is_left_out = all.contains(&format!(
            "{PACKAGE}/{name} this source file is not in the compiled set"
        ));
        assert_eq!(
            (is_good, is_left_out),
            (name.starts_with("src"), !name.starts_with("src")),
            "{all}"
        );
        fs::remove_file(file)?;
    }
    Ok(())
}

#[test]
fn a_tool_setting_that_the_code_of_the_project_uses_owes_a_test() -> Fine {
    let user = "packages/consumer/src/summary.ts";
    let index = format!("{PACKAGE}/src/index.ts");
    let manifest = format!("{PACKAGE}/package.json");
    let near = "\nexport { default as rules } from \"../NAME\";\n";
    let far = "\nexport { default as rules } from \"../../app-two/NAME\";\n";
    let loaded = "\nexport const rules = import(\"../NAME.ts\");\n";
    let packed = "\nexport { default as rules } from \"@fixture/app-two/NAME\";\n";
    let nobody = "\n// The words NAME stand here only.\nexport const words = \"../NAME\";\n";
    for (at, (name, file, line, is_owed)) in [
        ("vite.config", index.as_str(), near, true),
        ("vite.config", user, far, true),
        ("vite.config", index.as_str(), loaded, true),
        ("vite.config", user, packed, true),
        ("vite.config", index.as_str(), nobody, false),
        ("price.config", index.as_str(), near, true),
        ("price.config", user, far, true),
        ("price.config", index.as_str(), nobody, true),
    ]
    .into_iter()
    .enumerate()
    {
        let repo = ready(&format!("config-used-{at}"))?;
        let setting = format!("{PACKAGE}/{name}.ts");
        fs::write(repo.root.join(&setting), SETTINGS)?;
        repo.append(file, &line.replace("NAME", name))?;
        let (_, all) = told(&repo, "verify")?;
        let is_told = all.contains(&format!("{setting}:1 no test"));
        assert_eq!(is_told, is_owed, "{name} {file} {line}: {all}");
    }
    for (at, (key, value)) in [
        (
            "exports",
            "{\".\": \"./src/index.ts\", \"./price\": \"./price.config.ts\"}",
        ),
        (
            "scripts",
            "{\"test\": \"bun test\", \"start\": \"bun price.config.ts\"}",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let repo = ready(&format!("config-named-{at}"))?;
        fs::write(repo.root.join(PACKAGE).join("price.config.ts"), SETTINGS)?;
        repo.edit(&manifest, |text| {
            let mut all: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            all[key] = serde_json::from_str(value).unwrap_or_default();
            all.to_string()
        })?;
        let (_, all) = told(&repo, "verify")?;
        assert!(
            all.contains("price.config.ts:1 no test loads"),
            "{key}: {all}"
        );
    }
    let repo = ready("config-second")?;
    fs::write(repo.root.join(PACKAGE).join("price.config.ts"), SETTINGS)?;
    let barrel = "export { default as rules } from \"./price.config\";\n";
    fs::write(repo.root.join(PACKAGE).join("barrel.config.ts"), barrel)?;
    repo.append(&index, "\nexport { rules } from \"../barrel.config\";\n")?;
    let (_, all) = told(&repo, "verify")?;
    assert!(all.contains("price.config.ts:1 no test loads"), "{all}");
    Ok(())
}

fn pinned_bun() -> Result<String, Box<dyn Error>> {
    let lock = hard_eng::tools::embedded_lock()?;
    Ok(lock.tools.get("bun").ok_or("no bun")?.version.clone())
}

/// A project with this field in its root manifest, or this `.bun-version`, and a change with tests.
fn pinning(name: &str, field: &str, file: Option<&str>) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    let at = "\"type\": \"module\",\n";
    repo.edit("package.json", |text| {
        text.replace(at, &format!("{at}  {field}"))
    })?;
    if let Some(version) = file {
        fs::write(repo.root.join(".bun-version"), version)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "--allow-empty", "-m", "pin"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    Ok(repo)
}

#[test]
fn a_project_that_pins_another_bun_is_stopped_before_any_test_starts() -> Result<(), Box<dyn Error>>
{
    let bun = pinned_bun()?;
    for (name, field, file, told) in [
        (
            "verify-pin",
            "\"packageManager\": \"bun@0.0.1+sha512.abc\",\n",
            None,
            format!("set packageManager to bun@{bun}"),
        ),
        (
            "verify-pin-engines",
            "\"engines\": { \"bun\": \"=0.0.1\" },\n",
            None,
            format!("set engines.bun to {bun}"),
        ),
        (
            "verify-pin-file",
            "",
            Some("0.0.1\n"),
            format!("set .bun-version to {bun}"),
        ),
        (
            "verify-pin-release",
            "",
            Some("bun-v0.0.1\n"),
            format!("set .bun-version to {bun}"),
        ),
        (
            "verify-pin-dev",
            "\"devEngines\": { \"packageManager\": { \"name\": \"bun\", \"version\": \"0.0.1\" } },\n",
            None,
            format!("set devEngines.packageManager to {bun}"),
        ),
    ] {
        let repo = pinning(name, field, file)?;
        let out = repo.run("verify")?;
        let errors = text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{errors}");
        let line = errors
            .lines()
            .find(|line| line.contains("this project pins Bun 0.0.1 "))
            .ok_or_else(|| format!("no line names the pin: {errors}"))?;
        assert!(line.contains(&format!("with Bun {bun}, so")), "{line}");
        assert!(line.contains("run hard-eng setup"), "{line}");
        assert!(line.contains(&told), "{line}");
        assert!(line.contains("in CI too"), "{line}");
        assert!(repo.records(&JOBS)?.is_empty());

        let checked = repo.run("check")?;
        let said = text(&checked.stdout) + &text(&checked.stderr);
        assert!(!said.contains("pins Bun"), "{said}");
    }
    Ok(())
}

#[test]
fn a_pin_of_this_bun_a_range_and_another_manager_let_the_tests_run() -> Result<(), Box<dyn Error>> {
    let bun = pinned_bun()?;
    let same = format!("\"packageManager\": \"bun@{bun}+sha512.abc\",\n");
    let other = "\"packageManager\": \"pnpm@0.0.1\",\n  \"engines\": { \"bun\": \">=0.0.1\" },\n";
    for (name, field) in [
        ("verify-pin-same", same.as_str()),
        ("verify-pin-other", other),
        ("verify-pin-range", "\"packageManager\": \"bun@^1.4.0\",\n"),
    ] {
        let repo = pinning(name, field, None)?;
        let out = repo.run("verify")?;
        let errors = text(&out.stderr);
        assert!(!errors.contains("pins Bun"), "{errors}");
        assert!(repo.records(&JOBS)?.contains_key("js-test"), "{errors}");
    }
    Ok(())
}

fn answer(repo: &Repo, code: i32, wanted: &str) -> Result<(), Box<dyn Error>> {
    let out = repo.run("verify")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(code), "{said}");
    assert!(said.contains(wanted), "{wanted}: {said}");
    Ok(())
}

#[test]
fn a_worktree_inside_the_repository_is_judged_when_it_has_its_own_packages()
-> Result<(), Box<dyn Error>> {
    let main = ready("verify-inner-worktree")?;
    let inner = main.root.join(".claude/worktrees/one");
    let place = hard_eng::git::path_text(&inner)?;
    git(&main.root, &["worktree", "add", "-q", place, "-b", "one"])?;
    let repo = Repo {
        root: inner.clone(),
        records: main.records.clone(),
        xdg: main.xdg.clone(),
        base: main.base.clone(),
    };
    repo.append("packages/shared/src/clock.ts", "// a note\n")?;
    answer(&repo, 1, "no packages are installed in")?;
    let install = |folder: &str| {
        let modules = |root: &Path| root.join(folder).join("node_modules");
        ws::command::link_tree(&modules(&main.root), &modules(&inner))
    };
    for folder in ["", "packages/app-one", "packages/consumer"] {
        install(folder)?;
    }
    put(&main.root, "node_modules/ghost/package.json", "{}\n")?;
    answer(&repo, 0, "0 failed")?;
    let lacked = "ghost is named in this worktree and not installed in it";
    let helper = "node_modules/helper/package.json";
    put(&main.root, helper, "{}\n")?;
    put(
        &inner,
        helper,
        "{ \"peerDependencies\": { \"ghost\": \"*\" } }\n",
    )?;
    answer(&repo, 1, lacked)?;
    put(
        &inner,
        helper,
        "{ \"devDependencies\": { \"ghost\": \"*\" } }\n",
    )?;
    answer(&repo, 0, "0 failed")?;
    let clock = "packages/shared/src/clock.ts";
    let held = fs::read_to_string(inner.join(clock))?;
    repo.append(clock, "// a title \"ghost\"\n")?;
    put(
        &inner,
        helper,
        "{ \"peerDependencies\": { \"ghost\": \"*\" }, \"peerDependenciesMeta\": { \"ghost\": { \"optional\": true } } }\n",
    )?;
    put(&main.root, "node_modules/events/package.json", "{}\n")?;
    repo.append(clock, "// import(\"events\")\n")?;
    answer(&repo, 0, "0 failed")?;
    repo.append(clock, "// import(\"ghost/part\")\n")?;
    answer(&repo, 1, lacked)?;
    put(&inner, clock, &held)?;
    let kept = "node_modules/.bun/helper@1.0.0/node_modules/helper/package.json";
    put(&inner, kept, "{ \"dependencies\": { \"ghost\": \"*\" } }\n")?;
    answer(&repo, 1, lacked)?;
    fs::remove_file(inner.join(kept))?;
    let above = main
        .root
        .parent()
        .ok_or("a folder above")?
        .join("node_modules");
    fs::create_dir(&above)?;
    answer(&repo, 0, "0 failed")?;
    fs::create_dir(above.join("one"))?;
    answer(&repo, 1, "node_modules lies above the project root")?;
    fs::remove_dir_all(&above)?;
    fs::write(main.root.join("jsconfig.json"), "{}\n")?;
    answer(&repo, 1, "jsconfig.json lies above the project root")
}

#[test]
fn a_renamed_file_owes_a_test_only_for_its_changed_lines() -> Result<(), Box<dyn Error>> {
    const OLD: &str = "export function never(): number {\n  return 1;\n}\n";
    let mut repo = ready("verify-renamed")?;
    let folder = "packages/shared/src";
    put(&repo.root, &format!("{folder}/raw.ts"), OLD)?;
    let loose = "export const list = [1,2]\nexport const kept = 1;\nexport const more = 2;\n";
    put(&repo.root, &format!("{folder}/loose.ts"), loose)?;
    let wide = "export const three = (a: number) => {\n    const b = a + a\n    const c = b - a\n    return b + c\n}\n";
    put(&repo.root, &format!("{folder}/wide.ts"), wide)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let plain = format!("{folder}/plain.ts");
    git(&repo.root, &["mv", &format!("{folder}/raw.ts"), &plain])?;
    fs::remove_file(repo.root.join(format!("{folder}/loose.ts")))?;
    let tidy = loose.replace("[1,2]", "[1, 2];");
    put(&repo.root, &format!("{folder}/tidy.ts"), &tidy)?;
    fs::remove_file(repo.root.join(format!("{folder}/wide.ts")))?;
    let narrow = "export const three = (a: number) => {\n  const b = a + a;\n  const c = b - a;\n  return b + c;\n};\n";
    put(&repo.root, &format!("{folder}/narrow.ts"), narrow)?;
    answer(&repo, 0, "0 failed")?;
    put(&repo.root, &plain, &OLD.replace("return 1", "return 2"))?;
    answer(&repo, 1, &format!("{plain}:2 no test loads this file"))?;
    put(&repo.root, &plain, "export const other = 3;\n")?;
    answer(&repo, 1, &format!("{plain}:1 no test loads this file"))?;
    fs::remove_file(repo.root.join(&plain))?;
    put(&repo.root, &format!("{folder}/raw.mts"), OLD)?;
    answer(&repo, 0, "0 failed")?;
    put(&repo.root, &plain, OLD)?;
    answer(&repo, 1, "no test loads this file")?;
    fs::remove_file(repo.root.join(&plain))?;
    let words = |name: &str| format!("packages/app-two/src/{name}");
    put(
        &repo.root,
        &words("index.ts"),
        "export { Counter } from \"./counter\";\n",
    )?;
    git(&repo.root, &["mv", &words("words.ts"), &words("text.ts")])?;
    git(
        &repo.root,
        &["mv", &words("words.test.ts"), &words("text.test.ts")],
    )?;
    let test = fs::read_to_string(repo.root.join(words("text.test.ts")))?;
    put(
        &repo.root,
        &words("text.test.ts"),
        &test.replace("./words", "./text"),
    )?;
    answer(&repo, 0, "0 failed")?;
    fs::remove_file(repo.root.join(words("text.test.ts")))?;
    answer(&repo, 1, "text.ts:1 no test loads this file")
}

#[test]
fn a_file_with_few_old_lines_or_beside_its_old_place_did_not_move() -> Result<(), Box<dyn Error>> {
    let lines = |names: &[&str]| -> String {
        let line = |name: &&str| format!("export const {name} = 1;\n");
        names.iter().map(line).collect()
    };
    let mut repo = ready("verify-not-moved")?;
    let path = |name: &str| format!("packages/shared/src/{name}.ts");
    put(&repo.root, &path("one"), &lines(&["a", "b", "c"]))?;
    put(&repo.root, &path("two"), "")?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::remove_file(repo.root.join(path("one")))?;
    put(&repo.root, &path("few"), &lines(&["a", "d", "e"]))?;
    answer(&repo, 1, "few.ts:1 no test loads this file")?;
    put(&repo.root, &path("few"), &lines(&["a", "b", "e"]))?;
    answer(&repo, 1, "few.ts:3 no test loads this file")?;
    fs::remove_file(repo.root.join(path("few")))?;
    put(&repo.root, &path("two"), &lines(&["a", "b", "c"]))?;
    answer(&repo, 1, "two.ts:1 no test loads this file")?;
    put(&repo.root, &path("two"), "")?;
    put(&repo.root, &path("three"), &lines(&["a", "b", "c"]))?;
    put(&repo.root, &path("four"), &lines(&["a", "b", "c"]))?;
    answer(&repo, 1, ".ts:1 no test loads this file")
}

#[test]
fn a_file_that_no_test_loads_owes_none_for_a_comment() -> Result<(), Box<dyn Error>> {
    const START: &str = "import { toCents } from \"./money\";\n\nexport function run(count: number): number {\n  const twice = count * 2;\n  return toCents(twice);\n}\n";
    let mut repo = ready("verify-comment")?;
    let start = "packages/shared/src/start.ts";
    put(&repo.root, start, START)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let noted = START.replace("  return", "\n  // In cents.\n  return");
    put(&repo.root, start, &format!("// Starts it.\n{noted}"))?;
    answer(&repo, 0, "0 failed")?;
    for (text, line) in [
        (START.replace("* 2", "* 3"), 4),
        (START.replace("twice", "double"), 4),
        (noted.replace("* 2", "* 3"), 4),
    ] {
        put(&repo.root, start, &text)?;
        answer(&repo, 1, &format!("{start}:{line} no test loads this file"))?;
    }
    Ok(())
}

#[test]
fn a_file_that_only_passes_names_on_owes_no_test() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-index-file")?;
    let index = "packages/app-two/src/index.ts";
    let before = fs::read_to_string(repo.root.join(index))?;
    for (added, passes) in [
        ("export { wordCount } from \"./words\";\n", true),
        (
            "// all words\nexport * from \"./words\";\nexport type { Words } from './words';\n",
            true,
        ),
        (
            "import { wordCount } from \"./words\";\nexport { wordCount };\n",
            true,
        ),
        ("\"use client\";\n\nexport * from \"./words\";\n", true),
        ("\"use other\";\nexport * from \"./words\";\n", false),
        (
            "type One = 1;\nexport * from \"./words\";\nexport type Kind = One | 2;\nexport interface Held {\n  kind: Kind;\n}\n",
            true,
        ),
        ("import \"./counter\";\nexport * from \"./words\";\n", false),
        ("import \"./words\";\n", false),
        ("export default 1;\n", false),
        (
            "import { wordCount } from \"./words\";\nwordCount(\"\");\n",
            false,
        ),
    ] {
        put(&repo.root, index, added)?;
        if passes {
            answer(&repo, 0, "0 failed")?;
        } else {
            answer(&repo, 1, &format!("{index}:"))?;
        }
    }
    put(&repo.root, index, &before)
}

#[test]
fn a_package_that_names_a_file_of_the_changed_one_by_its_path_is_tested()
-> Result<(), Box<dyn Error>> {
    const TESTED: &str = "import { expect, test } from \"bun:test\";\nimport { size } from \"./size\";\n\ntest(\"size\", () => {\n  expect(size(\"a b\")).toBe(4);\n});\n";
    let settings = "packages/shared/tsconfig.json";
    for (name, place, paths) in [
        ("path", "../../app-two/src/words", None),
        (
            "alias",
            "@two/words",
            Some("\"@two/*\": [\"../app-two/src/*\"]"),
        ),
        (
            "name",
            "words",
            Some("\"words\": [\"../app-two/src/words\"]"),
        ),
        ("base", "@two/words", None),
        ("around", "./x/../../../app-two/src/words", None),
        ("bridge", "../../../tools/bridge.js", None),
    ] {
        let mut repo = ready(&format!("verify-by-{name}"))?;
        if let Some(paths) = paths {
            let held = fs::read_to_string(repo.root.join(settings))?;
            let with =
                format!("\"compilerOptions\": {{ \"paths\": {{ {paths} }} }},\n  \"include\"");
            let new = held.replacen("\"include\"", &with, 1);
            assert_ne!(held, new);
            put(&repo.root, settings, &new)?;
        }
        if name == "base" {
            let paths = "{ \"extends\": \"../../tsconfig.base.json\", \"compilerOptions\": { \"paths\": { \"@two/*\": [\"../../packages/app-two/src/*\"] } } }\n";
            put(&repo.root, "config/ts/base.json", paths)?;
            let held = fs::read_to_string(repo.root.join(settings))?;
            let new = held.replace("../../tsconfig.base.json", "../../config/ts/base.json");
            put(&repo.root, settings, &new)?;
        }
        if name == "bridge" {
            let bridge = "export * from \"./deep\";\n";
            put(&repo.root, "tools/bridge.ts", bridge)?;
            let deep = "export { wordCount } from \"../packages/app-two/src/words\";\n";
            put(&repo.root, "tools/deep.ts", deep)?;
        }
        let size = format!(
            "import {{ wordCount }} from \"{place}\";\n\nexport function size(text: string): number {{\n  return wordCount(text) * 2;\n}}\n"
        );
        put(&repo.root, "packages/shared/src/size.ts", &size)?;
        put(&repo.root, "packages/shared/src/size.test.ts", TESTED)?;
        answer(&repo, 0, "0 failed")?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-qm", "size"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        for (file, old, new) in [
            ("words.ts", ": words.length;", ": words.length + 1;"),
            ("words.test.ts", "toBe(3)", "toBe(4)"),
        ] {
            let path = format!("packages/app-two/src/{file}");
            let held = fs::read_to_string(repo.root.join(&path))?;
            assert!(held.contains(old), "{held}");
            put(&repo.root, &path, &held.replace(old, new))?;
        }
        answer(&repo, 1, "size.test.ts")?;
    }
    for (name, place) in [
        ("folder", "`${import.meta.dir}/../../app-two/src/words.ts`"),
        ("root", "\"packages/app-two/src/words.ts\""),
    ] {
        let mut repo = ready(&format!("verify-by-{name}"))?;
        let test = format!(
            "import {{ expect, test }} from \"bun:test\";\n\ntest(\"named\", () => {{\n  expect({place}).toContain(\"words.ts\");\n}});\n"
        );
        put(&repo.root, "packages/shared/src/named.test.ts", &test)?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-qm", "named"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        repo.append("packages/app-two/src/words.ts", "// a note\n")?;
        // The two of the change itself, and the ones that depend on shared.
        answer(&repo, 0, "4 packages")?;
    }
    Ok(())
}

#[test]
fn a_test_in_no_package_is_named_when_its_folder_changes_and_a_script_there_is_told()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-stray-tests")?;
    put(&repo.root, "scripts/lib/run.mjs", "export const run = 1;\n")?;
    let test =
        "import { expect, test } from \"bun:test\";\ntest(\"one\", () => expect(1).toBe(2));\n";
    put(&repo.root, "scripts/test/run.test.mjs", test)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "scripts"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo.root, "tools/one.mjs", "export const one = 1;\n")?;
    let out = repo.run("verify")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{said}");
    let told = "JavaScript and TypeScript in no package, 1 changed file, first tools/one.mjs";
    assert!(said.contains(told), "{said}");
    repo.append("packages/shared/src/money.test.ts", "// one\n")?;
    let out = repo.run("verify")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert!(said.contains(told), "{said}");
    put(
        &repo.root,
        "functions/one/index.ts",
        "export const one = 1;\n",
    )?;
    let deno = "Deno.test(\"one\", () => {});\n";
    put(&repo.root, "functions/one/index.test.ts", deno)?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    for with_package in [true, false] {
        if !with_package {
            git(&repo.root, &["checkout", "-q", "--", "packages"])?;
        }
        repo.append("scripts/lib/run.mjs", "export const two = 2;\n")?;
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{said}");
        let finding = "scripts/test/run.test.mjs this test file lies in no package";
        assert!(
            said.contains(finding) && said.contains("workspaces"),
            "{said}"
        );
    }
    Ok(())
}

#[test]
fn a_test_in_no_package_whose_folder_only_got_the_format_is_no_finding()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-stray-format")?;
    let script = "export const run = 1;\n";
    let test =
        "import { expect, test } from \"bun:test\";\n\ntest(\"one\", () => expect(1).toBe(1));\n";
    let files = [
        ("scripts/lib/run.mjs", script),
        ("scripts/test/run.test.mjs", test),
    ];
    for (file, text) in files {
        put(
            &repo.root,
            file,
            &text.replace(" from ", "  from  ").replace(" = ", "  =  "),
        )?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "scripts"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    for (file, text) in files {
        put(&repo.root, file, text)?;
    }
    let finding = "scripts/test/run.test.mjs this test file lies in no package";
    // The jobs that a merge waits for hold this one, so it needs its record.
    let judge = |repo: &Repo, code: i32| -> Result<(), Box<dyn Error>> {
        if repo.records.exists() {
            fs::remove_dir_all(&repo.records)?;
        }
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{said}");
        assert_eq!(said.contains(finding), code == 1, "{said}");
        let records = repo.records(&["js-test"])?;
        let record = records.get("js-test").ok_or("no js-test record")?;
        let wanted = if code == 0 {
            Outcome::Success
        } else {
            Outcome::Failure
        };
        assert_eq!(record.result, wanted);
        Ok(())
    };
    judge(&repo, 0)?;
    repo.append("packages/shared/src/money.test.ts", "// one\n")?;
    judge(&repo, 0)?;
    repo.append("scripts/lib/run.mjs", "export const two = 2;\n")?;
    judge(&repo, 1)?;
    put(&repo.root, "scripts/lib/run.mjs", script)?;
    put(
        &repo.root,
        "scripts/test/run.test.mjs",
        &test.replace("toBe(1)", "toBe(2)"),
    )?;
    judge(&repo, 1)
}

#[test]
fn a_file_that_a_tool_wrote_and_a_story_need_no_test_and_are_told() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-untested")?;
    let tree = |routes: &str| {
        format!(
            "// This file was automatically generated by TanStack Router.\n\nexport const routeTree = [{routes}];\n"
        )
    };
    let own = "export const own = [1];\n";
    put(
        &repo.root,
        "packages/shared/src/routeTree.gen.ts",
        &tree("1"),
    )?;
    put(&repo.root, "packages/shared/src/own.ts", own)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "routes"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let told = |repo: &Repo, code: i32| -> Result<String, Box<dyn Error>> {
        let out = repo.run("verify")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{said}");
        Ok(said)
    };
    put(
        &repo.root,
        "packages/shared/src/routeTree.gen.ts",
        &tree("1, 2"),
    )?;
    let line = "not judged by tests: written by a tool, 1 changed file, first packages/shared/src/routeTree.gen.ts";
    let said = told(&repo, 0)?;
    assert!(said.contains(line), "{said}");
    let hidden = format!(
        "// This file was automatically generated by TanStack Router.\n{own}export const more = [2];\n"
    );
    put(&repo.root, "packages/shared/src/own.ts", &hidden)?;
    let said = told(&repo, 1)?;
    assert!(
        said.contains("own.ts:1 no test") && !said.contains("routeTree.gen.ts:"),
        "{said}"
    );
    put(&repo.root, "packages/shared/src/own.ts", own)?;
    let story = "export const Primary = { args: { text: \"a\".trim() } };\n";
    put(&repo.root, "packages/shared/src/words.stories.ts", story)?;
    let said = told(&repo, 1)?;
    assert!(
        said.contains("words.stories.ts:1 no test loads this file"),
        "{said}"
    );
    put(
        &repo.root,
        "tools/package.json",
        "{ \"name\": \"book\", \"devDependencies\": { \"storybook\": \"10.0.0\" } }\n",
    )?;
    let said = told(&repo, 0)?;
    assert!(
        said.contains("not judged by tests: stories of Storybook, 1 changed file"),
        "{said}"
    );
    Ok(())
}

#[test]
fn an_old_line_with_a_new_indent_owes_no_test() -> Result<(), Box<dyn Error>> {
    const FLAT: &str = "export function part(all: number, by: number): number {\n  if (by === 0) {\n    return -1;\n  }\n  return all / by;\n}\n";
    const DEEP: &str = "export function part(all: number, by: number): number {\n  if (by < 1) {\n    if (by === 0) {\n      return -1;\n    }\n  }\n  return all / by;\n}\n";
    let mut repo = ready("verify-new-indent")?;
    let path = |name: &str| format!("packages/app-two/src/{name}");
    put(&repo.root, &path("part.ts"), FLAT)?;
    put(
        &repo.root,
        &path("part.test.ts"),
        "import { expect, test } from \"bun:test\";\nimport { part } from \"./part\";\n\ntest(\"a part\", () => {\n  expect(part(4, 2)).toBe(2);\n});\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo.root, &path("part.ts"), DEEP)?;
    answer(&repo, 0, "0 failed")?;
    let other = DEEP.replace("return -1", "return -2");
    put(&repo.root, &path("part.ts"), &other)?;
    answer(&repo, 1, "part.ts:4 no test reaches this line")?;
    let more = DEEP.replace(
        "return -1;\n",
        "return -1;\n    }\n    if (by === -1) {\n      return 0;\n",
    );
    put(&repo.root, &path("part.ts"), &more)?;
    answer(&repo, 1, "part.ts:7 no test reaches this line")?;
    let twin = DEEP.replace(
        "  if (by < 1) {\n",
        "  if (all === -7) {\n    return -1;\n  }\n  if (by < 1) {\n",
    );
    put(&repo.root, &path("part.ts"), &twin)?;
    answer(&repo, 1, "no test reaches this line")
}

#[test]
fn a_new_line_with_the_text_of_an_old_one_owes_its_test() -> Result<(), Box<dyn Error>> {
    let body = |code: &str| {
        format!(
            "export const seen: number[] = [];\nexport function part(n: number): number {{\n{code}  return n;\n}}\n"
        )
    };
    let mut repo = ready("verify-new-twin")?;
    let path = |name: &str| format!("packages/app-two/src/{name}");
    let swapped = [
        "  if (n === 1) {\n    seen.push(n);\n  }\n  if (n === 2) {\n    return 0;\n  }\n  if (n === 3) {\n    seen.push(n);\n    return 0;\n  }\n",
        "  if (n === 2) {\n    return 0;\n  }\n  if (n > 3) {\n    if (n === 9) {\n      return 0;\n    }\n  }\n  if (n === 3) {\n    seen.push(n);\n    return 0;\n  }\n",
    ];
    let wrapped = [
        "  if (n === 1) {\n    return 0;\n  }\n",
        "  if (n < 5) {\n    if (n === -9) {\n      return 0;\n    }\n    if (n <= 1) {\n      return 0;\n    }\n  }\n",
    ];
    let flat = "export const near = (a: number): number => {\n  if (a < 0) {\n    return 1;\n  }\n  return a;\n};\n";
    let deep = "export const near = (a: number): number => {\n  if (a < 1) {\n    if (a < 0) {\n      return 1;\n    }\n  }\n  return a;\n};\n";
    for (name, code) in [("one.ts", swapped[0]), ("two.ts", wrapped[0])] {
        put(&repo.root, &path(name), &body(code))?;
    }
    put(&repo.root, &path("near.ts"), flat)?;
    put(
        &repo.root,
        &path("part.test.ts"),
        "import { expect, test } from \"bun:test\";\nimport { near } from \"./near\";\nimport { part as one } from \"./one\";\nimport { part as two } from \"./two\";\n\ntest(\"a part\", () => {\n  expect([2, 3, 4].map(one)).toEqual([0, 0, 4]);\n  expect([1, 2].map(two)).toEqual([0, 2]);\n  expect(near(2)).toBe(2);\n});\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo.root, &path("near.ts"), deep)?;
    for (name, [old, new], line) in [("one.ts", swapped, 8), ("two.ts", wrapped, 5)] {
        put(&repo.root, &path(name), &body(new))?;
        answer(
            &repo,
            1,
            &format!("{name}:{line} no test reaches this line"),
        )?;
        put(&repo.root, &path(name), &body(old))?;
    }
    answer(&repo, 0, "0 failed")
}

#[test]
fn an_old_line_with_a_new_indent_and_the_format_owes_no_test() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-new-indent-format")?;
    let path = |name: &str| format!("packages/app-two/src/{name}");
    let old = "export function part(all: number, by: number): string {\n  if (by === 0) {\n    return 'none'\n  }\n  return `${all / by}`\n}\n";
    put(&repo.root, &path("part.ts"), old)?;
    put(
        &repo.root,
        &path("part.test.ts"),
        "import { expect, test } from \"bun:test\";\nimport { part } from \"./part\";\n\ntest(\"a part\", () => {\n  expect(part(4, 2)).toBe(\"2\");\n});\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let new = "export function part(all: number, by: number): string {\n  if (by < 1) {\n    if (by === 0) {\n      return \"none\";\n    }\n  }\n  return `${all / by}`;\n}\n";
    put(&repo.root, &path("part.ts"), new)?;
    answer(&repo, 0, "0 failed")?;
    put(&repo.root, &path("part.ts"), &new.replace("none", "no"))?;
    answer(&repo, 1, "part.ts:4 no test reaches this line")
}

/// The lines of one command that ends with `code`.
fn said_by(repo: &Repo, command: &str, code: i32) -> Result<String, Box<dyn Error>> {
    let out = repo.run(command)?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(code), "{command}: {said}");
    Ok(said)
}

#[test]
fn hooks_and_stricter_settings_that_a_change_takes_out_are_told() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-weaker")?;
    hard_eng::install::install(&repo.root, "hard-eng install", false)?;
    let push = ".githooks/pre-push";
    put(&repo.root, push, "#!/bin/sh\nhard-eng check\n")?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "install"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let clock = "packages/shared/src/clock.ts";
    repo.append(clock, "// a note\n")?;
    assert!(!said_by(&repo, "check", 0)?.contains("takes out"));

    let settings = ".claude/settings.json";
    repo.edit(settings, |text| {
        text.replacen('{', "{ \"disableAllHooks\": true,", 1)
    })?;
    let told = said_by(&repo, "check", 0)?;
    let line = format!("takes out of {settings}: each hook, by disableAllHooks");
    assert!(told.contains(&line), "{told}");

    // One of the two groups of an event goes, and the other one stays.
    let codex = ".codex/hooks.json";
    let kept = fs::read_to_string(repo.root.join(codex))?;
    let mut hooks: serde_json::Value = serde_json::from_str(&kept)?;
    let groups = hooks["hooks"]["PreToolUse"]
        .as_array_mut()
        .ok_or("no groups")?;
    groups.retain(|group| group["matcher"] != "Bash");
    assert_eq!(groups.len(), 1);
    put(&repo.root, codex, &hooks.to_string())?;
    let told = said_by(&repo, "check", 0)?;
    let line = format!("takes out of {codex}: the hooks of Hard Eng for PreToolUse Bash");
    assert!(told.contains(&line), "{told}");
    // One own group for each tool takes nothing out.
    let own = serde_json::json!([{ "matcher": ".*", "hooks": [{ "type": "command", "command": "hard-eng hook" }] }]);
    hooks["hooks"]["PreToolUse"] = own;
    put(&repo.root, codex, &hooks.to_string())?;
    let told = said_by(&repo, "check", 0)?;
    assert!(!told.contains(&format!("takes out of {codex}")), "{told}");
    put(&repo.root, codex, &kept)?;

    // The only file of its folder.
    for alone in [settings, push] {
        let text = fs::read_to_string(repo.root.join(alone))?;
        fs::remove_file(repo.root.join(alone))?;
        let told = said_by(&repo, "check", 0)?;
        let line = format!("takes out of {alone}: ");
        assert!(told.contains(&line), "{told}");
        put(&repo.root, alone, &text)?;
    }

    put(&repo.root, settings, "{}\n")?;
    put(&repo.root, push, "#!/bin/sh\nexit 0\n")?;
    fs::remove_file(repo.root.join("AGENTS.md"))?;
    repo.edit("tsconfig.base.json", |text| {
        text.replace("\"noUncheckedIndexedAccess\": true,", "")
    })?;
    let told = said_by(&repo, "check", 0)?;
    for part in [
        ".claude/settings.json: the hooks of Hard Eng for ",
        ".githooks/pre-push: the push hook of Hard Eng",
        "AGENTS.md: the block of Hard Eng",
        "tsconfig.base.json: the stricter setting noUncheckedIndexedAccess",
    ] {
        assert!(told.contains(&format!("takes out of {part}")), "{told}");
    }
    let own = "\"compilerOptions\": { \"noUncheckedIndexedAccess\": true },\n  \"include\"";
    repo.edit("packages/shared/tsconfig.json", |text| {
        text.replacen("\"include\"", own, 1)
    })?;
    assert!(!said_by(&repo, "check", 0)?.contains("stricter setting"));
    Ok(())
}

#[test]
fn more_languages_are_told_and_a_change_of_only_generated_files_leaves_nothing_owed()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-generated")?;
    let routes = "packages/shared/src/routes.gen.ts";
    put(
        &repo.root,
        ".gitattributes",
        "*.gen.ts linguist-generated\n",
    )?;
    put(&repo.root, routes, "export const routes = [\"/a\"];\n")?;
    let test = "import { expect, test } from \"bun:test\";\nimport { routes } from \"./routes.gen\";\n\ntest(\"one\", () => {\n  expect(routes).toContain(\"/a\");\n});\n";
    put(&repo.root, "packages/shared/src/routes.test.ts", test)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "routes"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(
        &repo.root,
        routes,
        "export const routes = [\"/a\", \"/b\"];\n",
    )?;
    said_by(&repo, "check", 0)?;
    assert!(said_by(&repo, "verify", 0)?.contains(" 0 owed"));
    for (file, name) in [
        ("tools/a.tf", "Terraform"),
        ("tools/a.R", "R"),
        ("tools/a.m", "Objective-C"),
        ("tools/a.TS", "Script with an ending in capital letters"),
    ] {
        put(&repo.root, file, "x = 1\n")?;
        let line = format!("not judged by any job: {name}, 1 changed file, first {file}");
        let told = said_by(&repo, "check", 0)?;
        assert!(told.contains(&line), "{told}");
    }
    Ok(())
}

#[test]
fn a_test_that_asks_for_a_new_snapshot_is_told_how_to_write_it() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-snapshot")?;
    let source = "import { expect, test } from \"bun:test\";\nimport { toCents } from \"./money\";\n\ntest(\"one\", () => {\n  expect(toCents(1)).toMatchSnapshot();\n});\n";
    let inline = source.replace("toMatchSnapshot", "toMatchInlineSnapshot");
    for text in [source, inline.as_str()] {
        put(&repo.root, "packages/shared/src/snap.test.ts", text)?;
        let told = said_by(&repo, "verify", 1)?;
        assert!(
            told.contains("snapshot") && told.contains("bun test"),
            "{told}"
        );
        assert!(
            !told.contains("changed during the run") && !told.contains("CI=false"),
            "{told}"
        );
    }
    Ok(())
}

#[test]
fn a_new_file_that_git_ignores_and_a_changed_file_imports_is_told() -> Result<(), Box<dyn Error>> {
    let repo = ready("verify-hidden")?;
    put(&repo.root, ".gitignore", "node_modules/\nlib/\n")?;
    let hidden = "packages/shared/src/lib/up.ts";
    put(&repo.root, hidden, "export const up = 1;\n")?;
    let clock = "packages/shared/src/clock.ts";
    repo.append(clock, "// \"./lib/none\"\n")?;
    let line = "imports what Git ignores, 1 ignored file, first packages/shared/src/lib/up.ts";
    assert!(!said_by(&repo, "check", 0)?.contains("Git ignores"));
    repo.append(clock, "export { up } from \"./lib/up\";\n")?;
    let told = said_by(&repo, "check", 0)?;
    assert!(told.contains(line), "{told}");
    Ok(())
}

/// A run of a part never judges less than a run of all tests.
#[test]
fn a_run_on_github_starts_more_tests_until_the_floor_is_shown() -> Result<(), Box<dyn Error>> {
    const PLACE: &str = "packages/app-two/src";
    let lines = |count: usize| -> String {
        let lines = (1..=count).map(|n| format!("export const a{n} = () => {{\n  let one = {n};\n  one += 1;\n  one += 1;\n  one += 1;\n  one += 1;\n  return one;\n}};\n"));
        lines.collect()
    };
    let calls = |module: &str| {
        format!(
            "import {{ expect, test }} from \"bun:test\";\nimport * as all from \"./{module}\";\n\ntest(\"{module}\", () => {{\n  for (const one of Object.values(all)) expect(one()).toBeGreaterThan(0);\n}});\n"
        )
    };
    let mut repo = ready("verify-floor-rounds")?;
    let root = repo.root.clone();
    fs::remove_dir_all(root.join(PLACE))?;
    for (module, count) in [("one", 10), ("large", 60), ("small", 20)] {
        put(&root, &format!("{PLACE}/{module}.ts"), &lines(count))?;
        put(&root, &format!("{PLACE}/{module}.test.ts"), &calls(module))?;
    }
    git(&root, &["add", "-A"])?;
    repo.base = commit(&repo, "floor")?;
    let sha = repo.base.clone();
    let ran = |repo: &Repo| -> Result<(bool, String), Box<dyn Error>> {
        if repo.records.exists() {
            fs::remove_dir_all(&repo.records)?;
        }
        let out = repo.run_with_env("verify", &ci_env(&sha))?;
        Ok((out.status.success(), both(&out)))
    };
    let test = format!("{PLACE}/one.test.ts");
    repo.append(&test, "// A note.\n")?;
    let (is_green, said) = ran(&repo)?;
    assert!(is_green, "{said}");
    assert!(
        said.contains("test files run. After the first 1 of them"),
        "{said}"
    );
    let reports = written_reports(&repo)?;
    assert!(reports.len() > 1, "{said}");
    assert_eq!(owner_keys(&repo, &reports)?.jobs, written_keys(&repo)?);

    put(&root, &test, &calls("one"))?;
    // The same edit in the test of the large file leaves too few lines.
    let large = calls("large").replace("Object.values(all)", "Object.values(all).slice(0, 1)");
    put(&root, &format!("{PLACE}/large.test.ts"), &large)?;
    let (is_green, said) = ran(&repo)?;
    assert!(!is_green, "{said}");
    assert!(
        said.contains("packages/app-two/package.json:1 cover-floor: "),
        "{said}"
    );
    Ok(())
}

/// Each case has a file that no plain import and no plain name leads to.
#[test]
fn a_test_behind_a_link_a_mock_or_a_runtime_of_markup_runs_on_github() -> Result<(), Box<dyn Error>>
{
    const SRC: &str = "packages/shared/src";
    let guide = "(await import(\"./GUIDE.md\", { with: { type: \"text\" } })).default";
    let ways = [
        ("read", "require(\"node:fs\").readFileSync(`${import.meta.dir}/GUIDE.md`, \"utf8\").includes(\"DRAFT\")".to_owned(), ("docs/intro.md", "DRAFT\n")),
        ("list", "require(\"node:fs\").readdirSync(`${import.meta.dir}/pages`).length > 1".to_owned(), ("docs/more.md", "One.\n")),
        ("text", format!("{guide}.includes(\"DRAFT\")"), ("docs/intro.md", "DRAFT\n")),
        ("script", "(await import(\"./linked\")).rates.length > 1".to_owned(), ("src/rate.ts", "rates.push(2);\n")),
        ("real", "(await (await import(\"bun:test\")).vi.importActual(\"./rate\")).rates.length > 1".to_owned(), ("src/rate.ts", "rates.push(2);\n")),
        ("markup", "(await import(\"./page\")).page > 1".to_owned(), ("src/rate.ts", "rates.push(2);\n")),
    ];
    let mut missed = Vec::new();
    for (name, is_red, (file, body)) in ways {
        let mut repo = ready(&format!("verify-behind-{name}"))?;
        let root = repo.root.clone();
        let runtime = "import { rates } from \"../rate\";\nexport const Fragment = \"\";\nexport const jsx = () => rates.length;\nexport const jsxs = jsx;\nexport const jsxDEV = jsx;\n";
        for (file, body) in [
            ("docs/intro.md", "One.\n"),
            ("src/rate.ts", "export const rates = [1];\n"),
            (
                "src/rate.test.ts",
                "import { expect, test } from \"bun:test\";\nimport { rates } from \"./rate\";\n\ntest(\"rate\", () => {\n  expect(rates[0]).toBe(1);\n});\n",
            ),
            ("src/rt/jsx-runtime.ts", runtime),
            ("src/rt/jsx-dev-runtime.ts", runtime),
            (
                "src/page.tsx",
                "/** @jsxImportSource ./rt */\nexport const page = <p>One.</p>;\n",
            ),
        ] {
            put(&root, &format!("packages/shared/{file}"), body)?;
        }
        for (target, link) in [
            ("../docs/intro.md", "GUIDE.md"),
            ("../docs", "pages"),
            ("rate.ts", "linked.ts"),
        ] {
            std::os::unix::fs::symlink(target, root.join(SRC).join(link))?;
        }
        let test = format!(
            "import {{ expect, test }} from \"bun:test\";\ntest(\"behind\", async () => {{\n  expect({is_red}).toBe(false);\n}});\n"
        );
        put(&root, &format!("{SRC}/behind.test.ts"), &test)?;
        git(&root, &["add", "-A"])?;
        repo.base = commit(&repo, "behind")?;
        let sha = repo.base.clone();
        let file = root.join("packages/shared").join(file);
        let old = fs::read_to_string(&file).unwrap_or_default();
        fs::write(&file, format!("{old}{body}"))?;
        repo.append("packages/app-one/src/invoice.ts", "\n// A note.\n")?;
        let out = repo.run_with_env("verify", &ci_env(&sha))?;
        let said = both(&out);
        if out.status.success() || !said.contains("behind.test.ts") {
            missed.push(format!("{name}: {said}"));
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
    Ok(())
}

const HELPER: &str = "import { readFileSync } from \"node:fs\";
export const fixture = (name: string) => readFileSync(`${import.meta.dir}/${name}.md`, \"utf8\");
";
const PLACE: &str = "export const at = (name: string) => `${import.meta.dir}/${name}.md`;\n";
const SHELL: &str = "import {$} from \"bun\";
export const list = () => $`cd ${import.meta.dir}/../../.. && echo d*/*`.text();
";

/// Helpers that read a file whose name another module puts together, each with the edit that turns its test red.

#[test]
fn a_test_with_a_hidden_way_to_a_file_runs_on_github() -> Result<(), Box<dyn Error>> {
    let top = "require(\"node:path\").join(import.meta.dir, \"../../..\")";
    let sh = |line: &str| {
        format!("require(\"node:child_process\").execSync({line:?}, {{ cwd: {top} }}).toString()")
    };
    let ways = [
        (
            "link",
            format!(
                "require(\"node:fs\").readFileSync({top} + \"/docs/GUIDE.md\", \"utf8\").includes(\"DRAFT\")"
            ),
            ("NOTES.md", "DRAFT\n"),
        ),
        (
            "grep",
            format!(
                "{} !== \"\"",
                sh("grep -rl FORB[I]DDEN packages/shared/src || true")
            ),
            (MONEY, "// FORBIDDEN\n"),
        ),
        (
            "find",
            format!("{}.includes(\"b.md\")", sh("find docs -type f")),
            ("docs/b.md", "One.\n"),
        ),
        (
            "status",
            format!("{}.includes(\"docs\")", sh("git status --porcelain docs")),
            ("docs/b.md", "One.\n"),
        ),
        (
            "folder",
            format!("require(\"node:fs\").existsSync({top} + \"/docs2\")"),
            ("docs2/b.md", "One.\n"),
        ),
        (
            "glob",
            "[...new Bun.Glob(\"**/*.md\").scanSync(import.meta.dir)].length > 2".to_owned(),
            ("packages/shared/src/more.md", "One.\n"),
        ),
        (
            "helper",
            "require(\"./fixture\").fixture(\"in\" + \"tro\").includes(\"DRAFT\")".to_owned(),
            ("packages/shared/src/intro.md", "DRAFT\n"),
        ),
        (
            "path",
            "require(\"node:fs\").readFileSync(require(\"./place\").at(\"in\" + \"tro\"), \"utf8\").includes(\"DRAFT\")".to_owned(),
            ("packages/shared/src/intro.md", "DRAFT\n"),
        ),
        (
            "below",
            "require(\"node:fs\").readdirSync(`${import.meta.dir}/content`).length > 1".to_owned(),
            ("packages/shared/src/content/more.md", "One.\n"),
        ),
        (
            "shell",
            "(await require(\"./shell\").list()).includes(\"b.md\")".to_owned(),
            ("docs/b.md", "One.\n"),
        ),
    ];
    let mut missed = Vec::new();
    for (name, is_red, (file, body)) in ways {
        let mut repo = ready(&format!("verify-hidden-{name}"))?;
        let root = repo.root.clone();
        put(&root, "docs/a.md", "One.\n")?;
        put(&root, "NOTES.md", "One.\n")?;
        put(&root, "packages/shared/src/intro.md", "One.\n")?;
        put(&root, "packages/shared/src/fixture.ts", HELPER)?;
        put(&root, "packages/shared/src/shell.ts", SHELL)?;
        put(&root, "packages/shared/src/place.ts", PLACE)?;
        put(&root, "packages/shared/src/content/a.md", "One.\n")?;
        std::os::unix::fs::symlink("../NOTES.md", root.join("docs/GUIDE.md"))?;
        let test = format!(
            "import {{ expect, test }} from \"bun:test\";\ntest(\"hidden\", async () => {{\n  expect({is_red}).toBe(false);\n}});\n"
        );
        put(&root, "packages/shared/src/hidden.test.ts", &test)?;
        git(&root, &["add", "-A"])?;
        repo.base = commit(&repo, "hidden")?;
        let old = fs::read_to_string(root.join(file)).unwrap_or_default();
        put(&root, file, &format!("{old}{body}"))?;
        // A change of documents alone is chosen as before.
        let code = "packages/app-one/src/invoice.ts";
        repo.append(code, "\n// A note.\n")?;
        let sha = git(&root, &["rev-parse", "HEAD"])?;
        let out = repo.run_with_env("verify", &ci_env(&sha))?;
        let said = both(&out);
        let is_named = said.contains("hidden.test.ts");
        if out.status.success() || !is_named {
            missed.push(name);
        }
    }
    // A text outside of each package starts no package that reads it by a hidden way.
    assert_eq!(missed, ["link", "status", "folder"]);
    Ok(())
}
