use super::limit_tests::{Test, limited, shell, temp};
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
fn a_dear_reading_of_the_memory_waits_longer_and_a_cheap_one_misses_no_short_peak() {
    let pause = |micros| pause_after(Duration::from_micros(micros));
    assert_eq!(pause(5), Duration::from_millis(2));
    assert_eq!(pause(120), Duration::from_millis(6));
    assert_eq!(pause(30_000), Duration::from_millis(100));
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
#[test]
fn damaged_table_and_reused_pid_keep_only_the_live_reservations() -> Test {
    let s = schedule(temp());
    let first = s.acquire("one", jobs::TEST, None, Path::new(""))?;
    let other = s.acquire("two", jobs::TEST, None, Path::new(""))?;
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
    let second = s.acquire("one", jobs::TEST, None, Path::new(""))?;
    let third = s.acquire("two", jobs::TEST, None, Path::new(""))?;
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
        let out = Booking::unbooked(jobs::TEST, 1).measure(|b| {
            let mut cmd = Command::new("sh");
            cmd.args(["-c", &format!("echo ran; exit {code}")]);
            b.output(cmd).map_err(io)
        })?;
        assert_eq!(out.stdout, b"ran\n");
        assert_eq!(out.status.code(), Some(code));
    }
    Ok(())
}

/// A machine that is new for this run.
fn new(facts: Facts) -> Facts {
    facts
}

#[test]
fn a_first_test_run_on_a_used_machine_takes_only_the_free_memory_and_processors() -> Test {
    let gib = 1024 * 1024;
    let s = Scheduler {
        dir: temp(),
        facts: || {
            Ok(Facts {
                hard: 15 * 1024 * 1024,
                cpus: 4,
            })
        },
    };
    let cases: [(&str, Room, u64); 4] = [
        ("quiet", |facts| read(facts, 15, "0.30"), 4),
        ("busy", |facts| read(facts, 15, "2.50"), 1),
        ("tight", |facts| read(facts, 7, "0.30"), 1),
        ("unread", |facts| Facts { cpus: 1, ..facts }, 1),
    ];
    for (project, room, workers) in cases {
        let booking = s.acquire(project, jobs::TEST, Some(room), Path::new(""))?;
        assert_eq!(booking.workers, workers, "{project}");
        let most = booking.most.load(Ordering::Relaxed);
        assert_eq!(most, workers, "{project} may try more than is free");
        booking.finish(Cost::default())?;
    }

    let root = temp();
    for (group, limit, usage, stat) in [
        ("two", "memory.max", "memory.current", "inactive_file"),
        (
            "memory/one",
            "memory.limit_in_bytes",
            "memory.usage_in_bytes",
            "total_inactive_file",
        ),
    ] {
        let dir = root.join(group);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(limit), (8 * gib * 1024).to_string())?;
        fs::write(dir.join(usage), (5 * gib * 1024).to_string())?;
        fs::write(dir.join("memory.stat"), format!("{stat} {}\n", gib * 1024))?;
    }
    let facts = Facts {
        hard: 8 * gib,
        cpus: 4,
    };
    let meminfo = format!("MemAvailable: {} kB\n", 12 * gib);
    for group in ["0::/two\n", "4:memory:/one\n"] {
        let free = linux::free_of(facts, &meminfo, "1.49 9.0 9.0 1/2 3", group, &root)?;
        assert_eq!((free.hard, free.cpus), (4 * gib, 3), "{group}");
    }
    assert!(linux::free_of(facts, &meminfo, "busy", "0::/two\n", &root).is_err());
    fs::remove_dir_all(root)?;
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

fn read(facts: Facts, free_gib: u64, load: &str) -> Facts {
    let meminfo = format!("MemAvailable: {} kB\n", free_gib * 1024 * 1024);
    linux::free_of(
        facts,
        &meminfo,
        &format!("{load} 0.00"),
        "",
        Path::new("/none"),
    )
    .unwrap_or(Facts { cpus: 0, ..facts })
}

