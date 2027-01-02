mod dart_sdk;
mod isolated;
mod locks;
mod scratch;
mod support;
mod ws;

use hard_eng::record::{Evidence, Outcome, Record, Writer};
use scratch::scratch;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use support::write;
use ws::{Repo, git, hard_eng, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const MONEY: &str = "packages/shared/src/money.ts";
const LIST: &str = "packages/shared/src/list.ts";
const IGNORED: &str = "packages/shared/ignored.txt";
const READER: &str = "packages/shared/src/reads.test.ts";
const READS: &str = "import { expect, test } from \"bun:test\";\nimport \"./money\";\nimport { readFileSync } from \"node:fs\";\n\ntest(\"reads an ignored file\", () => {\n  const text = readFileSync(new URL(\"../ignored.txt\", import.meta.url), \"utf8\");\n  expect(text.trim()).toBe(\"one\");\n});\n";

fn change(repo: &Repo) -> Fine {
    repo.append(MONEY, "\nexport const touched = 1;\n")
}

fn say(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

fn passed(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let out = repo.told("verify")?;
    let said = say(&out);
    assert!(out.status.success(), "{said}");
    Ok(said)
}

fn failed(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let out = repo.told("verify")?;
    let said = say(&out);
    assert!(!out.status.success(), "{said}");
    Ok(said)
}

fn note(said: &str) -> String {
    let Some((_, rest)) = said.split_once("result store: ") else {
        return String::new();
    };
    let line = rest.lines().next().unwrap_or(rest);
    line.split_once("). Records:")
        .map_or(line, |(note, _)| note)
        .to_owned()
}

impl Repo {
    fn store(&self) -> PathBuf {
        self.xdg.join("hard-eng/store")
    }

    /// A start that also prints what the store and the booking did.
    fn told(&self, command: &str) -> Result<Output, Box<dyn Error>> {
        self.told_with(command, &[])
    }

    fn told_with(&self, command: &str, env: &[(&str, &str)]) -> Result<Output, Box<dyn Error>> {
        self.run_with_env(command, &[&[("HARD_ENG_STATS", "1")], env].concat())
    }
}

fn assert_fresh_failure(repo: &Repo) -> Fine {
    fs::remove_dir_all(&repo.records)?;
    let second = repo.told("verify")?;
    let saved = repo.records(&["js-test", "changed-lines-covered"])?;
    if repo.store().exists() {
        fs::remove_dir_all(repo.store())?;
    }
    fs::remove_dir_all(&repo.records)?;
    let clean = repo.told("verify")?;
    assert_eq!(clean.status.code(), Some(1), "{}", say(&clean));
    assert!(!findings(&say(&clean)).is_empty(), "{}", say(&clean));
    assert_eq!(
        second.status.code(),
        clean.status.code(),
        "{}",
        say(&second)
    );
    assert_eq!(findings(&say(&second)), findings(&say(&clean)));
    assert_eq!(saved.len(), 2);
    for record in saved.values() {
        assert!(matches!(record.evidence, Evidence::ToolReport { .. }));
    }
    Ok(())
}

fn value_test(repo: &Repo, import: &str) -> Fine {
    write(
        &repo.root,
        READER,
        &format!(
            "import {{ expect, test }} from 'bun:test';\nimport {{ value }} from '{import}';\ntest('value', () => expect(value).toBe(1));\n"
        ),
    )?;
    change(repo)
}

fn external_dependency(name: &str, spec: &str) -> Fine {
    use std::os::unix::fs::MetadataExt;

    let repo = ws::repo(name, false)?;
    let home = repo.root.with_file_name("home");
    let ext = repo.root.with_file_name("ext");
    write(
        &ext,
        "package.json",
        r#"{"name":"ext","version":"1.0.0","type":"module","main":"index.ts"}"#,
    )?;
    write(&ext, "index.ts", "export const value = 1;\n")?;
    let links = home.join(".bun/install/global/node_modules");
    fs::create_dir_all(&links)?;
    std::os::unix::fs::symlink(&ext, links.join("ext"))?;
    repo.edit("package.json", |s| {
        s.replace(r#""@types/bun": "1.4.5""#, &format!(r#""ext": "{spec}""#))
    })?;
    fs::remove_file(repo.root.join("bun.lock"))?;
    let path = hard_eng(&repo.root, &["tools", "path", "bun"])?;
    let install = Command::new(text(&path.stdout).trim())
        .args(["install", "--ignore-scripts"])
        .env("HOME", home)
        .current_dir(&repo.root)
        .output()?;
    assert!(install.status.success(), "{}", say(&install));
    let installed = repo.root.join("node_modules/ext/index.ts");
    let source = ext.join("index.ts");
    assert_eq!(
        fs::metadata(&installed)?.ino(),
        fs::metadata(&source)?.ino()
    );
    value_test(&repo, "ext")?;
    let first = if spec == "link:ext" {
        unsettled(&repo)?
    } else {
        passed(&repo)?
    };
    if spec == "link:ext" {
        assert!(note(&first).contains("outside"), "{first}");
        assert!(note(&unsettled(&repo)?).contains("outside"));
        write(&ext, "next", "export const value = 2;\n")?;
        fs::rename(ext.join("next"), source)?;
    } else {
        assert!(first.contains("miss, stored"), "{first}");
        assert!(passed(&repo)?.contains("result store: hit"));
        write(&ext, "index.ts", "export const value = 2;\n")?;
    }
    assert_eq!(fs::read_to_string(installed)?, "export const value = 2;\n");
    assert_fresh_failure(&repo)?;
    assert!(!first.contains(spec), "{first}");
    Ok(())
}

#[test]
fn a_root_link_dependency_cannot_reuse_a_pass() -> Fine {
    external_dependency("store-link-dep", "link:ext")
}

#[test]
fn a_root_file_dependency_cannot_reuse_a_pass() -> Fine {
    external_dependency("store-file-dep", "file:../ext")
}

#[test]
fn indirect_and_stale_local_packages_cannot_reuse_a_pass() -> Fine {
    for case in ["overrides", "resolutions", "stale"] {
        let repo = ready(case)?;
        let fork = repo.root.with_file_name("fork");
        let name = if case == "stale" {
            "@types/bun"
        } else {
            "bun-types"
        };
        write(
            &fork,
            "package.json",
            &format!(r#"{{"name":"{name}","version":"1.4.5"}}"#),
        )?;
        write(&fork, "index.js", "export const value = 1;\n")?;
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(repo.root.join("package.json"))?)?;
        if case == "stale" {
            git(&repo.root, &["switch", "-qc", "fork"])?;
            manifest["devDependencies"][name] = "file:../fork".into();
        } else {
            manifest[case][name] = "file:../fork".into();
        }
        fs::write(repo.root.join("package.json"), manifest.to_string())?;
        let path = hard_eng(&repo.root, &["tools", "path", "bun"])?;
        let install = Command::new(text(&path.stdout).trim())
            .args(["install", "--ignore-scripts"])
            .current_dir(&repo.root)
            .output()?;
        assert!(install.status.success(), "{}", say(&install));
        if case == "stale" {
            git(&repo.root, &["commit", "-qam", "fork"])?;
            git(&repo.root, &["switch", "-q", "-"])?;
        }
        let file = if case == "stale" {
            "node_modules/@types/bun/index.js"
        } else {
            "node_modules/@types/bun/../../bun-types/index.js"
        };
        let installed = repo.root.join(file).canonicalize()?;
        let relative = installed.strip_prefix(&repo.root)?.to_str().ok_or("path")?;
        value_test(&repo, &format!("../../../{relative}"))?;
        let first = passed(&repo)?;
        assert!(first.contains("miss, stored"), "{case} {first}");
        assert!(passed(&repo)?.contains("result store: hit"));
        write(&fork, "index.js", "export const value = 2;\n")?;
        assert_eq!(fs::read_to_string(installed)?, "export const value = 2;\n");
        assert_fresh_failure(&repo)?;
        assert!(!first.contains("fork"), "{first}");
    }
    Ok(())
}

#[test]
fn every_job_sees_installed_bytes_even_with_restored_mtime() -> Fine {
    let repo = ready("installed-bytes")?;
    let path = "node_modules/.bun/bun-types@1.4.5/node_modules/bun-types/probe.js";
    assert!(!repo.root.join(path).try_exists()?);
    write(&repo.root, path, "export const value = 1;")?;
    change(&repo)?;
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let jobs = [
        "js-test",
        "changed-lines-covered",
        "js-format",
        "js-lint",
        "js-types",
    ];
    for (step, hit) in [false, true, false, true].into_iter().enumerate() {
        for command in ["verify", "check"] {
            let out = repo.told(command)?;
            assert!(out.status.success(), "{}", say(&out));
        }
        let records = repo.records(&jobs)?;
        assert_eq!(records.len(), jobs.len());
        for (job, record) in &records {
            assert_eq!(
                matches!(record.evidence, Evidence::StoreHit { .. }),
                hit,
                "{job}"
            );
        }
        if step == 1 {
            let file = repo.root.join(path);
            let mtime = fs::metadata(&file)?.modified()?;
            assert_eq!(
                std::os::unix::fs::MetadataExt::nlink(&fs::metadata(&file)?),
                1
            );
            fs::write(&file, "export const value = 2;")?;
            fs::File::open(file)?.set_modified(mtime)?;
            std::thread::sleep(std::time::Duration::from_millis(2100));
        }
        fs::remove_dir_all(&repo.records)?;
    }
    Ok(())
}

#[test]
fn nested_and_added_package_files_cannot_hide_a_failure() -> Fine {
    for tail in ["extra.js", "node_modules/inner/index.js"] {
        let repo = ready("installed-failure")?;
        let path = format!("node_modules/.bun/bun-types@1.4.5/node_modules/bun-types/{tail}");
        write(&repo.root, &path, "export const value = 1;")?;
        value_test(&repo, &format!("../../../{path}"))?;
        assert!(passed(&repo)?.contains("miss, stored"));
        assert!(passed(&repo)?.contains("result store: hit"));
        write(&repo.root, &path, "export const value = 2;")?;
        assert_fresh_failure(&repo)?;
    }
    Ok(())
}

#[test]
fn an_unexplained_install_link_must_resolve_inside_the_project() -> Fine {
    let repo = ready("store-unexplained-link")?;
    change(&repo)?;
    let outside = repo.root.with_file_name("outside");
    fs::create_dir(&outside)?;
    let middle = repo
        .root
        .join("node_modules/.bun/bun-types@1.4.5/node_modules");
    fs::create_dir_all(&middle)?;
    assert!(passed(&repo)?.contains("miss, stored"));
    assert!(passed(&repo)?.contains("result store: hit"));
    for link in [
        repo.root.join("node_modules/ext"),
        middle.join("ext"),
        repo.root.join("packages/shared/node_modules"),
    ] {
        std::os::unix::fs::symlink(&outside, &link)?;
        let first = unsettled(&repo)?;
        let second = unsettled(&repo)?;
        assert!(note(&first).contains("outside"), "{first}");
        assert!(note(&second).contains("outside"), "{second}");
        fs::remove_file(link)?;
        assert!(passed(&repo)?.contains("result store: hit"));
    }
    Ok(())
}

fn nested_project(name: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    let top = repo.root.with_file_name("repository");
    fs::create_dir(&top)?;
    fs::rename(repo.root.join(".git"), top.join(".git"))?;
    fs::rename(&repo.root, top.join("app"))?;
    repo.root = top.join("app");
    write(&top, "lib/value.ts", "export const value = 1;\n")?;
    git(&top, &["add", "-A"])?;
    git(&top, &["commit", "-qm", "nested"])?;
    repo.base = git(&top, &["rev-parse", "HEAD"])?;
    value_test(&repo, "../../../../lib/value.ts")?;
    Ok(repo)
}

#[test]
fn a_project_below_the_top_folder_names_the_written_files_from_the_top() -> Fine {
    let repo = nested_project("store-nested-writes")?;
    let top = repo.root.parent().ok_or("no top")?.to_path_buf();
    let run = |place: &str| -> Result<(Option<i32>, String), Box<dyn Error>> {
        let body = format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ writeFileSync }} from \"node:fs\";\n\ntest(\"writes\", () => {{\n  writeFileSync(\"{}\", `${{Date.now()}}`);\n  expect(1).toBe(1);\n}});\n",
            top.join(place).to_str().ok_or("path")?
        );
        write(&repo.root, "packages/shared/src/writes.test.ts", &body)?;
        let out = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
        Ok((out.status.code(), text(&out.stdout) + &text(&out.stderr)))
    };
    write(&top, ".git/info/exclude", "*.log\n.env.local\n")?;
    for place in ["top.log", "app/below.log"] {
        let (code, text) = run(place)?;
        assert_eq!(code, Some(0), "{text}");
        let line = format!("(the run wrote 1 ignored file, first {place})");
        assert!(text.contains(&line), "{text}");
    }
    let (code, text) = run("app/.env.local")?;
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("app/.env.local changed during the run"),
        "{text}"
    );
    Ok(())
}

#[test]
fn the_store_explains_the_first_changed_install_file_and_clears_old_reasons() -> Fine {
    for command in ["verify", "check"] {
        let repo = ready(&format!("store-why-{command}"))?;
        change(&repo)?;
        fs::create_dir_all(repo.root.join("packages/shared/node_modules/.bun"))?;
        let a = "node_modules/.cache/a";
        let b = "node_modules/.cache/b";
        for path in [b, a] {
            write(&repo.root, path, "old")?;
        }
        assert!(repo.told(command)?.status.success());
        fs::remove_dir_all(&repo.records)?;
        for path in [b, a] {
            write(&repo.root, path, "new")?;
        }
        assert!(repo.told(command)?.status.success());
        let path = records_dir(&repo)?.join("result-store.txt");
        let why = fs::read_to_string(&path)?;
        assert_eq!(why.trim(), format!("result store: miss (S2: {a})"));
        assert!(repo.told(command)?.status.success());
        assert!(!path.exists());
        for dir in ["node_modules/.bun", "packages/shared/node_modules/.bun"] {
            let other = repo.root.join(dir).join("added-folder");
            fs::create_dir_all(&other)?;
            assert!(repo.told(command)?.status.success());
            let why = fs::read_to_string(&path)?;
            assert!(why.contains("S2") && why.contains("added-folder"), "{why}");
            assert!(repo.told(command)?.status.success());
            assert!(!path.exists());
            fs::remove_dir(&other)?;
            assert!(repo.told(command)?.status.success());
            assert!(!path.exists());
        }
    }
    Ok(())
}

#[test]
fn a_miss_names_the_first_input_that_is_not_the_one_of_the_last_run() -> Fine {
    for (command, job) in [("verify", "js-test"), ("check", "js-format")] {
        let mut repo = ready(&format!("store-why-input-{command}"))?;
        change(&repo)?;
        let folder = repo.xdg.with_file_name("other-temp");
        fs::create_dir_all(&folder)?;
        let folder = hard_eng::git::path_text(&folder)?;
        let told = |repo: &Repo, env: &[(&str, &str)]| -> Result<String, Box<dyn Error>> {
            let _ = fs::remove_dir_all(&repo.records);
            let ran = repo.run_with_env(command, env)?;
            assert!(ran.status.success(), "{}", say(&ran));
            let path = records_dir(repo)?.join("result-store.txt");
            Ok(fs::read_to_string(path).unwrap_or_default())
        };
        let first = told(&repo, &[])?;
        assert_eq!(
            first,
            format!("result store: miss (no earlier run of {job})")
        );
        assert_eq!(told(&repo, &[])?, "", "a hit");
        let other = told(&repo, &[("TMPDIR", folder)])?;
        assert!(
            other.starts_with("result store: miss (now \"kept\" \"TMPDIR\"")
                && other.contains(folder),
            "{other}"
        );
        assert_eq!(told(&repo, &[])?, "", "a hit");
        repo.append(MONEY, "\nexport const more = 1;\n")?;
        let file = told(&repo, &[])?;
        let names_files =
            file.contains("a file of the repository") || file.contains("now \"tree\"");
        assert!(names_files, "{file}");
        let old = repo.base.clone();
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-q", "-m", "next"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?.trim().to_owned();
        repo.append(MONEY, "\nexport const last = 1;\n")?;
        let base = told(&repo, &[])?;
        let wanted = format!("now \"base\" \"{}\", before \"base\" \"{old}\"", repo.base);
        assert!(base.contains(&wanted), "{base}");
    }
    Ok(())
}

