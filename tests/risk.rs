//! Runs the pinned Bun and Fallow on one small package, and compares each function with its tests.
mod fallow_tool;

use fallow_tool::{named, tool};
use hard_eng::fallow::VERSION;
use hard_eng::report::{Outcome, lcov_files};
use hard_eng::risk::{Answers, Cover, read, run};
use hard_eng::work::TempFolder;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::process::Command;

type Fine = Result<(), Box<dyn Error>>;
type Found = Vec<(Option<u32>, String)>;
type Placed = Vec<(String, Option<u32>, String)>;

const SOURCE: &str = "src/[id].ts";

/// A function of complexity 6, whose body starts on the line after `head`.
fn body(end: &str) -> String {
    let branches: String = (1..=5)
        .map(|n| format!("  if (a === {n}) {{\n    return \"{n}\";\n  }}\n"))
        .collect();
    format!("{branches}  return \"0\";\n{end}\n")
}

fn judged() -> BTreeSet<String> {
    BTreeSet::from([SOURCE.to_owned()])
}

/// Each place with its rule and, in brackets, its figures. The name of a rule holds no figure.
fn figures(outcome: Outcome) -> Result<Placed, Box<dyn Error>> {
    let locations = match outcome {
        Outcome::Pass => Vec::new(),
        Outcome::Findings { count, locations } => {
            assert_eq!(count, locations.len());
            locations
        }
        Outcome::Invalid(why) => return Err(why.into()),
    };
    Ok(locations
        .into_iter()
        .map(|one| {
            let mut said = one.rule.unwrap_or_default();
            assert!(!said.contains(|c: char| c.is_ascii_digit()), "{said}");
            if let Some(message) = one.message {
                said = format!("{said} ({message})");
            }
            (one.file, one.line, said)
        })
        .collect())
}

/// The places that are named when the tests of a package with this source and test body run.
fn places(source: &str, test: &str) -> Result<Found, Box<dyn Error>> {
    judged_places(source, test, None)
}

/// With a line, only the functions that hold this line are judged.
fn judged_places(source: &str, test: &str, held: Option<u32>) -> Result<Found, Box<dyn Error>> {
    let folder = TempFolder::create("risk-test")?;
    let root = fs::canonicalize(folder.path())?;
    fs::create_dir(root.join("src"))?;
    fs::write(
        root.join("package.json"),
        r#"{"name":"one","private":true}"#,
    )?;
    fs::write(
        root.join("tsconfig.json"),
        r#"{ "compilerOptions": { "experimentalDecorators": true } }"#,
    )?;
    fs::write(root.join(SOURCE), source)?;
    let start = "import { expect, test } from \"bun:test\";\nimport * as all from \"./[id].ts\";\n";
    let test = format!("{start}test(\"one\", () => {{\n  expect(all).toBeDefined();\n{test}}});\n");
    fs::write(root.join("src/one.test.ts"), test)?;
    let done = Command::new(tool("bun")?)
        .current_dir(&root)
        .args([
            "test",
            "--coverage",
            "--coverage-reporter=lcov",
            "--coverage-dir=cover",
        ])
        .output()?;
    assert!(done.status.success(), "{}", done.stderr.escape_ascii());
    let report = fs::read(root.join("cover/lcov.info"))?;
    fs::remove_dir_all(root.join("cover"))?;
    fs::create_dir(root.join("coverage"))?;
    fs::write(root.join("coverage/coverage-final.json"), "{ an old map")?;
    let mut cover = Cover::new();
    for record in lcov_files(&root, [("", report.as_slice())], &judged())
        .map_err(|error| format!("{error:?}"))?
    {
        cover.insert(record.file, record.lines.into_iter().collect());
    }
    let holds = |file: &str, first: u32, last: u32| {
        assert_eq!(file, SOURCE);
        held.is_none_or(|line| (first..=last).contains(&line))
    };
    let outcome = run(
        &tool("fallow")?,
        &root,
        &judged(),
        &cover,
        holds,
        |mut command| command.output(),
    )?;
    Ok(figures(outcome)?
        .into_iter()
        .map(|(file, line, rule)| {
            assert_eq!(file, SOURCE);
            (line, rule)
        })
        .collect())
}

fn all_calls(name: &str) -> String {
    (0..6)
        .map(|n| format!("  expect(all.{name}({n})).toBe(\"{n}\");\n"))
        .collect()
}

