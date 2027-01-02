mod scratch;
mod steps;

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use steps::copy_gate;

type Tested = Result<(), Box<dyn Error>>;

const CARGO: &str = r#"#!/bin/sh
echo "$*" >> "$CALLS"
made() {
    [ "${BUILD:-}" != "$1" ] || exit 101
    printf '{"reason":"compiler-artifact","profile":{"test":false},"executable":"/other"}\n'
    printf '{"reason":"compiler-artifact","profile":{"test":true},"executable":"%s"}\n' "$(dirname "$0")/$1"
}
case "$*" in
    fmt*) exit "${FMT:-0}" ;;
    *--doc*) exit "${DOC:-0}" ;;
    *'test --locked --bin'*) exit "${MAIN:-0}" ;;
    clippy*) exit "${CLIPPY:-0}" ;;
    rustc*' --test all '*) made all ;;
    rustc*' --lib '*) made library ;;
esac
"#;

/// The programs that the gate builds from the test code.
const PROGRAMS: [(&str, &str); 2] = [
    (
        "all",
        r#"#!/bin/sh
# A run of a test part asks for a log file too; the calls are told without it.
said="$*"; words=${said% --logfile *}
echo "all $words" >> "$CALLS"
[ -z "${RUST_TEST_THREADS:-}" ] || echo "threads $RUST_TEST_THREADS" >> "$CALLS"
case "$words" in
    *--list*) [ -z "${GIT_DIR:-}${GIT_INDEX_FILE:-}" ] || echo "GIT_DIR=$GIT_DIR" >> "$CALLS"; cat "$TESTS"; exit "${LISTED:-0}" ;;
    *screen_browser::*) exit "${BROWSER:-0}" ;;
    *caught::script*) sh release/x.sh || { echo "thread 'caught::script' panicked at tests/all/../caught.rs:9:5:"; echo "test result: FAILED"; exit 101; } ;;
    *caught::fresh*) sh release/new.sh || { echo "thread 'caught::fresh' panicked at tests/all/../caught.rs:19:5:"; echo "test result: FAILED"; exit 101; } ;;
    *caught::*) "$CARGO_TARGET_DIR/debug/hard-eng" "$@" || {
        case ${BROKE:-} in
        "") echo "thread 'caught::new' panicked at tests/all/../caught.rs:29:5:" ;;
        setup) echo "Error: the program refused --new-flag" ;;
        helper) echo "thread 'caught::new' panicked at tests/all/../scratch.rs:4:9:" ;;
        module) echo "thread 'caught::new' panicked at tests/all/../caught/mod.rs:4:9:" ;;
        esac
        [ "${BROKE:-}" = start ] || echo "test result: FAILED"
        exit 101
    } ;;
    *) exit "${FILES:-0}" ;;
esac
"#,
    ),
    (
        "library",
        "#!/bin/sh\necho library >> \"$CALLS\"\nexit \"${LIBRARY:-0}\"\n",
    ),
];

/// The parts that the host runs side by side.
const PARTS: usize = 32;

struct World {
    dir: PathBuf,
}

struct Ran {
    code: Option<i32>,
    err: String,
    calls: Vec<String>,
}

impl World {
    /// A project whose program of tests names these.
    fn new(name: &str, tests: &[&str]) -> Result<World, Box<dyn Error>> {
        let dir = scratch::scratch(name)?;
        for (name, text) in [("cargo", CARGO)].iter().chain(&PROGRAMS) {
            let file = dir.join(name);
            fs::write(&file, text)?;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
        }
        let listed: String = tests.iter().map(|test| format!("{test}: test\n")).collect();
        fs::write(dir.join("tests"), listed)?;
        Ok(World { dir })
    }

    fn gate(&self, words: &[&str], more: &[(&str, &str)]) -> Result<Ran, Box<dyn Error>> {
        self.gate_in(Path::new(env!("CARGO_MANIFEST_DIR")), words, more)
    }

    /// One part, with programs that a build made before.
    fn part(&self, part: &str, more: &[(&str, &str)]) -> Result<Ran, Box<dyn Error>> {
        let programs = hard_eng::git::path_text(&self.dir)?;
        self.gate(&["tests", part, programs], more)
    }

    fn gate_in(
        &self,
        root: &Path,
        words: &[&str],
        more: &[(&str, &str)],
    ) -> Result<Ran, Box<dyn Error>> {
        let calls = self.dir.join("calls");
        fs::write(&calls, "")?;
        let path = std::env::var_os("PATH").ok_or("missing PATH")?;
        let dirs = std::iter::once(self.dir.clone()).chain(std::env::split_paths(&path));
        let out = Command::new(root.join("gate.sh"))
            .args(words)
            .env("PATH", std::env::join_paths(dirs)?)
            .env("CALLS", &calls)
            .env("TESTS", self.dir.join("tests"))
            .env_remove("GITHUB_ACTIONS")
            .env_remove("GITHUB_BASE_REF")
            .env_remove("GITHUB_REF")
            .env_remove("RUST_TEST_THREADS")
            .envs(more.iter().copied())
            .output()?;
        Ok(Ran {
            code: out.status.code(),
            err: String::from_utf8(out.stderr)?,
            calls: fs::read_to_string(&calls)?
                .lines()
                .map(str::to_owned)
                .collect(),
        })
    }

    /// The tests that each part runs.
    fn parts(&self, count: usize) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
        (1..=count)
            .map(|part| {
                let ran = self.part(&format!("{part}/{count}"), &[])?;
                assert_eq!(ran.code, Some(0), "{}", ran.err);
                Ok(names_of(&ran))
            })
            .collect()
    }
}

/// The tests that a run of the gate started.
fn names_of(ran: &Ran) -> Vec<String> {
    let started = ran.calls.iter();
    let started = started.filter_map(|call| call.strip_prefix("all --exact "));
    let names = started.flat_map(|names| names.split(' '));
    let names = names.filter(|name| !name.starts_with("--"));
    names.map(str::to_owned).collect()
}

/// #1708: `versions` reads the workflows of this project, and a new project gets the texts of `text/`.
#[test]
fn the_workflows_for_new_projects_pin_the_same_actions_as_our_own() {
    let own = [
        include_str!("../.github/workflows/build.yml"),
        include_str!("../.github/workflows/ci.yml"),
        include_str!("../.github/workflows/guides.yml"),
        include_str!("../.github/workflows/pins.yml"),
    ];
    let shipped = [
        include_str!("../text/apple.yml"),
        include_str!("../text/ci.yml"),
    ];
    let pins = |texts: &[&str]| -> BTreeSet<(String, String)> {
        let lines = texts.iter().flat_map(|text| text.lines());
        let uses = lines.filter_map(|line| line.split_once("uses: ")?.1.split_once('@'));
        let repository = |path: &str| path.split('/').take(2).collect::<Vec<_>>().join("/");
        uses.map(|(path, pin)| (repository(path), pin.trim().to_owned()))
            .collect()
    };
    let (own, shipped) = (pins(&own), pins(&shipped));
    let names: BTreeSet<&String> = own.iter().map(|(name, _)| name).collect();
    assert_eq!(names.len(), own.len(), "one action has two pins: {own:?}");
    let other: Vec<_> = shipped.difference(&own).collect();
    assert!(!shipped.is_empty() && other.is_empty(), "{other:?}");
}

fn seconds() -> Result<Vec<(String, u32)>, Box<dyn Error>> {
    include_str!("seconds.txt")
        .lines()
        .map(|line| {
            let (seconds, name) = line.split_once(' ').ok_or("seconds and a name")?;
            Ok((name.to_owned(), seconds.parse()?))
        })
        .collect()
}

fn test_files() -> Result<BTreeSet<String>, Box<dyn Error>> {
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|end| end == "rs") {
            let name = path.file_stem().and_then(|name| name.to_str());
            names.insert(name.ok_or("a plain name")?.to_owned());
        }
    }
    Ok(names)
}

fn one_test_of_each(files: &BTreeSet<String>) -> Vec<String> {
    files.iter().map(|name| format!("{name}::works")).collect()
}

