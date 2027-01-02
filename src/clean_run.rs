//! What a killed run left behind: its processes and its temporary folders.
use crate::private::{PrivateFolder, parts};
use crate::{booking, git, short_folder};
use nix::errno::Errno;
use nix::sys::signal::{Signal, kill};
use nix::unistd::{Pid, getpgid, getsid};
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once, PoisonError};
use std::time::Duration;

/// The variable that names the record and the session of the run in each process that the run starts.
pub(crate) const MARK: &str = "HARD_ENG_RUN";
/// A run that ends by itself removes its record. A record that no run holds is of a killed one.
const RECORD: &str = "hard-eng-run";
const FORGET: Duration = Duration::from_secs(10);

enum Run {
    NotRecorded,
    NoToolYet,
    Recorded(PrivateFolder),
}

static RUN: Mutex<Run> = Mutex::new(Run::NotRecorded);
/// Whether the run started the jobs of the project: tests, builds or its own program, which can leave processes behind.
static JOBS: AtomicBool = AtomicBool::new(false);

/// Runs one command of the program. The first tool that it starts makes the record.
pub(crate) fn recorded<T>(command: impl FnOnce() -> T) -> T {
    set(Run::NoToolYet);
    JOBS.store(false, Ordering::Relaxed);
    let done = command();
    sweep();
    ended();
    done
}

/// Tells that the run starts jobs of the project, so its end looks for what they left.
pub(crate) fn runs_jobs() {
    JOBS.store(true, Ordering::Relaxed);
}

/// Ends what the jobs of this run left running in its session, and names what stays: a process that opened a session of
/// its own is a daemon that other runs can use. Only a run that started jobs looks, so a short hook reads nothing.
fn sweep() {
    if !JOBS.swap(false, Ordering::Relaxed) {
        return;
    }
    let own = match &*RUN.lock().unwrap_or_else(PoisonError::into_inner) {
        Run::Recorded(record) => record
            .path()
            .file_name()
            .and_then(OsStr::to_str)
            .map(str::to_owned),
        _ => None,
    };
    let (Some(own), Ok(session)) = (own, getsid(None)) else {
        return;
    };
    let left = || -> (Vec<Pid>, Vec<Pid>) {
        let running = booking::running_groups();
        booking::started_with(MARK)
            .into_iter()
            .filter(|(pid, mark)| {
                *pid != Pid::this()
                    && mark
                        .split_once(' ')
                        .is_some_and(|(record, _)| record == own)
                    && getpgid(Some(*pid)).is_ok_and(|group| !running.contains(&group.as_raw()))
            })
            .map(|(pid, _)| pid)
            .partition(|pid| getsid(Some(*pid)).is_ok_and(|now| now == session))
    };
    let (ours, apart) = left();
    if !ours.is_empty() {
        let names = named(&ours);
        for pid in &ours {
            let _ = kill(*pid, Signal::SIGTERM);
        }
        for signal in [Some(Signal::SIGKILL), None] {
            let until = std::time::Instant::now() + Duration::from_secs(1);
            let mut still = left().0;
            while !still.is_empty() && std::time::Instant::now() < until {
                // A Mac lists the processes with `ps`, so this looks seldom.
                std::thread::sleep(Duration::from_millis(100));
                still = left().0;
            }
            match signal {
                Some(signal) => {
                    for pid in &still {
                        let _ = kill(*pid, signal);
                    }
                }
                None => break,
            }
        }
        eprintln!("hard-eng: the jobs left processes running, which were ended: {names}");
    }
    if !apart.is_empty() {
        eprintln!(
            "hard-eng: the jobs started processes in a session of their own, which stay because other runs can use them: {}",
            named(&apart)
        );
    }
}

/// The program and number of each process, as far as the system tells the program.
fn named(pids: &[Pid]) -> String {
    let each = pids.iter().map(|pid| {
        let name = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        match name.trim() {
            "" => format!("process {pid}"),
            name => format!("{name} ({pid})"),
        }
    });
    each.collect::<Vec<_>>().join(", ")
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
        end(&found.iter().filter_map(|one| one.record.clone()).collect());
        for folder in found {
            checkouts(&folder.path);
            short_folder::remove_of(&folder.path);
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
            // What a killed run left can make Git wait without end, and cleaning is no result.
            let _ = booking::hurried(FORGET, || git::forget_checkout(&tree));
        }
    }
}

fn end(killed: &BTreeSet<String>) {
    if killed.is_empty() {
        return;
    }
    // A process can start another one while it is being ended.
    for _ in 0..5 {
        let found = running(killed);
        if found.is_empty() {
            return;
        }
        for pid in found {
            let _ = kill(pid, Signal::SIGKILL);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn running(killed: &BTreeSet<String>) -> Vec<Pid> {
    booking::started_with(MARK)
        .into_iter()
        .filter(|(pid, mark)| *pid != Pid::this() && is_left(*pid, mark, killed))
        .map(|(pid, _)| pid)
        .collect()
}

/// Other programs can use a daemon by now. It has a session of its own.
fn is_left(pid: Pid, mark: &str, killed: &BTreeSet<String>) -> bool {
    mark.split_once(' ').is_some_and(|(record, session)| {
        killed.contains(record) && getsid(Some(pid)).is_ok_and(|now| now.to_string() == session)
    })
}

/// A Mac shows the settings of a program that Apple did not make, so the case starts this test program again.
#[test]
fn a_process_of_a_killed_run_is_ended_and_one_of_another_run_is_not() -> std::io::Result<()> {
    const WAITS: &str = "HARD_ENG_TEST_WAITS";
    if std::env::var_os(WAITS).is_some() {
        std::thread::sleep(Duration::from_secs(60));
        return Ok(());
    }
    let session = getsid(None)?;
    // A program that the desktop of a Mac started can be in session 1.
    let another_session = session.as_raw() + 1;
    let id = crate::work::unique();
    let mut started = Vec::new();
    for mark in [
        format!("killed-{id} {session}"),
        format!("live-{id} {session}"),
        format!("killed-{id} {another_session}"),
    ] {
        let child = Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "clean_run::a_process_of_a_killed_run_is_ended_and_one_of_another_run_is_not",
            ])
            .env(WAITS, "1")
            .env(MARK, mark)
            .stdout(std::process::Stdio::null())
            .spawn()?;
        started.push(child);
    }
    end(&BTreeSet::from([format!("killed-{id}")]));
    std::thread::sleep(Duration::from_millis(200));
    let mut is_gone = Vec::new();
    for child in &mut started {
        is_gone.push(child.try_wait()?.is_some());
        child.kill()?;
        child.wait()?;
    }
    assert_eq!(is_gone, [true, false, false]);
    Ok(())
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
