mod scratch;
mod support;

use hard_eng::dart_cover::{self, Coverage};
use hard_eng::git::{Added, AddedLine};
use hard_eng::report::{Location, Outcome};
use scratch::scratch;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::PathBuf;
use support::write;

const APP: &str = include_str!("fixtures/dart/app.dart");
const LCOV: &str = include_str!("fixtures/dart/app.lcov");
const UNCOVERED: &str = "no test reaches this line";
const NOT_LOADED: &str = "no test loads this file";

type Fine = Result<(), Box<dyn Error>>;

fn packages(folders: &[&str]) -> BTreeSet<String> {
    folders.iter().map(|folder| (*folder).to_owned()).collect()
}

fn added(files: &[(&str, &[u32])]) -> Added {
    let lines = files.iter().flat_map(|(path, lines)| {
        lines.iter().map(|line| AddedLine {
            path: (*path).to_owned(),
            line: *line,
            text: String::new(),
        })
    });
    Added {
        lines: lines.collect(),
        unknown: Vec::new(),
    }
}

fn project(case: &str, files: &[(&str, &str)]) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch(case)?.canonicalize()?;
    for (path, text) in files {
        write(&root, path, text)?;
    }
    Ok(root)
}

fn judged(case: &str, files: &[(&str, &str)], changed: &Added) -> Result<Coverage, Box<dyn Error>> {
    let root = project(case, files)?;
    let lcov = LCOV.replace("/work/app", root.to_str().ok_or("path")?);
    Ok(dart_cover::judge(
        &root,
        &packages(&[""]),
        changed,
        &[("", lcov.as_bytes())],
    ))
}

