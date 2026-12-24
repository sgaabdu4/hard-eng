use std::fs::{self, DirBuilder, File};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

/// A folder that no other account can open. It is removed on drop, and the next one with the same
/// prefix removes those that a killed run left: a run holds a lock on its folder while it lives.
pub(crate) struct PrivateFolder {
    path: PathBuf,
    _lock: File,
}

impl PrivateFolder {
    pub(crate) fn create(parent: &Path, prefix: &str) -> io::Result<PrivateFolder> {
        fs::create_dir_all(parent)?;
        remove_abandoned(parent, prefix);
        for _ in 0..100 {
            let id = (std::process::id(), crate::work::unique());
            let path = parent.join(format!("{prefix}-{}-{}", id.0, id.1));
            DirBuilder::new().mode(0o700).create(&path)?;
            // Another start can take the folder for an abandoned one before the lock holds.
            if let Ok(lock) = File::open(&path)
                && lock.try_lock().is_ok()
                && is_at(&lock, &path)
            {
                return Ok(PrivateFolder { path, _lock: lock });
            }
        }
        Err(io::Error::other("no temporary folder can be locked"))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PrivateFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn is_at(open: &File, path: &Path) -> bool {
    let id = |found: fs::Metadata| (found.dev(), found.ino());
    let there = fs::symlink_metadata(path).map(id);
    there.is_ok_and(|there| open.metadata().map(id).is_ok_and(|open| open == there))
}

fn remove_abandoned(parent: &Path, prefix: &str) {
    for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let rest = name.to_str().and_then(|name| name.strip_prefix(prefix));
        if rest.is_some_and(|rest| rest.starts_with('-'))
            && entry.file_type().is_ok_and(|kind| kind.is_dir())
            && let Ok(folder) = File::open(entry.path())
            && folder.try_lock().is_ok()
        {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[test]
fn a_folder_that_a_killed_run_left_is_removed_and_one_in_use_stays() -> io::Result<()> {
    let parent = crate::git::temp_dir().join(format!("private-{}", crate::work::unique()));
    let live = PrivateFolder::create(&parent, "copies")?;
    fs::write(live.path().join("file"), "live")?;
    let killed = parent.join(format!("copies-1-{}", crate::work::unique()));
    fs::create_dir_all(killed.join("n"))?;
    let next = PrivateFolder::create(&parent, "copies")?;
    let there = [live.path().join("file"), next.path().into(), killed].map(|one| one.exists());
    let made = next.path().to_owned();
    drop(next);
    let gone = !made.exists();
    fs::remove_dir_all(&parent)?;
    assert_eq!(there, [true, true, false]);
    assert!(gone, "a folder outlives its run");
    Ok(())
}

#[test]
fn a_folder_with_a_similar_name_stays() -> io::Result<()> {
    let parent = crate::git::temp_dir().join(format!("private-{}", crate::work::unique()));
    let id = crate::work::unique();
    let names = [
        "copies-notes".to_owned(),
        "copies-wt".to_owned(),
        "copies-7".to_owned(),
        "copies-2026-12".to_owned(),
        format!("copies-{id}"),
        format!("copies-1-{id}-2"),
        format!("copies-1-{id}x"),
        format!("copies-01-{id}"),
        format!("copies-+1-{id}"),
        format!("copies-a-{id}"),
        format!("copies2-1-{id}"),
    ];
    for name in &names {
        fs::create_dir_all(parent.join(name).join("work"))?;
    }
    drop(PrivateFolder::create(&parent, "copies")?);
    let lost: Vec<_> = names
        .iter()
        .filter(|name| !parent.join(name).join("work").exists())
        .collect();
    fs::remove_dir_all(&parent)?;
    assert!(lost.is_empty(), "{lost:?} are removed");
    Ok(())
}
