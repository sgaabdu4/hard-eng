//! The compiled rules of the secret scanner. The scanner takes them only from a folder in which no
//! other account can write, and the same for each folder above it. With the umask 002, the usual
//! one of many Linux systems, the data folder does not fit. Then the scanner gets the rules in the
//! private folder of the scan, and the data folder keeps them between the scans.
use crate::private::{self, OTHERS_WRITE, account, closed_folder, is_own};
use std::ffi::OsString;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const NAME: &str = "compiled";
const ENDING: &str = "vscdb";
/// In such a folder, as `/tmp` is one, nobody replaces what another account put there.
const KEEPS_OWNERS: u32 = 0o1000;
const ROOT: u32 = 0;

/// The scanner compiles its rules at its first start, for about a minute.
pub(crate) fn has_rules(folder: &Path) -> bool {
    compiled(folder, account()).is_ok_and(|files| !files.is_empty())
}

/// The files that the scanner takes: only the account itself wrote them.
fn compiled(folder: &Path, account: u32) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let file = entry?.path();
        if file.extension().is_some_and(|end| end == ENDING)
            && fs::symlink_metadata(&file)
                .is_ok_and(|found| found.is_file() && is_own(&found, account))
        {
            files.push(file);
        }
    }
    Ok(files)
}

/// The folders in which another account can put a folder of its own in the place of this one: the
/// folder itself and each one above it, the highest first. The account and root are trusted.
pub(crate) fn open_folders(folder: &Path) -> io::Result<Vec<PathBuf>> {
    open_to_others(folder, account())
}

fn open_to_others(folder: &Path, account: u32) -> io::Result<Vec<PathBuf>> {
    let mut open = Vec::new();
    for path in [folder.to_owned(), fs::canonicalize(folder)?] {
        for (height, above) in path.ancestors().enumerate() {
            let found = fs::symlink_metadata(above)?;
            let is_trusted = found.uid() == account || found.uid() == ROOT && height > 0;
            let is_shut = found.is_symlink()
                || found.mode() & OTHERS_WRITE == 0
                || found.mode() & KEEPS_OWNERS != 0 && height > 0;
            if !(is_trusted && is_shut) && !open.iter().any(|one| one == above) {
                open.push(above.to_owned());
            }
        }
    }
    open.sort();
    Ok(open)
}

fn is_private(folder: &Path, account: u32) -> bool {
    open_to_others(folder, account).is_ok_and(|open| open.is_empty())
}

/// Makes `kept` below the data folder. Earlier versions made these folders with the rights of the
/// umask, so the right to write is taken from others there. Another account could put rules there
/// until then, and those go.
pub(crate) fn close(data: &Path, kept: &Path) -> io::Result<()> {
    let below = |folder: &&Path| folder.starts_with(data) && *folder != data;
    // Through a link the files of another folder would go. The link goes, and no file behind it.
    for link in kept
        .ancestors()
        .take_while(below)
        .filter(|one| one.is_symlink())
    {
        fs::remove_file(link)?;
    }
    closed_folder(kept)?;
    let mut own: Vec<&Path> = kept
        .ancestors()
        .take_while(|folder| folder.starts_with(data))
        .collect();
    own.reverse();
    for folder in own {
        let found = fs::symlink_metadata(folder)?;
        if found.is_dir() && found.uid() == account() {
            private::close(folder, &found);
        }
    }
    for file in foreign(kept, account())? {
        match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// What stands in the folder and is no plain file that only the account wrote. The scanner makes no folder there.
fn foreign(folder: &Path, account: u32) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let file = entry?.path();
        let found = match fs::symlink_metadata(&file) {
            // Another run renames its new files there.
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            found => found?,
        };
        if !found.is_dir() && !(found.is_file() && is_own(&found, account)) {
            files.push(file);
        }
    }
    Ok(files)
}

/// The folder that the scanner gets, and it holds the rules that `kept` has. `temp` is private.
pub fn folder(kept: &Path, temp: &Path) -> Result<PathBuf, String> {
    let failed = |error: io::Error| format!("the compiled rules cannot be read: {error}");
    closed_folder(kept).map_err(failed)?;
    let is_clean = foreign(kept, account()).map_err(failed)?.is_empty();
    if is_clean && is_private(kept, account()) {
        return Ok(kept.to_owned());
    }
    let own = temp.join(NAME);
    if own.is_dir() {
        return Ok(own);
    }
    DirBuilder::new().mode(0o700).create(&own).map_err(failed)?;
    for file in compiled(kept, account()).map_err(failed)? {
        if let Some(name) = file.file_name() {
            copy(&file, &own.join(name)).map_err(failed)?;
        }
    }
    Ok(own)
}

/// Runs the scanner with the folder of its rules, and keeps what it compiled there.
pub fn with_rules<T>(
    kept: &Path,
    temp: &Path,
    run: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let used = folder(kept, temp)?;
    let done = run(&used)?;
    if used != kept {
        // The scan is right without it, and the next one compiles the rules again.
        let _ = keep(&used, kept);
    }
    Ok(done)
}

fn keep(used: &Path, kept: &Path) -> io::Result<()> {
    let there = compiled(kept, account())?;
    for file in compiled(used, account())? {
        if let Some(name) = file.file_name()
            && !there.contains(&kept.join(name))
        {
            // Another run reads the folder at any time, so a file comes there whole.
            let new = kept.join(format!("new-{}", crate::work::unique()));
            let placed = copy(&file, &new).and_then(|()| fs::rename(&new, kept.join(name)));
            if placed.is_err() {
                let _ = fs::remove_file(&new);
            }
            placed?;
        }
    }
    Ok(())
}

/// The copy belongs to this account, so the scanner cannot see any more whose file it was. The open
/// file is judged, because another account can change the name in an open folder.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let Some(mut from) = private::open_trusted(from) else {
        return Ok(());
    };
    let mut rules = Vec::new();
    from.read_to_end(&mut rules)?;
    let mut to = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(to)?;
    io::Write::write_all(&mut to, &rules)
}

pub(crate) fn flag(folder: &Path) -> OsString {
    let mut flag = OsString::from("--rule-cache-dir=");
    flag.push(folder);
    flag
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_and_the_file_of_another_account_are_not_taken() -> io::Result<()> {
        let temp =
            crate::private::PrivateFolder::create(&crate::git::temp_dir(), "hard-eng-cache")?;
        let file = temp.path().join("one.vscdb");
        fs::write(&file, "rules")?;
        fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        let (own, other) = (account(), account() + 1);
        assert_eq!(compiled(temp.path(), own)?, [file]);
        assert!(compiled(temp.path(), other)?.is_empty());
        assert!(is_private(temp.path(), own));
        assert!(!is_private(temp.path(), other));

        // Another account can change the file after the folder was read, so its copy is refused too.
        let (file, open) = (temp.path().join("one.vscdb"), 0o620);
        fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(open))?;
        copy(&file, &temp.path().join("two.vscdb"))?;
        assert!(!temp.path().join("two.vscdb").exists());
        Ok(())
    }
}
