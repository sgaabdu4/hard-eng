mod gather;
mod idle;
#[cfg(test)]
mod limit_tests;
mod linux;
mod processes;
mod share;
mod signals;
mod within;
pub(crate) use idle::idle;
pub(crate) use processes::started_with;
pub(crate) use signals::{Beside, Bound, Hashing, Hold, Shared, Tool as Program, is_stopping};
pub(crate) use within::{fed, hurried, output, stopped_by_limit};
#[cfg(all(test, target_os = "linux"))]
mod leftover_tests;
#[cfg(all(test, target_os = "linux"))]
mod tests;

use crate::limits::{self, Meter};
use crate::work::{CheckError, io, stat, unique};
use crate::{jobs, store, tools};
use linux::Process;
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self as sys, ErrorKind};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

static HAS_WAITED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static IS_BOOKED: Cell<bool> = const { Cell::new(false) };
}

/// Whether a job of this process had to wait for memory that other runs hold.
pub(crate) fn has_waited() -> bool {
    HAS_WAITED.load(Ordering::Relaxed)
}

/// A job whose tool is one process takes no more memory on a machine with more processors.
const ONE_PROCESS: [&str; 5] = [
    jobs::COVERED,
    jobs::ANALYZE,
    jobs::DART_FORMAT,
    jobs::DART_DEAD_CODE,
    jobs::DART_LINT,
];

#[derive(Clone, Copy)]
struct Facts {
    hard: u64,
    cpus: u64,
}

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
struct Cost {
    shared: u64,
    worker: u64,
}

impl Cost {
    fn peak(self, n: u64) -> u64 {
        self.shared.saturating_add(n.saturating_mul(self.worker))
    }
    fn reserve(self, n: u64) -> u64 {
        reservation(self.peak(n))
    }
}

fn reservation(peak: u64) -> u64 {
    peak.saturating_add(peak / 4)
        .saturating_add(256 * 1024)
        .max(512 * 1024)
}

#[derive(Default, Serialize, Deserialize)]
struct Record {
    #[serde(flatten)]
    cost: Cost,
    #[serde(default)]
    measured_at: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Start(u64),
    Wait,
    Alone,
    Refuse,
}

fn decide(facts: Facts, cost: Cost, used: u64) -> Decision {
    if cost.peak(1) > facts.hard {
        return Decision::Refuse;
    }
    let room = (facts.hard * 7 / 10).saturating_sub(used);
    if cost.reserve(1) > room {
        return if used == 0 {
            Decision::Alone
        } else {
            Decision::Wait
        };
    }
    let mut n = facts.cpus;
    while cost.reserve(n) > room {
        n -= 1;
    }
    Decision::Start(n)
}

/// What a first test run books, because nothing is measured yet. Its workers share the files, so four hold far less than four times one: a set of 438 Bun test files took 1.9 GiB with one worker, 3.3 GiB with four and 5.1 GiB with eight. The compiler of Flutter runs once beside all workers: whole test sets of ten apps took 1.5 to 2.8 GiB with one worker and 3.8 GiB with four, and up to 4.5 GiB when all files shared one process.
const FIRST_TEST: Cost = Cost {
    shared: 3 * 1024 * 1024 / 2,
    worker: 1024 * 1024,
};

/// The most that one worker of the measured test suites held was 3.05 GiB. A first run starts no more workers than the memory holds of that size, so a wrong guess does not end in a kill.
const LARGEST_TEST_WORKER: u64 = 13 * 1024 * 1024 / 4;

/// What a first test run leaves free, so that four small jobs can start beside its guess.
const ROOM_BESIDE: u64 = 2 * 1024 * 1024;

/// What of the machine the guess of a first test run may take.
type Room = fn(Facts) -> Facts;

/// A machine that is new for each run, as those of GitHub are, is free as a whole. Any other one is measured.
fn room(ci: Option<&std::ffi::OsStr>) -> Room {
    if is_new_machine(ci) {
        |facts| facts
    } else {
        linux::free
    }
}

fn is_new_machine(ci: Option<&std::ffi::OsStr>) -> bool {
    ci.is_some_and(|ci| !ci.is_empty() && ci != "false" && ci != "0")
}

