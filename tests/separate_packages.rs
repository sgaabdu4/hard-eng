//! A folder with its own package.json and bun.lock, listed in `packages` of hard-eng.json.

mod scratch;
mod ws;

use hard_eng::graph::{self, ONE_PACKAGE};
use hard_eng::record::Outcome;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use ws::{Repo, git, text};

type Tested = Result<(), Box<dyn Error>>;

const LISTED: &str = "{\"schema_version\": 1, \"packages\": [\"web\"]}\n";
const UNLISTED: &str = "{\"schema_version\": 1}\n";
const WEB_ONLY: &str = "export const first = (items: string[]): string => items[0];\n";
const JOBS: [&str; 5] = [
    "js-format",
    "js-lint",
    "js-types",
    "js-test",
    "changed-lines-covered",
];

fn write(root: &Path, file: &str, content: &str) -> Tested {
    let path = root.join(file);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(fs::write(path, content)?)
}

fn manifest(name: &str, more: &str) -> String {
    format!(
        "{{\"name\": \"{name}\", \"private\": true, \"type\": \"module\", {more}\"devDependencies\": {{\"@types/bun\": \"1.4.5\"}}}}\n"
    )
}

/// A lock of one package, with the registry entries of the fixture's lock.
fn lock(name: &str, dependency: Option<(&str, &str)>) -> Result<String, Box<dyn Error>> {
    let held = fs::read_to_string(Path::new(ws::FIXTURE).join("bun.lock"))?;
    let (_, packages) = held.split_once("  \"packages\": {").ok_or("packages")?;
    let mut kept: String = packages
        .split_inclusive('\n')
        .filter(|line| !line.contains("@fixture/"))
        .collect();
    let mut stated = String::new();
    if let Some((one, spec)) = dependency {
        stated = format!("      \"dependencies\": {{\n        \"{one}\": \"{spec}\",\n      }},\n");
        let entry = format!("    \"{one}\": [\"{one}@{spec}\", {{}}],\n\n    \"undici-types\":");
        kept = kept.replacen("    \"undici-types\":", &entry, 1);
    }
    Ok(format!(
        "{{\n  \"lockfileVersion\": 2,\n  \"configVersion\": 1,\n  \"workspaces\": {{\n    \"\": {{\n      \"name\": \"{name}\",\n{stated}      \"devDependencies\": {{\n        \"@types/bun\": \"1.4.5\",\n      }},\n    }},\n  }},\n  \"packages\": {{{kept}"
    ))
}

fn tsconfig(indexed: bool, include: &str) -> String {
    format!(
        "{{\"compilerOptions\": {{\"target\": \"ES2022\", \"module\": \"ESNext\", \"moduleResolution\": \"bundler\", \"lib\": [\"ES2023\"], \"types\": [\"bun\"], \"noEmit\": true, \"skipLibCheck\": true, \"strict\": true, \"checkJs\": true, \"noUncheckedIndexedAccess\": {indexed}}}, \"include\": [{include}]}}\n"
    )
}

const DOUBLE: &str = "export function double(value: number): number {\n  return value * 2;\n}\n";
const DOUBLE_TEST: &str = "import { expect, test } from \"bun:test\";\nimport { double } from \"./money\";\n\ntest(\"twice an amount\", () => {\n  expect(double(4)).toBe(8);\n});\n";
const TITLE: &str = "export function title(name: string): string {\n  return `${name}!`;\n}\n";
const TITLE_TEST: &str = "import { expect, test } from \"bun:test\";\nimport { title } from \"./title\";\n\ntest(\"a title ends with the mark of the preload\", () => {\n  expect(title(\"a\")).toBe(`a${String(Reflect.get(globalThis, \"mark\"))}`);\n});\n";

