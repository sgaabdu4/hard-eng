mod scratch;
mod support;

use hard_eng::git::{
    AddedLine, Change, TreeHasher, added_lines, changes, is_project_file, resolve, tree_files,
};
use scratch::scratch;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;
use support::write;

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
        return Err(format!(
            "git {args:?}: {}",
            String::from_utf8(out.stderr.clone())
                .unwrap_or_else(|_| out.stderr.escape_ascii().to_string())
        )
        .into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn repo(name: &str) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let root = scratch(name)?;
    git(&root, &["init", "-q"])?;
    write(&root, ".gitignore", "node_modules\n")?;
    write(&root, "a.ts", "one\ntwo\nthree\n")?;
    write(&root, "dir/b.ts", "alpha\n")?;
    write(&root, "gone.ts", "bye\n")?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    Ok(root)
}

#[test]
fn the_tree_hash_is_the_tree_that_a_commit_of_the_same_files_gets() -> Result<(), Box<dyn Error>> {
    let root = repo("git-tree")?;
    write(&root, "a.ts", "one\nTWO\nthree\n")?;
    write(&root, "new.ts", "fresh\n")?;
    write(&root, "node_modules/x/index.js", "ignored\n")?;
    let hasher = TreeHasher::new(&root);
    let hash = hasher.hash()?;
    assert_eq!(hash, hasher.hash()?);
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "next"])?;
    assert_eq!(hash, git(&root, &["rev-parse", "HEAD^{tree}"])?);
    Ok(())
}

#[test]
fn a_changed_byte_changes_the_hash_and_the_real_index_stays_as_it_was() -> Result<(), Box<dyn Error>>
{
    let root = repo("git-index")?;
    let index = fs::read(root.join(".git/index"))?;
    let hasher = TreeHasher::new(&root);
    let first = hasher.hash()?;
    write(&root, "dir/b.ts", "alphA\n")?;
    let second = hasher.hash()?;
    assert_ne!(first, second);
    assert_eq!(fs::read(root.join(".git/index"))?, index);
    write(&root, "dir/b.ts", "alpha\n")?;
    assert_eq!(hasher.hash()?, first);
    Ok(())
}

#[test]
fn a_staged_file_that_an_ignore_rule_matches_changes_the_hash_when_it_is_edited()
-> Result<(), Box<dyn Error>> {
    let root = repo("git-staged-ignored")?;
    write(&root, ".gitignore", "node_modules\ngenerated/\n")?;
    write(&root, "generated/a.ts", "one\n")?;
    git(&root, &["add", "-f", "generated/a.ts"])?;
    let hasher = TreeHasher::new(&root);
    let first = hasher.hash()?;
    write(&root, "generated/a.ts", "two\n")?;
    let second = hasher.hash()?;
    assert_ne!(first, second);
    write(&root, "generated/b.ts", "ignored and never staged\n")?;
    assert_eq!(hasher.hash()?, second);
    Ok(())
}

#[test]
fn an_edit_of_the_same_size_in_the_same_second_as_the_index_still_changes_the_hash()
-> Result<(), Box<dyn Error>> {
    use std::time::{Duration, SystemTime};
    let stamp = |path: &Path, time: SystemTime| -> Result<(), Box<dyn Error>> {
        fs::OpenOptions::new()
            .write(true)
            .open(path)?
            .set_modified(time)?;
        Ok(())
    };
    let root = repo("git-racy")?;
    git(&root, &["config", "core.checkStat", "minimal"])?;
    git(&root, &["config", "core.trustctime", "false"])?;
    let then = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    stamp(&root.join("dir/b.ts"), then)?;
    git(&root, &["update-index", "--refresh"])?;
    stamp(&root.join(".git/index"), then)?;
    let hasher = TreeHasher::new(&root);
    let first = hasher.hash()?;
    write(&root, "dir/b.ts", "alphA\n")?;
    stamp(&root.join("dir/b.ts"), then)?;
    assert_ne!(hasher.hash()?, first);
    Ok(())
}

#[test]
fn the_generated_folder_does_not_change_the_hash() -> Result<(), Box<dyn Error>> {
    let root = repo("git-generated")?;
    fs::write(root.join(".gitignore"), "")?;
    git(&root, &["add", ".gitignore"])?;
    git(&root, &["commit", "-q", "-m", "no ignore"])?;
    let hasher = TreeHasher::new(&root);
    let before = hasher.hash()?;
    write(&root, "node_modules/.cache/hard-eng/x.tsconfig.json", "{}")?;
    assert_eq!(hasher.hash()?, before);
    write(&root, "node_modules/other.js", "x")?;
    assert_ne!(hasher.hash()?, before);
    Ok(())
}