fn world_of(name: &str, tests: &[String]) -> Result<World, Box<dyn Error>> {
    World::new(name, &tests.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn the_parts_together_run_every_test_one_time_also_of_a_new_file() -> Tested {
    let mut tests = one_test_of_each(&test_files()?);
    tests.push("a_new_file::works".into());
    tests.push("a_new_file::deep::works_too".into());
    tests.push("new_file::works".into());
    // The longest files are cut, and the tests of one go to several parts.
    tests.extend(
        (0..9).flat_map(|n| ["owed", "screen_apps"].map(|file| format!("{file}::more_{n}"))),
    );
    let world = world_of("gate-parts", &tests)?;
    tests.sort();
    for count in [1, 2, 9, 16, 32] {
        let mut ran: Vec<String> = world.parts(count)?.concat();
        ran.sort();
        assert_eq!(ran, tests, "{count} parts");
    }
    Ok(())
}

const TIMED: [&str; 4] = [
    "check::alarms::many_lines_with_exceptions_are_judged_in_a_time_that_grows_with_their_number",
    "guard::many_values_do_not_slow_the_guard",
    "screen_layout::the_measure_time_grows_in_line_with_the_page",
    "settled::the_first_check_starts_its_jobs_before_it_has_read_the_installed_files",
];
const ALONE: [&str; 3] = [
    "check::alarms::correct_code_of_a_large_size_is_judged_in_a_time_that_grows_with_its_size",
    "screen_browser::a_clean_page_of_each_kind_has_no_finding",
    "screen_browser::a_planted_fault_of_each_kind_is_a_new_finding",
];

#[test]
fn a_test_with_a_time_runs_once_in_its_own_part_and_in_a_gate_of_one_part() -> Tested {
    let mut tests = [&TIMED[..], &ALONE, &["one::works"]].concat();
    // The test program lists its tests in this order.
    tests.sort_unstable();
    let world = World::new("gate-timed", &tests)?;
    let programs = hard_eng::git::path_text(&world.dir)?;
    for (word, wanted) in [("timed", &TIMED[..]), ("alone", &ALONE[..])] {
        let ran = world.gate(&[word, programs], &[])?;
        assert_eq!(ran.code, Some(0), "{}", ran.err);
        let mut told = names_of(&ran);
        told.sort();
        assert_eq!(told, wanted);
        let is_one_by_one = ran.calls.iter().any(|call| call == "threads 1");
        assert_eq!(is_one_by_one, word == "timed", "{:?}", ran.calls);
        assert_eq!(
            world.gate(&[word, programs], &[("FILES", "101")])?.code,
            Some(101)
        );
        let kept: Vec<&str> = tests
            .iter()
            .copied()
            .filter(|test| *test != wanted[0])
            .collect();
        let gone = World::new("gate-timed-gone", &kept)?;
        let ran = gone.gate(&[word, hard_eng::git::path_text(&gone.dir)?], &[])?;
        assert_eq!((ran.code, names_of(&ran)), (Some(1), Vec::new()));
        assert!(ran.err.contains("is gone"), "{}", ran.err);
    }
    for (count, wanted) in [
        (1, tests.clone()),
        (2, [&["one::works"][..], &ALONE[1..]].concat()),
    ] {
        let mut told = world.parts(count)?.concat();
        told.sort();
        assert_eq!(told, wanted, "{count} parts");
    }
    Ok(())
}

#[test]
fn the_one_program_holds_every_test_file() -> Tested {
    let text = include_str!("all/main.rs");
    let wanted: String = test_files()?
        .iter()
        .map(|name| format!("#[path = \"../{name}.rs\"]\nmod {name};\n"))
        .collect();
    assert_eq!(text, wanted, "tests/all/main.rs lists each file of tests/");
    let named = include_str!("../Cargo.toml").matches("[[test]]").count();
    assert_eq!(named, 1, "the gate runs only the program of all files");
    Ok(())
}

#[test]
fn the_work_of_the_parts_is_even() -> Tested {
    const EACH: u32 = 24;
    let known: BTreeMap<String, u32> = seconds()?.into_iter().collect();
    let tests: Vec<String> = test_files()?
        .iter()
        .flat_map(|file| (0..EACH).map(move |n| format!("{file}::works_{n}")))
        .collect();
    let world = world_of("gate-even", &tests)?;
    let work = |name: &String| name.split("::").next().and_then(|file| known.get(file));
    let loads: Vec<u32> = world
        .parts(PARTS)?
        .iter()
        .map(|names| names.iter().map(|name| work(name).unwrap_or(&3)).sum())
        .collect();
    let most = loads.iter().copied().max().ok_or("no part")?;
    let even = loads.iter().sum::<u32>() / u32::try_from(PARTS)?;
    assert!(
        most <= even + even / 5,
        "{loads:?} seconds, each {EACH} times"
    );
    Ok(())
}

#[test]
fn the_table_of_seconds_names_each_test_file_one_time() -> Tested {
    let mut files = test_files()?;
    for (name, _) in seconds()? {
        assert!(files.remove(&name), "{name} is gone or stands twice");
    }
    assert!(
        files.is_empty(),
        "tests/seconds.txt has no line for {files:?}. Measure each and add `<seconds> <file>`."
    );
    Ok(())
}

#[test]
fn a_part_that_is_not_there_and_unknown_words_are_refused_before_any_test() -> Tested {
    let world = World::new("gate-words", &["one::works"])?;
    for words in [
        &["tests"][..],
        &["tests", "0/4"],
        &["tests", "5/4"],
        &["tests", "3/3"],
        &["tests", "1"],
        &["tests", "1/4/4"],
        &["tests", "1/4"],
        &["tests", "0/4", "programs"],
        &["tests", "5/4", "programs"],
        &["tests", "17/16", "programs"],
        &["tests", "10/9", "programs"],
        &["tests", "01/16", "programs"],
        &["tests", "1/100", "programs"],
        &["tests", "1/4", "programs", "more"],
        &["build"],
        &["build", ""],
        &["lint", "more"],
        &["library", "more"],
        &["other"],
    ] {
        let ran = world.gate(words, &[])?;
        assert_eq!(ran.code, Some(2), "{words:?}");
        assert!(!ran.err.is_empty(), "{words:?}");
        assert_eq!(ran.calls, Vec::<String>::new(), "{words:?}");
    }
    let ran = world.part("3/3", &[])?;
    assert_eq!(ran.code, Some(2));
    assert_eq!(ran.calls, ["all --list --format terse"], "an empty part");
    Ok(())
}

#[test]
fn a_part_that_cannot_know_the_tests_starts_no_test() -> Tested {
    let whole = World::new("gate-list", &["one::works", "two::works"])?;
    let none = World::new("gate-no-tests", &[])?;
    for (world, listed) in [(&whole, "101"), (&none, "101"), (&none, "0")] {
        for part in ["1/1", "1/2", "2/2"] {
            let ran = world.part(part, &[("LISTED", listed)])?;
            assert_eq!(ran.code, Some(1), "{part}");
            assert_eq!(ran.calls.len(), 1, "{part}: {:?}", ran.calls);
        }
    }
    let empty = none.part("1/1", &[])?;
    assert!(empty.err.contains("no test is listed"), "{}", empty.err);
    Ok(())
}

#[test]
fn the_lint_part_refuses_a_switch_off_in_any_file() -> Tested {
    let world = World::new("gate-switch-off", &["one::works"])?;
    let root = world.dir.join("project");
    fs::create_dir_all(root.join("src"))?;
    copy_gate(&root)?;
    let git = hard_eng::work::tool_command(Path::new("git"), &root)
        .args(["init", "-q"])
        .status()?;
    assert!(git.success());
    let file = root.join("src/lib.rs");
    fs::write(&file, "pub fn one() {}\n")?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    let refused = |attribute: &str| -> Tested {
        fs::write(&file, format!("{attribute}\nfn one() {{}}\n"))?;
        let ran = world.gate_in(&root, &["lint"], &[])?;
        assert_eq!(ran.code, Some(1), "{attribute}");
        assert!(ran.err.contains("switch-off"), "{attribute}: {}", ran.err);
        assert!(ran.err.contains("src/lib.rs"), "{attribute}: {}", ran.err);
        Ok(())
    };
    let plain = format!("#[{}(dead_code)]", "allow");
    let off = "ignore";
    for attribute in [
        plain.clone(),
        format!("#[/* why */ {off}]"),
        format!("#[ // why\n    {off}]"),
        format!("#[cfg_attr(unix, /**/{off})]"),
        format!("#[cfg_attr(unix, {off})]"),
        format!("#[cfg_attr(all(), {off})]"),
        format!("#[cfg_attr(\n    any(unix, windows),\n    {off} = \"x\"\n)]"),
    ] {
        refused(&attribute)?;
    }
    let gone = root.join("src/a=gone.rs");
    fs::write(&gone, "pub fn two() {}\n")?;
    let added = hard_eng::work::tool_command(Path::new("git"), &root)
        .args(["add", "-A"])
        .status()?;
    assert!(added.success());
    refused(&plain)?;
    fs::remove_file(gone)?;
    refused(&plain)?;
    std::os::unix::fs::symlink("nowhere.rs", root.join("src/link.rs"))?;
    refused(&plain)?;
    fs::write(&file, "#[cfg_attr(unix, inline)]\nfn ignore() {}\n")?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    Ok(())
}

#[test]
fn the_lint_part_refuses_a_test_file_that_a_list_lacks_and_a_name_with_no_file() -> Tested {
    let world = World::new("gate-lists", &["one::works"])?;
    let root = world.dir.join("project");
    fs::create_dir_all(root.join("tests/all"))?;
    copy_gate(&root)?;
    let git = hard_eng::work::tool_command(Path::new("git"), &root)
        .args(["init", "-q"])
        .status()?;
    assert!(git.success());
    let program = "#[path = \"../one.rs\"]\nmod one;\n";
    let two = "#[path = \"../two.rs\"]\nmod two;\n";
    for (file, listed, times, list) in [
        ("one.rs", program.to_owned(), "3 one\n", ""),
        (
            "one.rs",
            format!("{program}{two}"),
            "3 one\n",
            "tests/all/main.rs",
        ),
        (
            "one.rs",
            program.to_owned(),
            "3 one\n1 two\n",
            "tests/seconds.txt",
        ),
        (
            "two.rs",
            program.to_owned(),
            "3 one\n1 two\n",
            "tests/all/main.rs",
        ),
        (
            "two.rs",
            format!("{program}{two}"),
            "3 one\n",
            "tests/seconds.txt",
        ),
        (
            "two.rs",
            format!("{program}{two}"),
            "3 one\n1 two\n4 two\n",
            "tests/seconds.txt",
        ),
        (
            "two.rs",
            format!("{program}{two}"),
            "3 one\n1 two\n3 six\n3 six\n",
            "tests/seconds.txt",
        ),
        ("two.rs", format!("{program}{two}"), "3 one\n1 two\n", ""),
    ] {
        fs::write(root.join("tests").join(file), "")?;
        fs::write(root.join("tests/all/main.rs"), &listed)?;
        fs::write(root.join("tests/seconds.txt"), times)?;
        let ran = world.gate_in(&root, &["lint"], &[])?;
        assert_eq!(
            ran.code,
            Some(i32::from(!list.is_empty())),
            "{listed} {times}"
        );
        assert!(ran.err.contains(list), "{}", ran.err);
    }
    fs::create_dir(root.join("tests/three"))?;
    fs::write(root.join("tests/three/main.rs"), "")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(ran.err.contains("tests/three/main.rs"), "{}", ran.err);
    Ok(())
}

#[test]
fn the_lint_part_runs_no_test_and_the_whole_gate_runs_both() -> Tested {
    let world = World::new("gate-lint", &["one::works"])?;
    let lint = [
        "fmt --all --check",
        "clippy --locked --all-targets -- -D warnings",
    ];
    let ran = world.gate(&["lint"], &[])?;
    assert_eq!(
        (ran.code, ran.calls),
        (Some(0), lint.map(String::from).to_vec())
    );
    for tool in ["CLIPPY", "FMT"] {
        assert_eq!(world.gate(&["lint"], &[(tool, "101")])?.code, Some(101));
    }
    let whole = world.gate(&[], &[])?;
    assert_eq!(whole.code, Some(0));
    let rustc = |target: &str| {
        format!(
            "rustc --locked --profile test --message-format json-render-diagnostics {target} -- -C opt-level=0"
        )
    };
    let library = [rustc("--lib"), "library".to_owned()];
    let build = [
        "test --locked --doc".to_owned(),
        "test --locked --bin hard-eng".to_owned(),
        rustc("--test all"),
    ];
    let tests = ["all --list --format terse", "all --exact one::works"].map(String::from);
    let lint = lint.map(String::from);
    assert_eq!(whole.calls, [&lint[..], &library, &build, &tests].concat());
    assert_eq!(world.gate(&["library"], &[])?.calls, library);
    for words in [&["library"][..], &[]] {
        assert_eq!(world.gate(words, &[("LIBRARY", "101")])?.code, Some(101));
    }
    let ran = world.part("1/1", &[("FILES", "101")])?;
    assert_eq!((ran.code, ran.calls), (Some(101), tests.to_vec()));
    assert_eq!(world.gate(&[], &[("FILES", "101")])?.code, Some(101));
    Ok(())
}

#[test]
fn a_program_that_was_not_built_starts_no_test() -> Tested {
    let world = World::new("gate-build", &["one::works"])?;
    let left = |step: (&str, &str)| -> Result<Vec<String>, Box<dyn Error>> {
        let ran = world.gate(&[], &[step])?;
        assert_ne!(ran.code, Some(0), "{step:?}");
        let tests = ["all"];
        Ok(ran
            .calls
            .into_iter()
            .filter(|call| tests.contains(&call.split(' ').next().unwrap_or_default()))
            .collect())
    };
    for step in [
        ("DOC", "101"),
        ("BUILD", "all"),
        ("BUILD", "library"),
        ("LIBRARY", "101"),
        ("MAIN", "101"),
    ] {
        assert_eq!(left(step)?, Vec::<String>::new(), "{step:?}");
    }
    Ok(())
}

#[test]
fn the_gate_job_needs_every_part_and_the_parts_are_all_of_them() -> Tested {
    let file: Value = yaml_serde::from_str(include_str!("../.github/workflows/ci.yml"))?;
    let jobs = &file["jobs"];
    let parts = jobs["tests"]["strategy"]["matrix"]["part"]
        .as_array()
        .ok_or("no parts")?;
    let counted: Vec<Value> = (1..=PARTS).map(Value::from).collect();
    assert_eq!(*parts, counted);
    let steps = |job: &str| jobs[job]["steps"].as_array().cloned().unwrap_or_default();
    let run = format!(
        "./gate.sh tests ${{{{ matrix.part }}}}/{} \"$RUNNER_TEMP/programs\"",
        PARTS
    );
    assert!(steps("tests").iter().any(|step| step["run"] == json!(run)));
    for part in ["timed", "alone"] {
        let run = json!(format!("./gate.sh {part} \"$RUNNER_TEMP/programs\""));
        assert!(steps(part).iter().any(|step| step["run"] == run));
    }
    for run in ["./gate.sh lint", "./gate.sh library"] {
        assert!(steps("lint").iter().any(|step| step["run"] == json!(run)));
    }

    let gate = &jobs["gate"];
    assert_eq!(
        gate["needs"],
        json!([
            "proved", "stage", "lint", "build", "tests", "timed", "alone", "fixture", "check",
            "verify"
        ])
    );
    assert_eq!(
        gate["if"],
        json!("always()"),
        "a skipped check counts as passed"
    );
    let first = steps("gate").into_iter().next().ok_or("no steps")?;
    let script = first["run"].as_str().ok_or("no script")?;
    let told = |event: &str, proved: &str, results: [&str; 8], stage: [&str; 3]| {
        Command::new("bash")
            .args(["-e", "-c", script])
            .env("EVENT", event)
            .env("PROVED", proved)
            .envs(
                [
                    "LINT", "BUILD", "TESTS", "TIMED", "ALONE", "FIXTURE", "CHECK", "VERIFY",
                ]
                .into_iter()
                .zip(results),
            )
            .envs(
                ["STAGE", "STAGE_CHECK", "STAGE_VERIFY"]
                    .into_iter()
                    .zip(stage),
            )
            .output()
            .map(|out| out.status.success())
    };
    let asked = |event: &str, proved: &str, results: [&str; 8]| {
        told(event, proved, results, ["success", "covered", "nothing"])
    };
    let skipped = [
        "success", "success", "success", "success", "success", "success", "skipped", "skipped",
    ];
    for stage in [
        ["success", "run", "covered"],
        ["success", "covered", ""],
        ["failure", "covered", "covered"],
        ["cancelled", "", ""],
        ["skipped", "", ""],
    ] {
        assert!(!told("push", "no", skipped, stage)?, "{stage:?}");
    }
    let good = ["success"; 8];
    for event in ["pull_request", "workflow_dispatch", "push"] {
        assert!(asked(event, "", good)?, "{event}");
        assert_eq!(asked(event, "yes", ["skipped"; 8])?, event == "push");
        assert!(!asked(event, "no", ["skipped"; 8])?, "{event}");
        for place in 0..8 {
            for bad in ["failure", "cancelled", "skipped", ""] {
                let mut results = good;
                results[place] = bad;
                let wanted = event == "push" && place > 5 && bad == "skipped";
                assert_eq!(asked(event, "", results)?, wanted, "{event} {results:?}");
            }
        }
    }
    for place in 0..6 {
        for bad in ["failure", "cancelled", "success", ""] {
            let mut results = ["skipped"; 8];
            results[place] = bad;
            assert!(!asked("push", "yes", results)?, "{results:?}");
        }
    }
    Ok(())
}

#[test]
fn a_fault_in_the_file_that_runs_beside_the_others_fails_its_part() -> Tested {
    let world = World::new("gate-beside", &["one::works", "screen_browser::works"])?;
    let ran = world.part("1/1", &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let of = |name: &str| {
        ran.calls
            .iter()
            .filter(|call| call.contains("--exact") && call.ends_with(&format!(" {name}::works")))
            .count()
    };
    assert_eq!((of("one"), of("screen_browser")), (1, 1), "{:?}", ran.calls);
    for step in ["BROWSER", "FILES"] {
        let ran = world.part("1/1", &[(step, "101")])?;
        assert_eq!(ran.code, Some(101), "{step}");
    }
    Ok(())
}

#[test]
fn a_repository_that_the_caller_names_reaches_no_test() -> Tested {
    let world = World::new("gate-git", &["one::works"])?;
    let ran = world.part("1/1", &[("GIT_DIR", "/other"), ("GIT_INDEX_FILE", "/x")])?;
    assert_eq!(
        ran.calls,
        ["all --list --format terse", "all --exact one::works"]
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut open = vec![root.join("tests"), root.join("src")];
    let bare = concat!("Command::new(", "\"git\")");
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                open.push(path);
            } else if path.extension().is_some_and(|end| end == "rs") {
                assert!(
                    !fs::read_to_string(&path)?.contains(bare),
                    "{path:?} starts git with the caller's variables. Use work::tool_command."
                );
            }
        }
    }
    Ok(())
}

#[test]
fn an_interrupt_of_the_gate_ends_the_file_that_runs_beside_the_others() -> Tested {
    let world = World::new("gate-interrupt", &["one::works"])?;
    let told = r#"#!/bin/sh
case "$*" in
    *--list*) printf 'one::works: test\nscreen_browser::works: test\n' ;;
    *screen_browser::*) trap 'sleep 1; exit 1' TERM; echo $$ > "$TESTS.beside"; while :; do sleep 0.1; done ;;
    *) while [ ! -s "$TESTS.beside" ]; do sleep 0.05; done; touch "$TESTS.ready"; exec sleep 60 ;;
