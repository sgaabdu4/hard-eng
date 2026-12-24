use crate::limits::{Meter, Reached};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

/// Linux adds the time of an ended child to its parent. `ps` on a Mac does not tell it.
const PARENT_KEEPS_TIME: bool = !cfg!(target_os = "macos");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    pid: u32,
    parent: u32,
    group: u32,
    used: Duration,
}

fn rows() -> Option<Vec<Row>> {
    if cfg!(target_os = "macos") {
        listed()
    } else {
        from_proc()
    }
}

fn from_proc() -> Option<Vec<Row>> {
    let mut rows = Vec::new();
    for entry in fs::read_dir("/proc").ok()?.flatten() {
        if let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse().ok())
            && let Ok(data) = fs::read(format!("/proc/{pid}/stat"))
            && let Some(row) = from_stat(pid, &data)
        {
            rows.push(row);
        }
    }
    Some(rows)
}

/// The processor time holds the children that have ended.
fn from_stat(pid: u32, data: &[u8]) -> Option<Row> {
    /// The kernel gives `/proc` times in hundredths of a second on each system that Rust supports.
    const TICKS: u64 = 100;
    let fields = std::str::from_utf8(data.rsplit(|b| *b == b')').next()?).ok()?;
    let mut fields = fields.split_whitespace().skip(1);
    let parent = fields.next()?.parse().ok()?;
    let group = fields.next()?.parse().ok()?;
    let mut fields = fields.skip(8);
    let mut ticks = 0;
    for _ in 0..4 {
        ticks += fields.next()?.parse::<u64>().ok()?;
    }
    Some(Row {
        pid,
        parent,
        group,
        used: Duration::from_millis(ticks * 1000 / TICKS),
    })
}

/// Each process of the machine from the system's own `ps`, without that `ps` itself.
fn listed() -> Option<Vec<Row>> {
    told_by(Command::new("/bin/ps").args(["-A", "-o", "pid=,ppid=,pgid=,time="]))
}

fn told_by(ps: &mut Command) -> Option<Vec<Row>> {
    let (own, out) = said_by(ps)?;
    let text = std::str::from_utf8(&out).ok()?;
    let mut rows = text.lines().map(from_ps).collect::<Option<Vec<_>>>()?;
    rows.retain(|row| row.pid != own);
    Some(rows)
}

/// The process ID and the whole answer of a `ps` that succeeds.
fn said_by(ps: &mut Command) -> Option<(u32, Vec<u8>)> {
    /// A look must end, because the limit for the whole job is read after it.
    const PATIENCE: Duration = Duration::from_secs(5);
    let child = ps
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let own = child.id();
    let (send, answer) = channel();
    std::thread::Builder::new()
        .spawn(move || send.send(child.wait_with_output()))
        .ok()?;
    let Ok(out) = answer.recv_timeout(PATIENCE) else {
        end([own]);
        return None;
    };
    let out = out.ok()?;
    out.status.success().then_some((own, out.stdout))
}

/// The value that this variable had at the start of each process that has it.
pub(crate) fn started_with(name: &str) -> Vec<(Pid, String)> {
    if cfg!(target_os = "macos") {
        said_by(Command::new("/bin/ps").args(["-A", "-E", "-ww", "-o", "pid=,command="]))
            .map(|(_, out)| settings_of_ps(&out, name))
            .unwrap_or_default()
    } else {
        settings_of_proc(name)
    }
}

fn settings_of_proc(name: &str) -> Vec<(Pid, String)> {
    let all = fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|entry| {
        let pid: i32 = entry.file_name().to_str()?.parse().ok()?;
        let settings = fs::read(format!("/proc/{pid}/environ")).ok()?;
        let value = settings.split(|byte| *byte == 0).find_map(|setting| {
            std::str::from_utf8(setting)
                .ok()?
                .strip_prefix(name)?
                .strip_prefix('=')
        })?;
        Some((Pid::from_raw(pid), value.to_owned()))
    })
    .collect()
}

