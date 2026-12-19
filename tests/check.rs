mod data;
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

const JOBS: [&str; 4] = ["js-format", "js-lint", "switch-offs-added", "js-types"];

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

fn fake_format_tool(marker: &Path) -> String {
    format!(
        "import {{ writeFileSync }} from \"node:fs\";\n\
         writeFileSync({:?}, \"ran\");\n\
         console.log(\"Checking formatting...\\n\\nAll matched files use the correct format.\\nFinished in 0ms on 1 files using 1 threads.\");\n",
        marker.to_string_lossy()
    )
}

fn fake_lint_tool(marker: &Path) -> String {
    format!(
        "import {{ writeFileSync }} from \"node:fs\";\n\
         writeFileSync({:?}, \"ran\");\n\
         console.log(JSON.stringify({{ version: \"2.1.0\", runs: [{{ tool: {{ driver: {{ name: \"oxlint\" }} }}, results: [] }}] }}));\n",
        marker.to_string_lossy()
    )
}

const CLEAN_ADDITION: &str =
    "\nexport function negateCents(value: Cents): Cents {\n  return -value as Cents;\n}\n";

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
    assert_eq!(line.lines().count(), 1, "{line}");
    assert!(line.starts_with("hard-eng check: pass"), "{line}");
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
            .last()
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
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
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
    refused_only(&repo, "switch-offs-added")?;
    let records = repo.records(&JOBS)?;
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
fn a_no_check_setting_is_refused_even_when_the_code_has_a_type_error() -> Result<(), Box<dyn Error>>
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
    assert!(!errors.contains("TS2322"), "{errors}");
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
            bun: tool_path("bun")?,
            oxlint: tool_path("oxlint")?,
            oxfmt: stub,
        },
    })?;
    assert!(!summary.passed, "{summary:?}");
    let lines = summary.lines.join("\n");
    assert!(lines.contains("a file changed during the run"), "{lines}");
    assert!(repo.records.exists());
    assert!(repo.records(&JOBS)?.is_empty());
    Ok(())
}

#[test]
fn the_fixture_names_neither_oxlint_nor_oxfmt() -> Result<(), Box<dyn Error>> {
    for file in ["package.json", "bun.lock"] {
        let body = fs::read_to_string(Path::new(FIXTURE).join(file))?;
        for tool in ["oxlint", "oxfmt"] {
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
        ("oxfmt", fake_format_tool(&marker)),
        ("oxlint", fake_lint_tool(&marker)),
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
fn a_program_tool_that_is_not_installed_is_refused_with_the_repair_command()
-> Result<(), Box<dyn Error>> {
    for tool in ["oxfmt", "oxlint"] {
        let repo = ready(&format!("check-no-{tool}"))?;
        repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
        let kept: Vec<&str> = ["bun", "oxfmt", "oxlint"]
            .into_iter()
            .filter(|name| *name != tool)
            .collect();
        let data = data::data_with(&format!("check-no-{tool}-data"), &kept)?;
        let out = repo.run_with_env("check", &[("XDG_DATA_HOME", &data.to_string_lossy())])?;
        assert_eq!(out.status.code(), Some(1), "{tool}");
        let errors = text(&out.stderr);
        assert!(
            errors.contains(&format!("{tool} ")) && errors.contains("is not installed"),
            "{errors}"
        );
        assert!(errors.contains("hard-eng tools install"), "{errors}");
        assert!(!repo.records.exists(), "{tool}: a record was written");
    }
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
    let repo = ready("check-replaced-oxfmt")?;
    let marker = scratch("check-replaced-oxfmt-marker")?.join("ran");
    let xdg = data::data_with("check-replaced-oxfmt-data", &["bun", "oxfmt", "oxlint"])?;
    let installed = installed_copy(&xdg, "oxfmt")?;
    let size = usize::try_from(fs::metadata(&installed)?.len())?;
    let mut fake = format!(
        "#!/bin/sh\ntouch {}\nprintf 'Checking formatting...\\n\\nAll matched files use the correct format.\\nFinished in 0ms on 1 files using 1 threads.\\n'\n#",
        marker.display()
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
    let out = repo.run_with_env("check", &[("XDG_DATA_HOME", &xdg.to_string_lossy())])?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("oxfmt"), "{errors}");
    assert!(errors.contains("hard-eng tools install"), "{errors}");
    assert!(!marker.exists(), "the replaced tool was started");
    Ok(())
}

#[test]
fn a_missing_tool_is_refused_with_the_commands_to_run() -> Result<(), Box<dyn Error>> {
    let repo = repo("check-no-tools", false)?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("hard-eng tools install"), "{errors}");
    assert!(errors.contains("bun install --frozen-lockfile"), "{errors}");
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
fn a_missing_bun_is_refused_with_both_commands_to_run() -> Result<(), Box<dyn Error>> {
    let repo = repo("check-no-bun", false)?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let empty = scratch("check-empty-data")?;
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["check", "--base", &repo.base, "--records"])
        .arg(&repo.records)
        .current_dir(&repo.root)
        .env("XDG_DATA_HOME", &empty)
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("hard-eng tools install"), "{errors}");
    assert!(errors.contains("bun install --frozen-lockfile"), "{errors}");
    Ok(())
}

#[test]
fn a_package_that_the_change_removes_leaves_the_type_job_to_the_packages_that_remain()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-removed-package")?;
    fs::remove_dir_all(repo.root.join("packages/app-two"))?;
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
            "packages/shared/src/money.test.ts:{} switch-off (switch-offs-added)",
            before + offset
        );
        assert!(errors.contains(&expected), "{errors}");
    }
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
            "packages/shared/src/money.test.ts:{} switch-off (switch-offs-added)",
            before + offset
        );
        assert!(errors.contains(&expected), "{errors}");
    }
    Ok(())
}

