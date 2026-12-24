mod faults;
mod scratch;
mod ws;

use faults::NONE_KNOWN;
use hard_eng::record::{Evidence, Outcome};
use scratch::scratch;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const PLANTED: &str = "token = PLANTED-not-a-real-value";
const MARK: &str = "PLANTED-";
const LODASH: &str = "lodash@4.17.20";
const JOBS: [&str; 2] = ["secrets", "packages"];

fn said(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

/// The jobs that started a tool.
fn started(out: &Output, job: &str) -> bool {
    said(out).contains(&format!("memory booking: starts, {job} project"))
}

fn has(out: &Output, passes: bool, needles: &[&str]) {
    let all = said(out);
    assert_eq!(out.status.success(), passes, "{all}");
    for needle in needles {
        assert!(all.contains(needle), "no {needle} in:\n{all}");
    }
}

fn result_of(repo: &Repo, job: &str) -> Result<Option<Outcome>, Box<dyn Error>> {
    Ok(repo.records(&JOBS)?.get(job).map(|record| record.result))
}

fn forget_records(repo: &Repo) -> Fine {
    Ok(fs::remove_dir_all(&repo.records)?)
}

fn files_below(dir: &Path, found: &mut Vec<PathBuf>) -> Fine {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files_below(&path, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}

fn entry(name: &str, version: &str) -> String {
    format!("\n    \"{name}\": [\"{name}@{version}\", \"\", {{}}, \"sha512-{name}@{version}\"],\n")
}

/// Puts packages from the registry into the lock file.
fn lock(repo: &Repo, packages: &[(&str, &str)]) -> Fine {
    let added: String = packages.iter().map(|(name, at)| entry(name, at)).collect();
    repo.edit("bun.lock", |text| {
        text.replacen(
            "  \"packages\": {\n",
            &format!("  \"packages\": {{\n{added}"),
            1,
        )
    })
}

/// The fixture project with the pinned Bun in its own data folder.
fn project(name: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    ws::link_tree(
        &ws::command::bun_dir()?,
        &repo.xdg.join("hard-eng/tools/bun"),
    )?;
    Ok(repo)
}

/// A project whose base has the packages.
fn based_on(name: &str, packages: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = project(name)?;
    lock(&repo, packages)?;
    git(&repo.root, &["commit", "-qam", "packages"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(repo)
}

fn list(repo: &Repo) -> PathBuf {
    repo.xdg.join("hard-eng/advisories")
}

fn store_list(repo: &Repo, faults: &str, age: u64) -> Fine {
    faults::store_list(&repo.xdg, faults, age)
}

fn refresh(repo: &Repo, args: &[&str]) -> Result<Output, Box<dyn Error>> {
    let mut program = ws::program()?;
    program
        .args(["packages", "refresh"])
        .args(args)
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root);
    Ok(program.output()?)
}

fn count(repo: &Repo, job: &str, field: &str) -> Result<u64, Box<dyn Error>> {
    let records = repo.records(&JOBS)?;
    let path = match &records.get(job).ok_or("no record")?.evidence {
        Evidence::ToolReport { path } | Evidence::StoreHit { path, .. } => path,
        _ => return Err("no report".into()),
    };
    let report: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    Ok(report[field].as_u64().ok_or("no count")?)
}

#[test]
fn a_new_secret_outside_every_package_blocks_and_its_text_is_nowhere() -> Fine {
    let repo = project("supply-secret")?;
    fs::create_dir_all(repo.root.join("ops"))?;
    fs::write(repo.root.join("ops/notes.txt"), format!("a\n{PLANTED}\n"))?;
    let first = repo.run("check")?;
    let line = "ops/notes.txt:2 test.planted (secrets)";
    has(&first, false, &[line]);
    assert!(started(&first, "secrets"), "{}", said(&first));
    assert_eq!(result_of(&repo, "secrets")?, Some(Outcome::Failure));
    forget_records(&repo)?;
    let second = repo.run("check")?;
    has(&second, false, &[line]);
    assert!(
        !said(&second).contains("memory booking"),
        "{}",
        said(&second)
    );
    let mut kept = Vec::new();
    files_below(&repo.records, &mut kept)?;
    files_below(&repo.xdg, &mut kept)?;
    assert!(
        kept.iter()
            .any(|file| file.ends_with("secrets.evidence.json"))
    );
    for file in kept.iter().filter(|file| !file.ends_with("bun")) {
        let bytes = fs::read(file)?;
        let is_there = bytes
            .windows(MARK.len())
            .any(|part| part == MARK.as_bytes());
        assert!(!is_there, "{}", hard_eng::git::shown(file));
    }
    for out in [&first, &second] {
        assert!(!said(out).contains(MARK), "{}", said(out));
    }
    Ok(())
}

#[test]
fn an_old_secret_on_a_line_that_the_change_does_not_touch_passes() -> Fine {
    let mut repo = project("supply-secret-old")?;
    fs::write(repo.root.join("notes.txt"), format!("{PLANTED}\nb\n"))?;
    git(&repo.root, &["add", "notes.txt"])?;
    git(&repo.root, &["commit", "-qm", "notes"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append("notes.txt", "c\n")?;
    let out = repo.run("check")?;
    has(&out, true, &["3 passed here, 0 failed"]);
    assert_eq!(result_of(&repo, "secrets")?, Some(Outcome::Success));
    assert_eq!(count(&repo, "secrets", "files")?, 1);
    Ok(())
}

#[test]
fn a_missing_scanner_is_owed_with_its_step_and_never_a_pass() -> Fine {
    let repo = project("supply-no-tool")?;
    let none = scratch("supply-no-tool-scanners")?;
    lock(&repo, &[("left-pad", "1.3.0")])?;
    store_list(&repo, NONE_KNOWN, 0)?;
    let env = [("HARD_ENG_TEST_SCANNERS", hard_eng::git::path_text(&none)?)];
    let out = repo.run_with_env("check", &env)?;
    has(
        &out,
        false,
        &[
            "secrets (no-tool) run hard-eng tools install kingfisher",
            "packages (no-tool) run hard-eng tools install osv-scanner",
        ],
    );
    assert!(repo.records(&JOBS)?.is_empty());
    Ok(())
}

#[test]
fn a_change_of_the_lock_without_a_fault_list_is_owed_until_the_refresh() -> Fine {
    let repo = project("supply-no-list")?;
    lock(&repo, &[("left-pad", "1.3.0")])?;
    let step = format!("run hard-eng packages refresh --base {}", repo.base);
    let owed = repo.run("check")?;
    has(&owed, false, &[&format!("packages (no-list) {step}")]);
    assert_eq!(result_of(&repo, "packages")?, None);

    store_list(&repo, NONE_KNOWN, 86_401)?;
    let owed = repo.run("check")?;
    has(&owed, false, &[&format!("packages (old-list) {step}")]);

    let done = refresh(&repo, &["--base", &repo.base])?;
    has(&done, true, &["1 release time"]);
    let first = repo.run("check")?;
    has(&first, true, &["hard-eng check: "]);
    assert!(started(&first, "packages"), "{}", said(&first));
    assert_eq!(result_of(&repo, "packages")?, Some(Outcome::Success));
    forget_records(&repo)?;
    let second = repo.run("check")?;
    has(&second, true, &[]);
    assert!(
        !said(&second).contains("memory booking"),
        "{}",
        said(&second)
    );
    assert_eq!(result_of(&repo, "packages")?, Some(Outcome::Success));
    Ok(())
}

#[test]
fn a_change_that_touches_no_lock_file_needs_no_list() -> Fine {
    let repo = project("supply-no-lock-change")?;
    repo.append("packages/shared/src/money.ts", "\nexport const more = 1;\n")?;
    let out = repo.run("check")?;
    has(&out, true, &[]);
    assert!(!said(&out).contains("packages ("), "{}", said(&out));
    let done = refresh(&repo, &["--base", &repo.base])?;
    has(&done, true, &["needs no fault list"]);
    assert!(!list(&repo).exists());
    Ok(())
}

#[test]
fn an_old_fault_is_counted_and_a_new_one_blocks() -> Fine {
    let repo = based_on("supply-faults", &[("lodash", "4.17.20")])?;
    let faults = format!("{LODASH} GHSA-old CWE-79\nleft-pad@1.3.0 GHSA-new CWE-79\n");
    store_list(&repo, &faults, 0)?;
    lock(&repo, &[("chalk", "4.0.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let old = repo.run("check")?;
    has(&old, true, &["packages: 1 old fault"]);
    assert_eq!(count(&repo, "packages", "old")?, 1);

    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    forget_records(&repo)?;
    let new = repo.run("check")?;
    has(
        &new,
        false,
        &["left-pad@1.3.0: GHSA-new (HIGH)", "(packages)"],
    );
    assert!(!said(&new).contains("GHSA-old"), "{}", said(&new));
    assert_eq!(result_of(&repo, "packages")?, Some(Outcome::Failure));
    Ok(())
}

#[test]
fn a_second_faulty_version_of_a_package_is_new() -> Fine {
    let repo = based_on("supply-faults-second", &[("lodash", "4.17.20")])?;
    let faults = format!("{LODASH} GHSA-old CWE-79\nlodash@4.17.21 GHSA-old CWE-79\n");
    store_list(&repo, &faults, 0)?;
    repo.edit("bun.lock", |text| {
        text.replacen(
            "  \"packages\": {\n",
            "  \"packages\": {\n    \"x/lodash\": [\"lodash@4.17.21\", \"\", {}, \"sha512-lodash@4.17.21\"],\n",
            1,
        )
    })?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let second = repo.run("check")?;
    has(&second, false, &["lodash@4.17.21: GHSA-old"]);
    let all = said(&second);
    assert!(!all.contains("lodash@4.17.20: GHSA-old"), "{all}");

    repo.edit("bun.lock", |text| {
        text.replacen(&entry("lodash", "4.17.20"), "", 1)
    })?;
    has(&repo.run("check")?, true, &["packages: 1 old fault"]);
    Ok(())
}

#[test]
fn a_young_package_blocks_and_an_unknown_release_time_is_owed() -> Fine {
    let repo = project("supply-young")?;
    store_list(&repo, NONE_KNOWN, 0)?;
    lock(&repo, &[("brand-new", "9.0.0")])?;
    let owed = repo.run("check")?;
    let step = format!("run hard-eng packages refresh --base {}", repo.base);
    has(
        &owed,
        false,
        &[&format!("packages (no-release-time) {step}")],
    );
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let young = repo.run("check")?;
    has(&young, false, &["brand-new@9.0.0: published", "(packages)"]);
    Ok(())
}

#[test]
fn a_newer_fault_list_starts_the_job_again_and_counts_without_blocking() -> Fine {
    let repo = based_on("supply-newer", &[("lodash", "4.17.20")])?;
    repo.append("packages/shared/src/money.ts", "\nexport const more = 1;\n")?;
    store_list(&repo, NONE_KNOWN, 0)?;
    let first = repo.run("check")?;
    has(&first, true, &[]);
    assert!(started(&first, "packages"), "{}", said(&first));
    assert!(!started(&repo.run("check")?, "packages"));
    store_list(&repo, &format!("{LODASH} GHSA-late CWE-79\n"), 0)?;
    let newer = repo.run("check")?;
    has(&newer, true, &["packages: 1 old fault"]);
    assert!(started(&newer, "packages"), "{}", said(&newer));
    assert!(!started(&repo.run("check")?, "packages"));
    Ok(())
}

#[test]
fn verify_counts_the_jobs_of_check_that_passed_here() -> Fine {
    let repo = project("supply-verify")?;
    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    has(&repo.run("check")?, true, &[]);
    let out = repo.run("verify")?;
    let all = said(&out);
    assert!(
        !all.contains("secrets (") && !all.contains("packages ("),
        "{all}"
    );
    store_list(&repo, NONE_KNOWN, 0)?;
    let other = said(&repo.run("verify")?);
    assert!(other.contains("packages (other-inputs)"), "{other}");
    Ok(())
}

/// Adds a script to the root `package.json`, which brings no package.
fn add_script(repo: &Repo) -> Fine {
    repo.edit("package.json", |text| {
        text.replacen('{', "{\n  \"license\": \"MIT\",", 1)
    })
}

#[test]
fn each_package_counts_as_new_when_git_ignores_the_lock() -> Fine {
    let mut repo = project("supply-ignored-lock")?;
    repo.append(".gitignore", "\nbun.lock\n")?;
    git(&repo.root, &["rm", "-q", "--cached", "bun.lock"])?;
    git(&repo.root, &["commit", "-qam", "no lock"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    lock(&repo, &[("lodash", "4.17.20")])?;
    add_script(&repo)?;
    store_list(&repo, &format!("{LODASH} GHSA-new CWE-79\n"), 0)?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    has(&repo.run("check")?, false, &["lodash@4.17.20: GHSA-new"]);
    Ok(())
}

#[test]
fn a_package_file_with_the_lock_of_the_base_needs_no_list() -> Fine {
    let repo = based_on("supply-script", &[("lodash", "4.17.20")])?;
    add_script(&repo)?;
    let none = repo.run("check")?;
    has(&none, true, &[]);
    assert!(!started(&none, "packages"), "{}", said(&none));
    assert_eq!(result_of(&repo, "packages")?, Some(Outcome::Success));
    let faults = format!("{LODASH} GHSA-old CWE-79\n");
    store_list(&repo, &faults, 86_401)?;
    has(&repo.run("check")?, true, &[]);
    store_list(&repo, &faults, 0)?;
    has(&repo.run("check")?, true, &["packages: 1 old fault"]);
    Ok(())
}

#[test]
fn the_lock_of_the_base_is_scanned_only_when_the_change_has_a_fault() -> Fine {
    let repo = based_on("supply-one-scan", &[("chalk", "4.0.0")])?;
    let starts = |out: &Output| {
        said(out)
            .matches("memory booking: starts, packages project")
            .count()
    };
    store_list(&repo, "left-pad@1.3.0 GHSA-new CWE-79\n", 0)?;
    lock(&repo, &[("lodash", "4.17.20")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let clean = repo.run("check")?;
    has(&clean, true, &[]);
    assert_eq!(starts(&clean), 1, "{}", said(&clean));
    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let faulty = repo.run("check")?;
    has(&faulty, false, &["left-pad@1.3.0: GHSA-new"]);
    assert_eq!(starts(&faulty), 2, "{}", said(&faulty));
    Ok(())
}

#[test]
fn a_new_version_that_can_be_malware_blocks_in_place_of_a_faulty_one() -> Fine {
    let repo = based_on("supply-malware", &[("lodash", "4.17.20")])?;
    for (id, kind, passes) in [
        ("GHSA-same", "CWE-79", true),
        ("MAL-same", "CWE-506", false),
    ] {
        store_list(
            &repo,
            &format!("{LODASH} {id} {kind}\nlodash@4.17.21 {id} {kind}\n"),
            0,
        )?;
        repo.edit("bun.lock", |text| {
            text.replace("lodash@4.17.20", "lodash@4.17.21")
        })?;
        has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
        has(
            &repo.run("check")?,
            passes,
            &["lodash@4.17.21"][usize::from(passes)..],
        );
    }
    Ok(())
}

#[test]
fn a_new_package_from_outside_a_registry_blocks() -> Fine {
    let repo = project("supply-outside")?;
    repo.edit("bun.lock", |text| {
        text.replacen(
            "  \"packages\": {\n",
            "  \"packages\": {\n    \"dep\": [\"dep@github:a/b#abc1234\", {}, \"a-b-abc1234\"],\n",
            1,
        )
    })?;
    store_list(&repo, NONE_KNOWN, 0)?;
    has(
        &repo.run("check")?,
        false,
        &["is not from a package registry"],
    );
    Ok(())
}

#[test]
fn a_list_file_that_does_not_match_its_record_is_owed() -> Fine {
    let repo = project("supply-cut-list")?;
    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    fs::write(list(&repo).join("osv-scalibr/npm/all.zip"), "a@1.0.0")?;
    has(&repo.run("check")?, false, &["packages (no-list)"]);
    assert_eq!(result_of(&repo, "packages")?, None);
    Ok(())
}

#[test]
fn each_package_counts_as_new_when_the_lock_of_the_base_cannot_be_read() -> Fine {
    let mut repo = project("supply-broken-base")?;
    let good = fs::read_to_string(repo.root.join("bun.lock"))?;
    fs::write(repo.root.join("bun.lock"), "no lock\n")?;
    git(&repo.root, &["commit", "-qam", "broken"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::write(repo.root.join("bun.lock"), good)?;
    lock(&repo, &[("lodash", "4.17.20")])?;
    store_list(&repo, &format!("{LODASH} GHSA-new CWE-79\n"), 0)?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    has(&repo.run("check")?, false, &["lodash@4.17.20: GHSA-new"]);
    Ok(())
}
