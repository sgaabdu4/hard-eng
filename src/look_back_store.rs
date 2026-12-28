//! The counts of each thread in the data folder. A turn end reads what its record got since the last one.

use crate::approval::now;
use crate::git::{self, HeldFile};
use crate::learn_store;
use crate::lessons::{Answer, Check, Lessons};
use crate::look_back::{self, Seen};
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// What one turn end reads at most. The next one goes on from there.
const PIECE: u64 = 32 * 1024 * 1024;
const LARGEST: u64 = 256 * 1024;
/// The seconds that the check of an answer has to land, also in another form than at the answer.
const LANDS: u64 = 7 * 24 * 60 * 60;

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

/// Counts what is new in the record of a thread. When its work was handed over, gives the lines on what repeated.
/// `is_quiet` holds when the turn end has nothing else to say. `is_done` asks Git, so it is called only with something new to look at.
/// A record that cannot be read is no fault of the turn.
pub(crate) fn turn_end(
    record: &Path,
    root: &Path,
    is_quiet: bool,
    is_done: &dyn Fn() -> bool,
) -> Option<Vec<String>> {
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
    let before = (seen.place, seen.is_delivered, seen.has_news);
    read(&mut seen, rows)?;
    let may_tell = is_quiet && (seen.is_delivered || seen.has_news && is_done());
    let lines = may_tell.then(|| untold(&mut seen, root, &folder)).flatten();
    if before != (seen.place, seen.is_delivered, seen.has_news) {
        seen.at = now();
        let saved = serde_json::to_vec(&seen).ok();
        // What was asked is stored already, so it is said in each case.
        saved.and_then(|bytes| Store::save_stats(&file, &bytes).ok());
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

/// A file of the project of `root` that no age removes.
pub(crate) fn project_file(root: &Path, ending: &str) -> Option<PathBuf> {
    Some(folder()?.join(format!("{}.{ending}", project(root)?)))
}

fn lessons_file(folder: &Path, project: &str) -> PathBuf {
    folder.join(format!("{project}.lessons"))
}

/// None when the file is there and cannot be read, so that nothing is saved over it.
fn lessons(file: &Path) -> Option<Lessons> {
    match fs::read(file) {
        Ok(bytes) => Lessons::of(&bytes),
        Err(error) if error.kind() == ErrorKind::NotFound => Lessons::of(&[]),
        Err(_) => None,
    }
}

fn save(file: &Path, lessons: &Lessons) -> Option<()> {
    Store::save_stats(file, &serde_json::to_vec(lessons).ok()?).ok()
}

/// What is asked is stored before it is said. While another session does that, this one waits for its next turn end.
fn untold(seen: &mut Seen, root: &Path, folder: &Path) -> Option<Vec<String>> {
    let file = lessons_file(folder, &seen.project);
    let _lock = learn_store::lock(&file, Duration::ZERO)?;
    seen.is_delivered = false;
    seen.has_news = false;
    let mut lessons = lessons(&file)?;
    if lessons.has_asked(seen.origin()) {
        return None;
    }
    let mut all = of_project(folder, &seen.project);
    all.retain(|other| other.record != seen.record);
    let this = std::slice::from_ref(seen);
    let all: Vec<&Seen> = all.iter().chain(this).collect();
    let thread = seen.origin();
    let now = now() / 1000;
    let added = |name: &str, when| lessons.added(name, now, |one, by| check(root, one, by, when));
    let found = look_back::untold(&all, seen, &added, &row);
    if found.is_empty() {
        return None;
    }
    let lines = found.iter();
    let lines = lines.map(|(name, line)| lessons.ask(name, thread, line, now));
    let lines = lines.collect();
    save(&file, &lessons)?;
    Some(lines)
}

/// Where the check was in this checkout when the failure of that second came. A file that is not there, or not as it was at the answer, gets its time to land.
fn check(root: &Path, answer: &Answer, by: &str, when: u64) -> Check {
    if when <= answer.at {
        return Check::Unknown;
    }
    let Some(blob) = &answer.blob else {
        return Check::There;
    };
    let is_late = when > answer.at + LANDS;
    match git::held_at(root, by, blob, when) {
        Ok(Some(HeldFile::Same)) => Check::There,
        Ok(Some(HeldFile::Other)) if is_late => Check::There,
        Ok(Some(HeldFile::Nothing)) if is_late => Check::Missing,
        _ => Check::Unknown,
    }
}

/// Stores what became of a lesson: the check that ends it, with the id of its file, or why nothing has to change.
pub(crate) fn answer(
    root: &Path,
    id: &str,
    by: Option<String>,
    blob: Option<String>,
    reason: Option<&str>,
) -> Result<(), String> {
    const NO_PLACE: &str = "the lessons of this project cannot be stored. Next step: make the data folder of Hard Eng writable, and run the same command in the project folder.";
    let place = || Some((folder()?, project(root)?));
    let (folder, project) = place().ok_or(NO_PLACE)?;
    let file = lessons_file(&folder, &project);
    let _lock = learn_store::lock(&file, Duration::from_secs(10)).ok_or(NO_PLACE)?;
    let mut lessons = lessons(&file).ok_or(NO_PLACE)?;
    let name = lessons.named(id)?;
    let answer = Answer {
        at: now() / 1000,
        by,
        blob,
        reason: reason.map(str::to_owned),
    };
    lessons.answer(&name, answer);
    save(&file, &lessons).ok_or(NO_PLACE)?;
    Ok(())
}

/// What became of the lessons of the project of `root`.
pub(crate) fn counted(root: &Path) -> Option<String> {
    lessons(&lessons_file(&folder()?, &project(root)?))?.told()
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
    let is_answer = |file: &PathBuf| {
        file.extension()
            .is_some_and(|end| end == "lessons" || end == "raised")
    };
    for file in files(folder).filter(|file| is_old(file) && !is_answer(file)) {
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
