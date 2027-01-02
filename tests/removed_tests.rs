mod fallow_tool;
mod planted_project;

use fallow_tool::{named, tool};
use hard_eng::removed_tests::judge;
use hard_eng::report::Outcome;
use hard_eng::test_calls::{Calls, NotParsed, named as called};
use hard_eng::work::Tool;
use planted_project::Project;
use std::error::Error;
use std::path::Path;
use std::process::Command;

type Fine = Result<(), Box<dyn Error>>;
type Found = Vec<(String, u32, String)>;

const PRICE: &str = "export function price(count: number) {\n  return count > 10 ? 1 : 2;\n}\n";
const TAX: &str = "export function tax(total: number) {\n  return total > 0;\n}\n";
const HEAD: &str = "import { expect, test } from \"bun:test\";\n";
const USE: &str = "import { price } from \"./price\";\n";
const BULK: &str = "test(\"bulk price\", () => expect(price(11)).toBe(1));\n";
const EDGE: &str = "test(\"edge price\", () => expect(price(10)).toBe(2));\n";
const LOOSE: &str = "test(\"some price\", () => expect(price(3)).toBeDefined());\n";

type Files<'a> = &'a [(&'a str, &'a str)];

const BUN: &str = "REMOVED_TESTS_BUN";

/// Booking refuses the shared data folder, so the test runs again with its own. `true`: done there.
fn ran_apart() -> Result<bool, Box<dyn Error>> {
    ran_apart_with(&[])
}

fn ran_apart_with(more: &[(&str, &std::ffi::OsStr)]) -> Result<bool, Box<dyn Error>> {
    if std::env::var_os(BUN).is_some() {
        return Ok(false);
    }
    let thread = std::thread::current();
    let name = thread.name().ok_or("a test with no name")?;
    let data = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("data-{name}"));
    std::fs::create_dir_all(&data)?;
    let child = Command::new(std::env::current_exe()?)
        .args(["--exact", name])
        .env("XDG_DATA_HOME", data)
        .env(BUN, tool("bun")?)
        .envs(more.iter().copied())
        .output()?;
    let said = format!(
        "{}{}",
        child.stdout.escape_ascii(),
        child.stderr.escape_ascii()
    );
    assert!(
        child.status.success() && said.contains("1 passed"),
        "{said}"
    );
    Ok(true)
}

fn bun() -> Result<Tool, Box<dyn Error>> {
    let path = std::env::var_os(BUN).ok_or("the test did not run apart")?;
    Ok(Tool::from(std::path::PathBuf::from(path)))
}

fn file(cases: &[&str]) -> String {
    [HEAD, USE, &cases.concat()].concat()
}

fn start(name: &str, cases: &[&str]) -> Result<Project, Box<dyn Error>> {
    Project::new(
        name,
        &[("src/price.ts", PRICE), ("src/price.test.ts", &file(cases))],
    )
}

fn judged(project: &Project) -> Result<Found, Box<dyn Error>> {
    let before = project.state()?;
    let outcome = judge(&project.root, &project.base, &bun()?)?;
    assert_eq!(project.state()?, before);
    let messages: Vec<String> = match &outcome {
        Outcome::Findings { locations, .. } => locations
            .iter()
            .filter_map(|place| place.message.clone())
            .collect(),
        _ => Vec::new(),
    };
    named(outcome)?
        .into_iter()
        .zip(messages)
        .map(|((file, line, rule), message)| {
            assert_eq!(rule, "removed-test");
            Ok((file, line.ok_or("no line")?, message))
        })
        .collect()
}

/// Why the check stopped.
fn untrusted(project: &Project) -> Result<String, Box<dyn Error>> {
    match judge(&project.root, &project.base, &bun()?)? {
        Outcome::Invalid(why) => Ok(why),
        other => Err(format!("{other:?}").into()),
    }
}

fn finding(file: &str, line: u32, message: &str) -> (String, u32, String) {
    (file.to_owned(), line, message.to_owned())
}

#[test]
fn a_test_whose_faults_nothing_else_catches_cannot_be_removed() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let project = start("removed-alone", &[BULK, EDGE])?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    let found = judged(&project)?;
    assert_eq!(found, [finding("src/price.test.ts", 4, message)]);
    Ok(())
}

#[test]
fn a_test_whose_faults_another_test_catches_can_be_removed() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let project = start("removed-covered", &[BULK, EDGE, LOOSE])?;
    project.write("src/price.test.ts", &file(&[BULK, EDGE]))?;
    assert_eq!(judged(&project)?, []);
    let project = start("removed-twin", &[BULK, EDGE])?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    project.write(
        "src/other.test.ts",
        &file(&["test(\"ten\", () => expect(price(10)).not.toBe(1));\n"]),
    )?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn a_test_that_reverses_what_an_unchanged_criterion_names_cannot_go() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let offer = |how: &str| format!("export const qualifies = (n: number) => n {how} 0;\n");
    let case = |body: &str| {
        let head = "import { qualifies } from \"./offer\";\n";
        format!("{HEAD}{head}test(\"zero qualifies\", {body});\n")
    };
    let rows = |text: &str, more: &str| {
        format!(
            r#"{{"schema_version":1,"outcome":"Zero counts","scope":"Zero unit orders","undo":"Revert","criteria":[{{"id":"empty","text":"{text}","proof":{{"kind":"test","file":"offer.test.ts","test":"zero qualifies"}}}}{more}]}}"#
        )
    };
    let row = |text: &str| rows(text, "");
    let plan = "features/total/criteria.json";
    let first = "Zero units qualify for a free sample";
    let was = case("() => expect(qualifies(0)).toBe(true)");
    let project = Project::new(
        "removed-promise",
        &[
            ("offer.ts", &offer(">=")),
            ("offer.test.ts", &was),
            (plan, &row(first)),
        ],
    )?;
    project.write(
        "offer.test.ts",
        &case("() => {\n  expect(qualifies(0)).toEqual(true);\n}"),
    )?;
    assert_eq!(judged(&project)?, []);
    project.write("offer.ts", &offer(">"))?;
    project.write(
        "offer.test.ts",
        &case("() => expect(qualifies(0)).toBe(false)"),
    )?;
    let message = "zero qualifies: criterion empty promised zero qualifies; the old test fails on the new code: change the criterion's text with it, or restore the rule";
    assert_eq!(judged(&project)?, [finding("offer.test.ts", 3, message)]);
    // Another row of the same plan changes; this one stays as it was.
    let other = r#",{"id":"other","text":"Two units cost the same","proof":{"kind":"test","file":"offer.test.ts","test":"two"}}"#;
    project.write(plan, &rows(first, other))?;
    assert_eq!(judged(&project)?, [finding("offer.test.ts", 3, message)]);
    project.write(plan, &row("Zero units do not qualify"))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn a_promised_test_without_expect_that_reverses_cannot_go() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let offer = |how: &str| format!("export const qualifies = (n: number) => n {how} 0;\n");
    let case = |answer: &str| {
        let head = "import assert from \"node:assert\";\nimport { qualifies } from \"./offer\";\n";
        format!(
            "{HEAD}{head}test(\"zero qualifies\", () => assert.strictEqual(qualifies(0), {answer}));\n"
        )
    };
    let row = r#"{"schema_version":1,"outcome":"Zero counts","scope":"Zero unit orders","undo":"Revert","criteria":[{"id":"empty","text":"Zero units qualify for a free sample","proof":{"kind":"test","file":"offer.test.ts","test":"zero qualifies"}}]}"#;
    let project = Project::new(
        "removed-promise-assert",
        &[
            ("offer.ts", &offer(">=")),
            ("offer.test.ts", &case("true")),
            ("features/total/criteria.json", row),
        ],
    )?;
    project.write("offer.ts", &offer(">"))?;
    project.write("offer.test.ts", &case("false"))?;
    let message = "zero qualifies: criterion empty promised zero qualifies; the old test fails on the new code: change the criterion's text with it, or restore the rule";
    assert_eq!(judged(&project)?, [finding("offer.test.ts", 4, message)]);
    Ok(())
}

#[test]
fn a_promised_test_that_only_calls_in_a_new_way_is_no_reversal() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let case = |call: &str| {
        let head = "import { qualifies } from \"./offer\";\n";
        format!(
            "{HEAD}{head}test(\"zero qualifies\", () => expect(qualifies({call})).toBe(true));\n"
        )
    };
    let row = r#"{"schema_version":1,"outcome":"Zero counts","scope":"Zero unit orders","undo":"Revert","criteria":[{"id":"empty","text":"Zero units qualify for a free sample","proof":{"kind":"test","file":"offer.test.ts","test":"zero qualifies"}}]}"#;
    let project = Project::new(
        "removed-promise-call",
        &[
            (
                "offer.ts",
                "export const qualifies = (n: number) => n >= 0;\n",
            ),
            ("offer.test.ts", &case("0")),
            ("features/total/criteria.json", row),
        ],
    )?;
    project.write(
        "offer.ts",
        "export const qualifies = ({ n }: { n: number }) => n >= 0;\n",
    )?;
    project.write("offer.test.ts", &case("{ n: 0 }"))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

/// Many small functions, each with one fault, and two equal tests of all of them that take a second.
#[test]
fn a_removed_test_that_runs_much_code_is_judged_in_bounded_time() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let code: String = (0..60)
        .map(|n| format!("export function f{n}(a: number) {{\n  return a > {n};\n}}\n"))
        .collect();
    let twin = |name: &str| {
        format!(
            "test(\"{name}\", async () => {{\n  await Bun.sleep(1000);\n  for (const f of Object.values(all) as ((a: number) => boolean)[]) expect(f(99)).toBe(true);\n}});\n"
        )
    };
    let head = format!("{HEAD}import * as all from \"./all\";\n");
    let project = Project::new(
        "removed-slow",
        &[
            ("src/all.ts", &code),
            (
                "src/all.test.ts",
                &format!("{head}{}{}", twin("one"), twin("two")),
            ),
        ],
    )?;
    project.write("src/all.test.ts", &format!("{head}{}", twin("one")))?;
    let started = std::time::Instant::now();
    assert_eq!(judged(&project)?, []);
    let seconds = started.elapsed().as_secs();
    assert!(seconds < 90, "{seconds} s");
    Ok(())
}