/// The cost and the most workers of a job that has no complete run yet.
fn first_run(facts: Facts, guesses: bool, used: u64) -> (Cost, u64) {
    let facts = Facts {
        cpus: facts.cpus.min(facts.hard / LARGEST_TEST_WORKER).max(1),
        ..facts
    };
    if guesses
        && let Decision::Start(workers @ 2..) =
            decide(facts, FIRST_TEST, used.saturating_add(ROOM_BESIDE))
    {
        return (FIRST_TEST, workers);
    }
    (Cost::default(), 1)
}

/// What a machine needs so that a second start of Flutter tests can run beside the first one.
const TWO_STARTS: Facts = Facts {
    hard: 11 * 1024 * 1024,
    cpus: 4,
};

pub(crate) fn has_room_for_two() -> bool {
    linux::machine()
        .is_ok_and(|facts| facts.hard >= TWO_STARTS.hard && facts.cpus >= TWO_STARTS.cpus)
}

#[derive(Serialize, Deserialize)]
struct Lease {
    owner: Process,
    project: String,
    job: String,
    cost: Cost,
    workers: u64,
    booked: u64,
    groups: Vec<u32>,
    #[serde(default)]
    starts: BTreeMap<u32, u64>,
    finished: bool,
    /// The project folder of the run, so that `tidy` keeps its worktree.
    #[serde(default)]
    folder: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
struct Table {
    costs: BTreeMap<String, Record>,
    leases: BTreeMap<String, Lease>,
}

impl Table {
    fn occupied(&mut self, dir: &Path) -> sys::Result<(u64, Vec<String>)> {
        // Per process: its first project, what its running jobs booked and what its ended jobs hold.
        let mut owners = BTreeMap::new();
        let mut stale = Vec::new();
        for (token, lease) in &self.leases {
            let owned = !lease.finished && lease.owner.alive()?;
            if !owned
                && !linux::group_alive(&lease.groups, &lease.starts)?
                && !inherited(dir, token)?
            {
                stale.push(token.clone());
            } else {
                let (_, running, ended) = owners
                    .entry((lease.owner.pid, lease.owner.start))
                    .or_insert((lease.project.as_str(), None, 0_u64));
                if owned {
                    *running = Some(lease.booked.saturating_add(running.unwrap_or(0)));
                } else {
                    *ended = ended.saturating_add(lease.booked);
                }
            }
        }
        let mut used = 0_u64;
        let mut holders = Vec::new();
        for ((pid, _), (project, running, ended)) in owners {
            let running = running.map_or(0, |booked| {
                let live = linux::tree(pid);
                if live > booked {
                    reservation(live)
                } else {
                    booked
                }
            });
            let held = running.saturating_add(ended);
            used = used.saturating_add(held);
            holders.push(format!("{project} PID {pid} ({held} KiB)"));
        }
        for token in stale {
            self.leases.remove(&token);
        }
        Ok((used, holders))
    }
}

struct Scheduler {
    dir: PathBuf,
    facts: fn() -> sys::Result<Facts>,
}

impl Scheduler {
    fn update<T>(&self, change: impl FnOnce(&mut Table) -> sys::Result<T>) -> sys::Result<T> {
        fs::create_dir_all(&self.dir)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join(store::LOCK))?;
        lock.lock()?;
        let table = self.dir.join(store::TABLE);
        let backup = self.dir.join(store::BACKUP);
        let read = |path: &Path| -> sys::Result<Option<Table>> {
            match fs::read(path) {
                Ok(data) => Ok(serde_json::from_slice(&data).ok()),
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e),
            }
        };
        let mut state = match read(&table)? {
            Some(state) => state,
            None => {
                let previous = read(&backup)?;
                if table.try_exists()? || backup.try_exists()? {
                    eprintln!("memory booking: repaired the damaged table");
                }
                previous.unwrap_or_default()
            }
        };
        let result = change(&mut state)?;
        let data = serde_json::to_vec(&state)?;
        // A waiting job polls ten times a second, so an equal table is not written again.
        let is_new = fs::read(&table).ok().as_ref() != Some(&data);
        let no_backup = !backup.try_exists()?;
        for (path, write) in [(table, is_new), (backup, is_new || no_backup)] {
            if !write {
                continue;
            }
            let temp = self.dir.join(store::WRITING);
            fs::write(&temp, &data)?;
            fs::rename(temp, path)?;
        }
        Ok(result)
    }

    fn acquire(
        &self,
        project: &str,
        job: &str,
        guess: Option<Room>,
        folder: &Path,
    ) -> Result<Booking<'_>, CheckError> {
        let owner = Process::current().map_err(io)?;
        let id = format!("{}-{}", owner.pid, unique());
        let key = format!("{project}/{job}");
        let mut waiting = false;
        loop {
            signals::Shared::go_on().map_err(io)?;
            let grant = self
                .update(|table| {
                    let mut facts = (self.facts)()?;
                    let (used, holders) = table.occupied(&self.dir)?;
                    let mut every = facts.cpus;
                    let history = table.costs.get(&key);
                    let (cost, most) = match history {
                        Some(record) => (record.cost, facts.cpus),
                        None => {
                            let free = guess.map_or(facts, |room| room(facts));
                            every = free.cpus;
                            first_run(free, guess.is_some(), used)
                        }
                    };
                    facts.cpus = most;
                    if ONE_PROCESS.contains(&job) {
                        facts.cpus = 1;
                    }
                    let decision = decide(facts, cost, used);
                    let workers = match decision {
                        Decision::Start(n) => n,
                        _ => 1,
                    };
                    let booked = cost.reserve(workers).min(facts.hard);
                    let numbers = format!(
                        "{job} project {project}, {workers} worker(s), shared {}, per worker {}, \
                     peak {}, booked {booked}, used {used}, budget {}, hard {} KiB",
                        cost.shared,
                        cost.worker,
                        cost.peak(workers),
                        facts.hard * 7 / 10,
                        facts.hard
                    );
                    match decision {
                        Decision::Wait => {
                            if !waiting {
                                eprintln!(
                                    "memory booking: {job} waits for memory, held by {}",
                                    holders.join(", ")
                                );
                                stat(&format!("memory booking: waits, {numbers}"));
                            }
                            return Ok(None);
                        }
                        Decision::Refuse => {
                            return Err(sys::Error::other(format!(
                                "memory booking: refused, {numbers}"
                            )));
                        }
                        Decision::Alone => stat(&format!("memory booking: runs alone, {numbers}")),
                        Decision::Start(_) => stat(&format!("memory booking: starts, {numbers}")),
                    }
                    table.leases.insert(
                        id.clone(),
                        Lease {
                            owner,
                            project: project.into(),
                            job: job.into(),
                            cost,
                            workers,
                            booked,
                            groups: Vec::new(),
                            starts: BTreeMap::new(),
                            finished: false,
                            folder: folder.to_str().map(PathBuf::from).unwrap_or_default(),
                        },
                    );
                    // A guess that holds is free to be too careful, so its booking is tried with a worker for each processor.
                    let is_guess = history.is_none() && workers > 1;
                    let most = if is_guess { every } else { workers };
                    Ok(Some((workers, booked, most)))
                })
                .map_err(io)?;
            if let Some((workers, booked, most)) = grant {
                return Ok(Booking {
                    scheduler: Some(self),
                    id,
                    key,
                    workers,
                    most: AtomicU64::new(most),
                    running: Arc::new(AtomicU64::new(workers)),
                    booked,
                    whole: true,
                    meter: Meter::new(job, limits::limits()),
                    tools: Arc::default(),
                    peak: Arc::default(),
                });
            }
            waiting = true;
            HAS_WAITED.store(true, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

pub struct Booking<'a> {
    scheduler: Option<&'a Scheduler>,
    id: String,
    key: String,
    pub workers: u64,
    /// The workers that a start of tests may try, because it can be repeated.
    most: AtomicU64,
    /// The workers that share the measured memory.
    running: Arc<AtomicU64>,
    booked: u64,
    whole: bool,
    meter: Meter,
    /// The programs that run under this booking now. Another booking of this process has its own.
    tools: Arc<Mutex<BTreeSet<u32>>>,
    /// The most memory of all tools at once in KiB, or 0 where nothing measures it.
    peak: Arc<AtomicU64>,
}

/// The wait after a reading of the memory that took `spent`, so that the readings take a fiftieth of one processor at most.
fn pause_after(spent: Duration) -> Duration {
    (spent * 50).clamp(Duration::from_millis(2), Duration::from_millis(100))
}

/// One line when signal 9 ended a tool, which Linux sends when memory runs out.
fn killed(job: &str, workers: u64, peak: u64, ended: &Output) -> Option<String> {
    if ended.status.signal() != Some(9) {
        return None;
    }
    let used = if peak == 0 {
        String::new()
    } else {
        format!(" and used at most {} MiB", peak >> 10)
    };
    let mut line = format!(
        "{job}: signal 9 ended a tool, and hard-eng did not send it. It ran with {workers} worker(s){used}. Linux does this when memory runs out. Next step: free memory on this machine, then run the command again"
    );
    let said = [ended.stdout.as_slice(), ended.stderr.as_slice()].concat();
    let said = crate::git::escaped(&said);
    let failed: Vec<&str> = said
        .lines()
        .filter_map(|line| line.strip_prefix("(fail) "))
        .take(10)
        .collect();
    if !failed.is_empty() {
        line.push_str(&format!(
            ". These tests failed before that: {}",
            failed.join("; ")
        ));
    }
    Some(line)
}

fn running(tools: &Mutex<BTreeSet<u32>>) -> std::sync::MutexGuard<'_, BTreeSet<u32>> {
    tools.lock().unwrap_or_else(PoisonError::into_inner)
}