#[test]
fn sibling_environment_and_hoisted_executable_links_are_named() -> Fine {
    let repo = nested_project("store-sibling-link")?;
    let top = repo.root.parent().ok_or("repository")?;
    assert!(passed(&repo)?.contains("miss, stored"));
    fs::remove_dir_all(&repo.records)?;
    write(top, "web/node_modules/tool/main.js", "export {};\n")?;
    for (path, target) in [
        ("tools/.venv/bin/python", "/usr/bin/python3"),
        ("web/node_modules/.bin/tool", "../tool/main.js"),
    ] {
        let link = top.join(path);
        fs::create_dir_all(link.parent().ok_or("parent")?)?;
        std::os::unix::fs::symlink(target, &link)?;
        if target.starts_with("..") {
            let said = passed(&repo)?;
            assert!(note(&said).starts_with("miss, stored"), "{said}");
            assert!(passed(&repo)?.contains("result store: hit"));
            write(
                top,
                "web/node_modules/tool/main.js",
                "export const value=2;",
            )?;
            assert!(passed(&repo)?.contains("miss, stored"));
            continue;
        }
        let said = unsettled(&repo)?;
        assert!(note(&said).starts_with("not used"), "{said}");
        let why = fs::read_to_string(records_dir(&repo)?.join("result-store.txt"))?;
        assert!(
            why.contains("R3") && why.contains(path) && !why.contains(target),
            "{why}"
        );
        fs::remove_file(link)?;
        fs::remove_dir_all(&repo.records)?;
    }
    Ok(())
}

#[test]
fn the_interpreter_of_a_virtual_environment_is_in_the_key_and_no_other_link_out_is() -> Fine {
    let repo = ready("store-interpreter")?;
    change(&repo)?;
    let outside = repo.root.with_file_name("outside");
    write(&outside, "python3", "one")?;
    write(&repo.root, ".git/info/exclude", ".venv\n")?;
    let bin = repo.root.join(".venv/bin");
    fs::create_dir_all(&bin)?;
    let link = |target: &str, name: &str| std::os::unix::fs::symlink(target, bin.join(name));
    link("../../../outside/python3", "python3")?;
    link("python3", "python")?;
    let refused = |repo: &Repo, name: &str| -> Fine {
        let out = repo.run("verify")?;
        let line = format!("R2: the link .venv/bin/{name} points outside the project");
        assert_eq!(out.status.code(), Some(1), "{}", say(&out));
        assert!(say(&out).contains(&line), "{}", say(&out));
        Ok(())
    };
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1), "{}", say(&out));
    write(&repo.root, ".venv/pyvenv.cfg", "home = /usr/bin\n")?;
    assert!(passed(&repo)?.contains("miss, stored"));
    assert!(passed(&repo)?.contains("result store: hit"));
    write(&outside, "python3", "two")?;
    assert!(passed(&repo)?.contains("miss, stored"));
    link("../../../outside/python3", "tool")?;
    refused(&repo, "tool")?;
    fs::remove_file(bin.join("tool"))?;
    std::os::unix::fs::symlink("../../outside/python3", repo.root.join(".venv/python3"))?;
    let out = repo.run("verify")?;
    assert!(
        say(&out).contains("the link .venv/python3 points outside"),
        "{}",
        say(&out)
    );
    fs::remove_file(repo.root.join(".venv/python3"))?;
    link("../../../outside", "python-folder")?;
    let out = repo.run("verify")?;
    assert_eq!(out.status.code(), Some(1), "{}", say(&out));
    assert!(say(&out).contains("is not a regular file"), "{}", say(&out));
    Ok(())
}

#[test]
fn a_sibling_edit_in_the_same_repository_cannot_reuse_a_pass() -> Fine {
    let repo = nested_project("store-sibling")?;
    passed(&repo)?;
    assert!(passed(&repo)?.contains("result store: hit"));
    write(&repo.root, "../lib/value.ts", "export const value = 2;\n")?;
    assert_fresh_failure(&repo)
}

#[test]
fn a_sibling_is_in_the_key_whether_untracked_or_ignored() -> Fine {
    let repo = nested_project("store-sibling-untracked")?;
    let top = repo.root.parent().ok_or("repository")?;
    write(top, ".gitignore", "ignored\n")?;
    let tree = hard_eng::git::TreeHasher::new(&repo.root);
    let first = tree.hash()?;
    passed(&repo)?;
    for name in ["untracked", "ignored"] {
        for value in ["first", "second"] {
            write(top, name, value)?;
            let cold = passed(&repo)?;
            assert!(note(&cold).starts_with("miss, stored"), "{cold}");
            assert!(passed(&repo)?.contains("result store: hit"));
        }
        if name == "untracked" {
            assert_ne!(tree.hash()?, first);
        }
    }
    Ok(())
}

#[test]
fn a_coverage_source_outside_the_repository_keeps_both_results_unstored() -> Fine {
    let repo = ready("store-report-outside")?;
    let other = repo.root.with_file_name("lib");
    write(&other, "value.ts", "export const value = 1;\n")?;
    value_test(&repo, "../../../../lib/value.ts")?;
    let first = passed(&repo)?;
    let report = String::from_utf8(lcov_of(&repo)?)?;
    let why = fs::read_to_string(records_dir(&repo)?.join("result-store.txt"))?;
    assert!(
        why.contains("R4") && why.contains("../lib/value.ts"),
        "{why}"
    );
    assert!(
        report
            .lines()
            .any(|s| s.starts_with("SF:") && s.ends_with("lib/value.ts"))
    );
    write(&other, "value.ts", "export const value = 2;\n")?;
    assert_fresh_failure(&repo)?;
    assert!(first.contains("not stored"), "{first}");
    assert!(entries(&repo).is_empty());
    Ok(())
}

fn entries(repo: &Repo) -> Vec<String> {
    let Ok(listing) = fs::read_dir(repo.store()) else {
        return Vec::new();
    };
    let mut names: Vec<String> = listing
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

/// The states that the compiler keeps, in the folders of the store.
fn kept_types(repo: &Repo) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in entries(repo) {
        let place = repo.store().join(entry).join("report");
        if fs::read(&place).is_ok_and(|bytes| bytes.starts_with(b"bun check")) {
            found.push(place);
        }
    }
    Ok(found)
}

#[test]
fn a_kept_state_of_the_compiler_hides_no_type_error_and_a_doubtful_one_counts_as_none() -> Fine {
    const INDEX: &str = "packages/shared/src/index.ts";
    const SETTINGS: &str = "packages/app-one/tsconfig.json";
    let repo = ready("kept-types")?;
    let types = || -> Result<Outcome, Box<dyn Error>> {
        fs::remove_dir_all(&repo.records).ok();
        repo.told("check")?;
        Ok(record_of(&repo, "js-types")?.result)
    };
    change(&repo)?;
    assert_eq!(types()?, Outcome::Success);
    let kept = kept_types(&repo)?;
    assert!(!kept.is_empty(), "no state was kept");

    let index = fs::read_to_string(repo.root.join(INDEX))?;
    let hidden = index.replace("slugify, titleCase", "slugify as toSlug, titleCase");
    assert_ne!(index, hidden);
    for round in 0..2 {
        fs::write(repo.root.join(INDEX), &hidden)?;
        assert_eq!(types()?, Outcome::Failure, "round {round}");
        fs::write(repo.root.join(INDEX), format!("{index}// {round}\n"))?;
        assert_eq!(types()?, Outcome::Success, "round {round}");
    }

    let settings = fs::read_to_string(repo.root.join(SETTINGS))?;
    let stricter = settings.replace(
        "\"include\"",
        "\"compilerOptions\": { \"types\": [\"no-such-types\"] }, \"include\"",
    );
    assert_ne!(settings, stricter);
    fs::write(repo.root.join(SETTINGS), stricter)?;
    assert_eq!(types()?, Outcome::Failure, "a changed setting");
    fs::write(repo.root.join(SETTINGS), settings)?;

    for state in kept_types(&repo)? {
        let bytes = fs::read(&state)?;
        fs::set_permissions(&state, fs::Permissions::from_mode(0o600))?;
        fs::write(&state, bytes.get(..bytes.len() / 2).unwrap_or_default())?;
    }
    fs::write(repo.root.join(INDEX), hidden)?;
    assert_eq!(types()?, Outcome::Failure, "a state that was cut off");
    Ok(())
}

fn second_worktree(first: &Repo, name: &str) -> Result<Repo, Box<dyn Error>> {
    let top = scratch(name)?;
    let root = top.join("ws");
    let copied = Command::new("cp")
        .arg("-a")
        .arg(&first.root)
        .arg(&root)
        .status()?;
    assert!(copied.success());
    Ok(Repo {
        root,
        records: top.join("records"),
        xdg: first.xdg.clone(),
        base: first.base.clone(),
    })
}

fn record_of(repo: &Repo, job: &str) -> Result<Record, Box<dyn Error>> {
    repo.records(&[job])?
        .remove(job)
        .ok_or_else(|| format!("no {job} record").into())
}

fn assert_kept_failure(repo: &Repo, job: &str, is_kept: bool) -> Fine {
    let record = record_of(repo, job)?;
    assert_eq!(record.result, Outcome::Failure);
    let is_hit = matches!(record.evidence, Evidence::StoreHit { .. });
    assert_eq!(is_hit, is_kept, "{job}");
    assert!(repo.store().join(record.inputs).exists());
    Ok(())
}

fn records_dir(repo: &Repo) -> Result<PathBuf, Box<dyn Error>> {
    ws::single_entry(&repo.records)?.ok_or_else(|| "no records folder".into())
}

fn junit_of(repo: &Repo) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(fs::read(records_dir(repo)?.join("js-test.junit.xml"))?)
}

fn lcov_of(repo: &Repo) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(fs::read(
        records_dir(repo)?.join("js-test.coverage/lcov.info"),
    )?)
}

fn findings(said: &str) -> Vec<String> {
    said.lines()
        .filter(|line| line.contains("(changed-lines-covered)") || line.contains("(js-test)"))
        .map(str::to_owned)
        .collect()
}

fn commit(repo: Repo, paths: &[&str], message: &str) -> Result<Repo, Box<dyn Error>> {
    let mut add = vec!["add", "--"];
    add.extend(paths);
    git(&repo.root, &add)?;
    git(&repo.root, &["commit", "-q", "-m", message])?;
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(Repo { base, ..repo })
}

fn with_reader(name: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    repo.append(".gitignore", &format!("{IGNORED}\n"))?;
    write(&repo.root, IGNORED, "one\n")?;
    write(&repo.root, READER, READS)?;
    let repo = commit(repo, &[".gitignore", READER], "reader")?;
    change(&repo)?;
    Ok(repo)
}

fn stored_dir(repo: &Repo) -> Result<PathBuf, Box<dyn Error>> {
    let names: Vec<_> = entries(repo)
        .into_iter()
        .filter(|key| repo.store().join(key).join("start-0.junit.xml").is_file())
        .collect();
    let [only] = names.as_slice() else {
        return Err(format!("expected one entry: {names:?}").into());
    };
    Ok(repo.store().join(only))
}

fn miss(said: &str) {
    assert!(note(said).starts_with("miss"), "{said}");
}

#[test]
fn a_stored_run_and_a_clean_run_give_the_same_findings_and_outputs_and_a_second_worktree_gets_a_hit()
-> Fine {
    let first = ready("store-same")?;
    first.append(
        LIST,
        "\nexport function lastOf<T>(items: readonly T[]): T | undefined {\n  return items[items.length - 1];\n}\n",
    )?;
    let first_said = failed(&first)?;
    assert!(
        note(&first_said).starts_with("miss, stored, key "),
        "{first_said}"
    );

    let second = second_worktree(&first, "store-same-two")?;
    let hit_said = failed(&second)?;
    assert!(note(&hit_said).starts_with("hit, key "), "{hit_said}");
    assert_eq!(findings(&hit_said), findings(&first_said));
    assert!(!findings(&hit_said).is_empty(), "{hit_said}");

    let clean = second_worktree(&first, "store-same-clean")?;
    let clean = Repo {
        xdg: scratch("store-same-clean-store")?.join("xdg"),
        ..clean
    };
    let clean_said = failed(&clean)?;
    assert!(
        note(&clean_said).starts_with("miss, stored, key "),
        "{clean_said}"
    );
    assert_eq!(findings(&clean_said), findings(&hit_said));
    assert_eq!(lcov_of(&clean)?, lcov_of(&second)?);
    assert_eq!(junit_of(&first)?, junit_of(&second)?);

    let record = record_of(&second, "js-test")?;
    let Evidence::StoreHit { key, .. } = &record.evidence else {
        return Err("the record of a hit must say so".into());
    };
    assert_eq!(key, &record.inputs);
    assert_eq!(record.result, Outcome::Success);
    assert_eq!(
        record_of(&second, "changed-lines-covered")?.result,
        Outcome::Failure
    );
    let own = record_of(&first, "js-test")?;
    assert!(matches!(own.evidence, Evidence::ToolReport { .. }));
    assert_eq!(own.inputs, record.inputs);
    Ok(())
}

#[test]
fn a_passing_second_worktree_gets_the_same_pass_from_a_hit() -> Fine {
    let first = ready("store-pass")?;
    change(&first)?;
    let first_said = passed(&first)?;
    assert!(
        note(&first_said).starts_with("miss, stored, key "),
        "{first_said}"
    );
    let second = second_worktree(&first, "store-pass-two")?;
    let said = passed(&second)?;
    assert!(note(&said).starts_with("hit, key "), "{said}");
    assert_eq!(entries(&first).len(), 3);
    assert_eq!(covered_hit(&second)?, record_of(&first, COVER)?.inputs);
    assert_eq!(lcov_of(&first)?, lcov_of(&second)?);
    let saved = fs::read(records_dir(&second)?.join(hard_eng::store::COVERAGE))?;
    fs::remove_dir_all(first.store())?;
    fs::remove_dir_all(&first.records)?;
    assert!(passed(&first)?.contains("miss, stored"));
    assert_eq!(lcov_of(&first)?, lcov_of(&second)?);
    assert_eq!(
        fs::read(records_dir(&first)?.join(hard_eng::store::COVERAGE))?,
        saved
    );
    Ok(())
}

#[test]
fn records_refuse_to_choose_between_two_trees() -> Fine {
    let repo = ready("store-two-trees")?;
    change(&repo)?;
    passed(&repo)?;
    assert_eq!(record_of(&repo, "js-test")?.result, Outcome::Success);
    repo.append(MONEY, "export const another = 2;\n")?;
    passed(&repo)?;
    assert!(
        repo.records(&["js-test"]).is_err(),
        "read a job from an arbitrary tree"
    );
    Ok(())
}

#[test]
fn a_job_with_two_starts_is_stored_and_restored_whole() -> Fine {
    let first = ready("store-two-starts")?;
    let folder = first.root.join("packages/app-two");
    fs::write(
        folder.join("bunfig.toml"),
        "[test]\npreload = [\"./setup.ts\"]\n",
    )?;
    fs::write(folder.join("setup.ts"), "export {};\n")?;
    let first = commit(
        first,
        &["packages/app-two/bunfig.toml", "packages/app-two/setup.ts"],
        "settings",
    )?;
    first.append(
        "packages/app-two/src/index.ts",
        "\nexport const touched = 1;\n",
    )?;
    change(&first)?;
    let missing = failed(&first)?;
    assert!(
        missing.contains("packages/app-two/src/index.ts:3 no test loads this file")
            && entries(&first).is_empty(),
        "{missing}"
    );
    fs::remove_dir_all(&first.records)?;
    first.append(
        "packages/app-two/src/words.test.ts",
        "\nimport { touched } from \"./index\";\ntest(\"entry point\", () => expect(touched).toBe(1));\n",
    )?;
    let cold = passed(&first)?;
    assert!(note(&cold).starts_with("miss, stored"), "{cold}");
    let second = second_worktree(&first, "store-two-starts-two")?;
    let warm = passed(&second)?;
    assert!(note(&warm).starts_with("hit"), "{warm}");
    assert!(records_dir(&second)?.join("js-test.1.junit.xml").is_file());
    for file in ["js-test.coverage/lcov.info", "js-test.1.coverage/lcov.info"] {
        assert_eq!(
            fs::read(records_dir(&second)?.join(file))?,
            fs::read(records_dir(&first)?.join(file))?
        );
    }
    assert_eq!(
        fs::read(records_dir(&second)?.join("js-test.evidence.txt"))?,
        fs::read(records_dir(&first)?.join("js-test.evidence.txt"))?
    );
    Ok(())
}