/// A `git` that writes one line for each start, first on the PATH.
#[cfg(unix)]
fn counted_git() -> Result<(std::ffi::OsString, std::path::PathBuf), Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt;
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("removed-git-starts");
    std::fs::create_dir_all(&folder)?;
    let (git, log) = (folder.join("git"), folder.join("log"));
    let path = std::env::var_os("PATH").ok_or("PATH")?;
    let real = std::env::split_paths(&path)
        .map(|one| one.join("git"))
        .find(|one| one.is_file())
        .ok_or("no git on PATH")?;
    let shown = |path: &Path| hard_eng::git::shown(path);
    let (log_name, real) = (shown(&log), shown(&real));
    let script = format!("#!/bin/sh\necho \"$*\" >> '{log_name}'\nexec '{real}' \"$@\"\n");
    std::fs::write(&git, script)?;
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755))?;
    let folders = std::iter::once(folder).chain(std::env::split_paths(&path));
    Ok((std::env::join_paths(folders)?, log))
}

#[cfg(unix)]
#[test]
fn a_release_with_many_changed_files_starts_git_as_often_as_a_small_change() -> Fine {
    const LOG: &str = "REMOVED_TESTS_GIT_LOG";
    if std::env::var_os(LOG).is_none() {
        let (path, log) = counted_git()?;
        assert!(ran_apart_with(&[
            ("PATH", path.as_os_str()),
            (LOG, log.as_os_str())
        ])?);
        return Ok(());
    }
    let log = std::env::var_os(LOG).ok_or("the log")?;
    let starts = |many: usize| -> Result<Vec<String>, Box<dyn Error>> {
        let manifest =
            r#"{"name":"one","private":true,"devDependencies":{"@playwright/test":"1"}}"#;
        let names: Vec<[String; 2]> = (0..many)
            .map(|n| [format!("src/more{n}.ts"), format!("data/row{n}.txt")])
            .collect();
        let all = file(&[BULK, EDGE]);
        let mut files = vec![
            ("package.json", manifest),
            ("src/price.ts", PRICE),
            ("src/price.test.ts", all.as_str()),
        ];
        for [code, data] in &names {
            files.extend([(code.as_str(), TAX), (data.as_str(), "old\n")]);
        }
        let project = Project::new(&format!("removed-many-{many}"), &files)?;
        project.write("src/price.test.ts", &file(&[BULK]))?;
        for [code, data] in &names {
            project.write(code, &TAX.replace("> 0", "> 1"))?;
            std::fs::remove_file(project.root.join(data))?;
        }
        std::fs::write(&log, "")?;
        let found = judge(&project.root, &project.base, &bun()?)?;
        assert!(matches!(found, Outcome::Findings { .. }), "{found:?}");
        let told = std::fs::read_to_string(&log)?;
        Ok(told.lines().map(str::to_owned).collect())
    };
    let (few, many) = (starts(2)?, starts(30)?);
    assert!(!few.is_empty());
    assert_eq!(few.len(), many.len(), "{few:#?}\n{many:#?}");
    Ok(())
}

#[test]
fn a_fault_that_ends_the_test_run_counts_as_noticed() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let guard =
        "export function guard(bad: boolean) {\n  if (bad) process.exit(3);\n  return 1;\n}\n";
    let head = format!("{HEAD}import {{ guard }} from \"./guard\";\n");
    let twin = |name: &str| format!("test(\"{name}\", () => expect(guard(false)).toBe(1));\n");
    let project = Project::new(
        "removed-exit",
        &[
            ("src/guard.ts", guard),
            (
                "src/guard.test.ts",
                &format!("{head}{}{}", twin("one"), twin("two")),
            ),
        ],
    )?;
    project.write("src/guard.test.ts", &format!("{head}{}", twin("one")))?;
    assert_eq!(judged(&project)?, []);
    project.write(
        "src/guard.test.ts",
        &format!("{HEAD}test(\"other\", () => expect(1).toBe(1));\n"),
    )?;
    let left = judged(&project)?;
    assert_eq!(left.len(), 1, "{left:?}");
    Ok(())
}

#[test]
fn a_data_file_whose_place_is_taken_by_another_kind_of_path_stops_nothing() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let project = Project::new(
        "removed-places",
        &[
            ("src/price.ts", PRICE),
            ("src/price.test.ts", &file(&[BULK, EDGE, LOOSE])),
            ("src/data", "a\n"),
            ("docs/one.txt", "a\n"),
            ("notes/one.txt", "a\n"),
        ],
    )?;
    for file in ["src/data", "docs/one.txt", "notes/one.txt"] {
        project.remove(file)?;
    }
    std::fs::remove_dir(project.root.join("docs"))?;
    std::fs::remove_dir(project.root.join("notes"))?;
    project.write("src/data/one.txt", "b\n")?;
    project.write("docs", "b\n")?;
    std::os::unix::fs::symlink("src", project.root.join("notes"))?;
    project.write("src/price.test.ts", &file(&[BULK, EDGE]))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn a_test_of_a_package_that_the_change_drops_can_be_removed() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let named = |kit: &str| format!("{{\"name\":\"one\",\"private\":true{kit}}}");
    let with = named(",\"optionalDependencies\":{\"old-kit\":\"1.0.0\"}");
    let project = Project::new(
        "removed-package",
        &[
            ("package.json", &with),
            ("src/price.ts", PRICE),
            ("src/price.test.ts", &file(&[BULK, EDGE])),
            (
                "src/kit.test.ts",
                &format!(
                    "{HEAD}import {{ kit }} from \"old-kit\";\n{USE}test(\"kit\", () => expect(kit(price(1))).toBe(2));\n"
                ),
            ),
        ],
    )?;
    project.remove("src/kit.test.ts")?;
    let kept = judged(&project)?;
    assert_eq!(kept.len(), 1, "the package is still named: {kept:?}");
    project.write("package.json", &named(""))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

/// Only the list of the package that owns the test, and that of the root, say what it can import.
#[test]
fn a_package_that_another_part_of_the_workspace_still_names_is_dropped_too() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let part =
        |name: &str, kit: &str| format!("{{\"name\":\"@ws/{name}\",\"version\":\"1.0.0\"{kit}}}");
    let kit = ",\"optionalDependencies\":{\"old-kit\":\"1.0.0\"}";
    let project = Project::new(
        "removed-package-of-one",
        &[
            (
                "package.json",
                r#"{"name":"one","private":true,"workspaces":["packages/*"]}"#,
            ),
            ("packages/price/package.json", &part("price", kit)),
            ("packages/price/src/price.ts", PRICE),
            ("packages/price/src/price.test.ts", &file(&[BULK, EDGE])),
            (
                "packages/price/src/kit.test.ts",
                &format!(
                    "{HEAD}import {{ kit }} from \"old-kit\";\n{USE}test(\"kit\", () => expect(kit(price(1))).toBe(2));\n"
                ),
            ),
            ("packages/tax/package.json", &part("tax", kit)),
        ],
    )?;
    project.remove("packages/price/src/kit.test.ts")?;
    project.write("packages/tax/package.json", &part("tax", ""))?;
    let kept = judged(&project)?;
    assert_eq!(kept.len(), 1, "its own package still names it: {kept:?}");
    project.write("packages/tax/package.json", &part("tax", kit))?;
    project.write("packages/price/package.json", &part("price", ""))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn a_moved_case_is_not_removed_and_no_test_runs() -> Fine {
    let project = start("removed-moved", &[BULK, EDGE])?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let moved = ["describe(\"edges\", () => {\n  ", EDGE, "});\n"].concat();
    project.write("src/edge.test.ts", &file(&[&moved]))?;
    let none = Tool::lazy(|| Err("no tool may start".to_owned()));
    assert_eq!(judge(&project.root, &project.base, &none)?, Outcome::Pass);
    Ok(())
}

/// The base stands as a person wrote it, and the change is what the formatter makes of it.
#[test]
fn a_case_that_only_gets_the_format_is_not_removed_and_no_test_runs() -> Fine {
    let table = "test.each([[11, 1], [3, 2],])('price of %i', (count, want) => expect(price(count)).toBe(want))\n";
    let single = "test.each([4])('it\\'s %i', count => { expect(price(count)).toBe(2) })\n";
    let project = start("removed-format", &[table, single, BULK])?;
    let table = "test.each([\n  [11, 1],\n  [3, 2],\n])(\"price of %i\", (count, want) => expect(price(count)).toBe(want));\n";
    let single = "test.each([4])(\"it's %i\", (count) => {\n  expect(price(count)).toBe(2);\n});\n";
    project.write("src/price.test.ts", &file(&[table, BULK]))?;
    project.write("src/moved.test.ts", &file(&[single]))?;
    let none = Tool::lazy(|| Err("no tool may start".to_owned()));
    assert_eq!(judge(&project.root, &project.base, &none)?, Outcome::Pass);
    Ok(())
}

#[test]
fn a_copy_that_another_file_already_held_does_not_count_as_a_move() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let other = [HEAD, "import { price } from \"./other\";\n", EDGE].concat();
    let project = Project::new(
        "removed-copy",
        &[
            ("src/price.ts", PRICE),
            ("src/other.ts", PRICE),
            ("src/a.test.ts", &file(&[EDGE])),
            ("src/b.test.ts", &other),
        ],
    )?;
    project.remove("src/a.test.ts")?;
    let message = "edge price: no test that stays catches src/price.ts:2:10 the returned value becomes undefined";
    assert_eq!(judged(&project)?, [finding("src/a.test.ts", 3, message)]);
    Ok(())
}