/// `ps` on a Mac writes the settings behind the arguments, with a space between two. A value here is two words.
fn settings_of_ps(text: &[u8], name: &str) -> Vec<(Pid, String)> {
    let start = format!("{name}=");
    text.split(|byte| *byte == b'\n')
        .filter_map(|line| {
            let mut words = std::str::from_utf8(line).ok()?.split_whitespace();
            let pid = Pid::from_raw(words.next()?.parse().ok()?);
            // Arguments come first, so the last one is the setting.
            let mut words = words.rev();
            let mut second = None;
            loop {
                let word = words.next()?;
                if let Some(first) = word.strip_prefix(&start) {
                    return Some((pid, format!("{first} {}", second?)));
                }
                second = Some(word);
            }
        })
        .collect()
}

fn from_ps(line: &str) -> Option<Row> {
    let mut fields = line.split_whitespace();
    let row = Row {
        pid: fields.next()?.parse().ok()?,
        parent: fields.next()?.parse().ok()?,
        group: fields.next()?.parse().ok()?,
        used: clock(fields.next()?)?,
    };
    fields.next().is_none().then_some(row)
}

/// `minutes:seconds`, with hours or parts of a second when the system writes them.
fn clock(text: &str) -> Option<Duration> {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let mut seconds = 0_u64;
    let mut count = 0;
    for field in whole.split(':') {
        seconds = seconds.checked_mul(60)?.checked_add(field.parse().ok()?)?;
        count += 1;
    }
    let parts: u64 = part.parse().ok()?;
    let scale = 10_u64.checked_pow(u32::try_from(part.len()).ok()?)?;
    (2..=3)
        .contains(&count)
        .then(|| Duration::from_secs(seconds) + Duration::from_millis(parts * 1000 / scale))
}

/// The rows that `is_first` picks, and each process below one of them.
fn below(mut open: Vec<Row>, is_first: impl Fn(&Row) -> bool) -> Vec<Row> {
    let mut found = Vec::new();
    let mut pids = BTreeSet::new();
    loop {
        let before = open.len();
        open.retain(|row| {
            let is_ours = is_first(row) || pids.contains(&row.parent);
            if is_ours {
                pids.insert(row.pid);
                found.push(*row);
            }
            !is_ours
        });
        if open.len() == before {
            return found;
        }
    }
}

fn members(group: u32) -> Option<Vec<Row>> {
    Some(below(rows()?, |row| {
        row.pid == group || row.group == group
    }))
}

/// Each process of the group and each one below them.
pub(super) fn pids(group: u32) -> Vec<u32> {
    let members = members(group).unwrap_or_default();
    members.iter().map(|row| row.pid).collect()
}

fn end(pids: impl IntoIterator<Item = u32>) {
    for pid in pids {
        if let Ok(pid) = i32::try_from(pid) {
            let _ = kill(Pid::from_raw(pid), Signal::SIGKILL);
        }
    }
}

/// Stops the group and each process below it, also one with a group of its own.
pub(super) fn stop(group: u32) {
    end(pids(group));
}

/// Stops each process below this one.
pub(super) fn stop_own() {
    let own = std::process::id();
    let below = below(rows().unwrap_or_default(), |row| row.parent == own);
    end(below.iter().map(|row| row.pid));
}

/// What a tool did up to one look.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Seen {
    pub used: Duration,
    /// A process started since the last look, on a system that forgets the time of an ended one.
    pub is_stirring: bool,
}

/// Follows the processor time of one tool and of each process below it.
#[derive(Default)]
pub(super) struct Watch(RefCell<BTreeMap<u32, Duration>>);

impl Watch {
    pub(super) fn look(&self, group: u32) -> Option<Seen> {
        Some(self.count(members(group)?, PARENT_KEEPS_TIME))
    }

    /// The limit that the tool has reached at this look.
    pub(super) fn reached(&self, group: u32, meter: &Meter) -> Option<Reached> {
        let seen = self.look(group);
        if seen.as_ref().is_some_and(|seen| seen.is_stirring) {
            meter.stir();
        }
        meter.reached(seen.map(|seen| seen.used))
    }

