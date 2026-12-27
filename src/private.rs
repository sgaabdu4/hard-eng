use std::fs::{self, DirBuilder, File};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub(crate) const OTHERS_WRITE: u32 = 0o022;
const OTHERS: u32 = 0o077;

pub(crate) fn account() -> u32 {
    nix::unistd::geteuid().as_raw()
}

/// Only the account itself wrote it.
pub(crate) fn is_own(found: &fs::Metadata, account: u32) -> bool {
    found.uid() == account && found.mode() & OTHERS_WRITE == 0
}

/// Whether nobody but the account and root, who can do all, wrote it.
fn is_trusted(found: &fs::Metadata, account: u32) -> bool {
    const ROOT: u32 = 0;
    found.is_file() && (is_own(found, account) || is_own(found, ROOT))
}

/// Whether the name is a plain file that no other account wrote. A link is none: another account can choose its aim.
pub(crate) fn is_trusted_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|found| is_trusted(&found, account()))
}

/// Opens such a file. The open file is judged, because its name can change in an open folder.
pub(crate) fn open_trusted(path: &Path) -> Option<File> {
    let file = File::options()
        .read(true)
        .custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    is_trusted(&file.metadata().ok()?, account()).then_some(file)
}

pub(crate) fn read_trusted(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    open_trusted(path)?.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// Closes the data folder at the start of a run. Earlier versions made its folders with the rights of the umask. All
/// is gone through only when the folder itself or one directly in it is open, so a run pays for that one time.
pub(crate) fn close_if_open(data: &Path) {
    let Ok(data) = fs::canonicalize(data) else {
        return;
    };
    let is_open = |path: &Path| {
        fs::symlink_metadata(path).is_ok_and(|found| {
            found.is_dir() && found.uid() == account() && found.mode() & OTHERS_WRITE != 0
        })
    };
    let mut inside = fs::read_dir(&data).into_iter().flatten().flatten();
    if is_open(&data) || inside.any(|one| is_open(&one.path())) {
        close_below(&data);
    }
}

/// Takes the right to write from others in a folder of this account and in each one below it. The folder itself can
/// be a link, and no link below it is followed. A folder that cannot be closed stays as it is.
pub(crate) fn close_below(top: &Path) {
    let mut left: Vec<PathBuf> = fs::canonicalize(top).into_iter().collect();
    while let Some(folder) = left.pop() {
        let Ok(found) = fs::symlink_metadata(&folder) else {
            continue;
        };
        if !found.is_dir() || found.uid() != account() {
            continue;
        }
        close(&folder, &found);
        // Nobody else comes through such a folder.
        if found.mode() & OTHERS == 0 {
            continue;
        }
        let inside = fs::read_dir(&folder).into_iter().flatten().flatten();
        left.extend(
            inside
                .filter(|one| one.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|one| one.path()),
        );
    }
}

/// Takes the right to write from others, where they have it.
pub(crate) fn close(folder: &Path, found: &fs::Metadata) {
    if found.mode() & OTHERS_WRITE != 0 {
        let mode = found.mode() & 0o7777 & !OTHERS_WRITE;
        let _ = fs::set_permissions(folder, fs::Permissions::from_mode(mode));
    }
}

/// Makes the folder and each missing one above it. No other account can write there, whatever the
/// umask is.
pub(crate) fn closed_folder(path: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o755).create(path)
}

/// Makes a folder in which another program writes with the rights of the umask, so no other account comes in.
pub(crate) fn shut_folder(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), closed_folder)?;
    DirBuilder::new().recursive(true).mode(0o700).create(path)
}

/// A folder that no other account can open. It is removed on drop, and the next one with the same
/// prefix removes those that a killed run of the same account left: a run holds a lock on its
/// folder while it lives.
pub(crate) struct PrivateFolder {
    path: PathBuf,
    _lock: File,
}

impl PrivateFolder {
    pub(crate) fn create(parent: &Path, prefix: &str) -> io::Result<PrivateFolder> {
        let made = Self::create_beside(parent, prefix)?;
        remove_abandoned(parent, prefix, made._lock.metadata()?.uid());
        Ok(made)
    }

