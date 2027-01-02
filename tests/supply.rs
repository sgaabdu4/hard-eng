mod faults;
mod scratch;
mod supply_languages;
mod ws;

use faults::NONE_KNOWN;
use hard_eng::record::{Evidence, Outcome};
use scratch::scratch;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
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

/// The lines about memory are told only on demand.
fn check(repo: &Repo) -> Result<Output, Box<dyn Error>> {
    repo.run_with_env("check", &[("HARD_ENG_STATS", "1")])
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
    ws::command::link_tools(&repo.xdg.join("hard-eng/tools"))?;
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
    let (Evidence::ToolReport { path } | Evidence::StoreHit { path, .. }) =
        &records.get(job).ok_or("no record")?.evidence;
    let report: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    Ok(report[field].as_u64().ok_or("no count")?)
}

#[test]
fn a_new_secret_outside_every_package_blocks_and_its_text_is_nowhere() -> Fine {
    let repo = project("supply-secret")?;
    fs::create_dir_all(repo.root.join("ops"))?;
    fs::write(repo.root.join("ops/notes.txt"), format!("a\n{PLANTED}\n"))?;
    let first = check(&repo)?;
    let line = "ops/notes.txt:2 test.planted (secrets)";
    has(&first, false, &[line]);
    assert!(started(&first, "secrets"), "{}", said(&first));
    assert_eq!(result_of(&repo, "secrets")?, Some(Outcome::Failure));
    forget_records(&repo)?;
    let second = check(&repo)?;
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
fn stored_rules_of_the_first_scan_that_were_cut_are_made_again() -> Fine {
    let repo = project("supply-first-rules")?;
    let note = repo.root.join("notes.txt");
    fs::write(&note, "a\n")?;
    has(&check(&repo)?, true, &[]);
    let mut kept = Vec::new();
    files_below(&repo.xdg.join("hard-eng/secret-rules"), &mut kept)?;
    let stored = kept.iter().find(|file| file.ends_with("first-rules"));
    let stored = stored.ok_or("the rules are not stored")?;
    let whole = fs::read_to_string(stored)?;
    let cut = whole.replace("betterleaks.generic-api-key", "a.b");
    assert_ne!(cut, whole);
    // A whole file of another build: its hash is right for its rules, and its rules find less.
    let (_, rules) = cut.split_once('\n').ok_or("no hash")?;
    let other = format!("{}\n{rules}", hard_eng::tools::sha256_hex(rules.as_bytes()));
    for (at, broken) in [cut.as_str(), "", "{}", &other].into_iter().enumerate() {
        fs::write(stored, broken)?;
        fs::write(&note, format!("{at}\n"))?;
        has(&check(&repo)?, true, &[]);
        assert_eq!(fs::read_to_string(stored)?, whole);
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
    let out = check(&repo)?;
    has(&out, true, &["3 passed here, 0 failed"]);
    assert_eq!(result_of(&repo, "secrets")?, Some(Outcome::Success));
    assert_eq!(count(&repo, "secrets", "files")?, 1);
    Ok(())
}

fn commit(repo: &Repo, path: &str, text: Option<&str>) -> Result<String, Box<dyn Error>> {
    let file = repo.root.join(path);
    match text {
        Some(text) => fs::write(&file, text)?,
        None => fs::remove_file(&file)?,
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", path])?;
    git(&repo.root, &["rev-parse", "HEAD"])
}

#[test]
fn a_secret_that_one_commit_adds_and_a_later_one_removes_blocks() -> Fine {
    let repo = project("supply-secret-between")?;
    let added = commit(&repo, "notes.txt", Some(&format!("a\n{PLANTED}\n")))?;
    commit(&repo, "notes.txt", Some("a\nb\n"))?;
    let line = format!(
        "notes.txt:2 test.planted in commit {}",
        added.get(..12).ok_or("short")?
    );
    has(&check(&repo)?, false, &[&line]);
    // The branch now ends in the tree of its base, so no file changed.
    commit(&repo, "notes.txt", None)?;
    has(&check(&repo)?, false, &[&line]);
    forget_records(&repo)?;
    let again = check(&repo)?;
    has(&again, false, &[&line]);
    assert!(!started(&again, "secrets"), "{}", said(&again));
    assert!(!said(&again).contains(MARK), "{}", said(&again));
    Ok(())
}

#[test]
fn an_equal_tree_with_other_commits_gets_its_own_answer() -> Fine {
    let repo = project("supply-secret-other-way")?;
    let start = git(&repo.root, &["rev-parse", "HEAD"])?;
    commit(&repo, "notes.txt", Some("a\n"))?;
    has(&check(&repo)?, true, &[]);
    git(&repo.root, &["reset", "-q", "--hard", &start])?;
    commit(&repo, "notes.txt", Some(&format!("{PLANTED}\n")))?;
    commit(&repo, "notes.txt", Some("a\n"))?;
    has(
        &check(&repo)?,
        false,
        &["notes.txt:1 test.planted in commit"],
    );
    Ok(())
}

#[test]
fn a_branch_that_takes_all_its_changes_back_is_read_and_passes() -> Fine {
    let repo = project("supply-taken-back")?;
    commit(&repo, "notes.txt", Some("a\n"))?;
    commit(&repo, "notes.txt", None)?;
    has(&check(&repo)?, true, &[]);
    assert_eq!(result_of(&repo, "secrets")?, Some(Outcome::Success));
    assert!(repo.run_with_env("verify", &[])?.status.success());
    Ok(())
}

#[test]
fn a_secret_that_a_merge_made_and_a_later_commit_removes_blocks() -> Fine {
    let repo = project("supply-secret-merge")?;
    let ours = git(&repo.root, &["rev-parse", "HEAD"])?;
    let side = commit(&repo, "side.txt", Some("a\n"))?;
    git(&repo.root, &["reset", "-q", "--hard", &ours])?;
    commit(&repo, "own.txt", Some("a\n"))?;
    git(&repo.root, &["merge", "-q", "--no-commit", &side])?;
    let merge = commit(&repo, "own.txt", Some(&format!("{PLANTED}\n")))?;
    commit(&repo, "own.txt", Some("b\n"))?;
    let line = format!(
        "own.txt:1 test.planted in commit {}",
        merge.get(..12).ok_or("short")?
    );
    has(&check(&repo)?, false, &[&line]);
    Ok(())
}

#[test]
fn a_secret_of_the_base_or_of_another_branch_is_no_finding_of_this_one() -> Fine {
    let mut repo = project("supply-secret-elsewhere")?;
    let start = git(&repo.root, &["rev-parse", "HEAD"])?;
    commit(&repo, "other.txt", Some(&format!("{PLANTED}\n")))?;
    git(&repo.root, &["update-ref", "refs/private/other", "HEAD"])?;
    git(&repo.root, &["reset", "-q", "--hard", &start])?;
    commit(&repo, "notes.txt", Some(&format!("{PLANTED}\n")))?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    commit(&repo, "notes.txt", Some(&format!("{PLANTED}\nb\n")))?;
    commit(&repo, "notes.txt", Some("c\n"))?;
    has(&check(&repo)?, true, &[]);
    Ok(())
}

/// The value of the base as one commit writes it in another line and a later one takes it out.
#[test]
fn a_secret_that_the_same_file_of_the_base_holds_is_no_finding_of_a_commit() -> Fine {
    let mut repo = project("supply-secret-base-line")?;
    let database = ["postgres://shop:hx7Kq2mVb9", "@db.example-shop.com/shop"].concat();
    let old = format!("{PLANTED}\nurl = '{database}'\n");
    commit(&repo, "notes.txt", Some(&old))?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let edited = format!("const {PLANTED};\nconst url = \"{database}\";\n");
    commit(&repo, "notes.txt", Some(&edited))?;
    commit(&repo, "notes.txt", Some("c\n"))?;
    has(&check(&repo)?, true, &[]);

    let base = repo.base.clone();
    let judged = |path: &str, text: &str, line: &str| -> Fine {
        git(&repo.root, &["reset", "-q", "--hard", &base])?;
        commit(&repo, path, Some(text))?;
        commit(&repo, path, Some("c\n"))?;
        has(&check(&repo)?, false, &[line]);
        Ok(())
    };
    let longer = format!("const {PLANTED}-2;\n");
    let other = format!("url = '{}'\n", database.replace("hx7", "hx8"));
    let planted = "notes.txt:1 test.planted in commit";
    judged("notes.txt", &longer, planted)?;
    judged(
        "notes.txt",
        &other,
        "notes.txt:1 hard-eng.database-address in commit",
    )?;
    judged("new.txt", &edited, "new.txt:1 test.planted in commit")
}

#[test]
fn a_packed_file_of_a_commit_is_named_with_it_and_each_state_has_its_own_limit() -> Fine {
    let repo = project("supply-packed-commit")?;
    let bytes = [b"7z\xbc\xaf\x27\x1c".as_slice(), b"\0\x04abc"].concat();
    fs::write(repo.root.join("data.7z"), bytes)?;
    let closed = commit(&repo, "other.txt", Some("a\n"))?;
    commit(&repo, "data.7z", None)?;
    let line = format!(
        "data.7z is packed in a form that the program cannot open, so the secret check cannot read it in commit {}, which a push still sends: rewrite that commit",
        closed.get(..12).ok_or("short")?
    );
    has(&check(&repo)?, false, &[&line]);

    git(&repo.root, &["reset", "-q", "--hard", &repo.base])?;
    let zeros = vec![b'a'; 12_000_000];
    for count in 0..6 {
        let file = fs::File::create(repo.root.join("big.gz"))?;
        let mut packed = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        packed.write_all(&zeros)?;
        packed.write_all(format!("{count}\n").as_bytes())?;
        packed.finish()?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-qm", "big"])?;
    }
    has(&check(&repo)?, true, &[]);
    Ok(())
}

#[test]
fn a_setting_of_the_clone_for_paths_hides_no_commit_of_a_project_in_a_folder() -> Fine {
    let mut repo = project("supply-secret-relative")?;
    let top = repo.root.with_file_name("repository");
    fs::remove_dir_all(repo.root.join(".git"))?;
    fs::create_dir(&top)?;
    fs::rename(&repo.root, top.join("web"))?;
    repo.root = top.join("web");
    git(&top, &["init", "-q"])?;
    git(&top, &["add", "-A"])?;
    git(&top, &["commit", "-qm", "base"])?;
    repo.base = git(&top, &["rev-parse", "HEAD"])?;
    git(&top, &["config", "diff.relative", "true"])?;
    commit(&repo, "notes.txt", Some(&format!("{PLANTED}\n")))?;
    commit(&repo, "notes.txt", Some("a\n"))?;
    let line = "notes.txt:1 test.planted in commit";
    has(&check(&repo)?, false, &[line]);
    Ok(())
}

#[test]
fn a_commit_of_a_shared_branch_is_not_asked_to_be_written_again() -> Fine {
    let mut repo = project("supply-secret-shared")?;
    let start = repo.base.clone();
    let settings =
        |branch: &str| format!("{{\"schema_version\": 1, \"base_branch\": \"{branch}\"}}\n");
    let named = commit(&repo, "hard-eng.json", Some(&settings("integration")))?;
    git(&repo.root, &["reset", "-q", "--hard", &start])?;
    let point = |root: &Path, name: &str| {
        let name = format!("refs/remotes/origin/{name}");
        git(root, &["update-ref", &name, "HEAD"]).map(|_| ())
    };
    let found = "notes.txt:1 test.planted in commit";
    let brings = |repo: &Repo| -> Fine {
        commit(repo, "notes.txt", Some(&format!("{PLANTED}\n")))?;
        commit(repo, "notes.txt", Some("a\n"))?;
        point(&repo.root, "task")?;
        point(&repo.root, "integration")
    };
    brings(&repo)?;
    let own = check(&repo)?;
    has(
        &own,
        false,
        &[found, "`base_branch` in the hard-eng.json of that branch"],
    );
    // The change cannot excuse itself, neither with a file nor with a commit.
    fs::write(repo.root.join("hard-eng.json"), settings("task"))?;
    has(&check(&repo)?, false, &[found]);
    commit(&repo, "hard-eng.json", Some(&settings("task")))?;
    has(&check(&repo)?, false, &[found]);
    point(&repo.root, "develop")?;
    has(&check(&repo)?, true, &[]);
    git(
        &repo.root,
        &["update-ref", "-d", "refs/remotes/origin/develop"],
    )?;

    git(&repo.root, &["reset", "-q", "--hard", &named])?;
    repo.base = named;
    brings(&repo)?;
    has(&check(&repo)?, true, &[]);
    // A commit after the shared one is judged as before.
    commit(&repo, "notes.txt", Some(&format!("b\n{PLANTED}\n")))?;
    commit(&repo, "notes.txt", Some("b\n"))?;
    let later = check(&repo)?;
    has(&later, false, &["notes.txt:2 test.planted in commit"]);
    assert!(!said(&later).contains(found), "{}", said(&later));
    Ok(())
}

#[test]
fn a_secret_that_is_staged_and_repaired_only_in_the_file_blocks() -> Fine {
    let repo = project("supply-secret-staged")?;
    let note = repo.root.join("notes.txt");
    fs::write(&note, format!("a\n{PLANTED}\n"))?;
    git(&repo.root, &["add", "notes.txt"])?;
    fs::write(&note, "a\nb\n")?;
    let staged = "notes.txt:2 test.planted in the staged text, which the next commit takes";
    let first = check(&repo)?;
    has(&first, false, &[staged]);
    assert!(!said(&first).contains(MARK), "{}", said(&first));
    forget_records(&repo)?;
    let again = check(&repo)?;
    has(&again, false, &[staged]);
    assert!(!started(&again, "secrets"), "{}", said(&again));
    // The commit now holds it, and the file does not.
    git(&repo.root, &["commit", "-qm", "notes"])?;
    let head = git(&repo.root, &["rev-parse", "HEAD"])?;
    let line = format!(
        "notes.txt:2 test.planted in commit {}",
        head.get(..12).ok_or("short")?
    );
    has(&check(&repo)?, false, &[&line]);
    git(&repo.root, &["add", "notes.txt"])?;
    has(&check(&repo)?, false, &[&line]);
    git(&repo.root, &["commit", "-q", "--amend", "--no-edit"])?;
    has(&check(&repo)?, true, &[]);
    Ok(())
}

#[test]
fn a_secret_that_is_staged_and_then_deleted_in_the_folder_blocks() -> Fine {
    let repo = project("supply-secret-staged-gone")?;
    let note = repo.root.join("notes.txt");
    fs::write(&note, format!("{PLANTED}\n"))?;
    git(&repo.root, &["add", "notes.txt"])?;
    fs::remove_file(&note)?;
    has(
        &check(&repo)?,
        false,
        &["notes.txt:1 test.planted in the staged text"],
    );
    git(&repo.root, &["add", "-A"])?;
    has(&check(&repo)?, true, &[]);
    Ok(())
}

#[test]
fn a_secret_file_that_git_ignores_later_and_that_stays_on_the_disk_blocks() -> Fine {
    let repo = project("supply-secret-ignored")?;
    let added = commit(&repo, "local.env", Some(&format!("{PLANTED}\n")))?;
    git(&repo.root, &["rm", "-q", "--cached", "local.env"])?;
    repo.append(".gitignore", "local.env\n")?;
    git(&repo.root, &["add", ".gitignore"])?;
    git(&repo.root, &["commit", "-qm", "ignore"])?;
    assert!(repo.root.join("local.env").exists());
    let line = format!(
        "local.env:1 test.planted in commit {}",
        added.get(..12).ok_or("short")?
    );
    has(&check(&repo)?, false, &[&line]);
    Ok(())
}

#[test]
fn a_staged_secret_in_a_repository_with_no_commit_blocks() -> Fine {
    let repo = project("supply-secret-first")?;
    fs::remove_dir_all(repo.root.join(".git"))?;
    git(&repo.root, &["init", "-q"])?;
    let note = repo.root.join("notes.txt");
    fs::write(&note, format!("{PLANTED}\n"))?;
    git(&repo.root, &["add", "-A"])?;
    fs::write(&note, "a\n")?;
    let base = ["--base", "4b825dc642cb6eb9a060e54bf8d69288fbee4904"];
    let mut program = ws::program()?;
    program
        .arg("check")
        .args(base)
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root);
    let out = program.output()?;
    has(
        &out,
        false,
        &["notes.txt:1 test.planted in the staged text"],
    );
    assert!(!said(&out).contains("bad revision"), "{}", said(&out));
    Ok(())
}

#[test]
fn a_staged_text_that_the_file_or_the_base_holds_too_is_told_one_time() -> Fine {
    let mut repo = project("supply-secret-staged-twice")?;
    let note = repo.root.join("notes.txt");
    repo.base = commit(&repo, "notes.txt", Some(&format!("{PLANTED}\n")))?;
    // The base holds the old secret, and the folder holds the first new one.
    fs::write(&note, format!("{PLANTED}\n{PLANTED} 2\n"))?;
    git(&repo.root, &["add", "notes.txt"])?;
    fs::write(&note, format!("{PLANTED}\n{PLANTED} 2\nc\n"))?;
    let out = check(&repo)?;
    has(&out, false, &["notes.txt:2 test.planted (secrets)"]);
    assert!(!said(&out).contains("staged text"), "{}", said(&out));
    fs::write(&note, "c\n")?;
    git(&repo.root, &["reset", "-q"])?;
    has(&check(&repo)?, true, &[]);
    Ok(())
}

/// The last commit of the merged branch has no parent in this clone, as `git fetch --depth` leaves them.
fn merged(name: &str, texts: &[&str]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = project(name)?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    for text in texts {
        commit(&repo, "notes.txt", Some(text))?;
    }
    let edge = git(&repo.root, &["rev-parse", "HEAD"])?;
    git(&repo.root, &["reset", "-q", "--hard", &repo.base])?;
    git(
        &repo.root,
        &["merge", "-q", "--no-ff", "-m", "merge", &edge],
    )?;
    fs::write(repo.root.join(".git/shallow"), format!("{edge}\n"))?;
    Ok(repo)
}

#[test]
fn a_clone_that_lacks_a_commit_of_the_branch_is_refused_and_one_that_lacks_older_ones_is_not()
-> Fine {
    let secret = format!("{PLANTED}\n");
    let lacking = merged("supply-shallow", &[&secret, "a\n", "b\n"])?;
    let step = "git fetch --unshallow";
    has(&check(&lacking)?, false, &["this clone lacks", step]);
    fs::remove_file(lacking.root.join(".git/shallow"))?;
    has(&check(&lacking)?, false, &["notes.txt:1 test.planted in"]);
    let whole = merged("supply-shallow-whole", &["a\n"])?;
    has(&check(&whole)?, true, &[]);
    Ok(())
}

#[test]
fn an_earlier_commit_answers_only_for_the_secrets_that_it_brought() -> Fine {
    let mut repo = project("supply-secret-brought")?;
    git(&repo.root, &["config", "log.showSignature", "true"])?;
    let old = format!("{PLANTED}\nold\n");
    commit(&repo, "back.txt", Some(&old))?;
    commit(&repo, "moved.txt", Some(&old))?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    // Taken out, put back beside another line, and taken out again.
    commit(&repo, "back.txt", Some("old\n"))?;
    commit(&repo, "back.txt", Some(&format!("{PLANTED}\nother\n")))?;
    commit(&repo, "back.txt", Some("old\n"))?;
    git(&repo.root, &["mv", "moved.txt", "new.txt"])?;
    git(&repo.root, &["commit", "-qm", "moved"])?;
    commit(&repo, "new.txt", Some("old\n"))?;
    let path = ["cd /ho", "me/marla/projects/shop\n"].concat();
    commit(&repo, "SUPPORT.md", Some(&path))?;
    commit(&repo, "SUPPORT.md", Some("cd shop\n"))?;
    has(&check(&repo)?, true, &[]);

    let brought = commit(&repo, "notes.txt", Some(&format!("{PLANTED}\n")))?;
    let kept = commit(&repo, "notes.txt", Some(&format!("{PLANTED}\nb\n")))?;
    commit(&repo, "notes.txt", Some("b\n"))?;
    let out = check(&repo)?;
    let short = |id: &str| id.get(..12).unwrap_or_default().to_owned();
    has(&out, false, &[&format!("in commit {}", short(&brought))]);
    assert!(!said(&out).contains(&short(&kept)), "{}", said(&out));
    Ok(())
}

#[test]
fn a_file_that_took_the_place_of_a_submodule_is_read_in_each_commit() -> Fine {
    let mut repo = project("supply-submodule")?;
    let link = format!("160000,{},vendor", "1".repeat(40));
    git(&repo.root, &["update-index", "--add", "--cacheinfo", &link])?;
    git(&repo.root, &["commit", "-qm", "submodule"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    git(&repo.root, &["rm", "-q", "--cached", "vendor"])?;
    let brought = commit(&repo, "vendor", Some(&format!("{PLANTED}\n")))?;
    commit(&repo, "vendor", Some("b\n"))?;
    let short = brought.get(..12).unwrap_or_default();
    has(&check(&repo)?, false, &[&format!("in commit {short}")]);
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
    let owed = check(&repo)?;
    has(&owed, false, &[&format!("packages (no-list) {step}")]);
    assert_eq!(result_of(&repo, "packages")?, None);

    store_list(&repo, NONE_KNOWN, 86_401)?;
    let owed = check(&repo)?;
    has(&owed, false, &[&format!("packages (old-list) {step}")]);

    let done = refresh(&repo, &["--base", &repo.base])?;
    has(&done, true, &["1 release time"]);
    let first = check(&repo)?;
    has(&first, true, &["hard-eng check: "]);
    assert!(started(&first, "packages"), "{}", said(&first));
    assert_eq!(result_of(&repo, "packages")?, Some(Outcome::Success));
    forget_records(&repo)?;
    let second = check(&repo)?;
    has(&second, true, &[]);
    assert!(
        !said(&second).contains("memory booking"),
        "{}",
        said(&second)
    );
    assert_eq!(result_of(&repo, "packages")?, Some(Outcome::Success));
    Ok(())
}

/// A project in a folder of its own, with one package from the registry.
fn inner(repo: &Repo, packages: &[(&str, &str)]) -> Fine {
    let folder = repo.root.join("e2e");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("package.json"), "{ \"name\": \"e2e\" }\n")?;
    let added: String = packages.iter().map(|(name, at)| entry(name, at)).collect();
    let text = format!(
        "{{\n  \"lockfileVersion\": 1,\n  \"workspaces\": {{ \"\": {{ \"name\": \"e2e\" }} }},\n  \"packages\": {{\n{added}  }}\n}}\n"
    );
    Ok(fs::write(folder.join("bun.lock"), text)?)
}

#[test]
fn a_faulty_package_in_the_lock_of_an_inner_folder_blocks() -> Fine {
    let mut repo = project("supply-inner-lock")?;
    inner(&repo, &[("left-pad", "1.3.0")])?;
    let base = ["--base", &repo.base.clone()];
    has(&check(&repo)?, false, &["packages (no-list) run"]);
    store_list(&repo, "left-pad@1.3.0 GHSA-inner CWE-79\n", 0)?;
    has(&refresh(&repo, &base)?, true, &["1 release time stored"]);
    let found = check(&repo)?;
    has(
        &found,
        false,
        &[
            "e2e/bun.lock:6 left-pad@1.3.0: GHSA-inner (HIGH)",
            "(packages)",
        ],
    );
    // Four of the root and this one.
    assert_eq!(count(&repo, "packages", "packages")?, 5);

    // The fault is old once the base has it, and a clean root hides nothing new.
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "inner"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    inner(&repo, &[("left-pad", "1.3.0"), ("chalk", "4.0.0")])?;
    has(&check(&repo)?, false, &["packages (no-release-time) run"]);
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    forget_records(&repo)?;
    has(&check(&repo)?, true, &["packages: 1 old fault"]);
    // The lock of the root is read too: a fault in it can be new although it did not change.
    assert_eq!(count(&repo, "packages", "packages")?, 6);
    inner(&repo, &[("left-pad", "1.3.0"), ("brand-new", "9.0.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    has(
        &check(&repo)?,
        false,
        &["e2e/bun.lock", "brand-new@9.0.0: published"],
    );
    Ok(())
}

#[test]
fn an_inner_lock_that_cannot_be_read_is_named_and_a_removed_one_passes() -> Fine {
    let mut repo = project("supply-inner-broken")?;
    inner(&repo, &[])?;
    has(&check(&repo)?, true, &[]);
    fs::write(repo.root.join("e2e/bun.lock"), "{ \"packages\": 1 }\n")?;
    has(&check(&repo)?, false, &["in e2e: "]);
    inner(&repo, &[])?;
    fs::write(repo.root.join("e2e/bun.lockb"), "a\0b")?;
    has(&check(&repo)?, true, &[]);
    fs::remove_file(repo.root.join("e2e/bun.lock"))?;
    has(
        &check(&repo)?,
        false,
        &["in e2e: bun.lockb is a binary lock"],
    );
    fs::remove_file(repo.root.join("e2e/bun.lockb"))?;
    inner(&repo, &[("left-pad", "1.3.0")])?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "inner"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::remove_dir_all(repo.root.join("e2e"))?;
    has(&check(&repo)?, true, &[]);
    // A lock in the folder of an installed package is no lock of this project.
    fs::create_dir_all(repo.root.join("e2e/node_modules/a"))?;
    fs::write(repo.root.join("e2e/node_modules/a/bun.lock"), "{")?;
    has(&check(&repo)?, true, &[]);
    Ok(())
}

#[test]
fn a_change_that_touches_no_lock_file_needs_no_list_here_and_the_refresh_gets_one() -> Fine {
    let repo = project("supply-no-lock-change")?;
    repo.append("packages/shared/src/money.ts", "\nexport const more = 1;\n")?;
    let out = check(&repo)?;
    has(&out, true, &[]);
    assert!(!said(&out).contains("packages ("), "{}", said(&out));
    let done = refresh(&repo, &["--base", &repo.base])?;
    has(&done, true, &["the list of known faults is stored"]);
    let names = |list: &Path| list.join("npm.json").is_file();
    assert!(names(&list(&repo)) && !list(&repo).join("pypi.json").exists());
    let now = check(&repo)?;
    has(&now, true, &[]);
    assert!(started(&now, "packages"), "{}", said(&now));
    Ok(())
}

#[test]
fn a_lock_that_only_loses_packages_needs_no_list() -> Fine {
    let two = [("left-pad", "1.3.0"), ("lodash", "4.17.21")];
    let repo = based_on("supply-lost-package", &two)?;
    repo.edit("bun.lock", |text| {
        text.replace(&entry("lodash", "4.17.21"), "")
    })?;
    let out = check(&repo)?;
    has(&out, true, &[]);
    assert_eq!(result_of(&repo, "packages")?, Some(Outcome::Success));
    lock(&repo, &[("chalk", "4.0.0")])?;
    has(&check(&repo)?, false, &["packages (no-list) run"]);
    Ok(())
}

#[test]
fn a_lock_that_only_loses_a_package_of_another_registry_needs_no_list() -> Fine {
    let mut repo = based_on("supply-lost-private", &[("left-pad", "1.3.0")])?;
    let private = |name: &str, host: &str| {
        let at = format!("https://{host}/{name}/-/{name}-1.0.0.tgz");
        entry(name, "1.0.0").replace("\"\"", &format!("\"{at}\""))
    };
    let put = |old: &str, new: &str| repo.edit("bun.lock", |text| text.replacen(old, new, 1));
    let (one, two) = (
        private("own-one", "npm.shop.test"),
        private("own-two", "npm.shop.test"),
    );
    let head = "  \"packages\": {\n";
    put(head, &format!("{head}{one}{two}"))?;
    git(&repo.root, &["commit", "-qam", "private packages"])?;
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&two, "")?;
    repo.base = base;
    has(&check(&repo)?, true, &[]);
    let put = |old: &str, new: &str| repo.edit("bun.lock", |text| text.replacen(old, new, 1));
    // The same name on another host is another package, also with an equal hash.
    let public = entry("own-one", "1.0.0");
    for new in [private("own-one", "npm.other.test"), public] {
        put(&one, &new)?;
        has(&check(&repo)?, false, &["packages (no-list) run"]);
        put(&new, &one)?;
    }
    Ok(())
}

#[test]
fn an_old_fault_is_counted_and_a_new_one_blocks() -> Fine {
    let repo = based_on("supply-faults", &[("lodash", "4.17.20")])?;
    let faults = format!("{LODASH} GHSA-old CWE-79\nleft-pad@1.3.0 GHSA-new CWE-79\n");
    store_list(&repo, &faults, 0)?;
    lock(&repo, &[("chalk", "4.0.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let old = check(&repo)?;
    has(&old, true, &["packages: 1 old fault"]);
    assert_eq!(count(&repo, "packages", "old")?, 1);

    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    forget_records(&repo)?;
    let new = check(&repo)?;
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
fn one_run_names_each_faulty_package_and_the_release_that_fixes_it() -> Fine {
    let repo = project("supply-all-faults")?;
    lock(&repo, &[("left-pad", "1.3.0"), ("lodash", "4.17.20")])?;
    let faults = format!("{LODASH} GHSA-one CWE-79\nleft-pad@1.3.0 GHSA-two CWE-79\n");
    store_list(&repo, &faults, 0)?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    has(
        &check(&repo)?,
        false,
        &[
            "lodash@4.17.20: GHSA-one (HIGH), fixed in 99.0.0",
            "left-pad@1.3.0: GHSA-two (HIGH), fixed in 99.0.0",
        ],
    );
    Ok(())
}

/// The scanner of the tests, with a list in the form of the real one and a report for each lock.
const SCANNER_OF_PARTS: &str = r#"#!/bin/sh
list=$OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY/osv-scalibr/npm/all.zip
case " $* " in
*" --download-offline-databases "*)
    mkdir -p "$(dirname "$list")"
    cp "$HOME/all.zip" "$list"
    exit 1
    ;;
esac
unzip -Z1 "$list" | tr '\n' ' ' >> "$HOME/read"
echo >> "$HOME/read"
export OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY=$PWD/plain
mkdir -p "$PWD/plain/osv-scalibr/npm"
unzip -p "$list" | sed -n 's/.*"line":"\([^"]*\)".*/\1/p' > "$PWD/plain/osv-scalibr/npm/all.zip"
[ -f "$HOME/no-fault" ] && echo 'a@1.0.0 X CWE-1' > "$PWD/plain/osv-scalibr/npm/all.zip"
of() {
    report=$(cd "$1" && "$HOME/plain-scanner")
    report=${report#'{"results":[{"packages":['}
    # The real one lists the packages of the project too.
    own='{"package":{"name":"@fixture/shared","version":"workspace:packages/shared","ecosystem":"npm"}},'
    [ -f "$HOME/unknown" ] && [ "$(unzip -Z1 "$list" | wc -l)" -lt 6 ] &&
        own=$own'{"package":{"name":"read-in-another-way","version":"1.0.0","ecosystem":"npm"}},'
    [ "$1" = "$PWD" ] || own=
    printf '{"source":{"path":"%s/bun.lock"},"packages":[%s%s' "$1" "$own" "${report%']}'}"
}
printf '{"results":['
of "$PWD"
case " $* " in *" --lockfile=probe/bun.lock "*) printf ,; of "$PWD/probe" ;; esac
printf ']}'
exit "$(cat "$HOME/code" 2>/dev/null || echo 1)"
"#;

#[test]
fn a_scan_reads_only_the_part_of_the_list_that_names_the_packages() -> Fine {
    let repo = project("supply-part")?;
    let home = scratch("supply-part-home")?;
    let known = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scanners");
    for tool in ["bun", "kingfisher"] {
        symlink(known.join(tool), home.join(tool))?;
    }
    symlink(known.join("osv-scanner"), home.join("plain-scanner"))?;
    fs::write(home.join("osv-scanner"), SCANNER_OF_PARTS)?;
    fs::set_permissions(home.join("osv-scanner"), fs::Permissions::from_mode(0o755))?;
    let mut zip = zip::ZipWriter::new(fs::File::create(home.join("all.zip"))?);
    for (file, package, version) in [
        ("known.json", "flatmap-stream", "0.1.1"),
        ("one.json", "lodash", "4.17.20"),
        ("two.json", "left-pad", "1.3.0"),
        ("three.json", "lodash", "3.0.0"),
        ("four.json", "chalk", "4.0.0"),
        ("five.json", "dep", "9.0.0"),
    ] {
        zip.start_file(file, zip::write::SimpleFileOptions::default())?;
        writeln!(
            zip,
            r#"{{"line":"{package}@{version} GHSA-{package} CWE-79","affected":[{{"package":{{"ecosystem":"npm","name":"{package}"}}}}]}}"#
        )?;
    }
    zip.finish()?;
    let folder = hard_eng::git::path_text(&home)?;
    let env = [("HARD_ENG_TEST_SCANNERS", folder), ("HOME", folder)];
    lock(&repo, &[("lodash", "4.17.20")])?;
    let mut program = ws::program()?;
    let refreshed = program
        .args(["packages", "refresh", "--base", &repo.base])
        .env("XDG_DATA_HOME", &repo.xdg)
        .envs(env)
        .current_dir(&repo.root)
        .output()?;
    has(&refreshed, true, &["1 release time"]);
    let read = || fs::read_to_string(home.join("read"));
    assert_eq!(read()?.lines().count(), 1, "the scan that proves the list");
    let found = repo.run_with_env("check", &env)?;
    has(&found, false, &["lodash@4.17.20: GHSA-lodash (HIGH)"]);
    assert!(!said(&found).contains("flatmap-stream"), "{}", said(&found));
    assert_eq!(count(&repo, "packages", "old")?, 0);
    let parts = read()?;
    let parts: Vec<&str> = parts.lines().skip(1).collect();
    // The packages of the fixture have no record.
    assert_eq!(parts, ["known.json one.json three.json ", "known.json "]);

    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    fs::write(home.join("no-fault"), "")?;
    let silent = repo.run_with_env("check", &env)?;
    has(&silent, false, &["does not name the known bad package"]);

    // An index that the program did not make for this list is made again.
    let index = list(&repo).join("npm-names.json");
    let whole = fs::read(&index)?;
    fs::write(&index, "{}")?;
    fs::remove_file(home.join("no-fault"))?;
    has(
        &repo.run_with_env("check", &env)?,
        false,
        &["GHSA-lodash", "GHSA-left-pad"],
    );
    let part = "known.json one.json two.json three.json ";
    assert!(read()?.lines().any(|names| names == part));
    assert_eq!(fs::read(&index)?, whole);

    // A code that says that the scan broke is no answer, whatever the report says.
    lock(&repo, &[("ms", "2.1.3")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    fs::write(home.join("code"), "127")?;
    let broken = repo.run_with_env("check", &env)?;
    has(&broken, false, &["scan failed with exit code 127"]);
    fs::remove_file(home.join("code"))?;

    lock(&repo, &[("chalk", "4.0.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    // The scanner reads the lock in another way than the program: only the whole list can judge.
    fs::write(home.join("unknown"), "")?;
    let all = "known.json one.json two.json three.json four.json five.json ";
    assert!(!read()?.lines().skip(1).any(|names| names == all));
    has(&repo.run_with_env("check", &env)?, false, &["GHSA-chalk"]);
    assert!(read()?.lines().skip(1).any(|names| names == all));
    fs::remove_file(home.join("unknown"))?;

    // A package from outside a registry is named by the scanner too.
    repo.edit("bun.lock", |text| {
        text.replacen(
            "  \"packages\": {\n",
            "  \"packages\": {\n    \"dep\": [\"dep@github:a/b#abc1234\", {}, \"a-b-abc1234\"],\n",
            1,
        )
    })?;
    let scans = read()?.lines().count();
    repo.run_with_env("check", &env)?;
    let last = read()?;
    assert!(last.lines().skip(scans).any(|names| names == all), "{last}");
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
    let second = check(&repo)?;
    has(&second, false, &["lodash@4.17.21: GHSA-old"]);
    let all = said(&second);
    assert!(!all.contains("lodash@4.17.20: GHSA-old"), "{all}");

    repo.edit("bun.lock", |text| {
        text.replacen(&entry("lodash", "4.17.20"), "", 1)
    })?;
    has(&check(&repo)?, true, &["packages: 1 old fault"]);
    Ok(())
}

#[test]
fn a_young_package_blocks_and_an_unknown_release_time_is_owed() -> Fine {
    let repo = project("supply-young")?;
    store_list(&repo, NONE_KNOWN, 0)?;
    lock(&repo, &[("brand-new", "9.0.0")])?;
    let owed = check(&repo)?;
    let step = format!("run hard-eng packages refresh --base {}", repo.base);
    has(
        &owed,
        false,
        &[&format!("packages (no-release-time) {step}")],
    );
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let young = check(&repo)?;
    has(&young, false, &["brand-new@9.0.0: published", "(packages)"]);

    // The parts of one package for each platform are one finding. Another version is its own, and so is a stranger with the same one.
    let parts =
        ["linux-arm64", "linux-x64", "darwin-arm64"].map(|part| format!("brand-new-{part}"));
    let all: Vec<(&str, &str)> = parts
        .iter()
        .map(|name| (name.as_str(), "9.0.0"))
        .chain([("brand-new-too", "9.1.0"), ("stranger", "9.0.0")])
        .collect();
    lock(&repo, &all)?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let young = said(&check(&repo)?);
    let lines: Vec<&str> = young
        .lines()
        .filter(|line| line.contains(": published"))
        .collect();
    let named = "brand-new@9.0.0 (also brand-new-darwin-arm64, brand-new-linux-arm64, brand-new-linux-x64): published";
    assert_eq!(lines.len(), 3, "{young}");
    assert!(lines.iter().any(|line| line.contains(named)), "{young}");
    assert!(
        lines
            .iter()
            .any(|line| line.contains(" brand-new-too@9.1.0: published")),
        "{young}"
    );
    Ok(())
}

#[test]
fn a_newer_fault_list_starts_the_job_again_and_counts_without_blocking() -> Fine {
    let repo = based_on("supply-newer", &[("lodash", "4.17.20")])?;
    repo.append("packages/shared/src/money.ts", "\nexport const more = 1;\n")?;
    store_list(&repo, NONE_KNOWN, 0)?;
    let first = check(&repo)?;
    has(&first, true, &[]);
    assert!(started(&first, "packages"), "{}", said(&first));
    assert!(!started(&check(&repo)?, "packages"));
    store_list(&repo, &format!("{LODASH} GHSA-late CWE-79\n"), 0)?;
    let newer = check(&repo)?;
    has(&newer, true, &["packages: 1 old fault"]);
    assert!(started(&newer, "packages"), "{}", said(&newer));
    assert!(!started(&check(&repo)?, "packages"));
    Ok(())
}

/// Each scanner ends only when the other one has started.
#[test]
fn the_two_scans_run_side_by_side() -> Fine {
    let repo = project("supply-together")?;
    let scanners = scratch("supply-together-scanners")?;
    let known = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scanners");
    for (own, other) in [("kingfisher", "osv-scanner"), ("osv-scanner", "kingfisher")] {
        let script = format!(
            "#!/bin/sh\ntouch \"$HOME/{own}.on\"\nfor _ in $(seq 100); do\n[ -f \"$HOME/{other}.on\" ] && exec {}/{own} \"$@\"\nsleep 0.1\ndone\nexit 9\n",
            hard_eng::git::path_text(&known)?
        );
        fs::write(scanners.join(own), script)?;
        fs::set_permissions(scanners.join(own), fs::Permissions::from_mode(0o755))?;
    }
    for tool in ["bun", "fallow"] {
        symlink(known.join(tool), scanners.join(tool))?;
    }
    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let folder = hard_eng::git::path_text(&scanners)?;
    let env = [("HARD_ENG_TEST_SCANNERS", folder), ("HOME", folder)];
    has(&repo.run_with_env("check", &env)?, true, &[]);
    Ok(())
}

#[test]
fn a_run_that_stops_at_the_packages_keeps_the_answer_about_secrets() -> Fine {
    let repo = project("supply-stopped")?;
    let scanners = scratch("supply-stopped-scanners")?;
    let known = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scanners");
    fs::copy(known.join("kingfisher"), scanners.join("kingfisher"))?;
    fs::write(scanners.join("osv-scanner"), "a program that cannot start")?;
    lock(&repo, &[("left-pad", "1.3.0")])?;
    store_list(&repo, NONE_KNOWN, 0)?;
    let env = [
        (
            "HARD_ENG_TEST_SCANNERS",
            hard_eng::git::path_text(&scanners)?,
        ),
        ("HARD_ENG_STATS", "1"),
    ];
    let first = repo.run_with_env("check", &env)?;
    has(&first, false, &["secrets (run-stopped)"]);
    assert!(started(&first, "secrets"), "{}", said(&first));
    let second = repo.run_with_env("check", &env)?;
    has(&second, false, &[]);
    assert!(!started(&second, "secrets"), "{}", said(&second));
    Ok(())
}

#[test]
fn a_newer_list_blocks_no_change_of_a_project_whose_lock_git_ignores() -> Fine {
    let mut repo = project("supply-ignored-newer")?;
    lock(&repo, &[("lodash", "4.17.20")])?;
    repo.append(".gitignore", "\nbun.lock\n")?;
    git(&repo.root, &["rm", "-q", "--cached", "bun.lock"])?;
    git(&repo.root, &["commit", "-qam", "no lock"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append("packages/shared/src/money.ts", "\nexport const more = 1;\n")?;
    store_list(&repo, &format!("{LODASH} GHSA-old CWE-79\n"), 0)?;
    has(&check(&repo)?, true, &["packages: 1 old fault"]);
    has(&check(&repo)?, true, &[]);
    Ok(())
}

#[test]
fn verify_counts_the_jobs_of_check_that_passed_here() -> Fine {
    let repo = project("supply-verify")?;
    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    has(&check(&repo)?, true, &[]);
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
    has(&check(&repo)?, false, &["lodash@4.17.20: GHSA-new"]);
    Ok(())
}

#[test]
fn a_package_file_with_the_lock_of_the_base_needs_no_list() -> Fine {
    let repo = based_on("supply-script", &[("lodash", "4.17.20")])?;
    add_script(&repo)?;
    let none = check(&repo)?;
    has(&none, true, &[]);
    assert!(!started(&none, "packages"), "{}", said(&none));
    assert_eq!(result_of(&repo, "packages")?, Some(Outcome::Success));
    let faults = format!("{LODASH} GHSA-old CWE-79\n");
    store_list(&repo, &faults, 86_401)?;
    has(&check(&repo)?, true, &[]);
    store_list(&repo, &faults, 0)?;
    has(&check(&repo)?, true, &["packages: 1 old fault"]);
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
    let clean = check(&repo)?;
    has(&clean, true, &[]);
    assert_eq!(starts(&clean), 1, "{}", said(&clean));
    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    let faulty = check(&repo)?;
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
            &check(&repo)?,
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
    has(&check(&repo)?, false, &["is not from a package registry"]);
    Ok(())
}

#[test]
fn a_list_file_that_does_not_match_its_record_is_owed() -> Fine {
    let repo = project("supply-cut-list")?;
    lock(&repo, &[("left-pad", "1.3.0")])?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    fs::write(list(&repo).join("osv-scalibr/npm/all.zip"), "a@1.0.0")?;
    has(&check(&repo)?, false, &["packages (no-list)"]);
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
    has(&check(&repo)?, false, &["lodash@4.17.20: GHSA-new"]);
    Ok(())
}

type Entries<'a> = [(&'a str, &'a [u8])];

fn zipped(
    members: &Entries<'_>,
    method: zip::CompressionMethod,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in members {
        let options = zip::write::SimpleFileOptions::default().compression_method(method);
        zip.start_file(*name, options)?;
        zip.write_all(content)?;
    }
    Ok(zip.finish()?.into_inner())
}

fn tarred(members: &Entries<'_>, header: fn() -> tar::Header) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut tar = tar::Builder::new(Vec::new());
    for (name, content) in members {
        let mut header = header();
        header.set_size(content.len() as u64);
        header.set_mode(0o644);
        if name.starts_with("./") {
            let held = header.as_old_mut().name.get_mut(..name.len());
            held.ok_or("the name is too long")?
                .copy_from_slice(name.as_bytes());
            header.set_cksum();
            tar.append(&header, *content)?;
        } else {
            tar.append_data(&mut header, name, *content)?;
        }
    }
    Ok(tar.into_inner()?)
}

/// The archive in the form that the end of its name tells.
fn packed(name: &str, members: &Entries<'_>) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(match name.rsplit('.').next() {
        Some("zip") => zipped(members, zip::CompressionMethod::Deflated)?,
        Some("jar") => zipped(members, zip::CompressionMethod::Stored)?,
        Some("tar") => tarred(members, tar::Header::new_gnu)?,
        // The first form of a tar file has no mark that names it.
        Some("v7") => tarred(members, tar::Header::new_old)?,
        // A file that holds a packed one behind its own bytes.
        Some("run") => [b"unpack me\n".as_slice(), &packed("x.tgz", members)?].concat(),
        _ => {
            let mut gzip =
                flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            gzip.write_all(&tarred(members, tar::Header::new_gnu)?)?;
            gzip.finish()?
        }
    })
}

fn put(repo: &Repo, path: &str, bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    fs::write(repo.root.join(path), bytes)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", path])?;
    git(&repo.root, &["rev-parse", "HEAD"])
}

#[test]
fn a_member_of_an_archive_that_did_not_change_is_no_finding_again() -> Fine {
    let mut repo = project("supply-archive-members")?;
    let start = repo.base.clone();
    let database = ["postgres://shop:hx7Kq2mVb9", "@db.example-shop.com/shop"].concat();
    let old = format!("{PLANTED}\nurl = '{database}'\n");
    let inner = zipped(
        &[("a.md", PLANTED.as_bytes())],
        zip::CompressionMethod::Stored,
    )?;
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gzip.write_all(PLANTED.as_bytes())?;
    let notes = gzip.finish()?;
    for name in [
        "guides.v7",
        "guides.run",
        "guides.zip",
        "guides.jar",
        "guides.tar",
        "guides.tgz",
    ] {
        git(&repo.root, &["reset", "-q", "--hard", &start])?;
        let mut members: Vec<(&str, &[u8])> = vec![
            ("a.md", old.as_bytes()),
            ("certs/a.pfx", b"store\n"),
            ("notes.md.gz", &notes),
        ];
        if name == "guides.jar" {
            members.push(("inner.zip", &inner));
        }
        // Only a tar file holds two members with one name.
        if name.ends_with(".tar") || name.ends_with(".tgz") {
            members.push(("certs/a.pfx", b"other store\n"));
        }
        repo.base = put(&repo, name, &packed(name, &members)?)?;
        members.push(("b.md", b"b\n"));
        fs::write(repo.root.join(name), packed(name, &members)?)?;
        has(&check(&repo)?, true, &[]);

        // A new member behind the known ones is still read.
        let added = members.len() - 1;
        members[added].1 = b"token = PLANTED-a-new-value\n";
        fs::write(repo.root.join(name), packed(name, &members)?)?;
        let stops = format!("{name}:1 test.planted (secrets)");
        has(&check(&repo)?, false, &[&stops]);
        members[added].1 = b"b\n";

        let longer = format!("{old}more = PLANTED-another-value\n");
        members[0].1 = longer.as_bytes();
        fs::write(repo.root.join(name), packed(name, &members)?)?;
        let out = check(&repo)?;
        has(&out, false, &[&format!("{name}:1 test.planted (secrets)")]);
        assert!(!said(&out).contains("pkcs12"), "{}", said(&out));
    }
    Ok(())
}

/// The stand-in scanners, with one that names each made-up value by the rule for a plain password.
fn password_scanners(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = scratch(name)?;
    for entry in fs::read_dir(ws::command::SCANNERS.1)? {
        let entry = entry?;
        let text = fs::read_to_string(entry.path())?;
        let target = folder.join(entry.file_name());
        fs::write(&target, text.replace("test.planted", "hard-eng.password"))?;
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
    }
    Ok(folder)
}

#[test]
fn a_member_path_is_judged_as_the_path_of_a_file() -> Fine {
    let repo = project("supply-archive-paths")?;
    let scanners = password_scanners("supply-archive-paths-scanners")?;
    let env = [(
        ws::command::SCANNERS.0,
        hard_eng::git::path_text(&scanners)?,
    )];
    let text = "password: 'PLANTED-password123'\n";
    let judged = |name: &str, member: &str| -> Result<Output, Box<dyn Error>> {
        let archive = packed(name, &[(member, text.as_bytes())])?;
        fs::write(repo.root.join(name), archive)?;
        let out = repo.run_with_env("check", &env)?;
        fs::remove_file(repo.root.join(name))?;
        Ok(out)
    };
    for name in ["guides.zip", "guides.jar", "guides.tar", "guides.tgz"] {
        // A tar file cannot hold the last of these names.
        let is_zip = name.ends_with(".zip") || name.ends_with(".jar");
        let out = judged(name, "x/skills/guide.md")?;
        has(&out, true, &[]);
        let stops = format!("{name}:1 hard-eng.password (secrets)");
        has(&judged(name, "x/notes.txt")?, false, &[&stops]);
        // A tar file of a folder names each member this way.
        has(&judged(name, "./x/skills/guide.md")?, true, &[]);
        has(&judged(name, "./x/notes.txt")?, false, &[&stops]);
        if is_zip {
            has(&judged(name, "x/skills/../notes.md")?, false, &[&stops]);
        }
    }
    Ok(())
}

/// The stand-in scanners, with one that names each `h1:` hash by the rule for a generic key.
fn hash_scanners(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = scratch(name)?;
    for entry in fs::read_dir(ws::command::SCANNERS.1)? {
        let entry = entry?;
        let text = fs::read_to_string(entry.path())?
            .replace("test.planted", "betterleaks.generic-api-key")
            .replace("-e PLANTED-", "-e h1:")
            .replace("/PLANTED-[A-Za-z0-9-]*/", "/h1:[A-Za-z0-9]*=/");
        let target = folder.join(entry.file_name());
        fs::write(&target, text)?;
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
    }
    Ok(folder)
}

#[test]
fn a_member_that_is_a_sum_file_holds_the_hashes_of_packages() -> Fine {
    let repo = project("supply-archive-sums")?;
    let scanners = hash_scanners("supply-archive-sums-scanners")?;
    let env = [(
        ws::command::SCANNERS.0,
        hard_eng::git::path_text(&scanners)?,
    )];
    let hash = ["h1:Ab3dEf7hIj9lMn1pQr5tU", "v8xYz2bCd4fGh6jKl0nOp1="].concat();
    let text = format!("example.com/mod v1.0.0 {hash}\n");
    let judged = |member: &str| -> Result<Output, Box<dyn Error>> {
        let archive = packed("mod.zip", &[(member, text.as_bytes())])?;
        fs::write(repo.root.join("mod.zip"), archive)?;
        repo.run_with_env("check", &env)
    };
    has(&judged("x/go.sum")?, true, &[]);
    let stops = "mod.zip:1 betterleaks.generic-api-key (secrets)";
    has(&judged("x/notes.txt")?, false, &[stops]);
    Ok(())
}

fn gzipped(text: &str, time: u32) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut gzip = flate2::GzBuilder::new()
        .mtime(time)
        .write(Vec::new(), flate2::Compression::default());
    gzip.write_all(text.as_bytes())?;
    Ok(gzip.finish()?)
}

#[test]
fn a_gzip_file_that_is_packed_again_with_the_same_text_is_no_finding() -> Fine {
    let mut repo = project("supply-archive-gzip")?;
    let old = format!("{PLANTED}\n");
    let more = format!("{old}more = PLANTED-another-value\n");
    let start = repo.base.clone();
    // The same file on its own and as a member.
    let file = |text: &str, time| gzipped(text, time);
    let member = |text: &str, time| -> Result<Vec<u8>, Box<dyn Error>> {
        let notes = gzipped(text, time)?;
        zipped(
            &[("notes.txt.gz", &notes)],
            zip::CompressionMethod::Deflated,
        )
    };
    type Packed<'a> = &'a dyn Fn(&str, u32) -> Result<Vec<u8>, Box<dyn Error>>;
    let forms: [(&str, Packed<'_>); 2] = [("notes.txt.gz", &file), ("notes.zip", &member)];
    for (name, packed) in forms {
        git(&repo.root, &["reset", "-q", "--hard", &start])?;
        repo.base = put(&repo, name, &packed(&old, 1)?)?;
        fs::write(repo.root.join(name), packed(&old, 2)?)?;
        has(&check(&repo)?, true, &[]);

        fs::write(repo.root.join(name), packed(&more, 2)?)?;
        let stops = format!("{name}:1 test.planted (secrets)");
        has(&check(&repo)?, false, &[&stops]);
    }
    Ok(())
}

#[test]
fn an_earlier_commit_of_an_archive_answers_only_for_the_members_that_it_brought() -> Fine {
    let mut repo = project("supply-archive-commits")?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let old: (&str, &[u8]) = ("a.md", PLANTED.as_bytes());
    let more: (&str, &[u8]) = ("b.md", b"b\n");
    let first = put(&repo, "guides.zip", &packed("guides.zip", &[old])?)?;
    let second = put(&repo, "guides.zip", &packed("guides.zip", &[old, more])?)?;
    let short = |commit: &str| commit.get(..12).map(str::to_owned).ok_or("short");
    let out = check(&repo)?;
    has(&out, false, &["guides.zip:1 test.planted (secrets)"]);
    assert!(!said(&out).contains("in commit"), "{}", said(&out));

    put(
        &repo,
        "guides.zip",
        &packed("guides.zip", &[("a.md", b"a\n"), more])?,
    )?;
    let line = format!("guides.zip:1 test.planted in commit {}", short(&first)?);
    let out = check(&repo)?;
    has(&out, false, &[&line]);
    assert!(!said(&out).contains(&short(&second)?), "{}", said(&out));

    // A file that Git ignores now is read by nobody, so it makes no member known.
    git(&repo.root, &["reset", "-q", "--hard", &first])?;
    git(&repo.root, &["rm", "-q", "--cached", "guides.zip"])?;
    fs::write(repo.root.join(".git/info/exclude"), "guides.zip\n")?;
    git(&repo.root, &["commit", "-qm", "gone"])?;
    has(&check(&repo)?, false, &[&line]);
    Ok(())
}
