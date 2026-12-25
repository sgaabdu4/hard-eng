//! The job `dead-code` through the real `check`, with the pinned Fallow.
mod scratch;
mod ws;

use hard_eng::record::{Evidence, Outcome};
use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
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
fn old_findings_do_not_block_a_change_and_are_counted() -> Fine {
    let mut project = Project::new("dead-old")?;
    project.write(LONELY, "export const lonely = 1;\n")?;
    project
        .repo
        .append(MONEY, "\nexport const cents = 100;\n")?;
    project.commit()?;
    project.repo.edit(MONEY, |text| {
        format!("const one = 1;\n{text}\nexport const two = one + 1;\n")
    })?;
    project.names(&[&format!("{MONEY}:")])?;
    let (lines, _) = project.judged()?;
    assert!(lines[0].contains("Export 'two'"), "{lines:?}");
    project
        .repo
        .edit(MONEY, |text| text.replace("export const two", "const two"))?;
    let out = said(&project.check()?);
    assert!(
        out.contains("dead-code: 2 old findings, the base has them too"),
        "{out}"
    );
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
    assert!(said(&again).contains("dead-code: 1 old finding, the base has it too"));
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
