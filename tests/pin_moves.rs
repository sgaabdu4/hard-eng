mod command;
mod dart_sdk;
mod scratch;

use hard_eng::tools::{platform, sha256_hex};
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

type Fine = Result<(), Box<dyn Error>>;

const LOCK: &str = ".he/hard-eng.lock";
const FILE: &str = "hard-eng.old.json";
const WAITS: &str = "own-rules fixed-waits-tests";
const README: &str = "missing starter-readme";
const VAR: &str = "js-lint eslint(no-var)";
const FORMAT: &str = "js-format format";
const PAGES: &str = "tests/pages.py";
const NO_PRESENT: &str = "It is not known if this request brings a finding of its own, because no finished run of hard-eng whole is stored for the present files. Next step: hard-eng whole, then this command again";
const UNORDERED: &str = "It is not known if this version is newer, because the base commit names no release whose version can be read";
const GONE: &str =
    "hard-eng pin: the base commit has no lock file of this folder, so no version moves";

struct Said {
    code: Option<i32>,
    text: String,
}

impl Said {
    fn has(&self, line: &str) -> bool {
        self.text.lines().any(|said| said.trim_start() == line)
    }

    #[track_caller]
    fn shows(&self, lines: &[&str]) {
        for line in lines {
            assert!(self.has(line), "{line}\nis not in\n{}", self.text);
        }
    }

    #[track_caller]
    fn ends(&self, code: i32) {
        assert_eq!(self.code, Some(code), "{}", self.text);
    }
}

struct World {
    root: PathBuf,
    xdg: PathBuf,
    env: Vec<(String, String)>,
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", String::from_utf8(out.stderr)?).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

/// The digest of the program that the tests start.
fn own() -> Result<&'static str, Box<dyn Error>> {
    static OWN: OnceLock<String> = OnceLock::new();
    if OWN.get().is_none() {
        let bytes = fs::read(env!("CARGO_BIN_EXE_hard-eng"))?;
        return Ok(OWN.get_or_init(|| sha256_hex(&bytes)));
    }
    Ok(OWN.get().ok_or("no digest")?)
}

/// The two builds of one release. This platform gets `program`.
fn lock(program: &str, other: &str) -> Result<String, Box<dyn Error>> {
    let here = platform().ok_or("no platform")?;
    let there = if here == "linux-x64" {
        "darwin-arm64"
    } else {
        "linux-x64"
    };
    let line = |name: &str, digest: &str| {
        let archive = "a".repeat(64);
        format!("{name} {archive} {digest} https://example.invalid/hard-eng-{name}.gz\n")
    };
    Ok(format!(
        "hard-eng-lock 1\n{}{}",
        line(here, program),
        line(there, other)
    ))
}

fn older() -> Result<String, Box<dyn Error>> {
    lock(&"1".repeat(64), &"2".repeat(64))
}

fn newer() -> Result<String, Box<dyn Error>> {
    lock(own()?, &"3".repeat(64))
}

/// The same with the addresses of a release.
fn of_release(version: &str, program: &str, other: &str) -> Result<String, Box<dyn Error>> {
    let release = format!("https://github.com/o/he/releases/download/hard-eng-{version}/");
    Ok(lock(program, other)?.replace(
        "https://example.invalid/hard-eng-",
        &format!("{release}hard-eng-{version}-"),
    ))
}

fn older_release(version: &str) -> Result<String, Box<dyn Error>> {
    of_release(version, &"1".repeat(64), &"2".repeat(64))
}

fn newer_release(version: &str) -> Result<String, Box<dyn Error>> {
    of_release(version, own()?, &"3".repeat(64))
}

/// Each wait is one finding on a line of its own.
fn waits(count: usize) -> String {
    let mut text = "page = __import__(\"playwright\")\n".to_owned();
    for number in 1..=count {
        let _ = writeln!(text, "page.wait_for_timeout({number})");
    }
    if count == 0 {
        text.push_str("page.close()\n");
    }
    text
}

fn entries(rows: &[(&str, u64, u64)]) -> String {
    let rows: Vec<String> = rows
        .iter()
        .map(|(rule, first, counted)| {
            format!("  {{\"rule\":\"{rule}\",\"first\":{first},\"counted\":{counted}}}")
        })
        .collect();
    format!("[\n{}\n]\n", rows.join(",\n"))
}

impl World {
    /// A project with these files on a base commit that names an older program.
    fn new(name: &str, files: &[(&str, &str)]) -> Result<World, Box<dyn Error>> {
        let top = scratch::scratch(name)?;
        let world = World {
            root: top.join("project"),
            xdg: top.join("xdg"),
            env: Vec::new(),
        };
        fs::create_dir(&world.root)?;
        git(&world.root, &["init", "-q", "-b", "work"])?;
        world.put(LOCK, &older()?)?;
        for (file, content) in files {
            world.put(file, content)?;
        }
        world.commit()?;
        Ok(world)
    }

    fn put(&self, file: &str, content: &str) -> Fine {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        Ok(fs::write(path, content)?)
    }

    fn commit(&self) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-q", "-m", "all"])?;
        git(&self.root, &["rev-parse", "HEAD"])
    }

    fn run(&self, words: &[&str]) -> Result<Said, Box<dyn Error>> {
        let tools = self.xdg.join("hard-eng/tools");
        if !tools.exists() {
            command::link_tools(&tools)?;
        }
        let out = command::program()?
            .args(words)
            .env("XDG_DATA_HOME", &self.xdg)
            .envs(self.env.iter().map(|(name, value)| (name, value)))
            .current_dir(&self.root)
            .output()?;
        Ok(Said {
            code: out.status.code(),
            text: String::from_utf8([out.stdout, out.stderr].concat())?,
        })
    }

    fn pin(&self, more: &[&str]) -> Result<Said, Box<dyn Error>> {
        self.run(&[&["pin", "--base", "HEAD"], more].concat())
    }

    fn whole(&self) -> Result<Said, Box<dyn Error>> {
        let said = self.run(&["whole"])?;
        assert!(!said.text.contains("stopped: "), "{}", said.text);
        Ok(said)
    }

    fn old(&self) -> Result<Said, Box<dyn Error>> {
        self.run(&["old", "--base", "HEAD"])
    }

    fn held(&self) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.root.join(FILE))?)
    }

    fn has_started_a_job(&self) -> bool {
        ["store", "records"]
            .iter()
            .any(|folder| self.xdg.join("hard-eng").join(folder).exists())
    }
}

#[test]
fn with_no_moved_lock_nothing_runs_and_nothing_is_written() -> Fine {
    let world = World::new("pin-same", &[(PAGES, &waits(3))])?;
    let said = world.pin(&[])?;
    said.ends(0);
    said.shows(&["hard-eng pin: the version does not move"]);
    let refused = world.pin(&["--write"])?;
    refused.ends(2);
    assert!(
        refused.text.contains("nothing is written, because"),
        "{}",
        refused.text
    );
    world.put(LOCK, &older()?.replace("example", "mirror.example"))?;
    let moved = world.pin(&["--write"])?;
    moved.ends(2);
    assert!(
        moved.text.contains("the version does not move"),
        "{}",
        moved.text
    );
    git(&world.root, &["rm", "-qf", LOCK])?;
    world.commit()?;
    world.put(LOCK, &newer()?)?;
    let first = world.pin(&[])?;
    first.ends(0);
    first.shows(&[GONE]);
    assert!(!world.has_started_a_job());
    assert!(!world.root.join(FILE).exists());
    Ok(())
}