/// The root and `web`, each with its own lock and installed packages. Only `web` checks indexed reads and has a preload.
fn project(name: &str, settings: &str, extra: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ws::ready(name)?;
    let root = repo.root.clone();
    fs::remove_dir_all(root.join("packages"))?;
    fs::remove_file(root.join("tsconfig.base.json"))?;
    for (file, content) in [
        ("hard-eng.json", settings.to_owned()),
        ("package.json", manifest("site", "")),
        ("bun.lock", lock("site", None)?),
        ("tsconfig.json", tsconfig(false, "\"src\"")),
        ("src/money.ts", DOUBLE.to_owned()),
        ("src/money.test.ts", DOUBLE_TEST.to_owned()),
        ("web/package.json", manifest("web", "")),
        ("web/bun.lock", lock("web", None)?),
        ("web/tsconfig.json", tsconfig(true, "\"src\", \"setup.ts\"")),
        (
            "web/bunfig.toml",
            "[test]\npreload = [\"./setup.ts\"]\n".to_owned(),
        ),
        (
            "web/setup.ts",
            "Reflect.set(globalThis, \"mark\", \"!\");\nexport {};\n".to_owned(),
        ),
        ("web/src/title.ts", TITLE.to_owned()),
        ("web/src/title.test.ts", TITLE_TEST.to_owned()),
    ] {
        write(&root, file, &content)?;
    }
    for (file, content) in extra {
        write(&root, file, content)?;
    }
    ws::copy_tree(
        &root.join("node_modules"),
        &root.join("web/node_modules"),
        true,
    )?;
    commit(&mut repo)?;
    Ok(repo)
}

fn commit(repo: &mut Repo) -> Tested {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "--allow-empty", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn said(repo: &Repo, command: &str, code: i32) -> Result<String, Box<dyn Error>> {
    let out = repo.run(command)?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(code), "{command}: {said}");
    Ok(said)
}

fn change_both(repo: &Repo) -> Tested {
    repo.edit("src/money.ts", |text| {
        text.replace("value * 2", "value + value")
    })?;
    repo.edit("web/src/title.ts", |text| {
        text.replace("`${name}!`", "name.concat(\"!\")")
    })
}

#[test]
fn each_job_runs_in_a_listed_folder_with_its_own_settings() -> Tested {
    let repo = project("separate-jobs", LISTED, &[])?;
    change_both(&repo)?;
    let checked = said(&repo, "check", 0)?;
    assert!(checked.contains("2 packages"), "{checked}");
    let verified = said(&repo, "verify", 0)?;
    assert!(verified.contains("2 test files"), "{verified}");
    assert!(!verified.contains("web/bunfig.toml"), "{verified}");
    let records = repo.records(&JOBS)?;
    assert_eq!(records.len(), JOBS.len(), "{:?}", records.keys());
    for (job, record) in records {
        assert_eq!(record.result, Outcome::Success, "{job}");
    }
    repo.append("web/src/title.ts", WEB_ONLY)?;
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.contains("web/src/title.ts") && heard.contains("TS2322"),
        "{heard}"
    );
    Ok(())
}

#[test]
fn a_folder_that_is_not_listed_runs_without_its_preload() -> Tested {
    let repo = project("separate-unlisted", UNLISTED, &[])?;
    change_both(&repo)?;
    let heard = said(&repo, "verify", 1)?;
    assert!(heard.contains("web/src/title.test.ts"), "{heard}");
    Ok(())
}

#[test]
fn a_listed_folder_without_a_bunfig_of_its_own_still_starts_in_its_folder() -> Tested {
    let repo = project(
        "separate-no-bunfig",
        LISTED,
        &[(
            "web/src/title.test.ts",
            "import { expect, test } from \"bun:test\";\nimport { title } from \"./title\";\n\ntest(\"the start is in web\", () => {\n  expect(process.cwd().endsWith(\"/web\")).toBe(true);\n  expect(title(\"a\")).toBe(\"a!\");\n});\n",
        )],
    )?;
    let mut repo = repo;
    git(&repo.root, &["rm", "-q", "web/bunfig.toml", "web/setup.ts"])?;
    commit(&mut repo)?;
    change_both(&repo)?;
    let verified = said(&repo, "verify", 0)?;
    assert!(verified.contains("2 test files"), "{verified}");
    Ok(())
}

