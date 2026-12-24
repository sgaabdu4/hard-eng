use super::*;

#[test]
fn costs_fit_the_container_or_run_alone_or_are_refused() {
    let facts = Facts {
        hard: 12 * 1024 * 1024,
        cpus: 8,
    };
    let cost = |g: u64| Cost {
        shared: 0,
        worker: g * 1024 * 1024,
    };
    assert_eq!(decide(facts, cost(1), 0), Decision::Start(6));
    assert_eq!(decide(facts, cost(9), 0), Decision::Alone);
    assert_eq!(decide(facts, cost(9), 1), Decision::Wait);
    assert_eq!(decide(facts, cost(13), 0), Decision::Refuse);
}
#[test]
fn arrivals_and_departures_match_an_enumerated_schedule() {
    let mut seed = 716923_u64;
    let mut draw = |bound| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 16) % bound
    };
    for size in [8, 12, 24, 64] {
        let hard = size * 1024 * 1024;
        let mut running: Vec<u64> = Vec::new();
        let mut pending = Vec::new();
        let mut ended = 0;
        let mut refused = 0;
        let mut comparisons = 0;
        for event in 0..20_000 {
            for _ in 0..draw(4) {
                if running.is_empty() {
                    break;
                }
                running.swap_remove(draw(running.len() as u64) as usize);
                ended += 1;
            }
            if event < 10_000 {
                let worker = 1 + draw(hard / 4);
                let shared = if draw(13) == 0 {
                    draw(2 * hard)
                } else {
                    draw(hard / 8)
                };
                pending.push((shared, worker, 1 + draw(16)));
            }
            pending.retain(|&(shared, worker, cpus)| {
                let used = running.iter().sum::<u64>();
                let need = |n| (512 * 1024).max((shared + n * worker) * 5 / 4 + 256 * 1024);
                let fits = (1..=cpus)
                    .rev()
                    .find(|n| (used + need(*n)) * 10 <= hard * 7);
                let expected = if shared + worker > hard {
                    Decision::Refuse
                } else if let Some(n) = fits {
                    Decision::Start(n)
                } else if running.is_empty() {
                    Decision::Alone
                } else {
                    Decision::Wait
                };
                let actual = decide(Facts { hard, cpus }, Cost { shared, worker }, used);
                assert_eq!(actual, expected, "{size} GiB, event {event}");
                comparisons += 1;
                match actual {
                    Decision::Wait => return true,
                    Decision::Refuse => refused += 1,
                    Decision::Alone => {
                        assert!(running.is_empty());
                        running.push(need(1).min(hard));
                    }
                    Decision::Start(n) => {
                        running.push(need(n));
                        assert!(running.iter().sum::<u64>() * 10 <= hard * 7);
                    }
                }
                false
            });
            if event >= 10_000 && running.is_empty() && pending.is_empty() {
                break;
            }
        }
        assert!(running.is_empty() && pending.is_empty());
        assert_eq!(ended + refused, 10_000);
        println!("{size} GiB: {comparisons} decisions, {ended} ended, {refused} refused");
    }
}

type Test = Result<(), Box<dyn std::error::Error>>;

fn schedule(dir: PathBuf) -> Scheduler {
    Scheduler {
        dir,
        facts: || {
            Ok(Facts {
                hard: 12 * 1024 * 1024,
                cpus: 4,
            })
        },
    }
}
fn temp() -> PathBuf {
    std::env::temp_dir().join(format!("booking-{}-{}", std::process::id(), unique()))
}