#[test]
fn a_rule_that_the_file_does_not_know_is_told_then_counted_and_then_owed() -> Fine {
    let rows = entries(&[(README, 1, 3)]);
    let files = [
        (PAGES, waits(10)),
        ("README.md", "# app\n\nA new Flutter project.\n".to_owned()),
        (FILE, rows),
    ];
    let files = files.each_ref().map(|(file, text)| (*file, text.as_str()));
    let world = World::new("pin-new", &files)?;
    world.put(LOCK, &newer()?)?;
    let said = world.pin(&[])?;
    said.ends(1);
    said.shows(&[
        "missing starter-readme: now 1, first 1, counted 3, allowed 1",
        "own-rules fixed-waits-tests: now 10, no first count, so none is allowed: new with this version",
        "tests/pages.py:2 own-rules fixed-waits-tests",
        "tests/pages.py:4 own-rules fixed-waits-tests",
        "and 7 more",
        "Next step: hard-eng pin --base HEAD --write, or repair the findings that are new with this version",
    ]);
    assert!(!said.has("tests/pages.py:5 own-rules fixed-waits-tests"));
    assert_eq!(world.held()?, entries(&[(README, 1, 3)]));
    let before = world.old()?;
    before.ends(1);
    before.shows(&["Next step: hard-eng pin --base HEAD"]);

    let written = world.pin(&["--write"])?;
    written.ends(0);
    let wanted = entries(&[(README, 1, 3), (WAITS, 10, 0)]);
    assert_eq!(world.held()?, wanted);
    world.pin(&["--write"])?.ends(0);
    assert_eq!(world.held()?, wanted);
    let unknown = world.pin(&[])?;
    unknown.ends(2);
    unknown.shows(&[NO_PRESENT]);
    let unknown = world.old()?;
    unknown.ends(1);
    unknown.shows(&["Next step: hard-eng whole"]);
    world.whole()?;
    world.pin(&[])?.ends(0);
    for more in [&[][..], &["--kind", "version-only"]] {
        let old = world.run(&[&["old", "--base", "HEAD"], more].concat())?;
        old.ends(0);
        old.shows(&[
            "the kind is version-only, because this change moves .he/hard-eng.lock",
            "Next step: none",
        ]);
    }

    let base = world.commit()?;
    world.put("notes.txt", "a next change\n")?;
    world.whole()?;
    let owed = world.run(&["old", "--base", &base])?;
    owed.shows(&[
        "own-rules fixed-waits-tests: first 10, counted 0, now 10, allowed 9, must go 1",
        "This request must clear 1 finding",
    ]);
    Ok(())
}

#[test]
fn a_rule_that_finds_more_old_places_starts_again_and_the_others_stay() -> Fine {
    let rows = entries(&[(README, 7, 9), (WAITS, 10, 5)]);
    let world = World::new("pin-more", &[(PAGES, &waits(8)), (FILE, &rows)])?;
    world.put(LOCK, &newer()?)?;
    let said = world.pin(&["--write"])?;
    said.ends(0);
    said.shows(&[
        "own-rules fixed-waits-tests: now 8, first 10, counted 5, allowed 5: new with this version",
    ]);
    assert_eq!(world.held()?, entries(&[(README, 7, 9), (WAITS, 8, 0)]));

    let rows = entries(&[(WAITS, 10, 1)]);
    let world = World::new("pin-fewer", &[(PAGES, &waits(8)), (FILE, &rows)])?;
    world.put(LOCK, &newer()?)?;
    // The file allows 9 of them, so one more than on the base commit is not above it.
    world.put(PAGES, &waits(9))?;
    world.whole()?;
    for more in [&[][..], &["--write"]] {
        let said = world.pin(more)?;
        said.ends(0);
        said.shows(&["hard-eng pin: this version finds nothing new on the base commit"]);
        assert_eq!(world.held()?, rows);
    }
    Ok(())
}

#[test]
fn a_finding_that_the_request_adds_is_not_counted_and_still_told() -> Fine {
    let world = World::new("pin-own", &[(PAGES, &waits(4))])?;
    world.put(LOCK, &newer()?)?;
    world.put(PAGES, &waits(5))?;
    world.pin(&["--write"])?.shows(&[
        "this request changes 1 other file too. Keep it to the repairs of this version, because it owes no old finding",
    ]);
    let held = entries(&[(WAITS, 4, 0)]);
    assert_eq!(world.held()?, held);
    world.whole()?;
    let said = world.pin(&["--write"])?;
    said.ends(1);
    said.shows(&[
        "own-rules fixed-waits-tests: the present files hold 5, so at least 1 finding is not old and is of this request",
    ]);
    assert_eq!(world.held()?, held);
    let old = world.old()?;
    old.ends(1);
    old.shows(&[
        "own-rules fixed-waits-tests: now 5 is above the first count 4, so at least 1 finding is not old",
        "Next step: clear the findings that are not old, then hard-eng whole",
    ]);
    // A rule that only the present files have is of this request too.
    world.put(PAGES, &waits(4))?;
    world.put("README.md", "# app\n\nA new Flutter project.\n")?;
    world.whole()?;
    let said = world.pin(&[])?;
    said.ends(1);
    said.shows(&[
        "missing starter-readme: the present files hold 1, so at least 1 finding is not old and is of this request",
    ]);
    world.old()?.ends(1);
    fs::remove_file(world.root.join("README.md"))?;
    world.whole()?;
    world.pin(&["--write"])?.ends(0);
    world.old()?.ends(0);
    Ok(())
}

#[test]
fn a_repair_after_the_count_was_written_leaves_the_count() -> Fine {
    let world = World::new("pin-later-repair", &[(PAGES, &waits(4))])?;
    world.put(LOCK, &newer()?)?;
    world.pin(&["--write"])?.ends(0);
    let held = world.held()?;
    world.put(PAGES, &waits(0))?;
    world.whole()?;
    world.pin(&[])?.ends(0);
    world.old()?.ends(0);
    assert_eq!(world.held()?, held);
    Ok(())
}

/// A release brings the new version and the requests after it at once.
#[test]
fn a_release_with_a_moved_version_and_several_counted_requests_owes_what_they_owed() -> Fine {
    let base = entries(&[(WAITS, 20, 0)]);
    let world = World::new("pin-release", &[(PAGES, &waits(20)), (FILE, &base)])?;
    world.put(LOCK, &newer()?)?;
    world.pin(&["--write"])?.ends(0);
    for (left, counted, code) in [(16, 2, 0), (17, 2, 1)] {
        world.put(PAGES, &waits(left))?;
        world.put(FILE, &entries(&[(WAITS, 20, counted)]))?;
        world.whole()?;
        world.old()?.ends(code);
    }
    // The new version found more on the base commit than the file allowed, and the first requests
    // cleared some before the rule was counted again.
    let less = entries(&[(WAITS, 4, 0)]);
    let world = World::new("pin-restarted", &[(PAGES, &waits(20)), (FILE, &less)])?;
    world.put(LOCK, &newer()?)?;
    world.pin(&["--write"])?.ends(0);
    assert_eq!(world.held()?, entries(&[(WAITS, 20, 0)]));
    for (first, left, code) in [(18, 15, 0), (18, 16, 1), (21, 15, 1)] {
        world.put(PAGES, &waits(left))?;
        world.put(FILE, &entries(&[(WAITS, first, 2)]))?;
        world.whole()?;
        let said = world.old()?;
        assert_eq!(said.code, Some(code), "{first} {left}: {}", said.text);
    }
    Ok(())
}

/// Requests on the released branch brought first counts down, and another one moved the version.
#[test]
fn a_release_with_a_moved_version_takes_first_counts_that_were_lowered() -> Fine {
    let base = entries(&[(README, 9, 0), (WAITS, 20, 0)]);
    let world = World::new("pin-lowered", &[(PAGES, &waits(20)), (FILE, &base)])?;
    world.put(LOCK, &newer()?)?;
    world.pin(&["--write"])?.ends(0);
    for (rows, left, code) in [
        (vec![(README, 0, 2), (WAITS, 20, 2)], 16, 0),
        (vec![(README, 0, 2), (WAITS, 18, 2)], 15, 0),
        (vec![(README, 0, 2), (WAITS, 18, 2)], 16, 1),
        (vec![(README, 10, 2), (WAITS, 18, 2)], 15, 1),
        (vec![(WAITS, 18, 2)], 15, 1),
    ] {
        world.put(PAGES, &waits(left))?;
        world.put(FILE, &entries(&rows))?;
        world.whole()?;
        let said = world.old()?;
        assert_eq!(said.code, Some(code), "{rows:?} {left}: {}", said.text);
    }
    Ok(())
}

#[test]
fn a_moved_version_keeps_an_entry_at_zero_that_the_base_file_lacks() -> Fine {
    const OTHER: &str = "a rule";
    let base = entries(&[(VAR, 0, 0)]);
    let files = [
        (PAGES, waits(20)),
        ("README.md", "# app\n\nA new Flutter project.\n".to_owned()),
        (FILE, base),
    ];
    let files = files.each_ref().map(|(file, text)| (*file, text.as_str()));
    let world = World::new("pin-aside", &files)?;
    world.put(LOCK, &newer()?)?;
    // This version finds the starter readme on the base commit, and the request has repaired it.
    world.put("README.md", "# app\n\nSells bread.\n")?;
    let brought = entries(&[(VAR, 0, 0), (OTHER, 0, 1), (README, 0, 1)]);
    world.put(FILE, &brought)?;
    world.whole()?;
    world.pin(&["--write"])?.ends(0);
    let held = entries(&[(OTHER, 0, 1), (VAR, 0, 0), (README, 0, 1), (WAITS, 20, 0)]);
    assert_eq!(world.held()?, held);
    world.whole()?;
    world.pin(&[])?.ends(0);
    world.old()?.ends(0);
    // A finding of such a rule is new.
    world.put("README.md", "# app\n\nA new Flutter project.\n")?;
    world.whole()?;
    world.old()?.ends(1);
    Ok(())
}

