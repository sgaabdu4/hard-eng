#![cfg(target_os = "linux")]
mod command;
mod scratch;

use std::error::Error;
use std::fs::{self, File, FileTimes};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

type Tested = Result<(), Box<dyn Error>>;

const DAY: u64 = 24 * 60 * 60;
const GB: u64 = 1000 * 1000 * 1000;

/// A project with one changed text file, and a data folder of its own.
struct World {
    top: PathBuf,
    root: PathBuf,
    data: PathBuf,
}

struct Ran {
    code: Option<i32>,
    said: String,
}

fn git(root: &Path, args: &[&str]) -> Tested {
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    assert!(
        out.status.success(),
        "{args:?}: {}",
        out.stderr.escape_ascii()
    );
    Ok(())
}

fn set_time(path: &Path, seconds_ago: u64) -> Tested {
    let at = SystemTime::now() - Duration::from_secs(seconds_ago);
    Ok(File::open(path)?.set_modified(at)?)
}

fn age(path: &Path) -> Result<Duration, Box<dyn Error>> {
    let changed = fs::symlink_metadata(path)?.modified()?;
    Ok(changed.elapsed().unwrap_or_default())
}

impl World {
    fn new(name: &str) -> Result<World, Box<dyn Error>> {
        let top = scratch::scratch(name)?;
        let (root, data) = (top.join("project"), top.join("xdg/hard-eng"));
        fs::create_dir_all(&root)?;
        fs::create_dir_all(&data)?;
        fs::write(root.join("AGENTS.md"), hard_eng::install::marked_block())?;
        git(&root, &["init", "-q", "-b", "work"])?;
        git(&root, &["remote", "add", "origin", "../remote.git"])?;
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-q", "-m", "base"])?;
        git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
        let head = "refs/remotes/origin/HEAD";
        git(&root, &["symbolic-ref", head, "refs/remotes/origin/main"])?;
        fs::write(root.join("notes.txt"), "a change\n")?;
        Ok(World { top, root, data })
    }

    fn program(&self) -> Result<Command, Box<dyn Error>> {
        let mut program = command::program()?;
        program
            .current_dir(&self.root)
            .env("XDG_DATA_HOME", self.top.join("xdg"));
        Ok(program)
    }

    fn run(&self, words: &[&str], env: &[(&str, &str)]) -> Result<Ran, Box<dyn Error>> {
        let out = self
            .program()?
            .args(words)
            .envs(env.iter().copied())
            .output()?;
        Ok(Ran {
            code: out.status.code(),
            said: String::from_utf8(out.stderr)?,
        })
    }

    fn check(&self) -> Result<Ran, Box<dyn Error>> {
        let ran = self.run(&["check", "--base", "HEAD"], &[])?;
        assert_eq!(ran.code, Some(0), "{}", ran.said);
        Ok(ran)
    }

    /// Makes each kind due again.
    fn forget_last(&self) -> Tested {
        for kind in [
            "results",
            "analyzer",
            "tools",
            "leftovers",
            "cover",
            "unsaved",
            "records",
        ] {
            match fs::remove_file(self.data.join(format!("cleaned-{kind}"))) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(error.into());
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// A folder below the data folder with one file of that size, both of that age.
    fn folder(&self, at: &str, seconds_ago: u64, size: u64) -> Result<PathBuf, Box<dyn Error>> {
        let folder = self.data.join(at);
        fs::create_dir_all(&folder)?;
        let file = folder.join("held");
        File::create(&file)?.set_len(size)?;
        set_time(&file, seconds_ago)?;
        set_time(&folder, seconds_ago)?;
        Ok(folder)
    }

    fn entry(&self, letter: char, seconds_ago: u64, size: u64) -> Result<PathBuf, Box<dyn Error>> {
        let key = letter.to_string().repeat(64);
        self.folder(&format!("store/{key}"), seconds_ago, size)
    }

    fn file(&self, at: &str, seconds_ago: u64) -> Result<PathBuf, Box<dyn Error>> {
        let file = self.data.join(at);
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        fs::write(&file, "kept")?;
        set_time(&file, seconds_ago)?;
        Ok(file)
    }
}

fn gone(paths: &[&PathBuf]) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|path| fs::symlink_metadata(path).is_err())
        .map(|path| (*path).clone())
        .collect()
}

