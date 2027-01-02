//! The job `test-rules` of the real `verify`, with the pinned Bun and the pinned Fallow.
mod data;
mod locks;
mod program_file;
mod scratch;
mod support;
mod ws;

use hard_eng::record::{Evidence, Outcome};
use hard_eng::test_rules::slow_tests;
use std::error::Error;
use std::fs;
use std::process::Output;
use support::write;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const JOB: &str = "test-rules";
const NAME: &str = "packages/app-two/src/name.ts";
const NEXT: &str = "hard-eng tools install fallow";

fn said(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

/// The lines of the findings of this job.
fn found(out: &Output) -> Vec<String> {
    let end = format!(" ({JOB})");
    said(out)
        .lines()
        .filter(|line| line.ends_with(&end))
        .map(str::to_owned)
        .collect()
}

/// One line for each statement.
fn lines(count: usize) -> String {
    (1..=count)
        .map(|n| format!("export const a{n} = {n};\n"))
        .collect()
}

fn test_of(module: &str) -> String {
    format!(
        "import {{ expect, test }} from \"bun:test\";\nimport * as all from \"./{module}\";\n\n\
         test(\"{module}\", () => {{\n  expect(all).toBeDefined();\n}});\n"
    )
}

/// The fixture with `app-two` made of the given files alone, as the base.
fn app_two(name: &str, files: &[(&str, String)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    let source = repo.root.join("packages/app-two/src");
    fs::remove_dir_all(&source)?;
    fs::create_dir(&source)?;
    for (file, body) in files {
        write(&source, file, body)?;
    }
    commit(&mut repo)?;
    Ok(repo)
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "planted"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// A change that edits no production line.
fn touch(repo: &Repo, test: &str) -> Fine {
    repo.append(test, "\n// touched\n")
}

fn passes(repo: &Repo) -> Fine {
    let out = repo.run("verify")?;
    assert!(out.status.success(), "{}", said(&out));
    let records = repo.records(&[JOB])?;
    let record = records.get(JOB).ok_or("no test-rules record")?;
    assert_eq!(record.result, Outcome::Success, "{}", said(&out));
    Ok(())
}

fn refused(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    let records = repo.records(&[JOB])?;
    let record = records.get(JOB).ok_or("no test-rules record")?;
    assert_eq!(record.result, Outcome::Failure, "{}", said(&out));
    Ok(found(&out))
}

/// A data folder of its own with Bun and Fallow, so that a test can take Fallow away.
fn with_both(name: &str) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let xdg = data::data_with(name, &[])?;
    ws::link_verify_tools(&xdg)?;
    Ok(xdg)
}

#[test]
fn seventy_percent_of_the_lines_pass_and_one_line_more_is_named_with_the_figures() -> Fine {
    let at = |name, run, rest| {
        app_two(
            name,
            &[
                ("run.ts", lines(run)),
                ("run.test.ts", test_of("run")),
                ("rest.ts", lines(rest)),
            ],
        )
    };
    let enough = at("rules-floor-enough", 14, 6)?;
    touch(&enough, "packages/app-two/src/run.test.ts")?;
    passes(&enough)?;
    let short = at("rules-floor-short", 69, 31)?;
    touch(&short, "packages/app-two/src/run.test.ts")?;
    let wanted = "packages/app-two/package.json:1 cover-floor: the tests run 69 of 100 production lines (69%), and at least 70% is needed: 1 more line. No test loads: src/rest.ts (test-rules)";
    assert_eq!(refused(&short)?, [wanted]);
    Ok(())
}

/// The repair of a test that failed is no reason for one more round.
#[test]
fn a_failed_test_does_not_hide_that_too_few_lines_run() -> Fine {
    let failing = "\ntest(\"fails\", () => {\n  expect(1).toBe(2);\n});\n";
    let said = |name: &str, rest: usize, more: &str| {
        let files = [
            ("run.ts", lines(6)),
            ("run.test.ts", format!("{}{more}", test_of("run"))),
            ("rest.ts", lines(rest)),
        ];
        let repo = app_two(name, &files)?;
        touch(&repo, "packages/app-two/src/run.test.ts")?;
        let out = repo.run("verify")?;
        assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
        Ok::<String, Box<dyn Error>>(text(&out.stderr))
    };
    const STANDS: &str = "cover-floor would fail as it stands";
    let low = said("rules-floor-red", 14, failing)?;
    let wanted = format!(
        "test-rules: {STANDS}, and it is judged once the tests pass. packages/app-two/package.json: the tests run 6 of 20 production lines (30%), and at least 70% is needed: 8 more lines. No test loads: src/rest.ts"
    );
    assert!(low.lines().any(|line| line == wanted), "{low}");
    let enough = said("rules-floor-red-enough", 2, failing)?;
    assert!(!enough.contains(STANDS), "{enough}");
    let unknown = said(
        "rules-floor-red-unknown",
        14,
        "\nthrow new Error(\"early\");\n",
    )?;
    assert!(!unknown.contains(STANDS), "{unknown}");
    Ok(())
}

#[test]
fn a_generated_file_a_file_of_types_and_a_tool_settings_file_are_not_counted() -> Fine {
    let types = "import { a1 } from \"./run\";\nimport type { Held } from \"./held\";\n\nexport type One = typeof a1;\nexport interface Two {\n  held: Held;\n}\ndeclare const three: string;\nexport type { One as Four };\nexport {};\n";
    let made = format!("// Code generated by a tool. DO NOT EDIT.\n{}", lines(30));
    let mut repo = app_two(
        "rules-floor-left-out",
        &[
            ("run.ts", lines(14)),
            ("run.test.ts", test_of("run")),
            ("rest.ts", lines(6)),
            ("made.ts", made),
            ("types.ts", types.to_owned()),
            ("held.d.ts", "export type Held = string;\n".to_owned()),
        ],
    )?;
    write(&repo.root, "packages/app-two/vite.config.ts", &lines(30))?;
    commit(&mut repo)?;
    touch(&repo, "packages/app-two/src/run.test.ts")?;
    passes(&repo)?;
    // The same lines with no header of a tool are counted.
    fs::remove_dir_all(&repo.records)?;
    repo.edit("packages/app-two/src/made.ts", |_| lines(30))?;
    let line = refused(&repo)?.join("\n");
    assert!(line.contains("14 of 50 production lines (28%)"), "{line}");
    Ok(())
}

/// A test can start such a script with Node, so no report shows its lines.
#[test]
fn a_script_of_a_test_folder_counts_for_the_floor_only_when_the_product_uses_it() -> Fine {
    let project = |name: &str, run: &str, script: &str| {
        let files = [
            ("run.ts", format!("{run}{}", lines(6))),
            ("run.test.ts", test_of("run")),
            (script, lines(14).replace("const a", "const b")),
        ];
        let repo = app_two(name, &files)?;
        touch(&repo, "packages/app-two/src/run.test.ts")?;
        Ok::<Repo, Box<dyn Error>>(repo)
    };
    passes(&project("rules-floor-script", "", "tests/npm/tool.ts")?)?;
    let used = "export type { b1 } from \"./tests/npm/tool\";\n";
    let used = project("rules-floor-script-used", used, "tests/npm/tool.ts")?;
    let source = project("rules-floor-script-source", "", "npm/tool.ts")?;
    for repo in [used, source] {
        let found = refused(&repo)?;
        let [one] = found.as_slice() else {
            return Err(format!("{found:?}").into());
        };
        assert!(
            one.starts_with("packages/app-two/package.json:1 cover-floor: the tests run 6 of 20 ")
                && one.contains("npm/tool.ts (test-rules)"),
            "{one}"
        );
    }
    Ok(())
}

#[test]
fn a_package_with_the_name_of_a_test_folder_is_no_folder_of_tests() -> Fine {
    let files = [
        ("run.ts", lines(6)),
        ("run.test.ts", test_of("run")),
        ("big.ts", lines(14).replace("const a", "const b")),
    ];
    let mut repo = app_two("rules-floor-spec", &files)?;
    let packages = repo.root.join("packages");
    fs::rename(packages.join("app-two"), packages.join("spec"))?;
    repo.edit("bun.lock", |text| {
        text.replace("packages/app-two", "packages/spec")
    })?;
    commit(&mut repo)?;
    touch(&repo, "packages/spec/src/run.test.ts")?;
    let found = refused(&repo)?;
    assert!(
        found.len() == 1 && found[0].contains("cover-floor: the tests run 6 of 20 "),
        "{found:?}"
    );
    Ok(())
}

#[test]
fn deleted_tests_that_leave_too_little_cover_are_named() -> Fine {
    let repo = app_two(
        "rules-floor-deleted",
        &[
            ("run.ts", lines(14)),
            ("run.test.ts", test_of("run")),
            ("more.ts", lines(7)),
            ("more.test.ts", test_of("more")),
        ],
    )?;
    fs::remove_file(repo.root.join("packages/app-two/src/more.test.ts"))?;
    let line = refused(&repo)?.join("\n");
    assert!(
        line.starts_with("packages/app-two/package.json:1 cover-floor: "),
        "{line}"
    );
    assert!(line.contains("14 of 21 production lines"), "{line}");
    assert!(line.contains("src/more.ts"), "{line}");
    Ok(())
}

#[test]
fn a_package_that_is_only_picked_is_not_judged_and_a_changed_one_is() -> Fine {
    let mut repo = ready("rules-floor-dependent")?;
    write(&repo.root, "packages/consumer/src/heavy.ts", &lines(60))?;
    commit(&mut repo)?;
    touch(&repo, "packages/shared/src/money.test.ts")?;
    passes(&repo)?;
    fs::remove_dir_all(&repo.records)?;
    touch(&repo, "packages/consumer/src/summary.test.ts")?;
    passes(&repo)?;
    fs::remove_dir_all(&repo.records)?;
    // Only a run of all tests can judge the floor, and any test can read this file.
    write(&repo.root, "packages/consumer/data.json", "{}\n")?;
    let line = refused(&repo)?.join("\n");
    assert!(
        line.starts_with("packages/consumer/package.json:1 cover-floor: "),
        "{line}"
    );
    Ok(())
}

/// A function of complexity 10, whose body starts on the line after its head.
fn steps() -> String {
    let branches: String = (1..=9)
        .map(|n| format!("  if (a === {n}) {{\n    return \"{n}\";\n  }}\n"))
        .collect();
    format!(
        "export function step(a: number): string {{\n{branches}  return \"0\";\n}}\n\n\
         export function name(): string {{\n  return \"step\";\n}}\n"
    )
}

fn step_test(calls: &[u32]) -> String {
    let calls: String = calls
        .iter()
        .map(|n| format!("  expect(step({n})).not.toBe(\"\");\n"))
        .collect();
    format!(
        "import {{ expect, test }} from \"bun:test\";\nimport {{ name, step }} from \"./steps\";\n\n\
         test(\"steps\", () => {{\n{calls}  expect(name()).not.toBe(\"\");\n}});\n"
    )
}

fn complex(name: &str, calls: &[u32]) -> Result<Repo, Box<dyn Error>> {
    app_two(
        name,
        &[
            // Tested lines enough that the cover of the package stays above the floor.
            ("run.ts", lines(100)),
            ("run.test.ts", test_of("run")),
            ("steps.ts", steps()),
            ("steps.test.ts", step_test(calls)),
        ],
    )
}

const STEPS: &str = "packages/app-two/src/steps.ts";

fn edit_step(repo: &Repo) -> Fine {
    repo.edit(STEPS, |text| {
        text.replace("return \"1\";", "return \"one\";")
    })
}

#[test]
fn a_changed_complex_function_with_too_few_tests_is_named_and_an_untouched_one_is_not() -> Fine {
    let untouched = complex("rules-risk-old", &[1])?;
    untouched.edit(STEPS, |text| {
        text.replace("return \"step\";", "return \"steps\";")
    })?;
    passes(&untouched)?;
    let touched = complex("rules-risk-touched", &[1])?;
    edit_step(&touched)?;
    let line = refused(&touched)?.join("\n");
    let wanted = format!("{STEPS}:1 hard-eng.risk: complexity 10, tests run ");
    assert!(line.starts_with(&wanted), "{line}");
    assert_eq!(line.lines().count(), 1, "{line}");
    Ok(())
}

/// The other lines of the function are not tested, but no line of the change is its own.
#[test]
fn a_complex_function_of_which_only_the_format_changed_is_not_judged() -> Fine {
    let mut repo = complex("rules-risk-format", &[1])?;
    repo.edit(STEPS, |text| text.replacen("  if (", "    if   (", 1))?;
    commit(&mut repo)?;
    repo.edit(STEPS, |_| steps())?;
    passes(&repo)
}

#[test]
fn a_changed_complex_function_that_its_tests_run_whole_passes() -> Fine {
    let repo = complex("rules-risk-tested", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10])?;
    edit_step(&repo)?;
    passes(&repo)
}

#[test]
fn a_folder_that_another_branch_left_does_not_stop_the_risk_score() -> Fine {
    let repo = complex("rules-left-folder", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10])?;
    write(
        &repo.root,
        "packages/old/node_modules/kit/index.js",
        "module.exports = 1;\n",
    )?;
    edit_step(&repo)?;
    passes(&repo)
}

