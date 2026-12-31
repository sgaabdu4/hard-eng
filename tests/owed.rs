mod dart_sdk;
mod faults;
mod locks;
mod program_file;
mod scratch;
mod ws;
use ast_grep_core::{AstGrep, tree_sitter::StrDoc};
use ast_grep_language::SupportLang;
use hard_eng::jobs::{self, Expected};
use hard_eng::owed::{self, Line, State, Why, command, end_line};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const TREE: &str = "abc123";
const BASE: &str = "def456";
const JOBS: [&str; 6] = [
    jobs::FORMAT,
    jobs::LINT,
    jobs::SWITCH_OFFS,
    jobs::TYPES,
    jobs::TEST,
    jobs::COVERED,
];
const RUN: [&str; 11] = [
    jobs::FORMAT,
    jobs::LINT,
    jobs::SWITCH_OFFS,
    jobs::OWN_RULES,
    jobs::TYPES,
    jobs::SECRETS,
    jobs::RISKY_CODE,
    jobs::DEAD_CODE,
    jobs::TEST,
    jobs::COVERED,
    jobs::TEST_RULES,
];
const CHECK: &str = "hard-eng check --base def456";
const VERIFY: &str = "hard-eng verify --base def456";

type Records = BTreeMap<String, Result<Record, String>>;

fn expected(names: &[&str]) -> Vec<Expected> {
    names
        .iter()
        .map(|name| Expected {
            job: (*name).into(),
        })
        .collect()
}

fn record(name: &str, result: Outcome) -> Record {
    Record {
        kind: Kind::CheckJob { job: name.into() },
        writer: Writer::DeveloperMachine {},
        subject: Subject {
            tree: TREE.into(),
            base: BASE.into(),
            paths: vec![],
        },
        inputs: format!("key-{name}"),
        result,
        evidence: Evidence::ToolReport {
            path: format!("{name}.report"),
        },
    }
}

fn successes() -> Records {
    JOBS.into_iter()
        .map(|name| (name.into(), Ok(record(name, Outcome::Success))))
        .collect()
}

fn owed(why: Why, command: &str) -> State {
    State::Owed {
        why,
        command: command.into(),
    }
}

fn keys() -> BTreeMap<String, Option<String>> {
    JOBS.into_iter()
        .map(|name| (name.into(), Some(format!("key-{name}"))))
        .collect()
}

fn ledger(expected: &[Expected], records: &Records, tree: &str, base: &str) -> Vec<Line> {
    owed::ledger(expected, records, &keys(), tree, base, None, None)
}

fn readiness(text: &str) -> bool {
    let words = text
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let words = format!(" {words} ");
    [
        "ready",
        "ship",
        "merge",
        "verified",
        "complete",
        "green",
        "all passed",
        "pass",
        "allow",
    ]
    .iter()
    .any(|word| words.contains(&format!(" {word} ")))
}

fn incomplete(lines: &[Line]) -> String {
    let text = end_line(lines);
    assert!(!readiness(&text), "{text}");
    text
}

#[test]
fn success_words_are_detected_only_as_whole_words() {
    assert!(!readiness("2 passed here, 1 failed, 0 owed"));
    for text in ["check: pass,", "verify: pass (2 jobs)", "decide: allow"] {
        assert!(readiness(text), "{text}");
    }
}

#[test]
fn six_current_successes_follow_expected_order() {
    let lines = ledger(&expected(&JOBS), &successes(), TREE, BASE);
    assert_eq!(lines.len(), 6);
    for (line, name) in lines.iter().zip(JOBS) {
        assert_eq!(line.job, name);
        assert_eq!(line.state, State::Passed);
    }
    assert_eq!(end_line(&lines), "6 passed here, 0 failed, 0 owed");
}

#[test]
fn two_failures_count_together() {
    let mut records = successes();
    for name in [jobs::FORMAT, jobs::TYPES] {
        records.insert(name.into(), Ok(record(name, Outcome::Failure)));
    }
    let lines = ledger(&expected(&JOBS), &records, TREE, BASE);
    assert_eq!(lines[0].state, State::Failed);
    assert_eq!(lines[3].state, State::Failed);
    assert_eq!(
        incomplete(&lines),
        "4 passed here, 2 failed: js-format, js-types, 0 owed"
    );
}

#[test]
fn check_alone_owes_both_verify_jobs_even_with_a_failure() {
    let mut records = successes();
    records.remove(jobs::TEST);
    records.remove(jobs::COVERED);
    let debts = "2 owed: js-test (no-record), changed-lines-covered (needs-job js-test) run hard-eng verify --base def456";
    let lines = ledger(&expected(&JOBS), &records, TREE, BASE);
    assert_eq!(lines[4].state, owed(Why::NoRecord, VERIFY));
    assert_eq!(
        lines[5].state,
        owed(Why::NeedsJob(jobs::TEST.into()), VERIFY)
    );
    assert_eq!(
        incomplete(&lines),
        format!("4 passed here, 0 failed, {debts}")
    );

    records.insert(jobs::LINT.into(), Ok(record(jobs::LINT, Outcome::Failure)));
    let lines = ledger(&expected(&JOBS), &records, TREE, BASE);
    assert_eq!(lines[1].state, State::Failed);
    assert_eq!(
        incomplete(&lines),
        format!("3 passed here, 1 failed: js-lint, {debts}")
    );
}

fn assert_lint_owed(value: Result<Record, String>, why: Why, word: &str) {
    let mut records = successes();
    records.insert(jobs::LINT.into(), value);
    let lines = ledger(&expected(&JOBS), &records, TREE, BASE);
    assert_eq!(lines[1].state, owed(why, CHECK));
    assert_eq!(
        incomplete(&lines),
        format!("5 passed here, 0 failed, 1 owed: js-lint ({word}) run {CHECK}")
    );
}

#[test]
fn wrong_subject_or_job_cannot_count() {
    let mut other_tree = record(jobs::LINT, Outcome::Success);
    other_tree.subject.tree = "old".into();
    assert_lint_owed(Ok(other_tree), Why::OtherTree, "other-tree");
    let mut other_base = record(jobs::LINT, Outcome::Success);
    other_base.subject.base = "old".into();
    assert_lint_owed(Ok(other_base), Why::OtherBase, "other-base");
    assert_lint_owed(
        Ok(record(jobs::TYPES, Outcome::Success)),
        Why::NoRecord,
        "no-record",
    );
}

#[test]
fn skipped_cancelled_and_neutral_are_not_runs() {
    for result in [Outcome::Skipped, Outcome::Cancelled, Outcome::Neutral] {
        assert_lint_owed(Ok(record(jobs::LINT, result)), Why::NotRun, "not-run");
    }
}

#[test]
fn unreadable_json_keeps_the_error_out_of_the_end_line() -> Result<(), Box<dyn Error>> {
    let error = Record::from_json("{")
        .err()
        .ok_or("invalid JSON accepted")?
        .to_string();
    assert_lint_owed(Err(error.clone()), Why::Unreadable(error), "unreadable");
    Ok(())
}

#[test]
fn coverage_needs_an_owed_test_even_with_a_coverage_record() {
    let mut records = successes();
    records.insert(jobs::TEST.into(), Ok(record(jobs::TEST, Outcome::Skipped)));
    let lines = ledger(
        &expected(&[jobs::COVERED, jobs::TEST]),
        &records,
        TREE,
        BASE,
    );
    assert_eq!(
        lines[0].state,
        owed(Why::NeedsJob(jobs::TEST.into()), VERIFY)
    );
    assert!(incomplete(&lines).contains("needs-job js-test"));
}

#[test]
fn coverage_needs_a_test_success_for_the_current_inputs_tree_and_base() {
    let expected = expected(&[jobs::TEST, jobs::COVERED]);
    let test = record(jobs::TEST, Outcome::Success);
    let key = Some(test.inputs.as_str());
    for (tree, base, current_key, why) in [
        (TREE, BASE, Some("new-key"), Why::OtherInputs),
        (TREE, BASE, None, Why::NoKey),
        ("old", BASE, key, Why::OtherTree),
        (TREE, "old", key, Why::OtherBase),
    ] {
        let mut tested = test.clone();
        tested.subject.tree = tree.into();
        tested.subject.base = base.into();
        let mut records = successes();
        records.insert(jobs::TEST.into(), Ok(tested));
        let mut current = keys();
        current.insert(jobs::TEST.into(), current_key.map(str::to_owned));

        let lines = owed::ledger(&expected, &records, &current, TREE, BASE, None, None);
        let reason = why.word();
        assert_eq!(lines[0].state, owed(why, VERIFY));
        assert_eq!(
            lines[1].state,
            owed(Why::NeedsJob(jobs::TEST.into()), VERIFY),
            "js-test is owed for {reason}"
        );
        assert!(incomplete(&lines).contains("changed-lines-covered (needs-job js-test)"));
    }
}

#[test]
fn coverage_needs_a_failed_test() {
    let mut records = successes();
    records.insert(jobs::TEST.into(), Ok(record(jobs::TEST, Outcome::Failure)));
    let lines = ledger(&expected(&JOBS), &records, TREE, BASE);
    assert_eq!(
        lines[5].state,
        owed(Why::NeedsJob(jobs::TEST.into()), VERIFY)
    );
    assert!(incomplete(&lines).starts_with("4 passed here, 1 failed: js-test, 1 owed"));
}

#[test]
fn a_passed_test_leaves_coverage_to_its_own_record() {
    let mut records = successes();
    records.insert(
        jobs::COVERED.into(),
        Ok(record(jobs::COVERED, Outcome::Failure)),
    );
    let lines = ledger(&expected(&JOBS), &records, TREE, BASE);
    assert_eq!(lines[5].state, State::Failed);
    assert_eq!(
        incomplete(&lines),
        "5 passed here, 1 failed: changed-lines-covered, 0 owed"
    );
    records.remove(jobs::COVERED);
    let lines = ledger(&expected(&JOBS), &records, TREE, BASE);
    assert_eq!(lines[5].state, owed(Why::NoRecord, VERIFY));
    assert!(incomplete(&lines).contains("changed-lines-covered (no-record)"));
}

#[test]
fn coverage_without_an_expected_test_stands_alone() {
    let mut records = successes();
    records.remove(jobs::TEST);
    let lines = ledger(&expected(&[jobs::COVERED]), &records, TREE, BASE);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].state, State::Passed);
    assert!(ledger(&[], &records, TREE, BASE).is_empty());
}

#[test]
fn a_missing_job_without_a_host_cannot_offer_a_command() {
    for records in [
        Records::new(),
        Records::from([("unknown".into(), Ok(record("unknown", Outcome::Success)))]),
    ] {
        let keys = BTreeMap::from([("unknown".into(), Some("key-unknown".into()))]);
        let lines = owed::ledger(
            &expected(&["unknown"]),
            &records,
            &keys,
            TREE,
            BASE,
            None,
            None,
        );
        assert_eq!(lines[0].state, owed(Why::NoHost, "no command exists yet"));
        assert_eq!(
            incomplete(&lines),
            "0 passed here, 0 failed, 1 owed: unknown (no-host) no command exists yet"
        );
    }
}

#[test]
fn changed_inputs_invalidate_both_passes_and_failures() {
    for result in [Outcome::Success, Outcome::Failure] {
        let mut stale = record(jobs::LINT, result);
        stale.inputs = "previous".into();
        assert_lint_owed(Ok(stale), Why::OtherInputs, "other-inputs");
    }
}

#[test]
fn unavailable_and_absent_keys_cannot_prove_a_job() {
    let mut current = keys();
    current.insert(jobs::FORMAT.into(), None);
    current.remove(jobs::LINT);
    let lines = owed::ledger(
        &expected(&JOBS),
        &successes(),
        &current,
        TREE,
        BASE,
        None,
        None,
    );
    assert_eq!(lines[0].state, owed(Why::NoKey, CHECK));
    assert_eq!(lines[1].state, owed(Why::NoKey, CHECK));
    assert_eq!(
        incomplete(&lines),
        format!(
            "4 passed here, 0 failed, 2 owed: js-format (no-key), js-lint (no-key) run {CHECK}"
        )
    );
}

#[test]
fn owed_commands_quote_the_base_and_keep_both_folders() {
    let lines = owed::ledger(
        &expected(&[jobs::TEST, jobs::COVERED]),
        &Records::new(),
        &keys(),
        TREE,
        "HEAD~1",
        Some(Path::new("source folder")),
        Some(Path::new("record folder")),
    );
    let word = |s: &str| hard_eng::git::shell_word(Path::new(s));
    let quoted = &format!(
        "hard-eng verify --base {} --root {} --records {}",
        word("HEAD~1"),
        word("source folder"),
        word("record folder")
    );
    assert_eq!(lines[0].state, owed(Why::NoRecord, quoted));
    assert_eq!(
        lines[1].state,
        owed(Why::NeedsJob(jobs::TEST.into()), quoted)
    );
    assert_eq!(incomplete(&lines).matches(quoted).count(), 1);
}

