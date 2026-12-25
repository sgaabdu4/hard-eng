//! The compiled rules of the secret scanner. The scanner takes them only from a folder in which no
//! other account can write, and the same for each folder above it. With the umask 002, the usual
//! one of many Linux systems, the data folder does not fit. Then the scanner gets the rules in the
//! private folder of the scan, and the data folder keeps them between the scans.
use std::ffi::OsString;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

const NAME: &str = "compiled";
const OTHERS_WRITE: u32 = 0o022;
/// In such a folder, as `/tmp` is one, nobody replaces what another account put there.
const KEEPS_OWNERS: u32 = 0o1000;

/// The scanner compiles its rules at its first start, for about a minute.
pub(crate) fn has_rules(folder: &Path) -> bool {
    compiled(folder).is_ok_and(|files| !files.is_empty())
}

/// The files that the scanner takes: one that others may write is none.
fn compiled(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let file = entry?.path();
        let is_open = || Ok::<_, io::Error>(fs::metadata(&file)?.mode() & OTHERS_WRITE != 0);
        if file.extension().is_some_and(|end| end == "vscdb") && !is_open()? {
            files.push(file);
        }
    }
    Ok(files)
}

fn is_private(folder: &Path) -> bool {
    let is_closed = |path: &Path| {
        let mut route = path.ancestors().map(fs::symlink_metadata);
        let mode = |found: io::Result<fs::Metadata>| {
            let found = found.ok()?;
            Some(if found.is_symlink() {
                0
            } else {
                found.permissions().mode()
            })
        };
        let own = route.next().and_then(mode);
        own.is_some_and(|own| own & OTHERS_WRITE == 0)
            && route.all(|above| {
                mode(above)
                    .is_some_and(|above| above & OTHERS_WRITE == 0 || above & KEEPS_OWNERS != 0)
            })
    };
    is_closed(folder) && fs::canonicalize(folder).is_ok_and(|real| is_closed(&real))
}

/// The folder that the scanner gets, and it holds the rules that `kept` has. `temp` is private.
pub fn folder(kept: &Path, temp: &Path) -> Result<PathBuf, String> {
    let failed = |error: io::Error| format!("the compiled rules cannot be read: {error}");
    fs::create_dir_all(kept).map_err(failed)?;
    if is_private(kept) {
        return Ok(kept.to_owned());
    }
    let own = temp.join(NAME);
    if own.is_dir() {
        return Ok(own);
    }
    DirBuilder::new().mode(0o700).create(&own).map_err(failed)?;
    let account = fs::metadata(&own).map_err(failed)?.uid();
    for file in compiled(kept).map_err(failed)? {
        // The scanner refuses the file of another account, so no copy of it may hide whose it was.
        let is_own = fs::metadata(&file).map_err(failed)?.uid() == account;
        if is_own && let Some(name) = file.file_name() {
            place(&file, &own.join(name)).map_err(failed)?;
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
    keep(&used, kept)?;
    Ok(done)
}

/// Keeps what the scanner compiled in `used`, the folder that `folder` gave, and `kept` lacks.
fn keep(used: &Path, kept: &Path) -> Result<(), String> {
    if used == kept {
        return Ok(());
    }
    let failed = |error: io::Error| format!("the compiled rules cannot be kept: {error}");
    let there = compiled(kept).map_err(failed)?;
    for file in compiled(used).map_err(failed)? {
        if let Some(name) = file.file_name()
            && !there.contains(&kept.join(name))
        {
            // Another run reads the folder at any time, so a file comes there whole.
            let new = kept.join(format!("new-{}", crate::work::unique()));
            place(&file, &new)
                .and_then(|()| fs::rename(&new, kept.join(name)))
                .map_err(failed)?;
        }
    }
    Ok(())
}

/// The same file under a second name, or a copy on another disk. A right to write that others got
/// would make the scanner refuse it.
fn place(from: &Path, to: &Path) -> io::Result<()> {
    if fs::hard_link(from, to).is_err() {
        fs::copy(from, to)?;
        fs::set_permissions(to, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub(crate) fn flag(folder: &Path) -> OsString {
    let mut flag = OsString::from("--rule-cache-dir=");
    flag.push(folder);
    flag
}
