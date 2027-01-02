//! Old files in the data folder: stored results, unused tool versions and what a cut-off write left.
use crate::analyzer::kept;
use crate::store::{self, Store};
use crate::{booking, git, origin, tools, unsaved, work};
use std::collections::BTreeSet;
use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant, SystemTime};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const RESULT_KEPT: Duration = DAY.saturating_mul(14);
/// How long a run beside the check may count the copies of unsaved files. The hook has less.
const COPIES_TIME: Duration = Duration::from_secs(60);
const TOOL_KEPT: Duration = DAY.saturating_mul(30);
/// A use is marked once a day, so a result that a run uses now was marked less than this ago.
const IN_USE: Duration = DAY.saturating_mul(2);
const STORE_SIZE: u64 = 5_000_000_000;
/// What Dart's own editor server keeps. `dart analyze` by itself removes nothing.
const ANALYZER_SIZE: u64 = 1_000_000_000;
const TOLD_ABOVE: u64 = 100_000_000;
const LOCK: &str = "clean.lock";
const COVER_THAT_GOES: &str = "cover-that-goes";
/// The folders of the data folder in which the program writes a file under another name first.
const WRITTEN: [&[&str]; 9] = [
    &[],
    &["install-stat"],
    &["turn-ends"],
    &["turn-owed"],
    &["turn-unjudged"],
    &["turn-starts"],
    &["turn-results"],
    &["look-back"],
    &["advisories", "releases"],
];

type Kind = fn(&mut Sweep) -> io::Result<()>;

/// Each kind with the name of the stamp of its last cleaning.
const KINDS: [(&str, Kind); 7] = [
    ("cleaned-results", results),
    ("cleaned-analyzer", analyzer),
    ("cleaned-tools", tool_versions),
    ("cleaned-leftovers", leftovers),
    ("cleaned-cover", raw_cover),
    ("cleaned-unsaved", |sweep| {
        unsaved_copies(sweep, COPIES_TIME)
    }),
    ("cleaned-records", old_records),
];

/// The end of `check` and `verify`. Nothing here changes the exit code.
pub(crate) fn after(code: ExitCode) -> ExitCode {
    clean();
    code
}

fn clean() {
    let ci = |writer| origin::in_ci(&writer, std::env::var_os("CI"));
    if origin::current().map_or(true, ci) {
        return;
    }
    let Ok(data) = tools::data_dir_from_env() else {
        return;
    };
    let due: Vec<_> = KINDS
        .iter()
        .filter(|(stamp, _)| is_due(&data.join(stamp)))
        .collect();
    if due.is_empty() {
        return;
    }
    let Ok(lock) = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .custom_flags(nix::libc::O_NOFOLLOW)
        .open(data.join(LOCK))
    else {
        return;
    };
    if lock.try_lock().is_err() || !booking::idle(&store::bookings(&data)) {
        return;
    }
    let mut sweep = Sweep::new(data, nix::unistd::geteuid().as_raw());
    for (stamp, kind) in due {
        if kind(&mut sweep).is_ok() {
            let _ = Store::save_stats(&sweep.data.join(stamp), b"");
        }
    }
    if sweep.removed > TOLD_ABOVE {
        eprintln!(
            "hard-eng: removed {} MB of old files from {}",
            sweep.removed / 1_000_000,
            git::shown(&sweep.data)
        );
    }
}

fn is_due(stamp: &Path) -> bool {
    match fs::symlink_metadata(stamp).and_then(|found| found.modified()) {
        Ok(at) => at.elapsed().unwrap_or_else(|later| later.duration()) >= DAY,
        Err(error) => error.kind() == ErrorKind::NotFound,
    }
}

/// A time in the future counts as now.
fn age(found: &Metadata) -> Duration {
    let at = found.modified().unwrap_or_else(|_| SystemTime::now());
    at.elapsed().unwrap_or_default()
}

/// A hit is a use. One mark a day for each result is enough.
pub(crate) fn used_result(entry: &Path, found: &Metadata) {
    if age(found) >= DAY {
        let _ = File::open(entry).and_then(|folder| folder.set_modified(SystemTime::now()));
    }
}

/// The stamp is beside the folder of the version, so the content of that folder stays as it is.
fn stamp_of(version: &Path) -> Option<PathBuf> {
    let name = version.file_name()?.to_str()?;
    Some(version.with_file_name(format!(".used-{name}")))
}

/// The stamp of an earlier install of the same version says nothing about this one.
pub(crate) fn new_tool(version: &Path) {
    if let Some(stamp) = stamp_of(version) {
        let _ = fs::remove_file(stamp);
    }
}