#[test]
fn damaged_table_and_reused_pid_keep_only_the_live_reservations() -> Test {
    let s = schedule(temp());
    let first = s.acquire("one", jobs::TEST)?;
    let other = s.acquire("two", jobs::TEST)?;
    s.update(|t| {
        assert_eq!(t.leases.len(), 2);
        let old = t
            .leases
            .get_mut(&first.id)
            .ok_or_else(|| sys::Error::other("missing lease"))?;
        old.owner.start += 1;
        Ok(())
    })?;
    fs::write(s.dir.join("table.json"), b"{")?;
    fs::write(s.dir.join("writing"), b"half written")?;
    let second = s.acquire("one", jobs::TEST)?;
    let third = s.acquire("two", jobs::TEST)?;
    s.update(|t| {
        assert!(!t.leases.contains_key(&first.id));
        assert!(t.leases.contains_key(&other.id));
        assert_eq!(t.leases.len(), 3);
        assert!(t.leases.values().map(|l| l.booked).sum::<u64>() <= 12 * 1024 * 1024 * 7 / 10);
        Ok(())
    })?;
    for b in [second, third, other] {
        b.finish(Cost::default())?;
    }
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn an_unbooked_tool_runs_and_keeps_its_own_result() -> Test {
    for code in [0, 17] {
        let out = Booking::unbooked(jobs::TEST).measure(|b| {
            let mut cmd = Command::new("sh");
            cmd.args(["-c", &format!("echo ran; exit {code}")]);
            b.output(cmd).map_err(io)
        })?;
        assert_eq!(out.stdout, b"ran\n");
        assert_eq!(out.status.code(), Some(code));
    }
    Ok(())
}

#[test]
fn part_runs_can_only_raise_an_existing_record() -> Test {
    let s = schedule(temp());
    let mut part = s.acquire("one", jobs::TEST)?;
    part.partial();
    let cost = Cost {
        shared: 0,
        worker: 200_000,
    };
    part.finish(cost)?;
    let full = s.acquire("one", jobs::TEST)?;
    assert_eq!(full.workers, 1);
    s.update(|table| {
        assert!(table.costs.is_empty());
        Ok(())
    })?;
    full.finish(Cost {
        shared: 1,
        worker: 50_000,
    })?;
    let mut part = s.acquire("one", jobs::TEST)?;
    part.partial();
    part.finish(cost)?;
    let last = s.acquire("one", jobs::TEST)?;
    s.update(|table| {
        let lease = &table.leases[&last.id];
        assert_eq!(lease.cost.worker, cost.worker);
        assert_eq!(lease.cost.shared, 1);
        assert_eq!(table.costs[&last.key].measured_at, 4);
        Ok(())
    })?;
    last.finish(Cost::default())?;
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn a_live_overrun_changes_the_next_decision_before_the_job_finishes() -> Test {
    let s = schedule(temp());
    let b = s.acquire("one", jobs::TEST)?;
    let mut held = 524_288;
    Booking::correct(&s, &b.id, 7_000_000, &mut held)?;
    let facts = (s.facts)()?;
    s.update(|table| {
        let (used, _) = table.occupied(&s.dir)?;
        assert_eq!(used, 9_012_144);
        assert_eq!(decide(facts, Cost::default(), used), Decision::Wait);
        Ok(())
    })?;
    b.finish(Cost::default())?;
    let second = s.acquire("two", jobs::TEST)?;
    second.finish(Cost::default())?;
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn first_run_measures_a_child_and_smaller_runs_keep_the_highest_peak() -> Test {
    let s = schedule(temp());
    let first = s.acquire("one", jobs::TEST)?;
    assert_eq!(first.workers, 1);
    first.measure(|b| {
        let mut cmd = Command::new("python3");
        cmd.args([
            "-c",
            "import time; buf=bytearray(16*1024*1024); time.sleep(.12)",
        ]);
        let output = b.output(cmd).map_err(io)?;
        assert!(output.status.success());
        Ok(())
    })?;
    let next = s.acquire("one", jobs::TEST)?;
    assert_eq!(next.workers, 4);
    let peak = s.update(|table| Ok(table.leases[&next.id].cost.worker))?;
    assert!(peak >= 16 * 1024, "{peak}");
    next.finish(Cost::default())?;
    let last = s.acquire("one", jobs::TEST)?;
    s.update(|table| {
        assert_eq!(table.leases[&last.id].cost.worker, peak);
        Ok(())
    })?;
    last.finish(Cost {
        shared: 0,
        worker: 13 * 1024 * 1024,
    })?;
    let Err(e) = s.acquire("one", jobs::TEST) else {
        return Err("accepted impossible job".into());
    };
    for word in ["refused", "13631488", "12582912"] {
        assert!(e.0.contains(word), "{e}");
    }
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn two_processes_contend_and_an_orphan_keeps_the_winning_lease() -> Test {
    use std::io::{BufRead, BufReader, Write};
    const CHILD: &str = "BOOKING_TEST_DIR";
    if let Some(path) = std::env::var_os(CHILD) {
        let s = schedule(path.into());
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        let booking = s.acquire("one", jobs::TEST)?;
        let mut cmd = Command::new("sh");
        cmd.current_dir(&s.dir)
            .args(["-c", "(echo ready > started; cat < release) & wait"]);
        let out = booking.output(cmd)?;
        assert!(out.status.success());
        booking.finish(Cost::default())?;
        return Ok(());
    }
    let s = schedule(temp());
    s.update(|table| {
        table.costs.insert(
            format!("one/{}", jobs::TEST),
            Record {
                cost: Cost {
                    shared: 0,
                    worker: 6 * 1024 * 1024,
                },
                measured_at: 1,
            },
        );
        Ok(())
    })?;
    assert!(
        Command::new("mkfifo")
            .arg(s.dir.join("release"))
            .status()?
            .success()
    );
    let spawn = || {
        Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "booking::tests::two_processes_contend_and_an_orphan_keeps_the_winning_lease",
                "--nocapture",
            ])
            .env(CHILD, &s.dir)
            .env("HARD_ENG_STATS", "1")
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
    };
    let mut a = spawn()?;
    let mut b = spawn()?;
    for child in [&mut a, &mut b] {
        writeln!(child.stdin.take().ok_or("stdin")?, "go")?;
    }
    let first = |child: &mut std::process::Child| -> Result<_, Box<dyn std::error::Error>> {
        let mut reader = BufReader::new(child.stderr.take().ok_or("stderr")?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        Ok((line, reader))
    };
    let (mut one, mut read_a) = first(&mut a)?;
    let (mut two, mut read_b) = first(&mut b)?;
    if two.contains("starts") {
        std::mem::swap(&mut a, &mut b);
        std::mem::swap(&mut one, &mut two);
        std::mem::swap(&mut read_a, &mut read_b);
    }
    assert!(
        one.contains("starts")
            && two.contains("waits")
            && two.contains(&format!("one PID {}", a.id())),
        "{one} {two}"
    );
    let wait = || -> Test {
        let time = std::time::Instant::now();
        while !s.dir.join("started").exists() {
            if time.elapsed() > Duration::from_secs(10) {
                return Err("tool did not start".into());
            }
            std::thread::yield_now();
        }
        Ok(())
    };
    wait()?;
    s.update(|t| {
        assert_eq!(t.leases.len(), 1);
        assert_eq!(t.leases.values().next().map(|l| l.groups.len()), Some(1));
        Ok(())
    })?;
    a.kill()?;
    a.wait()?;
    fs::write(s.dir.join("table.json"), "interrupted")?;
    std::thread::sleep(Duration::from_millis(250));
    s.update(|t| {
        assert_eq!(t.leases.len(), 1);
        assert_eq!(t.leases.values().next().map(|l| l.owner.pid), Some(a.id()));
        Ok(())
    })?;
    fs::write(s.dir.join("release"), "done")?;
    let mut line = String::new();
    while !line.contains("starts") {
        if read_b.read_line(&mut line)? == 0 {
            return Err("waiter did not start".into());
        }
    }
    fs::write(s.dir.join("release"), "done")?;
    assert!(b.wait()?.success());
    s.update(|t| {
        assert!(t.leases.is_empty());
        Ok(())
    })?;
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn interrupting_the_controller_reaps_the_tool_and_ends_the_lease() -> Test {
    use nix::sys::signal::{Signal, kill};
    use nix::unistd::Pid;
    const CHILD: &str = "BOOKING_INTERRUPT_DIR";
    if let Some(path) = std::env::var_os(CHILD) {
        let s = schedule(path.into());
        let b = s.acquire("one", jobs::TEST)?;
        b.measure(|lease| {
            let mut cmd = Command::new("sh");
            cmd.current_dir(&s.dir)
                .args(["-c", "echo ready > started; exec sleep 5"]);
            let result = lease.output(cmd);
            assert!(
                matches!(result,Err(ref e) if e.kind()==ErrorKind::Interrupted),
                "{result:?}"
            );
            Ok(())
        })?;
        return Ok(());
    }
    let s = schedule(temp());
    let mut child = Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "booking::tests::interrupting_the_controller_reaps_the_tool_and_ends_the_lease",
        ])
        .env(CHILD, &s.dir)
        .spawn()?;
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while !s.dir.join("started").exists() {
        if std::time::Instant::now() > until || child.try_wait()?.is_some() {
            return Err("no running child".into());
        }
        std::thread::yield_now();
    }
    kill(Pid::from_raw(child.id().try_into()?), Signal::SIGINT)?;
    assert!(child.wait()?.success());
    s.update(|table| {
        assert!(table.leases.is_empty());
        Ok(())
    })?;
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn the_spawning_thread_waits_while_other_workers_exit() -> Test {
    let s = schedule(temp());
    let b = s.acquire("one", jobs::TEST)?;
    let mut cmd = Command::new("sh");
    cmd.current_dir(&s.dir).args([
        "-c",
        "echo ready > started; read line < release; echo \"$line\"",
    ]);
    assert!(
        Command::new("mkfifo")
            .arg(s.dir.join("release"))
            .status()?
            .success()
    );
    let mut release = File::options()
        .read(true)
        .write(true)
        .open(s.dir.join("release"))?;
    std::thread::scope(|scope| -> Test {
        let worker = scope.spawn(|| b.output(cmd));
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while !s.dir.join("started").exists() {
            if std::time::Instant::now() > until {
                return Err("tool did not start".into());
            }
            std::thread::yield_now();
        }
        for _ in 0..8 {
            scope.spawn(|| ()).join().map_err(|_| "worker failed")?;
        }
        std::io::Write::write_all(&mut release, b"finished\n")?;
        let output = worker.join().map_err(|_| "spawner failed")??;
        assert!(output.status.success());
        assert_eq!(output.stdout, b"finished\n");
        Ok(())
    })?;
    b.finish(Cost::default())?;
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn a_different_group_with_the_same_id_cannot_keep_a_finished_lease() -> Test {
    let s = schedule(temp());
    let b = s.acquire("one", jobs::TEST)?;
    let mut tool = Command::new("cat")
        .process_group(0)
        .stdin(Stdio::piped())
        .spawn()?;
    let group = tool.id();
    let released = s.update(|table| {
        let lease = table
            .leases
            .get_mut(&b.id)
            .ok_or_else(|| sys::Error::other("lease"))?;
        lease.groups.push(group);
        lease.finished = true;
        let mut row = serde_json::to_value(&*lease)?;
        row["starts"] = serde_json::json!({(group.to_string()):1});
        *lease = serde_json::from_value(row)?;
        table.occupied(&s.dir)?;
        Ok(table.leases.is_empty())
    })?;
    assert!(tool.wait()?.success());
    fs::remove_dir_all(s.dir)?;
    assert!(released);
    Ok(())
}

#[test]
fn a_nested_group_uses_the_lowest_parent_ceiling_or_system_ram() -> Test {
    let root = temp();
    fs::create_dir_all(root.join("outer/inner"))?;
    fs::write(root.join("memory.max"), "max\n")?;
    fs::write(root.join("outer/memory.max"), "1073741824")?;
    fs::write(root.join("outer/inner/memory.max"), "2147483648")?;
    let group = "0::/outer/inner\n";
    assert_eq!(linux::hard_limit(4194304, group, &root)?, 1048576);
    assert_eq!(linux::hard_limit(524288, group, &root)?, 524288);
    fs::write(root.join("outer/memory.max"), "broken")?;
    assert!(linux::hard_limit(4194304, group, &root).is_err());
    fs::create_dir_all(root.join("memory/child"))?;
    fs::write(root.join("memory/child/memory.limit_in_bytes"), "536870912")?;
    assert_eq!(
        linux::hard_limit(4194304, "2:memory:/child", &root)?,
        524288
    );
    fs::remove_dir_all(root)?;
    Ok(())
}

fn limited(work: u64, silence: u64, whole: u64) -> Booking<'static> {
    let limits = limits::Limits {
        work: Duration::from_secs(work),
        silence: Duration::from_secs(silence),
        whole: Duration::from_secs(whole),
    };
    Booking {
        meter: Meter::new("js-test", limits),
        ..Booking::unbooked(jobs::TEST)
    }
}

fn reached(result: sys::Result<Output>) -> Result<limits::Reached, Box<dyn std::error::Error>> {
    let error = result.err().ok_or("no limit was reached")?;
    let reached = error.get_ref().and_then(|inner| inner.downcast_ref());
    Ok(reached.cloned().ok_or_else(|| error.to_string())?)
}

fn shell(script: &str) -> Command {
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
    while linux::runs(child)? {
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
    let mut command =
        shell("setsid timeout 25 sh -c 'echo $$ > child; while :; do :; done' & wait");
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
fn the_time_before_a_booked_start_is_no_silence_of_the_tool() -> Test {
    let s = schedule(temp());
    let mut booking = s.acquire("one", jobs::TEST)?;
    booking.meter = limited(60, 2, 60).meter;
    let out = booking.measure(|lease| {
        std::thread::sleep(Duration::from_millis(1500));
        lease.output(shell("sleep 1.3; echo done")).map_err(io)
    })?;
    assert_eq!(out.stdout, b"done\n");
    fs::remove_dir_all(s.dir)?;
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
            "booking::tests::an_interrupted_tool_gets_time_to_clean_up_after_its_leader_ended",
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
    let part = shell("exec timeout 2 sh -c 'while :; do :; done'");
    assert_eq!(lease.output(part)?.status.code(), Some(124));
    let told = reached(lease.output(shell("while :; do :; done")))?;
    assert_eq!(told.limit, limits::Limit::Work);
    assert!(told.used >= Some(Duration::from_secs(3)), "{told:?}");
    Ok(())
}

#[test]
fn a_process_that_left_the_group_and_holds_the_output_does_not_hold_the_job() -> Test {
    let begun = std::time::Instant::now();
    let told = reached(limited(60, 2, 60).output(shell("setsid sleep 15 & exit 0")))?;
    assert_eq!(told.limit, limits::Limit::Silence);
    assert!(begun.elapsed() < Duration::from_secs(10));
    Ok(())
}
