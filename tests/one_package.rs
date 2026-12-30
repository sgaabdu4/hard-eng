//! A project with one package has no `workspaces` field: its root is the package.

mod faults;
mod scratch;
mod ws;

use hard_eng::graph::{self, ONE_PACKAGE, Pick};
use hard_eng::project::Project;
use hard_eng::record::Outcome;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use ws::{Repo, git, text};

type Tested = Result<(), Box<dyn Error>>;

const MANIFEST: &str =
    "{\"private\": true, \"type\": \"module\", \"devDependencies\": {\"@types/bun\": \"1.4.5\"}}\n";
const JOBS: [&str; 9] = [
    "js-format",
    "js-lint",
    "js-types",
    "switch-offs-added",
    "own-rules",
    "secrets",
    "js-test",
    "changed-lines-covered",
    "test-rules",
];

fn write(root: &Path, file: &str, content: &str) -> Tested {
    let path = root.join(file);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(fs::write(path, content)?)
}

/// The fixture with the files of its shared package at the root.
fn one(name: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ws::ready(name)?;
    let root = &repo.root;
    fs::rename(root.join("packages/shared/src"), root.join("src"))?;
    fs::remove_dir_all(root.join("packages"))?;
    fs::rename(root.join("tsconfig.base.json"), root.join("tsconfig.json"))?;
    write(root, "package.json", MANIFEST)?;
    let lock = fs::read_to_string(root.join("bun.lock"))?;
    let (before, rest) = lock
        .split_once("    \"packages/app-one\": {")
        .ok_or("lock")?;
    let (_, after) = rest.split_once("  \"packages\": {").ok_or("packages")?;
    let kept: String = after
        .split_inclusive('\n')
        .filter(|line| !line.contains("@fixture/"))
        .collect();
    let before = before.replace("      \"name\": \"ts-workspace-fixture\",\n", "");
    write(
        root,
        "bun.lock",
        &format!("{before}  }},\n  \"packages\": {{{kept}"),
    )?;
    commit(&mut repo)?;
    Ok(repo)
}

fn commit(repo: &mut Repo) -> Tested {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "one package"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn said(repo: &Repo, command: &str, code: i32) -> Result<String, Box<dyn Error>> {
    let out = repo.run(command)?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(code), "{command}: {said}");
    Ok(said)
}

const COVERED: &str = "\nexport function half(value: Cents): Cents {\n  return value / 2;\n}\n";

fn cover(repo: &Repo) -> Tested {
    repo.append("src/money.ts", COVERED)?;
    write(
        &repo.root,
        "src/half.test.ts",
        "import { expect, test } from \"bun:test\";\nimport { half } from \"./money\";\n\ntest(\"half of an amount\", () => {\n  expect(half(4)).toBe(2);\n});\n",
    )
}

#[test]
fn every_job_runs_on_a_project_whose_root_is_the_one_package() -> Tested {
    let repo = one("one-package")?;
    cover(&repo)?;
    assert!(said(&repo, "check", 0)?.contains("1 packages"));
    assert!(said(&repo, "verify", 0)?.contains("2 test files"));
    let records = repo.records(&JOBS)?;
    assert_eq!(records.len(), JOBS.len(), "{:?}", records.keys());
    for (job, record) in records {
        assert_eq!(record.result, Outcome::Success, "{job}");
    }
    Ok(())
}

/// `bun install` makes no folder for such a project, so there is nothing to wait for.
#[test]
fn a_package_with_no_dependency_needs_no_install_and_one_with_a_dependency_does() -> Tested {
    let mut repo = ws::repo("one-package-nothing-to-install", false)?;
    for old in ["packages", "tsconfig.base.json", "bun.lock"] {
        let old = repo.root.join(old);
        if old.is_dir() {
            fs::remove_dir_all(old)?;
        } else {
            fs::remove_file(old)?;
        }
    }
    let empty = "{\"private\": true, \"type\": \"module\", \"dependencies\": {}}\n";
    write(&repo.root, "package.json", empty)?;
    write(
        &repo.root,
        "src/one.js",
        "export const one = (n) => n + 1;\n",
    )?;
    write(
        &repo.root,
        "src/one.test.js",
        "import { expect, test } from \"bun:test\";\nimport { one } from \"./one.js\";\n\ntest(\"one more\", () => {\n  expect(one(1)).toBe(2);\n});\n",
    )?;
    commit(&mut repo)?;
    write(
        &repo.root,
        "src/one.js",
        "export const one = (n) => 1 + n;\n",
    )?;
    said(&repo, "check", 0)?;
    said(&repo, "verify", 0)?;
    for section in [
        "\"devDependencies\": {\"left\": \"1.0.0\"}",
        "\"peerDependencies\": {\"left\": \"1.0.0\"}",
        "\"dependencies\": [\"left\"]",
    ] {
        let manifest = format!("{{\"private\": true, \"type\": \"module\", {section}}}\n");
        write(&repo.root, "package.json", &manifest)?;
        let heard = said(&repo, "verify", 1)?;
        assert!(
            heard.contains("no packages are installed"),
            "{section}: {heard}"
        );
    }
    Ok(())
}