    fn count(&self, rows: Vec<Row>, parent_keeps_time: bool) -> Seen {
        if parent_keeps_time {
            return Seen {
                used: rows.iter().map(|row| row.used).sum(),
                is_stirring: false,
            };
        }
        let mut known = self.0.borrow_mut();
        let before = known.len();
        for row in rows {
            let used = known.entry(row.pid).or_default();
            *used = row.used.max(*used);
        }
        Seen {
            used: known.values().sum(),
            is_stirring: known.len() > before,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn row(pid: u32, parent: u32, group: u32, millis: u64) -> Row {
        Row {
            pid,
            parent,
            group,
            used: Duration::from_millis(millis),
        }
    }

    #[test]
    fn the_times_of_a_process_with_an_odd_name_are_read_and_a_cut_line_is_not() {
        let line = b"7 (a) R 1 (b) S 3 42 42 0 -1 4194560 1 2 3 4 10 20 300 4000 20 0";
        assert_eq!(from_stat(7, line), Some(row(7, 3, 42, 43300)));
        assert_eq!(from_stat(7, b"7 (a) S 3 42 42 0"), None);
    }

    #[test]
    fn a_line_of_ps_is_read_whole_or_not_at_all() {
        for (line, read) in [
            ("  501     1   501   0:00.05", Some(row(501, 1, 501, 50))),
            ("7 3 42 123:45.6", Some(row(7, 3, 42, 7_425_600))),
            ("7 3 42 01:02:03", Some(row(7, 3, 42, 3_723_000))),
            ("7 3 42", None),
            ("7 3 42 -", None),
            ("7 3 42 45.60", None),
            ("7 3 42 1:2:3:4", None),
            ("7 3 42 0:00.", None),
            ("7 3 42 0:00.05 more", None),
        ] {
            assert_eq!(from_ps(line), read, "{line}");
        }
    }

    #[test]
    fn a_list_that_never_ends_or_fails_is_no_answer() {
        let begun = std::time::Instant::now();
        assert_eq!(told_by(Command::new("sleep").arg("60")), None);
        assert!(begun.elapsed() < Duration::from_secs(20));
        assert_eq!(told_by(&mut Command::new("false")), None);
        let mut line = Command::new("echo");
        assert_eq!(
            told_by(line.arg("7 3 42 0:01.50")),
            Some(vec![row(7, 3, 42, 1500)])
        );
    }

    #[test]
    fn a_setting_is_read_behind_the_arguments_that_ps_writes() {
        let text = b"  7 bun test A=1 MARK=run-1 42 B=2\n8 grep MARK=run-1 42 MARK=run-2 43\n9 bun XMARK=run-1 42\n10 bun MARK=run-1\n11 (bun)\nps MARK=run-1 42\n12 \xff MARK=run-1 42\n";
        assert_eq!(
            settings_of_ps(text, "MARK"),
            [
                (Pid::from_raw(7), "run-1 42".to_owned()),
                (Pid::from_raw(8), "run-2 43".to_owned()),
            ]
        );
    }

    #[test]
    fn a_process_below_the_group_counts_in_any_order_and_a_stranger_does_not() {
        let rows = vec![
            row(12, 11, 12, 4),
            row(11, 10, 11, 2),
            row(10, 1, 10, 1),
            row(20, 1, 20, 8),
        ];
        let found: BTreeSet<_> = below(rows, |row| row.group == 10)
            .iter()
            .map(|row| row.pid)
            .collect();
        assert_eq!(found, BTreeSet::from([10, 11, 12]));
    }

    #[test]
    fn the_time_of_an_ended_process_stays_and_a_new_one_shows_that_the_tool_moves() {
        let watch = Watch::default();
        let look = |rows| {
            let seen = watch.count(rows, false);
            (seen.used.as_millis(), seen.is_stirring)
        };
        assert_eq!(look(vec![row(1, 0, 1, 10), row(2, 1, 1, 700)]), (710, true));
        assert_eq!(look(vec![row(1, 0, 1, 10)]), (710, false));
        assert_eq!(look(vec![row(1, 0, 1, 20), row(3, 1, 1, 0)]), (720, true));
    }

    #[test]
    fn the_reader_of_this_system_finds_a_child_with_a_group_of_its_own() -> std::io::Result<()> {
        use std::os::unix::process::CommandExt;
        let mut child = Command::new("sleep").arg("30").process_group(0).spawn()?;
        let own = std::process::id();
        let found = below(rows().unwrap_or_default(), |row| row.parent == own);
        let sleeper = found.iter().find(|row| row.pid == child.id());
        assert_eq!(sleeper.map(|row| row.group), Some(child.id()));
        stop(child.id());
        assert!(!child.wait()?.success());
        Ok(())
    }
}