fn inherited(dir: &Path, id: &str) -> sys::Result<bool> {
    let path = store::child_guard(dir, id);
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    match file.try_lock() {
        Ok(()) => {
            fs::remove_file(path)?;
            Ok(false)
        }
        Err(fs::TryLockError::WouldBlock) => Ok(true),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}

impl Booking<'_> {
    fn unbooked(job: &str, workers: u64) -> Self {
        Self {
            scheduler: None,
            id: String::new(),
            key: String::new(),
            workers,
            most: AtomicU64::new(workers),
            running: Arc::new(AtomicU64::new(workers)),
            booked: 0,
            whole: false,
            meter: Meter::new(job, limits::limits()),
            tools: Arc::default(),
            peak: Arc::default(),
        }
    }

    /// The limits count from here again, for a job that starts its tool for one package after the other.
    pub(crate) fn begin_part(&self, part: &str) {
        self.meter.begin_part(part);
    }

    pub fn partial(&mut self) {
        self.whole = false;
    }

    fn correct(scheduler: &Scheduler, id: &str, live: u64, held: &mut u64) -> sys::Result<()> {
        if live <= *held {
            return Ok(());
        }
        let raised = reservation(live);
        scheduler.update(|table| {
            let lease = table
                .leases
                .get_mut(id)
                .ok_or_else(|| sys::Error::other("lost memory booking"))?;
            lease.booked = lease.booked.max(raised);
            stat(&format!(
                "memory booking: overrun, {} used {live} KiB, raised {} to {} KiB",
                lease.job, *held, lease.booked
            ));
            *held = lease.booked;
            Ok(())
        })
    }

    pub fn output(&self, cmd: Command) -> sys::Result<Output> {
        let ended = self.started_by(cmd, None)?;
        let peak = self.peak.load(Ordering::Relaxed);
        if let Some(line) = killed(&self.meter.job, self.workers, peak, &ended) {
            eprintln!("{line}");
        }
        Ok(ended)
    }

    /// Runs tests with as many workers as the first guess may allow. Those that need more than the booked memory are stopped before the machine kills them, and start again with the workers that the guess is sure of.
    pub(crate) fn output_of_tests(
        &self,
        command: impl Fn(u64) -> Result<Command, CheckError>,
    ) -> Result<sys::Result<Output>, CheckError> {
        let most = self.most.load(Ordering::Relaxed);
        if most > self.workers {
            self.running.store(most, Ordering::Relaxed);
            let bound = Bound {
                deadline: None,
                memory: self.booked,
                peak: Arc::default(),
            };
            // Signal 9 is the machine itself, which had less memory than was booked.
            match self.output_within(command(most)?, bound).transpose() {
                Some(Ok(ended)) if ended.status.signal() == Some(9) => {}
                Some(ended) => return Ok(ended),
                None => {}
            }
            stat(&format!(
                "memory booking: {most} workers of {} need more than {} KiB, so they start again with {}",
                self.meter.job, self.booked, self.workers
            ));
            self.most.store(self.workers, Ordering::Relaxed);
            self.running.store(self.workers, Ordering::Relaxed);
        }
        Ok(self.output(command(self.workers)?))
    }

    /// `None`: the tool passed the bound and is stopped.
    pub(crate) fn output_within(&self, cmd: Command, bound: Bound) -> sys::Result<Option<Output>> {
        let stopped = |error: &sys::Error| {
            error
                .get_ref()
                .is_some_and(|inner| inner.is::<signals::OutOfBounds>())
        };
        match self.started_by(cmd, Some(bound)) {
            Err(error) if stopped(&error) => Ok(None),
            other => other.map(Some),
        }
    }

    fn started_by(&self, mut cmd: Command, bound: Option<Bound>) -> sys::Result<Output> {
        let timed = |mut tool: signals::Tool| {
            if let Some(bound) = bound {
                tool.keep_within(bound);
            }
            tool.wait_within(&self.meter)
        };
        let Some(scheduler) = self.scheduler else {
            cmd.process_group(0)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            self.meter.start();
            return timed(signals::Tool::spawn(cmd)?);
        };
        let child = scheduler.update(|table| {
            let lease = table
                .leases
                .get_mut(&self.id)
                .ok_or_else(|| sys::Error::other("lost memory booking"))?;
            let path = store::child_guard(&scheduler.dir, &self.id);
            let guard = File::options()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)?;
            guard.lock_shared()?;
            cmd.process_group(0)
                .stdin(Stdio::from(guard))
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            let child = signals::Tool::spawn(cmd)?;
            lease.groups.push(child.id());
            lease
                .starts
                .insert(child.id(), linux::leader_start(child.id())?);
            Ok(child)
        })?;
        self.counted(child.id(), || {
            self.meter.start();
            timed(child)
        })
    }

    /// Counts the memory of this program while `wait` runs.
    pub(crate) fn counted<T>(&self, id: u32, wait: impl FnOnce() -> T) -> T {
        running(&self.tools).insert(id);
        let done = wait();
        running(&self.tools).remove(&id);
        done
    }

    fn finish(&self, peak: Cost) -> sys::Result<()> {
        let Some(scheduler) = self.scheduler else {
            return Ok(());
        };
        scheduler.update(|state| {
            if self.whole || state.costs.contains_key(&self.key) {
                let history = state.costs.entry(self.key.clone()).or_default();
                history.cost.shared = history.cost.shared.max(peak.shared);
                if history.measured_at == 0 || peak.worker > history.cost.worker {
                    history.cost.worker = peak.worker;
                    history.measured_at = self.running.load(Ordering::Relaxed);
                }
            }
            if let Some(lease) = state.leases.get_mut(&self.id) {
                if linux::group_alive(&lease.groups, &lease.starts)?
                    || inherited(&scheduler.dir, &self.id)?
                {
                    lease.finished = true;
                } else {
                    state.leases.remove(&self.id);
                }
            }
            Ok(())
        })
    }

    fn measure<T>(
        mut self,
        run: impl FnOnce(&mut Self) -> Result<T, CheckError>,
    ) -> Result<T, CheckError> {
        let (done, stop) = std::sync::mpsc::channel::<()>();
        let workers = Arc::clone(&self.running);
        let Some(scheduler) = self.scheduler else {
            return run(&mut self);
        };
        let id = self.id.clone();
        let booked = self.booked;
        let started = Arc::clone(&self.tools);
        let most = Arc::clone(&self.peak);
        let (result, measurement) = std::thread::scope(|scope| {
            let monitor = scope.spawn(move || -> sys::Result<Cost> {
                let mut held = booked;
                let mut peak = Cost::default();
                loop {
                    let began = Instant::now();
                    let (shared, tools) = linux::sample(&running(&started));
                    Self::correct(scheduler, &id, shared.saturating_add(tools), &mut held)?;
                    most.fetch_max(tools, Ordering::Relaxed);
                    peak.shared = peak.shared.max(shared);
                    peak.worker = peak
                        .worker
                        .max(tools.div_ceil(workers.load(Ordering::Relaxed)));
                    if !matches!(
                        stop.recv_timeout(pause_after(began.elapsed())),
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                    ) {
                        return Ok(peak);
                    }
                }
            });
            let result = run(&mut self);
            drop(done);
            (result, monitor.join())
        });
        let measured = measurement
            .map_err(|_| sys::Error::other("memory measurement failed"))
            .and_then(|p| p);
        self.whole &= result.is_ok() && measured.is_ok();
        self.finish(measured.as_ref().copied().unwrap_or_default())
            .map_err(io)?;
        measured.map_err(io)?;
        result
    }
}