#[test]
fn a_faulty_project_file_is_refused_by_each_command_that_judges_a_change() -> Tested {
    let repo = one("one-package-project-file")?;
    cover(&repo)?;
    for (content, told) in [
        (
            "{\"schema_version\": 1, \"base\": \"main\"}",
            "unknown field",
        ),
        (
            "{\"schema_version\": 2}",
            "schema_version 2 is not supported",
        ),
        ("{", "EOF"),
        (
            "{\"schema_version\": 1, \"deploy_units\": [{\"name\": \"a\", \"path\": \"../a\"}]}",
            "needs a name and a path inside the project",
        ),
    ] {
        write(&repo.root, "hard-eng.json", content)?;
        let listed = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
        assert_eq!(listed.status.code(), Some(1), "{}", text(&listed.stdout));
        for command in ["check", "verify"] {
            let heard = said(&repo, command, 1)?;
            assert!(
                heard.contains("hard-eng.json is not valid: ")
                    && heard.contains(told)
                    && heard.contains("Next step: correct hard-eng.json"),
                "{command} {content}: {heard}"
            );
        }
    }
    write(&repo.root, "hard-eng.json", "{\"schema_version\": 1}\n")?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn each_job_refuses_its_planted_fault_in_the_one_package() -> Tested {
    let repo = one("one-package-faults")?;
    let clean = fs::read_to_string(repo.root.join("src/money.ts"))?;
    for (command, file, content, told) in [
        (
            "check",
            "src/money.ts",
            format!("{clean}\nexport const wrong: number = \"text\";\n"),
            "src/money.ts:19 TS2322",
        ),
        (
            "check",
            "tools/run.ts",
            "export const run = 1;\n".to_owned(),
            "tools/run.ts",
        ),
        (
            "check",
            "src/flags.ts",
            "export const size = 8;\nexport const seen = new Array(size).fill(false);\n".to_owned(),
            "src/flags.ts:2 hot-path-bool-array: a list of booleans",
        ),
        ("verify", "src/money.ts", format!("{clean}{COVERED}"), "src/money.ts:20"),
        (
            "verify",
            "src/new.test.ts",
            "import { expect, test } from \"bun:test\";\n\ntest(\"fails\", () => {\n  expect(1).toBe(2);\n});\n".to_owned(),
            "src/new.test.ts",
        ),
    ] {
        write(&repo.root, "tsconfig.json", &strict_tsconfig(&repo)?)?;
        write(&repo.root, file, &content)?;
        let heard = said(&repo, command, 1)?;
        assert!(heard.contains(told), "{command} {file}: {heard}");
        git(&repo.root, &["checkout", "-q", "--", "."])?;
        git(&repo.root, &["clean", "-q", "-f", "-d", "src", "tools"])?;
    }
    fs::remove_file(repo.root.join("tsconfig.json"))?;
    assert!(said(&repo, "check", 1)?.contains("this package has no tsconfig.json"));
    Ok(())
}

/// Compiles `src` only, so a source file in another folder is left out.
fn strict_tsconfig(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let all = fs::read_to_string(repo.root.join("tsconfig.json"))?;
    Ok(all.replacen('{', "{\n  \"include\": [\"src\"],", 1))
}

#[test]
fn a_root_with_no_source_file_is_no_package() -> Tested {
    let mut repo = one("one-package-tools-only")?;
    fs::remove_dir_all(repo.root.join("src"))?;
    write(&repo.root, "main.py", "print(1)\n")?;
    commit(&mut repo)?;
    write(&repo.root, "main.py", "print(2)\n")?;
    assert!(said(&repo, "check", 0)?.contains("0 packages"));
    assert!(said(&repo, "verify", 0)?.contains("no JavaScript package"));
    write(&repo.root, "tool.js", "export const tool = 1;\n")?;
    assert!(said(&repo, "check", 0)?.contains("1 packages"));
    commit(&mut repo)?;
    write(&repo.root, "tool.test.js", "export {};\n")?;
    commit(&mut repo)?;
    for file in ["tool.js", "tool.test.js"] {
        fs::remove_file(repo.root.join(file))?;
    }
    said(&repo, "check", 0)?;
    said(&repo, "verify", 0)?;

    let several = ws::ready("one-package-all-removed")?;
    to_one_package(&several.root, &one("one-package-all-removed-settings")?)?;
    faults::store_list(&several.xdg, faults::NONE_KNOWN, 0)?;
    fs::remove_dir_all(several.root.join("packages"))?;
    said(&several, "check", 0)?;
    said(&several, "verify", 0)?;

    let hidden = one("one-package-hidden-source")?;
    hidden.append("src/money.ts", "\nexport const wrong: number = \"text\";\n")?;
    write(&hidden.root, ".gitignore", "node_modules\nsrc\n")?;
    git(&hidden.root, &["rm", "-r", "-q", "--cached", "src"])?;
    assert!(said(&hidden, "check", 1)?.contains("src/money.ts:19 TS2322"));
    assert!(said(&hidden, "verify", 1)?.contains(LOST));
    Ok(())
}

#[test]
fn source_that_no_package_owns_after_a_change_to_workspaces_is_refused() -> Tested {
    let mut repo = one("one-package-to-workspaces")?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    write(&repo.root, "some.config.ts", "export default {};\n")?;
    commit(&mut repo)?;
    let manifest = MANIFEST.replacen('{', "{\"workspaces\": [\"packages/*\"], ", 1);
    write(&repo.root, "package.json", &manifest)?;
    write(&repo.root, "packages/a/package.json", "{\"name\": \"a\"}\n")?;
    let lock = fs::read_to_string(repo.root.join("bun.lock"))?
        .replacen(
            "  \"packages\": {\n",
            "  \"packages\": {\n    \"a\": [\"a@workspace:packages/a\"],\n\n",
            1,
        )
        .replacen(
            "    },\n  },\n",
            "    },\n    \"packages/a\": {\n      \"name\": \"a\",\n    },\n  },\n",
            1,
        );
    write(&repo.root, "bun.lock", &lock)?;
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.contains("no package owns src/clock.test.ts"),
        "{heard}"
    );
    write(&repo.root, "some.config.test.ts", "export {};\n")?;
    git(&repo.root, &["mv", "src", "packages/a/src"])?;
    let heard = said(&repo, "check", 1)?;
    assert!(heard.contains("owns some.config.test.ts"), "{heard}");
    fs::remove_file(repo.root.join("some.config.test.ts"))?;
    write(&repo.root, "tools/some.config.ts", "export default {};\n")?;
    let heard = said(&repo, "check", 1)?;
    assert!(heard.contains("owns tools/some.config.ts"), "{heard}");
    fs::remove_dir_all(repo.root.join("tools"))?;
    git(
        &repo.root,
        &["mv", "tsconfig.json", "packages/a/tsconfig.json"],
    )?;
    said(&repo, "check", 0)?;
    assert!(!repo_said(&repo, "verify")?.contains(LOST));
    Ok(())
}

