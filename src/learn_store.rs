//! The Learn record of one branch in the data folder: sealed, written by rename, under a lock.

use crate::blocked_write::shelf;
use crate::git::{self, GitError};
use crate::learn::Record;
use crate::store::Store;
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FOLDER: &str = "learn";
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// A larger file was not written here.
const LARGEST: u64 = 64 * 1024;

pub(crate) struct Book {
    file: PathBuf,
    pub branch: String,
}

/// Whether a pass would change a record of this repository. It starts no Git, so a pass with nothing to end costs none.
pub(crate) fn a_pass_changes(root: &Path) -> bool {
    let Ok(one) = shelf::place(root, FOLDER, "") else {
        return false;
    };
    let all = one.parent().into_iter().flat_map(entries);
    let mut records = all.filter(|file| file.extension().is_some_and(|end| end == "json"));
    records
        .any(|file| !is_old(&file) && unsealed(&file).is_some_and(|record| record.a_pass_changes()))
}

/// None for what is no whole record. Only a regular file of a size that is written here is opened.
fn unsealed(file: &Path) -> Option<Record> {
    let found = fs::metadata(file).ok()?;
    let is_small = found.is_file() && found.len() <= LARGEST;
    let bytes = is_small.then(|| fs::read(file).ok()).flatten()?;
    shelf::unseal(&bytes)
}

fn is_old(path: &Path) -> bool {
    let changed = fs::metadata(path).and_then(|found| found.modified());
    changed.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > KEPT))
}

impl Book {
    /// None for a detached HEAD, for which nothing is stored.
    pub(crate) fn of(root: &Path) -> Result<Option<Book>, String> {
        let Some(branch) = git::branch(root).map_err(|GitError(why)| why)? else {
            return Ok(None);
        };
        let file = shelf::place(root, FOLDER, &branch)?;
        Ok(Some(Book { file, branch }))
    }

    /// A file that is no whole record is named with its repair, and never read as an empty one.
    pub(crate) fn read(&self) -> Result<Record, String> {
        if fs::metadata(&self.file).is_err() || is_old(&self.file) {
            return Ok(Record::new(&self.branch));
        }
        unsealed(&self.file)
            .filter(|record| record.is_of(&self.branch))
            .ok_or_else(|| {
                format!(
                    "The Learn record of this branch cannot be read: {}. Next step: run `rm {}`.",
                    git::shown(&self.file),
                    git::shell_word(&self.file)
                )
            })
    }

    /// The lock ends with the file. None when another writer held it for the whole wait.
    pub(crate) fn lock(&self, wait: Duration) -> Option<File> {
        lock(&self.file, wait)
    }

    pub(crate) fn save(&self, mut record: Record) -> Result<(), String> {
        record.trim();
        remove_old(self.file.parent().and_then(Path::parent));
        let written = shelf::seal(record).ok_or_else(|| "it has no JSON form".to_owned());
        written
            .and_then(|bytes| {
                Store::save_stats(&self.file, &bytes).map_err(|error| error.to_string())
            })
            .map_err(|why| {
                format!(
                    "{} cannot be written: {why}. Next step: make that folder writable, and then run the same command again.",
                    git::shown(&self.file)
                )
            })
    }
}

/// The lock of a file ends with the one that is given back.
pub(crate) fn lock(file: &Path, wait: Duration) -> Option<File> {
    crate::private::closed_folder(file.parent()?).ok()?;
    let path = file.with_extension("lock");
    // To open a FIFO for writing waits for a reader, and no limit ends that wait.
    if fs::metadata(&path).is_ok_and(|found| !found.is_file()) {
        return None;
    }
    let held = File::create(path).ok()?;
    let until = Instant::now() + wait;
    loop {
        match held.try_lock() {
            Ok(()) => return Some(held),
            Err(TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(_) => return None,
        }
    }
}

fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let found = fs::read_dir(folder).into_iter().flatten().flatten();
    found.map(|entry| entry.path())
}

/// A lock file stays: to remove one that another writer holds would let two write at once.
fn remove_old(all: Option<&Path>) {
    let files = all
        .into_iter()
        .flat_map(entries)
        .flat_map(|one| entries(&one));
    for file in files.filter(|file| file.extension().is_none_or(|end| end != "lock")) {
        if is_old(&file) {
            fs::remove_file(file).ok();
        }
    }
}