#[test]
fn a_result_unused_for_14_days_goes_and_a_younger_one_stays() -> Tested {
    let world = World::new("store-old")?;
    let old = world.entry('a', 15 * DAY, 10)?;
    let young = world.entry('b', 13 * DAY, 10)?;
    let strange = world.folder("store/notes", 100 * DAY, 10)?;
    let file = world.file(&format!("store/{}", "c".repeat(64)), 100 * DAY)?;
    let outside = world.top.join("outside");
    fs::create_dir_all(&outside)?;
    fs::write(outside.join("work"), "not ours")?;
    set_time(&outside, 100 * DAY)?;
    let link = world.data.join("store").join("d".repeat(64));
    symlink(&outside, &link)?;
    let ran = world.check()?;
    assert_eq!(gone(&[&old, &young, &strange, &file, &link]), [old]);
    assert!(outside.join("work").exists());
    assert!(!ran.said.contains("removed"), "{}", ran.said);
    Ok(())
}

#[test]
fn a_copy_of_unsaved_files_goes_after_14_days() -> Tested {
    let world = World::new("unsaved-old")?;
    let old = world.folder("unsaved/1-2", 15 * DAY, 10)?;
    let young = world.folder("unsaved/3-4", 13 * DAY, 10)?;
    world.check()?;
    assert_eq!(gone(&[&old, &young]), [old]);
    Ok(())
}

#[test]
fn copies_above_1_gb_lose_the_oldest_first() -> Tested {
    let world = World::new("unsaved-full")?;
    let old = world.folder("unsaved/1-2", 3 * DAY, 600_000_000)?;
    let young = world.folder("unsaved/3-4", 2 * DAY, 600_000_000)?;
    world.check()?;
    assert_eq!(gone(&[&old, &young]), [old]);
    Ok(())
}

#[test]
fn a_store_above_5_gb_loses_the_longest_unused_first_and_never_one_in_use() -> Tested {
    let world = World::new("store-full")?;
    let longest = world.entry('a', 6 * DAY, 2 * GB)?;
    let second = world.entry('b', 4 * DAY, 2 * GB)?;
    let third = world.entry('c', 3 * DAY, 2 * GB)?;
    let ran = world.check()?;
    assert_eq!(gone(&[&longest, &second, &third]), [longest]);
    let line = "hard-eng: removed 2000 MB of old files";
    assert!(ran.said.contains(line), "{}", ran.said);

    let world = World::new("store-in-use")?;
    let used = [
        world.entry('a', 60, 2 * GB)?,
        world.entry('b', 60 * 60, 2 * GB)?,
        world.entry('c', DAY, 2 * GB)?,
    ];
    let ran = world.check()?;
    assert_eq!(gone(&used.each_ref()), Vec::<PathBuf>::new());
    assert!(!ran.said.contains("removed"), "{}", ran.said);
    Ok(())
}

#[test]
fn an_analyzer_folder_above_1_gb_loses_the_longest_unused_first() -> Tested {
    const MB: u64 = 1000 * 1000;
    let world = World::new("analyzer-full")?;
    let sdk = |name: char| format!("analyzer/{}", name.to_string().repeat(64));
    let put = |at: String, written: u64, read: u64, size: u64| {
        let file = world.file(&at, 0)?;
        let opened = File::options().write(true).open(&file)?;
        opened.set_len(size)?;
        let ago = |days| SystemTime::now() - Duration::from_secs(days * DAY);
        let times = FileTimes::new().set_modified(ago(written));
        opened.set_times(times.set_accessed(ago(read)))?;
        Ok::<_, Box<dyn Error>>(file)
    };
    let entry = |name: char, part: &str| format!("{}/.analysis-driver/{part}", sdk(name));
    let read_again = put(entry('a', "0f/old"), 90, 1, 300 * MB)?;
    let written_again = put(entry('b', "0f/young"), 1, 90, 300 * MB)?;
    let plugin = format!("{}/.plugin_manager/one", sdk('a'));
    let program = put(format!("{plugin}/bin/plugin.aot"), 99, 99, 2 * GB)?;
    let settings = world.file(&format!("{plugin}/pubspec.yaml"), 0)?;
    let mark = world.file(&format!("{}/knows-packages", sdk('a')), DAY)?;
    let used = world.file(&format!("{}/used", sdk('a')), DAY)?;
    let outside = world.top.join("outside");
    fs::create_dir_all(&outside)?;
    fs::write(outside.join("knows-more"), "not ours")?;
    symlink(&outside, world.data.join("analyzer/link"))?;
    world.check()?;
    let all = [
        &read_again,
        &written_again,
        &program,
        &settings,
        &mark,
        &used,
    ];
    assert_eq!(gone(&all), Vec::<PathBuf>::new(), "below the limit");

    let older = put(entry('b', "0f/older"), 8, 8, 400 * MB)?;
    let longest = put(entry('a', "1e/longest"), 20, 20, 50 * MB)?;
    world.forget_last()?;
    let ran = world.check()?;
    assert_eq!(gone(&[&longest, &older]), [longest], "{}", ran.said);
    assert_eq!(
        gone(&all),
        [mark],
        "a compiled plugin stays, and the next session start fills in again"
    );
    assert!(outside.join("knows-more").exists());
    Ok(())
}

