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
use std::path::Path;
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
const CHECK: &str = "hard-eng check --base def456";
const VERIFY: &str = "hard-eng verify --base def456";

type Records = BTreeMap<String, Result<Record, String>>;

fn expected(names: &[&str]) -> Vec<Expected> {
    names
        .iter()
        .map(|name| Expected {
            workflow: jobs::WORKFLOW.into(),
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
    let debts = "2 owed: js-test (no-record) run hard-eng verify --base def456, changed-lines-covered (needs-job js-test) run hard-eng verify --base def456";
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
            "4 passed here, 0 failed, 2 owed: js-format (no-key) run {CHECK}, js-lint (no-key) run {CHECK}"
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
    assert_eq!(incomplete(&lines).matches(quoted).count(), 2);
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
                "." | jobs::WORKFLOW | jobs::CHECK_HOST | jobs::VERIFY_HOST
            )
        })
        .collect();
    let rules = [
        (jobs::FORMAT, None),
        (jobs::LINT, None),
        (jobs::SWITCH_OFFS, None),
        (jobs::TYPES, None),
        (jobs::TEST, None),
        (jobs::COVERED, Some(jobs::TEST)),
        (jobs::ANALYZE, None),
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
    let output = Command::new(env!("CARGO_BIN_EXE_hard-eng")).output()?;
    assert_eq!(output.status.code(), Some(2));
    let usage = String::from_utf8(output.stderr)?;
    let forms = usage
        .strip_prefix("usage: hard-eng ")
        .ok_or("missing usage")?;
    for (jobs, host) in [
        (
            &[
                jobs::FORMAT,
                jobs::LINT,
                jobs::SWITCH_OFFS,
                jobs::TYPES,
                jobs::ANALYZE,
            ][..],
            "check",
        ),
        (&[jobs::TEST, jobs::COVERED][..], "verify"),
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
const ALL: &str = "6 passed here, 0 failed, 0 owed";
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
        "4 passed here, 0 failed, 2 owed: js-test (no-key) run {run}, changed-lines-covered (needs-job js-test) run {run}"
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
        if value.is_none() {
            command.env_remove(name);
        }
    }
    Ok(command
        .current_dir(cwd)
        .env("PATH", format!("{}:{path}", hard_eng::git::path_text(bin)?))
        .env("XDG_DATA_HOME", &repo.xdg)
        .args(["-c", line])
        .output()?)
}

#[test]
fn check_prints_both_verify_commands_and_each_works_verbatim() -> Fine {
    let repo = ws::ready("owed-commands")?;
    repo.append(MONEY, EDIT)?;
    let top = repo.root.parent().ok_or("missing parent")?;
    ws::link_tree(
        &hard_eng::tools::data_dir_from_env()?.join("tools/bun"),
        &repo.xdg.join("hard-eng/tools/bun"),
    )?;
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
        assert_eq!(last(&run(replay)?, 0, true), ALL);
    }
    Ok(())
}

#[test]
fn check_then_verify_counts_all_six_and_can_say_pass() -> Fine {
    let repo = ws::ready("owed-six")?;
    repo.append(MONEY, EDIT)?;
    assert!(repo.run("check")?.status.success());
    let out = repo.run("verify")?;
    assert_eq!(last(&out, 0, true), ALL);
    assert!(ws::text(&out.stdout).starts_with("hard-eng verify: pass"));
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
    let jobs = JOBS[..4]
        .iter()
        .map(|job| format!("{job} (no-record) run {command}"))
        .collect::<Vec<_>>();
    assert_eq!(
        debt,
        format!("2 passed here, 0 failed, 4 owed: {}", jobs.join(", "))
    );
    for printed in debt.split(" run ").skip(1) {
        let replay = printed.split(", ").next().ok_or("no command")?;
        let out = shell(&repo, &repo.root, &path, replay)?;
        assert!(last(&out, 0, false).starts_with("4 passed here, 0 failed, 2 owed: js-test "));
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
    assert!(line.contains(", 1 failed: js-test, 4 owed:"), "{line}");
    assert!(
        line.contains("js-lint (no-record) run hard-eng check "),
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
            line.contains("changed-lines-covered (needs-job js-test) run hard-eng verify "),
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
    let records = repo.records(&JOBS)?;
    for (job, why) in [
        (jobs::FORMAT, "other-tree"),
        (jobs::LINT, "other-base"),
        (jobs::TYPES, "other-inputs"),
        (jobs::SWITCH_OFFS, "unreadable"),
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
                "5 passed here, 0 failed, 1 owed: {job} ({why}) run hard-eng check "
            )),
            "{line}"
        );
        fs::write(path, fresh)?;
    }
    fs::write(repo.root.join("node_modules/extra"), "different input")?;
    let line = last(&repo.run("verify")?, 0, false);
    assert_eq!(
        line.matches("(other-inputs) run hard-eng check ").count(),
        4,
        "{line}"
    );
    Ok(())
}