const LOST: &str = "had test files at the base and has none now";

fn delete_tests(dir: &Path) -> Tested {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|end| end == "ts")
            && path
                .file_stem()
                .is_some_and(|name| Path::new(name).extension().is_some_and(|end| end == "test"))
        {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn to_one_package(root: &Path, one: &Repo) -> Tested {
    for file in ["package.json", "bun.lock", "tsconfig.json"] {
        fs::copy(one.root.join(file), root.join(file))?;
    }
    Ok(())
}

#[test]
fn tests_that_vanish_with_a_change_of_the_shape_are_a_finding() -> Tested {
    let one = one("one-package-lost")?;
    delete_tests(&one.root.join("src"))?;
    let heard = said(&one, "verify", 1)?;
    assert!(
        heard.contains(&format!("package.json this package {LOST}")),
        "{heard}"
    );
    git(&one.root, &["checkout", "-q", "--", "."])?;

    let several = ws::ready("one-package-lost-from-workspaces")?;
    to_one_package(&several.root, &one)?;
    let shared = several.root.join("packages/shared/src");
    delete_tests(&shared)?;
    let heard = said(&several, "verify", 1)?;
    assert!(
        heard.contains("packages/shared ") && heard.contains(LOST),
        "{heard}"
    );
    git(
        &several.root,
        &["checkout", "-q", "HEAD", "--", "packages/shared"],
    )?;
    let heard = repo_said(&several, "verify")?;
    assert!(!heard.contains(LOST), "{heard}");

    let mut first = ws::ready("one-package-lost-at-the-first-manifest")?;
    fs::remove_file(first.root.join("package.json"))?;
    commit(&mut first)?;
    to_one_package(&first.root, &one)?;
    for package in ["app-one", "app-two", "consumer", "shared"] {
        delete_tests(&first.root.join("packages").join(package).join("src"))?;
    }
    let heard = said(&first, "verify", 1)?;
    assert!(heard.contains(LOST), "{heard}");
    Ok(())
}

fn only_shared(lock: &str) -> String {
    let mut kept = String::new();
    let mut is_other = false;
    for line in lock.split_inclusive('\n') {
        is_other |= line.starts_with("    \"packages/") && !line.contains("packages/shared");
        let is_link = line.contains("@workspace:") && !line.contains("packages/shared");
        if !is_other && !is_link {
            kept.push_str(line);
        }
        is_other &= line != "    },\n";
    }
    kept
}

/// The fixture with its workspaces, over a base where the root was the one package.
fn to_workspaces(name: &str, base_manifest: Option<&str>) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ws::ready(name)?;
    let kept =
        ["package.json", "bun.lock"].map(|file| (file, fs::read_to_string(repo.root.join(file))));
    fs::remove_file(repo.root.join("bun.lock"))?;
    match base_manifest {
        Some(manifest) => write(&repo.root, "package.json", manifest)?,
        None => fs::remove_file(repo.root.join("package.json"))?,
    }
    commit(&mut repo)?;
    for (file, content) in kept {
        write(&repo.root, file, &content?)?;
    }
    Ok(repo)
}