#[test]
fn a_new_complex_function_that_no_test_loads_is_named() -> Fine {
    let repo = app_two(
        "rules-risk-unloaded",
        &[("run.ts", lines(100)), ("run.test.ts", test_of("run"))],
    )?;
    write(&repo.root, "packages/app-two/src/fresh.ts", &steps())?;
    let line = refused(&repo)?.join("\n");
    assert!(
        line.starts_with("packages/app-two/src/fresh.ts:1 hard-eng.risk: complexity 10, "),
        "{line}"
    );
    Ok(())
}

/// The fixture with `app-two` made of one function whose branch only its last test case tells.
fn decided(name: &str) -> Result<(Repo, String), Box<dyn Error>> {
    let code = "export function isBig(a: number): boolean {\n  return a > 10;\n}\n";
    let kept = "import { expect, test } from \"bun:test\";\nimport { isBig } from \"./big\";\n\n\
                test(\"far\", () => {\n  expect(isBig(99)).toBe(true);\n});\n";
    let edge = "\ntest(\"edge\", () => {\n  expect(isBig(10)).toBe(false);\n});\n";
    let whole = format!("{kept}{edge}");
    let repo = app_two(name, &[("big.ts", code.to_owned()), ("big.test.ts", whole)])?;
    Ok((repo, edge.to_owned()))
}

