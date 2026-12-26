mod scratch;
mod support;
mod ws;

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Output;
use support::write;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const MONEY: &str = "packages/shared/src/money.ts";
const READER: &str = "packages/shared/src/probe.test.ts";

fn say(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

fn run(repo: &Repo) -> Result<(bool, String), Box<dyn Error>> {
    let out = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
    Ok((out.status.success(), say(&out)))
}

fn commit(repo: Repo, paths: &[&str], message: &str) -> Result<Repo, Box<dyn Error>> {
    let mut add = vec!["add", "--"];
    add.extend(paths);
    git(&repo.root, &add)?;
    git(&repo.root, &["commit", "-q", "-m", message])?;
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(Repo { base, ..repo })
}

fn change(repo: &Repo) -> Fine {
    if repo.root.join(READER).exists() {
        repo.append(READER, "\nexport const again = 1;\n")?;
    }
    repo.append(MONEY, "\nexport const touched = 1;\n")
}

fn aside(repo: &Repo) -> Fine {
    let store = repo.xdg.join("hard-eng/store");
    if store.exists() {
        fs::rename(&store, repo.xdg.join("hard-eng/store-aside"))?;
    }
    Ok(())
}

fn three_runs(repo: &Repo, edit: impl FnOnce(&Repo) -> Fine) -> Fine {
    let (ok, first) = run(repo)?;
    assert!(ok, "{first}");
    assert!(
        first.contains("miss, stored") || first.contains("not used ("),
        "{first}"
    );
    edit(repo)?;
    let (second_ok, second) = run(repo)?;
    aside(repo)?;
    let fresh = repo.run("verify")?;
    let (fresh_ok, fresh) = (fresh.status.success(), say(&fresh));
    assert!(!fresh_ok, "expected a failure after the edit: {fresh}");
    assert_eq!(second_ok, fresh_ok, "warm: {second}\nfresh: {fresh}");
    assert!(!second.contains("result store: hit"), "{second}");
    Ok(())
}

const READ_ROOT_FILE: &str = "import { expect, test } from \"bun:test\";\nimport { readFileSync } from \"node:fs\";\n\ntest(\"reads a root data file\", () => {\n  const text = readFileSync(new URL(\"../../../data/value.txt\", import.meta.url), \"utf8\");\n  expect(text).toBe(\"one\\n\");\n});\n";

#[test]
fn clean_filters_do_not_hide_real_test_inputs() -> Fine {
    let repo = ready("key-clean")?;
    git(
        &repo.root,
        &["config", "filter.constant.clean", "printf 'one\\n'"],
    )?;
    write(&repo.root, ".gitattributes", "*.txt filter=constant\n")?;
    write(&repo.root, "data/value.txt", "one\n")?;
    write(&repo.root, READER, READ_ROOT_FILE)?;
    let repo = commit(
        repo,
        &[".gitattributes", "data/value.txt", READER],
        "filtered",
    )?;
    change(&repo)?;
    let tree = hard_eng::git::TreeHasher::new(&repo.root);
    let before = tree.hash()?;
    three_runs(&repo, |r| {
        write(&r.root, "data/value.txt", "two\n")?;
        assert_eq!(before, tree.hash()?);
        Ok(())
    })
}

#[test]
fn the_files_of_a_nested_repository_are_in_the_key() -> Fine {
    let repo = ready("key-nested")?;
    write(&repo.root, READER, READ_ROOT_FILE)?;
    let repo = commit(repo, &[READER], "reader")?;
    change(&repo)?;
    write(&repo.root, "data/value.txt", "one\n")?;
    let nested = repo.root.join("data");
    git(&nested, &["init", "-q"])?;
    git(&nested, &["add", "value.txt"])?;
    git(&nested, &["commit", "-qm", "data"])?;
    let (ok, first) = run(&repo)?;
    assert!(ok && first.contains("miss, stored"), "{first}");
    fs::remove_dir_all(repo.xdg.join("hard-eng/store"))?;
    three_runs(&repo, |r| write(&r.root, "data/value.txt", "two\n"))
}

#[test]
fn another_checkout_of_the_repository_is_no_part_of_the_project() -> Fine {
    let repo = ready("key-checkout")?;
    repo.append(".gitignore", "\n.agents\n")?;
    let repo = commit(repo, &[".gitignore"], "ignore")?;
    change(&repo)?;
    let (ok, first) = run(&repo)?;
    assert!(ok && first.contains("miss, stored"), "{first}");
    git(
        &repo.root,
        &["worktree", "add", "-q", "--detach", ".agents/one"],
    )?;
    let (ok, joined) = run(&repo)?;
    assert!(ok && joined.contains("miss, stored"), "{joined}");
    write(&repo.root, ".agents/one/more.ts", "export {};\n")?;
    write(&repo.root, ".agents/one/node_modules/a/b.js", "")?;
    let (ok, same) = run(&repo)?;
    assert!(ok && same.contains("result store: hit"), "{same}");
    git(
        &repo.root,
        &["worktree", "add", "-q", "--detach", "trees/one"],
    )?;
    write(&repo.root, ".git/info/exclude", "trees\n")?;
    let (ok, visible) = run(&repo)?;
    assert!(ok && visible.contains("miss, stored"), "{visible}");
    write(&repo.root, "trees/one/more.ts", "export {};\n")?;
    let (ok, edited) = run(&repo)?;
    assert!(ok && edited.contains("miss, stored"), "{edited}");
    write(&repo.root, ".agents/one/.git", "gitdir: /nowhere\n")?;
    let (ok, other) = run(&repo)?;
    assert!(ok && other.contains("miss, stored"), "{other}");
    write(&repo.root, ".agents/one/.git", "no repository\n")?;
    let (ok, refused) = run(&repo)?;
    assert!(
        !ok && refused.contains(".agents/one/.git makes a submodule"),
        "{refused}"
    );
    Ok(())
}

#[test]
fn records_inside_a_package_are_never_an_invisible_input() -> Fine {
    let mut repo = ready("key-records")?;
    repo.records = repo.root.join("packages/shared/reports");
    repo.append(".gitignore", "\nreports/\n")?;
    change(&repo)?;
    for _ in 0..2 {
        let (ok, said) = run(&repo)?;
        assert!(
            !ok && said.contains("records folder is inside the project"),
            "{said}"
        );
        assert!(!repo.xdg.join("hard-eng/store").exists());
    }
    Ok(())
}

#[test]
fn a_graft_cannot_substitute_the_parent_of_a_base() -> Fine {
    let repo = ready("key-graft")?;
    git(&repo.root, &["commit", "--allow-empty", "-qm", "parent"])?;
    let parent = git(&repo.root, &["rev-parse", "HEAD"])?;
    git(&repo.root, &["commit", "--allow-empty", "-qm", "tip"])?;
    let tip = git(&repo.root, &["rev-parse", "HEAD"])?;
    write(
        &repo.root,
        ".git/info/grafts",
        &format!("{tip} {}\n", repo.base),
    )?;
    assert_eq!(git(&repo.root, &["rev-parse", "HEAD^"])?, repo.base);
    assert_eq!(hard_eng::git::resolve(&repo.root, "HEAD^")?, parent);
    Ok(())
}

#[test]
fn gap_line_ending_normalised_by_gitattributes() -> Fine {
    let repo = ready("key-eol")?;
    write(&repo.root, ".gitattributes", "*.txt text\n")?;
    write(&repo.root, "data/value.txt", "one\n")?;
    write(&repo.root, READER, READ_ROOT_FILE)?;
    let repo = commit(repo, &[".gitattributes", "data/value.txt", READER], "eol")?;
    change(&repo)?;
    three_runs(&repo, |repo| {
        write(&repo.root, "data/value.txt", "one\r\n")?;
        Ok(())
    })
}

#[test]
fn gap_executable_bit_with_core_filemode_false() -> Fine {
    let repo = ready("key-filemode")?;
    write(&repo.root, "scripts/ok.sh", "#!/bin/sh\necho ok\n")?;
    fs::set_permissions(
        repo.root.join("scripts/ok.sh"),
        fs::Permissions::from_mode(0o755),
    )?;
    write(
        &repo.root,
        READER,
        "import { expect, test } from \"bun:test\";\n\ntest(\"runs a root script\", () => {\n  const result = Bun.spawnSync([new URL(\"../../../scripts/ok.sh\", import.meta.url).pathname]);\n  expect(result.exitCode).toBe(0);\n});\n",
    )?;
    let repo = commit(repo, &["scripts/ok.sh", READER], "script")?;
    git(&repo.root, &["config", "core.fileMode", "false"])?;
    change(&repo)?;
    three_runs(&repo, |repo| {
        fs::set_permissions(
            repo.root.join("scripts/ok.sh"),
            fs::Permissions::from_mode(0o644),
        )?;
        Ok(())
    })
}

#[test]
fn gap_file_inside_a_dirty_submodule() -> Fine {
    let repo = ready("key-submodule")?;
    let sub = repo.root.parent().ok_or("no parent")?.join("sub");
    fs::create_dir_all(&sub)?;
    git(&sub, &["init", "-q"])?;
    write(&sub, "value.txt", "one\n")?;
    git(&sub, &["add", "-A"])?;
    git(&sub, &["commit", "-q", "-m", "sub"])?;
    git(
        &repo.root,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            sub.to_str().ok_or("path")?,
            "data",
        ],
    )?;
    write(&repo.root, READER, READ_ROOT_FILE)?;
    let repo = commit(repo, &[".gitmodules", "data", READER], "submodule")?;
    change(&repo)?;
    write(&repo.root, "data/untracked.txt", "x\n")?;
    three_runs(&repo, |repo| {
        write(&repo.root, "data/value.txt", "two\n")?;
        Ok(())
    })
}