#[test]
fn changes_list_edited_deleted_and_untracked_files() -> Result<(), Box<dyn Error>> {
    let root = repo("git-changes")?;
    let base = resolve(&root, "HEAD")?;
    write(&root, "a.ts", "one\n")?;
    fs::remove_file(root.join("gone.ts"))?;
    write(&root, "dir/new.ts", "fresh\n")?;
    write(&root, "node_modules/x.js", "ignored\n")?;
    let found = changes(&root, &base)?;
    let change = |path: &str, deleted: bool| Change {
        path: path.into(),
        deleted,
    };
    assert_eq!(
        found,
        vec![
            change("a.ts", false),
            change("dir/new.ts", false),
            change("gone.ts", true)
        ]
    );
    Ok(())
}

#[test]
fn added_lines_carry_their_line_numbers_for_edited_and_untracked_files()
-> Result<(), Box<dyn Error>> {
    let root = repo("git-added")?;
    let base = resolve(&root, "HEAD")?;
    write(&root, "a.ts", "one\ntwo\ninserted\nthree\nend\n")?;
    write(&root, "dir/new.ts", "first\nsecond\n")?;
    let found = changes(&root, &base)?;
    let added = added_lines(&root, &base, &found)?;
    let line = |path: &str, line: u32, text: &str| AddedLine {
        path: path.into(),
        line,
        text: text.into(),
    };
    assert!(added.unknown.is_empty());
    assert_eq!(
        added.lines,
        vec![
            line("a.ts", 3, "inserted"),
            line("a.ts", 5, "end"),
            line("dir/new.ts", 1, "first"),
            line("dir/new.ts", 2, "second"),
        ]
    );
    Ok(())
}

#[test]
fn a_repository_setting_cannot_move_the_line_numbers_of_added_lines() -> Result<(), Box<dyn Error>>
{
    let root = repo("git-hunk-setting")?;
    git(&root, &["config", "diff.interHunkContext", "8"])?;
    git(&root, &["config", "diff.context", "5"])?;
    git(&root, &["config", "diff.algorithm", "patience"])?;
    git(&root, &["config", "diff.indentHeuristic", "false"])?;
    git(&root, &["config", "diff.mnemonicPrefix", "true"])?;
    write(&root, "first.txt", "dir/b.ts\n")?;
    git(
        &root,
        &[
            "config",
            "diff.orderFile",
            hard_eng::git::path_text(&root.join("first.txt"))?,
        ],
    )?;
    let base = resolve(&root, "HEAD")?;
    write(&root, "a.ts", "one\ntwo\ninserted\nthree\nend\n")?;
    write(&root, "dir/b.ts", "alpha\nbeta\n")?;
    let found = changes(&root, &base)?;
    let added = added_lines(&root, &base, &found)?;
    let line = |path: &str, line: u32, text: &str| AddedLine {
        path: path.into(),
        line,
        text: text.into(),
    };
    assert_eq!(
        added.lines,
        vec![
            line("a.ts", 3, "inserted"),
            line("a.ts", 5, "end"),
            line("dir/b.ts", 2, "beta"),
            line("first.txt", 1, "dir/b.ts"),
        ]
    );
    Ok(())
}

#[test]
fn a_submodule_that_a_project_setting_ignores_still_shows_its_changed_checkout()
-> Result<(), Box<dyn Error>> {
    let top = scratch("git-submodule")?;
    let inner = top.join("inner");
    let root = top.join("outer");
    fs::create_dir_all(&inner)?;
    fs::create_dir_all(&root)?;
    git(&inner, &["init", "-q"])?;
    write(&inner, "lib.ts", "one\n")?;
    git(&inner, &["add", "-A"])?;
    git(&inner, &["commit", "-q", "-m", "first"])?;
    git(&root, &["init", "-q"])?;
    write(&root, "a.ts", "one\n")?;
    git(
        &root,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            hard_eng::git::path_text(&inner)?,
            "sub",
        ],
    )?;
    git(
        &root,
        &["config", "-f", ".gitmodules", "submodule.sub.ignore", "all"],
    )?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    let base = resolve(&root, "HEAD")?;

    write(&root.join("sub"), "lib.ts", "two\n")?;
    git(&root.join("sub"), &["commit", "-q", "-a", "-m", "second"])?;
    let moved = git(&root.join("sub"), &["rev-parse", "HEAD"])?;
    let found = changes(&root, &base)?;
    assert_eq!(
        found,
        vec![Change {
            path: "sub".into(),
            deleted: false
        }]
    );
    let added = added_lines(&root, &base, &found)?;
    assert!(added.lines.is_empty(), "{:?}", added.lines);
    assert_eq!(added.unknown, vec!["sub"], "the submodule moved to {moved}");
    Ok(())
}

#[test]
fn replacing_a_symbolic_link_with_a_file_is_a_removal_and_an_addition_of_that_name()
-> Result<(), Box<dyn Error>> {
    let root = repo("git-type-change")?;
    std::os::unix::fs::symlink("a.ts", root.join("link.ts"))?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "a link"])?;
    let base = resolve(&root, "HEAD")?;
    fs::remove_file(root.join("link.ts"))?;
    write(&root, "link.ts", "real\ncontent\n")?;
    write(&root, "dir/b.ts", "alpha\nbeta\n")?;
    let found = changes(&root, &base)?;
    let added = added_lines(&root, &base, &found)?;
    let line = |path: &str, line: u32, text: &str| AddedLine {
        path: path.into(),
        line,
        text: text.into(),
    };
    assert!(added.unknown.is_empty());
    assert_eq!(
        added.lines,
        vec![
            line("dir/b.ts", 2, "beta"),
            line("link.ts", 1, "real"),
            line("link.ts", 2, "content"),
        ]
    );
    Ok(())
}

