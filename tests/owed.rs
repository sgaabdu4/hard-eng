use ast_grep_core::{AstGrep, tree_sitter::StrDoc};
use ast_grep_language::SupportLang;
use hard_eng::jobs::{self, Expected};
use hard_eng::owed::{self, Line, State, Why, command, end_line};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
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
    let quoted =
        "hard-eng verify --base $'HEAD~1' --root $'source folder' --records $'record folder'";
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