#[test]
fn the_tests_of_deleted_code_can_be_removed_and_those_of_code_that_stays_cannot() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let both = "import { expect, test } from \"bun:test\";\nimport { price } from \"./price\";\nimport { tax } from \"./tax\";\ntest(\"tax\", () => expect(tax(1)).toBe(true));\ntest(\"edge price\", () => expect(price(10)).toBe(2));\n";
    let project = Project::new(
        "removed-gone",
        &[
            ("src/price.ts", PRICE),
            ("src/tax.ts", TAX),
            ("src/money.test.ts", both),
        ],
    )?;
    project.remove("src/tax.ts")?;
    project.remove("src/money.test.ts")?;
    let message = "edge price: no test that stays catches src/price.ts:2:10 the returned value becomes undefined";
    assert_eq!(
        judged(&project)?,
        [finding("src/money.test.ts", 5, message)]
    );
    project.write("src/price.test.ts", &file(&[BULK, EDGE]))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn a_whole_module_with_its_test_and_its_helper_can_be_removed() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let helper = "export const one = 1;\n";
    let test = "import { expect, test } from \"bun:test\";\nimport { one } from \"./helpers/one\";\nimport { tax } from \"./tax\";\ntest(\"tax\", () => expect(tax(one)).toBe(true));\n";
    let project = Project::new(
        "removed-module",
        &[
            ("src/tax.ts", TAX),
            ("src/helpers/one.ts", helper),
            ("src/tax.test.ts", test),
        ],
    )?;
    project.remove("src/tax.ts")?;
    project.remove("src/helpers/one.ts")?;
    project.remove("src/tax.test.ts")?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn removing_a_test_with_its_helper_does_not_make_the_code_gone() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let helper = "export const ten = 10;\n";
    let test = "import { expect, test } from \"bun:test\";\nimport { ten } from \"./helpers/ten\";\nimport { price } from \"./price\";\ntest(\"edge price\", () => expect(price(ten)).toBe(2));\n";
    let project = Project::new(
        "removed-helper",
        &[
            ("src/price.ts", PRICE),
            ("src/helpers/ten.ts", helper),
            ("src/price.test.ts", test),
        ],
    )?;
    project.remove("src/helpers/ten.ts")?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    Ok(())
}

#[test]
fn a_module_that_moved_is_not_gone() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let project = start("removed-renamed", &[BULK, EDGE])?;
    project.remove("src/price.ts")?;
    project.write("src/money/price.ts", PRICE)?;
    project.write(
        "src/price.test.ts",
        &[HEAD, "import { price } from \"./money/price\";\n", BULK].concat(),
    )?;
    let message = "edge price: no test that stays catches src/money/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    Ok(())
}

#[test]
fn a_test_of_old_behaviour_is_removed_only_when_a_test_still_runs_its_lines() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let project = start("removed-changed", &[BULK, EDGE])?;
    project.write("src/price.ts", &PRICE.replace("? 1 : 2", "? 3 : 4"))?;
    project.remove("src/price.test.ts")?;
    project.write(
        "src/other.test.ts",
        "import { expect, test } from \"bun:test\";\ntest(\"nothing\", () => expect(1).toBe(1));\n",
    )?;
    let found = judged(&project)?;
    let message =
        "bulk price: it fails against the new code, and no test that stays runs src/price.ts:1";
    assert_eq!(
        found.first(),
        Some(&finding("src/price.test.ts", 3, message))
    );
    assert_eq!(found.len(), 2, "{found:?}");
    project.write(
        "src/other.test.ts",
        &file(&["test(\"new price\", () => expect(price(11)).toBe(3));\n"]),
    )?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

/// A step before the cases fails against the new code, and Bun names no case for it.
#[test]
fn a_removed_case_that_a_broken_step_keeps_from_starting_goes_only_when_its_lines_still_run() -> Fine
{
    if ran_apart()? {
        return Ok(());
    }
    let head = "import { afterAll, beforeAll, describe, expect, test } from \"bun:test\";\n";
    let step = "beforeAll(() => { expect(price(11)).toBe(1); });\n";
    let new = "test(\"new price\", () => expect([price(11), price(10)]).toEqual([3, 4]));\n";
    let fresh = file(&[new]);
    let begin = |name: &str, cases: &[&str]| {
        let old = [&[head, USE, "import { tax } from \"./tax\";\n"], cases].concat();
        let project = Project::new(
            name,
            &[
                ("src/price.ts", PRICE),
                ("src/tax.ts", TAX),
                ("src/price.test.ts", &old.concat()),
            ],
        )?;
        project.write("src/price.ts", &PRICE.replace("? 1 : 2", "? 3 : 4"))?;
        project.write("src/price.test.ts", &fresh)?;
        Ok::<_, Box<dyn Error>>(project)
    };
    let project = begin("removed-step", &[step, EDGE])?;
    assert_eq!(judged(&project)?, []);
    let none = "test(\"no price\", () => expect(1).toBe(1));\n";
    project.write("src/price.test.ts", &file(&[none]))?;
    let message = "edge price: a step before it fails against the new code, so it did not start, and no test that stays runs src/price.ts:1";
    let found = judged(&project)?;
    assert_eq!(found, [finding("src/price.test.ts", 5, message)]);

    // The step hides that nothing tests the tax any more.
    let one = "test(\"one tax\", () => expect(tax(0)).toBe(false));\n";
    let project = begin("removed-step-worth", &[step, one])?;
    let message = "one tax: a step before it fails against the new code, so it did not start, and no test that stays runs src/tax.ts:1";
    let lost = [finding("src/price.test.ts", 5, message)];
    assert_eq!(judged(&project)?, lost);
    project.write("src/tax.ts", &TAX.replace("> 0", ">= 1"))?;
    assert_eq!(judged(&project)?, lost);
    // A new test of the first line alone does not run the line in the place of the old one.
    let early = "export function tax(total: number) {\n  if (total < 0) return false;\n  return total >= 1;\n}\n";
    project.write("src/tax.ts", early)?;
    project.write(
        "src/tax.test.ts",
        "import { expect, test } from \"bun:test\";\nimport { tax } from \"./tax\";\ntest(\"below\", () => expect(tax(-1)).toBe(false));\n",
    )?;
    let message = "one tax: a step before it fails against the new code, so it did not start, and no test that stays runs src/tax.ts:3";
    let found = judged(&project)?;
    assert_eq!(found, [finding("src/price.test.ts", 5, message)]);
    project.write(
        "src/tax.test.ts",
        "import { expect, test } from \"bun:test\";\nimport { tax } from \"./tax\";\ntest(\"all\", () => expect([-1, 0, 1].map(tax)).toEqual([false, false, true]));\n",
    )?;
    assert_eq!(judged(&project)?, []);

    // Nothing is told apart when a case beside the step passes, when a step after the cases fails, or when the copy is the cause.
    let group = ["describe(\"group\", () => {\n", step, EDGE, "});\n"].concat();
    let after = "afterAll(() => { expect(price(11)).toBe(1); });\n";
    let stopped = |project: &Project| {
        let outcome = judge(&project.root, &project.base, &bun()?)?;
        assert!(matches!(outcome, Outcome::Invalid(_)), "{outcome:?}");
        Ok::<_, Box<dyn Error>>(())
    };
    stopped(&begin("removed-step-group", &[&group, one])?)?;
    stopped(&begin("removed-step-after", &[after, one])?)?;
    let ignored = "beforeAll(async () => { expect(await Bun.file(\"ignored/data.json\").exists()).toBe(true); });\n";
    let early = "beforeAll(() => { price(11); });\n";
    stopped(&begin("removed-step-copy", &[early, ignored, one])?)?;
    // Such a step that ran nothing of the project stops nothing.
    assert_eq!(
        judged(&begin("removed-step-outside", &[ignored, one])?)?,
        []
    );

    // The step reads data that the change edits, and it passes with the old data.
    let data = "expect(await Bun.file(\"data/set.json\").json()).toEqual([1]);";
    let set = |name: &str, step: &str| {
        let old = [head, USE, step, EDGE].concat();
        let files = [
            ("src/price.ts", PRICE),
            ("src/price.test.ts", old.as_str()),
            ("data/set.json", "[1]\n"),
        ];
        let project = Project::new(name, &files)?;
        project.write("data/set.json", "[2]\n")?;
        project.write("src/price.test.ts", &file(&[none]))?;
        Ok::<_, Box<dyn Error>>(project)
    };
    let project = set(
        "removed-step-data",
        &format!("beforeAll(async () => {{ price(11); {data} }});\n"),
    )?;
    let message = "edge price: a step before it fails against the new code, so it did not start, and no test that stays runs src/price.ts:1";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    project.write("src/price.test.ts", &file(&[BULK]))?;
    assert_eq!(judged(&project)?, []);
    let step = format!("beforeAll(async () => {{ {data} }});\n");
    assert_eq!(judged(&set("removed-step-early", &step)?)?, []);
    Ok(())
}

