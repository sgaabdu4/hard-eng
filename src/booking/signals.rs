use super::gather::{self, First};
use super::linux;
use super::processes::{self, Watch};
use crate::limits::{Meter, Reached};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use process_wrap::std::{ChildWrapper, CommandWrap};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

struct Active {
    /// The group of each running tool, and after a signal the end of its grace time.
    groups: BTreeMap<i32, Option<Instant>>,
    hashes: usize,
    pending: Option<i32>,
}

static ACTIVE: Mutex<Active> = Mutex::new(Active {
    groups: BTreeMap::new(),
    hashes: 0,
    pending: None,
});

/// How many stop signals came.
static STOPS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// What `STOPS` was when this thread began to share the work with another one.
    static SHARED_SINCE: Cell<Option<u64>> = const { Cell::new(None) };
}

/// While this lives, its thread starts no tool after a stop signal. A signal reaches only the tools that run, so
/// a thread that is between two tools would not hear of it when another thread has one.
pub(crate) struct Shared(());

impl Shared {
    pub(crate) fn since(stops: u64) -> Self {
        SHARED_SINCE.set(Some(stops));
        Self(())
    }

    pub(crate) fn stops() -> u64 {
        STOPS.load(Ordering::SeqCst)
    }

    pub(super) fn go_on() -> io::Result<()> {
        match SHARED_SINCE.get() {
            Some(stops) if stops != Self::stops() => Err(interrupted()),
            _ => Ok(()),
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        SHARED_SINCE.set(None);
    }
}

fn active() -> std::sync::MutexGuard<'static, Active> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(target_os = "linux")]
fn ignored(status: &str, number: i32) -> bool {
    (1..=64).contains(&number)
        && status
            .lines()
            .find_map(|line| line.strip_prefix("SigIgn:"))
            .map(str::trim)
            .filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u64::from_str_radix(hex, 16).ok())
            .is_some_and(|mask| mask & (1 << (number - 1)) != 0)
}

#[cfg(target_os = "linux")]
#[test]
fn ignored_signals_follow_the_first_sigign_mask() {
    for (status, expected) in [
        ("SigIgn:\t0000000000000000", [false, false, false]),
        ("SigIgn:\t0000000000000001", [true, false, false]),
        ("SigIgn:\t0000000000000002", [false, true, false]),
        (
            "Name:\ttest\nSigIgn:\t8000000000004000\nSigCgt:\t0",
            [false, false, true],
        ),
        ("", [false; 3]),
        ("SigCgt:\t4003", [false; 3]),
        ("SigIgn:\t", [false; 3]),
        ("SigIgn:\tbad-mask", [false; 3]),
        ("SigIgn:\t+1", [false; 3]),
        ("SigIgn:\t1\nSigIgn:\t2", [true, false, false]),
    ] {
        assert_eq!(
            [SIGHUP, SIGINT, SIGTERM].map(|n| ignored(status, n)),
            expected,
            "{status:?}"
        );
    }
    assert!(ignored("SigIgn:\t8000000000000000", 64));
}

static FORWARDING: LazyLock<io::Result<()>> = LazyLock::new(|| {
    let watched = [SIGINT, SIGTERM, SIGHUP];
    #[cfg(target_os = "linux")]
    let watched = {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        watched
            .into_iter()
            .filter(|&number| !ignored(&status, number))
            .collect::<Vec<_>>()
    };
    let mut signals = Signals::new(watched)?;
    std::thread::Builder::new().spawn(move || {
        for number in signals.forever() {
            let mut state = active();
            STOPS.fetch_add(1, Ordering::SeqCst);
            if state.hashes != 0 {
                state.pending = Some(number);
            } else if state.groups.is_empty() {
                end_by(number);
            }
            let mut first = false;
            for (&group, end) in &mut state.groups {
                first |= end.is_none();
                let (signal, grace) = if end.is_some() {
                    (Signal::SIGKILL, Duration::ZERO)
                } else {
                    let first = Signal::try_from(number).unwrap_or(Signal::SIGTERM);
                    (first, GRACE)
                };
                let _ = killpg(Pid::from_raw(group), signal);
                *end = Some(Instant::now() + grace);
            }
            if first {
                let _ = std::thread::Builder::new().spawn(end_overdue);
            }
        }
    })?;
    Ok(())
});

