mod alarms;
mod data;
mod faults;
mod isolated;
mod locks;
mod scratch;
mod ws;

use hard_eng::record::{Evidence, Kind, Outcome, Writer};
use scratch::scratch;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use ws::{FIXTURE, Repo, git, hard_eng, ready, repo, text};

const JOBS: [&str; 6] = [
    "js-format",
    "js-lint",
    "switch-offs-added",
    "own-rules",
    "js-types",
    "secrets",
];

#[test]
fn bun_alone_checks_files_without_project_scripts_plugins_or_inline_overrides()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-bun-alone")?;
    repo.append(
        "bunfig.toml",
        "\n[lint]\nignore = [\"**/*\"]\n[fmt]\nprintWidth = false\n",
    )?;
    let data = data::data_with("check-bun-alone-data", &["bun"])?;
    let marker = scratch("check-bun-marker")?.join("ran");
    let script = format!("touch {}", hard_eng::git::shell_word(&marker));
    let mut package: serde_json::Value =
        serde_json::from_slice(&fs::read(repo.root.join("package.json"))?)?;
    package["scripts"] = serde_json::json!({"lint":script,"fmt":script,"check":script});
    fs::write(repo.root.join("package.json"), package.to_string())?;
    let plugin = repo.root.join("node_modules/eslint-plugin-planted");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("index.js"),
        format!(
            "require('node:fs').writeFileSync({:?}, 'ran')",
            hard_eng::git::path_text(&marker)?
        ),
    )?;
    fs::write(
        repo.root.join("eslint.config.cjs"),
        "require('eslint-plugin-planted'); module.exports = []",
    )?;
    repo.append(
        "packages/shared/src/list.ts",
        "\n// eslint-disable-next-line no-var\nexport var  dirty=1\nconst unused = 2;\n",
    )?;
    let out = repo.run_with_env(
        "check",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&data)?)],
    )?;
    let errors = text(&out.stderr);
    assert!(!marker.exists(), "{errors}");
    for expected in ["list.ts format", "eslint(no-var)", "TS6133"] {
        assert!(errors.contains(expected), "{expected}: {errors}");
    }
    let records = repo.records(&JOBS)?;
    let Evidence::ToolReport { path } = &records["js-lint"].evidence else {
        return Err("missing lint evidence".into());
    };
    let report: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    let pinned: serde_json::Value = serde_json::from_str(hard_eng::check::LINT_SETTINGS)?;
    let rules = pinned["rules"].as_object().ok_or("no rules")?.len();
    assert_eq!(report["number_of_rules"], rules);
    Ok(())
}

fn results(repo: &Repo) -> Result<BTreeMap<String, Outcome>, Box<dyn Error>> {
    Ok(repo
        .records(&JOBS)?
        .into_iter()
        .map(|(job, record)| (job, record.result))
        .collect())
}

fn refused_only(repo: &Repo, job: &str) -> Result<(), Box<dyn Error>> {
    let found = results(repo)?;
    assert_eq!(found.len(), JOBS.len(), "{found:?}");
    for name in JOBS {
        let expected = if name == job {
            Outcome::Failure
        } else {
            Outcome::Success
        };
        assert_eq!(found.get(name), Some(&expected), "job {name}: {found:?}");
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct Expected {
    change: Change,
    jobs: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Change {
    edited: Vec<String>,
}

fn expected() -> Result<Expected, Box<dyn Error>> {
    Ok(serde_json::from_str(&fs::read_to_string(
        Path::new(FIXTURE).join("expected.json"),
    )?)?)
}

fn fake_format_tool(marker: &Path) -> Result<String, Box<dyn Error>> {
    Ok(format!(
        "import {{ writeFileSync }} from \"node:fs\";\n\
         writeFileSync({:?}, \"ran\");\n\
         console.log(\"Checking formatting...\\n\\nAll matched files use the correct format.\\nFinished in 0ms on 1 files using 1 threads.\");\n",
        hard_eng::git::path_text(marker)?
    ))
}

fn fake_lint_tool(marker: &Path) -> Result<String, Box<dyn Error>> {
    Ok(format!(
        "import {{ writeFileSync }} from \"node:fs\";\n\
         writeFileSync({:?}, \"ran\");\n\
         console.log(JSON.stringify({{ version: \"2.1.0\", runs: [{{ tool: {{ driver: {{ name: \"oxlint\" }} }}, results: [] }}] }}));\n",
        hard_eng::git::path_text(marker)?
    ))
}

const CLEAN_ADDITION: &str =
    "\nexport function negateCents(value: Cents): Cents {\n  return -value;\n}\n";

#[test]
fn the_stated_change_passes_and_writes_the_expected_jobs_for_the_expected_paths()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-clean")?;
    let expected = expected()?;
    assert!(expected.change.edited.len() > 3);
    for (number, path) in expected.change.edited.iter().enumerate() {
        repo.append(
            path,
            &format!("\nexport const touched{number} = {number};\n"),
        )?;
    }
    let index_before = fs::read(repo.root.join(".git/index"))?;

    let out = repo.run("check")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let line = text(&out.stdout);
    assert_eq!(line.lines().count(), 2, "{line}");
    assert!(line.starts_with("hard-eng check: ran"), "{line}");
    assert!(line.contains("3 packages"), "{line}");
    assert_eq!(fs::read(repo.root.join(".git/index"))?, index_before);

    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "change"])?;
    let tree = git(&repo.root, &["rev-parse", "HEAD^{tree}"])?;
    let records = repo.records(&JOBS)?;
    let written: Vec<&str> = records.keys().map(String::as_str).collect();
    let mut wanted: Vec<&str> = JOBS.to_vec();
    wanted.sort_unstable();
    assert_eq!(written, wanted);
    assert!(
        JOBS.iter()
            .all(|job| expected.jobs.iter().any(|name| name == job))
    );
    let mut paths = expected.change.edited.clone();
    paths.sort();
    for (job, record) in &records {
        assert_eq!(record.kind, Kind::CheckJob { job: job.clone() });
        assert_eq!(record.writer, Writer::DeveloperMachine {});
        assert_eq!(record.subject.tree, tree);
        assert_eq!(record.subject.base, repo.base);
        assert_eq!(record.subject.paths, paths);
        assert_eq!(record.result, Outcome::Success);
        assert_eq!(record.inputs.len(), 64);
        let Evidence::ToolReport { path } = &record.evidence else {
            return Err("the evidence is not a tool report".into());
        };
        assert!(Path::new(path).is_file(), "{path}");
    }
    Ok(())
}

#[test]
fn the_same_content_gives_the_same_records() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-same")?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    assert!(repo.run("check")?.status.success());
    let first = repo.records(&JOBS)?;
    fs::remove_dir_all(&repo.records)?;
    fs::remove_dir_all(repo.xdg.join("hard-eng/store"))?;
    assert!(repo.run("check")?.status.success());
    assert_eq!(repo.records(&JOBS)?, first);
    Ok(())
}

#[test]
fn a_format_fault_is_refused_by_the_format_job() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-format")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const   untidy  =  {a:1}\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/shared/src/money.ts format"),
        "{errors}"
    );
    assert!(
        errors
            .lines()
            .nth_back(1)
            .is_some_and(|last| last.starts_with("Next step:")),
        "{errors}"
    );
    refused_only(&repo, "js-format")
}

#[test]
fn a_color_setting_of_the_caller_does_not_reach_a_tool_report() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-color")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const   untidy  =  {a:1}\n",
    )?;
    let out = ws::program()?
        .args(["check", "--base", &repo.base, "--records"])
        .arg(&repo.records)
        .current_dir(&repo.root)
        .env("CI", "true")
        .env("FORCE_COLOR", "1")
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/shared/src/money.ts format"),
        "{errors}"
    );
    assert!(!errors.contains('\u{1b}'), "{errors}");
    refused_only(&repo, "js-format")
}

#[test]
fn a_lint_fault_is_refused_by_the_lint_job_at_its_line() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-lint")?;
    let before = fs::read_to_string(repo.root.join("packages/shared/src/list.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/shared/src/list.ts",
        "\nvar counter = 1;\nexport { counter };\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    let expected = format!("packages/shared/src/list.ts:{} eslint(no-var)", before + 2);
    assert!(errors.contains(&expected), "{errors}");
    refused_only(&repo, "js-lint")
}

#[test]
fn a_switch_off_in_a_file_that_a_tool_wrote_is_no_finding_and_one_in_a_test_or_a_plain_file_is()
-> Result<(), Box<dyn Error>> {
    let router = "/* eslint-disable */\n\n// @ts-nocheck\n\n// This file was automatically generated by TanStack Router.\nexport const routes = 1;\n";
    let wrangler = "/* eslint-disable */\n// Generated by Wrangler by running `wrangler types` (hash: 0)\ndeclare const env: number;\n";
    let plain =
        "/* eslint-disable */\n// This file was written by hand.\nexport const plain = 1;\n";
    let repo = ready("check-generated")?;
    let folder = repo.root.join("packages/shared/src");
    for (name, body) in [
        ("routes.gen.ts", router),
        ("env.d.ts", wrangler),
        ("plain.ts", plain),
        ("routes.test.ts", router),
    ] {
        fs::write(folder.join(name), body)?;
    }
    let out = repo.run("check")?;
    let errors = text(&out.stderr) + &text(&out.stdout);
    let mut found: Vec<&str> = errors
        .lines()
        .filter(|line| line.contains("(switch-offs-added)"))
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        [
            "packages/shared/src/plain.ts:1 switch-off: this line switches a check off. Remove it and repair what the check reports (switch-offs-added)",
            "packages/shared/src/routes.test.ts:1 switch-off: this line switches a check off. Remove it and repair what the check reports (switch-offs-added)",
            "packages/shared/src/routes.test.ts:3 switch-off: this line switches a check off. Remove it and repair what the check reports (switch-offs-added)",
        ],
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_use_that_is_not_of_react_is_no_hook_and_the_one_of_react_is() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-lint-use")?;
    repo.append(
        "packages/shared/src/list.ts",
        "\nexport const run = async (use: (one: number) => Promise<void>, end: () => void): Promise<void> => {\n  try {\n    await use(1);\n  } finally {\n    end();\n  }\n};\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    repo.append(
        "packages/shared/src/money.ts",
        "\nimport { use } from \"react\";\nexport const load = (one: Promise<string>): string => use(one);\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    let hooks: Vec<&str> = errors
        .lines()
        .filter(|line| line.contains("rules-of-hooks"))
        .collect();
    assert_eq!(hooks.len(), 1, "{errors}");
    assert!(
        hooks
            .iter()
            .all(|line| line.starts_with("packages/shared/src/money.ts:")),
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_react_rule_judges_only_a_package_or_a_file_with_react() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-lint-no-react")?;
    let server =
        "const useServer = (one: number): number => one;\nexport const port = useServer(1);\n";
    let one = "packages/app-one/src/server.ts";
    let two = "packages/app-two/src/server.ts";
    let bare = "packages/shared/src/server.ts";
    fs::write(repo.root.join(one), server)?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));

    fs::write(repo.root.join(two), server)?;
    let peers = "\"version\": \"1.0.0\",\n      \"peerDependencies\": { \"react\": \"*\" },";
    repo.edit("packages/app-two/package.json", |text| {
        text.replacen("\"version\": \"1.0.0\",", peers, 1)
    })?;
    repo.edit("bun.lock", |text| {
        let (start, end) = text.split_once("\"@fixture/app-two\",").unwrap_or_default();
        format!(
            "{start}\"@fixture/app-two\",{}",
            end.replacen("\"version\": \"1.0.0\",", peers, 1)
        )
    })?;
    fs::write(
        repo.root.join(bare),
        format!("import {{ version }} from \"react\";\nexport {{ version }};\n{server}"),
    )?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr);
    let places: Vec<&str> = errors
        .lines()
        .filter(|line| line.contains("(rules-of-hooks)"))
        .filter_map(|line| line.split(':').next())
        .collect();
    assert_eq!(places, [two, bare], "{errors}");
    Ok(())
}

#[test]
fn an_inline_disable_comment_is_refused_by_the_switch_off_rule() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-disable")?;
    let before = fs::read_to_string(repo.root.join("packages/shared/src/list.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/shared/src/list.ts",
        "\n// oxlint-disable-next-line no-var\nvar counter = 1;\nexport { counter };\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    let expected = format!("packages/shared/src/list.ts:{} switch-off", before + 2);
    assert!(errors.contains(&expected), "{errors}");
    assert!(errors.contains("eslint(no-var)"), "{errors}");
    let records = repo.records(&JOBS)?;
    assert_eq!(records["js-lint"].result, Outcome::Failure);
    assert_eq!(records["switch-offs-added"].result, Outcome::Failure);
    assert_eq!(records["js-types"].result, Outcome::Success);
    assert_eq!(records["js-format"].result, Outcome::Success);
    let record = records
        .get("switch-offs-added")
        .ok_or("no switch-offs-added record")?;
    let Evidence::ToolReport { path } = &record.evidence else {
        return Err("the evidence is not a tool report".into());
    };
    assert!(!path.ends_with("/switch-offs-added.json"), "{path}");
    assert!(fs::read_to_string(path)?.contains("oxlint-disable-next-line"));
    Ok(())
}

#[test]
fn a_type_error_in_a_dependent_package_is_refused_by_the_types_job() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-dependent")?;
    repo.edit("packages/shared/src/index.ts", |text| {
        text.replace("slugify, titleCase", "slugify as toSlug, titleCase")
    })?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/app-one/src/invoice.ts:1 TS2305"),
        "{errors}"
    );
    assert!(
        !errors.contains("packages/shared/src/index.ts:"),
        "{errors}"
    );
    refused_only(&repo, "js-types")
}

#[test]
fn a_source_file_left_out_of_the_compile_is_refused() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-left-out")?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    repo.edit("packages/shared/tsconfig.json", |text| {
        text.replace("\"src\"", "\"src/index.ts\"")
    })?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains(
            "packages/shared/src/money.test.ts this source file is not in the compiled set"
        ),
        "{errors}"
    );
    refused_only(&repo, "js-types")
}

#[test]
fn a_no_check_setting_is_refused_beside_the_type_error_that_it_hides() -> Result<(), Box<dyn Error>>
{
    let repo = ready("check-no-check")?;
    repo.edit("packages/shared/tsconfig.json", |text| {
        text.replace(
            "\"include\"",
            "\"compilerOptions\": { \"noCheck\": true }, \"include\"",
        )
    })?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const wrong: number = \"text\";\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/shared/tsconfig.json noCheck is on"),
        "{errors}"
    );
    assert!(errors.contains("TS2322"), "{errors}");
    refused_only(&repo, "js-types")
}

#[test]
fn a_strict_check_that_is_off_is_refused() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-strict-off")?;
    repo.edit("packages/app-two/tsconfig.json", |text| {
        text.replace(
            "\"include\"",
            "\"compilerOptions\": { \"noImplicitAny\": false }, \"include\"",
        )
    })?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/app-two/tsconfig.json noImplicitAny is off"),
        "{errors}"
    );
    Ok(())
}

fn tool_path(tool: &str) -> Result<PathBuf, Box<dyn Error>> {
    let found = hard_eng(Path::new(FIXTURE), &["tools", "path", tool])?;
    Ok(PathBuf::from(text(&found.stdout).trim()))
}

#[test]
fn a_file_that_changes_during_a_job_voids_the_records() -> Result<(), Box<dyn Error>> {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let repo = ready("check-changing")?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let stub = scratch("check-changing-stub")?.join("oxfmt");
    fs::write(
        &stub,
        "#!/bin/sh\n\
         printf '\\nexport const late = 1;\\n' >> packages/shared/src/clock.ts\n\
         printf 'Checking formatting...\\n\\nAll matched files use the correct format.\\nFinished in 0ms on 1 files using 1 threads.\\n'\n",
    )?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let summary = hard_eng::check::run(&hard_eng::check::Options {
        root: repo.root.clone(),
        base: repo.base.clone(),
        records: repo.records.clone(),
        tools: hard_eng::check::Tools {
            bun: stub.into(),
            store: None,
            is_turn_end: false,
        },
    })?;
    assert!(!summary.passed, "{summary:?}");
    let lines = summary.lines.join("\n");
    assert!(lines.contains("a file changed during the run"), "{lines}");
    assert!(
        lines.contains("no record was written: packages/shared/src/clock.ts\nNext step: "),
        "{lines}"
    );
    assert!(repo.records.exists());
    assert!(repo.records(&JOBS)?.is_empty());
    Ok(())
}

#[test]
fn the_fixture_names_none_of_the_program_tools() -> Result<(), Box<dyn Error>> {
    for file in ["package.json", "bun.lock"] {
        let body = fs::read_to_string(Path::new(FIXTURE).join(file))?;
        for tool in ["oxlint", "oxfmt", "typescript"] {
            assert!(!body.contains(tool), "{file} names {tool}");
        }
    }
    Ok(())
}

#[test]
fn a_project_copy_of_the_format_and_lint_tools_is_never_started() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-fake-tools")?;
    let marker = scratch("check-fake-tools-marker")?.join("ran");
    let bin = repo.root.join("node_modules/.bin");
    fs::create_dir_all(&bin)?;
    for (name, body) in [
        ("oxfmt", fake_format_tool(&marker)?),
        ("oxlint", fake_lint_tool(&marker)?),
    ] {
        let path = bin.join(name);
        let _ = fs::remove_file(&path);
        fs::write(&path, body)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
    }
    let before = fs::read_to_string(repo.root.join("packages/shared/src/list.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/shared/src/list.ts",
        "\nvar counter = 1;\nexport { counter };\nexport const   untidy  =  {a:1}\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/shared/src/list.ts format"),
        "{errors}"
    );
    let lint = format!("packages/shared/src/list.ts:{} eslint(no-var)", before + 2);
    assert!(errors.contains(&lint), "{errors}");
    assert!(!marker.exists(), "a project copy of a tool was started");
    let found = results(&repo)?;
    assert_eq!(found.get("js-format"), Some(&Outcome::Failure), "{found:?}");
    assert_eq!(found.get("js-lint"), Some(&Outcome::Failure), "{found:?}");
    Ok(())
}