#[test]
fn a_first_test_run_gets_the_workers_that_free_memory_surely_holds() -> Test {
    let s = Scheduler {
        dir: temp(),
        facts: || {
            Ok(Facts {
                hard: 15 * 1024 * 1024,
                cpus: 4,
            })
        },
    };
    for (job, guesses, workers) in [
        (jobs::TEST, true, 4),
        (jobs::DART_TEST, true, 4),
        // An install books under the name of the tests too, and is never measured as one.
        (jobs::PY_TEST, false, 1),
    ] {
        let first = s.acquire("one", job, guesses.then_some(new as Room), Path::new(""))?;
        assert_eq!(first.workers, workers, "{job}");
        if !guesses {
            assert_eq!(first.booked, 512 * 1024);
        }
        // The guess is booked, so another job sees the memory as taken.
        if job == jobs::TEST {
            assert_eq!(first.booked, 7 * 1024 * 1024 + 128 * 1024);
            let beside = s.acquire("two", jobs::TEST, None, Path::new(""))?;
            assert_eq!((beside.workers, beside.booked), (1, 512 * 1024));
            beside.finish(Cost::default())?;
        }
        first.finish(Cost {
            shared: 1,
            worker: 2,
        })?;
        // What was measured counts from now on, not the guess.
        s.update(|table| {
            let record = &table.costs[&format!("one/{job}")];
            assert_eq!(
                (record.cost.shared, record.cost.worker, record.measured_at),
                (1, 2, workers)
            );
            Ok(())
        })?;
    }
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn a_first_test_run_tries_each_processor_and_goes_back_when_the_booked_memory_is_too_small() -> Test
{
    let s = Scheduler {
        dir: temp(),
        facts: || {
            Ok(Facts {
                hard: 14 * 1024 * 1024,
                cpus: 8,
            })
        },
    };
    let started = std::cell::RefCell::new(Vec::new());
    let command = |script: &'static str| {
        let started = &started;
        move |workers: u64| {
            started.borrow_mut().push(workers);
            let mut command = Command::new("sh");
            command
                .args(["-c", script])
                .env("WORKERS", workers.to_string());
            Ok(command)
        }
    };
    let light = s.acquire("light", jobs::TEST, Some(new), Path::new(""))?;
    assert_eq!(light.workers, 4);
    let out = light.output_of_tests(command("echo $WORKERS; exit 3"))??;
    assert_eq!((out.stdout, out.status.code()), (b"8\n".to_vec(), Some(3)));
    assert_eq!(started.take(), [8], "a failure of the tests is an answer");
    light.finish(Cost::default())?;

    let killed = s.acquire("killed", jobs::TEST, Some(new), Path::new(""))?;
    let out =
        killed.output_of_tests(command("test $WORKERS = 4 || kill -9 $$; echo $WORKERS"))??;
    assert_eq!(out.stdout, b"4\n");
    assert_eq!(started.take(), [8, 4]);
    killed.finish(Cost::default())?;

    let mut heavy = s.acquire("heavy", jobs::TEST, Some(new), Path::new(""))?;
    heavy.booked = 32 * 1024;
    // `tail` holds all that it has to print.
    let script = "test $WORKERS = 4 || head -c 200000000 /dev/zero | tail -c 200000000 | { sleep 20; cat; } | wc -c; echo $WORKERS";
    let out = heavy.output_of_tests(command(script))??;
    assert_eq!(out.stdout, b"4\n");
    let next = heavy.output_of_tests(command("echo $WORKERS"))??;
    assert_eq!(next.stdout, b"4\n");
    assert_eq!(started.take(), [8, 4, 4], "it was tried a second time");
    heavy.finish(Cost::default())?;

    let measured = s.acquire("light", jobs::TEST, Some(new), Path::new(""))?;
    let most = measured.most.load(Ordering::Relaxed);
    assert_eq!(most, measured.workers, "what was measured is no guess");
    measured.finish(Cost::default())?;
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn a_first_test_run_leaves_room_for_small_jobs_or_starts_with_one_worker() {
    let gib = |hard: u64, cpus| Facts {
        hard: hard * 1024 * 1024,
        cpus,
    };
    let workers = |facts, used| {
        let (cost, workers) = first_run(facts, true, used);
        assert_eq!(
            cost.worker > 0,
            workers > 1,
            "a guess is booked with its workers only"
        );
        workers
    };
    // The machine of GitHub, and one where another job holds 3 GiB.
    assert_eq!(workers(gib(15, 4), 0), 4);
    assert_eq!(workers(gib(15, 4), 3 * 1024 * 1024), 2);
    // One processor, and small machines.
    assert_eq!(workers(gib(15, 1), 0), 1);
    assert_eq!(workers(gib(12, 4), 0), 3);
    assert_eq!(workers(gib(7, 4), 0), 1);
    // The shared memory holds 32 by the guess, but only 19 workers as large as the largest measured.
    assert_eq!(workers(gib(64, 32), 0), 19);
}

#[test]
fn only_a_machine_that_is_new_for_each_run_is_free_as_a_whole() {
    let on = |ci: Option<&str>| is_new_machine(ci.map(std::ffi::OsStr::new));
    assert!(on(Some("true")) && on(Some("1")));
    assert!(!on(None) && !on(Some("")) && !on(Some("false")) && !on(Some("0")));
    let all = Facts {
        hard: u64::MAX,
        cpus: 4,
    };
    let seen = |ci: Option<&str>| room(ci.map(std::ffi::OsStr::new))(all).hard;
    assert_eq!(seen(Some("true")), u64::MAX);
    assert!(!cfg!(target_os = "linux") || seen(None) < u64::MAX);
}

#[test]
fn part_runs_can_only_raise_an_existing_record() -> Test {
    let s = schedule(temp());
    let mut part = s.acquire("one", jobs::TEST, None, Path::new(""))?;
    part.partial();
    let cost = Cost {
        shared: 0,
        worker: 200_000,
    };
    part.finish(cost)?;
    let full = s.acquire("one", jobs::TEST, None, Path::new(""))?;
    assert_eq!(full.workers, 1);
    s.update(|table| {
        assert!(table.costs.is_empty());
        Ok(())
    })?;
    full.finish(Cost {
        shared: 1,
        worker: 50_000,
    })?;
    let mut part = s.acquire("one", jobs::TEST, None, Path::new(""))?;
    part.partial();
    part.finish(cost)?;
    let last = s.acquire("one", jobs::TEST, None, Path::new(""))?;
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
    let b = s.acquire("one", jobs::TEST, None, Path::new(""))?;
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
    let second = s.acquire("two", jobs::TEST, None, Path::new(""))?;
    second.finish(Cost::default())?;
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn first_run_measures_a_child_and_smaller_runs_keep_the_highest_peak() -> Test {
    let s = schedule(temp());
    let first = s.acquire("one", jobs::TEST, None, Path::new(""))?;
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
    let next = s.acquire("one", jobs::TEST, None, Path::new(""))?;
    assert_eq!(next.workers, 4);
    let peak = s.update(|table| Ok(table.leases[&next.id].cost.worker))?;
    assert!(peak >= 16 * 1024, "{peak}");
    next.finish(Cost::default())?;
    let last = s.acquire("one", jobs::TEST, None, Path::new(""))?;
    s.update(|table| {
        assert_eq!(table.leases[&last.id].cost.worker, peak);
        Ok(())
    })?;
    last.finish(Cost {
        shared: 0,
        worker: 13 * 1024 * 1024,
    })?;
    let Err(e) = s.acquire("one", jobs::TEST, None, Path::new("")) else {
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
        let booking = s.acquire("one", jobs::TEST, None, Path::new(""))?;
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
        let b = s.acquire("one", jobs::TEST, None, Path::new(""))?;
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
    let b = s.acquire("one", jobs::TEST, None, Path::new(""))?;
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
    let b = s.acquire("one", jobs::TEST, None, Path::new(""))?;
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

#[test]
fn the_time_before_a_booked_start_is_no_silence_of_the_tool() -> Test {
    let s = schedule(temp());
    let mut booking = s.acquire("one", jobs::TEST, None, Path::new(""))?;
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
fn each_live_process_is_counted_once_and_named_once() -> Test {
    let s = schedule(temp());
    let held = [
        s.acquire("one", jobs::TEST, None, Path::new(""))?,
        s.acquire("one", jobs::TEST, None, Path::new(""))?,
        s.acquire("one", jobs::TEST, None, Path::new(""))?,
    ];
    let mut owner = Command::new("cat")
        .process_group(0)
        .stdin(Stdio::piped())
        .spawn()?;
    let pid = owner.id();
    let start = linux::leader_start(pid)?;
    s.update(|table| {
        for (lease, project) in table.leases.values_mut().zip(["first", "second", "third"]) {
            lease.owner = Process { pid, start };
            lease.project = project.into();
            lease.booked = 1;
        }
        let one = 512 * 1024;
        let (used, holders) = table.occupied(&s.dir)?;
        assert_eq!(
            used, one,
            "the whole process is compared with all its bookings"
        );
        assert_eq!(holders, [format!("first PID {pid} ({one} KiB)")]);
        for lease in table.leases.values_mut() {
            lease.booked = 1024 * 1024;
        }
        assert_eq!(table.occupied(&s.dir)?.0, 3 * 1024 * 1024);
        if let Some(lease) = table.leases.values_mut().next() {
            lease.finished = true;
            lease.groups = vec![pid];
            lease.starts = BTreeMap::from([(pid, start)]);
            lease.booked = 7;
        }
        let (used, holders) = table.occupied(&s.dir)?;
        assert_eq!(
            used,
            2 * 1024 * 1024 + 7,
            "a finished one keeps its booking"
        );
        assert_eq!(holders.len(), 1);
        Ok(())
    })?;
    drop(owner.stdin.take());
    assert!(owner.wait()?.success());
    for booking in held {
        booking.finish(Cost::default())?;
    }
    fs::remove_dir_all(s.dir)?;
    Ok(())
}

#[test]
fn a_waiting_job_leaves_the_table_as_it_is_while_it_polls() -> Test {
    use std::os::unix::fs::MetadataExt;
    let s = schedule(temp());
    let first = s.acquire("one", jobs::TEST, None, Path::new(""))?;
    s.update(|table| {
        let cost = Cost {
            shared: 0,
            worker: 9 * 1024 * 1024,
        };
        table.costs.insert(
            format!("two/{}", jobs::TEST),
            Record {
                cost,
                measured_at: 1,
            },
        );
        Ok(())
    })?;
    let path = s.dir.join(store::TABLE);
    let written = || fs::metadata(&path).map(|m| (m.ino(), m.mtime(), m.mtime_nsec()));
    let before = written()?;
    std::thread::scope(|scope| -> Test {
        let waiter = scope.spawn(|| {
            s.acquire("two", jobs::TEST, None, Path::new(""))?
                .finish(Cost::default())
                .map_err(io)
        });
        std::thread::sleep(Duration::from_millis(450));
        let after = written();
        let waited = !waiter.is_finished();
        first.finish(Cost::default())?;
        waiter.join().map_err(|_| "waiter failed")??;
        assert!(waited);
        assert_eq!(after?, before);
        Ok(())
    })?;
    fs::remove_file(s.dir.join(store::BACKUP))?;
    let before = written()?;
    s.update(|_| Ok(()))?;
    assert_eq!(written()?, before);
    assert!(
        s.dir.join(store::BACKUP).exists(),
        "a missing backup is made"
    );
    fs::remove_dir_all(s.dir)?;
    Ok(())
}