/// Ends the groups at the end of their grace time, also while the run waits for something else.
fn end_overdue() {
    std::thread::sleep(GRACE);
    for (&group, &end) in &active().groups {
        if end.is_some_and(|end| Instant::now() >= end) {
            processes::stop(group.unsigned_abs());
            let _ = killpg(Pid::from_raw(group), Signal::SIGKILL);
        }
    }
}

/// Ends the program as the signal does by itself.
fn end_by(number: i32) {
    crate::clean_run::ended();
    let _ = signal_hook::low_level::emulate_default_handler(number);
}

fn listen() -> io::Result<()> {
    FORWARDING
        .as_ref()
        .map_err(|e| io::Error::other(e.to_string()))
        .copied()
}

/// The groups of the tools that still run.
pub(crate) fn running_groups() -> Vec<i32> {
    active().groups.keys().copied().collect()
}

pub(super) fn kill_groups() {
    for (&group, end) in &mut active().groups {
        let _ = killpg(Pid::from_raw(group), Signal::SIGKILL);
        *end = Some(Instant::now());
    }
}

fn grace_end(group: i32) -> Option<Instant> {
    active().groups.get(&group).copied().flatten()
}

/// Whether a stop signal arrived that waits until the clean-up has ended.
pub(crate) fn is_stopping() -> bool {
    active().pending.is_some()
}

pub(crate) struct Hashing(());

impl Hashing {
    pub(crate) fn begin() -> io::Result<Self> {
        listen()?;
        active().hashes += 1;
        Ok(Self(()))
    }

    pub(crate) fn output(command: Command) -> io::Result<Output> {
        Self::output_in(command, &Mutex::default())
    }

    fn output_in(mut command: Command, turn: &Mutex<Turn>) -> io::Result<Output> {
        command
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let meter = super::within::meter(&command);
        let mut now = turn.lock().unwrap_or_else(|e| e.into_inner());
        if now.is_stopped {
            return Err(interrupted());
        }
        let tool = Tool::spawn(command)?;
        now.group = Some(tool.group);
        drop(now);
        tool.wait_within(&meter)
    }
}

/// Programs that run one after the other while this process does other work. A stop signal waits until they have ended.
pub(crate) struct Beside {
    thread: Option<JoinHandle<io::Result<Vec<Output>>>>,
    running: Arc<Mutex<Turn>>,
    _until_ended: Hashing,
}

/// The program whose turn it is. No other one starts after a stop.
#[derive(Default)]
struct Turn {
    group: Option<i32>,
    is_stopped: bool,
}

impl Beside {
    pub(crate) fn start(commands: Vec<Command>) -> io::Result<Self> {
        let _until_ended = Hashing::begin()?;
        let running = Arc::<Mutex<Turn>>::default();
        let turns = Arc::clone(&running);
        // On Linux a program ends with the thread that started it, so one thread starts and awaits them.
        let each = move || {
            commands
                .into_iter()
                .map(|command| Hashing::output_in(command, &turns))
                .collect()
        };
        Ok(Self {
            thread: Some(std::thread::Builder::new().spawn(each)?),
            running,
            _until_ended,
        })
    }

    pub(crate) fn wait(mut self) -> io::Result<Vec<Output>> {
        match self.thread.take().map(JoinHandle::join) {
            Some(Ok(outputs)) => outputs,
            _ => Err(io::Error::other("the wait for a program failed")),
        }
    }
}

/// Nobody reads the rest any more, so the program gets the signal and the time to clean up of a stopped run.
impl Drop for Beside {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        let mut turn = self.running.lock().unwrap_or_else(|e| e.into_inner());
        turn.is_stopped = true;
        if let Some(group) = turn.group {
            stop_group(group);
        }
        drop(turn);
        let _ = thread.join();
    }
}

fn stop_group(group: i32) {
    if let Some(end @ None) = active().groups.get_mut(&group) {
        let _ = killpg(Pid::from_raw(group), Signal::SIGTERM);
        *end = Some(Instant::now() + GRACE);
        let _ = std::thread::Builder::new().spawn(end_overdue);
    }
}

/// Keeps a signal back while files are half written. Its owner asks for the signal and gives the
/// files back. With no such question the signal ends the program when this is dropped.
pub(crate) struct Hold(Hashing);

impl Hold {
    pub(crate) fn begin() -> io::Result<Self> {
        Hashing::begin().map(Self)
    }

