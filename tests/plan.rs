mod locks;
mod scratch;
mod ws;

use hard_eng::git::shell_word;
use hard_eng::record::{Evidence, Outcome};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use ws::{FIXTURE, Repo, git, hard_eng, ready, repo, text};

const WORKFLOW: &str = ".github/workflows/ci.yml";

const WORKFLOW_TEXT: &str = r#"name: ci
on:
  push:
jobs:
  js-format:
    runs-on: ubuntu-24.04
    steps:
      - run: hard-eng check --base "$BASE"
  js-test:
    runs-on: ubuntu-24.04
    steps:
      - run: hard-eng verify --base "$BASE"
"#;

#[derive(Deserialize)]
struct Stated {
    jobs: BTreeSet<String>,
    deploy_units: BTreeSet<String>,
    change: Change,
}

#[derive(Deserialize)]
struct Change {
    edited: Vec<String>,
}

fn expected_json() -> Result<Stated, Box<dyn Error>> {
    Ok(serde_json::from_str(&fs::read_to_string(
        Path::new(FIXTURE).join("expected.json"),
    )?)?)
}

fn listed(repo: &Repo) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    let out = hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let value: Value = serde_json::from_slice(&out.stdout)?;
    let items = value
        .get("jobs")
        .and_then(Value::as_array)
        .ok_or("no jobs list")?;
    items
        .iter()
        .map(|item| {
            let workflow = item.get("workflow").and_then(Value::as_str);
            let job = item.get("job").and_then(Value::as_str);
            match (workflow, job) {
                (Some(workflow), Some(job)) => Ok((workflow.to_owned(), job.to_owned())),
                _ => Err("an item has no workflow or no job".into()),
            }
        })
        .collect()
}

fn names(pairs: &[(String, String)]) -> BTreeSet<String> {
    pairs.iter().map(|(_, job)| job.clone()).collect()
}

fn succeeded(repo: &Repo) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let all = [
        "js-format",
        "js-lint",
        "switch-offs-added",
        "own-rules",
        "secrets",
        "risky-code",
        "js-types",
        "dead-code",
        "js-test",
        "changed-lines-covered",
        "test-rules",
    ];
    Ok(repo
        .records(&all)?
        .into_iter()
        .filter(|(_, record)| record.result == Outcome::Success)
        .map(|(job, _)| job)
        .collect())
}

#[test]
fn the_expected_jobs_are_the_fixture_jobs_and_the_names_the_commands_write()
-> Result<(), Box<dyn Error>> {
    let repo = ready("plan-tie")?;
    let expected = expected_json()?;
    for (number, path) in expected.change.edited.iter().enumerate() {
        repo.append(
            path,
            &format!("\nexport const touched{number} = {number};\n"),
        )?;
    }
    let pairs = listed(&repo)?;
    assert!(
        pairs.iter().all(|(workflow, _)| workflow == WORKFLOW),
        "{pairs:?}"
    );
    assert_eq!(names(&pairs), expected.jobs);

    assert!(repo.run("check")?.status.success());
    assert!(repo.run("verify")?.status.success());
    assert_eq!(succeeded(&repo)?, expected.jobs);
    Ok(())
}

#[test]
fn a_change_with_no_source_file_expects_only_the_jobs_that_run() -> Result<(), Box<dyn Error>> {
    let repo = ready("plan-prose")?;
    fs::write(repo.root.join("notes.txt"), "words, not code\n")?;
    let pairs = listed(&repo)?;
    let wanted: BTreeSet<String> = [
        "switch-offs-added",
        "js-types",
        "secrets",
        "js-test",
        "test-rules",
    ]
    .map(String::from)
    .into();
    assert_eq!(names(&pairs), wanted);

    assert!(repo.run("check")?.status.success());
    assert!(repo.run("verify")?.status.success());
    assert_eq!(succeeded(&repo)?, wanted);
    Ok(())
}

#[test]
fn a_change_with_no_file_expects_no_job() -> Result<(), Box<dyn Error>> {
    let repo = repo("plan-nothing", false)?;
    assert!(listed(&repo)?.is_empty());
    Ok(())
}

#[test]
fn the_list_needs_a_base_and_takes_no_records_folder() -> Result<(), Box<dyn Error>> {
    let none = hard_eng(Path::new(FIXTURE), &["jobs"])?;
    assert_eq!(none.status.code(), Some(2));
    assert!(text(&none.stderr).starts_with("usage: "));
    let extra = hard_eng(
        Path::new(FIXTURE),
        &["jobs", "--base", "HEAD", "--records", "x"],
    )?;
    assert_eq!(extra.status.code(), Some(2));
    Ok(())
}