#[test]
fn a_line_is_printed_only_above_100_mb() -> Tested {
    for (name, size, is_told) in [("told", 150, true), ("silent", 90, false)] {
        let world = World::new(&format!("store-{name}"))?;
        let old = world.entry('a', 15 * DAY, size * 1000 * 1000)?;
        let ran = world.check()?;
        assert!(!old.exists());
        assert_eq!(ran.said.contains("removed"), is_told, "{}", ran.said);
    }
    Ok(())
}

#[test]
fn a_tool_version_goes_after_30_days_with_no_use_and_the_pin_stays() -> Tested {
    let world = World::new("store-tools")?;
    let lock = hard_eng::tools::embedded_lock()?;
    let pin = &lock.tools.get("agent-browser").ok_or("no pin")?.version;
    let version = |version: &str, used: Option<u64>| -> Result<[PathBuf; 2], Box<dyn Error>> {
        let folder = world.folder(&format!("tools/agent-browser/{version}"), 100 * DAY, 10)?;
        let stamp = world
            .data
            .join(format!("tools/agent-browser/.used-{version}"));
        if let Some(days) = used {
            fs::write(&stamp, "")?;
            set_time(&stamp, days * DAY)?;
        }
        Ok([folder, stamp])
    };
    let [old, old_stamp] = version("0.0.1", Some(31))?;
    let [young, _] = version("0.0.2", Some(29))?;
    let [new, new_stamp] = version("0.0.3", None)?;
    let [pinned, _] = version(pin, Some(100))?;
    let beside = |name: &str| world.folder(&format!("tools/agent-browser/{name}"), DAY, 10);
    let (with_old, with_young) = (beside("bin-0.0.1")?, beside("bin-0.0.2")?);
    // An earlier release removes a version and knows nothing of the folder beside it.
    let orphan = beside("bin-7.7.7")?;
    let notes = world.folder("tools/agent-browser/notes", 100 * DAY, 10)?;
    let outside = world.top.join("outside");
    fs::create_dir_all(&outside)?;
    fs::write(outside.join("work"), "not ours")?;
    let link = world.data.join("tools/agent-browser/0.0.4");
    symlink(&outside, &link)?;
    world.check()?;
    let all = [&old, &old_stamp, &young, &new, &pinned, &notes, &link];
    assert_eq!(gone(&all), [old, old_stamp]);
    assert!(!with_old.exists() && with_young.exists());
    assert!(!orphan.exists(), "its version went another way");
    assert!(outside.join("work").exists());
    assert!(age(&new_stamp)? < Duration::from_secs(60), "no stamp");
    set_time(&new_stamp, 31 * DAY)?;
    world.forget_last()?;
    world.check()?;
    assert!(!new.exists(), "the stamp does not count");
    Ok(())
}

#[test]
fn a_use_of_a_tool_is_stamped_beside_it_and_the_tool_stays_whole() -> Tested {
    let world = World::new("store-stamp")?;
    command::link_tree(&command::bun_dir()?, &world.data.join("tools/bun"))?;
    let lock = hard_eng::tools::embedded_lock()?;
    let pin = &lock.tools.get("bun").ok_or("no pin")?.version;
    let stamp = world.data.join(format!("tools/bun/.used-{pin}"));
    // The linked folder can bring the stamp of the machine with it, as the same file.
    if stamp.exists() {
        fs::remove_file(&stamp)?;
    }
    let used = || -> Tested {
        let ran = world.run(&["tools", "path", "bun"], &[])?;
        assert_eq!(ran.code, Some(0), "{}", ran.said);
        Ok(())
    };
    used()?;
    assert!(age(&stamp)? < Duration::from_secs(60));
    set_time(&stamp, DAY / 2)?;
    used()?;
    assert!(
        age(&stamp)? > Duration::from_secs(DAY / 3),
        "written twice a day"
    );
    set_time(&stamp, 3 * DAY)?;
    used()?;
    assert!(age(&stamp)? < Duration::from_secs(60), "not written again");
    Ok(())
}