esac
"#;
    fs::write(world.dir.join("all"), told)?;
    let tests = world.dir.join("tests");
    let mut gate = Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("gate.sh"))
        .args(["tests", "1/1", hard_eng::git::path_text(&world.dir)?])
        .env("TESTS", &tests)
        .env("CARGO_TARGET_DIR", &world.dir)
        .process_group(0)
        .spawn()?;
    while !world.dir.join("tests.ready").exists() {
        assert!(gate.try_wait()?.is_none(), "the gate ended before");
        std::thread::sleep(Duration::from_millis(20));
    }
    let told = Command::new("kill")
        .args(["-INT", "--", &format!("-{}", gate.id())])
        .status()?;
    assert!(told.success());
    assert_eq!(gate.wait()?.code(), Some(130));
    let beside = fs::read_to_string(world.dir.join("tests.beside"))?;
    let lives = Command::new("kill").args(["-0", beside.trim()]).output()?;
    assert!(!lives.status.success(), "process {beside} still runs");
    Ok(())
}

#[test]
fn two_runs_in_one_checkout_share_no_folder_and_a_dead_run_leaves_none() -> Tested {
    let world = World::new("gate-two-runs", &["one::works"])?;
    let told = r#"#!/bin/sh
case "$*" in
    *--list*) echo "one::works: test" ;;
    *) mkdir -p "$HARD_ENG_TEST_SCRATCH/closed"; chmod 000 "$HARD_ENG_TEST_SCRATCH/closed"; echo "$HARD_ENG_TEST_SCRATCH" >> "$CALLS"; exit "${FILES:-0}" ;;
