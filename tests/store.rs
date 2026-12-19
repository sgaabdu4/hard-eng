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
const READS: &str = "import { expect, test } from \"bun:test\";\nimport { readFileSync } from \"node:fs\";\n\ntest(\"reads an ignored file\", () => {\n  const text = readFileSync(new URL(\"../ignored.txt\", import.meta.url), \"utf8\");\n  expect(text.trim()).toBe(\"one\");\n});\n";

fn change(repo: &Repo) -> Fine {
    repo.append(MONEY, "\nexport const touched = 1;\n")
}

fn say(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

fn passed(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let out = repo.run("verify")?;
    let said = say(&out);
    assert!(out.status.success(), "{said}");
    Ok(said)
}

fn failed(repo: &Repo) -> Result<String, Box<dyn Error>> {
    let out = repo.run("verify")?;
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

fn entries(repo: &Repo) -> Vec<String> {
    let Ok(listing) = fs::read_dir(&repo.store) else {
        return Vec::new();
    };
    let mut names: Vec<String> = listing
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    names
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
        store: first.store.clone(),
        base: first.base.clone(),
    })
}

fn record_of(repo: &Repo, job: &str) -> Result<Record, Box<dyn Error>> {
    repo.records(&[job])?
        .remove(job)
        .ok_or_else(|| format!("no {job} record").into())
}

fn records_dir(repo: &Repo) -> Result<PathBuf, Box<dyn Error>> {
    let mut found = fs::read_dir(&repo.records)?;
    Ok(found.next().ok_or("no records folder")??.path())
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
    let names = entries(repo);
    let [only] = names.as_slice() else {
        return Err(format!("expected one entry: {names:?}").into());
    };
    Ok(repo.store.join(only))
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
        store: scratch("store-same-clean-store")?,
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
    assert_eq!(entries(&first).len(), 1);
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
    let cold = say(&first.run("verify")?);
    assert!(note(&cold).starts_with("miss, stored"), "{cold}");
    let second = second_worktree(&first, "store-two-starts-two")?;
    let warm = say(&second.run("verify")?);
    assert!(note(&warm).starts_with("hit"), "{warm}");
    assert!(records_dir(&second)?.join("js-test.1.junit.xml").is_file());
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
    passed(&repo)?;
    fs::remove_file(repo.root.join("packages/shared/src/clock.test.ts"))?;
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
    let out = repo.run_with_env("verify", &[("PATH", &path)])?;
    let said = say(&out);
    assert!(out.status.success(), "{said}");
    miss(&said);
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
    let repo = commit(
        repo,
        &[
            "packages/tools/package.json",
            "packages/tools/data.txt",
            READER,
        ],
        "a reader of a file in a package with no test",
    )?;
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
fn a_changed_install_listing_is_a_miss() -> Fine {
    let first = ready("store-install-listing")?;
    let modules = first.root.join("node_modules");
    let target = fs::read_link(modules.join(".bun"))?;
    fs::remove_file(modules.join(".bun"))?;
    let copied = Command::new("cp")
        .arg("-a")
        .arg(&target)
        .arg(modules.join(".bun"))
        .status()?;
    assert!(copied.success());
    change(&first)?;
    let cold = passed(&first)?;
    assert!(note(&cold).starts_with("miss, stored"), "{cold}");
    let warm = passed(&first)?;
    assert!(note(&warm).starts_with("hit"), "{warm}");
    fs::create_dir(modules.join(".bun/extra@1.0.0"))?;
    let said = passed(&first)?;
    miss(&said);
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
    let out = repo.run("verify")?;
    let said = say(&out);
    assert!(!note(&said).starts_with("hit"), "{said}");
    Ok(())
}

#[test]
fn a_different_tool_binary_is_a_miss() -> Fine {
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
                store: Some(repo.store.clone()),
            },
        })
    };
    let first = hard_eng::verify::run_as(&options("one")?, Writer::DeveloperMachine {}, None)?;
    assert!(first.lines.join("\n").contains("miss, stored"), "{first:?}");
    let same = hard_eng::verify::run_as(&options("one")?, Writer::DeveloperMachine {}, None)?;
    assert!(same.lines.join("\n").contains("hit, key"), "{same:?}");
    let other = hard_eng::verify::run_as(&options("two")?, Writer::DeveloperMachine {}, None)?;
    assert!(other.lines.join("\n").contains("miss, stored"), "{other:?}");
    Ok(())
}

