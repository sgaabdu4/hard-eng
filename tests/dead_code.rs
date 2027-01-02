//! The job `dead-code` through the real `check`, with the pinned Fallow.
mod faults;
mod scratch;
mod ws;

use hard_eng::record::{Evidence, Outcome};
use std::error::Error;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Output;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const JOB: &str = "dead-code";
const MONEY: &str = "packages/shared/src/money.ts";
const LIST: &str = "packages/shared/src/list.ts";
const INDEX: &str = "packages/shared/src/index.ts";
const LONELY: &str = "packages/shared/src/lonely.ts";

struct Project {
    repo: Repo,
    tools: String,
}

impl Project {
    fn new(name: &str) -> Result<Project, Box<dyn Error>> {
        let repo = ready(name)?;
        ws::link_verify_tools(&repo.xdg)?;
        let folder = repo.records.with_file_name("scanners");
        fs::create_dir_all(&folder)?;
        for name in ["bun", "kingfisher", "osv-scanner"] {
            symlink(
                Path::new(ws::command::SCANNERS.1).join(name),
                folder.join(name),
            )?;
        }
        let version = hard_eng::fallow::VERSION;
        let real = format!("hard-eng/tools/fallow/{version}/fallow");
        symlink(repo.xdg.join(real), folder.join("fallow"))?;
        let tools = hard_eng::git::path_text(&folder)?.to_owned();
        Ok(Project { repo, tools })
    }

    fn write(&self, path: &str, text: &str) -> Fine {
        let path = self.repo.root.join(path);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        Ok(fs::write(path, text)?)
    }

    /// Makes the present files the base.
    fn commit(&mut self) -> Fine {
        git(&self.repo.root, &["add", "-A"])?;
        git(&self.repo.root, &["commit", "-qm", "next base"])?;
        self.repo.base = git(&self.repo.root, &["rev-parse", "HEAD"])?;
        Ok(())
    }

    fn check(&self) -> Result<Output, Box<dyn Error>> {
        let env = [
            (ws::command::SCANNERS.0, self.tools.as_str()),
            ("HARD_ENG_STATS", "1"),
        ];
        self.repo.run_with_env("check", &env)
    }

    /// The lines of the job, and whether its record is a success.
    fn judged(&self) -> Result<(Vec<String>, bool), Box<dyn Error>> {
        if self.repo.records.exists() {
            fs::remove_dir_all(&self.repo.records)?;
        }
        let all = said(&self.check()?);
        let records = self.repo.records(&[JOB])?;
        let record = records.get(JOB).ok_or(format!("no record in:\n{all}"))?;
        let end = format!("({JOB})");
        let lines = all.lines().filter(|line| line.ends_with(&end));
        Ok((
            lines.map(str::to_owned).collect(),
            record.result == Outcome::Success,
        ))
    }

    fn passes(&self) -> Fine {
        let (lines, passed) = self.judged()?;
        assert!(passed && lines.is_empty(), "{lines:#?}");
        Ok(())
    }

    /// Each start of a line must be there, and no other line.
    fn names(&self, wanted: &[&str]) -> Fine {
        let (lines, passed) = self.judged()?;
        assert!(!passed);
        for start in wanted {
            assert!(
                lines.iter().any(|line| line.starts_with(start)),
                "no {start} in {lines:#?}"
            );
        }
        assert_eq!(lines.len(), wanted.len(), "{lines:#?}");
        Ok(())
    }
}

fn said(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

fn started(out: &Output) -> bool {
    said(out).contains(&format!("memory booking: starts, {JOB} project"))
}

/// A function of `steps` branches, each with its own numbers, so that two sizes are still a copy.
fn long(name: &str, steps: usize) -> String {
    let lines: String = (0..steps)
        .map(|n| format!("  if (n > {n}) {{\n    total += {n} * n;\n  }}\n"))
        .collect();
    format!(
        "export function {name}(n: number): number {{\n  let total = 0;\n{lines}  return total;\n}}\n"
    )
}

fn used(names: &[&str]) -> Result<String, Box<dyn Error>> {
    let index = fs::read_to_string(Path::new(ws::FIXTURE).join(INDEX))?;
    let lines: String = names
        .iter()
        .map(|name| format!("export {{ {name} }} from \"./{name}\";\n"))
        .collect();
    Ok(index + &lines)
}

#[test]
fn a_new_unused_export_is_named_with_its_line_and_a_used_one_passes() -> Fine {
    let project = Project::new("dead-export")?;
    project
        .repo
        .append(MONEY, "\nexport const cents = 100;\n")?;
    let line = fs::read_to_string(project.repo.root.join(MONEY))?
        .lines()
        .count();
    project.names(&[&format!(
        "{MONEY}:{line} fallow/unused-export: Export 'cents' is never imported"
    )])?;
    project
        .repo
        .append(INDEX, "export { cents } from \"./money\";\n")?;
    project.passes()
}

#[test]
fn an_export_that_loses_its_last_use_is_named_in_the_file_that_did_not_change() -> Fine {
    let mut project = Project::new("dead-lost-use")?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project.write(INDEX, &used(&["lonely"])?)?;
    project.commit()?;
    project.write(INDEX, &used(&[])?)?;
    project.names(&[&format!("{LONELY}:1 fallow/unused-file")])
}

#[test]
fn old_findings_do_not_block_a_change_and_are_not_told() -> Fine {
    let mut project = Project::new("dead-old")?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project
        .repo
        .append(MONEY, "\nexport const cents = 100;\n")?;
    project.commit()?;
    project.repo.edit(MONEY, |text| {
        format!("const one = 1;\n{text}\nexport const two = one + 1;\n")
    })?;
    let (lines, passed) = project.judged()?;
    assert!(!passed);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with(&format!("{MONEY}:")) && lines[0].contains("Export 'two'"),
        "{lines:?}"
    );
    project
        .repo
        .edit(MONEY, |text| text.replace("export const two", "const two"))?;
    let out = said(&project.check()?);
    assert!(!out.contains("old finding"), "{out}");
    Ok(())
}

#[test]
fn a_moved_file_keeps_its_old_findings() -> Fine {
    let mut project = Project::new("dead-moved")?;
    let text = long("lonely", 40);
    project.write(LONELY, &text)?;
    project.commit()?;
    fs::remove_file(project.repo.root.join(LONELY))?;
    project.write("packages/shared/src/deep/lonely.ts", &text)?;
    project.passes()
}