#[test]
fn a_job_that_the_change_removes_from_the_workflow_stays_in_the_list() -> Result<(), Box<dyn Error>>
{
    let mut repo = repo("plan-removed", false)?;
    fs::create_dir_all(repo.root.join(".github/workflows"))?;
    fs::write(repo.root.join(WORKFLOW), WORKFLOW_TEXT)?;
    git(&repo.root, &["add", WORKFLOW])?;
    git(&repo.root, &["commit", "-q", "-m", "a workflow"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;

    repo.edit(WORKFLOW, |body| {
        body.split_once("  js-test:")
            .map_or_else(|| body.clone(), |(before, _)| before.to_owned())
    })?;
    repo.append(
        "packages/shared/src/text.ts",
        "\nexport const touched = 1;\n",
    )?;
    git(
        &repo.root,
        &["add", WORKFLOW, "packages/shared/src/text.ts"],
    )?;
    git(&repo.root, &["commit", "-q", "-m", "drop the test job"])?;
    let head_workflow = fs::read_to_string(repo.root.join(WORKFLOW))?;
    assert!(!head_workflow.contains("js-test"), "{head_workflow}");

    let pairs = listed(&repo)?;
    assert!(
        pairs.contains(&(WORKFLOW.to_owned(), "js-test".to_owned())),
        "{pairs:?}"
    );
    Ok(())
}

fn reached(repo: &Repo) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let out = hard_eng(&repo.root, &["units", "--base", &repo.base])?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let value: Value = serde_json::from_slice(&out.stdout)?;
    let items = value
        .get("units")
        .and_then(Value::as_array)
        .ok_or("no units list")?;
    items
        .iter()
        .map(|item| match item.get("name").and_then(Value::as_str) {
            Some(name) => Ok(name.to_owned()),
            None => Err("a unit has no name".into()),
        })
        .collect()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn the_stated_change_reaches_exactly_the_expected_deploy_units() -> Result<(), Box<dyn Error>> {
    let repo = repo("units-stated", false)?;
    let expected = expected_json()?;
    for (number, path) in expected.change.edited.iter().enumerate() {
        repo.append(
            path,
            &format!("\nexport const touched{number} = {number};\n"),
        )?;
    }
    assert_eq!(reached(&repo)?, expected.deploy_units);
    assert_eq!(reached(&repo)?, set(&["app-one"]));
    Ok(())
}

#[test]
fn a_change_that_reaches_both_apps_gives_both_units() -> Result<(), Box<dyn Error>> {
    let repo = repo("units-both", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    repo.append(
        "packages/app-two/src/words.ts",
        "\nexport const touched = 2;\n",
    )?;
    assert_eq!(reached(&repo)?, set(&["app-one", "app-two"]));
    Ok(())
}

#[test]
fn a_change_that_reaches_no_app_gives_no_unit() -> Result<(), Box<dyn Error>> {
    let repo = repo("units-none", false)?;
    repo.append(
        "packages/consumer/src/summary.ts",
        "\nexport const touched = 1;\n",
    )?;
    assert!(reached(&repo)?.is_empty());
    Ok(())
}

#[test]
fn a_document_that_no_file_reads_expects_no_job_of_a_package() -> Result<(), Box<dyn Error>> {
    let repo = ready("plan-document")?;
    fs::write(repo.root.join("SUPPORT.md"), "words, not code\n")?;
    let wanted: BTreeSet<String> = ["switch-offs-added", "secrets"].map(String::from).into();
    assert_eq!(names(&listed(&repo)?), wanted);
    assert!(repo.run("check")?.status.success());
    assert!(repo.run("verify")?.status.success());
    assert_eq!(succeeded(&repo)?, wanted);
    assert_eq!(reached(&repo)?, set(&[]));
    Ok(())
}

/// The jobs of the change, and the pages of memory that the kernel gave the program and what it started.
/// Each block of 128 KiB or more is asked from the kernel, so each copy of a large text is counted.
fn listed_with_pages(repo: &Repo) -> Result<(BTreeSet<String>, u64), Box<dyn Error>> {
    let program = ws::program()?;
    let mut shell = Command::new("sh");
    shell
        .args(["-c", "\"$0\" \"$@\" && cut -d ' ' -f 11 /proc/$$/stat >&2"])
        .arg(program.get_program())
        .args(["jobs", "--base", &repo.base])
        .current_dir(&repo.root)
        .env("GLIBC_TUNABLES", "glibc.malloc.mmap_threshold=131072");
    for (name, value) in program.get_envs() {
        match value {
            Some(value) => shell.env(name, value),
            None => shell.env_remove(name),
        };
    }
    let out = shell.output()?;
    let told = text(&out.stderr);
    assert!(out.status.success(), "{told}");
    let value: Value = serde_json::from_slice(&out.stdout)?;
    let jobs = value["jobs"].as_array().ok_or("no jobs list")?;
    let jobs = jobs.iter().filter_map(|item| item["job"].as_str());
    let pages = told.lines().last().ok_or("no count")?.parse()?;
    Ok((jobs.map(str::to_owned).collect(), pages))
}

#[cfg(target_os = "linux")]
#[test]
fn many_changed_documents_make_no_copy_of_a_code_text_for_each() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("plan-many-documents")?;
    let code = format!("# {}\n", "Élan Über ".repeat(40_000));
    let tools = repo.root.join("tools");
    fs::create_dir_all(&tools)?;
    for at in 0..8 {
        fs::write(tools.join(format!("table_{at}.py")), &code)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "tables"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    for at in 0..600 {
        fs::write(repo.root.join(format!("NOTE-{at}.md")), "words\n")?;
    }
    let (jobs, pages) = listed_with_pages(&repo)?;
    assert_eq!(
        jobs,
        ["own-rules", "switch-offs-added", "secrets"]
            .map(String::from)
            .into()
    );
    // One copy of each text for each document is 4,800 copies. A tenth of their pages of 4 KiB:
    let tenth = u64::try_from(8 * 600 * code.len() / 4096 / 10)?;
    assert!(
        pages < tenth,
        "{pages} pages, a tenth of the copies is {tenth}"
    );
    Ok(())
}

#[test]
fn a_document_of_a_website_gives_every_unit() -> Result<(), Box<dyn Error>> {
    let sites = [
        ("docs", "docs/.vitepress/config.ts", "export default {};\n"),
        ("top", "mkdocs.yml", "site_name: Guide\n"),
        (
            "beside",
            "website/docusaurus.config.js",
            "export default { presets: [[\"classic\", { docs: { path: \"../docs\" } }]] };\n",
        ),
    ];
    for (name, settings, body) in sites {
        let mut repo = repo(&format!("units-site-{name}"), false)?;
        for (file, body) in [(settings, body), ("docs/guide.md", "# Guide\n")] {
            let path = repo.root.join(file);
            fs::create_dir_all(path.parent().ok_or("no folder")?)?;
            fs::write(path, body)?;
        }
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-qm", "a website"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        repo.append("docs/guide.md", "One more line.\n")?;
        assert_eq!(reached(&repo)?, set(&["app-one", "app-two"]), "{name}");
    }
    Ok(())
}

#[test]
fn a_widened_pick_gives_every_unit() -> Result<(), Box<dyn Error>> {
    let repo = repo("units-widened", false)?;
    fs::write(
        repo.root.join("notes.txt"),
        "a root file that no package owns\n",
    )?;
    assert_eq!(reached(&repo)?, set(&["app-one", "app-two"]));
    Ok(())
}

const BASE_SETTINGS: &str = "tsconfig.base.json";
const ONE_SETTINGS: &str = "packages/app-one/tsconfig.json";
const LISTED: &str = r#"// shared settings
{ "compilerOptions": { "paths": { "@two/*": ["./packages/app-two/src/*"], "@shared/*": ["./packages/shared/src/*"] }, }, }
"#;
const REFERRED: &str =
    r#"{ "references": [{ "path": "./packages/app-two" }, { "path": "./packages/shared" }] }"#;
const USES: (&str, &str) = (
    "packages/app-one/src/user.ts",
    "export { step } from \"@two/counter\";\n",
);

fn reached_after(name: &str, files: &[(&str, &str)]) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let mut repo = repo(name, false)?;
    for (path, body) in files {
        let path = repo.root.join(path);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, body)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "settings"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(
        "packages/app-two/src/counter.ts",
        "\nexport const touched = 1;\n",
    )?;
    reached(&repo)
}

#[test]
fn a_settings_file_that_only_lists_the_packages_makes_no_dependency() -> Result<(), Box<dyn Error>>
{
    let own = r#"{ "extends": "../../tsconfig.base.json", "compilerOptions": { "paths": { "@two/*": ["../app-two/src/*"] } }, "include": ["src"] }"#;
    for (name, file, body) in [
        ("units-root-paths", BASE_SETTINGS, LISTED),
        ("units-root-references", BASE_SETTINGS, REFERRED),
        ("units-own-unused", ONE_SETTINGS, own),
    ] {
        let found = reached_after(name, &[(file, body)])?;
        assert_eq!(found, set(&["app-two"]), "{name}");
    }
    Ok(())
}

#[test]
fn a_package_that_uses_what_its_settings_name_is_reached() -> Result<(), Box<dyn Error>> {
    let extends = |base: &str| format!("{{ \"extends\": {base}, \"include\": [\"src\"] }}");
    let own = r#"{ "extends": "../../tsconfig.base.json", "compilerOptions": { "paths": { "@two/*": ["../app-two/src/*"] } }, "include": ["src"] }"#;
    let any = r#"{ "extends": "../../tsconfig.base.json", "compilerOptions": { "paths": { "*": ["../app-two/src/*"] } }, "include": ["src"] }"#;
    let referred = r#"{ "extends": "../../tsconfig.base.json", "references": [{ "path": "../app-two" }], "include": ["src"] }"#;
    let installed = extends("[\"@acme/strict/tsconfig.json\", \"../../tsconfig.base.json\"]");
    let by_name = extends("\"@fixture/consumer/base.json\"");
    let member = r#"{ "compilerOptions": { "paths": { "@two/*": ["../app-two/src/*"] } } }"#;
    let vue = (
        "packages/app-one/src/view.vue",
        "<script setup>\nimport { step } from \"@two/counter\";\n</script>\n",
    );
    let relative = (
        "packages/app-one/src/user.ts",
        "export { step } from \"../../app-two/src/counter\";\n",
    );
    let changed = ("tsconfig.base.json", "{ \"compilerOptions\": {} }\n");
    let runtime = r#"{ "compilerOptions": { "jsxImportSource": "@two", "paths": { "@two/*": ["./packages/app-two/src/*"] } } }"#;
    let source = r#"{ "compilerOptions": { "jsxImportSource": "@two" } }"#;
    let pragma = (
        "packages/app-one/src/view.tsx",
        "/** @jsxImportSource @two */\nexport const view = <b />;\n",
    );
    let sheet = |path, body| vec![(BASE_SETTINGS, LISTED), (path, body)];
    for (name, files) in [
        ("units-jsx-settings", vec![(BASE_SETTINGS, runtime)]),
        (
            "units-jsx-own-paths",
            vec![(BASE_SETTINGS, source), (ONE_SETTINGS, own)],
        ),
        ("units-jsx-comment", vec![(BASE_SETTINGS, LISTED), pragma]),
        (
            "units-css-bare",
            sheet(
                "packages/app-one/src/a.css",
                "a { background: url(@two/a.png) }\n",
            ),
        ),
        (
            "units-scss-tilde",
            sheet("packages/app-one/src/a.scss", "@use '~@two/theme';\n"),
        ),
        (
            "units-sass",
            sheet("packages/app-one/src/a.sass", "@use \"@two/theme\"\n"),
        ),
        (
            "units-pcss",
            sheet(
                "packages/app-one/src/a.pcss",
                "@import \"@two/theme.css\";\n",
            ),
        ),
        (
            "units-styl",
            sheet("packages/app-one/src/a.styl", "@import @two/theme\n"),
        ),
        ("units-used", vec![(BASE_SETTINGS, LISTED), USES]),
        ("units-used-vue", vec![(BASE_SETTINGS, LISTED), vue]),
        (
            "units-used-list",
            vec![(BASE_SETTINGS, LISTED), (ONE_SETTINGS, &installed), USES],
        ),
        (
            "units-used-member",
            vec![
                ("packages/consumer/tsconfig.base.json", member),
                (ONE_SETTINGS, &by_name),
                USES,
            ],
        ),
        ("units-used-own", vec![(ONE_SETTINGS, own), USES]),
        ("units-any-name", vec![(ONE_SETTINGS, any)]),
        ("units-referred", vec![(ONE_SETTINGS, referred)]),
        ("units-relative", vec![(BASE_SETTINGS, LISTED), relative]),
    ] {
        let found = reached_after(name, &files)?;
        assert_eq!(found, set(&["app-one", "app-two"]), "{name}");
    }
    let mut repo = repo("units-root-changed", false)?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::write(repo.root.join(changed.0), changed.1)?;
    assert_eq!(reached(&repo)?, set(&["app-one", "app-two"]));
    Ok(())
}

#[test]
fn a_project_file_that_is_missing_or_wrong_is_refused() -> Result<(), Box<dyn Error>> {
    let repo = repo("units-bad-file", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    repo.edit("hard-eng.json", |body| {
        body.replace("\"schema_version\": 1", "\"schema_version\": 9")
    })?;
    let out = hard_eng(&repo.root, &["units", "--base", &repo.base])?;
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(text(&out.stderr).contains("hard-eng.json is not valid"));

    fs::remove_file(repo.root.join("hard-eng.json"))?;
    let out = hard_eng(&repo.root, &["units", "--base", &repo.base])?;
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).contains("hard-eng.json"));
    Ok(())
}

#[test]
fn the_units_need_a_base_and_take_no_records_folder() -> Result<(), Box<dyn Error>> {
    let none = hard_eng(Path::new(FIXTURE), &["units"])?;
    assert_eq!(none.status.code(), Some(2));
    let extra = hard_eng(
        Path::new(FIXTURE),
        &["units", "--base", "HEAD", "--records", "x"],
    )?;
    assert_eq!(extra.status.code(), Some(2));
    Ok(())
}

#[test]
fn a_change_that_deletes_every_test_file_still_expects_the_test_job_and_it_has_no_success()
-> Result<(), Box<dyn Error>> {
    let repo = ready("plan-tests-deleted")?;
    let files = git(&repo.root, &["ls-files", "--", "*.test.ts"])?;
    assert!(files.lines().count() >= 8, "{files}");
    for file in files.lines() {
        fs::remove_file(repo.root.join(file))?;
    }
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let pairs = listed(&repo)?;
    assert!(
        pairs.contains(&(WORKFLOW.to_owned(), "js-test".to_owned())),
        "{pairs:?}"
    );
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("packages/shared/src/money.ts:"), "{errors}");
    assert!(
        errors.contains("no test loads this file (changed-lines-covered)"),
        "{errors}"
    );
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    assert_eq!(record.result, Outcome::Failure);
    assert!(
        errors.contains(
            "packages/shared this package had test files at the base and has none now (js-test)"
        ),
        "{errors}"
    );
    Ok(())
}

