mod scratch;
mod support;

use hard_eng::report::{Format, JsonPlaces, JsonSpec, JsonType, Location, Outcome, read};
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
    text.get(..text.len() / 2).unwrap_or_default()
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
        rule: None,
    }
}

fn at_rule(file: &str, line: u32, rule: &str) -> Location {
    Location {
        rule: Some(rule.into()),
        ..at(file, line)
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
                locations: vec![at_rule("src/a.ts", 3, "r1")]
            }
        );
    }
    Ok(())
}

#[test]
fn sarif_with_no_version_or_no_tool_name_is_invalid_even_with_exit_zero()
-> Result<(), Box<dyn Error>> {
    let reviewer = r#"{"runs":[{"results":[]}]}"#;
    let no_version = r#"{"runs":[{"tool":{"driver":{"name":"t"}},"results":[]}]}"#;
    let no_name = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{}},"results":[]}]}"#;
    let empty_name = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":""}},"results":[]}]}"#;
    let second_run_bare = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"t"}},"results":[]},{"results":[]}]}"#;
    let blank_version =
        r#"{"version":"  ","runs":[{"tool":{"driver":{"name":"t"}},"results":[]}]}"#;
    let blank_name =
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":" \t"}},"results":[]}]}"#;
    for (case, text) in [
        ("reviewer", reviewer),
        ("version", no_version),
        ("name", no_name),
        ("empty-name", empty_name),
        ("second-run", second_run_bare),
        ("blank-version", blank_version),
        ("blank-name", blank_name),
    ] {
        invalid_with_exit_zero(&format!("sarif-{case}"), &Format::Sarif, Some(text))?;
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

const JUNIT_NESTED: &str = r#"<testsuites tests="3" failures="0" skipped="1"><testsuite name="f" tests="3" failures="0" skipped="1"><testcase name="a"/><testsuite name="g" tests="2" failures="0" skipped="1"><testcase name="b"/><testcase name="c"><skipped/></testcase></testsuite></testsuite></testsuites>"#;

#[test]
fn junit_totals_on_every_level_count_the_cases_below_them() -> Result<(), Box<dyn Error>> {
    let result = outcome("junit-nested", &junit(&[]), Some(0), Some(JUNIT_NESTED))?;
    assert_eq!(result, Outcome::Pass);

    let declared_failure = r#"<testsuites tests="2" failures="1"><testsuite tests="1"><testcase file="a.test.ts" name="ok"/></testsuite></testsuites>"#;
    invalid_with_exit_zero("junit-root-totals", &junit(&[]), Some(declared_failure))?;
    let root_tests = JUNIT_NESTED.replace(r#"<testsuites tests="3""#, r#"<testsuites tests="4""#);
    invalid_with_exit_zero("junit-root-tests", &junit(&[]), Some(root_tests.as_str()))?;
    let root_skipped = JUNIT_NESTED.replace(
        r#"<testsuites tests="3" failures="0" skipped="1""#,
        r#"<testsuites tests="3" failures="0" skipped="0""#,
    );
    invalid_with_exit_zero(
        "junit-root-skipped",
        &junit(&[]),
        Some(root_skipped.as_str()),
    )?;
    let outer_direct_only = JUNIT_NESTED.replace(
        r#"<testsuite name="f" tests="3""#,
        r#"<testsuite name="f" tests="1""#,
    );
    invalid_with_exit_zero(
        "junit-outer-direct",
        &junit(&[]),
        Some(outer_direct_only.as_str()),
    )?;
    let inner_wrong = JUNIT_NESTED.replace(
        r#"<testsuite name="g" tests="2""#,
        r#"<testsuite name="g" tests="3""#,
    );
    invalid_with_exit_zero("junit-inner-wrong", &junit(&[]), Some(inner_wrong.as_str()))?;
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
        places: None,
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
        places: None,
    });
    invalid_with_exit_zero("json-nolist", &format, Some(r#"{"ok":true}"#))?;
    invalid_with_exit_zero("json-notlist", &format, Some(r#"{"ok":true,"results":3}"#))?;
    Ok(())
}

fn places_format() -> Format {
    Format::Json(JsonSpec {
        required: vec![("scanned".into(), JsonType::Number)],
        findings: "findings".into(),
        places: Some(JsonPlaces {
            file: "file".into(),
            line: "line".into(),
            rule: Some("rule".into()),
        }),
    })
}

#[test]
fn json_findings_with_places_give_file_line_and_rule() -> Result<(), Box<dyn Error>> {
    let text = r#"{"scanned":2,"findings":[{"file":"a.ts","line":4,"rule":"x"},{"file":"b.ts","line":9,"rule":"y"}]}"#;
    assert_eq!(
        outcome("json-places", &places_format(), Some(0), Some(text))?,
        Outcome::Findings {
            count: 2,
            locations: vec![at_rule("a.ts", 4, "x"), at_rule("b.ts", 9, "y")]
        }
    );
    assert_eq!(
        outcome(
            "json-places-clean",
            &places_format(),
            Some(0),
            Some(r#"{"scanned":2,"findings":[]}"#)
        )?,
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn json_findings_that_miss_a_place_are_invalid() -> Result<(), Box<dyn Error>> {
    for (case, text) in [
        (
            "no-file",
            r#"{"scanned":1,"findings":[{"line":1,"rule":"x"}]}"#,
        ),
        (
            "no-line",
            r#"{"scanned":1,"findings":[{"file":"a","rule":"x"}]}"#,
        ),
        (
            "no-rule",
            r#"{"scanned":1,"findings":[{"file":"a","line":1}]}"#,
        ),
    ] {
        invalid_with_exit_zero(&format!("json-places-{case}"), &places_format(), Some(text))?;
    }
    Ok(())
}

const OXFMT_CLEAN: &str = "Checking formatting...\n\nAll matched files use the correct format.\nFinished in 0ms on 2 files using 8 threads.\n";
const OXFMT_DIRTY: &str = "Checking formatting...\n\npackages/a/src/x.ts (0ms)\npackages/a/src/y.ts (1ms)\n\nFormat issues found in above 2 files. Run without `--check` to fix.\nFinished in 1ms on 3 files using 8 threads.\n";

fn format_hit(file: &str) -> Location {
    Location {
        file: file.into(),
        line: None,
        rule: Some("format".into()),
    }
}

#[test]
fn oxfmt_clean_report_is_a_pass_and_a_listed_file_is_a_finding() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        outcome("oxfmt-pass", &Format::Oxfmt, Some(0), Some(OXFMT_CLEAN))?,
        Outcome::Pass
    );
    assert_eq!(
        outcome("oxfmt-dirty", &Format::Oxfmt, Some(1), Some(OXFMT_DIRTY))?,
        Outcome::Findings {
            count: 2,
            locations: vec![
                format_hit("packages/a/src/x.ts"),
                format_hit("packages/a/src/y.ts")
            ]
        }
    );
    Ok(())
}

#[test]
fn oxfmt_report_that_is_not_a_finished_check_is_invalid() -> Result<(), Box<dyn Error>> {
    let no_header = OXFMT_CLEAN.replace("Checking formatting...", "Formatting...");
    let no_finish = OXFMT_CLEAN.replace("Finished in 0ms on 2 files using 8 threads.\n", "");
    let zero_files = OXFMT_CLEAN.replace("on 2 files", "on 0 files");
    let wrong_count = OXFMT_DIRTY.replace("above 2 files", "above 3 files");
    let clean_and_dirty = OXFMT_DIRTY.replace(
        "\nFormat issues",
        "All matched files use the correct format.\nFormat issues",
    );
    let stray = OXFMT_CLEAN.replace("\nAll matched", "\nsomething else\nAll matched");
    let error_text = "Checking formatting...\n\n";
    for (case, text) in [
        ("header", no_header.as_str()),
        ("finish", no_finish.as_str()),
        ("zero", zero_files.as_str()),
        ("count", wrong_count.as_str()),
        ("both", clean_and_dirty.as_str()),
        ("stray", stray.as_str()),
        ("error", error_text),
        ("half", half(OXFMT_DIRTY)),
    ] {
        invalid_with_exit_zero(&format!("oxfmt-{case}"), &Format::Oxfmt, Some(text))?;
    }
    invalid_with_exit_zero("oxfmt-missing", &Format::Oxfmt, None)?;
    assert!(is_invalid(&outcome(
        "oxfmt-exit-two",
        &Format::Oxfmt,
        Some(2),
        Some(OXFMT_CLEAN)
    )?));
    Ok(())
}

const TSC_STATS: &str = "Files:             227\nLines:          104966\nMemory used:    43609K\nCheck time:     0.001s\nTotal time:     0.026s\n";
const TSC_ERRORS: &str = "packages/app/src/a.ts(1,33): error TS2305: Module has no exported member 'x'.\npackages/lib/src/b.ts(4,10): error TS2352: Conversion may be a mistake.\n  Type 'string' is not comparable to type 'number'.\nerror TS18003: No inputs were found in config file.\n";

#[test]
fn tsc_clean_run_with_statistics_is_a_pass() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        outcome("tsc-pass", &Format::Tsc, Some(0), Some(TSC_STATS))?,
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn tsc_statistics_that_are_not_numbers_are_invalid_even_with_exit_zero()
-> Result<(), Box<dyn Error>> {
    invalid_with_exit_zero(
        "tsc-nonsense",
        &Format::Tsc,
        Some("Files: nonsense\nTotal time: nonsense\n"),
    )?;
    let one_bad = TSC_STATS.replace("104966", "many");
    invalid_with_exit_zero("tsc-one-bad", &Format::Tsc, Some(one_bad.as_str()))?;
    for (case, text) in [
        (
            "garbage-suffix",
            "Files: 1.5garbage\nTotal time: 2nonsense\n",
        ),
        ("fraction", "Files: 1.5\nTotal time: 0.031s\n"),
        ("count-unit", "Files: 12K\nTotal time: 0.031s\n"),
        ("time-no-unit", "Files: 228\nTotal time: 0.031\n"),
        ("time-whole", "Files: 228\nTotal time: 31s\n"),
        ("time-memory-unit", "Files: 228\nTotal time: 0.031K\n"),
        (
            "memory-no-unit",
            "Files: 228\nMemory used: 44170\nTotal time: 0.031s\n",
        ),
        (
            "memory-fraction",
            "Files: 228\nMemory used: 1.5K\nTotal time: 0.031s\n",
        ),
        (
            "memory-time-unit",
            "Files: 228\nMemory used: 44170s\nTotal time: 0.031s\n",
        ),
        ("unit-letters", "Files: 228\nTotal time: 0.031sx\n"),
        ("sign", "Files: -228\nTotal time: 0.031s\n"),
    ] {
        invalid_with_exit_zero(&format!("tsc-form-{case}"), &Format::Tsc, Some(text))?;
    }
    let real = "Files:             228\nMemory used:    44170K\nTotal time:     0.031s\n";
    assert_eq!(
        outcome("tsc-units", &Format::Tsc, Some(0), Some(real))?,
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn tsc_files_and_total_time_must_come_once_each_in_order_in_every_block()
-> Result<(), Box<dyn Error>> {
    for (case, text) in [
        ("reversed", "Total time: 0.031s\nErrors: 1\nFiles: 228\n"),
        (
            "duplicate-files",
            "Files: 228\nFiles: 229\nTotal time: 0.031s\nTotal time: 0.032s\n",
        ),
        (
            "total-twice-first",
            "Total time: 0.031s\nTotal time: 0.032s\nFiles: 228\nFiles: 229\n",
        ),
        (
            "second-block-reversed",
            "Files: 228\nTotal time: 0.031s\nTotal time: 0.032s\nFiles: 229\n",
        ),
    ] {
        invalid_with_exit_zero(&format!("tsc-order-{case}"), &Format::Tsc, Some(text))?;
    }
    let two_blocks =
        "Files: 228\nErrors: 0\nTotal time: 0.031s\nFiles: 12\nLines: 40\nTotal time: 0.5s\n";
    assert_eq!(
        outcome("tsc-two-blocks", &Format::Tsc, Some(0), Some(two_blocks))?,
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn a_tsc_diagnostic_inside_a_statistics_block_makes_the_run_invalid() -> Result<(), Box<dyn Error>>
{
    let error = "packages/app/src/a.ts(1,33): error TS2305: Module has no exported member 'x'.\n";
    for (case, text) in [
        (
            "between-files-and-total",
            format!("Files: 228\n{error}Total time: 0.031s\n"),
        ),
        (
            "after-files",
            format!("Files: 228\nLines: 40\n{error}Memory used: 44170K\nTotal time: 0.031s\n"),
        ),
        (
            "second-block",
            format!("Files: 228\nTotal time: 0.031s\nFiles: 12\n{error}Total time: 0.5s\n"),
        ),
    ] {
        invalid_with_exit_zero(&format!("tsc-inside-{case}"), &Format::Tsc, Some(&text))?;
    }
    Ok(())
}

#[test]
fn tsc_errors_are_findings_with_file_line_and_code() -> Result<(), Box<dyn Error>> {
    let text = format!("{TSC_ERRORS}{TSC_STATS}");
    assert_eq!(
        outcome("tsc-errors", &Format::Tsc, Some(1), Some(&text))?,
        Outcome::Findings {
            count: 3,
            locations: vec![
                at_rule("packages/app/src/a.ts", 1, "TS2305"),
                at_rule("packages/lib/src/b.ts", 4, "TS2352"),
            ]
        }
    );
    Ok(())
}

#[test]
fn tsc_same_error_from_two_runs_counts_once() -> Result<(), Box<dyn Error>> {
    let one = "packages/lib/src/b.ts(4,10): error TS2352: Conversion may be a mistake.\n";
    let text = format!("{one}{TSC_STATS}{one}{TSC_STATS}");
    assert_eq!(
        outcome("tsc-twice", &Format::Tsc, Some(1), Some(&text))?,
        Outcome::Findings {
            count: 1,
            locations: vec![at_rule("packages/lib/src/b.ts", 4, "TS2352")]
        }
    );
    Ok(())
}

#[test]
fn tsc_output_without_proof_of_a_finished_run_is_invalid() -> Result<(), Box<dyn Error>> {
    let cut = TSC_STATS.replace("Total time:     0.026s\n", "");
    let stray = format!("hello there\n{TSC_STATS}");
    let orphan = format!("  detail with no diagnostic\n{TSC_STATS}");
    for (case, text) in [
        ("empty-stats", ""),
        ("only-diag", "a.ts(1,1): error TS1005: x.\n"),
        ("cut", cut.as_str()),
        ("stray", stray.as_str()),
        ("orphan", orphan.as_str()),
    ] {
        invalid_with_exit_zero(&format!("tsc-{case}"), &Format::Tsc, Some(text))?;
    }
    invalid_with_exit_zero("tsc-missing", &Format::Tsc, None)?;
    assert!(is_invalid(&outcome(
        "tsc-exit-two-no-diagnostic",
        &Format::Tsc,
        Some(2),
        Some(TSC_STATS)
    )?));
    Ok(())
}

#[test]
fn an_empty_report_after_a_tool_usage_error_is_never_a_pass_for_format_or_lint()
-> Result<(), Box<dyn Error>> {
    for (name, format) in [("oxfmt", Format::Oxfmt), ("sarif", Format::Sarif)] {
        for (number, exit) in [Some(0), Some(1), Some(2), None].into_iter().enumerate() {
            let result = outcome(
                &format!("usage-error-{name}-{number}"),
                &format,
                exit,
                Some(""),
            )?;
            assert!(
                is_invalid(&result),
                "{name} with exit {exit:?}: expected invalid, got {result:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn an_oxfmt_failure_report_is_read_only_when_every_line_is_accounted_for() {
    let full = "\n  x Unexpected token\n   ,-[a.ts:1:7]\n 1 | const = = ;\n   :       ^\n   `----\n\n  x Failed to save file: b.ts\n  help: Permission denied (os error 13)\nError occurred when checking code style in the above files.\n";
    let read = hard_eng::report::oxfmt_failures(full);
    assert_eq!(read.map(|failures| failures.len()), Some(2));
    for unread in [
        "",
        "Error occurred when checking code style in the above files.\n",
        "something new\n  x Unexpected token\nError occurred when checking code style in the above files.\n",
        "  x Unexpected token\n",
        "  x Unexpected token\nError occurred when checking code style in the above files.\nextra\n",
    ] {
        assert!(
            hard_eng::report::oxfmt_failures(unread).is_none(),
            "{unread:?}"
        );
    }
}