esac
"#;
    fs::write(world.dir.join("all"), told)?;
    let target = hard_eng::git::path_text(&world.dir)?;
    let live = world.dir.join(format!("tmp/run.{}", std::process::id()));
    fs::create_dir_all(&live)?;
    let runs = |fault: &str| -> Result<Vec<PathBuf>, Box<dyn Error>> {
        let ran = world.part("1/1", &[("CARGO_TARGET_DIR", target), ("FILES", fault)])?;
        assert_eq!(ran.code, fault.parse().ok());
        Ok(ran.calls.iter().map(PathBuf::from).collect())
    };
    let (first, second) = (runs("101")?, runs("0")?);
    assert_ne!(first, second);
    assert!(first[0].starts_with(world.dir.join("tmp")), "{first:?}");
    let left: Vec<PathBuf> = fs::read_dir(world.dir.join("tmp"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    assert_eq!(left, [live], "a passed and a dead run leave nothing");
    let host = [("CARGO_TARGET_DIR", target), ("GITHUB_ACTIONS", "true")];
    let ran = world.part("1/1", &host)?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert!(Path::new(&ran.calls[0]).exists(), "the host removes it");
    Ok(())
}

#[test]
fn an_old_git_is_named_before_any_test() -> Tested {
    let world = World::new("gate-old-git", &["one::works"])?;
    let git = world.dir.join("git");
    for (version, code) in [
        ("2.9.5", 1),
        ("2.44.9", 1),
        ("1.99.0", 1),
        ("2.45.0", 0),
        ("2.45.2 (Apple Git-154)", 0),
        ("2.100.1", 0),
        ("3.0.0", 0),
    ] {
        fs::write(
            &git,
            format!("#!/bin/sh\n[ \"$1\" != --version ] || echo 'git version {version}'\n"),
        )?;
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755))?;
        let ran = world.part("1/1", &[])?;
        assert_eq!(ran.code, Some(code), "{version}: {}", ran.err);
        assert_eq!(ran.calls.is_empty(), code == 1, "{version}");
        assert_eq!(
            ran.err.contains(version) && ran.err.contains("2.45"),
            code == 1
        );
    }
    Ok(())
}

/// A small project with one rule, one test and one check, whose state is the landed one.
fn ruled(world: &World) -> Result<PathBuf, Box<dyn Error>> {
    let root = world.dir.join("project");
    fs::create_dir_all(root.join("tests/all"))?;
    fs::create_dir_all(root.join(".agents"))?;
    fs::create_dir_all(root.join("rules"))?;
    fs::create_dir_all(root.join("src"))?;
    copy_gate(&root)?;
    fs::write(root.join("src/cli.rs"), COMMANDS)?;
    fs::write(root.join("ci.yml"), "run: hard-eng one --base x\n")?;
    fs::write(root.join("tests/all/main.rs"), "mod one;\n")?;
    fs::write(root.join("tests/seconds.txt"), "3 one\n")?;
    fs::write(root.join("tests/one.rs"), TWO_TESTS)?;
    fs::write(root.join("rules/a.yml"), "id: no-loop\nlanguage: Dart\n")?;
    fs::write(root.join("rules/b.yml"), "id: no-loop\nlanguage: Python\n")?;
    fs::write(root.join("RULES.md"), RULED)?;
    fs::write(root.join(".agents/review.md"), "- 2: Is it so?\n")?;
    fs::write(
        root.join("Cargo.lock"),
        "[[package]]\nname = \"hard-eng\"\nversion = \"0.1.0\"\n",
    )?;
    git_in(&root, &["init", "-q", "-b", "main"])?;
    commit_all(&root, "base")?;
    git_in(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    Ok(root)
}

const COMMANDS: &str = "        [\"one\", rest @ ..] => one(rest),\n";
const TWO_TESTS: &str = "#[test]\nfn works() { run(); }\n\n#[test]\nfn holds() { run(); }\n";
const RULED: &str = "| # | Rule | Held by |\n| --- | --- | --- |\n| 1 | One | `one::works` |\n| 2 | Two | `one::holds`, reader |\n";

fn git_in(root: &Path, words: &[&str]) -> Tested {
    let done = hard_eng::work::tool_command(Path::new("git"), root)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(words)
        .status()?;
    assert!(done.success(), "{words:?}");
    Ok(())
}

fn commit_all(root: &Path, message: &str) -> Tested {
    git_in(root, &["add", "-A"])?;
    git_in(root, &["commit", "-q", "--allow-empty", "-m", message])
}

#[test]
fn the_lint_part_refuses_rust_above_the_cap_of_its_folder_and_tells_a_raised_cap() -> Tested {
    let world = World::new("gate-size-cap", &["one::works"])?;
    let root = ruled(&world)?;
    // Files of folders below count too, and so does a new file that Git does not track yet.
    fs::create_dir_all(root.join("src/a"))?;
    fs::write(root.join("src/a/b.rs"), "fn b() {}\nfn c() {}\n")?;
    let count = |folder: &str| -> Result<usize, Box<dyn Error>> {
        let out = Command::new("sh")
            .arg("-c")
            .arg(format!(
                "cat $(git ls-files -co --exclude-standard -- '{folder}/*.rs') | wc -l"
            ))
            .current_dir(&root)
            .output()?;
        Ok(String::from_utf8(out.stdout)?.trim().parse()?)
    };
    let (src, tests) = (count("src")?, count("tests")?);
    fs::create_dir_all(root.join("release"))?;
    let cap = root.join("release/size-cap.txt");
    fs::write(&cap, format!("src {src}\ntests {tests}\n"))?;
    commit_all(&root, "a cap")?;
    git_in(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert!(
        ran.err
            .contains(&format!("gate: src has {src} of {src} lines, 0 left.")),
        "{}",
        ran.err
    );
    fs::write(root.join("src/a/new.rs"), "fn d() {}\n")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    let over = format!(
        "gate: src has {} lines of Rust, above its cap of {src} (release/size-cap.txt). Take out 1 line(s) elsewhere",
        src + 1
    );
    assert!(ran.err.contains(&over), "{}", ran.err);
    fs::remove_file(root.join("src/a/new.rs"))?;
    let one = fs::read_to_string(root.join("tests/one.rs"))?;
    fs::write(root.join("tests/one.rs"), format!("{one}// more\n"))?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(ran.err.contains("gate: tests has "), "{}", ran.err);
    fs::write(root.join("tests/one.rs"), one)?;
    // A cap that is no whole number checks nothing, so it stops.
    fs::write(&cap, format!("src 230k\ntests {tests}\n"))?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(
        ran.err
            .contains("needs one line src <whole number of lines>"),
        "{}",
        ran.err
    );
    fs::write(&cap, format!("src {}\ntests {tests}\n", src + 5))?;
    commit_all(&root, "a larger cap")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    let raised = format!(
        "gate: the cap of src goes from {src} to {} lines: that needs the owner's yes.",
        src + 5
    );
    assert!(ran.err.contains(&raised), "{}", ran.err);
    Ok(())
}

#[test]
fn the_lint_part_refuses_a_rule_that_names_no_test_and_has_no_question() -> Tested {
    let world = World::new("gate-rules", &["one::works"])?;
    let root = ruled(&world)?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    let question = "- 2: Is it so?\n";
    for (rules, questions, why) in [
        (
            RULED.replace("one::works", "one::gone"),
            question,
            "rule 1 names one::gone",
        ),
        (
            RULED.replace("`one::works`", ""),
            question,
            "rule 1 is held by nothing",
        ),
        (RULED.to_owned(), "", "rule 2 has no question"),
        (RULED.replace(", reader", ""), question, "asks for rule 2"),
        (
            RULED.replace("| 2 |", "| two |"),
            "",
            "this line is no rule: | two |",
        ),
    ] {
        fs::write(root.join("RULES.md"), rules)?;
        fs::write(root.join(".agents/review.md"), questions)?;
        let ran = world.gate_in(&root, &["lint"], &[])?;
        assert_eq!(ran.code, Some(1), "{why}");
        assert!(ran.err.contains(why), "{why}: {}", ran.err);
    }
    Ok(())
}

#[test]
fn the_lint_part_refuses_a_command_that_nothing_names_and_a_new_door_for_tests() -> Tested {
    let world = World::new("gate-unnamed", &["one::works"])?;
    let root = ruled(&world)?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    let two = format!("{COMMANDS}        [\"two\", rest @ ..] => two(rest),\n");
    fs::write(root.join("src/cli.rs"), &two)?;
    // Its own usage and the help name it, and that is not a use.
    fs::write(
        root.join("src/two.rs"),
        "\"usage: hard-eng two --base <a>\"\n\"hard-eng two: done\"\n",
    )?;
    commit_all(&root, "two")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(ran.err.contains("notes: two\n"), "{}", ran.err);
    // A release note that says it is gone is no use of it.
    fs::create_dir_all(root.join("release"))?;
    fs::write(root.join("release/notes.md"), "- `hard-eng two` is gone.\n")?;
    commit_all(&root, "a note")?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(1));
    fs::write(
        root.join("guide.md"),
        "Run `hard-eng two --base <commit>` first.\n",
    )?;
    commit_all(&root, "a guide names two")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    fs::remove_file(root.join("guide.md"))?;
    let gate = fs::read_to_string(root.join("gate.sh"))?;
    let door = gate.replace("\ndoors='apps ", "\ndoors='two apps ");
    assert_ne!(door, gate);
    fs::write(root.join("gate.sh"), door)?;
    commit_all(&root, "two is for tests")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(
        ran.err
            .contains("`two` is a new command that only tests start"),
        "{}",
        ran.err
    );
    fs::write(root.join("src/cli.rs"), "")?;
    commit_all(&root, "no command")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(ran.err.contains("no command was read"), "{}", ran.err);
    Ok(())
}

#[test]
fn the_lint_part_refuses_a_note_of_a_new_version_that_no_new_test_proves() -> Tested {
    let world = World::new("gate-notes", &["one::works"])?;
    let root = ruled(&world)?;
    fs::write(root.join("rules/c.yml"), "id: old-part\nlanguage: Go\n")?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.1.0\"\n")?;
    commit_all(&root, "the old part")?;
    git_in(&root, &["tag", "hard-eng-0.1.0"])?;
    fs::remove_file(root.join("rules/c.yml"))?;
    fs::create_dir_all(root.join("release"))?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.2.0\"\n")?;
    let notes = "Intro.\n\n## New in 0.2.0\n\n- **Sums:** they add up.\n* **Old part:** it is gone.\n\n**Do you have an earlier version?**\n- not a claim\n";
    fs::write(root.join("release/notes.md"), notes)?;
    let three = format!("{TWO_TESTS}\n#[test]\nfn adds() {{ run(); }}\n");
    fs::write(root.join("tests/one.rs"), &three)?;
    commit_all(&root, "0.2.0\n\nNotes: Old part")?;
    fs::write(
        root.join("src/inner.rs"),
        "#[test]\nfn inner_check() { run(); }\n",
    )?;
    commit_all(&root, "A test inside the program\n\nNotes: Sums")?;
    for (rows, why) in [
        ("", "Sums: no row in release/proof.tsv"),
        (
            "Sums\tone::works\n",
            "one::works is in hard-eng-0.1.0 already",
        ),
        ("Sums\tone::nothing\n", "Sums: no test one::nothing"),
        (
            "Sums\tinner::inner_check\n",
            "inner::inner_check is a test inside the program",
        ),
        (
            "Sums\tone::adds\nOld part\tGone: old-part (Go)\n",
            "no commit since hard-eng-0.1.0 says Gone: old-part (Go)",
        ),
    ] {
        fs::write(root.join("release/proof.tsv"), rows)?;
        commit_all(&root, "rows")?;
        let ran = world.gate_in(&root, &["lint"], &[])?;
        assert_eq!(ran.code, Some(1), "{rows}");
        assert!(ran.err.contains(why), "{rows}: {}", ran.err);
        assert!(!ran.err.contains("not a claim"), "{}", ran.err);
    }
    commit_all(&root, "Gone: old-part (Go)'s twin, rule 13: a longer name")?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(1));
    commit_all(&root, "Gone: `old-part (Go)`, rule 13: nobody used it")?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    // A line that only tells of a removal is proven by nothing that runs, so its code only takes lines out.
    fs::write(root.join("src/fast.rs"), "pub fn fast() {}\n")?;
    commit_all(&root, "Faster\n\nNotes: Old part\nNotes: Sums")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err
            .contains("Faster (adds 1 lines)\ngate: these commits name a line of the notes that only tells of a removal"),
        "{}",
        ran.err
    );
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    // A line that a removal changes on its way is no line added.
    fs::write(
        root.join("src/cli.rs"),
        COMMANDS.replace("one(rest),", "one(rest), // the rest"),
    )?;
    commit_all(&root, "Callers\n\nNotes: Old part")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    // Lines taken out of one file make no room for new lines in another, and a new package is no removal.
    fs::write(
        root.join("src/long.rs"),
        "fn a() {}\nfn b() {}\nfn c() {}\n",
    )?;
    commit_all(&root, "Long\n\nNotes: Sums")?;
    fs::remove_file(root.join("src/long.rs"))?;
    fs::write(root.join("src/new.rs"), "fn new() {}\n")?;
    commit_all(&root, "Swap\n\nNotes: Old part")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("Swap (adds 1 lines"), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    fs::write(
        root.join("Cargo.lock"),
        "[[package]]\nname = \"hard-eng\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"dep\"\nversion = \"2.0.0\"\n",
    )?;
    commit_all(&root, "Package\n\nNotes: Old part")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err.contains("Package (adds or raises a package)"),
        "{}",
        ran.err
    );
    assert!(!ran.err.contains("name no line"), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    // Taking a package out, or a table of the package that names none, adds nothing.
    fs::write(
        root.join("Cargo.lock"),
        "[[package]]\nname = \"hard-eng\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"dep\"\nversion = \"2.0.0\"\n",
    )?;
    commit_all(&root, "Dep\n\nNotes: Sums")?;
    fs::write(
        root.join("Cargo.lock"),
        "[[package]]\nname = \"hard-eng\"\nversion = \"0.1.0\"\n",
    )?;
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nversion = \"0.2.0\"\n\n[package.metadata.docs]\nall = true\n",
    )?;
    commit_all(&root, "No dep\n\nNotes: Old part")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~3"])?;
    // A version that is not out has its lines.
    fs::write(
        root.join("release/notes.md"),
        notes.replace("0.2.0", "0.1.9"),
    )?;
    commit_all(&root, "the heading of another version")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert!(
        ran.err.contains("no line under ## New in 0.2.0"),
        "{}",
        ran.err
    );
    fs::write(root.join("release/notes.md"), notes)?;
    // The notes of a version that is out are not judged again.
    fs::write(root.join("release/proof.tsv"), "")?;
    commit_all(&root, "no rows")?;
    git_in(&root, &["tag", "hard-eng-0.2.0"])?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    Ok(())
}

