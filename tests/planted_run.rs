mod command;
mod planted_project;

use planted_project::{Project, git};
use std::error::Error;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

type Fine = Result<(), Box<dyn Error>>;

const CHECK: &str = r#"export function check(a: number, b: number, on: boolean, log: string[]): number {
  log.push("start");
  if (on) {
    return a + b;
  }
  const both = a > 0 && b > 0;
  const flag = false;
  return both || flag ? 1 : 2;
}
"#;

const STRONG: &str = r#"import { expect, test } from "bun:test";
import { check } from "./check";
test("on", () => {
  const log: string[] = [];
  expect(check(2, 3, true, log)).toBe(5);
  expect(log).toEqual(["start"]);
});
test("both", () => expect(check(1, 1, false, [])).toBe(1));
test("not the first", () => expect(check(0, 1, false, [])).toBe(2));
test("not the second", () => expect(check(1, 0, false, [])).toBe(2));
"#;

const WEAK: &str = r#"import { expect, test } from "bun:test";
import { check } from "./check";
test("runs", () => {
  check(2, 3, true, []);
  check(1, 1, false, []);
  expect(1).toBe(1);
});
"#;

fn faults(project: &Project) -> Result<Command, Box<dyn Error>> {
    let mut command = command::program()?;
    command
        .args(["faults", "--base", &project.base])
        .current_dir(&project.root);
    Ok(command)
}

fn report(project: &Project) -> Result<String, Box<dyn Error>> {
    let before = project.state()?;
    let out = faults(project)?.output()?;
    let printed = String::from_utf8(out.stdout)?;
    let errors = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(0), "{printed}{errors}");
    assert_eq!(project.state()?, before);
    Ok(printed)
}

/// The base has no line of `file`, so each line is changed.
fn added(name: &str, file: &str, source: &str, test: &str) -> Result<Project, Box<dyn Error>> {
    let project = Project::new(name, &[])?;
    project.write(file, source)?;
    project.write("src/check.test.ts", test)?;
    Ok(project)
}

const ALL: [&str; 11] = [
    "src/check.ts:2:3 the call is removed",
    "src/check.ts:3:7 the condition is negated",
    "src/check.ts:4:12 the returned value becomes undefined",
    "src/check.ts:4:14 `+` becomes `-`",
    "src/check.ts:6:18 `>` becomes `>=`",
    "src/check.ts:6:22 `&&` becomes `||`",
    "src/check.ts:6:27 `>` becomes `>=`",
    "src/check.ts:7:16 `false` becomes `true`",
    "src/check.ts:8:10 the returned value becomes undefined",
    "src/check.ts:8:10 the condition is negated",
    "src/check.ts:8:15 `||` becomes `&&`",
];

#[test]
fn each_kind_of_fault_is_killed_by_tests_that_check_it_and_survives_tests_that_do_not() -> Fine {
    let project = added("planted-strong", "src/check.ts", CHECK, STRONG)?;
    let printed = report(&project)?;
    assert_eq!(
        printed,
        "hard-eng faults: 11 planted in the changed lines: 11 killed, 0 survived, 0 not judged\n\
         This report blocks nothing.\n"
    );

    let project = added("planted-weak", "src/check.ts", CHECK, WEAK)?;
    let printed = report(&project)?;
    let survived: String = ALL.map(|one| format!("survived: {one}\n")).concat();
    assert_eq!(
        printed,
        format!(
            "hard-eng faults: 11 planted in the changed lines: 0 killed, 11 survived, 0 not judged\n\
             {survived}This report blocks nothing.\n"
        )
    );
    assert_eq!(report(&project)?, printed);

    // Bun cannot load this test of Deno, so the report says what it did not ask.
    project.write("functions/deno.json", "{}\n")?;
    let deno = "import { check } from \"../src/check.ts\";\nDeno.test(\"on\", () => { check(2, 3, true, []); });\n";
    project.write("functions/check_test.ts", deno)?;
    let line = "The tests that only Deno can run were not asked.\nThis report";
    assert_eq!(report(&project)?, printed.replace("This report", line));
    Ok(())
}

#[test]
fn a_fault_that_makes_a_loop_endless_is_killed_at_the_time_limit() -> Fine {
    let source = "export function count(n: number) {\n  let i = 0;\n  while (i < n) {\n    i = i + 1;\n  }\n  return i;\n}\n";
    let test = "import { expect, test } from \"bun:test\";\nimport { count } from \"./check\";\ntest(\"counts\", () => expect(count(3)).toBe(3));\n";
    let project = added("planted-endless", "src/check.ts", source, test)?;
    let started = Instant::now();
    let printed = report(&project)?;
    assert!(
        printed.starts_with("hard-eng faults: 4 planted in the changed lines: 4 killed"),
        "{printed}"
    );
    assert!(started.elapsed() >= Duration::from_secs(10), "{printed}");
    Ok(())
}

