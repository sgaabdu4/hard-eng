mod scratch;
mod support;

use hard_eng::report::{CaseEnd, Format, JsonPlaces, JsonSpec, JsonType, Location, Outcome, read};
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
        message: None,
    }
}

fn at_rule(file: &str, line: u32, rule: &str) -> Location {
    Location {
        rule: Some(rule.into()),
        ..at(file, line)
    }
}

fn told(place: Location, message: &str) -> Location {
    Location {
        message: Some(message.into()),
        ..place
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
<testsuites><testsuite name="s" tests="2" failures="0" errors="0" skipped="0"><testcase classname="a.B" file="one" name="one"/><testcase classname="a.B" file="two" name="two"/></testsuite></testsuites>"#;
const JUNIT_FAILING: &str = r#"<testsuites><testsuite name="s" tests="3" failures="1" errors="1" skipped="0"><testcase classname="a.B" file="one" name="one"/><testcase classname="a.B" name="two" file="src/a.ts" line="7"><failure message="no"/></testcase><testcase classname="a.B" name="three"><error message="boom"/></testcase></testsuite></testsuites>"#;
const JUNIT_SKIPPED: &str = r#"<testsuites><testsuite name="s" tests="2" failures="0" errors="0" skipped="1"><testcase classname="a.B" file="one" name="one"/><testcase classname="a.B" file="two" name="two"><skipped/></testcase></testsuite></testsuites>"#;

fn junit(needed: &[&str]) -> Format {
    Format::Junit {
        folder: String::new(),
        needed: needed.iter().map(|name| (*name).to_owned()).collect(),
    }
}

#[test]
fn junit_case_names_cannot_stand_in_for_discovered_files() -> Result<(), Box<dyn Error>> {
    let report =
        r#"<testsuite tests="1"><testcase name="two.test.ts" file="one.test.ts"/></testsuite>"#;
    invalid_with_exit_zero("junit-file", &junit(&["two.test.ts"]), Some(report))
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
                locations: vec![told(at_rule("src/a.ts", 7, "failed test: two"), "no")]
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
    assert!(matches!(result, Outcome::Findings { count: 1, .. }));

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
fn junit_two_cases_with_one_name_cannot_hide_a_skipped_file() -> Result<(), Box<dyn Error>> {
    let shared = r#"<testsuites><testsuite name="s" tests="2" skipped="1"><testcase file="a.ts" name="one"/><testcase file="b.ts" name="one"><skipped/></testcase></testsuite></testsuites>"#;
    invalid_with_exit_zero("junit-shared-name", &junit(&["a.ts", "b.ts"]), Some(shared))?;
    let result = outcome(
        "junit-shared-qualified",
        &junit(&["a.ts"]),
        Some(0),
        Some(shared),
    )?;
    assert!(matches!(result, Outcome::Findings { count: 1, .. }));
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
    let result = outcome("junit-skip", &junit(&["one"]), Some(0), Some(JUNIT_SKIPPED))?;
    assert!(matches!(result, Outcome::Findings { count: 1, .. }));
    assert_eq!(
        outcome(
            "junit-needed-file",
            &junit(&["two"]),
            Some(0),
            Some(JUNIT_CLEAN)
        )?,
        Outcome::Pass
    );
    Ok(())
}

const LCOV_CLEAN: &str =
    "TN:\nSF:src/a.ts\nFN:1,main\nFNDA:1,main\nDA:1,1\nDA:2,3\nLF:2\nLH:2\nend_of_record\n";
const LCOV_UNCOVERED: &str = "TN:\nSF:src/a.ts\nDA:1,1\nDA:2,0\nDA:3,0\nLF:3\nLH:1\nend_of_record\nSF:src/b.ts\nDA:9,4\nend_of_record\n";

#[test]
fn lcov_whole_report_with_no_finding_is_a_pass() -> Result<(), Box<dyn Error>> {
    let records = lcov_records(Some(LCOV_CLEAN), &["src/a.ts"]).map_err(|e| format!("{e:?}"))?;
    assert_eq!(records[0].lines, [(1, 1), (2, 3)]);
    Ok(())
}

fn lcov_records(
    text: Option<&str>,
    expected: &[&str],
) -> Result<Vec<hard_eng::report::LcovFile>, hard_eng::report::LcovError> {
    let names = expected.iter().map(|name| (*name).to_owned()).collect();
    hard_eng::report::lcov_files(
        std::path::Path::new("/"),
        text.into_iter().map(|s| ("", s.as_bytes())),
        &names,
    )
}

#[test]
fn lcov_uncovered_lines_are_the_findings() -> Result<(), Box<dyn Error>> {
    let records = lcov_records(Some(LCOV_UNCOVERED), &["src/a.ts", "src/b.ts"])
        .map_err(|e| format!("{e:?}"))?;
    let uncovered: Vec<_> = records
        .iter()
        .flat_map(|r| {
            r.lines
                .iter()
                .filter(|(_, hits)| *hits == 0)
                .map(|(line, _)| at(&r.file, *line))
        })
        .collect();
    assert_eq!(uncovered, [at("src/a.ts", 2), at("src/a.ts", 3)]);
    Ok(())
}

#[test]
fn lcov_partial_reports_are_invalid_even_with_exit_zero() {
    use hard_eng::report::LcovError;

    let expected = ["src/a.ts", "src/b.ts"];
    assert!(lcov_records(Some(LCOV_UNCOVERED), &expected).is_ok());
    for (text, reason) in [
        (
            LCOV_UNCOVERED
                .trim_end_matches("end_of_record\n")
                .to_owned(),
            "the last record has no end_of_record",
        ),
        (
            LCOV_UNCOVERED.replacen("end_of_record\n", "", 1),
            "a record starts before the last one has end_of_record",
        ),
        (
            LCOV_UNCOVERED.replace("DA:2,0", "DA:2,"),
            "bad DA line: DA:2,",
        ),
        (
            LCOV_UNCOVERED.replace("LH:1\n", ""),
            "the line totals are incomplete",
        ),
    ] {
        let result = lcov_records(Some(&text), &expected);
        assert!(
            matches!(&result, Err(LcovError::Invalid(why)) if why == reason),
            "{text}: {result:?}"
        );
    }
    assert!(matches!(
        lcov_records(Some(LCOV_CLEAN), &expected),
        Err(LcovError::Missing { files, .. }) if files.len() == 1 && files.contains("src/b.ts")
    ));
}

#[test]
fn lcov_bad_reports_are_invalid_even_with_exit_zero() {
    let no_end = LCOV_CLEAN.replace("end_of_record\n", "");
    let second_without_end = format!("{LCOV_CLEAN}SF:src/b.ts\nDA:1,1\n");
    let wrong_found = LCOV_CLEAN.replace("LF:2", "LF:5");
    let wrong_hit = LCOV_CLEAN.replace("LH:2", "LH:1");
    let bad_da = LCOV_CLEAN.replace("DA:2,3", "DA:two,3");
    for text in [
        "not a report\n",
        &no_end,
        &second_without_end,
        &wrong_found,
        &wrong_hit,
        &bad_da,
        "TN:\n",
        "",
    ] {
        assert!(lcov_records(Some(text), &["src/a.ts"]).is_err(), "{text}");
    }
    assert!(lcov_records(None, &["src/a.ts"]).is_err());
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
fn a_json_finding_with_places_keeps_its_message_and_one_that_is_no_text_is_refused()
-> Result<(), Box<dyn Error>> {
    let text =
        r#"{"scanned":1,"findings":[{"file":"a.ts","line":4,"rule":"x","message":"3 of 4"}]}"#;
    assert_eq!(
        outcome("json-message", &places_format(), Some(0), Some(text))?,
        Outcome::Findings {
            count: 1,
            locations: vec![told(at_rule("a.ts", 4, "x"), "3 of 4")]
        }
    );
    let text = r#"{"scanned":1,"findings":[{"file":"a.ts","line":4,"rule":"x","message":3}]}"#;
    invalid_with_exit_zero("json-message-number", &places_format(), Some(text))?;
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

#[test]
fn lint_needs_every_file_and_rule_and_a_location_for_every_diagnostic() -> Result<(), Box<dyn Error>>
{
    let one = serde_json::json!({"filename":"a.ts","code":"eslint(no-var)","labels":[{"span":{"line":4}}]});
    let pinned: serde_json::Value = serde_json::from_str(hard_eng::check::LINT_SETTINGS)?;
    let rules = pinned["rules"].as_object().ok_or("no rules")?.len();
    let good = serde_json::json!({"number_of_files":1,"number_of_rules":rules,"diagnostics":[one]});
    let format = Format::BunLint(1);
    assert_eq!(
        outcome("lint-hit", &format, Some(1), Some(&good.to_string()))?,
        Outcome::Findings {
            count: 1,
            locations: vec![at_rule("a.ts", 4, "eslint(no-var)")]
        }
    );
    for (message, help, said) in [
        ("It is old", Some("Use const."), "It is old. Use const."),
        ("It is old.", Some("Use const."), "It is old. Use const."),
        ("It is old", None, "It is old"),
    ] {
        let mut full = good.clone();
        full["diagnostics"][0]["message"] = message.into();
        full["diagnostics"][0]["help"] = help.into();
        assert_eq!(
            outcome("lint-said", &format, Some(1), Some(&full.to_string()))?,
            Outcome::Findings {
                count: 1,
                locations: vec![told(at_rule("a.ts", 4, "eslint(no-var)"), said)]
            }
        );
    }
    for (name, path, value) in [
        ("file", "/number_of_files", serde_json::json!(0)),
        ("rule", "/number_of_rules", serde_json::json!(136)),
        (
            "line",
            "/diagnostics/0/labels/0/span/line",
            serde_json::json!(0),
        ),
        ("name", "/diagnostics/0/filename", serde_json::json!("")),
        ("diagnostics", "/diagnostics", serde_json::Value::Null),
    ] {
        let mut bad = good.clone();
        *bad.pointer_mut(path).ok_or("missing field")? = value;
        invalid_with_exit_zero(&format!("lint-{name}"), &format, Some(&bad.to_string()))?;
    }
    Ok(())
}

const FMT_CLEAN: &str = "All 2 files are formatted.\n";
const FMT_DIRTY: &str =
    "packages/a/src/x.ts\npackages/a/src/y.ts\n2 files need formatting. Run bun fmt to fix them.\n";

fn format_hit(file: &str) -> Location {
    Location {
        file: file.into(),
        line: None,
        rule: Some("format".into()),
        message: Some(
            "not in the standard format. `hard-eng format` with the same --base repairs it".into(),
        ),
    }
}

#[test]
fn bun_fmt_clean_report_is_a_pass_and_a_listed_file_is_a_finding() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        outcome("bun_fmt-pass", &Format::BunFmt(2), Some(0), Some(FMT_CLEAN))?,
        Outcome::Pass
    );
    assert_eq!(
        outcome(
            "bun_fmt-dirty",
            &Format::BunFmt(2),
            Some(1),
            Some(FMT_DIRTY)
        )?,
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
fn bun_fmt_report_that_is_not_a_finished_check_is_invalid() -> Result<(), Box<dyn Error>> {
    let no_header = FMT_CLEAN.replace("All ", "");
    let no_finish = FMT_DIRTY.replace("2 files need formatting. Run bun fmt to fix them.", "");
    let zero_files = FMT_CLEAN.replace("2 files", "0 files");
    let wrong_count = FMT_DIRTY.replace("2 files", "3 files");
    let clean_and_dirty = format!("{FMT_DIRTY}{FMT_CLEAN}");
    let stray = format!("something else\n{FMT_CLEAN}");
    let error_text = "Could not check 2 files.\n";
    for (case, text) in [
        ("header", no_header.as_str()),
        ("finish", no_finish.as_str()),
        ("zero", zero_files.as_str()),
        ("count", wrong_count.as_str()),
        ("both", clean_and_dirty.as_str()),
        ("stray", stray.as_str()),
        ("error", error_text),
        ("half", half(FMT_DIRTY)),
    ] {
        invalid_with_exit_zero(&format!("bun_fmt-{case}"), &Format::BunFmt(2), Some(text))?;
    }
    invalid_with_exit_zero("bun_fmt-missing", &Format::BunFmt(2), None)?;
    assert!(is_invalid(&outcome(
        "bun_fmt-exit-two",
        &Format::BunFmt(2),
        Some(2),
        Some(FMT_CLEAN)
    )?));
    Ok(())
}

const TSC_STATS: &str = "✓ No type errors in 227 files [26.00ms]\n";
const TSC_ERRORS: &str = "packages/app/src/a.ts(1,33): error TS2305: Module has no exported member 'x'.\npackages/lib/src/b.ts(4,10): error TS2352: Conversion may be a mistake.\n  Type 'string' is not comparable to type 'number'.\nerror TS18003: No inputs were found in config file.\n";

#[test]
fn tsc_clean_run_with_statistics_is_a_pass() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        outcome("tsc-pass", &Format::BunCheck, Some(0), Some(TSC_STATS))?,
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn tsc_statistics_that_are_not_numbers_are_invalid_even_with_exit_zero()
-> Result<(), Box<dyn Error>> {
    invalid_with_exit_zero(
        "tsc-nonsense",
        &Format::BunCheck,
        Some("Files: nonsense\nTotal time: nonsense\n"),
    )?;
    let one_bad = TSC_STATS.replace("227", "many");
    invalid_with_exit_zero("tsc-one-bad", &Format::BunCheck, Some(one_bad.as_str()))?;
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
        invalid_with_exit_zero(&format!("tsc-form-{case}"), &Format::BunCheck, Some(text))?;
    }
    let real = "✓ No type errors in 228 files [0.031s]\n";
    assert_eq!(
        outcome("tsc-units", &Format::BunCheck, Some(0), Some(real))?,
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn file_count_and_time_are_required_in_every_type_summary() -> Result<(), Box<dyn Error>> {
    for (case, text) in [
        ("wrong-order", "✓ No type errors [12.00ms] in 1 file\n"),
        ("missing-files", "✓ No type errors in [12.00ms]\n"),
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
        invalid_with_exit_zero(&format!("tsc-order-{case}"), &Format::BunCheck, Some(text))?;
    }
    let two_blocks =
        "✓ No type errors in 228 files [0.031s]\n✓ No type errors in 12 files [0.5s]\n";
    assert_eq!(
        outcome(
            "tsc-two-blocks",
            &Format::BunCheck,
            Some(0),
            Some(two_blocks)
        )?,
        Outcome::Pass
    );
    Ok(())
}

#[test]
fn type_errors_must_match_each_summary() -> Result<(), Box<dyn Error>> {
    let error = "packages/app/src/a.ts(1,33): error TS2305: Module has no exported member 'x'.\n";
    for (case, text) in [
        ("wrong-number", format!("{error}{TSC_STATS}")),
        (
            "missing-error",
            "Found 1 error in 1 file, checked 1 file [0.01s]\n".to_owned(),
        ),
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
        invalid_with_exit_zero(
            &format!("tsc-inside-{case}"),
            &Format::BunCheck,
            Some(&text),
        )?;
    }
    Ok(())
}

#[test]
fn tsc_errors_are_findings_with_file_line_and_code() -> Result<(), Box<dyn Error>> {
    let text = format!("{TSC_ERRORS}Found 3 errors in 2 files, checked 227 files [24.82ms]\n");
    assert_eq!(
        outcome("tsc-errors", &Format::BunCheck, Some(1), Some(&text))?,
        Outcome::Findings {
            count: 3,
            locations: vec![
                told(
                    at_rule("packages/app/src/a.ts", 1, "TS2305"),
                    "Module has no exported member 'x'."
                ),
                told(
                    at_rule("packages/lib/src/b.ts", 4, "TS2352"),
                    "Conversion may be a mistake."
                ),
            ]
        }
    );
    Ok(())
}

#[test]
fn tsc_counts_of_a_thousand_and_more_are_read() -> Result<(), Box<dyn Error>> {
    let error = |line: usize| format!("src/b.ts({line},1): error TS2352: A mistake.\n");
    let errors: String = (1..=1001).map(error).collect();
    let text = |found: &str| {
        format!("{errors}Found {found} errors in 1 file, checked 1,227 files [2.03s]\n")
    };
    let read = outcome(
        "tsc-thousand",
        &Format::BunCheck,
        Some(1),
        Some(&text("1,001")),
    )?;
    assert!(
        matches!(read, Outcome::Findings { count: 1001, .. }),
        "{read:?}"
    );
    for found in ["1,002", "1,0,01", "01,001"] {
        let read = outcome(
            "tsc-thousand",
            &Format::BunCheck,
            Some(1),
            Some(&text(found)),
        )?;
        assert!(matches!(read, Outcome::Invalid(_)), "{found}: {read:?}");
    }
    Ok(())
}

#[test]
fn tsc_same_error_from_two_runs_counts_once() -> Result<(), Box<dyn Error>> {
    let one = "packages/lib/src/b.ts(4,10): error TS2352: Conversion may be a mistake.\n";
    let text = format!("{one}Found 1 error in 1 file, checked 1 file [0.03s]\n").repeat(2);
    assert_eq!(
        outcome("tsc-twice", &Format::BunCheck, Some(1), Some(&text))?,
        Outcome::Findings {
            count: 1,
            locations: vec![told(
                at_rule("packages/lib/src/b.ts", 4, "TS2352"),
                "Conversion may be a mistake."
            )]
        }
    );
    Ok(())
}

#[test]
fn tsc_output_without_proof_of_a_finished_run_is_invalid() -> Result<(), Box<dyn Error>> {
    let cut = TSC_STATS.replace(" [26.00ms]\n", "");
    let stray = format!("hello there\n{TSC_STATS}");
    let orphan = format!("  detail with no diagnostic\n{TSC_STATS}");
    for (case, text) in [
        ("empty-stats", ""),
        ("only-diag", "a.ts(1,1): error TS1005: x.\n"),
        ("cut", cut.as_str()),
        ("stray", stray.as_str()),
        ("orphan", orphan.as_str()),
    ] {
        invalid_with_exit_zero(&format!("tsc-{case}"), &Format::BunCheck, Some(text))?;
    }
    invalid_with_exit_zero("tsc-missing", &Format::BunCheck, None)?;
    assert!(is_invalid(&outcome(
        "tsc-exit-two-no-diagnostic",
        &Format::BunCheck,
        Some(2),
        Some(TSC_STATS)
    )?));
    Ok(())
}

#[test]
fn an_empty_report_after_a_tool_usage_error_is_never_a_pass_for_format_or_lint()
-> Result<(), Box<dyn Error>> {
    for (name, format) in [("bun_fmt", Format::BunFmt(2)), ("sarif", Format::Sarif)] {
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

fn field_faults(text: &str, paths: &[&str]) -> Result<Vec<String>, Box<dyn Error>> {
    let original: serde_json::Value = serde_json::from_str(text)?;
    let mut faults = Vec::new();
    for path in paths {
        let (parent, key) = path.rsplit_once('/').ok_or("field pointer")?;
        for wrong in [false, true] {
            let mut value = original.clone();
            let fields = value
                .pointer_mut(parent)
                .and_then(serde_json::Value::as_object_mut)
                .ok_or("object")?;
            fields.remove(key).ok_or("required key")?;
            if wrong {
                fields.insert(key.to_owned(), serde_json::Value::Null);
            }
            faults.push(value.to_string());
        }
    }
    Ok(faults)
}

#[test]
fn generated_report_damage_is_invalid_even_at_zero() -> Result<(), Box<dyn Error>> {
    let sarif = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"tool"}},"invocations":[{"executionSuccessful":true}],"results":[]}]}"#;
    let junit_text = r#"<testsuite tests="2" errors="0" failures="0" skipped="0"><testcase name="one" file="a.test.ts" line="1"/><testcase name="two" file="b.test.ts" line="2"/></testsuite>"#;
    let lcov =
        "SF:a.ts\nDA:1,1\nLF:1\nLH:1\nend_of_record\nSF:b.ts\nDA:2,1\nLF:1\nLH:1\nend_of_record";
    let json = r#"{"changed_lines":2,"findings":[{"file":"a","line":1,"rule":"x"},{"file":"b","line":2,"rule":"y"}]}"#;
    let mut xml_faults = Vec::new();
    for attr in ["tests=\"2\"", "name=\"one\"", "name=\"two\""] {
        xml_faults.push(junit_text.replace(attr, ""));
    }
    for attr in ["tests", "errors", "failures", "skipped", "line"] {
        xml_faults.push(junit_text.replace(&format!("{attr}=\""), &format!("{attr}=\"x")));
    }
    for (name, file) in [("one", "a.test.ts"), ("two", "b.test.ts")] {
        let case = format!(
            "<testcase name=\"{name}\" file=\"{file}\" line=\"{}\"/>",
            if name == "one" { 1 } else { 2 }
        );
        xml_faults.push(
            junit_text
                .replace(&case, "")
                .replace("tests=\"2\"", "tests=\"1\""),
        );
        xml_faults.push(
            junit_text
                .replace(
                    &case,
                    &format!("<testcase name=\"{name}\" file=\"{file}\"><skipped/></testcase>"),
                )
                .replace("skipped=\"0\"", "skipped=\"1\""),
        );
        xml_faults.push(
            junit_text
                .replace(
                    &case,
                    &format!(
                        "<testcase name=\"{name}\"/><testcase name=\"{name}\"><failure/></testcase>"
                    ),
                )
                .replace("tests=\"2\"", "tests=\"3\"")
                .replace("failures=\"0\"", "failures=\"1\""),
        );
        let repeated = junit_text
            .replace(
                &case,
                &format!("{case}<testcase name=\"{name}\"><failure/></testcase>"),
            )
            .replace("tests=\"2\"", "tests=\"3\"")
            .replace("failures=\"0\"", "failures=\"1\"");
        assert_eq!(
            outcome(
                "junit-repeated",
                &junit(&["a.test.ts", "b.test.ts"]),
                Some(0),
                Some(&repeated)
            )?,
            Outcome::Findings {
                count: 1,
                locations: vec![]
            },
            "{repeated}"
        );
        xml_faults.push(junit_text.replace(&format!("name=\"{name}\""), "name=\"\""));
    }
    xml_faults.push(format!("{junit_text}{junit_text}"));
    let mut line_faults = Vec::new();
    for (i, line) in lcov.lines().enumerate() {
        for contents in ["", "bad"] {
            let replacement = match (line.split_once(':'), contents) {
                (Some((key, _)), "bad") => {
                    format!("{key}:{}", if key == "SF" { "" } else { "bad" })
                }
                _ => contents.to_string(),
            };
            line_faults.push(
                lcov.lines()
                    .enumerate()
                    .map(|(j, v)| if i == j { &replacement } else { v })
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
    }
    for bad in [
        "DA:0,1",
        "DA:1,bad",
        "DA:1,1,,bad",
        "DA:1,1\nDA:1,1\nLF:2\nLH:2",
    ] {
        line_faults.push(lcov.replacen("DA:1,1", bad, 1));
    }
    type Reader = fn(&std::path::Path) -> Outcome;
    let reports = [
        (
            (|path: &std::path::Path| read(&Format::Sarif, Some(0), path)) as Reader,
            sarif,
            field_faults(
                sarif,
                &[
                    "/version",
                    "/runs",
                    "/runs/0/tool",
                    "/runs/0/tool/driver",
                    "/runs/0/tool/driver/name",
                    "/runs/0/results",
                    "/runs/0/invocations/0/executionSuccessful",
                ],
            )?,
        ),
        (
            |path| read(&junit(&["a.test.ts", "b.test.ts"]), Some(0), path),
            junit_text,
            xml_faults,
        ),
        (
            |path| match lcov_records(
                std::fs::read_to_string(path).ok().as_deref(),
                &["a.ts", "b.ts"],
            ) {
                Ok(_) => Outcome::Pass,
                Err(e) => Outcome::Invalid(format!("{e:?}")),
            },
            lcov,
            line_faults,
        ),
        (
            hard_eng::covered::read_evidence,
            json,
            field_faults(
                json,
                &[
                    "/changed_lines",
                    "/findings",
                    "/findings/0/file",
                    "/findings/0/line",
                    "/findings/0/rule",
                    "/findings/1/file",
                    "/findings/1/line",
                    "/findings/1/rule",
                ],
            )?,
        ),
    ];
    let path = scratch("report-sweep")?.join("report");
    let mut accepted = Vec::new();
    for (index, (reader, source, faults)) in reports.iter().enumerate() {
        if path.exists() {
            std::fs::remove_file(&path)?;
        }
        assert!(is_invalid(&reader(&path)));
        std::fs::write(&path, source)?;
        let whole = reader(&path);
        if index == 3 {
            assert!(matches!(whole, Outcome::Findings { count: 2, .. }));
        } else {
            assert_eq!(whole, Outcome::Pass);
        }
        let mut broken = faults.clone();
        broken.extend((0..source.len()).filter_map(|cut| source.get(..cut).map(str::to_owned)));
        broken.extend(
            reports
                .iter()
                .filter(|(_, body, _)| body != source)
                .map(|(_, body, _)| body.to_string()),
        );
        println!(
            "format {index}, {} cuts, {} field cases, {} invalid reports",
            source.len(),
            faults.len(),
            broken.len() + 1
        );
        for input in broken {
            std::fs::write(&path, &input)?;
            if !is_invalid(&reader(&path)) {
                accepted.push((index, input));
            }
        }
    }
    assert!(accepted.is_empty(), "{accepted:?}");
    Ok(())
}

#[test]
fn each_case_of_a_junit_report_tells_its_name_and_its_end() {
    let text = r#"<testsuites tests="5" failures="2" errors="1" skipped="1"><testsuite tests="5" failures="2" errors="1" skipped="1">
<testcase name="a &amp; b"/>
<testcase name="fails"><failure type="AssertionError"/></testcase>
<testcase name="no type"><failure/></testcase>
<testcase name="broken"><error type="AssertionError"/></testcase>
<testcase name="waits"><skipped/></testcase>
</testsuite></testsuites>"#;
    let named = |name: &str, end| (name.to_owned(), end);
    assert_eq!(
        hard_eng::report::junit_cases(text),
        Ok(vec![
            named("a & b", CaseEnd::Passed),
            named("fails", CaseEnd::Failed(Some("AssertionError".into()))),
            named("no type", CaseEnd::Failed(None)),
            named("broken", CaseEnd::Failed(None)),
            named("waits", CaseEnd::Skipped),
        ])
    );
    let cut = text.replace("</testsuites>", "");
    assert!(hard_eng::report::junit_cases(&cut).is_err());
}

#[test]
fn a_sarif_result_and_an_analyzer_diagnostic_keep_their_message() -> Result<(), Box<dyn Error>> {
    let sarif = SARIF_TWO.replace(
        "\"ruleId\":\"r1\"",
        "\"ruleId\":\"r1\",\"message\":{\"text\":\"It is unsafe.\"}",
    );
    assert_eq!(
        outcome("sarif-said", &Format::Sarif, Some(1), Some(&sarif))?,
        Outcome::Findings {
            count: 2,
            locations: vec![told(at_rule("src/a.ts", 3, "r1"), "It is unsafe.")]
        }
    );
    let analyzer = serde_json::json!({"version": 1, "diagnostics": [{
        "code": "unused_import",
        "location": {"file": "lib/a.dart", "range": {"start": {"line": 2}}},
        "problemMessage": "Unused import: 'b.dart'.",
        "correctionMessage": "Try removing the import directive.",
    }]});
    assert_eq!(
        outcome(
            "analyzer-said",
            &Format::DartAnalyzer,
            Some(2),
            Some(&analyzer.to_string())
        )?,
        Outcome::Findings {
            count: 1,
            locations: vec![told(
                at_rule("lib/a.dart", 2, "unused_import"),
                "Unused import: 'b.dart'. Try removing the import directive."
            )]
        }
    );
    Ok(())
}

#[test]
fn the_note_about_missing_types_of_bun_stands_beside_type_errors_only() -> Result<(), Box<dyn Error>>
{
    const NOTE: &str = "note: Bun's type definitions (console, fetch, Bun, bun:test) are not installed. Run: bun add -d @types/bun\n";
    let error = "src/a.test.mjs(1,22): error TS2307: Cannot find module 'bun:test' or its corresponding type declarations.\n";
    const LEFT_OUT: &str = "note: Bun's type definitions (console, fetch, Bun, bun:test) are installed, but tsconfig.json does not include them. Add to compilerOptions: \"types\": [\"bun\"]\n";
    for (note, step) in [
        (NOTE, "bun add -d @types/bun"),
        (LEFT_OUT, "Add bun to the types"),
    ] {
        let failed = format!("{error}{note}Found 1 error, checked 304 files [817.21ms]\n");
        let judged = outcome("tsc-note", &Format::BunCheck, Some(1), Some(&failed))?;
        let Outcome::Findings { count, locations } = &judged else {
            return Err(format!("the errors are no answer: {judged:?}").into());
        };
        assert_eq!(*count, 1);
        let said = locations.first().and_then(|place| place.message.as_deref());
        assert!(said.is_some_and(|said| said.contains(step)), "{said:?}");
    }
    for (case, text) in [
        ("alone", format!("{NOTE}{TSC_STATS}")),
        (
            "other",
            format!("{error}note: another one\nFound 1 error, checked 304 files [8.21ms]\n"),
        ),
        (
            "late",
            format!("{error}Found 1 error, checked 304 files [8.21ms]\n{NOTE}"),
        ),
    ] {
        let judged = outcome(
            &format!("tsc-note-{case}"),
            &Format::BunCheck,
            Some(1),
            Some(&text),
        )?;
        assert!(is_invalid(&judged), "{case}: {judged:?}");
    }
    Ok(())
}