/// A notes line of a version that is not out is caught: one of its tests fails with the last public program in the place
/// of the program, and passes with the new one. Part 1 runs this when the build brought the last public program.
#[test]
fn part_one_refuses_a_notes_line_whose_tests_pass_with_the_last_public_program() -> Tested {
    let world = World::new(
        "gate-caught",
        &["one::works", "caught::new", "caught::same"],
    )?;
    let root = ruled(&world)?;
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(own.join("tests/sweep.sh"), root.join("tests/sweep.sh"))?;
    git_in(&root, &["tag", "hard-eng-0.1.0"])?;
    fs::create_dir_all(root.join("release"))?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.2.0\"\n")?;
    let notes = "## New in 0.2.0\n\n- **New:** it is new.\n- **Same:** it was there.\n";
    fs::write(root.join("release/notes.md"), notes)?;
    fs::write(
        root.join("release/proof.tsv"),
        "New\tcaught::new\nSame\tcaught::same\n",
    )?;
    commit_all(&root, "0.2.0")?;
    let target = world.dir.join("target");
    fs::create_dir_all(target.join("debug"))?;
    let place = target.join("debug/hard-eng");
    let program = |file: &Path, text: &str| -> Tested {
        fs::write(file, text)?;
        fs::set_permissions(file, fs::Permissions::from_mode(0o755))?;
        Ok(())
    };
    let new = "#!/bin/sh\nexit 0\n";
    program(&place, new)?;
    let programs = hard_eng::git::path_text(&world.dir)?;
    let target_text = hard_eng::git::path_text(&target)?;
    let more = [("CARGO_TARGET_DIR", target_text)];
    // A folder of programs that no build made, or a build on a machine of one's own, has no last public program, and nothing
    // is compared; a build on GitHub fetches it, so there its folder without it stops.
    let hosted = [more[0], ("GITHUB_ACTIONS", "true")];
    for (built, code) in [(None, 0), (Some("here"), 0), (Some("hosted"), 1)] {
        if let Some(built) = built {
            fs::write(world.dir.join("built"), built)?;
        }
        let ran = world.gate_in(&root, &["tests", "1/1", programs], &hosted)?;
        assert_eq!(ran.code, Some(code), "{built:?}: {}", ran.err);
        assert_eq!(
            ran.err.contains("no program of the last public version"),
            code == 1,
            "{}",
            ran.err
        );
        assert_eq!(
            ran.err.contains("on GitHub only"),
            built == Some("here"),
            "{}",
            ran.err
        );
    }
    program(
        &world.dir.join("hard-eng-last"),
        "#!/bin/sh\ncase \"$*\" in *caught::same*) exit 0 ;; esac\nexit 1\n",
    )?;
    let ran = world.gate_in(&root, &["tests", "1/1", programs], &more)?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err
            .contains("Same: caught::same passes with hard-eng-0.1.0 too"),
        "{}",
        ran.err
    );
    assert!(!ran.err.contains("New:"), "{}", ran.err);
    assert_eq!(
        fs::read_to_string(&place)?,
        new,
        "the new program is back in its place"
    );
    program(&world.dir.join("hard-eng-last"), "#!/bin/sh\nexit 1\n")?;
    let ran = world.gate_in(&root, &["tests", "1/1", programs], &more)?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    // A run that broke before any test failed proves nothing, and neither does a test that failed in its set-up (a step
    // with `?`, or a helper of another file) instead of in a check of its own file.
    // A check in the file of the test's module is its own.
    let module = [more[0], ("BROKE", "module")];
    let ran = world.gate_in(&root, &["tests", "1/1", programs], &module)?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    for (how, said) in [
        ("start", "New: caught::new never ran a test with"),
        (
            "setup",
            "New: caught::new fails with hard-eng-0.1.0 only in its set-up",
        ),
        (
            "helper",
            "New: caught::new fails with hard-eng-0.1.0 only in its set-up",
        ),
    ] {
        let broke = [more[0], ("BROKE", how)];
        let ran = world.gate_in(&root, &["tests", "1/1", programs], &broke)?;
        assert_eq!(ran.code, Some(1), "{how}: {}", ran.err);
        assert!(ran.err.contains(said), "{how}: {}", ran.err);
    }
    // A line whose test is not in this program ran nothing, so it is not caught.
    fs::write(
        root.join("release/proof.tsv"),
        "New\tcaught::gone\nSame\tcaught::same\n",
    )?;
    let ran = world.gate_in(&root, &["tests", "1/1", programs], &more)?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err.contains("New: no test of it ran here"),
        "{}",
        ran.err
    );
    assert!(!ran.err.contains("Same:"), "{}", ran.err);
    // An interrupt while the old program is in its place ends the gate and puts the new one back.
    fs::write(
        root.join("release/proof.tsv"),
        "New\tcaught::new\nSame\tcaught::same\n",
    )?;
    let runs = world.dir.join("old.runs");
    program(
        &world.dir.join("hard-eng-last"),
        &format!(
            "#!/bin/sh\ntouch '{}'\nexec sleep 60\n",
            hard_eng::git::path_text(&runs)?
        ),
    )?;
    let path = std::env::var_os("PATH").ok_or("missing PATH")?;
    let dirs = std::iter::once(world.dir.clone()).chain(std::env::split_paths(&path));
    let mut gate = Command::new(root.join("gate.sh"))
        .args(["tests", "1/1", programs])
        .env("PATH", std::env::join_paths(dirs)?)
        .env("CALLS", world.dir.join("calls"))
        .env("TESTS", world.dir.join("tests"))
        .env("CARGO_TARGET_DIR", target_text)
        .env_remove("GITHUB_ACTIONS")
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()?;
    while !runs.exists() {
        assert!(gate.try_wait()?.is_none(), "the gate ended before");
        std::thread::sleep(Duration::from_millis(20));
    }
    let told = Command::new("kill")
        .args(["-INT", "--", &format!("-{}", gate.id())])
        .status()?;
    assert!(told.success());
    assert_eq!(gate.wait()?.code(), Some(130));
    assert_eq!(
        fs::read_to_string(&place)?,
        new,
        "the new program is back after an interrupt"
    );
    Ok(())
}