#[test]
fn a_change_to_workspaces_judges_every_package() -> Tested {
    let repo = to_workspaces("one-package-widened", Some(MANIFEST))?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let refreshed = ws::program()?
        .args(["packages", "refresh", "--base", &repo.base])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    assert!(refreshed.status.success(), "{}", text(&refreshed.stderr));
    assert!(said(&repo, "check", 0)?.contains("4 packages"));
    assert!(said(&repo, "verify", 0)?.contains("4 packages"));
    repo.edit("tsconfig.base.json", |text| text.replace("[\"bun\"]", "[]"))?;
    said(&repo, "check", 1)?;
    Ok(())
}

#[test]
fn a_folder_that_loses_its_tests_in_a_change_to_workspaces_is_a_finding() -> Tested {
    for (name, manifest) in [("one", Some(MANIFEST)), ("none", None)] {
        let repo = to_workspaces(&format!("one-package-lost-folder-{name}"), manifest)?;
        assert!(!repo_said(&repo, "verify")?.contains(LOST), "{name}");
        delete_tests(&repo.root.join("packages/shared/src"))?;
        let heard = said(&repo, "verify", 1)?;
        assert_eq!(heard.matches(LOST).count(), 1, "{name}: {heard}");
        assert!(
            heard.contains("packages/shared this package"),
            "{name}: {heard}"
        );
    }
    let hidden = to_workspaces("one-package-hidden-folder", Some(MANIFEST))?;
    write(
        &hidden.root,
        ".gitignore",
        "node_modules\npackages/shared/src\n",
    )?;
    git(
        &hidden.root,
        &["rm", "-r", "-q", "--cached", "packages/shared/src"],
    )?;
    let heard = said(&hidden, "verify", 1)?;
    assert!(heard.contains("packages/shared this package"), "{heard}");

    let repo = one("one-package-lost-by-a-move")?;
    delete_tests(&repo.root.join("src"))?;
    let kept = to_workspaces("one-package-lost-by-a-move-kept", Some(MANIFEST))?;
    for file in ["package.json", "bun.lock"] {
        fs::copy(kept.root.join(file), repo.root.join(file))?;
    }
    write(
        &repo.root,
        "packages/shared/package.json",
        "{\"name\": \"@fixture/shared\"}\n",
    )?;
    fs::rename(repo.root.join("src"), repo.root.join("packages/shared/src"))?;
    write(
        &repo.root,
        "bun.lock",
        &only_shared(&fs::read_to_string(repo.root.join("bun.lock"))?),
    )?;
    let heard = said(&repo, "verify", 1)?;
    assert!(
        heard.contains(&format!("package.json this package {LOST}")),
        "{heard}"
    );
    Ok(())
}

