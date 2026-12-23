use hard_eng::dart_test::{self, Report};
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
const SHARED: &str = include_str!("fixtures/dart/shared.jsonl");
const PRINTS: &str = include_str!("fixtures/dart/print.jsonl");

fn read(report: &str, code: i32) -> Report {
    read_needing(report, code, &[])
}

fn read_needing(report: &str, code: i32, needed: &[&str]) -> Report {
    let needed: BTreeSet<String> = needed.iter().map(|file| (*file).to_owned()).collect();
    dart_test::read(
        Path::new("/work/app"),
        "",
        report.as_bytes(),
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
                finding(file, Some(5), "test failed: wrong"),
                finding(file, Some(6), "test errored: throws"),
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
        b"\xff\n",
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
        PASS.as_bytes(),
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
    assert_eq!(read(&raw, 0).outcome, Outcome::Pass);
}

#[test]
fn a_report_that_is_not_consistent_is_invalid() {
    let twice = format!("{PASS}{PASS}");
    assert!(invalid(read(&twice, 0)).contains("after the done event"));
    let unknown = PASS.replace(r#""type":"allSuites""#, r#""type":"newThing""#);
    assert_eq!(invalid(read(&unknown, 0)), "unknown event type newThing");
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
    let report = read_needing(&flutter, 0, &["test/shared_test.dart"]);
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
    assert!(invalid(read(&outside, 0)).contains("outside the package"));
}

#[test]
fn a_package_folder_prefixes_every_path() {
    let needed = BTreeSet::from(["packages/a/test/pass_test.dart".to_owned()]);
    let report = dart_test::read(
        Path::new("/work"),
        "app",
        PASS.as_bytes(),
        Some(0),
        &BTreeSet::from(["app/test/pass_test.dart".to_owned()]),
    );
    assert_eq!(report.outcome, Outcome::Pass);
    let wrong = dart_test::read(Path::new("/work"), "app", PASS.as_bytes(), Some(0), &needed);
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