#[test]
fn a_second_copy_is_named_with_the_first_one_and_an_old_copy_passes() -> Fine {
    let mut project = Project::new("dead-copy")?;
    project.write("packages/shared/src/one.ts", &long("one", 8))?;
    project.write(INDEX, &used(&["one"])?)?;
    project.commit()?;
    project.write("packages/shared/src/two.ts", &long("two", 8))?;
    project.write(INDEX, &used(&["one", "two"])?)?;
    let (lines, passed) = project.judged()?;
    assert!(!passed && lines.len() == 1, "{lines:#?}");
    let place = "packages/shared/src/two.ts:1 fallow/code-duplication: copied code";
    assert!(lines[0].starts_with(place), "{lines:#?}");
    assert!(
        lines[0].contains("also in packages/shared/src/one.ts:1"),
        "{lines:#?}"
    );
    project.commit()?;
    let split = |text: String| text.replace("total += 4 * n;", "total += 4 * n + 1;");
    project.repo.edit("packages/shared/src/one.ts", split)?;
    project.passes()?;
    project.write("packages/shared/src/three.ts", &long("three", 8))?;
    project.write(INDEX, &used(&["one", "two", "three"])?)?;
    let (lines, passed) = project.judged()?;
    let is_new = |line: &String| line.starts_with("packages/shared/src/three.ts:");
    assert!(!passed && lines.iter().all(is_new), "{lines:#?}");
    Ok(())
}

/// The whole project is judged too, so old findings get a first count. Each place of a copy is one
/// of them, so one repaired place of three is no other finding.
#[test]
fn old_findings_get_a_first_count_and_one_repaired_copy_of_three_leaves_two() -> Fine {
    let mut project = Project::new("dead-first-count")?;
    faults::store_list(&project.repo.xdg, faults::NONE_KNOWN, 0)?;
    for name in ["one", "two", "three"] {
        project.write(&format!("packages/shared/src/{name}.ts"), &long(name, 8))?;
    }
    project.write(INDEX, &used(&["one", "two", "three"])?)?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project.commit()?;
    let run = |words: &[&str]| -> Result<String, Box<dyn Error>> {
        let out = ws::program()?
            .args(words)
            .env("XDG_DATA_HOME", &project.repo.xdg)
            .env(ws::command::SCANNERS.0, &project.tools)
            .current_dir(&project.repo.root)
            .output()?;
        Ok(said(&out))
    };
    let whole = run(&["whole"])?;
    assert!(
        whole.contains("count: 3 dead-code fallow/code-duplication"),
        "{whole}"
    );
    assert!(
        whole.contains("count: 1 dead-code fallow/unused-file"),
        "{whole}"
    );
    let started = run(&["old", "start"])?;
    assert!(
        started.contains("hard-eng.old.json is written"),
        "{started}"
    );
    git(&project.repo.root, &["add", "-A"])?;
    git(&project.repo.root, &["commit", "-qm", "first counts"])?;
    project.write(
        "packages/shared/src/three.ts",
        "export function three(n: number): number {\n  return n;\n}\n",
    )?;
    run(&["whole"])?;
    let told = run(&["old", "--base", "HEAD"])?;
    let row = "dead-code fallow/code-duplication: first 3, counted 0, now 2, ";
    assert!(told.contains(row), "{told}");
    Ok(())
}

#[test]
fn one_more_copy_in_a_file_that_already_has_it_is_named() -> Fine {
    let mut project = Project::new("dead-copy-again")?;
    let one = "packages/shared/src/one.ts";
    project.write(one, &long("one", 8))?;
    project.write("packages/shared/src/two.ts", &long("two", 8))?;
    project.write(INDEX, &used(&["one", "two"])?)?;
    project.commit()?;
    project
        .repo
        .append(one, &format!("\n{}", long("three", 8)))?;
    project
        .repo
        .append(INDEX, "\nexport { three } from \"./one\";\n")?;
    let (lines, passed) = project.judged()?;
    let copies = lines
        .iter()
        .filter(|line| line.contains("code-duplication"));
    let places: Vec<&str> = copies.filter_map(|line| line.split(' ').next()).collect();
    assert!(!passed && places.len() == 1, "{lines:#?}");
    assert!(
        places[0].starts_with(one) && places[0] != format!("{one}:1"),
        "{lines:#?}"
    );
    project.commit()?;
    project
        .repo
        .append(LIST, "\nconst more = 1;\nconsole.info(more);\n")?;
    project.passes()
}

#[test]
fn old_copies_that_change_places_or_fall_into_pieces_are_not_new() -> Fine {
    let mut project = Project::new("dead-copy-swap")?;
    let one = "packages/shared/src/one.ts";
    let part = |name: &str, from: usize, to: usize| {
        let head = format!("export function {name}(n: number): number {{\n  let total = 0;\n");
        let body: String = (from..to)
            .map(|n| format!("  if (n > {n}) {{\n    total += {n} * n;\n  }}\n"))
            .collect();
        format!("{head}{body}  return total;\n}}\n")
    };
    let (big, small) = (part("big", 0, 14), part("small", 3, 10));
    project.write(one, &format!("{big}\n{small}"))?;
    project.write("packages/shared/src/two.ts", &part("other", 0, 14))?;
    let index = used(&["one", "two"])?
        .replace("{ one }", "{ big, small }")
        .replace("{ two }", "{ other }");
    project.write(INDEX, &index)?;
    project.commit()?;
    project.write(one, &format!("{small}\n{big}"))?;
    project.passes()?;

    let three = |middle: &str| {
        let two = long("o2", 14).replace("  if (n > 7) {", &format!("{middle}  if (n > 7) {{"));
        format!("{}\n{two}\n{}", long("o1", 14), long("o3", 14))
    };
    project.write(one, &three(""))?;
    project.write(INDEX, &index.replace("{ big, small }", "{ o1, o2, o3 }"))?;
    project.commit()?;
    project.write(one, &three("  total -= n;\n"))?;
    project.passes()
}

#[test]
fn an_old_complex_function_blocks_only_when_it_gets_more_complex() -> Fine {
    let mut project = Project::new("dead-complex")?;
    let one = "packages/shared/src/one.ts";
    project.write(one, &long("one", 25))?;
    project.write(INDEX, &used(&["one"])?)?;
    project.commit()?;
    project.repo.edit(one, |text| {
        format!(
            "const start = 0;\n{}",
            text.replace("total = 0", "total = start")
        )
    })?;
    project.passes()?;
    project.repo.edit(one, |text| {
        text.replace(
            "  return total;",
            "  if (n > 99) {\n    total += 99 * n;\n  }\n  return total;",
        )
    })?;
    project.names(&[&format!("{one}:2 fallow/high-")])
}

/// Each number of a function counts alone: more conditions in one line, or the same ones deeper.
#[test]
fn an_old_complex_function_is_named_when_one_of_its_numbers_rises() -> Fine {
    let mut project = Project::new("dead-complex-numbers")?;
    let one = "packages/shared/src/one.ts";
    let ending =
        |part: &str| long("one", 25).replace("  return total;", &format!("{part}  return total;"));
    let flat =
        "  if (n > 90 || n < 1) {\n    total += 1;\n  }\n  if (n > 80) {\n    total += 2;\n  }\n";
    project.write(one, &ending(flat))?;
    project.write(INDEX, &used(&["one"])?)?;
    project.commit()?;
    let named = format!("{one}:1 fallow/high-");
    project.write(one, &ending(&flat.replace("n < 1)", "n < 1 || n === 7)")))?;
    project.names(&[&named])?;
    let deep = "  if (n > 90 || n < 1) {\n    total += 1;\n    if (n > 80) {\n      total += 2;\n    }\n  }\n";
    project.write(one, &ending(deep))?;
    project.names(&[&named])
}

