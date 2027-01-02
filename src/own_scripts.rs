//! The scripts of the project that prove more than its tests do. They are slow, so the hosted run starts them.

use crate::graph::{self, ONE_PACKAGE};
use crate::verify::Tools;
use crate::work::{self, CheckError, Options, Summary, TEST_ENV};
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::path::{Path, PathBuf};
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
    let all = graph::packages_of(root, &loaded.separate);
    let mut touched = picked.clone();
    // A package can load what the build of another one makes.
    let mut built =
        graph::with_listed(root, &loaded.separate, &picked).unwrap_or_else(|_| picked.clone());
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
    let unstarted = unstarted(root, &played);
    let bun = &options.tools.bun.path()?;
    let (mut ran, mut failed) = (Vec::new(), Vec::new());
    let mut has_browsers = false;
    // The folders that a script gets first on PATH, made at the first start.
    let own = OnceCell::new();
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
            if !start(root, (bun, &own), dir, &words)? {
                failed.push(format!("{}: the browsers of Playwright", graph::shown(dir)));
            }
        }
        for dir in in_order(root, &loaded.separate, &owners) {
            let name = format!("{}: {script}", graph::shown(dir));
            println!("hard-eng scripts: {name}");
            if start(root, (bun, &own), dir, &["run", script])? {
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
    lines.extend(unstarted);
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

/// These programs start scripts of a package by their names.
const RUNNERS: [&str; 11] = [
    "bun",
    "concurrently",
    "npm",
    "npm-run-all",
    "pnpm",
    "run-p",
    "run-s",
    "start-server-and-test",
    "turbo",
    "nx",
    "yarn",
];
/// With one of these words a runner starts the scripts of another package.
const ELSEWHERE: [&str; 11] = [
    "-C",
    "-F",
    "-r",
    "-w",
    "--cwd",
    "--dir",
    "--filter",
    "--prefix",
    "--recursive",
    "--workspace",
    "--workspaces",
];

/// One line for each package with scripts that start Playwright and that nothing here starts, also not in several steps.
fn unstarted(root: &Path, dirs: &BTreeSet<String>) -> Vec<String> {
    let mut texts = BTreeMap::new();
    for dir in dirs {
        let manifest = manifest(root, dir).unwrap_or_default();
        for (name, text) in manifest["scripts"].as_object().into_iter().flatten() {
            if let Some(text) = text.as_str() {
                texts.insert((dir.as_str(), name.as_str().to_owned()), programs(text));
            }
        }
    }
    let mut started: BTreeSet<&(&str, String)> = BTreeSet::new();
    let mut todo: Vec<&(&str, String)> = texts
        .keys()
        .filter(|(_, name)| SCRIPTS.contains(&name.as_str()))
        .collect();
    while let Some(key) = todo.pop() {
        if !started.insert(key) {
            continue;
        }
        let (dir, name) = key;
        let programs = texts.get(key).map_or(&[][..], Vec::as_slice);
        todo.extend(texts.keys().filter(|(other, script)| {
            // A package manager starts these two by itself.
            let is_beside = ["pre", "post"]
                .iter()
                .any(|word| script.strip_prefix(word) == Some(name));
            other == dir && is_beside
                || programs
                    .iter()
                    .any(|words| names(words, script, other == dir))
        }));
    }
    let mut left: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (key, programs) in &texts {
        if !started.contains(key) && plays(programs) {
            left.entry(key.0).or_default().push(&key.1);
        }
    }
    left.into_iter()
        .map(|(dir, names)| {
            format!(
                "not run: {}: browser tests of the script {}. hard-eng {SELF} starts only {}",
                graph::shown(dir),
                names.join(", "),
                SCRIPTS.join(", ")
            )
        })
        .collect()
}

/// Whether the words of a program start this script, of the same package or of another one.
fn names(words: &[String], script: &str, is_same: bool) -> bool {
    // A runner such as `concurrently` takes whole commands, each as one word.
    let commands = words.iter().filter(|word| word.contains(' '));
    if commands
        .flat_map(|word| programs(word))
        .any(|words| names(&words, script, is_same))
    {
        return true;
    }
    let last = |word: &String| word.rsplit('/').next().unwrap_or(word).to_owned();
    let runner = words
        .iter()
        .map(last)
        .find(|word| RUNNERS.contains(&word.as_str()));
    let Some(runner) = runner else { return false };
    let is_elsewhere = matches!(&*runner, "turbo" | "nx")
        || words.iter().any(|word| {
            let option = word.split('=').next().unwrap_or(word);
            ELSEWHERE.contains(&option)
        })
        || words
            .iter()
            .any(|word| word == "workspace" || word == "workspaces");
    (is_same || is_elsewhere)
        && words.iter().any(|word| {
            let word = word.strip_prefix("npm:").unwrap_or(word);
            word == script
                || word
                    .strip_suffix('*')
                    .filter(|start| !start.is_empty())
                    .is_some_and(|start| script.starts_with(start))
        })
}

/// The programs that a script starts. One that only prints its words starts nothing.
fn programs(script: &str) -> Vec<Vec<String>> {
    let mut all = crate::guard::programs(script);
    all.retain(|words| {
        let first = words.first().map(String::as_str);
        !matches!(first, Some("echo" | "printf"))
    });
    all
}

/// Whether one of them is the test run of Playwright, by its own name or by the file of its package.
fn plays(programs: &[Vec<String>]) -> bool {
    let is_playwright = |word: &String| {
        let last = word.rsplit('/').next().unwrap_or(word);
        last.split('@').next() == Some("playwright")
            || word.starts_with("@playwright/test")
            || word.ends_with("playwright/cli.js")
            || word.ends_with("playwright/test/cli.js")
    };
    // The first word that is no option and no value of one tells what Playwright does.
    let does_test = |rest: &[String]| {
        let before = iter::once("").chain(rest.iter().map(String::as_str));
        let mut told = rest.iter().zip(before).filter(|(word, before)| {
            *word == "test" || !word.starts_with('-') && !before.starts_with('-')
        });
        told.next().is_some_and(|(word, _)| word == "test")
    };
    programs.iter().any(|words| {
        let mut starts = words.iter().enumerate();
        words
            .iter()
            .any(|word| word.contains("playwright test ") || word.ends_with("playwright test"))
            || starts.any(|(at, word)| {
                is_playwright(word) && does_test(words.get(at + 1..).unwrap_or_default())
            })
    })
}

/// A package stands after those that it depends on.
fn in_order<'a>(root: &Path, separate: &BTreeSet<String>, dirs: &[&'a String]) -> Vec<&'a String> {
    let below = |dir: &String| {
        let only = BTreeSet::from([dir.clone()]);
        graph::with_listed(root, separate, &only).map_or(0, |found| found.len())
    };
    let mut sorted = dirs.to_vec();
    sorted.sort_by_cached_key(|dir| (**dir == ONE_PACKAGE, below(dir)));
    sorted
}

fn start(
    root: &Path,
    (bun, own): (&Path, &OnceCell<Vec<PathBuf>>),
    dir: &str,
    words: &[&str],
) -> Result<bool, CheckError> {
    let own = own.get_or_init(|| {
        let added = bun.parent().and_then(crate::tools::bunx_or_tell);
        // The folder of `bun` comes first, because its content is checked.
        bun.parent()
            .map(Path::to_owned)
            .into_iter()
            .chain(added)
            .collect()
    });
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(own.iter().cloned().chain(std::env::split_paths(&path)))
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

fn manifest(root: &Path, dir: &str) -> Option<Value> {
    let text = crate::git::read_project_file(root, &graph::join(dir, "package.json"))?;
    serde_json::from_slice(&text).ok()
}

fn has_script(root: &Path, dir: &str, script: &str) -> bool {
    manifest(root, dir).is_some_and(|manifest| manifest["scripts"][script].is_string())
}

fn names_playwright(root: &Path, dir: &str) -> bool {
    let named = graph::dependencies(root, dir);
    named.iter().any(|name| PLAYWRIGHT.contains(&&**name))
}