const BIG_TEST: &str = "packages/app-two/src/big.test.ts";

#[test]
fn a_removed_test_that_alone_catches_a_fault_is_named_and_passes_when_its_check_moved() -> Fine {
    let (repo, edge) = decided("rules-removed")?;
    repo.edit(BIG_TEST, |text| text.replace(&edge, ""))?;
    let lines = refused(&repo)?;
    assert_eq!(lines.len(), 1, "{lines:#?}");
    let start = format!("{BIG_TEST}:8 removed-test: edge: ");
    assert!(lines[0].starts_with(&start), "{lines:#?}");
    fs::remove_dir_all(&repo.records)?;
    repo.edit(BIG_TEST, |text| {
        text.replace(
            "expect(isBig(99)).toBe(true);",
            "expect(isBig(99)).toBe(true);\n  expect(isBig(10)).toBe(false);",
        )
    })?;
    passes(&repo)
}

#[test]
fn a_removed_test_that_gives_no_finding_looks_for_no_revert() -> Fine {
    let (repo, edge) = decided("rules-no-walk")?;
    repo.edit(BIG_TEST, |text| {
        text.replace(&edge, "").replace(
            "expect(isBig(99)).toBe(true);",
            "expect(isBig(99)).toBe(true);\n  expect(isBig(10)).toBe(false);",
        )
    })?;
    let counting = repo.root.with_file_name("counting");
    let log = counting.join("started");
    fs::create_dir_all(&counting)?;
    let path = std::env::var("PATH")?;
    program_file::program_file(
        &counting.join("git"),
        &format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nPATH='{path}'\nexec git \"$@\"\n",
            hard_eng::git::path_text(&log)?
        ),
    )?;
    let path = format!("{}:{path}", hard_eng::git::path_text(&counting)?);
    let out = repo.run_with_env("verify", &[("PATH", path.as_str())])?;
    assert!(out.status.success(), "{}", said(&out));
    let started = fs::read_to_string(&log)?;
    assert!(started.contains("write-tree"), "{started}");
    assert!(!started.contains("rev-list --first-parent"), "{started}");
    Ok(())
}