fn executable(path: &Path, body: &str) -> Fine {
    fs::write(path, format!("#!/bin/sh\n{body}\n"))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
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
  *" ls-tree "*) if test -e "$0.settings"; then cp "$0.settings" bunfig.toml; fi ;;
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
        assert_eq!(calls.lines().count(), 12, "{calls}");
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
        line.starts_with("0 passed here, 0 failed, 6 owed: "),
        "{line}"
    );
    assert_eq!(line.matches(" run hard-eng ").count(), 6);
    assert_eq!(line.matches("(run-stopped)").count(), 6);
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
    ws::git(&repo.root, &["add", "pubspec.yaml"])?;
    ws::git(&repo.root, &["commit", "-qm", "app"])?;
    repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::write(repo.root.join("main.dart"), "void main() {}\n")?;
    let run = || repo.run_with_env("check", &[("PATH", &path)]);
    executable(&dart, r#"echo '{"version":1,"diagnostics":[]}'"#)?;
    assert_eq!(last(&run()?, 0, true), "1 passed here, 0 failed, 0 owed");
    let records = repo.records(&[jobs::ANALYZE])?;
    let record = repo
        .records
        .join(&records[jobs::ANALYZE].subject.tree)
        .join("dart-analyze.json");
    fs::remove_file(&record)?;
    fs::create_dir(&record)?;
    let out = run()?;
    assert!(ws::text(&out.stderr).contains("a file operation failed"));
    stopped(&repo, &out, &[jobs::ANALYZE]);
    executable(&dart, "echo invalid")?;
    let out = run()?;
    assert!(ws::text(&out.stderr).contains("a file operation failed"));
    assert_eq!(
        last(&out, 1, false),
        "0 passed here, 1 failed: dart-analyze, 0 owed"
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
    assert_eq!(
        last(&out, 1, false),
        "0 passed here, 1 failed: dart-analyze, 0 owed"
    );
    executable(
        &dart,
        r#"echo >> main.dart
echo '{"version":1,"diagnostics":[]}'"#,
    )?;
    let moved = last(&run()?, 1, false);
    assert!(
        moved.starts_with(
            "0 passed here, 0 failed, 1 owed: dart-analyze (run-stopped) run hard-eng check "
        ),
        "{moved}"
    );
    executable(&dart, "echo invalid")?;
    let (_, replay) = moved.split_once(" run ").ok_or("no analyzer command")?;
    assert_eq!(
        last(&shell(&repo, &repo.root, &path, replay)?, 1, false),
        "0 passed here, 1 failed: dart-analyze, 0 owed"
    );
    fs::remove_file(repo.root.join("main.dart"))?;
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
            repo.root.join("packages/shared/README.md"),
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
        ("both", 6),
        ("source", 6),
        ("test", 5),
        ("no-tests", 5),
        ("notes", 3),
        ("settings", 3),
    ] {
        for host in ["check", "verify"] {
            let mut repo = ws::ready(&format!("owed-{kind}-{host}"))?;
            change(&mut repo, kind)?;
            ws::link_tree(
                &hard_eng::tools::data_dir_from_env()?.join("tools/bun"),
                &repo.xdg.join("hard-eng/tools/bun"),
            )?;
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
                let mut next = BTreeSet::new();
                for entry in owed.split(", ") {
                    let (debt, command) = entry.split_once(" run ").ok_or("missing command")?;
                    assert!(
                        seen.insert(debt.to_owned()),
                        "{kind} {host} repeated {debt}: {line}"
                    );
                    next.insert(command);
                }
                assert_eq!(next.len(), 1, "{kind} {host}: {line}");
                run = next.first().ok_or("no next command")?.to_string();
                assert!(commands.insert(run.clone()), "{kind} {host} repeated {run}");
            }
        }
    }
    Ok(())
}

