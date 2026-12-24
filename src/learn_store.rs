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

/// Whether a branch of this repository has a count that a pass would end. It starts no Git, so a pass with no open count costs none.
pub(crate) fn has_open_count(root: &Path) -> bool {
    let Ok(one) = shelf::place(root, FOLDER, "") else {
        return false;
    };
    let mut records = one.parent().into_iter().flat_map(entries);
    records.any(|file| {
        fs::read(file)
            .ok()
            .and_then(|bytes| shelf::unseal::<Record>(&bytes))
            .is_some_and(|record| record.has_open_count())
    })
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
        let found = fs::metadata(&self.file);
        let Ok(found) = found else {
            return Ok(Record::new(&self.branch));
        };
        if is_old(&self.file) {
            return Ok(Record::new(&self.branch));
        }
        let is_small = found.is_file() && found.len() <= LARGEST;
        is_small
            .then(|| fs::read(&self.file).ok())
            .flatten()
            .and_then(|bytes| shelf::unseal::<Record>(&bytes))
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
        fs::create_dir_all(self.file.parent()?).ok()?;
        let file = File::create(self.file.with_extension("lock")).ok()?;
        let until = Instant::now() + wait;
        loop {
            match file.try_lock() {
                Ok(()) => return Some(file),
                Err(TryLockError::WouldBlock) if Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(_) => return None,
            }
        }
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
