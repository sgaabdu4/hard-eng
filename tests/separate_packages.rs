//! A folder with its own package.json and bun.lock, listed in `packages` of hard-eng.json.

mod faults;
mod scratch;
mod ws;

use hard_eng::graph::{self, ONE_PACKAGE};
use hard_eng::record::Outcome;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Stdio;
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

/// `faults` runs the tests of `web`, which need a package of `web`, in a copy of the commit.
fn faults_of_a_web_package(name: &str, settings: &str) -> Result<String, Box<dyn Error>> {
    let needs = manifest(
        "web",
        "\"dependencies\": {\"tiny\": \"file:../vendor/tiny\"}, ",
    );
    let locked = lock("web", Some(("tiny", "file:../vendor/tiny")))?;
    let repo = project(
        name,
        settings,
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
    Ok(printed)
}

#[test]
fn a_copy_of_a_commit_installs_each_listed_folder() -> Tested {
    let printed = faults_of_a_web_package("separate-copy", LISTED)?;
    assert!(
        printed.contains(" killed, 0 survived, 0 not judged") && !printed.contains(" 0 planted"),
        "{printed}"
    );
    let printed = faults_of_a_web_package("separate-copy-root-only", UNLISTED)?;
    assert!(
        printed.contains("the tests do not pass without a fault"),
        "{printed}"
    );
    Ok(())
}

#[test]
fn a_listed_folder_that_is_not_installed_is_refused_before_any_job() -> Tested {
    let repo = project("separate-uninstalled", LISTED, &[])?;
    change_both(&repo)?;
    fs::remove_dir_all(repo.root.join("web/node_modules"))?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains("no packages are installed in web")
                && heard.contains("run bun install in web"),
            "{command}: {heard}"
        );
    }
    assert!(!repo.records.exists(), "a job ran");
    let bare = "{\"name\": \"web\", \"private\": true, \"type\": \"module\"}\n";
    let mut repo = project(
        "separate-nothing-to-install",
        LISTED,
        &[
            ("web/package.json", bare),
            (
                "web/bun.lock",
                "{\"lockfileVersion\": 1, \"workspaces\": {\"\": {\"name\": \"web\"}}, \"packages\": {}}\n",
            ),
            ("web/tsconfig.json", "{\"files\": []}\n"),
        ],
    )?;
    fs::remove_dir_all(repo.root.join("web/node_modules"))?;
    fs::remove_dir_all(repo.root.join("web/src"))?;
    commit(&mut repo)?;
    repo.edit("src/money.ts", |text| {
        text.replace("value * 2", "value + value")
    })?;
    said(&repo, "verify", 0)?;
    Ok(())
}

#[test]
fn a_listed_folder_with_workspaces_of_its_own_is_refused() -> Tested {
    let repo = project("separate-own-workspaces", LISTED, &[])?;
    said(&repo, "check", 0)?;
    let nested = manifest("web", "\"workspaces\": [\"libs/*\"], ");
    write(&repo.root, "web/package.json", &nested)?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains("web/package.json has workspaces") && !heard.contains("does not match"),
            "{command}: {heard}"
        );
    }
    Ok(())
}

#[test]
fn dead_code_reads_a_listed_folder_with_its_own_manifest() -> Tested {
    let repo = project("separate-dead-code", LISTED, &[])?;
    let needs = manifest("web", "\"dependencies\": {\"left\": \"1.0.0\"}, ");
    write(&repo.root, "web/package.json", &needs)?;
    let locked = lock("web", Some(("left", "1.0.0")))?.replace(
        "[\"left@1.0.0\", {}]",
        "[\"left@1.0.0\", \"\", {}, \"sha512-left\"]",
    );
    write(&repo.root, "web/bun.lock", &locked)?;
    let installed = "web/node_modules/left";
    write(
        &repo.root,
        &format!("{installed}/package.json"),
        "{\"name\": \"left\", \"version\": \"1.0.0\", \"main\": \"index.js\", \"types\": \"index.d.ts\"}\n",
    )?;
    write(
        &repo.root,
        &format!("{installed}/index.js"),
        "export const pad = (text) => text;\n",
    )?;
    write(
        &repo.root,
        &format!("{installed}/index.d.ts"),
        "export declare const pad: (text: string) => string;\n",
    )?;
    repo.edit("web/src/title.ts", |text| {
        format!(
            "import {{ pad }} from \"left\";\n\n{}\nexport const spare = 1;\n",
            text.replace("`${name}!`", "pad(`${name}!`)")
        )
    })?;
    ws::link_verify_tools(&repo.xdg)?;
    let folder = repo.records.with_file_name("scanners");
    fs::create_dir_all(&folder)?;
    for name in ["bun", "kingfisher", "osv-scanner"] {
        symlink(
            Path::new(ws::command::SCANNERS.1).join(name),
            folder.join(name),
        )?;
    }
    let real = format!("hard-eng/tools/fallow/{}/fallow", hard_eng::fallow::VERSION);
    symlink(repo.xdg.join(real), folder.join("fallow"))?;
    let tools = [(ws::command::SCANNERS.0, hard_eng::git::path_text(&folder)?)];
    let out = repo.run_with_env("check", &tools)?;
    let heard = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(
        heard.contains("web/src/title.ts:7 fallow/unused-export: Export 'spare'"),
        "{heard}"
    );
    assert!(!heard.contains("'left'"), "{heard}");
    let records = repo.records(&["dead-code"])?;
    let record = records.get("dead-code").ok_or(heard.clone())?;
    assert_eq!(record.result, Outcome::Failure, "{heard}");
    Ok(())
}

