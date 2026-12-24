//! Starts the pinned Bun with an end: its time, its words and its memory have a limit.
use crate::booking::Program;
use std::io::{self, PipeReader, Read};
use std::os::unix::process::CommandExt;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(super) struct Limits {
    time: Duration,
    /// In bytes, for each of the two outputs.
    words: u64,
    /// In KiB. Only Linux tells it.
    memory: u64,
}

/// For one name.
pub(super) const QUESTION: Limits = Limits {
    time: Duration::from_secs(60),
    words: 64 << 20,
    memory: 1 << 20,
};
/// For all packages of a lock.
pub(super) const INSTALL: Limits = Limits {
    time: Duration::from_secs(300),
    words: 64 << 20,
    memory: 4 << 20,
};

const LONGEST_PAUSE: Duration = Duration::from_millis(20);
const LOOK: Duration = Duration::from_millis(50);

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// A signal stopped a Bun, so nothing more is started.
pub(super) fn is_interrupted() -> bool {
    INTERRUPTED.load(Ordering::Relaxed)
}

static OUT_OF_TIME: AtomicBool = AtomicBool::new(false);

/// An install was stopped by its time.
pub(super) fn is_out_of_time() -> bool {
    OUT_OF_TIME.load(Ordering::Relaxed)
}

pub(super) fn run(command: Command, limits: Limits) -> Result<Output, String> {
    if is_interrupted() {
        return Err("it was interrupted".into());
    }
    within(command, given(limits)).map_err(|stop| match stop {
        Stop::Limit(why) => format!("{why} and was stopped"),
        Stop::Failed(error) if error.kind() == io::ErrorKind::Interrupted => {
            INTERRUPTED.store(true, Ordering::Relaxed);
            "it was interrupted".into()
        }
        Stop::Failed(error) => format!("Bun cannot start: {}", error.kind()),
    })
}

#[cfg(not(debug_assertions))]
fn given(limits: Limits) -> Limits {
    limits
}

/// A test gives the seconds of a question and of an install, the bytes and the KiB.
#[cfg(debug_assertions)]
fn given(limits: Limits) -> Limits {
    let text = std::env::var("HARD_ENG_TEST_BUN_LIMITS").unwrap_or_default();
    let numbers: Option<Vec<u64>> = text.split(',').map(|one| one.parse().ok()).collect();
    match numbers.as_deref() {
        Some([question, install, words, memory]) => Limits {
            time: Duration::from_secs(if limits.time == QUESTION.time {
                *question
            } else {
                *install
            }),
            words: *words,
            memory: *memory,
        },
        _ => limits,
    }
}

enum Stop {
    Limit(String),
    Failed(io::Error),
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Stop {
        Stop::Failed(error)
    }
}

/// Each early return drops the program, and that ends its whole group.
fn within(mut command: Command, limits: Limits) -> Result<Output, Stop> {
    let (out, out_end) = io::pipe()?;
    let (err, err_end) = io::pipe()?;
    command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(out_end)
        .stderr(err_end);
    let begun = Instant::now();
    let mut bun = Program::spawn(command)?;
    let pipes = [reader(out, limits.words)?, reader(err, limits.words)?];
    let mut texts = [None, None];
    let mut status = None;
    let mut pause = Duration::from_millis(1);
    let mut look = LOOK;
    loop {
        for (text, pipe) in texts.iter_mut().zip(&pipes) {
            if text.is_none() {
                *text = received(pipe, limits.words)?;
            }
        }
        if status.is_none() {
            status = bun.poll()?;
        }
        if let (Some(status), [Some(stdout), Some(stderr)]) = (status, &mut texts) {
            return Ok(Output {
                status,
                stdout: std::mem::take(stdout),
                stderr: std::mem::take(stderr),
            });
        }
        let passed = begun.elapsed();
        if passed >= limits.time {
            let seconds = limits.time.as_secs();
            OUT_OF_TIME.store(true, Ordering::Relaxed);
            return Err(Stop::Limit(format!(
                "Bun gave no answer in {seconds} seconds"
            )));
        }
        if passed >= look {
            look = passed + LOOK;
            if memory() > limits.memory {
                return Err(Stop::Limit(format!(
                    "Bun took more than {} MiB of memory",
                    limits.memory >> 10
                )));
            }
            if is_interrupted() {
                return Err(Stop::Failed(io::ErrorKind::Interrupted.into()));
            }
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

type Text = io::Result<Vec<u8>>;

/// Reads one byte more than the limit at most.
fn reader(pipe: PipeReader, words: u64) -> io::Result<Receiver<Text>> {
    let (send, receive) = channel();
    std::thread::Builder::new().spawn(move || {
        let mut text = Vec::new();
        let read = pipe.take(words + 1).read_to_end(&mut text);
        send.send(read.map(|_| text))
    })?;
    Ok(receive)
}

fn received(pipe: &Receiver<Text>, words: u64) -> Result<Option<Vec<u8>>, Stop> {
    let text = match pipe.try_recv() {
        Ok(text) => text?,
        Err(TryRecvError::Empty) => return Ok(None),
        Err(TryRecvError::Disconnected) => {
            return Err(Stop::Failed(io::Error::other("a reader stopped")));
        }
    };
    if text.len() as u64 > words {
        return Err(Stop::Limit(format!(
            "Bun said more than {} MiB",
            words >> 20
        )));
    }
    Ok(Some(text))
}

/// In KiB, of the programs that this thread started. Zero where the system does not tell it.
fn memory() -> u64 {
    let below = std::fs::read_to_string("/proc/thread-self/children").unwrap_or_default();
    let of = |pid: &str| {
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let held = status
            .lines()
            .find_map(|line| line.strip_prefix("VmRSS:"))?;
        held.split_whitespace().next()?.parse::<u64>().ok()
    };
    below.split_whitespace().filter_map(of).sum()
}