#[test]
fn gap_empty_folder_in_a_package() -> Fine {
    let repo = ready("key-emptydir")?;
    write(
        &repo.root,
        READER,
        "import { expect, test } from \"bun:test\";\nimport { mkdirSync, rmSync } from \"node:fs\";\n\ntest(\"makes its own output folder\", () => {\n  const out = new URL(\"../out\", import.meta.url);\n  mkdirSync(out);\n  rmSync(out, { recursive: true });\n  expect(true).toBe(true);\n});\n",
    )?;
    let repo = commit(repo, &[READER], "mkdir test")?;
    change(&repo)?;
    three_runs(&repo, |repo| {
        fs::create_dir(repo.root.join("packages/shared/out"))?;
        Ok(())
    })
}

#[test]
fn gap_nested_node_modules_in_a_package() -> Fine {
    let repo = ready("key-nested-modules")?;
    write(
        &repo.root,
        "packages/shared/src/node_modules/probe-dep/index.js",
        "export const value = \"one\";\n",
    )?;
    write(
        &repo.root,
        "packages/shared/src/node_modules/probe-dep/package.json",
        "{ \"name\": \"probe-dep\", \"type\": \"module\", \"main\": \"index.js\" }\n",
    )?;
    write(
        &repo.root,
        READER,
        "import { expect, test } from \"bun:test\";\nimport { value } from \"probe-dep\";\n\ntest(\"reads a nested dependency\", () => {\n  expect(value).toBe(\"one\");\n});\n",
    )?;
    let repo = commit(repo, &[READER], "nested reader")?;
    change(&repo)?;
    three_runs(&repo, |repo| {
        write(
            &repo.root,
            "packages/shared/src/node_modules/probe-dep/index.js",
            "export const value = \"two\";\n",
        )?;
        Ok(())
    })
}

