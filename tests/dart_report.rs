use hard_eng::dart_test::{self, Lines, Report};
use hard_eng::report::{Location, Outcome};
use std::collections::BTreeSet;
use std::path::Path;

const PASS: &str = include_str!("fixtures/dart/pass.jsonl");
const MIXED: &str = include_str!("fixtures/dart/mixed.jsonl");
const ALL_SKIP: &str = include_str!("fixtures/dart/allskip.jsonl");
const SKIP_FILE: &str = include_str!("fixtures/dart/skipfile.jsonl");
const EMPTY: &str = include_str!("fixtures/dart/empty.jsonl");
const NO_SUITE: &str = include_str!("fixtures/dart/platform.jsonl");
const EXITED: &str = include_str!("fixtures/dart/exit.jsonl");
const BROKEN: &str = include_str!("fixtures/dart/broken.jsonl");
const SETUP_ALL: &str = include_str!("fixtures/dart/setupall.jsonl");
const LATE: &str = include_str!("fixtures/dart/late.jsonl");
const RETRY: &str = include_str!("fixtures/dart/retry.jsonl");
const OLD_RETRY: &str = include_str!("fixtures/dart/retry-0.1.1.jsonl");
const OLD_SETUP: &str = include_str!("fixtures/dart/setup-retry-0.1.1.jsonl");
const OLD_TEARDOWN: &str = include_str!("fixtures/dart/teardown-retry-0.1.1.jsonl");
const SETUP: &str = include_str!("fixtures/dart/setup-retry.jsonl");
const SHARED: &str = include_str!("fixtures/dart/shared.jsonl");
const PRINTS: &str = include_str!("fixtures/dart/print.jsonl");

fn read(report: &str, code: i32) -> Report {
    read_needing(report, code, &[])
}

fn read_output(report: &str, needed: &[&str]) -> Report {
    let needed: BTreeSet<String> = needed.iter().map(|file| (*file).to_owned()).collect();
    dart_test::read(
        Path::new("/work/app"),
        "",
        (report.as_bytes(), Lines::EventsAndText),
        Some(0),
        &needed,
    )
}

fn read_needing(report: &str, code: i32, needed: &[&str]) -> Report {
    let needed: BTreeSet<String> = needed.iter().map(|file| (*file).to_owned()).collect();
    dart_test::read(
        Path::new("/work/app"),
        "",
        (report.as_bytes(), Lines::Events),
        Some(code),
        &needed,
    )
}

fn invalid(report: Report) -> String {
    match report.outcome {
        Outcome::Invalid(why) => why,
        other => format!("not invalid: {other:?}"),
    }
}

fn names(cases: &[dart_test::Case]) -> Vec<&str> {
    cases.iter().map(|case| case.name.as_str()).collect()
}

fn finding(file: &str, line: Option<u32>, rule: &str) -> Location {
    Location {
        file: file.into(),
        line,
        rule: Some(rule.into()),
        message: None,
    }
}