/// Whoever resolves a tool marks it, at most once a day.
pub(crate) fn used_tool(version: &Path) {
    if let Some(stamp) = stamp_of(version)
        && fs::symlink_metadata(&stamp).map_or(true, |found| age(&found) >= DAY)
    {
        let _ = Store::save_stats(&stamp, b"");
    }
}

struct Entry {
    name: String,
    path: PathBuf,
    found: Metadata,
}

impl Entry {
    /// A name that the program gives to a write that is not done: the prefix, a process and a number.
    fn is_cut_off(&self, prefix: &str) -> bool {
        let number =
            |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        self.name
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_prefix('-'))
            .and_then(|rest| rest.split_once('-'))
            .is_some_and(|(run, id)| number(run) && number(id))
    }
}

struct Sweep {
    data: PathBuf,
    account: u32,
    removed: u64,
}

impl Sweep {
    fn new(data: PathBuf, account: u32) -> Sweep {
        Sweep {
            data,
            account,
            removed: 0,
        }
    }

    /// What is in a folder of the account. A missing folder and a link hold nothing.
    fn entries(&self, folder: &Path) -> io::Result<Vec<Entry>> {
        match fs::symlink_metadata(folder) {
            Ok(found) if found.is_dir() && found.uid() == self.account => {}
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => return Ok(Vec::new()),
        }
        let mut entries = Vec::new();
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let found = entry.metadata()?;
            if let Ok(name) = entry.file_name().into_string()
                && found.uid() == self.account
            {
                let path = entry.path();
                entries.push(Entry { name, path, found });
            }
        }
        Ok(entries)
    }

    /// The entries of a folder below the data folder, with no link on the way.
    fn below(&self, parts: &[&str]) -> io::Result<Vec<Entry>> {
        let mut folder = self.data.clone();
        for part in parts {
            folder.push(part);
            match fs::symlink_metadata(&folder) {
                Ok(found) if found.is_dir() => {}
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
                _ => return Ok(Vec::new()),
            }
        }
        self.entries(&folder)
    }

    fn remove_folder(&mut self, folder: &Path) -> io::Result<()> {
        let size = size(folder);
        fs::remove_dir_all(folder)?;
        self.removed += size;
        Ok(())
    }

    /// Under the name of a cut-off write first, so no run reads a part of it, and what a killed
    /// run leaves goes with the other cut-off writes.
    fn remove_whole(&mut self, folder: &Path, prefix: &str) -> io::Result<()> {
        let name = format!("{prefix}-{}-{}", std::process::id(), work::unique());
        let aside = folder.with_file_name(name);
        fs::rename(folder, &aside)?;
        self.remove_folder(&aside)
    }

    /// A run can have used the result since it was listed.
    fn remove_result(&mut self, entry: &Path) -> io::Result<()> {
        if age(&fs::symlink_metadata(entry)?) < IN_USE {
            return Ok(());
        }
        self.remove_whole(entry, "incoming")
    }
}

/// The bytes of the files. A link is not followed.
fn size(path: &Path) -> u64 {
    match fs::symlink_metadata(path) {
        Ok(found) if found.is_dir() => fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| size(&entry.path()))
            .sum(),
        Ok(found) => found.len(),
        Err(_) => 0,
    }
}

/// Results that were not used for 14 days, then the longest unused while the store is too large.
fn results(sweep: &mut Sweep) -> io::Result<()> {
    let mut done = Ok(());
    let mut kept = Vec::new();
    for entry in sweep.below(&["store"])? {
        if !store::is_key(&entry.name) || !entry.found.is_dir() {
            continue;
        }
        let age = age(&entry.found);
        if age >= RESULT_KEPT {
            done = done.and(sweep.remove_result(&entry.path));
        } else {
            kept.push((age, size(&entry.path), entry.path));
        }
    }
    let mut total: u64 = kept.iter().map(|(_, size, _)| size).sum();
    kept.sort_by_key(|one| std::cmp::Reverse(one.0));
    for (age, size, path) in kept {
        if total <= STORE_SIZE || age < IN_USE {
            break;
        }
        done = done.and(sweep.remove_result(&path));
        total -= size;
    }
    done
}

/// The same after each new copy, because not every session ends with a check.
pub(crate) fn old_copies(data: PathBuf, limit: Duration) {
    let _ = unsaved_copies(
        &mut Sweep::new(data, nix::unistd::geteuid().as_raw()),
        limit,
    );
}

