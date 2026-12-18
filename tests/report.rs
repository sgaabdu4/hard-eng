mod scratch;
mod support;

use hard_eng::report::{Format, JsonSpec, JsonType, Location, Outcome, read};
use scratch::scratch;
use std::error::Error;
use support::write;

fn outcome(
    case: &str,
    format: &Format,
    exit: Option<i32>,
    content: Option<&str>,
) -> Result<Outcome, Box<dyn Error>> {
    let dir = scratch(case)?;
    if let Some(text) = content {
        write(&dir, "report.out", text)?;
    }
    Ok(read(format, exit, &dir.join("report.out")))
}

fn half(text: &str) -> &str {
    &text[..text.len() / 2]
}

fn is_invalid(outcome: &Outcome) -> bool {
    matches!(outcome, Outcome::Invalid(_))
}

fn invalid_with_exit_zero(
    case: &str,
    format: &Format,
    content: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let result = outcome(case, format, Some(0), content)?;
    assert!(
        is_invalid(&result),
        "{case}: expected invalid, got {result:?}"
    );
    Ok(())
}

fn at(file: &str, line: u32) -> Location {
    Location {
        file: file.into(),
        line: Some(line),
    }
}

const SARIF_CLEAN: &str =
    r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"t"}},"results":[]}]}"#;
const SARIF_TWO: &str = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"t"}},"results":[
{"ruleId":"r1","locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/a.ts"},"region":{"startLine":3}}}]},
{"ruleId":"r2"}]}]}"#;

#[test]
fn sarif_whole_report_with_no_finding_is_a_pass() -> Result<(), Box<dyn Error>> {
    let result = outcome("sarif-pass", &Format::Sarif, Some(0), Some(SARIF_CLEAN))?;
    assert_eq!(result, Outcome::Pass);
    Ok(())
}

#[test]
fn sarif_whole_report_with_findings_gives_the_count_and_the_places() -> Result<(), Box<dyn Error>> {
    for exit in [0, 1] {
        let result = outcome(
            "sarif-findings",
            &Format::Sarif,
            Some(exit),
            Some(SARIF_TWO),
        )?;
        assert_eq!(
            result,
            Outcome::Findings {
                count: 2,
                locations: vec![at("src/a.ts", 3)]
            }
        );
    }
    Ok(())
}

#[test]
fn sarif_bad_reports_are_invalid_even_with_exit_zero() -> Result<(), Box<dyn Error>> {
    let no_results = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"t"}}}]}"#;
    let no_runs = r#"{"version":"2.1.0","runs":[]}"#;
    let crashed = r#"{"version":"2.1.0","runs":[{"results":[],"invocations":[{"executionSuccessful":false}]}]}"#;
    invalid_with_exit_zero("sarif-missing", &Format::Sarif, None)?;
    invalid_with_exit_zero("sarif-malformed", &Format::Sarif, Some("not a report"))?;
    invalid_with_exit_zero("sarif-partial", &Format::Sarif, Some(half(SARIF_TWO)))?;
    invalid_with_exit_zero("sarif-no-results", &Format::Sarif, Some(no_results))?;
    invalid_with_exit_zero("sarif-no-runs", &Format::Sarif, Some(no_runs))?;
    invalid_with_exit_zero("sarif-crashed", &Format::Sarif, Some(crashed))?;
    invalid_with_exit_zero("sarif-empty", &Format::Sarif, Some(""))?;
    Ok(())
}

#[test]
fn a_crash_or_a_failed_exit_with_a_clean_report_is_invalid() -> Result<(), Box<dyn Error>> {
    let signal = outcome("exit-none", &Format::Sarif, None, Some(SARIF_CLEAN))?;
    assert!(is_invalid(&signal));
    let failed = outcome("exit-two", &Format::Sarif, Some(2), Some(SARIF_CLEAN))?;
    assert!(is_invalid(&failed));
    Ok(())
}

const JUNIT_CLEAN: &str = r#"<?xml version="1.0"?>
<testsuites><testsuite name="s" tests="2" failures="0" errors="0" skipped="0"><testcase classname="a.B" name="one"/><testcase classname="a.B" name="two"/></testsuite></testsuites>"#;
const JUNIT_FAILING: &str = r#"<testsuites><testsuite name="s" tests="3" failures="1" errors="1" skipped="0"><testcase classname="a.B" name="one"/><testcase classname="a.B" name="two" file="src/a.ts" line="7"><failure message="no"/></testcase><testcase classname="a.B" name="three"><error message="boom"/></testcase></testsuite></testsuites>"#;
const JUNIT_SKIPPED: &str = r#"<testsuites><testsuite name="s" tests="2" failures="0" errors="0" skipped="1"><testcase classname="a.B" name="one"/><testcase classname="a.B" name="two"><skipped/></testcase></testsuite></testsuites>"#;

fn junit(needed: &[&str]) -> Format {
    Format::Junit {
        needed: needed.iter().map(|name| (*name).to_owned()).collect(),
    }
}