/// An old function answers for one place only.
#[test]
fn a_second_complex_function_of_an_old_name_is_named() -> Fine {
    let mut project = Project::new("dead-complex-twice")?;
    let one = "packages/shared/src/one.ts";
    let group = |name: &str, count| {
        let text = long("run", count).replace("export function run(", "  run(");
        format!("export const {name} = {{\n{}\n}};\n", text.trim_end())
    };
    project.write(one, &group("one", 25))?;
    project.write(INDEX, &used(&["one"])?)?;
    project.commit()?;
    project.write(one, &[group("one", 25), group("two", 24)].concat())?;
    project.write(INDEX, &used(&["one", "two"])?.replace("./two", "./one"))?;
    let (lines, passed) = project.judged()?;
    assert!(!passed, "{lines:#?}");
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.contains("fallow/high-"))
            .count(),
        1,
        "{lines:#?}"
    );
    Ok(())
}

#[test]
fn a_new_complex_function_needs_no_test_result_to_be_named() -> Fine {
    let project = Project::new("dead-complex-new")?;
    project.write("packages/shared/src/one.ts", &long("one", 25))?;
    project.write(INDEX, &used(&["one"])?)?;
    project.write(
        "packages/shared/src/one.test.ts",
        "import { expect, test } from \"bun:test\";\nimport { one } from \"./one\";\n\ntest(\"one\", () => {\n  expect(one(0)).toBe(1);\n});\n",
    )?;
    project.names(&["packages/shared/src/one.ts:1 fallow/high-"])
}

#[test]
fn copies_in_files_that_a_tool_wrote_are_no_finding() -> Fine {
    let project = Project::new("dead-generated")?;
    let header = "// This file was auto-generated by openapi-typescript.\n";
    project.write(
        "packages/shared/src/one.ts",
        &format!("{header}{}", long("one", 8)),
    )?;
    project.write("packages/shared/src/two.ts", &long("two", 8))?;
    project.write(
        ".gitattributes",
        "packages/shared/src/two.ts linguist-generated\n",
    )?;
    project.write(INDEX, &used(&["one", "two"])?)?;
    project.passes()?;
    project.write(".gitattributes", "")?;
    project.names(&["packages/shared/src/two.ts:1 fallow/code-duplication"])
}

#[test]
fn an_import_by_a_short_path_of_its_package_counts_as_a_use() -> Fine {
    let project = Project::new("dead-paths")?;
    project.repo.edit("packages/shared/tsconfig.json", |text| {
        text.replacen(
            "\"include\"",
            "\"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } },\n  \"include\"",
            1,
        )
    })?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project
        .repo
        .append(INDEX, "export { lonely } from \"@/lonely\";\n")?;
    project.passes()?;
    project.repo.edit("packages/shared/tsconfig.json", |text| {
        text.replace("@/*", "~/*")
    })?;
    let (lines, passed) = project.judged()?;
    let is_lost = |line: &String| line.starts_with(&format!("{LONELY}:1 fallow/unused-file"));
    assert!(!passed && lines.iter().any(is_lost), "{lines:#?}");
    Ok(())
}

#[test]
fn a_text_that_hides_a_finding_is_named_in_code_and_not_in_a_record() -> Fine {
    let project = Project::new("dead-hidden")?;
    let mark = ["fallow", "ignore-next-line"].join("-");
    project.write(
        "packages/shared/log.json",
        &format!("{{ \"said\": \"{mark}\" }}\n"),
    )?;
    project.repo.append(
        MONEY,
        &format!("\n// {mark} unused-export\nexport const cents = 100;\n"),
    )?;
    let (lines, passed) = project.judged()?;
    let is_mark = |line: &String| line.starts_with(MONEY) && line.contains("fallow-ignore");
    assert!(
        !passed && lines.len() == 1 && is_mark(&lines[0]),
        "{lines:#?}"
    );
    Ok(())
}

const DEEP: &str = "packages/shared/src/deep.ts";
const APP: &str = "packages/app-two/package.json";

fn circle(from: &str, to: &str) -> String {
    format!(
        "import {{ {to} }} from \"./{to}\";\n\nexport function {from}(n: number): number {{\n  return n > 0 ? {to}(n - 1) : 0;\n}}\n"
    )
}

/// The text of the finding holds the names of all files of the circle.
#[test]
fn an_old_circle_stays_old_when_one_of_its_files_moves() -> Fine {
    let mut project = Project::new("dead-circle-moved")?;
    let file = |name: &str| format!("packages/shared/src/{name}.ts");
    project.write(&file("ping"), &circle("ping", "pong"))?;
    project.write(&file("pong"), &circle("pong", "ping"))?;
    project.write(INDEX, &used(&["ping"])?)?;
    project.commit()?;
    let head = &project.repo.root;
    fs::rename(head.join(file("pong")), head.join(file("a-pong")))?;
    project
        .repo
        .edit(&file("ping"), |text| text.replace("./pong", "./a-pong"))?;
    project.passes()?;
    project.write(&file("king"), &circle("king", "kong"))?;
    project.write(&file("kong"), &circle("kong", "king"))?;
    project.write(INDEX, &used(&["ping", "king"])?)?;
    project.names(&["packages/shared/src/king.ts:1 fallow/circular-dependency"])
}

#[test]
fn the_first_use_of_an_old_unused_file_names_only_its_new_exports() -> Fine {
    let mut project = Project::new("dead-first-use")?;
    let export = |name: &str| format!("export function {name}(): number {{\n  return 1;\n}}\n");
    let hidden = "function third(): number {\n  return 3;\n}\n\nconsole.log(third());\n";
    project.write(LONELY, &(export("first") + &export("second") + hidden))?;
    project.commit()?;
    project.write(
        "packages/shared/src/lonely.test.ts",
        "import { expect, test } from \"bun:test\";\nimport { first } from \"./lonely\";\n\ntest(\"one\", () => {\n  expect(first()).toBe(1);\n});\n",
    )?;
    project.passes()?;
    project.repo.edit(LONELY, |text| {
        text.replace("function third", "export function third")
    })?;
    project.names(&[&format!("{LONELY}:7 fallow/unused-export")])
}