fn commit_root_manifest(repo: &mut Repo, body: &str) -> Result<(), Box<dyn Error>> {
    fs::write(repo.root.join("package.json"), body)?;
    git(&repo.root, &["add", "package.json"])?;
    git(&repo.root, &["commit", "-q", "-m", "workspaces"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

#[test]
fn a_workspace_pattern_that_is_not_understood_is_refused_by_name_in_every_plan_command()
-> Result<(), Box<dyn Error>> {
    let repo = repo("plan-pattern", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    repo.edit("package.json", |body| {
        body.replace("\"packages/*\"", "\"packages/{shared,consumer}\"")
    })?;
    for command in ["jobs", "units"] {
        let out = hard_eng(&repo.root, &[command, "--base", &repo.base])?;
        assert_eq!(out.status.code(), Some(1), "{command}");
        assert!(out.stdout.is_empty(), "{command}");
        assert!(
            text(&out.stderr).contains("packages/{shared,consumer}"),
            "{command}: {}",
            text(&out.stderr)
        );
    }
    Ok(())
}

#[test]
fn a_workspace_pattern_with_any_other_glob_form_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    let patterns = [
        "packages/@(shared|consumer)",
        "packages/+(shared)",
        "packages/?hared",
        "packages/[s]hared",
        "packages/shared|consumer",
        "packages/shar\\ed",
        "packages/(shared)",
        "packages/node_modules",
        "!packages/consumer",
    ];
    for (number, pattern) in patterns.iter().enumerate() {
        let repo = repo(&format!("plan-glob-{number}"), false)?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        repo.edit("package.json", |body| {
            body.replace("\"packages/*\"", &Value::from(*pattern).to_string())
        })?;
        for command in ["jobs", "units"] {
            let out = hard_eng(&repo.root, &[command, "--base", &repo.base])?;
            assert_eq!(out.status.code(), Some(1), "{command} {pattern}");
            assert!(out.stdout.is_empty(), "{command} {pattern}");
            assert!(
                text(&out.stderr).contains(pattern),
                "{command} {pattern}: {}",
                text(&out.stderr)
            );
        }
    }
    Ok(())
}

#[test]
fn a_folder_that_cannot_be_read_during_the_package_walk_is_refused_by_name()
-> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt;
    let repo = repo("plan-unreadable", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    repo.edit("package.json", |body| {
        body.replace("\"packages/*\"", "\"packages/**\"")
    })?;
    let blocked = repo.root.join("packages/blocked");
    fs::create_dir_all(&blocked)?;
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o000))?;
    let readable = fs::read_dir(&blocked).is_ok();
    let out = hard_eng(&repo.root, &["jobs", "--base", &repo.base]);
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o755))?;
    assert!(!readable, "the folder is still readable for this user");
    let out = out?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    assert!(out.stdout.is_empty());
    assert!(
        text(&out.stderr).contains("packages/blocked"),
        "{}",
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_pattern_that_matches_the_workspace_root_never_makes_the_root_a_package()
-> Result<(), Box<dyn Error>> {
    let repo = repo("plan-root-pattern", false)?;
    fs::write(repo.root.join("README.md"), "a root file\n")?;
    repo.edit("package.json", |body| {
        body.replace("\"packages/*\"", "\"**\"")
    })?;
    for command in ["jobs", "units"] {
        let out = hard_eng(&repo.root, &[command, "--base", &repo.base])?;
        assert!(out.status.success(), "{command}: {}", text(&out.stderr));
    }
    let pairs = listed(&repo)?;
    assert!(
        pairs.contains(&(WORKFLOW.to_owned(), "js-types".to_owned())),
        "{pairs:?}"
    );
    assert_eq!(reached(&repo)?, set(&["app-one", "app-two"]));
    Ok(())
}

#[test]
fn a_dependency_on_a_path_that_maps_to_no_package_widens_the_pick_in_the_units_command()
-> Result<(), Box<dyn Error>> {
    let plain = repo("units-unmapped-baseline", false)?;
    plain.append(
        "packages/consumer/src/summary.ts",
        "\nexport const touched = 1;\n",
    )?;
    assert_eq!(reached(&plain)?, set(&[]));

    let mut repo = repo("units-unmapped-path", false)?;
    commit_base(
        &mut repo,
        &[(
            "packages/app-two/package.json",
            "{\"name\": \"@fixture/app-two\", \"version\": \"1.0.0\", \"private\": true, \"dependencies\": {\"alias\": \"file:../../../elsewhere\"}}\n",
        )],
    )?;
    locks::commit_matching_lock(&mut repo)?;
    repo.append(
        "packages/consumer/src/summary.ts",
        "\nexport const touched = 1;\n",
    )?;
    assert_eq!(reached(&repo)?, set(&["app-one", "app-two"]));
    Ok(())
}

#[test]
fn a_package_is_removed_when_every_file_that_remains_in_its_folder_belongs_to_a_nested_package()
-> Result<(), Box<dyn Error>> {
    let mut repo = repo("plan-removed-parent", false)?;
    commit_base(
        &mut repo,
        &[
            (
                "package.json",
                "{\"name\": \"root\", \"private\": true, \"workspaces\": [\"packages/*\", \"packages/*/plugins/*\"]}\n",
            ),
            (
                "packages/app-two/plugins/editor/package.json",
                "{\"name\": \"@fixture/editor\"}\n",
            ),
            ("packages/app-two/plugins/editor/main.ts", "export {};\n"),
        ],
    )?;
    fs::remove_file(repo.root.join("packages/app-two/package.json"))?;
    for file in [
        "src/counter.ts",
        "src/counter.test.ts",
        "src/index.ts",
        "src/words.ts",
        "src/words.test.ts",
        "tsconfig.json",
    ] {
        fs::remove_file(repo.root.join("packages/app-two").join(file))?;
    }
    locks::commit_matching_lock(&mut repo)?;
    let out = hard_eng(&repo.root, &["units", "--base", &repo.base])?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    fs::write(
        repo.root.join("packages/app-two/src/left.ts"),
        "export {};\n",
    )?;
    let out = hard_eng(&repo.root, &["units", "--base", &repo.base])?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    assert!(
        text(&out.stderr).contains("packages/app-two"),
        "{}",
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn replacing_a_symbolic_link_with_a_file_does_not_block_the_plan_commands()
-> Result<(), Box<dyn Error>> {
    let mut repo = repo("plan-type-change", false)?;
    std::os::unix::fs::symlink("money.ts", repo.root.join("packages/shared/src/alias.ts"))?;
    git(&repo.root, &["add", "packages/shared/src/alias.ts"])?;
    git(&repo.root, &["commit", "-q", "-m", "a link"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::remove_file(repo.root.join("packages/shared/src/alias.ts"))?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    fs::write(
        repo.root.join("packages/shared/src/alias.ts"),
        "export const alias = 1;\n",
    )?;
    assert!(names(&listed(&repo)?).contains("changed-lines-covered"));
    assert_eq!(reached(&repo)?, set(&["app-one"]));
    Ok(())
}

fn ran_files(repo: &Repo) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let records = repo.records(&["js-test"])?;
    let record = records.get("js-test").ok_or("no js-test record")?;
    let Evidence::ToolReport { path } = &record.evidence else {
        return Err("the evidence is not a tool report".into());
    };
    Ok(hard_eng::report::junit_ran_files(Path::new(path))?
        .into_iter()
        .collect())
}

fn commit_all(repo: &mut Repo, message: &str) -> Result<(), Box<dyn Error>> {
    git(&repo.root, &["add", "."])?;
    git(&repo.root, &["commit", "-q", "-m", message])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

const EXTRA_TEST: &str = "\ntest(\"one more\", () => {\n  expect(1).toBe(1);\n});\n";

#[test]
fn a_dependency_with_a_path_makes_verify_run_the_tests_of_the_dependent_package()
-> Result<(), Box<dyn Error>> {
    for (number, (section, form)) in [
        ("devDependencies", "file:../app-two"),
        ("devDependencies", "link:../app-two/"),
        ("devDependencies", "workspace:../app-two"),
        ("optionalDependencies", "file:../app-two"),
        ("peerDependencies", "link:../app-two"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut repo = ready(&format!("verify-path-form-{number}"))?;
        repo.edit("packages/consumer/package.json", |body| {
            body.replace(
                "\"type\": \"module\",",
                &format!("\"type\": \"module\", \"{section}\": {{\"alias\": \"{form}\"}},"),
            )
        })?;
        repo.edit("packages/consumer/src/summary.test.ts", |body| {
            format!("import type {{ Counter }} from \"alias\";\n{body}\nexport type Counted = Counter;\n")
        })?;
        commit_all(&mut repo, "a path dependency")?;
        repo.append("packages/app-two/src/counter.test.ts", EXTRA_TEST)?;
        locks::commit_matching_lock(&mut repo)?;
        let out = repo.run("verify")?;
        assert!(
            out.status.success(),
            "{section} {form}: {}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
        let ran = ran_files(&repo)?;
        assert!(
            ran.contains("packages/consumer/src/summary.test.ts"),
            "{section} {form}: {ran:?}"
        );
        assert!(
            !ran.contains("packages/shared/src/money.test.ts"),
            "the pick was widened to every package: {section} {form}: {ran:?}"
        );
    }
    Ok(())
}

#[test]
fn a_nested_package_that_the_change_adds_does_not_hide_the_old_owner_in_verify()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-nested-owner-plan")?;
    let editor = "packages/app-one/plugins/editor";
    repo.edit("package.json", |body| {
        body.replace("\"packages/*\"", "\"packages/*\", \"packages/*/plugins/*\"")
    })?;
    fs::create_dir_all(repo.root.join(editor))?;
    fs::write(
        repo.root.join(editor).join("editor.test.ts"),
        "import { expect, test } from \"bun:test\";\n\ntest(\"editor\", () => {\n  expect(1).toBe(1);\n});\n",
    )?;
    commit_all(&mut repo, "a folder that becomes a package")?;
    fs::write(
        repo.root.join(editor).join("package.json"),
        "{\"name\": \"@fixture/editor\"}\n",
    )?;
    repo.append(&format!("{editor}/editor.test.ts"), EXTRA_TEST)?;
    locks::commit_matching_lock(&mut repo)?;
    let out = repo.run("verify")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let ran = ran_files(&repo)?;
    for file in [
        "packages/app-one/plugins/editor/editor.test.ts",
        "packages/app-one/src/invoice.test.ts",
        "packages/consumer/src/summary.test.ts",
    ] {
        assert!(ran.contains(file), "{file}: {ran:?}");
    }
    Ok(())
}

#[test]
fn a_preload_change_makes_verify_run_the_tests_of_every_package() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("setup-preload-verify")?;
    let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
    commit_base(
        &mut repo,
        &[
            (
                "bunfig.toml",
                &format!("{bunfig}\n[test]\npreload = [\"./packages/shared/setup.ts\"]\n"),
            ),
            ("packages/shared/setup.ts", "export {};\n"),
        ],
    )?;
    repo.append("packages/shared/setup.ts", "export const mocked = 1;\n")?;
    let out = repo.run("verify")?;
    let all: BTreeSet<String> = git(&repo.root, &["ls-files", "--", "*.test.ts"])?
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(all.len(), 8, "{all:?}");
    assert_eq!(ran_files(&repo)?, all, "{}", text(&out.stderr));
    Ok(())
}

fn real_git() -> Result<PathBuf, Box<dyn Error>> {
    let path = std::env::var_os("PATH").ok_or("no PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| "no git on PATH".into())
}

fn script(path: &Path, body: &str) -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, body)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

fn jobs_with_path(
    repo: &Repo,
    first: &Path,
    home: &Path,
) -> Result<std::process::Output, Box<dyn Error>> {
    let old = std::env::var_os("PATH").ok_or("no PATH")?;
    let mut parts = vec![first.to_owned()];
    parts.extend(std::env::split_paths(&old));
    Ok(ws::program()?
        .args(["jobs", "--base", &repo.base])
        .current_dir(&repo.root)
        .env("PATH", std::env::join_paths(parts)?)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("xdg"))
        .output()?)
}

fn jobs_with_git_env(
    repo: &Repo,
    first: &Path,
    home: &Path,
    env: &[(&str, &str)],
) -> Result<std::process::Output, Box<dyn Error>> {
    let old = std::env::var_os("PATH").ok_or("no PATH")?;
    let mut parts = vec![first.to_owned()];
    parts.extend(std::env::split_paths(&old));
    Ok(ws::program()?
        .args(["jobs", "--base", &repo.base])
        .current_dir(&repo.root)
        .env("PATH", std::env::join_paths(parts)?)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("xdg"))
        .envs(env.iter().copied())
        .output()?)
}

fn owner_wrapper(name: &str, system: &str) -> Result<PathBuf, Box<dyn Error>> {
    let tools = scratch::scratch(name)?;
    let system_file = tools.join("system.gitconfig");
    fs::write(&system_file, system)?;
    script(
        &tools.join("git"),
        &format!(
            "#!/bin/sh\nGIT_CONFIG_SYSTEM={} GIT_TEST_ASSUME_DIFFERENT_OWNER=1 exec {} \"$@\"\n",
            hard_eng::git::shown(&system_file),
            hard_eng::git::shown(&real_git()?)
        ),
    )?;
    Ok(tools)
}

#[test]
fn a_checkout_with_another_owner_is_refused_unless_git_itself_trusts_the_folder()
-> Result<(), Box<dyn Error>> {
    let repo = repo("plan-owner", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let tools = owner_wrapper("plan-owner-bin", "")?;
    let star_tools = owner_wrapper("plan-owner-bin-star", "[safe]\n\tdirectory = *\n")?;
    let root = repo.root.canonicalize()?;

    let bare = scratch::scratch("plan-owner-home-none")?;
    let out = jobs_with_path(&repo, &tools, &bare)?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stdout));
    let errors = text(&out.stderr);
    assert!(errors.contains("dubious ownership"), "{errors}");
    assert!(errors.contains("safe.directory"), "{errors}");

    let included = scratch::scratch("plan-owner-include")?;
    fs::write(
        included.join("trusted.gitconfig"),
        format!("[safe]\n\tdirectory = {}\n", hard_eng::git::shown(&root)),
    )?;
    let include_text = format!(
        "[include]\n\tpath = {}\n",
        hard_eng::git::shown(&included.join("trusted.gitconfig"))
    );
    let other = "/somewhere/else";
    for (case, wrapper, global, trusted) in [
        (
            "exact",
            &tools,
            format!("[safe]\n\tdirectory = {}\n", hard_eng::git::shown(&root)),
            true,
        ),
        ("star", &tools, "[safe]\n\tdirectory = *\n".to_owned(), true),
        (
            "other",
            &tools,
            format!("[safe]\n\tdirectory = {other}\n"),
            false,
        ),
        (
            "parent",
            &tools,
            format!(
                "[safe]\n\tdirectory = {}\n",
                root.parent().map_or(String::new(), hard_eng::git::shown)
            ),
            false,
        ),
        (
            "slash-star",
            &tools,
            format!("[safe]\n\tdirectory = {}/*\n", hard_eng::git::shown(&root)),
            false,
        ),
        ("empty", &tools, "[safe]\n\tdirectory =\n".to_owned(), false),
        ("included", &tools, include_text, true),
        (
            "system-star-reset-by-the-user",
            &star_tools,
            format!("[safe]\n\tdirectory =\n\tdirectory = {other}\n"),
            false,
        ),
        (
            "star-then-reset-in-one-file",
            &tools,
            "[safe]\n\tdirectory = *\n\tdirectory =\n".to_owned(),
            false,
        ),
        ("system-star-alone", &star_tools, String::new(), true),
    ] {
        let home = scratch::scratch(&format!("plan-owner-home-{case}"))?;
        fs::write(home.join(".gitconfig"), global)?;
        let out = jobs_with_path(&repo, wrapper, &home)?;
        assert_eq!(
            out.status.success(),
            trusted,
            "{case}: {}",
            text(&out.stderr)
        );
    }
    Ok(())
}

#[test]
fn a_program_named_by_the_repository_settings_never_runs_during_the_trust_probe()
-> Result<(), Box<dyn Error>> {
    let repo = repo("plan-probe-settings", false)?;
    let marker = scratch::scratch("plan-probe-settings-marker")?.join("ran");
    let helper = scratch::scratch("plan-probe-settings-helper")?.join("run.sh");
    script(
        &helper,
        &format!("#!/bin/sh\ntouch {}\n", hard_eng::git::shown(&marker)),
    )?;
    let named = hard_eng::git::shown(&helper);
    for key in [
        "core.fsmonitor",
        "core.hooksPath",
        "core.pager",
        "core.sshCommand",
        "core.editor",
        "diff.external",
        "credential.helper",
    ] {
        git(&repo.root, &["config", key, &named])?;
    }
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let home = scratch::scratch("plan-probe-settings-home")?;
    fs::write(home.join(".gitconfig"), "[safe]\n\tdirectory = *\n")?;
    let tools = owner_wrapper("plan-probe-settings-bin", "")?;
    let out = jobs_with_path(&repo, &tools, &home)?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(!marker.exists(), "a repository setting started a program");
    Ok(())
}

#[test]
fn a_project_hook_never_runs_during_a_check() -> Result<(), Box<dyn Error>> {
    let marks = scratch::scratch("plan-hook-marker")?;
    let repo = ready("plan-hook")?;
    let hooks = ["post-index-change", "pre-commit"];
    for name in hooks {
        script(
            &repo.root.join(".git/hooks").join(name),
            &format!(
                "#!/bin/sh\ntouch {}\n",
                hard_eng::git::shown(&marks.join(name))
            ),
        )?;
    }
    repo.append(
        "packages/shared/src/money.test.ts",
        "\ntest(\"one more\", () => {\n  expect(1).toBe(1);\n});\n",
    )?;
    for (command, job) in [("check", "js-lint"), ("verify", "js-test")] {
        let out = repo.run(command)?;
        assert_eq!(
            out.status.code(),
            Some(0),
            "{command}: {}",
            text(&out.stderr)
        );
        assert!(
            repo.records(&[job])?.contains_key(job),
            "{command} wrote no {job} record, so its tree calculation did not run"
        );
        for name in hooks {
            assert!(
                !marks.join(name).exists(),
                "the {name} hook ran during {command}"
            );
        }
    }
    git(&repo.root, &["add", "-A"])?;
    git(
        &repo.root,
        &["commit", "-q", "--allow-empty", "-m", "control"],
    )?;
    for name in hooks {
        assert!(
            marks.join(name).exists(),
            "the {name} hook is not live in this repository, so the test proves nothing"
        );
    }
    Ok(())
}

#[test]
fn a_git_that_sits_inside_the_project_is_refused_with_its_path_and_never_runs()
-> Result<(), Box<dyn Error>> {
    let repo = repo("plan-planted-git", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let marker = scratch::scratch("plan-planted-git-marker")?.join("ran");
    let planted = repo.root.join("node_modules/.bin");
    script(
        &planted.join("git"),
        &format!(
            "#!/bin/sh\ntouch {}\nexec {} \"$@\"\n",
            hard_eng::git::shown(&marker),
            hard_eng::git::shown(&real_git()?)
        ),
    )?;
    let home = scratch::scratch("plan-planted-git-home")?;
    let out = jobs_with_path(&repo, &planted, &home)?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stdout));
    assert!(out.stdout.is_empty());
    let errors = text(&out.stderr);
    assert!(errors.contains("node_modules/.bin/git"), "{errors}");
    assert!(!marker.exists(), "the planted git ran");

    let linked = repo.root.join("tools");
    fs::create_dir_all(&linked)?;
    std::os::unix::fs::symlink(real_git()?, linked.join("git"))?;
    let out = jobs_with_path(&repo, &linked, &home)?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stdout));
    assert!(text(&out.stderr).contains("tools/git"));
    Ok(())
}

