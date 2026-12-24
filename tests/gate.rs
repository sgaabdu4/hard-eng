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
    metadata*) cat "$METADATA"; exit "${LISTED:-0}" ;;
    *--list*) echo "${SAMPLE-sample: test}" ;;
    fmt*) exit "${FMT:-0}" ;;
    *--doc*) exit "${DOC:-0}" ;;
    clippy*) exit "${CLIPPY:-0}" ;;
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
    fn new(name: &str, targets: &[(&str, &str)]) -> Result<World, Box<dyn Error>> {
        let dir = scratch::scratch(name)?;
        let cargo = dir.join("cargo");
        fs::write(&cargo, CARGO)?;
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755))?;
        let targets: Vec<Value> = targets
            .iter()
            .map(|(kind, name)| json!({"kind": [kind], "crate_types": ["bin"], "name": name, "src_path": format!("/x/{name}.rs"), "test": true}))
            .collect();
        let metadata = json!({"packages": [{"name": "hard-eng", "targets": targets}]});
        fs::write(dir.join("metadata"), metadata.to_string())?;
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
            .env("METADATA", self.dir.join("metadata"))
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

    /// The test targets that each part runs, as cargo is told.
    fn parts(&self, count: usize) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
        (1..=count)
            .map(|part| {
                let ran = self.gate(&["tests", &format!("{part}/{count}")], &[])?;
                assert_eq!(ran.code, Some(0), "{}", ran.err);
                let told = ran
                    .calls
                    .iter()
                    .find(|call| {
                        call.starts_with("test ")
                            && !call.contains("--list")
                            && !call.contains("--doc")
                    })
                    .ok_or("no test run")?;
                let words = told
                    .strip_prefix("test --locked ")
                    .ok_or("a part names its files")?;
                let doc = ran.calls.iter().any(|call| call.contains("--doc"));
                assert_eq!(doc, part == 1, "one part runs the examples of the text");
                Ok(words
                    .replace("--lib --bins", "library")
                    .replace("--test ", "")
                    .split(' ')
                    .map(str::to_owned)
                    .collect())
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

#[test]
fn the_parts_together_run_every_test_file_one_time_also_a_new_one() -> Tested {
    let files = test_files()?;
    let mut targets = vec![("lib", "hard_eng"), ("bin", "hard-eng")];
    targets.extend(files.iter().map(|name| ("test", name.as_str())));
    targets.push(("test", "a_new_file"));
    let world = World::new("gate-parts", &targets)?;
    for count in [1, 2, 4, 9] {
        let mut ran: Vec<String> = world.parts(count)?.concat();
        ran.sort();
        let mut wanted: Vec<String> = files.iter().cloned().collect();
        wanted.extend(["a_new_file".to_owned(), "library".to_owned()]);
        wanted.sort();
        assert_eq!(ran, wanted, "{count} parts");
    }
    Ok(())
}

#[test]
fn the_work_of_the_four_parts_is_even() -> Tested {
    let files = test_files()?;
    let targets: Vec<(&str, &str)> = files.iter().map(|name| ("test", name.as_str())).collect();
    let known = seconds()?;
    let loads: Vec<u32> = World::new("gate-even", &targets)?
        .parts(4)?
        .iter()
        .map(|names| {
            let of = |name: &String| known.iter().find(|(known, _)| known == name);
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
    let world = World::new("gate-words", &[("test", "one")])?;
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
            !ran.calls.iter().any(|call| call.starts_with("test")),
            "{words:?}"
        );
    }
    Ok(())
}

#[test]
fn a_part_that_cannot_know_the_test_files_starts_no_test() -> Tested {
    let whole = World::new("gate-metadata", &[("test", "one"), ("test", "two")])?;
    let none = World::new("gate-no-files", &[("lib", "hard_eng")])?;
    let silent = World::new("gate-metadata-silent", &[])?;
    fs::write(silent.dir.join("metadata"), "")?;
    for (world, listed) in [
        (&whole, "101"),
        (&silent, "101"),
        (&silent, "0"),
        (&none, "0"),
    ] {
        for part in ["1/1", "1/2", "2/2"] {
            let ran = world.gate(&["tests", part], &[("LISTED", listed)])?;
            assert_ne!(ran.code, Some(0), "{part}");
            assert_eq!(ran.calls.len(), 1, "{part}: {:?}", ran.calls);
        }
    }
    let empty = whole.gate(&["tests", "1/1"], &[("SAMPLE", "")])?;
    assert_eq!(empty.code, Some(1));
    assert!(empty.err.contains("no test is listed"), "{}", empty.err);
    Ok(())
}

#[test]
fn the_lint_part_refuses_a_switch_off_in_any_file() -> Tested {
    let world = World::new("gate-switch-off", &[("test", "one")])?;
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
    let world = World::new("gate-lint", &[("test", "one")])?;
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
    let tests = ["test --locked -- --list --format terse", "test --locked"];
    assert_eq!(whole.calls, [lint, tests].concat());
    let doc = world.gate(&["tests", "1/1"], &[("DOC", "101")])?;
    assert_eq!(doc.code, Some(101));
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
    assert_eq!(gate["needs"], json!(["proved", "lint", "tests"]));
    assert_eq!(
        gate["if"],
        json!("always()"),
        "a skipped check counts as passed"
    );
    let first = steps("gate").into_iter().next().ok_or("no steps")?;
    let script = first["run"].as_str().ok_or("no script")?;
    let asked = |event: &str, proved: &str, lint: &str, tests: &str| {
        Command::new("bash")
            .args(["-e", "-c", script])
            .env("EVENT", event)
            .env("PROVED", proved)
            .env("LINT", lint)
            .env("TESTS", tests)
            .output()
            .map(|out| out.status.success())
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
    }
    Ok(())
}