/// A turn end reads only the locks that the change touches, so the count tells which one it read:
/// the root lock holds 6 packages and that of `web` holds 5.
fn packages_read_at_a_turn_end(name: &str, settings: &str) -> Result<u64, Box<dyn Error>> {
    let with = |name: &str, extra: &[&str]| -> Result<String, Box<dyn Error>> {
        let entry = |one: &&str| {
            format!("    \"{one}\": [\"{one}@1.0.0\", \"\", {{}}, \"sha512-{one}\"],\n\n")
        };
        let entries: String = extra.iter().map(entry).collect();
        let next = "    \"undici-types\":";
        Ok(lock(name, None)?.replacen(next, &(entries + next), 1))
    };
    let (root, web) = (with("site", &["one", "two"])?, with("web", &["three"])?);
    let block = hard_eng::install::marked_block();
    let repo = project(
        name,
        settings,
        &[
            ("bun.lock", &root),
            ("web/bun.lock", &web),
            ("AGENTS.md", &block),
        ],
    )?;
    git(
        &repo.root,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    )?;
    let head = "refs/remotes/origin/HEAD";
    git(
        &repo.root,
        &["symbolic-ref", head, "refs/remotes/origin/main"],
    )?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let scanner = Path::new(ws::command::SCANNERS.1).join("kingfisher");
    let rules = hard_eng::secrets::rules_folder(&repo.xdg.join("hard-eng"), &scanner);
    write(&rules, "rules.vscdb", "")?;
    repo.edit("web/package.json", |text| {
        text.replacen('{', "{\"description\": \"the site\", ", 1)
    })?;
    let input = serde_json::json!({
        "session_id": "one",
        "transcript_path": "/transcripts/one.jsonl",
        "cwd": repo.root,
        "permission_mode": "default",
        "hook_event_name": "Stop",
        "stop_hook_active": false,
        "last_assistant_message": "Done.",
        "background_tasks": [],
        "session_crons": [],
    });
    let mut child = ws::program()?
        .arg("hook")
        .current_dir(&repo.root)
        .env("XDG_DATA_HOME", &repo.xdg)
        .env("CLAUDE_PROJECT_DIR", &repo.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("stdin")?
        .write_all(input.to_string().as_bytes())?;
    let out = child.wait_with_output()?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    let records = ws::single_entry(&repo.xdg.join("hard-eng/records"))?.ok_or(said.clone())?;
    let record = fs::read_to_string(records.join("packages.json"))?;
    let record: serde_json::Value = serde_json::from_str(&record)?;
    let report = record["evidence"]["path"].as_str().ok_or(said.clone())?;
    let report: serde_json::Value = serde_json::from_slice(&fs::read(report)?)?;
    Ok(report["packages"].as_u64().ok_or(said)?)
}

#[test]
fn a_changed_manifest_of_a_listed_folder_judges_the_lock_of_that_folder() -> Tested {
    assert_eq!(
        packages_read_at_a_turn_end("separate-packages-job", LISTED)?,
        5
    );
    assert_eq!(
        packages_read_at_a_turn_end("separate-packages-job-unlisted", UNLISTED)?,
        6
    );
    Ok(())
}

#[test]
fn an_override_of_a_listed_folder_reaches_the_folder_that_it_names() -> Tested {
    let needs = manifest(
        "web",
        "\"dependencies\": {\"c\": \"1.0.0\"}, \"overrides\": {\"c\": \"file:../vendor/c\"}, ",
    );
    let locked = lock("web", Some(("c", "1.0.0")))?
        .replace("[\"c@1.0.0\", {}]", "[\"c@file:../vendor/c\", {}]");
    let plain = lock("web", Some(("c", "1.0.0")))?;
    let changed = ["vendor/c/value.json".to_owned()];
    for (name, held, wanted) in [
        ("separate-override", &locked, vec![ONE_PACKAGE, "web"]),
        ("separate-no-override", &plain, vec![ONE_PACKAGE]),
    ] {
        let repo = project(
            name,
            LISTED,
            &[
                ("web/package.json", &needs),
                ("web/bun.lock", held),
                ("vendor/c/package.json", "{\"name\": \"c\"}\n"),
                ("vendor/c/value.json", "{}\n"),
            ],
        )?;
        let picked = graph::pick(&repo.root, &repo.root, &changed);
        assert!(!picked.is_all(), "{picked:?}");
        assert_eq!(picked.packages(), BTreeSet::from_iter(wanted), "{name}");
    }
    Ok(())
}

#[test]
fn a_folder_name_that_the_written_jobs_cannot_hold_is_refused() -> Tested {
    let repo = project("separate-plain-names", LISTED, &[])?;
    for name in ["x: y", "a\\nb", "web#"] {
        let settings = format!("{{\"schema_version\": 1, \"packages\": [\"{name}\"]}}");
        write(&repo.root, "hard-eng.json", &settings)?;
        let heard = said(&repo, "check", 1)?;
        assert!(heard.contains("packages holds"), "check {name}: {heard}");
    }
    Ok(())
}

#[test]
fn each_listed_folder_that_is_not_ready_is_named_in_one_run() -> Tested {
    let two = "{\"schema_version\": 1, \"packages\": [\"app\", \"web\"]}\n";
    let mut repo = project("separate-two-not-ready", two, &[])?;
    for file in [
        "package.json",
        "bun.lock",
        "tsconfig.json",
        "bunfig.toml",
        "setup.ts",
        "src/title.ts",
    ] {
        let text = fs::read_to_string(repo.root.join("web").join(file))?;
        write(&repo.root, &format!("app/{file}"), &text)?;
    }
    commit(&mut repo)?;
    change_both(&repo)?;
    fs::remove_dir_all(repo.root.join("web/node_modules"))?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains("no packages are installed in app, web")
                && heard.contains("run bun install in app and in web"),
            "{command}: {heard}"
        );
    }
    write(
        &repo.root,
        ".gitignore",
        "node_modules\napp/bun.lock\nweb/bun.lock\n",
    )?;
    git(
        &repo.root,
        &["rm", "-q", "--cached", "app/bun.lock", "web/bun.lock"],
    )?;
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.contains("app/bun.lock is not a file of the project")
            && heard.contains("web/bun.lock is not a file of the project"),
        "{heard}"
    );
    Ok(())
}