    /// Leaves the folders of killed runs where they are.
    pub(crate) fn create_beside(parent: &Path, prefix: &str) -> io::Result<PrivateFolder> {
        closed_folder(parent)?;
        for _ in 0..100 {
            let path = parent.join(name(prefix, std::process::id(), crate::work::unique()));
            DirBuilder::new().mode(0o700).create(&path)?;
            if let Ok(folder) = File::open(&path)
                && let Some(lock) = locked(folder, &path)
            {
                return Ok(PrivateFolder { path, _lock: lock });
            }
            let _ = fs::remove_dir(&path);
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

// Another start can take the folder for an abandoned one before the lock holds.
pub(crate) fn locked(folder: File, path: &Path) -> Option<File> {
    (folder.try_lock().is_ok() && is_at(&folder, path)).then_some(folder)
}

fn is_at(open: &File, path: &Path) -> bool {
    let id = |found: fs::Metadata| (found.dev(), found.ino());
    let there = fs::symlink_metadata(path).map(id);
    there.is_ok_and(|there| open.metadata().map(id).is_ok_and(|open| open == there))
}

fn name(prefix: &str, run: u32, id: u128) -> String {
    format!("{prefix}-{run}-{id}")
}

fn is_name(found: &str, prefix: &str) -> bool {
    parts(found).is_some_and(|(start, _)| start == prefix)
}

/// The prefix and the process ID in a whole name.
pub(crate) fn parts(found: &str) -> Option<(&str, u32)> {
    let mut words = found.rsplitn(3, '-');
    let id: u128 = words.next()?.parse().ok()?;
    let run = words.next()?.parse().ok()?;
    let prefix = words.next()?;
    // The time stands above the lower 64 bits of an ID, so a short number such as a year is none.
    (id >> 64 > 0 && found == name(prefix, run, id)).then_some((prefix, run))
}

fn remove_abandoned(parent: &Path, prefix: &str, account: u32) {
    for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
        let found = entry.file_name();
        if found.to_str().is_some_and(|found| is_name(found, prefix))
            && entry.file_type().is_ok_and(|kind| kind.is_dir())
            && let Ok(folder) = File::open(entry.path())
            && folder.metadata().is_ok_and(|one| one.uid() == account)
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
    let killed = parent.join(name("copies", 1, crate::work::unique()));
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

#[test]
fn a_folder_of_another_account_stays() -> io::Result<()> {
    let parent = crate::git::temp_dir().join(format!("private-{}", crate::work::unique()));
    let killed = parent.join(name("copies", 1, crate::work::unique()));
    fs::create_dir_all(&killed)?;
    let own = fs::metadata(&killed)?.uid();
    remove_abandoned(&parent, "copies", own + 1);
    let stays = killed.exists();
    remove_abandoned(&parent, "copies", own);
    let gone = !killed.exists();
    fs::remove_dir_all(&parent)?;
    assert_eq!((stays, gone), (true, true));
    Ok(())
}

#[test]
fn a_folder_that_another_start_removed_before_the_lock_is_not_used() -> io::Result<()> {
    let parent = crate::git::temp_dir().join(format!("private-{}", crate::work::unique()));
    let path = parent.join("copies");
    fs::create_dir_all(&path)?;
    let kept = locked(File::open(&path)?, &path).is_some();
    let early = File::open(&path)?;
    fs::remove_dir(&path)?;
    let removed = locked(early.try_clone()?, &path).is_some();
    fs::create_dir(&path)?;
    let replaced = locked(early, &path).is_some();
    fs::remove_dir_all(&parent)?;
    assert_eq!((kept, removed, replaced), (true, false, false));
    Ok(())
}

#[test]
fn an_open_folder_of_an_earlier_version_is_closed_with_those_below_it() -> io::Result<()> {
    let parent = crate::git::temp_dir().join(format!("private-{}", crate::work::unique()));
    let (deep, shut) = (parent.join("records/tree"), parent.join("shut"));
    let outside = parent.with_extension("outside");
    fs::create_dir_all(&deep)?;
    fs::create_dir_all(shut.join("inside"))?;
    fs::create_dir(&outside)?;
    std::os::unix::fs::symlink(&outside, parent.join("link"))?;
    let set = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode));
    let open = [parent.as_path(), &parent.join("records"), &deep, &outside];
    for folder in open {
        set(folder, 0o775)?;
    }
    set(&shut, 0o700)?;
    // The person can keep the data folder at another place.
    let by_link = parent.with_extension("link");
    std::os::unix::fs::symlink(&parent, &by_link)?;
    close_if_open(&by_link);
    fs::remove_file(&by_link)?;
    let mode = |path: &Path| fs::metadata(path).map(|found| found.mode() & 0o777);
    let modes: Vec<u32> = open
        .into_iter()
        .chain([shut.as_path()])
        .flat_map(mode)
        .collect();
    fs::remove_dir_all(&parent)?;
    fs::remove_dir(&outside)?;
    assert_eq!(modes, [0o755, 0o755, 0o755, 0o775, 0o700]);
    Ok(())
}

#[test]
fn a_file_that_another_account_can_choose_is_not_read() -> io::Result<()> {
    let folder = PrivateFolder::create(&crate::git::temp_dir(), "hard-eng-trusted")?;
    let (file, link) = (folder.path().join("file"), folder.path().join("link"));
    fs::write(&file, "text")?;
    std::os::unix::fs::symlink(&file, &link)?;
    for (mode, is_read) in [(0o664, false), (0o646, false), (0o644, true), (0o600, true)] {
        fs::set_permissions(&file, fs::Permissions::from_mode(mode))?;
        assert_eq!(read_trusted(&file).is_some(), is_read, "{mode:o}");
        assert_eq!(is_trusted_file(&file), is_read, "{mode:o}");
    }
    assert!(read_trusted(&link).is_none() && !is_trusted_file(&link));
    let found = fs::metadata(&file)?;
    assert!(!is_trusted(&found, found.uid() + 1) || found.uid() == 0);
    Ok(())
}
