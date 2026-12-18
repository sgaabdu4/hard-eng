use hard_eng::decision::{Decision, Expected, Reason, Refusal, decide};
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};

const TREE: &str = "tree-1";
const BASE: &str = "base-1";

fn expected(workflow: &str, job: &str) -> Expected {
    Expected {
        workflow: workflow.into(),
        job: job.into(),
    }
}

fn jobs() -> Vec<Expected> {
    ["lint", "test", "types"]
        .map(|job| expected("ci", job))
        .to_vec()
}

fn ci_in(workflow: &str, run_id: &str, attempt: u32) -> Writer {
    Writer::CiRun {
        workflow: workflow.into(),
        run_id: run_id.into(),
        attempt,
    }
}

fn ci(run_id: &str, attempt: u32) -> Writer {
    Writer::CiRun {
        workflow: "ci".into(),
        run_id: run_id.into(),
        attempt,
    }
}

fn record(job: &str, tree: &str, base: &str, writer: Writer, result: Outcome) -> Record {
    Record {
        kind: Kind::CheckJob { job: job.into() },
        writer,
        subject: Subject {
            tree: tree.into(),
            base: base.into(),
            paths: vec!["packages/shared".into()],
        },
        inputs: "key-1".into(),
        result,
        evidence: Evidence::HostRun {
            url: "https://ci.example/run".into(),
        },
    }
}

fn good(job: &str) -> Record {
    record(job, TREE, BASE, ci("100", 1), Outcome::Success)
}

fn full_set() -> Vec<Record> {
    jobs().iter().map(|wanted| good(&wanted.job)).collect()
}

fn without(job: &str) -> Vec<Record> {
    full_set()
        .into_iter()
        .filter(|record| !matches!(&record.kind, Kind::CheckJob { job: name } if name == job))
        .collect()
}

fn decision(records: &[Record]) -> Decision {
    decide(&jobs(), TREE, BASE, records)
}

fn refuse(job: &str, reason: Reason) -> Decision {
    Decision::Refuse(vec![refusal(job, reason)])
}

fn refusal(job: &str, reason: Reason) -> Refusal {
    Refusal {
        workflow: "ci".into(),
        job: job.into(),
        reason,
    }
}

fn not_success(run_id: &str, attempt: u32, result: Outcome) -> Reason {
    Reason::NotSuccess {
        workflow: "ci".into(),
        run_id: run_id.into(),
        attempt,
        result,
    }
}

#[test]
fn a_full_set_of_right_records_is_allowed() {
    assert_eq!(decision(&full_set()), Decision::Allow);
}

#[test]
fn a_job_with_no_record_is_refused_by_name() {
    assert_eq!(decision(&without("test")), refuse("test", Reason::NoRecord));
}

#[test]
fn a_record_of_another_kind_does_not_stand_in_for_a_job() {
    let mut records = without("test");
    records.push(Record {
        kind: Kind::Review {
            target: "test".into(),
        },
        ..good("test")
    });
    assert_eq!(decision(&records), refuse("test", Reason::NoRecord));
}

#[test]
fn a_record_for_another_tree_is_refused() {
    let mut records = without("test");
    records.push(record(
        "test",
        "tree-2",
        BASE,
        ci("100", 1),
        Outcome::Success,
    ));
    assert_eq!(decision(&records), refuse("test", Reason::OtherSubject));
}

#[test]
fn a_record_for_another_base_is_refused() {
    let mut records = without("test");
    records.push(record(
        "test",
        TREE,
        "base-2",
        ci("100", 1),
        Outcome::Success,
    ));
    assert_eq!(decision(&records), refuse("test", Reason::OtherSubject));
}

#[test]
fn a_run_for_an_older_base_does_not_count_against_a_right_record() {
    let mut records = full_set();
    records.push(record(
        "test",
        TREE,
        "base-0",
        ci("99", 3),
        Outcome::Failure,
    ));
    assert_eq!(decision(&records), Decision::Allow);
}

#[test]
fn a_higher_attempt_of_the_same_run_refuses_even_for_another_base() {
    let mut records = full_set();
    records.push(record(
        "test",
        TREE,
        "base-0",
        ci("100", 3),
        Outcome::Failure,
    ));
    assert_eq!(
        decision(&records),
        refuse("test", not_success("100", 3, Outcome::Failure))
    );
}

#[test]
fn a_higher_attempt_of_the_same_run_for_another_tree_is_refused_even_as_a_success() {
    let mut records = full_set();
    records.push(record(
        "test",
        "tree-2",
        BASE,
        ci("100", 2),
        Outcome::Success,
    ));
    assert_eq!(decision(&records), refuse("test", Reason::OtherSubject));
}

#[test]
fn a_record_that_a_developer_machine_wrote_is_refused() {
    let mut records = without("test");
    records.push(record(
        "test",
        TREE,
        BASE,
        Writer::DeveloperMachine {},
        Outcome::Success,
    ));
    assert_eq!(decision(&records), refuse("test", Reason::NotCi));
}

#[test]
fn a_record_that_a_person_wrote_is_refused() {
    let mut records = without("test");
    records.push(record(
        "test",
        TREE,
        BASE,
        Writer::Person {
            login: "someone".into(),
        },
        Outcome::Success,
    ));
    assert_eq!(decision(&records), refuse("test", Reason::NotCi));
}