#[test]
fn an_untracked_symbolic_link_has_unknown_lines_and_is_never_read_through()
-> Result<(), Box<dyn Error>> {
    let root = repo("git-untracked-link")?;
    let base = resolve(&root, "HEAD")?;
    std::os::unix::fs::symlink("a.ts", root.join("to-file.ts"))?;
    std::os::unix::fs::symlink("dir", root.join("to-dir.ts"))?;
    std::os::unix::fs::symlink("nowhere.ts", root.join("dangling.ts"))?;
    let found = changes(&root, &base)?;
    let added = added_lines(&root, &base, &found)?;
    assert!(added.lines.is_empty(), "{:?}", added.lines);
    assert_eq!(
        added.unknown,
        vec!["dangling.ts", "to-dir.ts", "to-file.ts"]
    );
    Ok(())
}

#[test]
fn a_changed_file_that_is_not_text_has_unknown_lines_and_line_endings_are_not_changes()
-> Result<(), Box<dyn Error>> {
    let root = repo("git-not-text")?;
    let base = resolve(&root, "HEAD")?;
    fs::write(root.join("a.ts"), b"one\r\ntwo\r\nthree\r\nfour\r\n")?;
    fs::write(root.join("dir/b.ts"), b"alpha\n\xff\xfe\n")?;
    fs::write(root.join("fresh.ts"), b"\xff\n")?;
    let found = changes(&root, &base)?;
    let added = added_lines(&root, &base, &found)?;
    assert_eq!(
        added.lines,
        vec![AddedLine {
            path: "a.ts".into(),
            line: 4,
            text: "four".into(),
        }]
    );
    assert_eq!(added.unknown, vec!["dir/b.ts", "fresh.ts"]);
    Ok(())
}

#[test]
fn tree_files_skip_deleted_files_and_ignored_ones() -> Result<(), Box<dyn Error>> {
    let root = repo("git-files")?;
    fs::remove_file(root.join("dir/b.ts"))?;
    write(&root, "dir/c.ts", "x\n")?;
    write(&root, "dir/node_modules/m.ts", "ignored\n")?;
    assert_eq!(tree_files(&root, "dir")?, vec!["dir/c.ts"]);
    Ok(())
}

#[test]
fn a_link_anywhere_on_the_path_makes_a_file_no_project_file() -> Result<(), Box<dyn Error>> {
    let root = repo("git-linked-folder")?;
    let outside = scratch("git-linked-folder-target")?.join("dir");
    fs::rename(root.join("dir"), &outside)?;
    std::os::unix::fs::symlink(&outside, root.join("dir"))?;
    assert!(outside.join("b.ts").is_file());
    assert!(!is_project_file(&root, "dir/b.ts"));
    assert!(!is_project_file(&root, "dir"));
    assert!(tree_files(&root, "dir")?.is_empty());
    assert!(is_project_file(&root, "a.ts"));
    Ok(())
}

#[test]
fn a_folder_name_that_starts_with_a_dash_is_a_path_for_git() -> Result<(), Box<dyn Error>> {
    let root = repo("git-dash-folder")?;
    write(&root, "--all/c.ts", "x\n")?;
    write(&root, "-c/d.ts", "x\n")?;
    assert_eq!(tree_files(&root, "--all")?, vec!["--all/c.ts"]);
    assert_eq!(tree_files(&root, "-c")?, vec!["-c/d.ts"]);
    Ok(())
}

#[test]
fn a_revision_that_does_not_exist_is_refused() -> Result<(), Box<dyn Error>> {
    let root = repo("git-resolve")?;
    assert!(resolve(&root, "no-such-revision").is_err());
    assert!(resolve(&root, "--help").is_err());
    assert_eq!(resolve(&root, "HEAD")?.len(), 40);
    Ok(())
}

#[test]
fn a_tracked_file_that_an_ignore_rule_matches_stays_in_the_tree() -> Result<(), Box<dyn Error>> {
    let root = repo("git-tracked-ignored")?;
    write(&root, ".gitignore", "node_modules\na.ts\n")?;
    let hasher = TreeHasher::new(&root);
    let before = hasher.hash()?;
    write(&root, "a.ts", "one\nCHANGED\nthree\n")?;
    let after = hasher.hash()?;
    assert_ne!(before, after);
    git(&root, &["add", ".gitignore"])?;
    git(&root, &["commit", "-q", "-a", "-m", "next"])?;
    assert_eq!(after, git(&root, &["rev-parse", "HEAD^{tree}"])?);
    Ok(())
}
