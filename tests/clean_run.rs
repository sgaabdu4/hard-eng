#![cfg(target_os = "linux")]
mod scratch;
mod ws;

use nix::sys::signal::{Signal, kill, killpg};
use nix::unistd::Pid;
use std::error::Error;
use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};
use ws::{Repo, git, ready, text};

type Tested = Result<(), Box<dyn Error>>;

/// A test that starts one process beside itself and one in a session of its own, and then hangs.
const HANGS: &str = r#"
test("hangs", async () => {
  const beside = Bun.spawn(["sleep", "600"]);
  const apart = Bun.spawn(["setsid", "sleep", "601"]);
  await Bun.write(process.env.TMPDIR + "/started", `${beside.pid} ${apart.pid} .`);
  await Bun.sleep(600_000);
}, 700_000);
"#;

struct Killed {
    repo: Repo,
    temp: PathBuf,
    run: Child,
    beside: i32,
    apart: i32,
}

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.run.kill();
        let _ = self.run.wait();
        for pid in [self.beside, self.apart] {
            if command_line(pid).starts_with("sleep") {
                let _ = kill(Pid::from_raw(pid), Signal::SIGKILL);
            }
        }
    }
}

fn command_line(pid: i32) -> String {
    fs::read_to_string(format!("/proc/{pid}/cmdline")).unwrap_or_default()
}

fn runs(pid: i32) -> bool {
    !command_line(pid).is_empty()
}

fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> Result<T, Box<dyn Error>> {
    let end = Instant::now() + Duration::from_secs(60);
    while Instant::now() < end {
        if let Some(found) = look() {
            return Ok(found);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(format!("{what} did not come").into())
}

/// A folder that the run gave a test, with a name short enough for the socket of a browser.
const SHORT: &str = "he-abcde";

/// A `verify` whose test has started its two processes and hangs.
fn hanging(name: &str) -> Result<Killed, Box<dyn Error>> {
    let repo = ready(name)?;
    repo.append("packages/shared/src/money.test.ts", HANGS)?;
    let temp = repo.xdg.with_file_name("tmp");
    fs::create_dir(&temp)?;
    repo.run_with_env("check", &[("TMPDIR", hard_eng::git::path_text(&temp)?)])?;
    let run = ws::command::program()?
        .args(["verify", "--base", &repo.base])
        .env("XDG_DATA_HOME", &repo.xdg)
        .env("TMPDIR", &temp)
        .current_dir(&repo.root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let mut killed = Killed {
        repo,
        temp,
        run,
        beside: 0,
        apart: 0,
    };
    let started = find_started(&killed.temp)?;
    let mut pids = started.split(' ').map(str::parse);
    killed.beside = pids.next().ok_or("no process")??;
    killed.apart = pids.next().ok_or("no process")??;
    let sleeps = |pid| command_line(pid).starts_with("sleep");
    wait_for("the start of both processes", || {
        (sleeps(killed.beside) && sleeps(killed.apart)).then_some(())
    })?;
    let id = hard_eng::work::unique();
    let folder = format!("hard-eng-reports-{}-{id}", killed.run.id());
    let folder = killed.temp.join(folder);
    fs::create_dir_all(folder.join("work"))?;
    fs::create_dir(killed.temp.join(SHORT))?;
    std::os::unix::fs::symlink(SHORT, folder.join("short"))?;
    Ok(killed)
}

fn find_started(temp: &Path) -> Result<String, Box<dyn Error>> {
    let file = temp.join("started");
    wait_for("the test", || {
        fs::read_to_string(&file)
            .ok()
            .filter(|text| text.ends_with('.'))
    })
}

fn left(temp: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(temp)? {
        let name = hard_eng::git::shown(Path::new(&entry?.file_name()));
        if name.starts_with("hard-eng-") || name == SHORT {
            names.push(name);
        }
    }
    Ok(names)
}

fn check(repo: &Repo, temp: &Path) -> Tested {
    let out = repo.run_with_env("check", &[("TMPDIR", hard_eng::git::path_text(temp)?)])?;
    let said = text(&out.stderr);
    assert!(!said.contains("Nothing was checked"), "{said}");
    Ok(())
}

#[test]
fn the_next_start_ends_the_processes_and_removes_the_folders_of_a_killed_run() -> Tested {
    let mut killed = hanging("clean-killed")?;
    killed.run.kill()?;
    killed.run.wait()?;
    assert!(runs(killed.beside), "the case needs a process that stays");
    assert!(!left(&killed.temp)?.is_empty());
    check(&killed.repo, &killed.temp)?;
    wait_for("the end of the process", || {
        (!runs(killed.beside)).then_some(())
    })?;
    assert_eq!(left(&killed.temp)?, Vec::<String>::new());
    assert!(
        runs(killed.apart),
        "a process in a session of its own is not ours to end"
    );
    Ok(())
}

#[test]
fn a_run_that_still_works_keeps_its_processes_and_folders() -> Tested {
    let killed = hanging("clean-live")?;
    let before = left(&killed.temp)?;
    assert!(!before.is_empty());
    check(&killed.repo, &killed.temp)?;
    assert!(runs(killed.beside) && runs(killed.apart));
    assert_eq!(left(&killed.temp)?, before);
    Ok(())
}

/// A process ID that no system gives. The ID of an ended program can soon belong to a new one.
const ENDED: i32 = i32::MAX;

#[test]
fn a_checkout_of_a_killed_run_leaves_the_folder_and_the_list_of_git() -> Tested {
    let repo = ready("clean-checkout")?;
    repo.append("packages/shared/src/money.ts", "\nexport const more = 1;\n")?;
    let temp = repo.xdg.with_file_name("tmp");
    let id = hard_eng::work::unique();
    let folder = temp.join(format!("hard-eng-commit-{}-{id}", ENDED));
    let tree = folder.join("tree");
    let persons = repo.xdg.with_file_name("persons");
    fs::create_dir_all(&folder)?;
    for path in [&tree, &persons] {
        let path = hard_eng::git::path_text(path)?;
        git(&repo.root, &["worktree", "add", "-q", "--detach", path])?;
    }
    fs::rename(&persons, repo.xdg.with_file_name("away"))?;
    check(&repo, &temp)?;
    assert!(!folder.exists());
    let listed = git(&repo.root, &["worktree", "list", "--porcelain"])?;
    assert!(!listed.contains("hard-eng-commit"), "{listed}");
    assert!(listed.contains("/persons"), "{listed}");
    let before = repo.records(&["js-format"])?.len();
    repo.run("check")?;
    assert_eq!((before, repo.records(&["js-format"])?.len()), (1, 1));
    Ok(())
}

#[test]
fn a_folder_that_is_not_surely_of_a_killed_run_stays() -> Tested {
    let repo = ready("clean-stays")?;
    let temp = repo.xdg.with_file_name("tmp");
    let (dead, id) = (ENDED, hard_eng::work::unique());
    let names = [
        format!("hard-eng-reports-{}-{id}", std::process::id()),
        format!("hard-eng-reports-{dead}"),
        format!("hard-eng-reports-{dead}-2026"),
        format!("hard-eng-reports-{dead}-{id}-old"),
        format!("hard-eng-notes-{id}"),
        format!("my-hard-eng-reports-{dead}-{id}"),
        format!("other-{dead}-{id}"),
        format!("hard-eng-locked-{dead}-{id}"),
        format!("hard-eng-link-{dead}-{id}"),
    ];
    let (link, folders) = names.split_last().ok_or("no names")?;
    for name in folders {
        fs::create_dir_all(temp.join(name).join("work"))?;
    }
    let target = repo.xdg.with_file_name("target");
    fs::create_dir_all(target.join("work"))?;
    symlink(&target, temp.join(link))?;
    let locked = folders.last().ok_or("no names")?;
    let lock = File::open(temp.join(locked))?;
    lock.try_lock()?;
    check(&repo, &temp)?;
    let lost: Vec<_> = names
        .iter()
        .filter(|name| !temp.join(name).join("work").exists())
        .collect();
    assert!(lost.is_empty(), "{lost:?} are removed");
    drop(lock);
    check(&repo, &temp)?;
    assert!(!temp.join(locked).exists());
    Ok(())
}

#[test]
fn only_a_process_that_names_a_killed_run_and_its_session_is_ended() -> Tested {
    let repo = ready("clean-marks")?;
    let temp = repo.xdg.with_file_name("tmp");
    let session = nix::unistd::getsid(None)?;
    let record = |run: i32| format!("hard-eng-run-{run}-{}", hard_eng::work::unique());
    let (killed, live, ended_by_itself) = (
        record(ENDED),
        record(std::process::id().try_into()?),
        record(ENDED),
    );
    let locked = record(ENDED);
    for folder in [&killed, &live, &locked] {
        fs::create_dir_all(temp.join(folder))?;
    }
    let lock = File::open(temp.join(&locked))?;
    lock.try_lock()?;
    let marks = [
        format!("{live} {session}"),
        format!("{locked} {session}"),
        format!("{ended_by_itself} {session}"),
        format!("{killed} 1"),
        format!("{killed} {session} more"),
        killed.clone(),
        String::new(),
        format!("{killed} {session}"),
    ];
    let mut others = Vec::new();
    for mark in &marks {
        let other = Command::new("sleep")
            .arg("600")
            .env("HARD_ENG_RUN", mark)
            .process_group(0)
            .spawn()?;
        others.push(other);
    }
    let checked = check(&repo, &temp);
    let mut gone = Vec::new();
    for (other, mark) in others.iter_mut().zip(&marks) {
        if other.try_wait()?.is_some() {
            gone.push(mark);
        }
        let _ = killpg(Pid::from_raw(other.id().try_into()?), Signal::SIGKILL);
        other.wait()?;
    }
    checked?;
    assert_eq!(gone, [&format!("{killed} {session}")]);
    Ok(())
}

/// #2180: a process that the tests start and leave in the group of their tool is ended when the tool ends, and named.
#[test]
fn a_process_that_the_tests_leave_in_their_group_is_ended_after_the_run() -> Tested {
    let repo = ready("clean-group")?;
    let temp = repo.xdg.with_file_name("tmp");
    fs::create_dir(&temp)?;
    let starts = r#"
test("starts a helper", () => {
  const helper = Bun.spawn(["bash", "-c", "sleep 603 >/dev/null 2>&1 & echo -n $! > $TMPDIR/helper"], { stdout: "ignore", stderr: "ignore" });
  return helper.exited.then(() => undefined);
});
"#;
    repo.append("packages/shared/src/money.test.ts", starts)?;
    let out = repo.run_with_env("verify", &[("TMPDIR", hard_eng::git::path_text(&temp)?)])?;
    let helper = fs::read_to_string(temp.join("helper"))?.parse()?;
    let after = runs(helper);
    if after {
        kill(Pid::from_raw(helper), Signal::SIGKILL)?;
    }
    let said = text(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(!after, "the helper of the tests still runs after verify");
    assert!(
        said.contains("left processes of its own running; they were ended."),
        "{said}"
    );
    Ok(())
}

/// #2180: a helper that the tests move to a group of its own is still of the run's session, so the end of the run ends it.
/// One that opens a session of its own is a daemon that other runs can use: it stays, and is named.
#[test]
fn what_the_tests_leave_in_the_session_is_ended_and_a_daemon_is_named() -> Tested {
    let repo = ready("clean-ended")?;
    let temp = repo.xdg.with_file_name("tmp");
    fs::create_dir(&temp)?;
    let starts = r#"
test("starts a helper", () => {
  const helper = Bun.spawn(["bash", "-c", "set -m; sleep 602 >/dev/null 2>&1 & echo -n $! > $TMPDIR/helper"], { stdout: "ignore", stderr: "ignore" });
  return helper.exited.then(() => undefined);
});
test("starts a daemon", () => {
  const daemon = Bun.spawn(["bash", "-c", "perl -MPOSIX -e 'setsid; exec @ARGV' sleep 604 >/dev/null 2>&1 & echo -n $! > $TMPDIR/daemon"], { stdout: "ignore", stderr: "ignore" });
  return daemon.exited.then(() => undefined);
});
"#;
    repo.append("packages/shared/src/money.test.ts", starts)?;
    let out = repo.run_with_env("verify", &[("TMPDIR", hard_eng::git::path_text(&temp)?)])?;
    let helper = fs::read_to_string(temp.join("helper"))?.parse()?;
    let daemon: i32 = fs::read_to_string(temp.join("daemon"))?.parse()?;
    let (helper_runs, daemon_runs) = (runs(helper), runs(daemon));
    for (pid, lives) in [(helper, helper_runs), (daemon, daemon_runs)] {
        if lives {
            kill(Pid::from_raw(pid), Signal::SIGKILL)?;
        }
    }
    let said = text(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(
        !helper_runs,
        "a helper of the tests still runs after verify"
    );
    assert!(daemon_runs, "a daemon in a session of its own was ended");
    assert!(
        said.contains(&format!("which were ended: sleep ({helper})")),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "because other runs can use them: sleep ({daemon})"
        )),
        "{said}"
    );
    assert_eq!(left(&temp)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_leftover_that_makes_git_hang_holds_the_next_start_only_for_seconds() -> Tested {
    let repo = ready("clean-hostile")?;
    let top = repo.xdg.with_file_name("hostile");
    let temp = repo.xdg.with_file_name("tmp");
    let id = hard_eng::work::unique();
    let folder = temp.join(format!("hard-eng-commit-{}-{id}", ENDED));
    let tree = folder.join("tree");
    fs::create_dir_all(&tree)?;
    fs::create_dir_all(&top)?;
    let (other, pipe) = (top.join("other.git"), top.join("pipe"));
    let other_text = hard_eng::git::path_text(&other)?;
    git(&repo.root, &["init", "-q", "--bare", other_text])?;
    assert!(Command::new("mkfifo").arg(&pipe).status()?.success());
    let pipe = hard_eng::git::path_text(&pipe)?;
    git(&other, &["config", "-f", "config", "include.path", pipe])?;
    fs::write(tree.join(".git"), format!("gitdir: {other_text}\n"))?;
    let mut run = ws::command::program()?
        .args(["format", "--base", &repo.base])
        .env("XDG_DATA_HOME", &repo.xdg)
        .env("TMPDIR", &temp)
        .current_dir(&repo.root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let done = wait_for("the end of the next start", || {
        run.try_wait().ok().flatten()
    });
    run.kill()?;
    run.wait()?;
    for entry in fs::read_dir("/proc")?.flatten() {
        if fs::read_link(entry.path().join("cwd")).is_ok_and(|cwd| cwd.starts_with(&tree))
            && let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse().ok())
        {
            kill(Pid::from_raw(pid), Signal::SIGKILL)?;
        }
    }
    done?;
    assert!(!folder.exists(), "the folder of the killed run stays");
    Ok(())
}

#[test]
fn a_link_in_a_folder_of_a_killed_run_is_not_followed() -> Tested {
    let repo = ready("clean-link")?;
    let temp = repo.xdg.with_file_name("tmp");
    let id = hard_eng::work::unique();
    let folder = temp.join(format!("hard-eng-reports-{}-{id}", ENDED));
    fs::create_dir_all(&folder)?;
    let persons = repo.xdg.with_file_name("persons");
    let path = hard_eng::git::path_text(&persons)?;
    git(&repo.root, &["worktree", "add", "-q", "--detach", path])?;
    fs::write(persons.join("work"), "not saved")?;
    symlink(&persons, folder.join("tree"))?;
    check(&repo, &temp)?;
    assert!(!folder.exists());
    assert_eq!(fs::read_to_string(persons.join("work"))?, "not saved");
    let listed = git(&repo.root, &["worktree", "list", "--porcelain"])?;
    assert!(listed.contains("/persons"), "{listed}");
    Ok(())
}

/// Its leader and one process of its group go on after the signal to stop.
const DEAF: &str = r#"
test("goes on", async () => {
  process.on("SIGTERM", () => {});
  const beside = Bun.spawn(["bash", "-c", "trap '' TERM; exec sleep 60"]);
  await Bun.write(process.env.TMPDIR + "/started", `${process.pid} ${beside.pid} .`);
  await Bun.sleep(60_000);
}, 700_000);
"#;

const TIDY: &str = r#"
test("cleans up", async () => {
  process.on("SIGTERM", async () => {
    await Bun.sleep(2_000);
    await Bun.write(process.env.TMPDIR + "/cleaned", "yes");
    process.exit(0);
  });
  await Bun.write(process.env.TMPDIR + "/started", `${process.pid} .`);
  await Bun.sleep(60_000);
}, 700_000);
"#;

/// One signal to a `verify` whose test has started: what is left of the run, and how long it took.
fn interrupted(name: &str, test: &str) -> Result<(Repo, PathBuf, Duration), Box<dyn Error>> {
    let repo = ready(name)?;
    repo.append("packages/shared/src/money.test.ts", test)?;
    let temp = repo.xdg.with_file_name("tmp");
    fs::create_dir(&temp)?;
    ws::command::link_tree(
        &ws::command::bun_dir()?,
        &repo.xdg.join("hard-eng/tools/bun"),
    )?;
    let said = repo.xdg.with_file_name("said");
    let mut run = ws::command::program()?
        .args(["verify", "--base", &repo.base])
        .env("XDG_DATA_HOME", &repo.xdg)
        .env("TMPDIR", &temp)
        .current_dir(&repo.root)
        .stdout(Stdio::null())
        .stderr(File::create(&said)?)
        .spawn()?;
    let started = find_started(&temp)?;
    let processes: Vec<i32> = started.split(' ').flat_map(str::parse).collect();
    assert!(!processes.is_empty());
    // A process that starts another program in its place has no command line for a moment.
    wait_for("each process", || {
        processes.iter().all(|pid| runs(*pid)).then_some(())
    })?;
    let begun = Instant::now();
    kill(Pid::from_raw(run.id().try_into()?), Signal::SIGTERM)?;
    let status = wait_for("the end of the run", || run.try_wait().ok().flatten());
    let took = begun.elapsed();
    if status.is_err() {
        run.kill()?;
        run.wait()?;
    }
    let gone = wait_for("the end of each process", || {
        (!processes.iter().any(|pid| runs(*pid))).then_some(())
    });
    for pid in processes.into_iter().filter(|pid| runs(*pid)) {
        kill(Pid::from_raw(pid), Signal::SIGKILL)?;
    }
    assert!(!status?.success());
    gone?;
    let said = text(&fs::read(said)?);
    assert!(said.contains("interrupted"), "{said}");
    assert_eq!(left(&temp)?, Vec::<String>::new());
    Ok((repo, temp, took))
}

#[test]
fn a_tool_that_ignores_the_signal_is_ended_after_its_grace_time() -> Tested {
    let (_repo, _, took) = interrupted("interrupted-deaf", DEAF)?;
    assert!(
        took >= Duration::from_secs(9) && took < Duration::from_secs(18),
        "{took:?}"
    );
    Ok(())
}

#[test]
fn a_tool_that_cleans_up_within_the_grace_time_finishes() -> Tested {
    let (_repo, temp, took) = interrupted("interrupted-tidy", TIDY)?;
    assert_eq!(fs::read_to_string(temp.join("cleaned"))?, "yes");
    assert!(took < Duration::from_secs(9), "{took:?}");
    Ok(())
}

#[test]
fn the_next_start_removes_the_data_folder_of_a_killed_test_run_and_of_no_live_one() -> Tested {
    const MADE: &str = "HARD_ENG_TEST_MADE";
    // The second process of the case: a test run that has made its data folder, and hangs.
    if let Some(made) = std::env::var_os(MADE) {
        let _command = ws::command::program()?;
        fs::write(made, "made")?;
        std::thread::sleep(Duration::from_secs(120));
        return Ok(());
    }
    let repo = ready("clean-test-data")?;
    let temp = repo.xdg.with_file_name("tmp");
    fs::create_dir(&temp)?;
    let made = repo.xdg.with_file_name("made");
    let this = std::thread::current();
    let this = this.name().ok_or("the test has no name")?;
    let mut run = Command::new(std::env::current_exe()?)
        .args(["--exact", this])
        .env(MADE, &made)
        .env("TMPDIR", &temp)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let data = || -> Result<Vec<String>, Box<dyn Error>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&temp)? {
            let name = hard_eng::git::shown(Path::new(&entry?.file_name()));
            if name.contains("test-data") {
                names.push(name);
            }
        }
        Ok(names)
    };
    let live = wait_for("the data folder", || made.exists().then_some(()))
        .and_then(|()| data())
        .and_then(|before| {
            check(&repo, &temp)?;
            Ok((before, data()?))
        });
    run.kill()?;
    run.wait()?;
    let (before, after) = live?;
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(after, before, "the folder of a live test run is removed");
    check(&repo, &temp)?;
    assert_eq!(data()?, Vec::<String>::new());
    Ok(())
}

/// Another Git may write at the same time, and a killed run must leave no lock of Git behind.
#[test]
fn no_command_that_only_reads_writes_the_index_of_the_project() -> Tested {
    use std::os::unix::fs::MetadataExt;
    let repo = ready("index-kept")?;
    let index = repo.root.join(".git/index");
    let seen = || -> std::io::Result<_> {
        let found = fs::metadata(&index)?;
        let time = (found.mtime(), found.mtime_nsec());
        Ok((time, found.ino(), fs::read(&index)?))
    };
    repo.append("packages/shared/src/money.ts", "\n")?;
    let file = repo.root.join("package.json");
    for (round, command) in ["check", "verify", "check", "decide"]
        .into_iter()
        .enumerate()
    {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + round as u64);
        fs::OpenOptions::new()
            .write(true)
            .open(&file)?
            .set_modified(time)?;
        let before = seen()?;
        repo.run(command)?;
        assert!(seen()? == before, "{command} wrote the index");
        assert!(!index.with_added_extension("lock").exists());
    }
    Ok(())
}