/// The second verify reads the stored answer, and it says the same.
#[test]
fn a_removed_test_of_a_guard_that_went_is_named_in_a_pass() -> Fine {
    let guard = "  if (a === 0) return true;\n";
    let code =
        format!("export function isBig(a: number): boolean {{\n{guard}  return a > 10;\n}}\n");
    let zero = "\ntest(\"zero\", () => {\n  expect(isBig(0)).toBe(true);\n});\n";
    let tests = format!(
        "import {{ expect, test }} from \"bun:test\";\nimport {{ isBig }} from \"./big\";\n\n\
         test(\"far\", () => {{\n  expect(isBig(99)).toBe(true);\n  expect(isBig(10)).toBe(false);\n}});\n{zero}"
    );
    let repo = app_two("rules-guard", &[("big.ts", code), ("big.test.ts", tests)])?;
    repo.edit("packages/app-two/src/big.ts", |text| {
        text.replace(guard, "")
    })?;
    repo.edit(BIG_TEST, |text| text.replace(zero, ""))?;
    let line = format!(
        "{JOB}: these removed tests fail against the new code, and they ran no changed line of code: {BIG_TEST}:9 zero"
    );
    for _ in 0..2 {
        let out = repo.run("verify")?;
        assert!(out.status.success(), "{}", said(&out));
        assert!(said(&out).contains(&line), "{}", said(&out));
    }
    Ok(())
}

/// A second fault of such a file, here a name that the change took away, is hidden behind the address that Bun cannot load.
#[test]
fn a_test_that_is_left_to_deno_is_named_in_a_pass() -> Fine {
    let (mut repo, edge) = decided("rules-deno")?;
    let covers = "import { expect, test } from \"bun:test\";\nimport { isBig } from \"./big\";\n\ntest(\"both\", () => {\n  expect([10, 99].map(isBig)).toEqual([false, true]);\n});\n";
    let deno = "import { assert } from \"jsr:@std/assert\";\nimport { LIMIT } from \"../src/limit.ts\";\nimport { isBig } from \"../src/big.ts\";\n\nDeno.test(\"limit\", () => assert(isBig(LIMIT)));\n";
    let folder = "packages/app-two";
    write(&repo.root, &format!("{folder}/src/both.test.ts"), covers)?;
    write(
        &repo.root,
        &format!("{folder}/src/limit.ts"),
        "export const LIMIT = 11;\n",
    )?;
    write(&repo.root, &format!("{folder}/functions/deno.json"), "{}\n")?;
    write(&repo.root, &format!("{folder}/functions/big_test.ts"), deno)?;
    commit(&mut repo)?;
    write(
        &repo.root,
        &format!("{folder}/src/limit.ts"),
        "export const OTHER = 11;\n",
    )?;
    repo.edit(BIG_TEST, |text| text.replace(&edge, ""))?;
    let named = |names: &[&str], more: &str| {
        let files: Vec<String> = names
            .iter()
            .map(|name| format!("{folder}/functions/{name}_test.ts"))
            .collect();
        format!(
            "Bun cannot load these tests of Deno, so no fault was asked of them: {}{more}\n",
            files.join(", ")
        )
    };
    let out = repo.run("verify")?;
    assert!(said(&out).contains(&named(&["big"], "")), "{}", said(&out));
    // With many of them the line stays short.
    for name in ["a", "b", "c", "d"] {
        write(
            &repo.root,
            &format!("{folder}/functions/{name}_test.ts"),
            deno,
        )?;
    }
    let out = repo.run("verify")?;
    let more = " and 2 more, under tests_that_only_deno_can_run in test-rules.evidence.json";
    assert!(
        said(&out).contains(&named(&["a", "b", "big"], more)),
        "{}",
        said(&out)
    );
    Ok(())
}

/// No line of code runs in such a test.
#[test]
fn a_removed_test_of_a_text_file_that_changed_is_named_in_a_pass() -> Fine {
    let head =
        "import { expect, test } from \"bun:test\";\nimport { readFileSync } from \"node:fs\";\n\n";
    let kept = "test(\"one\", () => {\n  expect(1).toBe(1);\n});\n";
    let read = "\ntest(\"query\", () => {\n  expect(readFileSync(`${import.meta.dir}/one.sql`, \"utf8\")).toBe(\"select 1;\\n\");\n});\n";
    let repo = app_two(
        "rules-text",
        &[
            ("one.sql", "select 1;\n".to_owned()),
            ("one.test.ts", format!("{head}{kept}{read}")),
        ],
    )?;
    write(&repo.root, "packages/app-two/src/one.sql", "select 2;\n")?;
    let test = "packages/app-two/src/one.test.ts";
    repo.edit(test, |text| text.replace(read, ""))?;
    let out = repo.run("verify")?;
    assert!(out.status.success(), "{}", said(&out));
    let line = format!("they ran no changed line of code: {test}:8 query");
    assert!(said(&out).contains(&line), "{}", said(&out));
    Ok(())
}

