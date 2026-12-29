//! The scripts of the project that prove more than its tests do. They are slow, so the hosted run starts them.

use crate::graph::{self, ONE_PACKAGE};
use crate::reach::Reach;
use crate::verify::Tools;
use crate::work::{self, CheckError, Options, Summary, TEST_ENV};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::path::Path;
use std::process::Command;

mod whole;

/// In the order in which they start.
const SCRIPTS: [&str; 4] = ["check:generated", BUILD, INTEGRATION, JOURNEYS];
const BUILD: &str = "build";
const INTEGRATION: &str = "test:integration";
const JOURNEYS: &str = "test:ui";
const PLAYWRIGHT: [&str; 2] = ["@playwright/test", "playwright"];

pub(crate) fn run(options: &Options<Tools>) -> Result<Summary, CheckError> {
    let root = &options.root;
    let loaded = work::load(root, &options.base)?;
    let all = graph::packages(root);
    let why = unread(&loaded, &all);
    let scripts = match why {
        // This one can judge the changed file itself.
        Some(_) => &SCRIPTS[..1],
        None => &SCRIPTS[..],
    };
    let picked = loaded.pick.packages();
    let picked: BTreeSet<String> = picked.into_iter().map(str::to_owned).collect();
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
    let unstarted = unstarted(root, &played);
    let bun = &options.tools.bun.path()?;
    let (mut ran, mut failed) = (Vec::new(), Vec::new());
    let mut has_browsers = false;
    for &script in scripts {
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
    lines.extend(unstarted);
    lines.extend(why.map(|why| format!("hard-eng {SELF}: no build and no journey, because {why}")));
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

/// Why no build and no journey can tell anything about the change, or none when one can.
fn unread(loaded: &work::Loaded, all: &BTreeSet<String>) -> Option<&'static str> {
    if loaded.changes.is_empty() {
        return None;
    }
    // Another runner than that of Playwright can start the unit tests.
    let starts_units = |dir: &String| {
        let scripts = manifest(&loaded.root, dir).unwrap_or_default();
        let is_other = |text: &str| {
            let all = programs(text);
            let runs_tests = |words: &Vec<String>| {
                let mut words = words.iter();
                words.any(|word| ["test", "jest", "vitest"].contains(&word.as_str()))
            };
            let mut others = all.iter().filter(|one| !plays(&[(*one).clone()]));
            !plays(&all) || others.any(runs_tests)
        };
        scripts["scripts"][INTEGRATION].is_string()
            || scripts["scripts"][JOURNEYS].as_str().is_some_and(is_other)
    };
    let why = match crate::reach::of(loaded) {
        Reach::Nobody => "only people and agents read what changed",
        Reach::Tests if !all.iter().any(starts_units) => "only unit tests read what changed",
        _ => return None,
    };
    (!whole::is_read(loaded, all)).then_some(why)
}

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

/// The programs of each script, by package and name.
type Commands<'a> = BTreeMap<(&'a str, String), Vec<Vec<String>>>;

/// The scripts of these packages, and those of them that the ones in `SCRIPTS` start, also in several steps.
fn started_scripts<'a>(
    root: &Path,
    dirs: &'a BTreeSet<String>,
) -> (Commands<'a>, BTreeSet<(&'a str, String)>) {
    let mut texts = BTreeMap::new();
    for dir in dirs {
        let manifest = manifest(root, dir).unwrap_or_default();
        for (name, text) in manifest["scripts"].as_object().into_iter().flatten() {
            if let Some(text) = text.as_str() {
                texts.insert((dir.as_str(), name.as_str().to_owned()), programs(text));
            }
        }
    }
    let mut started = BTreeSet::new();
    let mut todo: Vec<&(&str, String)> = texts
        .keys()
        .filter(|(_, name)| SCRIPTS.contains(&name.as_str()))
        .collect();
    while let Some(key) = todo.pop() {
        if !started.insert(key.clone()) {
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
    (texts, started)
}

/// One line for each package with scripts that start Playwright and that nothing here starts, also not in several steps.
fn unstarted(root: &Path, dirs: &BTreeSet<String>) -> Vec<String> {
    let (texts, started) = started_scripts(root, dirs);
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
