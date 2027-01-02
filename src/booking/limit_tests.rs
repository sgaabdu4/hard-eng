use super::*;
use std::os::unix::process::ExitStatusExt;

pub(super) type Test = Result<(), Box<dyn std::error::Error>>;

pub(super) fn temp() -> PathBuf {
    std::env::temp_dir().join(format!("booking-{}-{}", std::process::id(), unique()))
}

fn runs(pid: u32) -> sys::Result<bool> {
    let id = nix::unistd::Pid::from_raw(i32::try_from(pid).map_err(sys::Error::other)?);
    let is_known = nix::sys::signal::kill(id, None).is_ok();
    Ok(is_known && (cfg!(target_os = "macos") || linux::runs(pid)?))
}

pub(super) fn limited(work: u64, silence: u64, whole: u64) -> Booking<'static> {
    let limits = limits::Limits {
        work: Duration::from_secs(work),
        silence: Duration::from_secs(silence),
        whole: Duration::from_secs(whole),
    };
    Booking {
        tools: Arc::default(),
        meter: Meter::new("js-test", limits),
        ..Booking::unbooked(jobs::TEST, 1)
    }
}

fn reached(result: sys::Result<Output>) -> Result<limits::Reached, Box<dyn std::error::Error>> {
    let error = result.err().ok_or("no limit was reached")?;
    let reached = error.get_ref().and_then(|inner| inner.downcast_ref());
    Ok(reached.cloned().ok_or_else(|| error.to_string())?)
}

pub(super) fn shell(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    command
}

#[test]
fn a_hanging_tool_is_stopped_with_its_children_and_a_quiet_short_one_is_not() -> Test {
    let slow = limited(60, 3, 60).output(shell("sleep 1; echo done"))?;
    assert_eq!(slow.stdout, b"done\n");
    let folder = temp();
    fs::create_dir_all(&folder)?;
    let mut command = shell("sleep 50 & echo $! > child; wait");
    command.current_dir(&folder);
    let told = reached(limited(60, 2, 60).output(command))?;
    assert_eq!(told.limit, limits::Limit::Silence);
    ends(&folder)
}

fn ends(folder: &Path) -> Test {
    let child: u32 = fs::read_to_string(folder.join("child"))?.trim().parse()?;
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while runs(child)? {
        assert!(std::time::Instant::now() < until, "the child still runs");
        std::thread::sleep(Duration::from_millis(20));
    }
    fs::remove_dir_all(folder)?;
    Ok(())
}

#[test]
fn work_in_another_group_counts_and_is_stopped_with_the_tool() -> Test {
    let folder = temp();
    fs::create_dir_all(&folder)?;
    let mut command = shell(
        "perl -MPOSIX -e 'alarm 25; setsid; exec @ARGV' sh -c 'echo $$ > child; while :; do :; done' & wait",
    );
    command.current_dir(&folder);
    let told = reached(limited(2, 60, 60).output(command))?;
    assert_eq!(told.limit, limits::Limit::Work);
    ends(&folder)
}

#[test]
fn a_tool_that_closed_its_output_still_has_a_limit() -> Test {
    let told = reached(limited(60, 2, 60).output(shell("exec >&- 2>&-; sleep 30")))?;
    assert_eq!(told.limit, limits::Limit::Silence);
    Ok(())
}

#[test]
fn an_interrupted_tool_gets_time_to_clean_up_after_its_leader_ended() -> Test {
    const CHILD: &str = "BOOKING_CLEAN_UP_DIR";
    if let Some(path) = std::env::var_os(CHILD) {
        let mut command = shell(
            "trap 'exit 0' TERM; (trap 'sleep 2; echo yes > cleaned; exit' TERM; echo ready > started; while :; do sleep 0.1; done) & wait",
        );
        command.current_dir(path);
        let result = limited(60, 60, 60).output(command);
        assert!(
            matches!(result, Err(ref e) if e.kind() == ErrorKind::Interrupted),
            "{result:?}"
        );
        return Ok(());
    }
    let folder = temp();
    fs::create_dir_all(&folder)?;
    let mut child = Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "booking::limit_tests::an_interrupted_tool_gets_time_to_clean_up_after_its_leader_ended",
        ])
        .env(CHILD, &folder)
        .spawn()?;
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while !folder.join("started").exists() {
        assert!(std::time::Instant::now() < until, "the tool did not start");
        std::thread::sleep(Duration::from_millis(5));
    }
    nix::sys::signal::kill(
        nix::unistd::Pid::from_raw(child.id().try_into()?),
        nix::sys::signal::Signal::SIGTERM,
    )?;
    assert!(child.wait()?.success());
    assert!(
        folder.join("cleaned").exists(),
        "the tool could not clean up"
    );
    fs::remove_dir_all(folder)?;
    Ok(())
}

#[test]
fn an_endless_loop_reaches_the_limit_of_work_that_all_starts_share() -> Test {
    let lease = limited(3, 60, 60);
    let part = shell("exec perl -e 'alarm 2; exec @ARGV' sh -c 'while :; do :; done'");
    assert_eq!(lease.output(part)?.status.signal(), Some(14));
    let told = reached(lease.output(shell("while :; do :; done")))?;
    assert_eq!(told.limit, limits::Limit::Work);
    assert!(told.used >= Some(Duration::from_secs(3)), "{told:?}");
    Ok(())
}

#[test]
fn a_process_that_left_the_group_and_holds_the_output_does_not_hold_the_job() -> Test {
    let begun = std::time::Instant::now();
    let out = limited(60, 2, 60).output(shell(
        "echo report; perl -MPOSIX -e 'setsid; exec @ARGV' sleep 60 & echo $! >&2; exit 0",
    ))?;
    // The case leaves its process behind on purpose, so it ends it itself: no test may leave one running.
    let left = String::from_utf8(out.stderr.clone())?.trim().to_owned();
    Command::new("kill").arg(&left).status()?;
    assert!(out.status.success(), "{:?}", out.status);
    assert_eq!(out.stdout, b"report\n");
    assert!(begun.elapsed() < Duration::from_secs(30));
    Ok(())
}

#[test]
fn a_tool_that_the_system_killed_is_told_with_its_memory_its_workers_and_the_failed_tests() -> Test
{
    let lease = limited(60, 60, 60);
    let ended = lease.output(shell(
        "echo '(fail) one > adds'; echo '(pass) two'; kill -9 $$",
    ))?;
    let told = killed("js-test", 4, 3 << 20, &ended).ok_or("not told")?;
    for part in [
        "js-test: signal 9 ended a tool",
        "4 worker(s)",
        "3072 MiB",
        "Next step: ",
        "failed before that: one > adds",
    ] {
        assert!(told.contains(part), "{part}: {told}");
    }
    assert!(!told.contains("two"), "{told}");
    let unknown = killed("js-test", 4, 0, &ended).ok_or("not told")?;
    assert!(!unknown.contains("MiB"), "{unknown}");
    let red = lease.output(shell("echo '(fail) one'; exit 1"))?;
    assert_eq!(killed("js-test", 4, 0, &red), None);
    Ok(())
}