/// From its old folder the test finds no package any more, so nothing can judge it.
#[test]
fn a_test_that_goes_while_its_package_moves_is_named_in_a_pass() -> Fine {
    let mut repo = ready("rules-package-moved")?;
    let old = "packages/consumer";
    let extra = "import { expect, test } from \"bun:test\";\nimport * as one from \"@fixture/app-one\";\nimport * as summary from \"./summary\";\n\ntest(\"both\", () => {\n  expect(one).toBeDefined();\n  expect(summary).toBeDefined();\n});\n";
    write(&repo.root, &format!("{old}/src/both.test.ts"), extra)?;
    repo.append(
        &format!("{old}/src/summary.test.ts"),
        "\nimport \"./index\";\n",
    )?;
    commit(&mut repo)?;
    locks::commit_matching_lock(&mut repo)?;
    fs::remove_file(repo.root.join(old).join("src/both.test.ts"))?;
    fs::rename(repo.root.join(old), repo.root.join("packages/buyer"))?;
    repo.edit("bun.lock", |text| {
        text.replace("packages/consumer", "packages/buyer")
    })?;
    let out = repo.run("verify")?;
    assert!(
        said(&out).contains(&format!("{old}/src/both.test.ts:5 both")),
        "{}",
        said(&out)
    );
    assert!(out.status.success(), "{}", said(&out));
    Ok(())
}

/// The old test throws while it loads, because the file has another form now.
#[test]
fn a_test_that_read_a_rewritten_text_file_while_it_loaded_is_named_in_a_pass() -> Fine {
    let tests = |key: &str| {
        format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ readFileSync }} from \"node:fs\";\n\nconst text = readFileSync(`${{import.meta.dir}}/flow.yml`, \"utf8\");\nconst found = /^{key}: (.*)$/m.exec(text);\nif (!found) throw new Error(\"no {key}\");\n\ntest(\"the {key} job\", () => {{\n  expect(found[1]).toBe(\"yes\");\n}});\n"
        )
    };
    let repo = app_two(
        "rules-text-load",
        &[
            ("flow.yml", "old: yes\n".to_owned()),
            ("one.test.ts", tests("old")),
        ],
    )?;
    let test = "packages/app-two/src/one.test.ts";
    write(&repo.root, test, &tests("new"))?;
    write(&repo.root, "packages/app-two/src/flow.yml", "new: yes\n")?;
    let out = repo.run("verify")?;
    assert!(out.status.success(), "{}", said(&out));
    let line = format!(
        "{JOB}: these removed tests do not load against the new code, so they are not judged: {test}:8 the old job"
    );
    assert!(said(&out).contains(&line), "{}", said(&out));
    Ok(())
}

#[test]
fn a_package_leaves_with_its_tests_and_cannot_move_without_them() -> Fine {
    let (mut repo, _) = decided("rules-package-gone")?;
    locks::commit_matching_lock(&mut repo)?;
    let old = repo.root.join("packages/app-two");
    let new = repo.root.join("packages/app-three");
    fs::rename(&old, &new)?;
    repo.edit("packages/app-three/package.json", |text| {
        text.replace("app-two", "app-three")
    })?;
    fs::remove_file(new.join("src/big.test.ts"))?;
    locks::write_matching_lock(&repo)?;
    repo.edit("bun.lock", |text| {
        text.replace("\"@fixture/app-two", "\"@fixture/app-three")
            .replace("workspace:packages/app-two", "workspace:packages/app-three")
    })?;
    let lines = refused(&repo)?;
    assert!(
        lines.iter().any(|line| line.contains("removed-test: edge")),
        "{lines:#?}"
    );
    fs::remove_dir_all(&new)?;
    fs::remove_dir_all(&repo.records)?;
    locks::write_matching_lock(&repo)?;
    repo.edit("bun.lock", |text| {
        let left = text
            .lines()
            .filter(|line| !line.contains("workspace:packages/app-three"));
        left.collect::<Vec<_>>().join("\n") + "\n"
    })?;
    let gone = repo.run("verify")?;
    assert!(gone.status.success(), "{}", said(&gone));
    Ok(())
}

fn named_function(name: &str) -> Result<Repo, Box<dyn Error>> {
    app_two(
        name,
        &[
            (
                "name.ts",
                "export const word = \"one\";\n\nexport function name(): string {\n  return word;\n}\n"
                    .to_owned(),
            ),
            ("name.test.ts", test_of("name").replace("toBeDefined();", "toBeDefined();\n  all.name();")),
        ],
    )
}

#[test]
fn with_no_fallow_the_job_is_owed_only_when_a_function_changed() -> Fine {
    let xdg = data::data_with("rules-bun-alone-data", &["bun"])?;
    let env = [("XDG_DATA_HOME", hard_eng::git::path_text(&xdg)?)];
    let constant = named_function("rules-no-fallow-constant")?;
    constant.edit(NAME, |text| text.replace("\"one\"", "\"two\""))?;
    let out = constant.run_with_env("verify", &env)?;
    assert!(out.status.success(), "{}", said(&out));

    let function = named_function("rules-no-fallow-function")?;
    function.edit(NAME, |text| {
        text.replace("return word;", "return `${word}`;")
    })?;
    let out = function.run_with_env("verify", &env)?;
    let lines = said(&out);
    assert_eq!(out.status.code(), Some(1), "{lines}");
    let step = format!("{JOB}: not run, fallow 4.1.0 is not installed. Next step: run {NEXT}");
    assert!(lines.contains(&step), "{lines}");
    let owed = format!("{JOB} (no-tool) run {NEXT}");
    assert!(lines.contains(&owed), "{lines}");
    assert_eq!(function.records(&[JOB])?.len(), 0, "{lines}");
    Ok(())
}

