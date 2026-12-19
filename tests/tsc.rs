use hard_eng::tsc::{is_source, judge, left_out, lists_files, major, references, split_listing};
use std::path::Path;

fn options(body: &str) -> String {
    format!(r#"{{"compilerOptions":{{{body}}},"files":[]}}"#)
}

#[test]
fn a_strict_config_with_check_js_passes() {
    assert!(judge(&options(r#""strict":true,"checkJs":true"#), false).is_empty());
}

#[test]
fn strict_that_is_off_or_missing_is_refused_by_the_version_default() {
    let off = judge(&options(r#""strict":false,"checkJs":true"#), true);
    assert_eq!(off, vec!["strict is off"]);
    let unset_old = judge(&options(r#""checkJs":true"#), false);
    assert_eq!(
        unset_old,
        vec!["strict is not set, and this compiler version has it off"]
    );
    assert!(judge(&options(r#""checkJs":true"#), true).is_empty());
}

#[test]
fn every_strict_sub_flag_that_is_off_is_named() {
    for flag in [
        "alwaysStrict",
        "noImplicitAny",
        "noImplicitThis",
        "strictBindCallApply",
        "strictBuiltinIteratorReturn",
        "strictFunctionTypes",
        "strictNullChecks",
        "strictPropertyInitialization",
        "useUnknownInCatchVariables",
    ] {
        let body = format!(r#""strict":true,"checkJs":true,"{flag}":false"#);
        assert_eq!(judge(&options(&body), true), vec![format!("{flag} is off")]);
    }
}

#[test]
fn check_js_that_is_off_or_missing_is_refused() {
    assert_eq!(
        judge(&options(r#""strict":true,"checkJs":false"#), true),
        vec!["checkJs is not on"]
    );
    assert_eq!(
        judge(&options(r#""strict":true"#), true),
        vec!["checkJs is not on"]
    );
    assert_eq!(judge("{}", true), vec!["checkJs is not on"]);
}

#[test]
fn no_check_that_is_on_is_refused_and_off_is_fine() {
    assert_eq!(
        judge(
            &options(r#""strict":true,"checkJs":true,"noCheck":true"#),
            true
        ),
        vec!["noCheck is on"]
    );
    assert!(
        judge(
            &options(r#""strict":true,"checkJs":true,"noCheck":false"#),
            true
        )
        .is_empty()
    );
}

#[test]
fn every_problem_is_reported_together() {
    let found = judge(&options(r#""strict":false,"noCheck":true"#), true);
    assert_eq!(
        found,
        vec!["strict is off", "checkJs is not on", "noCheck is on"]
    );
}

#[test]
fn settings_that_are_not_json_are_refused() {
    assert_eq!(
        judge("not json", true),
        vec!["the effective settings cannot be read from the compiler"]
    );
}

#[test]
fn a_source_that_the_compiler_did_not_list_is_named() {
    let root = Path::new("/work/project");
    let listed = "/work/project/pkg/src/a.ts\n/work/project/pkg/src/b.ts\n/lib/lib.d.ts\n";
    let sources: Vec<String> = ["pkg/src/a.ts", "pkg/src/b.ts", "pkg/src/c.test.ts"]
        .map(String::from)
        .to_vec();
    assert_eq!(left_out(root, listed, &sources), vec!["pkg/src/c.test.ts"]);
    assert!(left_out(root, listed, &sources[..2]).is_empty());
}

#[test]
fn source_files_and_versions_are_told_apart() {
    for path in ["a.ts", "a/b.tsx", "x.mjs", "y.cjs", "z.d.ts", "w.js"] {
        assert!(is_source(path), "{path}");
    }
    for path in ["a.json", "README.md", "Makefile", "a.ts.map"] {
        assert!(!is_source(path), "{path}");
    }
    assert_eq!(major("7.0.2"), Some(7));
    assert_eq!(major("unknown"), None);
}

#[test]
fn the_references_of_a_settings_report_are_read_in_order_and_other_reports_have_none() {
    let shown = r#"{"compilerOptions":{},"references":[{"path":"./a.json"},{"path":"./lib","circular":true}]}"#;
    assert_eq!(references(shown), vec!["./a.json", "./lib"]);
    assert!(references(r#"{"compilerOptions":{},"files":["./a.ts"]}"#).is_empty());
    assert!(references("not json").is_empty());
}

#[test]
fn a_settings_report_lists_files_only_when_its_files_list_is_not_empty() {
    assert!(lists_files(r#"{"files":["./a.ts"]}"#));
    assert!(!lists_files(r#"{"files":[]}"#));
    assert!(!lists_files(
        r#"{"compilerOptions":{},"references":[{"path":"./a"}]}"#
    ));
    assert!(!lists_files("not json"));
}

#[test]
fn a_key_that_writes_a_file_although_no_emit_is_asked_is_named() {
    let shown = options(r#""strict":true,"checkJs":true,"generateTrace":"./trace""#);
    let problems = judge(&shown, true);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].starts_with("generateTrace is set"),
        "{problems:?}"
    );
}

#[test]
fn a_file_list_is_split_from_the_diagnostics_and_the_statistics() {
    let output = "src/a.ts(1,14): error TS2322: Type 'string' is not assignable.\n  detail line\n/lib/lib.d.ts\n/p/src/a.ts\nFiles: 2\nTotal time: 0.1s\n/abs/outside.ts(1,1): error TS1005: x\n";
    let (files, rest) = split_listing(output);
    assert_eq!(files, "/lib/lib.d.ts\n/p/src/a.ts");
    assert_eq!(
        rest,
        "src/a.ts(1,14): error TS2322: Type 'string' is not assignable.\n  detail line\nFiles: 2\nTotal time: 0.1s\n/abs/outside.ts(1,1): error TS1005: x\n"
    );
}

#[test]
fn a_file_name_that_looks_like_a_finding_part_stays_in_the_file_list() {
    let output = "/p/src/error TS.ts\n/p/src/error TS2322.ts\n/p/src/a (1,2): error TS.ts\nerror TS2688: Cannot find type definition file for 'x'.\n/p/src/b.ts(3,4): error TS2322: Type 'string' is not assignable.\nFiles: 2\n";
    let (files, rest) = split_listing(output);
    assert_eq!(
        files,
        "/p/src/error TS.ts\n/p/src/error TS2322.ts\n/p/src/a (1,2): error TS.ts"
    );
    assert_eq!(
        rest,
        "error TS2688: Cannot find type definition file for 'x'.\n/p/src/b.ts(3,4): error TS2322: Type 'string' is not assignable.\nFiles: 2\n"
    );
}