#[test]
fn what_a_cut_off_write_left_goes_after_a_day_and_the_records_of_people_stay() -> Tested {
    let world = World::new("store-left")?;
    let left = [
        world.folder("store/incoming-7-9", 2 * DAY, 10)?,
        world.folder("tools/bun/.staging-7-9", 2 * DAY, 10)?,
        world.file("writing-7-9", 2 * DAY)?,
        world.file("install-stat/writing-7-9", 2 * DAY)?,
        world.file("turn-ends/writing-7-9", 2 * DAY)?,
        world.file("turn-starts/writing-7-9", 2 * DAY)?,
        world.file("advisories/releases/writing-7-9", 2 * DAY)?,
    ];
    let kept = [
        world.folder("store/incoming-7-10", DAY / 2, 10)?,
        world.folder("tools/bun/.staging-7-10", DAY / 2, 10)?,
        world.file("install-stat/writing-7-10", DAY / 2)?,
        world.folder("store/incoming-old", 9 * DAY, 10)?,
        world.folder("tools/bun/.staging-7", 9 * DAY, 10)?,
        world.file("install-stat/writing-7-9.txt", 9 * DAY)?,
        world.file("install-stat/writing-notes", 9 * DAY)?,
        world.file("answers/p/.writing-7-9", 99 * DAY)?,
        world.file("answers/p/writing-7-9", 99 * DAY)?,
        world.file("reviews/r/writing-7-9", 99 * DAY)?,
        world.file("reviews/r/branch.json", 99 * DAY)?,
        world.file("proofs/r/writing-7-9", 99 * DAY)?,
        world.file("proofs/r/proof.json", 99 * DAY)?,
        world.file("bookings/writing-7-9", 99 * DAY)?,
        world.file("records/t/js-test.json", 99 * DAY)?,
    ];
    world.check()?;
    assert_eq!(gone(&left.each_ref()), left);
    assert_eq!(gone(&kept.each_ref()), Vec::<PathBuf>::new());
    Ok(())
}