#[test]
fn every_job_has_a_host_and_a_declared_need() -> Result<(), String> {
    let doc = StrDoc::try_new(include_str!("../src/jobs.rs"), SupportLang::Rust)
        .map_err(|error| error.to_string())?;
    assert!(!doc.tree.root_node().has_error());
    let tree = AstGrep::doc(doc);
    let names: BTreeSet<_> = tree
        .root()
        .dfs()
        .filter(|node| node.kind() == "string_literal")
        .map(|node| node.text().trim_matches('"').to_owned())
        .filter(|s| {
            !matches!(
                s.as_str(),
                "." | jobs::WORKFLOW | jobs::CHECK_HOST | jobs::VERIFY_HOST | jobs::STAGE_HOST
            )
        })
        .collect();
    let rules = [
        (jobs::FORMAT, None),
        (jobs::LINT, None),
        (jobs::SWITCH_OFFS, None),
        (jobs::OWN_RULES, None),
        (jobs::TYPES, None),
        (jobs::SECRETS, None),
        (jobs::PACKAGES, None),
        (jobs::PY_FORMAT, None),
        (jobs::PY_LINT, None),
        (jobs::PY_TYPES, None),
        (jobs::PY_WHOLE, None),
        (jobs::WORKFLOWS, None),
        (jobs::SHELL, None),
        (jobs::STYLES, None),
        (jobs::RISKY_CODE, None),
        (jobs::DEAD_CODE, None),
        (jobs::REACT, None),
        (jobs::TEST, None),
        (jobs::COVERED, Some(jobs::TEST)),
        (jobs::PY_TEST, None),
        (jobs::PY_COVERED, Some(jobs::PY_TEST)),
        (jobs::DENO_TYPES, None),
        (jobs::DENO_TEST, None),
        (jobs::DENO_COVERED, Some(jobs::DENO_TEST)),
        (jobs::TEST_RULES, Some(jobs::TEST)),
        (jobs::ANALYZE, None),
        (jobs::DART_FORMAT, None),
        (jobs::DART_DEAD_CODE, None),
        (jobs::DART_LINT, None),
        (jobs::DART_TEST, None),
        (jobs::DART_COVERED, Some(jobs::DART_TEST)),
        (jobs::DESIGN, None),
        (jobs::SCREENS, None),
        (jobs::DATABASE_CALLS, None),
        (jobs::APPLE, None),
    ];
    assert_eq!(
        names,
        rules.iter().map(|(name, _)| (*name).to_owned()).collect()
    );
    for (job, need) in rules {
        assert!(jobs::host_job(job).is_some(), "{job}");
        assert_eq!(jobs::needs(job), need, "{job}");
    }
    Ok(())
}

#[test]
fn commands_match_binary_usage_and_include_the_given_base() -> Result<(), Box<dyn Error>> {
    let [everyday, whole, ..] = hard_eng::cli::usages();
    let usage = format!("{everyday} | {whole}");
    let forms = usage
        .strip_prefix("usage: hard-eng ")
        .ok_or("missing usage")?;
    for (jobs, host) in [
        (
            &[
                jobs::FORMAT,
                jobs::LINT,
                jobs::SWITCH_OFFS,
                jobs::OWN_RULES,
                jobs::TYPES,
                jobs::SECRETS,
                jobs::PACKAGES,
                jobs::ANALYZE,
            ][..],
            "check",
        ),
        (
            &[jobs::TEST, jobs::COVERED, jobs::TEST_RULES, jobs::SCREENS][..],
            "verify",
        ),
    ] {
        let form = forms
            .split(" | ")
            .find(|form| form.starts_with(&format!("{host} ")))
            .ok_or("missing host")?;
        assert_eq!(
            form,
            format!("{host} --base <commit> [--root <dir>] [--records <dir>]")
        );
        for name in jobs {
            for (root, records, suffix) in [
                (None, None, ""),
                (Some("app"), None, " --root app"),
                (None, Some("out"), " --records out"),
                (Some("app"), Some("out"), " --root app --records out"),
            ] {
                for base in [BASE, "123abc"] {
                    let wanted = format!("hard-eng {host} --base {base}{suffix}");
                    assert_eq!(
                        command(name, base, root.map(Path::new), records.map(Path::new)),
                        Some(wanted)
                    );
                }
            }
        }
    }
    assert_eq!(command("unknown", BASE, None, None), None);
    Ok(())
}

type Fine = Result<(), Box<dyn Error>>;
const MONEY: &str = "packages/shared/src/money.ts";
const EDIT: &str = "\nexport const touched = 1;\n";
const ALL: &str = "11 passed here, 0 failed, 0 owed";
const EMPTY: &str = "0 passed here, 0 failed, 0 owed";

fn last(out: &std::process::Output, code: i32, ready: bool) -> String {
    let text = ws::text(&out.stderr) + &ws::text(&out.stdout);
    assert_eq!(out.status.code(), Some(code), "{text}");
    assert_eq!(readiness(&text), ready, "{text}");
    assert_eq!(
        text.lines()
            .filter(|l| l.contains(" passed here, "))
            .count(),
        1,
        "{text}"
    );
    text.lines().last().unwrap_or_default().to_owned()
}

fn verify_debt(run: &str) -> String {
    format!(
        "8 passed here, 0 failed, 3 owed: js-test (no-key), changed-lines-covered (needs-job js-test), test-rules (needs-job js-test) run {run}"
    )
}

fn shell(
    repo: &ws::Repo,
    cwd: &Path,
    path: &str,
    line: &str,
) -> Result<std::process::Output, Box<dyn Error>> {
    let bin = Path::new(env!("CARGO_BIN_EXE_hard-eng"))
        .parent()
        .ok_or("binary folder")?;
    let mut command = Command::new("bash");
    for (name, value) in ws::program()?.get_envs() {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    Ok(command
        .current_dir(cwd)
        .env("PATH", format!("{}:{path}", hard_eng::git::path_text(bin)?))
        .env("XDG_DATA_HOME", &repo.xdg)
        .args(["-c", line])
        .output()?)
}

#[test]
fn check_prints_one_verify_command_for_both_jobs_and_it_works_verbatim() -> Fine {
    let repo = ws::ready("owed-commands")?;
    repo.append(MONEY, EDIT)?;
    let top = repo.root.parent().ok_or("missing parent")?;
    ws::command::link_tools(&repo.xdg.join("hard-eng/tools"))?;
    let path = std::env::var("PATH")?;
    let run = |line: &str| shell(&repo, top, &path, line);
    let args = format!(
        "--base {} --root ws --records {}",
        repo.base,
        hard_eng::git::shell_word(Path::new("record folder"))
    );
    let debt = last(&run(&format!("hard-eng check {args}"))?, 0, false);
    assert_eq!(debt, verify_debt(&format!("hard-eng verify {args}")));
    for command in debt.split(" run ").skip(1) {
        let replay = command.split(", ").next().ok_or("no command")?;
        let out = run(replay)?;
        assert_eq!(last(&out, 0, true), ALL);
        assert!(ws::text(&out.stdout).starts_with("hard-eng verify: pass"));
    }
    Ok(())
}

#[test]
fn verify_alone_prints_four_working_check_commands() -> Fine {
    let repo = ws::ready("owed-reverse")?;
    repo.append(MONEY, EDIT)?;
    let path = std::env::var("PATH")?;
    let debt = last(&repo.run("verify")?, 0, false);
    let command = format!(
        "hard-eng check --base {} --records {}",
        repo.base,
        hard_eng::git::shell_word(&repo.records)
    );
    let jobs = RUN[..8]
        .iter()
        .map(|job| format!("{job} (no-record)"))
        .collect::<Vec<_>>();
    assert_eq!(
        debt,
        format!(
            "3 passed here, 0 failed, 8 owed: {} run {command}",
            jobs.join(", ")
        )
    );
    for printed in debt.split(" run ").skip(1) {
        let replay = printed.split(", ").next().ok_or("no command")?;
        let out = shell(&repo, &repo.root, &path, replay)?;
        assert!(last(&out, 0, false).starts_with("8 passed here, 0 failed, 3 owed: js-test "));
    }
    Ok(())
}

fn break_test(repo: &ws::Repo) -> Fine {
    repo.edit("packages/shared/src/money.test.ts", |text| {
        text.replace("toBe(1234)", "toBe(1235)")
    })
}

#[test]
fn a_failed_test_keeps_exit_one_and_names_the_failure() -> Fine {
    let repo = ws::ready("owed-test")?;
    break_test(&repo)?;
    let line = last(&repo.run("verify")?, 1, false);
    assert!(line.contains(", 1 failed: js-test, 8 owed:"), "{line}");
    assert!(
        line.contains(", secrets (no-record), dead-code (no-record) run hard-eng check "),
        "{line}"
    );
    assert!(!line.contains(jobs::COVERED), "{line}");
    Ok(())
}

#[test]
fn coverage_waits_for_a_failed_or_owed_test() -> Fine {
    let repo = ws::ready("owed-need")?;
    repo.append(MONEY, EDIT)?;
    break_test(&repo)?;
    let check = repo.run("check")?;
    let verify = repo.run("verify")?;
    for (out, code) in [(verify, 1), (check, 0)] {
        let line = last(&out, code, false);
        assert!(
            line.contains(
                "changed-lines-covered (needs-job js-test), test-rules (needs-job js-test) run hard-eng verify "
            ),
            "{line}"
        );
    }
    Ok(())
}

#[test]
fn a_new_edit_after_verify_leaves_its_jobs_owed() -> Fine {
    let repo = ws::ready("owed-edit")?;
    repo.append(MONEY, EDIT)?;
    assert!(repo.run("verify")?.status.success());
    repo.append(MONEY, "\nexport const again = 2;\n")?;
    assert_eq!(
        last(&repo.run("check")?, 0, false),
        verify_debt(&format!(
            "hard-eng verify --base {} --records {}",
            repo.base,
            hard_eng::git::shell_word(&repo.records)
        ))
    );
    Ok(())
}

#[test]
fn verify_rejects_an_old_tree_base_key_or_unreadable_check_record() -> Fine {
    let repo = ws::ready("owed-old")?;
    repo.append(MONEY, EDIT)?;
    assert!(repo.run("check")?.status.success());
    let records = repo.records(&RUN)?;
    for (job, why) in [
        (jobs::FORMAT, "other-tree"),
        (jobs::LINT, "other-base"),
        (jobs::TYPES, "other-inputs"),
        (jobs::SWITCH_OFFS, "unreadable"),
        (jobs::OWN_RULES, "other-inputs"),
    ] {
        let mut stale = records[job].clone();
        let path = repo
            .records
            .join(&stale.subject.tree)
            .join(format!("{job}.json"));
        let fresh = fs::read(&path)?;
        match job {
            jobs::FORMAT => stale.subject.tree = "a".repeat(40),
            jobs::LINT => stale.subject.base = "b".repeat(40),
            _ => stale.inputs = "c".repeat(64),
        }
        fs::write(
            &path,
            if job == jobs::SWITCH_OFFS {
                "{".into()
            } else {
                stale.to_json()?
            },
        )?;
        let line = last(&repo.run("verify")?, 0, false);
        assert!(
            line.starts_with(&format!(
                "10 passed here, 0 failed, 1 owed: {job} ({why}) run hard-eng check "
            )),
            "{line}"
        );
        fs::write(path, fresh)?;
    }
    fs::write(repo.root.join("node_modules/extra"), "different input")?;
    let line = last(&repo.run("verify")?, 0, false);
    assert_eq!(line.matches("(other-inputs)").count(), 8, "{line}");
    assert_eq!(line.matches(" run hard-eng check ").count(), 1, "{line}");
    Ok(())
}

/// #2032: a build of the project keeps the state of its compiler in `node_modules/.tmp`.
#[test]
fn a_build_of_the_project_takes_no_stored_pass_away() -> Fine {
    let repo = ws::ready("owed-build-state")?;
    repo.append(MONEY, EDIT)?;
    assert!(repo.run("check")?.status.success());
    let folder = repo.root.join("node_modules/.tmp");
    fs::create_dir(&folder)?;
    for state in ["one", "two"] {
        fs::write(folder.join("tsconfig.app.tsbuildinfo"), state)?;
        let line = last(&repo.run("verify")?, 0, true);
        assert!(line.ends_with(" passed here, 0 failed, 0 owed"), "{line}");
    }
    fs::write(folder.join("money.js"), "different input")?;
    let line = last(&repo.run("verify")?, 0, false);
    assert_eq!(line.matches("(other-inputs)").count(), 8, "{line}");
    Ok(())
}

fn executable(path: &Path, body: &str) -> Fine {
    program_file::program_file(path, &format!("#!/bin/sh\n{body}\n"))
}

fn git_probe(repo: &ws::Repo, action: &str) -> Result<String, Box<dyn Error>> {
    let dir = repo.root.with_file_name("bin");
    fs::create_dir_all(&dir)?;
    let git = Command::new("sh").args(["-c", "command -v git"]).output()?;
    executable(
        &dir.join("git"),
        &format!(
            r#"echo "$*" >> "$0.log"
case " $* " in
  *" ls-tree "*) if test -e "$0.settings" && ! cmp -s "$0.settings" bunfig.toml; then cp "$0.settings" bunfig.toml; fi ;;
  *" add -A "*) if test -e "$0.add"; then {action}; else touch "$0.add"; fi ;;
esac
exec '{}' "$@""#,
            ws::text(&git.stdout).trim()
        ),
    )?;
    Ok(format!(
        "{}:{}",
        hard_eng::git::path_text(&dir)?,
        std::env::var("PATH")?
    ))
}

#[test]
fn no_change_stops_after_preparation_and_counts_nothing() -> Fine {
    let repo = ws::repo("owed-empty", false)?;
    let path = git_probe(&repo, ":")?;
    let log = repo.root.with_file_name("bin/git.log");
    for host in ["check", "verify"] {
        fs::write(&log, "")?;
        let out = repo.run_with_env(host, &[("PATH", &path)])?;
        let calls = fs::read_to_string(&log)?;
        // One of them asks for texts that are only staged, which can hold a secret.
        // `check` also reads the messages of the new commits.
        let wanted = if host == "check" { 8 } else { 7 };
        assert_eq!(calls.lines().count(), wanted, "{calls}");
        assert!(!repo.records.exists());
        assert_eq!(last(&out, 0, true), EMPTY);
    }
    Ok(())
}