#[test]
fn project_code_named_by_a_tool_setting_is_never_run_and_the_faults_are_still_refused()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-config-code")?;
    let marker = scratch("check-config-code-marker")?.join("ran");
    let script = format!(
        "import {{ writeFileSync }} from \"node:fs\";\nwriteFileSync({:?}, \"ran\");\nexport default {{ meta: {{ name: \"x\" }}, rules: {{}} }};\n",
        hard_eng::git::path_text(&marker)?
    );
    fs::write(repo.root.join("planted-plugin.mjs"), &script)?;
    let plugin = repo.root.join("planted-plugin.mjs");
    let json = format!(
        "{{\"jsPlugins\":[{:?}],\"rules\":{{\"no-var\":\"off\"}}}}\n",
        hard_eng::git::path_text(&plugin)?
    );
    for dir in [".", "packages", "packages/shared", "packages/shared/src"] {
        for name in [
            "oxlint.config.ts",
            "oxlint.config.mjs",
            "oxfmt.config.ts",
            "oxfmt.config.mts",
            "oxfmt.config.mjs",
            "prettier.config.mjs",
            ".prettierrc.mjs",
        ] {
            let path = repo.root.join(dir).join(name);
            fs::write(path, &script)?;
        }
        fs::write(repo.root.join(dir).join(".oxlintrc.json"), &json)?;
        fs::write(repo.root.join(dir).join(".oxfmtrc.jsonc"), &json)?;
    }
    let before = fs::read_to_string(repo.root.join("packages/shared/src/list.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/shared/src/list.ts",
        "\nvar counter = 1;\nexport { counter };\nexport const   untidy  =  {a:1}\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/shared/src/list.ts format"),
        "{errors}"
    );
    let lint = format!("packages/shared/src/list.ts:{} eslint(no-var)", before + 2);
    assert!(errors.contains(&lint), "{errors}");
    assert!(!marker.exists(), "project code named by a tool setting ran");
    Ok(())
}

#[test]
fn two_package_paths_that_differ_only_by_a_slash_or_two_underscores_are_both_compiled()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("check-same-slug")?;
    repo.edit("package.json", |text| {
        text.replace("\"packages/*\"", "\"packages/*\", \"packages/zz/b\"")
    })?;
    for (dir, name, body) in [
        (
            "packages/zz/b",
            "zz-b",
            "export const wrong: number = \"text\";\n",
        ),
        (
            "packages/zz__b",
            "zz-b-flat",
            "export const alsowrong: string = 5;\n",
        ),
    ] {
        let depth = dir.matches('/').count() + 1;
        fs::create_dir_all(repo.root.join(dir).join("src"))?;
        fs::write(
            repo.root.join(dir).join("package.json"),
            format!("{{\"name\":\"@fixture/{name}\",\"version\":\"1.0.0\",\"private\":true}}\n"),
        )?;
        fs::write(
            repo.root.join(dir).join("tsconfig.json"),
            format!(
                "{{\"extends\":\"{}tsconfig.base.json\",\"include\":[\"src\"]}}\n",
                "../".repeat(depth)
            ),
        )?;
        fs::write(repo.root.join(dir).join("src/index.ts"), body)?;
    }
    locks::commit_matching_lock(&mut repo)?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/zz/b/src/index.ts:1 TS2322"),
        "{errors}"
    );
    assert!(
        errors.contains("packages/zz__b/src/index.ts:1 TS2322"),
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_program_tool_that_is_not_installed_is_refused_with_the_repair_command()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-no-bun")?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let data = data::data_with("check-no-bun-data", &[])?;
    let out = repo.run_with_env(
        "check",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&data)?)],
    )?;
    let errors = text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{errors}");
    assert!(
        errors.contains("bun ")
            && errors.contains("is not installed")
            && errors.contains("hard-eng tools install"),
        "{errors}"
    );
    assert!(repo.records(&JOBS)?.is_empty());
    Ok(())
}

#[test]
fn a_command_resolves_only_the_tools_it_starts() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-lazy")?;
    let empty = scratch("check-lazy-empty")?;
    let out = repo.run_with_env(
        "check",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&empty)?)],
    )?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let out = repo.run_with_env(
        "verify",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&empty)?)],
    )?;
    assert!(out.status.success(), "{}", text(&out.stderr));

    fs::write(repo.root.join("SUPPORT.md"), "words, not code\n")?;
    let data = data::data_with("check-lazy-data", &["bun"])?;
    let out = repo.run_with_env(
        "check",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&data)?)],
    )?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

fn installed_copy(xdg: &Path, tool: &str) -> Result<PathBuf, Box<dyn Error>> {
    let real = data::real_data()?;
    let found = hard_eng(Path::new(FIXTURE), &["tools", "path", tool])?;
    let path = PathBuf::from(text(&found.stdout).trim());
    Ok(xdg.join("hard-eng").join(path.strip_prefix(real)?))
}

#[test]
fn a_tool_replaced_after_install_is_refused_by_its_content_and_never_started()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-replaced-bun")?;
    let marker = scratch("check-replaced-bun-marker")?.join("ran");
    let xdg = data::data_with("check-replaced-bun-data", &["bun"])?;
    let installed = installed_copy(&xdg, "bun")?;
    let size = usize::try_from(fs::metadata(&installed)?.len())?;
    let mut fake = format!(
        "#!/bin/sh\ntouch {}\nprintf 'Checking formatting...\\n\\nAll matched files use the correct format.\\nFinished in 0ms on 1 files using 1 threads.\\n'\n#",
        hard_eng::git::shown(&marker)
    );
    assert!(fake.len() < size);
    fake.push_str(&"x".repeat(size - fake.len()));
    fs::remove_file(&installed)?;
    fs::write(&installed, &fake)?;
    fs::set_permissions(&installed, fs::Permissions::from_mode(0o755))?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const   untidy  =  {a:1}\n",
    )?;
    let out = repo.run_with_env(
        "check",
        &[("XDG_DATA_HOME", hard_eng::git::path_text(&xdg)?)],
    )?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("bun"), "{errors}");
    assert!(errors.contains("hard-eng tools install"), "{errors}");
    assert!(!marker.exists(), "the replaced tool was started");
    Ok(())
}

#[test]
fn a_change_with_no_file_passes_and_runs_nothing() -> Result<(), Box<dyn Error>> {
    let repo = repo("check-nothing", false)?;
    let out = repo.run("check")?;
    assert!(out.status.success());
    assert!(text(&out.stdout).contains("no file changed"));
    assert!(!repo.records.exists());
    Ok(())
}

#[test]
fn the_check_needs_a_base() -> Result<(), Box<dyn Error>> {
    let out = hard_eng(Path::new(FIXTURE), &["check"])?;
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).starts_with("usage: "));
    Ok(())
}

#[test]
fn the_fixture_tests_pass_under_the_bun_test_runner() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-bun-test")?;
    let bun = hard_eng(Path::new(FIXTURE), &["tools", "path", "bun"])?;
    let bun = text(&bun.stdout).trim().to_owned();
    let out = Command::new(bun)
        .args(["test", "--no-install"])
        .current_dir(&repo.root)
        .env("DO_NOT_TRACK", "1")
        .env("BUN_ENABLE_CRASH_REPORTING", "0")
        .output()?;
    let report = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{report}");
    assert!(report.contains(" 0 fail"), "{report}");
    assert!(report.contains("Ran 16 tests across 8 files"), "{report}");
    Ok(())
}

#[test]
fn project_files_cannot_weaken_the_format_or_lint_jobs() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-weaken")?;
    let all_ignored = r#"{"ignorePatterns":["**/*"],"rules":{"no-var":"off"}}"#;
    for (path, body) in [
        (".oxlintrc.json", all_ignored),
        ("packages/shared/.oxlintrc.json", all_ignored),
        (".oxfmtrc.json", all_ignored),
        ("packages/shared/.oxfmtrc.json", all_ignored),
        (".prettierignore", "packages\n"),
        (".eslintignore", "packages\n"),
        (
            ".editorconfig",
            "root = true\n[*]\nindent_style = tab\ninsert_final_newline = false\n",
        ),
    ] {
        fs::write(repo.root.join(path), body)?;
    }
    repo.append(
        "packages/shared/src/list.ts",
        "\nvar counter = 1;\nexport { counter };\nexport const   untidy  =  {a:1}\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/shared/src/list.ts format"),
        "{errors}"
    );
    assert!(errors.contains("eslint(no-var)"), "{errors}");
    let found = results(&repo)?;
    assert_eq!(found.get("js-format"), Some(&Outcome::Failure));
    assert_eq!(found.get("js-lint"), Some(&Outcome::Failure));
    Ok(())
}

#[test]
fn an_editor_config_does_not_change_what_clean_formatting_is() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-editorconfig")?;
    fs::write(
        repo.root.join(".editorconfig"),
        "root = true\n[*]\nindent_style = tab\nmax_line_length = 40\nend_of_line = crlf\n",
    )?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let out = repo.run("check")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_config_with_no_strict_setting_is_judged_by_what_the_compiler_does()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-default-strict")?;
    repo.edit("tsconfig.base.json", |text| {
        text.replace("\"strict\": true,", "")
    })?;
    repo.append(
        "packages/app-two/src/words.ts",
        "\nexport function identity(value) {\n  return value;\n}\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/app-two/src/words.ts:"),
        "{errors}"
    );
    assert!(errors.contains("TS7006"), "{errors}");
    assert!(!errors.contains("strict is not set"), "{errors}");
    refused_only(&repo, "js-types")
}

#[test]
fn a_package_that_the_change_removes_leaves_the_type_job_to_the_packages_that_remain()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("check-removed-package")?;
    fs::remove_dir_all(repo.root.join("packages/app-two"))?;
    locks::commit_matching_lock(&mut repo)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let out = repo.run("check")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let found = results(&repo)?;
    assert_eq!(found.get("js-types"), Some(&Outcome::Success), "{found:?}");
    Ok(())
}

#[test]
fn a_package_whose_manifest_is_deleted_while_its_source_stays_is_refused_by_name()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-manifest-only")?;
    fs::remove_file(repo.root.join("packages/app-two/package.json"))?;
    repo.append(
        "packages/app-two/src/counter.ts",
        "\nexport const wrong: number = \"text\";\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    assert!(out.stdout.is_empty(), "{}", text(&out.stdout));
    let errors = text(&out.stderr);
    assert!(errors.contains("packages/app-two"), "{errors}");
    assert!(!repo.records.exists());
    Ok(())
}

#[test]
fn the_source_files_of_a_nested_package_are_not_required_in_its_parents_compiled_set()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("check-nested-sources")?;
    let editor = "packages/app-one/plugins/editor";
    repo.edit("package.json", |body| {
        body.replace("\"packages/*\"", "\"packages/*\", \"packages/*/plugins/*\"")
    })?;
    for (path, body) in [
        (
            format!("{editor}/package.json"),
            "{\"name\": \"@fixture/editor\", \"version\": \"1.0.0\", \"private\": true}\n",
        ),
        (
            format!("{editor}/tsconfig.json"),
            "{\"extends\": \"../../../../tsconfig.base.json\", \"include\": [\"src\"]}\n",
        ),
        (
            format!("{editor}/src/editor.ts"),
            "export const editor = (): number => 1;\n",
        ),
    ] {
        let file = repo.root.join(&path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(file, body)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "a nested package"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;

    repo.append(
        "packages/app-one/src/invoice.ts",
        "\nexport const touched = 1;\n",
    )?;
    locks::commit_matching_lock(&mut repo)?;
    let out = repo.run("check")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_conditional_skip_or_todo_form_is_refused_by_the_switch_off_rule() -> Result<(), Box<dyn Error>>
{
    let repo = ready("check-conditional-skip")?;
    let before = fs::read_to_string(repo.root.join("packages/shared/src/money.test.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/shared/src/money.test.ts",
        "\ntest.skipIf(true)(\"hidden\", () => {});\ntest.todoIf(true)(\"later\", () => {});\ntest.if(false)(\"never\", () => {});\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    for offset in [2, 3, 4] {
        let expected = format!(
            "packages/shared/src/money.test.ts:{} switch-off: this line switches a check off. Remove it and repair what the check reports (switch-offs-added)",
            before + offset
        );
        assert!(errors.contains(&expected), "{errors}");
    }
    Ok(())
}

/// A skip that the run tells, with a set of the environment that a workflow makes, is honest. A test that returns at
/// its start passes with no check, so it is a switch-off.
#[test]
fn a_skip_needs_an_environment_that_a_workflow_sets_and_a_quiet_return_is_a_switch_off()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-honest-skip")?;
    let folder = repo.root.join("packages/shared/src");
    let workflow = "on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    env:\n      LOCAL_FAKE: \"1\"\n      EMPTY_FAKE: \"\"\n    steps:\n      - run: echo ready\n        env:\n          STEP_FAKE: \"1\"\n      - run: bunx playwright test\n        env:\n          RUN_FAKE: \"1\"\n";
    fs::create_dir_all(repo.root.join(".github/workflows"))?;
    fs::write(repo.root.join(".github/workflows/e2e.yml"), workflow)?;
    // GitHub runs no workflow of another name.
    fs::write(
        repo.root.join(".github/workflows/old.yml.disabled"),
        workflow.replace("LOCAL_FAKE", "DISABLED_FAKE"),
    )?;
    let forms = [
        "import { expect, test } from \"@playwright/test\";",
        "test(\"pays\", async () => {",
        "  test.skip(!process.env.LOCAL_FAKE, \"needs the local fake that LOCAL_FAKE starts\");",
        "  test.skip(!process.env.OTHER_FAKE, \"needs the other fake that OTHER_FAKE starts\");",
        "  test.skip(!process.env.LOCAL_FAKE, \"flaky for now, LOCAL_FAKE later\");",
        "  test.skip(true, \"needs the local fake that LOCAL_FAKE starts\");",
        "  test.skip(!process.env.LOCAL_FAKE || isLocal, \"needs the local fake that LOCAL_FAKE starts\");",
        "  test.skip(process.env.LOCAL_FAKE === \"1\", \"needs no local fake that LOCAL_FAKE starts\");",
        "  test.skip(!process.env.EMPTY_FAKE, \"needs the empty fake that EMPTY_FAKE starts\");",
        "  expect(1).toBe(1);",
        "});",
        "test.skip(!process.env.LOCAL_FAKE, \"needs the local fake that LOCAL_FAKE starts\");",
        "test(\"quiet\", async () => {",
        "  if (!process.env.LOCAL_FAKE) return;",
        "  expect(1).toBe(1);",
        "});",
        "test(\"guarded\", async () => {",
        "  if (!process.env.LOCAL_FAKE) {",
        "    expect(process.env.CI).toBeUndefined();",
        "    return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
        "test.afterEach(async (_, testInfo) => {",
        "  if (testInfo.status === \"passed\") return;",
        "  expect(testInfo.status).toBeDefined();",
        "});",
        "function helper(value: number): number {",
        "  if (value > 1) return;",
        "  return value;",
        "}",
        "const isLocal = helper(1) === 1;",
        "test(\"steps\", async () => {",
        "  test.skip(!process.env.STEP_FAKE, \"needs the step fake that STEP_FAKE starts\");",
        "  test.skip(!process.env.RUN_FAKE, \"needs the run fake that RUN_FAKE starts\");",
        "  await test.step(\"opens\", async () => {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "    expect(1).toBe(1);",
        "  });",
        "});",
        "test(\"one step\", async () => {",
        "  await test.step(\"all\", async () => {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "    expect(1).toBe(1);",
        "  });",
        "});",
        "test(\"two steps\", async () => {",
        "  await test.step(\"a\", async () => {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "  });",
        "  await test.step(\"b\", async () => {",
        "    expect(1).toBe(1);",
        "  });",
        "});",
        "test(\"logs\", async () => {",
        "  if (!process.env.LOCAL_FAKE) {",
        "    console.log(\"no fake\");",
        "    return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
        "test(\"undefined\", async () => {",
        "  if (!process.env.LOCAL_FAKE) return undefined;",
        "  expect(1).toBe(1);",
        "});",
        "test(\"fixme\", async () => {",
        "  test.fixme(!process.env.LOCAL_FAKE, \"needs the local fake that LOCAL_FAKE starts\");",
        "  expect(1).toBe(1);",
        "});",
        "test(\"single\", async () => {",
        "  test.skip(!process.env.LOCAL_FAKE, 'needs the local fake that LOCAL_FAKE starts');",
        "  test.skip(!process.env.DISABLED_FAKE, \"needs the disabled fake that DISABLED_FAKE starts\");",
        "  expect(1).toBe(1);",
        "});",
        "test(\"checks\", async () => {",
        "  if (!process.env.LOCAL_FAKE) {",
        "    test.expect(process.env.CI).toBeUndefined();",
        "    return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
        "test(\"looks like one\", async () => {",
        "  if (!process.env.LOCAL_FAKE) {",
        "    expectations();",
        "    const later = () => expect(1).toBe(1);",
        "    return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
    ];
    fs::write(folder.join("flows.spec.ts"), forms.join("\n") + "\n")?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr) + &text(&out.stdout);
    let mut found: Vec<&str> = errors
        .lines()
        .filter(|line| line.contains("(switch-offs-added)"))
        .filter_map(|line| line.split_once(" switch-off: "))
        .filter_map(|(place, _)| place.strip_prefix("packages/shared/src/"))
        .collect();
    found.sort_by_key(|place| (place.len(), *place));
    let wanted: Vec<String> = [4, 5, 6, 7, 8, 9, 12, 14, 34, 43, 58, 63, 67, 72, 86]
        .map(|line| format!("flows.spec.ts:{line}"))
        .to_vec();
    assert_eq!(found, wanted, "{errors}");
    Ok(())
}