fn repo_said(repo: &Repo, command: &str) -> Result<String, Box<dyn Error>> {
    let out = repo.run(command)?;
    Ok(format!("{}{}", text(&out.stdout), text(&out.stderr)))
}

#[test]
fn the_settings_that_a_root_tsconfig_refers_to_are_compiled() -> Tested {
    let repo = one("one-package-references")?;
    let settings = strict_tsconfig(&repo)?;
    write(&repo.root, "tsconfig.app.json", &settings)?;
    write(
        &repo.root,
        "tsconfig.json",
        "{\"files\": [], \"references\": [{\"path\": \"./tsconfig.app.json\"}]}\n",
    )?;
    said(&repo, "check", 0)?;
    write(
        &repo.root,
        "tsconfig.json",
        "{\"files\": [], \"references\": [{\"path\": \"./tsconfig.app.json\"}, {\"path\": \".\"}]}\n",
    )?;
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.contains("refers to the settings file itself"),
        "{heard}"
    );
    git(&repo.root, &["checkout", "-q", "--", "tsconfig.json"])?;
    repo.append("src/money.ts", "\nexport const wrong: number = \"text\";\n")?;
    assert!(said(&repo, "check", 1)?.contains("src/money.ts:19 TS2322"));
    Ok(())
}

#[test]
fn a_dependency_on_a_folder_of_the_project_is_part_of_the_one_package() -> Tested {
    let repo = one("one-package-folder-dependency")?;
    let manifest = MANIFEST.replacen(
        '{',
        "{\"dependencies\": {\"foo\": \"file:./libs/foo\"}, ",
        1,
    );
    write(&repo.root, "package.json", &manifest)?;
    let lock = fs::read_to_string(repo.root.join("bun.lock"))?
        .replacen(
            "    \"\": {\n",
            "    \"\": {\n      \"dependencies\": {\"foo\": \"file:./libs/foo\"},\n",
            1,
        )
        .replacen(
            "  \"packages\": {\n",
            "  \"packages\": {\n    \"foo\": [\"foo@file:libs/foo\", {}],\n",
            1,
        );
    for (folder, settled) in [("libs/foo", true), ("libs/gone", false)] {
        write(
            &repo.root,
            "package.json",
            &manifest.replace("libs/foo", folder),
        )?;
        fs::create_dir_all(repo.root.join("libs/foo"))?;
        write(&repo.root, "bun.lock", &lock.replace("libs/foo", folder))?;
        let packages = BTreeSet::from([ONE_PACKAGE.to_owned()]);
        let found = graph::with_dependencies(&repo.root, &packages);
        assert_eq!(found.is_ok(), settled, "{folder}: {found:?}");
    }
    Ok(())
}

#[test]
fn the_impact_of_a_change_in_the_one_package_is_told() -> Tested {
    let repo = one("one-package-impact")?;
    write(
        &repo.root,
        "hard-eng.json",
        "{\"schema_version\": 1, \"deploy_units\": [{\"name\": \"site\", \"path\": \".\"}]}\n",
    )?;
    let manifest = MANIFEST.replacen(
        '{',
        "{\"name\": \"site\", \"exports\": \"./src/money.ts\", ",
        1,
    );
    write(&repo.root, "package.json", &manifest)?;
    write(
        &repo.root,
        "src/own.test.ts",
        "import { toCents } from \"site\";\nexport { toCents };\n",
    )?;
    let mut repo = repo;
    commit(&mut repo)?;
    repo.append("src/money.ts", COVERED)?;
    let out = ws::hard_eng(&repo.root, &["impact", "--base", &repo.base])?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let told: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(told["all"], false, "{told}");
    assert_eq!(told["units"], serde_json::json!(["site"]));
    let reached = serde_json::json!(["src/money.test.ts", "src/own.test.ts"]);
    assert_eq!(told["file_level"]["tests"], reached, "{told}");
    Ok(())
}