/// The scripts of the repository that the program does not hold are of the last public version too while its program runs,
/// so a line about a script is caught the same way; a script that is new is not there then. Both come back after the run.
#[test]
fn part_one_judges_a_script_with_the_script_of_the_last_public_version() -> Tested {
    let world = World::new(
        "gate-caught-script",
        &["one::works", "caught::script", "caught::fresh"],
    )?;
    let root = ruled(&world)?;
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(own.join("tests/sweep.sh"), root.join("tests/sweep.sh"))?;
    fs::create_dir_all(root.join("release"))?;
    fs::write(root.join("release/x.sh"), "exit 1\n")?;
    commit_all(&root, "a script that fails")?;
    git_in(&root, &["tag", "hard-eng-0.1.0"])?;
    let script = "exit 0\n";
    fs::write(root.join("release/x.sh"), script)?;
    fs::write(root.join("release/new.sh"), script)?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.2.0\"\n")?;
    let notes = "## New in 0.2.0\n\n- **Script:** it works now.\n- **Fresh:** a new script.\n";
    fs::write(root.join("release/notes.md"), notes)?;
    fs::write(
        root.join("release/proof.tsv"),
        "Script\tcaught::script\nFresh\tcaught::fresh\n",
    )?;
    commit_all(&root, "0.2.0")?;
    let target = world.dir.join("target");
    fs::create_dir_all(target.join("debug"))?;
    for program in [
        target.join("debug/hard-eng"),
        world.dir.join("hard-eng-last"),
    ] {
        fs::write(&program, "#!/bin/sh\nexit 0\n")?;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
    }
    // The build names the version that it fetched; this one is not a tag of the repository.
    fs::write(world.dir.join("hard-eng-last.version"), "hard-eng-0.0.9\n")?;
    let programs = hard_eng::git::path_text(&world.dir)?;
    let more = [("CARGO_TARGET_DIR", hard_eng::git::path_text(&target)?)];
    let ran = world.gate_in(&root, &["tests", "1/1", programs], &more)?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err.contains("hard-eng-0.0.9 cannot be read"),
        "{}",
        ran.err
    );
    fs::write(world.dir.join("hard-eng-last.version"), "hard-eng-0.1.0\n")?;
    let ran = world.gate_in(&root, &["tests", "1/1", programs], &more)?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert_eq!(fs::read_to_string(root.join("release/x.sh"))?, script);
    assert_eq!(fs::read_to_string(root.join("release/new.sh"))?, script);
    // Scripts that the last version had the same way prove nothing new.
    git_in(&root, &["tag", "hard-eng-0.1.1"])?;
    fs::write(world.dir.join("hard-eng-last.version"), "hard-eng-0.1.1\n")?;
    let ran = world.gate_in(&root, &["tests", "1/1", programs], &more)?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    for line in ["Script: caught::script", "Fresh: caught::fresh"] {
        let said = format!("{line} passes with hard-eng-0.1.1 too");
        assert!(ran.err.contains(&said), "{said}: {}", ran.err);
    }
    Ok(())
}

/// Speed is judged by counts of started programs and own instructions: a column into main names the exact judge's pass. A
/// tool that moves is started as often as before, so the counts cannot see its own cost: it needs a shadow line, the old and
/// the new tool run on the same input with the same findings on the trial.
#[test]
fn the_lint_part_refuses_a_column_with_no_exact_pass_or_a_tool_move_with_no_shadow_line() -> Tested
{
    let world = World::new("gate-exact", &["one::works", "one::adds"])?;
    let root = ruled(&world)?;
    let lock = |version: &str| {
        format!(
            "{{\n  \"schema\": 1,\n  \"tools\": {{\n    \"walker\": {{\n      \"version\": \"{version}\"\n    }},\n    \"still\": {{\n      \"version\": \"3.0\"\n    }}\n  }}\n}}\n"
        )
    };
    fs::write(root.join("tools.lock.json"), lock("1.0"))?;
    commit_all(&root, "tools")?;
    git_in(&root, &["tag", "hard-eng-0.1.0"])?;
    fs::create_dir_all(root.join("release"))?;
    fs::write(root.join("tools.lock.json"), lock("2.0"))?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.2.0\"\n")?;
    fs::write(
        root.join("release/notes.md"),
        "## New in 0.2.0\n\n- **Walker:** it walks once.\n",
    )?;
    fs::write(root.join("release/proof.tsv"), "Walker\tone::adds\n")?;
    fs::write(
        root.join("tests/one.rs"),
        format!("{TWO_TESTS}\n#[test]\nfn adds() {{ run(); }}\n"),
    )?;
    commit_all(&root, "Walker: it walks once\n\nNotes: Walker")?;
    let main = [("GITHUB_BASE_REF", "main")];
    let column = root.join("release/column.txt");
    let pass = "| row | 0.1.0 | 0.2.0 |\n|---|---|---|\n| trial_red | 0 | 0 |\nCOLUMN PASS: 0.2.0 against 0.1.0\n";
    fs::write(&column, format!("code 0\n{pass}"))?;
    let ran = world.gate_in(&root, &["lint"], &main)?;
    let code = ran
        .err
        .split("not measured on this code (")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .ok_or_else(|| ran.err.clone())?
        .to_owned();
    let commit_of = |name: &str| -> Result<String, Box<dyn Error>> {
        let out = hard_eng::work::tool_command(Path::new("git"), &root)
            .args(["rev-parse", "--short=9", name])
            .output()?;
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    };
    let (tag, judged) = (commit_of("hard-eng-0.1.0")?, commit_of("HEAD")?);
    let judge = |n: &str, o: &str| format!("exact: EXACT PASS: {n} against {o} (69 cases)\n");
    let exact = judge(&judged, &tag);
    let not_here = "does not judge this code against hard-eng-0.1.0";
    let shadow = "shadow: SAME walker 1.0 -> 2.0: 134 calls, same findings, CPU 864 s -> 407 s\n";
    let col = |middle: &str| format!("code {code}\n{middle}{pass}");
    let no_shadow = "no line shadow: SAME walker 1.0 -> 2.0";
    for (middle, why) in [
        (shadow.to_owned(), "no line exact: EXACT PASS"),
        (exact.clone(), no_shadow),
        (
            format!("{exact}shadow: SAME walker 0.9 -> 2.0\n"),
            no_shadow,
        ),
        (judge(&judged, &judged) + shadow, not_here),
        (judge(&tag, &tag) + shadow, not_here),
        (judge("b", "a") + shadow, not_here),
        (
            format!("{exact}shadow: SAME walker 1x0 -> 2.0\n"),
            no_shadow,
        ),
        (
            format!("{exact}shadow: SAME walker 1.0 -> 2.05\n"),
            no_shadow,
        ),
    ] {
        let text = col(&middle);
        fs::write(&column, &text)?;
        let ran = world.gate_in(&root, &["lint"], &main)?;
        assert_eq!(ran.code, Some(1), "{text}: {}", ran.err);
        assert!(ran.err.contains(why), "{why}: {}", ran.err);
        assert!(!ran.err.contains("shadow: SAME still"), "{}", ran.err);
    }
    let lint = |env: &[(&str, &str)], want: i32, has: &str| -> Tested {
        let ran = world.gate_in(&root, &["lint"], env)?;
        assert_eq!(ran.code, Some(want), "{}", ran.err);
        assert!(ran.err.contains(has), "{has}: {}", ran.err);
        Ok(())
    };
    fs::write(&column, col(&format!("{exact}{shadow}")))?;
    lint(&main, 0, "")?;
    // A rebase merge leaves the judged commit on no branch: main itself takes the line that its request was judged with.
    let gone = col(&(judge("deadbeef1", &tag) + shadow));
    fs::write(&column, &gone)?;
    lint(&main, 1, not_here)?;
    let pushed = [("GITHUB_REF", "refs/heads/main")];
    lint(&pushed, 0, "")?;
    // Between the merge and the tag, a later request that keeps main's column passes, though its judged commit is gone.
    commit_all(&root, "Column\n")?;
    git_in(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    fs::write(root.join("README.md"), "# A later change\n")?;
    commit_all(&root, "Readme\n")?;
    lint(&main, 0, "")?;
    // Main's column kept with a changed program is still refused: its code line binds it.
    fs::write(root.join("src/more.rs"), "fn more() {}\n")?;
    commit_all(&root, "More\n\nNotes: Walker")?;
    lint(&main, 1, "not measured on this code")?;
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    // A request that brings another column with a judged commit that is not here is still refused.
    fs::write(&column, gone.replace("deadbeef1", "deadbeef2"))?;
    lint(&main, 1, not_here)?;
    // The old side is a tag, which no merge rewrites, so main itself still looks at it.
    fs::write(
        &column,
        gone.replace(&format!("against {tag}"), "against 000000000"),
    )?;
    lint(&pushed, 1, not_here)?;
    // The lock is read as JSON, so another indentation still names the move, and a lock that cannot be read refuses.
    let wide = lock("2.0").replace("\n  ", "\n    ");
    for (text, why) in [
        (wide.as_str(), "no line shadow: SAME walker 1.0 -> 2.0"),
        ("{", "tools.lock.json cannot be read"),
    ] {
        fs::write(root.join("tools.lock.json"), text)?;
        commit_all(&root, "lock\n\nNotes: Walker")?;
        let stand_in = "shadow: SAME tools.lock.json unreadable -> unreadable\n";
        fs::write(&column, col(&format!("{exact}{stand_in}")))?;
        lint(&main, 1, why)?;
    }
    Ok(())
}