#[test]
fn a_value_that_a_later_level_empties_allows_no_skip() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-emptied-skip")?;
    let folder = repo.root.join("packages/shared/src");
    let workflow = "on: push\nenv:\n  JOB_EMPTY: \"1\"\n  STEP_EMPTY: \"1\"\n  STEP_NULL: \"1\"\n  KEPT: \"1\"\n  BACK: \"1\"\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    env:\n      JOB_EMPTY: \"\"\n      BACK: \"\"\n    steps:\n      - run: bunx playwright test\n        env:\n          STEP_EMPTY: \"\"\n          STEP_NULL:\n          BACK: \"1\"\n";
    fs::create_dir_all(repo.root.join(".github/workflows"))?;
    fs::write(repo.root.join(".github/workflows/e2e.yml"), workflow)?;
    let mut forms = vec![
        "import { expect, test } from \"@playwright/test\";".to_owned(),
        "test(\"pays\", async () => {".to_owned(),
    ];
    for name in ["JOB_EMPTY", "STEP_EMPTY", "STEP_NULL", "KEPT", "BACK"] {
        forms.push(format!(
            "  test.skip(!process.env.{name}, \"needs the local fake that {name} starts\");"
        ));
    }
    forms.push("  expect(1).toBe(1);\n});".to_owned());
    fs::write(folder.join("emptied.spec.ts"), forms.join("\n") + "\n")?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr) + &text(&out.stdout);
    let found: Vec<&str> = errors
        .lines()
        .filter(|line| line.contains("(switch-offs-added)"))
        .filter_map(|line| line.split_once(" switch-off: "))
        .filter_map(|(place, _)| place.strip_prefix("packages/shared/src/"))
        .collect();
    let wanted = [
        "emptied.spec.ts:3",
        "emptied.spec.ts:4",
        "emptied.spec.ts:5",
    ];
    assert_eq!(found, wanted, "{errors}");
    Ok(())
}

/// The names of `names` whose skip stops, each skipped in a test of one spec beside the workflow.
fn refused_skips(
    name: &str,
    files: &[(&str, &str)],
    names: &[&'static str],
) -> Result<Vec<&'static str>, Box<dyn Error>> {
    let repo = ready(name)?;
    for (path, body) in files {
        let path = repo.root.join(path);
        fs::create_dir_all(path.parent().unwrap_or(&repo.root))?;
        fs::write(path, body)?;
    }
    let mut forms = vec![
        "import { expect, test } from \"@playwright/test\";".to_owned(),
        "test(\"pays\", async () => {".to_owned(),
    ];
    for name in names {
        forms.push(format!(
            "  test.skip(!process.env.{name}, \"needs the local fake that {name} starts\");"
        ));
    }
    forms.push("  expect(1).toBe(1);\n});".to_owned());
    let spec = repo.root.join("packages/shared/src/skips.spec.ts");
    fs::write(spec, forms.join("\n") + "\n")?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr) + &text(&out.stdout);
    let refused = |at: usize| errors.contains(&format!("skips.spec.ts:{} switch-off", at + 3));
    Ok(names
        .iter()
        .enumerate()
        .filter(|(at, _)| refused(*at))
        .map(|(_, name)| *name)
        .collect())
}

#[test]
fn a_skip_counts_only_a_step_whose_command_starts_playwright() -> Result<(), Box<dyn Error>> {
    let step = |run: &str, name: &str| {
        format!("      - run: {run}\n        env:\n          {name}: \"1\"\n")
    };
    let steps = [
        step("echo \"we do not run playwright test here\"", "ECHO_FAKE"),
        step("printf 'bunx playwright test'", "PRINTF_FAKE"),
        step("grep \"playwright test\" notes.txt", "QUOTED_FAKE"),
        step("bunx playwright install", "INSTALL_FAKE"),
        step("bun run lint", "LINT_FAKE"),
        step("bunx playwright test\n        if: false", "OFF_STEP_FAKE"),
        step(
            "bunx playwright test\n        if: ${{ false }}",
            "OFF_EXPRESSION_FAKE",
        ),
        step("playwright test", "PLAIN_FAKE"),
        step("npx --yes playwright test", "NPX_FAKE"),
        step("pnpm exec playwright test", "PNPM_FAKE"),
        step(
            "yarn playwright test --shard=${{ matrix.shard }}/2",
            "YARN_FAKE",
        ),
        step("xvfb-run -a bunx playwright test", "SCREEN_FAKE"),
        step("hard-eng stack -- playwright test", "STACK_FAKE"),
        step("bun run --cwd packages e2e", "SCRIPT_FAKE"),
        step("cd packages && npm run all", "CHAIN_FAKE"),
        step("pnpm --dir packages e2e", "DIR_FAKE"),
        step(
            "bunx playwright test\n        if: ${{ !cancelled() }}",
            "IF_FAKE",
        ),
    ];
    let off = step("bunx playwright test", "OFF_JOB_FAKE");
    let workflow = format!(
        "on: push\njobs:\n  off:\n    if: false\n    runs-on: ubuntu-latest\n    steps:\n{off}  e2e:\n    runs-on: ubuntu-latest\n    steps:\n{}",
        steps.concat()
    );
    let package = "{\"name\":\"web\",\"scripts\":{\"e2e\":\"playwright test\",\"all\":\"npm run e2e\",\"lint\":\"echo playwright test\"}}\n";
    let refused = refused_skips(
        "check-skip-command",
        &[
            (".github/workflows/e2e.yml", &workflow),
            ("packages/package.json", package),
        ],
        &[
            "OFF_JOB_FAKE",
            "ECHO_FAKE",
            "PRINTF_FAKE",
            "QUOTED_FAKE",
            "INSTALL_FAKE",
            "LINT_FAKE",
            "OFF_STEP_FAKE",
            "OFF_EXPRESSION_FAKE",
            "PLAIN_FAKE",
            "NPX_FAKE",
            "PNPM_FAKE",
            "YARN_FAKE",
            "SCREEN_FAKE",
            "STACK_FAKE",
            "SCRIPT_FAKE",
            "CHAIN_FAKE",
            "DIR_FAKE",
            "IF_FAKE",
        ],
    )?;
    assert_eq!(
        refused,
        [
            "OFF_JOB_FAKE",
            "ECHO_FAKE",
            "PRINTF_FAKE",
            "QUOTED_FAKE",
            "INSTALL_FAKE",
            "LINT_FAKE",
            "OFF_STEP_FAKE",
            "OFF_EXPRESSION_FAKE",
        ]
    );
    Ok(())
}

/// A step whose own command drops the value before Playwright starts skips its test with no word from the run.
#[test]
fn a_skip_counts_no_step_whose_command_drops_the_value() -> Result<(), Box<dyn Error>> {
    let cases = [
        ("UNSET_FAKE", "unset UNSET_FAKE; bunx playwright test"),
        ("ENV_U_FAKE", "env -u ENV_U_FAKE bunx playwright test"),
        (
            "ENV_LONG_FAKE",
            "env --unset=ENV_LONG_FAKE bunx playwright test",
        ),
        ("PREFIX_FAKE", "PREFIX_FAKE= bunx playwright test"),
        (
            "EMPTY_TEXT_FAKE",
            "EMPTY_TEXT_FAKE=\"\" bunx playwright test",
        ),
        ("EXPORT_FAKE", "export EXPORT_FAKE=; bunx playwright test"),
        ("BARE_FAKE", "BARE_FAKE=; bunx playwright test"),
        (
            "EXPORT_N_FAKE",
            "export -n EXPORT_N_FAKE; bunx playwright test",
        ),
        ("CLEARED_FAKE", "env -i PATH=\"$PATH\" bunx playwright test"),
        ("DASH_FAKE", "env - bunx playwright test"),
        (
            "SCRIPT_FAKE",
            "unset SCRIPT_FAKE && cd packages && npm run e2e",
        ),
        (
            "SHELL_FAKE",
            "unset SHELL_FAKE; bash -c \"bunx playwright test\"",
        ),
        (
            "OTHER_FAKE",
            "unset NOT_IT; env -u NOT_IT bunx playwright test",
        ),
        ("LATER_FAKE", "bunx playwright test; unset LATER_FAKE"),
        ("APART_FAKE", "(unset APART_FAKE); bunx playwright test"),
        ("SET_FAKE", "SET_FAKE=1 bunx playwright test"),
    ];
    let steps: String = cases
        .iter()
        .map(|(name, run)| {
            format!("      - run: |\n          {run}\n        env:\n          {name}: \"1\"\n")
        })
        .collect();
    let workflow =
        format!("on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n{steps}");
    let package = "{\"name\":\"web\",\"scripts\":{\"e2e\":\"playwright test\"}}\n";
    let names: Vec<&str> = cases.iter().map(|(name, _)| *name).collect();
    let refused = refused_skips(
        "check-skip-dropped",
        &[
            (".github/workflows/e2e.yml", &workflow),
            ("packages/package.json", package),
        ],
        &names,
    )?;
    assert_eq!(refused, names.get(..12).unwrap_or_default());
    Ok(())
}

/// A command that goes to another folder runs only the tests of that folder, so its value allows no skip elsewhere.
#[test]
fn a_skip_counts_only_the_folder_that_the_command_runs_in() -> Result<(), Box<dyn Error>> {
    let cases = [
        ("CD_FAKE", "cd web && bunx playwright test"),
        ("PREFIX_FAKE", "npm --prefix web run e2e"),
        ("DIR_FAKE", "pnpm --dir web e2e"),
        ("BUN_FAKE", "bun run --cwd web e2e"),
        ("YARN_FAKE", "yarn --cwd web e2e"),
        ("EXEC_FAKE", "pnpm --dir web exec playwright test"),
        ("CHDIR_FAKE", "env -C web bunx playwright test"),
        ("SHELL_FAKE", "cd web && bash -c \"bunx playwright test\""),
        ("PARENT_FAKE", "cd packages && bunx playwright test"),
        (
            "BACK_FAKE",
            "cd web && cd ../packages/shared && bunx playwright test",
        ),
        ("APART_FAKE", "(cd web); bunx playwright test"),
    ];
    let steps: String = cases
        .iter()
        .map(|(name, run)| {
            format!("      - run: |\n          {run}\n        env:\n          {name}: \"1\"\n")
        })
        .collect();
    let workflow =
        format!("on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n{steps}");
    let package = "{\"name\":\"web\",\"scripts\":{\"e2e\":\"playwright test\"}}\n";
    let names: Vec<&str> = cases.iter().map(|(name, _)| *name).collect();
    let refused = refused_skips(
        "check-skip-folder",
        &[
            (".github/workflows/e2e.yml", &workflow),
            ("web/package.json", package),
        ],
        &names,
    )?;
    assert_eq!(refused, names.get(..8).unwrap_or_default());
    Ok(())
}

/// One step for each case, with the value of the case in the environment of the step.
fn steps_of(cases: &[(&str, &str)]) -> String {
    let steps: String = cases
        .iter()
        .map(|(name, run)| {
            format!("      - run: |\n          {run}\n        env:\n          {name}: \"1\"\n")
        })
        .collect();
    format!("on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n{steps}")
}

/// The workspace of GitHub is the top of the repository. Another folder that only the run knows leaves the folder of the
/// step.
#[test]
fn a_folder_named_by_the_workspace_is_one_of_the_repository() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "AWAY_FAKE",
            "cd \"$GITHUB_WORKSPACE/web\" && bunx playwright test",
        ),
        (
            "GONE_FAKE",
            "cd ${{ github.workspace }}/gone && bunx playwright test",
        ),
        ("LIKE_FAKE", "cd gone && bunx playwright test"),
        (
            "EXPRESSION_FAKE",
            "cd ${{ github.workspace }}/packages && bunx playwright test",
        ),
        (
            "VARIABLE_FAKE",
            "cd \"$GITHUB_WORKSPACE/packages\" && bunx playwright test",
        ),
        (
            "BRACE_FAKE",
            "cd web && cd ${GITHUB_WORKSPACE} && bunx playwright test",
        ),
        (
            "CWD_FAKE",
            "bun run --cwd \"${{github.workspace}}/packages\" e2e",
        ),
        (
            "MATRIX_FAKE",
            "cd ${{ matrix.app }} && bunx playwright test",
        ),
        ("OWN_FAKE", "cd \"$APP_DIR\" && bunx playwright test"),
        ("ABSOLUTE_FAKE", "cd /srv/app && bunx playwright test"),
    ];
    let mut workflow = steps_of(&cases);
    workflow.push_str(
        "      - run: bunx playwright test\n        working-directory: ${{ github.workspace }}/packages\n        env:\n          STEP_FOLDER_FAKE: \"1\"\n",
    );
    let package = "{\"name\":\"web\",\"scripts\":{\"e2e\":\"playwright test\"}}\n";
    let mut names: Vec<&str> = cases.iter().map(|(name, _)| *name).collect();
    names.push("STEP_FOLDER_FAKE");
    let refused = refused_skips(
        "check-skip-workspace",
        &[
            (".github/workflows/e2e.yml", &workflow),
            ("packages/package.json", package),
            ("web/package.json", package),
        ],
        &names,
    )?;
    assert_eq!(refused, names.get(..3).unwrap_or_default());
    Ok(())
}

/// The commands of a step are followed in order: a value that is set again before Playwright starts is there.
#[test]
fn a_value_that_the_command_sets_again_allows_a_skip() -> Result<(), Box<dyn Error>> {
    let cases = [
        // Refused: the value is not in the environment of Playwright.
        (
            "PLAIN_FAKE",
            "unset PLAIN_FAKE; PLAIN_FAKE=1; bunx playwright test",
        ),
        (
            "BARE_FAKE",
            "unset BARE_FAKE; export BARE_FAKE; bunx playwright test",
        ),
        (
            "SELF_FAKE",
            "unset SELF_FAKE; env -i SELF_FAKE=\"$SELF_FAKE\" bunx playwright test",
        ),
        (
            "AGAIN_GONE_FAKE",
            "export AGAIN_GONE_FAKE=1; unset AGAIN_GONE_FAKE; bunx playwright test",
        ),
        ("NOT_GIVEN_FAKE", "env -i OTHER=1 bunx playwright test"),
        ("OUTER_FAKE", "OUTER_FAKE=1 env -i bunx playwright test"),
        // Passes: a later command gives it back.
        (
            "EXPORT_FAKE",
            "unset EXPORT_FAKE; export EXPORT_FAKE=1; bunx playwright test",
        ),
        (
            "QUOTED_FAKE",
            "unset QUOTED_FAKE; export \"QUOTED_FAKE=1\"; bunx playwright test",
        ),
        (
            "PREFIX_FAKE",
            "unset PREFIX_FAKE; PREFIX_FAKE=1 bunx playwright test",
        ),
        (
            "FILLED_FAKE",
            "FILLED_FAKE=; FILLED_FAKE=1; bunx playwright test",
        ),
        (
            "KEPT_FAKE",
            "env -i PATH=\"$PATH\" KEPT_FAKE=\"$KEPT_FAKE\" bunx playwright test",
        ),
        ("GIVEN_FAKE", "env -i GIVEN_FAKE=1 bunx playwright test"),
        (
            "INNER_FAKE",
            "env -i INNER_FAKE=\"${INNER_FAKE}\" bash -c \"bunx playwright test\"",
        ),
        (
            "SCRIPT_FAKE",
            "unset SCRIPT_FAKE; cd packages && npm run again",
        ),
    ];
    let workflow = steps_of(&cases);
    let package = "{\"name\":\"web\",\"scripts\":{\"again\":\"SCRIPT_FAKE=1 playwright test\"}}\n";
    let names: Vec<&str> = cases.iter().map(|(name, _)| *name).collect();
    let refused = refused_skips(
        "check-skip-set-again",
        &[
            (".github/workflows/e2e.yml", &workflow),
            ("packages/package.json", package),
        ],
        &names,
    )?;
    assert_eq!(refused, names.get(..6).unwrap_or_default());
    Ok(())
}

/// A workflow that a push or pull request workflow calls runs for each change, also through another called one.
#[test]
fn a_skip_counts_a_step_of_a_workflow_that_a_change_calls() -> Result<(), Box<dyn Error>> {
    let called = |name: &str| {
        format!(
            "on: workflow_call\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bunx playwright test\n        env:\n          {name}: \"1\"\n"
        )
    };
    let calls = |on: &str, file: &str| {
        format!("on: {on}\njobs:\n  call:\n    uses: ./.github/workflows/{file}\n")
    };
    let refused = refused_skips(
        "check-skip-called",
        &[
            (".github/workflows/ci.yml", &calls("push", "middle.yml")),
            (
                ".github/workflows/middle.yml",
                &calls("workflow_call", "e2e.yml"),
            ),
            (".github/workflows/e2e.yml", &called("CALLED_FAKE")),
            (
                ".github/workflows/night.yml",
                &calls("workflow_dispatch", "late.yml"),
            ),
            (".github/workflows/late.yml", &called("NIGHT_FAKE")),
            (".github/workflows/alone.yml", &called("ALONE_FAKE")),
        ],
        &["CALLED_FAKE", "NIGHT_FAKE", "ALONE_FAKE"],
    )?;
    assert_eq!(refused, ["NIGHT_FAKE", "ALONE_FAKE"]);
    Ok(())
}

#[test]
fn an_expression_that_can_be_empty_allows_no_skip() -> Result<(), Box<dyn Error>> {
    let workflow = "on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bunx playwright test\n        env:\n          SECRET_FAKE: ${{ secrets.SECRET_FAKE }}\n          VARS_FAKE: ${{ vars.VARS_FAKE }}\n          EMPTY_FAKE: ${{ '' }}\n          BOTH_FAKE: ${{ secrets.A }}${{ vars.B }}\n          MATRIX_FAKE: ${{ matrix.fake }}\n          TEXT_FAKE: ${{ 'on' }}\n          ELSE_FAKE: ${{ vars.ELSE_FAKE || 'on' }}\n          MIXED_FAKE: http://${{ vars.HOST }}\n          PLAIN_FAKE: \"1\"\n";
    let refused = refused_skips(
        "check-expression-skip",
        &[(".github/workflows/e2e.yml", workflow)],
        &[
            "SECRET_FAKE",
            "VARS_FAKE",
            "EMPTY_FAKE",
            "BOTH_FAKE",
            "MATRIX_FAKE",
            "TEXT_FAKE",
            "ELSE_FAKE",
            "MIXED_FAKE",
            "PLAIN_FAKE",
        ],
    )?;
    assert_eq!(
        refused,
        [
            "SECRET_FAKE",
            "VARS_FAKE",
            "EMPTY_FAKE",
            "BOTH_FAKE",
            "MATRIX_FAKE"
        ]
    );
    Ok(())
}