const PLANTED: &str = "\n// @ts-ignore\nexport const planted = 1;\n";

fn assert_switch_off_at(errors: &str, file: &str, line: usize) {
    let wanted = format!("{file}:{line} switch-off");
    assert!(errors.contains(&wanted), "{errors}");
}

#[test]
fn a_git_setting_of_the_user_does_not_hide_an_added_switch_off() -> Result<(), Box<dyn Error>> {
    let settings = scratch("check-user-git")?.join("gitconfig");
    fs::write(&settings, "[diff]\n\tnoprefix = true\n")?;
    let settings = settings.to_string_lossy().into_owned();
    let cases: [Vec<(&str, &str)>; 3] = [
        vec![
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", "diff.noprefix"),
            ("GIT_CONFIG_VALUE_0", "true"),
        ],
        vec![
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", "diff.mnemonicPrefix"),
            ("GIT_CONFIG_VALUE_0", "true"),
        ],
        vec![("GIT_CONFIG_GLOBAL", settings.as_str())],
    ];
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

fn own_typescript(repo: &Repo) -> Result<PathBuf, Box<dyn Error>> {
    let link = repo.root.join("node_modules/typescript");
    let real = fs::canonicalize(&link)?;
    fs::remove_file(&link)?;
    fs::create_dir(&link)?;
    for entry in fs::read_dir(&real)? {
        let entry = entry?;
        let target = link.join(entry.file_name());
        let own = entry.file_name() == "bin" || entry.file_name() == "package.json";
        if !own {
            std::os::unix::fs::symlink(entry.path(), &target)?;
        } else if entry.file_type()?.is_dir() {
            fs::create_dir(&target)?;
            for file in fs::read_dir(entry.path())? {
                let file = file?;
                fs::copy(file.path(), target.join(file.file_name()))?;
            }
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(link)
}

fn plant_lock_entry(repo: &Repo, entry: &str) -> Result<(), Box<dyn Error>> {
    repo.edit("bun.lock", |lock| {
        lock.replace("\"typescript\": [\"typescript@7.0.2\",", entry)
    })
}

#[test]
fn a_typescript_lock_entry_that_is_not_the_registry_package_is_refused_by_name()
-> Result<(), Box<dyn Error>> {
    for (case, entry, named) in [
        (
            "alias",
            "\"typescript\": [\"typescript-eslint@8.0.0\",",
            "typescript-eslint@8.0.0",
        ),
        (
            "npm-alias",
            "\"typescript\": [\"typescript@npm:other-package@7.0.2\",",
            "typescript@npm:other-package@7.0.2",
        ),
        (
            "path",
            "\"typescript\": [\"typescript@file:vendor/ts\",",
            "typescript@file:vendor/ts",
        ),
        (
            "tarball",
            "\"typescript\": [\"typescript@https://example.invalid/typescript-7.0.2.tgz\",",
            "typescript@https://example.invalid/typescript-7.0.2.tgz",
        ),
        (
            "git",
            "\"typescript\": [\"typescript@github:example/ts#3b45f4d\",",
            "typescript@github:example/ts#3b45f4d",
        ),
        (
            "workspace",
            "\"typescript\": [\"typescript@workspace:packages/shared\",",
            "typescript@workspace:packages/shared",
        ),
        (
            "other-name",
            "\"typescript\": [\"typescripts@7.0.2\",",
            "typescripts@7.0.2",
        ),
        (
            "no-version",
            "\"typescript\": [\"typescript\",",
            "\"typescript\"",
        ),
    ] {
        let repo = ready(&format!("check-lock-{case}"))?;
        plant_lock_entry(&repo, entry)?;
        repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
        let out = repo.run("check")?;
        assert_eq!(out.status.code(), Some(1), "{case}");
        let errors = text(&out.stderr);
        assert!(errors.contains(named), "{case}: {errors}");
        assert!(errors.contains("bun.lock"), "{case}: {errors}");
        assert!(!repo.records.exists(), "{case}: a record was written");
    }
    Ok(())
}

#[test]
fn a_lock_with_no_typescript_entry_or_two_of_them_is_refused() -> Result<(), Box<dyn Error>> {
    let gone = ready("check-lock-gone")?;
    gone.edit("bun.lock", |lock| {
        lock.replace(
            "\"typescript\": [\"typescript@7.0.2\",",
            "\"other\": [\"typescript@7.0.2\",",
        )
    })?;
    gone.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let out = gone.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("no typescript entry"), "{errors}");

    let twice = ready("check-lock-twice")?;
    twice.edit("bun.lock", |lock| {
        lock.replace(
            "\"typescript\": [\"typescript@7.0.2\",",
            "\"typescript\": [\"typescript@7.0.2\", \"\", {}],\n    \"typescript\": [\"typescript@7.0.2\",",
        )
    })?;
    twice.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let out = twice.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("more than one typescript entry"),
        "{errors}"
    );
    Ok(())
}

#[test]
fn an_installed_typescript_that_differs_from_the_lock_entry_is_refused()
-> Result<(), Box<dyn Error>> {
    for (case, from, to, named) in [
        (
            "version",
            "\"version\": \"7.0.2\"",
            "\"version\": \"7.0.3\"",
            "7.0.3",
        ),
        (
            "name",
            "\"name\": \"typescript\"",
            "\"name\": \"not-typescript\"",
            "not-typescript",
        ),
    ] {
        let repo = ready(&format!("check-installed-{case}"))?;
        let copy = own_typescript(&repo)?;
        let manifest = copy.join("package.json");
        fs::write(
            &manifest,
            fs::read_to_string(&manifest)?.replacen(from, to, 1),
        )?;
        repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
        let out = repo.run("check")?;
        assert_eq!(out.status.code(), Some(1), "{case}");
        let errors = text(&out.stderr);
        assert!(errors.contains(named), "{case}: {errors}");
        assert!(errors.contains("typescript@7.0.2"), "{case}: {errors}");
        assert!(!repo.records.exists(), "{case}: a record was written");
    }
    Ok(())
}

#[test]
fn a_bin_link_of_the_project_never_starts_the_compiler() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-fake-tsc")?;
    let marker = scratch("check-fake-tsc-marker")?.join("ran");
    let path = repo.root.join("node_modules/.bin/tsc");
    fs::remove_file(&path)?;
    fs::write(
        &path,
        format!(
            "import {{ writeFileSync }} from \"node:fs\";\nwriteFileSync({:?}, \"ran\");\n",
            marker.to_string_lossy()
        ),
    )?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let out = repo.run("check")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    assert!(!marker.exists(), "the project's own bin link was started");
    Ok(())
}

