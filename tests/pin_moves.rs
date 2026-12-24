mod command;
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

/// Each wait is one finding on a line of its own.
fn waits(count: usize) -> String {
    let mut text = "page = __import__(\"playwright\")\n".to_owned();
    for number in 1..=count {
        let _ = writeln!(text, "page.wait_for_timeout({number})");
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
    first.shows(&["hard-eng pin: the version does not move"]);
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
    world.pin(&[])?.ends(0);
    let old = world.old()?;
    old.ends(0);
    old.shows(&["the kind is version-only, because this change moves .he/hard-eng.lock"]);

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

    let rows = entries(&[(WAITS, 10, 2)]);
    let world = World::new("pin-fewer", &[(PAGES, &waits(8)), (FILE, &rows)])?;
    world.put(LOCK, &newer()?)?;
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
    world.put(PAGES, &waits(4))?;
    world.whole()?;
    world.pin(&["--write"])?.ends(0);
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
    let at = |version: &str, program: &str| -> Result<String, Box<dyn Error>> {
        let text = lock(program, &"3".repeat(64))?;
        let release = format!("https://github.com/o/he/releases/download/hard-eng-{version}/");
        Ok(text.replace(
            "https://example.invalid/hard-eng-",
            &format!("{release}hard-eng-{version}-"),
        ))
    };
    let rows = entries(&[(WAITS, 1, 0)]);
    let world = World::new("pin-older", &[(PAGES, &waits(1)), (FILE, &rows)])?;
    let old = at("1.10.0", &"1".repeat(64))?.replace(&"3".repeat(64), &"2".repeat(64));
    world.put(LOCK, &old)?;
    world.commit()?;
    world.whole()?;
    world.put(LOCK, &at("1.9.0", own()?)?)?;
    let why = ".he/hard-eng.lock names hard-eng 1.9.0, and the base commit names 1.10.0, which is newer. Next step: take .he/hard-eng.lock from the base branch";
    let said = world.pin(&["--write"])?;
    said.ends(2);
    assert!(said.text.contains(why), "{}", said.text);
    let said = world.old()?;
    said.ends(1);
    said.shows(&[why]);
    world.put(LOCK, &at("1.11.0", own()?)?)?;
    world.pin(&["--write"])?.ends(0);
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
        "js-format and js-types are never counted as old here. Repair them in this request: hard-eng setup, then hard-eng whole",
        "js-lint judges a changed file whole, so these stop the first change of each file named here",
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
        let old = world.old()?;
        let line = "hard-eng.old.json is not that of the base commit";
        assert_eq!(!old.text.contains(line), is_kept, "{}", old.text);
        assert_eq!(old.code == Some(0), is_kept, "{}", old.text);
        Ok(())
    };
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
        ("notes.txt", "key = PLANTED-1\n"),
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
    ]);
    assert_eq!(world.held()?, entries(&[(WAITS, 1, 0)]));
    world.put("notes.txt", "no key\n")?;
    world.whole()?;
    world.pin(&["--write"])?.ends(0);
    assert_eq!(world.held()?, entries(&[(WAITS, 1, 0)]));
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