fn without(report: &str, part: &str) -> String {
    report
        .lines()
        .filter(|line| !line.contains(part))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[test]
fn a_run_where_every_test_passes_is_a_pass() {
    let report = read_needing(PASS, 0, &["test/pass_test.dart"]);
    assert_eq!(report.outcome, Outcome::Pass);
    assert_eq!(names(&report.tally.passed), ["adds", "g again"]);
    assert!(report.tally.failed.is_empty() && report.tally.errored.is_empty());
    assert!(report.tally.skipped.is_empty());
}

#[test]
fn failed_errored_and_skipped_tests_are_told_apart_and_are_findings() {
    let report = read(MIXED, 1);
    assert_eq!(names(&report.tally.passed), ["passes"]);
    assert_eq!(names(&report.tally.failed), ["wrong"]);
    assert_eq!(names(&report.tally.errored), ["throws"]);
    assert_eq!(names(&report.tally.skipped), ["skipped"]);
    let file = "test/mixed_test.dart";
    assert_eq!(
        report.outcome,
        Outcome::Findings {
            count: 3,
            locations: vec![
                Location {
                    message: Some("Expected: <3>\n  Actual: <2>\n".into()),
                    ..finding(file, Some(5), "test failed: wrong")
                },
                Location {
                    message: Some("Bad state: boom".into()),
                    ..finding(file, Some(6), "test errored: throws")
                },
                finding(file, Some(7), "test skipped: skipped"),
            ]
        }
    );
}

#[test]
fn a_run_of_skipped_tests_only_is_never_a_pass() {
    let report = read(ALL_SKIP, 0);
    assert_eq!(names(&report.tally.skipped), ["a", "b"]);
    assert!(matches!(report.outcome, Outcome::Findings { count: 2, .. }));
    let whole = read(SKIP_FILE, 0);
    assert_eq!(
        whole.outcome,
        Outcome::Findings {
            count: 1,
            locations: vec![finding(
                "test/skipfile_test.dart",
                None,
                "test skipped: (suite)"
            )]
        }
    );
}

#[test]
fn a_run_with_no_test_is_invalid() {
    for report in [EMPTY, NO_SUITE] {
        for code in [0, 79] {
            assert_eq!(invalid(read(report, code)), "the report holds no test");
        }
    }
}

#[test]
fn a_test_file_with_no_test_case_is_invalid_and_named() {
    let needed = ["test/other_test.dart", "test/pass_test.dart"];
    assert_eq!(
        invalid(read_needing(PASS, 0, &needed)),
        "test/other_test.dart has no test case in the report"
    );
}

#[test]
fn a_report_without_its_done_event_is_invalid() {
    let cut = "the report has no final done event, so the run did not finish";
    assert_eq!(invalid(read(&without(PASS, r#""type":"done""#), 0)), cut);
    let half = PASS.get(..PASS.len() - 12).unwrap_or_default();
    assert_eq!(invalid(read(half, 0)), cut);
    assert!(invalid(read(EXITED, 0)).contains("stop has no result"));
}

#[test]
fn an_empty_or_foreign_report_is_invalid() {
    for text in ["", "\n", "All tests passed!\n", "{\"success\":true}\n"] {
        assert_eq!(invalid(read(text, 0)), "the report holds no start event");
    }
    let binary = dart_test::read(
        Path::new("/work/app"),
        "",
        (b"\xff\n", Lines::Events),
        Some(0),
        &BTreeSet::new(),
    );
    assert_eq!(invalid(binary), "the report is not UTF-8 text");
}

#[test]
fn a_run_that_closed_early_is_invalid() {
    let report = PASS.replace(
        r#""success":true,"type":"done""#,
        r#""success":null,"type":"done""#,
    );
    assert!(invalid(read(&report, 0)).contains("closed before all tests finished"));
}

#[test]
fn an_exit_code_that_disagrees_with_the_report_is_never_a_pass() {
    for code in [1, 79] {
        assert_eq!(
            invalid(read(PASS, code)),
            format!("the test run exited with code {code} and the report shows no finding")
        );
    }
    let none = dart_test::read(
        Path::new("/work/app"),
        "",
        (PASS.as_bytes(), Lines::Events),
        None,
        &BTreeSet::new(),
    );
    assert_eq!(invalid(none), "the test run ended with no exit code");
    assert!(matches!(read(MIXED, 0).outcome, Outcome::Findings { .. }));
}

#[test]
fn a_done_event_that_disagrees_with_the_tests_is_invalid() {
    let failed = PASS.replace(
        r#""success":true,"type":"done""#,
        r#""success":false,"type":"done""#,
    );
    assert!(invalid(read(&failed, 0)).contains("no test failed"));
    let passed = MIXED.replace(
        r#""success":false,"type":"done""#,
        r#""success":true,"type":"done""#,
    );
    assert!(invalid(read(&passed, 0)).contains("says success"));
}

#[test]
fn a_file_that_cannot_load_is_invalid_and_named() {
    let report = read(BROKEN, 1);
    assert_eq!(report.tally.errored.len(), 1);
    let why = invalid(report);
    assert!(why.starts_with("test/broken_test.dart cannot be loaded: Failed to load"));
    assert!(why.contains("Can't find '}'"));
}

#[test]
fn a_failing_set_up_for_all_tests_is_an_errored_test() {
    let report = read(SETUP_ALL, 1);
    assert_eq!(names(&report.tally.errored), ["(setUpAll)"]);
    assert!(report.tally.passed.is_empty());
    assert!(matches!(report.outcome, Outcome::Findings { count: 1, .. }));
}

#[test]
fn an_error_after_a_test_completed_fails_that_test() {
    let report = read(LATE, 1);
    assert_eq!(names(&report.tally.errored), ["late"]);
    assert_eq!(names(&report.tally.passed), ["next"]);
    assert!(matches!(report.outcome, Outcome::Findings { count: 1, .. }));
}

#[test]
fn a_retried_test_that_then_passes_is_passed_and_an_unretried_one_with_an_error_is_refused() {
    assert_eq!(read(RETRY, 0).outcome, Outcome::Pass);
    let lied = RETRY.replace(r#""retried":true"#, r#""retried":false"#);
    assert!(invalid(read(&lied, 0)).contains("flaky"));
}

#[test]
fn a_retry_is_read_by_the_rules_of_the_protocol_version() {
    let old = read(OLD_RETRY, 0);
    assert_eq!(old.outcome, Outcome::Pass);
    assert_eq!(names(&old.tally.passed), ["flaky"]);
    assert_eq!(
        invalid(read(&without(OLD_RETRY, "Retry: flaky"), 0)),
        "flaky has an error and a success result, and the report shows no retry"
    );
    let mut lines: Vec<&str> = OLD_RETRY.lines().collect();
    if let Some(error) = lines.iter().position(|line| line.contains("isFailure")) {
        lines.swap(error, error + 1);
    }
    assert_eq!(
        invalid(read(&(lines.join("\n") + "\n"), 0)),
        "flaky has an error and a success result, and the report shows no retry"
    );
    assert_eq!(
        invalid(read(&RETRY.replace(r#","retried":true"#, ""), 0)),
        "a testDone event of protocol 0.1.2 does not say if the test was retried"
    );
    let stated = RETRY.replace(r#""retried":true"#, r#""retried":false"#);
    assert_eq!(
        invalid(read(&stated, 0)),
        "flaky has an error and a success result, and the report shows no retry"
    );
}

#[test]
fn a_set_up_that_passes_on_a_retry_is_no_test() {
    for report in [SETUP, OLD_SETUP] {
        let read = read(report, 0);
        assert_eq!(read.outcome, Outcome::Pass);
        assert_eq!(names(&read.tally.passed), ["a"]);
    }
}

#[test]
fn a_tear_down_that_passes_on_a_retry_under_the_old_protocol_is_no_test() {
    let retried = read(OLD_TEARDOWN, 0);
    assert_eq!(retried.outcome, Outcome::Pass);
    assert_eq!(names(&retried.tally.passed), ["g a"]);
    assert_eq!(
        invalid(read(&without(OLD_TEARDOWN, "Retry: g (tearDownAll)"), 0)),
        "g (tearDownAll) has an error and a success result, and the report shows no retry"
    );
}

#[test]
fn a_place_is_the_file_that_holds_the_test() {
    let report = read_needing(SHARED, 0, &["test/shared_test.dart"]);
    assert_eq!(
        report.outcome,
        Outcome::Findings {
            count: 1,
            locations: vec![finding(
                "test/shared.dart",
                Some(4),
                "test skipped: helper skip"
            )]
        }
    );
}

#[test]
fn printed_text_is_not_an_event() {
    assert_eq!(read(PRINTS, 0).outcome, Outcome::Pass);
    let raw = PASS.replacen('\n', "\nraw text {\n{\"level\":1}\n[1]\n", 1);
    assert_eq!(read_output(&raw, &[]).outcome, Outcome::Pass);
}

#[test]
fn every_line_of_a_report_file_is_an_event() {
    for line in [
        "raw text {",
        "{\"level\":1}",
        "[1]",
        "{\"type\":\"print\"}",
        "",
    ] {
        let raw = PASS.replacen('\n', &format!("\n{line}\n"), 1);
        assert_eq!(
            invalid(read(&raw, 0)),
            format!("line 2 of the report is not an event: {line}")
        );
    }
    let after = format!("{PASS}text");
    assert!(invalid(read(&after, 0)).ends_with("is not an event: text"));
}

#[test]
fn a_group_event_that_is_lost_or_damaged_is_never_a_pass() {
    let named = "adds names group 2, which the report does not list";
    let lost = without(PASS, r#""group":{"id":2,"#);
    assert_eq!(invalid(read(&lost, 0)), named);
    let damaged = PASS.replace(r#"{"group":{"id":2,"#, r#"text{"group":{"id":2,"#);
    assert!(invalid(read(&damaged, 0)).starts_with("line 6 of the report is not an event"));
    assert_eq!(invalid(read_output(&damaged, &[])), named);
}

#[test]
fn a_group_count_that_disagrees_with_the_tests_is_never_a_pass() {
    let more = PASS.replace(r#""testCount":2"#, r#""testCount":1"#);
    let why = "test/pass_test.dart lists 1 tests in one group and the report has 2";
    assert_eq!(invalid(read(&more, 0)), why);
    let group = PASS
        .lines()
        .find(|line| line.contains(r#""group":{"id":2,"#));
    let twice = PASS.replacen('\n', &format!("\n{}\n", group.unwrap_or_default()), 1);
    assert_eq!(invalid(read(&twice, 0)), "group 2 is listed twice");
    let hidden = PASS.replace(
        r#""testID":5,"result":"success","skipped":false,"hidden":false"#,
        r#""testID":5,"result":"success","skipped":false,"hidden":true"#,
    );
    assert!(invalid(read(&hidden, 0)).contains("in one group and the report has"));
}

#[test]
fn a_suite_a_test_or_a_result_that_comes_twice_is_invalid() {
    for (part, why) in [
        (r#""type":"suite""#, "suite 0 is listed twice"),
        (r#""test":{"id":3,"#, "test 3 starts twice"),
        (r#"{"testID":3,"#, "adds has two results"),
    ] {
        let line = PASS.lines().find(|line| line.contains(part));
        let line = line.unwrap_or_default();
        let twice = PASS.replace(line, &format!("{line}\n{line}"));
        assert_eq!(invalid(read(&twice, 0)), why);
    }
}

#[test]
fn a_report_that_is_not_consistent_is_invalid() {
    let twice = format!("{PASS}{PASS}");
    assert!(invalid(read(&twice, 0)).contains("after the done event"));
    let unknown = PASS.replace(r#""type":"allSuites""#, r#""type":"newThing""#);
    assert!(invalid(read(&unknown, 0)).contains("unknown event type newThing"));
    let newer = PASS.replace(
        r#""protocolVersion":"0.1.2""#,
        r#""protocolVersion":"0.2.0""#,
    );
    assert!(invalid(read(&newer, 0)).contains("protocol version 0.2.0"));
    let suite = without(PASS, r#""type":"suite""#);
    assert!(invalid(read(&suite, 0)).contains("suite 0"));
    let count = PASS.replace(r#""count":1,"#, r#""count":2,"#);
    assert!(invalid(read(&count, 0)).contains("2 suites"));
    let lost = without(PASS, r#""testID":5,"#);
    assert!(invalid(read(&lost, 0)).contains("g again has no result"));
    let gone = without(&without(PASS, r#""testID":5,"#), r#""test":{"id":5,"#);
    assert!(invalid(read(&gone, 0)).contains("lists 2 tests"));
}

#[test]
fn a_report_in_the_documented_flutter_form_is_read() {
    let daemon = r#"[{"event":"test.startedProcess","params":{"vmServiceUri":null}}]"#;
    let flutter = SHARED
        .replace("\"path\":\"test/", "\"path\":\"/work/app/test/")
        .replace(
            "\"url\":\"file:///work/app/test/shared.dart\"",
            "\"url\":\"package:flutter_test/src/widget_tester.dart\"",
        )
        .replacen('\n', &format!("\n{daemon}\n"), 1);
    let report = read_output(&flutter, &["test/shared_test.dart"]);
    assert_eq!(
        report.outcome,
        Outcome::Findings {
            count: 1,
            locations: vec![finding(
                "test/shared_test.dart",
                Some(2),
                "test skipped: helper skip"
            )]
        }
    );
    let outside = flutter.replace("\"path\":\"/work/app/", "\"path\":\"/other/");
    assert!(invalid(read_output(&outside, &[])).contains("outside the package"));
}

#[test]
fn a_package_folder_prefixes_every_path() {
    let needed = BTreeSet::from(["packages/a/test/pass_test.dart".to_owned()]);
    let report = dart_test::read(
        Path::new("/work"),
        "app",
        (PASS.as_bytes(), Lines::Events),
        Some(0),
        &BTreeSet::from(["app/test/pass_test.dart".to_owned()]),
    );
    assert_eq!(report.outcome, Outcome::Pass);
    let wrong = dart_test::read(
        Path::new("/work"),
        "app",
        (PASS.as_bytes(), Lines::Events),
        Some(0),
        &needed,
    );
    assert!(invalid(wrong).contains("packages/a/test/pass_test.dart"));
}

#[test]
fn only_files_that_dart_test_picks_are_test_files() {
    for path in ["test/a_test.dart", "test/deep/b_test.dart"] {
        assert!(dart_test::is_test_file(path), "{path}");
    }
    for path in ["test/helper.dart", "lib/a_test.dart", "test/a_test.ts"] {
        assert!(!dart_test::is_test_file(path), "{path}");
    }
}
