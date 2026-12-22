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
        &ws::command::bun_dir()?,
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
                &ws::command::bun_dir()?,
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
        "package" => {
            install_settings(root, "node_modules/@fixture/cfg")?;
            extend(repo, "@fixture/cfg/tsconfig.json")?;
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
        "second" => fs::write(config, r#"{"extends":["./tsconfig.json","./absent.json"]}"#)?,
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
const EXTENDS: &str = "Set extends to a path or a list of paths.";

#[test]
fn a_refused_setting_names_the_repair_until_the_cause_is_removed() -> Fine {
    refusals(
        "Settings",
        &[
            (
                "preload",
                "Use a plain ./ path to a project file for the preload.",
            ),
            ("graph", "Fix the workspace package names and dependencies."),
            ("text", "Save the settings file as UTF-8 text."),
            ("toml", "Fix the TOML in the Bun settings file."),
            ("env-folder", FILE),
            ("no-tests-folder", FILE),
            (
                "source",
                "Add a test file to the package of the changed source file.",
            ),
            ("linked-source", FILE),
        ],
    )
}

#[test]
fn a_refused_extends_names_the_repair_until_the_cause_is_removed() -> Fine {
    refusals(
        "Settings",
        &[
            ("link", FILE),
            ("linked-package", FILE),
            ("missing", FILE),
            ("second", FILE),
            ("absolute", FILE),
            ("leaves", FILE),
            ("newline", FILE),
            ("return", FILE),
            ("json", "Fix the JSON in the settings file."),
            ("entry", EXTENDS),
            ("value", EXTENDS),
            ("chain", "Reduce the settings chain to at most 64 files."),
        ],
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
        starts: ["", "packages/shared"]
            .map(|folder| Start {
                folder,
                paths: &[],
                expected: &empty,
            })
            .into(),
        left_out: std::slice::from_ref(&repo.records),
    };
    hard_eng::key::snapshot(&inputs, None)
}

fn refusals(part: &str, cases: &[(&str, &str)]) -> Fine {
    use std::os::unix::ffi::OsStrExt;
    for &(case, repair) in cases {
        let mut repo = ws::ready(&format!("owed-refused-{case}"))?;
        let records = repo.records.clone();
        settings_input(&mut repo, case)?;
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
            Ok(_) if case == "linked-source" => "packages/shared/src/tag.ts is a link, or lies behind a link, or is not a regular file".into(),
            Ok(_) => return Err(format!("no refusal for {case}").into()),
            Err(cause) => cause.0.replace(['\r', '\n'], " "),
        };
        let jobs: Vec<_> = JOBS
            .iter()
            .filter(|name| case != "no-tests-folder" || **name != jobs::TEST)
            .map(|name| format!("{name} (digest-refused)"))
            .collect();
        let wanted = format!(
            "0 passed here, 0 failed, {} owed: {}. {part} refused ({why}). {repair}",
            jobs.len(),
            jobs.join(", ")
        );
        let linked = |failing: &str| {
            let owed = jobs.iter().filter(|job| !job.starts_with(failing));
            let owed = owed.cloned().collect::<Vec<_>>().join(", ");
            format!(
                "0 passed here, 1 failed: {failing}, 5 owed: {owed}. {part} refused ({why}). {repair}"
            )
        };
        let failed = format!(
            "0 passed here, 2 failed: js-test, changed-lines-covered, 4 owed: {}. {part} refused ({why}). {repair}",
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
                } else if case == "linked-source" {
                    let failing = if host == "check" {
                        jobs::SWITCH_OFFS
                    } else {
                        jobs::COVERED
                    };
                    assert_eq!(last(&out, 1, false), linked(failing), "{case} {host}");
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
            "source" => {
                let file = "packages/consumer/src/summary.test.ts";
                let test = ws::git(&repo.root, &["show", &format!("HEAD^:{file}")])?;
                fs::write(repo.root.join(file), test + "\n")?;
            }
            "linked-source" => {
                let source = repo.root.join("packages/shared/src/tag.ts");
                let text = fs::read(&source)?;
                fs::remove_file(&source)?;
                fs::write(source, text)?;
            }
            _ => {
                let commit = if case == "no-tests-folder" {
                    "HEAD^"
                } else {
                    "HEAD"
                };
                ws::git(&repo.root, &["revert", "--no-edit", commit])?;
                repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
            }
        }
        assert!(repo.run("check")?.status.success());
        assert_eq!(
            last(&repo.run("verify")?, 0, true),
            format!("{} passed here, 0 failed, 0 owed", jobs.len()),
            "{case}"
        );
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
            let mut tools = vec![jobs::FORMAT, jobs::LINT, jobs::TYPES, jobs::TEST];
            if case == "no-tests" {
                tools.pop();
            }
            let total = tools.len() + 2;
            let mut line = String::new();
            for host in order.repeat(3) {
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
    settles(&["extension", "package", "linked-jsconfig"])
}

#[test]
fn a_linked_tsconfig_fails_only_the_type_job() -> Fine {
    let mut repo = ws::ready("owed-linked-tsconfig")?;
    settings_input(&mut repo, "linked-tsconfig")?;
    repo.run("check")?;
    assert_eq!(
        last(&repo.run("verify")?, 0, false),
        "5 passed here, 1 failed: js-types, 0 owed"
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

const PACKAGE_SETTINGS: &str = "node_modules/@fixture/cfg/tsconfig.json";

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
            Outcome::Success,
            Key::Reads(PACKAGE_SETTINGS),
        ),
        form(
            "package-path",
            |_, _| json!("@fixture/cfg/tsconfig"),
            Outcome::Success,
            Key::Reads(PACKAGE_SETTINGS),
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
            Key::Reads(PACKAGE_SETTINGS),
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
        assert!(
            form.types != Outcome::Success || matches!(form.key, Key::Reads(_)),
            "{name}: the type job passes and the key refuses"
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
                let cause = snapshot(&repo)
                    .err()
                    .ok_or_else(|| format!("{place} {name}: accepted"))?
                    .0;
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
        line.starts_with("4 passed here, 0 failed, 2 owed: "),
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
    name: String,
    value: &'static str,
    entries: Vec<(&'static str, Entry)>,
    manifest: Option<(&'static str, &'static str)>,
    reads: Option<&'static str>,
}

const PLAIN: &str = "node_modules/cfg/local";
const JSON: &str = "node_modules/cfg/local.json";
const FAR: &str = "node_modules/cfg/local.json";
const NEAR: &str = "packages/shared/node_modules/cfg/local.json";

fn first_existing(entries: &[(&'static str, Entry)]) -> Option<&'static str> {
    entries
        .iter()
        .find(|(_, entry)| *entry != Entry::Absent)
        .filter(|(_, entry)| *entry == Entry::Regular)
        .map(|(path, _)| *path)
}

fn lookups() -> Vec<Lookup> {
    use Entry::{Absent, Folder, LinkToFile, LinkToFolder, LinkToNothing, Regular};
    let mut rows = Vec::new();
    let states = [
        Absent,
        Regular,
        LinkToFile,
        LinkToFolder,
        LinkToNothing,
        Folder,
    ];
    for first in states {
        for second in [Absent, Regular, LinkToFile] {
            for (value, one, two) in [
                ("../../local", "local", "local.json"),
                ("cfg/local.json", JSON, "node_modules/cfg/local.json.json"),
            ] {
                let entries = vec![(one, first), (two, second)];
                rows.push(Lookup {
                    name: format!("{value} {first:?} {second:?}"),
                    value,
                    reads: first_existing(&entries),
                    entries,
                    manifest: None,
                });
            }
            rows.push(Lookup {
                name: format!("cfg/local {first:?} {second:?}"),
                value: "cfg/local",
                entries: vec![(JSON, first), (PLAIN, second)],
                manifest: None,
                reads: (first == Regular).then_some(JSON),
            });
        }
        let entries = vec![("local.json", first), ("local.json.json", Regular)];
        rows.push(Lookup {
            name: format!("../../local.json {first:?}"),
            value: "../../local.json",
            reads: (first == Regular).then_some("local.json"),
            entries,
            manifest: None,
        });
        let entries = vec![(NEAR, first), (FAR, Regular)];
        rows.push(Lookup {
            name: format!("two levels {first:?}"),
            value: "cfg/local",
            reads: first_existing(&entries),
            entries,
            manifest: None,
        });
    }
    let own = "packages/shared/package.json";
    let cfg = "node_modules/cfg/package.json";
    for (value, file, manifest, reads) in [
        ("cfg/local.json", cfg, r#"{"main":"./other.json"}"#, true),
        ("cfg/local.json", cfg, r#"{"exports":null}"#, true),
        ("cfg/local.json", cfg, r#"{"exports":{"./*":"./*"}}"#, true),
        (
            "cfg/local.json",
            cfg,
            r#"{"exports":{"./*.json":"./*.json"}}"#,
            true,
        ),
        (
            "cfg/local.json",
            cfg,
            r#"{"exports":{"./local.json":"./local.json"}}"#,
            true,
        ),
        (
            "cfg/local",
            cfg,
            r#"{"exports":{"./local":"./local.json"}}"#,
            true,
        ),
        ("cfg/local", cfg, r#"{"exports":{"./*":"./*.json"}}"#, true),
        ("cfg/local", cfg, r#"{"exports":{"./*":"./*"}}"#, false),
        (
            "cfg/local.json",
            cfg,
            r#"{"exports":{"./*":"./*","./local.json":"./other.json"}}"#,
            false,
        ),
        (
            "cfg/local.json",
            cfg,
            r#"{"exports":{"./*":"./*","./loc*":"./other/loc*"}}"#,
            false,
        ),
        (
            "cfg/local.json",
            cfg,
            r#"{"exports":{"./*":"./*","./local.json":null}}"#,
            false,
        ),
        (
            "cfg/local.json",
            cfg,
            r#"{"exports":{"./*":{"default":"./other.json"}}}"#,
            false,
        ),
        ("cfg/local.json", cfg, r#"{"exports":{"./":"./"}}"#, false),
        ("cfg/local.json", cfg, r#"{"exports":{}}"#, false),
        (
            "cfg/local.json",
            cfg,
            r#"{"exports":"./other.json"}"#,
            false,
        ),
        (
            "cfg/local.json",
            cfg,
            r#"{"typesVersions":{"*":{"*":["./other/*"]}}}"#,
            false,
        ),
        ("cfg/local.json", cfg, "{", false),
        ("cfg/local.json", own, r#"{"name":"cfg"}"#, true),
        (
            "cfg/local.json",
            own,
            r#"{"name":"cfg","exports":{"./*":"./other.json"}}"#,
            false,
        ),
        (
            "cfg/local.json",
            "package.json",
            r#"{"name":"cfg","exports":{"./*":"./other.json"}}"#,
            false,
        ),
    ] {
        rows.push(Lookup {
            name: format!("{value} {file} {manifest}"),
            value,
            entries: vec![
                (JSON, Regular),
                ("node_modules/cfg/other.json", Regular),
                ("node_modules/cfg/other/local.json", Regular),
                ("packages/shared/other.json", Regular),
                ("other.json", Regular),
            ],
            manifest: Some((file, manifest)),
            reads: reads.then_some(JSON),
        });
    }
    rows.push(Lookup {
        name: "a folder key beside a pattern".into(),
        value: "cfg/sub/local.json",
        entries: vec![
            ("node_modules/cfg/sub/local.json", Regular),
            ("node_modules/cfg/other/local.json", Regular),
        ],
        manifest: Some((cfg, r#"{"exports":{"./*":"./*","./sub/":"./other/"}}"#)),
        reads: None,
    });
    rows.push(Lookup {
        name: "a root package that names itself above a near file".into(),
        value: "cfg/local.json",
        entries: vec![(NEAR, Regular), ("other.json", Regular)],
        manifest: Some((
            "package.json",
            r#"{"name":"cfg","exports":{"./*":"./other.json"}}"#,
        )),
        reads: None,
    });
    for value in [
        "..",
        ".",
        "",
        "#cfg/local",
        "cfg/",
        "cfg//local",
        "cfg/./local",
        "x/../cfg/local",
        "cfg\\local",
        "..\\..\\local",
        "../../x\\local",
    ] {
        rows.push(Lookup {
            name: format!("odd value {value:?}"),
            value,
            entries: vec![
                (JSON, Regular),
                ("local.json", Regular),
                ("x/local.json", Regular),
                ("x\\local.json", Regular),
                ("node_modules/cfg\\local.json", Regular),
                ("packages/tsconfig.json", Regular),
                ("packages/shared.json", Regular),
            ],
            manifest: None,
            reads: None,
        });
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
fn the_resolver_names_the_file_that_the_pinned_compiler_reads_or_refuses() -> Fine {
    let bun = ws::hard_eng(Path::new(ws::FIXTURE), &["tools", "path", "bun"])?;
    let bun = ws::text(&bun.stdout);
    let mut wrong = Vec::new();
    for (number, row) in lookups().iter().enumerate() {
        let root = scratch::scratch(&format!("lookup-{number}"))?;
        for &(path, entry) in &row.entries {
            place(&root, path, entry)?;
        }
        if let Some((file, body)) = row.manifest {
            fs::write(root.join(file), body)?;
        }
        let project = "packages/shared/tsconfig.json";
        fs::create_dir_all(root.join("packages/shared/src"))?;
        fs::write(root.join("packages/shared/src/a.ts"), "export {};\n")?;
        fs::write(
            root.join(project),
            serde_json::json!({ "extends": row.value, "include": ["src"] }).to_string(),
        )?;
        let found = hard_eng::tsc::settings(&root, project)
            .ok()
            .map(|text| serde_json::from_str::<serde_json::Value>(&text))
            .transpose()?
            .map(|value| value["compilerOptions"]["types"][0].to_string());
        let wanted = row.reads.map(|path| format!("{:?}", marker(path)));
        if found != wanted {
            wrong.push(format!(
                "{}: {found:?}, the rule gives {wanted:?}",
                row.name
            ));
        }
        if let Some(name) = wanted {
            let out = hard_eng::work::tool_command(Path::new(bun.trim()), &root)
                .args(["check", "--no-script", "--no-pretty", "-p", project])
                .output()?;
            let said = ws::text(&out.stdout) + &ws::text(&out.stderr);
            let name = name.trim_matches('"');
            assert!(said.contains(&format!("'{name}'")), "{}: {said}", row.name);
        }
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
