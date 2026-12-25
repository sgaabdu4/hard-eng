//! Files that a tool installed for agents belong to the tool. No job but secrets and packages judges them, and they are named.

mod any_import;
mod faults;
mod scratch;
mod support;
mod ws;

use serde_json::Value;
use std::error::Error;
use std::fs;
use support::write;
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const MANIFEST: &str =
    "{\"private\": true, \"type\": \"module\", \"devDependencies\": {\"@types/bun\": \"1.4.5\"}}\n";
const SCRIPT: &str = ".agents/skills/one/scripts/a.mjs";
/// A fault for each of format, lint, types, switch-offs and the own rules.
const FAULTS: &str = "// eslint-disable-next-line\nexport var  dirty=1\nexport async function load(url) {\n  const reply = await fetch(url);\n  if (!reply.ok) return null;\n  return reply.status;\n}\n";
const SOURCE: &str = "export function half(value: number): number {\n  return value / 2;\n}\n";
const TEST: &str = "import { expect, test } from \"bun:test\";\nimport { half } from \"./half\";\n\ntest(\"half\", () => {\n  expect(half(4)).toBe(2);\n});\n";
const MORE: &str = "\nexport const more = 1;\n";
const UNTESTED: &str = "export function twice(value) {\n  return value * 2;\n}\n";
const SKILLS: &str = "not judged by any job: skills of agents";
const OLDER: &str = "not judged by any job: the older Hard Eng";
const LEFT_OUT: &str = "this source file is not in the compiled set";

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "--allow-empty", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn put(repo: &Repo, files: &[(&str, &str)]) -> Fine {
    for (file, content) in files {
        write(&repo.root, file, content)?;
    }
    Ok(())
}

/// A project whose root is the one package, with the given files at the base.
fn lone(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ws::ready(name)?;
    fs::remove_dir_all(repo.root.join("packages"))?;
    let base = fs::read_to_string(repo.root.join("tsconfig.base.json"))?;
    fs::remove_file(repo.root.join("tsconfig.base.json"))?;
    let settings = base.replacen('{', "{\n  \"include\": [\"src\"],", 1);
    let lock = fs::read_to_string(repo.root.join("bun.lock"))?;
    let (before, rest) = lock
        .split_once("    \"packages/app-one\": {")
        .ok_or("lock")?;
    let (_, after) = rest.split_once("  \"packages\": {").ok_or("packages")?;
    let kept: String = after
        .split_inclusive('\n')
        .filter(|line| !line.contains("@fixture/"))
        .collect();
    let before = before.replace("      \"name\": \"ts-workspace-fixture\",\n", "");
    let lock = format!("{before}  }},\n  \"packages\": {{{kept}");
    put(
        &repo,
        &[
            ("tsconfig.json", &settings),
            ("package.json", MANIFEST),
            ("bun.lock", &lock),
            ("src/half.ts", SOURCE),
            ("src/half.test.ts", TEST),
        ],
    )?;
    put(&repo, files)?;
    commit(&mut repo)?;
    Ok(repo)
}

fn said(repo: &Repo, command: &str, code: i32) -> Result<String, Box<dyn Error>> {
    let out = repo.run(command)?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(code), "{command}: {said}");
    Ok(said)
}

fn has(said: &str, line: &str) -> bool {
    said.lines().any(|one| one == line)
}

#[test]
fn check_judges_no_file_of_a_skill_and_names_the_changed_ones() -> Fine {
    let nested = "src/.codex/skills/two/b.mjs";
    let claude = "docs/.claude/skills/three/load.ts";
    let repo = lone(
        "foreign-check",
        &[(SCRIPT, FAULTS), (nested, FAULTS), (claude, FAULTS)],
    )?;
    repo.append("src/half.ts", MORE)?;
    let clean = said(&repo, "check", 0)?;
    assert!(!clean.contains(SKILLS), "{clean}");

    for file in [SCRIPT, nested, claude] {
        repo.append(file, "// @ts-ignore\nexport const  next: string = 2\n")?;
    }
    let told = said(&repo, "check", 0)?;
    let line = format!("{SKILLS}, 3 changed files, first {SCRIPT}");
    assert!(has(&told, &line), "{told}");
    assert_eq!(told.matches("not judged by ").count(), 1, "{told}");
    Ok(())
}