#[test]
fn nothing_is_judged_when_the_tests_do_not_pass_without_a_fault() -> Fine {
    let test = "import { expect, test } from \"bun:test\";\nimport { one } from \"./check\";\ntest(\"one\", () => expect(one).toBe(false));\n";
    let project = added(
        "planted-red",
        "src/check.ts",
        "export const one = true;\n",
        test,
    )?;
    assert_eq!(
        report(&project)?,
        "hard-eng faults: 1 planted in the changed lines: 0 killed, 0 survived, 1 not judged\n\
         not judged: src/check.ts:1:20 `true` becomes `false`: the tests do not pass without a fault: src/check.test.ts: one\n\
         This report blocks nothing.\n"
    );
    Ok(())
}

#[test]
fn a_fault_in_a_file_that_no_test_reaches_survives_and_a_file_that_does_not_parse_is_named() -> Fine
{
    let test =
        "import { expect, test } from \"bun:test\";\ntest(\"other\", () => expect(1).toBe(1));\n";
    let project = added(
        "planted-unreached",
        "src/check.ts",
        "export const one = true;\n",
        test,
    )?;
    project.write("src/broken.ts", "export const = ;\n")?;
    assert_eq!(
        report(&project)?,
        "hard-eng faults: 1 planted in the changed lines: 0 killed, 1 survived, 0 not judged\n\
         survived: src/check.ts:1:20 `true` becomes `false`\n\
         not judged: src/broken.ts does not parse\n\
         This report blocks nothing.\n"
    );
    Ok(())
}

#[test]
fn one_run_plants_twenty_faults_and_tells_how_many_it_left_out() -> Fine {
    let lines: String = (0..30)
        .map(|n| format!("export const v{n} = true;\n"))
        .collect();
    let test = "import { expect, test } from \"bun:test\";\nimport { v0 } from \"./check\";\ntest(\"first\", () => expect(v0).toBe(true));\n";
    let project = added("planted-many", "src/check.ts", &lines, test)?;
    let printed = report(&project)?;
    assert!(
        printed.starts_with(
            "hard-eng faults: 20 planted in the changed lines: 1 killed, 19 survived, 0 not judged\n"
        ),
        "{printed}"
    );
    assert!(
        printed.contains("\n10 more faults were left out: one run plants at most 20, in turns from each changed function\n"),
        "{printed}"
    );
    Ok(())
}

#[test]
fn a_change_with_no_place_for_a_fault_plants_none() -> Fine {
    let base = [
        ("src/a.ts", "export const a = true;\n"),
        ("src/gone.ts", "export const gone = true;\n"),
    ];
    let project = Project::new("planted-none", &base)?;
    project.remove("src/gone.ts")?;
    project.write("src/a.ts", "export const a = true;\nexport const b = 1;\n")?;
    project.write("src/a.test.ts", "const made = true;\n")?;
    assert_eq!(
        report(&project)?,
        "hard-eng faults: no fault can be planted in the changed lines\n\
         This report blocks nothing.\n"
    );
    Ok(())
}

#[test]
fn an_interrupt_leaves_the_project_as_it_was() -> Fine {
    let test = "import { test } from \"bun:test\";\nimport { one } from \"./check\";\nimport { writeFileSync } from \"node:fs\";\ntest(\"waits\", () => {\n  writeFileSync(process.env.HOME + \"/waiting\", String(one));\n  for (;;) {}\n});\n";
    let project = added(
        "planted-interrupt",
        "src/check.ts",
        "export const one = true;\n",
        test,
    )?;
    let home = project.root.with_file_name("home");
    std::fs::create_dir(&home)?;
    let before = project.state()?;
    let mut running = faults(&project)?
        .env("HOME", &home)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    while !home.join("waiting").exists() {
        assert!(started.elapsed() < Duration::from_secs(60), "no test run");
        std::thread::sleep(Duration::from_millis(50));
    }
    let id = running.id().to_string();
    assert!(Command::new("kill").args(["-INT", &id]).status()?.success());
    assert!(!running.wait()?.success());
    assert_eq!(project.state()?, before);
    let listed = git(&project.root, &["worktree", "list"])?;
    assert_eq!(listed.lines().count(), 1, "{listed}");
    Ok(())
}

#[test]
fn a_test_of_another_package_judges_a_fault_from_the_folder_of_its_own_settings() -> Fine {
    let project = Project::new(
        "planted-workspace",
        &[
            (
                "package.json",
                r#"{"name":"w","private":true,"workspaces":["packages/*"]}"#,
            ),
            (
                "packages/lib/package.json",
                r#"{"name":"lib","version":"1.0.0","exports":"./on.ts"}"#,
            ),
            (
                "packages/use/package.json",
                r#"{"name":"use","version":"1.0.0","dependencies":{"lib":"workspace:*"}}"#,
            ),
            (
                "packages/use/bunfig.toml",
                "[test]\npreload = \"./set.ts\"\n",
            ),
            (
                "packages/use/set.ts",
                "(globalThis as { set?: boolean }).set = true;\n",
            ),
            (
                "packages/use/on.test.ts",
                "import { expect, test } from \"bun:test\";\nimport { on } from \"lib\";\ntest(\"on\", () => {\n  expect((globalThis as { set?: boolean }).set).toBe(true);\n  expect(on).toBe(true);\n});\n",
            ),
        ],
    )?;
    project.write("packages/lib/on.ts", "export const on = true;\n")?;
    assert_eq!(
        report(&project)?,
        "hard-eng faults: 1 planted in the changed lines: 1 killed, 0 survived, 0 not judged\n\
         This report blocks nothing.\n"
    );
    Ok(())
}