#[test]
fn a_change_anywhere_picks_the_one_package_and_its_deploy_unit() -> Tested {
    let repo = one("one-package-pick")?;
    let changed = ["README.md".to_owned(), "functions/a/b.ts".to_owned()];
    let picked = graph::pick(&repo.root, &repo.root, &changed);
    assert!(matches!(picked, Pick::Some { .. }), "{picked:?}");
    assert_eq!(picked.packages(), BTreeSet::from([ONE_PACKAGE]));
    let project = Project::from_json(
        "{\"schema_version\": 1, \"deploy_units\": [{\"name\": \"site\", \"path\": \".\"}, {\"name\": \"jobs\", \"path\": \"functions\"}]}",
    )?;
    let units = |changed: &str, known: &[&str]| -> Vec<&str> {
        let entries = BTreeSet::from([changed.to_owned()]);
        let removed = BTreeSet::new();
        let known = known.iter().map(|dir| (*dir).to_owned()).collect();
        let units = project.units_for(&Pick::Some { entries, removed }, &known);
        units.iter().map(|unit| unit.name.as_str()).collect()
    };
    assert_eq!(units(ONE_PACKAGE, &[ONE_PACKAGE]), ["site", "jobs"]);
    assert_eq!(units("a", &["a", "functions"]), ["site"]);
    assert_eq!(units("a", &["a"]), ["site", "jobs"]);
    for outside in ["", "./a", "a/.", "..", "/"] {
        let text = format!(
            "{{\"schema_version\": 1, \"deploy_units\": [{{\"name\": \"a\", \"path\": \"{outside}\"}}]}}"
        );
        assert!(Project::from_json(&text).is_err(), "{outside}");
    }
    Ok(())
}

#[test]
fn a_test_setting_that_hides_a_result_does_not_reach_the_test_start() -> Tested {
    let repo = one("one-package-settings")?;
    write(
        &repo.root,
        "setup.ts",
        "Reflect.set(globalThis, \"ready\", 5);\nexport {};\n",
    )?;
    cover(&repo)?;
    let hiding = "[test]\nroot = \"none\"\npreload = [\"./setup.ts\"]\nsmol = true\ncoverage = false\ncoverageThreshold = 1.0\ncoverageDir = \"cover\"\ncoverageReporter = [\"text\"]\ncoverageSkipTestFiles = true\ncoverageIgnoreSourcemaps = true\ncoveragePathIgnorePatterns = [\"**/money.ts\"]\npathIgnorePatterns = [\"**/*.test.ts\"]\nretry = 5\nonlyFailures = true\n\n[test.reporter]\njunit = \"own.xml\"\n";
    write(&repo.root, "bunfig.toml", hiding)?;
    write(
        &repo.root,
        "src/ready.test.ts",
        "import { expect, test } from \"bun:test\";\n\ntest(\"the preload ran\", () => {\n  expect(Reflect.get(globalThis, \"ready\")).toBe(5);\n});\n",
    )?;
    assert!(said(&repo, "verify", 0)?.contains("6 test files"));
    for file in ["cover", "own.xml"] {
        assert!(!repo.root.join(file).exists(), "{file}");
    }
    write(
        &repo.root,
        "src/flaky.test.ts",
        "import { expect, test } from \"bun:test\";\n\nlet runs = 0;\ntest(\"passes only when it runs again\", () => {\n  runs += 1;\n  expect(runs).toBe(2);\n});\n",
    )?;
    fs::remove_file(repo.root.join("src/half.test.ts"))?;
    let heard = said(&repo, "verify", 1)?;
    for told in [
        "src/flaky.test.ts:4 failed test: passes only when it runs again: ",
        "src/money.ts:20 no test reaches this line",
    ] {
        assert!(heard.contains(told), "{told}: {heard}");
    }
    Ok(())
}