/// Bun reports a case in a loop, or behind a function of the project, at another line than its title. Such a case did start.
#[test]
fn a_case_that_bun_reports_at_another_line_is_not_taken_for_one_that_did_not_start() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let head = "import { afterAll, beforeAll, describe, expect, test } from \"bun:test\";\n";
    let new = "test(\"new price\", () => expect([price(11), price(10)]).toEqual([3, 4]));\n";
    let begin = |name: &str, cases: &[&str]| {
        let old = [&[head, USE, "import { tax } from \"./tax\";\n"], cases].concat();
        let files = [
            ("src/price.ts", PRICE),
            ("src/tax.ts", TAX),
            ("src/price.test.ts", &old.concat()),
        ];
        let project = Project::new(name, &files)?;
        project.write("src/price.ts", &PRICE.replace("? 1 : 2", "? 3 : 4"))?;
        project.write("src/price.test.ts", &file(&[new]))?;
        let weak = "import { test } from \"bun:test\";\nimport { tax } from \"./tax\";\ntest(\"weak\", () => { tax(0); tax(1); });\n";
        project.write("src/weak.test.ts", weak)?;
        Ok::<_, Box<dyn Error>>(project)
    };
    let in_loop = "[0, 1].forEach((n) => test(`tax ${n}`, () => expect(tax(n)).toBe(n > 0)));\n";
    let wrapped = "const own = (name, run) => test(name, run);\nown(\"one tax\", () => expect(tax(0)).toBe(false));\n";
    for (name, cases) in [("removed-in-loop", in_loop), ("removed-wrapped", wrapped)] {
        let project = begin(name, &[BULK, cases])?;
        let found = judged(&project)?;
        let message = "no test that stays catches src/tax.ts:2:10";
        let is_named = found.iter().any(|(_, _, said)| said.contains(message));
        assert!(is_named, "{name}: {found:?}");
        let full = "import { expect, test } from \"bun:test\";\nimport { tax } from \"./tax\";\ntest(\"full\", () => expect([0, 1].map(tax)).toEqual([false, true]));\n";
        project.write("src/weak.test.ts", full)?;
        project.write("src/tax.ts", &TAX.replace("total > 0", "0 < total"))?;
        assert_eq!(judged(&project)?, [], "{name}");
    }
    let alone = "[11].forEach((n) => test(`price ${n}`, () => expect(price(n)).toBe(1)));\n";
    let after = "afterAll(() => { expect(price(11)).toBe(1); });\n";
    let step = "beforeAll(() => { expect(price(11)).toBe(1); });\n";
    let group = ["describe(\"group\", () => {\n", step, EDGE, "});\n"].concat();
    for (name, cases) in [
        ("removed-loop-alone", vec![alone]),
        ("removed-loop-after", vec![after, in_loop]),
        ("removed-loop-group", vec![group.as_str(), in_loop]),
    ] {
        untrusted(&begin(name, &cases)?).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

/// The change sends a removed case into lines that no test runs. Changed data or another indent hides none of them.
#[test]
fn a_case_that_started_is_judged_with_the_new_data_and_with_each_line_as_it_is() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let price = "export function price(count: number, mode: number) {\n\tif (mode === 2) {\n\t\treturn count > 5 ? 7 : 8;\n\t}\n\treturn count > 10 ? 1 : 2;\n}\n";
    let stays =
        file(&["test(\"one\", () => expect([price(11, 1), price(10, 1)]).toEqual([1, 2]));\n"]);
    let data = "import data from \"../data/set.json\";\ntest(\"edge\", () => expect(price(11, data.mode)).toBe(1));\n";
    let old = file(&[data]);
    let files = [
        ("src/price.ts", price),
        ("src/stays.test.ts", stays.as_str()),
        ("src/price.test.ts", old.as_str()),
        ("data/set.json", "{\"mode\":1}\n"),
    ];
    let lost = "edge: it fails against the new code, and no test that stays runs src/price.ts:3";
    let project = Project::new("removed-new-data", &files)?;
    project.write("data/set.json", "{\"mode\":2}\n")?;
    std::fs::remove_file(project.root.join("src/price.test.ts"))?;
    assert_eq!(judged(&project)?, [finding("src/price.test.ts", 4, lost)]);

    let project = Project::new("removed-new-indent", &files)?;
    let spaces = price
        .replace('\t', "  ")
        .replace("mode === 2", "mode === 2 || count > 10");
    project.write("src/price.ts", &spaces)?;
    let stays = file(&["test(\"one\", () => expect(price(10, 1)).toBe(2));\n"]);
    project.write("src/stays.test.ts", &stays)?;
    std::fs::remove_file(project.root.join("src/price.test.ts"))?;
    assert_eq!(judged(&project)?, [finding("src/price.test.ts", 4, lost)]);
    Ok(())
}

/// The change indents a file anew, so each of its lines differs, and few of them mean another thing.
#[test]
fn a_case_that_did_not_start_is_asked_only_for_lines_that_it_ran_whatever_their_white_space() -> Fine
{
    if ran_apart()? {
        return Ok(());
    }
    let old = "export function page(names: string[]) {\n\tif (names.length === 0) {\n\t\treturn \"none\";\n\t}\n\tconst items = names.map((name) => `<li>${name}</li>`);\n\treturn `<h1>All</h1>${items.join(\"\")}`;\n}\n";
    let head = "import { beforeAll, expect, test } from \"bun:test\";\nimport { page } from \"./page\";\nlet shown = \"\";\nbeforeAll(() => {\n  shown = page([\"a\"]);\n  if (!shown.includes(\"<h1>\")) throw new Error(\"no heading\");\n});\n";
    let names = "test(\"names\", () => expect(shown).toContain(\"<li>a</li>\"));\n";
    let empty = "test(\"empty\", () => expect(page([])).toBe(\"none\"));\n";
    let new = old
        .replace('\t', "  ")
        .replace("<h1>All</h1>", "<h2>All</h2>");
    let fresh = "import { expect, test } from \"bun:test\";\nimport { page } from \"./page\";\ntest(\"title\", () => expect(page([\"a\"])).toBe(\"<h2>All</h2><li>a</li>\"));\n";
    let message = "empty: a step before it fails against the new code, so it did not start, and no test that stays runs src/page.ts:3";
    let named = "names: a step before it fails against the new code, so it did not start, and no test that stays runs src/page.ts:3";
    for (name, cases, wanted) in [
        ("removed-indent", vec![names], vec![]),
        (
            "removed-indent-worth",
            vec![names, empty],
            vec![
                finding("src/page.test.ts", 8, named),
                finding("src/page.test.ts", 9, message),
            ],
        ),
    ] {
        let test = [head, &cases.concat()].concat();
        let project = Project::new(name, &[("src/page.ts", old), ("src/page.test.ts", &test)])?;
        project.write("src/page.ts", &new)?;
        project.write("src/page.test.ts", fresh)?;
        assert_eq!(judged(&project)?, wanted, "{name}");
    }
    Ok(())
}

/// The groups of the tests that stay make a value that the removed one needs.
#[test]
fn a_removed_case_keeps_the_code_and_the_steps_of_the_other_groups_of_its_file() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let head = "import { beforeAll, describe, expect, test } from \"bun:test\";\nimport { price } from \"./price\";\nimport { tax } from \"./tax\";\nlet n = -1;\n";
    let used = "describe(\"use\", () => {\n  test(\"tax\", () => {\n    if (n < 0) throw new Error(\"no value\");\n    expect(tax(n)).toBe(false);\n  });\n});\n";
    for (name, value) in [
        ("removed-group-body", "n = 0;"),
        ("removed-group-step", "beforeAll(() => { n = 0; });"),
    ] {
        let fill = format!(
            "describe(\"fill\", () => {{\n  {value}\n  test(\"stays\", () => expect(price(3)).toBe(2));\n}});\n"
        );
        let project = Project::new(
            name,
            &[
                ("src/price.ts", PRICE),
                ("src/tax.ts", TAX),
                ("src/price.test.ts", &[head, &fill, used].concat()),
            ],
        )?;
        project.write("src/price.test.ts", &[head, &fill].concat())?;
        let message =
            "tax: no test that stays catches src/tax.ts:2:10 the returned value becomes undefined";
        let found = judged(&project)?;
        assert_eq!(found, [finding("src/price.test.ts", 10, message)]);
    }
    let old = "describe(\"use\", () => {\n  test(\"old\", () => expect(price(n)).toBe(1));\n});\n";
    let fresh = "describe(\"use\", () => {\n  test(\"fresh\", () => expect([price(n), price(n - 1)]).toEqual([3, 4]));\n});\n";
    let fill = "describe(\"fill\", () => {\n  n = 11;\n  test(\"stays\", () => expect(n).toBe(11));\n});\n";
    let project = Project::new(
        "removed-group-new",
        &[
            ("src/price.ts", PRICE),
            ("src/tax.ts", TAX),
            ("src/price.test.ts", &[head, fill, old].concat()),
        ],
    )?;
    project.write("src/price.ts", &PRICE.replace("? 1 : 2", "? 3 : 4"))?;
    project.write("src/price.test.ts", &[head, fill, fresh].concat())?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

/// The other tests run the same line, so only a test of the new behaviour shows that the change is meant.
#[test]
fn a_case_that_a_change_breaks_goes_only_with_a_new_test_of_the_changed_line() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let broken = PRICE.replace("count > 10", "count > 9");
    let project = start("removed-broken", &[BULK, EDGE])?;
    project.write("src/price.ts", &broken)?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let message = "edge price: it fails against the new code, and no new or changed test runs the changed line src/price.ts:2";
    let refused = [finding("src/price.test.ts", 4, message)];
    assert_eq!(judged(&project)?, refused);
    // A new test of something else says nothing about the change.
    let other = "test(\"sum\", () => expect(1 + 1).toBe(2));\n";
    project.write("src/price.test.ts", &file(&[BULK, other]))?;
    assert_eq!(judged(&project)?, refused);
    // A case that only moved is not new.
    project.write("src/price.test.ts", &file(&[]))?;
    project.write("src/other.test.ts", &file(&[BULK]))?;
    assert_eq!(judged(&project)?, refused);
    // Another title alone makes no new test.
    project.write(
        "src/other.test.ts",
        &file(&[&BULK.replace("bulk price", "large price")]),
    )?;
    assert_eq!(judged(&project)?, refused);
    let ten = "test(\"ten\", () => expect(price(10)).toBe(1));\n";
    project.write("src/other.test.ts", &file(&[BULK, ten]))?;
    assert_eq!(judged(&project)?, []);
    project.remove("src/other.test.ts")?;
    project.write("src/price.test.ts", &file(&[&BULK.replace("11", "10")]))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

/// The rows that stay were there before, so they say nothing about the new behaviour.
#[test]
fn a_row_that_a_change_breaks_goes_only_with_a_new_row_of_the_changed_line() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let table = |rows: &str| {
        format!(
            "test.each([{rows}])(\"price %d\", (count, want) => {{\n  expect(price(count)).toBe(want);\n}});\n"
        )
    };
    let project = Project::new(
        "removed-broken-row",
        &[
            ("src/price.ts", PRICE),
            ("src/price.test.ts", &file(&[&table("[11, 1], [10, 2]")])),
        ],
    )?;
    project.write("src/price.ts", &PRICE.replace("count > 10", "count > 9"))?;
    project.write("src/price.test.ts", &file(&[&table("[11, 1]")]))?;
    let message = "price %d: it fails against the new code, and no new or changed test runs the changed line src/price.ts:2";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 3, message)]
    );
    project.write("src/price.test.ts", &file(&[&table("[11, 1], [10, 1]")]))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