/// The new version starts a rule again with fewer findings than the base file had at first.
#[test]
fn a_rule_that_starts_again_lower_was_not_lowered_by_the_request() -> Fine {
    let base = entries(&[(WAITS, 20, 5)]);
    let world = World::new("pin-again", &[(PAGES, &waits(15)), (FILE, &base)])?;
    world.put(LOCK, &newer()?)?;
    // The file is still that of the base, so `pin --write` is the step and no branch has to lower a count.
    world.whole()?;
    let said = world.old()?;
    said.ends(1);
    assert!(!said.text.contains("releases a branch"), "{}", said.text);
    world.pin(&["--write"])?.ends(0);
    assert_eq!(world.held()?, entries(&[(WAITS, 15, 0)]));
    let not_old = "Next step: clear the findings that are not old, then hard-eng whole";
    let too_low = "Next step: write no first count into hard-eng.old.json that allows less than the present files have, or clear the findings above it, then hard-eng whole";
    for (first, left, next) in [(15, 16, not_old), (14, 15, too_low)] {
        world.put(PAGES, &waits(left))?;
        world.put(FILE, &entries(&[(WAITS, first, 0)]))?;
        world.whole()?;
        let said = world.old()?;
        said.ends(1);
        said.shows(&[next]);
    }
    Ok(())
}

#[test]
fn a_release_with_a_request_counted_before_the_moved_version_asks_each_rule_for_its_own() -> Fine {
    let vars = |count: usize| -> String {
        let lines = (1..=count).map(|number| format!("export var wide{number} = {number};\n"));
        lines.collect()
    };
    let both = |vars: u64, waits: u64| entries(&[(VAR, 20, vars), (WAITS, 20, waits)]);
    let base = entries(&[(VAR, 4, 0), (WAITS, 20, 0)]);
    let files = [
        ("README.md", "# Pages\n"),
        ("a.js", &vars(20)),
        (PAGES, &waits(20)),
        (FILE, &base),
    ];
    let world = World::new("pin-between", &files)?;
    world.put(LOCK, &newer()?)?;
    world.pin(&["--write"])?.ends(0);
    assert_eq!(world.held()?, both(0, 0));
    for (left, counted, code) in [
        ((20, 16), (0, 2), 0),
        ((20, 17), (0, 2), 1),
        ((20, 14), (1, 3), 1),
        ((18, 14), (1, 3), 0),
        ((19, 14), (0, 3), 0),
    ] {
        world.put("a.js", &vars(left.0))?;
        world.put(PAGES, &waits(left.1))?;
        let held = both(counted.0, counted.1);
        world.put(FILE, &held)?;
        world.whole()?;
        let said = world.old()?;
        assert_eq!(said.code, Some(code), "{left:?} {counted:?}: {}", said.text);
        assert_eq!(said.has("Next step: none"), code == 0, "{}", said.text);
        world.pin(&["--write"])?.ends(0);
        assert_eq!(world.held()?, held, "the paid counts stay");
    }
    // A request that owes pays for each rule.
    let said = world.run(&["old", "--base", "HEAD", "--kind", "ordinary"])?;
    said.ends(1);
    Ok(())
}

#[test]
fn a_damaged_or_deleted_lock_is_refused_also_with_no_first_counts() -> Fine {
    let world = World::new("pin-damaged", &[("src/a.py", "one = 1\n")])?;
    world.put(LOCK, &older_release("1.10.0")?)?;
    world.commit()?;
    world.put("src/a.py", "one = 2\n")?;
    world.put(LOCK, &(older_release("1.10.0")? + "more\n"))?;
    let said = world.run(&["check", "--base", "HEAD"])?;
    said.ends(1);
    assert!(said.text.contains(LOCK), "{}", said.text);
    fs::remove_file(world.root.join(LOCK))?;
    let said = world.run(&["check", "--base", "HEAD"])?;
    said.ends(1);
    assert!(said.text.contains(LOCK), "{}", said.text);
    Ok(())
}

#[test]
fn a_file_that_git_ignores_and_counts_of_a_later_base_are_refused() -> Fine {
    let world = World::new("pin-ignored", &[(PAGES, &waits(1)), (".gitignore", FILE)])?;
    world.put(LOCK, &newer()?)?;
    let said = world.pin(&["--write"])?;
    said.ends(2);
    let why = "nothing is written, because Git ignores hard-eng.old.json";
    assert!(said.text.contains(why), "{}", said.text);
    assert!(!world.root.join(FILE).exists());

    let world = World::new("pin-later-base", &[(PAGES, &waits(1))])?;
    git(&world.root, &["switch", "-q", "-c", "main"])?;
    world.put(FILE, &entries(&[(WAITS, 1, 0)]))?;
    world.commit()?;
    git(&world.root, &["switch", "-q", "work"])?;
    world.put(LOCK, &newer()?)?;
    let said = world.run(&["pin", "--base", "main", "--write"])?;
    said.ends(2);
    let why = "came with a later commit of the base";
    assert!(said.text.contains(why), "{}", said.text);
    assert!(!world.root.join(FILE).exists());
    Ok(())
}

#[test]
fn a_finding_that_the_request_repairs_needs_no_first_count() -> Fine {
    let world = World::new("pin-repaired", &[(PAGES, &waits(2))])?;
    world.put(LOCK, &newer()?)?;
    world.put(PAGES, &waits(0))?;
    world.whole()?;
    let said = world.pin(&["--write"])?;
    said.ends(0);
    assert!(
        said.text.contains("repaired in this request"),
        "{}",
        said.text
    );
    assert!(!world.root.join(FILE).exists());
    Ok(())
}

#[test]
fn an_older_release_than_that_of_the_base_is_refused() -> Fine {
    let rows = entries(&[(WAITS, 1, 0)]);
    let world = World::new("pin-older", &[(PAGES, &waits(1)), (FILE, &rows)])?;
    world.put(LOCK, &newer()?)?;
    world.run(&["install"])?.ends(0);
    world.put(LOCK, &older_release("1.10.0")?)?;
    world.commit()?;
    world.whole()?;
    world.put(LOCK, &newer_release("1.9.0")?)?;
    let why = ".he/hard-eng.lock names hard-eng 1.9.0, and the base commit names 1.10.0, which is newer. Next step: take .he/hard-eng.lock from the base branch";
    let said = world.pin(&["--write"])?;
    said.ends(2);
    assert!(said.text.contains(why), "{}", said.text);
    let said = world.old()?;
    said.ends(1);
    said.shows(&[why]);
    let checked = world.run(&["check", "--base", "HEAD"])?;
    checked.ends(1);
    checked.shows(&[
        "hard-eng check: refused by the new version of the program. Each job of the check passed",
        why,
    ]);
    for content in [Some(older_release("1.10.0")? + "more\n"), None] {
        match content {
            Some(content) => world.put(LOCK, &content)?,
            None => fs::remove_file(world.root.join(LOCK))?,
        }
        let checked = world.run(&["check", "--base", "HEAD"])?;
        checked.ends(1);
        assert!(checked.text.contains(LOCK), "{}", checked.text);
    }
    world.put(LOCK, &newer_release("1.11.0")?)?;
    let said = world.pin(&["--write"])?;
    said.ends(0);
    assert!(!said.has(UNORDERED), "{}", said.text);
    Ok(())
}

#[test]
fn a_moved_lock_with_the_file_of_the_base_is_refused_without_a_whole_run_until_pin_has_run() -> Fine
{
    let rows = entries(&[(WAITS, 20, 0)]);
    let mut world = World::new("pin-files", &[(PAGES, &waits(20)), (FILE, &rows)])?;
    world.env = vec![("CI".into(), String::new())];
    world.put(LOCK, &newer()?)?;
    world.run(&["install"])?.ends(0);
    let said = world.run(&["check", "--base", "HEAD"])?;
    said.ends(1);
    said.shows(&[
        "hard-eng check: refused by the old findings. Each job of the check passed",
        ".he/hard-eng.lock moves the program, and it is not known what this version finds on the base commit",
        "Next step: .he/hard-eng pin --base HEAD",
    ]);
    world.pin(&["--write"])?.ends(0);
    world.run(&["check", "--base", "HEAD"])?.ends(0);
    Ok(())
}