/// Copies of unsaved files that are 14 days old, and the oldest while all are too large.
/// What the limit leaves over waits for the next time.
fn unsaved_copies(sweep: &mut Sweep, limit: Duration) -> io::Result<()> {
    let began = Instant::now();
    let (mut done, mut total) = (Ok(()), 0);
    let mut entries = sweep.below(&[unsaved::FOLDER])?;
    entries.sort_by_key(|entry| age(&entry.found));
    for entry in entries {
        let is_old = age(&entry.found) >= RESULT_KEPT;
        if !is_old && began.elapsed() < limit {
            total += size(&entry.path);
        }
        let goes = entry.found.is_dir() && (is_old || total > STORE_SIZE / 5);
        if goes && began.elapsed() < 2 * limit {
            done = done.and(sweep.remove_folder(&entry.path));
        }
    }
    done
}

/// The longest unused files of the Dart analyzer, while they are too large. Its compiled plugins stay: a run that loses one says nothing and misses its findings.
fn analyzer(sweep: &mut Sweep) -> io::Result<()> {
    let mut kept = Vec::new();
    let mut sdks = sweep.below(&[kept::FOLDER])?;
    sdks.retain(|sdk| sdk.found.is_dir());
    for sdk in &sdks {
        for part in sweep.entries(&sdk.path.join(".analysis-driver"))? {
            let files = sweep.entries(&part.path)?.into_iter();
            let files = files.filter(|file| file.found.is_file());
            kept.extend(files.map(|file| (last_use(&file.found), file.found.len(), file)));
        }
    }
    let mut total: u64 = kept.iter().map(|(_, size, _)| size).sum();
    if total <= ANALYZER_SIZE {
        return Ok(());
    }
    // The next session start then fills in beside the session what is missing.
    for sdk in &sdks {
        kept::forget(&sdk.path)?;
    }
    kept.sort_by_key(|one| one.0);
    let mut done = Ok(());
    for (_, size, entry) in kept {
        if total <= ANALYZER_SIZE {
            break;
        }
        done = done.and(fs::remove_file(&entry.path).map(|()| sweep.removed += size));
        total -= size;
    }
    done
}

/// Some disks note no read, so a write counts too.
fn last_use(found: &Metadata) -> SystemTime {
    let times = [found.accessed(), found.modified()];
    let latest = times.into_iter().flatten().max();
    latest.unwrap_or(SystemTime::UNIX_EPOCH)
}