#[test]
fn a_complex_function_needs_a_test_that_calls_it() -> Fine {
    let source = format!("export function pick(a: number): string {{\n{}", body("}"));
    assert_eq!(places(&source, &all_calls("pick"))?, []);
    let none = "hard-eng.risk (complexity 6, tests run 0 of its 12 lines)";
    assert_eq!(places(&source, "")?, [(Some(1), none.to_owned())]);
    Ok(())
}

#[test]
fn only_a_function_that_holds_a_named_line_is_judged() -> Fine {
    let source = format!(
        "export function first(a: number): string {{\n{}export function second(a: number): string {{\n{}",
        body("}"),
        body("}")
    );
    let none = "hard-eng.risk (complexity 6, tests run 0 of its 12 lines)".to_owned();
    let (first, second) = ((Some(1), none.clone()), (Some(19), none));
    assert_eq!(places(&source, "")?, [first.clone(), second.clone()]);
    for (line, function) in [(1, &first), (18, &first), (19, &second), (36, &second)] {
        let found = judged_places(&source, "", Some(line))?;
        assert_eq!(found, std::slice::from_ref(function), "{line}");
    }
    assert_eq!(judged_places(&source, "", Some(37))?, []);
    Ok(())
}

#[test]
fn a_function_value_that_is_only_made_and_never_called_has_no_tested_line() -> Fine {
    let source = format!(
        "export const pick = (a: number): string => {{\n{}",
        body("};")
    );
    assert_eq!(places(&source, &all_calls("pick"))?, []);
    let none = "hard-eng.risk (complexity 6, tests run 0 of its 12 lines)";
    assert_eq!(places(&source, "")?, [(Some(1), none.to_owned())]);
    Ok(())
}

/// #1616
#[test]
fn a_parameter_that_runs_when_the_file_is_loaded_is_no_tested_line() -> Fine {
    let source = format!(
        "const Of = (_name: string) => (_of: object, _key: unknown, _at: number): void => undefined;\nexport class Orders {{\n  pick(\n    @Of(\"a\") a: number,\n    @Of(\"b\") _b?: string,\n  ): string {{\n{}}}\n",
        body("  }")
    );
    let none = "hard-eng.risk (complexity 6, tests run 0 of its 12 lines)";
    assert_eq!(places(&source, "")?, [(Some(3), none.to_owned())]);
    let calls = all_calls("pick").replace("all.pick", "new all.Orders().pick");
    assert_eq!(places(&source, &calls)?, []);
    Ok(())
}

#[test]
fn a_line_of_an_inner_function_does_not_count_for_the_outer_one() -> Fine {
    let inner = format!(
        "  const inner = (a: number): string => {{\n{}",
        body("  };")
    );
    let source = format!("export function outer(): string {{\n{inner}  return typeof inner;\n}}\n");
    let found = places(&source, "  expect(all.outer()).toBe(\"function\");\n")?;
    let none = "hard-eng.risk (complexity 6, tests run 0 of its 12 lines)";
    assert_eq!(found, [(Some(2), none.to_owned())]);
    Ok(())
}

#[test]
fn a_complex_function_on_one_line_is_named_because_no_line_shows_its_call() -> Fine {
    let one = "a === 1 ? \"1\" : a === 2 ? \"2\" : a === 3 ? \"3\" : a === 4 ? \"4\" : \"0\"";
    let source = format!("export const pick = (a: number): string => ({one});\n");
    let found = places(&source, "  expect(all.pick(1)).toBe(\"1\");\n")?;
    let text =
        "hard-eng.risk-not-measured (complexity 5 on one line: put the body on lines of its own)";
    assert_eq!(found, [(Some(1), text.to_owned())]);
    let simple = "export const pick = (a: number): string => (a === 1 ? \"1\" : \"0\");\n";
    assert_eq!(places(simple, "")?, []);
    Ok(())
}

#[test]
fn the_inner_one_of_two_functions_with_the_same_lines_has_these_lines() -> Fine {
    let curried = format!(
        "export const curried = (d: string) => (a: number): string => {{\n{}",
        body("};").replace("return \"0\"", "return d")
    );
    let calls = |name: &str| -> String {
        (0..6)
            .map(|n| format!("  expect(all.{name}(\"0\")({n})).toBe(\"{n}\");\n"))
            .collect()
    };
    assert_eq!(places(&curried, &calls("curried"))?, []);
    let none = "hard-eng.risk (complexity 6, tests run 0 of its 12 lines)";
    let found = places(&curried, "  expect(all.curried(\"0\")).toBeDefined();\n")?;
    assert_eq!(found, [(Some(1), none.to_owned())]);
    let mapped = format!(
        "export const mapped = (all: number[]): string[] => all.map((a): string => {{\n{}",
        body("});")
    );
    let call = "  expect(all.mapped([0, 1, 2, 3, 4, 5]).join(\"\")).toBe(\"012345\");\n";
    assert_eq!(places(&mapped, call)?, []);
    Ok(())
}