/// Splitting a big file moves its old copies and its old complex functions.
#[test]
fn an_old_copy_and_an_old_complex_function_stay_old_in_a_file_of_their_own() -> Fine {
    let mut project = Project::new("dead-split")?;
    let file = |name: &str| format!("packages/shared/src/{name}.ts");
    let keep = |name: &str| format!("export const {name} = 2;\n");
    let deep = long("deep", 25).replace("total +=", "total -=");
    project.write(&file("one"), &long("one", 9))?;
    project.write(&file("two"), &(keep("TWO") + &long("two", 9)))?;
    project.write(DEEP, &(keep("DEEP") + &deep))?;
    let index = |deep: &str, two: &str| -> Result<String, Box<dyn Error>> {
        Ok(used(&["one"])?
            + &format!(
                "export {{ DEEP }} from \"./deep\";\nexport {{ deep }} from \"./{deep}\";\nexport {{ TWO }} from \"./two\";\nexport {{ two }} from \"./{two}\";\n"
            ))
    };
    project.write(INDEX, &index("deep", "two")?)?;
    project.commit()?;
    project.write(&file("two"), &keep("TWO"))?;
    project.write(&file("second"), &long("two", 9))?;
    project.write(DEEP, &keep("DEEP"))?;
    project.write(&file("steps"), &deep)?;
    project.write(INDEX, &index("steps", "second")?)?;
    project.passes()?;
    // One old place answers for one new place, and only when nothing grew.
    project.write(&file("third"), &long("third", 9))?;
    let more = deep.replace(
        "  return",
        "  if (n > 99) {\n    total -= 1;\n  }\n  return",
    );
    project.write(&file("steps"), &more)?;
    let third = "export { third } from \"./third\";\n";
    project.write(INDEX, &(index("steps", "second")? + third))?;
    let (lines, _) = project.judged()?;
    let count = |rule: &str| lines.iter().filter(|line| line.contains(rule)).count();
    assert_eq!(count("fallow/code-duplication"), 1, "{lines:#?}");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("packages/shared/src/steps.ts:1 fallow/high-")),
        "{lines:#?}"
    );
    Ok(())
}

/// A `git` that writes one line for each start, first on the PATH.
fn counted_git(folder: &Path) -> Result<(String, PathBuf), Box<dyn Error>> {
    let (git, log) = (folder.join("git"), folder.join("log"));
    let path = std::env::var_os("PATH").ok_or("PATH")?;
    let real = std::env::split_paths(&path)
        .map(|one| one.join("git"))
        .find(|one| one.is_file())
        .ok_or("no git on PATH")?;
    let shown = |path: &Path| hard_eng::git::shown(path);
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        shown(&log),
        shown(&real)
    );
    fs::create_dir_all(folder)?;
    fs::write(&git, script)?;
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755))?;
    let folders = std::iter::once(folder.to_owned()).chain(std::env::split_paths(&path));
    let path = std::env::join_paths(folders)?;
    Ok((path.to_str().ok_or("PATH")?.to_owned(), log))
}

/// The texts of the base are read together, whatever the names are and however many files there are.
#[test]
fn old_copies_are_read_with_no_start_of_git_for_each_file() -> Fine {
    let mut project = Project::new("dead-batch")?;
    let names = ["copyone", "copy two", "copy-dré", "copyfour"];
    let file = |name: &str| format!("packages/shared/src/{name}.ts");
    let index = |more: &[&str]| -> Result<String, Box<dyn Error>> {
        let all = names.iter().chain(more).enumerate();
        let lines: String = all
            .map(|(at, name)| format!("export {{ f{at} }} from \"./{name}\";\n"))
            .collect();
        Ok(used(&[])? + &lines)
    };
    for (at, name) in names.iter().enumerate() {
        project.write(&file(name), &long(&format!("f{at}"), 8))?;
    }
    project.write(INDEX, &index(&[])?)?;
    project.commit()?;

    let folder = project.repo.records.with_file_name("counted-git");
    let (path, log) = counted_git(&folder)?;
    project.repo.append(MONEY, "\nexport const cents = 1;\n")?;
    let env = [
        (ws::command::SCANNERS.0, project.tools.as_str()),
        ("PATH", path.as_str()),
    ];
    let told = said(&project.repo.run_with_env("check", &env)?);
    assert!(!told.contains("code-duplication"), "{told}");
    let starts = fs::read_to_string(log)?;
    assert!(starts.contains(" cat-file --batch"), "{starts}");
    let alone: Vec<&str> = starts
        .lines()
        .filter(|line| line.contains("src/copy"))
        .collect();
    assert!(alone.is_empty(), "{alone:#?}");

    // A copy in a file that the base lacks is new. One that moves is old.
    project.repo.edit(MONEY, |text| {
        text.replace("\nexport const cents = 1;\n", "")
    })?;
    fs::remove_file(project.repo.root.join(file("copyfour")))?;
    project.write(&file("moved"), &long("f3", 8))?;
    project.write(&file("added"), &long("f5", 8))?;
    let mut now = index(&["added"])?;
    now = now.replace("./copyfour", "./moved");
    project.write(INDEX, &now)?;
    let (lines, passed) = project.judged()?;
    assert!(!passed, "{lines:#?}");
    let mut named: Vec<&str> = lines
        .iter()
        .filter_map(|line| line.split_once(":1 fallow/code-duplication"))
        .map(|(path, _)| path)
        .collect();
    named.sort_unstable();
    assert_eq!(named, [file("added")], "{lines:#?}");
    Ok(())
}

/// The build of an app puts these in. No code imports them.
#[test]
fn a_package_that_only_a_build_reads_is_used_when_its_framework_is_there() -> Fine {
    let mut project = Project::new("dead-native")?;
    // The packages are made up, so no lock file can hold them.
    fs::remove_file(project.repo.root.join("bun.lock"))?;
    project.commit()?;
    let named = |names: &[&str]| -> Fine {
        for name in names {
            let folder = project.repo.root.join("node_modules").join(name);
            fs::create_dir_all(&folder)?;
            let manifest = format!("{{ \"name\": \"{name}\", \"version\": \"1.0.0\" }}");
            fs::write(folder.join("package.json"), manifest)?;
            fs::write(folder.join("index.js"), "module.exports = {};\n")?;
        }
        project.repo.edit(APP, |text| {
            let mut manifest: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            for name in names {
                manifest["dependencies"][name] = "1.0.0".into();
            }
            format!("{manifest:#}\n")
        })
    };
    let native = ["@capacitor/android", "expo-updates", "sharp"];
    named(&native)?;
    let (lines, _) = project.judged()?;
    for name in native {
        assert!(lines.iter().any(|line| line.contains(name)), "{lines:#?}");
    }
    git(&project.repo.root, &["checkout", "--", "."])?;
    let frameworks = ["@capacitor/core", "expo", "next"];
    named(&frameworks)?;
    project.write(
        "packages/app-two/src/start.ts",
        "import * as core from \"@capacitor/core\";\nimport * as expo from \"expo\";\nimport * as next from \"next\";\n\nexport const start: unknown[] = [core, expo, next];\n",
    )?;
    project.repo.append(
        "packages/app-two/src/index.ts",
        "export { start } from \"./start\";\n",
    )?;
    named(&native)?;
    named(&["expo-camera"])?;
    let (lines, _) = project.judged()?;
    let unused: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("unused-dep"))
        .collect();
    assert!(
        unused.len() == 1 && unused[0].contains("expo-camera"),
        "{lines:#?}"
    );
    Ok(())
}

