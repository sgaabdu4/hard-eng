use super::{By, after_merge_with, open};
use crate::work::TempFolder;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

fn git(folder: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = crate::work::tool_command(Path::new("git"), folder)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}");
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

/// A main checkout with one linked worktree, and a place for a planted mount table.
fn repository() -> Result<(TempFolder, PathBuf, PathBuf, PathBuf), Box<dyn Error>> {
    let folder = TempFolder::create("tidy-mount-test")?;
    let top = folder.path().to_owned();
    let main = top.join("main");
    fs::create_dir_all(&main)?;
    git(&main, &["init", "-q", "-b", "main"])?;
    git(&main, &["commit", "-q", "--allow-empty", "-m", "first"])?;
    git(&main, &["worktree", "add", "-q", "-b", "side", "../wt two"])?;
    let top = top.canonicalize()?;
    Ok((
        folder,
        top.join("main"),
        top.join("wt two"),
        top.join("table"),
    ))
}

fn mounted_at(table: &Path, point: &Path) -> Result<(), Box<dyn Error>> {
    let point = point.to_str().ok_or("no text")?.replace(' ', "\\040");
    let line = format!("90 26 8:1 /a {point} rw shared:1 - ext4 /dev/sda1 rw\n");
    Ok(fs::write(table, line)?)
}

#[cfg(target_os = "linux")]
#[test]
fn a_mount_in_a_worktree_keeps_it_and_a_mount_beside_it_does_not() -> Result<(), Box<dyn Error>> {
    let (_folder, main, tree, table) = repository()?;
    let mut found = open(&main).map_err(|why| why.what)?;
    found.mounts.clone_from(&table);
    let linked = found.trees.get(1).ok_or("no worktree")?.clone();
    let head = git(&tree, &["rev-parse", "HEAD"])?;
    let why = || found.assess(&linked).err().ok_or("it goes");
    let line = || after_merge_with(&table, &tree, (&head, &head), By::Hand).ok_or("no line");
    for point in [tree.join("data"), tree.clone()] {
        mounted_at(&table, &point)?;
        let kept = why()?;
        assert!(kept.what.contains("mounted"), "{}", kept.what);
        assert!(kept.next.contains("umount"), "{}", kept.next);
        assert!(!kept.next.contains("delete"), "{}", kept.next);
        let line = line()?;
        assert!(
            line.contains("mounted") && !line.contains("delete"),
            "{line}"
        );
    }
    for point in [main.clone(), tree.with_file_name("wt two-b")] {
        mounted_at(&table, &point)?;
        assert!(!why()?.what.contains("mounted"));
        assert!(!line()?.contains("mounted"));
    }
    fs::remove_file(&table)?;
    let kept = why()?;
    assert!(kept.what.contains("what is mounted"), "{}", kept.what);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_mount_in_a_set_aside_folder_or_in_the_trash_is_not_emptied() -> Result<(), Box<dyn Error>> {
    let (_folder, main, _, table) = repository()?;
    let common = main.join(".git");
    let all = common.join("hard-eng-removed");
    let (old, trash) = (all.join("5-wt/disk"), all.join("trash/0/disk"));
    for point in [&old, &trash] {
        fs::create_dir_all(point)?;
        fs::write(point.join("own.txt"), "only here")?;
        mounted_at(&table, point)?;
        crate::tidy_aside::delete_old(&main, &common, &table);
        assert!(
            point.join("own.txt").exists(),
            "{}",
            crate::git::shown(point)
        );
        // Who uses a free folder is a question for the data folder of the machine, which no test asks.
        fs::remove_dir_all(all.join("5-wt")).ok();
    }
    fs::write(&table, "")?;
    crate::tidy_aside::delete_old(&main, &common, &table);
    assert!(!all.join("trash").exists());
    Ok(())
}