#[test]
fn a_change_that_only_lists_the_folder_judges_it() -> Tested {
    let repo = project(
        "separate-newly-listed",
        UNLISTED,
        &[("web/src/size.ts", WEB_ONLY)],
    )?;
    write(&repo.root, "hard-eng.json", LISTED)?;
    let heard = said(&repo, "check", 0)?;
    assert!(
        heard.contains("2 packages") && heard.contains("web/src/size.ts:1 TS2322"),
        "{heard}"
    );
    let changed = ["hard-eng.json".to_owned()];
    let base = project("separate-newly-listed-base", UNLISTED, &[])?;
    let same = project("separate-newly-listed-same", LISTED, &[])?;
    let picked = graph::pick(&base.root, &same.root, &changed);
    assert!(picked.is_all(), "{picked:?}");
    assert_eq!(picked.packages(), BTreeSet::from([ONE_PACKAGE, "web"]));
    let picked = graph::pick(&same.root, &same.root, &changed);
    assert!(!picked.is_all(), "{picked:?}");
    assert_eq!(picked.packages(), BTreeSet::from([ONE_PACKAGE]));
    Ok(())
}

#[test]
fn a_listed_folder_is_a_package_beside_the_root() -> Tested {
    let repo = project("separate-owner", LISTED, &[])?;
    let found = BTreeSet::from([ONE_PACKAGE.to_owned(), "web".to_owned()]);
    assert_eq!(graph::packages(&repo.root), found);
    for (file, owner) in [("web/src/title.ts", "web"), ("src/money.ts", ONE_PACKAGE)] {
        let picked = graph::pick(&repo.root, &repo.root, &[file.to_owned()]);
        assert!(!picked.is_all(), "{picked:?}");
        assert_eq!(picked.packages(), BTreeSet::from([owner]), "{file}");
    }
    write(&repo.root, "hard-eng.json", UNLISTED)?;
    assert_eq!(graph::packages(&repo.root), BTreeSet::from([String::new()]));
    Ok(())
}

#[test]
fn a_path_dependency_on_a_listed_folder_reaches_it_and_a_shared_name_does_not_widen() -> Tested {
    let repo = project("separate-links", LISTED, &[])?;
    write(&repo.root, "web/package.json", &manifest("site", ""))?;
    write(&repo.root, "web/bun.lock", &lock("site", None)?)?;
    let changed = ["web/src/title.ts".to_owned()];
    let picked = graph::pick(&repo.root, &repo.root, &changed);
    assert!(!picked.is_all(), "{picked:?}");
    assert_eq!(picked.packages(), BTreeSet::from(["web"]));
    let needs = manifest("site", "\"dependencies\": {\"web\": \"file:web\"}, ");
    write(&repo.root, "package.json", &needs)?;
    write(
        &repo.root,
        "bun.lock",
        &lock("site", Some(("web", "file:web")))?,
    )?;
    let picked = graph::pick(&repo.root, &repo.root, &changed);
    assert!(!picked.is_all(), "{picked:?}");
    assert_eq!(picked.packages(), BTreeSet::from([ONE_PACKAGE, "web"]));
    Ok(())
}