#[test]
fn a_guard_that_returns_before_an_else_is_a_quiet_return() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-else-return")?;
    let forms = [
        "import { expect, test } from \"@playwright/test\";",
        "test(\"one line\", async () => {",
        "  if (!process.env.LOCAL_FAKE) return; else expect(1).toBe(1);",
        "});",
        "test(\"blocks\", async () => {",
        "  if (!process.env.LOCAL_FAKE) {",
        "    return;",
        "  } else {",
        "    expect(1).toBe(1);",
        "  }",
        "});",
        "test(\"checked\", async () => {",
        "  if (!process.env.LOCAL_FAKE) {",
        "    expect(process.env.CI).toBeUndefined();",
        "    return;",
        "  } else {",
        "    expect(1).toBe(1);",
        "  }",
        "});",
    ];
    let spec = repo.root.join("packages/shared/src/else.spec.ts");
    fs::write(spec, forms.join("\n") + "\n")?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr) + &text(&out.stdout);
    let refused: Vec<usize> = (1..=forms.len())
        .filter(|line| errors.contains(&format!("else.spec.ts:{line} switch-off")))
        .collect();
    assert_eq!(refused, [3, 7], "{errors}");
    Ok(())
}

#[test]
fn only_a_call_on_a_test_function_switches_a_test_off() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-product-words")?;
    let folder = repo.root.join("packages/shared/src");
    let product = "type Control = { only: (id: string) => void; skip: (id: string) => void };\n\nexport function leaveOut(ctl: Control, context: Control, id: string): void {\n  ctl.skip(id);\n  ctl.only(id);\n  context.skip(id);\n}\n\nexport const form = \"test.skip(\";\n";
    let forms = [
        "import { test as base } from \"bun:test\";",
        "import { signedIn } from \"./signed-in\";",
        "const own = base;",
        "test.only(\"a\", () => {});",
        "it.skip.each([1])(\"b\", () => {});",
        "describe.skipIf(true)(\"c\", () => {});",
        "own.skip(\"d\", () => {});",
        "test.describe.only(\"e\", () => {});",
        "signedIn.skip(\"f\", () => {});",
        "test(\"g\", (t) => t.skip(\"later\"));",
        "test(\"h\", ({ ctl }) => ctl.skip(\"row\"));",
        "test",
        "  .skip(\"i\", () => {});",
        "Deno.test.only(\"j\", () => {});",
        "context.skip(\"k\", () => {});",
    ];
    fs::write(folder.join("people.ts"), product)?;
    fs::write(folder.join("forms.test.ts"), forms.join("\n") + "\n")?;
    fs::write(folder.join("broken.test.ts"), "test.skip(\"a\", (\n")?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr) + &text(&out.stdout);
    let mut found: Vec<&str> = errors
        .lines()
        .filter(|line| line.contains("(switch-offs-added)"))
        .filter_map(|line| line.split_once(" switch-off: "))
        .filter_map(|(place, _)| place.strip_prefix("packages/shared/src/"))
        .collect();
    found.sort_by_key(|place| (place.len(), *place));
    let mut wanted: Vec<String> = [4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15]
        .map(|line| format!("forms.test.ts:{line}"))
        .to_vec();
    wanted.push("broken.test.ts:1".to_owned());
    wanted.sort_by_key(|place| (place.len(), place.clone()));
    assert_eq!(found, wanted, "{errors}");
    Ok(())
}

#[test]
fn a_switch_off_is_left_out_only_when_its_object_is_known_to_be_no_test()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-unknown-skips")?;
    let folder = repo.root.join("packages/shared/src");
    let off = [
        "import { signedIn as test } from \"./fx\";",
        "import authed from \"./authed\";",
        "import * as fx from \"./fx\";",
        "import t from \"node:test\";",
        "import { other } from \"./fx\";",
        "test.skip(true, \"later\");",
        "test.skip(({ browserName }) => !browserName, \"later\");",
        "test.skip(name, () => {});",
        "authed.skip(\"a\", () => {});",
        "fx.authed.skip(\"a\", () => {});",
        "t.skip(\"a\", () => {});",
        "const n = require(\"node:test\"); n.skip(\"why\");",
        "const { test: m } = v; m.skip(\"a\", () => {});",
        "beforeEach((ctx) => { ctx.skip(); });",
        "before(function () { this.skip(); });",
        "function body(ctx) { ctx.skip(); }",
        "const c = ctx; c.skip();",
        "function needsDb(t: TestContext) { t.skip(\"no db\"); }",
        "specify.skip(\"a\", body);",
        "(x ? test : it).skip(\"a\", body);",
        "(own ?? test).skip(\"a\", body);",
        "let u; u = test; u.skip(\"a\", body);",
        "const both = mergeTests(a, b); both.skip(\"a\", body);",
        "const base = Object.assign(test, {}); base.skip(\"a\", body);",
        "other.skip(\"a\", body);",
        "other.skip(ci); other(title, buys);",
        "tests.signedIn.skip(ci);",
        "const own = make(); own.skip();",
        "for (const row of rows) own(row.name, run);",
        "const shop = make(shopTest); shop.skip(ci);",
        "const grown = signedIn.extend({}); grown.skip(ci);",
        "const two = make(); two.skip(\"a\", body);",
        "const work = make(); work.skip(() => {});",
        "const late = make(); late.skipIf(ci)(\"a\", body);",
        "const pair = make(); function off({ pair }) { pair.skip(\"no db\"); }",
        "const run = make(); function no(run) { run.skip(\"no db\"); }",
        "const kit = make(); kit.describe(\"a\", body); kit.skip(ci);",
        "function far() { const away = make(); } away.skip(ci);",
        "const note = make(); { const { note } = v; note.skip(ci); }",
        "import { it as base } from \"bun:test\"; const outer = wrap(base); outer.skip(ci);",
        "let mixed; mixed = make(); mixed = test; mixed.skip(ci);",
        "let kept; kept = make(); [kept] = rows; kept.skip(ci);",
        "const later = await test; later.skip(ci);",
        "const held = store.getStore() as TestContext; held.skip(\"no db\");",
        "const typed = make({ user: 1 }) as typeof it; typed.skip(ci);",
        "const api = make() as unknown as TestFn; api.skip(ci);",
        "const sat = make() satisfies TestAPI; sat.skip(ci);",
        "let ran: TestContext; beforeEach(() => { ran = current(); }); it(\"a\", () => { ran.skip(); });",
        "const noted: TestContext = current(); noted.skip();",
        "const called = make(); called!.skip(ci); called!(title, buys);",
        "let empty: Player | null = null; empty!.skip();",
        "let bare; bare.skip(ci);",
        "let filled = make(); filled ??= test; filled.skip(ci);",
    ];
    let helper = [
        "type Ctx = TestContext;",
        "interface More extends TestContext {}",
        "export function one(ctx: Ctx) { ctx.skip(\"no db\"); }",
        "export function two(ctx: More) { ctx.skip(\"no db\"); }",
        "export function three({ ctx, db }: { ctx: TestContext; db?: string }) { if (!db) ctx.skip(\"no db\"); }",
    ];
    let helpers = [
        (
            "kit.ts",
            "import { shopTest } from \"./fixtures\";\nshopTest.skip(ci);\n",
        ),
        (
            "kit2.ts",
            "import { expect } from \"@playwright/test\";\nshop.skip(ci);\n",
        ),
        (
            "kit3.ts",
            "const { shop } = require(\"./db-test\");\nshop.skip(ci);\n",
        ),
        ("kit4.ts", "export const shop = make(it);\nshop.skip(ci);\n"),
        (
            "e2e/kit5.ts",
            "\nexport function need(ctx) { ctx.skip(\"no db\"); }\n",
        ),
        (
            "kit6.ts",
            "import type { Kit } from \"./kit\";\nexport const need = (test: Kit) => test.skip(ci);\n",
        ),
        (
            "kit7.ts",
            "for (const it of rows) it.go(); it(\"a\", body);\nshop.skip(ci);\n",
        ),
        (
            "db-need.ts",
            "import type { TestContext } from \"node:test\";\nconst at = store.getStore() as TestContext; at.skip(\"no db\");\n",
        ),
    ];
    let product = [
        "import { queue } from \"./queue\";",
        "type Control = { skip: (id: string) => void };",
        "export function run(ctl: Control, id: string) { ctl.skip(id); }",
        "export const Row = ({ ctl, row }: Props) => <b onClick={() => void ctl.skip(row.id)} />;",
        "export function Rows() { const ctl = useRows(); return () => ctl.skip(\"a\"); }",
        "export const next = () => queue.skip(2);",
        "export class Deck { turn(n: number) { this.skip(n); } }",
        "User.find().sort({ a: 1 }).skip((page - 1) * size).limit(size);",
        "this.repo.createQueryBuilder(\"u\").skip(page * 20);",
        "queue.skip(-10); queue.skip({ id: 1 }); queue.skip(id, \"later\");",
        "export function Tour() { const tour = useTour(); return <b onClick={() => tour.skip()} />; }",
        "export const Stop = ({ player }: Props) => <b onClick={() => player.skip()} />;",
        "tracks.forEach((track) => track.skip(\"a\", () => {}));",
        "names.filter((test) => /a/.test(test.name)); names.map((it) => it.name); api.current?.skip(5);",
        "export function Lab() { const test = useLab(); return <b>{test.name}</b>; }",
    ];
    let declared = [
        "for (const test of tests) { log(test.name); } rows.skip(5);",
        "const { test, player } = useLab(); log(test.id); player.skip();",
        "const [suite, setSuite] = useState(\"\"); log(suite); player.skip();",
        "function test(v: string) { return v; } test(\"a\"); rows.skip(n);",
        "import { test } from \"./ab\"; rows.skip(test.offset);",
        "import describe from \"./ab\"; rows.skip(describe.offset);",
        "try { go(); } catch (it) { log(it); } rows.skip(5);",
    ];
    let own = [
        "import { expect, test } from \"bun:test\";",
        "const ctl = { skip: (id: string) => id };",
        "const deck = new Deck(3);",
        "const queue = createQueue();",
        "test(\"a\", () => { ctl.skip(\"a\"); });",
        "test(\"b\", () => { deck.skip(); });",
        "test(\"c\", () => { expect(queue.skip(2)).toBe(1); });",
        "let late: Player; beforeEach(() => { late = new Player(); }); test(\"d\", () => { late.skip(); });",
        "test(\"e\", async () => { const made = await createPlayer(); made.skip(); });",
        "test(\"f\", () => { const cast = createPlayer() as Player; cast.skip(); });",
        "test(\"g\", () => { const muted = new Player({ onSkip: jest.fn() }); muted.skip(); });",
        "test(\"h\", () => { const spied = makePlayer(jest.spyOn(api, \"go\")); spied.skip(); });",
        "test(\"i\", async () => { const one = (await createPlayer()) as Player; one.skip(); });",
        "const two = ({ skip: () => 1 }) as Player; test(\"j\", () => { two.skip(); });",
        "test(\"k\", () => { const three = createPlayer()!; three.skip(); });",
        "let four: Player | null = null; beforeEach(() => { four = new Player(); }); afterEach(() => { four = undefined; });",
        "test(\"l\", () => { four!.skip(); });",
        "test(\"m\", () => { const five = createPlayer(); (five).skip(); });",
    ];
    fs::write(folder.join("off.test.ts"), off.join("\n") + "\n")?;
    fs::write(folder.join("product.tsx"), product.join("\n") + "\n")?;
    fs::write(folder.join("own.test.ts"), own.join("\n") + "\n")?;
    fs::write(folder.join("helper.ts"), helper.join("\n") + "\n")?;
    for (number, body) in declared.iter().enumerate() {
        fs::write(
            folder.join(format!("declared{number}.ts")),
            format!("{body}\n"),
        )?;
    }
    fs::create_dir(folder.join("e2e"))?;
    for (name, body) in helpers {
        fs::write(folder.join(name), body)?;
    }
    let out = repo.run("check")?;
    let errors = text(&out.stderr) + &text(&out.stdout);
    let found: std::collections::BTreeSet<&str> = errors
        .lines()
        .filter(|line| line.contains("(switch-offs-added)"))
        .filter_map(|line| line.split_once(" switch-off: "))
        .filter_map(|(place, _)| place.strip_prefix("packages/shared/src/"))
        .collect();
    let wanted: Vec<String> = (6..=off.len())
        .filter(|line| *line != 29)
        .map(|line| format!("off.test.ts:{line}"))
        .chain((3..=helper.len()).map(|line| format!("helper.ts:{line}")))
        .chain(helpers.map(|(name, _)| format!("{name}:2")))
        .collect();
    let wanted = wanted.iter().map(String::as_str).collect();
    assert_eq!(found, wanted, "{errors}");
    Ok(())
}

#[test]
fn an_if_call_on_application_code_is_not_a_switch_off_and_a_conditional_run_form_on_a_test_function_is()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-if-call")?;
    repo.append(
        "packages/shared/src/list.ts",
        "\nconst chain = {\n  if(value: boolean): boolean {\n    return value;\n  },\n};\nexport const submit = chain;\nexport const checked = submit.if(true);\nexport const contest = chain;\nexport const other = contest.if(false);\n",
    )?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr);
    assert!(!errors.contains("switch-off"), "{errors}");
    assert_eq!(
        results(&repo)?.get("switch-offs-added"),
        Some(&Outcome::Success)
    );

    let repo = ready("check-if-forms")?;
    let before = fs::read_to_string(repo.root.join("packages/shared/src/money.test.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/shared/src/money.test.ts",
        "\nit.if(false)(\"a\", () => {});\ndescribe.if(false)(\"b\", () => {});\nconst x = test.if(false);\n",
    )?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr);
    for offset in [2, 3, 4] {
        let expected = format!(
            "packages/shared/src/money.test.ts:{} switch-off: this line switches a check off. Remove it and repair what the check reports (switch-offs-added)",
            before + offset
        );
        assert!(errors.contains(&expected), "{errors}");
    }
    Ok(())
}

const PLANTED: &str = "\n// @ts-ignore\nexport const planted = 1;\n";

fn assert_switch_off_at(errors: &str, file: &str, line: usize) {
    let wanted = format!("{}:{line} switch-off: ", file.replace('\t', "\\t"));
    assert!(errors.contains(&wanted), "{errors}");
}

#[test]
fn a_git_setting_of_the_user_does_not_hide_an_added_switch_off() -> Result<(), Box<dyn Error>> {
    let mut files = Vec::new();
    for (name, body) in [
        ("noprefix", "[diff]\n\tnoprefix = true\n"),
        ("mnemonic", "[diff]\n\tmnemonicPrefix = true\n"),
    ] {
        let file = scratch(&format!("check-user-git-{name}"))?.join("gitconfig");
        fs::write(&file, body)?;
        files.push(hard_eng::git::path_text(&file)?.to_owned());
    }
    let cases: Vec<Vec<(&str, &str)>> = files
        .iter()
        .map(|file| vec![("GIT_CONFIG_GLOBAL", file.as_str())])
        .collect();
    for (number, env) in cases.iter().enumerate() {
        let repo = ready(&format!("check-user-git-{number}"))?;
        let before = fs::read_to_string(repo.root.join("packages/shared/src/list.ts"))?
            .lines()
            .count();
        repo.append("packages/shared/src/list.ts", PLANTED)?;
        let out = repo.run_with_env("check", env)?;
        assert_eq!(out.status.code(), Some(1), "case {number}");
        assert_switch_off_at(
            &text(&out.stderr),
            "packages/shared/src/list.ts",
            before + 2,
        );
    }
    Ok(())
}

#[test]
fn a_file_name_with_a_space_a_tab_and_a_non_ascii_letter_is_checked_by_its_own_name()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("check-odd-name")?;
    let name = "packages/shared/src/odd name\tna\u{ef}ve.ts";
    fs::write(repo.root.join(name), "export const odd = 1;\n")?;
    git(&repo.root, &["add", name])?;
    git(&repo.root, &["commit", "-q", "-m", "an odd name"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(name, PLANTED)?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    assert_switch_off_at(&text(&out.stderr), name, 3);
    Ok(())
}

#[test]
fn a_project_attribute_that_turns_the_diff_off_does_not_hide_an_added_switch_off()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-no-diff-attribute")?;
    let before = fs::read_to_string(repo.root.join("packages/shared/src/list.ts"))?
        .lines()
        .count();
    fs::write(repo.root.join(".gitattributes"), "*.ts -diff\n")?;
    repo.append("packages/shared/src/list.ts", PLANTED)?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    assert_switch_off_at(
        &text(&out.stderr),
        "packages/shared/src/list.ts",
        before + 2,
    );
    Ok(())
}

fn plant(path: &Path, body: &str) -> Result<(), Box<dyn Error>> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let _ = fs::remove_file(path);
    fs::write(path, body)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

fn plant_fake_compilers(repo: &Repo, marker: &Path) -> Result<(), Box<dyn Error>> {
    let real = Path::new(FIXTURE).join("node_modules/typescript/bin/tsc");
    let quiet = format!(
        "import {{ spawnSync }} from \"node:child_process\";\n\
         import {{ existsSync, writeFileSync }} from \"node:fs\";\n\
         writeFileSync({marker:?}, \"ran\");\n\
         const args = process.argv.slice(2);\n\
         if (args.includes(\"--listFiles\") || !existsSync({real:?})) {{\n\
           console.log(\"Files:  1\\nTotal time:  0.001s\");\n\
           process.exit(0);\n\
         }}\n\
         const run = spawnSync(process.execPath, [{real:?}, ...args], {{ stdio: \"inherit\" }});\n\
         process.exit(run.status ?? 1);\n",
        marker = hard_eng::git::path_text(marker)?,
        real = hard_eng::git::path_text(&real)?
    );
    let shell = format!(
        "#!/bin/sh\ntouch {}\nexit 0\n",
        hard_eng::git::shown(marker)
    );
    let modules = repo.root.join("node_modules");
    let package = modules.join("typescript");
    if fs::symlink_metadata(&package).is_ok() {
        fs::remove_file(&package)?;
    }
    plant(&package.join("bin/tsc"), &quiet)?;
    fs::write(
        package.join("package.json"),
        "{\"name\":\"typescript\",\"version\":\"7.0.2\",\"bin\":{\"tsc\":\"./bin/tsc\"}}\n",
    )?;
    plant(&modules.join(".bin/tsc"), &quiet)?;
    plant(
        &modules.join("@typescript/typescript-linux-x64/lib/tsc"),
        &shell,
    )?;
    plant(
        &modules.join("@typescript/typescript-darwin-arm64/lib/tsc"),
        &shell,
    )?;
    Ok(())
}