#[test]
fn a_file_with_a_like_name_stays_a_source_of_the_project() -> Fine {
    let own = [
        ".agents/tools/a.mjs",
        ".claude/skills.mjs",
        ".skills/one/a.mjs",
        "skills/one/a.mjs",
        "my.agents/skills/a.mjs",
    ];
    let repo = lone("foreign-like-names", &[])?;
    for file in own {
        put(&repo, &[(file, FAULTS)])?;
    }
    let told = said(&repo, "check", 1)?;
    for file in own {
        assert!(
            told.contains(&format!("{file} {LEFT_OUT}")),
            "{file}: {told}"
        );
        assert!(told.contains(&format!("{file}:2")), "{file}: {told}");
    }
    assert!(!told.contains(SKILLS), "{told}");
    Ok(())
}

#[test]
fn a_hooks_folder_is_left_out_only_when_it_holds_the_older_hard_eng() -> Fine {
    let hook = ".hooks/notify.mjs";
    let repo = lone("foreign-hooks", &[(hook, FAULTS)])?;
    repo.append(hook, MORE)?;
    let own = said(&repo, "check", 1)?;
    assert!(own.contains(&format!("{hook} {LEFT_OUT}")), "{own}");
    assert!(!own.contains(OLDER), "{own}");

    put(&repo, &[(".hooks/hard-eng.py", "size = 1\n")])?;
    let older = said(&repo, "check", 0)?;
    let line = format!("{OLDER}, 2 changed files, first .hooks/hard-eng.py");
    assert!(has(&older, &line), "{older}");

    put(&repo, &[("src/.hooks/own.mjs", FAULTS)])?;
    let below = said(&repo, "check", 1)?;
    assert!(below.contains("src/.hooks/own.mjs:2"), "{below}");
    assert!(!below.contains(&format!("{hook}:")), "{below}");
    Ok(())
}

#[test]
fn a_source_that_imports_a_file_of_a_skill_still_compiles_against_it() -> Fine {
    let script = "/** @param {number} value */\nexport const twice = (value) => value * 2;\n";
    let repo = lone("foreign-import", &[(SCRIPT, script)])?;
    any_import::may_load_each(&repo.root.join("src"))?;
    let uses = |value: &str| {
        format!(
            "import {{ twice }} from \"../.agents/skills/one/scripts/a.mjs\";\n\nexport const four = twice({value});\n"
        )
    };
    put(&repo, &[("src/use.ts", &uses("2"))])?;
    said(&repo, "check", 0)?;
    put(&repo, &[("src/use.ts", &uses("\"2\""))])?;
    let told = said(&repo, "check", 1)?;
    assert!(told.contains("src/use.ts:3"), "{told}");
    assert!(told.contains("TS2345"), "{told}");
    Ok(())
}

#[test]
fn verify_owes_no_test_and_no_cover_for_a_file_of_a_skill_and_names_it() -> Fine {
    let repo = lone("foreign-verify", &[(SCRIPT, "export const one = 1;\n")])?;
    let fails = "import { test } from \"bun:test\";\n\ntest(\"fails\", () => {\n  throw new Error(\"no\");\n});\n";
    let test = ".agents/skills/one/a.test.mjs";
    put(&repo, &[(SCRIPT, UNTESTED), (test, fails)])?;
    repo.append("src/half.ts", MORE)?;
    let told = said(&repo, "verify", 0)?;
    let line = format!("{SKILLS}, 2 changed files, first {test}");
    assert!(has(&told, &line), "{told}");
    let checked = said(&repo, "check", 0)?;
    assert!(has(&checked, &line), "{checked}");
    assert!(
        !checked.contains("folder that starts with a dot"),
        "{checked}"
    );

    put(&repo, &[("src/twice.mjs", UNTESTED)])?;
    let bad = said(&repo, "verify", 1)?;
    assert!(bad.contains("src/twice.mjs"), "{bad}");
    assert!(bad.contains("(changed-lines-covered)"), "{bad}");
    assert!(has(&bad, &line), "{bad}");
    Ok(())
}

#[test]
fn a_test_or_a_project_that_moves_into_a_skill_folder_loses_no_test_in_silence() -> Fine {
    let lost = "this package had test files at the base and has none now";
    let repo = lone("foreign-moved-test", &[])?;
    let into = ".claude/skills/one";
    fs::create_dir_all(repo.root.join(into))?;
    git(&repo.root, &["mv", "src/half.test.ts", into])?;
    let told = said(&repo, "verify", 1)?;
    assert!(told.contains(lost), "{told}");

    git(&repo.root, &["mv", "src/half.ts", into])?;
    let all = said(&repo, "verify", 1)?;
    assert!(all.contains(lost), "{all}");

    fs::remove_file(repo.root.join("package.json"))?;
    let gone = said(&repo, "verify", 1)?;
    assert!(gone.contains("no package was found"), "{gone}");
    Ok(())
}

