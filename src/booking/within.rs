//! A start of a program that is no job has the limits of a job.
use super::gather::{self, First};
use super::processes::{self, Watch};
use crate::limits::{self, Limit, Limits, Meter, Reached};
use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::cell::Cell;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};

thread_local! {
    static HURRIED: Cell<Option<Limits>> = const { Cell::new(None) };
}

/// Runs work that is no result, so each start of Git in it may take only `limit`.
pub(crate) fn hurried<T>(limit: Duration, work: impl FnOnce() -> T) -> T {
    let limits = Limits {
        work: limit,
        silence: limit,
        whole: limit,
    };
    let before = HURRIED.replace(Some(limits));
    let done = work();
    HURRIED.set(before);
    done
}

/// The meter of one start, with the words of the command that a person knows.
pub(super) fn meter(command: &Command) -> Meter {
    let mut words = command.get_args().filter_map(OsStr::to_str);
    let program = Path::new(command.get_program()).file_name();
    let program = program.and_then(OsStr::to_str).unwrap_or("a program");
    let mut name = program.to_owned();
    while let Some(word) = words.next() {
        if word == "-c" {
            words.next();
        } else if !word.starts_with('-') {
            name = format!("{program} {word}");
            break;
        }
    }
    let limits = HURRIED.get().unwrap_or_else(limits::limits);
    Meter::new(&name, limits)
}

/// What a person reads when a limit stopped such a start.
pub(crate) fn stopped_by_limit(error: &io::Error) -> Option<String> {
    let reached = error.get_ref()?.downcast_ref::<Reached>()?;
    let such_as = match reached.limit {
        Limit::Silence => ", for Git such as a hook, a filter or an included settings file",
        Limit::Work | Limit::Whole | Limit::Job => "",
    };
    Some(format!("{reached}{such_as}"))
}

/// A long tool that the person watches, with its pipes as the caller set them. Only the limit of the whole job and
/// the end of the CI job stop it: a tool of Xcode can wait for a simulator, whose processor time is not its own.
pub(crate) fn watched(command: &mut Command) -> io::Result<Output> {
    let mut meter = meter(command);
    meter.only_the_clock();
    let mut child = command.spawn()?;
    finish(&mut child, &meter).inspect_err(|_| end(&mut child))
}

/// `Command::output` under the limits. The program stays in the group of its caller, so a signal of the terminal reaches it.
pub(crate) fn output(command: &mut Command, stdin: Stdio) -> io::Result<Output> {
    start(command.stdin(stdin), None)
}

/// The same for a start that reads `asked`.
pub(crate) fn fed(command: &mut Command, asked: Vec<u8>) -> io::Result<Output> {
    start(command.stdin(Stdio::piped()), Some(asked))
}

fn start(command: &mut Command, asked: Option<Vec<u8>>) -> io::Result<Output> {
    let meter = meter(command);
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdin = child.stdin.take();
    std::thread::scope(|scope| {
        if let (Some(mut stdin), Some(asked)) = (stdin, asked) {
            scope.spawn(move || stdin.write_all(&asked));
        }
        finish(&mut child, &meter).inspect_err(|_| end(&mut child))
    })
}

struct Look<'a> {
    meter: &'a Meter,
    watch: Watch,
    next: Instant,
}

const LOOK: Duration = Duration::from_secs(1);

impl Look<'_> {
    fn at(&mut self, child: &Child) -> io::Result<()> {
        if Instant::now() < self.next {
            return Ok(());
        }
        self.next = Instant::now() + LOOK;
        match self.watch.reached(child.id(), self.meter) {
            Some(reached) => Err(io::Error::new(io::ErrorKind::TimedOut, reached)),
            None => Ok(()),
        }
    }
}

/// What a hook or a filter leaves runs on, as with Git by itself, so it is only no longer waited for.
struct Started<'a, 'b> {
    child: &'a mut Child,
    look: &'a mut Look<'b>,
}

impl First for Started<'_, '_> {
    fn has_ended(&mut self) -> io::Result<bool> {
        Ok(self.child.try_wait()?.is_some())
    }

    fn look(&mut self) -> io::Result<()> {
        self.look.at(self.child)
    }
}

fn finish(child: &mut Child, meter: &Meter) -> io::Result<Output> {
    let out = child.stdout.take().map(OwnedFd::from);
    let err = child.stderr.take().map(OwnedFd::from);
    let pipes = [out, err].map(|pipe| pipe.map(File::from));
    let mut look = Look {
        meter,
        watch: Watch::default(),
        next: Instant::now() + LOOK,
    };
    let [stdout, stderr] = gather::output(
        pipes,
        &mut Started {
            child,
            look: &mut look,
        },
    )?;
    let status = exit(child, &mut look)?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Reads what is there, and waits for more until `end` at the longest.
pub(super) fn drain(
    pipes: &mut [Option<File>; 2],
    read: &mut [Vec<u8>; 2],
    end: Instant,
) -> io::Result<()> {
    let mut asked: Vec<PollFd> = pipes
        .iter()
        .flatten()
        .map(|pipe| PollFd::new(pipe.as_fd(), PollFlags::POLLIN))
        .collect();
    let left = end.saturating_duration_since(Instant::now()) + Duration::from_millis(1);
    let left = PollTimeout::try_from(left).unwrap_or(PollTimeout::MAX);
    match poll(&mut asked, left) {
        Ok(_) | Err(Errno::EINTR) => {}
        Err(error) => return Err(error.into()),
    }
    let ready: Vec<bool> = asked.iter().map(|one| one.any() == Some(true)).collect();
    let open = pipes
        .iter_mut()
        .zip(read)
        .filter(|(pipe, _)| pipe.is_some());
    for ((pipe, read), _) in open.zip(ready).filter(|(_, ready)| *ready) {
        let mut part = [0; 16 * 1024];
        let count = match pipe.as_mut() {
            Some(open) => open.read(&mut part)?,
            None => 0,
        };
        match part.get(..count) {
            Some(part) if count > 0 => read.extend_from_slice(part),
            _ => *pipe = None,
        }
    }
    Ok(())
}

fn exit(child: &mut Child, look: &mut Look<'_>) -> io::Result<ExitStatus> {
    let mut pause = Duration::from_micros(20);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        look.at(child)?;
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(100));
    }
}

/// The signal that lets Git remove its lock files comes first, then the one that nothing ignores.
fn end(child: &mut Child) {
    let below = processes::pids(child.id());
    let all = || below.iter().copied().chain([child.id()]);
    let send = |pid: u32, signal: Signal| {
        if let Ok(pid) = i32::try_from(pid) {
            let _ = kill(Pid::from_raw(pid), signal);
        }
    };
    all().for_each(|pid| send(pid, Signal::SIGTERM));
    let last = Instant::now() + LOOK;
    while matches!(child.try_wait(), Ok(None)) && Instant::now() < last {
        std::thread::sleep(Duration::from_millis(5));
    }
    below.iter().for_each(|&pid| send(pid, Signal::SIGKILL));
    processes::stop(child.id());
    let _ = child.kill();
    let _ = child.wait();
}
