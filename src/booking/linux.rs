use super::Facts;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

fn invalid() -> io::Error {
    io::Error::other("cannot read Linux memory or process information")
}

fn kib(text: &str, field: &str) -> io::Result<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix(field))
        .and_then(|value| value.split_whitespace().next()?.parse().ok())
        .ok_or_else(invalid)
}

pub(super) fn available() -> bool {
    Path::new("/proc/self/stat").exists() && Path::new("/proc/meminfo").exists()
}

pub(super) fn machine() -> io::Result<Facts> {
    let total = kib(&fs::read_to_string("/proc/meminfo")?, "MemTotal:")?;
    let membership = fs::read_to_string("/proc/self/cgroup")?;
    Ok(Facts {
        hard: hard_limit(total, &membership, Path::new("/sys/fs/cgroup"))?,
        cpus: std::thread::available_parallelism()?.get() as u64,
    })
}

/// Each memory limit of this process in KiB, with its folder and whether it is of cgroup v2.
fn limits(membership: &str, root: &Path) -> io::Result<Vec<(u64, PathBuf, bool)>> {
    let mut limits = Vec::new();
    for line in membership.lines() {
        let mut fields = line.splitn(3, ':');
        let (Some(_), Some(controllers), Some(group)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return Err(invalid());
        };
        let v2 = controllers.is_empty();
        let (base, name) = if v2 {
            (root.to_owned(), "memory.max")
        } else if controllers.split(',').any(|c| c == "memory") {
            (root.join("memory"), "memory.limit_in_bytes")
        } else {
            continue;
        };
        let group = Path::new(group).strip_prefix("/").map_err(|_| invalid())?;
        let dir = base.join(group);
        for parent in dir.ancestors().take_while(|p| p.starts_with(&base)) {
            match fs::read_to_string(parent.join(name)) {
                Ok(value) if value.trim() != "max" => {
                    let limit = value.trim().parse::<u64>().map_err(|_| invalid())? / 1024;
                    limits.push((limit, parent.to_owned(), v2));
                }
                Ok(_) => (),
                Err(e) if e.kind() == ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
    }
    Ok(limits)
}

pub(super) fn hard_limit(total: u64, membership: &str, root: &Path) -> io::Result<u64> {
    let limits = limits(membership, root)?;
    Ok(limits.iter().fold(total, |hard, limit| hard.min(limit.0)))
}

/// The memory and the processors that nothing else takes now, or one processor where that cannot be read.
pub(super) fn free(facts: Facts) -> Facts {
    let read = || {
        free_of(
            facts,
            &fs::read_to_string("/proc/meminfo")?,
            &fs::read_to_string("/proc/loadavg")?,
            &fs::read_to_string("/proc/self/cgroup")?,
            Path::new("/sys/fs/cgroup"),
        )
    };
    read().unwrap_or(Facts { cpus: 1, ..facts })
}

pub(super) fn free_of(
    facts: Facts,
    meminfo: &str,
    loadavg: &str,
    membership: &str,
    root: &Path,
) -> io::Result<Facts> {
    let mut hard = facts.hard.min(kib(meminfo, "MemAvailable:")?);
    for (limit, dir, v2) in limits(membership, root)? {
        let (usage, inactive) = if v2 {
            ("memory.current", "inactive_file ")
        } else {
            ("memory.usage_in_bytes", "total_inactive_file ")
        };
        let usage = fs::read_to_string(dir.join(usage))?;
        let usage: u64 = usage.trim().parse().map_err(|_| invalid())?;
        // The kernel gives these file pages back before it kills.
        let cache = kib(&fs::read_to_string(dir.join("memory.stat"))?, inactive)?;
        hard = hard.min(limit.saturating_sub(usage.saturating_sub(cache) / 1024));
    }
    let load = loadavg.split_whitespace().next().ok_or_else(invalid)?;
    let (whole, part) = load.split_once('.').ok_or_else(invalid)?;
    let busy = whole.parse::<u64>().map_err(|_| invalid())? + u64::from(part >= "50");
    Ok(Facts {
        hard,
        cpus: facts.cpus.saturating_sub(busy).max(1),
    })
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
pub(super) struct Process {
    pub pid: u32,
    pub start: u64,
}

fn gone(error: &io::Error) -> bool {
    const ESRCH: i32 = 3;
    error.kind() == ErrorKind::NotFound || error.raw_os_error() == Some(ESRCH)
}

fn stat(pid: u32) -> io::Result<Option<(Process, u32)>> {
    read_stat(pid, false)
}

pub(super) fn leader_start(pid: u32) -> io::Result<u64> {
    read_stat(pid, true)?
        .map(|(process, _)| process.start)
        .ok_or_else(invalid)
}

fn read_stat(pid: u32, zombies: bool) -> io::Result<Option<(Process, u32)>> {
    let data = match fs::read(format!("/proc/{pid}/stat")) {
        Ok(bytes) => bytes,
        Err(e) if gone(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    let fields = data.rsplit(|b| *b == b')').next().ok_or_else(invalid)?;
    let mut fields = std::str::from_utf8(fields)
        .map_err(|_| invalid())?
        .split_whitespace();
    if matches!(fields.next(), Some("Z" | "X")) && !zombies {
        return Ok(None);
    }
    let group = fields
        .nth(1)
        .and_then(|n| n.parse().ok())
        .ok_or_else(invalid)?;
    let start = fields
        .nth(16)
        .and_then(|n| n.parse().ok())
        .ok_or_else(invalid)?;
    Ok(Some((Process { pid, start }, group)))
}

#[cfg(test)]
pub(super) fn runs(pid: u32) -> io::Result<bool> {
    Ok(stat(pid)?.is_some())
}

impl Process {
    pub fn current() -> io::Result<Self> {
        stat(std::process::id())?
            .map(|(p, _)| p)
            .ok_or_else(invalid)
    }
    pub fn alive(self) -> io::Result<bool> {
        Ok(stat(self.pid)?.is_some_and(|(p, _)| p == self))
    }
}

pub(super) fn group_alive(
    groups: &[u32],
    starts: &std::collections::BTreeMap<u32, u64>,
) -> io::Result<bool> {
    let mut orphaned = Vec::new();
    for &group in groups {
        let id = nix::unistd::Pid::from_raw(i32::try_from(group).map_err(|_| invalid())?);
        if nix::sys::signal::killpg(id, None) == Err(nix::errno::Errno::ESRCH) {
            continue;
        }
        if let Some((leader, pgid)) = read_stat(group, true)? {
            if pgid != group
                || starts
                    .get(&group)
                    .is_some_and(|start| *start != leader.start)
            {
                continue;
            }
            if leader.alive()? {
                return Ok(true);
            }
        }
        orphaned.push(group);
    }
    if orphaned.is_empty() {
        return Ok(false);
    }
    for entry in fs::read_dir("/proc")? {
        let name = entry?.file_name();
        if let Some(pid) = name.to_str().and_then(|s| s.parse().ok())
            && let Some((_, group)) = stat(pid)?
            && orphaned.contains(&group)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn rss(pid: u32) -> u64 {
    fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|s| kib(&s, "VmRSS:").ok())
        .unwrap_or_default()
}

fn children(pid: u32) -> Vec<u32> {
    let tasks = fs::read_dir(format!("/proc/{pid}/task"));
    let lists = tasks
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|task| fs::read_to_string(task.path().join("children")).ok());
    lists
        .flat_map(|list| {
            list.split_whitespace()
                .filter_map(|pid| pid.parse().ok())
                .collect::<Vec<_>>()
        })
        .collect()
}

pub(super) fn tree(pid: u32) -> u64 {
    rss(pid) + children(pid).into_iter().map(tree).sum::<u64>()
}

/// The memory of this process, and that of these programs with all that they started.
pub(super) fn sample(tools: &BTreeSet<u32>) -> (u64, u64) {
    let own = rss(std::process::id());
    (own, tools.iter().map(|&pid| tree(pid)).sum())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::io::Read;
    #[test]
    fn an_open_proc_file_can_lose_its_process() -> io::Result<()> {
        let mut child = std::process::Command::new("cat")
            .stdin(std::process::Stdio::piped())
            .spawn()?;
        let mut file = fs::File::open(format!("/proc/{}/stat", child.id()))?;
        let mut bytes = Vec::new();
        assert!(child.wait()?.success());
        let error = file.read_to_end(&mut bytes).err().ok_or_else(invalid)?;
        assert!(gone(&error));
        assert!(gone(&io::Error::from(ErrorKind::NotFound)));
        assert!(!gone(&io::Error::from(ErrorKind::PermissionDenied)));
        Ok(())
    }

    #[test]
    fn a_booking_counts_its_own_programs_and_not_those_of_another() -> io::Result<()> {
        let mut child = std::process::Command::new("cat")
            .stdin(std::process::Stdio::piped())
            .spawn()?;
        let own = sample(&BTreeSet::from([child.id()])).1;
        let other = sample(&BTreeSet::new()).1;
        drop(child.stdin.take());
        assert!(child.wait()?.success());
        assert!(own > 0);
        assert_eq!(other, 0);
        Ok(())
    }
}