/// Without its guard the loop never ends and eats all memory.
#[test]
fn a_removed_case_that_never_ends_against_the_new_code_is_named() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let parts = "export function price(count: number) {\n  if (count > 10 || count < 1) return 1;\n  const all: number[][] = [];\n  for (let at = 0; at < 10; at += count) all.push(new Array(1000000).fill(at));\n  return 2;\n}\n";
    let none = "test(\"none\", () => expect(price(0)).toBe(1));\n";
    let project = Project::new(
        "removed-endless",
        &[
            ("src/price.ts", parts),
            ("src/price.test.ts", &file(&[BULK, EDGE, none])),
        ],
    )?;
    project.write("src/price.ts", &parts.replace(" || count < 1", ""))?;
    project.write("src/price.test.ts", &file(&[BULK, EDGE]))?;
    let message = "none: it, or another removed case of its file, does not end against the new code: it was stopped after 60 seconds or at 3 GiB of memory";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 5, message)]
    );
    Ok(())
}

#[test]
fn a_case_of_lines_that_the_change_only_takes_away_can_go_and_is_named() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let guarded = "export function price(count: number) {\n  if (count === 0) return 0;\n  return count > 10 ? 1 : 2;\n}\n";
    let none = "test(\"no price\", () => expect(price(0)).toBe(0));\n";
    let project = Project::new(
        "removed-guard",
        &[
            ("src/price.ts", guarded),
            ("src/price.test.ts", &file(&[BULK, EDGE, none])),
        ],
    )?;
    project.write("src/price.ts", PRICE)?;
    project.write("src/price.test.ts", &file(&[BULK, EDGE]))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn a_row_that_leaves_a_table_of_cases_is_judged_like_a_case() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let table = |rows: &str| {
        file(&[&format!(
            "test.each([{rows}])(\"price of %i\", (count, wanted) => expect(price(count)).toBe(wanted));\n"
        )])
    };
    let project = Project::new(
        "removed-row",
        &[
            ("src/price.ts", PRICE),
            ("src/price.test.ts", &table("[10, 2], [11, 1]")),
        ],
    )?;
    project.write("src/price.test.ts", &table("[11, 1]"))?;
    let found = judged(&project)?;
    assert_eq!(found.len(), 1, "{found:?}");
    project.write("src/price.test.ts", &table("[10, 2], [11, 1], [12, 1]"))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn no_removed_case_is_judged_when_the_tests_that_stay_do_not_pass() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let project = start("removed-red", &[BULK, EDGE])?;
    project.write(
        "src/price.test.ts",
        &file(&["test(\"bulk price\", () => expect(price(11)).toBe(9));\n"]),
    )?;
    let outcome = judge(&project.root, &project.base, &bun()?)?;
    let why = "removed-test: the tests that stay prove nothing: the tests do not pass without a fault: src/price.test.ts: bulk price";
    assert_eq!(outcome, Outcome::Invalid(why.to_owned()));
    Ok(())
}

#[test]
fn a_deleted_function_takes_only_its_own_tests_with_it() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let money = [PRICE, TAX].concat();
    let both = "import { expect, test } from \"bun:test\";\nimport { price, tax } from \"./money\";\ntest(\"tax\", () => expect(tax(1)).toBe(true));\ntest(\"edge price\", () => expect(price(10)).toBe(2));\ntest(\"bulk price\", () => expect(price(11)).toBe(1));\n";
    let project = Project::new(
        "removed-function",
        &[("src/money.ts", &money), ("src/money.test.ts", both)],
    )?;
    project.write("src/money.ts", PRICE)?;
    project.write(
        "src/money.test.ts",
        &[HEAD, "import { price } from \"./money\";\n", BULK].concat(),
    )?;
    let message = "edge price: no test that stays catches src/money.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/money.test.ts", 4, message)]
    );
    Ok(())
}

#[test]
fn a_name_that_left_a_helper_of_the_tests_does_not_make_the_code_gone() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let test = "import { expect, test } from \"bun:test\";\nimport { ten } from \"./helpers/ten\";\nimport { price } from \"./price\";\ntest(\"edge price\", () => expect(price(ten)).toBe(2));\n";
    let project = Project::new(
        "removed-export",
        &[
            ("src/price.ts", PRICE),
            ("src/helpers/ten.ts", "export const ten = 10;\n"),
            ("src/price.test.ts", test),
        ],
    )?;
    project.write("src/helpers/ten.ts", "export const one = 1;\n")?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let found = judged(&project)?;
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].2.starts_with("edge price: "), "{found:?}");
    Ok(())
}

#[test]
fn a_removed_snapshot_case_runs_against_the_snapshot_of_the_base() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let snap = "// Bun Snapshot v1, https://bun.sh/docs/test/snapshots\n\nexports[`edge price 1`] = `2`;\n";
    let edge = "test(\"edge price\", () => expect(price(10)).toMatchSnapshot());\n";
    let project = Project::new(
        "removed-snapshot",
        &[
            ("src/price.ts", PRICE),
            ("src/price.test.ts", &file(&[BULK, edge])),
            ("src/__snapshots__/price.test.ts.snap", snap),
        ],
    )?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    project.remove("src/__snapshots__/price.test.ts.snap")?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    Ok(())
}

#[test]
fn a_skipped_or_renamed_case_that_protects_nothing_more_can_be_removed() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let skipped = "test.skip(\"later\", () => expect(price(10)).toBe(2));\n";
    let project = start("removed-skipped", &[BULK, EDGE, skipped])?;
    project.write(
        "src/price.test.ts",
        &file(&[BULK, &EDGE.replace("edge price", "the limit")]),
    )?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn an_import_for_its_effect_of_a_deleted_module_does_not_take_the_other_cases() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let test = "import { expect, test } from \"bun:test\";\nimport \"./setup\";\nimport { price } from \"./price\";\ntest(\"edge price\", () => expect(price(10)).toBe(2));\n";
    let project = Project::new(
        "removed-effect",
        &[
            ("src/price.ts", PRICE),
            ("src/setup.ts", "export const ready = true;\n"),
            ("src/app.ts", "import \"./setup\";\n"),
            ("src/price.test.ts", test),
        ],
    )?;
    project.remove("src/setup.ts")?;
    project.write("src/app.ts", "export {};\n")?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    Ok(())
}

#[test]
fn a_whole_deleted_package_takes_its_tests_and_no_test_of_another_package() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let by_name = [
        HEAD,
        "import { tax } from \"@ws/tax\";\n",
        "function seen(total: number) {\n  expect(tax(total)).toBe(true);\n}\n",
        "test(\"shows label 'Paid'\", () => seen(1));\n",
        "const kind = \"big\";\ntest(`${kind ? 'a' : 'b'} row`, () => seen(9));\n",
    ]
    .concat();
    let by_path = [
        HEAD,
        "import { tax } from \"./tax\";\n",
        "test(\"near tax\", () => expect(tax(0)).toBe(false));\n",
    ]
    .concat();
    let project = Project::new(
        "removed-package-near",
        &[
            (
                "package.json",
                r#"{"name":"one","private":true,"workspaces":["packages/*"]}"#,
            ),
            (
                "packages/price/package.json",
                r#"{"name":"@ws/price","version":"1.0.0"}"#,
            ),
            ("packages/price/src/price.ts", PRICE),
            ("packages/price/src/price.test.ts", &file(&[BULK, EDGE])),
            (
                "packages/tax/package.json",
                r#"{"name":"@ws/tax","version":"1.0.0","module":"src/tax.ts"}"#,
            ),
            ("packages/tax/src/tax.ts", TAX),
            ("packages/tax/src/name.test.ts", &by_name),
            ("packages/tax/src/path.test.ts", &by_path),
        ],
    )?;
    for gone in [
        "package.json",
        "src/tax.ts",
        "src/name.test.ts",
        "src/path.test.ts",
    ] {
        project.remove(&format!("packages/tax/{gone}"))?;
    }
    assert_eq!(judged(&project)?, []);
    project.write("packages/price/src/price.test.ts", &file(&[BULK]))?;
    let message =
        "edge price: no test that stays catches packages/price/src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("packages/price/src/price.test.ts", 4, message)]
    );
    Ok(())
}

/// Two groups hold an equal case, and only the lines around it differ.
#[test]
fn one_of_two_equal_cases_that_leaves_is_removed_and_it_is_the_one_of_its_group() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let head = "import { beforeEach, describe, expect, test } from \"bun:test\";\n";
    let group = |count: u32| {
        format!(
            "describe(\"{count}\", () => {{\n  beforeEach(() => {{ count = {count}; }});\n  test(\"price\", () => expect(price(count)).toBe(count > 10 ? 1 : 2));\n}});\n"
        )
    };
    let source = |groups: &[u32]| {
        let groups: String = groups.iter().map(|count| group(*count)).collect();
        [head, USE, "let count = 0;\n", &groups].concat()
    };
    for (order, line) in [([10, 11], 6), ([11, 10], 10)] {
        let project = Project::new(
            &format!("removed-equal-{line}"),
            &[
                ("src/price.ts", PRICE),
                ("src/price.test.ts", &source(&order)),
            ],
        )?;
        project.write("src/price.test.ts", &source(&[11]))?;
        let message = "price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
        assert_eq!(
            judged(&project)?,
            [finding("src/price.test.ts", line, message)]
        );
    }
    Ok(())
}

#[test]
fn a_case_that_a_browser_runner_plays_is_no_case_of_bun() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let played = |cases: &str| {
        [
            "import { expect, test } from \"@playwright/test\";\n",
            USE,
            cases,
        ]
        .concat()
    };
    let project = Project::new(
        "removed-played",
        &[
            (
                "package.json",
                r#"{"name":"one","private":true,"description":"@playwright/test"}"#,
            ),
            ("src/price.ts", PRICE),
            ("src/price.test.ts", &file(&[BULK, EDGE])),
            ("src/shop.test.ts", &played(LOOSE)),
        ],
    )?;
    project.remove("src/shop.test.ts")?;
    assert_eq!(judged(&project)?, []);
    project.write("src/price.test.ts", &file(&[BULK]))?;
    project.write("src/shop.test.ts", &played(EDGE))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    Ok(())
}

