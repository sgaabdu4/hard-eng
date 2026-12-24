mod scratch;

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

type Tested = Result<(), Box<dyn Error>>;

const CARGO: &str = r#"#!/bin/sh
echo "$*" >> "$CALLS"
case "$*" in
    *--list*) cat "$TESTS"; exit "${LISTED:-0}" ;;
    fmt*) exit "${FMT:-0}" ;;
    *--doc*) exit "${DOC:-0}" ;;
    clippy*) exit "${CLIPPY:-0}" ;;
    *--lib*) exit "${LIBRARY:-0}" ;;
    *--exact*screen_browser::*) exit "${BROWSER:-0}" ;;
    *--exact*) exit "${FILES:-0}" ;;
esac
"#;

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
        let cargo = dir.join("cargo");
        fs::write(&cargo, CARGO)?;
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755))?;
        let listed: String = tests.iter().map(|test| format!("{test}: test\n")).collect();
        fs::write(dir.join("tests"), listed)?;
        Ok(World { dir })
    }

    fn gate(&self, words: &[&str], more: &[(&str, &str)]) -> Result<Ran, Box<dyn Error>> {
        self.gate_in(Path::new(env!("CARGO_MANIFEST_DIR")), words, more)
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

    /// The tests that each part runs, as cargo is told. "library" stands for those inside src/.
    fn parts(&self, count: usize) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
        (1..=count)
            .map(|part| {
                let ran = self.gate(&["tests", &format!("{part}/{count}")], &[])?;
                assert_eq!(ran.code, Some(0), "{}", ran.err);
                let mut told = Vec::new();
                for call in &ran.calls {
                    if let Some(names) = call.strip_prefix("test --locked --test all -- --exact ") {
                        told.extend(names.split(' ').map(str::to_owned));
                    } else if call == "test --locked --lib --bins" {
                        told.push("library".to_owned());
                    }
                }
                let doc = ran.calls.iter().any(|call| call.contains("--doc"));
                assert_eq!(
                    doc,
                    told.iter().any(|name| name == "library"),
                    "one part runs the examples of the text"
                );
                Ok(told)
            })
            .collect()
    }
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
    let world = world_of("gate-parts", &tests)?;
    tests.push("library".into());
    tests.sort();
    for count in [1, 2, 4, 9] {
        let mut ran: Vec<String> = world.parts(count)?.concat();
        ran.sort();
        assert_eq!(ran, tests, "{count} parts");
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
    Ok(())
}

#[test]
fn the_work_of_the_four_parts_is_even() -> Tested {
    let known = seconds()?;
    let loads: Vec<u32> = world_of("gate-even", &one_test_of_each(&test_files()?))?
        .parts(4)?
        .iter()
        .map(|names| {
            let of = |name: &String| {
                let file = name.split("::").next();
                known.iter().find(|(known, _)| Some(known.as_str()) == file)
            };
            names
                .iter()
                .map(|name| of(name).map_or(3, |one| one.1))
                .sum()
        })
        .collect();
    let longest = known.iter().map(|(_, seconds)| *seconds).max();
    let most = loads.iter().copied().max();
    let even = loads.iter().sum::<u32>() / 4;
    assert!(
        most <= longest.max(Some(even + even / 5)),
        "{loads:?} seconds"
    );
    Ok(())
}

#[test]
fn the_table_of_seconds_names_only_test_files_that_exist() -> Tested {
    let mut files = test_files()?;
    files.insert("library".into());
    for (name, _) in seconds()? {
        assert!(files.remove(&name), "{name} is gone or stands twice");
    }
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
        &["tests", "1/4", "more"],
        &["lint", "more"],
        &["other"],
    ] {
        let ran = world.gate(words, &[])?;
        assert_eq!(ran.code, Some(2), "{words:?}");
        assert!(!ran.err.is_empty(), "{words:?}");
        assert!(
            !ran.calls
                .iter()
                .any(|call| call.starts_with("test") && !call.contains("--list")),
            "{words:?}"
        );
    }
    Ok(())
}

#[test]
fn a_part_that_cannot_know_the_tests_starts_no_test() -> Tested {
    let whole = World::new("gate-list", &["one::works", "two::works"])?;
    let none = World::new("gate-no-tests", &[])?;
    for (world, listed) in [(&whole, "101"), (&none, "101"), (&none, "0")] {
        for part in ["1/1", "1/2", "2/2"] {
            let ran = world.gate(&["tests", part], &[("LISTED", listed)])?;
            assert_eq!(ran.code, Some(1), "{part}");
            assert_eq!(ran.calls.len(), 1, "{part}: {:?}", ran.calls);
        }
    }
    let empty = none.gate(&["tests", "1/1"], &[])?;
    assert!(empty.err.contains("no test is listed"), "{}", empty.err);
    Ok(())
}