#[test]
fn gap_nested_node_modules_folder_deleted() -> Fine {
    let repo = ready("key-nested-deleted")?;
    write(
        &repo.root,
        "packages/shared/src/node_modules/probe-dep/index.js",
        "export const value = \"one\";\n",
    )?;
    write(
        &repo.root,
        "packages/shared/src/node_modules/probe-dep/package.json",
        "{ \"name\": \"probe-dep\", \"type\": \"module\", \"main\": \"index.js\" }\n",
    )?;
    write(
        &repo.root,
        READER,
        "import { expect, test } from \"bun:test\";\nimport { value } from \"probe-dep\";\n\ntest(\"reads a nested dependency\", () => {\n  expect(value).toBe(\"one\");\n});\n",
    )?;
    let repo = commit(repo, &[READER], "nested reader")?;
    change(&repo)?;
    three_runs(&repo, |repo| {
        fs::remove_dir_all(repo.root.join("packages/shared/src/node_modules/probe-dep"))?;
        Ok(())
    })
}

#[test]
fn gap_git_replace_changes_the_changed_lines() -> Fine {
    let repo = ready("key-replace")?;
    let function = "\nexport function unused(): number {\n  return 2;\n}\n";
    let base_text = fs::read_to_string(repo.root.join(MONEY))?;
    let original = git(&repo.root, &["rev-parse", &format!("HEAD:{MONEY}")])?;
    let swapped_path = repo.root.parent().ok_or("no parent")?.join("swapped.ts");
    fs::write(&swapped_path, format!("{base_text}{function}"))?;
    let swapped = git(
        &repo.root,
        &["hash-object", "-w", swapped_path.to_str().ok_or("path")?],
    )?;
    git(&repo.root, &["replace", &original, &swapped])?;
    fs::write(
        repo.root.join(MONEY),
        format!("{base_text}\nexport const touched = 1;\n{function}"),
    )?;
    let (replaced, first) = run(&repo)?;
    git(&repo.root, &["replace", "-d", &original])?;
    let (ordinary, second) = run(&repo)?;
    aside(&repo)?;
    let (fresh, third) = run(&repo)?;
    for (ok, said) in [(replaced, first), (ordinary, second), (fresh, third)] {
        assert!(!ok && said.contains("no test reaches this line"), "{said}");
    }
    Ok(())
}

