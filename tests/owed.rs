use hard_eng::jobs::{self, Expected};
use hard_eng::owed::{Line, State, Why, command, end_line, ledger};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use std::collections::BTreeMap;
use std::error::Error;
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
        inputs: "inputs".into(),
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

fn incomplete(lines: &[Line]) -> String {
    let text = end_line(lines);
    let lower = text.to_ascii_lowercase();
    for word in [
        "ready",
        "ship",
        "merge",
        "verified",
        "complete",
        "green",
        "all passed",
    ] {
        assert!(!lower.contains(word), "{word} in {text}");
    }
    text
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
    assert_eq!(incomplete(&lines), "4 passed here, 2 failed, 0 owed");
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
        format!("3 passed here, 1 failed, {debts}")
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
fn coverage_needs_a_failed_test() {
    let mut records = successes();
    records.insert(jobs::TEST.into(), Ok(record(jobs::TEST, Outcome::Failure)));
    let lines = ledger(&expected(&JOBS), &records, TREE, BASE);
    assert_eq!(
        lines[5].state,
        owed(Why::NeedsJob(jobs::TEST.into()), VERIFY)
    );
    assert!(incomplete(&lines).starts_with("4 passed here, 1 failed, 1 owed"));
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
    assert_eq!(incomplete(&lines), "5 passed here, 1 failed, 0 owed");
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
    let lines = ledger(&expected(&["unknown"]), &Records::new(), TREE, BASE);
    assert_eq!(lines[0].state, State::Failed);
    assert_eq!(incomplete(&lines), "0 passed here, 1 failed, 0 owed");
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
        let required = form
            .split(" [")
            .next()
            .ok_or("missing required arguments")?;
        for name in jobs {
            for base in [BASE, "123abc"] {
                let wanted = format!("hard-eng {}", required.replace("<commit>", base));
                assert_eq!(command(name, base), Some(wanted));
            }
        }
    }
    assert_eq!(command("unknown", BASE), None);
    Ok(())
}