#[test]
fn faults_of_each_kind_in_two_listed_folders_are_named_in_one_run() -> Tested {
    let two = "{\"schema_version\": 1, \"packages\": [\"app\", \"web\"]}\n";
    let mut repo = project("separate-two-kinds", two, &[])?;
    for file in [
        "package.json",
        "bun.lock",
        "tsconfig.json",
        "bunfig.toml",
        "setup.ts",
        "src/title.ts",
    ] {
        let text = fs::read_to_string(repo.root.join("web").join(file))?;
        write(&repo.root, &format!("app/{file}"), &text)?;
    }
    fs::create_dir_all(repo.root.join("app/node_modules"))?;
    commit(&mut repo)?;
    change_both(&repo)?;
    for folder in ["app", "web"] {
        let more = "\"optionalDependencies\": {\"left-out\": \"1.0.0\"}, ";
        write(
            &repo.root,
            &format!("{folder}/package.json"),
            &manifest(folder, more),
        )?;
    }
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains("app/bun.lock, web/bun.lock do not match")
                && heard.contains("run bun install in app and in web"),
            "{command}: {heard}"
        );
    }
    git(
        &repo.root,
        &["checkout", "--", "app/package.json", "web/package.json"],
    )?;
    write(&repo.root, ".gitignore", "node_modules\napp/bun.lock\n")?;
    git(&repo.root, &["rm", "-q", "--cached", "app/bun.lock"])?;
    fs::remove_dir_all(repo.root.join("web/node_modules"))?;
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.contains("app/bun.lock is not a file of the project")
            && heard.contains("no packages are installed in web"),
        "{heard}"
    );
    Ok(())
}