#[test]
fn a_removed_case_runs_with_its_data_file_of_the_base_but_not_with_old_settings() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let read = "import { readFileSync } from \"node:fs\";\n";
    let edge = "test(\"edge price\", () => expect(price(Number(readFileSync(`${import.meta.dir}/ten.txt`, \"utf8\")))).toBe(2));\n";
    let project = Project::new(
        "removed-data",
        &[
            ("src/price.ts", PRICE),
            ("src/ten.txt", "10"),
            ("bunfig.toml", "[test]\npreload = \"./set.ts\"\n"),
            ("set.ts", "export {};\n"),
            ("src/price.test.ts", &[HEAD, read, USE, BULK, edge].concat()),
        ],
    )?;
    for file in ["src/ten.txt", "bunfig.toml", "set.ts"] {
        project.remove(file)?;
    }
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 5, message)]
    );
    Ok(())
}

/// Git drops a carriage return at the end of a name that it reads from its input.
#[test]
fn a_data_file_whose_name_ends_in_a_carriage_return_is_not_taken_for_another() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let read = "import { readFileSync } from \"node:fs\";\n";
    let edge = "test(\"edge price\", () => expect(price(Number(readFileSync(`${import.meta.dir}/ten\\r`, \"utf8\")))).toBe(2));\n";
    let project = Project::new(
        "removed-data-return",
        &[
            ("src/price.ts", PRICE),
            ("src/ten", "99"),
            ("src/ten\r", "10"),
            ("src/price.test.ts", &[HEAD, read, USE, BULK, edge].concat()),
        ],
    )?;
    project.remove("src/ten")?;
    project.remove("src/ten\r")?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 5, message)]
    );
    Ok(())
}

/// It passes only in the whole file, and the case beside it fails when `bunfig.toml` changes.
#[test]
fn a_removed_case_that_runs_no_code_of_the_project_can_go_also_when_it_needs_its_whole_file() -> Fine
{
    if ran_apart()? {
        return Ok(());
    }
    let head = [HEAD, "import { readFileSync } from \"node:fs\";\n"].concat();
    let whole = "expect(readFileSync(import.meta.path, \"utf8\")).toContain(\"older settings\".slice(0) + \" stand\");";
    let settings = "test(\"older settings stand\", () => expect(readFileSync(\"bunfig.toml\", \"utf8\")).not.toContain(\"new\"));\n";
    let set_up = "[test]\npreload = \"./tests/set.ts\"\n";
    for (name, code, is_judged) in [
        ("removed-no-code", "", true),
        ("removed-code", "price(10); ", false),
    ] {
        let import = if code.is_empty() { "" } else { USE };
        let own = format!("test(\"own text\", () => {{ {code}{whole} }});\n");
        let project = Project::new(
            name,
            &[
                ("src/price.ts", PRICE),
                ("src/price.test.ts", &file(&[BULK, EDGE])),
                ("bunfig.toml", set_up),
                ("tests/set.ts", "const ready = () => true;\nready();\n"),
                (
                    "src/flow.test.ts",
                    &[&head, import, &own, settings].concat(),
                ),
            ],
        )?;
        project.write("bunfig.toml", &format!("# new\n{set_up}"))?;
        project.remove("src/flow.test.ts")?;
        if is_judged {
            assert_eq!(judged(&project)?, []);
        } else {
            let outcome = judge(&project.root, &project.base, &bun()?)?;
            assert!(matches!(outcome, Outcome::Invalid(_)), "{outcome:?}");
        }
    }
    Ok(())
}

#[test]
fn a_removed_case_of_a_file_that_is_also_a_preload_file_is_still_judged() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let preload = "[test]\npreload = [\"./src/price.ts\"]\n";
    let page = "<script type=\"module\" src=\"/src/price.ts\"></script>\n";
    for (name, base) in [
        ("removed-preload-added", ""),
        ("removed-preload-html", preload),
    ] {
        let project = Project::new(
            name,
            &[
                ("src/price.ts", PRICE),
                ("src/price.test.ts", &file(&[BULK, EDGE])),
                ("bunfig.toml", base),
                ("index.html", page),
            ],
        )?;
        project.write("bunfig.toml", preload)?;
        project.write("src/price.test.ts", &file(&[BULK]))?;
        let found = judged(&project)?;
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert_eq!(found[0].0, "src/price.test.ts");
    }
    Ok(())
}

#[test]
fn a_removed_case_of_generated_code_or_of_a_tool_setting_is_not_judged() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let generated = format!("// @generated by a tool, do not edit\n{PRICE}");
    let project = Project::new(
        "removed-generated",
        &[
            ("src/price.ts", &generated),
            ("src/price.test.ts", &file(&[BULK, EDGE])),
        ],
    )?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    assert_eq!(judged(&project)?, []);
    project.write("src/price.ts", &generated.replace("10", "20"))?;
    let other = "test(\"other\", () => expect(1).toBe(1));\n";
    project.write("src/price.test.ts", &[HEAD, other].concat())?;
    assert_eq!(judged(&project)?, []);
    let setting = |cases: &[&str]| {
        [
            HEAD,
            "import { price } from \"../vite.config\";\n",
            &cases.concat(),
        ]
        .concat()
    };
    let project = Project::new(
        "removed-setting",
        &[
            ("vite.config.ts", PRICE),
            ("src/price.test.ts", &setting(&[BULK, EDGE])),
        ],
    )?;
    project.write("src/price.test.ts", &setting(&[BULK]))?;
    project.write("vite.config.ts", &format!("{PRICE}export default {{}};\n"))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn a_name_of_a_module_with_old_exports_is_not_gone() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let price =
        "function price(count) {\n  return count > 10 ? 1 : 2;\n}\nmodule.exports = { price };\n";
    let project = Project::new(
        "removed-old-exports",
        &[
            ("src/price.cjs", price),
            (
                "src/price.test.ts",
                &file(&[BULK, EDGE]).replace("./price", "./price.cjs"),
            ),
        ],
    )?;
    project.write(
        "src/price.test.ts",
        &file(&[BULK]).replace("./price", "./price.cjs"),
    )?;
    let message = "edge price: no test that stays catches src/price.cjs:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    Ok(())
}

const FROM_RATE: &str = "import { price } from \"./rate\";\n";

/// The old test follows the function to its new file.
#[test]
fn a_function_that_moves_and_breaks_in_one_change_keeps_its_test() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let both = [PRICE, TAX].concat();
    let project = Project::new(
        "removed-moved-function",
        &[
            ("src/price.ts", &both),
            ("src/price.test.ts", &file(&[BULK, EDGE])),
        ],
    )?;
    project.write("src/price.ts", TAX)?;
    project.write("src/rate.ts", PRICE)?;
    project.remove("src/price.test.ts")?;
    let other = |cases: &[&str]| [HEAD, FROM_RATE, &cases.concat()].concat();
    project.write("src/rate.test.ts", &other(&[BULK, LOOSE]))?;
    let message = "edge price: no test that stays catches src/rate.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    project.write("src/rate.ts", &PRICE.replace("count > 10", "count >= 10"))?;
    let message = "edge price: it fails against the new code, and no new or changed test runs the changed line src/rate.ts:1";
    project.write("src/rate.test.ts", &other(&[BULK]))?;
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    let ten = "test(\"ten\", () => expect(price(10)).toBe(1));\n";
    project.write("src/rate.test.ts", &other(&[BULK, ten]))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

/// The new test runs the changed line, but it would pass with any answer.
#[test]
fn a_new_test_that_checks_nothing_takes_no_place_of_a_test_that_breaks() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let project = start("removed-hollow", &[BULK, EDGE])?;
    project.write("src/price.ts", &PRICE.replace("? 1 : 2", "? 3 : 4"))?;
    let hollow = "test(\"new price\", () => {\n  price(11);\n  expect(true).toBe(true);\n});\n";
    project.write("src/price.test.ts", &file(&[hollow]))?;
    let found = judged(&project)?;
    assert_eq!(found.len(), 2, "{found:?}");
    let start = "bulk price: it fails against the new code, and no test notices a fault in the changed lines that it ran, such as src/price.ts:2:";
    assert!(found[0].2.starts_with(start), "{found:?}");
    Ok(())
}

const WAYS: &str = "export function next(state: number, kind: string) {\n  switch (kind) {\n    case \"add\":\n      return state + 1;\n    case \"reset\":\n      return 0;\n    default:\n      throw new Error(\"unknown\");\n  }\n}\n";

/// The old test now runs the way for unknown kinds. It did not run it at the base, so nothing is lost there.
#[test]
fn a_case_of_a_removed_way_goes_although_no_test_runs_the_way_it_takes_now() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let case = |kind: &str, want: &str| {
        format!("test(\"{kind}\", () => expect(next(1, \"{kind}\")).toBe({want}));\n")
    };
    let tests =
        |cases: &[String]| [HEAD, "import { next } from \"./next\";\n", &cases.concat()].concat();
    let (add, reset) = (case("add", "2"), case("reset", "0"));
    let both = tests(&[add.clone(), reset]);
    let project = Project::new(
        "removed-way",
        &[("src/next.ts", WAYS), ("src/next.test.ts", &both)],
    )?;
    let way = "    case \"reset\":\n      return 0;\n";
    project.write("src/next.ts", &WAYS.replace(way, ""))?;
    project.write("src/next.test.ts", &tests(&[add]))?;
    assert_eq!(judged(&project)?, []);
    // Here the case ran that way at the base too, and no other test does.
    let more = "test(\"reset\", () => {\n  expect(() => next(1, \"none\")).toThrow();\n  expect(next(1, \"reset\")).toBe(0);\n});\n";
    let both = tests(&[case("add", "2"), more.to_owned()]);
    let project = Project::new(
        "removed-way-tested",
        &[("src/next.ts", WAYS), ("src/next.test.ts", &both)],
    )?;
    project.write("src/next.ts", &WAYS.replace(way, ""))?;
    project.write("src/next.test.ts", &tests(&[case("add", "2")]))?;
    let message = "reset: it fails against the new code, and no test that stays runs src/next.ts:5";
    assert_eq!(judged(&project)?, [finding("src/next.test.ts", 4, message)]);
    Ok(())
}