fn rules(coverage: &Coverage) -> Vec<(String, u32, String)> {
    match &coverage.outcome {
        Outcome::Findings { locations, .. } => locations
            .iter()
            .map(|at| {
                (
                    at.file.clone(),
                    at.line.unwrap_or_default(),
                    at.rule.clone().unwrap_or_default(),
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn one(file: &str, line: u32, rule: &str) -> Outcome {
    Outcome::Findings {
        count: 1,
        locations: vec![Location {
            file: file.into(),
            line: Some(line),
            rule: Some(rule.into()),
        }],
    }
}

#[test]
fn changed_lines_that_tests_reach_pass() -> Fine {
    let changed = added(&[("lib/app.dart", &[1, 2, 11, 12, 13])]);
    let coverage = judged("dart-cover-pass", &[("lib/app.dart", APP)], &changed)?;
    assert_eq!(coverage.outcome, Outcome::Pass);
    assert!(coverage.uncovered.is_empty() && coverage.absent.is_empty());
    Ok(())
}

#[test]
fn changed_lines_that_no_test_reaches_are_given_per_file() -> Fine {
    let all: Vec<u32> = (1..=16).collect();
    let changed = added(&[("lib/app.dart", &all)]);
    let coverage = judged("dart-cover-uncovered", &[("lib/app.dart", APP)], &changed)?;
    let expected = BTreeMap::from([("lib/app.dart".to_owned(), vec![3, 4, 5, 6, 8])]);
    assert_eq!(coverage.uncovered, expected);
    assert_eq!(rules(&coverage).len(), 5);
    assert!(
        rules(&coverage)
            .iter()
            .all(|(_, _, rule)| rule == UNCOVERED)
    );
    Ok(())
}

#[test]
fn a_line_dart_does_not_list_in_a_function_that_never_ran_is_uncovered() -> Fine {
    let changed = added(&[("lib/app.dart", &[8])]);
    let coverage = judged("dart-cover-unlisted", &[("lib/app.dart", APP)], &changed)?;
    assert_eq!(coverage.outcome, one("lib/app.dart", 8, UNCOVERED));
    Ok(())
}

#[test]
fn a_comment_or_a_brace_in_a_function_that_never_ran_is_no_finding() -> Fine {
    let source = APP.replace("  var total = 0;", "  // start at none");
    let changed = added(&[("lib/app.dart", &[2, 4, 7, 9])]);
    let coverage = judged("dart-cover-comment", &[("lib/app.dart", &source)], &changed)?;
    assert_eq!(coverage.outcome, Outcome::Pass);
    Ok(())
}

#[test]
fn a_changed_file_the_report_does_not_list_is_named_and_never_passed() -> Fine {
    let files = [
        ("lib/app.dart", APP),
        ("lib/other.dart", "\nint two() => 2;\n"),
    ];
    let changed = added(&[("lib/app.dart", &[1]), ("lib/other.dart", &[2])]);
    let coverage = judged("dart-cover-absent", &files, &changed)?;
    assert_eq!(
        coverage.absent,
        BTreeSet::from(["lib/other.dart".to_owned()])
    );
    assert!(coverage.uncovered.is_empty());
    assert_eq!(coverage.outcome, one("lib/other.dart", 2, NOT_LOADED));
    Ok(())
}

const NO_CODE: &str = "// Public names.
/// Doc.
@Deprecated('x')
library;

import 'app.dart';
export 'app.dart' show add;

typedef Read = int Function(int);

const wait = Duration(seconds: 3);

@Deprecated('x')
abstract interface class Store {
  // one row
  /// Doc.
  @Deprecated('x')
  Future<int> load(int id);
  @override
  String toString();
  int get size;
  set size(int value);
  bool operator ==(Object other);
}

mixin Named {
  String? name;
  void show();
}

enum Mode {
  @Deprecated('x')
  fast,
  slow,
}

class Keys {
  static const id = 'id';
}
";

#[test]
fn an_unlisted_file_that_holds_no_code_is_not_a_finding() -> Fine {
    let changed = added(&[("lib/api.dart", &[6, 14])]);
    let coverage = judged("dart-cover-no-code", &[("lib/api.dart", NO_CODE)], &changed)?;
    assert_eq!(coverage.outcome, Outcome::Pass);
    Ok(())
}

#[test]
fn an_unlisted_file_with_any_code_stays_a_finding() -> Fine {
    for (number, code) in [
        "final size = load();",
        "int size = 1;",
        "class A { void m() {} }",
        "class A { A.of(); }",
        "class A { static final x = f(); }",
        "class A { int x = f(); }",
        "enum E { a(1); const E(int v); }",
        "extension X on int { int get twice => this * 2; }",
        "class A {",
    ]
    .iter()
    .enumerate()
    {
        let source = format!("{NO_CODE}{code}\n");
        let changed = added(&[("lib/api.dart", &[6])]);
        let case = format!("dart-cover-code-{number}");
        let coverage = judged(&case, &[("lib/api.dart", &source)], &changed)?;
        assert_eq!(
            coverage.outcome,
            one("lib/api.dart", 6, NOT_LOADED),
            "{code}"
        );
    }
    Ok(())
}

#[test]
fn code_outside_lib_cannot_be_shown_and_is_named() -> Fine {
    let files = [
        ("bin/main.dart", "void main() {}\n"),
        ("tool/api.dart", NO_CODE),
    ];
    let changed = added(&[("bin/main.dart", &[1]), ("tool/api.dart", &[6])]);
    let coverage = judged("dart-cover-bin", &files, &changed)?;
    let rule = "coverage lists only files under lib/, so no test can show this file";
    assert_eq!(coverage.outcome, one("bin/main.dart", 1, rule));
    assert_eq!(
        coverage.absent,
        BTreeSet::from(["bin/main.dart".to_owned()])
    );
    Ok(())
}

#[test]
fn a_comment_that_hides_lines_from_coverage_is_a_finding() -> Fine {
    let source = APP.replace("String pick", "// coverage:ignore-start\nString pick");
    let changed = added(&[("lib/app.dart", &[1])]);
    let coverage = judged("dart-cover-hidden", &[("lib/app.dart", &source)], &changed)?;
    let rule = "a coverage:ignore comment hides lines from the coverage report";
    assert_eq!(coverage.outcome, one("lib/app.dart", 11, rule));
    Ok(())
}

#[test]
fn a_file_whose_changed_lines_git_cannot_show_is_a_finding() -> Fine {
    let mut changed = added(&[]);
    changed.unknown = vec!["lib/app.dart".into()];
    let coverage = judged("dart-cover-unknown", &[("lib/app.dart", APP)], &changed)?;
    let rule = "git cannot show the changed lines of this file";
    assert_eq!(coverage.outcome, one("lib/app.dart", 1, rule));
    Ok(())
}

#[test]
fn only_dart_sources_of_a_package_are_judged() {
    let both = packages(&["", "packages/a"]);
    for path in ["lib/a.dart", "bin/a.dart", "packages/a/lib/a_test.dart"] {
        assert!(dart_cover::counted(&both, path), "{path}");
    }
    for path in [
        "lib/a.ts",
        "test/a.dart",
        "integration_test/a.dart",
        "test_driver/a.dart",
        "packages/a/test/support.dart",
    ] {
        assert!(!dart_cover::counted(&both, path), "{path}");
    }
    assert!(!dart_cover::counted(
        &packages(&["app"]),
        "other/lib/a.dart"
    ));
    assert!(dart_cover::counted(&packages(&["app"]), "app/lib/a.dart"));
}

#[test]
fn a_cut_coverage_report_is_invalid_and_an_empty_one_lists_nothing() -> Fine {
    let root = project("dart-cover-cut", &[("lib/app.dart", APP)])?;
    let changed = added(&[("lib/app.dart", &[1])]);
    let judge = |report: &str| {
        dart_cover::judge(
            &root,
            &packages(&[""]),
            &changed,
            &[("", report.as_bytes())],
        )
    };
    let cut = judge(&LCOV.replace("end_of_record\n", ""));
    assert!(matches!(cut.outcome, Outcome::Invalid(_)));
    assert_eq!(judge("").outcome, one("lib/app.dart", 1, NOT_LOADED));
    Ok(())
}

#[test]
fn a_relative_path_in_a_report_belongs_to_its_package_folder() -> Fine {
    let root = project("dart-cover-folder", &[("app/lib/app.dart", APP)])?;
    let flutter = LCOV.replace("/work/app/", "");
    let changed = added(&[("app/lib/app.dart", &[1, 3])]);
    let coverage = dart_cover::judge(
        &root,
        &packages(&["app"]),
        &changed,
        &[("app", flutter.as_bytes())],
    );
    assert_eq!(coverage.outcome, one("app/lib/app.dart", 3, UNCOVERED));
    Ok(())
}
