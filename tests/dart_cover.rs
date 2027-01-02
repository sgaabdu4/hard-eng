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
const NOT_LOADED: &str = "the coverage report does not list this file: a test must import it by its package: name. If one does, run the tests again, because Dart can keep an old compile for one run after an import changed";
const UNLISTED: &str =
    "the coverage report does not list this code, so it does not show that a test reaches it";
const CROWDED: &str = "a test reaches only some of the callbacks and branches that start on one line with this one, and the coverage report does not say which";
const NO_MAKER: &str = "coverage never lists this initializer: give the class a constructor or a method that a test runs";
const UNREADABLE: &str = "the program cannot read this file as text";
const UNREAD: &str = "the program cannot read the syntax of this file, and the coverage report does not list this line";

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
        known: Default::default(),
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
        &BTreeMap::new(),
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
            message: None,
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

const PORT: &str = "abstract class Port {
  Future<void> clear({bool includeFiles = false});
}
";

const DISK: &str = "
class Disk implements Port {
  bool seen = true;
  @override
  Future<void> clear({bool includeFiles = false}) async {
    seen = includeFiles;
  }

  int size({int each = 2}) {
    return each;
  }
}
";

#[test]
fn a_method_with_no_body_and_a_default_value_owes_no_line_and_an_uncalled_one_does() -> Fine {
    let ran = record(&[(1, 1)], &[(1, 1)]).replace("lib/a.dart", "lib/other.dart");
    let alone = all_of("dart-cover-port", PORT, &ran)?;
    assert_eq!(alone.outcome, Outcome::Pass);

    let both = format!("{PORT}{DISK}");
    let lines = [(7, 1), (9, 1), (12, 0)];
    let listed = record(&lines, &[(7, 1), (12, 0)]);
    let listed = all_of("dart-cover-port-listed", &both, &listed)?;
    let expected = named(&[(12, UNCOVERED), (13, UNCOVERED)]);
    assert_eq!(places(&listed), expected);
    let unlisted = all_of("dart-cover-port-unlisted", &both, &ran)?;
    assert_eq!(places(&unlisted), named(&[(1, NOT_LOADED)]));
    Ok(())
}

#[test]
fn an_unlisted_file_with_code_that_dart_always_lists_stays_a_finding() -> Fine {
    for (number, code) in [
        "final size = load();",
        "external int size();",
        "external int get size;",
        "int get size => 1;",
        "set size(int value) {}",
        "extension type Id(int value) {}",
        "external set size(int value);",
        "class A { void m() {} }",
        "class A { A.of(); }",
        "class A { static final x = f(); }",
        "class Money2(final int cents, final String unit);",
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
        let rule = one("lib/api.dart", 6, NOT_LOADED);
        assert_eq!(coverage.outcome, rule, "{code}");
    }
    Ok(())
}

#[test]
fn a_tested_file_that_dart_never_lists_passes_and_code_in_it_that_no_run_can_show_does_not() -> Fine
{
    let listed_never = "enum Plan {
  free(0),
  paid(9);

  const Plan(this.price);
  final int price;
}

class Bag {
  final List<int> items = [];
  int count = 0;
}
";
    let every: Vec<u32> = (1..=12).collect();
    let changed = added(&[("lib/plan.dart", &every)]);
    let files = [("lib/plan.dart", listed_never)];
    let coverage = judged("dart-cover-never-listed", &files, &changed)?;
    assert_eq!(coverage.outcome, Outcome::Pass);
    let computed = listed_never.replace("int count = 0;", "int count = load();");
    let files = [("lib/plan.dart", computed.as_str())];
    let coverage = judged("dart-cover-no-maker", &files, &changed)?;
    assert_eq!(coverage.outcome, one("lib/plan.dart", 11, NO_MAKER));
    Ok(())
}

fn record(lines: &[(u32, u64)], branches: &[(u32, u64)]) -> String {
    let mut text = String::from("SF:lib/a.dart\n");
    for (line, count) in lines {
        text.push_str(&format!("DA:{line},{count}\n"));
    }
    for (line, count) in branches {
        text.push_str(&format!("BRDA:{line},0,0,{count}\n"));
    }
    text.push_str("end_of_record\n");
    text
}