/// #1484: an open update, or one that landed after the branch began, stops no request of a task.
#[test]
fn a_task_passes_while_an_update_waits_and_after_it_landed() -> Fine {
    let rows = entries(&[(WAITS, 20, 0)]);
    let world = World::new("pin-task-beside", &[(PAGES, &waits(20)), (FILE, &rows)])?;
    git(&world.root, &["branch", "main"])?;
    git(&world.root, &["switch", "-q", "-c", "update", "main"])?;
    world.put(LOCK, &older_release("1.10.0")?)?;
    world.commit()?;
    git(&world.root, &["switch", "-q", "work"])?;
    world.put("README.md", "a\n")?;
    world.commit()?;
    for has_landed in [false, true] {
        if has_landed {
            git(&world.root, &["branch", "-f", "main", "update"])?;
        }
        world.run(&["check", "--base", "main"])?.ends(0);
    }
    Ok(())
}

/// #1484: the update owes nothing of the old findings, and the push of its merge owes nothing too.
#[test]
fn neither_an_update_nor_the_push_of_its_merge_owes_old_findings() -> Fine {
    let rows = entries(&[(WAITS, 20, 0)]);
    let mut world = World::new("pin-push", &[(PAGES, &waits(20)), (FILE, &rows)])?;
    world.put(LOCK, &newer()?)?;
    world.run(&["install"])?.ends(0);
    world.pin(&["--write"])?.ends(0);
    world.commit()?;
    let run = |event: &str| {
        let gitlab = [
            ("CI", "true"),
            ("GITLAB_CI", "true"),
            ("CI_PIPELINE_SOURCE", event),
            ("CI_PROJECT_PATH", "group/project"),
            ("CI_PIPELINE_ID", "1"),
            ("CI_JOB_ID", "2"),
            ("CI_JOB_NAME", "check"),
            ("CI_COMMIT_SHA", "0123456789012345678901234567890123456789"),
        ];
        gitlab.map(|(name, value)| (name.to_owned(), value.to_owned()))
    };
    for (event, told) in [
        (
            "merge_request_event",
            "A request of the kind version-only owes nothing",
        ),
        ("push", "only a request that is not merged yet is asked"),
    ] {
        world.env = run(event).to_vec();
        let said = world.run(&["check", "--base", "HEAD~1"])?;
        said.ends(0);
        assert!(said.text.contains(told), "{event}: {}", said.text);
    }
    Ok(())
}

#[test]
fn a_release_whose_order_is_not_known_is_refused_with_its_reason() -> Fine {
    let world = World::new("pin-order", &[(PAGES, &waits(1))])?;
    let base = older_release("1.10.0")?;
    world.put(LOCK, &base)?;
    world.commit()?;
    let newer = newer_release("1.11.0")?;
    let line = |text: &str, number: usize| text.lines().nth(number).unwrap_or_default().to_owned();
    let join = |lines: &[String]| format!("hard-eng-lock 1\n{}\n", lines.join("\n"));
    let not_plain = "is not of the form 1.2.3";
    let not_named = "no list of its releases is known, so it is not known which is newer";
    let many = "names more than one release";
    for (content, why) in [
        (newer_release("1.9")?, not_plain),
        (newer_release("1.09.0")?, not_plain),
        (newer.replace("github.com", "GitHub.com"), not_named),
        (newer.replace("releases/", "releases//"), not_named),
        (
            newer.replace("/o/he/", "/o/fork/"),
            "names a release of o/fork",
        ),
        (
            join(&[line(&newer, 1), line(&newer_release("1.9.0")?, 2)]),
            many,
        ),
        // One platform goes or comes, and the program of the other stays.
        (
            join(&[line(&base, 2), line(&newer_release("1.2.0")?, 1)]),
            many,
        ),
    ] {
        world.put(LOCK, &content)?;
        let said = world.pin(&["--write"])?;
        said.ends(2);
        assert!(said.text.contains(why), "{why}: {}", said.text);
        assert!(said.text.contains("Next step: "), "{}", said.text);
    }
    world.put(LOCK, &join(&[line(&base, 2)]))?;
    let said = world.pin(&[])?;
    said.ends(0);
    said.shows(&["hard-eng pin: the version does not move"]);
    assert!(!world.has_started_a_job());

    // With no release to compare, a platform that goes or comes is refused in each step.
    let world = World::new("pin-order-unknown", &[(PAGES, &waits(1))])?;
    let (both, one) = (older()?, join(&[line(&older()?, 2)]));
    for (there, here) in [(&both, &one), (&one, &both)] {
        world.put(LOCK, there)?;
        world.put("note.txt", here)?;
        world.commit()?;
        world.put(LOCK, here)?;
        let said = world.pin(&[])?;
        said.ends(2);
        let why = "takes a platform out or adds one";
        assert!(said.text.contains(why), "{}", said.text);
    }
    world.put(LOCK, &both)?;
    world.commit()?;
    world.put(LOCK, &newer)?;
    world.pin(&["--write"])?.shows(&[UNORDERED]);
    Ok(())
}

#[test]
fn a_renamed_project_folder_does_not_hide_the_move_of_its_lock_file() -> Fine {
    let mut world = World::new("pin-renamed", &[])?;
    for (file, content) in [
        (LOCK, older_release("1.10.0")?),
        (PAGES, waits(9)),
        ("src/a.py", "first = 1\nsecond = 2\n".to_owned()),
        ("src/b.py", "third = 3\nfourth = 4\n".to_owned()),
    ] {
        world.put(&format!("apps/shop/{file}"), &content)?;
    }
    world.commit()?;
    git(&world.root, &["mv", "apps/shop", "apps/web"])?;
    world.root.push("apps/web");
    let still = world.pin(&[])?;
    still.ends(0);
    still.shows(&["hard-eng pin: the version does not move"]);
    for (version, why) in [
        ("1.9.0", "the base commit names 1.10.0, which is newer"),
        (
            "1.11.0",
            "the project folder, which was apps/shop/ on the base commit. Next step: move the folder in a request of its own",
        ),
    ] {
        world.put(LOCK, &newer_release(version)?)?;
        let said = world.pin(&["--write"])?;
        said.ends(2);
        assert!(said.text.contains(why), "{}", said.text);
    }
    // New files in the renamed folder do not hide the move.
    for number in 0..9 {
        world.put(&format!("src/new{number}.py"), &format!("new = {number}\n"))?;
    }
    world.put(LOCK, &newer_release("1.9.0")?)?;
    let said = world.pin(&[])?;
    said.ends(2);
    let why = "the base commit names 1.10.0, which is newer";
    assert!(said.text.contains(why), "{}", said.text);
    assert!(!world.has_started_a_job());
    Ok(())
}

#[test]
fn a_new_lock_file_beside_two_that_go_away_is_refused() -> Fine {
    let mut world = World::new("pin-two-gone", &[])?;
    for name in ["one", "two"] {
        world.put(&format!("apps/{name}/{LOCK}"), &older_release("1.10.0")?)?;
        world.put(&format!("apps/{name}/{PAGES}"), &waits(0))?;
    }
    world.commit()?;
    git(&world.root, &["mv", "apps/one", "apps/web"])?;
    git(&world.root, &["rm", "-r", "-q", "apps/two"])?;
    world.root.push("apps/web");
    world.put(LOCK, &newer_release("1.9.0")?)?;
    let said = world.pin(&[])?;
    said.ends(2);
    let why = "takes away apps/one/.he/hard-eng.lock and apps/two/.he/hard-eng.lock";
    assert!(said.text.contains(why), "{}", said.text);
    assert!(!world.has_started_a_job());
    Ok(())
}

#[test]
fn a_later_base_with_a_newer_release_is_told_and_a_broken_lock_can_be_repaired() -> Fine {
    let world = World::new("pin-later-lock", &[(PAGES, &waits(0))])?;
    world.put(LOCK, &older_release("1.8.0")?)?;
    world.commit()?;
    git(&world.root, &["switch", "-q", "-c", "main"])?;
    world.put(LOCK, &older_release("1.10.0")?)?;
    world.commit()?;
    git(&world.root, &["switch", "-q", "work"])?;
    world.put(LOCK, &newer_release("1.9.0")?)?;
    let said = world.run(&["pin", "--base", "main"])?;
    said.ends(2);
    let why = "Next step: bring the branch up to date";
    assert!(said.text.contains(why), "{}", said.text);

    world.put(LOCK, "broken\n")?;
    world.commit()?;
    world.put(LOCK, &newer_release("1.9.0")?)?;
    let said = world.pin(&[])?;
    said.ends(0);
    said.shows(&[
        "hard-eng pin: the lock file of the base commit cannot be read, so no version moves",
    ]);
    Ok(())
}