/// A command, an entry of a bundler and a worker name a file by its path.
#[test]
fn a_file_that_a_text_starts_is_used_and_so_is_what_it_imports() -> Fine {
    let project = Project::new("dead-started")?;
    let mail = "packages/shared/src/mail.ts";
    project.write(mail, "import { send } from \"./post\";\n\nsend();\n")?;
    project.write(
        "packages/shared/src/post.ts",
        "export function send(): void {\n  console.log(1);\n}\n\nexport const spare = 1;\n",
    )?;
    let unused = |name: &str| format!("packages/shared/src/{name}.ts:1 fallow/unused-file");
    let start = |text: &str| project.write("compose.yaml", text);
    start("services:\n  mail:\n    # bun packages/shared/src/mail.ts\n    image: bun\n")?;
    project.write(
        "docs/plan.json",
        "{ \"command\": \"bun test\", \"fixes\": [\"packages/shared/src/mail.ts\"] }\n",
    )?;
    project.write("notes.md", "Start `packages/shared/src/mail.ts` by hand.\n")?;
    project.names(&[&unused("mail"), &unused("post")])?;
    start("services:\n  mail:\n    command: bun packages/shared/src/mail.ts\n")?;
    // Now Fallow reads the file, so it also sees the export that nothing uses.
    project.names(&["packages/shared/src/post.ts:5 fallow/unused-export"])?;
    project.repo.edit("packages/shared/src/post.ts", |text| {
        text.replace("\nexport const spare = 1;\n", "")
    })?;
    project.passes()
}

#[test]
fn a_started_file_starts_others_and_keeps_its_helpers_after_it_landed() -> Fine {
    let mut project = Project::new("dead-started-later")?;
    let file = |name: &str| format!("packages/shared/src/{name}.ts");
    let build = "void Bun.build({ entrypoints: [\"./packages/shared/src/client.ts\"] });\n";
    project.write(&file("build"), build)?;
    project.write(&file("client"), "console.log(1);\n")?;
    project.write("Makefile", "all:\n\tbun packages/shared/src/build.ts\n")?;
    project.passes()?;
    let out = said(&project.check()?);
    let told = "packages/shared/src/build.ts (by Makefile), packages/shared/src/client.ts (by packages/shared/src/build.ts)";
    assert!(out.contains(told), "{out}");
    project.commit()?;
    project.write(&file("post"), "export const post = 1;\n")?;
    let client = "import { post } from \"./post\";\n\nconsole.log(post);\n";
    project.write(&file("client"), client)?;
    project.passes()?;
    // Two files that only start each other are both unused.
    let other =
        |name: &str| format!("void Bun.spawn([\"bun\", \"packages/shared/src/{name}.ts\"]);\n");
    project.write(&file("left"), &other("right"))?;
    project.write(&file("right"), &other("left"))?;
    let unused = |name: &str| format!("packages/shared/src/{name}.ts:1 fallow/unused-file");
    let circle = "packages/shared/src/left.ts:1 fallow/circular-dependency";
    project.names(&[&unused("left"), &unused("right"), circle])
}

/// Many functions have no name, so one that goes is no reason for another one to come.
#[test]
fn a_complex_function_with_no_name_is_old_elsewhere_only_with_its_code() -> Fine {
    let mut project = Project::new("dead-nameless")?;
    let file = |name: &str| format!("packages/shared/src/{name}.ts");
    let deep = long("deep", 25).replace("total +=", "total -=");
    let nameless =
        |code: &str| code.replacen("export function deep", "export default function ", 1);
    let index = |name: &str| -> Result<String, Box<dyn Error>> {
        Ok(used(&["one"])? + &format!("export {{ default as deep }} from \"./{name}\";\n"))
    };
    project.write(&file("one"), "export const one = 1;\n")?;
    project.write(DEEP, &nameless(&deep))?;
    project.write(INDEX, &index("deep")?)?;
    project.commit()?;
    let keep = "export const kept = 1;\n";
    project.write(DEEP, keep)?;
    project.write(
        &file("steps"),
        &(keep.replace("kept", "more") + &nameless(&deep)),
    )?;
    let all = "export { kept } from \"./deep\";\nexport { more } from \"./steps\";\n";
    project.write(INDEX, &(index("steps")? + all))?;
    project.passes()?;
    let other = deep.replace("total -=", "total *=");
    project.write(
        &file("steps"),
        &(keep.replace("kept", "more") + &nameless(&other)),
    )?;
    let (lines, _) = project.judged()?;
    assert!(
        lines
            .iter()
            .any(|line| line.contains("steps.ts:2 fallow/high-")),
        "{lines:#?}"
    );
    Ok(())
}

#[test]
fn a_worker_and_an_entry_in_code_are_used() -> Fine {
    let project = Project::new("dead-worker")?;
    let app = |name: &str| format!("packages/app-two/{name}");
    project.write(
        &app("public/sw.js"),
        "self.addEventListener(\"fetch\", () => {});\n",
    )?;
    project.write(&app("src/client.ts"), "document.title = \"x\";\n")?;
    let start = |text: &str| project.write(&app("src/start.ts"), text);
    project
        .repo
        .append(&app("src/index.ts"), "export { start } from \"./start\";\n")?;
    start("export function start(): void {\n  // \"/sw.js\" and \"./src/client.ts\"\n}\n")?;
    project.names(&[
        "packages/app-two/public/sw.js:1 fallow/unused-file",
        "packages/app-two/src/client.ts:1 fallow/unused-file",
    ])?;
    start(
        "export function start(): void {\n  void navigator.serviceWorker.register(\"/sw.js\");\n  void Bun.build({ entrypoints: [\"./packages/app-two/src/client.ts\"] });\n}\n",
    )?;
    project.passes()
}

/// Supabase writes no header into its file of types.
#[test]
fn the_types_of_supabase_are_no_finding_and_the_changed_file_is_told() -> Fine {
    let types = "export type Json = string | Json[]\n\nexport type Database = {\n  public: {\n    Tables: {\n      notes: {\n        Row: {\n          id: string\n        }\n      }\n    }\n  }\n}\n\nexport type Enums = \"a\"\n";
    let project = Project::new("dead-supabase")?;
    let write = |name: &str| -> Fine {
        project.write(&format!("packages/shared/src/{name}.ts"), types)?;
        project.write(
            "packages/shared/src/notes.ts",
            &format!("import type {{ Database }} from \"./{name}\";\n\nexport const notes: Database[] = [];\n"),
        )?;
        project.write(INDEX, &used(&["notes"])?)
    };
    write("database.types")?;
    project.passes()?;
    let out = said(&project.check()?);
    let told = "dead-code: a tool wrote these changed files, so only their use is judged: packages/shared/src/database.types.ts";
    assert!(out.contains(told), "{out}");
    let by_hand = "\nexport function hand(x: string): unknown {\n  return eval(x);\n}\n";
    project
        .repo
        .append("packages/shared/src/database.types.ts", by_hand)?;
    let out = said(&project.check()?);
    assert!(!out.contains(told), "{out}");
    assert!(out.contains("eval"), "{out}");
    fs::remove_file(
        project
            .repo
            .root
            .join("packages/shared/src/database.types.ts"),
    )?;
    write("shapes")?;
    let (lines, _) = project.judged()?;
    assert!(
        lines.iter().any(|line| line.contains("'Enums'")),
        "{lines:#?}"
    );
    Ok(())
}