    /// If a signal came. After this the program can start others again, to give the files back.
    pub(crate) fn has_signal(&self) -> bool {
        active().pending.take().is_some()
    }

    /// Ends the hold and tells if a signal came. No signal can come between the two unseen.
    pub(crate) fn end(self) -> bool {
        let has_signal = active().pending.take().is_some();
        drop(self.0);
        has_signal
    }
}

impl Drop for Hashing {
    fn drop(&mut self) {
        let mut state = active();
        state.hashes -= 1;
        if state.hashes == 0
            && let Some(number) = state.pending.take()
        {
            end_by(number);
        }
    }
}

pub(crate) struct Tool {
    child: Box<dyn ChildWrapper>,
    has_ended: bool,
    group: i32,
    bound: Option<Bound>,
    /// The program, to name it when it leaves processes behind.
    name: String,
}

pub(crate) struct Bound {
    pub(crate) deadline: Option<Instant>,
    /// In KiB.
    pub(crate) memory: u64,
    pub(crate) peak: Arc<AtomicU64>,
}

impl Tool {
    pub(crate) fn spawn(command: Command) -> io::Result<Self> {
        listen()?;
        let mut state = active();
        if state.pending.is_some() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        Shared::go_on()?;
        let name = Path::new(command.get_program())
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let mut wrapped = CommandWrap::from(crate::clean_run::marked(command));
        #[cfg(target_os = "linux")]
        wrapped.wrap(process_wrap::std::PropagateThreadDeath::new(
            Signal::SIGKILL as i32,
        )?);
        let child = wrapped.spawn()?;
        let group = i32::try_from(child.id()).map_err(io::Error::other)?;
        state.groups.insert(group, None);
        Ok(Self {
            child,
            has_ended: false,
            group,
            bound: None,
            name,
        })
    }

    pub(crate) fn id(&self) -> u32 {
        self.group.unsigned_abs()
    }

    /// The exit of a program that runs beside the caller, or an error after an interrupt.
    pub(crate) fn poll(&mut self) -> io::Result<Option<ExitStatus>> {
        if grace_end(self.group).is_some() {
            return Err(interrupted());
        }
        self.child.try_wait()
    }

    pub(super) fn keep_within(&mut self, bound: Bound) {
        self.bound = Some(bound);
    }

    /// Memory can grow by gigabytes in a second, so a tool with a bound is looked at often where it is read.
    fn pause(&self) -> Duration {
        if self.bound.is_some() && cfg!(target_os = "linux") {
            LOOK / 20
        } else {
            LOOK
        }
    }

    fn check_bound(&self) -> io::Result<()> {
        let Some(bound) = &self.bound else {
            return Ok(());
        };
        let used = linux::tree(self.id());
        bound.peak.fetch_max(used, Ordering::Relaxed);
        if used > bound.memory || bound.deadline.is_some_and(|at| Instant::now() >= at) {
            processes::stop(self.id());
            return Err(io::Error::new(io::ErrorKind::TimedOut, OutOfBounds));
        }
        Ok(())
    }

    pub(super) fn wait_within(mut self, meter: &Meter) -> io::Result<Output> {
        let watch = Watch::default();
        let reached = |group| watch.reached(group, meter);
        let out = self.child.stdout().take().map(OwnedFd::from);
        let err = self.child.stderr().take().map(OwnedFd::from);
        let pipes = [out, err].map(|pipe| pipe.map(File::from));
        let next = Instant::now() + self.pause();
        let mut running = Running {
            tool: &mut self,
            reached: &reached,
            next,
        };
        let [stdout, stderr] = gather::output(pipes, &mut running)?;
        let status = self.status(&reached)?;
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    }

    /// The exit of a program with no pipes, under the limits.
    pub(crate) fn exit_within(mut self, meter: &Meter) -> io::Result<ExitStatus> {
        let watch = Watch::default();
        self.status(&|group| watch.reached(group, meter))
    }