#[test]
fn each_dart_package_gets_its_own_packages_on_the_base_commit() -> Fine {
    let mut world = World::new(
        "pin-dart-packages",
        &[
            ("pubspec.yaml", "name: top\nworkspace:\n  - packages/in\n"),
            ("pubspec.lock", "packages: {}\n"),
            (
                "packages/in/pubspec.yaml",
                "name: in\nresolution: workspace\n",
            ),
            ("packages/foo/pubspec.yaml", "name: foo\n"),
            (".gitignore", ".dart_tool/\n"),
        ],
    )?;
    let sdk = world.root.with_file_name("sdk");
    let log = world.root.with_file_name("log");
    fs::create_dir_all(sdk.join("bin"))?;
    fs::write(sdk.join("version"), "3.14.2")?;
    let dart = sdk.join("bin/dart");
    let shown = hard_eng::git::path_text(&log)?;
    fs::write(
        &dart,
        format!(
            "#!/bin/sh\n[ $1 = pub ] || {{ echo '{{\"version\":1,\"diagnostics\":[]}}'; exit; }}\necho \"${{PWD##*/}} $*\" >>'{shown}'\nmkdir .dart_tool\necho '{{}}' >.dart_tool/package_config.json\n"
        ),
    )?;
    fs::set_permissions(&dart, fs::Permissions::from_mode(0o755))?;
    let path = hard_eng::git::path_text(&sdk.join("bin"))?.to_owned();
    world.env = vec![("PATH".into(), format!("{path}:/usr/bin:/bin"))];
    world.put(LOCK, &newer()?)?;
    world.pin(&[])?;
    let log = fs::read_to_string(log)?;
    let mut lines: Vec<&str> = log.lines().collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            "foo pub get --no-example",
            "tree pub get --no-example --enforce-lockfile"
        ]
    );
    Ok(())
}

/// A `dart` whose `pub get` ends as the words in the lock file say.
const STRICT_PUB: &str = r#"#!/bin/sh
[ $1 = pub ] || { echo '{"version":1,"diagnostics":[]}'; exit; }
echo "${PWD##*/} $*" >>"$LOG"
case "$*" in
  *--enforce-lockfile*)
    if grep -q moved pubspec.lock; then echo 'The bytes of foo are other ones than pubspec.lock names.' >&2; exit 65; fi
    if grep -q unreachable pubspec.lock; then echo 'Got socket error trying to find package foo.' >&2; exit 69; fi
    if grep -q old pubspec.lock; then
      printf 'Unable to satisfy `pubspec.yaml` using `pubspec.lock`.\n\nTo update `pubspec.lock` run `dart pub get` without\n`--enforce-lockfile`.\n' >&2
      exit 65
    fi;;
  *) grep -q unknown pubspec.yaml && { echo 'Because top depends on unknown, version solving failed.' >&2; exit 1; }
    echo 'packages: {}' >pubspec.lock;;
esac
mkdir -p .dart_tool
echo '{}' >.dart_tool/package_config.json
"#;

fn world_with_a_lock(
    name: &str,
    spec: &str,
    held: &str,
) -> Result<(World, PathBuf), Box<dyn Error>> {
    let files = [
        ("pubspec.yaml", spec),
        ("pubspec.lock", held),
        ("packages/foo/pubspec.yaml", "name: foo\n"),
        (".gitignore", ".dart_tool/\n"),
    ];
    let mut world = World::new(name, &files)?;
    let sdk = world.root.with_file_name("sdk");
    let log = world.root.with_file_name("log");
    fs::create_dir_all(sdk.join("bin"))?;
    fs::write(sdk.join("version"), "3.14.2")?;
    let dart = sdk.join("bin/dart");
    fs::write(
        &dart,
        STRICT_PUB.replace("$LOG", hard_eng::git::path_text(&log)?),
    )?;
    fs::set_permissions(&dart, fs::Permissions::from_mode(0o755))?;
    let path = hard_eng::git::path_text(&sdk.join("bin"))?.to_owned();
    world.env = vec![("PATH".into(), format!("{path}:/usr/bin:/bin"))];
    world.put(LOCK, &newer()?)?;
    Ok((world, log))
}

#[test]
fn a_lock_file_that_does_not_fit_on_the_base_commit_stops_no_request() -> Fine {
    let (world, log) = world_with_a_lock("pin-old-lock", "name: top\n", "old\n")?;
    let said = world.pin(&[])?;
    said.shows(&["hard-eng pin: the pubspec.lock of the base commit in the folder . does not fit its pubspec.yaml, so that commit is judged with the packages that pubspec.yaml allows today"]);
    assert!(!said.text.contains("cannot be resolved"), "{}", said.text);
    assert!(
        !said.text.contains("the files of the commit changed"),
        "{}",
        said.text
    );
    assert_eq!(
        fs::read_to_string(log)?,
        "tree pub get --no-example --enforce-lockfile\ntree pub get --no-example\nfoo pub get --no-example\n"
    );
    // The folder of the person gets no packages and no other lock file. The second package has none, also on the base.
    assert!(!world.root.join("packages/foo/pubspec.lock").exists());
    assert_eq!(
        fs::read_to_string(world.root.join("pubspec.lock"))?,
        "old\n"
    );
    assert!(!world.root.join(".dart_tool").exists());
    Ok(())
}

#[test]
fn another_fault_of_the_packages_of_the_base_commit_still_stops() -> Fine {
    for (name, spec, held, starts) in [
        ("pin-moved", "name: top\n", "moved\n", 1),
        ("pin-unreachable", "name: top\n", "unreachable\n", 1),
        ("pin-unknown", "name: top # unknown\n", "old\n", 2),
    ] {
        let (world, log) = world_with_a_lock(name, spec, held)?;
        let said = world.pin(&[])?;
        said.ends(2);
        let why = "cannot be resolved in the folder .";
        assert!(said.text.contains(why), "{name}: {}", said.text);
        assert!(!said.text.contains("does not fit"), "{}", said.text);
        assert_eq!(fs::read_to_string(log)?.lines().count(), starts, "{name}");
    }
    Ok(())
}

/// A new checkout has neither what a code generator writes nor the Python packages, and Git holds none of them.
#[test]
fn the_base_commit_is_judged_with_the_generated_files_and_the_python_packages_of_now() -> Fine {
    let files = [
        ("pubspec.yaml", "name: app\n"),
        ("lib/a.dart", "void main() {}\n"),
        (".gitignore", ".dart_tool/\n*.g.dart\n"),
        ("tools/requirements.txt", "attrs==25.4.0\n"),
        ("tools/one.py", "import attrs\n\nprint(attrs)\n"),
        (PAGES, &waits(2)),
    ];
    let mut world = World::new("pin-generated", &files)?;
    let sdk = world.root.with_file_name("sdk");
    fs::create_dir_all(sdk.join("bin"))?;
    fs::write(sdk.join("version"), "3.14.2")?;
    let dart = sdk.join("bin/dart");
    let script = "#!/bin/sh\n[ $1 != pub ] || { mkdir .dart_tool; echo '{}' >.dart_tool/package_config.json; exit; }\n[ $2 != format ] || { printf '%s\\n' '{\"path\":\"lib/a.dart\",\"source\":\"void main() {}\\n\"}'; exit; }\n[ -f lib/a.g.dart ] || { echo 'no generated file'; exit 1; }\n[ ! -f lib/b.made.dart ] || { echo 'a file that this commit does not ignore'; exit 1; }\necho '{\"version\":1,\"diagnostics\":[]}'\n";
    fs::write(&dart, script)?;
    fs::set_permissions(&dart, fs::Permissions::from_mode(0o755))?;
    let path = hard_eng::git::path_text(&sdk.join("bin"))?.to_owned();
    world.env = vec![("PATH".into(), format!("{path}:/usr/bin:/bin"))];
    world.put(LOCK, &newer()?)?;
    let said = world.pin(&[])?;
    said.ends(2);
    for stopped in ["stopped: dart-analyze: ", "stopped: py-types: "] {
        assert!(said.text.contains(stopped), "{}", said.text);
    }

    world.put("lib/a.g.dart", "// made\n")?;
    world.put("lib/b.made.dart", "// made\n")?;
    world.put(".gitignore", ".dart_tool/\n*.g.dart\n*.made.dart\n")?;
    world.put("tools/.venv/.gitignore", "*\n")?;
    world.put("tools/.venv/pyvenv.cfg", "version = 3.12.0\n")?;
    let packages = "tools/.venv/lib/python3.12/site-packages/attrs";
    world.put(&format!("{packages}/__init__.py"), "")?;
    world.put(&format!("{packages}/py.typed"), "")?;
    let said = world.pin(&["--write"])?;
    said.shows(&["hard-eng pin: judges that commit with 1 generated file and the Python packages of now, because Git holds none of its own"]);
    // Only the list of known faults is missing here.
    let stopped = said.text.lines().filter(|line| line.contains("stopped: "));
    let stopped: Vec<&str> = stopped.collect();
    assert!(
        matches!(stopped[..], [one] if one.starts_with("stopped: packages: ")),
        "{}",
        said.text
    );
    assert!(
        !said.text.contains("the files of the commit changed"),
        "{}",
        said.text
    );
    assert!(world.root.join(packages).join("py.typed").is_file());
    Ok(())
}

