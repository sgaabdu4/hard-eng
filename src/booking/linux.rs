use super::Facts;
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::Duration;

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
    cfg!(target_os = "linux")
        && Path::new("/proc/self/stat").exists()
        && Path::new("/proc/meminfo").exists()
}

pub(super) fn machine() -> io::Result<Facts> {
    let total = kib(&fs::read_to_string("/proc/meminfo")?, "MemTotal:")?;
    let membership = fs::read_to_string("/proc/self/cgroup")?;
    Ok(Facts {
        hard: hard_limit(total, &membership, Path::new("/sys/fs/cgroup"))?,
        cpus: std::thread::available_parallelism()?.get() as u64,
    })
}

pub(super) fn hard_limit(total: u64, membership: &str, root: &Path) -> io::Result<u64> {
    let mut hard = total;
    for line in membership.lines() {
        let mut fields = line.splitn(3, ':');
        let (Some(_), Some(controllers), Some(group)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return Err(invalid());
        };
        let (base, name) = if controllers.is_empty() {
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
                    hard = hard.min(value.trim().parse::<u64>().map_err(|_| invalid())? / 1024)
                }
                Ok(_) => (),
                Err(e) if e.kind() == ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
    }
    Ok(hard)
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

/// Each process of the group and each one below them, with its processor time in ticks.
fn members(group: u32) -> Option<Vec<(u32, u64)>> {
    let mut open: Vec<(u32, u32, u32, u64)> = Vec::new();
    for entry in fs::read_dir("/proc").ok()?.flatten() {
        if let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse().ok())
            && let Ok(data) = fs::read(format!("/proc/{pid}/stat"))
            && let Some((parent, own, ticks)) = times(&data)
        {
            open.push((pid, parent, own, ticks));
        }
    }
    let mut found = BTreeMap::new();
    loop {
        let before = open.len();
        open.retain(|&(pid, parent, own, ticks)| {
            let is_ours = own == group || found.contains_key(&parent);
            if is_ours {
                found.insert(pid, ticks);
            }
            !is_ours
        });
        if open.len() == before {
            return Some(found.into_iter().collect());
        }
    }
}

/// The processor time of a process group and of each process below it, with the children that have ended.
pub(super) fn work(group: u32) -> Option<Duration> {
    /// The kernel gives `/proc` times in hundredths of a second on each system that Rust supports.
    const TICKS: u64 = 100;
    let ticks: u64 = members(group)?.iter().map(|(_, ticks)| ticks).sum();
    Some(Duration::from_millis(ticks * 1000 / TICKS))
}

/// Stops the group and each process below it, also one with a group of its own.
pub(super) fn stop(group: u32) {
    for (pid, _) in members(group).unwrap_or_default() {
        if let Ok(pid) = i32::try_from(pid) {
            let _ = kill(Pid::from_raw(pid), Signal::SIGKILL);
        }
    }
}

/// The parent, the group and the processor time from the text of one `stat` file.
fn times(data: &[u8]) -> Option<(u32, u32, u64)> {
    let fields = std::str::from_utf8(data.rsplit(|b| *b == b')').next()?).ok()?;
    let mut fields = fields.split_whitespace().skip(1);
    let parent = fields.next()?.parse().ok()?;
    let group = fields.next()?.parse().ok()?;
    let mut fields = fields.skip(8);
    let mut used = 0;
    for _ in 0..4 {
        used += fields.next()?.parse::<u64>().ok()?;
    }
    Some((parent, group, used))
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

pub(super) fn kill_children() {
    let mut found = children(std::process::id());
    let mut at = 0;
    while let Some(&pid) = found.get(at) {
        found.extend(children(pid));
        at += 1;
    }
    for pid in found.into_iter().filter_map(|pid| i32::try_from(pid).ok()) {
        let pid = nix::unistd::Pid::from_raw(pid);
        let _ = nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL);
    }
}

pub(super) fn sample() -> (u64, u64) {
    let pid = std::process::id();
    let parent = rss(pid);
    (parent, tree(pid).saturating_sub(parent))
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
    fn the_times_of_a_process_with_an_odd_name_are_read_and_a_cut_line_is_not() {
        let line = b"7 (a) R 1 (b) S 3 42 42 0 -1 4194560 1 2 3 4 10 20 300 4000 20 0";
        assert_eq!(times(line), Some((3, 42, 4330)));
        assert_eq!(times(b"7 (a) S 3 42 42 0"), None);
    }
}