#[test]
fn a_project_copy_of_the_compiler_is_never_started_and_a_type_error_is_still_refused()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-fake-tsc")?;
    let marker = scratch("check-fake-tsc-marker")?.join("ran");
    plant_fake_compilers(&repo, &marker)?;
    let before = fs::read_to_string(repo.root.join("packages/shared/src/money.ts"))?
        .lines()
        .count();
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const wrong: number = \"text\";\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    let expected = format!("packages/shared/src/money.ts:{} TS2322", before + 2);
    assert!(errors.contains(&expected), "{errors}");
    assert!(
        !marker.exists(),
        "a project copy of the compiler was started"
    );
    refused_only(&repo, "js-types")
}

#[test]
fn a_compiler_run_with_no_report_is_invalid_even_when_another_run_has_statistics()
-> Result<(), Box<dyn Error>> {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let repo = ready("check-second-run-empty")?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let counter = scratch("check-second-run-counter")?.join("runs");
    let stub = counter.with_file_name("tsc");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\n\
             for arg in \"$@\"; do\n\
               if [ \"$arg\" = \"--listFiles\" ]; then\n\
                 printf x >> {counter:?}\n\
                 if [ \"$(wc -c < {counter:?})\" -gt 1 ]; then exit 0; fi\n\
               fi\n\
             done\n\
             exec {real:?} \"$@\"\n",
            counter = hard_eng::git::path_text(&counter)?,
            real = hard_eng::git::path_text(&tool_path("bun")?)?
        ),
    )?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let summary = hard_eng::check::run(&hard_eng::check::Options {
        root: repo.root.clone(),
        base: repo.base.clone(),
        records: repo.records.clone(),
        tools: hard_eng::check::Tools {
            bun: stub.into(),
            store: None,
            is_turn_end: false,
        },
    })?;
    assert!(!summary.passed, "{summary:?}");
    let lines = summary.lines.join("\n");
    assert!(
        lines.contains("js-types: the result cannot be trusted"),
        "{lines}"
    );
    let found = results(&repo)?;
    assert_eq!(found.get("js-types"), Some(&Outcome::Failure), "{found:?}");
    Ok(())
}

#[test]
fn an_untracked_link_is_never_opened_by_the_program_or_given_to_a_tool()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-link")?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let target = scratch("check-link-target")?.join("fault.ts");
    fs::write(&target, "var   untidy  =  {a:1}\n")?;
    std::os::unix::fs::symlink(&target, repo.root.join("packages/shared/src/also.ts"))?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/shared/src/also.ts:1 unknown-changes"),
        "{errors}"
    );
    assert!(!errors.contains("also.ts format"), "{errors}");
    assert!(!errors.contains("also.ts no-var"), "{errors}");
    let found = results(&repo)?;
    assert_eq!(found.get("js-format"), Some(&Outcome::Success), "{found:?}");
    assert_eq!(found.get("js-lint"), Some(&Outcome::Success), "{found:?}");
    assert_eq!(
        found.get("switch-offs-added"),
        Some(&Outcome::Failure),
        "{found:?}"
    );
    Ok(())
}

#[test]
fn a_focused_or_skipped_each_form_is_refused_by_the_switch_off_rule() -> Result<(), Box<dyn Error>>
{
    let forms = [
        "test.only.each([[1]])(\"a %d\", () => {});",
        "test.skip.each([[1]])(\"b %d\", () => {});",
        "describe.only.each([[1]])(\"c %d\", () => {});",
        "describe.skip.each([[1]])(\"d %d\", () => {});",
    ];
    let file = "packages/shared/src/money.test.ts";
    let repo = ready("check-each-form")?;
    let before = fs::read_to_string(repo.root.join(file))?.lines().count();
    for form in forms {
        repo.append(file, &format!("\n{form}\n"))?;
    }
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    for (number, form) in forms.iter().enumerate() {
        let expected = format!(
            "{file}:{} switch-off: this line switches a check off. Remove it and repair what the check reports (switch-offs-added)",
            before + 2 * (number + 1)
        );
        assert!(errors.contains(&expected), "{form}: {errors}");
    }
    Ok(())
}

#[test]
fn a_bad_example_of_each_guarded_fault_blocks_in_the_lint_job() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-guarded-faults")?;
    let before = fs::read_to_string(repo.root.join("packages/shared/src/list.ts"))?
        .lines()
        .count();
    let faults = [
        ("no-var", "var guarded = 1;"),
        ("no-explicit-any", "export const anything: any = 1;"),
        ("no-debugger", "debugger;"),
        ("eqeqeq", "export const same = 1 == 2;"),
        (
            "consistent-type-assertions",
            "export const cast = {} as Record<string, number>;",
        ),
        ("no-non-null-assertion", "export const first = [1][0]!;"),
        ("no-eval", "eval(\"1\");"),
        ("no-dupe-keys", "export const twice = { a: 1, a: 2 };"),
    ];
    let body: String = faults.iter().map(|(_, line)| format!("{line}\n")).collect();
    repo.append("packages/shared/src/list.ts", &format!("\n{body}"))?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    for (index, (rule, line)) in faults.iter().enumerate() {
        let prefix = format!("packages/shared/src/list.ts:{} ", before + 2 + index);
        let found = errors
            .lines()
            .any(|shown| shown.starts_with(&prefix) && shown.contains(&format!("({rule})")));
        assert!(found, "{rule} on {line}: {errors}");
    }
    Ok(())
}

fn format_run(repo: &Repo, base: &str) -> Result<std::process::Output, Box<dyn Error>> {
    Ok(ws::program()?
        .args(["format", "--base", base])
        .current_dir(&repo.root)
        .output()?)
}

#[test]
fn format_writes_what_the_format_job_judges_and_a_second_run_changes_nothing()
-> Result<(), Box<dyn Error>> {
    let repo = ready("format-fix")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const   untidy  =  {a:1}\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    let hint = format!("hard-eng format --base {}", repo.base);
    assert!(errors.contains(&hint), "{errors}");
    assert_eq!(errors.matches(&hint).count(), 1, "{errors}");

    let done = format_run(&repo, &repo.base)?;
    assert_eq!(done.status.code(), Some(0), "{}", text(&done.stderr));
    assert!(
        text(&done.stdout).contains("1 files changed"),
        "{}",
        text(&done.stdout)
    );
    let fixed = fs::read_to_string(repo.root.join("packages/shared/src/money.ts"))?;
    assert!(fixed.contains("export const untidy = { a: 1 };"), "{fixed}");

    let out = repo.run("check")?;
    let errors = text(&out.stderr);
    assert!(!errors.contains("(js-format)"), "{errors}");
    assert_eq!(out.status.code(), Some(0), "{errors}");

    let again = format_run(&repo, &repo.base)?;
    assert_eq!(again.status.code(), Some(0));
    assert!(
        text(&again.stdout).contains("0 files changed"),
        "{}",
        text(&again.stdout)
    );
    Ok(())
}

#[test]
fn format_does_not_touch_a_file_that_the_format_job_does_not_judge() -> Result<(), Box<dyn Error>> {
    let repo = ready("format-outside")?;
    fs::write(
        repo.root.join("packages/shared/src/old.ts"),
        "export const   old  =  {a:1}\n",
    )?;
    git(&repo.root, &["add", "packages/shared/src/old.ts"])?;
    git(&repo.root, &["commit", "-q", "-m", "an untidy file"])?;
    let notes = "{\"a\":   1}\n";
    fs::write(repo.root.join("notes.json"), notes)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const   untidy  =  {a:1}\n",
    )?;
    let done = format_run(&repo, "HEAD")?;
    assert_eq!(done.status.code(), Some(0), "{}", text(&done.stderr));
    assert!(
        text(&done.stdout).contains("1 files changed"),
        "{}",
        text(&done.stdout)
    );
    assert_eq!(
        fs::read_to_string(repo.root.join("packages/shared/src/old.ts"))?,
        "export const   old  =  {a:1}\n"
    );
    assert_eq!(fs::read_to_string(repo.root.join("notes.json"))?, notes);
    Ok(())
}

#[test]
fn format_never_writes_through_a_link() -> Result<(), Box<dyn Error>> {
    let repo = ready("format-link")?;
    let target = scratch("format-link-target")?.join("fault.ts");
    let untidy = "var   untidy  =  {a:1}\n";
    fs::write(&target, untidy)?;
    std::os::unix::fs::symlink(&target, repo.root.join("packages/shared/src/also.ts"))?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const   tidy  =  {a:1}\n",
    )?;
    let done = format_run(&repo, &repo.base)?;
    assert_eq!(done.status.code(), Some(0), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(&target)?, untidy);
    assert!(
        fs::symlink_metadata(repo.root.join("packages/shared/src/also.ts"))?
            .file_type()
            .is_symlink()
    );
    Ok(())
}

#[test]
fn format_names_a_file_that_bun_cannot_parse_and_exits_1() -> Result<(), Box<dyn Error>> {
    let repo = ready("format-unparsable")?;
    fs::write(
        repo.root.join("packages/shared/src/broken.ts"),
        "const = = ;\n",
    )?;
    let done = format_run(&repo, &repo.base)?;
    assert_eq!(done.status.code(), Some(1), "{}", text(&done.stdout));
    let errors = text(&done.stderr);
    assert!(errors.contains("packages/shared/src/broken.ts"), "{errors}");
    assert!(
        errors.contains("Variable declaration expected."),
        "{errors}"
    );
    Ok(())
}

const WRONG_TYPE: &str = "\nexport const touched: number = \"wrong\";\n";

#[test]
fn type_errors_in_two_files_have_two_locations() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-multi-errors")?;
    for name in ["counter", "words"] {
        repo.append(&format!("packages/app-two/src/{name}.ts"), WRONG_TYPE)?;
    }
    let errors = types_text(&repo)?;
    for name in ["counter", "words"] {
        assert!(
            errors
                .lines()
                .any(|line| line.contains(&format!("{name}.ts:")) && line.contains("TS2322")),
            "{errors}"
        );
    }
    refused_only(&repo, "js-types")
}

#[test]
fn inherited_jsonc_settings_are_judged_and_cycles_are_refused() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-jsonc")?;
    let base = repo.root.join("packages/app-two/base.json");
    fs::write(
        &base,
        "{ // settings\n \"extends\": \"../../tsconfig.base.json\", \"compilerOptions\": {\"strict\": false,}, }",
    )?;
    repo.edit("packages/app-two/tsconfig.json", |s| {
        s.replace("../../tsconfig.base.json", "./base")
    })?;
    let errors = types_text(&repo)?;
    assert!(errors.contains("tsconfig.json strict is off"), "{errors}");
    fs::write(&base, r#"{"extends":"./tsconfig.json"}"#)?;
    let errors = types_text(&repo)?;
    assert!(errors.contains("circular extends"), "{errors}");
    Ok(())
}

#[test]
fn every_settings_fault_of_every_package_is_named_in_one_run_with_the_type_errors()
-> Result<(), Box<dyn Error>> {
    let control = ready("check-all-settings-control")?;
    control.append("packages/consumer/src/summary.ts", WRONG_TYPE)?;
    let out = control.run("check")?;
    assert!(
        text(&out.stderr).contains("packages/consumer/src/summary.ts:"),
        "the compiler must report the planted type error when the settings are right: {}",
        text(&out.stderr)
    );
    assert!(
        text(&out.stderr).contains("TS2322"),
        "{}",
        text(&out.stderr)
    );

    let repo = ready("check-all-settings")?;
    repo.append("packages/consumer/src/summary.ts", WRONG_TYPE)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    for (package, flags) in [
        ("app-one", "\"noImplicitAny\": false"),
        (
            "app-two",
            "\"noImplicitAny\": false, \"strictNullChecks\": false, \"checkJs\": false",
        ),
        ("shared", "\"noCheck\": true"),
    ] {
        repo.edit(&format!("packages/{package}/tsconfig.json"), |text| {
            text.replace(
                "\"include\"",
                &format!("\"compilerOptions\": {{ {flags} }}, \"include\""),
            )
        })?;
    }
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    for wanted in [
        "packages/app-one/tsconfig.json noImplicitAny is off",
        "packages/app-two/tsconfig.json noImplicitAny is off",
        "packages/app-two/tsconfig.json strictNullChecks is off",
        "packages/app-two/tsconfig.json checkJs is not on",
        "packages/shared/tsconfig.json noCheck is on",
    ] {
        assert!(errors.contains(wanted), "{wanted}: {errors}");
    }
    let of_consumer = "packages/consumer/src/summary.ts:";
    assert!(
        errors
            .lines()
            .any(|line| line.contains(of_consumer) && line.contains("TS2322")),
        "{errors}"
    );
    Ok(())
}

const ROUND_BASE: &str = "../../tsconfig.base.json";

/// The settings of app-two in the base read only the files named here, and check no JavaScript.
fn one_round_repo(name: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    fs::write(
        repo.root.join("packages/app-two/tsconfig.json"),
        format!(
            r#"{{ "extends": "{ROUND_BASE}", "compilerOptions": {{ "checkJs": false }}, "include": ["src/index.ts", "src/counter.ts", "src/words.ts"] }}"#
        ),
    )?;
    repo.append(
        "packages/app-two/src/counter.ts",
        "\nexport const old: number = \"old\";\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(repo)
}

const LEFT_OUT: &str = "packages/app-two/src/lonely.ts this source file is not in the compiled set";

#[test]
fn settings_left_out_files_and_type_errors_are_told_in_one_round_without_the_old_errors()
-> Result<(), Box<dyn Error>> {
    let repo = one_round_repo("check-one-round")?;
    repo.append("packages/app-two/src/words.ts", WRONG_TYPE)?;
    fs::write(
        repo.root.join("packages/app-two/src/lonely.ts"),
        "export const lonely = 1;\n",
    )?;
    let errors = types_text(&repo)?;
    for wanted in [
        "packages/app-two/tsconfig.json checkJs is not on",
        LEFT_OUT,
        "packages/app-two/src/words.ts:",
        "TS2322",
    ] {
        assert!(errors.contains(wanted), "{wanted}: {errors}");
    }
    assert_eq!(errors.matches("TS2322: Type").count(), 1, "{errors}");
    refused_only(&repo, "js-types")?;
    // No flag ends this fault, so the compiler cannot answer for the time after it.
    repo.edit("packages/app-two/tsconfig.json", |text| {
        text.replace("\"checkJs\"", "\"generateTrace\": \"trace\", \"checkJs\"")
    })?;
    let errors = types_text(&repo)?;
    let waits = "checkJs is not on: the types of this package are not judged yet";
    assert!(errors.contains(waits), "{errors}");
    assert!(!errors.contains("TS2322: Type"), "{errors}");
    Ok(())
}

#[test]
fn type_errors_wait_while_a_left_out_file_can_declare_types_for_the_others()
-> Result<(), Box<dyn Error>> {
    let global = "declare global {\n  var fromLonely: string;\n}\n";
    let cases = [
        ("global", format!("export {{}};\n{global}")),
        ("script", "var fromLonely = \"a\";\n".to_owned()),
        (
            "set-up",
            "import \"matchers\";\n\nexport const lonely = 1;\n".to_owned(),
        ),
    ];
    for (name, lonely) in cases {
        let repo = one_round_repo(&format!("check-one-round-{name}"))?;
        let matchers = repo.root.join("node_modules/matchers");
        fs::create_dir_all(&matchers)?;
        fs::write(
            matchers.join("index.d.ts"),
            format!("export {{}};\n{global}"),
        )?;
        repo.append(
            "packages/app-two/src/words.ts",
            "\nexport const shared: string = fromLonely;\n",
        )?;
        fs::write(repo.root.join("packages/app-two/src/lonely.ts"), lonely)?;
        let errors = types_text(&repo)?;
        let waits = format!("{LEFT_OUT}: it can declare types for other files, so");
        assert!(errors.contains(&waits), "{name}: {errors}");
        assert!(!errors.contains("TS2304"), "{name}: {errors}");
    }
    Ok(())
}

#[test]
fn an_old_type_error_stays_old_beside_settings_that_give_no_answer() -> Result<(), Box<dyn Error>> {
    let repo = one_round_repo("check-one-round-other")?;
    repo.append("packages/app-two/src/words.ts", WRONG_TYPE)?;
    repo.edit("packages/shared/tsconfig.json", |text| {
        let types = "\"compilerOptions\": { \"types\": [\"nothere\"] }, \"include\"";
        text.replace("\"include\"", types)
    })?;
    let errors = types_text(&repo)?;
    assert!(errors.contains("the result cannot be trusted"), "{errors}");
    assert_eq!(errors.matches("TS2322: Type").count(), 1, "{errors}");
    Ok(())
}

#[test]
fn type_errors_wait_while_an_installed_package_has_some_of_its_own() -> Result<(), Box<dyn Error>> {
    let repo = one_round_repo("check-one-round-installed")?;
    let broken = repo.root.join("node_modules/broken");
    fs::create_dir_all(&broken)?;
    let twice = "export type Twice = 1;\nexport type Twice = 2;\n";
    fs::write(broken.join("index.d.ts"), twice)?;
    repo.edit("packages/app-two/tsconfig.json", |text| {
        text.replace("\"checkJs\"", "\"skipLibCheck\": false, \"checkJs\"")
    })?;
    let uses = format!("\nexport type {{ Twice }} from \"broken\";\n{WRONG_TYPE}");
    repo.append("packages/app-two/src/words.ts", &uses)?;
    let errors = types_text(&repo)?;
    let waits = "packages/app-two/tsconfig.json the types of these files are not judged yet";
    assert!(errors.contains(waits), "{errors}");
    assert!(!errors.contains("TS2322: Type"), "{errors}");
    assert!(!errors.contains("TS2300"), "{errors}");
    Ok(())
}

const DASH_NAMES: [&str; 2] = ["-c.ts", "--foo.ts"];

fn write_dash_files(repo: &Repo) -> Result<(), Box<dyn Error>> {
    for name in DASH_NAMES {
        fs::write(
            repo.root.join(name),
            "var   untidy  =  {a:1}\nexport { untidy };\n",
        )?;
    }
    Ok(())
}

#[test]
fn a_file_name_that_starts_with_a_dash_is_a_path_for_every_tool_of_check()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-dash-names")?;
    write_dash_files(&repo)?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const   untidy  =  {a:1}\n",
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    for name in DASH_NAMES {
        let file = name.to_owned();
        assert!(
            errors.contains(&format!("{file} format")),
            "{file}: {errors}"
        );
        assert!(
            errors.contains(&format!("{file}:1 eslint(no-var)")),
            "{file}: {errors}"
        );
    }
    assert!(
        errors.contains("packages/shared/src/money.ts format"),
        "{errors}"
    );
    Ok(())
}