fn all_of(case: &str, source: &str, lcov: &str) -> Result<Coverage, Box<dyn Error>> {
    let root = project(case, &[("lib/a.dart", source)])?;
    let lines: Vec<u32> = (1..).zip(source.lines()).map(|(line, _)| line).collect();
    let changed = added(&[("lib/a.dart", &lines)]);
    let reports = [("", lcov.as_bytes())];
    Ok(dart_cover::judge(
        &root,
        &packages(&[""]),
        &changed,
        &BTreeMap::new(),
        &reports,
    ))
}

fn places(coverage: &Coverage) -> Vec<(u32, String)> {
    rules(coverage)
        .into_iter()
        .map(|(_, line, rule)| (line, rule))
        .collect()
}

#[test]
fn a_constructor_of_constants_is_never_named_because_its_count_depends_on_the_other_tests() -> Fine
{
    let source = "class Chip {
  const Chip.small(
    this.size,
  ) : assert(size > 0),
      wide = size > 9;

  Chip.plain(this.size) : wide = false;
  final int size;
  final bool wide;
  final int height = 4;
  int area() => size * height;
}
";
    let judged = |case: &str, made: u64, plain: u64, area: u64| -> Result<_, Box<dyn Error>> {
        let lines = [(2, made), (4, made), (5, made), (7, plain), (11, area)];
        Ok(places(&all_of(
            case,
            source,
            &record(&lines, &[(11, area)]),
        )?))
    };
    assert_eq!(judged("dart-cover-const-run", 1, 1, 1)?, []);
    assert_eq!(judged("dart-cover-const", 0, 1, 1)?, []);
    assert_eq!(
        judged("dart-cover-const-no-test", 0, 0, 0)?,
        named(&[(7, UNCOVERED), (11, UNCOVERED)])
    );
    let header = "class const R(final int v) {\n  final int twice = v * 2;\n}\n";
    for made in [0, 1] {
        let judged = all_of(
            "dart-cover-const-header",
            header,
            &record(&[(1, made)], &[]),
        )?;
        assert_eq!(places(&judged), []);
    }
    let one_line = "class Dot { const Dot(); int area() => 1; }\n";
    let lcov = record(&[(1, 0)], &[(1, 0)]);
    assert_eq!(
        places(&all_of("dart-cover-const-line", one_line, &lcov)?),
        named(&[(1, UNCOVERED)])
    );
    Ok(())
}

fn named(places: &[(u32, &str)]) -> Vec<(u32, String)> {
    places
        .iter()
        .map(|(line, rule)| (*line, (*rule).to_owned()))
        .collect()
}

#[test]
fn a_function_that_the_report_does_not_list_at_all_is_a_finding() -> Fine {
    let source = "int one() => 1;

int dead(int a) {
  final b = a + 1;
  return b;
}
";
    let short = all_of("dart-cover-dead", source, &record(&[(1, 1)], &[(1, 1)]))?;
    let expected = named(&[(3, UNLISTED), (4, UNLISTED), (5, UNLISTED)]);
    assert_eq!(places(&short), expected);
    let full = record(&[(1, 1), (3, 1), (4, 1)], &[(1, 1), (3, 1)]);
    let full = all_of("dart-cover-alive", source, &full)?;
    assert_eq!(full.outcome, Outcome::Pass);
    Ok(())
}

#[test]
fn a_field_initializer_counts_as_reached_only_when_a_constructor_ran() -> Fine {
    let source = "class Never {
  Never(this.a);
  final int a;
  final Object made = Made(2);
  final double rate = 100 / 3;
}
";
    let dead = all_of("dart-cover-field", source, &record(&[(2, 0)], &[(2, 0)]))?;
    let expected = named(&[(2, UNCOVERED), (4, UNCOVERED), (5, UNCOVERED)]);
    assert_eq!(places(&dead), expected);
    let other = record(&[(9, 1)], &[(9, 1)]);
    let unlisted = all_of("dart-cover-field-unlisted", source, &other)?;
    let expected = named(&[(2, UNLISTED), (4, UNLISTED), (5, UNLISTED)]);
    assert_eq!(places(&unlisted), expected);
    let made = all_of("dart-cover-made", source, &record(&[(2, 1)], &[(2, 1)]))?;
    assert_eq!(made.outcome, Outcome::Pass);
    Ok(())
}