#[test]
fn gap_extends_without_json_reads_an_ignored_file() -> Fine {
    let repo = ready("key-extends")?;
    repo.append(".gitignore", "/tsconfig.base\n")?;
    write(
        &repo.root,
        "packages/shared/tsconfig.json",
        "{\n  \"extends\": \"../../tsconfig.base\",\n  \"include\": [\"src\"]\n}\n",
    )?;
    write(
        &repo.root,
        "packages/shared/src/pick-a.ts",
        "export const picked = \"a\";\n",
    )?;
    write(
        &repo.root,
        "packages/shared/src/pick-b.ts",
        "export const picked = \"b\";\n",
    )?;
    write(
        &repo.root,
        READER,
        "import { expect, test } from \"bun:test\";\nimport { picked } from \"#probe\";\n\ntest(\"reads a mapped module\", () => {\n  expect(picked).toBe(\"a\");\n});\n",
    )?;
    let mapped = |file: &str| {
        format!(
            "{{\n  \"compilerOptions\": {{ \"paths\": {{ \"#probe\": [\"./packages/shared/src/{file}.ts\"] }} }}\n}}\n"
        )
    };
    write(&repo.root, "tsconfig.base", &mapped("pick-a"))?;
    let repo = commit(
        repo,
        &[
            ".gitignore",
            "packages/shared/tsconfig.json",
            "packages/shared/src/pick-a.ts",
            "packages/shared/src/pick-b.ts",
            READER,
        ],
        "extends without json",
    )?;
    change(&repo)?;
    three_runs(&repo, |repo| {
        write(&repo.root, "tsconfig.base", &mapped("pick-b"))?;
        Ok(())
    })
}

#[test]
fn the_build_that_made_a_passing_coverage_report_must_match() -> Fine {
    let repo = ready("key-program")?;
    change(&repo)?;
    let (ok, first) = run(&repo)?;
    assert!(ok && first.contains("miss, stored"), "{first}");
    let variant = std::env::var_os("HARD_ENG_RULE_VARIANT");
    let binary = variant
        .clone()
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_hard-eng").into());
    let verify = || -> Result<Output, Box<dyn Error>> {
        Ok(std::process::Command::new(&binary)
            .args([
                "verify",
                "--base",
                &repo.base,
                "--records",
                hard_eng::git::path_text(&repo.records)?,
            ])
            .env_remove("CI")
            .env_remove("GITHUB_ACTIONS")
            .env("XDG_DATA_HOME", &repo.xdg)
            .current_dir(&repo.root)
            .output()?)
    };
    let warm = verify()?;
    let records = repo.records(&["js-test", "changed-lines-covered"])?;
    aside(&repo)?;
    let fresh = verify()?;
    assert_eq!(
        warm.status.code(),
        fresh.status.code(),
        "warm: {}\nfresh: {}",
        say(&warm),
        say(&fresh)
    );
    assert_eq!(fresh.status.success(), variant.is_none(), "{}", say(&fresh));
    assert_eq!(records.len(), 2);
    for record in records.values() {
        assert_eq!(
            matches!(record.evidence, hard_eng::record::Evidence::StoreHit { .. }),
            variant.is_none()
        );
    }
    Ok(())
}
