//! The counts of each thread in the data folder. A turn end reads what its record got since the last one.

use crate::approval::now;
use crate::git;
use crate::look_back::{self, Seen};
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// What one turn end reads at most. The next one goes on from there.
const PIECE: u64 = 32 * 1024 * 1024;
const LARGEST: u64 = 256 * 1024;

fn folder() -> Option<PathBuf> {
    Some(data_dir_from_env().ok()?.join("look-back"))
}

/// Only a regular file is opened: a pipe would wait for a writer.
fn opened(record: &Path) -> Option<(File, u64)> {
    let found = fs::metadata(record).ok().filter(fs::Metadata::is_file)?;
    Some((File::open(record).ok()?, found.len()))
}

fn load(file: &Path) -> Option<Seen> {
    let (kept, size) = opened(file)?;
    let mut bytes = Vec::new();
    kept.take(LARGEST).read_to_end(&mut bytes).ok()?;
    (size <= LARGEST).then(|| serde_json::from_slice(&bytes).ok())?
}

/// The new rows of a record, counted, for `keep`.
pub(crate) struct Look {
    seen: Seen,
    file: PathBuf,
    is_new: bool,
}

/// None when nothing is new. A record that cannot be read is no fault of the turn.
pub(crate) fn look(record: &Path) -> Option<Look> {
    let (mut rows, size) = opened(record)?;
    let name = record.to_str()?;
    let file = folder()?.join(format!("{}.json", sha256_hex(name.as_bytes())));
    // A record that is shorter now was written anew.
    let kept = load(&file).filter(|seen| seen.is_of(name) && seen.place <= size);
    let is_new = kept.is_none();
    let mut seen = kept.unwrap_or_else(|| Seen::new("", name));
    if seen.place == size {
        return None;
    }
    rows.seek(SeekFrom::Start(seen.place)).ok()?;
    let mut bytes = Vec::new();
    rows.take(PIECE).read_to_end(&mut bytes).ok()?;
    let whole = bytes.iter().rposition(|byte| *byte == b'\n');
    match whole {
        Some(end) => seen.read(bytes.get(..=end)?),
        // A row that is longer than a piece holds no command.
        None if bytes.len() as u64 == PIECE => seen.place += PIECE,
        None => return None,
    }
    Some(Look { seen, file, is_new })
}

impl Look {
    /// The project is asked after the check, which knows it already, so this starts no Git.
    pub(crate) fn keep(mut self, root: &Path) -> Option<()> {
        if self.is_new {
            self.seen.project = project(root)?;
            remove_old(self.file.parent()?);
        }
        self.seen.at = now();
        let bytes = serde_json::to_vec(&self.seen).ok()?;
        Store::save_stats(&self.file, &bytes).ok()
    }
}

/// One name for all worktrees of a repository.
fn project(root: &Path) -> Option<String> {
    let common = git::common_dir(root).ok()?;
    let common = fs::canonicalize(&common).unwrap_or(common);
    Some(sha256_hex(common.as_os_str().as_encoded_bytes()))
}

fn files(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let found = fs::read_dir(folder).into_iter().flatten().flatten();
    found.map(|entry| entry.path())
}

fn is_old(file: &Path) -> bool {
    let changed = fs::metadata(file).and_then(|found| found.modified());
    changed.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > KEPT))
}

fn remove_old(folder: &Path) {
    for file in files(folder).filter(|file| is_old(file)) {
        fs::remove_file(file).ok();
    }
}

/// What repeated in the threads of the project of `root`.
pub(crate) fn told(root: &Path) -> Vec<String> {
    let all = || {
        let project = project(root)?;
        let kept = files(&folder()?).filter(|file| !is_old(file));
        let kept = kept.filter_map(|file| load(&file));
        Some(kept.filter(|seen| seen.project == project).collect())
    };
    let all: Vec<Seen> = all().unwrap_or_default();
    look_back::told(&all, &|seen, place| row(Path::new(&seen.record), place))
}

fn row(record: &Path, place: u64) -> Option<Vec<u8>> {
    let (mut rows, _) = opened(record)?;
    rows.seek(SeekFrom::Start(place)).ok()?;
    let mut line = Vec::new();
    let mut rows = BufReader::new(rows.take(PIECE));
    rows.read_until(b'\n', &mut line).ok()?;
    Some(line)
}