const LAYERS: &str = r#"{
  // The parts of this package, from the outside in.
  "ignorePatterns": ["tools/**"],
  "boundaries": {
    "coverage": { "requireAllFiles": true },
    "zones": [
      { "name": "entry", "patterns": ["src/index.ts", "src/*.test.ts"] },
      { "name": "text", "patterns": ["src/text.ts"] },
      { "name": "money", "patterns": ["src/money.ts", "src/list.ts", "src/clock.ts"] }
    ],
    "rules": [
      { "from": "text", "allow": ["money"] },
      { "from": "money", "allow": [] }
    ]
  }
}
"#;

fn layered(name: &str) -> Result<Project, Box<dyn Error>> {
    let mut project = Project::new(name)?;
    project.write("packages/shared/.fallowrc.json", LAYERS)?;
    project.commit()?;
    Ok(project)
}

fn import_text(project: &Project) -> Fine {
    project.repo.edit(MONEY, |text| {
        format!("import * as words from \"./text\";\n{text}\nconsole.log(words);\n")
    })
}

const AGAINST: &str = "packages/shared/src/money.ts:1 fallow/boundary-violation";

/// The project says in its Fallow settings which part may import which.
#[test]
fn an_import_against_the_layers_of_a_package_is_named() -> Fine {
    let mut project = layered("dead-layers")?;
    project.repo.append(LIST, "\n// one more line\n")?;
    project.passes()?;
    import_text(&project)?;
    project.names(&[AGAINST])?;
    // An old one stops no other change.
    project.commit()?;
    project.repo.append(LIST, "\n// another line\n")?;
    project.passes()
}

#[test]
fn a_new_file_that_no_layer_holds_is_named_only_in_a_package_that_asks_for_it() -> Fine {
    let project = layered("dead-layers-new")?;
    let lone = "console.log(1);\n";
    project.write("packages/shared/tools/one.ts", lone)?;
    project.write("packages/app-two/tools/one.ts", lone)?;
    project.write("packages/shared/more/one.ts", lone)?;
    let (lines, _) = project.judged()?;
    let of_layers: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("boundary"))
        .collect();
    assert_eq!(of_layers.len(), 1, "{lines:#?}");
    assert!(
        of_layers[0].starts_with("packages/shared/more/one.ts:1 fallow/boundary-coverage"),
        "{lines:#?}"
    );
    Ok(())
}

/// `setup` writes this file at the top of a project, and nobody may edit it.
#[test]
fn the_type_file_of_setup_needs_no_layer() -> Fine {
    const PLACE: &str = "untrusted-input.d.ts";
    let mut project = Project::new("dead-layers-types")?;
    let layers = LAYERS.replace("\"src/", "\"packages/shared/src/");
    project.write(".fallowrc.json", &layers)?;
    project.commit()?;
    let of_place = |project: &Project| -> Result<usize, Box<dyn Error>> {
        let (lines, _) = project.judged()?;
        Ok(lines.iter().filter(|line| line.starts_with(PLACE)).count())
    };
    let types = include_str!("../text/untrusted-input.d.ts");
    project.write(PLACE, types)?;
    assert_eq!(of_place(&project)?, 0);
    project.write(PLACE, &format!("{types}\ndeclare const more: string;\n"))?;
    assert_eq!(of_place(&project)?, 1);
    Ok(())
}

#[test]
fn a_change_of_the_layers_is_told_and_new_layers_do_not_stop_old_imports() -> Fine {
    let mut project = Project::new("dead-layers-changed")?;
    import_text(&project)?;
    project.commit()?;
    let told = "dead-code: this change also changes the layers of the project, so read that part: packages/shared/.fallowrc.json";
    project.write("packages/shared/.fallowrc.json", LAYERS)?;
    // New ones can take files away from the layers of the root, so they are told too.
    let out = said(&project.check()?);
    assert!(out.contains(told) && !out.contains("boundary"), "{out}");
    project.commit()?;
    project.write(
        "packages/shared/.fallowrc.json",
        &LAYERS.replace("\"allow\": []", "\"allow\": [\"text\"]"),
    )?;
    let out = said(&project.check()?);
    assert!(out.contains(told), "{out}");
    project.write(
        "packages/shared/.fallowrc.json",
        &LAYERS.replace("\"allow\": []", "\"allow\": [\"nothing\"]"),
    )?;
    let out = said(&project.check()?);
    let why =
        "dead-code: the result cannot be trusted: Fallow cannot use the layers of the project";
    assert!(out.contains(why) && out.contains("undefined zone"), "{out}");
    Ok(())
}

const CANNOT: &str =
    "dead-code: the layers of this file cannot be read, so no import is judged by them: ";

/// Fallow knows the zones of a preset only for the settings at the root.
#[test]
fn a_preset_is_read_at_the_root_and_told_in_a_package() -> Fine {
    let preset = r#"{ "boundaries": { "preset": "hexagonal",
      "zones": [{ "name": "money", "patterns": ["packages/shared/src/money.ts"] },
        { "name": "domain", "root": "./packages/shared", "patterns": ["src/text.ts"] }],
      "rules": [{ "from": "money", "allow": ["ports"] }] } }"#;
    let mut project = Project::new("dead-layers-preset")?;
    project.write(".fallowrc.json", preset)?;
    project.commit()?;
    import_text(&project)?;
    project.names(&[AGAINST])?;
    project.commit()?;
    project.write("packages/shared/.fallowrc.json", preset)?;
    project.repo.append(LIST, "\n// one more line\n")?;
    let out = said(&project.check()?);
    let both = format!("{CANNOT}.fallowrc.json, packages/shared/.fallowrc.json");
    assert!(out.contains(&both) && !out.contains("trusted"), "{out}");
    Ok(())
}

#[test]
fn settings_that_are_no_json_or_name_no_zone_are_told() -> Fine {
    let mut project = Project::new("dead-layers-unread")?;
    project.write(".fallowrc.json", "{ nope")?;
    let nameless = r#"{ "boundaries": { "zones": [{ "patterns": ["src/text.ts"] }] } }"#;
    project.write("packages/shared/.fallowrc.json", nameless)?;
    project.commit()?;
    project.repo.append(LIST, "\n// one more line\n")?;
    let out = said(&project.check()?);
    let both = format!("{CANNOT}.fallowrc.json, packages/shared/.fallowrc.json");
    assert!(out.contains(&both), "{out}");
    Ok(())
}

/// After a change of branch, Git leaves the ignored files of a package that this branch does not have.
#[test]
fn a_folder_with_only_ignored_files_is_no_package_that_misses_its_manifest() -> Fine {
    let project = Project::new("dead-left-folder")?;
    project.repo.append(LIST, "\n// one more line\n")?;
    project.write(
        "packages/old/node_modules/kit/index.js",
        "module.exports = 1;\n",
    )?;
    project.passes()?;
    project.write("packages/old/src/one.ts", "console.log(1);\n")?;
    let all = said(&project.check()?);
    assert!(
        all.contains("dead-code: the result cannot be trusted")
            && all.contains("packages/old (glob-matched-no-package-json"),
        "{all}"
    );
    Ok(())
}