#[test]
fn a_change_of_each_form_of_function_needs_fallow() -> Fine {
    let xdg = data::data_with("rules-forms-data", &["bun"])?;
    let env = [("XDG_DATA_HOME", hard_eng::git::path_text(&xdg)?)];
    let source = "export const word = \"one\";\n\nexport const arrow = () =>\n  word;\n\nexport const value = function () {\n  return word;\n};\n\nexport const held = {\n  method() {\n    return word;\n  },\n};\n\nexport function* many() {\n  yield word;\n}\n";
    let calls = "toBeDefined();\n  all.arrow();\n  all.value();\n  all.held.method();\n  all.many().next();";
    let forms = [
        ("  word;", "  `${word}`;"),
        ("  return word;\n};", "  return `${word}`;\n};"),
        ("    return word;", "    return `${word}`;"),
        ("yield word;", "yield `${word}`;"),
    ];
    for (number, (old, new)) in forms.into_iter().enumerate() {
        let repo = app_two(
            &format!("rules-forms-{number}"),
            &[
                ("name.ts", source.to_owned()),
                (
                    "name.test.ts",
                    test_of("name").replace("toBeDefined();", calls),
                ),
            ],
        )?;
        repo.edit(NAME, |text| text.replace(old, new))?;
        let out = repo.run_with_env("verify", &env)?;
        assert!(said(&out).contains(NEXT), "{old}: {}", said(&out));
    }
    Ok(())
}

#[test]
fn a_second_run_answers_from_the_store_and_starts_no_tool() -> Fine {
    let xdg = with_both("rules-store-data")?;
    let env = [
        ("XDG_DATA_HOME", hard_eng::git::path_text(&xdg)?),
        ("HARD_ENG_STATS", "1"),
    ];
    let repo = named_function("rules-store")?;
    repo.edit(NAME, |text| {
        text.replace("return word;", "return `${word}`;")
    })?;
    let first = repo.run_with_env("verify", &env)?;
    assert!(first.status.success(), "{}", said(&first));
    fs::remove_dir_all(xdg.join("hard-eng/tools/fallow"))?;
    fs::remove_dir_all(&repo.records)?;
    let second = repo.run_with_env("verify", &env)?;
    assert!(second.status.success(), "{}", said(&second));
    let records = repo.records(&["js-test", "changed-lines-covered", JOB])?;
    assert_eq!(records.len(), 3, "{}", said(&second));
    for (job, record) in records {
        let is_stored = matches!(record.evidence, Evidence::StoreHit { .. });
        assert!(is_stored, "{job}: {record:?}");
    }
    repo.edit(NAME, |text| text.replace("`${word}`", "`${word}` + \"\""))?;
    fs::remove_dir_all(&repo.records)?;
    let changed = repo.run_with_env("verify", &env)?;
    assert!(said(&changed).contains(NEXT), "{}", said(&changed));
    Ok(())
}

#[test]
fn nothing_is_stored_in_ci() -> Fine {
    let xdg = with_both("rules-ci-data")?;
    let repo = named_function("rules-ci")?;
    repo.edit(NAME, |text| {
        text.replace("return word;", "return `${word}`;")
    })?;
    let sha = git(&repo.root, &["rev-parse", "HEAD"])?;
    let env = [
        ("XDG_DATA_HOME", hard_eng::git::path_text(&xdg)?),
        ("CI", "true"),
        ("GITHUB_ACTIONS", "true"),
        (
            "GITHUB_WORKFLOW_REF",
            "owner/name/.github/workflows/ci.yml@refs/heads/base",
        ),
        ("GITHUB_RUN_ID", "7"),
        ("GITHUB_RUN_ATTEMPT", "1"),
        ("GITHUB_SHA", &sha),
        ("GITHUB_EVENT_NAME", "pull_request"),
    ];
    let first = repo.run_with_env("verify", &env)?;
    assert!(first.status.success(), "{}", said(&first));
    fs::remove_dir_all(xdg.join("hard-eng/tools/fallow"))?;
    fs::remove_dir_all(&repo.records)?;
    let second = repo.run_with_env("verify", &env)?;
    assert_eq!(second.status.code(), Some(1), "{}", said(&second));
    assert!(said(&second).contains(NEXT), "{}", said(&second));
    Ok(())
}

#[test]
fn after_a_failed_test_the_job_is_owed_and_does_not_start() -> Fine {
    let repo = named_function("rules-failed-test")?;
    repo.edit(NAME, |text| {
        text.replace("return word;", "return `${word}`;")
    })?;
    repo.append(
        "packages/app-two/src/name.test.ts",
        "\ntest(\"no\", () => {\n  expect(all.word).toBe(\"two\");\n});\n",
    )?;
    let out = repo.run("verify")?;
    let lines = said(&out);
    assert_eq!(out.status.code(), Some(1), "{lines}");
    assert!(
        lines.contains(&format!("{JOB} (needs-job js-test)")),
        "{lines}"
    );
    assert_eq!(repo.records(&[JOB])?.len(), 0, "{lines}");
    Ok(())
}

/// One file of a report as the pinned Bun writes it: the time of the file holds its hooks, and the
/// time of a case does not.
fn suite(file: &str, whole: &str, cases: &[&str]) -> String {
    let count = cases.len();
    let cases: String = cases
        .iter()
        .enumerate()
        .map(|(n, time)| {
            format!("<testcase name=\"c{n}\" classname=\"\" time=\"{time}\" file=\"{file}\" line=\"2\" assertions=\"0\" />")
        })
        .collect();
    format!(
        "<testsuite name=\"{file}\" file=\"{file}\" tests=\"{count}\" assertions=\"0\" failures=\"0\" skipped=\"0\" time=\"{whole}\">{cases}</testsuite>"
    )
}

