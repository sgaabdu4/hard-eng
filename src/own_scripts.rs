//! The scripts of the project that prove more than its tests do. They are slow, so the hosted run starts them.

use crate::graph::{self, ONE_PACKAGE};
use crate::verify::Tools;
use crate::work::{self, CheckError, Options, Summary, TEST_ENV};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// In the order in which they start.
const SCRIPTS: [&str; 4] = ["check:generated", BUILD, "test:integration", "test:ui"];
const BUILD: &str = "build";
const PLAYWRIGHT: [&str; 2] = ["@playwright/test", "playwright"];

pub(crate) fn run(options: &Options<Tools>) -> Result<Summary, CheckError> {
    let root = &options.root;
    let loaded = work::load(root, &options.base)?;
    let picked = loaded.pick.packages();
    let picked: BTreeSet<String> = picked.into_iter().map(str::to_owned).collect();
    let all = graph::packages(root);
    let mut touched = picked.clone();
    // A package can load what the build of another one makes.
    let mut built = graph::with_dependencies(root, &picked).unwrap_or_else(|_| picked.clone());
    let mut played = BTreeSet::new();
    // The graph leaves out the top folder of a project with workspaces, and its scripts can start anything.
    if !loaded.changes.is_empty() {
        let top = ONE_PACKAGE.to_owned();
        touched.insert(top.clone());
        built.insert(top);
        played.extend(
            all.iter()
                .filter(|dir| names_playwright(root, dir))
                .cloned(),
        );
    }
    played.extend(touched.iter().cloned());
    let has_test = |dir: &String| {
        let mut tests = SCRIPTS.iter().filter(|script| is_test(script));
        tests.any(|script| has_script(root, dir, script))
    };
    // A journey can open an app that it does not name.
    let is_journey = |dir: &String| {
        let named = [dir.as_str(), ONE_PACKAGE];
        !picked.contains(dir) || named.iter().any(|dir| names_playwright(root, dir))
    };
    if played.iter().any(|dir| has_test(dir) && is_journey(dir)) {
        built.extend(all);
    }
    let bun = &options.tools.bun.path()?;
    let (mut ran, mut failed) = (Vec::new(), Vec::new());
    let mut has_browsers = false;
    for script in SCRIPTS {
        let from = match script {
            BUILD => &built,
            _ if is_test(script) => &played,
            _ => &touched,
        };
        let has = |dir: &&String| has_script(root, dir, script);
        let owners: Vec<&String> = from.iter().filter(has).collect();
        if is_test(script)
            && !has_browsers
            && std::env::var_os("CI").is_some()
            && let Some(dir) = owners.iter().find(|dir| {
                [dir, ONE_PACKAGE]
                    .iter()
                    .any(|dir| names_playwright(root, dir))
            })
        {
            has_browsers = true;
            let words = ["x", "playwright", "install", "--with-deps"];
            if !start(root, bun, dir, &words)? {
                failed.push(format!("{}: the browsers of Playwright", graph::shown(dir)));
            }
        }
        for dir in in_order(root, &owners) {
            let name = format!("{}: {script}", graph::shown(dir));
            println!("hard-eng scripts: {name}");
            if start(root, bun, dir, &["run", script])? {
                ran.push(name);
            } else {
                failed.push(name);
            }
        }
    }
    let mut lines: Vec<String> = failed
        .iter()
        .map(|name| format!("{name} did not end well, its own words are above ({SELF})"))
        .collect();
    let passed = failed.is_empty();
    lines.push(if !passed {
        format!(
            "Next step: repair it, then run {} {SELF} --base {}",
            crate::start::program(root),
            crate::git::shell_word(Path::new(&options.base))
        )
    } else if ran.is_empty() {
        format!(
            "hard-eng {SELF}: the change reaches no package with a script {}",
            SCRIPTS.join(", ")
        )
    } else {
        format!("hard-eng {SELF}: pass ({})", ran.join("; "))
    });
    Ok(Summary { passed, lines })
}

const SELF: &str = "scripts";

/// A package stands after those that it depends on.
fn in_order<'a>(root: &Path, dirs: &[&'a String]) -> Vec<&'a String> {
    let below = |dir: &String| {
        let only = BTreeSet::from([dir.clone()]);
        graph::with_dependencies(root, &only).map_or(0, |found| found.len())
    };
    let mut sorted = dirs.to_vec();
    sorted.sort_by_cached_key(|dir| (**dir == ONE_PACKAGE, below(dir)));
    sorted
}

fn start(root: &Path, bun: &Path, dir: &str, words: &[&str]) -> Result<bool, CheckError> {
    let own = bun.parent().map(Path::to_owned).into_iter();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(own.chain(std::env::split_paths(&path)))
        .map_err(|error| CheckError(error.to_string()))?;
    let status = Command::new(bun)
        .args(words)
        .current_dir(root.join(dir))
        .env("PATH", path)
        .envs(TEST_ENV)
        .status()
        .map_err(work::bun_error)?;
    Ok(status.success())
}

fn is_test(script: &str) -> bool {
    script.starts_with("test:")
}

fn has_script(root: &Path, dir: &str, script: &str) -> bool {
    let manifest = crate::git::read_project_file(root, &graph::join(dir, "package.json"));
    let manifest = manifest.and_then(|text| serde_json::from_slice::<Value>(&text).ok());
    manifest.is_some_and(|manifest| manifest["scripts"][script].is_string())
}

fn names_playwright(root: &Path, dir: &str) -> bool {
    let named = graph::dependencies(root, dir);
    named.iter().any(|name| PLAYWRIGHT.contains(&&**name))
}