#[test]
fn a_test_that_passes_only_when_it_runs_again_is_no_clean_pass() -> Tested {
    let mut repo = one("one-package-flaky")?;
    let flaky = "import { expect, test } from \"bun:test\";\nimport { toCents } from \"./money\";\n\nlet runs = 0;\ntest(\n  \"passes when it runs again\",\n  () => {\n    runs += 1;\n    expect([toCents(1), runs]).toEqual([100, 2]);\n  },\n  { retry: 1 },\n);\n";
    write(&repo.root, "src/flaky.test.ts", flaky)?;
    commit(&mut repo)?;
    cover(&repo)?;
    let line = "flaky: src/flaky.test.ts:6 passes when it runs again failed first and passed only when it ran again, so this result is not stored. Next step: repair what makes it fail.";
    let verify = || -> Result<(Option<i32>, String), Box<dyn Error>> {
        let out = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
        let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
        Ok((out.status.code(), said))
    };
    for _ in 0..2 {
        let (code, heard) = verify()?;
        assert_eq!(code, Some(0), "{heard}");
        assert!(heard.contains(line), "{heard}");
        assert!(heard.contains("result store: miss, not stored"), "{heard}");
    }
    // A file that only moved is not edited.
    let (old, new) = ("src/flaky.test.ts", "src/moved.test.ts");
    fs::rename(repo.root.join(old), repo.root.join(new))?;
    let (code, heard) = verify()?;
    assert_eq!(code, Some(0), "{heard}");
    assert!(heard.contains(&line.replace(old, new)), "{heard}");
    fs::rename(repo.root.join(new), repo.root.join(old))?;
    repo.append(
        "src/flaky.test.ts",
        "\ntest(\"nothing\", () => {\n  expect(toCents(0)).toBe(0);\n});\n",
    )?;
    let (code, heard) = verify()?;
    assert_eq!(code, Some(1), "{heard}");
    let failed = "src/flaky.test.ts:6 failed test: passes when it runs again: it failed first and passed only when it ran again";
    assert!(heard.contains(failed), "{heard}");
    repo.edit("src/flaky.test.ts", |text| {
        text.replace("[100, 2]", "[100, 1]")
    })?;
    let (code, heard) = verify()?;
    assert_eq!(code, Some(0), "{heard}");
    assert!(heard.contains(", stored, key "), "{heard}");
    assert!(!heard.contains("flaky:"), "{heard}");
    Ok(())
}

#[test]
fn a_test_setting_that_can_change_a_result_is_refused_by_name() -> Tested {
    let repo = one("one-package-refused-settings")?;
    for (key, value) in [
        ("globals", "\"vitest\""),
        ("reactCompiler", "true"),
        ("rerunEach", "2"),
        ("timeout", "1"),
        ("unknown", "1"),
    ] {
        write(
            &repo.root,
            "bunfig.toml",
            &format!("[test]\nretry = 1\n{key} = {value}\n"),
        )?;
        for command in ["check", "verify"] {
            let heard = said(&repo, command, 1)?;
            assert!(heard.contains(&format!("holds the key {key} ")), "{heard}");
        }
    }
    Ok(())
}

#[test]
fn a_tool_setting_at_the_root_owes_no_test_and_no_place_in_the_compile() -> Tested {
    let repo = one("one-package-tool-setting")?;
    let body = "export default function rules(): string[] {\n  return [\"redirects\"];\n}\n";
    let only = |text: String| text.replacen('{', "{\n  \"include\": [\"src\"],", 1);
    repo.edit("tsconfig.json", only)?;
    write(&repo.root, "next.config.ts", body)?;
    for command in ["check", "verify"] {
        said(&repo, command, 0)?;
    }
    write(&repo.root, "price.config.ts", body)?;
    let heard = said(&repo, "check", 1)?;
    let left_out = "price.config.ts this source file is not in the compiled set";
    assert!(heard.contains(left_out), "{heard}");
    let heard = said(&repo, "verify", 1)?;
    assert!(heard.contains("price.config.ts:1 no test loads"), "{heard}");
    assert!(!heard.contains("next.config.ts"), "{heard}");
    Ok(())
}