/// A generator writes this file, and Git does not hold it.
#[test]
fn code_that_git_ignores_is_there_when_the_tests_run_without_the_removed_one() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let limit = "import { limit } from \"./made/limit\";\n\nexport function price(count: number) {\n  return count > limit ? 1 : 2;\n}\n";
    let project = Project::new(
        "removed-ignored",
        &[
            (".gitignore", "node_modules\nmade\n"),
            ("src/price.ts", limit),
            ("src/price.test.ts", &file(&[BULK, EDGE])),
        ],
    )?;
    project.write("src/made/limit.ts", "export const limit = 10;\n")?;
    project.write(
        "src/price.test.ts",
        &file(&[BULK, &EDGE.replace("edge", "last")]),
    )?;
    assert_eq!(judged(&project)?, []);
    project.write("src/price.test.ts", &file(&[BULK]))?;
    assert_eq!(judged(&project)?.len(), 1);
    Ok(())
}

/// The words are the same, but `./price` is another module there.
#[test]
fn a_case_that_moves_beside_another_module_is_removed() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let project = Project::new(
        "removed-other-module",
        &[
            ("src/price.ts", PRICE),
            ("lib/price.ts", PRICE),
            ("src/price.test.ts", &file(&[BULK, EDGE])),
        ],
    )?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    project.write("lib/price.test.ts", &file(&[EDGE]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    let there = file(&[EDGE]).replace("./price", "../src/price");
    project.write("lib/price.test.ts", &there)?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

/// The index of a folder passes the function on, so two changed modules export it.
#[test]
fn a_case_of_a_function_that_moves_behind_an_index_is_removed() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let other = "export const other = 1;\n";
    let project = Project::new(
        "removed-behind-index",
        &[
            ("src/price.ts", &format!("{PRICE}{other}")),
            ("src/price.test.ts", &file(&[BULK, EDGE])),
        ],
    )?;
    project.write("src/price.ts", other)?;
    std::fs::remove_file(project.root.join("src/price.test.ts"))?;
    project.write("src/price/rate.ts", PRICE)?;
    let there = file(&[BULK]).replace("./price", "./index");
    project.write("src/price/rate.test.ts", &there)?;
    for index in [
        "export { price } from \"./rate\";\n",
        "import { price } from \"./rate\";\nexport { price };\n",
    ] {
        project.write("src/price/index.ts", index)?;
        let found = judged(&project)?;
        assert_eq!(found.len(), 1, "{index}: {found:?}");
    }
    Ok(())
}

#[test]
fn a_case_of_a_function_that_an_index_gives_another_name_is_removed() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let other = "export const other = 1;\n";
    let named = PRICE.replace("price", "priceOf");
    let base = format!("{PRICE}{other}");
    let default = PRICE.replace("export function", "export default function");
    let passing = format!("export {{ price }} from \"./impl\";\n{other}");
    let there = file(&[BULK]).replace("./price", "./index");
    let named_and_default = format!("{PRICE}export default price;\n");
    let all = format!("export * from \"./impl\";\n{other}");
    let cases: [(&str, &str, Files<'_>); 10] = [
        (
            "default",
            &base,
            &[
                ("src/price/rate.ts", &default),
                (
                    "src/price/index.ts",
                    "export { default as price } from \"./rate\";\n",
                ),
            ],
        ),
        (
            "name",
            &base,
            &[
                ("src/price/rate.ts", &named),
                (
                    "src/price/index.ts",
                    "export { priceOf as price } from \"./rate\";\n",
                ),
            ],
        ),
        (
            "inner",
            &base,
            &[
                ("src/price/rate.ts", PRICE),
                (
                    "src/price/index.ts",
                    "import { price as inner } from \"./rate\";\nexport { inner as price };\n",
                ),
            ],
        ),
        (
            "constant",
            &base,
            &[
                ("src/price/rate.ts", PRICE),
                (
                    "src/price/index.ts",
                    "import { price as inner } from \"./rate\";\nexport const price = inner;\n",
                ),
            ],
        ),
        (
            "two",
            &base,
            &[
                ("src/price/rate.ts", &named),
                (
                    "src/price/index.ts",
                    "export { priceOf as price } from \"./rate\";\n",
                ),
                (
                    "src/all.ts",
                    "export { priceOf as price } from \"./price/rate\";\n",
                ),
            ],
        ),
        (
            "line",
            &passing,
            &[("src/price/index.ts", "export { price } from \"../impl\";\n")],
        ),
        (
            "both",
            &base,
            &[
                ("src/price/rate.ts", &named_and_default),
                (
                    "src/price/index.ts",
                    "export { default as price } from \"./rate\";\n",
                ),
            ],
        ),
        (
            "all",
            &all,
            &[("src/price/index.ts", "export * from \"../impl\";\n")],
        ),
        (
            "no-all",
            &all,
            &[("src/price/index.ts", "export const more = 1;\n")],
        ),
        (
            "no-line",
            &passing,
            &[("src/price/index.ts", "export const more = 1;\n")],
        ),
    ];
    for (name, old, new) in cases {
        let project = Project::new(
            &format!("removed-index-{name}"),
            &[
                ("src/impl.ts", PRICE),
                ("src/price.ts", old),
                ("src/price.test.ts", &file(&[BULK, EDGE])),
            ],
        )?;
        project.write("src/price.ts", other)?;
        std::fs::remove_file(project.root.join("src/price.test.ts"))?;
        for (file, body) in new {
            project.write(file, body)?;
        }
        let there = if name.starts_with("no-") {
            there.replace("./index", "../impl")
        } else {
            there.clone()
        };
        project.write("src/price/rate.test.ts", &there)?;
        let found = judged(&project)?;
        assert_eq!(found.len(), 1, "{name}: {found:?}");
    }
    Ok(())
}

/// The line passed the function on under another name. It goes, and the function stays where it was.
#[test]
fn a_case_of_a_name_whose_renaming_line_goes_away_is_still_judged() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let other = "export const other = 1;\n";
    let named = PRICE.replace("price", "priceOf");
    let default = PRICE.replace("export function", "export default function");
    let there = file(&[BULK]).replace(USE, "import { priceOf as price } from \"./impl\";\n");
    let by_default = file(&[BULK]).replace(USE, "import price from \"./impl\";\n");
    for (name, index, line, module, test) in [
        (
            "from",
            "src/price.ts",
            "export { priceOf as price } from \"./impl\";\n",
            &named,
            &there,
        ),
        (
            "local",
            "src/price.ts",
            "import { priceOf } from \"./impl\";\nexport { priceOf as price };\n",
            &named,
            &there,
        ),
        (
            "default",
            "src/price.ts",
            "export { default as price } from \"./impl\";\n",
            &default,
            &by_default,
        ),
        (
            "file-goes",
            "src/price/index.ts",
            "export { priceOf as price } from \"../impl\";\n",
            &named,
            &there,
        ),
    ] {
        let project = Project::new(
            &format!("removed-renaming-{name}"),
            &[
                ("src/impl.ts", module),
                (index, &format!("{line}{other}")),
                ("src/price.test.ts", &file(&[BULK, EDGE])),
            ],
        )?;
        if name == "file-goes" {
            std::fs::remove_file(project.root.join(index))?;
        } else {
            project.write(index, other)?;
        }
        std::fs::remove_file(project.root.join("src/price.test.ts"))?;
        project.write("src/impl.test.ts", test)?;
        let found = judged(&project)?;
        assert_eq!(found.len(), 1, "{name}: {found:?}");
    }
    Ok(())
}

/// Another module had the same name for its own function, and that one is gone.
#[test]
fn a_gone_name_of_another_module_is_not_led_to_a_renaming_line() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let tax = TAX.replace("tax", "price");
    let tax_case = "test(\"tax\", () => expect(price(1)).toBe(true));\n";
    let tax_test = file(&[tax_case]).replace(USE, "import { price } from \"./tax\";\n");
    let project = Project::new(
        "removed-renaming-other",
        &[
            ("src/impl.ts", &PRICE.replace("price", "priceOf")),
            (
                "src/index.ts",
                "export { priceOf as price } from \"./impl\";\n",
            ),
            ("src/tax.ts", &tax),
            ("src/tax.test.ts", &tax_test),
        ],
    )?;
    project.write("src/index.ts", "export const other = 1;\n")?;
    std::fs::remove_file(project.root.join("src/tax.ts"))?;
    std::fs::remove_file(project.root.join("src/tax.test.ts"))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}

#[test]
fn a_removed_case_that_neither_the_changed_nor_another_test_file_replaces_is_found() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let project = Project::new(
        "removed-near-and-far",
        &[
            ("src/price.ts", PRICE),
            ("src/price.test.ts", &file(&[BULK, EDGE])),
            ("src/far.test.ts", &file(&[LOOSE])),
        ],
    )?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 4, message)]
    );
    Ok(())
}

#[test]
fn an_and_sign_in_an_element_hides_no_removed_case_of_the_file() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let link = "const h = (kind: string, given: { href: string }) => kind + given.href;\ntest(\"link\", () => expect(<a href=\"/s?q=1&page=2\" />).toBe(\"a/s?q=1&page=2\"));\n";
    let whole =
        |cases: &[&str]| format!("/** @jsxRuntime classic */\n/** @jsx h */\n{}", file(cases));
    let project = Project::new(
        "removed-and-sign",
        &[
            ("src/price.ts", PRICE),
            ("src/price.test.tsx", &whole(&[BULK, EDGE, link])),
        ],
    )?;
    project.write("src/price.test.tsx", &whole(&[BULK, link]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.tsx", 6, message)]
    );
    Ok(())
}