struct Made {
    listed: Value,
    code: Option<i32>,
    functions: Value,
    cover: Cover,
}

fn made(complexity: u32, hits: &[(u32, u64)]) -> Made {
    let function = json!({ "rule": "high-cyclomatic-complexity", "details": { "path": SOURCE, "name": "pick", "line": 1, "col": 0, "line_count": 11, "cyclomatic": complexity } });
    Made {
        listed: json!({ "files": [SOURCE] }),
        code: Some(1),
        functions: json!({
            "kind": "health",
            "version": VERSION,
            "findings": [function],
            "summary": { "files_analyzed": 1, "functions_analyzed": 1 },
            "workspace_diagnostics": [],
        }),
        cover: Cover::from([(SOURCE.to_owned(), hits.iter().copied().collect())]),
    }
}

impl Made {
    fn read(&self) -> Outcome {
        let (listed, functions) = (self.listed.to_string(), self.functions.to_string());
        let answers = Answers {
            listed: &listed,
            code: self.code,
            functions: &functions,
        };
        read(&answers, &judged(), &self.cover)
    }
}

#[test]
fn a_component_with_a_template_counts_as_its_functions_only() -> Fine {
    let start = "const Component = (one: { template: string }) => (made: unknown): unknown => (one.template ? made : null);\n@Component({\n  template: \"@if (a) { 1 } @if (a) { 2 } @if (a) { 3 } @if (a) { 4 } @if (a) { 5 }\",\n})\n";
    let source = format!(
        "{start}export class All {{\n  a = true;\n  pick(a: number): string {{\n{}}}\n",
        body("  }")
    );
    let calls = all_calls("pick").replace("all.pick", "new all.All().pick");
    assert_eq!(places(&source, &calls)?, []);
    let none = "hard-eng.risk (complexity 6, tests run 0 of its 12 lines)";
    assert_eq!(places(&source, "")?, [(Some(7), none.to_owned())]);
    Ok(())
}

#[test]
fn a_score_of_thirty_is_a_fault_and_one_just_below_is_none() -> Fine {
    let lines = |tested: u32| -> Vec<(u32, u64)> {
        (2..=11)
            .map(|line| (line, u64::from(line < tested + 2)))
            .collect()
    };
    for (complexity, tested, faults) in [
        (5, 0, 1),
        (4, 0, 0),
        (5, 1, 0),
        (10, 4, 1),
        (10, 5, 0),
        (29, 10, 0),
        (30, 10, 1),
        (u32::MAX, 10, 1),
    ] {
        let found = named(made(complexity, &lines(tested)).read())?;
        assert_eq!(found.len(), faults, "{complexity} {tested}: {found:?}");
    }
    Ok(())
}

#[test]
fn a_file_that_no_test_loads_has_no_tested_line() -> Fine {
    let mut made = made(5, &[]);
    made.cover = Cover::from([("src/other.ts".to_owned(), [(1, 1)].into())]);
    let answers = (made.listed.to_string(), made.functions.to_string());
    let both = BTreeSet::from([SOURCE.to_owned(), "src/other.ts".to_owned()]);
    let answers = Answers {
        listed: &answers.0,
        code: made.code,
        functions: &answers.1,
    };
    let found = figures(read(&answers, &both, &made.cover))?;
    let expected = [
        (
            Some(1),
            "hard-eng.risk (complexity 5, tests run 0 of its 0 lines)",
        ),
        (None, "fallow/not-read"),
    ];
    let found: Vec<_> = found
        .iter()
        .map(|(_, line, rule)| (*line, rule.as_str()))
        .collect();
    assert_eq!(found, expected);
    Ok(())
}

type Change = fn(&mut Made);

#[test]
fn a_list_that_is_not_whole_is_never_read_as_a_pass() {
    assert_eq!(made(1, &[(2, 1)]).read(), Outcome::Pass);
    let changes: [Change; 8] = [
        |made| made.functions["workspace_diagnostics"] = Value::Null,
        |made| made.code = Some(2),
        |made| made.code = None,
        |made| made.functions["version"] = json!("3.59.0"),
        |made| made.functions["summary"]["functions_analyzed"] = json!(2),
        |made| made.functions["summary"]["files_analyzed"] = json!(2),
        |made| {
            made.functions["workspace_diagnostics"] =
                json!([{ "path": SOURCE, "kind": "source-parse-failure" }]);
        },
        |made| made.cover = Cover::new(),
    ];
    for (number, change) in changes.iter().enumerate() {
        let mut made = made(1, &[(2, 1)]);
        change(&mut made);
        let outcome = made.read();
        assert!(
            matches!(outcome, Outcome::Invalid(_)),
            "{number}: {outcome:?}"
        );
    }
}