fn junit(suites: &[String]) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"bun test\">{}</testsuites>\n",
        suites.concat()
    )
}

#[test]
fn a_test_file_that_takes_more_than_sixty_seconds_is_named() -> Fine {
    let report = junit(&[
        // Cases that run side by side take longer together than the file.
        suite("src/cases.test.ts", "40.5", &["30.000001", "30"]),
        // A slow hook is time of the file and of no case.
        suite("src/hook.test.ts", "75.25", &["0.000131"]),
        suite("src/just.test.ts", "60", &["30", "30.000000"]),
        suite(
            "src/quick.test.ts",
            "1.511625542",
            &["0.000158", "1.20352", "0"],
        ),
    ]);
    let found: Vec<_> = slow_tests("packages/app-two", &report)?
        .into_iter()
        .map(|one| (one.file, one.line, one.rule, one.message))
        .collect();
    let named = |file: &str, seconds: &str| {
        let said = format!(
            "its tests take {seconds} s, and one test file may take 60 s. Make its tests faster, or split the file"
        );
        (
            format!("packages/app-two/src/{file}.test.ts"),
            Some(1),
            Some("slow-test".to_owned()),
            Some(said),
        )
    };
    assert_eq!(found, [named("cases", "60.1"), named("hook", "75.3")]);
    Ok(())
}

#[test]
fn a_report_with_a_time_of_an_unknown_form_is_refused_by_name() {
    let good = junit(&[suite("src/a.test.ts", "2", &["1.5"])]);
    assert_eq!(slow_tests("", &good), Ok(Vec::new()));
    for time in ["1e3", "-1", "1.2.3", "1.", ".5", "NaN", ""] {
        for report in [
            junit(&[suite("src/a.test.ts", time, &["1"])]),
            junit(&[suite("src/a.test.ts", "1", &[time])]),
        ] {
            let why = slow_tests("", &report).err().unwrap_or_default();
            let wanted = format!("gives src/a.test.ts the time {time:?}");
            assert!(why.contains(&wanted), "{time}: {why}");
        }
    }
    let silent = good.replace(" time=\"1.5\"", "");
    let why = slow_tests("", &silent).err().unwrap_or_default();
    assert!(why.contains("gives src/a.test.ts no time"), "{why}");
    assert!(slow_tests("", "<testsuites>").is_err());
}

/// A mark in `.gitattributes` says the same as a header of the tool.
#[test]
fn a_file_that_a_mark_calls_generated_does_not_count_for_the_floor() -> Fine {
    let mut repo = app_two(
        "rules-floor-marked",
        &[
            ("run.ts", lines(14)),
            ("run.test.ts", test_of("run")),
            ("table.ts", lines(30)),
        ],
    )?;
    touch(&repo, "packages/app-two/src/run.test.ts")?;
    let line = refused(&repo)?.join("\n");
    assert!(line.contains("14 of 44 production lines"), "{line}");
    fs::remove_dir_all(&repo.records)?;
    let mark = "packages/app-two/src/table.ts linguist-generated\n";
    write(&repo.root, ".gitattributes", mark)?;
    commit(&mut repo)?;
    touch(&repo, "packages/app-two/src/run.test.ts")?;
    passes(&repo)
}

#[test]
fn a_new_comment_in_a_complex_function_is_no_change_of_it() -> Fine {
    let repo = complex("rules-risk-comment", &[1])?;
    let note = "  // One word for each number.\n\n  if (a === 1) {";
    repo.edit(STEPS, |text| text.replace("  if (a === 1) {", note))?;
    passes(&repo)?;
    fs::remove_dir_all(&repo.records)?;
    edit_step(&repo)?;
    let lines = refused(&repo)?;
    assert_eq!(lines.len(), 1, "{lines:#?}");
    Ok(())
}

/// The text of the case is still there, but no run reports it.
#[test]
fn a_test_that_moves_under_a_condition_or_into_an_unused_function_is_removed() -> Fine {
    let (mut repo, edge) = decided("rules-guarded")?;
    let start = format!("{BIG_TEST}:8 removed-test: edge: ");
    let around = |before: &str, after: &str| {
        let guarded = format!("\n{before} {{{edge}}}{after}\n");
        repo.edit(BIG_TEST, |text| text.replace(&edge, &guarded))
    };
    for (before, is_left_out) in [
        ("if (process.env[\"SLOW\"] === \"1\")", true),
        ("export function later(): void", true),
        ("describe(\"group\", () =>", false),
        ("if (process.env[\"SLOW\"] !== \"1\")", false),
    ] {
        around(
            before,
            if is_left_out || !before.ends_with('>') {
                ""
            } else {
                ");"
            },
        )?;
        if before.starts_with("describe") {
            repo.edit(BIG_TEST, |text| {
                text.replace("{ expect", "{ describe, expect")
            })?;
        }
        if is_left_out {
            let lines = refused(&repo)?;
            assert!(
                lines.len() == 1 && lines[0].starts_with(&start),
                "{lines:#?}"
            );
        } else {
            passes(&repo)?;
        }
        fs::remove_dir_all(&repo.records)?;
        git(&repo.root, &["checkout", "--", "."])?;
    }
    // Such a case of the base may have been left out there too.
    around("if (process.env[\"SLOW\"] === \"1\")", "")?;
    commit(&mut repo)?;
    touch(&repo, BIG_TEST)?;
    passes(&repo)
}