#[test]
fn each_named_value_changes_the_key() -> Fine {
    use hard_eng::key::{Inputs, Start, named};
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
                tree,
                base,
                bun,
                flags,
                packages: &packages,
                starts: vec![Start {
                    folder,
                    paths,
                    expected: &expected,
                }],
                left_out: &[],
            };
            named(&inputs).map(|found| found.key)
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
        "import { expect, test } from \"bun:test\";\n\ntest(\"reads the env file\", () => {\n  expect(process.env.STORE_PROBE).toBe(\"one\");\n});\n",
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
    repo.append(".gitignore", &format!("{IGNORED}\n"))?;
    write(
        &repo.root,
        "packages/shared/src/touch.test.ts",
        "import { expect, test } from \"bun:test\";\nimport { writeFileSync } from \"node:fs\";\n\ntest(\"writes an ignored file\", () => {\n  writeFileSync(new URL(\"../ignored.txt\", import.meta.url), String(Math.random()));\n  expect(1).toBe(1);\n});\n",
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
        assert!(said.contains("no pass is given"), "{said}");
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
    let second = second_worktree(&first, "store-no-install-two")?;
    fs::remove_dir_all(second.root.join("node_modules"))?;
    let said = failed(&second)?;
    assert!(said.contains("no packages are installed"), "{said}");
    assert!(!said.contains("hit"), "{said}");
    Ok(())
}

#[test]
fn a_partial_install_is_a_miss() -> Fine {
    let first = ready("store-partial-install")?;
    change(&first)?;
    passed(&first)?;
    let second = second_worktree(&first, "store-partial-install-two")?;
    fs::remove_dir_all(second.root.join("packages/consumer/node_modules"))?;
    let out = second.run("verify")?;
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
        before.len() + 1,
        "the old entry stays"
    );
    Ok(())
}

#[test]
fn after_a_total_loss_every_check_runs_in_full_and_gives_the_right_verdict() -> Fine {
    let repo = ready("store-total-loss")?;
    change(&repo)?;
    let cold = passed(&repo)?;
    fs::remove_dir_all(&repo.store)?;
    fs::remove_dir_all(&repo.records)?;
    let again = passed(&repo)?;
    assert!(note(&again).starts_with("miss, stored"), "{again}");
    assert_eq!(
        note(&cold).split(", key ").count(),
        note(&again).split(", key ").count()
    );
    let key_of = |said: &str| note(said).split(", key ").nth(1).map(str::to_owned);
    assert_eq!(key_of(&cold), key_of(&again));

    fs::remove_dir_all(&repo.store)?;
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
    fs::remove_dir_all(&repo.store)?;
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
        "import { expect, test } from \"bun:test\";\n\ntest(`runs in ${import.meta.dir}`, () => {\n  expect(1).toBe(1);\n});\n",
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
        let out = repo.run_with_env("verify", &[("CI", value)])?;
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
    let before = entries(&repo);
    assert!(!before.is_empty());
    let out = repo.run_with_env("verify", ci)?;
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
    let changed = repo.run_with_env("verify", ci)?;
    assert!(changed.status.success(), "{}", say(&changed));
    assert_eq!(entries(&repo), before);
    fs::remove_dir_all(&repo.store)?;
    let empty = repo.run_with_env("verify", ci)?;
    assert!(empty.status.success(), "{}", say(&empty));
    assert!(!repo.store.exists());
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
    ci_bypass(
        "store-ci",
        &ci,
        Writer::CiRun {
            workflow: ".github/workflows/ci.yml".into(),
            run_id: "5".into(),
            attempt: 1,
        },
    )
}

#[test]
fn a_hit_needs_no_tool_on_the_machine() -> Fine {
    let first = ready("store-no-tools")?;
    change(&first)?;
    passed(&first)?;
    let empty = scratch("store-no-tools-data")?;
    let second = second_worktree(&first, "store-no-tools-two")?;
    let xdg = text(empty.as_os_str().as_encoded_bytes());
    let out = second.run_with_env("verify", &[("XDG_DATA_HOME", &xdg)])?;
    let said = say(&out);
    assert!(out.status.success(), "{said}");
    assert!(note(&said).starts_with("hit"), "{said}");
    Ok(())
}