#[test]
fn a_refusal_of_the_root_also_names_each_listed_folder_that_is_not_installed() -> Tested {
    let two = "{\"schema_version\": 1, \"packages\": [\"app\", \"web\"]}\n";
    let mut repo = project("separate-root-and-folder", two, &[])?;
    for file in [
        "package.json",
        "bun.lock",
        "tsconfig.json",
        "bunfig.toml",
        "setup.ts",
        "src/title.ts",
    ] {
        let text = fs::read_to_string(repo.root.join("web").join(file))?;
        write(&repo.root, &format!("app/{file}"), &text)?;
    }
    fs::create_dir_all(repo.root.join("app/node_modules"))?;
    commit(&mut repo)?;
    change_both(&repo)?;
    let more = "\"optionalDependencies\": {\"left-out\": \"1.0.0\"}, ";
    write(&repo.root, "package.json", &manifest("site", more))?;
    fs::remove_dir_all(repo.root.join("web/node_modules"))?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains("bun.lock does not match")
                && heard.contains("no packages are installed in web"),
            "{command}: {heard}"
        );
    }
    Ok(())
}

#[test]
fn an_uninstalled_root_and_listed_folder_are_named_together() -> Tested {
    let repo = project("separate-root-uninstalled", LISTED, &[])?;
    let more = "\"dependencies\": {\"left\": \"1.0.0\"}, ";
    let mut repo = repo;
    write(&repo.root, "package.json", &manifest("site", more))?;
    write(
        &repo.root,
        "bun.lock",
        &lock("site", Some(("left", "1.0.0")))?,
    )?;
    commit(&mut repo)?;
    change_both(&repo)?;
    fs::remove_dir_all(repo.root.join("node_modules"))?;
    fs::remove_dir_all(repo.root.join("web/node_modules"))?;
    let heard = said(&repo, "verify", 1)?;
    let root = repo.root.canonicalize()?;
    assert!(
        heard.contains(&format!(
            "no packages are installed in {}",
            hard_eng::git::shown(&root)
        )) && heard.contains("no packages are installed in web"),
        "{heard}"
    );
    Ok(())
}

#[test]
fn faults_of_the_root_and_of_a_listed_folder_are_named_in_one_check() -> Tested {
    let repo = project("separate-root-and-folder-faults", LISTED, &[])?;
    change_both(&repo)?;
    let more = "\"optionalDependencies\": {\"left-out\": \"1.0.0\"}, ";
    write(&repo.root, "package.json", &manifest("site", more))?;
    write(&repo.root, "web/package.json", &manifest("web", more))?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains("bun.lock does not match package.json")
                && heard.contains("web/bun.lock does not match web/package.json"),
            "{command}: {heard}"
        );
    }
    git(
        &repo.root,
        &["checkout", "--", "package.json", "web/package.json"],
    )?;
    fs::remove_dir_all(repo.root.join("node_modules"))?;
    fs::remove_dir_all(repo.root.join("web/node_modules"))?;
    let root = repo.root.canonicalize()?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains(&format!(
                "no packages are installed in {}",
                hard_eng::git::shown(&root)
            )) && heard.contains("no packages are installed in web"),
            "{command}: {heard}"
        );
    }
    Ok(())
}

#[test]
fn a_listed_folder_is_judged_whatever_the_state_of_the_root() -> Tested {
    let repo = project("separate-broken-root", LISTED, &[])?;
    change_both(&repo)?;
    write(&repo.root, "package.json", "{\"name\": \"site\",}\n")?;
    let more = "\"optionalDependencies\": {\"left-out\": \"1.0.0\"}, ";
    write(&repo.root, "web/package.json", &manifest("web", more))?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains("web/bun.lock does not match web/package.json")
                && heard.contains("is no strict JSON"),
            "{command}: {heard}"
        );
    }
    Ok(())
}

#[test]
fn a_root_package_json_that_does_not_read_is_named_as_such() -> Tested {
    let repo = project("separate-unread-root", LISTED, &[])?;
    change_both(&repo)?;
    write(&repo.root, "package.json", "{\"name\": \"site\",}\n")?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains("package.json at the project root is no strict JSON")
                && !heard.contains("workspaces field"),
            "{command}: {heard}"
        );
    }
    Ok(())
}

#[test]
fn a_root_package_json_that_is_no_object_is_named_as_such() -> Tested {
    let repo = project("separate-list-root", LISTED, &[])?;
    change_both(&repo)?;
    write(&repo.root, "package.json", "[]\n")?;
    let more = "\"optionalDependencies\": {\"left-out\": \"1.0.0\"}, ";
    write(&repo.root, "web/package.json", &manifest("web", more))?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains("is no strict JSON object")
                && heard.contains("web/bun.lock does not match")
                && !heard.contains("workspaces field"),
            "{command}: {heard}"
        );
    }
    Ok(())
}