/// The list of known faults grows with the days, so the program need not be the cause.
#[test]
fn a_newly_published_package_fault_is_not_called_new_with_this_version() -> Fine {
    let world = World::new(
        "pin-package-fault",
        &[("requirements.txt", "attrs==25.4.0\n")],
    )?;
    let list = world.xdg.join("hard-eng/advisories");
    let faults = "attrs@25.4.0 GHSA-late CWE-79\n";
    let now = std::time::UNIX_EPOCH.elapsed()?.as_secs();
    fs::create_dir_all(list.join("osv-scalibr/PyPI"))?;
    fs::write(list.join("osv-scalibr/PyPI/all.zip"), faults)?;
    let digest = sha256_hex(faults.as_bytes());
    let record = format!("{{\"sha256\":\"{digest}\",\"confirmed\":{now}}}");
    fs::write(list.join("pypi.json"), record)?;
    world.put(LOCK, &newer()?)?;
    let said = world.pin(&[])?;
    said.ends(1);
    let row = said
        .text
        .lines()
        .find(|line| line.starts_with("packages attrs@25.4.0"));
    let row = row.ok_or_else(|| said.text.clone())?;
    assert!(
        row.ends_with(
            ": the list of known faults grows each day, so this need not come from this version"
        ),
        "{row}"
    );
    Ok(())
}

/// Its answers follow the files of the folder that it judges.
const APP_SDK: &str = r#"if [ "$1" = pub ]; then
  ! grep -qs broken pubspec.lock || exit 65
  mkdir -p .dart_tool
  echo '{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/","languageVersion":"3.0"}]}' > .dart_tool/package_config.json
  exit 0
fi
if grep -qs broken analysis_options.yaml; then
  echo 'timed out'
  exit 1
fi
if grep -q 'call()' lib/a.dart; then
  echo '{"version":1,"diagnostics":[{"code":"undefined_function","location":{"file":"lib/a.dart","range":{"start":{"line":2}}}}]}'
  exit 3
fi
echo '{"version":1,"diagnostics":[]}'
"#;

const CONFIG: &str = r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/","languageVersion":"3.0"}]}"#;
const SOURCE: &str = "lib/a.dart";
const OPTIONS: &str = "analysis_options.yaml";
const PUB_LOCK: &str = "pubspec.lock";

/// A Dart app with ten old waits, in a request that moves the program. The host judges it.
fn dart_request(name: &str, more: &[(&str, &str)]) -> Result<World, Box<dyn Error>> {
    let (old, rows) = (waits(10), entries(&[(WAITS, 10, 0)]));
    let base = [
        ("pubspec.yaml", "name: app\n"),
        (SOURCE, "void main() {}\n"),
        (".gitignore", ".dart_tool/\n"),
        (PAGES, &old),
        (FILE, &rows),
    ];
    let mut world = World::new(name, &[&base, more].concat())?;
    world.put(".dart_tool/package_config.json", CONFIG)?;
    let sdk = world.root.with_file_name("sdk");
    dart_sdk::dart(&sdk.join("bin/dart"), APP_SDK)?;
    fs::write(sdk.join("version"), "3.14.2")?;
    let path = hard_eng::git::path_text(&sdk.join("bin"))?.to_owned();
    world.env = vec![
        ("PATH".into(), format!("{path}:/usr/bin:/bin")),
        ("CI".into(), "true".into()),
    ];
    world.put(LOCK, &newer()?)?;
    world.run(&["install"])?.ends(0);
    Ok(world)
}

impl World {
    fn check_head(&self) -> Result<Said, Box<dyn Error>> {
        self.run(&["check", "--base", "HEAD"])
    }
}

#[test]
fn a_new_version_and_the_dart_repair_that_it_asks_for_pass_as_one_request() -> Fine {
    let world = dart_request("pin-dart-one", &[(SOURCE, "void main() {\n  call();\n}\n")])?;
    let said = world.check_head()?;
    said.ends(1);
    said.shows(&["lib/a.dart:2 undefined_function (dart-analyze)"]);
    // Generated files of now can bring such a finding into the base commit, so it is never written as old (#2035).
    let said = world.pin(&["--write"])?;
    said.ends(1);
    said.shows(&["js-format, js-types and dart-analyze are never counted as old here. Repair those that the present files have in this request, with .he/hard-eng setup for the format, then run .he/hard-eng whole"]);
    assert_eq!(world.held()?, entries(&[(WAITS, 10, 0)]));
    world.put(SOURCE, "void main() {}\n")?;
    world.check_head()?.ends(0);
    let said = world.pin(&[])?;
    said.ends(0);
    said.shows(&[
        "dart-analyze undefined_function: now 1, no first count, so none is allowed: new with this version",
        "repaired in this request, by the stored run of the present files",
    ]);
    world.old()?.ends(0);
    assert_eq!(world.held()?, entries(&[(WAITS, 10, 0)]));
    // An earlier program wrote it into the file of the branch.
    let earlier = entries(&[("dart-analyze undefined_function", 1, 0), (WAITS, 10, 0)]);
    world.put(FILE, &earlier)?;
    world.check_head()?.ends(0);
    Ok(())
}

#[test]
fn a_link_in_the_python_packages_is_never_written_through() -> Fine {
    let files = [
        (".gitignore", ".venv/\n"),
        ("requirements.txt", "attrs==25.4.0\n"),
        ("one.py", "import attrs\n\nprint(attrs)\n"),
    ];
    let world = World::new("pin-python-link", &files)?;
    world.put(LOCK, &newer()?)?;
    world.put(".venv/pyvenv.cfg", "version = 3.12.0\n")?;
    let beside = world.root.with_file_name("beside");
    fs::write(&beside, "own text\n")?;
    std::os::unix::fs::symlink(&beside, world.root.join(".venv/.gitignore"))?;
    world
        .pin(&[])?
        .shows(&["hard-eng pin: judges that commit with the Python packages of now, because Git holds none of its own"]);
    assert_eq!(fs::read_to_string(&beside)?, "own text\n");
    Ok(())
}

#[test]
fn a_base_that_the_new_version_cannot_judge_does_not_stop_the_request_that_repairs_it() -> Fine {
    const TOLD: &str = "old findings: this version cannot judge the base commit, so no first count rises, and a finding above what they still allow must go in this request";
    const STARTER: &str = "# app\n\nA new Flutter project.\n";
    for (name, file, bad, good) in [
        (
            "pin-dart-lock",
            PUB_LOCK,
            "# broken\npackages: {}\n",
            "packages: {}\n",
        ),
        ("pin-dart-options", OPTIONS, "# broken\n", "# whole\n"),
    ] {
        let world = dart_request(name, &[(file, bad), ("README.md", STARTER)])?;
        if file == OPTIONS {
            world.check_head()?.ends(1);
        }
        world.put(file, good)?;
        let said = world.check_head()?;
        said.ends(1);
        said.shows(&[
            "missing starter-readme: it is not known if this is old in the present files: 1 finding",
        ]);

        world.put("README.md", "# app\n")?;
        let said = world.check_head()?;
        said.ends(0);
        said.shows(&[TOLD]);

        world.put(PAGES, &waits(11))?;
        world.check_head()?.ends(1);
        world.put(PAGES, &waits(10))?;
        for rows in [
            entries(&[(WAITS, 11, 0)]),
            entries(&[(README, 1, 0), (WAITS, 10, 0)]),
        ] {
            world.put(FILE, &rows)?;
            let said = world.check_head()?;
            said.ends(1);
            said.shows(&[
                "hard-eng.old.json is not that of the base commit with what this version finds there",
            ]);
        }
    }
    Ok(())
}