#[test]
fn a_test_file_that_takes_using_as_a_name_is_read() -> Fine {
    for form in [
        "f(using, 1)",
        "f([using])",
        "(using = 1) => using",
        "(using: A) => 1",
        "using(1); using = 2; using.at += 1",
        "if (using) return using",
        "for (using of list) f(`${using}`)",
        "f(using in set, using as A, using /* one */)",
        "using held = open(); await using file = open(); f(using)",
    ] {
        let call = format!("test('sum', async () => {{ {form}; }})");
        let found = called("a.test.ts", &call, "sum");
        assert_eq!(found, Ok(Calls::One(&call)), "{form}");
    }
    for faulty in [
        "f(using 1)",
        "f(using, 1",
        "using using",
        "using held value; f(using)",
        "f(using); a(;",
        "using(using) {}",
    ] {
        let source = format!("test('sum', () => {{ {faulty}; }})");
        let found = called("a.test.ts", &source, "sum");
        assert_eq!(found, Err(NotParsed), "{faulty}");
    }
    if ran_apart()? {
        return Ok(());
    }
    let helper = "const at = (using: number) => price(using);\ntest(\"at\", () => expect(at(11)).toBe(1));\n";
    let project = Project::new(
        "removed-using",
        &[
            ("src/price.ts", PRICE),
            ("src/price.test.ts", &file(&[helper, EDGE])),
        ],
    )?;
    project.write("src/price.test.ts", &file(&[helper]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`";
    assert_eq!(
        judged(&project)?,
        [finding("src/price.test.ts", 5, message)]
    );
    Ok(())
}

const MAP: &str = "{ \"imports\": { \"@std/assert\": \"jsr:@std/assert\", \"@own/\": \"./own/\", \"@far/\": \"jsr:@far/all/\", \"@far/near/\": \"./near/\" } }\n";

/// #2040: Bun cannot load a test of Deno, and such a test failed the run without a fault.
#[test]
fn a_deno_test_that_bun_cannot_load_stops_no_removal_of_a_bun_test() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let deno = "import { assertEquals } from \"jsr:@std/assert\";\nimport { price } from \"../src/price.ts\";\nDeno.test(\"ten\", () => assertEquals(price(10), 2));\n";
    let start = |name: &str, more: Files<'_>| {
        let own = file(&[BULK, EDGE]);
        let files = [
            ("src/price.ts", PRICE),
            ("src/price.test.ts", own.as_str()),
            ("functions/deno.json", MAP),
            ("functions/price_test.ts", deno),
        ];
        Project::new(name, &[&files[..], more].concat())
    };
    let edge = file(&[EDGE]);
    let project = start("removed-beside-deno", &[("src/edge.test.ts", &edge)])?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    assert_eq!(judged(&project)?, []);

    // Each other way to be a test that only Deno can run.
    let case = "\nDeno.test(\"one\", () => {});\n";
    let node = "import test from \"node:test\";\ntest(\"one\", () => {});\n";
    for head in [
        "import \"https://deno.land/std/assert/mod.ts\";",
        "import \"npm:zod@3\";",
        "import \"@std/assert\";",
        "import \"@std/assert/equals\";",
        "import \"./help.ts\";",
        "const { test } = Deno;",
    ] {
        let text = match head.starts_with("const") {
            true => [head, "\ntest(\"one\", () => {});\n"].concat(),
            false => [node, head, "\n"].concat(),
        };
        project.write("functions/price_test.ts", &text)?;
        project.write("functions/help.ts", "import \"jsr:@std/assert\";\n")?;
        assert_eq!(judged(&project)?, [], "{head}");
    }
    // A file that is missing can be the fault of the change, also under a name from the settings.
    for gone in ["./gone.ts", "@own/gone.ts", "@far/near/gone.ts"] {
        let text = ["import \"", gone, "\";", case].concat();
        project.write("functions/price_test.ts", &text)?;
        let why = untrusted(&project)?;
        assert!(why.contains("functions/price_test.ts"), "{why}");
    }
    // One name for a file and for an address, in the settings around the test or in a scope.
    let text = ["import \"@own/gone.ts\";", case].concat();
    project.write("functions/price_test.ts", &text)?;
    let around =
        "{ \"workspace\": [\"./functions\"], \"imports\": { \"@own/\": \"jsr:@own/all/\" } }\n";
    project.write("deno.json", around)?;
    let why = untrusted(&project)?;
    assert!(why.contains("functions/price_test.ts"), "{why}");
    project.write("deno.json", "{}\n")?;
    let scoped = "{ \"imports\": { \"@own/\": \"./own/\" }, \"scopes\": { \"./a/\": { \"@own/\": \"jsr:@own/all/\" } } }\n";
    project.write("functions/deno.json", scoped)?;
    let why = untrusted(&project)?;
    assert!(why.contains("functions/price_test.ts"), "{why}");
    // The nearest map tells what a name stands for: one of the test's own scope, then its folder, then the workspace.
    for (own, around) in [
        (
            "{ \"imports\": { \"@own/\": \"jsr:@own/all/\" }, \"scopes\": { \"./a/\": { \"@own/\": \"./own/\" } } }\n",
            "{}\n",
        ),
        (
            "{ \"imports\": { \"@own/\": \"./own/\" }, \"scopes\": { \"./\": { \"@own/\": \"jsr:@own/all/\" } } }\n",
            "{}\n",
        ),
        (
            "{ \"imports\": { \"@own/\": \"jsr:@own/all/\" } }\n",
            "{ \"workspace\": [\"./functions\"], \"imports\": { \"@own/\": \"./own/\" } }\n",
        ),
    ] {
        project.write("functions/deno.json", own)?;
        project.write("deno.json", around)?;
        assert_eq!(judged(&project)?, [], "{own}");
    }

    let project = start("removed-alone-beside-deno", &[])?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let message = "edge price: no test that stays catches src/price.ts:2:16 `>` becomes `>=`. The tests that only Deno can run were not asked";
    let found = judged(&project)?;
    assert_eq!(found, [finding("src/price.test.ts", 4, message)]);
    Ok(())
}

/// Such a test is left out only for what Deno alone knows. One that the change breaks stops the check, as before.
#[test]
fn a_test_in_a_deno_folder_that_the_change_or_a_fault_breaks_is_not_left_out() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let edge = file(&[EDGE]);
    let own = file(&[BULK, EDGE]);
    let start = |name: &str, deno: &str, more: Files<'_>| {
        let files = [
            ("src/price.ts", PRICE),
            ("src/price.test.ts", own.as_str()),
            ("functions/deno.json", "{}\n"),
            ("functions/price_test.ts", deno),
        ];
        Project::new(name, &[&files[..], more].concat())
    };
    let price = "import { price } from \"../src/price.ts\";\n";
    let case = "test(\"few\", () => deepStrictEqual(price(3), LIMIT));\n";

    let help = "import { LIMIT } from \"../src/help.ts\";\n";
    let deno = [NODE_TEST, price, help, case].concat();
    let more = [
        ("src/edge.test.ts", edge.as_str()),
        ("src/help.ts", "export const LIMIT = 2;\n"),
    ];
    let project = start("removed-deno-broken", &deno, &more)?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    project.write("src/help.ts", "export const OTHER = 2;\n")?;
    let why = untrusted(&project)?;
    assert!(why.contains("functions/price_test.ts"), "{why}");

    // It also uses Deno, but that does not stop Bun here.
    let key = "export const key = () => Deno.env.get(\"KEY\");\n";
    let use_key = "import { key } from \"./key.ts\";\n";
    let deno = [NODE_TEST, price, help, use_key, case, "key;\n"].concat();
    let more = [&more[..], &[("functions/key.ts", key)]].concat();
    let project = start("removed-deno-broken-key", &deno, &more)?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    assert_eq!(judged(&project)?, []);
    project.write("src/help.ts", "export const OTHER = 2;\n")?;
    let why = untrusted(&project)?;
    assert!(why.contains("functions/price_test.ts"), "{why}");

    // The first run leaves a folder behind, and each later one fails there. No fault is caught.
    let left = "import { mkdirSync } from \"node:fs\";\nconst LIMIT = 2;\nmkdirSync(new URL(\"./left\", import.meta.url));\n";
    let deno = [NODE_TEST, price, left, "// Deno.test\n", case].concat();
    let project = start("removed-deno-left", &deno, &[])?;
    project.write("src/price.test.ts", &file(&[BULK]))?;
    let why = untrusted(&project)?;
    assert!(why.contains("fail in the copy after the faults"), "{why}");
    Ok(())
}

const NODE_TEST: &str =
    "import test from \"node:test\";\nimport { deepStrictEqual } from \"node:assert\";\n";

/// A test of Deno that Bun can load is asked like each other one.
#[test]
fn a_deno_test_that_bun_can_load_still_counts() -> Fine {
    if ran_apart()? {
        return Ok(());
    }
    let node = |cases: &[&str]| {
        let head = [
            NODE_TEST,
            "import { price } from \"../../src/price.ts\";\n\n",
        ]
        .concat();
        [head, cases.concat()].concat()
    };
    let more = "test(\"bulk price\", () => deepStrictEqual(price(11), 1));\n";
    let ten = "test(\"edge price\", () => deepStrictEqual(price(10), 2));\n";
    let weak = "test(\"weak price\", () => deepStrictEqual(price(3), 2));\n";
    let place = "supabase/functions/price_test.ts";

    // The cases move from Bun to Deno word for word.
    let old = ["import { test } from \"bun:test\";\nimport { deepStrictEqual } from \"node:assert\";\nimport { price } from \"./price.ts\";\n\n", more, ten].concat();
    let project = Project::new(
        "removed-to-deno",
        &[("src/price.ts", PRICE), ("src/price.test.ts", &old)],
    )?;
    std::fs::remove_file(project.root.join("src/price.test.ts"))?;
    project.write(place, &node(&[more, ten]))?;
    assert_eq!(judged(&project)?, []);

    // Two other tests of Deno cover the one that goes.
    let all = node(&[more, ten, weak]);
    let project = Project::new("removed-of-deno", &[("src/price.ts", PRICE), (place, &all)])?;
    project.write(place, &node(&[more, ten]))?;
    project.write("src/price.test.ts", &file(&[LOOSE]))?;
    assert_eq!(judged(&project)?, []);

    // The new test of the changed line is one of Deno.
    let project = Project::new(
        "removed-for-deno",
        &[
            ("src/price.ts", PRICE),
            ("src/price.test.ts", &file(&[BULK])),
        ],
    )?;
    project.write("src/price.ts", &PRICE.replace("? 1 : 2", "? 3 : 4"))?;
    std::fs::remove_file(project.root.join("src/price.test.ts"))?;
    let new = "test(\"new price\", () => deepStrictEqual([price(11), price(10)], [3, 4]));\n";
    project.write(place, &node(&[new]))?;
    assert_eq!(judged(&project)?, []);
    Ok(())
}
