mod scratch;

use hard_eng::record::{Evidence, Kind, Outcome, Record, Writer};
use scratch::scratch;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ts-workspace");
const JOBS: [&str; 4] = ["js-format", "js-lint", "switch-offs-added", "js-types"];
const SETUP: &str = "run `hard-eng tools install`, then `bun install --frozen-lockfile` in tests/fixtures/ts-workspace";

fn hard_eng(dir: &Path, args: &[&str]) -> Result<Output, Box<dyn Error>> {
    Ok(Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .args(args)
        .current_dir(dir)
        .output()?)
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn require_tools() -> Result<(), Box<dyn Error>> {
    let bun = hard_eng(Path::new(FIXTURE), &["tools", "path", "bun"])?;
    if !bun.status.success() {
        return Err(format!("bun is not installed: {SETUP}").into());
    }
    for tool in ["oxfmt", "oxlint", "tsc"] {
        if !Path::new(FIXTURE)
            .join("node_modules/.bin")
            .join(tool)
            .exists()
        {
            return Err(format!("{tool} is not installed in the fixture: {SETUP}").into());
        }
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path, with_modules: bool) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let target = to.join(&name);
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(entry.path())?, &target)?;
        } else if kind.is_dir() {
            if name == ".bun" {
                std::os::unix::fs::symlink(entry.path(), &target)?;
            } else if name == "node_modules" && !with_modules {
                continue;
            } else {
                copy_tree(&entry.path(), &target, with_modules)?;
            }
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

struct Repo {
    root: PathBuf,
    records: PathBuf,
    base: String,
}

fn repo(name: &str, with_modules: bool) -> Result<Repo, Box<dyn Error>> {
    let top = scratch(name)?;
    let root = top.join("ws");
    copy_tree(Path::new(FIXTURE), &root, with_modules)?;
    git(&root, &["init", "-q"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    Ok(Repo {
        root,
        records: top.join("records"),
        base,
    })
}

fn ready(name: &str) -> Result<Repo, Box<dyn Error>> {
    require_tools()?;
    repo(name, true)
}

impl Repo {
    fn edit(
        &self,
        relative: &str,
        change: impl FnOnce(String) -> String,
    ) -> Result<(), Box<dyn Error>> {
        let path = self.root.join(relative);
        let text = fs::read_to_string(&path)?;
        fs::write(path, change(text))?;
        Ok(())
    }

    fn append(&self, relative: &str, extra: &str) -> Result<(), Box<dyn Error>> {
        let extra = extra.to_owned();
        self.edit(relative, move |text| text + &extra)
    }

    fn check(&self) -> Result<Output, Box<dyn Error>> {
        hard_eng(
            &self.root,
            &[
                "check",
                "--base",
                &self.base,
                "--records",
                &self.records.to_string_lossy(),
            ],
        )
    }

    fn records(&self) -> Result<BTreeMap<String, Record>, Box<dyn Error>> {
        let mut found = BTreeMap::new();
        for tree in fs::read_dir(&self.records)? {
            for file in fs::read_dir(tree?.path())? {
                let path = file?.path();
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_owned();
                let is_record = JOBS.iter().any(|job| name == format!("{job}.json"));
                if is_record {
                    found.insert(
                        name.trim_end_matches(".json").to_owned(),
                        Record::from_json(&fs::read_to_string(&path)?)?,
                    );
                }
            }
        }
        Ok(found)
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn results(repo: &Repo) -> Result<BTreeMap<String, Outcome>, Box<dyn Error>> {
    Ok(repo
        .records()?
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

    let out = repo.check()?;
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
    let records = repo.records()?;
    let written: Vec<&str> = records.keys().map(String::as_str).collect();
    let mut wanted: Vec<&str> = expected.jobs.iter().map(String::as_str).collect();
    wanted.sort_unstable();
    assert_eq!(written, wanted);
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
    assert!(repo.check()?.status.success());
    let first = repo.records()?;
    fs::remove_dir_all(&repo.records)?;
    assert!(repo.check()?.status.success());
    assert_eq!(repo.records()?, first);
    Ok(())
}

#[test]
fn a_format_fault_is_refused_by_the_format_job() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-format")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const   untidy  =  {a:1}\n",
    )?;
    let out = repo.check()?;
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
    let out = repo.check()?;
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
    let out = repo.check()?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    let expected = format!("packages/shared/src/list.ts:{} switch-off", before + 2);
    assert!(errors.contains(&expected), "{errors}");
    refused_only(&repo, "switch-offs-added")
}

#[test]
fn a_type_error_in_a_dependent_package_is_refused_by_the_types_job() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-dependent")?;
    repo.edit("packages/shared/src/index.ts", |text| {
        text.replace("slugify, titleCase", "slugify as toSlug, titleCase")
    })?;
    let out = repo.check()?;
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
    let out = repo.check()?;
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
    let out = repo.check()?;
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
    let out = repo.check()?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(
        errors.contains("packages/app-two/tsconfig.json noImplicitAny is off"),
        "{errors}"
    );
    Ok(())
}

#[test]
fn a_file_that_changes_during_a_job_voids_the_records() -> Result<(), Box<dyn Error>> {
    let repo = ready("check-changing")?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let wrapper = repo.root.join("node_modules/.bin/oxfmt");
    fs::remove_file(&wrapper)?;
    fs::write(
        &wrapper,
        "import { appendFileSync } from \"node:fs\";\n\
         appendFileSync(\"packages/shared/src/clock.ts\", \"\\nexport const late = 1;\\n\");\n\
         console.log(\"Checking formatting...\\n\\nAll matched files use the correct format.\\nFinished in 0ms on 1 files using 1 threads.\");\n",
    )?;
    let out = repo.check()?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("a file changed during the run"), "{errors}");
    assert!(repo.records.exists());
    assert!(repo.records()?.is_empty());
    Ok(())
}

#[test]
fn a_missing_tool_is_refused_with_the_commands_to_run() -> Result<(), Box<dyn Error>> {
    let repo = repo("check-no-tools", false)?;
    repo.append("packages/shared/src/money.ts", CLEAN_ADDITION)?;
    let out = repo.check()?;
    assert_eq!(out.status.code(), Some(1));
    let errors = text(&out.stderr);
    assert!(errors.contains("hard-eng tools install"), "{errors}");
    assert!(errors.contains("bun install --frozen-lockfile"), "{errors}");
    Ok(())
}

#[test]
fn a_change_with_no_file_passes_and_runs_nothing() -> Result<(), Box<dyn Error>> {
    let repo = repo("check-nothing", false)?;
    let out = repo.check()?;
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
    let out = repo.check()?;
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
    let out = repo.check()?;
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
    let out = repo.check()?;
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