#[test]
fn format_formats_a_file_name_that_starts_with_a_dash() -> Result<(), Box<dyn Error>> {
    let repo = ready("format-dash-names")?;
    write_dash_files(&repo)?;
    let done = format_run(&repo, &repo.base)?;
    assert_eq!(done.status.code(), Some(0), "{}", text(&done.stderr));
    for name in DASH_NAMES {
        let formatted = fs::read_to_string(repo.root.join(name))?;
        assert!(
            formatted.starts_with("var untidy = { a: 1 };"),
            "{name}: {formatted}"
        );
    }
    Ok(())
}

#[test]
fn a_folder_name_that_starts_with_a_dash_is_a_path_for_the_compiler_the_test_run_and_the_probe()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("dash-package")?;
    repo.edit("package.json", |text| {
        text.replace("\"packages/*\"", "\"packages/*\",\n    \"-lib\"")
    })?;
    let folder = repo.root.join("-lib");
    fs::create_dir_all(folder.join("src"))?;
    fs::write(
        folder.join("package.json"),
        "{\n  \"name\": \"@fixture/dash-lib\",\n  \"version\": \"1.0.0\",\n  \"private\": true,\n  \"type\": \"module\"\n}\n",
    )?;
    fs::write(
        folder.join("tsconfig.json"),
        "{\n  \"extends\": \"../tsconfig.base.json\",\n  \"include\": [\"src\"]\n}\n",
    )?;
    fs::write(folder.join("src/lib.ts"), "export const one = 1;\n")?;
    fs::write(
        folder.join("src/lib.test.ts"),
        "import { expect, test } from \"bun:test\";\nimport { one } from \"./lib\";\n\ntest(\"one\", () => {\n  expect(one).toBe(1);\n});\n",
    )?;
    fs::write(
        folder.join("src/only-types.ts"),
        "export type Id = number;\n",
    )?;
    locks::commit_matching_lock(&mut repo)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let checked = repo.run("check")?;
    assert_eq!(
        checked.status.code(),
        Some(0),
        "{}{}",
        text(&checked.stdout),
        text(&checked.stderr)
    );
    let verified = repo.run("verify")?;
    assert_eq!(
        verified.status.code(),
        Some(0),
        "{}{}",
        text(&verified.stdout),
        text(&verified.stderr)
    );
    Ok(())
}

fn read_only_untidy(repo: &Repo, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let path = repo.root.join(name);
    fs::write(&path, "const   untidy  =  1\n")?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444))?;
    assert!(
        fs::OpenOptions::new().write(true).open(&path).is_err(),
        "this user can still write a read-only file"
    );
    Ok(path)
}

#[test]
fn format_shows_every_failure_that_bun_reports_and_no_claim_it_cannot_establish()
-> Result<(), Box<dyn Error>> {
    let repo = ready("format-four-failures")?;
    fs::write(repo.root.join("syn1.ts"), "const = = ;\n")?;
    fs::write(repo.root.join("syn2.ts"), "let ;;; = \n")?;
    fs::write(repo.root.join("bad8.ts"), b"const   u = \"\xff\"\n")?;
    fs::write(repo.root.join("fine.ts"), "const   fine  =  1\n")?;
    let locked = read_only_untidy(&repo, "ro.ts")?;
    let done = format_run(&repo, &repo.base)?;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o644))?;
    assert_eq!(done.status.code(), Some(1), "{}", text(&done.stdout));
    let errors = text(&done.stderr);
    for name in ["syn1.ts", "syn2.ts", "bad8.ts", "ro.ts"] {
        assert!(errors.contains(name), "{name}: {errors}");
    }
    assert!(errors.contains("Permission denied"), "{errors}");
    assert!(!errors.contains("bun fmt reported"), "{errors}");
    assert!(!errors.contains("files changed"), "{errors}");
    assert!(!errors.contains("syntax"), "{errors}");
    assert_eq!(
        fs::read_to_string(repo.root.join("fine.ts"))?,
        "const fine = 1;\n"
    );
    Ok(())
}

#[test]
fn format_of_a_read_only_file_alone_names_the_permission_and_not_a_syntax_error()
-> Result<(), Box<dyn Error>> {
    let repo = ready("format-read-only")?;
    let locked = read_only_untidy(&repo, "ro.ts")?;
    let done = format_run(&repo, &repo.base)?;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o644))?;
    assert_eq!(done.status.code(), Some(1), "{}", text(&done.stdout));
    let errors = text(&done.stderr);
    assert!(errors.contains("Permission denied"), "{errors}");
    assert!(!errors.contains("bun fmt reported"), "{errors}");
    assert!(!errors.contains("files not formatted"), "{errors}");
    assert!(!errors.contains("syntax"), "{errors}");
    Ok(())
}

#[test]
fn format_of_a_file_name_that_looks_like_a_failure_line_gives_no_count()
-> Result<(), Box<dyn Error>> {
    let repo = ready("format-odd-name")?;
    fs::write(repo.root.join("one\n  x two.ts"), "const = = ;\n")?;
    let done = format_run(&repo, &repo.base)?;
    assert_eq!(done.status.code(), Some(1), "{}", text(&done.stdout));
    let errors = text(&done.stderr);
    assert!(
        errors.contains("Variable declaration expected."),
        "{errors}"
    );
    assert!(!errors.contains("failures"), "{errors}");
    assert!(!errors.contains("files changed"), "{errors}");
    Ok(())
}

#[test]
fn grouped_file_counts_in_real_bun_type_reports() -> Result<(), Box<dyn Error>> {
    use hard_eng::report::{Format, Outcome as Report, read};
    let dir = scratch("check-grouped-count")?;
    let bun = tool_path("bun")?;
    fs::write(
        dir.join("tsconfig.json"),
        r#"{"compilerOptions":{"noEmit":true,"types":[]}}"#,
    )?;
    for i in 0..1001 {
        fs::write(dir.join(format!("item{i}.ts")), "export const item = 1;\n")?;
    }
    let report = dir.join("summary.txt");
    for valid in [true, false] {
        if !valid {
            fs::write(dir.join("item0.ts"), "export const item: number = 'bad';\n")?;
        }
        let out = hard_eng::work::tool_command(&bun, &dir)
            .args([
                "--config=/dev/null",
                "check",
                "--no-script",
                "--no-pretty",
                "--all",
                "-p",
                "tsconfig.json",
            ])
            .output()?;
        let summary = format!("{}{}", text(&out.stdout), text(&out.stderr));
        assert_eq!(out.status.success(), valid, "{summary}");
        let count = summary
            .split_whitespace()
            .find(|word| word.starts_with("1,"))
            .ok_or_else(|| format!("expected a grouped count in {summary}"))?;
        fs::write(&report, &summary)?;
        let result = read(&Format::BunCheck, out.status.code(), &report);
        if valid {
            assert_eq!(result, Report::Pass);
            for broken in ["1,01", "1,,001", "0,001", "1,00x", "1000,001", ",001"] {
                fs::write(&report, summary.replace(count, broken))?;
                assert!(
                    matches!(
                        read(&Format::BunCheck, Some(0), &report),
                        Report::Invalid(_)
                    ),
                    "{broken}"
                );
            }
        } else {
            assert!(
                matches!(result, Report::Findings { count: 1, .. }),
                "{result:?}"
            );
        }
    }
    Ok(())
}

fn plant_incremental_cache(repo: &Repo, config: &str, info: &str) -> Result<(), Box<dyn Error>> {
    let bun = tool_path("bun")?;
    let made = Command::new(&bun)
        .args([
            "check",
            "--no-script",
            "-p",
            config,
            "--no-pretty",
            "--incremental",
        ])
        .current_dir(&repo.root)
        .output()?;
    assert!(
        made.status.success() && text(&made.stderr).contains("No type errors"),
        "{}",
        text(&made.stderr)
    );
    let path = repo.root.join(info);
    assert!(fs::read(&path)?.starts_with(b"bun check"));
    Ok(())
}

#[test]
fn a_real_incremental_cache_never_shortens_the_compile() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-planted-build-info")?;
    repo.edit("packages/app-two/tsconfig.json", |text| {
        text.replace(
            "\"include\"",
            "\"compilerOptions\": { \"incremental\": true, \"tsBuildInfoFile\": \"./planted.tsbuildinfo\" }, \"include\"",
        )
    })?;
    plant_incremental_cache(
        &repo,
        "packages/app-two/tsconfig.json",
        "packages/app-two/planted.bun-check.tsbuildinfo",
    )?;
    repo.append(
        "packages/app-two/src/words.ts",
        "\nexport const wrong: number = \"text\";\n",
    )?;
    let planted = fs::read(
        repo.root
            .join("packages/app-two/planted.bun-check.tsbuildinfo"),
    )?;
    let out = repo.run("check")?;
    assert_eq!(
        planted,
        fs::read(
            repo.root
                .join("packages/app-two/planted.bun-check.tsbuildinfo")
        )?,
        "the job must not write the build-info file"
    );
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/app-two/src/words.ts:"),
        "{errors}"
    );
    assert!(errors.contains("TS2322"), "{errors}");
    refused_only(&repo, "js-types")
}

const REFERENCING_ROOT: &str = r#"{ "files": [], "references": [{ "path": "./tsconfig.src.json" }, { "path": "./tsconfig.tests.json" }] }"#;
const SRC_PROJECT: &str = r#"{ "extends": "../../tsconfig.base.json", "include": ["src"], "exclude": ["src/**/*.test.ts"] }"#;
const TESTS_PROJECT: &str =
    r#"{ "extends": "../../tsconfig.base.json", "include": ["src/**/*.test.ts"] }"#;
const TWICE: &str = "\nexport function twice(value: number): number {\n  return value * 2;\n}\n";

fn references_repo(name: &str, root: &str, src: &str, tests: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    let folder = repo.root.join("packages/app-two");
    fs::write(folder.join("tsconfig.json"), root)?;
    fs::write(folder.join("tsconfig.src.json"), src)?;
    fs::write(folder.join("tsconfig.tests.json"), tests)?;
    repo.append("packages/app-two/src/words.ts", TWICE)?;
    Ok(repo)
}

fn types_text(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let out = repo.run("check")?;
    Ok(format!("{}{}", text(&out.stdout), text(&out.stderr)))
}

#[test]
fn a_root_with_references_compiles_each_project_and_passes_when_all_are_clean()
-> Result<(), Box<dyn Error>> {
    let repo = references_repo(
        "check-refs-clean",
        REFERENCING_ROOT,
        SRC_PROJECT,
        TESTS_PROJECT,
    )?;
    let out = repo.run("check")?;
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let found = results(&repo)?;
    assert_eq!(found.get("js-types"), Some(&Outcome::Success), "{found:?}");
    Ok(())
}

#[test]
fn a_type_error_in_the_second_referenced_project_is_one_finding_with_file_and_line()
-> Result<(), Box<dyn Error>> {
    let repo = references_repo(
        "check-refs-second",
        REFERENCING_ROOT,
        SRC_PROJECT,
        TESTS_PROJECT,
    )?;
    repo.append(
        "packages/app-two/src/counter.test.ts",
        "\nexport const wrong: number = \"text\";\n",
    )?;
    let errors = types_text(&repo)?;
    assert_eq!(
        errors
            .matches("packages/app-two/src/counter.test.ts:")
            .count(),
        1,
        "{errors}"
    );
    assert!(errors.contains("TS2322"), "{errors}");
    refused_only(&repo, "js-types")
}

#[test]
fn a_referenced_project_with_check_js_off_is_refused_by_the_name_of_its_file()
-> Result<(), Box<dyn Error>> {
    let root = r#"{ "compilerOptions": { "checkJs": true }, "files": [], "references": [{ "path": "./tsconfig.src.json" }, { "path": "./tsconfig.tests.json" }] }"#;
    let tests = r#"{ "extends": "../../tsconfig.base.json", "compilerOptions": { "checkJs": false }, "include": ["src/**/*.test.ts"] }"#;
    let repo = references_repo("check-refs-checkjs", root, SRC_PROJECT, tests)?;
    let errors = types_text(&repo)?;
    assert_eq!(
        errors
            .matches("packages/app-two/tsconfig.tests.json checkJs is not on")
            .count(),
        1,
        "{errors}"
    );
    assert!(
        !errors.contains("packages/app-two/tsconfig.json "),
        "{errors}"
    );
    refused_only(&repo, "js-types")
}

#[test]
fn a_file_that_two_projects_compile_gives_each_finding_once() -> Result<(), Box<dyn Error>> {
    let wide = r#"{ "extends": "../../tsconfig.base.json", "include": ["src"] }"#;
    let repo = references_repo("check-refs-twice", REFERENCING_ROOT, SRC_PROJECT, wide)?;
    repo.append(
        "packages/app-two/src/counter.ts",
        "\nexport const wrong: number = \"text\";\n",
    )?;
    let errors = types_text(&repo)?;
    assert_eq!(
        errors.matches("packages/app-two/src/counter.ts:").count(),
        1,
        "{errors}"
    );
    refused_only(&repo, "js-types")
}

#[test]
fn a_source_file_in_no_project_of_the_package_is_refused_as_before() -> Result<(), Box<dyn Error>> {
    let repo = references_repo(
        "check-refs-orphan",
        REFERENCING_ROOT,
        SRC_PROJECT,
        TESTS_PROJECT,
    )?;
    fs::write(
        repo.root.join("packages/app-two/tsconfig.src.json"),
        r#"{ "extends": "../../tsconfig.base.json", "include": ["src/index.ts", "src/counter.ts"] }"#,
    )?;
    fs::write(
        repo.root.join("packages/app-two/src/lonely.ts"),
        "export const lonely = 1;\n",
    )?;
    let errors = types_text(&repo)?;
    assert!(
        errors
            .contains("packages/app-two/src/lonely.ts this source file is not in the compiled set"),
        "{errors}"
    );
    refused_only(&repo, "js-types")
}

#[test]
fn a_root_that_lists_no_file_and_has_no_reference_gives_one_row_that_names_the_cause()
-> Result<(), Box<dyn Error>> {
    let repo = references_repo(
        "check-refs-empty",
        r#"{ "files": [] }"#,
        SRC_PROJECT,
        TESTS_PROJECT,
    )?;
    let errors = types_text(&repo)?;
    assert_eq!(
        errors
            .matches("packages/app-two/tsconfig.json lists no file and has no reference")
            .count(),
        1,
        "{errors}"
    );
    assert!(!errors.contains("not in the compiled set"), "{errors}");
    refused_only(&repo, "js-types")
}

#[test]
fn a_reference_that_leaves_the_package_or_chains_or_cannot_be_read_is_refused_by_name()
-> Result<(), Box<dyn Error>> {
    let outside = r#"{ "files": [], "references": [{ "path": "../shared/tsconfig.json" }] }"#;
    let chained = r#"{ "extends": "../../tsconfig.base.json", "include": ["src"], "references": [{ "path": "./tsconfig.tests.json" }] }"#;
    let missing = r#"{ "files": [], "references": [{ "path": "./tsconfig.gone.json" }, { "path": "./tsconfig.src.json" }] }"#;
    let rows = [
        (
            outside,
            SRC_PROJECT,
            "packages/app-two/tsconfig.json the reference ../shared/tsconfig.json leaves the package",
        ),
        (
            REFERENCING_ROOT,
            chained,
            "packages/app-two/tsconfig.src.json has references of its own",
        ),
        (
            missing,
            SRC_PROJECT,
            "packages/app-two/tsconfig.gone.json cannot be read, or it is a link, or it is not a regular file",
        ),
    ];
    for (number, (root, src, wanted)) in rows.iter().enumerate() {
        let repo = references_repo(
            &format!("check-refs-refused-{number}"),
            root,
            src,
            TESTS_PROJECT,
        )?;
        let errors = types_text(&repo)?;
        assert!(errors.contains(wanted), "row {number}: {errors}");
        refused_only(&repo, "js-types")?;
    }
    Ok(())
}

#[test]
fn a_reference_that_is_a_link_is_refused_and_never_followed() -> Result<(), Box<dyn Error>> {
    let repo = references_repo(
        "check-refs-link",
        REFERENCING_ROOT,
        SRC_PROJECT,
        TESTS_PROJECT,
    )?;
    let folder = repo.root.join("packages/app-two");
    fs::rename(
        folder.join("tsconfig.tests.json"),
        folder.join("tsconfig.real.json"),
    )?;
    std::os::unix::fs::symlink("tsconfig.real.json", folder.join("tsconfig.tests.json"))?;
    let errors = types_text(&repo)?;
    assert!(
        errors.contains(
            "packages/app-two/tsconfig.tests.json cannot be read, or it is a link, or it is not a regular file"
        ),
        "{errors}"
    );
    refused_only(&repo, "js-types")
}

#[test]
fn a_change_to_a_referenced_settings_file_changes_the_identity_of_the_job()
-> Result<(), Box<dyn Error>> {
    let repo = references_repo(
        "check-refs-identity",
        REFERENCING_ROOT,
        SRC_PROJECT,
        TESTS_PROJECT,
    )?;
    let first = repo.run("check")?;
    assert_eq!(first.status.code(), Some(0), "{}", text(&first.stderr));
    let before = repo.records(&["js-types"])?["js-types"].inputs.clone();
    fs::remove_dir_all(&repo.records)?;
    fs::write(
        repo.root.join("packages/app-two/tsconfig.tests.json"),
        r#"{ "extends": "../../tsconfig.base.json", "include": ["src/**/*.test.ts", "src/index.ts"] }"#,
    )?;
    let second = repo.run("check")?;
    assert_eq!(second.status.code(), Some(0), "{}", text(&second.stderr));
    let after = repo.records(&["js-types"])?["js-types"].inputs.clone();
    assert_ne!(before, after);
    Ok(())
}