#[test]
fn junit_whole_report_with_no_finding_is_a_pass() -> Result<(), Box<dyn Error>> {
    let result = outcome("junit-pass", &junit(&[]), Some(0), Some(JUNIT_CLEAN))?;
    assert_eq!(result, Outcome::Pass);
    Ok(())
}

#[test]
fn junit_whole_report_with_findings_gives_the_count_and_the_places() -> Result<(), Box<dyn Error>> {
    for exit in [0, 1] {
        let result = outcome(
            "junit-findings",
            &junit(&[]),
            Some(exit),
            Some(JUNIT_FAILING),
        )?;
        assert_eq!(
            result,
            Outcome::Findings {
                count: 2,
                locations: vec![at("src/a.ts", 7)]
            }
        );
    }
    Ok(())
}

#[test]
fn junit_bad_reports_are_invalid_even_with_exit_zero() -> Result<(), Box<dyn Error>> {
    let cut_after_last_case = JUNIT_CLEAN.replace("</testsuite></testsuites>", "");
    let wrong_count = JUNIT_CLEAN.replace(r#"tests="2""#, r#"tests="3""#);
    let wrong_failures = JUNIT_CLEAN.replace(r#"failures="0""#, r#"failures="1""#);
    let mismatched_tags = r#"<testsuites><testsuite tests="0"></testsuites>"#;
    invalid_with_exit_zero("junit-missing", &junit(&[]), None)?;
    invalid_with_exit_zero("junit-malformed", &junit(&[]), Some("not a report"))?;
    invalid_with_exit_zero("junit-mismatched", &junit(&[]), Some(mismatched_tags))?;
    invalid_with_exit_zero("junit-partial", &junit(&[]), Some(half(JUNIT_CLEAN)))?;
    invalid_with_exit_zero("junit-cut", &junit(&[]), Some(cut_after_last_case.as_str()))?;
    invalid_with_exit_zero("junit-count", &junit(&[]), Some(wrong_count.as_str()))?;
    invalid_with_exit_zero("junit-failures", &junit(&[]), Some(wrong_failures.as_str()))?;
    invalid_with_exit_zero("junit-empty", &junit(&[]), Some(""))?;
    Ok(())
}

#[test]
fn junit_report_with_no_test_case_is_invalid_even_with_exit_zero() -> Result<(), Box<dyn Error>> {
    invalid_with_exit_zero(
        "junit-no-case-empty-root",
        &junit(&[]),
        Some("<testsuites/>"),
    )?;
    invalid_with_exit_zero(
        "junit-no-case-empty-suite",
        &junit(&[]),
        Some(r#"<testsuite name="s" tests="0"/>"#),
    )?;
    invalid_with_exit_zero(
        "junit-no-case-open-suite",
        &junit(&[]),
        Some(r#"<testsuites><testsuite name="s" tests="0"></testsuite></testsuites>"#),
    )?;
    Ok(())
}

#[test]
fn junit_needed_name_that_two_cases_share_is_invalid_when_one_is_skipped()
-> Result<(), Box<dyn Error>> {
    let shared = r#"<testsuites><testsuite name="s" tests="2" skipped="1"><testcase classname="a.B" name="one"/><testcase classname="c.D" name="one"><skipped/></testcase></testsuite></testsuites>"#;
    invalid_with_exit_zero("junit-shared-name", &junit(&["one"]), Some(shared))?;
    let result = outcome(
        "junit-shared-qualified",
        &junit(&["a.B.one"]),
        Some(0),
        Some(shared),
    )?;
    assert_eq!(result, Outcome::Pass);
    Ok(())
}

#[test]
fn junit_needed_test_that_is_skipped_or_absent_is_invalid() -> Result<(), Box<dyn Error>> {
    invalid_with_exit_zero(
        "junit-needed-skipped",
        &junit(&["two"]),
        Some(JUNIT_SKIPPED),
    )?;
    invalid_with_exit_zero("junit-needed-absent", &junit(&["three"]), Some(JUNIT_CLEAN))?;
    let result = outcome(
        "junit-skip-ok",
        &junit(&["one"]),
        Some(0),
        Some(JUNIT_SKIPPED),
    )?;
    assert_eq!(result, Outcome::Pass);
    let by_class = outcome(
        "junit-needed-class",
        &junit(&["a.B.two"]),
        Some(0),
        Some(JUNIT_CLEAN),
    )?;
    assert_eq!(by_class, Outcome::Pass);
    Ok(())
}

const LCOV_CLEAN: &str =
    "TN:\nSF:src/a.ts\nFN:1,main\nFNDA:1,main\nDA:1,1\nDA:2,3\nLF:2\nLH:2\nend_of_record\n";
const LCOV_UNCOVERED: &str = "TN:\nSF:src/a.ts\nDA:1,1\nDA:2,0\nDA:3,0\nLF:3\nLH:1\nend_of_record\nSF:src/b.ts\nDA:9,4\nend_of_record\n";

#[test]
fn lcov_whole_report_with_no_finding_is_a_pass() -> Result<(), Box<dyn Error>> {
    let result = outcome("lcov-pass", &Format::Lcov, Some(0), Some(LCOV_CLEAN))?;
    assert_eq!(result, Outcome::Pass);
    Ok(())
}

#[test]
fn lcov_uncovered_lines_are_the_findings() -> Result<(), Box<dyn Error>> {
    for exit in [0, 1] {
        let result = outcome(
            "lcov-findings",
            &Format::Lcov,
            Some(exit),
            Some(LCOV_UNCOVERED),
        )?;
        assert_eq!(
            result,
            Outcome::Findings {
                count: 2,
                locations: vec![at("src/a.ts", 2), at("src/a.ts", 3)]
            }
        );
    }
    Ok(())
}

#[test]
fn lcov_bad_reports_are_invalid_even_with_exit_zero() -> Result<(), Box<dyn Error>> {
    let no_end = LCOV_CLEAN.replace("end_of_record\n", "");
    let second_without_end = format!("{LCOV_CLEAN}SF:src/b.ts\nDA:1,1\n");
    let wrong_found = LCOV_CLEAN.replace("LF:2", "LF:5");
    let wrong_hit = LCOV_CLEAN.replace("LH:2", "LH:1");
    let bad_da = LCOV_CLEAN.replace("DA:2,3", "DA:two,3");
    invalid_with_exit_zero("lcov-missing", &Format::Lcov, None)?;
    invalid_with_exit_zero("lcov-malformed", &Format::Lcov, Some("not a report\n"))?;
    invalid_with_exit_zero("lcov-no-end", &Format::Lcov, Some(no_end.as_str()))?;
    invalid_with_exit_zero(
        "lcov-second-no-end",
        &Format::Lcov,
        Some(second_without_end.as_str()),
    )?;
    invalid_with_exit_zero("lcov-found", &Format::Lcov, Some(wrong_found.as_str()))?;
    invalid_with_exit_zero("lcov-hit", &Format::Lcov, Some(wrong_hit.as_str()))?;
    invalid_with_exit_zero("lcov-bad-da", &Format::Lcov, Some(bad_da.as_str()))?;
    invalid_with_exit_zero("lcov-only-header", &Format::Lcov, Some("TN:\n"))?;
    invalid_with_exit_zero("lcov-empty", &Format::Lcov, Some(""))?;
    Ok(())
}

fn json_format() -> Format {
    Format::Json(JsonSpec {
        required: vec![
            ("tool".into(), JsonType::String),
            ("results".into(), JsonType::Array),
        ],
        findings: "results".into(),
    })
}

const JSON_CLEAN: &str = r#"{"tool":"t","results":[],"extra":null}"#;
const JSON_TWO: &str = r#"{"tool":"t","results":[{"a":1},{"a":2}]}"#;

#[test]
fn json_whole_report_with_no_finding_is_a_pass() -> Result<(), Box<dyn Error>> {
    let result = outcome("json-pass", &json_format(), Some(0), Some(JSON_CLEAN))?;
    assert_eq!(result, Outcome::Pass);
    Ok(())
}

#[test]
fn json_findings_key_gives_the_count() -> Result<(), Box<dyn Error>> {
    let result = outcome("json-findings", &json_format(), Some(1), Some(JSON_TWO))?;
    assert_eq!(
        result,
        Outcome::Findings {
            count: 2,
            locations: vec![]
        }
    );
    Ok(())
}

#[test]
fn json_bad_reports_are_invalid_even_with_exit_zero() -> Result<(), Box<dyn Error>> {
    invalid_with_exit_zero("json-missing", &json_format(), None)?;
    invalid_with_exit_zero("json-malformed", &json_format(), Some("not json{"))?;
    invalid_with_exit_zero("json-partial", &json_format(), Some(half(JSON_TWO)))?;
    invalid_with_exit_zero("json-missing-key", &json_format(), Some(r#"{"tool":"t"}"#))?;
    invalid_with_exit_zero(
        "json-wrong-type",
        &json_format(),
        Some(r#"{"tool":1,"results":[]}"#),
    )?;
    invalid_with_exit_zero("json-array-top", &json_format(), Some("[]"))?;
    invalid_with_exit_zero("json-empty", &json_format(), Some(""))?;
    Ok(())
}

#[test]
fn json_report_without_the_findings_list_is_invalid_even_with_exit_zero()
-> Result<(), Box<dyn Error>> {
    let format = Format::Json(JsonSpec {
        required: vec![("ok".into(), JsonType::Bool)],
        findings: "results".into(),
    });
    invalid_with_exit_zero("json-nolist", &format, Some(r#"{"ok":true}"#))?;
    invalid_with_exit_zero("json-notlist", &format, Some(r#"{"ok":true,"results":3}"#))?;
    Ok(())
}
