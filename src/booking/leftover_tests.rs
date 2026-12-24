//! A program that ends while a process that it left holds its output.
use super::{Hashing, output};
use std::io;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Far below the life of the processes that are left.
const SOON: Duration = Duration::from_secs(10);

fn shell(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    command
}

fn runs(pid: &str) -> bool {
    std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|words| !words.is_empty())
}

fn last_word(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.split_whitespace().last().unwrap_or_default().to_owned()
}

#[test]
fn a_left_process_of_the_group_is_stopped_and_the_first_program_counts() -> io::Result<()> {
    let begun = Instant::now();
    let out = Hashing::output(shell("echo report; echo trouble >&2; sleep 25 & echo $!; exit 3"))?;
    assert!(begun.elapsed() < SOON, "{:?}", begun.elapsed());
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.starts_with(b"report\n"));
    assert_eq!(out.stderr, b"trouble\n");
    let left = last_word(&out.stdout);
    std::thread::sleep(Duration::from_millis(200));
    assert!(!runs(&left), "{left} goes on");
    Ok(())
}

#[test]
fn a_left_process_that_writes_on_holds_the_run_only_for_seconds() -> io::Result<()> {
    let begun = Instant::now();
    let script = "(i=0; while [ $i -lt 100 ]; do echo more; sleep 0.2; i=$((i+1)); done) & echo report";
    let out = Hashing::output(shell(script))?;
    assert!(begun.elapsed() < SOON, "{:?}", begun.elapsed());
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(text.lines().any(|line| line == "report"), "{text}");
    Ok(())
}

#[test]
fn all_that_was_written_before_the_end_is_there() -> io::Result<()> {
    let script = "head -c 5000000 /dev/zero; head -c 3000000 /dev/zero >&2; sleep 25 & exit 0";
    let begun = Instant::now();
    let out = Hashing::output(shell(script))?;
    assert!(begun.elapsed() < SOON, "{:?}", begun.elapsed());
    assert_eq!((out.stdout.len(), out.stderr.len()), (5_000_000, 3_000_000));
    Ok(())
}

#[test]
fn a_left_process_with_a_group_of_its_own_is_no_longer_waited_for() -> io::Result<()> {
    let begun = Instant::now();
    let out = Hashing::output(shell("setsid sleep 25 & echo $!"))?;
    assert!(begun.elapsed() < SOON, "{:?}", begun.elapsed());
    let left = last_word(&out.stdout);
    Command::new("kill").arg(&left).status()?;
    Ok(())
}

#[test]
fn a_start_of_git_ends_when_a_hook_left_a_process_with_the_output() -> io::Result<()> {
    let begun = Instant::now();
    let script = "echo report; sleep 25 >&2 & echo $!; exit 4";
    let out = output(&mut shell(script), Stdio::null())?;
    assert!(begun.elapsed() < SOON, "{:?}", begun.elapsed());
    assert_eq!(out.status.code(), Some(4));
    assert!(out.stdout.starts_with(b"report\n"));
    Command::new("kill").arg(last_word(&out.stdout)).status()?;
    Ok(())
}