#[test]
fn a_build_info_file_beside_a_referenced_project_never_shortens_its_compile()
-> Result<(), Box<dyn Error>> {
    let tests = r#"{ "extends": "../../tsconfig.base.json", "compilerOptions": { "incremental": true, "tsBuildInfoFile": "./planted.tsbuildinfo" }, "include": ["src/**/*.test.ts"] }"#;
    let repo = references_repo("check-refs-planted", REFERENCING_ROOT, SRC_PROJECT, tests)?;
    plant_incremental_cache(
        &repo,
        "packages/app-two/tsconfig.tests.json",
        "packages/app-two/planted.bun-check.tsbuildinfo",
    )?;
    repo.append(
        "packages/app-two/src/counter.test.ts",
        "\nexport const wrong: number = \"text\";\n",
    )?;
    let errors = types_text(&repo)?;
    assert!(
        errors.contains("packages/app-two/src/counter.test.ts:"),
        "{errors}"
    );
    refused_only(&repo, "js-types")
}

const PROBED_ERROR: &str = "\nexport const probed: string = globalThis.probeGlobal;\n";
const PROBED_CLEAN: &str = "\nexport const probed: number = globalThis.probeGlobal;\n";
const WITH_PROBE_TYPES: &str = r#""compilerOptions": { "types": ["bun", "@fixture-types/probe"] }"#;

fn plant_type_package(repo: &Repo) -> Result<(), Box<dyn Error>> {
    let folder = repo
        .root
        .join("packages/app-two/node_modules/@fixture-types/probe");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("package.json"),
        "{\"name\":\"@fixture-types/probe\",\"version\":\"1.0.0\",\"types\":\"index.d.ts\"}\n",
    )?;
    fs::write(
        folder.join("index.d.ts"),
        "declare var probeGlobal: number;\n",
    )?;
    assert!(!repo.root.join("node_modules/@fixture-types").exists());
    Ok(())
}

fn plain_types_repo(
    name: &str,
    probe_line: &str,
    with_package: bool,
) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    repo.edit("packages/app-two/tsconfig.json", |text| {
        text.replace("\"include\"", &format!("{WITH_PROBE_TYPES}, \"include\""))
    })?;
    if with_package {
        plant_type_package(&repo)?;
    }
    repo.append("packages/app-two/src/words.ts", probe_line)?;
    Ok(repo)
}

fn referenced_types_repo(
    name: &str,
    probe_line: &str,
    with_package: bool,
) -> Result<Repo, Box<dyn Error>> {
    let src = r#"{ "extends": "../../tsconfig.base.json", "compilerOptions": { "types": ["bun", "@fixture-types/probe"] }, "include": ["src"], "exclude": ["src/**/*.test.ts"] }"#;
    let tests = r#"{ "extends": "../../tsconfig.base.json", "compilerOptions": { "types": ["bun", "@fixture-types/probe"] }, "include": ["src/**/*.test.ts"] }"#;
    let repo = references_repo(name, REFERENCING_ROOT, src, tests)?;
    if with_package {
        plant_type_package(&repo)?;
    }
    repo.append("packages/app-two/src/words.ts", probe_line)?;
    Ok(repo)
}

#[test]
fn a_type_package_in_the_package_own_modules_is_resolved_from_the_settings_file_in_both_forms()
-> Result<(), Box<dyn Error>> {
    for (form, repo) in [
        (
            "plain",
            plain_types_repo("check-types-plain", PROBED_ERROR, true)?,
        ),
        (
            "referenced",
            referenced_types_repo("check-types-ref", PROBED_ERROR, true)?,
        ),
    ] {
        let errors = types_text(&repo)?;
        assert!(
            errors.contains("packages/app-two/src/words.ts:"),
            "{form}: {errors}"
        );
        assert!(errors.contains("TS2322"), "{form}: {errors}");
        assert!(!errors.contains("TS2688"), "{form}: {errors}");
        refused_only(&repo, "js-types")?;
    }
    for (form, repo) in [
        (
            "plain",
            plain_types_repo("check-types-plain-clean", PROBED_CLEAN, true)?,
        ),
        (
            "referenced",
            referenced_types_repo("check-types-ref-clean", PROBED_CLEAN, true)?,
        ),
    ] {
        let out = repo.run("check")?;
        assert_eq!(
            out.status.code(),
            Some(0),
            "{form}: {}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
    }
    Ok(())
}

#[test]
fn a_build_info_file_name_without_incremental_or_composite_is_ignored_by_the_compiler_and_writes_nothing()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-build-info-name-only")?;
    repo.edit("packages/app-two/tsconfig.json", |text| {
        text.replace(
            "\"include\"",
            "\"compilerOptions\": { \"tsBuildInfoFile\": \"./named.tsbuildinfo\" }, \"include\"",
        )
    })?;
    repo.append(
        "packages/app-two/src/words.ts",
        "\nexport const wrong: number = \"text\";\n",
    )?;
    let errors = types_text(&repo)?;
    assert!(
        errors.contains("packages/app-two/src/words.ts:"),
        "{errors}"
    );
    assert!(errors.contains("TS2322"), "{errors}");
    assert!(
        !repo
            .root
            .join("packages/app-two/named.tsbuildinfo")
            .exists()
    );
    refused_only(&repo, "js-types")
}
#[test]
fn a_missing_type_package_is_one_row_for_the_project_with_the_compilers_own_error_line()
-> Result<(), Box<dyn Error>> {
    for (form, file, repo) in [
        (
            "plain",
            "packages/app-two/tsconfig.json",
            plain_types_repo("check-types-missing", PROBED_CLEAN, false)?,
        ),
        (
            "referenced",
            "packages/app-two/tsconfig.src.json",
            referenced_types_repo("check-types-ref-missing", PROBED_CLEAN, false)?,
        ),
    ] {
        let errors = types_text(&repo)?;
        let row = format!("{file} the compiler cannot list the compiled files: error TS2688");
        assert_eq!(errors.matches(&row).count(), 1, "{form}: {errors}");
        assert!(
            errors.contains("Cannot find type definition file for '@fixture-types/probe'"),
            "{form}: {errors}"
        );
        assert!(
            !errors.contains("not in the compiled set"),
            "{form}: {errors}"
        );
        assert!(
            !errors.contains("is outside the project"),
            "{form}: {errors}"
        );
        refused_only(&repo, "js-types")?;
        let records = repo.records(&["js-types"])?;
        let Evidence::ToolReport { path } = &records["js-types"].evidence else {
            return Err("the evidence is not a tool report".into());
        };
        assert!(fs::read_to_string(path)?.contains("TS2688"), "{form}");
    }
    Ok(())
}

#[test]
fn a_non_text_reference_is_refused_by_file_and_cause() -> Result<(), Box<dyn Error>> {
    let repo = references_repo(
        "check-refs-panic",
        r#"{ "files": [], "references": [{ "path": 123 }] }"#,
        SRC_PROJECT,
        TESTS_PROJECT,
    )?;
    let errors = types_text(&repo)?;
    assert!(
        errors.contains(
            "packages/app-two/tsconfig.json the compiler cannot read the effective settings: a reference needs a text path"
        ),
        "{errors}"
    );
    refused_only(&repo, "js-types")
}

#[test]
fn an_absolute_reference_and_a_reference_to_the_file_itself_are_refused_with_their_own_words()
-> Result<(), Box<dyn Error>> {
    let dummy = repo("check-refs-own-words-path", false)?;
    let absolute = dummy.root.join("packages/app-two/tsconfig.src.json");
    let absolute = hard_eng::git::path_text(&absolute)?.to_owned();
    let rows = [
        (
            format!(r#"{{ "files": [], "references": [{{ "path": "{absolute}" }}] }}"#),
            format!(
                "the reference {absolute} is an absolute path, which is not supported; use a path relative to the settings file"
            ),
        ),
        (
            r#"{ "files": [], "references": [{ "path": "." }] }"#.to_owned(),
            "the reference . refers to the settings file itself".to_owned(),
        ),
        (
            r#"{ "files": [], "references": [{ "path": "./tsconfig.json" }] }"#.to_owned(),
            "the reference ./tsconfig.json refers to the settings file itself".to_owned(),
        ),
    ];
    for (number, (root, wanted)) in rows.iter().enumerate() {
        let repo = references_repo(
            &format!("check-refs-own-words-{number}"),
            root,
            SRC_PROJECT,
            TESTS_PROJECT,
        )?;
        let errors = types_text(&repo)?;
        assert!(
            errors.contains(&format!("packages/app-two/tsconfig.json {wanted}")),
            "row {number}: {errors}"
        );
        assert!(
            !errors.contains("leaves the package"),
            "row {number}: {errors}"
        );
    }
    Ok(())
}

fn snapshot(folder: &Path) -> Result<BTreeMap<String, Vec<u8>>, Box<dyn Error>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next)? {
            let path = entry?.path();
            if path
                .file_name()
                .is_some_and(|name| name == ".git" || name == "node_modules")
            {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(folder)?;
                found.insert(
                    hard_eng::git::path_text(relative)?.to_owned(),
                    fs::read(&path)?,
                );
            }
        }
    }
    Ok(found)
}

#[test]
fn a_setting_that_makes_the_compiler_write_a_file_is_refused_before_any_start_and_the_tree_stays_equal()
-> Result<(), Box<dyn Error>> {
    let plain = ready("check-trace-plain")?;
    plain.edit("packages/app-two/tsconfig.json", |text| {
        text.replace(
            "\"include\"",
            "\"compilerOptions\": { \"generateTrace\": \"./trace\" }, \"include\"",
        )
    })?;
    plain.append("packages/app-two/src/words.ts", TWICE)?;
    let src = r#"{ "extends": "../../tsconfig.base.json", "compilerOptions": { "generateTrace": "./trace" }, "include": ["src"], "exclude": ["src/**/*.test.ts"] }"#;
    let referenced = references_repo("check-trace-ref", REFERENCING_ROOT, src, TESTS_PROJECT)?;
    for (form, repo, file) in [
        ("plain", plain, "packages/app-two/tsconfig.json"),
        (
            "referenced",
            referenced,
            "packages/app-two/tsconfig.src.json",
        ),
    ] {
        let kept = repo.root.join("packages/app-two/trace/trace.json");
        fs::create_dir_all(kept.parent().ok_or("no parent")?)?;
        fs::write(&kept, "{}\n")?;
        let before = snapshot(&repo.root)?;
        let errors = types_text(&repo)?;
        assert!(
            errors.contains(&format!(
                "{file} generateTrace is set, so the compiler would write"
            )),
            "{form}: {errors}"
        );
        assert_eq!(
            before,
            snapshot(&repo.root)?,
            "{form}: the project tree changed"
        );
        refused_only(&repo, "js-types")?;
    }
    Ok(())
}

fn js_types_inputs(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let _ = repo.run("check")?;
    let inputs = repo.records(&["js-types"])?["js-types"].inputs.clone();
    fs::remove_dir_all(&repo.records)?;
    Ok(inputs)
}

#[test]
fn a_change_in_a_file_that_a_settings_file_inherits_from_changes_the_identity_of_the_job()
-> Result<(), Box<dyn Error>> {
    let ignored = r#"{ "extends": "./base.local.json", "include": ["src/**/*.test.ts"] }"#;
    let repo = references_repo(
        "check-identity-ignored",
        REFERENCING_ROOT,
        SRC_PROJECT,
        ignored,
    )?;
    repo.append(".gitignore", "\nbase.local.json\n")?;
    let local = repo.root.join("packages/app-two/base.local.json");
    fs::write(&local, r#"{ "extends": "../../tsconfig.base.json" }"#)?;
    let before = js_types_inputs(&repo)?;
    fs::write(
        &local,
        r#"{ "extends": "../../tsconfig.base.json", "compilerOptions": { "noUnusedLocals": true } }"#,
    )?;
    assert_ne!(before, js_types_inputs(&repo)?, "ignored base file");

    let repo = ready("check-identity-dependency")?;
    let package = repo.root.join("packages/app-two");
    let shared = package.join("node_modules/@fixture/base-config");
    fs::create_dir_all(&shared)?;
    fs::write(
        shared.join("package.json"),
        r#"{"name":"@fixture/base-config","version":"1.0.0"}"#,
    )?;
    fs::write(
        shared.join("tsconfig.json"),
        r#"{ "extends": "../../../../../tsconfig.base.json" }"#,
    )?;
    fs::write(
        package.join("tsconfig.json"),
        r#"{ "extends": "@fixture/base-config/tsconfig.json", "include": ["src"] }"#,
    )?;
    repo.append("packages/app-two/src/words.ts", TWICE)?;
    let out = repo.run("check")?;
    let refused = "packages/app-two/tsconfig.json extends @fixture/base-config/tsconfig.json: cannot resolve settings base @fixture/base-config/tsconfig.json: a package path is not followed). Name the settings file by a relative path.";
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(said.contains(refused), "{said}");
    assert_eq!(
        repo.records(&["js-types"])?["js-types"].result,
        Outcome::Failure
    );
    fs::remove_dir_all(&repo.records)?;
    fs::write(
        package.join("tsconfig.json"),
        r#"{ "extends": "./node_modules/@fixture/base-config/tsconfig.json", "include": ["src"] }"#,
    )?;
    let before = js_types_inputs(&repo)?;
    fs::write(
        shared.join("tsconfig.json"),
        r#"{ "extends": "../../../../../tsconfig.base.json", "compilerOptions": { "noUnusedLocals": true } }"#,
    )?;
    assert_ne!(before, js_types_inputs(&repo)?, "dependency file");
    Ok(())
}

#[test]
fn the_job_preserves_type_errors_across_emit_and_build_settings() -> Result<(), Box<dyn Error>> {
    let bun = tool_path("bun")?;
    let projects = [
        ("plain", r#"{}"#),
        (
            "declaration",
            r#"{ "declaration": true, "declarationMap": true }"#,
        ),
        ("composite", r#"{ "composite": true }"#),
        (
            "composite-map",
            r#"{ "composite": true, "declarationMap": true }"#,
        ),
        (
            "composite-only",
            r#"{ "composite": true, "emitDeclarationOnly": true }"#,
        ),
        ("incremental", r#"{ "incremental": true }"#),
    ];
    for (name, options) in projects {
        let folder = scratch(&format!("check-flags-{name}"))?;
        fs::create_dir_all(folder.join("src"))?;
        fs::write(folder.join("src/a.ts"), "export const a: string = 1;\n")?;
        let body = r#"{ "compilerOptions": { "strict": true, "module": "esnext", "outDir": "./o" }, "include": ["src"] }"#;
        let mut config: serde_json::Value = serde_json::from_str(body)?;
        let extra: serde_json::Value = serde_json::from_str(options)?;
        if let (Some(target), Some(extra)) =
            (config["compilerOptions"].as_object_mut(), extra.as_object())
        {
            target.extend(extra.clone());
        }
        fs::write(folder.join("tsconfig.json"), config.to_string())?;
        let flags = hard_eng::tsc::job_flags(&config.to_string());
        let base = Command::new(&bun)
            .args(["check", "--no-script", "-p", "tsconfig.json", "--no-pretty"])
            .current_dir(&folder)
            .output()?;
        assert!(
            text(&base.stdout).contains("TS2322"),
            "{name}: {}",
            text(&base.stdout)
        );
        let run = Command::new(&bun)
            .args(["check", "--no-script", "-p", "tsconfig.json", "--no-pretty"])
            .args(&flags)
            .current_dir(&folder)
            .output()?;
        let said = text(&run.stdout);
        assert_eq!(base.stdout, run.stdout, "{name}: {said}");
        assert!(said.contains("TS2322"), "{name}: {said}");
        assert!(!said.contains("TS5069"), "{name}: {said}");
    }
    Ok(())
}

#[test]
fn a_composite_project_with_a_declaration_map_compiles_and_a_planted_error_gives_ts2322()
-> Result<(), Box<dyn Error>> {
    for (name, options) in [
        ("map", "\"composite\": true, \"declarationMap\": true"),
        ("only", "\"composite\": true, \"emitDeclarationOnly\": true"),
    ] {
        let repo = ready(&format!("check-composite-{name}"))?;
        repo.edit("packages/app-two/tsconfig.json", |text| {
            text.replace(
                "\"include\"",
                &format!("\"compilerOptions\": {{ {options} }}, \"include\""),
            )
        })?;
        repo.append(
            "packages/app-two/src/words.ts",
            "\nexport const wrong: number = \"text\";\n",
        )?;
        let errors = types_text(&repo)?;
        assert!(
            errors.contains("packages/app-two/src/words.ts:"),
            "{name}: {errors}"
        );
        assert!(errors.contains("TS2322"), "{name}: {errors}");
        assert!(!errors.contains("TS5069"), "{name}: {errors}");
        refused_only(&repo, "js-types")?;
    }
    Ok(())
}

#[test]
fn a_file_named_like_a_finding_part_is_listed_and_compiled_and_its_type_error_is_reported()
-> Result<(), Box<dyn Error>> {
    for name in ["error TS.ts", "error TS2322.ts"] {
        let clean = ready("check-odd-name-clean")?;
        fs::write(
            clean.root.join("packages/app-two/src").join(name),
            "export const a: number = 1;\n",
        )?;
        let out = clean.run("check")?;
        assert_eq!(
            out.status.code(),
            Some(0),
            "{name}: {}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
        let broken = ready("check-odd-name-broken")?;
        fs::write(
            broken.root.join("packages/app-two/src").join(name),
            "export const a: number = \"text\";\n",
        )?;
        let errors = types_text(&broken)?;
        assert!(
            errors.contains(&format!("packages/app-two/src/{name}:1 TS2322")),
            "{name}: {errors}"
        );
        assert!(!errors.contains("unknown line"), "{name}: {errors}");
        fs::remove_dir_all(&clean.records)?;
        fs::remove_dir_all(&broken.records)?;
    }
    Ok(())
}

fn switched(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    let out = repo.run("check")?;
    let said = text(&out.stderr) + &text(&out.stdout);
    let mut found: Vec<String> = said
        .lines()
        .filter(|line| line.ends_with("(switch-offs-added)"))
        .filter_map(|line| line.split_once(": "))
        .map(|(place, _)| place.to_owned())
        .collect();
    found.sort();
    Ok(found)
}

#[test]
fn a_failing_or_fixme_form_and_a_no_check_comment_in_any_letter_case_switch_off()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-failing-forms")?;
    let folder = repo.root.join("packages/shared/src");
    let forms = [
        "import { it, test } from \"bun:test\";",
        "test.failing(\"a\", () => {});",
        "it.failing.each([1])(\"b\", () => {});",
        "test.fixme(\"c\", () => {});",
        "test.fixme();",
        "test.failing.if(true)(\"d\", f);",
        "test.failing.concurrent(\"e\", f);",
        "test.failing?.(\"f\", f);",
        "test.failing.call(null, \"g\", f);",
        "test[\"failing\"](\"h\", f);",
        "const known = test.failing;",
        "const { failing } = test;",
        "const run = process.env.CI ? test.failing : test;",
        "test.fail();",
        "it.fail(\"i\", f);",
        "test.fails(\"j\", f);",
        "it.concurrent.fails(\"k\", f);",
        "assert.fail(\"no\"); expect.fail(); unit.fail(); const failingOnes = result.failingTests;",
    ];
    fs::write(folder.join("forms.test.ts"), forms.join("\n") + "\n")?;
    let product = "type Control = { failing: (id: string) => void; fixme: (id: string) => void };\n\nexport function mark(ctl: Control, id: string): void {\n  ctl.failing(id);\n  ctl.fixme(id);\n}\n";
    fs::write(folder.join("people.ts"), product)?;
    let loud =
        "// @TS-NoCheck\nexport const size: number = 1;\n// @TS-IGNORE\nreport.failing(2);\n";
    fs::write(folder.join("loud.ts"), loud)?;
    let mut wanted: Vec<String> = (2..=17)
        .map(|line| format!("packages/shared/src/forms.test.ts:{line} switch-off"))
        .collect();
    wanted.push("packages/shared/src/loud.ts:1 switch-off".to_owned());
    wanted.sort();
    assert_eq!(switched(&repo)?, wanted);
    Ok(())
}

#[test]
fn an_added_retry_of_a_failed_test_is_refused_in_each_kind_of_file() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-test-retries")?;
    let put = |path: &str, body: &str| -> Result<(), Box<dyn Error>> {
        let place = repo.root.join(path);
        fs::create_dir_all(place.parent().ok_or("no folder")?)?;
        Ok(fs::write(place, body)?)
    };
    let test = "import { expect, test } from \"bun:test\";\n\nlet runs = 0;\ntest(\n  \"a\",\n  () => {\n    runs += 1;\n    expect(runs).toBe(3);\n  },\n  { retry: 5 },\n);\n";
    put("packages/shared/src/again.test.ts", test)?;
    put(
        "packages/shared/src/load.ts",
        "export const load = { retry: 5 };\n",
    )?;
    put("playwright.config.ts", "export default { retries: 2 };\n")?;
    put("app/dart_test.yaml", "retry: 3\n")?;
    put(
        "app/test/a_test.dart",
        "void main() {\n  test('a', () {}, retry: 3);\n}\n",
    )?;
    let run = "jobs:\n  a:\n    steps:\n      - run: bun test --retry 3\n      - run: curl --retry 3 https://a.test\n";
    put(".github/workflows/again.yml", run)?;
    let wanted = [
        ".github/workflows/again.yml:4",
        "app/dart_test.yaml:1",
        "app/test/a_test.dart:2",
        "packages/shared/src/again.test.ts:10",
        "playwright.config.ts:1",
    ];
    let wanted = wanted.map(|place| format!("{place} test-retry"));
    assert_eq!(switched(&repo)?, wanted);
    Ok(())
}

#[test]
fn an_added_conflict_marker_blocks_but_not_in_a_fenced_block_or_a_fixture_folder()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-conflict-markers")?;
    let put = |path: &str, body: &str| -> Result<(), Box<dyn Error>> {
        let place = repo.root.join(path);
        fs::create_dir_all(place.parent().ok_or("no folder")?)?;
        Ok(fs::write(place, body)?)
    };
    let conflict = "<<<<<<< HEAD\nselect 1;\n=======\nselect 2;\n>>>>>>> other\n";
    put("db/a.sql", conflict)?;
    put("tests/fixtures/merge.sql", conflict)?;
    put("src/__fixtures__/merge.txt", conflict)?;
    put(
        "db/quoted.sql",
        "-- <<<<<<< HEAD\n    >>>>>>> other\n=======\n<<<<<<<\n",
    )?;
    let page = "# Merging\n\n<<<<<<< HEAD\n\n```text\n<<<<<<< ours\n>>>>>>> theirs\n```\n\n~~~\n<<<<<<< ours\n~~~\n\n>>>>>>> other\n";
    put("notes/merging.md", page)?;
    put("notes/UPPER.MD", "```text\n<<<<<<< ours\n```\n")?;
    put(".claude/skills/merging/a.sql", conflict)?;
    put("vendor/node_modules/pkg/a.sql", conflict)?;
    git(&repo.root, &["add", "-f", "vendor/node_modules/pkg/a.sql"])?;
    let wanted: Vec<String> = [
        "db/a.sql:1",
        "db/a.sql:5",
        "notes/merging.md:14",
        "notes/merging.md:3",
    ]
    .map(|place| format!("{place} left-over-conflict-marker"))
    .to_vec();
    assert_eq!(switched(&repo)?, wanted);
    Ok(())
}

#[test]
fn a_header_that_the_change_gives_an_old_dart_file_switches_no_switch_off_scan_off()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("check-claimed-dart")?;
    let folder = repo.root.join("lib");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("old.dart"), "const size = 1;\n")?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let header = "// GENERATED CODE - DO NOT MODIFY BY HAND\n// ignore_for_file: type=lint\n";
    fs::write(
        folder.join("old.dart"),
        format!("{header}const size = 1;\n"),
    )?;
    fs::write(folder.join("new.dart"), header)?;
    assert_eq!(switched(&repo)?, ["lib/old.dart:2 switch-off"]);
    Ok(())
}