/// A version goes into main only with a column of the criteria table that passes against the last public version and was
/// measured on its code; a branch of work may push before it is measured, but a column it holds must be of its code.
#[test]
fn the_lint_part_refuses_a_version_into_main_that_no_passing_column_measured() -> Tested {
    let world = World::new("gate-measured", &["one::works", "one::adds"])?;
    let root = ruled(&world)?;
    git_in(&root, &["tag", "hard-eng-0.1.0"])?;
    fs::create_dir_all(root.join("release"))?;
    fs::write(root.join("src/sums.rs"), "pub fn sum() {}\n")?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.2.0\"\n")?;
    let notes = "## New in 0.2.0\n\n- **Sums:** they add up.\n";
    fs::write(root.join("release/notes.md"), notes)?;
    fs::write(root.join("release/proof.tsv"), "Sums\tone::adds\n")?;
    let three = format!("{TWO_TESTS}\n#[test]\nfn adds() {{ run(); }}\n");
    fs::write(root.join("tests/one.rs"), &three)?;
    commit_all(&root, "Sums: they add up\n\nNotes: Sums")?;
    let main = [("GITHUB_BASE_REF", "main")];
    let pushed = [("GITHUB_REF", "refs/heads/main")];
    assert_eq!(
        world.gate_in(&root, &["lint"], &[])?.code,
        Some(0),
        "a branch of work"
    );
    for into in [&main, &pushed] {
        let ran = world.gate_in(&root, &["lint"], into)?;
        assert_eq!(ran.code, Some(1), "{}", ran.err);
        assert!(
            ran.err.contains("0.2.0 goes into main unmeasured"),
            "{}",
            ran.err
        );
    }
    let column = root.join("release/column.txt");
    let commit_of = |name: &str| -> Result<String, Box<dyn Error>> {
        let out = hard_eng::work::tool_command(Path::new("git"), &root)
            .args(["rev-parse", "--short=9", name])
            .output()?;
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    };
    let (tag, judged) = (commit_of("hard-eng-0.1.0")?, commit_of("HEAD")?);
    let pass = format!(
        "| row | 0.1.0 | 0.2.0 |\n|---|---|---|\n| trial_red | 0 | 0 |\nexact: EXACT PASS: {judged} against {tag} (69 cases)\nCOLUMN PASS: 0.2.0 against 0.1.0\n"
    );
    fs::write(&column, format!("code 0\n{pass}"))?;
    commit_all(&root, "measured elsewhere")?;
    // A branch of work is only told; a request into main stops.
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "a branch of work: {}", ran.err);
    assert!(ran.err.contains("not yet of this code"), "{}", ran.err);
    let ran = world.gate_in(&root, &["lint"], &main)?;
    assert_eq!(ran.code, Some(1), "a column of other code: {}", ran.err);
    let code = ran
        .err
        .split("not measured on this code (")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .ok_or_else(|| ran.err.clone())?
        .to_owned();
    assert_eq!(code.len(), 64, "{}", ran.err);
    fs::write(&column, format!("code {code}\n{pass}"))?;
    commit_all(&root, "measured")?;
    assert_eq!(world.gate_in(&root, &["lint"], &main)?.code, Some(0));
    // Tests, plans, the questions of a reader and the texts of the release are no code of the program: they need no new column.
    fs::write(root.join("tests/one.rs"), format!("{three}// more\n"))?;
    fs::write(
        root.join(".agents/review.md"),
        "- 2: Is it so?\n- 2: Is it right?\n",
    )?;
    commit_all(&root, "a test")?;
    let ran = world.gate_in(&root, &["lint"], &main)?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    // A column measures committed code only, and names one code.
    fs::write(root.join("src/sums.rs"), "pub fn sum() {}\n// open\n")?;
    let ran = world.gate_in(&root, &["code"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("not committed"), "{}", ran.err);
    git_in(&root, &["checkout", "-q", "--", "src/sums.rs"])?;
    fs::write(&column, format!("code {code}\ncode 1\n{pass}"))?;
    let ran = world.gate_in(&root, &["lint"], &main)?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("more than one code"), "{}", ran.err);
    // The scripts that the program holds are its code.
    fs::write(&column, format!("code {code}\n{pass}"))?;
    fs::write(root.join("release/fetch.sh"), "exit 0\n")?;
    commit_all(&root, "fetch\n\nNotes: Sums")?;
    let ran = world.gate_in(&root, &["lint"], &main)?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("not measured on this code"), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    for (text, why) in [
        (
            format!("code {code}\n{pass}WORSE 0.2.0 than 0.1.0: tokens_all: 1 -> 2\n"),
            "a row is worse",
        ),
        (
            format!(
                "code {code}\n{}",
                pass.replace("against 0.1.0", "against 0.0.1")
            ),
            "no line COLUMN PASS: 0.2.0 against 0.1.0",
        ),
    ] {
        fs::write(&column, text)?;
        let ran = world.gate_in(&root, &["lint"], &main)?;
        assert_eq!(ran.code, Some(1), "{}", ran.err);
        assert!(ran.err.contains(why), "{why}: {}", ran.err);
    }
    fs::write(&column, format!("code {code}\n{pass}"))?;
    fs::write(root.join("src/sums.rs"), "pub fn sum() -> u8 { 1 }\n")?;
    commit_all(&root, "Sums: one\n\nNotes: Sums")?;
    let ran = world.gate_in(&root, &["lint"], &main)?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err.contains("it was not measured on this code"),
        "{}",
        ran.err
    );
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    // The column of the version before stays in the file: it is no column of the next one, which a branch of work may
    // push before it is measured, and which goes into main only measured.
    git_in(&root, &["tag", "hard-eng-0.2.0"])?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.3.0\"\n")?;
    fs::write(
        root.join("release/notes.md"),
        "## New in 0.3.0\n\n- **More:** it adds more.\n",
    )?;
    fs::write(root.join("release/proof.tsv"), "More\tone::more\n")?;
    fs::write(
        root.join("tests/one.rs"),
        format!("{three}// more\n\n#[test]\nfn more() {{ run(); }}\n"),
    )?;
    commit_all(&root, "Version 0.3.0")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let ran = world.gate_in(&root, &["lint"], &main)?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err.contains("0.3.0 goes into main unmeasured"),
        "{}",
        ran.err
    );
    Ok(())
}

/// Code comes only with a line of the notes that a new test proves: each commit of a new version that changes src/ names its
/// line, and code that changed after the last version with no new version is refused.
#[test]
fn the_lint_part_refuses_code_that_no_line_of_the_notes_names() -> Tested {
    let world = World::new("gate-asked", &["one::works", "one::adds"])?;
    let root = ruled(&world)?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.1.0\"\n")?;
    commit_all(&root, "0.1.0")?;
    git_in(&root, &["tag", "hard-eng-0.1.0"])?;
    fs::create_dir_all(root.join("release"))?;
    fs::write(root.join("src/sums.rs"), "pub fn sum() {}\n")?;
    commit_all(&root, "Sums: they add up\n\nNotes: Sums")?;
    fs::write(root.join("src/more.rs"), "pub fn more() {}\n")?;
    commit_all(&root, "More: a part nobody asked for")?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.2.0\"\n")?;
    fs::write(
        root.join("release/notes.md"),
        "## New in 0.2.0\n\n- **Sums:** they add up.\n",
    )?;
    fs::write(root.join("release/proof.tsv"), "Sums\tone::adds\n")?;
    let three = format!("{TWO_TESTS}\n#[test]\nfn adds() {{ run(); }}\n");
    fs::write(root.join("tests/one.rs"), &three)?;
    commit_all(&root, "Version 0.2.0")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err.contains("More: a part nobody asked for"),
        "{}",
        ran.err
    );
    assert!(!ran.err.contains("Sums: they add up"), "{}", ran.err);
    commit_all(
        &root,
        "amend! More: a part nobody asked for\n\nMore: a part nobody asked for\n\nNotes: Other",
    )?;
    git_in(
        &root,
        &[
            "-c",
            "sequence.editor=true",
            "rebase",
            "-q",
            "-i",
            "--autosquash",
            "hard-eng-0.1.0",
        ],
    )?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(
        ran.code,
        Some(1),
        "a line that the notes do not hold: {}",
        ran.err
    );
    commit_all(
        &root,
        "amend! More: a part nobody asked for\n\nMore: a part nobody asked for\n\nNotes: Sums",
    )?;
    git_in(
        &root,
        &[
            "-c",
            "sequence.editor=true",
            "rebase",
            "-q",
            "-i",
            "--autosquash",
            "hard-eng-0.1.0",
        ],
    )?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    // A version on top of one that is not out yet keeps the lines of both: one release can hold them. A line that the notes
    // no longer hold takes the right of its code with it.
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.3.0\"\n")?;
    fs::write(
        root.join("release/proof.tsv"),
        "Next\tone::adds\nSums\tone::adds\n",
    )?;
    for (notes, code) in [
        ("## New in 0.3.0\n\n- **Next:** it adds more.\n", 1),
        // A second section is no place for them: only the lines of this version are proven.
        (
            "## New in 0.3.0\n\n- **Next:** it adds more.\n\n## New in 0.2.0\n\n- **Sums:** they add up.\n",
            1,
        ),
        (
            "## New in 0.3.0\n\n- **Next:** it adds more.\n- **Sums:** they add up.\n",
            0,
        ),
    ] {
        fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.3.0\"\n")?;
        fs::write(
            root.join("release/proof.tsv"),
            "Next\tone::adds\nSums\tone::adds\n",
        )?;
        fs::write(root.join("release/notes.md"), notes)?;
        commit_all(&root, "Version 0.3.0")?;
        let ran = world.gate_in(&root, &["lint"], &[])?;
        assert_eq!(ran.code, Some(code), "{notes}: {}", ran.err);
        git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    }
    // A merge counts for the code that it changes itself, not for a clean join of both sides.
    git_in(&root, &["checkout", "-q", "-b", "side"])?;
    fs::write(
        root.join("src/sums.rs"),
        "pub fn sum() {}\npub fn side() {}\n",
    )?;
    commit_all(&root, "a side\n\nNotes: Sums")?;
    git_in(&root, &["checkout", "-q", "-"])?;
    fs::write(
        root.join("src/sums.rs"),
        "pub fn top() {}\n\n\npub fn sum() {}\n",
    )?;
    commit_all(&root, "a top\n\nNotes: Sums")?;
    git_in(
        &root,
        &["merge", "-q", "--no-ff", "-m", "Merge a side", "side"],
    )?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    git_in(&root, &["merge", "-q", "--no-ff", "--no-commit", "side"])?;
    fs::write(root.join("src/merged.rs"), "pub fn merged() {}\n")?;
    commit_all(&root, "Merge side")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("Merge side"), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    // A merge that settles only the packages changes the program, and so does a commit of a package alone.
    git_in(&root, &["merge", "-q", "--no-ff", "--no-commit", "side"])?;
    let packages = "[[package]]\nname = \"hard-eng\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"dep\"\nversion = \"2.0.0\"\n";
    fs::write(root.join("Cargo.lock"), packages)?;
    commit_all(&root, "Merge packages")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("Merge packages"), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    fs::write(root.join("Cargo.lock"), packages)?;
    commit_all(&root, "A package")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("A package"), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    // The toolchain builds the program too.
    fs::write(
        root.join("rust-toolchain.toml"),
        "[toolchain]\nchannel = \"1.99\"\n",
    )?;
    commit_all(&root, "A toolchain")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("A toolchain"), "{}", ran.err);
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    // A line that only tells of a removal names what was there and is gone.
    fs::write(
        root.join("release/notes.md"),
        "## New in 0.2.0\n\n- **Sums:** they add up.\n- **Speed:** twice as fast.\n",
    )?;
    fs::write(
        root.join("release/proof.tsv"),
        "Sums\tone::adds\nSpeed\tGone: quux\n",
    )?;
    commit_all(&root, "Speed\n\nGone: quux, rule 1: no reason")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err
            .contains("Gone: quux names no test, check, rule or command"),
        "{}",
        ran.err
    );
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    // After the release, code needs a new version.
    git_in(&root, &["tag", "hard-eng-0.2.0"])?;
    fs::write(root.join("src/late.rs"), "pub fn late() {}\n")?;
    commit_all(&root, "Late: no version\n\nNotes: Sums")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err.contains("changed since hard-eng-0.2.0"),
        "{}",
        ran.err
    );
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    fs::write(
        root.join("rust-toolchain.toml"),
        "[toolchain]\nchannel = \"1.99\"\n",
    )?;
    commit_all(&root, "Late toolchain")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err.contains("changed since hard-eng-0.2.0"),
        "{}",
        ran.err
    );
    // A new package is a change of the program too; a new version of Hard Eng itself is not.
    git_in(&root, &["reset", "-q", "--hard", "HEAD~1"])?;
    fs::write(
        root.join("Cargo.lock"),
        "[[package]]\nname = \"hard-eng\"\nversion = \"0.2.1\"\n",
    )?;
    commit_all(&root, "the own version only")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    fs::write(
        root.join("Cargo.lock"),
        "[[package]]\nname = \"hard-eng\"\nversion = \"0.2.1\"\n\n[[package]]\nname = \"dep\"\nversion = \"2.0.0\"\n",
    )?;
    commit_all(&root, "a new package")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(
        ran.err.contains("changed since hard-eng-0.2.0"),
        "{}",
        ran.err
    );
    Ok(())
}

