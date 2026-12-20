mod linux;
#[cfg(test)]
mod tests;

use crate::work::{CheckError, io, unique};
use crate::{jobs, tools};
use linux::Process;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self as sys, ErrorKind};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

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
        let peak = self.peak(n);
        peak.saturating_add(peak / 4)
            .saturating_add(256 * 1024)
            .max(512 * 1024)
    }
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

#[derive(Serialize, Deserialize)]
struct Lease {
    owner: Process,
    project: String,
    job: String,
    cost: Cost,
    workers: u64,
    booked: u64,
    groups: Vec<u32>,
    finished: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Table {
    costs: BTreeMap<String, Cost>,
    leases: BTreeMap<String, Lease>,
}

impl Table {
    fn occupied(&mut self, dir: &Path) -> sys::Result<(u64, Vec<String>)> {
        let mut used = 0_u64;
        let mut holders = Vec::new();
        let mut stale = Vec::new();
        for (token, lease) in &self.leases {
            let owned = !lease.finished && lease.owner.alive()?;
            if !owned && !linux::group_alive(&lease.groups)? && !inherited(dir, token)? {
                stale.push(token.clone());
            } else {
                let live = if owned {
                    linux::tree(lease.owner.pid)
                } else {
                    0
                };
                let held = lease.booked.max(live);
                used = used.saturating_add(held);
                holders.push(format!(
                    "{} PID {} ({} KiB)",
                    lease.project, lease.owner.pid, held
                ));
            }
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
            .open(self.dir.join("lock"))?;
        lock.lock()?;
        let table = self.dir.join("table.json");
        let backup = self.dir.join("backup.json");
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
        for path in [table, backup] {
            let temp = self.dir.join("writing");
            fs::write(&temp, &data)?;
            fs::rename(temp, path)?;
        }
        Ok(result)
    }

    fn acquire(&self, project: &str, job: &str) -> Result<Booking<'_>, CheckError> {
        let owner = Process::current().map_err(io)?;
        let id = format!("{}-{}", owner.pid, unique());
        let key = format!("{project}/{job}");
        let mut waiting = false;
        loop {
            let grant = self
                .update(|table| {
                    let mut facts = (self.facts)()?;
                    let (used, holders) = table.occupied(&self.dir)?;
                    let history = table.costs.get(&key);
                    let cost = history.copied().unwrap_or_default();
                    if history.is_none() || job == jobs::COVERED {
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
                                    "memory booking: waits, {numbers}, held by {}",
                                    holders.join(", ")
                                );
                            }
                            return Ok(None);
                        }
                        Decision::Refuse => {
                            return Err(sys::Error::other(format!(
                                "memory booking: refused, {numbers}"
                            )));
                        }
                        Decision::Alone => eprintln!("memory booking: runs alone, {numbers}"),
                        Decision::Start(_) => eprintln!("memory booking: starts, {numbers}"),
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
                            finished: false,
                        },
                    );
                    Ok(Some(workers))
                })
                .map_err(io)?;
            if let Some(workers) = grant {
                return Ok(Booking {
                    scheduler: self,
                    id,
                    key,
                    workers,
                });
            }
            waiting = true;
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

pub struct Booking<'a> {
    scheduler: &'a Scheduler,
    id: String,
    key: String,
    pub workers: u64,
}

fn inherited(dir: &Path, id: &str) -> sys::Result<bool> {
    let path = dir.join(tools::sha256_hex(id.as_bytes()));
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
    pub fn output(&self, cmd: &mut Command) -> sys::Result<Output> {
        let child = self.scheduler.update(|table| {
            let lease = table
                .leases
                .get_mut(&self.id)
                .ok_or_else(|| sys::Error::other("lost memory booking"))?;
            let path = self
                .scheduler
                .dir
                .join(tools::sha256_hex(self.id.as_bytes()));
            let guard = File::options()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)?;
            guard.lock_shared()?;
            let child = cmd
                .process_group(0)
                .stdin(Stdio::from(guard))
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?;
            lease.groups.push(child.id());
            Ok(child)
        })?;
        child.wait_with_output()
    }

    fn finish(&self, peak: Cost) -> sys::Result<()> {
        self.scheduler.update(|state| {
            let history = state.costs.entry(self.key.clone()).or_default();
            history.shared = history.shared.max(peak.shared);
            history.worker = history.worker.max(peak.worker);
            if let Some(lease) = state.leases.get_mut(&self.id) {
                if linux::group_alive(&lease.groups)? || inherited(&self.scheduler.dir, &self.id)? {
                    lease.finished = true;
                } else {
                    state.leases.remove(&self.id);
                }
            }
            Ok(())
        })
    }

    fn measure<T>(
        &self,
        run: impl FnOnce(&Self) -> Result<T, CheckError>,
    ) -> Result<T, CheckError> {
        let (done, stop) = std::sync::mpsc::channel::<()>();
        let workers = self.workers;
        let monitor = std::thread::spawn(move || {
            let mut peak = Cost::default();
            loop {
                let (shared, tools) = linux::sample();
                peak.shared = peak.shared.max(shared);
                peak.worker = peak.worker.max(tools.div_ceil(workers));
                if !matches!(
                    stop.recv_timeout(Duration::from_millis(2)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                ) {
                    return peak;
                }
            }
        });
        let result = run(self);
        drop(done);
        let peak = monitor
            .join()
            .map_err(|_| CheckError("memory measurement failed".into()))?;
        self.finish(peak).map_err(io)?;
        result
    }
}

pub fn run<T>(
    root: &Path,
    job: &str,
    start: impl FnOnce(&Booking<'_>) -> Result<T, CheckError>,
) -> Result<T, CheckError> {
    let dir = tools::data_dir_from_env()
        .map_err(|e| CheckError(e.to_string()))?
        .join("bookings");
    let scheduler = Scheduler {
        dir,
        facts: linux::machine,
    };
    let project = tools::sha256_hex(crate::git::common_dir(root)?.as_os_str().as_encoded_bytes());
    scheduler.acquire(&project, job)?.measure(start)
}