/// The package of a supplier, an example or a template has its own manifest, and no workspace holds it.
#[test]
fn a_folder_with_its_own_package_outside_the_workspaces_is_judged_as_one() -> Fine {
    let mut project = Project::new("dead-own-package")?;
    project.write(
        "vendor/rates/package.json",
        r#"{ "name": "rates", "version": "1.0.0", "main": "start.ts" }"#,
    )?;
    let start = "import { rate } from \"./rate\";\n\nexport const all = [rate];\n";
    project.write("vendor/rates/start.ts", start)?;
    project.write("vendor/rates/rate.ts", "export const rate = 1;\n")?;
    project.commit()?;
    project.repo.append(LIST, "\n// one more line\n")?;
    project.passes()?;
    project.write("vendor/rates/rate.ts", "export const rate = 2;\n")?;
    project.passes()?;
    project.write(
        "vendor/rates/rate.ts",
        "export const rate = 2;\nexport const spare = 3;\n",
    )?;
    project.write("vendor/rates/lone.ts", "export const lone = 1;\n")?;
    project.repo.append(MONEY, "\nexport const extra = 1;\n")?;
    project.names(&[
        "vendor/rates/rate.ts:2 fallow/unused-export",
        "vendor/rates/lone.ts:1 fallow/unused-file",
        MONEY,
    ])
}

/// Fallow never calls an export of the entry file of a package unused, so a folder becomes no package by a manifest alone.
#[test]
fn a_manifest_inside_a_package_or_with_no_name_hides_no_unused_export() -> Fine {
    let mut project = Project::new("dead-marker-package")?;
    let text = fs::read_to_string(project.repo.root.join(INDEX))?;
    let uses = "export { one } from \"./deep/index\";\nexport { two } from \"./named/index\";\n";
    project.write(INDEX, &[&text, uses].concat())?;
    let own = "import { part } from \"./part/index\";\n\nexport const all = [part];\n";
    for (folder, manifest, file, text) in [
        (
            "packages/shared/src/deep",
            r#"{ "type": "module" }"#,
            "index.ts",
            "export const one = 1;\n",
        ),
        (
            "packages/shared/src/named",
            r#"{ "name": "named" }"#,
            "index.ts",
            "export const two = 2;\n",
        ),
        (
            "vendor/rates",
            r#"{ "name": "rates", "main": "start.ts" }"#,
            "start.ts",
            own,
        ),
        (
            "vendor/rates/part",
            r#"{ "name": "part" }"#,
            "index.ts",
            "export const part = 3;\n",
        ),
    ] {
        project.write(&format!("{folder}/package.json"), manifest)?;
        project.write(&format!("{folder}/{file}"), text)?;
    }
    project.commit()?;
    project.repo.append(LIST, "\n// one more line\n")?;
    project.passes()?;
    let places = [
        "packages/shared/src/deep/index.ts",
        "packages/shared/src/named/index.ts",
        "vendor/rates/part/index.ts",
    ];
    for place in places {
        project.repo.append(place, "export const spare = 1;\n")?;
    }
    let wanted = places.map(|place| format!("{place}:2 fallow/unused-export"));
    project.names(&wanted.each_ref().map(String::as_str))
}

/// Fallow cannot tell what uses the files of a package whose manifest names a built file that no source gives.
#[test]
fn a_package_with_an_unbuilt_entry_is_told_and_the_rest_is_judged() -> Fine {
    const RATE: &str = "vendor/rates/src/rate.ts";
    const START: &str = "packages/app-two/src/start.ts";
    let mut project = Project::new("dead-unbuilt")?;
    for (file, text) in [
        (
            "vendor/rates/package.json",
            r#"{ "name": "rates", "main": "dist/a.js" }"#,
        ),
        (
            "vendor/rates/index.ts",
            "import { part } from \"./part\";\n\nconsole.log(part);\n",
        ),
        ("vendor/rates/part.ts", "export const part = 1;\n"),
        (RATE, "export const rate = 1;\n"),
        (START, "export const start = 1;\n"),
    ] {
        project.write(file, text)?;
    }
    project.repo.edit("packages/app-two/package.json", |text| {
        text.replace("./src/index.ts", "./dist/a.js")
    })?;
    project.commit()?;
    project.repo.append(LIST, "\n// one more line\n")?;
    project.passes()?;
    let told = "dead-code: a manifest names a built file";
    let all = said(&project.check()?);
    assert!(!all.contains(told), "{all}");
    // The source of the built file can use a file of another package.
    project.write("packages/shared/src/only.ts", "export const only = 1;\n")?;
    let uses = "import { only } from \"../../../packages/shared/src/only\";\n";
    project.write(RATE, &format!("{uses}\nexport const rate = only;\n"))?;
    project.write(START, "export const start = 2;\n")?;
    project.passes()?;
    let all = said(&project.check()?);
    for part in [
        told,
        "packages/app-two/src/start.ts (packages/app-two/package.json: ./dist/a.js)",
        "vendor/rates/src/rate.ts (vendor/rates/package.json: dist/a.js)",
    ] {
        assert!(all.contains(part), "no {part} in {all}");
    }
    project
        .repo
        .append("vendor/rates/part.ts", "export const spare = 2;\n")?;
    project.repo.append(MONEY, "\nexport const extra = 1;\n")?;
    project.names(&["vendor/rates/part.ts:2 fallow/unused-export", MONEY])
}

#[test]
fn a_script_in_a_hidden_folder_is_read_and_is_not_called_unused() -> Fine {
    let project = Project::new("dead-dot-folder")?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project.write(
        "packages/shared/.tasks/run.ts",
        "import { lonely } from \"../src/lonely\";\n\nconsole.log(lonely);\n",
    )?;
    project.write(".tasks/deep/.more/run.mjs", "console.log(1);\n")?;
    project.passes()?;
    project
        .repo
        .append("packages/shared/.tasks/run.ts", &long("one", 25))?;
    let (lines, passed) = project.judged()?;
    let is_complex = |line: &String| line.contains("/.tasks/run.ts:4 fallow/high-");
    assert!(!passed && lines.iter().any(is_complex), "{lines:#?}");
    Ok(())
}

#[test]
fn a_repair_of_a_base_that_fallow_cannot_read_passes_and_its_own_faults_do_not() -> Fine {
    let mut project = Project::new("dead-broken-base")?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project.write("packages/shared/src/one.ts", "export const one = ;\n")?;
    project.write(INDEX, &used(&["one"])?)?;
    project.commit()?;
    project.write("packages/shared/src/one.ts", "export const one = 1;\n")?;
    project.passes()?;
    let out = said(&project.check()?);
    assert!(out.contains("could not be read"), "{out}");
    project
        .repo
        .append("packages/shared/src/one.ts", "\nexport const two = 2;\n")?;
    project.names(&["packages/shared/src/one.ts:3 fallow/unused-export"])
}

#[test]
fn a_missing_fallow_is_owed_with_the_command() -> Fine {
    let project = Project::new("dead-no-tool")?;
    fs::remove_file(Path::new(&project.tools).join("fallow"))?;
    project.repo.append(LIST, "\nexport const more = 1;\n")?;
    let out = project.check()?;
    let all = said(&out);
    assert!(!out.status.success());
    let step =
        "dead-code: not run, fallow is not installed. Next step: run hard-eng tools install fallow";
    assert!(all.contains(step), "{all}");
    assert!(all.contains("dead-code (no-tool)"), "{all}");
    assert!(!project.repo.records(&[JOB])?.contains_key(JOB));
    Ok(())
}