fn wait_until_gone(left: &[PathBuf]) {
    let waits = Instant::now();
    while left.iter().any(|path| path.exists()) {
        assert!(waits.elapsed() < Duration::from_secs(10), "{left:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// #2055: earlier versions left the raw cover of each run of Deno's tests.
#[test]
fn the_old_raw_cover_of_deno_goes_by_itself_and_nothing_beside_it() -> Tested {
    let world = World::new("store-cover")?;
    let (tree, below) = ("a".repeat(40), format!("in-{}", "b".repeat(64)));
    let cover = |place: &str, ago| world.folder(&format!("records/{place}/cover"), ago, 10);
    let many = cover(&format!("{tree}/deno-test-0"), 2 * DAY)?;
    for number in 0..5000 {
        fs::write(many.join(format!("{number}.json")), "{}")?;
    }
    set_time(&many, 2 * DAY)?;
    let left = [
        many,
        cover(&format!("{tree}/deno-test-12"), 2 * DAY)?,
        cover(&format!("{below}/{tree}/deno-test-0"), 2 * DAY)?,
    ];
    let outside = world.folder("elsewhere", 9 * DAY, 10)?;
    let linked = world.data.join(format!("records/{}", "c".repeat(40)));
    fs::create_dir_all(linked.join("deno-test-0"))?;
    symlink(&outside, linked.join("deno-test-0/cover"))?;
    let kept = [
        outside,
        cover(&format!("{}/deno-test-0", "d".repeat(40)), DAY / 2)?,
        cover(&format!("{tree}/python-test-0"), 9 * DAY)?,
        cover(&format!("{tree}/deno-test-0/more"), 9 * DAY)?,
        cover("notes/deno-test-0", 9 * DAY)?,
        world.file(&format!("records/{tree}/deno-test-0/junit.xml"), 9 * DAY)?,
        world.file(&format!("records/{tree}/deno-test-0/output.txt"), 9 * DAY)?,
        world.file(&format!("records/{tree}/deno-test.json"), 9 * DAY)?,
    ];
    let said = world.check()?.said;
    let told = "the raw test cover of 3 old Deno runs is being removed from ";
    assert!(said.contains(told), "{said}");
    // A run can write its cover at the old name as soon as the lock is free.
    assert_eq!(gone(&left.each_ref()), left);
    let again = cover(&format!("{tree}/deno-test-0"), 0)?;
    let goes = left.map(|path| path.with_file_name("cover-that-goes"));
    wait_until_gone(&goes);
    assert_eq!(gone(&[&again]), Vec::<PathBuf>::new());
    assert_eq!(gone(&kept.each_ref()), Vec::<PathBuf>::new());
    world.forget_last()?;
    let said = world.check()?.said;
    assert!(!said.contains("raw test cover"), "{said}");

    // A cleaning that was stopped left this one, and the name is taken.
    let [first, ..] = &goes;
    let stopped = world.folder(
        &format!("records/{tree}/deno-test-0/cover-that-goes"),
        0,
        10,
    )?;
    assert_eq!(*first, stopped);
    world.forget_last()?;
    world.check()?;
    wait_until_gone(&[stopped]);
    assert_eq!(gone(&[&again]), Vec::<PathBuf>::new());

    // A data folder that is named from the project is the same folder for the program that removes.
    let last = cover(&format!("{tree}/deno-test-0"), 2 * DAY)?;
    world.forget_last()?;
    world.run(&["check", "--base", "HEAD"], &[("XDG_DATA_HOME", "../xdg")])?;
    wait_until_gone(&[last]);
    Ok(())
}

/// #2055
#[test]
fn the_records_of_a_tree_go_after_14_days_with_no_write() -> Tested {
    let world = World::new("store-records")?;
    let [first, second, third, fourth] = ["a", "b", "c", "d"].map(|letter| letter.repeat(40));
    let below = format!("in-{}", "e".repeat(64));
    let record = |place: &str, file: u64| -> Result<PathBuf, Box<dyn Error>> {
        let path = world.file(&format!("records/{place}/js-test.json"), file)?;
        let folder = path.parent().ok_or("no folder")?.to_owned();
        set_time(&folder, 15 * DAY)?;
        Ok(folder)
    };
    let left = [
        record(&first, 15 * DAY)?,
        record(&format!("{below}/{second}"), 15 * DAY)?,
        world.folder("records/incoming-7-9", 0, 10)?,
    ];
    let kept = [
        record(&third, DAY)?,
        record(&format!("{below}/{fourth}"), 13 * DAY)?,
        record(&format!("pin/{first}"), 99 * DAY)?,
        record(&format!("whole/{first}"), 99 * DAY)?,
        record("notes", 99 * DAY)?,
        record(&"f".repeat(39), 99 * DAY)?,
        world.file("records/held.json", 99 * DAY)?,
        world.file("answers/p/q.question", 99 * DAY)?,
    ];
    world.check()?;
    wait_until_gone(&left);
    assert_eq!(gone(&kept.each_ref()), Vec::<PathBuf>::new());
    Ok(())
}

#[test]
fn a_kind_is_cleaned_once_a_day_and_stamped_only_after_it_was_cleaned() -> Tested {
    let world = World::new("store-daily")?;
    let first = world.entry('a', 15 * DAY, 10)?;
    let store = world.data.join("store");
    let mode = |mode| fs::set_permissions(&store, fs::Permissions::from_mode(mode));
    mode(0o000)?;
    let ran = world.run(&["check", "--base", "HEAD"], &[]);
    mode(0o700)?;
    assert_eq!(
        ran?.code,
        Some(0),
        "an error in cleaning changed the result"
    );
    assert!(first.exists());
    assert!(
        !world.data.join("cleaned-results").exists(),
        "stamped first"
    );
    assert!(world.data.join("cleaned-tools").exists());
    world.check()?;
    assert!(!first.exists(), "a kind that failed waited for a day");
    let second = world.entry('b', 15 * DAY, 10)?;
    set_time(&world.data.join("cleaned-results"), DAY - 60)?;
    world.check()?;
    assert!(second.exists(), "cleaned twice in a day");
    set_time(&world.data.join("cleaned-results"), DAY + 60)?;
    world.check()?;
    assert!(!second.exists());
    Ok(())
}

/// The booking table with one lease of the process, as a run that works writes it.
fn lease(world: &World, pid: u32) -> Tested {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat"));
    let start: u64 = match &stat {
        Ok(stat) => stat
            .rsplit_once(") ")
            .and_then(|(_, rest)| rest.split(' ').nth(19))
            .ok_or("no start")?
            .parse()?,
        Err(_) => 1,
    };
    let lease = format!(
        r#"{{"costs":{{}},"leases":{{"one":{{"owner":{{"pid":{pid},"start":{start}}},"project":"p","job":"js-test","cost":{{"shared":0,"worker":0}},"workers":1,"booked":1,"groups":[],"finished":false}}}}}}"#
    );
    let bookings = world.data.join("bookings");
    fs::create_dir_all(&bookings)?;
    fs::write(bookings.join("lock"), "")?;
    fs::write(bookings.join("table.json"), lease)?;
    Ok(())
}

#[test]
fn nothing_is_removed_in_ci_or_while_another_run_works() -> Tested {
    let world = World::new("store-busy")?;
    let old = world.entry('a', 15 * DAY, 10)?;
    for ci in ["true", "1"] {
        let ran = world.run(&["check", "--base", "HEAD"], &[("CI", ci)])?;
        assert_eq!(ran.code, Some(0), "{}", ran.said);
        assert!(old.exists(), "removed with CI={ci}");
    }
    let mut other = Command::new("sleep").arg("60").spawn()?;
    lease(&world, other.id())?;
    let busy = world.check();
    let stayed = old.exists();
    other.kill()?;
    other.wait()?;
    busy?;
    assert!(stayed, "removed while another run held a lease");

    let cleaning = File::create(world.data.join("clean.lock"))?;
    cleaning.try_lock()?;
    world.check()?;
    assert!(old.exists(), "removed while another run cleaned");
    drop(cleaning);

    let bookings = File::open(world.data.join("bookings/lock"))?;
    bookings.try_lock()?;
    world.check()?;
    assert!(old.exists(), "removed while the bookings were locked");
    drop(bookings);

    world.check()?;
    assert!(!old.exists(), "the lease of a dead run held the cleaning");
    Ok(())
}

#[test]
fn a_hit_marks_its_use_so_the_result_stays() -> Tested {
    let world = World::new("store-hit")?;
    world.check()?;
    let entries: Vec<PathBuf> = fs::read_dir(world.data.join("store"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    assert!(!entries.is_empty(), "the case needs a stored result");
    for entry in &entries {
        set_time(entry, 20 * DAY)?;
    }
    let unused = world.entry('a', 20 * DAY, 10)?;
    world.forget_last()?;
    world.check()?;
    assert!(!unused.exists());
    for entry in &entries {
        assert!(age(entry)? < Duration::from_secs(60), "not marked");
    }
    Ok(())
}

#[test]
fn verify_cleans_at_its_end_and_a_hook_never_does() -> Tested {
    let world = World::new("store-commands")?;
    let old = world.entry('a', 15 * DAY, 10)?;
    let scanner = Path::new(command::SCANNERS.1).join("kingfisher");
    let rules = hard_eng::secrets::rules_folder(&world.data, &scanner);
    fs::create_dir_all(&rules)?;
    fs::write(rules.join("rules.vscdb"), "")?;
    let mut hook = world
        .program()?
        .arg("hook")
        .env("CLAUDE_PROJECT_DIR", &world.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let root = hard_eng::git::path_text(&world.root)?;
    let stop = format!(
        r#"{{"session_id":"one","transcript_path":"/t.jsonl","cwd":"{root}","permission_mode":"default","hook_event_name":"Stop","stop_hook_active":false,"last_assistant_message":"Done.","background_tasks":[],"session_crons":[]}}"#
    );
    hook.stdin
        .take()
        .ok_or("stdin")?
        .write_all(stop.as_bytes())?;
    let out = hook.wait_with_output()?;
    let said = String::from_utf8([out.stdout, out.stderr].concat())?;
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert_eq!(
        said, "",
        "the case needs a turn end that checked and passed"
    );
    assert!(old.exists(), "a hook removed files");
    world.run(&["verify", "--base", "HEAD"], &[])?;
    assert!(!old.exists(), "verify did not clean");
    Ok(())
}
