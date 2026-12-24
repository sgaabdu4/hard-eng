//! What a killed run left behind: its processes and its temporary folders.
use crate::git;
use crate::private::{PrivateFolder, parts};
use nix::errno::Errno;
use nix::sys::signal::kill;
use nix::unistd::{Pid, getsid};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, Once, PoisonError};

/// The variable that names the record and the session of the run in each process that the run starts.
const MARK: &str = "HARD_ENG_RUN";
/// A run that ends by itself removes its record. A record that no run holds is of a killed one.
const RECORD: &str = "hard-eng-run";

enum Run {
    NotRecorded,
    NoToolYet,
    Recorded(PrivateFolder),
}

static RUN: Mutex<Run> = Mutex::new(Run::NotRecorded);

/// Runs one command of the program. The first tool that it starts makes the record.
pub(crate) fn recorded<T>(command: impl FnOnce() -> T) -> T {
    set(Run::NoToolYet);
    let done = command();
    ended();
    done
}

/// Removes the record, also before a signal ends the program.
pub(crate) fn ended() {
    set(Run::NotRecorded);
}

fn set(run: Run) {
    *RUN.lock().unwrap_or_else(PoisonError::into_inner) = run;
}

/// The command with the name of the record. Without a record its processes are never ended later.
pub(crate) fn marked(mut command: Command) -> Command {
    let mut run = RUN.lock().unwrap_or_else(PoisonError::into_inner);
    if matches!(*run, Run::NoToolYet)
        && let Ok(record) = PrivateFolder::create_beside(&git::temp_dir(), RECORD)
    {
        *run = Run::Recorded(record);
    }
    if let Run::Recorded(record) = &*run
        && let Some(name) = record.path().file_name().and_then(OsStr::to_str)
        && let Ok(session) = getsid(None)
    {
        command.env(MARK, format!("{name} {session}"));
    }
    command
}

/// A folder of a killed run. The lock keeps another start away from it.
struct Left {
    path: PathBuf,
    record: Option<String>,
    _lock: File,
}

/// Looks once in the life of the program.
pub(crate) fn leftovers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let found = left(&git::temp_dir());
        processes::end(found.iter().filter_map(|one| one.record.clone()).collect());
        for folder in found {
            checkouts(&folder.path);
            let _ = fs::remove_dir_all(&folder.path);
        }
    });
}

fn left(parent: &Path) -> Vec<Left> {
    let entries = fs::read_dir(parent).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            let (prefix, run) = of_ours(name)?;
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let lock = File::open(entry.path()).ok().filter(|_| is_folder)?;
            (has_ended(run) && is_own(&lock) && lock.try_lock().is_ok()).then(|| Left {
                path: entry.path(),
                record: (prefix == RECORD).then(|| name.to_owned()),
                _lock: lock,
            })
        })
        .collect()
}

fn of_ours(name: &str) -> Option<(&str, u32)> {
    parts(name).filter(|(prefix, run)| {
        *run > 0 && (*prefix == "analyzer-cache" || prefix.starts_with("hard-eng-"))
    })
}

/// Two signs must agree: no process has the ID, and nobody holds the lock.
fn has_ended(run: u32) -> bool {
    i32::try_from(run).is_ok_and(|run| kill(Pid::from_raw(run), None) == Err(Errno::ESRCH))
}

fn is_own(folder: &File) -> bool {
    let own = nix::unistd::geteuid().as_raw();
    folder.metadata().is_ok_and(|one| one.uid() == own)
}

/// Git keeps a list of its checkouts in the repository, so Git removes them. A link is never followed.
fn checkouts(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let tree = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir())
            && fs::symlink_metadata(tree.join(".git")).is_ok_and(|file| file.is_file())
        {
            let _ = git::forget_checkout(&tree);
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod processes {
    pub(super) fn end(_: std::collections::BTreeSet<String>) {}
}

#[cfg(target_os = "linux")]
mod processes {
    use super::MARK;
    use nix::sys::signal::{Signal, kill};
    use nix::unistd::{Pid, getsid};
    use std::collections::BTreeSet;
    use std::fs;
    use std::time::Duration;

    pub(super) fn end(killed: BTreeSet<String>) {
        if killed.is_empty() {
            return;
        }
        // A process can start another one while it is being ended.
        for _ in 0..5 {
            let found = left(&killed);
            if found.is_empty() {
                return;
            }
            for pid in found {
                let _ = kill(pid, Signal::SIGKILL);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn left(killed: &BTreeSet<String>) -> Vec<Pid> {
        let all = fs::read_dir("/proc").into_iter().flatten().flatten();
        all.filter_map(|entry| entry.file_name().to_str()?.parse().ok())
            .map(Pid::from_raw)
            .filter(|pid| *pid != Pid::this() && is_left(*pid, killed))
            .collect()
    }

    /// Other programs can use a daemon by now. It has a session of its own.
    fn is_left(pid: Pid, killed: &BTreeSet<String>) -> bool {
        let settings = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
        let mark = settings.split(|byte| *byte == 0).find_map(|setting| {
            std::str::from_utf8(setting)
                .ok()?
                .strip_prefix(MARK)?
                .strip_prefix('=')
        });
        mark.and_then(|mark| mark.split_once(' '))
            .is_some_and(|(record, session)| {
                killed.contains(record)
                    && getsid(Some(pid)).is_ok_and(|now| now.to_string() == session)
            })
    }
}

#[test]
fn only_a_whole_name_of_a_temporary_folder_names_its_run() {
    let id = crate::work::unique();
    for start in ["hard-eng-reports", "hard-eng-base-lock", "analyzer-cache"] {
        assert_eq!(
            of_ours(&format!("{start}-42-{id}")),
            Some((start, 42)),
            "{start}"
        );
    }
    for name in [
        format!("hard-eng-reports-0-{id}"),
        format!("hard-eng-reports-042-{id}"),
        format!("hard-eng-reports-+42-{id}"),
        format!("hard-eng-reports-42-0{id}"),
        format!("hard-eng-reports-42-{}", u64::MAX),
        format!("notes-42-{id}"),
    ] {
        assert_eq!(of_ours(&name), None, "{name}");
    }
}