#[test]
fn a_callback_that_never_ran_on_a_line_that_did_is_a_finding() -> Fine {
    let source = "String find(List<String> all) {
  return all.firstWhere((x) => x == 'a', orElse: () {
    return 'none';
  });
}
String lone(List<String> all) {
  return all.firstWhere(isA, orElse: () {
    return 'none';
  });
}
";
    let lines = [(1, 1), (2, 3), (6, 1), (7, 1)];
    let some = record(&lines, &[(1, 1), (2, 1), (6, 1), (7, 0)]);
    let some = all_of("dart-cover-callback", source, &some)?;
    assert_eq!(places(&some), named(&[(3, CROWDED), (8, UNCOVERED)]));
    let both = record(&lines, &[(1, 1), (2, 2), (6, 1), (7, 1)]);
    let both = all_of("dart-cover-callbacks", source, &both)?;
    assert_eq!(both.outcome, Outcome::Pass);
    Ok(())
}

#[test]
fn code_in_the_innermost_body_is_judged_by_that_body() -> Fine {
    let source = "int outer(int a) {
  int inner() {
    return 1;
  }
  return 2;
}
";
    let report = |inner| record(&[(1, 1), (2, inner)], &[(1, 1), (2, inner)]);
    let dead = all_of("dart-cover-inner", source, &report(0))?;
    assert_eq!(places(&dead), named(&[(2, UNCOVERED), (3, UNCOVERED)]));
    let ran = all_of("dart-cover-inner-ran", source, &report(1))?;
    assert_eq!(ran.outcome, Outcome::Pass);
    Ok(())
}

#[test]
fn hits_of_several_records_of_one_file_are_added() -> Fine {
    let source = "int one() => 1;\nint two() => 2;\n";
    let first = record(&[(1, 1), (2, 0)], &[(1, 1), (2, 0)]);
    let second = record(&[(1, 0), (2, 1)], &[(1, 0), (2, 1)]);
    let alone = all_of("dart-cover-one-record", source, &first)?;
    assert_eq!(places(&alone), named(&[(2, UNCOVERED)]));
    for (case, report) in [
        ("dart-cover-first", format!("{first}{second}")),
        ("dart-cover-second", format!("{second}{first}")),
    ] {
        let coverage = all_of(case, source, &report)?;
        assert_eq!(coverage.outcome, Outcome::Pass, "{case}");
    }
    Ok(())
}

#[test]
fn a_record_with_no_lines_does_not_show_that_a_file_was_loaded() -> Fine {
    let coverage = all_of(
        "dart-cover-empty-record",
        "int a() => 1;\n",
        &record(&[], &[]),
    )?;
    assert_eq!(coverage.outcome, one("lib/a.dart", 1, NOT_LOADED));
    Ok(())
}

#[test]
fn a_source_or_a_report_line_that_cannot_be_read_is_never_a_pass() -> Fine {
    let report = record(&[(1, 1)], &[(1, 1)]);
    let broken = all_of("dart-cover-syntax", "int a() => 1;\nint b( {\n", &report)?;
    assert_eq!(broken.outcome, one("lib/a.dart", 2, UNREAD));
    for wrong in ["BRDA:1,0,0", "BRDA:x,0,0,1", "BRDA:1,0,0,x"] {
        let report = report.replace("BRDA:1,0,0,1", wrong);
        let coverage = all_of("dart-cover-branch", "int a() => 1;\n", &report)?;
        let named = matches!(&coverage.outcome, Outcome::Invalid(why) if why.contains(wrong));
        assert!(named, "{:?}", coverage.outcome);
    }
    let root = project("dart-cover-bytes", &[])?;
    std::fs::create_dir(root.join("lib"))?;
    std::fs::write(root.join("lib/a.dart"), b"// \xff\nint a() => 1;\n")?;
    let changed = added(&[("lib/a.dart", &[2]), ("lib/gone.dart", &[1])]);
    let packages = packages(&[""]);
    let coverage = dart_cover::judge(
        &root,
        &packages,
        &changed,
        &BTreeMap::new(),
        &[("", report.as_bytes())],
    );
    let wanted: Vec<_> = ["lib/a.dart", "lib/gone.dart"]
        .map(|file| (file.to_owned(), 1, UNREADABLE.to_owned()))
        .into();
    assert_eq!(rules(&coverage), wanted);
    Ok(())
}