#[test]
fn the_same_state_starts_no_tool_again_and_a_changed_one_does() -> Fine {
    let mut project = Project::new("dead-store")?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project.commit()?;
    project
        .repo
        .append(MONEY, "\nconst cents = 100;\nconsole.info(cents);\n")?;
    assert!(started(&project.check()?));
    fs::remove_dir_all(&project.repo.records)?;
    let again = project.check()?;
    assert!(!started(&again), "{}", said(&again));
    let records = project.repo.records(&[JOB])?;
    let evidence = &records.get(JOB).ok_or("no record")?.evidence;
    assert!(matches!(evidence, Evidence::StoreHit { .. }));
    project.repo.append(MONEY, "\nexport const more = 1;\n")?;
    assert!(started(&project.check()?));
    Ok(())
}

#[test]
fn a_change_of_words_alone_needs_no_run_and_no_checkout_is_left() -> Fine {
    let mut project = Project::new("dead-words")?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project.commit()?;
    project.write("NOTES.md", "words\n")?;
    let out = project.repo.run("check")?;
    assert!(!said(&out).contains(JOB), "{}", said(&out));
    project
        .repo
        .append(MONEY, "\nexport const cents = 100;\n")?;
    project.names(&[&format!("{MONEY}:")])?;
    let trees = git(&project.repo.root, &["worktree", "list", "--porcelain"])?;
    assert_eq!(trees.matches("worktree ").count(), 1, "{trees}");
    assert!(
        git(&project.repo.root, &["status", "--porcelain"])?
            .lines()
            .count()
            == 2
    );
    Ok(())
}

#[test]
fn the_base_is_judged_again_only_when_something_that_it_reads_changed() -> Fine {
    let mut project = Project::new("dead-base-kept")?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project.commit()?;
    let folder = project.repo.records.with_file_name("counted-git");
    let (path, log) = counted_git(&folder)?;
    let tools = project.tools.clone();
    let env = [
        (ws::command::SCANNERS.0, tools.as_str()),
        ("PATH", path.as_str()),
    ];
    let mut edit = 0;
    let mut base_is_judged = |project: &Project| -> Result<bool, Box<dyn Error>> {
        edit += 1;
        let more = format!("\nexport const more{edit} = 1;\n");
        project.repo.append(MONEY, &more)?;
        fs::write(&log, "")?;
        let told = said(&project.repo.run_with_env("check", &env)?);
        assert!(told.contains("money.ts:"), "{told}");
        assert!(!told.contains("lonely.ts:"), "{told}");
        let starts = fs::read_to_string(&log)?;
        assert!(starts.contains(" ls-tree "), "{starts}");
        Ok(starts
            .lines()
            .any(|line| line.contains("worktree add") && line.contains("hard-eng-base")))
    };
    // The first check of a machine keeps nothing for the base.
    assert!(base_is_judged(&project)?);
    assert!(base_is_judged(&project)?);
    assert!(!base_is_judged(&project)?, "an edit");

    project.write("node_modules/added/package.json", "{\"name\":\"added\"}\n")?;
    assert!(base_is_judged(&project)?, "a new package");
    project.write("node_modules/added/package.json", "{\"name\":\"other\"}\n")?;
    assert!(base_is_judged(&project)?, "a changed package");
    project.write(".git/info/exclude", "scratch/\n")?;
    assert!(
        base_is_judged(&project)?,
        "a changed list of left out files"
    );
    git(
        &project.repo.root,
        &["commit", "-qm", "moved", "--allow-empty"],
    )?;
    project.repo.base = git(&project.repo.root, &["rev-parse", "HEAD"])?;
    assert!(base_is_judged(&project)?, "a moved base");
    assert!(!base_is_judged(&project)?, "an edit after those");

    // A link that stands deeper in an install leads the base into the files of the present checkout.
    let deep = project.repo.root.join("node_modules/.store/hoisted");
    fs::create_dir_all(&deep)?;
    symlink("../../../packages/shared", deep.join("shared"))?;
    assert!(base_is_judged(&project)?, "a deep link");
    assert!(base_is_judged(&project)?, "an edit behind a deep link");
    Ok(())
}

/// Fallow behind a script that installs a package while it reads the base, once, when a file asks for it.
fn installing_fallow(project: &Project) -> Result<PathBuf, Box<dyn Error>> {
    let fallow = Path::new(&project.tools).join("fallow");
    let real = fs::canonicalize(&fallow)?;
    let asked = project.repo.records.with_file_name("install-during-base");
    let shown = |path: &Path| hard_eng::git::shown(path);
    let added = project.repo.root.join("node_modules/late");
    let script = format!(
        "#!/bin/sh\ncase $(pwd) in *hard-eng-base*) if rm '{}' 2>/dev/null; then mkdir -p '{added}' && echo '{{\"name\":\"late\"}}' >'{added}/package.json'; fi ;; esac\nexec '{}' \"$@\"\n",
        shown(&asked),
        shown(&real),
        added = shown(&added),
    );
    fs::remove_file(&fallow)?;
    fs::write(&fallow, script)?;
    fs::set_permissions(&fallow, fs::Permissions::from_mode(0o755))?;
    Ok(asked)
}

#[test]
fn a_base_that_was_judged_while_a_package_arrived_is_not_kept() -> Fine {
    let mut project = Project::new("dead-base-arrived")?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project.commit()?;
    let asked = installing_fallow(&project)?;
    let folder = project.repo.records.with_file_name("counted-git");
    let (path, log) = counted_git(&folder)?;
    let tools = project.tools.clone();
    let env = [
        (ws::command::SCANNERS.0, tools.as_str()),
        ("PATH", path.as_str()),
    ];
    let mut edit = 0;
    let mut base_is_judged = |told_of_the_edit: &str| -> Result<bool, Box<dyn Error>> {
        edit += 1;
        let more = format!("\nexport const more{edit} = 1;\n");
        project.repo.append(MONEY, &more)?;
        fs::write(&log, "")?;
        let told = said(&project.repo.run_with_env("check", &env)?);
        assert!(told.contains(told_of_the_edit), "{told}");
        let starts = fs::read_to_string(&log)?;
        Ok(starts
            .lines()
            .any(|line| line.contains("worktree add") && line.contains("hard-eng-base")))
    };
    assert!(base_is_judged("money.ts:")?);
    fs::write(&asked, "")?;
    // The run stops, because a file changed during it. The base was judged by then.
    assert!(base_is_judged("a file changed during the run")?);
    assert!(!asked.try_exists()?, "no package arrived");
    fs::remove_dir_all(project.repo.root.join("node_modules/late"))?;
    assert!(
        base_is_judged("money.ts:")?,
        "the result of the other packages was kept"
    );
    assert!(!base_is_judged("money.ts:")?, "an edit after a quiet run");
    Ok(())
}