fn moved(host: &str, file: &str, name: &str) -> Fine {
    let repo = ws::ready(name)?;
    repo.append(MONEY, EDIT)?;
    let path = git_probe(&repo, &format!("echo >> {file}"))?;
    let out = repo.run_with_env(host, &[("PATH", &path)])?;
    let text = ws::text(&out.stderr);
    assert!(text.contains("changed during the run"), "{text}");
    let line = last(&out, 1, false);
    assert!(
        line.starts_with("0 passed here, 0 failed, 11 owed: "),
        "{line}"
    );
    assert_eq!(line.matches(" run hard-eng ").count(), 2);
    assert_eq!(line.matches("(run-stopped)").count(), 11);
    Ok(())
}

#[test]
fn check_stops_on_a_changed_tree() -> Fine {
    moved("check", MONEY, "owed-check-tree")
}
#[test]
fn check_stops_on_a_changed_input() -> Fine {
    moved("check", "node_modules/new", "owed-check-input")
}
#[test]
fn verify_stops_on_a_changed_tree() -> Fine {
    moved("verify", MONEY, "owed-verify-tree")
}
#[test]
fn verify_stops_on_a_changed_input() -> Fine {
    moved("verify", "node_modules/new", "owed-verify-input")
}

#[test]
fn a_check_that_a_sandbox_stops_names_the_one_at_the_end_of_the_turn() -> Fine {
    let repo = ws::repo("owed-sandbox", false)?;
    let told = "the check at the end of a turn starts by itself";
    for (host, key, is_told) in [
        ("check", "safe.directory", true),
        ("verify", "safe.directory", false),
        ("check", "user.name", false),
    ] {
        let out = ws::program()?
            .args([host, "--base", "absent"])
            .current_dir(&repo.root)
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", key)
            .env("GIT_CONFIG_VALUE_0", "x")
            .output()?;
        let text = ws::text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{text}");
        assert!(text.contains("Nothing was checked, "), "{text}");
        assert_eq!(text.contains(told), is_told, "{host} {key}: {text}");
    }
    Ok(())
}

#[test]
fn usage_and_preparation_errors_end_without_a_pass() -> Fine {
    let repo = ws::repo("owed-error", false)?;
    for host in ["check", "verify"] {
        for (args, code) in [(vec![host], 2), (vec![host, "--base", "absent"], 1)] {
            let out = ws::hard_eng(&repo.root, &args)?;
            let text = ws::text(&out.stderr) + &ws::text(&out.stdout);
            assert_eq!(out.status.code(), Some(code), "{text}");
            assert!(
                !readiness(&text) && !text.contains(" passed here, "),
                "{text}"
            );
            assert_eq!(
                text.lines().last(),
                Some("Nothing was checked, so fix the error above and run the same command again.")
            );
        }
    }
    Ok(())
}