#[test]
fn each_listed_lock_answers_for_its_own_manifest() -> Tested {
    let repo = project("separate-old-lock", LISTED, &[])?;
    let wanted = BTreeSet::from(["web".to_owned()]);
    assert_eq!(
        graph::with_dependencies(&repo.root, &wanted),
        Ok(wanted.clone())
    );
    for (broken, told) in [
        (
            lock("web", Some(("left", "1.0.0")))?,
            "bun.lock does not match",
        ),
        ("{".to_owned(), "bun.lock does not match"),
    ] {
        write(&repo.root, "web/bun.lock", &broken)?;
        let found = graph::with_dependencies(&repo.root, &wanted);
        assert!(found.is_err(), "{broken}: {found:?}");
        assert!(format!("{found:?}").contains("web"), "{found:?}");
        assert!(graph::packages(&repo.root).contains("web"));
        for command in ["check", "verify"] {
            let heard = said(&repo, command, 1)?;
            assert!(
                heard.contains(told) && heard.contains("run bun install in web"),
                "{command}: {heard}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_listing_that_the_program_cannot_judge_is_refused() -> Tested {
    let repo = project("separate-refusals", LISTED, &[])?;
    said(&repo, "check", 0)?;
    for name in [
        "",
        ".",
        "../web",
        "/web",
        "web/",
        "./web",
        "a//b",
        "a/../b",
        "node_modules",
        "web/*",
        "web\\\\x",
    ] {
        let settings = format!("{{\"schema_version\": 1, \"packages\": [\"{name}\"]}}");
        write(&repo.root, "hard-eng.json", &settings)?;
        let heard = said(&repo, "check", 1)?;
        assert!(heard.contains("packages holds"), "{name}: {heard}");
    }
    for names in ["\"web\", \"web\"", "\"web\", \"web/inner\""] {
        let settings = format!("{{\"schema_version\": 1, \"packages\": [{names}]}}");
        write(&repo.root, "hard-eng.json", &settings)?;
        let heard = said(&repo, "check", 1)?;
        assert!(heard.contains("packages holds"), "{names}: {heard}");
    }
    write(&repo.root, "hard-eng.json", LISTED)?;
    for file in ["web/bun.lock", "web/package.json"] {
        let held = fs::read_to_string(repo.root.join(file))?;
        fs::remove_file(repo.root.join(file))?;
        let heard = said(&repo, "check", 1)?;
        assert!(
            heard.contains(&format!("{file} is not a file of the project")),
            "{heard}"
        );
        write(&repo.root, file, &held)?;
    }
    write(&repo.root, ".gitignore", "node_modules\nweb/bun.lock\n")?;
    git(&repo.root, &["rm", "-q", "--cached", "web/bun.lock"])?;
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.contains("web/bun.lock is not a file of the project"),
        "{heard}"
    );
    git(&repo.root, &["reset", "-q", "--hard"])?;
    let workspaces = manifest("site", "\"workspaces\": [\"libs/*\"], ");
    write(&repo.root, "package.json", &workspaces)?;
    let heard = said(&repo, "check", 1)?;
    assert!(heard.contains("use one of the two"), "{heard}");
    fs::remove_file(repo.root.join("package.json"))?;
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.contains("no package.json at the project root"),
        "{heard}"
    );
    Ok(())
}

#[test]
fn a_copy_of_a_commit_installs_each_listed_folder() -> Tested {
    let needs = manifest(
        "web",
        "\"dependencies\": {\"tiny\": \"file:../vendor/tiny\"}, ",
    );
    let locked = lock("web", Some(("tiny", "file:../vendor/tiny")))?;
    let repo = project(
        "separate-copy",
        LISTED,
        &[
            ("web/package.json", &needs),
            ("web/bun.lock", &locked),
            (
                "vendor/tiny/package.json",
                "{\"name\": \"tiny\", \"version\": \"1.0.0\", \"main\": \"value.json\"}\n",
            ),
            ("vendor/tiny/value.json", "{\"mark\": \"!\"}\n"),
            (
                "web/src/title.test.ts",
                "import { expect, test } from \"bun:test\";\nimport { title } from \"./title\";\n\ntest(\"a title ends with the mark of a package of web\", () => {\n  expect(title(\"a\")).toBe(`a${require(\"tiny\").mark}`);\n});\n",
            ),
        ],
    )?;
    write(
        &repo.root,
        "web/node_modules/tiny/value.json",
        "{\"mark\": \"!\"}\n",
    )?;
    write(
        &repo.root,
        "web/node_modules/tiny/package.json",
        "{\"name\": \"tiny\", \"version\": \"1.0.0\", \"main\": \"value.json\"}\n",
    )?;
    repo.edit("web/src/title.ts", |text| {
        text.replace("`${name}!`", "name.concat(\"!\")")
    })?;
    ws::link_verify_tools(&repo.xdg)?;
    let out = ws::program()?
        .args(["faults", "--base", &repo.base])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    let printed = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(0), "{printed}");
    assert!(
        printed.contains(" killed, 0 survived, 0 not judged") && !printed.contains(" 0 planted"),
        "{printed}"
    );
    Ok(())
}