#[test]
fn a_compiler_run_with_no_report_is_invalid_even_when_another_run_has_statistics()
-> Result<(), Box<dyn Error>> {
    let repo = ready("check-second-run-empty")?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let own = own_typescript(&repo)?;
    let wrapper = own.join("bin/tsc");
    fs::rename(&wrapper, own.join("bin/tsc-real"))?;
    let counter = repo.root.join("node_modules/.cache-final-runs");
    fs::write(
        &wrapper,
        format!(
            "import {{ spawnSync }} from \"node:child_process\";\n\
             import {{ appendFileSync, readFileSync }} from \"node:fs\";\n\
             const args = process.argv.slice(2);\n\
             const real = new URL(\"./tsc-real\", import.meta.url).pathname;\n\
             if (args.includes(\"--extendedDiagnostics\")) {{\n\
               appendFileSync({counter:?}, \"x\");\n\
               if (readFileSync({counter:?}, \"utf8\").length > 1) process.exit(0);\n\
             }}\n\
             const run = spawnSync(process.execPath, [real, ...args], {{ stdio: \"inherit\" }});\n\
             process.exit(run.status ?? 1);\n",
            counter = counter.to_string_lossy()
        ),
    )?;
    let out = repo.run("check")?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("js-types: the result cannot be trusted"),
        "{errors}"
    );
    let found = results(&repo)?;
    assert_eq!(found.get("js-types"), Some(&Outcome::Failure), "{found:?}");
    Ok(())
}