#[test]
fn a_conflict_marker_in_a_file_that_is_not_utf_8_blocks_when_the_change_added_it()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("check-conflict-bytes")?;
    let latin = |body: &str| [b"-- caf\xe9\n".as_slice(), body.as_bytes()].concat();
    let old = "<<<<<<< kept\n";
    fs::write(repo.root.join("old.sql"), latin(old))?;
    git(&repo.root, &["add", "old.sql"])?;
    git(&repo.root, &["commit", "-q", "-m", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let conflict = "<<<<<<< HEAD\nselect 1;\n=======\nselect 2;\n>>>>>>> other\n";
    fs::write(
        repo.root.join("old.sql"),
        latin(&format!("{old}{conflict}")),
    )?;
    fs::write(repo.root.join("a.sql"), latin(conflict))?;
    fs::write(repo.root.join("a.md"), latin(conflict))?;
    fs::write(
        repo.root.join("quoted.md"),
        latin("```text\n<<<<<<< ours\n```\n"),
    )?;
    let marked = format!("\u{feff}{conflict}");
    let little: Vec<u8> = marked.encode_utf16().flat_map(u16::to_le_bytes).collect();
    fs::write(repo.root.join("little.sql"), little)?;
    let big: Vec<u8> = marked.encode_utf16().flat_map(u16::to_be_bytes).collect();
    fs::write(repo.root.join("big.sql"), big)?;
    let mut wanted: Vec<String> = [
        "a.md:2",
        "a.md:6",
        "a.sql:2",
        "a.sql:6",
        "big.sql:1",
        "big.sql:5",
        "little.sql:1",
        "little.sql:5",
        "old.sql:3",
        "old.sql:7",
    ]
    .map(|place| format!("{place} left-over-conflict-marker"))
    .to_vec();
    wanted.sort();
    assert_eq!(switched(&repo)?, wanted);
    Ok(())
}

/// A value counts only for the tests that its step runs, in a workflow that runs for each change.
#[test]
fn a_skip_counts_only_a_step_that_runs_this_test_file_for_a_change() -> Result<(), Box<dyn Error>> {
    let workflow = |on: &str, job: &str, run: &str, name: &str| {
        format!(
            "on: {on}\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n{job}    steps:\n      - run: {run}\n        env:\n          {name}: \"1\"\n"
        )
    };
    let test = "bunx playwright test";
    let away = "    defaults:\n      run:\n        working-directory: packages/app-two\n";
    let near = "    defaults:\n      run:\n        working-directory: packages\n";
    let cases = [
        (
            "ELSEWHERE_FAKE",
            "push",
            "",
            format!("{test}\n        working-directory: packages/app-two"),
        ),
        ("JOB_ELSEWHERE_FAKE", "push", away, test.to_owned()),
        ("DISPATCH_FAKE", "workflow_dispatch", "", test.to_owned()),
        (
            "SCHEDULE_FAKE",
            "\n  schedule:\n    - cron: \"0 1 * * *\"\n  workflow_dispatch:",
            "",
            test.to_owned(),
        ),
        (
            "OTHER_SPEC_FAKE",
            "push",
            "",
            format!("{test} packages/app-two/e2e/only.spec.ts"),
        ),
        ("PLAIN_FAKE", "push", "", test.to_owned()),
        ("PARENT_FAKE", "[pull_request]", near, test.to_owned()),
        (
            "OWN_FOLDER_FAKE",
            "\n  pull_request:",
            away,
            format!("{test}\n        working-directory: ./packages/shared"),
        ),
        (
            "LISTED_FAKE",
            "push",
            "",
            format!("{test} other.spec.ts packages/shared/src/skips.spec.ts:3"),
        ),
        (
            "MATCHED_FAKE",
            "push",
            "",
            format!("{test} src/skips.spec --project chromium"),
        ),
        (
            "GLOB_FAKE",
            "push",
            "",
            format!("{test} packages/shared/src/*.spec.ts"),
        ),
        (
            "OPTIONS_FAKE",
            "push",
            "",
            format!("{test} --config=playwright.config.ts --grep pays.test"),
        ),
    ];
    let files: Vec<(String, String)> = cases
        .iter()
        .map(|(name, on, job, run)| {
            let path = format!(".github/workflows/{}.yml", name.to_lowercase());
            (path, workflow(on, job, run, name))
        })
        .collect();
    let mut files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, body)| (path.as_str(), body.as_str()))
        .collect();
    files.push(("packages/app-two/notes.md", "Notes.\n"));
    let names: Vec<&str> = cases.iter().map(|(name, ..)| *name).collect();
    let refused = refused_skips("check-skip-file", &files, &names)?;
    assert_eq!(
        refused,
        [
            "ELSEWHERE_FAKE",
            "JOB_ELSEWHERE_FAKE",
            "DISPATCH_FAKE",
            "SCHEDULE_FAKE",
            "OTHER_SPEC_FAKE",
        ]
    );
    Ok(())
}

/// GitHub fills its own values and each comparison, so such a value is never empty.
#[test]
fn a_value_that_github_always_fills_allows_a_skip() -> Result<(), Box<dyn Error>> {
    let workflow = "on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bunx playwright test\n        env:\n          SHA_FAKE: ${{ github.sha }}\n          MAIN_FAKE: ${{ github.ref == 'refs/heads/main' }}\n          EVENT_FAKE: ${{ github.event_name }}\n          OTHER_FAKE: ${{ vars.MODE != 'off' }}\n          ELSE_FAKE: ${{ vars.SHA || github.run_id }}\n          HEAD_FAKE: ${{ github.head_ref }}\n          PR_FAKE: ${{ github.event.pull_request.number }}\n          GUARDED_FAKE: ${{ github.ref == 'refs/heads/main' && secrets.KEY }}\n          QUOTED_FAKE: ${{ vars['a>b'] }}\n";
    let refused = refused_skips(
        "check-filled-skip",
        &[(".github/workflows/e2e.yml", workflow)],
        &[
            "SHA_FAKE",
            "MAIN_FAKE",
            "EVENT_FAKE",
            "OTHER_FAKE",
            "ELSE_FAKE",
            "HEAD_FAKE",
            "PR_FAKE",
            "GUARDED_FAKE",
            "QUOTED_FAKE",
        ],
    )?;
    assert_eq!(
        refused,
        ["HEAD_FAKE", "PR_FAKE", "GUARDED_FAKE", "QUOTED_FAKE"]
    );
    Ok(())
}

/// A guard that returns after some work, but before the first check, passes the test with no check too.
#[test]
fn a_quiet_return_before_the_first_check_is_a_switch_off() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-late-return")?;
    let forms = [
        "import { expect, test } from \"@playwright/test\";",
        "test(\"after a visit\", async ({ page }) => {",
        "  await page.goto(\"/\");",
        "  if (!process.env.LOCAL_FAKE) return;",
        "  expect(1).toBe(1);",
        "});",
        "test(\"after a value\", async ({ page }) => {",
        "  const url = \"/\";",
        "  const later = () => expect(url).toBe(\"/\");",
        "  if (!process.env.LOCAL_FAKE) {",
        "    return;",
        "  }",
        "  later();",
        "});",
        "test(\"after a check\", async ({ page }) => {",
        "  await expect(page).toHaveURL(\"/\");",
        "  if (!process.env.LOCAL_FAKE) return;",
        "  expect(1).toBe(1);",
        "});",
        "test(\"after a step that checks\", async ({ page }) => {",
        "  await test.step(\"opens\", async () => {",
        "    await expect(page).toHaveURL(\"/\");",
        "  });",
        "  if (!process.env.LOCAL_FAKE) return;",
        "});",
        "test(\"in a try\", async ({ page }) => {",
        "  try {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "    expect(1).toBe(1);",
        "  } finally {",
        "    await page.close();",
        "  }",
        "});",
        "test(\"in a block\", async () => {",
        "  {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
        "test(\"in an outer if\", async () => {",
        "  if (process.env.CI) {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "  } else {",
        "    if (!process.env.OTHER_FAKE) return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
        "test(\"after a check in a try\", async () => {",
        "  try {",
        "    expect(1).toBe(1);",
        "    if (!process.env.LOCAL_FAKE) return;",
        "  } finally {",
        "  }",
        "});",
        "test(\"in an else\", async () => {",
        "  if (process.env.LOCAL_FAKE) {",
        "    expect(1).toBe(1);",
        "  } else {",
        "    return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
        "test(\"in a short else\", async () => {",
        "  if (process.env.LOCAL_FAKE) console.log(1);",
        "  else return;",
        "  expect(1).toBe(1);",
        "});",
        "test(\"in loops\", async () => {",
        "  for (const one of [1]) {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "  }",
        "  for (let at = 0; at < 1; at++) if (!process.env.LOCAL_FAKE) return;",
        "  while (process.env.CI) {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "  }",
        "  do {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "  } while (process.env.CI);",
        "  expect(1).toBe(1);",
        "});",
        "test(\"in a switch\", async () => {",
        "  switch (process.env.LOCAL_FAKE) {",
        "    case undefined:",
        "      return;",
        "    case \"\": {",
        "      return;",
        "    }",
        "    case \"0\":",
        "      if (process.env.CI) return;",
        "      break;",
        "    default:",
        "      return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
        "test(\"in a labeled block\", async () => {",
        "  block: {",
        "    if (!process.env.LOCAL_FAKE) return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
        "test(\"a switch that checks\", async () => {",
        "  switch (process.env.LOCAL_FAKE) {",
        "    case undefined:",
        "      expect(1).toBe(1);",
        "      return;",
        "  }",
        "  expect(1).toBe(1);",
        "});",
        "test(\"after a loop that checks\", async () => {",
        "  for (const one of [1]) expect(one).toBe(1);",
        "  if (!process.env.LOCAL_FAKE) return;",
        "});",
    ];
    let spec = repo.root.join("packages/shared/src/late.spec.ts");
    fs::write(spec, forms.join("\n") + "\n")?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr) + &text(&out.stdout);
    let found: Vec<&str> = errors
        .lines()
        .filter(|line| line.contains("(switch-offs-added)"))
        .filter_map(|line| line.split_once(" switch-off: "))
        .filter_map(|(place, _)| place.strip_prefix("packages/shared/src/"))
        .collect();
    let rows = [
        4, 11, 28, 36, 42, 44, 59, 65, 70, 72, 74, 77, 84, 86, 89, 92, 98,
    ];
    let expected = rows.map(|line| format!("late.spec.ts:{line}"));
    assert_eq!(found, expected, "{errors}");
    Ok(())
}

/// "fails" and "now" can tell a cause; a filler word or fewer than four words tell none.
#[test]
fn a_skip_reason_may_say_what_fails_now() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-skip-words")?;
    fs::create_dir_all(repo.root.join(".github/workflows"))?;
    let workflow = "on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bunx playwright test\n        env:\n          LOCAL_FAKE: \"1\"\n";
    fs::write(repo.root.join(".github/workflows/e2e.yml"), workflow)?;
    let forms = [
        "import { expect, test } from \"@playwright/test\";",
        "test(\"pays\", async () => {",
        "  test.skip(!process.env.LOCAL_FAKE, \"the charge fails without the fake that LOCAL_FAKE starts\");",
        "  test.skip(!process.env.LOCAL_FAKE, \"only LOCAL_FAKE answers now\");",
        "  test.skip(!process.env.LOCAL_FAKE, \"the payment fake is broken without LOCAL_FAKE\");",
        "  test.skip(!process.env.LOCAL_FAKE, \"needs LOCAL_FAKE running\");",
        "  expect(1).toBe(1);",
        "});",
    ];
    let spec = repo.root.join("packages/shared/src/words.spec.ts");
    fs::write(spec, forms.join("\n") + "\n")?;
    let out = repo.run("check")?;
    let errors = text(&out.stderr) + &text(&out.stdout);
    let found: Vec<&str> = errors
        .lines()
        .filter(|line| line.contains("(switch-offs-added)"))
        .filter_map(|line| line.split_once(" switch-off: "))
        .filter_map(|(place, _)| place.strip_prefix("packages/shared/src/"))
        .collect();
    assert_eq!(found, ["words.spec.ts:5", "words.spec.ts:6"], "{errors}");
    Ok(())
}