#[test]
fn a_test_file_whose_old_text_cannot_be_read_is_named() -> Fine {
    let (mut repo, edge) = decided("rules-unread")?;
    // The parser does not know this form.
    repo.append(BIG_TEST, "\nexport type * from \"./big\";\n")?;
    commit(&mut repo)?;
    repo.edit(BIG_TEST, |text| text.replace(&edge, ""))?;
    let out = repo.run("verify")?;
    let line = format!(
        "{JOB}: the base text of these test files cannot be read, so no test that left them is judged: {BIG_TEST}"
    );
    assert!(said(&out).contains(&line), "{}", said(&out));
    Ok(())
}

fn undo_base(name: &str) -> Result<Repo, Box<dyn Error>> {
    let (mut repo, edge) = decided(name)?;
    let code = "packages/app-two/src/big.ts";
    let old =
        "\nexport const legacy: number[] = [];\nif (legacy.length > 0) {\n  legacy.push(1);\n}\n";
    repo.append(code, old)?;
    repo.edit(BIG_TEST, |text| text.replace(&edge, ""))?;
    commit(&mut repo)?;
    repo.edit(code, |text| text.replace(old, ""))?;
    repo.append(BIG_TEST, &edge)?;
    commit(&mut repo)?;
    git(&repo.root, &["revert", "--no-edit", "HEAD"])?;
    Ok(repo)
}

#[test]
fn a_revert_to_a_recent_base_commit_is_judged_against_it_and_one_more_line_is_not() -> Fine {
    let repo = undo_base("rules-undo")?;
    let out = repo.run("verify")?;
    let all = said(&out);
    assert!(out.status.success(), "{all}");
    let records = repo.records(&[JOB, "changed-lines-covered"])?;
    for (job, result) in [
        (JOB, Outcome::Success),
        ("changed-lines-covered", Outcome::Skipped),
    ] {
        let record = records.get(job).ok_or("no record")?;
        assert_eq!(record.result, result, "{all}");
    }
    let base = repo.base.get(..9).ok_or("short base")?;
    assert!(all.contains(&format!("this undoes {base}")), "{all}");
    fs::remove_dir_all(&repo.records)?;
    let again = said(&repo.run("verify")?);
    let records = repo.records(&[JOB])?;
    let stored = &records.get(JOB).ok_or("no record")?.evidence;
    let Evidence::StoreHit { path, .. } = stored else {
        return Err(format!("not stored: {again}").into());
    };
    let kept = fs::read_to_string(path)?;
    assert!(kept.contains(&format!("this undoes {base}")), "{kept}");
    assert!(
        again.contains(&format!("this undoes {base}")),
        "a stored result tells the undo too: {again}"
    );
    let more = undo_base("rules-undo-more")?;
    more.append("packages/app-two/src/big.ts", "export const more = 1;\n")?;
    let out = more.run("verify")?;
    let all = said(&out);
    assert_eq!(out.status.code(), Some(1), "{all}");
    assert!(all.contains(" removed-test: edge: "), "{all}");
    assert!(
        all.contains("no test reaches this line (changed-lines-covered)"),
        "{all}"
    );
    Ok(())
}

/// #2136: Bun cannot load a test of Deno, so what it imports is read from its text.
#[test]
fn verify_names_no_removed_deno_test_whose_relative_import_changed() -> Fine {
    let mut repo = ready("rules-removed-deno")?;
    let head = "import { assert } from \"@own/check\";\nimport { price } from \"./handler.ts\";\nconst it = (name: string, run: () => void) => Deno.test(name, run);\nit(\"ten\", () => assert(price(10) === 2));\n";
    let handler = "export const price = (total: number) => total > 5 ? 2 : 0;\n";
    let test = "packages/app-two/functions/handler_test.ts";
    let folder = repo.root.join("packages/app-two/functions");
    fs::create_dir(&folder)?;
    write(
        &folder,
        "deno.json",
        "{ \"imports\": { \"@own/check\": \"./check.ts\" } }\n",
    )?;
    write(
        &folder,
        "check.ts",
        "export const assert = (holds: boolean) => {\n  if (!holds) throw new Error(\"not so\");\n};\n",
    )?;
    write(&folder, "handler.ts", handler)?;
    let other = "export const other = () => 1;\n";
    write(&folder, "other.ts", other)?;
    write(
        &folder,
        "other_test.ts",
        "import { other } from \"./other.ts\";\nDeno.test(\"other\", () => {\n  other();\n});\n",
    )?;
    let two = format!("{head}it(\"one\", () => assert(price(1) === 0));\n");
    write(&repo.root, test, &two)?;
    commit(&mut repo)?;
    write(&repo.root, test, head)?;
    touch(&repo, "packages/shared/src/money.test.ts")?;
    write(&folder, "other.ts", &other.replace('1', "2"))?;
    let out = repo.run("verify")?;
    let lines = found(&out);
    let start = format!("{test}:5 removed-test: one: ");
    assert!(
        lines.len() == 1 && lines[0].starts_with(&start),
        "{}",
        said(&out)
    );
    fs::remove_dir_all(&repo.records)?;
    write(&folder, "handler.ts", &handler.replace("> 5", ">= 5"))?;
    let out = repo.run("verify")?;
    assert_eq!(found(&out), Vec::<String>::new(), "{}", said(&out));
    let records = repo.records(&[JOB])?;
    let record = records.get(JOB).ok_or("no test-rules record")?;
    assert_eq!(record.result, Outcome::Success, "{}", said(&out));
    let unloaded = format!(
        "{JOB}: these removed tests do not load against the new code, so they are not judged: {test}:5 one"
    );
    assert!(
        said(&out).lines().any(|line| line == unloaded),
        "{}",
        said(&out)
    );
    Ok(())
}
