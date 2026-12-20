use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use process_wrap::std::{ChildWrapper, CommandWrap};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::process::{Command, Output};
use std::sync::{LazyLock, Mutex};

static GROUPS: Mutex<BTreeMap<i32, bool>> = Mutex::new(BTreeMap::new());
static FORWARDING: LazyLock<io::Result<()>> = LazyLock::new(|| {
    let mut signals = Signals::new([SIGINT, SIGTERM, SIGHUP])?;
    std::thread::Builder::new().spawn(move || {
        for number in signals.forever() {
            let mut groups = GROUPS.lock().unwrap_or_else(|e| e.into_inner());
            if groups.is_empty() {
                let _ = signal_hook::low_level::emulate_default_handler(number);
            }
            for (&group, sent) in groups.iter_mut() {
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

pub(super) struct Tool {
    child: Option<Box<dyn ChildWrapper>>,
    group: i32,
}

impl Tool {
    pub(super) fn spawn(command: Command) -> io::Result<Self> {
        FORWARDING
            .as_ref()
            .map_err(|e| io::Error::other(e.to_string()))?;
        let mut groups = GROUPS.lock().unwrap_or_else(|e| e.into_inner());
        let mut wrapped = CommandWrap::from(command);
        #[cfg(target_os = "linux")]
        wrapped.wrap(process_wrap::std::PropagateThreadDeath::new(
            Signal::SIGKILL as i32,
        )?);
        let child = wrapped.spawn()?;
        let group = i32::try_from(child.id()).map_err(io::Error::other)?;
        groups.insert(group, false);
        Ok(Self {
            child: Some(child),
            group,
        })
    }

    pub(super) fn id(&self) -> u32 {
        self.group.unsigned_abs()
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
        let cancelled = GROUPS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.group);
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
            GROUPS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&self.group);
            let _ = killpg(Pid::from_raw(self.group), Signal::SIGKILL);
            let _ = child.wait();
        }
    }
}