    /// After a signal the tool stays in place, so that dropping it gives the group its grace time.
    fn status(&mut self, reached: &impl Fn(u32) -> Option<Reached>) -> io::Result<ExitStatus> {
        let mut pause = Duration::from_micros(200);
        let mut next = Instant::now() + self.pause();
        let status = loop {
            if let Some(status) = self.child.try_wait()? {
                break status;
            }
            if Instant::now() >= next {
                self.look(reached)?;
                next = Instant::now() + self.pause();
            }
            std::thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_millis(100));
        };
        if active()
            .groups
            .get(&self.group)
            .is_some_and(Option::is_some)
        {
            return Err(interrupted());
        }
        // The group stays known while its rest is ended, so a stop signal still reaches it.
        let left = end_left(self.group);
        active().groups.remove(&self.group);
        self.has_ended = true;
        if left {
            eprintln!(
                "hard-eng: {} ended and left processes of its own running; they were ended.",
                self.name
            );
        }
        Ok(status)
    }

    /// An error ends the wait, and dropping the tool then stops its whole group.
    fn look(&mut self, reached: &impl Fn(u32) -> Option<Reached>) -> io::Result<()> {
        if grace_end(self.group).is_some_and(|end| Instant::now() >= end) {
            processes::stop(self.id());
            return Err(interrupted());
        }
        self.check_bound()?;
        match reached(self.id()) {
            Some(reached) => {
                processes::stop(self.id());
                Err(io::Error::new(io::ErrorKind::TimedOut, reached))
            }
            None => Ok(()),
        }
    }
}

#[derive(Debug)]
pub(super) struct OutOfBounds;

impl std::fmt::Display for OutOfBounds {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("the tool was stopped at its time or memory limit")
    }
}

impl std::error::Error for OutOfBounds {}

const LOOK: Duration = Duration::from_secs(1);
/// The time that the rest of a group has to end by itself after its first process, such as a writer of a report.
const SETTLE: Duration = Duration::from_millis(250);
/// The time that the rest of a group has after each signal.
const GRACE_LEFT: Duration = Duration::from_secs(1);
/// The time that a group has to clean up after a signal.
const GRACE: Duration = Duration::from_secs(10);

fn interrupted() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "tool interrupted")
}

/// A tool while its output is read.
struct Running<'a, R> {
    tool: &'a mut Tool,
    reached: &'a R,
    next: Instant,
}

impl<R: Fn(u32) -> Option<Reached>> First for Running<'_, R> {
    /// After a signal the group has its grace time, so the output is read on as before.
    fn has_ended(&mut self) -> io::Result<bool> {
        if grace_end(self.tool.group).is_some() {
            return Ok(false);
        }
        Ok(self.tool.child.try_wait()?.is_some())
    }

    fn look(&mut self) -> io::Result<()> {
        if Instant::now() < self.next {
            return Ok(());
        }
        self.next = Instant::now() + self.tool.pause();
        self.tool.look(self.reached)
    }

    fn stop_rest(&mut self) {
        if grace_end(self.tool.group).is_none() {
            processes::stop(self.tool.id());
            let _ = killpg(Pid::from_raw(self.tool.group), Signal::SIGKILL);
        }
    }
}

/// After the time to end by itself, what the group still runs gets the signal to clean up, and then the one that it
/// cannot catch. One call to the system tells that nothing is left, which is the usual case. While a process of the
/// group lives, no new process can take the number of the group.
fn end_left(group: i32) -> bool {
    let id = Pid::from_raw(group);
    let lives = || killpg(id, None).is_ok();
    if !lives() {
        return false;
    }
    let mut signal = None;
    for (wait, next) in [
        (SETTLE, Some(Signal::SIGTERM)),
        (GRACE_LEFT, Some(Signal::SIGKILL)),
        (GRACE_LEFT, None),
    ] {
        if let Some(number) = signal {
            let _ = killpg(id, number);
        }
        let until = Instant::now() + wait;
        while lives() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        if !lives() {
            return signal.is_some();
        }
        signal = next;
    }
    true
}

/// Waits until no process of the group runs or its grace time is over.
fn clean_up(child: &mut dyn ChildWrapper, group: i32) {
    let id = group.unsigned_abs();
    while grace_end(group).is_some_and(|end| Instant::now() < end) {
        let _ = child.try_wait();
        if !linux::group_alive(&[id], &BTreeMap::new()).unwrap_or(true) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// After a signal, each way out of a run gives the group the rest of its grace time.
impl Drop for Tool {
    fn drop(&mut self) {
        if !self.has_ended {
            clean_up(self.child.as_mut(), self.group);
            // A program that still runs can have started one with a group of its own.
            if matches!(self.child.try_wait(), Ok(None)) {
                processes::stop(self.id());
            }
            active().groups.remove(&self.group);
            let _ = killpg(Pid::from_raw(self.group), Signal::SIGKILL);
            let _ = self.child.wait();
        }
    }
}