#[test]
fn a_project_that_deletes_its_own_code_is_emptied_although_skills_stay() -> Fine {
    let repo = lone("foreign-emptied", &[(SCRIPT, FAULTS)])?;
    fs::remove_dir_all(repo.root.join("src"))?;
    let told = said(&repo, "verify", 0)?;
    assert!(!told.contains("had test files"), "{told}");
    said(&repo, "check", 0)?;
    fs::remove_file(repo.root.join("package.json"))?;
    let none = said(&repo, "verify", 0)?;
    assert!(none.contains("no JavaScript package"), "{none}");
    Ok(())
}

#[test]
fn a_project_whose_only_scripts_are_those_of_skills_has_no_javascript_package() -> Fine {
    let top = scratch::scratch("foreign-only")?;
    let mut repo = Repo {
        root: top.join("project"),
        records: top.join("records"),
        xdg: top.join("xdg"),
        base: String::new(),
    };
    fs::create_dir_all(&repo.root)?;
    git(&repo.root, &["init", "-q"])?;
    put(&repo, &[("package.json", "{\"private\": true}\n")])?;
    commit(&mut repo)?;
    let installed = ".claude/skills/one/a.ts";
    put(
        &repo,
        &[(installed, FAULTS), (".agents/skills/one/b.mjs", FAULTS)],
    )?;
    let told = said(&repo, "verify", 0)?;
    assert!(
        told.contains("no test ran, because the project has no JavaScript package"),
        "{told}"
    );
    let checked = said(&repo, "check", 0)?;
    let line = format!("{SKILLS}, 2 changed files, first .agents/skills/one/b.mjs");
    assert!(has(&checked, &line), "{checked}");
    assert!(repo.records(&["js-types"])?.is_empty());

    put(&repo, &[("own.ts", "export const own = 1;\n")])?;
    let own = said(&repo, "check", 1)?;
    assert!(own.contains("(js-types)"), "{own}");
    Ok(())
}

#[test]
fn a_project_that_becomes_workspaces_owes_no_package_for_a_file_of_a_skill() -> Fine {
    let repo = lone("foreign-workspaces", &[(SCRIPT, FAULTS)])?;
    let manifest = MANIFEST.replacen('{', "{\"workspaces\": [\"packages/*\"], ", 1);
    fs::create_dir_all(repo.root.join("packages/a"))?;
    git(&repo.root, &["mv", "src", "packages/a/src"])?;
    let lock = fs::read_to_string(repo.root.join("bun.lock"))?;
    let lock = lock
        .replace("\n    },\n  },\n  \"packages\": {", "\n    },\n    \"packages/a\": {\n      \"name\": \"a\",\n    },\n  },\n  \"packages\": {\n    \"a\": [\"a@workspace:packages/a\"],\n");
    put(
        &repo,
        &[
            ("package.json", &manifest),
            ("packages/a/package.json", "{\"name\": \"a\"}\n"),
            ("bun.lock", &lock),
        ],
    )?;
    repo.append(SCRIPT, MORE)?;
    let listed = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert!(listed.status.success(), "{}", text(&listed.stderr));

    put(&repo, &[("own.mjs", "export const own = 1;\n")])?;
    let orphan = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    let why = text(&orphan.stderr);
    assert!(why.contains("no package owns own.mjs"), "{why}");
    Ok(())
}

