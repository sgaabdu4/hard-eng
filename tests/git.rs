mod scratch;
mod support;

use hard_eng::git::{
    AddedLine, Change, PatchBlock, TreeHasher, added_lines, changes, parse_patch, resolve,
    tree_files,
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
        return Err(format!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr)).into());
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
fn tree_files_skip_deleted_files_and_ignored_ones() -> Result<(), Box<dyn Error>> {
    let root = repo("git-files")?;
    fs::remove_file(root.join("dir/b.ts"))?;
    write(&root, "dir/c.ts", "x\n")?;
    write(&root, "dir/node_modules/m.ts", "ignored\n")?;
    assert_eq!(tree_files(&root, "dir")?, vec!["dir/c.ts"]);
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
fn a_patch_block_that_git_calls_binary_is_unknown_and_an_added_line_that_starts_with_plus_signs_is_kept()
 {
    let patch = "diff --git a/x.ts b/x.ts\nindex 1..2 100644\nBinary files a/x.ts and b/x.ts differ\ndiff --git a/y.ts b/y.ts\nindex 1..2 100644\n--- a/y.ts\n+++ b/y.ts\n@@ -1,0 +2,2 @@\n+++ not a header\n+--- not a header\n";
    assert_eq!(
        parse_patch(patch),
        vec![
            PatchBlock {
                lines: vec![],
                binary: true
            },
            PatchBlock {
                lines: vec![
                    (2, "++ not a header".into()),
                    (3, "--- not a header".into())
                ],
                binary: false
            },
        ]
    );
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