fn stopped(repo: &ws::Repo, out: &std::process::Output, missing: &[&str]) {
    let commands = missing
        .iter()
        .map(|name| {
            let host = jobs::host_job(name).unwrap_or_default();
            format!(
                "{name} (run-stopped) run hard-eng {host} --base {} --records {}",
                repo.base,
                hard_eng::git::shell_word(&repo.records)
            )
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
    stopped(&repo, &out, &JOBS);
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
    stopped(&repo, &out, &JOBS);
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
        stopped(&repo, &out, &JOBS);
    }
    Ok(())
}

#[test]
fn a_missing_sdk_owes_the_analyzer() -> Fine {
    let mut repo = ws::repo("owed-sdk", false)?;
    repo.root = repo.root.join("app");
    fs::create_dir(&repo.root)?;
    fs::write(repo.root.join("pubspec.yaml"), "name: app\n")?;
    let out = repo.run_with_env("check", &[("PATH", "/usr/bin:/bin")])?;
    assert!(ws::text(&out.stderr).contains("Dart SDK unavailable"));
    stopped(&repo, &out, &[jobs::ANALYZE]);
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
    stopped(&repo, &out, &JOBS);
    Ok(())
}

fn refused_input(repo: &mut ws::Repo, case: &str) -> Fine {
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
    let config = shared.join("jsconfig.json");
    match case {
        "records" => repo.records = extra,
        "package.json" | "jsconfig.json" | "tsconfig.json" => {
            fs::write(root.with_file_name(case), "{}")?
        }
        "node_modules" => fs::create_dir(root.with_file_name(case))?,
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
        "package" | "extension" => {
            let target = if case == "package" {
                let dir = root.join("node_modules/@fixture/cfg");
                fs::create_dir_all(&dir)?;
                fs::write(dir.join("package.json"), r#"{"name":"@fixture/cfg"}"#)?;
                fs::copy(root.join("tsconfig.base.json"), dir.join("tsconfig.json"))?;
                "@fixture/cfg/tsconfig.json"
            } else {
                "../../tsconfig.base"
            };
            repo.edit("packages/shared/tsconfig.json", |s| {
                s.replace("../../tsconfig.base.json", target)
            })?;
        }
        "link" => symlink("tsconfig.json", config)?,
        "missing" => fs::write(config, r#"{"extends":"./absent.json"}"#)?,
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
        "text" | "toml" => {}
        _ => return Err("unknown refusal".into()),
    }
    ws::git(root, &["add", "--", "packages", "bunfig.toml"])?;
    ws::git(root, &["commit", "--allow-empty", "-qm", "settings"])?;
    repo.base = ws::git(root, &["rev-parse", "HEAD"])?;
    change(repo, if case == "no-tests" { case } else { "source" })
}

#[test]
fn a_refused_digest_names_the_repair_until_the_cause_is_removed() -> Fine {
    use hard_eng::key::{self, Inputs, Start};
    use std::os::unix::ffi::OsStrExt;
    let link = "Fix the link so it resolves to a project file or folder outside .git.";
    let file = "Use a regular project file with no links in its path.";
    let unsupported = "The key does not read this setting yet. The jobs stay owed until it does.";
    let extends = "Set extends to a path or a list of paths.";
    let read = "Fix the input error and make the project files readable before retrying.";
    let above = "Move the project out from under that Bun input.";
    for (case, repair) in [
        (
            "preload",
            "Use a plain ./ path to a project file for the preload.",
        ),
        ("graph", "Fix the workspace package names and dependencies."),
        ("text", "Save the settings file as UTF-8 text."),
        ("toml", "Fix the TOML in the Bun settings file."),
        ("sibling-dangling", link),
        ("sibling-outside", link),
        ("no-tests", file),
        ("env", file),
        ("extension", unsupported),
        ("package", unsupported),
        ("package-env", file),
        ("link", file),
        ("missing", file),
        ("json", "Fix the JSON in the settings file."),
        ("entry", extends),
        ("value", extends),
        ("chain", "Reduce the settings chain to at most 64 files."),
        (
            "records",
            "Move the store and records folders outside the project.",
        ),
        ("package.json", above),
        ("tsconfig.json", above),
        ("jsconfig.json", above),
        ("node_modules", above),
        ("nested", "Move the nested repository outside the project."),
        ("dangling", link),
        ("outside", link),
        ("name", "Use UTF-8 names for project files and links."),
        ("fifo", "Move special files outside the project."),
        ("unreadable", read),
        ("folder", read),
    ] {
        let mut repo = ws::ready(&format!("owed-refused-{case}"))?;
        let records = repo.records.clone();
        refused_input(&mut repo, case)?;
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
        let empty = BTreeSet::new();
        let inputs = Inputs {
            root: &repo.root,
            base: &repo.base,
            bun: "",
            flags: &[],
            packages: &BTreeSet::from(["packages/shared".into()]),
            starts: ["", "packages/shared"]
                .map(|folder| Start {
                    folder,
                    paths: &[],
                    expected: &empty,
                })
                .into(),
            left_out: std::slice::from_ref(&repo.records),
        };
        let why = key::snapshot(&inputs, None)
            .err()
            .ok_or_else(|| format!("no refusal for {case}"))?
            .0;
        let names: Vec<_> = JOBS
            .into_iter()
            .filter(|name| case != "no-tests" || *name != jobs::TEST)
            .collect();
        let jobs: Vec<_> = names
            .iter()
            .map(|name| format!("{name} (digest-refused)"))
            .collect();
        let wanted = format!(
            "0 passed here, 0 failed, {} owed: {}. Digest refused ({why}). {repair}",
            names.len(),
            jobs.join(", ")
        );
        let failed = format!(
            "0 passed here, 2 failed: js-test, changed-lines-covered, 4 owed: {}. Digest refused ({why}). {repair}",
            jobs[..4].join(", ")
        );
        for order in [["check", "verify"], ["verify", "check"]] {
            for host in order.repeat(3) {
                let out = if let Some((path, original)) = &probe {
                    fs::write(&bunfig, original)?;
                    repo.run_with_env(host, &[("PATH", path)])?
                } else {
                    repo.run(host)?
                };
                if probe.is_some() && host == "verify" {
                    assert_eq!(last(&out, 1, false), failed, "{case} {host}");
                } else {
                    assert_eq!(last(&out, 0, false), wanted, "{case} {host}");
                }
                for stream in [&out.stdout, &out.stderr] {
                    assert!(!ws::text(stream).contains("run hard-eng"));
                }
            }
        }
        eprintln!("{case}: {wanted}");
        if probe.is_some() {
            eprintln!("{case} verify: {failed}");
        }
        let extra = repo.root.join("node_modules/extra");
        match case {
            "records" => {
                repo.records = records;
                fs::remove_dir_all(extra)?;
            }
            "package.json" | "jsconfig.json" | "tsconfig.json" => {
                fs::remove_file(repo.root.with_file_name(case))?
            }
            "node_modules" => fs::remove_dir(repo.root.with_file_name(case))?,
            "sibling-dangling" | "sibling-outside" => {
                fs::remove_file(repo.root.with_file_name("alias"))?
            }
            "nested" => fs::remove_dir_all(extra)?,
            "name" => fs::remove_file(
                repo.root
                    .join("node_modules")
                    .join(std::ffi::OsStr::from_bytes(b"\xff")),
            )?,
            "dangling" | "outside" | "fifo" | "unreadable" => fs::remove_file(extra)?,
            "folder" => fs::remove_dir(extra)?,
            "text" | "toml" => fs::write(bunfig, probe.ok_or("missing settings")?.1)?,
            _ => {
                let commit = if case == "no-tests" { "HEAD^" } else { "HEAD" };
                ws::git(&repo.root, &["revert", "--no-edit", commit])?;
                repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
            }
        }
        assert!(repo.run("check")?.status.success());
        assert_eq!(
            last(&repo.run("verify")?, 0, true),
            format!("{} passed here, 0 failed, 0 owed", names.len()),
            "{case}"
        );
    }
    Ok(())
}

#[test]
fn a_refused_digest_also_blocks_runs_without_tests_or_lintable_files() -> Fine {
    for kind in ["no-tests", "notes"] {
        let mut repo = ws::ready(&format!("owed-refused-{kind}"))?;
        change(&mut repo, kind)?;
        repo.records = repo.root.join("node_modules/records");
        let check = last(&repo.run("check")?, 0, false);
        assert!(check.contains("(digest-refused)"), "{check}");
        assert!(!check.contains("run hard-eng"), "{check}");
        assert_eq!(last(&repo.run("verify")?, 0, false), check);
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
        let line = last(&run(host, "rec")?, 0, false);
        assert!(
            line.contains("Move the store and records folders outside the project."),
            "{line}"
        );
        assert!(!line.contains("run hard-eng"), "{line}");
        for other in ["check", "verify"] {
            assert_eq!(last(&run(other, "rec")?, 0, false), line);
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
    stopped(&repo, &out, &JOBS);
    Ok(())
}

#[test]
fn a_stop_keeps_a_failure_even_when_the_next_hash_fails() -> Fine {
    for (host, failed, count) in [
        ("check", jobs::FORMAT, 5),
        ("verify", jobs::TEST, 4),
        ("verify", jobs::COVERED, 5),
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
        assert_eq!(line.matches("(run-stopped) run hard-eng ").count(), count);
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
    stopped(&repo, &out, &JOBS);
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