#[test]
fn code_outside_lib_cannot_be_shown_and_is_named() -> Fine {
    let files = [
        ("bin/main.dart", "void main() {}\n"),
        ("tool/api.dart", NO_CODE),
        ("tool/size.dart", "class A {\n  int x = f();\n}\n"),
    ];
    let changed = added(&[
        ("bin/main.dart", &[1]),
        ("tool/api.dart", &[6]),
        ("tool/size.dart", &[2]),
    ]);
    let coverage = judged("dart-cover-bin", &files, &changed)?;
    let rule = "coverage lists only files under lib/, so no test can show this file";
    let expected = [("bin/main.dart", 1), ("tool/size.dart", 2)]
        .map(|(file, line)| (file.to_owned(), line, rule.to_owned()));
    assert_eq!(rules(&coverage), expected);
    let absent = packages(&["bin/main.dart", "tool/size.dart"]);
    assert_eq!(coverage.absent, absent);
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
        "hook/build.dart",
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
            &BTreeMap::new(),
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
        &BTreeMap::new(),
        &[("app", flutter.as_bytes())],
    );
    assert_eq!(coverage.outcome, one("app/lib/app.dart", 3, UNCOVERED));
    Ok(())
}

const FORMS: &str = include_str!("fixtures/dart/forms.txt");
const LOADED: &str = include_str!("fixtures/dart/forms-loaded.lcov");
const CALLED: &str = include_str!("fixtures/dart/forms-called.lcov");

fn mark(rule: Option<&String>) -> char {
    match rule.map(String::as_str) {
        None => '-',
        Some(UNCOVERED) => 'd',
        Some(UNLISTED) => 'u',
        Some(CROWDED) => 'c',
        Some(NO_MAKER) => 'm',
        Some(_) => '?',
    }
}

#[test]
fn each_dart_form_is_judged_by_what_two_real_runs_list_for_it() -> Fine {
    let mut files: Vec<(String, String)> = Vec::new();
    for line in FORMS.lines() {
        if let Some(form) = line.strip_prefix("=== ") {
            let name = form.split(' ').next().unwrap_or_default();
            files.push((format!("lib/{name}.dart"), String::new()));
        } else if let Some((_, text)) = files.last_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    let sources: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let root = project("dart-cover-forms", &sources)?;
    let every: Vec<u32> = (1..=200).collect();
    let mut judged = Vec::new();
    for report in [LOADED, CALLED] {
        let lcov = report.replace("/work/app", root.to_str().ok_or("path")?);
        let changed: Vec<(&str, &[u32])> = sources
            .iter()
            .map(|(path, text)| (*path, every.get(..text.lines().count()).unwrap_or_default()))
            .collect();
        let packages = packages(&[""]);
        let reports = [("", lcov.as_bytes())];
        let coverage = dart_cover::judge(
            &root,
            &packages,
            &added(&changed),
            &BTreeMap::new(),
            &reports,
        );
        assert!(coverage.absent.is_empty(), "{:?}", coverage.absent);
        let rules = rules(&coverage).into_iter();
        judged.push(
            rules
                .map(|(file, line, rule)| ((file, line), rule))
                .collect::<BTreeMap<_, _>>(),
        );
    }
    let mut wrong = Vec::new();
    for (path, text) in &files {
        for (number, line) in (1..).zip(text.lines()) {
            let place = (path.clone(), number);
            let got: String = judged.iter().map(|run| mark(run.get(&place))).collect();
            let wanted = line.split_once("//!").map_or("--", |(_, marks)| marks);
            if got != wanted {
                wrong.push(format!("{path}:{number} {got} {line}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}