/// Stops each program that this process has started, again and again until the work ends. Gives the work a short time to clean up.
pub(crate) fn stop_tools(is_done: impl Fn() -> bool) {
    const CLEANUP: Duration = Duration::from_secs(1);
    let started = std::time::Instant::now();
    loop {
        processes::stop_own();
        signals::kill_groups();
        if is_done() || started.elapsed() > CLEANUP {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Whether a job waits until its usual memory is free. On a Mac it always starts at once: the owner's rule there is no queue, no wait and no load limit. To change that, a Mac also needs the memory reader that `linux` holds for Linux.
const WAITS_FOR_MEMORY: bool = cfg!(target_os = "linux");

fn unbooked_workers(job: &str, dir: &Path) -> u64 {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    if !WAITS_FOR_MEMORY {
        share::workers(dir, cpus)
    } else if matches!(job, jobs::TEST | jobs::DART_TEST) {
        1
    } else {
        cpus
    }
}

pub fn run<T>(
    root: &Path,
    job: &str,
    units: impl IntoIterator<Item = impl AsRef<str>>,
    start: impl FnOnce(&mut Booking<'_>) -> Result<T, CheckError>,
) -> Result<T, CheckError> {
    run_with(root, job, units, None, start)
}

/// As `run`, for the tests of `verify`, which run in as many workers as the booking gives.
pub(crate) fn run_tests<T>(
    root: &Path,
    job: &str,
    units: impl IntoIterator<Item = impl AsRef<str>>,
    start: impl FnOnce(&mut Booking<'_>) -> Result<T, CheckError>,
) -> Result<T, CheckError> {
    let guess = room(std::env::var_os("CI").as_deref());
    run_with(root, job, units, Some(guess), start)
}

fn run_with<T>(
    root: &Path,
    job: &str,
    units: impl IntoIterator<Item = impl AsRef<str>>,
    guess: Option<Room>,
    start: impl FnOnce(&mut Booking<'_>) -> Result<T, CheckError>,
) -> Result<T, CheckError> {
    debug_assert!(
        !IS_BOOKED.get(),
        "{job} books inside of another booking of its own thread, and can wait for it for ever"
    );
    let start = |lease: &mut Booking<'_>| {
        IS_BOOKED.set(true);
        let done = start(lease);
        IS_BOOKED.set(false);
        done
    };
    let dir = store::bookings(&tools::data_dir_from_env().map_err(|e| CheckError(e.to_string()))?);
    if !(WAITS_FOR_MEMORY && linux::available()) {
        static MESSAGE: std::sync::Once = std::sync::Once::new();
        MESSAGE.call_once(|| stat("memory booking is off on this platform"));
        return Booking::unbooked(job, unbooked_workers(job, &dir)).measure(start);
    }
    let scheduler = Scheduler {
        dir,
        facts: linux::machine,
    };
    let project = tools::sha256_hex(crate::git::common_dir(root)?.as_os_str().as_encoded_bytes());
    let prefix = root
        .strip_prefix(crate::git::repository(root)?)
        .map_err(|_| CheckError("project is outside the repository".into()))?;
    let mut identity = prefix.as_os_str().as_encoded_bytes().to_vec();
    for unit in units {
        identity.push(0);
        identity.extend_from_slice(unit.as_ref().as_bytes());
    }
    let project = format!("{project}/{}", tools::sha256_hex(&identity));
    let folder = root.canonicalize().map_err(io)?;
    scheduler
        .acquire(&project, job, guess, &folder)?
        .measure(start)
}

/// The job of a live booking of a run in `folder` or below it. It only reads.
pub(crate) fn holder(data: &Path, folder: &Path) -> sys::Result<Option<String>> {
    let dir = store::bookings(data);
    let read = |name: &str| match fs::read(dir.join(name)) {
        Ok(bytes) => Ok(Some(serde_json::from_slice::<Table>(&bytes))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    };
    let table = match read(store::TABLE)? {
        None => return Ok(None),
        Some(Ok(table)) => table,
        Some(Err(damaged)) => match read(store::BACKUP)? {
            Some(Ok(table)) => table,
            _ => return Err(damaged.into()),
        },
    };
    for (token, lease) in &table.leases {
        if lease.folder.starts_with(folder)
            && (!lease.finished && lease.owner.alive()?
                || linux::group_alive(&lease.groups, &lease.starts)?
                || idle::is_held(&store::child_guard(&dir, token))?)
        {
            return Ok(Some(lease.job.clone()));
        }
    }
    Ok(None)
}