#[test]
fn nothing_is_judged_when_a_test_leaves_something_behind_that_fails_the_next_run() -> Fine {
    let test = "import { expect, test } from \"bun:test\";\nimport { existsSync, writeFileSync } from \"node:fs\";\nimport { one } from \"./check\";\ntest(\"once\", () => {\n  const made = existsSync(\"made\");\n  if (!one) writeFileSync(\"made\", \"\");\n  expect(made).toBe(false);\n});\n";
    let project = added(
        "planted-leftover",
        "src/check.ts",
        "export const one = true;\n",
        test,
    )?;
    assert_eq!(
        report(&project)?,
        "hard-eng faults: 1 planted in the changed lines: 0 killed, 0 survived, 1 not judged\n\
         not judged: src/check.ts:1:20 `true` becomes `false`: the tests fail in the copy after the faults also without one, so a test leaves something behind\n\
         This report blocks nothing.\n"
    );
    Ok(())
}

#[test]
fn a_fault_that_eats_memory_is_stopped_long_before_the_time_limit() -> Fine {
    let source = "export function fill(n: number) {\n  const all: number[][] = [];\n  let i = 0;\n  while (i < n) {\n    all.push(new Array(100000).fill(i));\n    i = i + 1;\n  }\n  return all.length;\n}\n";
    let test = "import { expect, test } from \"bun:test\";\nimport { fill } from \"./check\";\ntest(\"fills\", () => expect(fill(3)).toBe(3));\n";
    let project = added("planted-memory", "src/check.ts", source, test)?;
    let started = Instant::now();
    let printed = report(&project)?;
    assert!(
        printed.starts_with("hard-eng faults: 5 planted in the changed lines: 5 killed"),
        "{printed}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    Ok(())
}

#[test]
fn a_test_that_reaches_the_code_in_a_way_that_no_import_shows_is_asked_too() -> Fine {
    let source = "export const one = true;\nconsole.log(one);\n";
    let program = "import { expect, test } from \"bun:test\";\nimport { spawnSync } from \"node:child_process\";\ntest(\"says\", () => {\n  const out = spawnSync(process.execPath, [`${import.meta.dir}/check.ts`]);\n  expect(String(out.stdout)).toBe(\"true\\n\");\n});\n";
    let project = added("planted-program", "src/check.ts", source, program)?;
    let killed = "hard-eng faults: 2 planted in the changed lines: 2 killed, 0 survived, 0 not judged\n\
         This report blocks nothing.\n";
    assert_eq!(report(&project)?, killed);
    let loose = "import { expect, test } from \"bun:test\";\nimport { one } from \"./check\";\ntest(\"loose\", () => expect(one).toBeDefined());\n";
    let computed = "import { expect, test } from \"bun:test\";\nconst file = [\"./ch\", \"eck\"].join(\"\");\ntest(\"one\", async () => expect((await import(file)).one).toBe(true));\n";
    let project = added(
        "planted-computed",
        "src/check.ts",
        "export const one = true;\n",
        loose,
    )?;
    project.write("src/computed.test.ts", computed)?;
    assert_eq!(
        report(&project)?,
        "hard-eng faults: 1 planted in the changed lines: 1 killed, 0 survived, 0 not judged\n\
         This report blocks nothing.\n"
    );
    Ok(())
}

#[test]
fn a_fault_that_makes_a_test_disappear_is_not_judged() -> Fine {
    let test = "import { expect, test } from \"bun:test\";\nimport { one } from \"./check\";\ntest(\"a\", () => expect(1).toBe(1));\nif (one) test(\"b\", () => expect(1).toBe(1));\n";
    let project = added(
        "planted-fewer",
        "src/check.ts",
        "export const one = true;\n",
        test,
    )?;
    assert_eq!(
        report(&project)?,
        "hard-eng faults: 1 planted in the changed lines: 0 killed, 0 survived, 1 not judged\n\
         not judged: src/check.ts:1:20 `true` becomes `false`: other tests ran than without a fault\n\
         This report blocks nothing.\n"
    );
    Ok(())
}

#[test]
fn a_fault_that_makes_the_run_end_red_with_every_test_passing_is_killed() -> Fine {
    let test = "import { expect, test } from \"bun:test\";\nimport { one } from \"./check\";\ntest(\"one\", () => expect(one).toBe(1));\n";
    let project = added(
        "planted-exit",
        "src/check.ts",
        "export const one = 1;\nconst asCommand = false;\nif (asCommand) {\n  process.exitCode = 1;\n}\n",
        test,
    )?;
    let printed = report(&project)?;
    assert!(
        printed.contains(" killed, 0 survived, 0 not judged") && !printed.contains(" 0 killed"),
        "{printed}"
    );
    Ok(())
}