#[test]
fn a_file_of_a_skill_has_no_risk_score_and_stops_no_run() -> Fine {
    let folder = TempFolder::create("risk-skill")?;
    let root = fs::canonicalize(folder.path())?;
    fs::write(
        root.join("package.json"),
        r#"{"name":"one","private":true}"#,
    )?;
    fs::create_dir(root.join("node_modules"))?;
    let source = format!("export function pick(a: number): string {{\n{}", body("}"));
    let files = ["src/a.ts", ".agents/skills/one/a.ts"];
    let mut cover = Cover::new();
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, &source)?;
        cover.insert(file.to_owned(), (1..=18).map(|line| (line, 0)).collect());
    }
    let judged = files.map(str::to_owned).into();
    let outcome = run(
        &tool("fallow")?,
        &root,
        &judged,
        &cover,
        |_, _, _| true,
        |mut command| command.output(),
    )?;
    let named: Vec<String> = named(outcome)?.into_iter().map(|(file, ..)| file).collect();
    assert_eq!(named, ["src/a.ts"]);
    Ok(())
}

/// #1616
#[test]
fn a_tested_function_in_a_parameter_and_a_tested_constructor_of_parameters_stop_nothing() -> Fine {
    let arrow = "const Of = (_f: unknown) => (_of: object, _key: unknown, _at: number): void => undefined;\nexport class Orders {\n  pick(\n    @Of((n: number) => {\n      if (n === 1) return 1;\n      if (n === 2) return 2;\n      if (n === 3) return 3;\n      if (n === 4) return 4;\n      if (n === 5) return 5;\n      return 0;\n    }) a: number,\n  ): number {\n    return a;\n  }\n}\n";
    let arrow_tested = arrow.replace("const Of = (_f: unknown) =>", "export const held: Array<(n: number) => number> = [];\nconst Of = (f: (n: number) => number) => (held.push(f), ").replace("void => undefined;", "void => undefined);");
    let call = "for (const n of [0,1,2,3,4,5]) all.held[0]!(n);\n";
    assert_eq!(places(&arrow_tested, call)?, []);
    let props = "export class Orders {\n  constructor(\n    private readonly a?: string,\n    private readonly b: string = a ?? \"x\",\n    private readonly c: string = a ? \"1\" : \"2\",\n    private readonly d: string = a || \"y\",\n    private readonly e: string = a && b ? \"1\" : \"2\",\n    private readonly f: string = a ? \"1\" : \"2\",\n  ) {}\n  all() { return [this.a, this.b, this.c, this.d, this.e, this.f]; }\n}\n";
    let made = "new all.Orders().all(); new all.Orders(\"q\").all();\n";
    assert_eq!(places(props, made)?, []);
    let private = "export class Orders {\n  readonly z: number;\n  constructor(\n    private readonly a: number,\n    private readonly b: number,\n  ) {\n    if (a === 1) this.z = 1;\n    else if (a === 2) this.z = 2;\n    else if (a === 3) this.z = 3;\n    else if (a === 4) this.z = 4;\n    else if (b === 5) this.z = 5;\n    else this.z = 0;\n  }\n}\n";
    let none = "hard-eng.risk (complexity 6, tests run 0 of its 7 lines)";
    assert_eq!(places(private, "")?, [(Some(3), none.to_owned())]);
    assert_eq!(
        places(
            private,
            "for (const n of [0,1,2,3,4]) new all.Orders(n, 5); new all.Orders(9, 9);\n"
        )?,
        []
    );
    assert_eq!(
        places(private, "new all.Orders(1, 5); new all.Orders(2, 9);\n")?,
        []
    );
    let dflt = "export class Orders {\n  constructor(\n    private readonly f = (n: number): number => {\n      if (n === 1) return 1;\n      if (n === 2) return 2;\n      if (n === 3) return 3;\n      if (n === 4) return 4;\n      if (n === 5) return 5;\n      return 0;\n    },\n  ) {}\n  go(n: number) { return this.f(n); }\n}\n";
    assert_eq!(
        places(
            dflt,
            "for (const n of [0,1,2,3,4,5]) new all.Orders().go(n);\n"
        )?,
        []
    );
    Ok(())
}