#[test]
fn a_machine_record_does_not_hide_a_ci_failure() {
    let mut records = without("test");
    records.push(record("test", TREE, BASE, ci("100", 1), Outcome::Failure));
    records.push(record(
        "test",
        TREE,
        BASE,
        Writer::DeveloperMachine {},
        Outcome::Success,
    ));
    assert_eq!(
        decision(&records),
        refuse("test", not_success("100", 1, Outcome::Failure))
    );
}

#[test]
fn every_result_that_is_not_success_is_refused() {
    for result in [
        Outcome::Failure,
        Outcome::Skipped,
        Outcome::Cancelled,
        Outcome::Neutral,
    ] {
        let mut records = without("test");
        records.push(record("test", TREE, BASE, ci("100", 1), result));
        assert_eq!(
            decision(&records),
            refuse("test", not_success("100", 1, result))
        );
    }
}

#[test]
fn a_newer_attempt_that_is_not_a_success_refuses_an_older_success() {
    let mut records = without("test");
    records.push(record("test", TREE, BASE, ci("100", 1), Outcome::Success));
    records.push(record("test", TREE, BASE, ci("100", 2), Outcome::Failure));
    assert_eq!(
        decision(&records),
        refuse("test", not_success("100", 2, Outcome::Failure))
    );
}

#[test]
fn a_newer_attempt_that_succeeds_replaces_an_older_failure() {
    let mut records = without("test");
    records.push(record("test", TREE, BASE, ci("100", 1), Outcome::Failure));
    records.push(record("test", TREE, BASE, ci("100", 2), Outcome::Success));
    assert_eq!(decision(&records), Decision::Allow);
}

#[test]
fn the_order_of_the_records_does_not_change_the_newest_attempt() {
    let mut records = without("test");
    records.push(record("test", TREE, BASE, ci("100", 2), Outcome::Failure));
    records.push(record("test", TREE, BASE, ci("100", 1), Outcome::Success));
    assert_eq!(
        decision(&records),
        refuse("test", not_success("100", 2, Outcome::Failure))
    );
}

#[test]
fn two_records_for_one_attempt_with_different_results_are_refused() {
    let mut records = without("test");
    records.push(record("test", TREE, BASE, ci("100", 1), Outcome::Success));
    records.push(record("test", TREE, BASE, ci("100", 1), Outcome::Failure));
    assert_eq!(
        decision(&records),
        refuse("test", not_success("100", 1, Outcome::Failure))
    );
}

#[test]
fn a_failed_run_refuses_even_when_another_run_succeeded() {
    let mut records = without("test");
    records.push(record("test", TREE, BASE, ci("100", 1), Outcome::Success));
    records.push(record("test", TREE, BASE, ci("101", 1), Outcome::Failure));
    assert_eq!(
        decision(&records),
        refuse("test", not_success("101", 1, Outcome::Failure))
    );
}

#[test]
fn each_failed_job_gets_its_own_reason_in_the_order_of_the_expected_list() {
    let records = vec![
        record(
            "lint",
            TREE,
            BASE,
            Writer::DeveloperMachine {},
            Outcome::Success,
        ),
        record("types", TREE, BASE, ci("100", 1), Outcome::Cancelled),
    ];
    assert_eq!(
        decision(&records),
        Decision::Refuse(vec![
            refusal("lint", Reason::NotCi),
            refusal("test", Reason::NoRecord),
            refusal("types", not_success("100", 1, Outcome::Cancelled)),
        ])
    );
}

#[test]
fn a_record_for_a_job_that_is_not_expected_changes_nothing() {
    let mut records = full_set();
    records.push(record("deploy", TREE, BASE, ci("100", 1), Outcome::Failure));
    assert_eq!(decision(&records), Decision::Allow);
}

#[test]
fn an_empty_list_of_expected_jobs_is_not_an_allow() {
    assert_eq!(
        decide(&[], TREE, BASE, &full_set()),
        Decision::NoExpectedJobs
    );
}

#[test]
fn a_refusal_text_names_the_job() {
    let refusals = [
        refusal("test", Reason::NoRecord),
        refusal("test", Reason::OtherSubject),
        refusal("test", Reason::NotCi),
        refusal("test", not_success("100", 2, Outcome::Skipped)),
    ];
    for refusal in refusals {
        assert!(refusal.to_string().contains("job test"), "{refusal}");
    }
}

#[test]
fn a_right_record_from_another_workflow_is_refused() {
    let mut records = without("test");
    records.push(record(
        "test",
        TREE,
        BASE,
        ci_in("release", "100", 1),
        Outcome::Success,
    ));
    assert_eq!(decision(&records), refuse("test", Reason::NoRecord));
}

#[test]
fn a_failed_record_from_another_workflow_does_not_count_against_a_right_record() {
    let mut records = full_set();
    records.push(record(
        "test",
        TREE,
        BASE,
        ci_in("release", "100", 1),
        Outcome::Failure,
    ));
    assert_eq!(decision(&records), Decision::Allow);
}

#[test]
fn one_job_name_in_two_workflows_needs_one_record_in_each() {
    let expected_jobs = [expected("ci", "test"), expected("release", "test")];
    let only_ci = [good("test")];
    assert_eq!(
        decide(&expected_jobs, TREE, BASE, &only_ci),
        Decision::Refuse(vec![Refusal {
            workflow: "release".into(),
            job: "test".into(),
            reason: Reason::NoRecord,
        }])
    );
    let both = [
        good("test"),
        record(
            "test",
            TREE,
            BASE,
            ci_in("release", "200", 1),
            Outcome::Success,
        ),
    ];
    assert_eq!(decide(&expected_jobs, TREE, BASE, &both), Decision::Allow);
}