#[test]
fn the_lint_part_refuses_a_test_a_check_or_a_rule_that_goes_with_no_reason() -> Tested {
    let world = World::new("gate-gone", &["one::works"])?;
    let root = ruled(&world)?;
    fs::write(
        root.join("tests/one.rs"),
        "#[test]\nfn works() { run(); }\n",
    )?;
    fs::write(root.join("rules/a.yml"), "")?;
    fs::write(
        root.join("RULES.md"),
        RULED.lines().take(3).collect::<Vec<_>>().join("\n") + "\n",
    )?;
    fs::write(root.join(".agents/review.md"), "Nothing.\n")?;
    commit_all(&root, "Less, as holds and no-loop are old")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(
        ran.err
            .contains("holds\nno-loop (Dart)\nrule 2: Two\nrule 2: holds\nrule 2: reader\nrule 2: the question Is it so?\ngate: "),
        "{}",
        ran.err
    );
    commit_all(&root, "Gone: `one::holds`, rule 2: the type says it")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(
        !ran.err.contains("holds") && ran.err.contains("no-loop (Dart)"),
        "{}",
        ran.err
    );
    for less in ["Gone: no-loop (Dart):", "Gone: no-loop (Dart): ."] {
        commit_all(&root, less)?;
        assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(1));
    }
    commit_all(&root, "Gone: no-loop (Dart): the linter has it")?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    Ok(())
}

#[test]
fn the_lint_part_refuses_an_emptied_or_hidden_test_and_a_rule_in_other_words() -> Tested {
    let world = World::new("gate-emptied", &["one::works"])?;
    let root = ruled(&world)?;
    let holds = "#[test]\nfn holds() { run(); }\n";
    let landed = [TWO_TESTS, RULED];
    for (tests, rules, why) in [
        (
            landed[0].replace(holds, "#[test]\nfn holds() {}\n"),
            RULED.to_owned(),
            "no test has that name",
        ),
        (
            landed[0].replace(holds, "#[test]\nfn holds() -> Tested {\n    Ok(())\n}\n"),
            RULED.replace("`one::holds`, ", ""),
            "holds\n",
        ),
        (
            landed[0].replace(holds, &format!("#[cfg(any())]\n{holds}")),
            RULED.to_owned(),
            "tests/one.rs:4:#[cfg(any())]",
        ),
        (
            landed[0].replace(holds, &format!("/*\n{holds}*/\n")),
            RULED.to_owned(),
            "tests/one.rs:4:/*",
        ),
        (
            landed[0].to_owned(),
            RULED.replace("| Two |", "| Anything |"),
            "rule 2: Two\n",
        ),
        (
            landed[0].to_owned(),
            RULED.replace("`one::holds`, ", ""),
            "rule 2: holds\n",
        ),
    ] {
        fs::write(root.join("tests/one.rs"), tests)?;
        fs::write(root.join("RULES.md"), rules)?;
        commit_all(&root, "Less")?;
        let ran = world.gate_in(&root, &["lint"], &[])?;
        assert_eq!(ran.code, Some(1), "{why}: {}", ran.err);
        assert!(ran.err.contains(why), "{why}: {}", ran.err);
    }
    let noted = TWO_TESTS.replace(holds, "#[test]\nfn holds() {\n    // Later.\n}\n");
    fs::write(root.join("tests/one.rs"), noted)?;
    fs::write(root.join("RULES.md"), RULED)?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert!(ran.err.contains("no test has that name"), "{}", ran.err);
    fs::write(root.join("tests/one.rs"), TWO_TESTS)?;
    fs::write(root.join(".agents/review.md"), "- 2: Is it fine?\n")?;
    commit_all(&root, "Ask less")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert!(
        ran.err.contains("rule 2: the question Is it so?\n"),
        "{}",
        ran.err
    );
    fs::remove_file(root.join(".agents/review.md"))?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert!(
        ran.err.contains(".agents/review.md is not here"),
        "{}",
        ran.err
    );
    Ok(())
}

#[test]
fn a_test_that_moves_is_not_gone_and_a_host_without_the_landed_state_judges_nothing() -> Tested {
    let world = World::new("gate-moved", &["one::works"])?;
    let root = ruled(&world)?;
    fs::create_dir_all(root.join("src"))?;
    fs::write(
        root.join("tests/one.rs"),
        "#[test]\nfn works() { run(); }\n",
    )?;
    fs::write(
        root.join("src/two.rs"),
        "    #[test]\n    fn holds() { run(); }\n",
    )?;
    fs::write(
        root.join("RULES.md"),
        RULED.replace("one::holds", "two::holds"),
    )?;
    commit_all(&root, "Move a test")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    git_in(&root, &["update-ref", "-d", "refs/remotes/origin/main"])?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    let ran = world.gate_in(&root, &["lint"], &[("GITHUB_ACTIONS", "true")])?;
    assert_eq!(ran.code, Some(1));
    assert!(ran.err.contains("origin/main is not here"), "{}", ran.err);
    Ok(())
}

#[test]
fn the_lint_part_counts_each_place_of_a_name_whatever_the_settings_of_the_person_are() -> Tested {
    let world = World::new("gate-places", &["one::works"])?;
    let root = ruled(&world)?;
    let long = "#[test]\n#[cfg(any(\n    unix,\n    windows,\n    target_os = \"none\"\n))]\nfn works() { run(); }\n\n#[test]\nfn holds() { run(); }\n";
    fs::write(root.join("tests/one.rs"), long)?;
    fs::create_dir_all(root.join("src"))?;
    fs::write(root.join("src/two.rs"), TWO_TESTS)?;
    commit_all(&root, "the same names in a second file")?;
    git_in(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    for (name, value) in [
        ("color.ui", "always"),
        ("grep.column", "true"),
        ("grep.patternType", "fixed"),
        ("submodule.recurse", "true"),
    ] {
        git_in(&root, &["config", name, value])?;
    }
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    fs::remove_file(root.join("src/two.rs"))?;
    commit_all(&root, "one file less")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(ran.err.contains("holds\nworks\ngate: "), "{}", ran.err);
    Ok(())
}

#[test]
fn the_lint_part_keeps_the_text_for_building_hard_eng_apart_from_the_block_for_projects() -> Tested
{
    let world = World::new("gate-texts", &["one::works"])?;
    let root = ruled(&world)?;
    fs::create_dir_all(root.join("text"))?;
    let building = "- Never weaken the gate of this place.\n";
    let block = "- State only what you read.\n";
    let long = "- one more line for this text\n".repeat(80);
    for (agents, block, why) in [
        (building.to_owned(), block.to_owned(), None),
        (
            building.to_owned(),
            format!("{block}{building}"),
            Some("in both texts: - Never"),
        ),
        (
            building.to_owned(),
            format!("{block}- Run `./gate.sh lint`.\n"),
            Some("tells how to build"),
        ),
        (
            format!("{building}<!-- hard-eng:start -->\n"),
            block.to_owned(),
            Some("holds the block"),
        ),
        (long, block.to_owned(), Some("over 2047 bytes")),
    ] {
        fs::write(root.join("AGENTS.md"), agents)?;
        fs::write(root.join("text/block.md"), block)?;
        let ran = world.gate_in(&root, &["lint"], &[])?;
        assert_eq!(
            ran.code,
            Some(i32::from(why.is_some())),
            "{why:?}: {}",
            ran.err
        );
        assert!(
            ran.err.contains(why.unwrap_or_default()),
            "{why:?}: {}",
            ran.err
        );
    }
    Ok(())
}