#[test]
fn a_relative_path_entry_that_leaves_the_project_folder_finds_a_git_outside_it()
-> Result<(), Box<dyn Error>> {
    let repo = repo("plan-relative-git", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let outside = repo.root.parent().ok_or("no parent")?.join("outside-tools");
    let marker = scratch::scratch("plan-relative-git-marker")?.join("ran");
    script(
        &outside.join("git"),
        &format!(
            "#!/bin/sh\ntouch {}\nexec {} \"$@\"\n",
            hard_eng::git::shown(&marker),
            hard_eng::git::shown(&real_git()?)
        ),
    )?;
    let home = scratch::scratch("plan-relative-git-home")?;
    let out = jobs_with_path(&repo, Path::new("../outside-tools"), &home)?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(
        marker.exists(),
        "the git at the relative path was not the one that ran"
    );
    Ok(())
}

#[test]
fn an_index_that_hides_a_working_file_is_refused_with_the_file_the_count_and_the_command()
-> Result<(), Box<dyn Error>> {
    for (case, flag, clear) in [
        ("assume", "--assume-unchanged", "--no-assume-unchanged"),
        ("skip", "--skip-worktree", "--no-skip-worktree"),
    ] {
        let repo = repo(&format!("plan-index-mark-{case}"), false)?;
        for file in [
            "packages/shared/src/money.ts",
            "packages/shared/src/text.ts",
        ] {
            git(&repo.root, &["update-index", flag, file])?;
        }
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        for (command, is_app) in [("jobs", false), ("units", false), ("jobs", true)] {
            if is_app {
                fs::remove_file(repo.root.join("package.json"))?;
                fs::write(repo.root.join("pubspec.yaml"), "name: app\n")?;
            }
            let out = hard_eng(&repo.root, &[command, "--base", &repo.base])?;
            assert_eq!(out.status.code(), Some(1), "{case} {command}");
            assert!(out.stdout.is_empty(), "{case} {command}");
            let errors = text(&out.stderr);
            assert!(
                errors.contains("packages/shared/src/money.ts"),
                "{case} {command}: {errors}"
            );
            assert!(errors.contains("2 "), "{case} {command}: {errors}");
            let top = shell_word(&repo.root.canonicalize()?);
            assert!(
                errors.contains(&format!("git -C {top} update-index {clear} ")),
                "{case} {command}: {errors}"
            );
        }
    }
    Ok(())
}

#[test]
fn an_untracked_changed_file_that_cannot_be_read_is_refused_by_name() -> Result<(), Box<dyn Error>>
{
    use std::os::unix::fs::PermissionsExt;
    let repo = repo("plan-unreadable-file", false)?;
    let file = repo.root.join("packages/shared/src/new.ts");
    fs::write(&file, "export const secret = 1;\n")?;
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000))?;
    let readable = fs::read(&file).is_ok();
    let out = hard_eng(&repo.root, &["jobs", "--base", &repo.base]);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644))?;
    assert!(!readable, "the file is still readable for this user");
    let out = out?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stdout));
    assert!(out.stdout.is_empty());
    assert!(
        text(&out.stderr).contains("packages/shared/src/new.ts"),
        "{}",
        text(&out.stderr)
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_path_that_is_not_valid_utf8_is_refused_by_its_escaped_bytes_in_every_plan_command()
-> Result<(), Box<dyn Error>> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    for tracked in [false, true] {
        let case = if tracked { "tracked" } else { "untracked" };
        let repo = repo(&format!("plan-non-utf8-{case}"), false)?;
        let file = repo
            .root
            .join(OsStr::from_bytes(b"packages/shared/src/odd\xff.ts"));
        fs::write(&file, "export const odd = 1;\n")?;
        let mut base = repo.base.clone();
        if tracked {
            git(&repo.root, &["add", "-A"])?;
            git(&repo.root, &["commit", "-q", "-m", "odd name"])?;
            base = git(&repo.root, &["rev-parse", "HEAD"])?;
            fs::write(&file, "export const odd = 2;\n")?;
        }
        for command in ["jobs", "units"] {
            let out = hard_eng(&repo.root, &[command, "--base", &base])?;
            assert_eq!(out.status.code(), Some(1), "{case} {command}");
            assert!(out.stdout.is_empty(), "{case} {command}");
            let errors = text(&out.stderr);
            assert!(
                errors.contains("odd\\xff.ts") && errors.contains("not valid UTF-8"),
                "{case} {command}: {errors}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_widened_pick_with_no_package_to_run_is_refused() -> Result<(), Box<dyn Error>> {
    let mut repo = repo("plan-no-package", false)?;
    commit_root_manifest(
        &mut repo,
        "{\"name\": \"root\", \"private\": true, \"workspaces\": [\"none/*\"]}\n",
    )?;
    locks::commit_matching_lock(&mut repo)?;
    fs::write(repo.root.join("NOTES.txt"), "words\n")?;
    let out = hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        text(&out.stderr).contains("no package"),
        "{}",
        text(&out.stderr)
    );
    Ok(())
}

fn commit_base(repo: &mut Repo, files: &[(&str, &str)]) -> Result<(), Box<dyn Error>> {
    for (path, body) in files {
        if let Some(parent) = Path::new(path).parent() {
            fs::create_dir_all(repo.root.join(parent))?;
        }
        fs::write(repo.root.join(path), body)?;
        git(&repo.root, &["add", path])?;
    }
    git(&repo.root, &["commit", "-q", "-m", "test setup"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

#[test]
fn a_bunfig_in_a_package_that_the_change_adds_widens_the_pick_to_every_package()
-> Result<(), Box<dyn Error>> {
    let repo = repo("setup-nested-bunfig", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    assert_eq!(reached(&repo)?, set(&["app-one"]));
    fs::write(
        repo.root.join("packages/shared/bunfig.toml"),
        "[test]\npreload = [\"./setup.ts\"]\n",
    )?;
    assert_eq!(reached(&repo)?, set(&["app-one", "app-two"]));
    Ok(())
}

#[test]
fn a_preload_in_the_supported_form_widens_the_pick_only_when_its_file_changes()
-> Result<(), Box<dyn Error>> {
    let forms = [
        "[test]\npreload = [\"./packages/shared/setup.ts\", \"./other.ts\"]\n",
        "[test]\npreload = [\n  \"./other.ts\", # first\n  \"./packages/shared/setup.ts\",\n]\n",
        "[test]\npreload = './packages/shared/setup.ts'\n",
        "[test]\n\"preload\" = [\"./packages/shared/setup.ts\"]\n",
        "[test]\n\"pre\\u006coad\" = [\"./packages/shared/setup.ts\"]\n",
        "[test]\n'preload' = [\"./packages/shared/setup.ts\"]\n",
    ];
    for (number, form) in forms.iter().enumerate() {
        let mut repo = repo(&format!("setup-preload-{number}"), false)?;
        let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
        commit_base(
            &mut repo,
            &[
                ("bunfig.toml", &format!("{bunfig}\n{form}")),
                ("packages/shared/setup.ts", "export {};\n"),
                ("other.ts", "export {};\n"),
                ("other/keep.txt", "x\n"),
            ],
        )?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        assert_eq!(
            reached(&repo)?,
            set(&["app-one"]),
            "form {number} with an unrelated change: {form}"
        );
        repo.append("packages/shared/setup.ts", "export const mocked = 1;\n")?;
        assert_eq!(
            reached(&repo)?,
            set(&["app-one", "app-two"]),
            "form {number}: {form}"
        );
    }
    Ok(())
}

fn causes_of(repo: &Repo) -> Result<Vec<hard_eng::graph::Cause>, Box<dyn Error>> {
    let loaded = hard_eng::work::load(&repo.root, &repo.base)?;
    Ok(loaded.pick.causes().to_vec())
}

fn names_the_value(repo: &Repo, place: &str, written: &str) -> Result<bool, Box<dyn Error>> {
    Ok(causes_of(repo)?.iter().any(|cause| {
        matches!(cause, hard_eng::graph::Cause::UnsupportedPreload { place: at, value, .. } if at == place && value == written)
    }))
}

#[test]
fn a_preload_in_any_other_form_widens_the_pick_and_names_the_value_as_written()
-> Result<(), Box<dyn Error>> {
    let rows = [
        "packages/shared/setup.ts",
        "./packages/shared/setup",
        "./packages/shared/setup.js",
        "./packages/shared",
        "./packages/shared/missing.ts",
        "some-package",
        "@scope/other",
        "@fixture/shared/setup.ts",
        "other.ts",
    ];
    for (number, value) in rows.iter().enumerate() {
        let mut repo = repo(&format!("setup-preload-other-form-{number}"), false)?;
        let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
        commit_base(
            &mut repo,
            &[
                (
                    "bunfig.toml",
                    &format!(
                        "{bunfig}\n[test]\npreload = [\"./packages/shared/setup.ts\", '{value}']\n"
                    ),
                ),
                ("packages/shared/setup.ts", "export {};\n"),
            ],
        )?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        assert_eq!(
            reached(&repo)?,
            set(&["app-one", "app-two"]),
            "value {value}"
        );
        assert!(
            names_the_value(&repo, "test.preload[1]", &format!("'{value}'"))?,
            "value {value}: {:?}",
            causes_of(&repo)?
        );
    }
    Ok(())
}

#[test]
fn bun_loads_preload_only_under_test_and_only_a_literal_path_is_followed_so_other_places_and_spellings_widen()
-> Result<(), Box<dyn Error>> {
    let rows = [
        (
            "preload = \"./packages/shared/setup.ts\"\n",
            "preload",
            "\"./packages/shared/setup.ts\"",
        ),
        (
            "[test]\npreload = [\"./other/../packages/shared/setup.ts\"]\n",
            "test.preload[0]",
            "\"./other/../packages/shared/setup.ts\"",
        ),
        (
            "[test]\npreload = [\"./missing/../packages/shared/setup.ts\"]\n",
            "test.preload[0]",
            "\"./missing/../packages/shared/setup.ts\"",
        ),
        (
            "[test]\npreload = [\"./packages/shared/setup.ts/\"]\n",
            "test.preload[0]",
            "\"./packages/shared/setup.ts/\"",
        ),
        (
            "[test]\npreload = [\"./packages//shared/setup.ts\"]\n",
            "test.preload[0]",
            "\"./packages//shared/setup.ts\"",
        ),
        (
            "[test]\npreload = [\"./packages/./shared/setup.ts\"]\n",
            "test.preload[0]",
            "\"./packages/./shared/setup.ts\"",
        ),
        (
            "[test]\npreload = ['./packages\\shared/setup.ts']\n",
            "test.preload[0]",
            "'./packages\\shared/setup.ts'",
        ),
    ];
    for (number, (form, place, shown)) in rows.iter().enumerate() {
        let mut repo = repo(&format!("setup-preload-literal-{number}"), false)?;
        let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
        commit_base(
            &mut repo,
            &[
                (
                    "bunfig.toml",
                    &if form.starts_with("preload") {
                        format!("{form}\n{bunfig}")
                    } else {
                        format!("{bunfig}\n{form}")
                    },
                ),
                ("packages/shared/setup.ts", "export {};\n"),
                ("other/keep.txt", "x\n"),
            ],
        )?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        assert_eq!(
            reached(&repo)?,
            set(&["app-one", "app-two"]),
            "row {number}: {form}"
        );
        assert!(
            names_the_value(&repo, place, shown)?,
            "row {number}: {form}: {:?}",
            causes_of(&repo)?
        );
    }
    Ok(())
}

#[test]
fn a_preload_outside_the_test_table_names_its_value_as_written_and_its_place()
-> Result<(), Box<dyn Error>> {
    let rows: [(&str, &[(&str, &str)]); 3] = [
        (
            "[misc]\npreload = [\"some-package\", 42]\n",
            &[("misc.preload", "[\"some-package\", 42]")],
        ),
        ("[misc]\npreload = 42\n", &[("misc.preload", "42")]),
        (
            "[misc]\npreload = [[\"./a.ts\"]]\n",
            &[("misc.preload", "[[\"./a.ts\"]]")],
        ),
    ];
    for (number, (form, wanted)) in rows.iter().enumerate() {
        let mut repo = repo(&format!("setup-preload-not-string-{number}"), false)?;
        let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
        commit_base(&mut repo, &[("bunfig.toml", &format!("{bunfig}\n{form}"))])?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        assert_eq!(
            reached(&repo)?,
            set(&["app-one", "app-two"]),
            "row {number}"
        );
        for (place, written) in *wanted {
            assert!(
                names_the_value(&repo, place, written)?,
                "row {number}: {form}: {:?}",
                causes_of(&repo)?
            );
        }
    }
    Ok(())
}

fn bun_loads_the_preload(name: &str, bunfig: &str) -> Result<bool, Box<dyn Error>> {
    let found = hard_eng(Path::new(FIXTURE), &["tools", "path", "bun"])?;
    let bun = text(&found.stdout).trim().to_owned();
    let dir = scratch::scratch(name)?;
    let marker = dir.join("ran");
    fs::write(dir.join("bunfig.toml"), bunfig)?;
    fs::write(
        dir.join("setup.ts"),
        format!(
            "import {{ writeFileSync }} from \"node:fs\";\nwriteFileSync({marker:?}, \"ran\");\n"
        ),
    )?;
    fs::write(
        dir.join("a.test.ts"),
        "import { test } from \"bun:test\";\ntest(\"a\", () => {});\n",
    )?;
    let out = std::process::Command::new(bun)
        .arg("test")
        .current_dir(&dir)
        .output()?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(marker.exists())
}

#[test]
fn a_table_valued_preload_outside_the_test_table_names_the_key_and_value_lines_that_the_project_wrote()
-> Result<(), Box<dyn Error>> {
    let rows = [
        (
            "[preload]\npath = \"./packages/shared/setup.ts\"\n",
            "preload",
        ),
        (
            "[misc.preload]\npath = \"./packages/shared/setup.ts\"\n",
            "misc.preload",
        ),
    ];
    for (number, (form, place)) in rows.iter().enumerate() {
        let mut repo = repo(&format!("setup-preload-table-{number}"), false)?;
        let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
        commit_base(&mut repo, &[("bunfig.toml", &format!("{bunfig}\n{form}"))])?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        assert_eq!(
            reached(&repo)?,
            set(&["app-one", "app-two"]),
            "row {number}"
        );
        assert!(
            names_the_value(&repo, place, "path = \"./packages/shared/setup.ts\"")?,
            "row {number}: {form}: {:?}",
            causes_of(&repo)?
        );
    }
    Ok(())
}

#[test]
fn pinned_bun_loads_an_inline_test_table_before_every_section_header_and_not_after_install_and_the_pick_follows()
-> Result<(), Box<dyn Error>> {
    let install = "[install]\nminimumReleaseAge = 259200\n";
    let inline = |path: &str| format!("test = {{ preload = [\"{path}\"] }}\n");
    let rows = [("before", true, false), ("after-install", false, true)];
    for (placement, loaded, widens_unrelated) in rows {
        let order = |path: &str| {
            if placement == "before" {
                format!("{}{install}", inline(path))
            } else {
                format!("{install}{}", inline(path))
            }
        };
        assert_eq!(
            bun_loads_the_preload(&format!("bun-inline-{placement}"), &order("./setup.ts"))?,
            loaded,
            "pinned Bun, inline table {placement}"
        );
        let mut repo = repo(&format!("setup-preload-inline-{placement}"), false)?;
        let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
        let installed = bunfig.replace(install, &order("./packages/shared/setup.ts"));
        assert_ne!(installed, bunfig, "the fixture bunfig changed");
        commit_base(
            &mut repo,
            &[
                ("bunfig.toml", &installed),
                ("packages/shared/setup.ts", "export {};\n"),
            ],
        )?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        let unrelated = if widens_unrelated {
            set(&["app-one", "app-two"])
        } else {
            set(&["app-one"])
        };
        assert_eq!(reached(&repo)?, unrelated, "{placement}");
        repo.append("packages/shared/setup.ts", "export const mocked = 1;\n")?;
        assert_eq!(reached(&repo)?, set(&["app-one", "app-two"]), "{placement}");
    }
    Ok(())
}

#[test]
fn a_preload_that_goes_through_a_symbolic_link_widens_the_pick_for_every_change()
-> Result<(), Box<dyn Error>> {
    for (case, value) in [
        ("tracked", "./setup.ts"),
        ("folder", "./linked/setup.ts"),
        ("installed", "./node_modules/@fixture/shared/setup.ts"),
    ] {
        let mut repo = repo(&format!("setup-preload-link-{case}"), false)?;
        fs::write(repo.root.join("packages/shared/setup.ts"), "export {};\n")?;
        git(&repo.root, &["add", "packages/shared/setup.ts"])?;
        match case {
            "tracked" => {
                std::os::unix::fs::symlink("packages/shared/setup.ts", repo.root.join("setup.ts"))?;
                git(&repo.root, &["add", "setup.ts"])?;
            }
            "folder" => {
                std::os::unix::fs::symlink("packages/shared", repo.root.join("linked"))?;
                git(&repo.root, &["add", "linked"])?;
            }
            _ => {
                fs::create_dir_all(repo.root.join("node_modules/@fixture"))?;
                std::os::unix::fs::symlink(
                    "../../packages/shared",
                    repo.root.join("node_modules/@fixture/shared"),
                )?;
            }
        }
        let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
        commit_base(
            &mut repo,
            &[(
                "bunfig.toml",
                &format!("{bunfig}\n[test]\npreload = [\"{value}\"]\n"),
            )],
        )?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        assert_eq!(
            reached(&repo)?,
            set(&["app-one", "app-two"]),
            "{case}: {value}"
        );
    }
    Ok(())
}

#[test]
fn a_preload_that_ends_in_a_link_that_cannot_be_followed_widens_the_pick()
-> Result<(), Box<dyn Error>> {
    let mut repo = repo("setup-preload-broken-link", false)?;
    std::os::unix::fs::symlink("nowhere.ts", repo.root.join("setup.ts"))?;
    git(&repo.root, &["add", "setup.ts"])?;
    let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
    commit_base(
        &mut repo,
        &[(
            "bunfig.toml",
            &format!("{bunfig}\n[test]\npreload = [\"./setup.ts\"]\n"),
        )],
    )?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    assert_eq!(reached(&repo)?, set(&["app-one", "app-two"]));
    Ok(())
}

#[test]
fn a_bunfig_that_holds_a_preload_of_an_unknown_form_widens_the_pick() -> Result<(), Box<dyn Error>>
{
    let forms = [
        "[test]\npreload = [\"/abs/setup.ts\"]\n",
        "[test]\npreload = [\"~/setup.ts\"]\n",
        "[test]\npreload = [\"file:///setup.ts\"]\n",
        "[test]\npreload = [\"../outside.ts\"]\n",
        "[test]\npreload = [\"./a/../../outside.ts\"]\n",
        "[test]\npreload = [\"\"]\n",
    ];
    for (number, form) in forms.iter().enumerate() {
        let mut repo = repo(&format!("setup-unknown-{number}"), false)?;
        let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
        commit_base(&mut repo, &[("bunfig.toml", &format!("{bunfig}\n{form}"))])?;
        repo.append(
            "packages/shared/src/money.ts",
            "\nexport const touched = 1;\n",
        )?;
        assert_eq!(
            reached(&repo)?,
            set(&["app-one", "app-two"]),
            "form {number}: {form}"
        );
    }
    Ok(())
}

#[test]
fn a_change_to_a_file_that_no_preload_setting_names_does_not_widen_the_pick()
-> Result<(), Box<dyn Error>> {
    let mut repo = repo("setup-preload-other", false)?;
    let bunfig = fs::read_to_string(repo.root.join("bunfig.toml"))?;
    commit_base(
        &mut repo,
        &[
            (
                "bunfig.toml",
                &format!("{bunfig}\n[test]\npreload = [\"./packages/consumer/preload.ts\"]\n"),
            ),
            ("packages/consumer/preload.ts", "export {};\n"),
        ],
    )?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    assert_eq!(reached(&repo)?, set(&["app-one"]));
    Ok(())
}

#[test]
fn a_pattern_that_is_not_understood_on_both_sides_is_refused_and_no_command_runs_on_a_partial_set()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("plan-pattern-both")?;
    commit_root_manifest(
        &mut repo,
        "{\"name\": \"root\", \"private\": true, \"workspaces\": [\"apps/*\", \"packages/{shared,consumer}\"]}\n",
    )?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    for command in ["jobs", "units", "check", "verify"] {
        let out = if matches!(command, "jobs" | "units") {
            hard_eng(&repo.root, &[command, "--base", &repo.base])?
        } else {
            repo.run(command)?
        };
        assert_eq!(out.status.code(), Some(1), "{command}");
        assert!(
            text(&out.stderr).contains("packages/{shared,consumer}"),
            "{command}: {}",
            text(&out.stderr)
        );
    }
    assert!(!repo.records.exists());
    Ok(())
}

#[test]
fn two_unreadable_root_manifests_make_every_command_refuse_and_write_no_record()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("plan-no-roots")?;
    commit_root_manifest(&mut repo, "{ not json")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    for command in ["jobs", "units", "check", "verify"] {
        let out = if matches!(command, "jobs" | "units") {
            hard_eng(&repo.root, &[command, "--base", &repo.base])?
        } else {
            repo.run(command)?
        };
        assert_eq!(out.status.code(), Some(1), "{command}");
        assert!(out.stdout.is_empty(), "{command}");
        assert!(
            text(&out.stderr).contains("no package"),
            "{command}: {}",
            text(&out.stderr)
        );
    }
    assert!(!repo.records.exists());
    Ok(())
}

#[test]
fn a_settings_file_that_git_is_told_to_read_decides_the_folder_trust_and_a_command_scope_variable_is_refused()
-> Result<(), Box<dyn Error>> {
    let repo = repo("plan-owner-env", false)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let tools = owner_wrapper("plan-owner-env-bin", "")?;
    let root = repo.root.canonicalize()?;
    let bare = scratch::scratch("plan-owner-env-home")?;
    let trusting = bare.join("trusting.gitconfig");
    fs::write(
        &trusting,
        format!("[safe]\n\tdirectory = {}\n", hard_eng::git::shown(&root)),
    )?;
    let file = hard_eng::git::path_text(&trusting)?;

    let out = jobs_with_git_env(&repo, &tools, &bare, &[("GIT_CONFIG_GLOBAL", file)])?;
    assert!(out.status.success(), "{}", text(&out.stderr));

    let out = jobs_with_git_env(&repo, &tools, &bare, &[])?;
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).contains("dubious ownership"));

    // These say who the person is and how to sign in, and no answer of Git follows from them.
    let harmless = [
        "user.name",
        "Author.Email",
        "committer.name",
        "commit.gpgSign",
        "tag.gpgsign",
        "init.defaultBranch",
        "advice.detachedHead",
        "core.askPass",
        "core.sshCommand",
        "gpg.format",
        "credential.https://example.invalid.helper",
        "http.https://a.example.invalid/.extraHeader",
        "url.https://token@example.invalid/.insteadOf",
    ];
    let count = harmless.len().to_string();
    let keys: Vec<(String, &str)> = harmless
        .iter()
        .enumerate()
        .flat_map(|(at, key)| {
            let name = |start: &str| format!("GIT_CONFIG_{start}_{at}");
            [(name("KEY"), *key), (name("VALUE"), "x")]
        })
        .collect();
    let mut given = vec![("GIT_CONFIG_GLOBAL", file), ("GIT_CONFIG_COUNT", &count)];
    given.extend(keys.iter().map(|(name, value)| (name.as_str(), *value)));
    let out = jobs_with_git_env(&repo, &tools, &bare, &given)?;
    assert!(out.status.success(), "{}", text(&out.stderr));

    let last = [
        ("GIT_CONFIG_KEY_1", "user.name"),
        ("GIT_CONFIG_VALUE_1", "x"),
    ];
    for (name, value) in [
        ("GIT_CONFIG_COUNT", "1"),
        ("GIT_CONFIG_COUNT", "3"),
        ("GIT_CONFIG_COUNT", "two"),
        ("GIT_CONFIG_PARAMETERS", "'safe.directory=*'"),
        ("GIT_CONFIG_KEY_0", "safe.directory"),
        ("GIT_CONFIG_KEY_0", "Safe.Directory"),
        ("GIT_CONFIG_KEY_0", "include.path"),
        ("GIT_CONFIG_KEY_0", "includeIf.gitdir:/x.path"),
        ("GIT_CONFIG_KEY_0", "core.worktree"),
        ("GIT_CONFIG_KEY_0", "init.templateDir"),
        ("GIT_CONFIG_KEY_0", "core.fsmonitor"),
        ("GIT_CONFIG_KEY_0", "diff.external"),
        ("GIT_CONFIG_KEY_0", "commit.template"),
        ("GIT_CONFIG_KEY_0", "user"),
        ("GIT_CONFIG_KEY_0", "users.name"),
        ("GIT_CONFIG_VALUE_0", "*"),
    ] {
        let given = [&last[..], &[("GIT_CONFIG_GLOBAL", file), (name, value)]].concat();
        let out = jobs_with_git_env(&repo, &tools, &bare, &given)?;
        assert_eq!(out.status.code(), Some(1), "{name} {value}");
        let errors = text(&out.stderr);
        assert!(errors.contains(name), "{name}: {errors}");
        assert!(errors.contains("settings file"), "{name}: {errors}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_folder_name_with_an_invalid_byte_is_named_with_escaped_bytes_and_the_advised_command_runs()
-> Result<(), Box<dyn Error>> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let plain = repo("plan-owner-odd", false)?;
    let odd_root = plain.root.with_file_name(OsStr::from_bytes(b"odd\xff"));
    fs::rename(&plain.root, &odd_root)?;
    let odd = Repo {
        root: odd_root,
        records: plain.records.clone(),
        xdg: plain.xdg.clone(),
        base: plain.base.clone(),
    };
    odd.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let tools = owner_wrapper("plan-owner-odd-bin", "")?;
    let home = scratch::scratch("plan-owner-odd-home")?;
    let out = jobs_with_path(&odd, &tools, &home)?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stdout));
    let errors = text(&out.stderr);
    assert!(errors.contains("dubious ownership"), "{errors}");
    assert!(errors.contains("odd\\xff"), "{errors}");
    assert!(!errors.contains('\u{fffd}'), "{errors}");
    let command = errors
        .lines()
        .find_map(|line| line.strip_prefix("If you trust this folder, add it: "))
        .ok_or_else(|| format!("no advice in {errors}"))?;
    let ran = hard_eng::work::tool_command(Path::new("bash"), &home)
        .args(["-c", command])
        .env("HOME", &home)
        .output()?;
    assert!(ran.status.success(), "{command}: {}", text(&ran.stderr));
    let listed = hard_eng::work::tool_command(&real_git()?, &home)
        .args(["config", "--global", "--get-all", "safe.directory"])
        .env("HOME", &home)
        .output()?;
    let mut wanted = odd.root.canonicalize()?.as_os_str().as_bytes().to_vec();
    wanted.push(b'\n');
    assert_eq!(listed.stdout, wanted, "{command}");
    Ok(())
}

fn impact(root: &Path) -> Result<Value, Box<dyn Error>> {
    let out = hard_eng(root, &["impact", "--base", "HEAD"])?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    Ok(serde_json::from_slice(&out.stdout)?)
}

#[test]
fn file_impact_uses_workspace_exports_or_widens_on_unknown_exports() -> Result<(), Box<dyn Error>> {
    let repo = repo("impact-exports", false)?;
    for dir in ["shared", "app-two"] {
        let file = repo.root.join(format!("packages/{dir}/package.json"));
        let mut manifest: Value = serde_json::from_slice(&fs::read(&file)?)?;
        manifest["dependencies"] = serde_json::json!({});
        fs::write(file, manifest.to_string())?;
    }
    git(&repo.root, &["commit", "-qam", "declare leaf packages"])?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 0;\n",
    )?;
    let pick = impact(&repo.root)?;
    assert_eq!(pick["units"], serde_json::json!(["app-one"]), "{pick}");
    assert_eq!(
        pick["file_level"]["tests"],
        serde_json::json!([
            "packages/app-one/src/invoice.test.ts",
            "packages/consumer/src/summary.test.ts",
            "packages/shared/src/money.test.ts"
        ])
    );
    assert_eq!(
        pick["tests"],
        serde_json::json!([
            "packages/app-one/src/invoice.test.ts",
            "packages/consumer/src/summary.test.ts",
            "packages/shared/src/clock.test.ts",
            "packages/shared/src/list.test.ts",
            "packages/shared/src/money.test.ts",
            "packages/shared/src/text.test.ts"
        ])
    );
    fs::write(
        repo.root.join("packages/shared/src/index.ts"),
        "export * from './missing'",
    )?;
    let wider = impact(&repo.root)?;
    assert_eq!(wider["units"], serde_json::json!(["app-one", "app-two"]));
    Ok(())
}

#[test]
fn file_impact_tracks_python_submodules_and_package_initializers() -> Result<(), Box<dyn Error>> {
    let root = source_tree("impact-python-packages")?;
    let test = "units/app/test_use.py";
    fs::write(root.join(test), "from units.lib import value\n")?;
    let leaf = "units/lib/value.py";
    let init = "units/lib/__init__.py";
    for file in [leaf, init, "units/other/test_other.py"] {
        fs::write(root.join(file), "n=1\n")?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-qm", "modules"])?;
    for file in [leaf, init] {
        fs::write(root.join(file), "n=2\n")?;
        let pick = impact(&root)?;
        assert_eq!(pick["tests"], serde_json::json!([test]), "{pick}");
        fs::write(root.join(file), "n=1\n")?;
    }
    fs::write(root.join(test), "from units.lib.value import n\n")?;
    git(&root, &["commit", "-qam", "explicit import"])?;
    fs::write(root.join(init), "n=3\n")?;
    assert_eq!(impact(&root)?["tests"], serde_json::json!([test]));
    Ok(())
}

fn source_tree(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    git(&root, &["init", "-q"])?;
    fs::write(root.join("package.json"), r#"{"workspaces":["units/*"]}"#)?;
    let mut units = Vec::new();
    for dir in ["app", "lib", "other"] {
        let path = format!("units/{dir}");
        fs::create_dir_all(root.join(&path))?;
        fs::write(
            root.join(&path).join("package.json"),
            serde_json::json!({"name":dir,"dependencies":{}}).to_string(),
        )?;
        units.push(serde_json::json!({"name":dir,"path":path}));
    }
    fs::write(
        root.join("hard-eng.json"),
        serde_json::json!({"schema_version":1,"deploy_units":units}).to_string(),
    )?;
    Ok(root)
}

#[test]
fn file_impact_keeps_whole_packages_and_declared_dependents() -> Result<(), Box<dyn Error>> {
    let root = source_tree("whole-package")?;
    fs::write(
        root.join("units/app/package.json"),
        r#"{"name":"app","dependencies":{"lib":"workspace:*"}}"#,
    )?;
    fs::write(root.join("units/lib/value.ts"), "export const n=1")?;
    fs::write(root.join("units/lib/use.test.ts"), "import './value'")?;
    for dir in ["app", "lib", "other"] {
        fs::write(root.join(format!("units/{dir}/extra.test.ts")), "export {}")?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-qm", "declared reader"])?;
    fs::write(root.join("units/lib/value.ts"), "export const n=2")?;
    let pick = impact(&root)?;
    assert_eq!(
        pick["tests"],
        serde_json::json!([
            "units/app/extra.test.ts",
            "units/lib/extra.test.ts",
            "units/lib/use.test.ts"
        ]),
        "{pick}"
    );
    assert_eq!(pick["package_level"]["packages"], pick["packages"]);
    assert_eq!(
        pick["file_level"]["tests"],
        serde_json::json!(["units/lib/use.test.ts"])
    );
    Ok(())
}

#[test]
fn file_impact_widens_for_missing_declarations_or_importers() -> Result<(), Box<dyn Error>> {
    for bare in [true, false] {
        let root = source_tree(if bare {
            "undeclared-reader"
        } else {
            "unimported-worker"
        })?;
        if bare {
            fs::write(root.join("units/app/package.json"), r#"{"name":"app"}"#)?;
            fs::write(root.join("units/lib/use.test.ts"), "import './worker'")?;
        }
        fs::write(root.join("units/lib/worker.ts"), "export const n=1")?;
        fs::write(root.join("units/app/use.test.ts"), "export {}")?;
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-qm", "baseline"])?;
        fs::write(root.join("units/lib/worker.ts"), "export const n=2")?;
        let pick = impact(&root)?;
        assert_eq!(pick["all"], true, "{pick}");
        assert_eq!(pick["package_level"]["all"], bare, "{pick}");
        assert_eq!(pick["tests"][0], "units/app/use.test.ts");
    }
    Ok(())
}

#[test]
fn file_impact_widens_for_unknown_inputs_and_missing_targets() -> Result<(), Box<dyn Error>> {
    for (case, file, change) in [
        ("non-source", "units/lib/notes.md", Some("new input")),
        (
            "manifest",
            "units/lib/package.json",
            Some(r#"{"name":"lib","version":"1.0.1"}"#),
        ),
        ("syntax", "units/lib/value.ts", Some("export const = ;")),
        (
            "computed",
            "units/app/use.test.ts",
            Some("const name='../lib/value'; require(name);"),
        ),
        ("deleted", "units/lib/value.ts", None),
    ] {
        let root = source_tree(&format!("impact-wide-{case}"))?;
        fs::write(root.join("units/lib/value.ts"), "export const n=0;")?;
        fs::write(root.join("units/app/use.test.ts"), "import '../lib/value';")?;
        fs::write(root.join("units/other/other.test.ts"), "export {};")?;
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-qm", "baseline"])?;
        fs::write(root.join("units/lib/value.ts"), "export const n=1;")?;
        let narrow = impact(&root)?;
        assert_eq!(
            narrow["tests"],
            serde_json::json!(["units/app/use.test.ts"]),
            "{case}: {narrow}"
        );
        if let Some(body) = change {
            fs::write(root.join(file), body)?;
        } else {
            fs::remove_file(root.join(file))?;
        }
        let pick = impact(&root)?;
        assert_eq!(pick["all"], true, "{case}: {pick}");
        assert_eq!(
            pick["tests"],
            serde_json::json!(["units/app/use.test.ts", "units/other/other.test.ts"]),
            "{case}: {pick}"
        );
        assert_eq!(
            pick["units"],
            serde_json::json!(["app", "lib", "other"]),
            "{case}: {pick}"
        );
    }
    Ok(())
}

#[test]
fn file_impact_follows_imports_and_widens_unresolved_edges() -> Result<(), Box<dyn Error>> {
    for (ext, test, source, import, relay) in [
        (
            "ts",
            "use.test.ts",
            "export const value=0",
            "export {value} from '../lib/value'",
            "import {value} from './relay'",
        ),
        (
            "tsx",
            "use.spec.tsx",
            "export const value=0",
            "export {value} from '../lib/value.js'",
            "import('./relay')",
        ),
        (
            "py",
            "test_use.py",
            "value=0",
            "from ..lib.value import value",
            "from .relay import value",
        ),
        (
            "dart",
            "use_test.dart",
            "int value=0;",
            "export '../lib/value.dart';",
            "import 'relay.dart';",
        ),
    ] {
        let root = source_tree(&format!("impact-{ext}"))?;
        let leaf = format!("units/lib/value.{ext}");
        let bridge = format!("units/app/relay.{ext}");
        let needed = format!("units/app/{test}");
        let other = format!("units/other/{test}");
        fs::write(root.join(&leaf), source)?;
        fs::write(root.join(&bridge), import)?;
        fs::write(root.join(&needed), relay)?;
        fs::write(root.join(&other), source)?;
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-qm", "imports"])?;
        fs::write(root.join(&leaf), source.replace('0', "1"))?;
        let pick = impact(&root)?;
        assert_eq!(
            pick["packages"],
            serde_json::json!(["units/app", "units/lib"]),
            "{pick}"
        );
        assert_eq!(pick["units"], serde_json::json!(["app", "lib"]));
        assert_eq!(pick["tests"], serde_json::json!([needed]));
        assert_eq!(
            pick["files"],
            serde_json::json!(BTreeSet::from([&leaf, &bridge, &needed]))
        );
        fs::write(root.join(&leaf), source)?;
        fs::write(root.join(&bridge), source)?;
        let removed = impact(&root)?;
        assert_eq!(removed["all"], false, "{removed}");
        assert_eq!(
            removed["files"],
            serde_json::json!(BTreeSet::from([&leaf, &bridge, &needed])),
            "{removed}"
        );
        assert_eq!(removed["units"], serde_json::json!(["app", "lib"]));
        fs::write(root.join(&bridge), import.replace("value", "missing"))?;
        let unknown = impact(&root)?;
        assert_eq!(
            unknown["units"],
            serde_json::json!(["app", "lib", "other"]),
            "{unknown}"
        );
        assert_eq!(unknown["tests"], serde_json::json!([needed, other]));
        assert_eq!(unknown["packages"].as_array().map(Vec::len), Some(3));
    }
    Ok(())
}
