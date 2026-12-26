//! The counts of each thread in the data folder. A turn end reads what its record got since the last one.

use crate::approval::now;
use crate::git;
use crate::learn_store;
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

/// Counts what is new in the record of a thread. When its work was handed over and `may_tell` holds, gives the lines on what repeated.
/// A record that cannot be read is no fault of the turn.
pub(crate) fn turn_end(record: &Path, root: &Path, may_tell: bool) -> Option<Vec<String>> {
    let (rows, size) = opened(record)?;
    let name = record.to_str()?;
    let project = project(root)?;
    let folder = folder()?;
    let start = sha256_hex(name.as_bytes());
    let file = folder.join(format!("{start}-{project}.json"));
    // A record that is shorter now was written anew.
    let is_whole = |seen: &Seen| seen.is_of(name) && seen.place <= size;
    let kept = load(&file).filter(is_whole);
    if kept.is_none() {
        remove_old(&folder);
    }
    // A thread can go from one project to another, and each one counts its own part.
    let others = files(&folder).filter(|other| {
        let name = other.file_name().and_then(|name| name.to_str());
        *other != file && name.is_some_and(|name| name.starts_with(&start))
    });
    let others = others.filter_map(|other| load(&other)).filter(is_whole);
    let place = others.map(|other| other.place).max().unwrap_or(0);
    let mut seen = kept.unwrap_or_else(|| Seen::new(&project, name, place));
    seen.place = seen.place.max(place);
    let before = (seen.place, seen.is_delivered);
    read(&mut seen, rows)?;
    let lines = (may_tell && seen.is_delivered)
        .then(|| untold(&mut seen, &folder))
        .flatten();
    if before != (seen.place, seen.is_delivered) {
        seen.at = now();
        Store::save_stats(&file, &serde_json::to_vec(&seen).ok()?).ok()?;
    }
    lines
}

fn read(seen: &mut Seen, mut rows: File) -> Option<()> {
    rows.seek(SeekFrom::Start(seen.place)).ok()?;
    let mut bytes = Vec::new();
    rows.take(PIECE).read_to_end(&mut bytes).ok()?;
    match bytes.iter().rposition(|byte| *byte == b'\n') {
        Some(end) => seen.read(bytes.get(..=end)?),
        // A row that is longer than a piece holds no command.
        None if bytes.len() as u64 == PIECE => seen.place += PIECE,
        None => {}
    }
    Some(())
}

/// Each repeat is told one time in a project, and stored as told before it is said. While another session does that, this one waits for its next turn end.
fn untold(seen: &mut Seen, folder: &Path) -> Option<Vec<String>> {
    let file = folder.join(format!("{}.told", seen.project));
    let _lock = learn_store::lock(&file, Duration::ZERO)?;
    seen.is_delivered = false;
    let mut told = fs::read_to_string(&file).unwrap_or_default();
    let mut all = of_project(folder, &seen.project);
    all.retain(|other| other.record != seen.record);
    let is_told = |name: &str| told.lines().any(|line| line == name);
    let this = std::slice::from_ref(seen);
    let all: Vec<&Seen> = all.iter().chain(this).collect();
    let found = look_back::untold(&all, seen, &is_told, &row);
    if found.is_empty() {
        return None;
    }
    for (name, _) in &found {
        told.push_str(name);
        told.push('\n');
    }
    Store::save_stats(&file, told.as_bytes()).ok()?;
    Some(found.into_iter().map(|(_, line)| line).collect())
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

fn of_project(folder: &Path, project: &str) -> Vec<Seen> {
    let end = format!("-{project}.json");
    let of_it = files(folder).filter(|file| {
        let name = file.file_name().and_then(|name| name.to_str());
        name.is_some_and(|name| name.ends_with(&end)) && !is_old(file)
    });
    of_it.filter_map(|file| load(&file)).collect()
}

/// What repeated in the threads of the project of `root`.
pub(crate) fn told(root: &Path) -> Vec<String> {
    let all = || Some(of_project(&folder()?, &project(root)?));
    let all = all().unwrap_or_default();
    look_back::told(&all.iter().collect::<Vec<_>>(), &row)
}

fn row(seen: &Seen, place: u64) -> Option<Vec<u8>> {
    let (mut rows, _) = opened(Path::new(&seen.record))?;
    rows.seek(SeekFrom::Start(place)).ok()?;
    let mut line = Vec::new();
    let mut rows = BufReader::new(rows.take(PIECE));
    rows.read_until(b'\n', &mut line).ok()?;
    Some(line)
}