#[test]
fn own_text_in_a_file_of_install_is_an_other_file() -> Fine {
    let world = World::new("pin-own-text", &[(PAGES, &waits(0))])?;
    world.put(LOCK, &newer()?)?;
    world.run(&["install"])?.ends(0);
    let line = "this request changes 1 other file too. Keep it to the repairs of this version, because it owes no old finding";
    assert!(!world.pin(&[])?.has(line));
    let text = fs::read_to_string(world.root.join("AGENTS.md"))?;
    world.put("AGENTS.md", &format!("{text}\nAn own rule.\n"))?;
    world.pin(&[])?.shows(&[line]);
    Ok(())
}

/// #2041: the lock file and what install writes for it are one move of a version, in each command.
#[test]
fn a_pure_move_of_the_program_is_only_a_version_until_one_byte_differs() -> Fine {
    let files = [(PAGES, "page = 1\n"), (LOCK, &older_release("0.1.18")?)];
    let world = World::new("pin-only-versions", &files)?;
    world.put(LOCK, &newer_release("0.1.24")?)?;
    world.run(&["install"])?.ends(0);
    let asked = || world.run(&["version-only", "--base", "HEAD"]);
    let said = asked()?;
    said.ends(0);
    said.shows(&[".he/hard-eng.lock: hard-eng 0.1.18 -> 0.1.24"]);
    world.put(FILE, "garbage")?;
    let said = asked()?;
    assert!(
        said.text.contains("hard-eng.old.json: first counts"),
        "{}",
        said.text
    );
    fs::remove_file(world.root.join(FILE))?;

    let hooks = ".agents/hooks.json";
    let text = fs::read_to_string(world.root.join(hooks))?;
    world.put(hooks, &format!("{text}\n"))?;
    let said = asked()?;
    said.ends(1);
    assert!(said.text.contains(hooks), "{}", said.text);
    world.put(hooks, &text)?;

    world.put(PAGES, "page = 2\n")?;
    let said = asked()?;
    said.ends(1);
    assert!(said.text.contains(PAGES), "{}", said.text);
    Ok(())
}

#[test]
fn pin_reads_the_lock_file_that_install_reads_and_leaves_out_what_install_writes() -> Fine {
    let world = World::new("pin-install", &[(PAGES, &waits(0))])?;
    let refused = world.run(&["install"])?;
    refused.ends(1);
    assert!(refused.text.contains(LOCK), "{}", refused.text);
    world.put(LOCK, &newer()?)?;
    world.run(&["install"])?.ends(0);
    assert!(world.root.join(".he/hard-eng").exists());
    world.whole()?;
    let said = world.pin(&[])?;
    said.ends(0);
    assert!(!said.text.contains("other file"), "{}", said.text);
    Ok(())
}

#[test]
fn a_fault_of_the_format_is_repaired_in_the_request_and_never_counted() -> Fine {
    let rows = entries(&[(README, 1, 1)]);
    let base = [("a.js", "export var  wide = 1\n"), (FILE, rows.as_str())];
    let world = World::new("pin-format", &base)?;
    world.put(LOCK, &newer()?)?;
    let said = world.pin(&["--write"])?;
    said.ends(1);
    said.shows(&[
        "js-format format: now 1, no first count, so none is allowed: new with this version",
        "js-format, js-types and dart-analyze are never counted as old here. Repair those that the present files have in this request, with hard-eng setup for the format, then run hard-eng whole",
    ]);
    let held = entries(&[(VAR, 1, 0), (README, 1, 1)]);
    assert_eq!(world.held()?, held);
    assert!(!held.contains(FORMAT));
    world.put("a.js", "export var wide = 1;\n")?;
    world.whole()?;
    world.pin(&[])?.ends(0);
    world.old()?.ends(0);
    assert_eq!(world.held()?, held);
    Ok(())
}

#[test]
fn a_job_that_stops_is_named_and_nothing_is_written() -> Fine {
    let files = [
        ("pubspec.yaml", "name: app\n"),
        ("lib/a.dart", "void main() {}\n"),
        (".gitignore", ".dart_tool/\n"),
        (PAGES, &waits(2)),
    ];
    let mut world = World::new("pin-stopped", &files)?;
    let sdk = world.root.with_file_name("sdk");
    fs::create_dir_all(sdk.join("bin"))?;
    fs::write(sdk.join("version"), "3.14.2")?;
    let dart = sdk.join("bin/dart");
    let path = hard_eng::git::path_text(&sdk.join("bin"))?.to_owned();
    world.env = vec![("PATH".into(), format!("{path}:/usr/bin:/bin"))];
    let analyzer = |script: &str| -> Fine {
        fs::write(&dart, format!("#!/bin/sh\n{script}\n"))?;
        Ok(fs::set_permissions(
            &dart,
            fs::Permissions::from_mode(0o755),
        )?)
    };
    world.put(LOCK, &newer()?)?;
    let resolves =
        "[ $1 != pub ] || { mkdir .dart_tool; echo '{}' >.dart_tool/package_config.json; exit; }";
    analyzer(&format!("{resolves}\necho 'timed out'\nexit 1"))?;
    let said = world.pin(&["--write"])?;
    said.ends(2);
    assert!(
        said.text.contains("stopped: dart-analyze: "),
        "{}",
        said.text
    );
    assert!(said.text.contains("nothing is written"), "{}", said.text);
    assert!(!world.root.join(FILE).exists());
    let old = world.old()?;
    old.ends(1);

    analyzer("[ \"$1\" != pub ]")?;
    let said = world.pin(&["--write"])?;
    said.ends(2);
    assert!(
        said.text.contains("the Dart packages of the commit"),
        "{}",
        said.text
    );

    analyzer(&format!(
        "{resolves}\n[ $2 != format ] || {{ printf '%s\\n' '{{\"path\":\"lib/a.dart\",\"source\":\"void main() {{}}\\n\"}}'; exit; }}\necho '{{\"version\":1,\"diagnostics\":[]}}'"
    ))?;
    world.pin(&["--write"])?.ends(0);
    assert_eq!(world.held()?, entries(&[(WAITS, 2, 0)]));
    Ok(())
}

#[test]
fn another_program_than_the_new_lock_names_and_a_wrong_lock_are_refused() -> Fine {
    let world = World::new("pin-wrong", &[(PAGES, &waits(1))])?;
    let good = newer()?;
    let other = "4".repeat(64);
    let archive = "a".repeat(64);
    for (content, why) in [
        (
            lock(&other, &"3".repeat(64))?,
            "Next step: sh .he/fetch.sh .he/hard-eng.lock <new file>, then run that program",
        ),
        (
            lock(own()?, &"2".repeat(64))?,
            "names one program that moves and one that does not",
        ),
        (good.replace("lock 1", "lock 2"), "the first line is not"),
        (good.replace("https://", "http://"), "is not https"),
        (good.replace(&archive, "aa"), "is not '<platform>"),
        (good.replace("darwin-arm64 ", "darwin-x64 "), "names"),
        (good.replace(' ', "\t"), "the first line is not"),
        ("hard-eng-lock 1\n".to_owned(), "names no program"),
        (
            good.replace("darwin-arm64 ", "linux-x64 "),
            "it has two lines for linux-x64",
        ),
    ] {
        world.put(LOCK, &content)?;
        for more in [&[][..], &["--write"]] {
            let said = world.pin(more)?;
            said.ends(2);
            assert!(said.text.contains(why), "{why}: {}", said.text);
        }
        let old = world.old()?;
        old.ends(1);
    }
    fs::remove_file(world.root.join(LOCK))?;
    let gone = world.pin(&["--write"])?;
    gone.ends(2);
    assert!(
        gone.text.contains("there is no .he/hard-eng.lock"),
        "{}",
        gone.text
    );
    assert!(!world.has_started_a_job());
    assert!(!world.root.join(FILE).exists());
    Ok(())
}