/// Tool versions that no program used for 30 days. The pin of this program stays.
fn tool_versions(sweep: &mut Sweep) -> io::Result<()> {
    let lock = tools::embedded_lock().map_err(io::Error::other)?;
    let is_version = |name: &str| {
        name.starts_with(|first: char| first.is_ascii_digit())
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    let mut done = Ok(());
    for tool in sweep.below(&["tools"])? {
        let pinned = lock.tools.get(&tool.name).map(|one| one.version.as_str());
        let entries = sweep.entries(&tool.path)?;
        for version in &entries {
            let is_old = version.found.is_dir() && is_version(&version.name);
            if !is_old || pinned == Some(version.name.as_str()) {
                continue;
            }
            let Some(stamp) = stamp_of(&version.path) else {
                continue;
            };
            done = done.and(match fs::symlink_metadata(&stamp) {
                Err(error) if error.kind() == ErrorKind::NotFound => Store::save_stats(&stamp, b""),
                Err(error) => Err(error),
                Ok(used) if used.is_file() && age(&used) >= TOOL_KEPT => sweep
                    .remove_whole(&version.path, ".staging")
                    .and_then(|()| fs::remove_file(&stamp)),
                Ok(_) => Ok(()),
            });
        }
        // What install added beside a version goes when that version is gone.
        for added in &entries {
            let version = added.name.strip_prefix("bin-");
            let version = version.filter(|one| is_version(one));
            if added.found.is_dir() && version.is_some_and(|one| !tool.path.join(one).exists()) {
                done = done.and(sweep.remove_folder(&added.path));
            }
        }
    }
    done
}

/// Downloads and writes that were cut off more than a day ago.
fn leftovers(sweep: &mut Sweep) -> io::Result<()> {
    let is_old = |entry: &Entry, prefix: &str| entry.is_cut_off(prefix) && age(&entry.found) >= DAY;
    let mut done = Ok(());
    let mut folders = Vec::new();
    for entry in sweep.below(&["store"])? {
        if entry.found.is_dir() && is_old(&entry, "incoming") {
            folders.push(entry.path);
        }
    }
    let mut writes = Vec::new();
    for tool in sweep.below(&["tools"])? {
        for entry in sweep.entries(&tool.path)? {
            if entry.found.is_dir() && is_old(&entry, ".staging") {
                folders.push(entry.path);
            } else if entry.found.is_file() && is_old(&entry, "writing") {
                writes.push(entry.path);
            }
        }
    }
    for parts in WRITTEN {
        let entries = sweep.below(parts)?.into_iter();
        let old = entries.filter(|entry| entry.found.is_file() && is_old(entry, "writing"));
        writes.extend(old.map(|entry| entry.path));
    }
    for folder in folders {
        done = done.and(sweep.remove_folder(&folder));
    }
    for file in writes {
        let size = size(&file);
        done = done.and(fs::remove_file(file).map(|()| sweep.removed += size));
    }
    done
}

/// What `records` holds, and the folders there of the projects below the top.
fn in_records(sweep: &Sweep) -> io::Result<Vec<Entry>> {
    let mut found = sweep.below(&["records"])?;
    for project in sweep.below(&["records"])? {
        if project.name.starts_with("in-") {
            found.extend(sweep.entries(&project.path).unwrap_or_default());
        }
    }
    Ok(found)
}

fn is_tree(name: &str) -> bool {
    name.len() >= 40 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The records of a tree that no run wrote for 14 days. No record is no pass, and a run makes it again.
fn old_records(sweep: &mut Sweep) -> io::Result<()> {
    let is_old = |entry: &Entry| age(&entry.found) >= RESULT_KEPT;
    let mut goes = BTreeSet::new();
    for tree in in_records(sweep)? {
        // The rest goes on another day.
        if goes.len() == 1000 {
            break;
        }
        if tree.is_cut_off("incoming") {
            goes.insert(tree.path);
        } else if is_tree(&tree.name)
            && tree.found.is_dir()
            && is_old(&tree)
            && sweep
                .entries(&tree.path)
                .is_ok_and(|held| held.iter().all(is_old))
        {
            let name = format!("incoming-{}-{}", std::process::id(), work::unique());
            let aside = tree.path.with_file_name(name);
            if fs::rename(&tree.path, &aside).is_ok() {
                goes.insert(aside);
            }
        }
    }
    remove_beside(&goes)
}

/// What versions up to 0.1.28 left: up to millions of small files, so nobody waits while they go.
fn raw_cover(sweep: &mut Sweep) -> io::Result<()> {
    let trees = in_records(sweep)?;
    let mut old = Vec::new();
    for tree in trees.iter().filter(|tree| is_tree(&tree.name)) {
        for run in sweep.entries(&tree.path).unwrap_or_default() {
            if run.name.starts_with("deno-test-") {
                let found = sweep.entries(&run.path).unwrap_or_default().into_iter();
                old.extend(found.filter(|one| {
                    let is_old = one.name == "cover" && age(&one.found) >= DAY;
                    one.found.is_dir() && (is_old || one.name == COVER_THAT_GOES)
                }));
            }
        }
    }
    // The rest goes on another day: a command has room for about a megabyte of names.
    old.truncate(2000);
    // The program that removes goes on after the lock is free, when a run can write its cover at the old name again.
    // What it leaves when it is stopped has a name that the next cleaning finds.
    let mut goes = BTreeSet::new();
    for one in old {
        let to = one.path.with_file_name(COVER_THAT_GOES);
        if one.path == to || fs::rename(&one.path, &to).is_ok() {
            goes.insert(to);
        }
    }
    remove_beside(&goes)?;
    if goes.is_empty() {
        return Ok(());
    }
    eprintln!(
        "hard-eng: the raw test cover of {} old Deno runs is being removed from {}",
        goes.len(),
        git::shown(&sweep.data.join("records"))
    );
    Ok(())
}

/// By a program of its own, so nobody waits for it.
fn remove_beside(goes: &BTreeSet<PathBuf>) -> io::Result<()> {
    if goes.is_empty() {
        return Ok(());
    }
    Command::new("nice")
        .args(["/bin/rm", "-rf", "--"])
        .args(goes)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    Ok(())
}

#[test]
fn a_result_of_another_account_stays() -> Result<(), Box<dyn std::error::Error>> {
    let folder = work::TempFolder::create("clean-account")?;
    let entry = folder.path().join("store").join("a".repeat(64));
    fs::create_dir_all(&entry)?;
    File::open(&entry)?.set_modified(SystemTime::now() - RESULT_KEPT - DAY)?;
    let own = fs::metadata(&entry)?.uid();
    results(&mut Sweep::new(folder.path().to_owned(), own + 1))?;
    let stays = entry.exists();
    results(&mut Sweep::new(folder.path().to_owned(), own))?;
    assert_eq!((stays, entry.exists()), (true, false));
    Ok(())
}
