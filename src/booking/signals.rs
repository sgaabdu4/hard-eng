use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use process_wrap::std::{ChildWrapper, CommandWrap};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::{LazyLock, Mutex};

struct Active {
    groups: BTreeMap<i32, bool>,
    hashes: usize,
    pending: Option<i32>,
}

static ACTIVE: Mutex<Active> = Mutex::new(Active {
    groups: BTreeMap::new(),
    hashes: 0,
    pending: None,
});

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
            if state.hashes != 0 {
                state.pending = Some(number);
            } else if state.groups.is_empty() {
                let _ = signal_hook::low_level::emulate_default_handler(number);
            }
            for (&group, sent) in &mut state.groups {
                let signal = if *sent {
                    Signal::SIGKILL
                } else {
                    Signal::try_from(number).unwrap_or(Signal::SIGTERM)
                };
                let _ = killpg(Pid::from_raw(group), signal);
                *sent = true;
            }
        }
    })?;
    Ok(())
});

fn listen() -> io::Result<()> {
    FORWARDING
        .as_ref()
        .map_err(|e| io::Error::other(e.to_string()))
        .copied()
}

pub(crate) struct Hashing(());

impl Hashing {
    pub(crate) fn begin() -> io::Result<Self> {
        listen()?;
        active().hashes += 1;
        Ok(Self(()))
    }

    pub(crate) fn output(mut command: Command) -> io::Result<Output> {
        command
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Tool::spawn(command)?.wait()
    }
}

impl Drop for Hashing {
    fn drop(&mut self) {
        let mut state = active();
        state.hashes -= 1;
        if state.hashes == 0
            && let Some(number) = state.pending.take()
        {
            let _ = signal_hook::low_level::emulate_default_handler(number);
        }
    }
}

pub(crate) struct Tool {
    child: Option<Box<dyn ChildWrapper>>,
    group: i32,
}

impl Tool {
    pub(crate) fn spawn(command: Command) -> io::Result<Self> {
        listen()?;
        let mut state = active();
        if state.pending.is_some() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let mut wrapped = CommandWrap::from(command);
        #[cfg(target_os = "linux")]
        wrapped.wrap(process_wrap::std::PropagateThreadDeath::new(
            Signal::SIGKILL as i32,
        )?);
        let child = wrapped.spawn()?;
        let group = i32::try_from(child.id()).map_err(io::Error::other)?;
        state.groups.insert(group, false);
        Ok(Self {
            child: Some(child),
            group,
        })
    }

    pub(super) fn id(&self) -> u32 {
        self.group.unsigned_abs()
    }

    /// The exit of a program that runs beside the caller, or an error after an interrupt.
    pub(crate) fn poll(&mut self) -> io::Result<Option<ExitStatus>> {
        if active().groups.get(&self.group) == Some(&true) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "tool interrupted",
            ));
        }
        self.child
            .as_mut()
            .ok_or_else(|| io::Error::other("tool already waited"))?
            .try_wait()
    }

    pub(super) fn wait(mut self) -> io::Result<Output> {
        let child = self
            .child
            .as_mut()
            .ok_or_else(|| io::Error::other("tool already waited"))?;
        let out = child
            .stdout()
            .take()
            .ok_or_else(|| io::Error::other("missing stdout"))?;
        let err = child
            .stderr()
            .take()
            .ok_or_else(|| io::Error::other("missing stderr"))?;
        let (stdout, stderr) = std::thread::scope(|scope| {
            let reader = scope.spawn(|| drain(err));
            let stdout = drain(out);
            (stdout, reader.join())
        });
        let status = child.wait()?;
        self.child = None;
        let cancelled = active().groups.remove(&self.group);
        if cancelled == Some(true) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "tool interrupted",
            ));
        }
        Ok(Output {
            status,
            stdout: stdout?,
            stderr: stderr.map_err(|_| io::Error::other("stderr reader stopped"))??,
        })
    }
}

fn drain(mut pipe: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    pipe.read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl Drop for Tool {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            active().groups.remove(&self.group);
            let _ = killpg(Pid::from_raw(self.group), Signal::SIGKILL);
            let _ = child.wait();
        }
    }
}