#[test]
fn the_lint_part_refuses_a_switch_off_in_any_file() -> Tested {
    let world = World::new("gate-switch-off", &["one::works"])?;
    let root = world.dir.join("project");
    fs::create_dir_all(root.join("src"))?;
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("gate.sh"),
        root.join("gate.sh"),
    )?;
    let git = hard_eng::work::tool_command(Path::new("git"), &root)
        .args(["init", "-q"])
        .status()?;
    assert!(git.success());
    let file = root.join("src/lib.rs");
    fs::write(&file, "pub fn one() {}\n")?;
    assert_eq!(world.gate_in(&root, &["lint"], &[])?.code, Some(0));
    fs::write(&file, format!("#[{}(dead_code)]\nfn one() {{}}\n", "allow"))?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1));
    assert!(ran.err.contains("switch-off"), "{}", ran.err);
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
    let tests = [
        "test --locked --test all -- --list --format terse",
        "test --locked --lib --bins",
        "test --locked --doc",
        "test --locked --test all -- --exact one::works",
    ];
    assert_eq!(whole.calls, [&lint[..], &tests].concat());
    for step in ["DOC", "LIBRARY", "FILES"] {
        let ran = world.gate(&["tests", "1/1"], &[(step, "101")])?;
        assert_eq!(ran.code, Some(101), "{step}");
        assert_eq!(ran.calls, tests, "{step}: one failure hides no other");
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
    let counted: Vec<Value> = (1..=parts.len()).map(Value::from).collect();
    assert_eq!(*parts, counted);
    let steps = |job: &str| jobs[job]["steps"].as_array().cloned().unwrap_or_default();
    let run = format!("./gate.sh tests ${{{{ matrix.part }}}}/{}", parts.len());
    assert!(steps("tests").iter().any(|step| step["run"] == json!(run)));
    assert!(
        steps("lint")
            .iter()
            .any(|step| step["run"] == json!("./gate.sh lint"))
    );

    let gate = &jobs["gate"];
    assert_eq!(
        gate["needs"],
        json!(["proved", "lint", "tests", "check", "verify"])
    );
    assert_eq!(
        gate["if"],
        json!("always()"),
        "a skipped check counts as passed"
    );
    let first = steps("gate").into_iter().next().ok_or("no steps")?;
    let script = first["run"].as_str().ok_or("no script")?;
    let judged_all = |event: &str, proved: &str, results: [&str; 4]| {
        Command::new("bash")
            .args(["-e", "-c", script])
            .env("EVENT", event)
            .env("PROVED", proved)
            .envs(
                ["LINT", "TESTS", "CHECK", "VERIFY"]
                    .into_iter()
                    .zip(results),
            )
            .output()
            .map(|out| out.status.success())
    };
    let asked = |event: &str, proved: &str, lint: &str, tests: &str| {
        judged_all(event, proved, [lint, tests, "success", "success"])
    };
    let judged = |lint: &str, tests: &str| asked("pull_request", "", lint, tests);
    assert!(judged("success", "success")?);
    assert!(asked("push", "no", "success", "success")?);
    assert!(asked("push", "yes", "skipped", "skipped")?);
    assert!(!asked("push", "yes", "failure", "skipped")?);
    assert!(!asked("push", "yes", "skipped", "cancelled")?);
    assert!(!asked("push", "no", "skipped", "skipped")?);
    assert!(!asked("push", "", "skipped", "skipped")?);
    assert!(!asked("pull_request", "yes", "skipped", "skipped")?);
    for bad in ["failure", "cancelled", "skipped", ""] {
        assert!(!judged(bad, "success")?, "lint {bad}");
        assert!(!judged("success", bad)?, "tests {bad}");
        for event in ["pull_request", "workflow_dispatch"] {
            for results in [
                ["success", "success", bad, "success"],
                ["success", "success", "success", bad],
            ] {
                assert!(!judged_all(event, "", results)?, "{event} {results:?}");
            }
        }
    }
    let left = ["skipped"; 4];
    assert!(
        judged_all("push", "yes", left)?,
        "the stage job covers both"
    );
    Ok(())
}

#[test]
fn a_fault_in_the_file_that_runs_beside_the_others_fails_its_part() -> Tested {
    let world = World::new("gate-beside", &["one::works", "screen_browser::works"])?;
    let ran = world.gate(&["tests", "1/1"], &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let of = |name: &str| {
        ran.calls
            .iter()
            .filter(|call| call.ends_with(&format!("--exact {name}::works")))
            .count()
    };
    assert_eq!((of("one"), of("screen_browser")), (1, 1), "{:?}", ran.calls);
    for step in ["BROWSER", "FILES"] {
        let ran = world.gate(&["tests", "1/1"], &[(step, "101")])?;
        assert_eq!(ran.code, Some(101), "{step}");
    }
    Ok(())
}