#[test]
fn a_run_with_no_change_in_its_inputs_starts_no_tool() -> Fine {
    let repo = ready("store-count")?;
    change(&repo)?;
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
            store: Some(repo.store.clone()),
        },
    };
    let starts = || fs::read_to_string(&counter).map_or(0, |text| text.lines().count());
    let cold = hard_eng::verify::run_as(&options, Writer::DeveloperMachine {}, None)?;
    assert!(cold.passed, "{cold:?}");
    assert_eq!(starts(), 1);
    let warm = hard_eng::verify::run_as(&options, Writer::DeveloperMachine {}, None)?;
    assert_eq!(starts(), 1, "a warm run must start no tool");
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

fn root_run_passes_without_store_use(repo: &Repo, why: &str) -> Fine {
    let said = passed(repo)?;
    assert!(
        note(&said).starts_with(&format!("not used ({why}")),
        "{said}"
    );
    assert!(entries(repo).is_empty());
    Ok(())
}

#[test]
fn an_input_that_cannot_be_named_means_the_job_runs_and_nothing_is_stored() -> Fine {
    let hoisted = ready("store-unnamed-layout")?;
    fs::create_dir_all(hoisted.root.join("node_modules/left-pad"))?;
    fs::write(hoisted.root.join("node_modules/left-pad/index.js"), "")?;
    change(&hoisted)?;
    root_run_passes_without_store_use(&hoisted, "left-pad in a node_modules folder is not a link")?;

    let outside = ready("store-unnamed-link")?;
    let target = scratch("store-unnamed-link-target")?.join("outside.txt");
    fs::write(&target, "x")?;
    std::os::unix::fs::symlink(&target, outside.root.join("packages/shared/outside.txt"))?;
    change(&outside)?;
    root_run_passes_without_store_use(
        &outside,
        "the link packages/shared/outside.txt points outside the project",
    )?;

    let package = ready("store-unnamed-extends")?;
    package.edit("packages/shared/tsconfig.json", |body| {
        body.replace("../../tsconfig.base.json", "@fixture/base/tsconfig.json")
    })?;
    change(&package)?;
    root_run_passes_without_store_use(
        &package,
        "packages/shared/tsconfig.json extends @fixture/base/tsconfig.json",
    )?;

    let above = ready("store-unnamed-above")?;
    let parent = above.root.parent().ok_or("no parent")?;
    fs::write(parent.join("tsconfig.json"), "{}")?;
    change(&above)?;
    root_run_passes_without_store_use(&above, "")?;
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
    let data = hard_eng::tools::data_dir_from_env()?;
    let out = repo.run_with_env(
        "verify",
        &[
            ("HOME", &text(home.as_os_str().as_encoded_bytes())),
            (
                "XDG_DATA_HOME",
                &text(
                    data.parent()
                        .ok_or("no data parent")?
                        .as_os_str()
                        .as_encoded_bytes(),
                ),
            ),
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
    ] {
        assert!(!source.contains("store"));
    }
}

#[test]
fn a_settings_file_may_hold_comments_and_trailing_commas() {
    let value = hard_eng::jsonc::parse(
        "\u{feff}{\n  // a note\n  \"extends\": \"./base\", /* more */\n  \"list\": [1, 2,],\n}\n",
    );
    assert_eq!(
        value.and_then(|value| value
            .get("extends")
            .and_then(|text| text.as_str().map(str::to_owned))),
        Some("./base".to_owned())
    );
    assert!(hard_eng::jsonc::parse("{\"a\": \"//not a comment, }\"}").is_some());
}

#[test]
fn the_store_path_has_no_part_that_starts_with_a_dot() -> Fine {
    let repo = ready("store-dotless")?;
    change(&repo)?;
    passed(&repo)?;
    for name in entries(&repo) {
        assert!(!name.starts_with('.'), "{name}");
        for file in fs::read_dir(repo.store.join(&name))? {
            let file = file?.file_name();
            assert!(!file.as_encoded_bytes().starts_with(b"."), "{file:?}");
        }
    }
    Ok(())
}
