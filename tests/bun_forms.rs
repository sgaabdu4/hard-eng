//! What the pinned Bun does with the test forms that projects use. A pin that changes one of them
//! turns this file red in the change that moves the pin.
mod command;
mod scratch;

use hard_eng::report::{CaseEnd, junit_cases};
use scratch::scratch;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

type Fine = Result<(), Box<dyn Error>>;

const FORMS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/bun-forms");
const CASES: usize = 17;

fn pinned_bun() -> Result<PathBuf, Box<dyn Error>> {
    let found = command::program()?
        .args(["tools", "path", "bun"])
        .output()?;
    if !found.status.success() {
        return Err("bun is not installed: run `hard-eng tools install`".into());
    }
    Ok(PathBuf::from(String::from_utf8(found.stdout)?.trim()))
}

/// The names of the cases that do not pass in this folder.
fn failed(root: &Path) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let report = root.with_file_name("report.xml");
    let out = Command::new(pinned_bun()?)
        .args(["test", "--reporter=junit", "--reporter-outfile"])
        .arg(&report)
        .env("CI", "1")
        .env("TZ", "UTC")
        .current_dir(root)
        .output()?;
    let said = String::from_utf8(out.stderr)?;
    let cases = junit_cases(&fs::read_to_string(&report).map_err(|_| said.clone())?)?;
    assert_eq!(cases.len(), CASES, "{said}");
    let failed: BTreeSet<String> = cases
        .into_iter()
        .filter(|(_, end)| *end != CaseEnd::Passed)
        .map(|(name, _)| name)
        .collect();
    assert_eq!(out.status.success(), failed.is_empty(), "{said}");
    Ok(failed)
}

fn copy(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch(name)?.join("forms");
    command::link_tree(Path::new(FORMS), &root)?;
    Ok(root)
}

/// Writes a new file, because the copy can be a hard link to the fixture.
fn edit(root: &Path, file: &str, from: &str, to: &str) -> Fine {
    let path = root.join(file);
    let text = fs::read_to_string(&path)?;
    assert_eq!(text.matches(from).count(), 1, "{file}: {from}");
    fs::remove_file(&path)?;
    Ok(fs::write(path, text.replace(from, to))?)
}

#[test]
fn the_pinned_bun_treats_mocks_timers_and_snapshots_as_stated() -> Fine {
    let root = copy("bun-forms")?;
    assert_eq!(failed(&root)?, BTreeSet::new());
    Ok(())
}

#[test]
fn another_behaviour_of_one_form_is_named() -> Fine {
    for (number, (file, from, to, name)) in [
        (
            "b-module.test.ts",
            "expect(atLoad).toBe(\"real\")",
            "expect(atLoad).toBe(\"mock\")",
            "mock.module above an import is not lifted: the import loads the real module first",
        ),
        (
            "d-lifted.test.ts",
            "toEqual([\"mock\", \"mock\"])",
            "toEqual([\"real\", \"mock\"])",
            "vi.mock below an import is lifted above it",
        ),
        (
            "f-reads.test.ts",
            "toEqual([\"real\", \"real\"])",
            "toEqual([\"mock\", \"mock\"])",
            "a test file after the files with mocks gets the real module",
        ),
        (
            "clock.test.ts",
            "2020-01-01T00:00:01.000Z",
            "2020-01-01T00:00:00.000Z",
            "a fake timer fires at its time and moves the clock",
        ),
        (
            "restore.test.ts",
            "  mock.restore();\n  expect(atCall()).toBe(\"mock\");",
            "  mock.restore();\n  expect(atCall()).toBe(\"real\");",
            "mock.restore does not put a module of mock.module back",
        ),
        (
            "__snapshots__/snapshot.test.ts.snap",
            "\"x\" => 1n",
            "\"x\" => 1",
            "a stored snapshot keeps its form",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let root = copy(&format!("bun-forms-{number}"))?;
        edit(&root, file, from, to)?;
        assert_eq!(failed(&root)?, BTreeSet::from([name.to_owned()]), "{file}");
    }
    Ok(())
}