#[test]
fn a_miss_after_a_rename() -> Fine {
    let repo = ready("store-rename")?;
    change(&repo)?;
    passed(&repo)?;
    fs::rename(
        repo.root.join("packages/shared/src/text.ts"),
        repo.root.join("packages/shared/src/words.ts"),
    )?;
    repo.edit("packages/shared/src/index.ts", |body| {
        body.replace("./text", "./words")
    })?;
    repo.edit("packages/shared/src/text.test.ts", |body| {
        body.replace("./text", "./words")
    })?;
    let said = passed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn a_miss_after_a_delete() -> Fine {
    let repo = ready("store-delete")?;
    change(&repo)?;
    let extra = "packages/shared/src/extra.test.ts";
    fs::copy(
        repo.root.join("packages/shared/src/clock.test.ts"),
        repo.root.join(extra),
    )?;
    passed(&repo)?;
    fs::remove_file(repo.root.join(extra))?;
    let said = passed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn a_miss_after_a_new_file_that_changes_an_import() -> Fine {
    let repo = with_reader("store-new-import")?;
    passed(&repo)?;
    write(
        &repo.root,
        "packages/shared/src/extra.ts",
        "export const extra = 2;\n",
    )?;
    repo.append(MONEY, "\nexport { extra } from \"./extra\";\n")?;
    let said = passed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn a_miss_after_a_config_change() -> Fine {
    let repo = ready("store-config")?;
    change(&repo)?;
    passed(&repo)?;
    repo.edit("packages/shared/package.json", |body| {
        body.replace(
            "\"private\": true,",
            "\"private\": true,\n  \"description\": \"changed\",",
        )
    })?;
    let said = passed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn a_miss_after_a_changed_environment() -> Fine {
    let repo = ready("store-env")?;
    change(&repo)?;
    passed(&repo)?;
    let path = format!("{}:/nonexistent-store-probe", std::env::var("PATH")?);
    let out = repo.told_with("verify", &[("PATH", &path)])?;
    let said = say(&out);
    assert!(out.status.success(), "{said}");
    miss(&said);
    Ok(())
}

/// Writes a program under `name` and puts it in place with one move, as a package manager does.
fn put_program(dir: &Path, name: &str, text: &str) -> Fine {
    let next = dir.join("next");
    fs::write(&next, text)?;
    fs::set_permissions(&next, fs::Permissions::from_mode(0o755))?;
    Ok(fs::rename(next, dir.join(name))?)
}

#[test]
fn a_miss_after_another_node_or_python_at_the_same_path() -> Fine {
    let repo = ready("store-same-place")?;
    change(&repo)?;
    let dir = scratch("store-same-place-bin")?;
    let path = format!("{}:{}", hard_eng::git::shown(&dir), std::env::var("PATH")?);
    let run = |begin: &str, why: &str| -> Fine {
        let out = repo.told_with("verify", &[("PATH", &path)])?;
        let said = say(&out);
        assert!(out.status.success(), "{said}");
        assert!(note(&said).starts_with(begin), "{why}: {said}");
        Ok(())
    };
    let version = |number: u32| format!("#!/bin/sh\necho v{number}\n");
    for name in ["node", "python3"] {
        put_program(&dir, name, &version(22))?;
        run("miss", name)?;
        run("hit", name)?;
        // Both texts have one length.
        put_program(&dir, name, &version(24))?;
        run("miss", name)?;
        run("hit", name)?;
    }
    Ok(())
}

#[test]
fn a_miss_after_a_version_manager_starts_another_node_behind_one_file() -> Fine {
    let repo = ready("store-shim")?;
    change(&repo)?;
    let home = scratch("store-shim-home")?;
    let shims = home.join(".asdf/shims");
    fs::create_dir_all(&shims)?;
    put_program(&shims, "node", "#!/bin/sh\nexit 0\n")?;
    let path = format!(
        "{}:{}",
        hard_eng::git::shown(&shims),
        std::env::var("PATH")?
    );
    let own = hard_eng::git::shown(&home);
    let run = |begin: &str| -> Fine {
        let out = repo.told_with("verify", &[("PATH", &path), ("HOME", &own)])?;
        let said = say(&out);
        assert!(out.status.success(), "{said}");
        assert!(note(&said).starts_with(begin), "{said}");
        Ok(())
    };
    fs::write(home.join(".tool-versions"), "nodejs 22.0.0\n")?;
    run("miss")?;
    run("hit")?;
    fs::write(
        home.join(".tool-versions"),
        "nodejs 24.0.0\nmade-up-value\n",
    )?;
    run("miss")?;
    run("hit")?;
    let last = hard_eng::tools::sha256_hex(b"nodejs 24.0.0\nmade-up-value\n");
    let mut texts = String::new();
    for file in fs::read_dir(repo.xdg.join("hard-eng/last-inputs"))? {
        texts += &fs::read_to_string(file?.path())?;
    }
    assert!(texts.contains(&last), "{texts}");
    let bytes = format!("{:?}", b"made-up-value");
    for content in ["made-up-value", bytes.trim_matches(['[', ']'])] {
        assert!(!texts.contains(content), "{content}: {texts}");
    }

    // A manager that is asked for "22" starts the newest one that it holds.
    fs::create_dir_all(home.join(".asdf/installs/nodejs/24.1.0"))?;
    run("miss")?;
    run("hit")?;
    let part = home.join(".config/mise/conf.d/node.toml");
    write(&home, ".config/mise/conf.d/node.toml", "node = 22\n")?;
    run("miss")?;
    // The folder keeps its time when a file in it is written in place.
    fs::write(part, "node = 24\n")?;
    run("miss")?;
    run("hit")?;
    let above = repo.root.parent().ok_or("no folder above")?;
    fs::write(above.join(".tool-versions"), "nodejs 22.0.0\n")?;
    run("miss")?;
    run("hit")
}

#[test]
fn a_run_in_ci_has_one_key_on_two_machines_with_another_node() -> Fine {
    let repo = ready("store-ci-node")?;
    change(&repo)?;
    let dir = scratch("store-ci-node-bin")?;
    let path = format!("{}:{}", hard_eng::git::shown(&dir), std::env::var("PATH")?);
    let mut keys = Vec::new();
    for number in [22, 24] {
        put_program(&dir, "node", &format!("#!/bin/sh\necho v{number}\n"))?;
        let out = repo.told_with("verify", &[("PATH", &path), ("CI", "true")])?;
        assert!(out.status.success(), "{}", say(&out));
        keys.push(record_of(&repo, "js-test")?.inputs);
    }
    keys.dedup();
    assert_eq!(keys.len(), 1, "{keys:?}");
    Ok(())
}

#[test]
fn a_miss_after_a_changed_link() -> Fine {
    let repo = ready("store-link-text")?;
    repo.append(".gitignore", "packages/shared/alias.txt\n")?;
    write(&repo.root, "packages/shared/a.txt", "same\n")?;
    write(&repo.root, "packages/shared/b.txt", "same\n")?;
    let repo = commit(
        repo,
        &[
            ".gitignore",
            "packages/shared/a.txt",
            "packages/shared/b.txt",
        ],
        "targets",
    )?;
    let link = repo.root.join("packages/shared/alias.txt");
    std::os::unix::fs::symlink("a.txt", &link)?;
    change(&repo)?;
    passed(&repo)?;
    let warm = passed(&repo)?;
    assert!(note(&warm).starts_with("hit"), "{warm}");
    fs::remove_file(&link)?;
    std::os::unix::fs::symlink("b.txt", &link)?;
    let said = passed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn a_tracked_file_that_no_package_dependency_names_but_a_test_reads_is_in_the_key() -> Fine {
    let repo = ready("store-outside-file")?;
    write(
        &repo.root,
        "packages/tools/package.json",
        "{\n  \"name\": \"@fixture/tools\",\n  \"version\": \"1.0.0\",\n  \"private\": true\n}\n",
    )?;
    write(&repo.root, "packages/tools/data.txt", "one\n")?;
    write(
        &repo.root,
        READER,
        &READS
            .replace("../ignored.txt", "../../tools/data.txt")
            .replace(".toBe(\"one\")", ".toMatch(/^one/)"),
    )?;
    let mut repo = commit(
        repo,
        &[
            "packages/tools/package.json",
            "packages/tools/data.txt",
            READER,
        ],
        "a reader of a file in a package with no test",
    )?;
    locks::commit_matching_lock(&mut repo)?;
    change(&repo)?;
    write(&repo.root, "packages/tools/data.txt", "one, edited\n")?;
    let cold = passed(&repo)?;
    assert!(note(&cold).starts_with("miss, stored"), "{cold}");
    write(&repo.root, "packages/tools/data.txt", "two, edited\n")?;
    let said = failed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn a_generated_module_cannot_reuse_a_pass_after_an_edit() -> Fine {
    let repo = ready("store-module-generated")?;
    let path = "node_modules/.gen/value.js";
    write(&repo.root, path, "export const value = 1;\n")?;
    value_test(&repo, &format!("../../../{path}"))?;
    assert!(passed(&repo)?.contains("miss, stored"));
    assert!(passed(&repo)?.contains("result store: hit"));
    write(&repo.root, path, "export const value = 2;\n")?;
    assert_fresh_failure(&repo)
}

#[test]
fn unpinned_files_under_install_folders_change_the_key() -> Fine {
    let repo = ready("store-module-content")?;
    change(&repo)?;
    for folder in [
        "node_modules/.cache",
        "node_modules/.bin",
        "node_modules",
        "packages/shared/node_modules/.generated",
        "node_modules/.bun/bun-types@1.4.5/node_modules/.other",
        "node_modules/.bun/@types+bun@1.4.5/node_modules/@types/other",
    ] {
        let path = format!("{folder}/value.js");
        for value in ["one", "two"] {
            write(&repo.root, &path, value)?;
            let cold = passed(&repo)?;
            assert!(note(&cold).starts_with("miss, stored"), "{path}: {cold}");
            assert!(passed(&repo)?.contains("result store: hit"));
        }
    }
    Ok(())
}

#[test]
fn a_changed_install_listing_is_a_miss() -> Fine {
    let first = ready("store-install-listing")?;
    let modules = first.root.join("node_modules");
    change(&first)?;
    let cold = passed(&first)?;
    assert!(note(&cold).starts_with("miss, stored"), "{cold}");
    let warm = passed(&first)?;
    assert!(note(&warm).starts_with("hit"), "{warm}");
    fs::create_dir(modules.join(".bun/extra@1.0.0"))?;
    let said = passed(&first)?;
    assert!(note(&said).starts_with("miss, stored"), "{said}");
    assert!(passed(&first)?.contains("result store: hit"));
    Ok(())
}

#[test]
fn a_changed_install_link_is_a_miss() -> Fine {
    let repo = ready("store-install-link")?;
    change(&repo)?;
    passed(&repo)?;
    let modules = repo.root.join("packages/consumer/node_modules/@fixture");
    let mut links: Vec<PathBuf> = fs::read_dir(&modules)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_symlink())
        .collect();
    links.sort();
    let link = links
        .first()
        .ok_or("no install link in the consumer package")?;
    let target = fs::read_link(link)?;
    fs::remove_file(link)?;
    std::os::unix::fs::symlink(Path::new("..").join(&target), link)?;
    let out = repo.told("verify")?;
    let said = say(&out);
    assert!(!note(&said).starts_with("hit"), "{said}");
    Ok(())
}

#[test]
fn a_stopped_check_keeps_its_finished_jobs_and_not_the_one_that_was_stopped() -> Fine {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    for edits in [false, true] {
        let repo = ready(&format!("store-stopped-{edits}"))?;
        change(&repo)?;
        let real = text(&hard_eng(&repo.root, &["tools", "path", "bun"])?.stdout);
        let dir = scratch(&format!("store-stopped-stub-{edits}"))?;
        let (stub, starts, go) = (dir.join("bun"), dir.join("starts"), dir.join("go"));
        let edit = if edits {
            "echo >> node_modules/stopped.js;"
        } else {
            ""
        };
        fs::write(
            &stub,
            format!(
                "#!/bin/sh\necho \"$*\" >> {}\ncase \"$*\" in *tsc*) if [ ! -e {} ]; then {edit} kill -INT $PPID; exec sleep 60; fi;; esac\nexec {} \"$@\"\n",
                hard_eng::git::shown(&starts),
                hard_eng::git::shown(&go),
                real.trim()
            ),
        )?;
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
        let options = hard_eng::check::Options {
            root: repo.root.clone(),
            base: repo.base.clone(),
            records: repo.records.clone(),
            tools: hard_eng::check::Tools {
                bun: stub.into(),
                store: Some(repo.store()),
                is_turn_end: false,
            },
        };
        let stopped = hard_eng::check::run_as(&options, Writer::DeveloperMachine {}, None)?;
        assert!(!stopped.passed, "{stopped:?}");
        assert!(
            stopped.lines.join("\n").contains("interrupted"),
            "{stopped:?}"
        );
        fs::write(&go, "")?;
        fs::remove_file(&starts)?;
        let next = hard_eng::check::run_as(&options, Writer::DeveloperMachine {}, None)?;
        assert!(next.passed, "{next:?}");
        let ran = fs::read_to_string(&starts)?;
        assert!(ran.contains(" check "), "the stopped job runs: {ran}");
        assert_eq!(ran.contains(" fmt "), edits, "{ran}");
        assert_eq!(ran.contains(" lint "), edits, "{ran}");
    }
    Ok(())
}

/// The types of four packages take longer together than the limit, and each one alone is far below it.
#[test]
fn the_time_limit_of_the_type_job_counts_for_each_package() -> Fine {
    if isolated::ran_in_child_with(&[("HARD_ENG_TEST_LIMITS", "600,600,8")])? {
        return Ok(());
    }
    let repo = ready("store-types-limit")?;
    let real = text(&hard_eng(&repo.root, &["tools", "path", "bun"])?.stdout);
    let dir = scratch("store-types-limit-stub")?;
    let stub = dir.join("bun");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\ncase \"$*\" in *\" --listFiles\"*) sleep 3;; esac\nexec {} \"$@\"\n",
            real.trim()
        ),
    )?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let options = hard_eng::check::Options {
        root: repo.root.clone(),
        base: "4b825dc642cb6eb9a060e54bf8d69288fbee4904".into(),
        records: repo.records.clone(),
        tools: hard_eng::check::Tools {
            bun: stub.into(),
            store: None,
            is_turn_end: false,
        },
    };
    let told = hard_eng::check::run_as(&options, Writer::DeveloperMachine {}, None)?;
    let said = told.lines.join("\n");
    assert!(!said.contains("was stopped by"), "{said}");
    assert_eq!(repo.records(&["js-types"])?.len(), 1, "{said}");
    Ok(())
}

#[test]
fn a_different_tool_binary_is_a_miss() -> Fine {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let repo = ready("store-other-tool")?;
    change(&repo)?;
    let real = text(&hard_eng(&repo.root, &["tools", "path", "bun"])?.stdout);
    let dir = scratch("store-other-tool-stub")?;
    let options = |comment: &str| -> Result<hard_eng::verify::Options, Box<dyn Error>> {
        let stub = dir.join(format!("bun-{comment}"));
        fs::write(
            &stub,
            format!("#!/bin/sh\n# {comment}\nexec {} \"$@\"\n", real.trim()),
        )?;
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
        Ok(hard_eng::verify::Options {
            root: repo.root.clone(),
            base: repo.base.clone(),
            records: repo.records.clone(),
            tools: hard_eng::verify::Tools {
                bun: stub.into(),
                store: Some(repo.store()),
                is_turn_end: false,
            },
        })
    };
    let first = hard_eng::verify::run_as(&options("one")?, Writer::DeveloperMachine {}, None)?;
    let is_hit = || -> Result<bool, Box<dyn Error>> {
        Ok(matches!(
            record_of(&repo, "js-test")?.evidence,
            Evidence::StoreHit { .. }
        ))
    };
    assert!(first.passed && !is_hit()?, "{first:?}");
    let same = hard_eng::verify::run_as(&options("one")?, Writer::DeveloperMachine {}, None)?;
    assert!(same.passed && is_hit()?, "{same:?}");
    let other = hard_eng::verify::run_as(&options("two")?, Writer::DeveloperMachine {}, None)?;
    assert!(other.passed && !is_hit()?, "{other:?}");
    Ok(())
}

#[test]
fn each_named_value_changes_the_key() -> Fine {
    use hard_eng::key::{Inputs, Start, snapshot};
    let repo = ready("store-named-values")?;
    let loaded = hard_eng::work::load(&repo.root, &repo.base)?;
    let packages = std::collections::BTreeSet::from(["packages/shared".to_owned()]);
    let paths = vec!["./packages/shared/".to_owned()];
    let expected =
        std::collections::BTreeSet::from(["packages/shared/src/money.test.ts".to_owned()]);
    let key =
        |flags: &[&str], bun: &str, base: &str, tree: &str, folder: &str, paths: &[String]| {
            let inputs = Inputs {
                root: &loaded.root,
                base,
                bun,
                flags,
                packages: &packages,
                separate: &std::collections::BTreeSet::new(),
                starts: vec![Start {
                    folder,
                    paths,
                    expected: &expected,
                }],
                left_out: &[],
                programs: Vec::new(),
            };
            snapshot(&inputs, None).map(|found| found.finish(tree).key)
        };
    let base_key = key(&["test"], "a", "b", "t", "", &paths).map_err(|why| why.0)?;
    let others = [
        key(&["test", "--x"], "a", "b", "t", "", &paths),
        key(&["test"], "other", "b", "t", "", &paths),
        key(&["test"], "a", "other", "t", "", &paths),
        key(&["test"], "a", "b", "other", "", &paths),
        key(&["test"], "a", "b", "t", "packages/shared", &paths),
        key(&["test"], "a", "b", "t", "", &["./other/".to_owned()]),
    ];
    for other in others {
        assert_ne!(other.map_err(|why| why.0)?, base_key);
    }
    assert_eq!(
        key(&["test"], "a", "b", "t", "", &paths).map_err(|why| why.0)?,
        base_key
    );
    Ok(())
}

#[test]
fn no_hit_after_an_unchanged_link_to_changed_content() -> Fine {
    let repo = ready("store-link-content")?;
    repo.append(".gitignore", "generated/\n")?;
    write(&repo.root, "generated/data.txt", "one\n")?;
    std::os::unix::fs::symlink(
        "../../generated/data.txt",
        repo.root.join("packages/shared/data.txt"),
    )?;
    write(
        &repo.root,
        READER,
        &READS.replace("../ignored.txt", "../data.txt"),
    )?;
    let repo = commit(
        repo,
        &[".gitignore", "packages/shared/data.txt", READER],
        "link to ignored content",
    )?;
    change(&repo)?;
    let cold = passed(&repo)?;
    assert!(note(&cold).starts_with("miss, stored"), "{cold}");
    write(&repo.root, "generated/data.txt", "two\n")?;
    let said = failed(&repo)?;
    miss(&said);
    assert!(
        said.contains("reads an ignored file") || said.contains("js-test"),
        "{said}"
    );
    Ok(())
}

#[test]
fn an_ignored_file_that_a_test_reads_is_in_the_key() -> Fine {
    let repo = with_reader("store-ignored-bytes")?;
    let cold = passed(&repo)?;
    assert!(note(&cold).starts_with("miss, stored"), "{cold}");
    let warm = passed(&repo)?;
    assert!(note(&warm).starts_with("hit"), "{warm}");
    write(&repo.root, IGNORED, "two\n")?;
    let said = failed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn a_new_ignored_file_changes_the_folder_membership() -> Fine {
    let repo = with_reader("store-ignored-new")?;
    repo.append(".gitignore", "packages/shared/extra-ignored.txt\n")?;
    let repo = commit(repo, &[".gitignore"], "ignore more")?;
    passed(&repo)?;
    write(&repo.root, "packages/shared/extra-ignored.txt", "x\n")?;
    let said = passed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn no_hit_after_a_changed_executable_bit() -> Fine {
    let repo = with_reader("store-mode")?;
    passed(&repo)?;
    let file = repo.root.join(IGNORED);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
    let said = passed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn a_changed_env_file_of_the_start_folder_is_a_miss() -> Fine {
    let repo = ready("store-dotenv")?;
    repo.append(".gitignore", ".env\n")?;
    write(&repo.root, ".env", "STORE_PROBE=one\n")?;
    write(
        &repo.root,
        READER,
        "import { expect, test } from \"bun:test\";\nimport \"./money\";\n\ntest(\"reads the env file\", () => {\n  expect(process.env.STORE_PROBE).toBe(\"one\");\n});\n",
    )?;
    let repo = commit(repo, &[".gitignore", READER], "env reader")?;
    change(&repo)?;
    let cold = passed(&repo)?;
    assert!(note(&cold).starts_with("miss, stored"), "{cold}");
    write(&repo.root, ".env", "STORE_PROBE=two\n")?;
    let said = failed(&repo)?;
    miss(&said);
    Ok(())
}

#[test]
fn an_edit_during_the_run_stores_nothing_and_gives_no_pass() -> Fine {
    let repo = ready("store-edit-during")?;
    repo.append(".gitignore", ".env.local\n")?;
    write(
        &repo.root,
        "packages/shared/src/touch.test.ts",
        "import { expect, test } from \"bun:test\";\nimport \"./money\";\nimport { writeFileSync } from \"node:fs\";\n\ntest(\"writes an ignored settings file\", () => {\n  writeFileSync(new URL(\"../.env.local\", import.meta.url), String(Math.random()));\n  expect(1).toBe(1);\n});\n",
    )?;
    let repo = commit(
        repo,
        &[".gitignore", "packages/shared/src/touch.test.ts"],
        "writer",
    )?;
    change(&repo)?;
    for _ in 0..2 {
        let said = failed(&repo)?;
        assert!(said.contains("changed during the run"), "{said}");
        assert!(said.contains("no result is given"), "{said}");
        assert!(entries(&repo).is_empty(), "{:?}", entries(&repo));
        assert!(repo.records(&["js-test"])?.is_empty());
    }
    Ok(())
}

#[test]
fn a_lost_output_is_a_miss_and_the_entry_is_made_again() -> Fine {
    let repo = ready("store-lost")?;
    change(&repo)?;
    passed(&repo)?;
    let entry = stored_dir(&repo)?;
    fs::remove_file(entry.join("start-0.lcov.info"))?;
    let said = passed(&repo)?;
    assert!(note(&said).starts_with("miss, entry damaged"), "{said}");
    assert!(note(&said).contains("stored"), "{said}");
    let again = passed(&repo)?;
    assert!(note(&again).starts_with("hit"), "{again}");
    Ok(())
}

#[test]
fn no_hit_after_a_damaged_stored_output() -> Fine {
    let repo = ready("store-damaged")?;
    change(&repo)?;
    passed(&repo)?;
    let entry = stored_dir(&repo)?;
    let junit = entry.join("start-0.junit.xml");
    let mut bytes = fs::read(&junit)?;
    bytes.extend_from_slice(b"<!-- edited -->");
    fs::write(&junit, bytes)?;
    let said = passed(&repo)?;
    assert!(note(&said).starts_with("miss, entry damaged"), "{said}");
    let once_more = fs::read(entry.join("start-0.junit.xml"))?;
    assert!(!once_more.ends_with(b"<!-- edited -->"));
    Ok(())
}

#[test]
fn a_worktree_with_no_install_is_not_a_pass_and_not_a_hit() -> Fine {
    let first = ready("store-no-install")?;
    change(&first)?;
    passed(&first)?;
    passed(&first)?;
    covered_hit(&first)?;
    let second = second_worktree(&first, "store-no-install-two")?;
    fs::remove_dir_all(second.root.join("node_modules"))?;
    let said = failed(&second)?;
    assert!(said.contains("no packages are installed"), "{said}");
    assert!(!said.contains("hit"), "{said}");
    assert!(!second.records.exists());
    Ok(())
}

#[test]
fn a_partial_install_is_a_miss() -> Fine {
    let first = ready("store-partial-install")?;
    change(&first)?;
    passed(&first)?;
    let second = second_worktree(&first, "store-partial-install-two")?;
    fs::remove_dir_all(second.root.join("packages/consumer/node_modules"))?;
    let out = second.told("verify")?;
    let said = say(&out);
    assert!(!note(&said).starts_with("hit"), "{said}");
    assert!(!out.status.success(), "{said}");
    Ok(())
}

#[test]
fn a_moved_base_with_the_old_entry_still_there_is_no_hit() -> Fine {
    let repo = ready("store-moved-base")?;
    repo.append(LIST, "\nexport const earlier = 1;\n")?;
    change(&repo)?;
    let cold = passed(&repo)?;
    assert!(note(&cold).starts_with("miss, stored"), "{cold}");
    let before = entries(&repo);
    let moved = commit(repo, &[LIST], "move the base")?;
    let said = passed(&moved)?;
    miss(&said);
    assert_eq!(
        entries(&moved).len(),
        before.len() + 3,
        "the old entry stays"
    );
    Ok(())
}

#[test]
fn after_a_total_loss_every_check_runs_in_full_and_gives_the_right_verdict() -> Fine {
    let repo = ready("store-total-loss")?;
    change(&repo)?;
    let cold = passed(&repo)?;
    fs::remove_dir_all(repo.store())?;
    fs::remove_dir_all(&repo.records)?;
    let again = passed(&repo)?;
    assert!(note(&again).starts_with("miss, stored"), "{again}");
    assert_eq!(
        note(&cold).split(", key ").count(),
        note(&again).split(", key ").count()
    );
    let key_of = |said: &str| note(said).split(", key ").nth(1).map(str::to_owned);
    assert_eq!(key_of(&cold), key_of(&again));

    fs::remove_dir_all(repo.store())?;
    repo.append(
        "packages/shared/src/money.test.ts",
        "\ntest(\"fails on purpose\", () => {\n  expect(1).toBe(2);\n});\n",
    )?;
    let broken = failed(&repo)?;
    assert!(broken.contains("(js-test)"), "{broken}");
    assert!(
        entries(&repo).is_empty(),
        "no pass and no entry from a failing job"
    );
    let broken_again = failed(&repo)?;
    miss(&broken_again);
    Ok(())
}

#[test]
fn a_moved_base_after_a_total_loss_runs_in_full() -> Fine {
    let repo = ready("store-loss-and-base")?;
    repo.append(LIST, "\nexport const earlier = 1;\n")?;
    change(&repo)?;
    passed(&repo)?;
    fs::remove_dir_all(repo.store())?;
    let moved = commit(repo, &[LIST], "move the base")?;
    let said = passed(&moved)?;
    assert!(note(&said).starts_with("miss, stored"), "{said}");
    Ok(())
}

#[test]
fn stored_outputs_hold_no_checkout_path_and_the_second_worktree_reads_them() -> Fine {
    let first = ready("store-paths")?;
    first.append(
        LIST,
        "\nexport function lastOf<T>(items: readonly T[]): T | undefined {\n  return items[items.length - 1];\n}\n",
    )?;
    failed(&first)?;
    let entry = stored_dir(&first)?;
    let first_root = first.root.canonicalize()?;
    let needle = first_root.as_os_str().as_encoded_bytes();
    for file in fs::read_dir(&entry)? {
        let bytes = fs::read(file?.path())?;
        assert!(!bytes.windows(needle.len()).any(|part| part == needle));
    }
    let second = second_worktree(&first, "store-paths-two")?;
    fs::remove_dir_all(&first.root)?;
    let said = failed(&second)?;
    assert!(note(&said).starts_with("hit"), "{said}");
    assert!(said.contains("packages/shared/src/list.ts"), "{said}");
    Ok(())
}

#[test]
fn an_output_that_holds_the_checkout_path_is_not_stored() -> Fine {
    let repo = ready("store-path-output")?;
    write(
        &repo.root,
        "packages/shared/src/where.test.ts",
        "import { expect, test } from \"bun:test\";\nimport \"./money\";\n\ntest(`runs in ${import.meta.dir}`, () => {\n  expect(1).toBe(1);\n});\n",
    )?;
    let repo = commit(repo, &["packages/shared/src/where.test.ts"], "where")?;
    change(&repo)?;
    let said = passed(&repo)?;
    assert!(
        note(&said).contains("not stored (an output holds the checkout path)"),
        "{said}"
    );
    assert!(entries(&repo).is_empty());
    Ok(())
}

#[test]
fn generic_ci_bypasses_the_store_without_changing_the_writer() -> Fine {
    ci_bypass(
        "store-generic-ci",
        &[("CI", "true")],
        Writer::DeveloperMachine {},
    )
}

#[test]
fn only_empty_false_and_zero_leave_the_store_on() -> Fine {
    let repo = ready("store-ci-values")?;
    change(&repo)?;
    passed(&repo)?;
    for value in ["", "false", "0", "1", "yes", "False", " "] {
        let out = repo.told_with("verify", &[("CI", value)])?;
        let said = say(&out);
        assert!(out.status.success(), "{said}");
        if matches!(value, "" | "false" | "0") {
            assert!(note(&said).starts_with("hit, key "), "{value:?} {said}");
        } else {
            assert_eq!(note(&said), "off in CI", "{value:?} {said}");
        }
    }
    Ok(())
}

fn ci_bypass(name: &str, ci: &[(&str, &str)], writer: Writer) -> Fine {
    let repo = ready(name)?;
    change(&repo)?;
    passed(&repo)?;
    passed(&repo)?;
    covered_hit(&repo)?;
    let before = entries(&repo);
    assert!(!before.is_empty());
    let out = repo.told_with("verify", ci)?;
    let said = say(&out);
    assert!(out.status.success(), "{said}");
    assert_eq!(note(&said), "off in CI", "{said}");
    assert_eq!(entries(&repo), before);
    for job in ["js-test", "changed-lines-covered"] {
        let record = record_of(&repo, job)?;
        assert_eq!(record.writer, writer);
        assert!(matches!(record.evidence, Evidence::ToolReport { .. }));
    }
    let output = fs::read_to_string(records_dir(&repo)?.join("js-test.output.txt"))?;
    assert!(
        !output.contains("restored from the result store"),
        "{output}"
    );
    repo.append(MONEY, "export const another = 2;\n")?;
    let changed = repo.told_with("verify", ci)?;
    assert!(changed.status.success(), "{}", say(&changed));
    assert_eq!(entries(&repo), before);
    fs::remove_dir_all(repo.store())?;
    let empty = repo.told_with("verify", ci)?;
    assert!(empty.status.success(), "{}", say(&empty));
    assert!(!repo.store().exists());
    Ok(())
}

#[test]
fn with_the_ci_variables_set_a_warm_store_gives_no_hit_and_gets_no_entry() -> Fine {
    let ci = [
        ("GITHUB_ACTIONS", "true"),
        (
            "GITHUB_WORKFLOW_REF",
            "owner/name/.github/workflows/ci.yml@refs/heads/x",
        ),
        ("GITHUB_RUN_ID", "5"),
        ("GITHUB_RUN_ATTEMPT", "1"),
        ("GITHUB_SHA", "0123456789012345678901234567890123456789"),
    ];
    let writer = Writer::CiRun {
        workflow: ".github/workflows/ci.yml".into(),
        run_id: "5".into(),
        attempt: 1,
    };
    ci_bypass("store-ci", &ci, writer.clone())?;
    let mut both = ci.to_vec();
    both.push(("CI", "true"));
    ci_bypass("store-ci-both", &both, writer)
}

#[test]
fn a_hit_needs_no_tool_on_the_machine() -> Fine {
    let first = ready("store-no-tools")?;
    change(&first)?;
    passed(&first)?;
    fs::remove_dir_all(first.xdg.join("hard-eng/tools"))?;
    let second = second_worktree(&first, "store-no-tools-two")?;
    let out = second.told("verify")?;
    let said = say(&out);
    assert!(out.status.success(), "{said}");
    assert!(note(&said).starts_with("hit"), "{said}");
    Ok(())
}

#[test]
fn a_run_with_no_change_in_its_inputs_starts_no_tool() -> Fine {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let repo = ready("store-count")?;
    change(&repo)?;
    write(&repo.root, TYPES, "export type Id = number;\n")?;
    let real = hard_eng(&repo.root, &["tools", "path", "bun"])?;
    let real = text(&real.stdout);
    let dir = scratch("store-count-stub")?;
    let counter = dir.join("starts");
    let stub = dir.join("bun");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\necho x >> {}\nexec {} \"$@\"\n",
            hard_eng::git::shown(&counter),
            real.trim()
        ),
    )?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let options = hard_eng::verify::Options {
        root: repo.root.clone(),
        base: repo.base.clone(),
        records: repo.records.clone(),
        tools: hard_eng::verify::Tools {
            bun: stub.into(),
            store: Some(repo.store()),
            is_turn_end: false,
        },
    };
    let starts = || fs::read_to_string(&counter).map_or(0, |text| text.lines().count());
    let cold = hard_eng::verify::run_as(&options, Writer::DeveloperMachine {}, None)?;
    assert!(cold.passed, "{cold:?}");
    assert_eq!(starts(), 2);
    let warm = hard_eng::verify::run_as(&options, Writer::DeveloperMachine {}, None)?;
    assert_eq!(starts(), 2, "a warm run must start no tool");
    assert!(warm.passed);
    let strip = |lines: &[String]| {
        lines
            .iter()
            .map(|line| {
                line.split_once("; result store")
                    .map_or(line.as_str(), |(head, _)| head)
                    .to_owned()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(strip(&cold.lines), strip(&warm.lines));
    Ok(())
}

fn unsettled(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let out = repo.run("verify")?;
    let said = say(&out);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains("hard-eng verify: fail, the jobs ran"),
        "{said}"
    );
    Ok(said)
}

fn root_run_ends_as_failed_without_store_use(repo: &Repo, why: &str) -> Fine {
    let said = unsettled(repo)?;
    assert!(
        note(&said).starts_with(&format!("not used ({why}")),
        "{said}"
    );
    assert!(entries(repo).is_empty());
    Ok(())
}

#[test]
fn an_input_that_cannot_be_named_means_the_run_fails_and_nothing_is_stored() -> Fine {
    let hoisted = ready("store-unnamed-layout")?;
    fs::create_dir_all(hoisted.root.join("node_modules/left-pad"))?;
    fs::write(hoisted.root.join("node_modules/left-pad/index.js"), "")?;
    change(&hoisted)?;
    assert!(passed(&hoisted)?.contains("miss, stored"));
    assert!(passed(&hoisted)?.contains("result store: hit"));
    let parent = hoisted.root.parent().ok_or("parent")?;
    fs::create_dir_all(parent.join("node_modules/one"))?;
    let said = unsettled(&hoisted)?;
    assert!(note(&said).contains("node_modules lies above"), "{said}");

    let outside = ready("store-unnamed-link")?;
    let target = scratch("store-unnamed-link-target")?.join("outside.txt");
    fs::write(&target, "x")?;
    std::os::unix::fs::symlink(&target, outside.root.join("packages/shared/outside.txt"))?;
    change(&outside)?;
    root_run_ends_as_failed_without_store_use(
        &outside,
        "R2: the link packages/shared/outside.txt points outside the project",
    )?;

    let package = ready("store-unnamed-extends")?;
    package.edit("packages/shared/tsconfig.json", |body| {
        body.replace("../../tsconfig.base.json", "@fixture/base/tsconfig.json")
    })?;
    change(&package)?;
    root_run_ends_as_failed_without_store_use(
        &package,
        "packages/shared/tsconfig.json extends @fixture/base/tsconfig.json",
    )?;

    let above = ready("store-unnamed-above")?;
    let parent = above.root.parent().ok_or("no parent")?;
    fs::write(parent.join("tsconfig.json"), "{}")?;
    change(&above)?;
    root_run_ends_as_failed_without_store_use(&above, "")?;
    Ok(())
}

#[test]
fn bun_reads_no_user_level_bunfig_so_none_is_in_the_key() -> Fine {
    let repo = ready("store-user-bunfig")?;
    change(&repo)?;
    let home = scratch("store-user-bunfig-home")?;
    fs::write(
        home.join("fail.ts"),
        "throw new Error(\"user level file read\");\n",
    )?;
    fs::write(
        home.join(".bunfig.toml"),
        format!(
            "[test]\npreload = [\"{}\"]\n",
            hard_eng::git::shown(&home.join("fail.ts"))
        ),
    )?;
    let out = repo.told_with(
        "verify",
        &[
            ("HOME", &text(home.as_os_str().as_encoded_bytes())),
            (
                "XDG_CONFIG_HOME",
                &text(home.as_os_str().as_encoded_bytes()),
            ),
        ],
    )?;
    assert!(out.status.success(), "{}", say(&out));
    Ok(())
}

#[test]
fn the_decision_code_never_reads_the_store() {
    for source in [
        include_str!("../src/decide.rs"),
        include_str!("../src/decision.rs"),
        include_str!("../src/host.rs"),
        include_str!("../src/settled_review.rs"),
        include_str!("../src/review_run/stored.rs"),
    ] {
        assert!(!source.contains("store::") && !source.contains("Store::"));
    }
}

#[test]
fn the_store_path_has_no_part_that_starts_with_a_dot() -> Fine {
    let repo = ready("store-dotless")?;
    change(&repo)?;
    passed(&repo)?;
    for name in entries(&repo) {
        assert!(!name.starts_with('.'), "{name}");
        for file in fs::read_dir(repo.store().join(&name))? {
            let file = file?.file_name();
            assert!(!file.as_encoded_bytes().starts_with(b"."), "{file:?}");
        }
    }
    Ok(())
}

fn pin_misses(
    name: &str,
    jobs: &[&str],
    run: impl Fn(
        &hard_eng::verify::Options,
    ) -> Result<hard_eng::work::Summary, hard_eng::work::CheckError>,
) -> Fine {
    let repo = ready(name)?;
    change(&repo)?;
    let real = text(&hard_eng(&repo.root, &["tools", "path", "bun"])?.stdout);
    let old = "d61e75fbbac28d556deaa6fe7c7cbc23c18b873a6e957ec85376a49b1c709f8c";
    let current = hard_eng::tools::pin(
        &hard_eng::tools::embedded_lock()?,
        "bun",
        hard_eng::tools::platform().ok_or("unsupported platform")?,
    )?;
    let mut keys = std::collections::BTreeMap::new();
    for (hash, hit) in [
        (old, false),
        (old, true),
        (&current.content_sha256, false),
        (&current.content_sha256, true),
    ] {
        let path = PathBuf::from(real.trim());
        let pin = hash.to_owned();
        let options = hard_eng::verify::Options {
            root: repo.root.clone(),
            base: repo.base.clone(),
            records: repo.records.clone(),
            tools: hard_eng::verify::Tools {
                bun: hard_eng::work::Tool::pinned(
                    move || Ok(path.clone()),
                    move || Ok(pin.clone()),
                ),
                store: Some(repo.store()),
                is_turn_end: false,
            },
        };
        let result = run(&options)?;
        assert!(result.passed, "{result:?}");
        for job in jobs {
            let record = record_of(&repo, job)?;
            assert_eq!(
                matches!(record.evidence, Evidence::StoreHit { .. }),
                hit,
                "{job}"
            );
            if let Some(previous) = keys.insert(*job, record.inputs.clone()) {
                assert_eq!(previous == record.inputs, hit, "{job}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_new_bun_pin_misses_tests_and_coverage() -> Fine {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    pin_misses(
        "store-verify-pin",
        &["js-test", "changed-lines-covered"],
        |options| hard_eng::verify::run_as(options, Writer::DeveloperMachine {}, None),
    )
}

const CHECKED: &[&str] = &["js-lint", "js-format", "js-types"];
const BOOKED: &[&str] = &[
    "dead-code",
    "js-format",
    "js-lint",
    "js-types",
    "secrets",
    "risky-code",
];

fn check_store(repo: &Repo, hit: bool) -> Fine {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.told("check")?;
    assert!(out.status.success(), "{}", say(&out));
    for name in CHECKED {
        let record = record_of(repo, name)?;
        assert_eq!(record.result, Outcome::Success);
        if hit {
            let Evidence::StoreHit { path, key } = record.evidence else {
                return Err(format!("expected a hit for {name}").into());
            };
            assert_eq!(key, record.inputs);
            assert!(Path::new(&path).is_file());
        } else {
            assert!(
                matches!(record.evidence, Evidence::ToolReport { .. }),
                "{name}"
            );
        }
    }
    Ok(())
}

#[test]
fn passing_check_jobs_restore_the_report_in_a_second_worktree() -> Fine {
    let first = ready("store-check-copy")?;
    change(&first)?;
    check_store(&first, false)?;
    let second = second_worktree(&first, "store-check-copy-two")?;
    check_store(&second, true)?;
    for job in CHECKED {
        let Evidence::ToolReport { path } = record_of(&first, job)?.evidence else {
            return Err("missing first report".into());
        };
        let Evidence::StoreHit { path: other, .. } = record_of(&second, job)?.evidence else {
            return Err("missing restored report".into());
        };
        assert_ne!(path, other);
        assert_eq!(fs::read(path)?, fs::read(other)?);
    }
    Ok(())
}

#[test]
fn check_jobs_miss_after_a_change_to_the_base_settings_or_files() -> Fine {
    let repo = ready("store-check-inputs")?;
    change(&repo)?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    let file = repo.root.join(MONEY);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
    check_store(&repo, false)?;
    let dir = repo.root.join("packages/shared/src");
    fs::write(dir.join("added.ts"), "export const number = 2;\n")?;
    check_store(&repo, false)?;
    fs::rename(dir.join("added.ts"), dir.join("renamed.ts"))?;
    check_store(&repo, false)?;
    repo.append("tsconfig.base.json", "\n")?;
    check_store(&repo, false)?;
    fs::remove_file(dir.join("renamed.ts"))?;
    check_store(&repo, false)?;
    git(
        &repo.root,
        &["commit", "-qm", "moved base", "--allow-empty"],
    )?;
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let repo = Repo { base, ..repo };
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    Ok(())
}

#[test]
fn damaged_or_lost_check_reports_force_a_fresh_run() -> Fine {
    let repo = ready("store-check-damage")?;
    change(&repo)?;
    check_store(&repo, false)?;
    for lost in [false, true] {
        for job in CHECKED {
            let key = record_of(&repo, job)?.inputs;
            let evidence = repo.store().join(key).join("report");
            if lost {
                fs::remove_file(evidence)?;
            } else {
                fs::write(evidence, "broken")?;
            }
        }
        check_store(&repo, false)?;
        check_store(&repo, true)?;
    }
    Ok(())
}

#[test]
fn check_jobs_have_no_store_in_ci_or_without_an_install() -> Fine {
    let repo = ready("store-check-ci")?;
    change(&repo)?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    let prior = entries(&repo);
    let ci = || -> Fine {
        fs::remove_dir_all(&repo.records)?;
        let out = repo.told_with("check", &[("CI", "true")])?;
        assert!(out.status.success(), "{}", say(&out));
        for name in CHECKED {
            assert!(matches!(
                record_of(&repo, name)?.evidence,
                Evidence::ToolReport { .. }
            ));
        }
        assert_eq!(entries(&repo), prior);
        Ok(())
    };
    ci()?;
    repo.append("tsconfig.base.json", "\n")?;
    ci()?;
    fs::remove_dir_all(repo.root.join("node_modules"))?;
    fs::remove_dir_all(&repo.records)?;
    repo.told("check")?;
    for name in CHECKED {
        assert!(matches!(
            record_of(&repo, name)?.evidence,
            Evidence::ToolReport { .. }
        ));
    }
    assert_eq!(entries(&repo), prior);
    Ok(())
}

#[test]
fn a_failing_lint_job_is_answered_again_from_the_store() -> Fine {
    let repo = ready("store-lint-failure")?;
    repo.append(LIST, "\nexport var counter = 1;\n")?;
    for is_kept in [false, true] {
        let out = repo.told("check")?;
        assert!(!out.status.success());
        assert!(say(&out).contains("eslint(no-var)"));
        assert_kept_failure(&repo, "js-lint", is_kept)?;
    }
    Ok(())
}

#[test]
fn an_ignored_setting_and_an_install_link_are_check_inputs() -> Fine {
    let repo = ready("store-check-ignored")?;
    repo.append(".gitignore", "\nlocal.json\n")?;
    let path = "packages/shared/src/jsconfig.json";
    write(&repo.root, path, r#"{"extends":"../../../local.json"}"#)?;
    write(&repo.root, "local.json", "{}")?;
    change(&repo)?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    write(&repo.root, "local.json", "{ }")?;
    check_store(&repo, false)?;
    let link = repo.root.join("node_modules/@types/bun");
    let target = fs::read_link(&link)?;
    fs::remove_file(&link)?;
    std::os::unix::fs::symlink(Path::new(".").join(target), &link)?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    write(&repo.root, path, r#"{"extends":"/outside.json"}"#)?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    Ok(())
}

#[test]
fn a_check_input_edited_during_the_run_voids_the_snapshot() -> Fine {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let repo = ready("store-check-moved")?;
    repo.append(".gitignore", "\nlocal.json\n")?;
    write(
        &repo.root,
        "packages/shared/src/jsconfig.json",
        r#"{"extends":"../../../local.json"}"#,
    )?;
    write(&repo.root, "local.json", "{}")?;
    change(&repo)?;
    let real = text(&hard_eng(&repo.root, &["tools", "path", "bun"])?.stdout);
    let stub = scratch("store-check-editor")?.join("bun");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\nif [ \"$2\" = lint ]; then echo ' ' >> local.json; fi\nexec {} \"$@\"\n",
            real.trim()
        ),
    )?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let options = hard_eng::check::Options {
        root: repo.root.clone(),
        records: repo.records.clone(),
        base: repo.base.clone(),
        tools: hard_eng::check::Tools {
            bun: stub.into(),
            store: Some(repo.store()),
            is_turn_end: false,
        },
    };
    let summary = hard_eng::check::run(&options)?;
    assert!(
        !summary.passed && summary.lines.join(" ").contains("changed during the run"),
        "{summary:?}"
    );
    assert!(repo.records(CHECKED)?.is_empty());
    assert!(entries(&repo).is_empty());
    Ok(())
}

#[test]
fn a_new_bun_pin_misses_stored_checks() -> Fine {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    pin_misses("store-check-pin", CHECKED, |options| {
        hard_eng::check::run_as(options, Writer::DeveloperMachine {}, None)
    })
}

#[test]
fn a_failing_format_job_is_answered_again_from_the_store_and_write_mode_still_fixes_it() -> Fine {
    let repo = ready("store-format-failure")?;
    repo.append(LIST, "\nexport const  counter=1\n")?;
    for is_kept in [false, true] {
        let out = repo.told("check")?;
        assert!(!out.status.success());
        assert!(say(&out).contains("list.ts format"));
        assert_kept_failure(&repo, "js-format", is_kept)?;
    }
    let out = ws::hard_eng(&repo.root, &["format", "--base", &repo.base])?;
    assert!(out.status.success(), "{}", say(&out));
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    Ok(())
}

#[test]
fn an_installed_file_in_the_compiler_list_is_a_check_input() -> Fine {
    let repo = ready("store-types-installed")?;
    change(&repo)?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    repo.append("node_modules/@types/bun/index.d.ts", "\n")?;
    let out = repo.told("check")?;
    assert!(out.status.success(), "{}", say(&out));
    assert!(matches!(
        record_of(&repo, "js-types")?.evidence,
        Evidence::ToolReport { .. }
    ));
    check_store(&repo, true)?;
    Ok(())
}

#[test]
fn an_ignored_base_can_move_an_equal_paths_mapping_to_a_different_folder() -> Fine {
    let repo = ready("store-types-mapping")?;
    repo.append(".gitignore", "\nsettings/\n")?;
    let config = "packages/shared/tsconfig.json";
    repo.edit(config, |s| {
        s.replace("../../tsconfig.base.json", "../../settings/base.json")
    })?;
    let mapping = r#"{"extends":"../../tsconfig.base.json","compilerOptions":{"paths":{"value":["./value.ts"]}}}"#;
    for (dir, value) in [("one", "1"), ("two", "'bad'")] {
        write(&repo.root, &format!("settings/{dir}/config.json"), mapping)?;
        write(
            &repo.root,
            &format!("settings/{dir}/value.ts"),
            &format!("export const value = {value};\n"),
        )?;
    }
    write(
        &repo.root,
        "settings/base.json",
        r#"{"extends":"./one/config.json"}"#,
    )?;
    write(
        &repo.root,
        "packages/shared/src/mapped.ts",
        "import { value } from \"value\";\nexport const checked: number = value;\n",
    )?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    let prior = record_of(&repo, "js-types")?.inputs;
    write(
        &repo.root,
        "settings/base.json",
        r#"{"extends":"./two/config.json"}"#,
    )?;
    for is_kept in [false, true] {
        let out = repo.told("check")?;
        assert!(
            !out.status.success() && say(&out).contains("TS2322"),
            "{}",
            say(&out)
        );
        let record = record_of(&repo, "js-types")?;
        assert_ne!(record.inputs, prior);
        assert_kept_failure(&repo, "js-types", is_kept)?;
    }
    Ok(())
}

#[test]
fn a_new_ignored_file_can_change_import_resolution() -> Fine {
    let repo = ready("store-types-resolve")?;
    repo.append(".gitignore", "\nresolver/\n")?;
    write(
        &repo.root,
        "packages/shared/src/resolver/value/index.ts",
        "export const n = 1;\n",
    )?;
    repo.append(
        MONEY,
        "\nimport { n } from \"./resolver/value\";\nexport const checked: number = n;\n",
    )?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    write(
        &repo.root,
        "packages/shared/src/resolver/value.ts",
        "export const n = 'bad';\n",
    )?;
    let out = repo.told("check")?;
    assert!(
        !out.status.success() && say(&out).contains("TS2322"),
        "{}",
        say(&out)
    );
    assert_eq!(record_of(&repo, "js-types")?.result, Outcome::Failure);
    Ok(())
}

#[test]
fn a_compiled_file_outside_the_project_keeps_types_unstored() -> Fine {
    let repo = ready("store-types-outside")?;
    let outside = repo.root.parent().ok_or("no parent")?.join("outside.ts");
    fs::write(&outside, "export const outside = 1;\n")?;
    repo.append(MONEY,"\nimport { outside } from \"../../../../outside\";\nexport const checked: number = outside;\n")?;
    for _ in 0..2 {
        let out = repo.told("check")?;
        let step = "outside.ts is outside the project or in .git, but the type job reads it. Move the file into the project. (js-types)";
        assert!(
            !out.status.success() && say(&out).contains(step),
            "{}",
            say(&out)
        );
        let record = record_of(&repo, "js-types")?;
        assert_eq!(record.result, Outcome::Failure);
        assert!(!repo.store().join(record.inputs).exists());
    }
    Ok(())
}

#[test]
fn a_warm_check_starts_no_bun_process_and_preserves_the_switch_off_scan() -> Fine {
    let repo = ready("store-check-warm")?;
    change(&repo)?;
    check_store(&repo, false)?;
    fs::remove_dir_all(repo.xdg.join("hard-eng/tools"))?;
    check_store(&repo, true)?;
    assert!(matches!(
        record_of(&repo, "switch-offs-added")?.evidence,
        Evidence::ToolReport { .. }
    ));
    Ok(())
}

#[test]
fn check_jobs_see_raw_bytes_and_modes_that_git_normalizes() -> Fine {
    let repo = ready("store-check-raw")?;
    write(&repo.root, ".gitattributes", "*.ts text\n")?;
    git(&repo.root, &["config", "core.fileMode", "false"])?;
    change(&repo)?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    let hasher = hard_eng::git::TreeHasher::new(&repo.root);
    let tree = hasher.hash()?;
    let file = repo.root.join(MONEY);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
    assert_eq!(hasher.hash()?, tree);
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    repo.edit(MONEY, |body| body.replace('\n', "\r\n"))?;
    assert_eq!(hasher.hash()?, tree);
    let out = repo.told("check")?;
    for name in CHECKED {
        assert!(
            matches!(
                record_of(&repo, name)?.evidence,
                Evidence::ToolReport { .. }
            ),
            "{name}: {}",
            say(&out)
        );
    }
    let warm = repo.records(CHECKED)?;
    fs::rename(repo.store(), repo.xdg.join("aside"))?;
    let cold = repo.told("check")?;
    assert_eq!(out.status.code(), cold.status.code());
    for (name, record) in warm {
        assert_eq!(record.result, record_of(&repo, &name)?.result);
    }
    Ok(())
}

#[test]
fn check_jobs_follow_extensionless_inheritance() -> Fine {
    let repo = ready("store-check-implicit")?;
    repo.append(".gitignore", "\n/local\n")?;
    write(
        &repo.root,
        "packages/shared/src/jsconfig.json",
        r#"{"extends":"../../../local"}"#,
    )?;
    write(&repo.root, "local.json", "{}")?;
    change(&repo)?;
    for (file, content) in [("local", "{}"), ("local", "{ }"), ("local.json", "{ }")] {
        write(&repo.root, file, content)?;
        check_store(&repo, false)?;
        check_store(&repo, true)?;
    }
    fs::remove_file(repo.root.join("local"))?;
    check_store(&repo, false)?;
    check_store(&repo, true)
}

#[test]
fn check_jobs_share_a_key_only_with_the_same_program_build() -> Fine {
    let repo = ready("store-check-build")?;
    change(&repo)?;
    check_store(&repo, false)?;
    let variant = std::env::var_os("HARD_ENG_RULE_VARIANT");
    let binary = variant
        .clone()
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_hard-eng").into());
    for hit in [variant.is_none(), true] {
        let out = Command::new(&binary)
            .args([
                "check",
                "--base",
                &repo.base,
                "--records",
                hard_eng::git::path_text(&repo.records)?,
            ])
            .env_remove("CI")
            .env_remove("GITHUB_ACTIONS")
            .env("XDG_DATA_HOME", &repo.xdg)
            .current_dir(&repo.root)
            .output()?;
        assert!(out.status.success(), "{}", say(&out));
        for name in CHECKED {
            assert_eq!(
                matches!(record_of(&repo, name)?.evidence, Evidence::StoreHit { .. }),
                hit,
                "{name}"
            );
        }
    }
    Ok(())
}

#[test]
fn type_check_names_empty_folders_and_nested_installs() -> Fine {
    let repo = ready("store-check-nested")?;
    change(&repo)?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    let local = repo.root.join("packages/shared/src/node_modules/local");
    let value = local.join("index.d.ts");
    let tree = hard_eng::git::TreeHasher::new(&repo.root);
    let before = tree.hash()?;
    for step in 0..4 {
        match step {
            0 => fs::create_dir_all(&local)?,
            1 => fs::write(&value, "export declare const n: 1;\n")?,
            2 => fs::write(&value, "export declare const n: 2;\n")?,
            _ => fs::remove_dir_all(&local)?,
        }
        assert_eq!(before, tree.hash()?);
        let out = repo.told("check")?;
        assert!(out.status.success(), "{}", say(&out));
        assert!(matches!(
            record_of(&repo, "js-types")?.evidence,
            Evidence::ToolReport { .. }
        ));
        check_store(&repo, true)?;
    }
    Ok(())
}

#[test]
fn a_type_check_reads_the_files_of_a_nested_repository() -> Fine {
    let repo = ready("store-check-sub")?;
    let nested = repo.root.join("nested");
    fs::create_dir(&nested)?;
    git(&nested, &["init", "-q"])?;
    fs::write(nested.join("data"), "one")?;
    git(&nested, &["add", "data"])?;
    git(&nested, &["commit", "-qm", "data"])?;
    git(&repo.root, &["add", "nested"])?;
    change(&repo)?;
    for (body, runs) in [("one", true), ("one", false), ("two", true)] {
        fs::write(nested.join("data"), body)?;
        let out = repo.told("check")?;
        assert!(out.status.success(), "{}", say(&out));
        let evidence = record_of(&repo, "js-types")?.evidence;
        assert_eq!(matches!(evidence, Evidence::ToolReport { .. }), runs);
    }
    Ok(())
}

#[test]
fn a_clean_filter_cannot_hide_a_new_lint_finding() -> Fine {
    let repo = ready("store-check-clean")?;
    git(
        &repo.root,
        &["config", "filter.constant.clean", "printf constant"],
    )?;
    write(&repo.root, ".gitattributes", "*.ts filter=constant\n")?;
    change(&repo)?;
    check_store(&repo, false)?;
    check_store(&repo, true)?;
    let tree = hard_eng::git::TreeHasher::new(&repo.root);
    let before = tree.hash()?;
    repo.append(MONEY, "\nexport var fail = 1;\n")?;
    assert_eq!(before, tree.hash()?);
    let out = repo.told("check")?;
    assert!(
        !out.status.success() && say(&out).contains("eslint(no-var)"),
        "{}",
        say(&out)
    );
    for name in CHECKED {
        assert!(matches!(
            record_of(&repo, name)?.evidence,
            Evidence::ToolReport { .. }
        ));
    }
    Ok(())
}

const COVER: &str = "changed-lines-covered";
const EVIDENCE: &str = "changed-lines-covered.evidence.json";
const TYPES: &str = "packages/shared/src/types.ts";

fn covered_hit(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let record = record_of(repo, COVER)?;
    let Evidence::StoreHit { key, .. } = record.evidence else {
        return Err("expected a coverage hit".into());
    };
    assert_eq!(record.inputs, key);
    assert_eq!(record.result, Outcome::Success);
    Ok(key)
}

fn warm_coverage(name: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    change(&repo)?;
    write(&repo.root, TYPES, "export type Id = number;\n")?;
    passed(&repo)?;
    let cold = record_of(&repo, COVER)?;
    assert!(matches!(cold.evidence, Evidence::ToolReport { .. }));
    let output = fs::read(records_dir(&repo)?.join(EVIDENCE))?;
    fs::remove_dir_all(&repo.records)?;
    passed(&repo)?;
    assert_eq!(covered_hit(&repo)?, cold.inputs);
    assert_eq!(fs::read(records_dir(&repo)?.join(EVIDENCE))?, output);
    Ok(repo)
}

fn coverage_miss(repo: &Repo, before: &str) -> Fine {
    fs::remove_dir_all(&repo.records)?;
    passed(repo)?;
    let after = record_of(repo, COVER)?;
    assert!(matches!(after.evidence, Evidence::ToolReport { .. }));
    assert_ne!(after.inputs, before);
    passed(repo)?;
    assert_eq!(covered_hit(repo)?, after.inputs);
    Ok(())
}

#[test]
fn coverage_misses_on_a_changed_line_in_a_covered_file() -> Fine {
    let repo = warm_coverage("cover-edit")?;
    repo.edit(MONEY, |body| body.replace("touched = 1", "touched = 2"))?;
    coverage_miss(&repo, &covered_hit(&repo)?)
}

#[test]
fn coverage_reruns_after_a_line_becomes_uncovered_and_never_saves_the_failure() -> Fine {
    let repo = warm_coverage("cover-failure")?;
    repo.append(LIST, "\nexport function uncalled() {\n  return 7;\n}\n")?;
    fs::remove_dir_all(&repo.records)?;
    for _ in 0..2 {
        let said = failed(&repo)?;
        assert!(said.contains("no test reaches this line"), "{said}");
        let record = record_of(&repo, COVER)?;
        assert_eq!(record.result, Outcome::Failure);
        assert!(matches!(record.evidence, Evidence::ToolReport { .. }));
        assert!(!repo.store().join(record.inputs).exists());
    }
    Ok(())
}

#[test]
fn coverage_misses_on_a_new_source() -> Fine {
    let repo = warm_coverage("cover-new")?;
    write(
        &repo.root,
        "packages/shared/src/new.ts",
        "export type T = number;\n",
    )?;
    coverage_miss(&repo, &covered_hit(&repo)?)
}

#[test]
fn coverage_misses_on_a_deleted_source() -> Fine {
    let repo = warm_coverage("cover-delete")?;
    fs::remove_file(repo.root.join(TYPES))?;
    coverage_miss(&repo, &covered_hit(&repo)?)
}

#[test]
fn coverage_misses_on_a_renamed_source() -> Fine {
    let repo = warm_coverage("cover-rename")?;
    fs::rename(
        repo.root.join(TYPES),
        repo.root.join("packages/shared/src/renamed.ts"),
    )?;
    coverage_miss(&repo, &covered_hit(&repo)?)
}

#[test]
fn coverage_misses_on_a_moved_base() -> Fine {
    let repo = warm_coverage("cover-base")?;
    let old = covered_hit(&repo)?;
    let moved = commit(repo, &[TYPES], "advance")?;
    coverage_miss(&moved, &old)?;
    assert!(moved.store().join(old).is_dir());
    Ok(())
}

#[test]
fn coverage_misses_on_an_executable_bit() -> Fine {
    let repo = warm_coverage("cover-mode")?;
    fs::set_permissions(repo.root.join(TYPES), fs::Permissions::from_mode(0o755))?;
    coverage_miss(&repo, &covered_hit(&repo)?)
}

#[test]
fn coverage_misses_on_a_changed_link() -> Fine {
    let repo = warm_coverage("cover-link")?;
    let alias = repo.root.join("packages/shared/src/alias.txt");
    std::os::unix::fs::symlink("money.ts", &alias)?;
    coverage_miss(&repo, &covered_hit(&repo)?)?;
    fs::remove_file(&alias)?;
    std::os::unix::fs::symlink("list.ts", &alias)?;
    coverage_miss(&repo, &covered_hit(&repo)?)
}

#[test]
fn coverage_misses_on_a_changed_setting() -> Fine {
    let repo = warm_coverage("cover-config")?;
    repo.append("packages/shared/tsconfig.json", "\n")?;
    coverage_miss(&repo, &covered_hit(&repo)?)
}

#[test]
fn a_complete_lcov_record_cannot_hide_a_missing_changed_source() -> Fine {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let repo = ready("cover-between-records")?;
    change(&repo)?;
    let stub = scratch("cover-cut-stub")?.join("bun");
    let real = text(&hard_eng(&repo.root, &["tools", "path", "bun"])?.stdout);
    fs::write(
        &stub,
        format!(
            r#"#!/bin/sh
set -eu
'{}' "$@"
for arg in "$@"; do
    case "$arg" in
        --coverage-dir=*) printf 'SF:packages/shared/src/list.ts\nDA:1,1\nend_of_record\n' > "${{arg#--coverage-dir=}}/lcov.info" ;;
    esac
done
"#,
            real.trim()
        ),
    )?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let options = hard_eng::verify::Options {
        root: repo.root.clone(),
        base: repo.base.clone(),
        records: repo.records.clone(),
        tools: hard_eng::verify::Tools {
            bun: stub.into(),
            store: Some(repo.store()),
            is_turn_end: false,
        },
    };
    let run = hard_eng::verify::run_as(&options, Writer::DeveloperMachine {}, None)?;
    let output = run.lines.join("\n");
    assert!(
        !run.passed && output.contains("no test loads this file"),
        "{output}"
    );
    assert!(entries(&repo).is_empty(), "{output}");
    Ok(())
}

#[test]
fn coverage_misses_on_a_changed_report_with_equal_test_results() -> Fine {
    let repo = warm_coverage("cover-report")?;
    let key = covered_hit(&repo)?;
    let entry = repo.store().join(record_of(&repo, "js-test")?.inputs);
    let lcov = entry.join("start-0.lcov.info");
    let file = entry.join("manifest.json");
    let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&file)?)?;
    let bytes = fs::read_to_string(&lcov)?
        .replace(MONEY, "other.ts")
        .into_bytes();
    fs::write(lcov, &bytes)?;
    manifest["starts"][0]["lcov"] = hard_eng::tools::sha256_hex(&bytes).into();
    fs::write(file, serde_json::to_vec(&manifest)?)?;
    let said = failed(&repo)?;
    assert!(note(&said).starts_with("hit"), "{said}");
    assert!(said.contains("no test loads this file"), "{said}");
    assert_eq!(record_of(&repo, "js-test")?.result, Outcome::Success);
    let after = record_of(&repo, COVER)?;
    assert_ne!(after.inputs, key);
    assert!(matches!(after.evidence, Evidence::ToolReport { .. }));
    Ok(())
}

#[test]
fn lost_or_damaged_coverage_evidence_forces_another_run() -> Fine {
    let repo = warm_coverage("cover-output")?;
    let key = covered_hit(&repo)?;
    let path = repo.store().join(&key).join(EVIDENCE);
    let expected = fs::read(&path)?;
    for damage in [false, true] {
        if damage {
            fs::write(&path, br#"{"changed_lines":0,"findings":[]}"#)?;
        } else {
            fs::remove_file(&path)?;
        }
        passed(&repo)?;
        assert!(matches!(
            record_of(&repo, COVER)?.evidence,
            Evidence::ToolReport { .. }
        ));
        assert_eq!(fs::read(&path)?, expected);
        passed(&repo)?;
        assert_eq!(covered_hit(&repo)?, key);
    }
    Ok(())
}

#[test]
fn a_probe_editing_an_ignored_input_voids_both_records_even_when_tests_hit() -> Fine {
    if isolated::ran_in_child()? {
        return Ok(());
    }
    let repo = ready("cover-mid-edit")?;
    repo.append(".gitignore", &format!("{IGNORED}\n"))?;
    change(&repo)?;
    write(&repo.root, TYPES, "export type Id = number;\n")?;
    let dir = scratch("cover-mid-edit-stub")?;
    let stub = dir.join("bun");
    let real = text(&hard_eng(&repo.root, &["tools", "path", "bun"])?.stdout);
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\nif [ \"$1\" = build ] && [ -f '{}/trigger' ]; then echo edit > {IGNORED}; fi\nexec '{}' \"$@\"\n",
            hard_eng::git::shown(&dir),
            real.trim()
        ),
    )?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let options = hard_eng::verify::Options {
        root: repo.root.clone(),
        base: repo.base.clone(),
        records: repo.records.clone(),
        tools: hard_eng::verify::Tools {
            bun: stub.into(),
            store: Some(repo.store()),
            is_turn_end: false,
        },
    };
    let run = || hard_eng::verify::run_as(&options, Writer::DeveloperMachine {}, None);
    assert!(run()?.passed);
    fs::remove_dir_all(repo.store().join(record_of(&repo, COVER)?.inputs))?;
    fs::remove_dir_all(&repo.records)?;
    fs::write(dir.join("trigger"), "")?;
    let edited = run()?;
    assert!(
        !edited.passed && edited.lines.join("\n").contains("changed during the run"),
        "{edited:?}"
    );
    assert!(repo.records(&["js-test", COVER, "test-rules"])?.is_empty());
    assert_eq!(entries(&repo).len(), 2);
    Ok(())
}

#[test]
fn a_warm_coverage_run_starts_only_the_git_commands_of_preparation_and_snapshot_checks() -> Fine {
    let repo = ready("cover-git-count")?;
    repo.append("packages/shared/src/money.test.ts", "\n")?;
    change(&repo)?;
    write(&repo.root, TYPES, "export type Id = number;\n")?;
    let dir = scratch("cover-git-wrapper")?;
    let stub = dir.join("git");
    let log = dir.join("calls");
    let git = Command::new("sh").args(["-c", "command -v git"]).output()?;
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
            hard_eng::git::shown(&log),
            text(&git.stdout).trim()
        ),
    )?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let path = format!("{}:{}", hard_eng::git::shown(&dir), std::env::var("PATH")?);
    let run = || repo.told_with("verify", &[("PATH", &path)]);
    let cold = run()?;
    assert!(cold.status.success(), "{}", say(&cold));
    let commands = fs::read_to_string(&log)?;
    assert_eq!(
        commands
            .lines()
            .filter(|call| call.contains("cat-file"))
            .count(),
        3,
        "{commands}"
    );
    fs::write(&log, "")?;
    fs::remove_dir_all(repo.xdg.join("hard-eng/tools"))?;
    let warm = run()?;
    assert!(warm.status.success(), "{}", say(&warm));
    covered_hit(&repo)?;
    let calls = fs::read_to_string(log)?;
    // One against the base, and one for what is only staged.
    assert_eq!(
        calls.lines().filter(|l| l.contains(" diff ")).count(),
        2,
        "{calls}"
    );
    assert_eq!(
        calls
            .lines()
            .filter(|l| l.contains(" -o --exclude-standard "))
            .count(),
        1,
        "{calls}"
    );
    assert_eq!(
        calls.lines().filter(|l| l.contains("cat-file")).count(),
        1,
        "{calls}"
    );
    assert_eq!(
        calls.lines().filter(|l| l.contains(" write-tree")).count(),
        1
    );
    assert_eq!(
        commands
            .lines()
            .filter(|l| l.contains(" write-tree"))
            .count(),
        2
    );
    assert_eq!(calls.lines().count() + 6, commands.lines().count());
    Ok(())
}

/// Checks a project with three changed files, then checks it again. In the second check a stand-in for Git
/// writes each start to a file and runs `also` before it.
fn check_again(name: &str, also: &str) -> Result<(Output, Vec<String>), Box<dyn Error>> {
    let repo = ready(name)?;
    for file in [MONEY, LIST, "packages/shared/src/clock.ts"] {
        repo.append(file, "\nexport const touched = 1;\n")?;
    }
    let dir = scratch(&format!("{name}-git"))?;
    let (stub, log) = (dir.join("git"), dir.join("calls"));
    let again = dir.join("again");
    let git = Command::new("sh").args(["-c", "command -v git"]).output()?;
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nif [ -e '{}' ]; then {also}; fi\nexec '{}' \"$@\"\n",
            hard_eng::git::shown(&log),
            hard_eng::git::shown(&again),
            text(&git.stdout).trim()
        ),
    )?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    let path = format!("{}:{}", hard_eng::git::shown(&dir), std::env::var("PATH")?);
    let run = || repo.told_with("check", &[("PATH", &path)]);
    let first = run()?;
    assert!(first.status.success(), "{}", say(&first));
    fs::remove_file(&log)?;
    fs::write(again, "")?;
    let out = run()?;
    let calls = fs::read_to_string(log)?
        .lines()
        .map(str::to_owned)
        .collect();
    Ok((out, calls))
}

fn count(calls: &[String], command: &str) -> usize {
    calls.iter().filter(|call| call.contains(command)).count()
}

#[test]
fn a_repeated_check_starts_git_sixteen_times() -> Fine {
    let (out, calls) = check_again("again-all", ":")?;
    assert!(out.status.success(), "{}", say(&out));
    // One of them reads the messages of the new commits.
    assert_eq!(calls.len(), 16, "{calls:#?}");
    assert_eq!(count(&calls, " write-tree"), 2, "{calls:#?}");
    assert_eq!(count(&calls, " show "), 0, "{calls:#?}");
    assert_eq!(count(&calls, " cat-file "), 2, "{calls:#?}");
    Ok(())
}

#[test]
fn a_file_that_changes_while_stored_results_are_read_voids_the_check() -> Fine {
    let late = "case \"$*\" in *write-tree*) printf '\\nexport const late = 1;\\n' >> packages/app-one/src/index.ts ;; esac";
    let (out, calls) = check_again("again-late", late)?;
    let said = say(&out);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("a file changed during the run"), "{said}");
    assert!(count(&calls, " write-tree") >= 2, "{calls:#?}");
    Ok(())
}

#[test]
fn a_file_that_changes_after_the_last_stored_result_voids_the_check() -> Fine {
    let late = "case \"$*\" in *write-tree*) : > .git/first ;; *'add -A'*) if [ -e .git/first ]; then printf '\\nexport const late = 1;\\n' >> packages/app-one/src/index.ts; fi ;; esac";
    let (out, calls) = check_again("again-last", late)?;
    let said = say(&out);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("a file changed during the run"), "{said}");
    assert_eq!(
        calls.len(),
        17,
        "one of them names the file, and a tool ran beside them: {calls:#?}"
    );
    Ok(())
}

#[test]
fn an_ignored_inherited_setting_changes_both_test_and_coverage_keys() -> Fine {
    inherited_probe_setting("tsconfig.json")
}

#[test]
fn a_nested_jsconfig_can_also_extend_an_ignored_file() -> Fine {
    inherited_probe_setting("jsconfig.json")
}

fn inherited_probe_setting(file: &str) -> Fine {
    let repo = ready(&format!("cover-nested-{file}"))?;
    repo.append(".gitignore", "generated/\n")?;
    write(&repo.root, "generated/probe.json", "{}\n")?;
    write(
        &repo.root,
        &format!("packages/shared/src/{file}"),
        "{\"extends\":\"../../../generated/probe.json\"}\n",
    )?;
    write(&repo.root, TYPES, "export type Id = number;\n")?;
    change(&repo)?;
    passed(&repo)?;
    passed(&repo)?;
    let before = covered_hit(&repo)?;
    let tests = record_of(&repo, "js-test")?.inputs;
    write(
        &repo.root,
        "generated/probe.json",
        "{\"compilerOptions\":{\"target\":\"es2022\"}}\n",
    )?;
    coverage_miss(&repo, &before)?;
    assert_ne!(record_of(&repo, "js-test")?.inputs, tests);
    Ok(())
}

#[test]
fn an_extensionless_probe_setting_is_not_assumed_to_mean_the_json_file() -> Fine {
    let repo = ready("cover-ambiguous-setting")?;
    repo.append(".gitignore", "generated/\n")?;
    write(&repo.root, "generated/config", "{}\n")?;
    write(&repo.root, "generated/config.json", "{}\n")?;
    write(
        &repo.root,
        "packages/shared/src/tsconfig.json",
        "{\"extends\":\"../../../generated/config\"}\n",
    )?;
    write(&repo.root, TYPES, "export type Id = number;\n")?;
    change(&repo)?;
    passed(&repo)?;
    write(&repo.root, "generated/config", "{\"compilerOptions\":{}}\n")?;
    passed(&repo)?;
    assert!(matches!(
        record_of(&repo, "js-test")?.evidence,
        Evidence::ToolReport { .. }
    ));
    assert!(matches!(
        record_of(&repo, COVER)?.evidence,
        Evidence::ToolReport { .. }
    ));
    Ok(())
}

#[test]
fn a_probe_setting_that_cannot_be_named_keeps_coverage_out_of_the_store() -> Fine {
    let repo = ready("cover-unknown-setting")?;
    change(&repo)?;
    write(
        &repo.root,
        "packages/shared/src/tsconfig.json",
        "{\"extends\":\"@unknown/base\"}\n",
    )?;
    for _ in 0..2 {
        passed(&repo)?;
        assert!(matches!(
            record_of(&repo, COVER)?.evidence,
            Evidence::ToolReport { .. }
        ));
        assert_eq!(entries(&repo), Vec::<String>::new());
    }
    Ok(())
}

const BOOKING_OFF: &str = "memory booking is off on this platform";

/// Whether a job started with nothing measured. The memory of the machine decides if a test run gets one worker or the guess of 3.25 GiB for each of more.
fn is_first(line: &str) -> bool {
    line.contains(" 1 worker(s), shared 0, per worker 0,")
        || line.contains("starts, js-test ")
            && !line.contains(" 1 worker(s)")
            && line.contains(" shared 0, per worker 3407872,")
}

#[test]
fn a_different_test_unit_starts_as_unknown_even_with_warm_costs() -> Fine {
    let repo = ready("booking-units")?;
    let first = "packages/app-one/src/invoice.ts";
    let old = fs::read(repo.root.join(first))?;
    repo.append(first, "\nexport const changed = 1;\n")?;
    passed(&repo)?;
    fs::write(repo.root.join(first), old)?;
    repo.append(
        "packages/app-two/src/words.ts",
        "\nexport const changed = 2;\n",
    )?;
    let result = repo.told("verify")?;
    assert!(result.status.success(), "{}", say(&result));
    let output = text(&result.stderr);
    if cfg!(target_os = "macos") {
        assert!(output.lines().any(|line| line == BOOKING_OFF), "{output}");
    } else {
        let line = output
            .lines()
            .find(|s| s.contains("starts, js-test "))
            .ok_or("no booking")?;
        assert!(is_first(line), "{line}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn lint_and_format_keep_their_own_peaks_across_changed_file_lists() -> Fine {
    let repo = ready("booking-lint-format")?;
    let table = repo.xdg.join("hard-eng/bookings/table.json");
    change(&repo)?;
    let first = repo.told("check")?;
    assert!(first.status.success(), "{}", say(&first));
    let prior: serde_json::Value = serde_json::from_slice(&fs::read(&table)?)?;
    repo.append(LIST, "\nexport const changed = 2;\n")?;
    let second = repo.told("check")?;
    assert!(second.status.success(), "{}", say(&second));
    let after: serde_json::Value = serde_json::from_slice(&fs::read(&table)?)?;
    let log = text(&second.stderr);
    for job in ["js-format", "js-lint"] {
        let suffix = format!("/{job}");
        let (unit, cost) = prior["costs"]
            .as_object()
            .ok_or("no job costs")?
            .iter()
            .find(|(key, _)| key.ends_with(&suffix))
            .ok_or("missing booking")?;
        let shared = cost["shared"].as_u64().ok_or("controller")?;
        let worker = cost["worker"].as_u64().ok_or("worker")?;
        assert!(shared + worker > 0);
        assert!(
            log.lines().any(|line| {
                line.contains(&format!("starts, {job} "))
                    && line.contains(&format!("shared {shared}, per worker {worker},"))
            }),
            "{log}"
        );
        let next = &after["costs"][unit];
        assert!(next["shared"].as_u64().ok_or("controller")? >= shared);
        assert!(next["worker"].as_u64().ok_or("worker")? >= worker);
    }
    Ok(())
}

#[test]
fn only_executed_jobs_book_and_ci_still_books_without_reusing_reports() -> Fine {
    let repo = ready("booking-store")?;
    change(&repo)?;
    let path = repo.xdg.join("hard-eng/bookings/table.json");
    for (cmd, names) in [
        ("verify", &["js-test", "changed-lines-covered"][..]),
        ("check", BOOKED),
    ] {
        let first = repo.told(cmd)?;
        assert!(first.status.success(), "{}", say(&first));
        let cold = text(&first.stderr);
        if cfg!(target_os = "macos") {
            assert!(cold.lines().any(|line| line == BOOKING_OFF), "{cold}");
            assert!(!path.try_exists()?);
        } else {
            for job in names {
                assert!(
                    cold.contains(&format!("memory booking: starts, {job} ")),
                    "{cold}"
                );
            }
            let firsts = cold.lines().filter(|line| is_first(line)).count();
            assert_eq!(firsts, names.len(), "{cold}");
            let saved = fs::read(&path)?;
            let value: serde_json::Value = serde_json::from_slice(&saved)?;
            assert_eq!(value["leases"], serde_json::json!({}));
            fs::write(&path, "broken")?;
        }
        let warm = repo.told(cmd)?;
        assert!(warm.status.success(), "{}", say(&warm));
        assert!(!say(&warm).contains("memory booking:"), "{}", say(&warm));
        if cfg!(target_os = "macos") {
            assert!(!say(&warm).contains(BOOKING_OFF), "{}", say(&warm));
            assert!(!path.try_exists()?);
        } else {
            assert_eq!(fs::read(&path)?, b"broken");
        }
        let ci = repo.told_with(cmd, &[("CI", "true")])?;
        assert!(ci.status.success(), "{}", say(&ci));
        if cfg!(target_os = "macos") {
            let log = text(&ci.stderr);
            assert!(log.lines().any(|line| line == BOOKING_OFF), "{log}");
            assert!(!path.try_exists()?);
        } else {
            assert!(say(&ci).contains("repaired the damaged table"));
            for job in names {
                assert!(say(&ci).contains(&format!("memory booking: starts, {job} ")));
            }
        }
    }
    Ok(())
}

#[test]
fn a_damaged_stat_file_never_hides_an_edit() -> Fine {
    let repo = ready("damaged-stat")?;
    let path = "node_modules/extra/index.js";
    assert!(!repo.root.join(path).try_exists()?);
    write(&repo.root, path, "export const value = 1;")?;
    value_test(&repo, "../../../node_modules/extra/index.js")?;
    std::thread::sleep(std::time::Duration::from_millis(2100));
    assert!(passed(&repo)?.contains("miss, stored"));
    assert!(passed(&repo)?.contains("result store: hit"));
    // The readings of the tools lie beside it, by the name of their folder and `.pin`.
    let kept = repo.xdg.join("hard-eng/install-stat");
    for entry in fs::read_dir(&kept)? {
        let path = entry?.path();
        if path.extension().is_some_and(|kind| kind == "pin") {
            fs::remove_file(path)?;
        }
    }
    let file = ws::single_entry(&kept)?.ok_or("stat cache")?;
    fs::write(&file, "damaged")?;
    assert!(passed(&repo)?.contains("result store: hit"));
    assert!(fs::metadata(&file)?.len() > 64);
    fs::write(&file, "damaged")?;
    write(&repo.root, path, "export const value = 2;")?;
    assert_fresh_failure(&repo)
}

#[test]
fn a_project_dart_pin_precedes_path_and_must_match() -> Fine {
    let repo = ws::repo("dart-pin", false)?;
    let sdk = repo.xdg.join("hard-eng/tools/dart/3.14.1");
    let other = repo.root.with_file_name("other-sdk");
    for (dir, name) in [(&sdk, "pin"), (&other, "path")] {
        write(dir, "version", "3.14.1")?;
        dart_sdk::dart(
            &dir.join("bin/dart"),
            &format!(
                r#"
echo {name} >> "$HOME/starts"
echo '{{"version":1,"diagnostics":[]}}'
"#
            ),
        )?;
    }
    let app = repo.root.join("app");
    write(&app, "pubspec.yaml", "name: app\n")?;
    write(
        &app,
        "analysis_options.yaml",
        include_str!("data/strict_dart.yaml"),
    )?;
    write(&app, "lib/main.dart", "void main() {}\n")?;
    write(
        &app,
        ".dart_tool/package_config.json",
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/"}]}"#,
    )?;
    let platform = hard_eng::tools::platform().ok_or("platform")?;
    let lock = serde_json::json!({"schema":1,"tools":{"dart":{"version":"3.14.1","platforms":{(platform):{
        "url":"https://example.invalid/sdk.zip","sha256":"1".repeat(64),"content_sha256":hard_eng::tools::content_hash(&sdk)?,"root":"","binary":"bin/dart"
    }}}}});
    write(&app, "tools.lock.json", &lock.to_string())?;
    let run = || {
        ws::program()?
            .args(["check", "--base", &repo.base, "--records"])
            .arg(&repo.records)
            .current_dir(&app)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", hard_eng::git::shown(&other.join("bin"))),
            )
            .env("HOME", &other)
            .env("XDG_DATA_HOME", &repo.xdg)
            .output()
    };
    let out = run()?;
    assert!(out.status.success(), "{}", say(&out));
    assert_eq!(fs::read_to_string(other.join("starts"))?, "pin\n");
    write(&sdk, "version", "3.14.2")?;
    let out = run()?;
    assert!(
        !out.status.success() && say(&out).contains("content hash"),
        "{}",
        say(&out)
    );
    assert_eq!(fs::read_to_string(other.join("starts"))?, "pin\n");
    Ok(())
}

#[test]
#[cfg(target_os = "linux")]
fn a_warm_flutter_pin_skips_content_reads_but_rechecks_the_whole_installation() -> Fine {
    use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
    let repo = ws::repo("flutter-pin", false)?;
    let sdk = repo.xdg.join("hard-eng/tools/flutter/3.50.2");
    write(&sdk, "bin/flutter", "#!/bin/sh\nexit 1\n")?;
    write(&sdk, "bin/cache/dart-sdk/version", "3.14.2")?;
    dart_sdk::dart(
        &sdk.join("bin/cache/dart-sdk/bin/dart"),
        "echo '{\"version\":1,\"diagnostics\":[]}'\n",
    )?;
    fs::set_permissions(sdk.join("bin/flutter"), fs::Permissions::from_mode(0o755))?;
    let payload = sdk.join("library");
    fs::write(&payload, "first")?;
    let app = repo.root.join("app");
    write(&app, "pubspec.yaml", "name: app\n")?;
    write(
        &app,
        "analysis_options.yaml",
        include_str!("data/strict_dart.yaml"),
    )?;
    write(&app, "lib/main.dart", "void main() {}\n")?;
    write(
        &app,
        ".dart_tool/package_config.json",
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/"}]}"#,
    )?;
    let platform = hard_eng::tools::platform().ok_or("platform")?;
    let lock = serde_json::json!({"schema":1,"tools":{"flutter":{"version":"3.50.2","platforms":{(platform):{
        "url":"https://example.invalid/sdk.zip","sha256":"1".repeat(64),"content_sha256":hard_eng::tools::content_hash(&sdk)?,"root":"","binary":"bin/flutter"
    }}}}});
    write(&app, "tools.lock.json", &lock.to_string())?;
    let run = || {
        ws::program()?
            .args(["check", "--base", &repo.base, "--records"])
            .arg(&repo.records)
            .current_dir(&app)
            .env("XDG_DATA_HOME", &repo.xdg)
            .env("HARD_ENG_STATS", "1")
            .output()
    };
    let watch = Inotify::init(InitFlags::IN_NONBLOCK | InitFlags::IN_CLOEXEC)?;
    watch.add_watch(payload.as_path(), AddWatchFlags::IN_OPEN)?;
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let cold = run()?;
    assert!(
        cold.status.success() && say(&cold).contains("miss, stored"),
        "{}",
        say(&cold)
    );
    assert!(!watch.read_events()?.is_empty());
    let hit = run()?;
    assert!(
        hit.status.success() && say(&hit).contains("result store: hit"),
        "{}",
        say(&hit)
    );
    assert!(
        matches!(watch.read_events(), Err(nix::errno::Errno::EAGAIN)),
        "warm hit opened the SDK payload"
    );
    let extra = sdk.join(".git");
    std::os::unix::fs::symlink(&payload, &extra)?;
    let linked = run()?;
    assert!(
        !linked.status.success() && say(&linked).contains("symbolic link"),
        "{}",
        say(&linked)
    );
    fs::remove_file(&extra)?;
    fs::write(&extra, "added")?;
    let added = run()?;
    assert!(
        !added.status.success() && say(&added).contains("content hash"),
        "{}",
        say(&added)
    );
    fs::remove_file(&extra)?;
    assert!(run()?.status.success());
    let modified = fs::metadata(&payload)?.modified()?;
    fs::write(&payload, "other")?;
    fs::File::open(&payload)?.set_modified(modified)?;
    let damaged = run()?;
    assert!(
        !damaged.status.success() && say(&damaged).contains("content hash"),
        "{}",
        say(&damaged)
    );
    Ok(())
}

#[test]
fn dart_directives_that_leave_the_snapshot_never_reuse_an_analyzer_pass() -> Fine {
    let repo = ws::repo("analyzer-directive", false)?;
    let home = repo.root.with_file_name("home");
    let sdk = home.join("standalone");
    write(&sdk, "version", "3.14.1")?;
    dart_sdk::dart(
        &sdk.join("bin/dart"),
        r#"
echo '{"version":1,"diagnostics":[]}'
"#,
    )?;
    let app = repo.root.join("app");
    write(&app, "pubspec.yaml", "name: app\n")?;
    write(
        &app,
        "analysis_options.yaml",
        include_str!("data/strict_dart.yaml"),
    )?;
    write(
        &app,
        ".dart_tool/package_config.json",
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/"}]}"#,
    )?;
    write(&app, "lib/local.dart", "int value=1;")?;
    write(&home, "outside.dart", "int value=1;")?;
    let check = || {
        ws::program()?
            .args(["check", "--base", &repo.base, "--records"])
            .arg(&repo.records)
            .current_dir(&app)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", hard_eng::git::shown(&sdk.join("bin"))),
            )
            .env("HOME", &home)
            .env("XDG_DATA_HOME", &repo.xdg)
            .output()
    };
    for directive in [
        "import 'local.dart';",
        "import '../../../home/outside.dart';",
        "export '../../../home/outside.dart';",
        "part '../../../home/outside.dart';",
        "import 'local.dart' if (dart.library.io) '../../../home/outside.dart';",
        "export '%2e%2e/../../home/outside.dart';",
    ] {
        let safe = directive == "import 'local.dart';";
        write(&app, "lib/main.dart", directive)?;
        for again in [false, true] {
            let out = check()?;
            assert!(out.status.success(), "{}", say(&out));
            if !safe {
                assert!(
                    say(&out).contains("lib/main.dart") && say(&out).contains("home/outside.dart"),
                    "{directive} {}",
                    say(&out)
                );
            }
            assert_eq!(
                matches!(
                    record_of(&repo, "dart-analyze")?.evidence,
                    Evidence::StoreHit { .. }
                ),
                safe && again
            );
            fs::remove_dir_all(&repo.records)?;
        }
    }
    write(&app, "lib/main.dart", "import 'local.dart';")?;
    for hub in ["hub.dart", "hub.inc"] {
        write(&app, "bin/escape.dart", &format!("import '{hub}';"))?;
        let path = format!("bin/{hub}");
        write(
            &app,
            &path,
            "import '../../../home/outside.dart';\nexport '../../../home/outside.dart';",
        )?;
        for _ in 0..2 {
            let out = check()?;
            assert!(out.status.success(), "{}", say(&out));
            assert!(
                say(&out).contains(&path) && say(&out).contains("../../../home/outside.dart"),
                "{}",
                say(&out)
            );
            assert!(matches!(
                record_of(&repo, "dart-analyze")?.evidence,
                Evidence::ToolReport { .. }
            ));
            fs::remove_dir_all(&repo.records)?;
        }
        fs::remove_file(app.join(&path))?;
    }
    fs::remove_file(app.join("bin/escape.dart"))?;
    write(&app, "lib/main.dart", "import 'package:app/relay';")?;
    write(&app, "lib/relay", "export 'hub.inc';")?;
    for (body, safe) in [
        ("export 'local.dart';", true),
        ("export '../../../home/outside.dart';", false),
    ] {
        write(&app, "lib/hub.inc", body)?;
        for again in [false, true] {
            let out = check()?;
            assert!(out.status.success(), "{}", say(&out));
            assert_eq!(
                matches!(
                    record_of(&repo, "dart-analyze")?.evidence,
                    Evidence::StoreHit { .. }
                ),
                safe && again
            );
            if !safe {
                assert!(say(&out).contains("lib/hub.inc"), "{}", say(&out));
            }
            fs::remove_dir_all(&repo.records)?;
        }
    }
    write(&app, "lib/main.dart", "import 'package:app/other.inc';")?;
    write(&app, "other.inc", "int value=1;")?;
    write(
        &app,
        "lib/other.inc",
        "export '../../../home/outside.dart';",
    )?;
    write(
        &app,
        ".dart_tool/package_config.json",
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib"}]}"#,
    )?;
    let out = check()?;
    assert!(
        out.status.success() && say(&out).contains("lib/other.inc"),
        "{}",
        say(&out)
    );
    fs::remove_dir_all(&repo.records)?;
    fs::remove_file(app.join("lib/other.inc"))?;
    write(&app, "lib/main.dart", "analyzer: {}")?;
    for _ in 0..2 {
        let out = check()?;
        assert!(say(&out).contains("unread-syntax"), "{}", say(&out));
        assert!(
            say(&out).contains("cannot read Dart directives"),
            "{}",
            say(&out)
        );
        assert!(matches!(
            record_of(&repo, "dart-analyze")?.evidence,
            Evidence::ToolReport { .. }
        ));
        fs::remove_dir_all(&repo.records)?;
    }
    Ok(())
}

#[test]
fn a_nested_package_cannot_reuse_the_apps_analysis_after_its_own_dependency_changes() -> Fine {
    let repo = ws::repo("analyzer-nested", false)?;
    let home = repo.root.with_file_name("home");
    let sdk = home.join("flutter/bin/cache/dart-sdk");
    write(&sdk, "version", "3.14.2")?;
    dart_sdk::dart(
        &sdk.join("bin/dart"),
        r#"
if grep -q 'int raw()' "$HOME/dep2/lib/dep.dart"; then
    echo '{"version":1,"diagnostics":[]}'
else
    echo '{"version":1,"diagnostics":[{"code":"undefined_function"}]}'
    exit 1
fi
"#,
    )?;
    let app = repo.root.join("app");
    let config = ".dart_tool/package_config.json";
    let list = |name: &str, dep: &str| -> Result<String, Box<dyn Error>> {
        let uri = url::Url::from_directory_path(home.join(dep)).map_err(|_| "dependency URI")?;
        Ok(serde_json::json!({"configVersion":2,"packages":[
            {"name":name,"rootUri":"../","packageUri":"lib/"},
            {"name":"dep","rootUri":uri.as_str(),"packageUri":"lib/"}
        ]})
        .to_string())
    };
    let tool = app.join("tool");
    write(&home, "dep1/lib/dep.dart", "int raw() => 1;")?;
    write(&app, "pubspec.yaml", "name: app\n")?;
    write(
        &app,
        "analysis_options.yaml",
        include_str!("data/strict_dart.yaml"),
    )?;
    write(&app, config, &list("app", "dep1")?)?;
    write(
        &tool,
        "bin/t.dart",
        "import 'package:dep/dep.dart'; int t() => raw();",
    )?;
    let path = std::env::join_paths([sdk.join("bin"), PathBuf::from("/usr/bin")])?;
    let check = || {
        ws::program()?
            .args(["check", "--base", &repo.base, "--records"])
            .arg(&repo.records)
            .current_dir(&app)
            .env("HOME", &home)
            .env("XDG_DATA_HOME", &repo.xdg)
            .env("PATH", &path)
            .output()
    };
    for (manifest, resolved) in [(true, true), (false, true), (true, false)] {
        if manifest {
            write(&tool, "pubspec.yaml", "name: tool\n")?;
        }
        if resolved {
            write(&tool, config, &list("tool", "dep2")?)?;
        }
        for (source, pass) in [("int raw() => 1;", true), ("int other() => 1;", false)] {
            write(&home, "dep2/lib/dep.dart", source)?;
            let out = check()?;
            assert_eq!(out.status.success(), pass, "{}", say(&out));
            let told = say(&out);
            let is_named = told.contains("nested package") && told.contains("tool/bin/t.dart");
            let is_complete = manifest && resolved;
            assert_eq!(is_named, !is_complete, "{told}");
            assert!(matches!(
                record_of(&repo, "dart-analyze")?.evidence,
                Evidence::ToolReport { .. }
            ));
            fs::remove_dir_all(&repo.records)?;
        }
        if manifest {
            fs::remove_file(tool.join("pubspec.yaml"))?;
        }
        if resolved {
            fs::remove_file(tool.join(config))?;
        }
    }
    Ok(())
}

#[test]
fn the_analyzer_restores_only_a_complete_clean_report_for_the_same_inputs() -> Fine {
    let mut repo = ws::repo("analyzer-store", false)?;
    let home = repo.root.with_file_name("home");
    let bin = home.join("elsewhere/bin");
    let sdk = bin.join("cache/dart-sdk");
    write(&bin, "flutter", "#!/bin/sh\nexit 2\n")?;
    write(&bin, "dart", "#!/bin/sh\nexit 2\n")?;
    for f in ["flutter", "dart"] {
        fs::set_permissions(bin.join(f), fs::Permissions::from_mode(0o755))?;
    }
    write(&sdk, "version", "3.14.1")?;
    let tool = sdk.join("bin/dart");
    let app = repo.root.join("apps/app");
    dart_sdk::dart(
        &tool,
        r#"
echo start >> "$HOME/starts"
echo "$1 $2" > "$HOME/words"
cat "$HOME/answer"
"#,
    )?;
    let cache = home.join("cache");
    write(&cache, "lib/value.dart", "int value=1;")?;
    write(
        &cache,
        "analysis_options.yaml",
        "include: ../outside.yaml\nplugins: [unused]",
    )?;
    write(&cache, "lib/base.yaml", "include: more.yaml")?;
    write(&cache, "test/unused.dart", "import '../../outside.dart';")?;
    write(&cache, "lib/more.yaml", "analyzer: {}")?;
    write(
        &app,
        "analysis_options.yaml",
        "include: package:extra/base.yaml",
    )?;
    let dep = repo.root.join("packages/dep");
    write(&dep, "pubspec.yaml", "name: dep\n")?;
    write(&dep, "lib/local.dart", "int local=1;")?;
    write(&app, "pubspec.yaml", "name: app\n")?;
    // No new package, so that its settings can be loose.
    ws::git(&repo.root, &["add", "--", "**/pubspec.yaml"])?;
    ws::git(&repo.root, &["commit", "-qm", "packages"])?;
    repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
    write(
        &app,
        "lib/main.dart",
        "import 'package:dep/local.dart'; int run() => local;",
    )?;
    write(
        &app,
        ".dart_tool/package_config.json",
        &serde_json::json!({
            "configVersion":2,"packages":[
                {"name":"app","rootUri":"../","packageUri":"lib/"},
                {"name":"dep","rootUri":"../../../packages/dep","packageUri":"lib/"},
                {"name":"extra","rootUri":url::Url::from_directory_path(&cache).map_err(|_|"cache URI")?.as_str(),"packageUri":"lib/"}
            ]
        })
        .to_string(),
    )?;
    let records = &repo.records;
    let run = || {
        ws::program()?
            .args(["check", "--base", &repo.base, "--records"])
            .arg(records)
            .current_dir(&app)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", hard_eng::git::shown(&bin)),
            )
            .env("HOME", &home)
            .env("XDG_DATA_HOME", &repo.xdg)
            .output()
    };
    let clean = r#"{"version":1,"diagnostics":[]}"#;
    write(&home, "answer", clean)?;
    for (dir, file, edit) in [
        (&cache, "lib/more.yaml", "analyzer: {}\n"),
        (&sdk, "version", "3.14.3"),
        (&app, "analysis_options.yaml", "analyzer: {}"),
        (&dep, "lib/local.dart", "int local=2;"),
        (&cache, "lib/value.dart", "int value=2;"),
        (&sdk, "version", "3.14.2"),
    ] {
        for hit in [false, true] {
            let out = run()?;
            assert!(out.status.success(), "{}", say(&out));
            let rec = record_of(&repo, "dart-analyze")?;
            assert_eq!(matches!(rec.evidence, Evidence::StoreHit { .. }), hit);
            assert_eq!(
                fs::read_to_string(records_dir(&repo)?.join("dart-analyze.report.json"))?,
                clean
            );
            fs::remove_dir_all(records)?;
        }
        write(dir, file, edit)?;
    }
    assert_eq!(
        fs::read_to_string(home.join("words"))?,
        "--suppress-analytics analyze\n"
    );
    let options = app.join("analysis_options.yaml");
    write(&app, "lib/main.dart", "import 'package:extra/value.dart';")?;
    write(&cache, "lib/value.dart", "export '../../outside.dart';")?;
    for _ in 0..2 {
        let out = run()?;
        assert!(
            out.status.success()
                && say(&out).contains("lib/value.dart")
                && say(&out).contains("../../outside.dart"),
            "{}",
            say(&out)
        );
        fs::remove_dir_all(records)?;
    }
    write(&cache, "lib/value.dart", "int value=2;")?;
    for body in [
        "include: ../../../outside.yaml",
        "defaults: &defaults {include: missing.yaml}\n<<: *defaults",
        "include: package:extra/missing.yaml",
        "include: analysis_options.yaml",
    ] {
        fs::write(&options, body)?;
        for _ in 0..2 {
            let out = run()?;
            assert!(out.status.success(), "{}", say(&out));
            assert!(
                say(&out).contains("analysis_options.yaml"),
                "{body}: {}",
                say(&out)
            );
            assert!(matches!(
                record_of(&repo, "dart-analyze")?.evidence,
                Evidence::ToolReport { .. }
            ));
            fs::remove_dir_all(records)?;
        }
    }
    fs::write(options, "analyzer: {}")?;
    let outside = home.join("outside");
    fs::write(&outside, "source")?;
    let link = cache.join("lib/linked.dart");
    std::os::unix::fs::symlink(&outside, &link)?;
    for _ in 0..2 {
        let out = run()?;
        assert!(out.status.success(), "{}", say(&out));
        assert!(say(&out).contains("linked.dart"), "{}", say(&out));
        assert!(matches!(
            record_of(&repo, "dart-analyze")?.evidence,
            Evidence::ToolReport { .. }
        ));
        fs::remove_dir_all(records)?;
    }
    fs::remove_file(link)?;
    for response in [
        "",
        "{",
        r#"{"version":1}"#,
        r#"{"version":1,"diagnostics":[{}]}"#,
    ] {
        write(&home, "answer", response)?;
        for _ in 0..2 {
            let out = run()?;
            assert!(!out.status.success(), "{}", say(&out));
            assert!(matches!(
                record_of(&repo, "dart-analyze")?.evidence,
                Evidence::ToolReport { .. }
            ));
            fs::remove_dir_all(records)?;
        }
    }
    // Each of the eight bad reports is asked for a second time with an empty analyzer folder.
    assert_eq!(fs::read_to_string(home.join("starts"))?.lines().count(), 34);
    Ok(())
}

/// #1436
#[test]
fn a_run_that_was_too_slow_runs_again() -> Fine {
    let repo = ready("store-slow")?;
    let busy = repo.xdg.with_file_name("busy");
    let test = format!(
        "\nimport {{ existsSync, writeFileSync }} from 'node:fs';\ntest('busy once', async () => {{\n  if (existsSync({busy:?})) return;\n  writeFileSync({busy:?}, '');\n  await Bun.sleep(61_000);\n}}, 90_000);\n"
    );
    repo.append("packages/shared/src/money.test.ts", &test)?;
    let first = failed(&repo)?;
    assert!(first.contains("one test file may take 60 s"), "{first}");
    let second = passed(&repo)?;
    assert!(note(&second).starts_with("miss, stored"), "{second}");
    Ok(())
}