#[test]
fn no_first_count_rises_with_no_moved_lock_or_above_the_run_of_the_base() -> Fine {
    let rows = entries(&[(WAITS, 2, 1)]);
    let world = World::new("pin-raise", &[(PAGES, &waits(4)), (FILE, &rows)])?;
    let raised = entries(&[(WAITS, 4, 0)]);
    let kept = |is_kept: bool| -> Fine {
        world.whole()?;
        let old = world.old()?;
        let line = "hard-eng.old.json is not that of the base commit";
        assert_eq!(!old.text.contains(line), is_kept, "{}", old.text);
        assert_eq!(old.code == Some(0), is_kept, "{}", old.text);
        Ok(())
    };
    // The program that the older lock names, so this one gives it the command.
    let older = world.xdg.join("hard-eng/programs").join("1".repeat(64));
    fs::create_dir_all(&older)?;
    fs::copy(env!("CARGO_BIN_EXE_hard-eng"), older.join("hard-eng"))?;
    world.whole()?;
    world.put(FILE, &raised)?;
    kept(false)?;
    world.put(LOCK, &newer()?)?;
    kept(true)?;
    for more in [(WAITS, 5, 0), (README, 1, 0)] {
        let rows = entries(&[(WAITS, 4, 0), more]);
        let rows = if more.0 == WAITS {
            entries(&[more])
        } else {
            rows
        };
        world.put(FILE, &rows)?;
        kept(false)?;
        let said = world.pin(&[])?;
        said.ends(1);
        assert!(
            said.text.contains("is not what this run gives"),
            "{}",
            said.text
        );
    }
    fs::remove_dir_all(world.xdg.join("hard-eng/store"))?;
    world.put(FILE, &raised)?;
    let unknown = world.old()?;
    unknown.ends(1);
    unknown.shows(&["Next step: hard-eng pin --base HEAD"]);
    world.whole()?;
    world.pin(&[])?.ends(0);
    kept(true)
}

#[test]
fn a_request_that_owes_by_its_own_word_counts_on_from_the_new_first_counts() -> Fine {
    let rows = entries(&[(README, 1, 1)]);
    let world = World::new("pin-owes", &[(PAGES, &waits(10)), (FILE, &rows)])?;
    world.put(LOCK, &newer()?)?;
    world.pin(&["--write"])?.ends(0);
    let owes = ["old", "--base", "HEAD", "--kind", "ordinary"];
    world.whole()?;
    let said = world.run(&owes)?;
    said.ends(1);
    said.shows(&["This request must clear 1 finding"]);
    world.put(PAGES, &waits(9))?;
    world.whole()?;
    world.run(&["old", "count", "--base", "HEAD"])?.ends(0);
    assert_eq!(world.held()?, entries(&[(README, 1, 2), (WAITS, 10, 1)]));
    world.run(&owes)?.ends(0);
    world.pin(&[])?.ends(0);
    Ok(())
}

#[test]
fn a_project_in_a_folder_is_judged_there_and_a_secret_is_never_counted() -> Fine {
    let mut world = World::new("pin-folder", &[])?;
    let old = older()?;
    for (file, content) in [
        (LOCK, old.as_str()),
        (PAGES, &waits(1)),
        (
            "notes.txt",
            "key = PLANTED-1\npostgres://app:p4sswQz@db.prod.test/app\n",
        ),
    ] {
        world.put(&format!("apps/shop/{file}"), content)?;
    }
    world.put("tests/other.py", &waits(5))?;
    world.commit()?;
    world.root.push("apps/shop");
    world.put(LOCK, &newer()?)?;
    let said = world.pin(&["--write"])?;
    said.ends(1);
    said.shows(&[
        "secrets test.planted: now 1, no first count, so none is allowed: new with this version",
        "a finding of the jobs secrets and switch-offs-added is never old. Clear it in this request, then run hard-eng whole",
        "A made-up login passes in an address at example.com, example.net, example.org or a host below them, such as db.example.com",
    ]);
    assert_eq!(world.held()?, entries(&[(WAITS, 1, 0)]));
    world.old()?.ends(1);
    world.put("notes.txt", "key\n")?;
    world.whole()?;
    world.pin(&["--write"])?.ends(0);
    assert_eq!(world.held()?, entries(&[(WAITS, 1, 0)]));
    world.old()?.ends(0);
    Ok(())
}

#[test]
fn wrong_words_give_the_form_of_the_command() -> Fine {
    let world = World::new("pin-words", &[])?;
    for words in [
        &["pin"][..],
        &["pin", "--base"],
        &["pin", "--base", "HEAD", "--write", "--write"],
        &["pin", "--base", "HEAD", "--all"],
    ] {
        let said = world.run(words)?;
        said.ends(2);
        said.shows(&["usage: hard-eng pin --base <commit> [--root <dir>] [--write]"]);
    }
    Ok(())
}

const REQUEST: &str = "pull_request";

impl World {
    /// `check` of the present files, as the workflow runs it for this event.
    fn check(&self, base: &str, event: &str) -> Result<Said, Box<dyn Error>> {
        let head = git(&self.root, &["rev-parse", "HEAD"])?;
        let records = self.xdg.join("check");
        let mut world = World {
            root: self.root.clone(),
            xdg: self.xdg.clone(),
            env: self.env.clone(),
        };
        let env = [
            ("CI", "true"),
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_EVENT_NAME", event),
            (
                "GITHUB_WORKFLOW_REF",
                "o/r/.github/workflows/ci.yml@refs/heads/main",
            ),
            ("GITHUB_RUN_ID", "1"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("GITHUB_SHA", &head),
        ];
        let env = env.map(|(name, value)| (name.to_owned(), value.to_owned()));
        world.env.extend(env);
        let records = hard_eng::git::path_text(&records)?;
        world.run(&["check", "--base", base, "--records", records])
    }
}

/// The counts of the base commit need its settings, and the new version takes only the repaired ones.
#[test]
fn repaired_settings_and_the_new_version_pass_together_in_a_project_with_old_counts() -> Fine {
    let bad = "{ \"schema_version\": 1, \"of_before\": true }\n";
    let rows = entries(&[(WAITS, 10, 0), (README, 1, 0)]);
    let files = [(PAGES, &*waits(10)), (FILE, &*rows), ("hard-eng.json", bad)];
    for (name, repaired) in [
        ("pin-repaired", Some("{ \"schema_version\": 1 }\n")),
        ("pin-removed", None),
    ] {
        let world = World::new(name, &files)?;
        world.put(LOCK, &newer()?)?;
        match repaired {
            Some(text) => world.put("hard-eng.json", text)?,
            None => fs::remove_file(world.root.join("hard-eng.json"))?,
        }
        world.run(&["install"])?.ends(0);
        let said = world.check("HEAD", REQUEST)?;
        said.ends(0);
        let line = "hard-eng pin: this version refuses the hard-eng.json of the base commit, so it judges that commit with the present one";
        assert!(said.text.contains(line), "{}", said.text);
    }
    Ok(())
}

#[test]
fn a_move_with_a_change_of_the_project_is_judged_by_the_jobs_of_check() -> Fine {
    let world = World::new("pin-mixed", &[("src/a.py", "one = 1\n")])?;
    world.put(LOCK, &older_release("1.10.0")?)?;
    world.commit()?;
    world.put(LOCK, &newer_release("1.11.0")?)?;
    world.run(&["install"])?.ends(0);
    world.put(PAGES, &waits(1))?;
    let said = world.run(&["check", "--base", "HEAD"])?;
    said.ends(1);
    let found = "tests/pages.py:2 fixed-waits-tests: the test waits a fixed time.";
    assert!(said.text.contains(found), "{}", said.text);
    world.put(PAGES, &waits(0))?;
    world.run(&["check", "--base", "HEAD"])?.ends(0);
    Ok(())
}

#[test]
fn a_move_that_changes_a_tracked_hook_is_judged_alike_with_and_without_its_hooks_path() -> Fine {
    let files = [
        (PAGES, waits(2)),
        (".githooks/pre-push", "#!/bin/sh\ntrue\n".to_owned()),
    ];
    let files = files.each_ref().map(|(file, text)| (*file, text.as_str()));
    let world = World::new("pin-hook", &files)?;
    let hook = world.root.join(".githooks/pre-push");
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))?;
    world.commit()?;
    git(&world.root, &["config", "core.hooksPath", ".githooks"])?;
    world.put(LOCK, &newer()?)?;
    world.run(&["install"])?.ends(0);
    let written = fs::read_to_string(&hook)?;
    assert!(written.contains("# hard-eng pre-push"), "{written}");
    world.whole()?;
    world.pin(&["--write"])?.ends(0);
    world.whole()?;
    let judged = || -> Result<[String; 3], Box<dyn Error>> {
        let checked = world.run(&["check", "--base", "HEAD"])?;
        checked.ends(0);
        let pinned = world.pin(&[])?;
        pinned.ends(0);
        let old = world.old()?;
        old.ends(0);
        Ok([checked.text, pinned.text, old.text])
    };
    let here = judged()?;
    git(&world.root, &["config", "--unset", "core.hooksPath"])?;
    let there = judged()?;
    assert_eq!(here, there);
    Ok(())
}