#[test]
fn setup_writes_no_file_of_a_skill() -> Fine {
    let own = "src/wide.ts";
    let ugly = "export const  wide=1\n";
    let older = ".hooks/notify.mjs";
    let mut repo = lone(
        "foreign-setup",
        &[
            (own, ugly),
            (SCRIPT, ugly),
            (".claude/skills/two/b.ts", ugly),
            (older, ugly),
            (".hooks/hard-eng.py", "size = 1\n"),
        ],
    )?;
    git(&repo.root, &["config", "user.name", "fixture"])?;
    git(
        &repo.root,
        &["config", "user.email", "fixture@example.invalid"],
    )?;
    git(&repo.root, &["switch", "-q", "-c", "prepare"])?;
    commit(&mut repo)?;
    ws::command::link_tree(
        &ws::command::bun_dir()?,
        &repo.xdg.join("hard-eng/tools/bun"),
    )?;
    let out = ws::program()?
        .args([
            "setup",
            "--records",
            hard_eng::git::path_text(&repo.records)?,
        ])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    let told = text(&out.stdout) + &text(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{told}");
    assert!(told.contains("1 file in one commit."), "{told}");
    assert_eq!(
        git(&repo.root, &["diff", "--name-only", &repo.base, "HEAD"])?,
        own
    );
    Ok(())
}

#[test]
fn whole_judges_no_file_of_a_skill_but_scans_it_and_names_them() -> Fine {
    let nested = "src/.claude/skills/two/b.ts";
    let secret = "export const key = \"PLANTED-key\";\n";
    let repo = lone(
        "foreign-whole",
        &[
            (SCRIPT, FAULTS),
            (nested, FAULTS),
            (".codex/skills/three/run.sh", "echo $1\n"),
            (".claude/skills/four/key.mjs", secret),
            (
                "src/.agents/skills/five/test_hidden.py",
                "def test_a():\n    pass\n",
            ),
        ],
    )?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let whole = || -> Result<(Option<i32>, String, Value), Box<dyn Error>> {
        let out = ws::program()?
            .args([
                "whole",
                "--records",
                hard_eng::git::path_text(&repo.records)?,
            ])
            .env("XDG_DATA_HOME", &repo.xdg)
            .current_dir(&repo.root)
            .output()?;
        let told = text(&out.stdout) + &text(&out.stderr);
        let folder = ws::single_entry(&repo.records.join("whole"))?.ok_or_else(|| told.clone())?;
        let report = serde_json::from_slice(&fs::read(folder.join("whole.json"))?)?;
        fs::remove_dir_all(&repo.records)?;
        Ok((out.status.code(), told, report))
    };
    let (code, told, report) = whole()?;
    assert_eq!(code, Some(1), "{told}");
    assert_eq!(
        report["findings"],
        serde_json::json!([".claude/skills/four/key.mjs:1 secrets test.planted"]),
        "{told}"
    );
    let line = "not judged: 5 files installed for agents and left to their tool: .agents/skills/one/scripts/a.mjs and others";
    assert!(has(&told, line), "{told}");
    for list in ["files_read_by_no_job", "files_read_only_by_the_secret_scan"] {
        let listed = report[list].to_string();
        assert!(!listed.contains("skills/"), "{list}: {told}");
    }
    assert_eq!(report["files_not_judged_in_full"], 5, "{told}");

    put(&repo, &[("src/copied.ts", FAULTS)])?;
    git(&repo.root, &["add", "-A"])?;
    let (_, told, _) = whole()?;
    for job in ["js-format", "js-types", "switch-offs-added", "own-rules"] {
        let is_told = |line: &str| line.starts_with("src/copied.ts") && line.contains(job);
        assert!(told.lines().any(is_told), "{job}: {told}");
    }
    Ok(())
}

#[test]
fn a_changed_file_of_a_skill_in_a_package_with_no_test_stops_no_run() -> Fine {
    let mut repo = ws::ready("foreign-no-test")?;
    let installed = "packages/app-two/.claude/skills/one/a.mjs";
    for test in ["words.test.ts", "counter.test.ts"] {
        fs::remove_file(repo.root.join("packages/app-two/src").join(test))?;
    }
    put(&repo, &[(installed, "export const one = 1;\n")])?;
    commit(&mut repo)?;
    repo.append(installed, "export const two = 2;\n")?;
    repo.append("packages/shared/src/money.ts", MORE)?;
    let checked = said(&repo, "check", 0)?;
    assert!(checked.contains(SKILLS), "{checked}");
    let verified = said(&repo, "verify", 0)?;
    assert!(verified.contains(SKILLS), "{verified}");
    Ok(())
}

#[test]
fn a_changed_file_of_a_skill_that_a_test_imports_gives_no_stored_pass() -> Fine {
    let repo = lone("foreign-store", &[(SCRIPT, "export const two = 2;\n")])?;
    let test = "import { expect, test } from \"bun:test\";\nimport { two } from \"../.agents/skills/one/scripts/a.mjs\";\n\ntest(\"two\", () => {\n  expect(two).toBe(2);\n});\n";
    put(&repo, &[("src/two.test.ts", test)])?;
    said(&repo, "verify", 0)?;
    put(&repo, &[(SCRIPT, "export const two = 3;\n")])?;
    let told = said(&repo, "verify", 1)?;
    assert!(told.contains("src/two.test.ts"), "{told}");
    Ok(())
}

#[test]
fn a_file_that_moves_out_of_a_skill_folder_has_no_old_findings() -> Fine {
    let script = "export async function load(url) {\n  const reply = await fetch(url);\n  if (!reply.ok) return null;\n  return reply.status;\n}\n";
    let installed = "docs/.codex/skills/one/a.mjs";
    let repo = lone("foreign-moved-out", &[(installed, script)])?;
    git(&repo.root, &["mv", installed, "src/load.mjs"])?;
    let told = said(&repo, "check", 1)?;
    assert!(told.contains("src/load.mjs:3 silent-drops"), "{told}");
    Ok(())
}