#[test]
fn analyzer_counts_success_failure_and_no_change() -> Fine {
    let mut repo = ws::repo("owed-dart", false)?;
    git_probe(&repo, "exit 1")?;
    let probe = repo.root.with_file_name("bin");
    let sdk = repo.root.with_file_name("sdk");
    let dart = sdk.join("bin/dart");
    fs::create_dir_all(sdk.join("bin"))?;
    fs::write(sdk.join("version"), "3.14.1")?;
    let path = format!(
        "{}:/usr/bin:/bin",
        hard_eng::git::path_text(&sdk.join("bin"))?
    );
    repo.root = repo.root.join("app");
    fs::create_dir(&repo.root)?;
    fs::write(repo.root.join("pubspec.yaml"), "name: app\n")?;
    fs::write(repo.root.join(".gitignore"), ".dart_tool/\n")?;
    fs::create_dir(repo.root.join(".dart_tool"))?;
    fs::write(
        repo.root.join(".dart_tool/package_config.json"),
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/"}]}"#,
    )?;
    ws::git(&repo.root, &["add", "pubspec.yaml", ".gitignore"])?;
    ws::git(&repo.root, &["commit", "-qm", "app"])?;
    repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::create_dir(repo.root.join("test"))?;
    fs::write(repo.root.join("test/data.dart"), "void main() {}\n")?;
    let run = || repo.run_with_env("check", &[("PATH", &path)]);
    dart_sdk::dart(&dart, r#"echo '{"version":1,"diagnostics":[]}'"#)?;
    assert_eq!(last(&run()?, 0, true), "6 passed here, 0 failed, 0 owed");
    let records = repo.records(&[jobs::ANALYZE])?;
    let record = repo
        .records
        .join(&records[jobs::ANALYZE].subject.tree)
        .join("dart-analyze.json");
    fs::remove_file(&record)?;
    fs::create_dir(&record)?;
    let out = run()?;
    assert!(ws::text(&out.stderr).contains("a file operation failed"));
    let planned = [
        jobs::SWITCH_OFFS,
        jobs::OWN_RULES,
        jobs::SECRETS,
        jobs::ANALYZE,
        jobs::DART_FORMAT,
        jobs::DART_DEAD_CODE,
    ];
    stopped(&repo, &out, &planned);
    dart_sdk::dart(&dart, "echo invalid")?;
    let out = run()?;
    assert!(ws::text(&out.stderr).contains("a file operation failed"));
    let end = last(&out, 1, false);
    assert!(
        end.starts_with("0 passed here, 1 failed: dart-analyze, 5 owed: switch-offs-added "),
        "{end}"
    );
    fs::remove_dir(record)?;
    let out = repo.run_with_env(
        "check",
        &[(
            "PATH",
            &format!("{}:{path}", hard_eng::git::path_text(&probe)?),
        )],
    )?;
    assert!(ws::text(&out.stderr).contains("git add failed"));
    let end = last(&out, 1, false);
    assert!(
        end.starts_with("0 passed here, 0 failed, 6 owed: switch-offs-added (run-stopped)"),
        "{end}"
    );
    // The job of the format reads the Dart file at the same time, so the analyzer changes another one.
    dart_sdk::dart(
        &dart,
        r#"echo >> notes.txt
echo '{"version":1,"diagnostics":[]}'"#,
    )?;
    let moved = last(&run()?, 1, false);
    assert!(
        moved.starts_with(
            "0 passed here, 0 failed, 6 owed: switch-offs-added (run-stopped), own-rules (run-stopped), secrets (run-stopped), dart-analyze (run-stopped), dart-format (run-stopped), dart-dead-code (run-stopped) run hard-eng check "
        ),
        "{moved}"
    );
    dart_sdk::dart(&dart, "echo invalid")?;
    let (_, replay) = moved.split_once(" run ").ok_or("no analyzer command")?;
    assert_eq!(
        last(&shell(&repo, &repo.root, &path, replay)?, 1, false),
        "5 passed here, 1 failed: dart-analyze, 0 owed"
    );
    fs::remove_file(repo.root.join("notes.txt"))?;
    fs::remove_file(repo.root.join("test/data.dart"))?;
    assert_eq!(last(&run()?, 0, true), EMPTY);
    Ok(())
}

fn change(repo: &mut ws::Repo, kind: &str) -> Fine {
    if matches!(kind, "source" | "both") {
        repo.append(MONEY, EDIT)?;
    }
    match kind {
        "source" => Ok(()),
        "both" | "test" => repo.edit("packages/shared/src/money.test.ts", |text| {
            text.replace("whole cents", "integer cents")
        }),
        "no-tests" => {
            let file = "packages/consumer/src/summary.test.ts";
            fs::remove_file(repo.root.join(file))?;
            ws::git(&repo.root, &["add", "--", file])?;
            ws::git(&repo.root, &["commit", "-qm", "no tests"])?;
            repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
            fs::write(
                repo.root.join("packages/consumer/src/types.ts"),
                "export type Tag = number;\n",
            )?;
            Ok(())
        }
        "notes" => Ok(fs::write(
            repo.root.join("packages/shared/notes.txt"),
            "Notes\n",
        )?),
        "settings" => repo.append("packages/shared/tsconfig.json", "\n"),
        _ => Err("unknown edit".into()),
    }
}

#[test]
fn printed_commands_finish_in_both_orders_for_each_change() -> Fine {
    let path = std::env::var("PATH")?;
    for (kind, total) in [
        ("both", 11),
        ("source", 11),
        ("test", 9),
        ("no-tests", 9),
        ("notes", 5),
        ("settings", 7),
    ] {
        for host in ["check", "verify"] {
            let mut repo = ws::ready(&format!("owed-{kind}-{host}"))?;
            change(&mut repo, kind)?;
            ws::command::link_tools(&repo.xdg.join("hard-eng/tools"))?;
            let (cwd, args) = if kind == "both" {
                (
                    repo.root.parent().ok_or("missing parent")?,
                    "--root ws --records records",
                )
            } else {
                (repo.root.as_path(), "--records ../records")
            };
            let mut run = format!("hard-eng {host} --base {} {args}", repo.base);
            let mut seen = BTreeSet::new();
            let mut commands = BTreeSet::new();
            loop {
                let out = shell(&repo, cwd, &path, &run)?;
                let text = ws::text(&out.stdout);
                let done = format!("{total} passed here, 0 failed, 0 owed");
                let line = last(&out, 0, text.lines().last() == Some(&done));
                if line == done {
                    assert!(text.contains(": pass "), "{kind} {host}: {text}");
                    assert!(!commands.is_empty(), "{kind} {host}: {text}");
                    break;
                }
                let (_, owed) = line
                    .split_once(" owed: ")
                    .ok_or_else(|| format!("{kind} {host}: {line}"))?;
                let (debts, command) = owed.split_once(" run ").ok_or("missing command")?;
                for debt in debts.split(", ") {
                    assert!(
                        seen.insert(debt.to_owned()),
                        "{kind} {host} repeated {debt}: {line}"
                    );
                }
                assert!(!command.contains(" run "), "{kind} {host}: {line}");
                run = command.to_owned();
                assert!(commands.insert(run.clone()), "{kind} {host} repeated {run}");
            }
        }
    }
    Ok(())
}

fn stopped(repo: &ws::Repo, out: &std::process::Output, missing: &[&str]) {
    let commands = ["check", "verify"]
        .into_iter()
        .filter_map(|host| {
            let names: Vec<String> = missing
                .iter()
                .filter(|name| jobs::host_job(name) == Some(host))
                .map(|name| format!("{name} (run-stopped)"))
                .collect();
            (!names.is_empty()).then(|| {
                format!(
                    "{} run hard-eng {host} --base {} --records {}",
                    names.join(", "),
                    repo.base,
                    hard_eng::git::shell_word(&repo.records)
                )
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(
        last(out, 1, false),
        format!(
            "0 passed here, 0 failed, {} owed: {}",
            missing.len(),
            commands.join(", ")
        )
    );
}

#[test]
fn missing_install_owes_every_job_instead_of_a_clean_run() -> Fine {
    let repo = ws::repo("owed-uninstalled", false)?;
    repo.append(MONEY, EDIT)?;
    let out = repo.run("verify")?;
    assert!(ws::text(&out.stderr).contains("no packages are installed"));
    stopped(&repo, &out, &RUN);
    Ok(())
}

#[test]
fn a_tool_start_fault_leaves_even_format_owed() -> Fine {
    let repo = ws::ready("owed-tool")?;
    repo.append(MONEY, EDIT)?;
    let path = git_probe(
        &repo,
        "mv ../xdg/hard-eng/tools ../xdg/hard-eng/unavailable",
    )?;
    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    let error = ws::text(&out.stderr);
    assert!(error.contains("bun cannot start"), "{error}");
    stopped(&repo, &out, &RUN);
    Ok(())
}

#[test]
fn a_folder_that_refuses_a_write_is_named_with_the_setting() -> Fine {
    let repo = ws::ready("owed-read-only")?;
    repo.append(MONEY, EDIT)?;
    fs::create_dir_all(&repo.records)?;
    let objects = repo.root.join(".git/objects");
    for folder in [&objects, &repo.records] {
        for host in ["check", "verify"] {
            fs::set_permissions(folder, fs::Permissions::from_mode(0o555))?;
            let out = repo.run(host);
            fs::set_permissions(folder, fs::Permissions::from_mode(0o755))?;
            let out = out?;
            let told = ws::text(&out.stderr);
            let named = format!("{} cannot be written", hard_eng::git::shown(folder));
            assert!(told.contains(&named), "{told}");
            assert!(told.contains("writable_roots"), "{told}");
            assert!(told.contains("outside its sandbox"), "{told}");
            stopped(&repo, &out, &RUN);
        }
    }
    Ok(())
}

#[test]
fn a_records_folder_fault_owes_the_planned_jobs() -> Fine {
    let repo = ws::ready("owed-folder")?;
    repo.append(MONEY, EDIT)?;
    fs::write(&repo.records, "blocked")?;
    for host in ["check", "verify"] {
        let out = repo.run(host)?;
        assert!(ws::text(&out.stderr).contains("a file operation failed"));
        stopped(&repo, &out, &RUN);
    }
    Ok(())
}

#[test]
fn a_missing_sdk_owes_the_analyzer() -> Fine {
    let mut repo = ws::repo("owed-sdk", false)?;
    repo.root = repo.root.join("app");
    fs::create_dir(&repo.root)?;
    fs::write(repo.root.join("pubspec.yaml"), "name: app\n")?;
    fs::write(
        repo.root.join("analysis_options.yaml"),
        include_str!("data/strict_dart.yaml"),
    )?;
    fs::create_dir(repo.root.join("test"))?;
    fs::write(repo.root.join("test/data.dart"), "void main() {}\n")?;
    let out = repo.run_with_env("check", &[("PATH", "/usr/bin:/bin")])?;
    let said = ws::text(&out.stderr);
    assert!(said.contains(": not run, Dart SDK unavailable"), "{said}");
    let end = last(&out, 1, false);
    let owed = "4 passed here, 0 failed, 2 owed: dart-analyze (no-tool), dart-format (no-tool) run hard-eng check --base ";
    assert!(end.starts_with(owed), "the other jobs ran: {end}");
    Ok(())
}

#[test]
fn a_record_write_fault_leaves_even_finished_jobs_owed() -> Fine {
    let repo = ws::ready("owed-record-write")?;
    repo.append(MONEY, EDIT)?;
    assert!(repo.run("check")?.status.success());
    let records = repo.records(&[jobs::FORMAT])?;
    let file = repo
        .records
        .join(&records[jobs::FORMAT].subject.tree)
        .join("js-format.json");
    fs::remove_file(&file)?;
    fs::create_dir(file)?;
    let out = repo.run("check")?;
    assert!(ws::text(&out.stderr).contains("a file operation failed"));
    stopped(&repo, &out, &RUN);
    Ok(())
}

fn settings_input(repo: &mut ws::Repo, case: &str) -> Fine {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::symlink;
    if matches!(case, "sibling-dangling" | "sibling-outside") {
        let outer = repo.root.with_file_name("outer");
        fs::create_dir(&outer)?;
        fs::rename(&repo.root, outer.join("project"))?;
        repo.root = outer.join("project");
        fs::rename(repo.root.join(".git"), outer.with_file_name("original"))?;
        ws::git(&outer, &["init", "-q"])?;
        ws::git(&outer, &["add", "--", "project"])?;
    }
    let root = &repo.root;
    let extra = root.join("node_modules/extra");
    let shared = root.join("packages/shared");
    let config = shared.join(config_name(case));
    if case.starts_with("package-") {
        install_settings(root, "node_modules/@fixture/cfg")?;
    }
    let input = if case == "linked-tsconfig" {
        case
    } else {
        case.trim_end_matches("-tsconfig")
    };
    match input {
        "package-file" => fs::write(config, r#"{"extends":"@fixture/cfg/tsconfig.json"}"#)?,
        "package-path" => fs::write(config, r#"{"extends":"@fixture/cfg/tsconfig"}"#)?,
        "package-name" => fs::write(config, r#"{"extends":"@fixture/cfg"}"#)?,
        "package-own" => fs::write(config, r#"{"extends":"@fixture/shared/tsconfig.json"}"#)?,
        "package-import" => fs::write(config, r##"{"extends":"#cfg"}"##)?,
        "base-unreadable" => {
            let base = root.join("node_modules/base.json");
            fs::write(&base, "{}")?;
            fs::set_permissions(base, fs::Permissions::from_mode(0o000))?;
            fs::write(config, r#"{"extends":"../../node_modules/base.json"}"#)?;
        }
        "git-folder" => {
            fs::copy(root.join("tsconfig.base.json"), root.join(".git/base.json"))?;
            fs::write(config, r#"{"extends":"../../.git/base.json"}"#)?;
        }
        "backslash" => fs::write(config, r#"{"extends":"../..\\tsconfig.base.json"}"#)?,
        "folder" if case == "folder-tsconfig" => {
            fs::create_dir(root.join("config"))?;
            fs::copy(root.join("tsconfig.base.json"), root.join("config.json"))?;
            fs::write(config, r#"{"extends":"../../config"}"#)?;
        }
        "root-list" => fs::write(config, r#"[{"extends":"../../tsconfig.base.json"}]"#)?,
        "bytes" => fs::write(config, b"{\"a\":\"\xff\"}")?,
        "circle" => {
            fs::write(config, r#"{"extends":"./circle.json"}"#)?;
            fs::write(
                shared.join("circle.json"),
                r#"{"extends":"./jsconfig.json"}"#,
            )?;
        }
        "null" => fs::write(config, r#"{"extends":null}"#)?,
        "records" => repo.records = extra,
        "package.json" | "jsconfig.json" | "tsconfig.json" => {
            fs::write(root.with_file_name(case), "{}")?
        }
        "node_modules" => fs::create_dir_all(root.with_file_name(case).join("one"))?,
        "sibling-dangling" => symlink("absent", root.with_file_name("alias"))?,
        "sibling-outside" => symlink(".git", root.with_file_name("alias"))?,
        "nested" => fs::create_dir_all(extra.join(".git"))?,
        "dangling" => symlink("absent", extra)?,
        "outside" => symlink("../.git", extra)?,
        "name" => fs::write(
            root.join("node_modules")
                .join(std::ffi::OsStr::from_bytes(b"\xff")),
            "",
        )?,
        "fifo" => assert!(Command::new("mkfifo").arg(extra).status()?.success()),
        "unreadable" | "folder" => {
            if case == "folder" {
                fs::create_dir(&extra)?;
            } else {
                fs::write(&extra, "")?;
            }
            fs::set_permissions(extra, fs::Permissions::from_mode(0o000))?;
        }
        "env" | "no-tests" | "package-env" => {
            let folder = if case == "package-env" {
                fs::write(shared.join("bunfig.toml"), "")?;
                &shared
            } else {
                root
            };
            fs::write(folder.join(".env.shared"), "TAG=1\n")?;
            symlink(".env.shared", folder.join(".env"))?;
            ws::git(folder, &["add", "--", ".env", ".env.shared"])?;
        }
        "linked-package" => {
            install_settings(root, "node_modules/store/cfg")?;
            fs::create_dir_all(root.join("node_modules/@fixture"))?;
            symlink("../store/cfg", root.join("node_modules/@fixture/linked"))?;
            fs::write(config, r#"{"extends":"@fixture/linked/tsconfig.json"}"#)?;
        }
        "absolute" => fs::write(config, r#"{"extends":"/tsconfig.json"}"#)?,
        "leaves" => fs::write(config, r#"{"extends":"../../../tsconfig.json"}"#)?,
        "extension" => extend(repo, "../../tsconfig.base")?,
        "newline" => fs::write(config, r#"{"extends":"./a\nb.json"}"#)?,
        "return" => fs::write(config, r#"{"extends":"./a\rb.json"}"#)?,
        "linked-jsconfig" | "linked-tsconfig" => {
            fs::write(shared.join("settings.json"), r#"{"include":["src"]}"#)?;
            let file = if case == "linked-jsconfig" {
                config
            } else {
                shared.join("tsconfig.json")
            };
            if file.exists() {
                fs::remove_file(&file)?;
            }
            symlink("settings.json", file)?;
        }
        "env-folder" | "no-tests-folder" => {
            fs::create_dir(root.join("settings"))?;
            symlink("settings", root.join(".env"))?;
            ws::git(root, &["add", "--", ".env"])?;
        }
        "source" => fs::remove_file(root.join("packages/consumer/src/summary.test.ts"))?,
        "link" => symlink("tsconfig.json", config)?,
        "missing" => fs::write(config, r#"{"extends":"./absent.json"}"#)?,
        "list" => fs::write(config, r#"{"extends":["../../tsconfig.base.json"]}"#)?,
        "json" => fs::write(config, "{")?,
        "entry" => fs::write(config, r#"{"extends":[1]}"#)?,
        "value" => fs::write(config, r#"{"extends":1}"#)?,
        "chain" => {
            fs::write(config, r#"{"extends":"./1.json"}"#)?;
            for i in 1..=64 {
                fs::write(
                    shared.join(format!("{i}.json")),
                    format!(r#"{{"extends":"./{}.json"}}"#, i + 1),
                )?;
            }
        }
        "preload" => {
            repo.append(
                "bunfig.toml",
                "\n[test]\npreload = [\"./packages/../packages/shared/src/money.ts\"]\n",
            )?;
        }
        "graph" => repo.edit("packages/consumer/package.json", |s| {
            s.replace("@fixture/app-one", "@fixture/missing")
        })?,
        "text" | "toml" | "linked-source" => {}
        _ => return Err("unknown refusal".into()),
    }
    ws::git(root, &["add", "--", "packages", "bunfig.toml"])?;
    ws::git(root, &["commit", "--allow-empty", "-qm", "settings"])?;
    repo.base = ws::git(root, &["rev-parse", "HEAD"])?;
    if case == "linked-source" {
        fs::write(shared.join("tag.txt"), "export type Tag = number;\n")?;
        symlink("../tag.txt", shared.join("src/tag.ts"))?;
    }
    if case == "source" {
        fs::write(
            root.join("packages/consumer/src/types.ts"),
            "export type Tag = number;\n",
        )?;
    }
    let no_tests = matches!(case, "no-tests" | "no-tests-folder");
    change(repo, if no_tests { "no-tests" } else { "source" })
}

fn install_settings(root: &Path, folder: &str) -> Fine {
    let dir = root.join(folder);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("package.json"), r#"{"name":"@fixture/cfg"}"#)?;
    fs::copy(root.join("tsconfig.base.json"), dir.join("tsconfig.json"))?;
    Ok(())
}

fn extend(repo: &ws::Repo, target: &str) -> Fine {
    repo.edit("packages/shared/tsconfig.json", |s| {
        s.replace("../../tsconfig.base.json", target)
    })
}

const FILE: &str = "Use a regular project file with no links in its path.";
const EXTENDS: &str = "Set extends to a single relative path.";
const GIT_FOLDER: &str = "Name a settings file outside .git.";
const SOURCE: &str = "Add a test file to the package of the changed source file.";
const RELATIVE: &str = "Name the settings file by a relative path.";

fn config_name(case: &str) -> &'static str {
    if case.ends_with("-tsconfig") {
        "tsconfig.json"
    } else {
        "jsconfig.json"
    }
}

#[test]
fn a_refused_setting_names_the_repair_until_the_cause_is_removed() -> Fine {
    refusals(
        "Settings",
        &[
            (
                "preload",
                "Use a plain ./ or ../ path to a project file for the preload.",
            ),
            ("graph", "Fix the workspace package names and dependencies."),
            ("text", "Save the settings file as UTF-8 text."),
            ("toml", "Fix the TOML in the Bun settings file."),
            ("env-folder", FILE),
            ("no-tests-folder", FILE),
            ("source", SOURCE),
            ("linked-source", FILE),
        ],
    )
}

#[test]
fn a_refused_extends_names_the_repair_until_the_cause_is_removed() -> Fine {
    refusals(
        "Settings",
        &[
            ("missing-tsconfig", FILE),
            ("folder-tsconfig", FILE),
            ("git-folder-tsconfig", GIT_FOLDER),
            ("entry-tsconfig", EXTENDS),
            ("value-tsconfig", EXTENDS),
            ("null-tsconfig", EXTENDS),
            ("list-tsconfig", EXTENDS),
        ],
    )
}

#[test]
fn a_refused_package_setting_names_the_repair_until_the_cause_is_removed() -> Fine {
    refusals(
        "Settings",
        &[
            ("package-file-tsconfig", RELATIVE),
            ("package-path-tsconfig", RELATIVE),
            ("package-name-tsconfig", RELATIVE),
        ],
    )
}

#[test]
fn a_fault_in_a_file_that_only_tests_read_runs_them_again_until_its_step_is_done() -> Fine {
    each_case(
        &[
            ("link", FILE),
            ("missing", FILE),
            ("leaves", FILE),
            ("newline", FILE),
            ("return", FILE),
            ("json", "Fix the JSON in the settings file."),
            ("root-list", "Fix the JSON in the settings file."),
            ("bytes", "Save the settings file as UTF-8 text."),
            ("git-folder", GIT_FOLDER),
            ("chain", "Reduce the settings chain to at most 64 files."),
            ("circle", "Remove the extends value that makes the circle."),
            ("entry", EXTENDS),
            ("value", EXTENDS),
            ("null", EXTENDS),
            ("list", EXTENDS),
            ("absolute", RELATIVE),
            ("backslash", RELATIVE),
            ("linked-package", RELATIVE),
            ("package-file", RELATIVE),
            ("package-path", RELATIVE),
            ("package-name", RELATIVE),
            ("package-own", RELATIVE),
            ("package-import", RELATIVE),
        ],
        runs_again,
    )
}

#[test]
fn a_refused_digest_names_the_repair_until_the_cause_is_removed() -> Fine {
    let link = "Fix the link so it resolves to a project file or folder outside .git.";
    refusals(
        "Digest",
        &[
            ("sibling-dangling", link),
            ("sibling-outside", link),
            (
                "records",
                "Move the store and records folders outside the project.",
            ),
            ("nested", "Move the nested repository outside the project."),
            ("dangling", link),
            ("outside", link),
        ],
    )
}

#[test]
fn a_refused_file_or_ancestor_names_the_repair_until_the_cause_is_removed() -> Fine {
    let read = "Fix the input error and make the project files readable before retrying.";
    let above = "Move the project out from under that Bun input.";
    refusals(
        "Digest",
        &[
            ("package.json", above),
            ("tsconfig.json", above),
            ("jsconfig.json", above),
            ("node_modules", above),
            ("name", "Use UTF-8 names for project files and links."),
            ("fifo", "Move special files outside the project."),
            ("unreadable", read),
            ("base-unreadable", read),
            ("folder", read),
        ],
    )
}

fn snapshot(repo: &ws::Repo) -> Result<hard_eng::key::Snapshot, hard_eng::key::Unnamed> {
    use hard_eng::key::{Inputs, Start};
    let empty = BTreeSet::new();
    let inputs = Inputs {
        root: &repo.root,
        base: &repo.base,
        bun: "",
        flags: &[],
        packages: &BTreeSet::from(["packages/shared".into()]),
        separate: &empty,
        starts: ["", "packages/shared"]
            .map(|folder| Start {
                folder,
                paths: &[],
                expected: &empty,
            })
            .into(),
        left_out: std::slice::from_ref(&repo.records),
        programs: Vec::new(),
    };
    hard_eng::key::snapshot(&inputs, None)
}

fn settings_fault(repo: &ws::Repo) -> Result<Option<String>, Box<dyn Error>> {
    let found = snapshot(repo).map_err(|cause| cause.0)?;
    Ok(found.finish(TREE).fault().map(|cause| cause.0.clone()))
}

fn refusals(part: &str, cases: &[(&str, &str)]) -> Fine {
    each_case(cases, |case, repair| refusal(part, case, repair))
}

fn each_case(cases: &[(&str, &str)], check: impl Fn(&str, &str) -> Fine + Sync) -> Fine {
    let check = &check;
    let mut wrong = Vec::new();
    for group in cases.chunks(4) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = group
                .iter()
                .map(|&(case, repair)| {
                    let run =
                        scope.spawn(move || check(case, repair).map_err(|error| error.to_string()));
                    (case, run)
                })
                .collect();
            for (case, run) in runs {
                match run.join() {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => wrong.push(format!("{case}: {error}")),
                    Err(_) => wrong.push(format!("{case}: a wrong line, printed above")),
                }
            }
        });
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

fn runs_again(case: &str, step: &str) -> Fine {
    let mut repo = ws::ready(&format!("owed-again-{case}"))?;
    settings_input(&mut repo, case)?;
    let file = format!("packages/shared/{}", config_name(case));
    let why = settings_fault(&repo)?.ok_or("no fault")?;
    assert!(
        why.contains(&file) || case == "chain" || case == "circle",
        "{case}: {why}"
    );
    let verify = |repo: &ws::Repo, note: &str, runs: bool| -> Result<[String; 2], Box<dyn Error>> {
        let out = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
        let said = format!("{}{}", ws::text(&out.stdout), ws::text(&out.stderr));
        assert_eq!(last(&out, 0, true), ALL, "{case}");
        assert!(said.contains(note), "{case}: {said}");
        let ran = started(repo, &[jobs::TEST, jobs::COVERED])?;
        assert_eq!(ran.len(), if runs { 2 } else { 0 }, "{case}: {ran:?}");
        let records = repo.records(&[jobs::TEST, jobs::COVERED])?;
        Ok([jobs::TEST, jobs::COVERED].map(|job| records[job].inputs.clone()))
    };
    let fault = format!("result store: not used ({why}. {step})");
    let debt = last(&repo.run("check")?, 0, false);
    assert!(
        debt.starts_with("8 passed here, 0 failed, 3 owed: js-test"),
        "{case}: {debt}"
    );
    let first = verify(&repo, &fault, true)?;
    fs::write(repo.root.join(".git/info/exclude"), "notes.md\n")?;
    fs::write(
        repo.root.join("notes.md"),
        "Only the key reads this file.\n",
    )?;
    repo.run("check")?;
    let second = verify(&repo, &fault, true)?;
    assert_eq!(first, second, "{case}: the record holds a key");
    let records = repo.records.clone();
    do_the_step(&mut repo, case, &records)?;
    fs::remove_dir_all(&repo.records)?;
    repo.run("check")?;
    let [key, _] = verify(&repo, "miss, stored, key ", true)?;
    verify(&repo, &format!("result store: hit, key {key}"), false).map(drop)
}

fn failing(case: &str, host: &str) -> &'static [&'static str] {
    match (case, host) {
        ("text" | "toml", "verify") => &[jobs::TEST, jobs::COVERED],
        ("linked-source", "check") => &[jobs::SWITCH_OFFS],
        ("linked-source", _) => &[jobs::COVERED],
        (_, "check") if case.ends_with("-tsconfig") => &[jobs::TYPES],
        _ => &[],
    }
}

fn refusal(part: &str, case: &str, repair: &str) -> Fine {
    let mut repo = ws::ready(&format!("owed-refused-{case}"))?;
    let records = repo.records.clone();
    settings_input(&mut repo, case)?;
    if case == "graph" {
        locks::commit_matching_lock(&mut repo)?;
    }
    let bunfig = repo.root.join("bunfig.toml");
    let probe = if matches!(case, "text" | "toml") {
        let path = git_probe(&repo, ":")?;
        let original = fs::read(&bunfig)?;
        let bytes: &[u8] = if case == "text" { b"# \xff\n" } else { b"[\n" };
        fs::write(repo.root.with_file_name("bin/git.settings"), bytes)?;
        fs::write(&bunfig, bytes)?;
        Some((path, original))
    } else {
        None
    };
    let why = match snapshot(&repo) {
        Ok(_) if case == "source" => {
            "packages/consumer/src/types.ts is outside the named source files".into()
        }
        Ok(_) if case == "linked-source" => {
            "packages/shared/src/tag.ts is a link, or lies behind a link, or is not a regular file"
                .into()
        }
        Ok(found) => found.finish(TREE).fault().ok_or("no refusal")?.0.clone(),
        Err(cause) => cause.0,
    };
    let expected: Vec<_> = RUN
        .into_iter()
        .filter(|name| case != "no-tests-folder" || ![jobs::TEST, jobs::TEST_RULES].contains(name))
        .collect();
    let wanted = |host: &str| {
        let failed = failing(case, host);
        let owed: Vec<_> = expected
            .iter()
            .filter(|name| !failed.contains(*name))
            .map(|name| format!("{name} (digest-refused)"))
            .collect();
        let names = if failed.is_empty() {
            String::new()
        } else {
            format!(": {}", failed.join(", "))
        };
        format!(
            "0 passed here, {} failed{names}, {} owed: {}. {part} refused ({why}). {repair}",
            failed.len(),
            owed.len(),
            owed.join(", ")
        )
    };
    for host in ["check", "verify", "verify", "check"] {
        let out = if let Some((path, original)) = &probe {
            fs::write(&bunfig, original)?;
            repo.run_with_env(host, &[("PATH", path)])?
        } else {
            repo.run(host)?
        };
        assert_eq!(last(&out, 1, false), wanted(host), "{case} {host}");
        for stream in [&out.stdout, &out.stderr] {
            assert!(!ws::text(stream).contains("run hard-eng"));
        }
    }
    if let Some((_, original)) = probe {
        fs::write(bunfig, original)?;
    }
    do_the_step(&mut repo, case, &records)?;
    let mut settled = expected.len();
    if case == "graph" {
        faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
        settled += 1;
    }
    if case == "no-tests-folder" {
        let line = last(&repo.run("check")?, 1, false);
        assert!(line.ends_with(SOURCE), "{case}: {line}");
        do_the_step(&mut repo, "source", &records)?;
        settled = RUN.len();
    }
    let out = repo.run("check")?;
    assert!(
        out.status.success(),
        "{case}: {}",
        ws::text(&out.stderr) + &ws::text(&out.stdout)
    );
    assert_eq!(
        last(&repo.run("verify")?, 0, true),
        format!("{settled} passed here, 0 failed, 0 owed"),
        "{case}"
    );
    Ok(())
}

fn do_the_step(repo: &mut ws::Repo, case: &str, records: &Path) -> Fine {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::symlink;
    let root = repo.root.clone();
    let shared = root.join("packages/shared");
    let config = shared.join(config_name(case));
    let extra = root.join("node_modules/extra");
    let outside = root.with_file_name("moved");
    let relink = |link: &Path, target: &str| -> Fine {
        fs::remove_file(link)?;
        Ok(symlink(target, link)?)
    };
    let make_regular = |link: &Path, text: &[u8]| -> Fine {
        fs::remove_file(link)?;
        Ok(fs::write(link, text)?)
    };
    let extend = |base: &str| -> Fine {
        Ok(fs::write(
            &config,
            format!("{{ \"extends\": \"{base}\" }}\n"),
        )?)
    };
    match case.trim_end_matches("-tsconfig") {
        "text" | "toml" => {}
        "records" => {
            repo.records = records.to_owned();
            fs::rename(extra, &repo.records)?;
        }
        "package.json" | "jsconfig.json" | "tsconfig.json" | "node_modules" => {
            let clear = scratch::scratch(&format!("owed-moved-{case}"))?;
            repo.root = clear.join("ws");
            fs::rename(root, &repo.root)?;
        }
        "sibling-dangling" | "sibling-outside" => {
            relink(&root.with_file_name("alias"), "project/tsconfig.base.json")?
        }
        "dangling" | "outside" => relink(&extra, "../tsconfig.base.json")?,
        "nested" | "fifo" => fs::rename(extra, outside)?,
        "name" => fs::rename(
            root.join("node_modules")
                .join(std::ffi::OsStr::from_bytes(b"\xff")),
            extra,
        )?,
        "unreadable" => fs::set_permissions(extra, fs::Permissions::from_mode(0o644))?,
        "folder" if case == "folder" => {
            fs::set_permissions(extra, fs::Permissions::from_mode(0o755))?
        }
        "folder" => extend("../../config.json")?,
        "preload" => repo.edit("bunfig.toml", |text| {
            text.replace("./packages/../packages/", "./packages/")
        })?,
        "graph" => {
            repo.edit("packages/consumer/package.json", |text| {
                text.replace("@fixture/missing", "@fixture/app-one")
            })?;
            locks::write_matching_lock(repo)?;
        }
        "env-folder" | "no-tests-folder" => make_regular(&root.join(".env"), b"TAG=1\n")?,
        "source" => fs::write(
            root.join("packages/consumer/src/added.test.ts"),
            "import { expect, test } from \"bun:test\";\nimport { summarize } from \"./summary\";\n\ntest(\"counts no line\", () => {\n  expect(summarize([])).toContain(\"lines: 0\");\n});\n",
        )?,
        "linked-source" => {
            let source = shared.join("src/tag.ts");
            let text = fs::read(&source)?;
            make_regular(&source, &text)?;
        }
        "link" => {
            let text = fs::read(&config)?;
            make_regular(&config, &text)?;
        }
        "missing" | "leaves" | "newline" | "return" | "entry" | "value" | "null" | "list"
        | "absolute" | "backslash" => extend("../../tsconfig.base.json")?,
        "json" | "bytes" => fs::write(config, "{}\n")?,
        "root-list" => extend("../../tsconfig.base.json")?,
        "git-folder" => {
            fs::rename(root.join(".git/base.json"), root.join("moved.json"))?;
            extend("../../moved.json")?;
        }
        "chain" => fs::write(shared.join("63.json"), "{}\n")?,
        "circle" => fs::write(shared.join("circle.json"), "{}\n")?,
        "linked-package" => extend("../../node_modules/store/cfg/tsconfig.json")?,
        "package-file" | "package-path" | "package-name" => {
            extend("../../node_modules/@fixture/cfg/tsconfig.json")?
        }
        "package-own" => extend("./tsconfig.json")?,
        "package-import" => extend("../../tsconfig.base.json")?,
        "base-unreadable" => fs::set_permissions(
            root.join("node_modules/base.json"),
            fs::Permissions::from_mode(0o644),
        )?,
        _ => return Err("unknown step".into()),
    }
    Ok(())
}

fn started(repo: &ws::Repo, names: &[&str]) -> Result<Vec<String>, Box<dyn Error>> {
    Ok(repo
        .records(names)?
        .into_iter()
        .filter(|(_, record)| !matches!(record.evidence, Evidence::StoreHit { .. }))
        .map(|(name, _)| name)
        .collect())
}

fn settles(cases: &[&str]) -> Fine {
    for &case in cases {
        for order in [["check", "verify"], ["verify", "check"]] {
            let mut repo = ws::ready(&format!("owed-settles-{case}-{}", order[0]))?;
            settings_input(&mut repo, case)?;
            let mut tools = vec![
                jobs::FORMAT,
                jobs::LINT,
                jobs::TYPES,
                jobs::TEST,
                jobs::TEST_RULES,
            ];
            if case == "no-tests" {
                tools.truncate(3);
            }
            let total = tools.len() + 6;
            let mut line = String::new();
            for host in order.repeat(2) {
                let out = repo.run(host)?;
                let text = ws::text(&out.stdout);
                assert_eq!(out.status.code(), Some(0), "{case} {host}: {text}");
                assert!(!text.contains("refused"), "{case} {host}: {text}");
                if host == "verify" {
                    line = text.lines().last().unwrap_or_default().to_owned();
                }
            }
            assert_eq!(
                line,
                format!("{total} passed here, 0 failed, 0 owed"),
                "{case} {}",
                order[0]
            );
            assert_eq!(started(&repo, &tools)?, Vec::<String>::new(), "{case}");
        }
    }
    Ok(())
}

#[test]
fn linked_env_files_settle_in_both_orders() -> Fine {
    settles(&["no-tests", "env", "package-env"])
}

#[test]
fn extended_and_linked_settings_settle_in_both_orders() -> Fine {
    settles(&["extension", "linked-jsconfig"])
}

#[test]
fn a_linked_tsconfig_fails_only_the_type_job() -> Fine {
    let mut repo = ws::ready("owed-linked-tsconfig")?;
    settings_input(&mut repo, "linked-tsconfig")?;
    repo.run("check")?;
    assert_eq!(
        last(&repo.run("verify")?, 1, false),
        "10 passed here, 1 failed: js-types, 0 owed"
    );
    Ok(())
}

enum Key {
    Reads(&'static str),
    Refuses(&'static str),
}

struct Form {
    name: &'static str,
    value: fn(&str, &Path) -> serde_json::Value,
    types: Outcome,
    key: Key,
}

fn extends_forms() -> [Form; 12] {
    use serde_json::{Value, json};
    let form = |name, value: fn(&str, &Path) -> Value, types, key| Form {
        name,
        value,
        types,
        key,
    };
    [
        form(
            "relative-json",
            |up, _| json!(format!("{up}tsconfig.base.json")),
            Outcome::Success,
            Key::Reads("tsconfig.base.json"),
        ),
        form(
            "relative",
            |up, _| json!(format!("{up}tsconfig.base")),
            Outcome::Success,
            Key::Reads("tsconfig.base.json"),
        ),
        form(
            "package-json",
            |_, _| json!("@fixture/cfg/tsconfig.json"),
            Outcome::Failure,
            Key::Refuses("a package path is not followed"),
        ),
        form(
            "package-path",
            |_, _| json!("@fixture/cfg/tsconfig"),
            Outcome::Failure,
            Key::Refuses("a package path is not followed"),
        ),
        form(
            "package-name",
            |_, _| json!("@fixture/cfg"),
            Outcome::Failure,
            Key::Refuses("cannot resolve settings base @fixture/cfg"),
        ),
        form(
            "list",
            |up, _| json!([format!("{up}tsconfig.base.json"), "@fixture/cfg/tsconfig"]),
            Outcome::Failure,
            Key::Refuses("has an extends value that is not text: ["),
        ),
        form(
            "number",
            |_, _| json!(1),
            Outcome::Failure,
            Key::Refuses("has an extends value that is not text: 1"),
        ),
        form(
            "null",
            |_, _| json!(null),
            Outcome::Failure,
            Key::Refuses("has an extends value that is not text: null"),
        ),
        form(
            "mixed-list",
            |up, _| json!([format!("{up}tsconfig.base.json"), 1]),
            Outcome::Failure,
            Key::Refuses("has an extends value that is not text: ["),
        ),
        form(
            "absolute",
            |_, root| json!(hard_eng::git::shown(&root.join("tsconfig.base.json"))),
            Outcome::Failure,
            Key::Refuses("is not supported"),
        ),
        form(
            "leaves",
            |up, _| json!(format!("{up}../outside.json")),
            Outcome::Failure,
            Key::Refuses("base leaves the project"),
        ),
        form(
            "missing",
            |_, _| json!("./absent.json"),
            Outcome::Failure,
            Key::Refuses("cannot resolve settings base ./absent.json"),
        ),
    ]
}

fn check_extends_forms(place: &str) -> Fine {
    for form in extends_forms() {
        let name = form.name;
        assert_eq!(
            form.types == Outcome::Success,
            matches!(form.key, Key::Reads(_)),
            "{name}: the type job and the key differ"
        );
        let mut repo = ws::ready(&format!("owed-extends-{place}-{name}"))?;
        install_settings(&repo.root, "node_modules/@fixture/cfg")?;
        fs::copy(
            repo.root.join("tsconfig.base.json"),
            repo.root.with_file_name("outside.json"),
        )?;
        let (file, up) = if place == "root" {
            extend(&repo, "../../tsconfig.json")?;
            ("tsconfig.json", "./")
        } else {
            ("packages/shared/tsconfig.json", "../../")
        };
        let value = (form.value)(up, &repo.root);
        fs::write(
            repo.root.join(file),
            serde_json::json!({ "extends": value, "include": ["src"] }).to_string(),
        )?;
        ws::git(&repo.root, &["add", "--", "tsconfig*.json", "packages"])?;
        ws::git(&repo.root, &["commit", "-qm", "settings"])?;
        repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
        change(&mut repo, "source")?;

        let out = repo.run("check")?;
        let code = i32::from(form.types != Outcome::Success);
        let line = last(&out, code, false);
        let types = &repo.records(&[jobs::TYPES])?[jobs::TYPES];
        assert_eq!(types.result, form.types, "{place} {name}: {line}");
        match form.key {
            Key::Reads(end) => {
                assert!(!line.contains("refused"), "{place} {name}: {line}");
                let key = || snapshot(&repo).map(|s| s.finish(TREE).key).map_err(|e| e.0);
                let before = key()?;
                assert_eq!(before, key()?);
                repo.append(end, "\n")?;
                assert_ne!(before, key()?, "{place} {name}: {end} is not in the key");
            }
            Key::Refuses(why) => {
                let cause =
                    settings_fault(&repo)?.ok_or_else(|| format!("{place} {name}: accepted"))?;
                let shown = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);
                assert!(cause.starts_with(file), "{place} {name}: {cause}");
                assert!(cause.contains(&shown), "{place} {name}: {cause}");
                assert!(cause.contains(why), "{place} {name}: {cause}");
                assert!(
                    line.contains(&format!("Settings refused ({cause}).")),
                    "{place} {name}: {line}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn each_extends_form_in_a_package_has_one_key_and_type_result() -> Fine {
    check_extends_forms("package")
}

#[test]
fn each_extends_form_at_the_root_has_one_key_and_type_result() -> Fine {
    check_extends_forms("root")
}

fn chain_of(repo: &mut ws::Repo, files: usize) -> Fine {
    let shared = repo.root.join("packages/shared");
    for number in 1..files {
        let next = if number + 1 == files {
            "../../tsconfig.base.json".into()
        } else {
            format!("./{}.json", number + 1)
        };
        fs::write(
            shared.join(format!("{number}.json")),
            serde_json::json!({ "extends": next }).to_string(),
        )?;
    }
    extend(repo, "./1.json")?;
    ws::git(&repo.root, &["add", "--", "packages"])?;
    ws::git(&repo.root, &["commit", "-qm", "chain"])?;
    repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
    change(repo, "source")
}

#[test]
fn the_type_job_and_the_key_share_one_chain_limit() -> Fine {
    let mut repo = ws::ready("owed-chain-64")?;
    chain_of(&mut repo, 63)?;
    let line = last(&repo.run("check")?, 0, false);
    assert!(
        line.starts_with("8 passed here, 0 failed, 3 owed: "),
        "{line}"
    );
    assert_eq!(last(&repo.run("verify")?, 0, true), ALL);

    let mut repo = ws::ready("owed-chain-65")?;
    chain_of(&mut repo, 64)?;
    let out = repo.run("check")?;
    let line = last(&out, 1, false);
    let cause = "tsconfig.base.json extends too many files";
    assert!(line.contains("1 failed: js-types,"), "{line}");
    assert!(
        line.contains(&format!("Settings refused ({cause}).")),
        "{line}"
    );
    let text = ws::text(&out.stdout) + &ws::text(&out.stderr);
    let finding = format!("the compiler cannot read the effective settings: {cause}");
    assert!(text.contains(&finding), "{text}");
    Ok(())
}

const LOOSE: &str =
    r#"{"compilerOptions":{"strict":false,"checkJs":false,"noImplicitAny":false,"types":["bun"]}}"#;

#[test]
fn a_settings_file_that_the_compiler_prefers_cannot_hide_a_type_error() -> Fine {
    use std::os::unix::fs::symlink;
    for case in ["link", "package-link", "package-file"] {
        let mut repo = ws::ready(&format!("owed-shadow-{case}"))?;
        let root = &repo.root;
        let app = root.join("packages/app-one");
        fs::write(root.join("loose.json"), LOOSE)?;
        let (value, folder) = if case == "link" {
            ("../../local", root.clone())
        } else {
            ("cfg/local", root.join("node_modules/cfg"))
        };
        fs::create_dir_all(&folder)?;
        let strict = root.join("tsconfig.base.json");
        match case {
            "link" => {
                symlink("loose.json", folder.join("local"))?;
                fs::copy(strict, folder.join("local.json"))?;
            }
            "package-link" => {
                fs::copy(strict, folder.join("local"))?;
                symlink("../../loose.json", folder.join("local.json"))?;
            }
            _ => {
                fs::copy(strict, folder.join("local"))?;
                fs::write(folder.join("local.json"), LOOSE)?;
            }
        }
        fs::write(
            app.join("tsconfig.json"),
            serde_json::json!({ "extends": value, "include": ["src"] }).to_string(),
        )?;
        write_loose_code(&mut repo)?;
        for host in ["check", "verify", "check"] {
            repo.run(host)?;
        }
        let types = &repo.records(&[jobs::TYPES])?[jobs::TYPES];
        assert_eq!(types.result, Outcome::Failure, "{case}");
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Entry {
    Absent,
    Regular,
    LinkToFile,
    LinkToFolder,
    LinkToNothing,
    Folder,
}

struct Lookup {
    value: String,
    entries: Vec<(String, Entry)>,
    may_pass: bool,
}

fn lookup(value: &str, entries: &[(&str, Entry)], may_pass: bool) -> Lookup {
    Lookup {
        value: value.to_owned(),
        entries: entries
            .iter()
            .map(|(path, entry)| ((*path).to_owned(), *entry))
            .collect(),
        may_pass,
    }
}

fn relative_lookups() -> Vec<Lookup> {
    use Entry::{Absent, Folder, LinkToFile, LinkToFolder, LinkToNothing, Regular};
    let first = [
        Absent,
        Regular,
        LinkToFile,
        LinkToFolder,
        LinkToNothing,
        Folder,
    ];
    let second = [Absent, Regular, LinkToFile];
    let mut rows = Vec::new();
    for (value, one, two, passes) in [
        (
            "../../local",
            "local",
            "local.json",
            [".+.", "+++", "...", "...", "...", "..."],
        ),
        (
            "../../node_modules/cfg/local",
            "node_modules/cfg/local",
            "node_modules/cfg/local.json",
            [".+.", "+++", "...", "...", "...", "..."],
        ),
        (
            "../../local.json",
            "local.json",
            "local.json.json",
            ["...", "+++", "...", "...", "...", "..."],
        ),
    ] {
        for (one_entry, passes) in first.into_iter().zip(passes) {
            for (two_entry, may_pass) in second.into_iter().zip(passes.chars()) {
                rows.push(lookup(
                    value,
                    &[(one, one_entry), (two, two_entry)],
                    may_pass == '+',
                ));
            }
        }
    }
    for ending in [
        ".js", ".ts", ".d.ts", ".JSON", ".jsonc", ".d.json", ":x", "*", "%20", " ", "@1", "#x",
    ] {
        let name = format!("local{ending}");
        let json = format!("{name}.json");
        let has_json = ending.ends_with(".json");
        for (path, may_pass) in [(&name, true), (&json, !has_json)] {
            let entries = [(path.as_str(), Regular), ("local.json", Regular)];
            rows.push(lookup(&format!("../../{name}"), &entries, may_pass));
        }
    }
    let entries = [
        ("local.json", Regular),
        ("x/local.json", Regular),
        ("x\\local.json", Regular),
        ("packages/tsconfig.json", Regular),
        ("packages/shared.json", Regular),
    ];
    for (value, may_pass) in [
        ("../..//local", true),
        (".//../../local", true),
        ("../../x/../local.json", true),
        ("../../x\\local", false),
        ("..\\..\\local", false),
        ("..", false),
        (".", false),
        ("../", false),
        ("../../../local.json", false),
    ] {
        rows.push(lookup(value, &entries, may_pass));
    }
    rows
}

fn package_lookups() -> Vec<Lookup> {
    let mut rows = Vec::new();
    for value in [
        "cfg",
        "cfg.json",
        "cfg/local",
        "cfg/local.json",
        "cfg/local.js",
        "cfg/local.d.ts",
        "@s/cfg",
        "@s/cfg/local.json",
        "node_modules/cfg/local.json",
        "#cfg/local.json",
        "local.json",
        ".local/base.json",
        "cfg/../cfg/local.json",
        "~/local.json",
        "file:local.json",
        "",
    ] {
        let name = value.trim_end_matches(".json");
        let near = format!("packages/shared/{name}.json");
        let package = format!("node_modules/{name}.json");
        let entries = [
            (near.as_str(), Entry::Regular),
            (package.as_str(), Entry::Regular),
        ];
        rows.push(lookup(value, &entries, false));
    }
    rows
}

fn marker(path: &str) -> String {
    path.replace(['/', '.'], "-")
}

fn place(root: &Path, path: &str, entry: Entry) -> Fine {
    use std::os::unix::fs::symlink;
    let settings = |name: &str| {
        serde_json::json!({ "compilerOptions": { "types": [name], "strict": true, "checkJs": true } })
            .to_string()
    };
    let at = root.join(path);
    fs::create_dir_all(at.parent().ok_or("no parent")?)?;
    let name = marker(path);
    let store = root.join("store").join(&name);
    fs::create_dir_all(&store)?;
    fs::write(store.join("tsconfig.json"), settings("behind-a-link"))?;
    match entry {
        Entry::Absent => fs::remove_dir_all(store)?,
        Entry::Regular => fs::write(at, settings(&name))?,
        Entry::LinkToFile => symlink(store.join("tsconfig.json"), at)?,
        Entry::LinkToFolder => symlink(store, at)?,
        Entry::LinkToNothing => symlink("nowhere", at)?,
        Entry::Folder => {
            fs::create_dir(&at)?;
            fs::write(at.join("tsconfig.json"), settings("inside-a-folder"))?;
        }
    }
    Ok(())
}

#[test]
fn a_relative_base_names_the_file_that_the_pinned_compiler_reads_or_is_refused() -> Fine {
    compare_with_the_compiler("relative", &relative_lookups())
}

#[test]
fn a_package_base_is_refused_when_the_pinned_compiler_reads_a_file() -> Fine {
    compare_with_the_compiler("package", &package_lookups())
}

fn pinned_bun() -> Result<PathBuf, Box<dyn Error>> {
    let bun = ws::hard_eng(Path::new(ws::FIXTURE), &["tools", "path", "bun"])?;
    Ok(PathBuf::from(ws::text(&bun.stdout).trim()))
}

fn compiler_reads(
    bun: &Path,
    root: &Path,
    project: &str,
) -> Result<Option<String>, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(bun, root)
        .args(["check", "--no-script", "--no-pretty", "-p", project])
        .output()?;
    let said = ws::text(&out.stdout) + &ws::text(&out.stderr);
    Ok(said
        .split_once("type definition file for '")
        .and_then(|(_, rest)| rest.split_once('\''))
        .map(|(name, _)| name.to_owned()))
}

fn type_library(settings: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(settings).ok()?;
    value["compilerOptions"]["types"][0]
        .as_str()
        .map(str::to_owned)
}

#[test]
fn the_extends_key_is_read_as_the_pinned_compiler_reads_it_or_is_refused() -> Fine {
    let bun = pinned_bun()?;
    let root = scratch::scratch("lookup-keys")?;
    fs::create_dir_all(root.join("src"))?;
    fs::write(root.join("src/a.ts"), "export {};\n")?;
    place(&root, "one.json", Entry::Regular)?;
    place(&root, "two.json", Entry::Regular)?;
    for (body, may_pass) in [
        (r#"{"extends":"./one.json"}"#, true),
        (r#"{"extends":"./one.json","extends":"./two.json"}"#, false),
        (r#"{"ext\u0065nds":"./one.js\u006fn"}"#, true),
        (r#"{"EXTENDS":"./one.json","extends":"./two.json"}"#, true),
        (r#"{"Extends":"./one.json"}"#, true),
        ("\u{feff}{\"extends\":\"./one.json\", /* note */ }", true),
        (r#"{"extends":"./one.json","extends":null}"#, false),
        (r#"[{"extends":"./one.json"}]"#, false),
        (
            r#"{"extends":"./one.json"} {"extends":"./two.json"}"#,
            false,
        ),
    ] {
        fs::write(root.join("tsconfig.json"), body)?;
        let settings = hard_eng::tsc::settings(&root, "tsconfig.json");
        assert_eq!(settings.is_ok(), may_pass, "{body}: {settings:?}");
        if let Ok(settings) = settings {
            let read = compiler_reads(&bun, &root, "tsconfig.json")?;
            assert_eq!(type_library(&settings), read, "{body}");
        }
    }
    Ok(())
}

#[test]
fn a_referenced_settings_file_with_a_refused_base_prints_the_step_that_settles_it() -> Fine {
    for (case, base, step) in [
        ("package", r#""@fixture/cfg/tsconfig.json""#, RELATIVE),
        ("list", r#"["../../tsconfig.base.json"]"#, EXTENDS),
        ("missing", r#""../../absent.json""#, FILE),
    ] {
        let mut repo = ws::ready(&format!("owed-referenced-{case}"))?;
        let root = repo.root.clone();
        install_settings(&root, "node_modules/@fixture/cfg")?;
        let shared = root.join("packages/shared");
        let own = shared.join("tsconfig.own.json");
        let extend = |base: &str| {
            fs::write(
                &own,
                format!("{{ \"extends\": {base}, \"include\": [\"src\"] }}\n"),
            )
        };
        fs::write(
            shared.join("tsconfig.json"),
            "{ \"files\": [], \"references\": [{ \"path\": \"./tsconfig.own.json\" }] }\n",
        )?;
        extend(base)?;
        ws::git(&root, &["add", "--", "packages"])?;
        ws::git(&root, &["commit", "-qm", "settings"])?;
        repo.base = ws::git(&root, &["rev-parse", "HEAD"])?;
        change(&mut repo, "source")?;
        let out = repo.run("check")?;
        let said = ws::text(&out.stdout) + &ws::text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{case}: {said}");
        let line = said.lines().find(|line| line.contains("(js-types)"));
        assert!(
            line.is_some_and(|line| line.contains(step)),
            "{case}: {said}"
        );
        extend(r#""../../node_modules/@fixture/cfg/tsconfig.json""#)?;
        repo.run("check")?;
        assert_eq!(last(&repo.run("verify")?, 0, true), ALL, "{case}");
    }
    Ok(())
}

const POSITIONS: [&str; 5] = [
    "first",
    "referenced",
    "base-of-first",
    "base-of-referenced",
    "base-of-base",
];

struct Chain {
    repo: ws::Repo,
    file: String,
}

fn write_chain(position: &str, place: &str) -> Result<Chain, Box<dyn Error>> {
    let mut repo = ws::ready(&format!("owed-chain-{position}-{place}"))?;
    let root = repo.root.clone();
    let shared = "packages/shared";
    let file = match (position, place) {
        ("first", _) => format!("{shared}/tsconfig.json"),
        ("referenced", "installed") => format!("{shared}/node_modules/chain.json"),
        ("referenced", _) => format!("{shared}/{place}.json"),
        (_, "installed") => "node_modules/chain.json".into(),
        (_, "git") => ".git/chain.json".into(),
        _ => format!("{place}.json"),
    };
    let put = |path: &str, value: serde_json::Value| -> Fine {
        let target = root.join(path);
        fs::create_dir_all(target.parent().ok_or("no parent")?)?;
        Ok(fs::write(target, value.to_string() + "\n")?)
    };
    let up = format!("../../{file}");
    let own = serde_json::json!({ "files": [], "references": [{ "path": "./own.json" }] });
    match position {
        "first" => {}
        "referenced" => {
            let path = file.replace(shared, ".");
            put(
                "packages/shared/tsconfig.json",
                serde_json::json!({ "files": [], "references": [{ "path": path }] }),
            )?;
        }
        "base-of-first" => put(
            "packages/shared/tsconfig.json",
            serde_json::json!({ "extends": up, "include": ["src"] }),
        )?,
        "base-of-referenced" => {
            put("packages/shared/tsconfig.json", own)?;
            put(
                "packages/shared/own.json",
                serde_json::json!({ "extends": up, "include": ["src"] }),
            )?;
        }
        _ => {
            put("packages/shared/tsconfig.json", own)?;
            put(
                "packages/shared/own.json",
                serde_json::json!({ "extends": "./middle.json", "include": ["src"] }),
            )?;
            put(
                "packages/shared/middle.json",
                serde_json::json!({ "extends": up }),
            )?;
        }
    }
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("tsconfig.base.json"))?)?;
    if matches!(position, "first" | "referenced") {
        let sources = if place == "installed" {
            "../src"
        } else {
            "src"
        };
        value["include"] = serde_json::json!([sources]);
    }
    put(&file, value)?;
    if place == "ignored" {
        fs::write(root.join(".git/info/exclude"), format!("/{file}\n"))?;
        ws::git(&root, &["rm", "-q", "--cached", "--ignore-unmatch", &file])?;
    }
    ws::git(&root, &["add", "-A"])?;
    ws::git(&root, &["commit", "--allow-empty", "-qm", "chain"])?;
    repo.base = ws::git(&root, &["rev-parse", "HEAD"])?;
    change(&mut repo, "source")?;
    Ok(Chain { repo, file })
}

fn loosen(chain: &Chain) -> Fine {
    chain.repo.edit(&chain.file, |text| {
        text.replace("\"strict\":true", "\"strict\":false")
    })
}

#[test]
fn a_change_of_any_file_of_the_settings_chain_is_a_new_type_check() -> Fine {
    for position in POSITIONS {
        for place in ["tracked", "ignored", "installed"] {
            if (position, place) == ("first", "installed") {
                continue;
            }
            let chain = write_chain(position, place)?;
            let types = || -> Result<Record, Box<dyn Error>> {
                chain.repo.run("check")?;
                let record = chain.repo.records(&[jobs::TYPES])?[jobs::TYPES].clone();
                fs::remove_dir_all(&chain.repo.records)?;
                Ok(record)
            };
            assert_eq!(types()?.result, Outcome::Success, "{position} {place}");
            assert!(
                matches!(types()?.evidence, Evidence::StoreHit { .. }),
                "{position} {place}: no hit"
            );
            loosen(&chain)?;
            assert_eq!(types()?.result, Outcome::Failure, "{position} {place}");
        }
    }
    Ok(())
}

#[test]
fn a_settings_file_that_the_key_cannot_hold_is_refused_with_its_step() -> Fine {
    for position in ["base-of-first", "base-of-referenced", "base-of-base"] {
        let mut chain = write_chain(position, "git")?;
        for host in ["check", "verify", "check"] {
            let out = chain.repo.run(host)?;
            let said = ws::text(&out.stdout) + &ws::text(&out.stderr);
            assert!(!readiness(&said), "{position} {host}: {said}");
            if host == "check" {
                assert_eq!(out.status.code(), Some(1), "{position}: {said}");
                let line = said.lines().find(|line| line.contains("(js-types)"));
                assert!(
                    line.is_some_and(|line| line.contains(GIT_FOLDER)),
                    "{position}: {said}"
                );
            }
        }
        let root = &chain.repo.root;
        fs::rename(root.join(&chain.file), root.join("chain.json"))?;
        let from = if position == "base-of-base" {
            "middle"
        } else if position == "base-of-referenced" {
            "own"
        } else {
            "tsconfig"
        };
        chain
            .repo
            .edit(&format!("packages/shared/{from}.json"), |text| {
                text.replace("../../.git/chain.json", "../../chain.json")
            })?;
        chain.repo.run("check")?;
        assert_eq!(last(&chain.repo.run("verify")?, 0, true), ALL, "{position}");
        chain.file = "chain.json".into();
        loosen(&chain)?;
        let out = chain.repo.run("check")?;
        assert!(
            ws::text(&out.stderr).contains("strict is off"),
            "{position}"
        );
    }
    Ok(())
}

#[test]
fn no_position_of_the_settings_chain_reads_a_git_folder() -> Fine {
    let root = scratch::scratch("chain-git-folder")?;
    for file in [
        ".git/chain.json",
        ".GIT/chain.json",
        "packages/shared/.git/chain.json",
        "node_modules/cfg/.git/chain.json",
    ] {
        place(&root, file, Entry::Regular)?;
        let base = serde_json::json!({ "extends": format!("./{file}") }).to_string();
        fs::write(root.join("own.json"), base)?;
        for start in [file, "own.json"] {
            let why = hard_eng::tsc::settings(&root, start)
                .err()
                .ok_or_else(|| format!("{start} is accepted for {file}"))?;
            assert!(why.ends_with(GIT_FOLDER), "{start} {file}: {why}");
        }
    }
    Ok(())
}

#[test]
fn the_type_job_refuses_a_linked_and_an_unreadable_settings_file() -> Fine {
    let root = scratch::scratch("lookup-first-file")?;
    place(&root, "regular.json", Entry::Regular)?;
    place(&root, "linked.json", Entry::LinkToFile)?;
    place(&root, "closed.json", Entry::Regular)?;
    fs::set_permissions(root.join("closed.json"), fs::Permissions::from_mode(0o000))?;
    let settings = |file| hard_eng::tsc::settings(&root, file);
    assert!(settings("regular.json").is_ok());
    assert_eq!(
        settings("linked.json"),
        Err(format!("linked.json is not a regular project file. {FILE}"))
    );
    let why = settings("closed.json").err().unwrap_or_default();
    assert!(why.starts_with("closed.json cannot be read: "), "{why}");
    Ok(())
}

#[test]
fn a_refused_base_is_told_on_one_line_with_a_step_that_fits_its_cause() -> Fine {
    let root = scratch::scratch("lookup-refusal-words")?;
    fs::write(root.join(".git"), "gitdir: ../elsewhere\n")?;
    for (base, why) in [
        (
            r"./a\nb\r\u001bc.json",
            format!(
                "own.json extends ./a b  c.json: cannot resolve settings base ./a b  c.json: no such file. {FILE}"
            ),
        ),
        (
            "./",
            format!(
                "own.json extends ./: cannot resolve settings base ./: the project root is not a regular project file. {FILE}"
            ),
        ),
        (
            "./.git",
            format!("own.json extends .git, and the key does not read .git. {GIT_FOLDER}"),
        ),
    ] {
        fs::write(root.join("own.json"), format!(r#"{{"extends":"{base}"}}"#))?;
        assert_eq!(hard_eng::tsc::settings(&root, "own.json"), Err(why));
    }
    Ok(())
}

#[test]
fn a_git_folder_in_any_letter_case_has_one_answer_in_the_walk() -> Fine {
    let step = "Move the nested repository outside the project.";
    for folder in [".GIT", "packages/.Git", "node_modules/extra/.git"] {
        let repo = ws::ready("owed-git-letter-case")?;
        fs::create_dir_all(repo.root.join(folder))?;
        repo.append("packages/shared/src/money.ts", EDIT)?;
        let line = last(&repo.run("verify")?, 1, false);
        assert!(line.contains("Digest refused ("), "{folder}: {line}");
        assert!(line.ends_with(step), "{folder}: {line}");
    }
    Ok(())
}

fn compare_with_the_compiler(group: &str, rows: &[Lookup]) -> Fine {
    let project = "packages/shared/tsconfig.json";
    let mut wrong = Vec::new();
    let mut read = 0;
    let bun = pinned_bun()?;
    for (number, row) in rows.iter().enumerate() {
        let root = scratch::scratch(&format!("lookup-{group}-{number}"))?;
        fs::create_dir_all(root.join("packages/shared/src"))?;
        fs::write(root.join("packages/shared/src/a.ts"), "export {};\n")?;
        for (path, entry) in &row.entries {
            place(&root, path, *entry)?;
        }
        fs::write(
            root.join(project),
            serde_json::json!({ "extends": row.value, "include": ["src"] }).to_string(),
        )?;
        let compiler = compiler_reads(&bun, &root, project)?;
        read += usize::from(compiler.is_some());
        let found = hard_eng::tsc::settings(&root, project)
            .ok()
            .and_then(|text| type_library(&text));
        let right = if row.may_pass {
            found.is_some() && found == compiler
        } else {
            found.is_none()
        };
        if !right {
            wrong.push(format!(
                "{:?} {:?}: the resolver names {found:?}, the compiler reads {compiler:?}, may pass {}",
                row.value, row.entries, row.may_pass
            ));
        }
    }
    eprintln!("{} rows, the compiler reads a file in {read}", rows.len());
    assert!(
        wrong.is_empty(),
        "{} wrong\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    Ok(())
}

struct Shape {
    name: &'static str,
    value: &'static str,
    manifest: (&'static str, &'static str),
    strict: &'static str,
    loose: &'static str,
}

fn shapes() -> Vec<Shape> {
    let near = "packages/app-one/node_modules/cfg/package.json";
    let cfg = "node_modules/cfg/package.json";
    let inner = "packages/app-one/node_modules/cfg/node_modules/local.json";
    [
        (
            "m1a",
            "cfg",
            cfg,
            r#"{".":"./loose.json","./*":"./*.json"}"#,
            "node_modules/cfg.json",
            "node_modules/cfg/loose.json",
        ),
        (
            "m1b",
            "@s/cfg",
            "node_modules/@s/cfg/package.json",
            r#"{".":"./loose.json","./*":"./*.json"}"#,
            "node_modules/@s/cfg.json",
            "node_modules/@s/cfg/loose.json",
        ),
        (
            "m1c",
            "cfg",
            near,
            r#"{"./*":"./*.json"}"#,
            "packages/app-one/node_modules/cfg.json",
            "node_modules/cfg.json",
        ),
        (
            "m2a",
            "cfg/local.json",
            cfg,
            r#"{"./local.json":"./local*.json"}"#,
            "node_modules/cfg/local.json",
            "node_modules/cfg/local*.json",
        ),
        (
            "m2b",
            "cfg/local",
            cfg,
            r#"{"./local":"./local*.json"}"#,
            "node_modules/cfg/local.json",
            "node_modules/cfg/local*.json",
        ),
        (
            "m3",
            "cfg/local.json",
            near,
            r#"{"types":"./x.json","./local.json":"./local.json"}"#,
            "packages/app-one/node_modules/cfg/local.json",
            "node_modules/cfg/local.json",
        ),
        (
            "m4",
            "cfg/a*b*c.json",
            near,
            r#"{"./a*b*c.json":"./a*b*c.json"}"#,
            "packages/app-one/node_modules/cfg/a*b*c.json",
            "node_modules/cfg/a*b*c.json",
        ),
        (
            "m5a",
            "cfg/node_modules/local.json",
            near,
            r#"{"./*":"./*"}"#,
            inner,
            "node_modules/cfg/node_modules/local.json",
        ),
        (
            "m5b",
            "cfg/node_modules/local.json",
            near,
            r#"{"./node_modules/local.json":"./node_modules/local.json"}"#,
            inner,
            "node_modules/cfg/node_modules/local.json",
        ),
    ]
    .into_iter()
    .map(|(name, value, file, exports, strict, loose)| Shape {
        name,
        value,
        manifest: (file, exports),
        strict,
        loose,
    })
    .collect()
}

fn write_loose_code(repo: &mut ws::Repo) -> Fine {
    let root = &repo.root;
    let app = root.join("packages/app-one");
    ws::git(root, &["add", "-A"])?;
    ws::git(root, &["commit", "-qm", "settings"])?;
    repo.base = ws::git(root, &["rev-parse", "HEAD"])?;
    fs::write(
        app.join("src/loose.ts"),
        "export function loose(x) {\n  return x;\n}\n",
    )?;
    fs::write(
        app.join("src/loose.test.ts"),
        "import { expect, test } from \"bun:test\";\nimport { loose } from \"./loose\";\n\ntest(\"returns its input\", () => {\n  expect(loose(1)).toBe(1);\n});\n",
    )?;
    Ok(())
}

fn mapped_package(shape: &Shape) -> Fine {
    let name = shape.name;
    let mut repo = ws::ready(&format!("owed-mapped-{name}"))?;
    let root = repo.root.clone();
    let put = |path: &str, text: &str| -> Fine {
        let file = root.join(path);
        fs::create_dir_all(file.parent().ok_or("no parent")?)?;
        Ok(fs::write(file, text)?)
    };
    let project = "packages/app-one/tsconfig.json";
    let extend = |base: &str| {
        put(
            project,
            &format!("{{ \"extends\": \"{base}\", \"include\": [\"src\"] }}\n"),
        )
    };
    let (file, exports) = shape.manifest;
    put(file, &format!(r#"{{"name":"cfg","exports":{exports}}}"#))?;
    put(
        shape.strict,
        &fs::read_to_string(root.join("tsconfig.base.json"))?,
    )?;
    put(shape.loose, LOOSE)?;
    extend(shape.value)?;
    write_loose_code(&mut repo)?;
    let refused = format!(
        "Settings refused ({project} extends {value}: cannot resolve settings base {value}: a package path is not followed). {RELATIVE}",
        value = shape.value
    );
    for host in ["check", "verify", "check"] {
        let line = last(&repo.run(host)?, 1, false);
        assert!(line.ends_with(&refused), "{name} {host}: {line}");
        assert!(line.starts_with("0 passed here, "), "{name} {host}: {line}");
    }
    extend(&format!("../../{}", shape.strict))?;
    let out = repo.run("check")?;
    let text = ws::text(&out.stdout) + &ws::text(&out.stderr);
    assert!(text.contains("TS7006"), "{name}: {text}");
    assert_eq!(
        last(&repo.run("verify")?, 1, false),
        "10 passed here, 1 failed: js-types, 0 owed",
        "{name}"
    );
    Ok(())
}

#[test]
fn a_package_with_a_map_is_refused_and_a_relative_path_reports_the_type_error() -> Fine {
    let mut wrong = Vec::new();
    for group in shapes().chunks(3) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = group
                .iter()
                .map(|shape| {
                    (
                        shape.name,
                        scope.spawn(|| mapped_package(shape).map_err(|error| error.to_string())),
                    )
                })
                .collect();
            for (name, run) in runs {
                match run.join() {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => wrong.push(format!("{name}: {error}")),
                    Err(_) => wrong.push(format!("{name}: a wrong line, printed above")),
                }
            }
        });
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn the_pinned_bun_reads_every_linked_setting_that_ends_in_a_file() -> Fine {
    use std::os::unix::fs::symlink;
    let bun = ws::hard_eng(Path::new(ws::FIXTURE), &["tools", "path", "bun"])?;
    let bun = ws::text(&bun.stdout);
    let mapped = r##"{"compilerOptions":{"paths":{"#probe":["./linked.ts"]}}}"##;
    let import = r##"(await import("#" + "probe").catch(() => ({}))).value"##;
    for (name, body, read) in [
        (
            "package.json",
            r##"{"imports":{"#probe":"./linked.ts"}}"##,
            import,
        ),
        ("tsconfig.json", mapped, import),
        ("jsconfig.json", mapped, import),
        (
            "bunfig.toml",
            "[test]\npreload = [\"./set.ts\"]\n",
            "(globalThis as any).probe",
        ),
        (".env", "PROBE=linked\n", "process.env.PROBE"),
    ] {
        for (kind, reads) in [
            ("file", true),
            ("folder", true),
            ("outside", true),
            ("nothing", false),
            ("directory", false),
        ] {
            let root = scratch::scratch(&format!("bun-{name}-{kind}"))?;
            let (store, start) = (root.join("store"), root.join("start"));
            let real = if kind == "folder" { &store } else { &start };
            fs::create_dir(&store)?;
            if kind == "folder" {
                symlink("store", &start)?;
            } else {
                fs::create_dir(&start)?;
                symlink(
                    match kind {
                        "file" => format!("../store/{name}"),
                        "outside" => "../../outside-setting".into(),
                        "nothing" => "../absent".into(),
                        _ => "../store".into(),
                    },
                    start.join(name),
                )?;
            }
            fs::write(store.join(name), body)?;
            if kind == "outside" {
                fs::write(root.with_file_name("outside-setting"), body)?;
            }
            fs::write(real.join("linked.ts"), "export const value = \"linked\";\n")?;
            fs::write(
                real.join("set.ts"),
                "(globalThis as any).probe = \"linked\";\n",
            )?;
            fs::write(
                real.join("a.test.ts"),
                format!(
                    "import {{ test }} from \"bun:test\";\ntest(\"x\", async () => {{ console.log(\"SAW\", {read}); }});\n"
                ),
            )?;
            let out = hard_eng::work::tool_command(Path::new(bun.trim()), &start)
                .args(["test", "--no-install"])
                .output()?;
            let said = ws::text(&out.stdout) + &ws::text(&out.stderr);
            assert!(said.contains("SAW "), "{name} {kind}: {said}");
            assert_eq!(said.contains("SAW linked"), reads, "{name} {kind}: {said}");
        }
    }
    Ok(())
}

#[test]
fn a_refused_digest_also_blocks_runs_without_tests_or_lintable_files() -> Fine {
    for kind in ["no-tests", "notes"] {
        let mut repo = ws::ready(&format!("owed-refused-{kind}"))?;
        change(&mut repo, kind)?;
        repo.records = repo.root.join("node_modules/records");
        let check = last(&repo.run("check")?, 1, false);
        assert!(check.contains("(digest-refused)"), "{check}");
        assert!(!check.contains("run hard-eng"), "{check}");
        assert_eq!(last(&repo.run("verify")?, 1, false), check);
    }
    Ok(())
}

#[test]
fn moving_ignored_records_outside_restores_the_commands_in_both_orders() -> Fine {
    for host in ["check", "verify"] {
        let repo = ws::ready(&format!("owed-inside-{host}"))?;
        repo.append(MONEY, EDIT)?;
        fs::write(repo.root.join(".git/info/exclude"), "/rec/\n")?;
        let run = |name: &str, dir: &str| {
            ws::hard_eng(&repo.root, &[name, "--base", &repo.base, "--records", dir])
        };
        let line = last(&run(host, "rec")?, 1, false);
        assert!(
            line.contains("Move the store and records folders outside the project."),
            "{line}"
        );
        assert!(!line.contains("run hard-eng"), "{line}");
        for other in ["check", "verify"] {
            assert_eq!(last(&run(other, "rec")?, 1, false), line);
        }
        fs::rename(repo.root.join("rec"), &repo.records)?;
        assert!(run("check", "../records")?.status.success());
        assert_eq!(last(&run("verify", "../records")?, 0, true), ALL);
    }
    Ok(())
}

#[test]
fn check_recovers_the_plan_if_its_first_tree_hash_fails() -> Fine {
    let repo = ws::ready("owed-first-hash")?;
    repo.append(MONEY, EDIT)?;
    let path = git_probe(&repo, "exit 1")?;
    fs::write(repo.root.with_file_name("bin").join("git.add"), "")?;
    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    assert!(ws::text(&out.stderr).contains("git add failed"));
    assert!(!repo.records.exists());
    stopped(&repo, &out, &RUN);
    Ok(())
}

#[test]
fn a_stop_keeps_a_failure_even_when_the_next_hash_fails() -> Fine {
    for (host, failed, count) in [
        ("check", jobs::FORMAT, 10),
        ("verify", jobs::TEST, 8),
        ("verify", jobs::COVERED, 10),
    ] {
        let repo = ws::ready(&format!("owed-stop-{failed}"))?;
        match failed {
            jobs::FORMAT => repo.append(MONEY, "\nexport const unformatted=1;\n")?,
            jobs::TEST => break_test(&repo)?,
            _ => repo.append(
                MONEY,
                "\nexport function uncalled(): number {\n  return 1;\n}\n",
            )?,
        }
        let path = git_probe(&repo, "exit 1")?;
        let out = repo.run_with_env(host, &[("PATH", &path)])?;
        assert!(ws::text(&out.stderr).contains("git add failed"));
        let line = last(&out, 1, false);
        assert!(
            line.starts_with(&format!(
                "0 passed here, 1 failed: {failed}, {count} owed: "
            )),
            "{line}"
        );
        assert_eq!(line.matches("(run-stopped)").count(), count);
    }
    Ok(())
}

#[test]
fn verify_cannot_claim_success_if_the_final_hash_fails() -> Fine {
    let repo = ws::ready("owed-final-hash")?;
    repo.append(MONEY, EDIT)?;
    let path = git_probe(&repo, &format!("echo >> {MONEY}; exit 1"))?;
    let out = repo.run_with_env("verify", &[("PATH", &path)])?;
    assert!(ws::text(&out.stderr).contains("git add failed"));
    stopped(&repo, &out, &RUN);
    Ok(())
}

#[test]
fn both_hosts_recognize_a_relative_records_folder_outside_the_project() -> Fine {
    let repo = ws::ready("owed-relative")?;
    repo.append(MONEY, EDIT)?;
    let run = |host: &str| {
        ws::hard_eng(
            &repo.root,
            &[host, "--base", &repo.base, "--records", "../records"],
        )
    };
    assert!(last(&run("check")?, 0, false).contains("js-test (no-key)"));
    assert_eq!(last(&run("verify")?, 0, true), ALL);
    Ok(())
}
