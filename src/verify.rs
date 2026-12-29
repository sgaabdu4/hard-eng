use crate::booking::{self, Booking};
use crate::bun_pin;
use crate::check::Keys;
use crate::covered::{self, Source};
use crate::db_calls;
use crate::foreign;
use crate::git::{self, TreeHasher};
use crate::graph;
use crate::jobs;
use crate::key::{self, Named, Unnamed};
use crate::languages;
use crate::origin;
use crate::owed::Why;
use crate::ran::Ran as RanRecords;
use crate::record::{Writer, decimal};
use crate::reformatted::Reformatted;
use crate::report::{self, Location, Outcome};
use crate::screen_job::{self, Look};
use crate::store::{Lookup, Output, Store};
use crate::stored_proof;
use crate::test_rules;
use crate::work::{
    self, INSTALL_STEPS, Job, Stamp, describe, has_modules_folder, identity, io, write_record,
};
pub use crate::work::{CheckError, Summary};
use crate::written::{self, Moved};

pub struct Tools {
    pub bun: work::Tool,
    pub store: Option<PathBuf>,
    /// The turn end stops after some seconds, so work of a minute is owed there.
    pub is_turn_end: bool,
}

pub type Options = work::Options<Tools>;
use std::cell::{Cell, OnceCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

const JUNIT: &str = "js-test.junit.xml";
const COVERAGE: &str = "js-test.coverage";
const LCOV: &str = "lcov.info";
const BUNFIG: &str = "bunfig.toml";
const STRAY: &str = "this test file lies in no package, so nothing runs it. Next step: give its folder a package.json with a name, add the folder to `workspaces` of the root package.json, and run bun install";
const LOST: &str = "this package had test files at the base and has none now";
pub(crate) const BUN_TEST_EXTENSIONS: [&str; 8] =
    ["js", "jsx", "ts", "tsx", "mjs", "cjs", "mts", "cts"];
pub(crate) const BUN_FLAGS: [&str; 6] = [
    "test",
    "--no-install",
    "--reporter=junit",
    "--coverage",
    "--coverage-reporter=lcov",
    "--parallel-delay=0",
];

/// One start of the tests: its folder, its `JUnit` report and its LCOV report.
pub(crate) struct Start {
    pub(crate) folder: String,
    pub(crate) code: Option<i32>,
    pub(crate) junit: PathBuf,
    pub(crate) lcov: PathBuf,
    pub(crate) expected: BTreeSet<String>,
    /// It ran tests that the change does not reach, for the floor of line cover.
    pub(crate) is_later: bool,
}

const OUTPUT: &str = "js-test.output.txt";

struct Ran {
    starts: Vec<Start>,
}

struct Plan {
    folder: String,
    paths: Vec<String>,
    left_to_playwright: Vec<String>,
    expected: BTreeSet<String>,
}

impl Plan {
    /// The same start for the other tests, each by its name. `None`: these are all.
    fn without(&self, settled: &BTreeSet<String>) -> Option<Plan> {
        if settled.is_empty() {
            return None;
        }
        let left: BTreeSet<String> = self.expected.difference(settled).cloned().collect();
        let named = |file: &String| {
            let inside = graph::below(&self.folder, file).unwrap_or(file);
            format!("./{inside}")
        };
        Some(Plan {
            folder: self.folder.clone(),
            paths: left.iter().map(named).collect(),
            left_to_playwright: self.left_to_playwright.clone(),
            expected: left,
        })
    }
}

/// Bun reads these names without regard to upper and lower case.
pub fn is_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    BUN_TEST_EXTENSIONS.contains(&extension)
        && ["test", "spec"]
            .iter()
            .any(|kind| stem.ends_with(&format!(".{kind}")) || stem.ends_with(&format!("_{kind}")))
}

pub struct Scope {
    pub tests: BTreeSet<String>,
    pub vanished: Vec<String>,
    /// Test files in no package, in a folder where the change touches a script that lies in no package either.
    pub(crate) stray: BTreeSet<String>,
    /// The change gave the folders of such tests only the format.
    is_format_only: bool,
    /// Playwright runs these files, so no start of Bun gets them.
    pub(crate) played: BTreeSet<String>,
    /// The tests of Playwright in the whole project that no job starts, and the ones that only a hosted run starts.
    unstarted: BTreeSet<String>,
    hosted: BTreeSet<String>,
    /// Deno runs these files, so no start of Bun gets them.
    of_deno: BTreeSet<String>,
    /// Not all tests of the picked packages.
    is_part: bool,
    /// The tests that a run in CI left out, because the change does not reach them.
    left: BTreeSet<String>,
    /// How many tests run, and why.
    said: Option<String>,
}

/// From here on a run of all test files says why, also when each one can reach the change, and a run of a part tells what a worker costs.
const MANY: usize = 50;

impl Scope {
    pub fn runs(&self) -> bool {
        !self.tests.is_empty() || self.is_short()
    }

    /// Leaves out the tests that the change cannot reach.
    fn narrow(&mut self, loaded: &work::Loaded, in_ci: bool) {
        if self.tests.is_empty() || self.is_part || self.said.is_some() {
            return;
        }
        let all = self.tests.len();
        // Nobody repeats a run on the host, so it starts the tests with a hidden way to the change too.
        let reached = if in_ci {
            crate::js_reach::surely_reached
        } else {
            crate::js_reach::reached
        };
        match reached(loaded, &self.tests) {
            Ok(tests) if tests.len() < all => {
                work::stat(&format!(
                    "js-test: {} of {all} test files can reach the change",
                    tests.len()
                ));
                self.is_part = true;
                if in_ci {
                    self.left = self.tests.difference(&tests).cloned().collect();
                    self.said = Some(format!(
                        "{} of {all} test files run, because the change can reach only these",
                        tests.len()
                    ));
                }
                self.tests = tests;
            }
            Ok(_) if all < MANY => {}
            Ok(_) => {
                self.said = Some(format!(
                    "all {all} test files run, because each one can reach the change"
                ))
            }
            Err(why) => self.said = Some(format!("all {all} test files run, because {why}")),
        }
    }

    /// Takes all tests back, because a settings file that the program cannot trust can lead to any file.
    fn widen(&mut self, all: BTreeSet<String>) {
        let count = all.len();
        self.said = Some(format!(
            "all {count} test files run, because the settings are refused"
        ));
        self.is_part = false;
        self.left.clear();
        self.tests = all;
    }

    /// The same project with other tests.
    fn with(&self, tests: BTreeSet<String>) -> Self {
        Self {
            tests,
            vanished: Vec::new(),
            stray: BTreeSet::new(),
            is_format_only: false,
            played: self.played.clone(),
            unstarted: BTreeSet::new(),
            hosted: BTreeSet::new(),
            of_deno: self.of_deno.clone(),
            is_part: false,
            left: BTreeSet::new(),
            said: None,
        }
    }

    /// Takes tests that the change does not reach, because the floor of line cover needs them.
    fn take(&mut self, tests: BTreeSet<String>) {
        let reached = self.tests.len();
        self.left.retain(|test| !tests.contains(test));
        self.tests.extend(tests);
        self.is_part = !self.left.is_empty();
        let (ran, all) = (self.tests.len(), self.tests.len() + self.left.len());
        self.said = Some(format!(
            "{ran} of {all} test files run. After the first {reached} of them, the others had to show that the tests run enough of each changed package (cover-floor)"
        ));
    }

    /// Tests that must run have no start.
    fn is_short(&self) -> bool {
        !self.vanished.is_empty() || !self.stray.is_empty()
    }

    /// A folder outside of each package that only got the format of the tool asks for no package.
    fn leave_out_format(
        &mut self,
        loaded: &work::Loaded,
        bun: &work::Tool,
    ) -> Result<(), CheckError> {
        if self.stray.is_empty() {
            return Ok(());
        }
        let loose = loose_sources(loaded);
        let mut tidy = Reformatted::new(&loaded.root, &loaded.base, bun).sides(&loose)?;
        tidy.retain(|_, sides| sides.is_format_only());
        let touched = loose.into_iter().filter(|file| !tidy.contains_key(*file));
        let touched: BTreeSet<Option<&str>> = touched.map(top).collect();
        self.stray.retain(|file| touched.contains(&top(file)));
        self.is_format_only = self.stray.is_empty();
        Ok(())
    }

    /// The findings that no report of a start holds.
    fn missing(&self) -> Vec<Location> {
        let place = |file: &str, rule: &str| Location {
            file: file.to_owned(),
            line: None,
            rule: Some(rule.to_owned()),
            message: None,
        };
        let lost = self.vanished.iter().map(|package| match package.as_str() {
            graph::ONE_PACKAGE => place("package.json", LOST),
            package => place(package, LOST),
        });
        let stray = self.stray.iter().map(|file| place(file, STRAY));
        lost.chain(stray).collect()
    }

    pub(crate) fn unjudged(&self, changes: &[git::Change]) -> Vec<String> {
        crate::unjudged::played(&self.unstarted, &self.hosted, changes)
    }
}

pub(crate) fn is_counted_test(root: &Path, package: &str, file: &str) -> bool {
    is_test_file(file)
        && !has_modules_folder(file)
        && !work::has_dot_folder(package, file)
        && !foreign::is_foreign(root, file)
        && !languages::is_of_deno(root, file)
}

pub fn scope(loaded: &work::Loaded) -> Result<Scope, CheckError> {
    let mut found = Scope {
        tests: BTreeSet::new(),
        vanished: Vec::new(),
        stray: BTreeSet::new(),
        is_format_only: false,
        played: BTreeSet::new(),
        unstarted: BTreeSet::new(),
        hosted: BTreeSet::new(),
        of_deno: BTreeSet::new(),
        is_part: false,
        left: BTreeSet::new(),
        said: None,
    };
    if !loaded.has_package {
        return Ok(found);
    }
    let is_of_deno =
        |file: &&String| is_test_file(file) && languages::is_of_deno(&loaded.root, file);
    found.of_deno = loaded.listed.iter().filter(is_of_deno).cloned().collect();
    let played = loaded.played(loaded.listed.iter().filter(|file| is_test_file(file)));
    let played_before = OnceCell::new();
    found.stray = stray(loaded, &played);
    let was_played = |file: &String| {
        let before = played_before.get_or_init(|| played_at_base(loaded));
        before.contains(file)
    };
    let is_emptied = loaded.is_emptied();
    for package in loaded.pick.packages() {
        let now: Vec<String> = loaded
            .listed
            .iter()
            .filter(|file| {
                is_counted_test(&loaded.root, package, file)
                    && owns(&loaded.head_packages, package, file)
                    && git::is_project_file(&loaded.root, file)
            })
            .cloned()
            .collect();
        let (browser, now): (Vec<String>, Vec<String>) =
            now.into_iter().partition(|file| played.contains(file));
        found.played.extend(browser);
        let had = || {
            loaded.base_files.iter().any(|file| {
                is_counted_test(&loaded.root, package, file)
                    && owns(&loaded.base_packages, package, file)
                    && !was_played(file)
            })
        };
        let is_gone = package == graph::ONE_PACKAGE && is_emptied;
        if now.is_empty() && !is_gone && had() && !went_with_its_code(loaded, package, &was_played)?
        {
            found.vanished.push(package.to_owned());
        }
        found.tests.extend(now);
    }
    if !loaded.pick.packages().is_empty() {
        // The tests of a page can lie in a package of their own, which no change of the page reaches.
        let is_counted = |file: &&String| {
            graph::owner(loaded.head_packages.iter(), file)
                .is_some_and(|dir| is_counted_test(&loaded.root, dir, file))
        };
        let all = played.iter().filter(is_counted).cloned().collect();
        (found.unstarted, found.hosted) = crate::browser_starts::split(loaded, all);
    }
    // Another change always reaches a test, so only a start asks which ones.
    if crate::js_reach::only_documents(loaded) {
        found.narrow(loaded, false);
    }
    if !is_emptied {
        let lost = lost_with_the_shape(loaded, &played, &was_played);
        found.vanished.extend(lost);
        found
            .vanished
            .extend(lost_in_a_dot_folder(loaded, &was_played));
        found.vanished.sort();
        found.vanished.dedup();
    }
    Ok(found)
}

fn is_unowned(loaded: &work::Loaded, file: &str) -> bool {
    graph::owner(loaded.head_packages.iter(), file).is_none()
}

fn top(file: &str) -> Option<&str> {
    file.split_once('/').map(|(top, _)| top)
}

/// The changed scripts that lie in no package.
fn loose_sources(loaded: &work::Loaded) -> BTreeSet<&str> {
    let changed = loaded.changes.iter().map(|change| change.path.as_str());
    changed
        .filter(|file| work::is_own_source(&loaded.root, file) && is_unowned(loaded, file))
        .collect()
}

fn stray(loaded: &work::Loaded, played: &BTreeSet<String>) -> BTreeSet<String> {
    let touched: BTreeSet<Option<&str>> = loose_sources(loaded).into_iter().map(top).collect();
    if touched.is_empty() {
        return BTreeSet::new();
    }
    // Bun cannot run a test of Deno.
    let is_of_deno = |file: &str| {
        let text = loaded.text(file).unwrap_or_default();
        ["Deno.test", "\"jsr:", "\"https://deno.land/"]
            .iter()
            .any(|sign| text.contains(sign))
    };
    let is_left = |file: &&String| {
        is_counted_test(&loaded.root, "", file)
            && is_unowned(loaded, file)
            && touched.contains(&top(file))
            && !played.contains(*file)
            && git::is_project_file(&loaded.root, file)
            && !is_of_deno(file)
    };
    loaded.listed.iter().filter(is_left).cloned().collect()
}

/// All code of the project that the lost tests of a package run is deleted, and no new code took its place. Then nothing is left that they could test.
fn went_with_its_code(
    loaded: &work::Loaded,
    package: &str,
    was_played: &dyn Fn(&String) -> bool,
) -> Result<bool, CheckError> {
    let files: BTreeSet<String> = loaded.base_files.iter().cloned().collect();
    let mut next: BTreeSet<String> = files
        .iter()
        .filter(|file| {
            is_counted_test(&loaded.root, package, file)
                && owns(&loaded.base_packages, package, file)
                && !was_played(file)
        })
        .cloned()
        .collect();
    if !next.iter().all(|file| crate::tsc::is_source(file)) {
        return Ok(false);
    }
    let mut used = next.clone();
    let tests = used.len();
    let stays: BTreeSet<String> = files
        .iter()
        .filter(|file| {
            // A file that Git now ignores is still there.
            loaded.root.join(file).symlink_metadata().is_ok()
                && work::is_own_source(&loaded.root, file)
                && !is_test_file(file)
        })
        .cloned()
        .collect();
    let has_code = |file: &String| {
        let text = loaded.text(file);
        text.is_none_or(|text| crate::test_rules::statement_lines(file, text.as_bytes()) > 0)
    };
    let manifests = work::TempFolder::create("hard-eng-base-manifests")?;
    git::write_base_manifests(&loaded.root, &loaded.base, manifests.path())?;
    while !next.is_empty() {
        let names: Vec<&str> = next.iter().map(String::as_str).collect();
        let texts = git::bytes_at(&loaded.root, &loaded.base, &names)?;
        let Ok(texts) = texts
            .into_iter()
            .map(String::from_utf8)
            .collect::<Result<Vec<_>, _>>()
        else {
            return Ok(false);
        };
        // A test can start a file as a program, with its name in a text.
        let started = stays
            .iter()
            .filter(|file| texts.iter().any(|text| tells(text, file)));
        if started.into_iter().any(has_code) {
            return Ok(false);
        }
        let scripts: BTreeMap<String, String> = next.into_iter().zip(texts).collect();
        let Some(named) = graph::named_by(manifests.path(), &files, &scripts) else {
            return Ok(false);
        };
        if named.intersection(&stays).any(has_code) {
            return Ok(false);
        }
        next = named.difference(&used).cloned().collect();
        used.extend(next.iter().cloned());
        next.retain(|file| crate::tsc::is_source(file));
    }
    let names: BTreeSet<&str> = used.iter().map(|file| work::base_name(file)).collect();
    let moved = foreign::moved(&loaded.root, &loaded.changes, &loaded.base_files);
    let is_code = |file: &str| work::is_own_source(&loaded.root, file) || moved.contains(file);
    let is_replaced = loaded.listed.iter().any(|file| {
        !files.contains(file)
            && is_code(file)
            && (owns(&loaded.head_packages, package, file) || names.contains(work::base_name(file)))
    });
    Ok(used.len() > tests && !is_replaced)
}

/// The name of `file` stands in `text` as a whole word.
pub(crate) fn tells(text: &str, file: &str) -> bool {
    let name = work::base_name(file);
    let is_part = |letter: char| letter.is_alphanumeric() || matches!(letter, '-' | '_' | '.');
    text.match_indices(name).any(|(at, _)| {
        let before = text.get(..at).and_then(|part| part.chars().next_back());
        let after = text
            .get(at + name.len()..)
            .and_then(|part| part.chars().next());
        !before.is_some_and(is_part) && !after.is_some_and(is_part)
    })
}

pub(crate) fn played_at_base(loaded: &work::Loaded) -> BTreeSet<String> {
    let changed: BTreeSet<&str> = loaded.changes.iter().map(|one| one.path.as_str()).collect();
    let read = |file: &str| {
        if changed.contains(file) {
            loaded.base_text(file)
        } else {
            loaded.text(file)
        }
    };
    if !loaded.names_playwright() && !graph::names_playwright(&loaded.base_files, read) {
        return BTreeSet::new();
    }
    let files: BTreeSet<String> = loaded.base_files.iter().cloned().collect();
    let tests = files.iter().filter(|file| is_test_file(file));
    graph::played(&files, tests, read)
}

/// A package in a dot folder that is one no longer: its files belong to an outer package now, whose run skips them.
fn lost_in_a_dot_folder(
    loaded: &work::Loaded,
    was_played: &dyn Fn(&String) -> bool,
) -> Vec<String> {
    let is_skipped = |file: &String| {
        graph::owner(loaded.head_packages.iter(), file)
            .is_some_and(|dir| work::has_dot_folder(dir, file))
    };
    loaded
        .base_files
        .iter()
        .filter(|file| loaded.listed.contains(*file) && is_skipped(file))
        .filter_map(|file| {
            graph::owner(loaded.base_packages.iter(), file)
                .filter(|dir| is_counted_test(&loaded.root, dir, file) && !was_played(file))
        })
        .map(|dir| dir.to_owned())
        .collect()
}

/// The folders that lost their tests while the project changed between one package and workspaces, or got its first `package.json`. A package name of one side can have no pair on the other, so the folders of both are compared.
fn lost_with_the_shape(
    loaded: &work::Loaded,
    played: &BTreeSet<String>,
    was_played: &dyn Fn(&String) -> bool,
) -> Vec<String> {
    let is_one = |packages: &BTreeSet<String>| packages.contains(graph::ONE_PACKAGE);
    let is_same = is_one(&loaded.base_packages) == is_one(&loaded.head_packages);
    if is_same && !loaded.base_packages.is_empty() {
        return Vec::new();
    }
    let mut folders = loaded.known_packages();
    folders.insert(graph::ONE_PACKAGE.to_owned());
    let has_test = loaded.listed.iter().any(|file| {
        let owner = graph::owner(folders.iter(), file);
        !played.contains(file) && owner.is_some_and(|dir| is_counted_test(&loaded.root, dir, file))
    });
    let moved = foreign::moved(&loaded.root, &loaded.changes, &loaded.base_files);
    let is_counted = |dir: &str, file: &str| is_counted_test(&loaded.root, dir, file);
    let is_code = |file: &str| work::is_own_source(&loaded.root, file) || moved.contains(file);
    let is_lost = |dir: &&String| {
        let mut had = loaded.base_files.iter();
        let mut now = loaded
            .listed
            .iter()
            .filter(|file| owns(&folders, dir, file));
        had.any(|file| is_counted(dir, file) && owns(&folders, dir, file) && !was_played(file))
            && !now
                .clone()
                .any(|file| is_counted(dir, file) && !played.contains(file))
            && (!has_test
                || !dir.is_empty() && loaded.head_packages.contains(*dir)
                || now.any(|file| is_code(file) && !work::is_root_settings(file)))
    };
    folders.iter().filter(is_lost).cloned().collect()
}

pub fn owns(packages: &BTreeSet<String>, package: &str, file: &str) -> bool {
    graph::owner(packages.iter(), file).is_some_and(|owner| owner == package)
}

pub fn run(options: &Options) -> Result<Summary, CheckError> {
    run_as(options, origin::current()?, std::env::var_os("CI"))
}

pub fn run_as(
    options: &Options,
    writer: Writer,
    ci: Option<std::ffi::OsString>,
) -> Result<Summary, CheckError> {
    let is_hosted = origin::judges_request(&writer);
    let mut summary = run_jobs(options, writer, ci)?;
    if is_hosted && summary.passed {
        let bun = &options.tools.bun;
        let (holds, lines) = stored_proof::judge_on_host(&options.root, &options.base, bun)?;
        summary.passed = holds;
        summary.lines.splice(0..0, lines);
    }
    Ok(summary)
}

/// Adds to a run on the machine of the writer what the host refuses and no test has to tell.
pub(crate) fn with_refused_plans(
    mut summary: Summary,
    root: &Path,
    base: &str,
) -> Result<Summary, CheckError> {
    if origin::is_hosted(&origin::current()?) || !git::may_know_origin(root) {
        return Ok(summary);
    }
    let lines = match stored_proof::refused_here(root, base) {
        Ok(lines) => {
            if !lines.is_empty() {
                summary.passed = false;
                named_as_failed(&mut summary.lines, lines.len());
            }
            lines
        }
        Err(error) => vec![format!(
            "not proved yet: the criteria files cannot be judged: {error}"
        )],
    };
    let before_end = summary.lines.len().saturating_sub(1);
    summary.lines.splice(before_end..before_end, lines);
    Ok(summary)
}

/// The first line says no pass then, and the last one counts the plans.
fn named_as_failed(lines: &mut [String], plans: usize) {
    const START: &str = "hard-eng verify: ";
    for line in lines.iter_mut() {
        let rest = line.strip_prefix(START).and_then(|rest| {
            rest.strip_prefix("pass")
                .or_else(|| rest.strip_prefix("ran"))
        });
        if let Some(rest) = rest {
            *line = format!("{START}a criteria file does not hold{rest}");
        }
    }
    if let Some(end) = lines.last_mut() {
        *end = crate::owed::with_failed(end, "plan", plans);
    }
}

fn run_jobs(
    options: &Options,
    writer: Writer,
    ci: Option<std::ffi::OsString>,
) -> Result<Summary, CheckError> {
    let loaded = work::load(&options.root, &options.base)?;
    if loaded.changes.is_empty() {
        if screen_job::is_due_alone(&loaded)? {
            return only_screens(options, &writer, ci, &loaded);
        }
        return Ok(Summary {
            passed: true,
            lines: std::iter::once("hard-eng verify: pass, no file changed".into())
                .chain(loaded.unheld())
                .chain([crate::owed::end_line(&[])])
                .collect(),
        });
    }
    let mut ledger = work::RunLedger::default();
    let ran = if loaded.has_package {
        verify_changed(options, writer, ci, &loaded, &mut ledger)
    } else {
        no_package(options, &writer, ci, &loaded, &mut ledger)
    };
    ran.or_else(|error| {
        ledger.plan_if_missing(&loaded);
        ledger.stopped(options, error)
    })
}

/// Only files beside the folder of the project changed, and a page of it can show them.
fn only_screens(
    options: &Options,
    writer: &Writer,
    ci: Option<std::ffi::OsString>,
    loaded: &work::Loaded,
) -> Result<Summary, CheckError> {
    let mut ledger = work::RunLedger::default();
    ledger.plan(
        &loaded.asked_base,
        jobs::screens_job(true).into_iter().collect(),
    );
    let store = work::open_store(options.tools.store.as_deref(), origin::in_ci(writer, ci))?;
    let tree = TreeHasher::new(&loaded.root).hash()?;
    let dir = work::record_folder(&options.records, &tree)?;
    let stamp = Stamp::of(writer, &dir, &tree, loaded);
    let look = Look::new(loaded, &tree, store);
    let ran = look
        .begun()
        .and_then(|due| look.settle(due, &stamp, &mut ledger, false));
    let screens = match ran {
        Ok(screens) => screens,
        Err(error) => return ledger.stopped(options, error),
    };
    let (label, end) = ledger.finish(options, &tree);
    let is_clean = screens.findings.is_empty();
    let mut lines = screens.findings;
    lines.extend(screens.notes);
    lines.push(if is_clean {
        let records = crate::git::shown(&dir);
        format!("hard-eng verify: {label} (no file of this project changed, but one that its pages use). Records: {records}")
    } else {
        next_step(true, &dir)
    });
    lines.push(end);
    Ok(Summary {
        passed: is_clean && label != work::FAILED,
        lines,
    })
}

/// No job of `verify` applies. The end line still names what `check` owes.
fn no_package(
    options: &Options,
    writer: &Writer,
    ci: Option<std::ffi::OsString>,
    loaded: &work::Loaded,
    ledger: &mut work::RunLedger,
) -> Result<Summary, CheckError> {
    ledger.plan(&loaded.asked_base, jobs::expected(loaded)?);
    let store = work::open_store(options.tools.store.as_deref(), origin::in_ci(writer, ci))?;
    loaded.dart.outside(&loaded.root, store.as_ref());
    let dart_store = store.as_ref().filter(|_| loaded.dart.has_tests());
    let hasher = TreeHasher::new(&loaded.root);
    let tree = hasher.hash()?;
    let records = work::absolute(&options.records)?;
    let dir = work::record_folder(&records, &tree)?;
    let stamp = Stamp::of(writer, &dir, &tree, loaded);
    let others = other_languages(options, loaded, (&tree, &dir), ledger)?;
    if !others.is_empty() && hasher.hash()? != tree {
        return Ok(moved_by_tests(options, ledger));
    }
    let lintable = work::lintable(&loaded.root, &loaded.changes);
    let read = key::Disk::read(
        &loaded.root,
        false,
        dart_store,
        &left_out(options, &records),
    )
    .map(|disk| {
        let judged = key::judge(&loaded.root, &loaded.pick, &disk);
        (disk, judged)
    });
    let refusal = read
        .and_then(|read| {
            crate::check::prior(ledger, loaded, &stamp, &read, &options.tools.bun, &lintable)
        })
        .err();
    let stamp = Stamp {
        counts: refusal.is_none(),
        ..stamp
    };
    for job in &others {
        ledger.ran(job, write_record(&stamp, job, false)?);
    }
    let dart = Dart {
        options,
        loaded,
        stamp: &stamp,
        store: dart_store,
        left_out: &left_out(options, &records),
    };
    let (finished, left) = match dart.run(&hasher, ledger)? {
        Ok(ran) => ran,
        Err(lines) => {
            return Ok(Summary {
                passed: false,
                lines: [&lines[..], &[ledger.stopped_line(options)]].concat(),
            });
        }
    };
    let place = (&stamp, store.as_ref(), &hasher);
    let Some(counted) = database_calls(options, loaded, place, ledger)? else {
        return Ok(moved_by_tests(options, ledger));
    };
    let look = Look::new(loaded, &tree, store.clone());
    let begun = match refusal {
        Some(_) => None,
        None => look.begun()?,
    };
    let screens = look.settle(begun, &stamp, ledger, refusal.is_some())?;
    let (label, end) = match &refusal {
        Some(cause) => ledger.refused(cause),
        None => ledger.finish(options, &tree),
    };
    let mut lines: Vec<String> = finished
        .iter()
        .chain(&others)
        .chain(&counted)
        .flat_map(describe)
        .chain(left)
        .chain(screens.findings)
        .collect();
    let is_quiet = lines.is_empty();
    let passed = is_quiet && refusal.is_none();
    if is_quiet {
        let tests: usize = loaded.dart.tests.values().map(BTreeSet::len).sum();
        let jobs = finished.len() + others.len() + counted.len() + screens.jobs;
        let what = if finished.is_empty() {
            format!("{jobs} jobs")
        } else {
            let packages = loaded.dart.tests.len();
            format!("{jobs} jobs, {tests} test files, {packages} packages")
        };
        lines.push(if jobs == 0 {
            let why = if loaded.dart.packages.is_empty() {
                "the project has no JavaScript package and no Python test"
            } else {
                "the change needs no test that this command starts"
            };
            format!("hard-eng verify: no test ran, because {why}")
        } else {
            let records = crate::git::shown(&dir);
            format!("hard-eng verify: {label} ({what}). Records: {records}")
        });
    } else {
        lines.push(next_step(refusal.is_none(), &dir));
    }
    let at = if passed || refusal.is_some() {
        lines.len()
    } else {
        lines.len() - 1
    };
    let notes = crate::untested_repair::line(loaded).into_iter();
    lines.splice(at..at, notes.chain(loaded.unjudged()).chain(screens.notes));
    lines.splice(at..at, ledger.told.clone());
    lines.push(end);
    if let Some(cause) = refusal.as_ref().filter(|_| is_quiet) {
        lines.insert(0, cause.unsettled("verify"));
    }
    Ok(Summary {
        passed: passed && label != work::FAILED,
        lines,
    })
}

/// Jobs with their records written, and the lines of those that did not run.
type Ended = (Vec<Job>, Vec<String>);

/// The Dart jobs of `verify`, beside those of JavaScript.
struct Dart<'a> {
    options: &'a Options,
    loaded: &'a work::Loaded,
    stamp: &'a Stamp<'a>,
    store: Option<&'a Store>,
    left_out: &'a [PathBuf],
}

impl Dart<'_> {
    /// The jobs, or the lines that say that a file changed.
    fn run(
        &self,
        hasher: &TreeHasher,
        ledger: &mut work::RunLedger,
    ) -> Result<Result<Ended, Vec<String>>, CheckError> {
        let Dart {
            loaded,
            stamp,
            store,
            ..
        } = *self;
        let dart = &loaded.dart;
        let added = dart.source(&loaded.root, &loaded.base, &loaded.changes)?;
        if !dart.has_tests() && !dart.has_source(&added) {
            return Ok(Ok((Vec::new(), Vec::new())));
        }
        let sdk = crate::analyzer::dart_sdk(&loaded.root, store);
        if let (false, Err(why)) = (dart.tests.is_empty(), sdk) {
            let host = jobs::VERIFY_HOST;
            let expected = jobs::expected(loaded)?;
            let place = (self.options, loaded.asked_base.as_str());
            let lines = crate::check::no_sdk(&why, &expected, host, place, ledger);
            return Ok(Ok((Vec::new(), lines)));
        }
        let read = || key::Disk::read(&loaded.root, loaded.has_package, store, self.left_out);
        let ran = crate::dart_jobs::run(&crate::dart_jobs::Ran {
            scope: dart,
            loaded,
            bun: &self.options.tools.bun,
            root: &loaded.root,
            dir: stamp.dir,
            tree: stamp.tree,
            added: &added,
            base: &loaded.base,
            changes: &loaded.changes,
            store,
            disk: &read,
        })?;
        for (job, _) in &ran {
            ledger.note_failure(job);
        }
        if ran.iter().any(|(_, is_hit)| !is_hit) && hasher.hash()? != stamp.tree {
            return Ok(Err(vec![
                "dart-test: a file changed during the run, so no record was written".to_owned(),
                format!(
                    "Next step: finish the edit, or keep the tests from writing into the project, then run hard-eng verify --base {} again.",
                    crate::git::shell_word(Path::new(&self.options.base))
                ),
            ]));
        }
        let disk = read();
        let mut done = Vec::new();
        for (mut job, is_hit) in ran {
            job.inputs = match &disk {
                Ok(disk) => dart_key(loaded, stamp.tree, job.name, disk).ok(),
                Err(_) => None,
            }
            .unwrap_or_else(|| identity(&loaded.root, job.name, &[], &[]));
            let record = write_record(stamp, &job, is_hit)?;
            ledger.ran(&job, record);
            done.push(job);
        }
        Ok(Ok((done, Vec::new())))
    }
}

fn other_languages(
    options: &Options,
    loaded: &work::Loaded,
    (tree, dir): (&str, &Path),
    ledger: &mut work::RunLedger,
) -> Result<Vec<Job>, CheckError> {
    let mut verified = languages::verify(loaded, dir)?;
    if verified.jobs.is_empty() {
        return Ok(verified.jobs);
    }
    let disk = own_disk(options, loaded)?;
    for job in &mut verified.jobs {
        ledger.note_failure(job);
        if let Ok(disk) = &disk {
            job.inputs = diff_key(loaded, tree, job.name, disk);
        }
    }
    ledger.told.extend(verified.notes);
    Ok(verified.jobs)
}

/// Judges what the tests wrote down about the database. They must have run before. `None`: a file changed meanwhile.
fn database_calls(
    options: &Options,
    loaded: &work::Loaded,
    (stamp, store, hasher): (&Stamp<'_>, Option<&Store>, &TreeHasher),
    ledger: &mut work::RunLedger,
) -> Result<Option<Vec<Job>>, CheckError> {
    if !db_calls::is_due(loaded) {
        return Ok(Some(Vec::new()));
    }
    let disk = own_disk(options, loaded)?;
    let key = |disk| diff_key(loaded, stamp.tree, jobs::DATABASE_CALLS, disk);
    let key = disk.as_ref().map(key).ok();
    let kept = store.zip(key.as_deref());
    let ran = db_calls::run(loaded, &options.tools.bun, stamp.dir, kept)?;
    let Some((mut job, notes)) = ran else {
        return Ok(Some(Vec::new()));
    };
    if hasher.hash()? != stamp.tree {
        return Ok(None);
    }
    job.inputs = key.unwrap_or(job.inputs);
    ledger.note_failure(&job);
    ledger.told.extend(notes);
    ledger.ran(&job, write_record(stamp, &job, false)?);
    Ok(Some(vec![job]))
}

fn moved_by_tests(options: &Options, ledger: &work::RunLedger) -> Summary {
    Summary {
        passed: false,
        lines: vec![
            "hard-eng verify: a file changed while the tests ran, so nothing is recorded. Next step: let the tests write only into temporary folders, then run hard-eng verify again.".to_owned(),
            ledger.stopped_line(options),
        ],
    }
}

fn next_step(is_settled: bool, dir: &Path) -> String {
    let retry = if is_settled {
        ", then run hard-eng verify again"
    } else {
        ""
    };
    format!(
        "Next step: fix the findings above{retry}. Evidence is in {}.",
        crate::git::shown(dir)
    )
}
/// The job for the changed lines, whether the store answered it, the files that a test must load, and the changed lines when they were read.
type Coverage = (Job, bool, BTreeSet<String>, Option<Vec<covered::Changed>>);

/// The starts of the scope with what is known of their results. When the settings of the tests are refused, the scope takes `all` tests back.
fn opened(
    options: &Options,
    (in_ci, no_reuse): (bool, bool),
    loaded: &work::Loaded,
    (scope, all): (&mut Scope, BTreeSet<String>),
    records: &Path,
    hasher: &TreeHasher,
) -> Result<(Started, String, Reuse), CheckError> {
    let open = |started: &Started| {
        let naming = Naming::of(options, loaded, started, records, in_ci);
        Reuse::open(options, no_reuse, &naming, hasher)
    };
    let mut started = plan_starts(loaded, scope);
    let (mut tree, mut reuse) = open(&started)?;
    if scope.tests.len() < all.len() && reuse.is_unsure() {
        scope.widen(all);
        started = plan_starts(loaded, scope);
        if matches!(reuse.named, Some(Ok(_))) {
            (tree, reuse) = open(&started)?;
        }
    }
    Ok((started, tree, reuse))
}

fn verify_changed(
    options: &Options,
    writer: Writer,
    ci: Option<std::ffi::OsString>,
    loaded: &work::Loaded,
    ledger: &mut work::RunLedger,
) -> Result<Summary, CheckError> {
    if !key::installed(&loaded.root, &git::repository(&loaded.root)?) {
        return Err(CheckError(format!(
            "no packages are installed in {}. Next step: {INSTALL_STEPS}.",
            crate::git::shown(&loaded.root)
        )));
    }
    let hasher = TreeHasher::new(&loaded.root);
    let records = work::absolute(&options.records)?;
    crate::private::closed_folder(&records).map_err(io)?;

    let mut scope = scope(loaded)?;
    let in_ci = origin::in_ci(&writer, ci);
    let all = scope.tests.clone();
    // The commit before a push can be red, and then a test that this push does not reach must still say so.
    if !in_ci || origin::is_known_request(|name| std::env::var(name).ok()) {
        scope.narrow(loaded, in_ci);
    }
    scope.leave_out_format(loaded, &options.tools.bun)?;
    if !plan_starts(loaded, &scope).0.is_empty()
        && let Some(why) = bun_pin::refusal(&loaded.root)?
    {
        return Err(CheckError(why));
    }
    let narrowed = (&mut scope, all);
    let (started, tree, mut reuse) =
        opened(options, (in_ci, in_ci), loaded, narrowed, &records, &hasher)?;
    let naming = Naming::of(options, loaded, &started, &records, in_ci);
    let plans = naming.plans;
    let dir = work::record_folder(&records, &tree)?;
    let look = Look::new(loaded, &tree, reuse.store.clone());
    let screens = look.due()?;
    let begun = OnceCell::new();
    let begin = || -> Result<(), CheckError> {
        if let (Some(due), None) = (&screens, begun.get())
            && due.is_closed()
        {
            let _ = begun.set(look.begin(due)?);
        }
        Ok(())
    };
    let (ran, tested) = if plans.is_empty() {
        begin()?;
        (None, test_job(loaded, &dir, &scope, None, reuse.key())?)
    } else {
        let (ran, tested) = reuse.obtain(&naming, &dir, &mut scope, &begin)?;
        (Some(ran), tested)
    };

    ledger.note_failure(&tested);
    let source = match (&ran, &tested.outcome) {
        (None, _) => Source::NoRun,
        (Some(_), Outcome::Invalid(why)) => Source::NotProven(why.clone()),
        (Some(ran), _) => Source::Report(test_rules::reports_of(&ran.starts)),
    };
    let coverage_key = || match (&source, &reuse.named, &tested.outcome) {
        (Source::Report(parts), Some(Ok(test)), Outcome::Pass) if test.fault().is_none() => {
            key::coverage(loaded, test, parts).map(Some)
        }
        _ => Ok(None),
    };
    let (before, coverage_refusal) = match coverage_key() {
        Ok(key) => (key, None),
        Err(cause) => (None, Some(cause)),
    };
    let (covered, coverage_hit, required, changed) =
        reuse.coverage(loaded, &options.tools.bun, &dir, &source, before.as_deref())?;
    let lintable = work::lintable(&loaded.root, &loaded.changes);
    let dart = &loaded.dart;
    let has_dart_source =
        dart.has_source(&dart.source(&loaded.root, &loaded.base, &loaded.changes)?);
    let mut expected = jobs::planned(
        !lintable.is_empty(),
        !tested.skipped,
        !covered.skipped,
        has_dart_source,
        loaded,
    );
    expected.extend(jobs::screens_job(screens.is_some()));
    ledger.plan(&loaded.asked_base, expected);
    ledger.note_failure(&covered);
    let inputs = ran.as_ref().map(|ran| {
        let bun = &options.tools.bun;
        reuse.rule_inputs(loaded, &dir, &scope, ran, changed.as_deref(), bun)
    });
    let mut rules_note = None;
    let rules = match (&inputs, &tested.outcome) {
        // A refused digest refuses this job too, whatever it says.
        (Some(inputs), Outcome::Pass) if !reuse.is_refused() => Some(test_rules::run(inputs)?),
        (Some(inputs), Outcome::Findings { .. }) => {
            rules_note = test_rules::as_it_stands(inputs)?;
            None
        }
        _ => None,
    };
    let rules_ran = matches!(&rules, Some(test_rules::Answer::Done { hit: false, .. }));
    let mut moved = Moved::Nothing;
    if !coverage_hit || rules_ran {
        let is_same_tree = hasher.hash()? == tree;
        moved = reuse.moved(&naming, &tree)?;
        if moved.refusal().is_none() {
            if !is_same_tree {
                moved = Moved::Input("a file".to_owned());
            } else if before.is_some() && !coverage_key().is_ok_and(|after| after == before) {
                moved = Moved::Input("a settings or coverage file".to_owned());
            }
        }
    }
    if let Some(lines) = moved.refusal() {
        let stopped = ledger.stopped_line(options);
        return Ok(Summary {
            passed: false,
            lines: [&lines[..], &[stopped]].concat(),
        });
    }
    if let Moved::Output(what) = moved {
        reuse.written = Some(what);
    } else if let (Some(records), Some(ran), Some(_)) = (&reuse.records, &ran, reuse.key()) {
        records.save(loaded, &ran.starts)?;
    }
    let others = other_languages(options, loaded, (&tree, &dir), ledger)?;
    if !others.is_empty() && hasher.hash()? != tree {
        return Ok(moved_by_tests(options, ledger));
    }
    let save_coverage = before.is_some()
        && !coverage_hit
        && !covered.skipped
        && matches!(covered.outcome, Outcome::Pass);
    let stamp = Stamp::of(&writer, &dir, &tree, loaded);
    let refusal = match &reuse.disk {
        Ok(read) => {
            crate::check::prior(ledger, loaded, &stamp, read, &options.tools.bun, &lintable)
                .err()
                .or_else(|| read.1.clone().err())
                .or(coverage_refusal)
        }
        Err(cause) => Some(cause.clone()),
    };
    let save_rules = match &rules {
        Some(test_rules::Answer::Done {
            job, hit: false, ..
        }) if job.outcome == Outcome::Pass => Some(job),
        _ => None,
    };
    let stamp = Stamp {
        counts: refusal.is_none(),
        ..stamp
    };
    let note = reuse.finish(
        loaded,
        ran.as_ref(),
        &tested.outcome,
        (save_coverage.then_some(&covered), save_rules),
        &required,
        refusal.as_ref(),
    );
    let change = match (&reuse.store, &reuse.named) {
        (Some(store), Some(Ok(named))) => named.change(reuse.hit, store, &loaded.root, jobs::TEST),
        _ => None,
    };
    let refused = refusal
        .as_ref()
        .filter(|_| reuse.store.is_some())
        .map(key::Unnamed::store_note);
    let unused = reuse.refused.get()
        || match &reuse.named {
            Some(Ok(named)) => reuse.store.is_some() && named.fault().is_some(),
            Some(Err(_)) => true,
            None => false,
        };
    let reason = refused
        .as_deref()
        .or(note.as_deref().filter(|_| unused))
        .or(change.as_deref());
    work::store_reason(&dir, reason)?;
    let is_told = unused || refused.is_some() || reuse.damaged.is_some();
    let note = note.filter(|note| {
        if !is_told {
            work::stat(note);
        }
        is_told
    });
    let mut finished = vec![(tested, reuse.hit), (covered, coverage_hit)];
    let mut has_rules = true;
    match rules {
        Some(test_rules::Answer::Done { job, hit, note }) => {
            rules_note = note;
            ledger.note_failure(&job);
            finished.push((job, hit));
        }
        Some(test_rules::Answer::Owed { said, command }) => {
            rules_note = Some(test_rules::not_run(&said, &command));
            has_rules = false;
            ledger.owes(jobs::TEST_RULES, Why::NoTool, command);
        }
        None => {}
    }
    for (job, hit) in &finished {
        let record = write_record(&stamp, job, *hit)?;
        ledger.ran(job, record);
    }
    for job in &others {
        ledger.ran(job, write_record(&stamp, job, false)?);
    }
    let dart = Dart {
        options,
        loaded,
        stamp: &stamp,
        store: reuse.store.as_ref(),
        left_out: &naming.left_out,
    };
    let left = match dart.run(&hasher, ledger)? {
        Ok((jobs, lines)) => {
            finished.extend(jobs.into_iter().map(|job| (job, false)));
            lines
        }
        Err(lines) => {
            let stopped = ledger.stopped_line(options);
            return Ok(Summary {
                passed: false,
                lines: [&lines[..], &[stopped]].concat(),
            });
        }
    };
    let screens = match (screens, begun.into_inner()) {
        (Some(due), None) if refusal.is_none() => {
            let begun = look.begin(&due)?;
            Some((due, begun))
        }
        (due, begun) => due.zip(begun),
    };
    let place = (&stamp, reuse.store.as_ref(), &hasher);
    let Some(counted) = database_calls(options, loaded, place, ledger)? else {
        return Ok(moved_by_tests(options, ledger));
    };
    let screens = look.settle(screens, &stamp, ledger, refusal.is_some())?;
    let (label, end) = match &refusal {
        Some(cause) => ledger.refused(cause),
        None => ledger.finish(options, &tree),
    };
    let mut lines: Vec<String> = finished
        .iter()
        .map(|(job, _)| job)
        .filter(|job| !job.skipped)
        .chain(&others)
        .chain(&counted)
        .flat_map(describe)
        .chain(left)
        .chain(screens.findings)
        .collect();
    if lines.is_empty() {
        let store = note.map_or_else(String::new, |note| format!("; {note}"));
        let unsettled = refusal.as_ref().map(|cause| cause.unsettled("verify"));
        return Ok(Summary {
            passed: refusal.is_none() && has_rules && label != work::FAILED,
            lines: unsettled.into_iter().chain([format!(
                    "hard-eng verify: {label} ({} jobs, {} test files, {} packages{store}). Records: {}",
                    finished.len() + others.len() + counted.len() + screens.jobs,
                    scope.tests.len() + loaded.dart.tests.values().map(BTreeSet::len).sum::<usize>(),
                    loaded.pick.packages().len(),
                    crate::git::shown(&dir)
                )]).chain(rules_note).chain(loaded.unread_bunfigs()).chain(loaded.unowned()).chain(crate::untested_repair::line(loaded)).chain(loaded.unheld()).chain(scope.said.clone()).chain(loaded.freed()).chain(scope.unjudged(&loaded.changes)).chain(foreign::lines(&loaded.root, &loaded.changes, &loaded.base_files)).chain(loaded.dart.unjudged(&loaded.changes)).chain(screens.notes).chain(ledger.told.clone()).chain([end]).collect(),
        });
    }
    lines.extend(rules_note);
    lines.extend(note);
    lines.extend(loaded.unread_bunfigs());
    lines.extend(loaded.unowned());
    lines.extend(crate::untested_repair::line(loaded));
    lines.extend(loaded.unheld());
    lines.extend(scope.said.clone());
    lines.extend(loaded.freed());
    lines.extend(scope.unjudged(&loaded.changes));
    lines.extend(foreign::lines(
        &loaded.root,
        &loaded.changes,
        &loaded.base_files,
    ));
    lines.extend(loaded.dart.unjudged(&loaded.changes));
    lines.extend(screens.notes);
    lines.extend(ledger.told.clone());
    lines.push(next_step(refusal.is_none(), &dir));
    lines.push(end);
    Ok(Summary {
        passed: false,
        lines,
    })
}

fn left_out(options: &Options, records: &Path) -> Vec<PathBuf> {
    let stored = options
        .tools
        .store
        .iter()
        .filter_map(|dir| work::absolute(dir).ok());
    [fs::canonicalize(records).unwrap_or_else(|_| records.to_owned())]
        .into_iter()
        .chain(stored)
        .collect()
}

struct Naming<'a> {
    in_ci: bool,
    options: &'a Options,
    loaded: &'a work::Loaded,
    plans: &'a [Plan],
    owners: &'a BTreeSet<String>,
    left_out: Vec<PathBuf>,
}

/// The test starts and the packages that own them.
type Started = (Vec<Plan>, BTreeSet<String>);

impl<'a> Naming<'a> {
    fn of(
        options: &'a Options,
        loaded: &'a work::Loaded,
        started: &'a Started,
        records: &Path,
        in_ci: bool,
    ) -> Self {
        Self {
            in_ci,
            options,
            loaded,
            plans: &started.0,
            owners: &started.1,
            left_out: left_out(options, records),
        }
    }

    fn snapshot(&self, store: Option<&Store>) -> Result<key::Snapshot, Unnamed> {
        let bun = self
            .options
            .tools
            .bun
            .content_hash()
            .map_err(|error| key::Repair::Tool.refuse(error.0))?;
        key::snapshot(
            &key::Inputs {
                root: &self.loaded.root,
                base: &self.loaded.base,
                bun: &bun,
                flags: &BUN_FLAGS,
                packages: self.owners,
                starts: self
                    .plans
                    .iter()
                    .map(|plan| key::Start {
                        folder: &plan.folder,
                        paths: &plan.paths,
                        expected: &plan.expected,
                    })
                    .collect(),
                left_out: &self.left_out,
                programs: if self.in_ci {
                    Vec::new()
                } else {
                    crate::machine_programs::named(&self.loaded.root)
                },
            },
            store,
        )
    }
}

/// The bytes of each coverage report, by the number of the start that wrote it.
pub type Reports = BTreeMap<usize, Vec<u8>>;

/// The keys that a CI run of `verify` writes for this tree when its tests wrote these reports.
pub fn keys(options: &Options, reports: &Reports) -> Result<Keys, CheckError> {
    keys_of(options, reports, true)
}

/// The same for a run in CI, or for one on the computer of a person, which starts fewer tests.
pub(crate) fn keys_of(
    options: &Options,
    reports: &Reports,
    in_ci: bool,
) -> Result<Keys, CheckError> {
    let loaded = work::load(&options.root, &options.base)?;
    let hasher = TreeHasher::new(&loaded.root);
    let others = other_keys(options, &loaded, &hasher)?;
    if screen_job::is_due_alone(&loaded)? || !loaded.has_package && !others.is_empty() {
        let tree = hasher.hash()?;
        return Ok(Keys {
            jobs: Look::new(&loaded, &tree, None)
                .due()?
                .map(|due| (jobs::SCREENS.to_owned(), Ok(due.key().to_owned())))
                .into_iter()
                .chain(others)
                .collect(),
            tree,
            refused: None,
        });
    }
    let refused = if loaded.changes.is_empty() {
        Some("no file changed, so verify writes no record")
    } else if !key::installed(&loaded.root, &git::repository(&loaded.root)?) {
        Some("nothing is installed")
    } else {
        None
    };
    if let Some(cause) = refused {
        return Ok(Keys {
            tree: hasher.hash()?,
            jobs: BTreeMap::new(),
            refused: Some(cause.to_owned()),
        });
    }
    let mut scope = scope(&loaded)?;
    let all = scope.tests.clone();
    scope.narrow(&loaded, in_ci);
    let records = work::absolute(&options.records)?;
    let narrowed = (&mut scope, all);
    let ((plans, _), tree, reuse) =
        opened(options, (in_ci, true), &loaded, narrowed, &records, &hasher)?;
    let (test, [coverage, rules]) = match &reuse.named {
        None => (
            Ok(test_identity(&loaded, &scope.tests)),
            ["coverage", jobs::TEST_RULES]
                .map(|kind| Err(format!("no test starts, so verify makes no {kind} key"))),
        ),
        Some(named) => {
            let named = named
                .as_ref()
                .and_then(|named| named.fault().map_or(Ok(named), Err));
            match named {
                Ok(named) => (
                    Ok(named.key.clone()),
                    keys_of_reports(
                        &loaded,
                        named,
                        (&plans, &all_folders(&loaded, &scope)),
                        reports,
                    )?,
                ),
                Err(cause) => (
                    Err(cause.0.clone()),
                    [(), ()].map(|()| Err(cause.0.clone())),
                ),
            }
        }
    };
    let screens = Look::new(&loaded, &tree, None).due()?;
    Ok(Keys {
        jobs: [
            (jobs::TEST, test),
            (jobs::COVERED, coverage),
            (jobs::TEST_RULES, rules),
        ]
        .into_iter()
        .chain(screens.map(|due| (jobs::SCREENS, Ok(due.key().to_owned()))))
        .map(|(job, key)| (job.to_owned(), key))
        .chain(others)
        .collect(),
        tree,
        refused: None,
    })
}

/// The keys of the jobs of other languages that this change asks of `verify`, as their records hold them.
fn other_keys(
    options: &Options,
    loaded: &work::Loaded,
    hasher: &TreeHasher,
) -> Result<BTreeMap<String, Result<String, String>>, CheckError> {
    let dart = &loaded.dart;
    let added = dart.source(&loaded.root, &loaded.base, &loaded.changes)?;
    let wanted = [
        (jobs::DART_TEST, dart.has_tests()),
        (jobs::DART_COVERED, dart.has_source(&added)),
    ];
    let mut wanted: Vec<&str> = wanted.iter().filter(|one| one.1).map(|one| one.0).collect();
    wanted.extend(languages::wanted_tests(loaded));
    if wanted.is_empty() {
        return Ok(BTreeMap::new());
    }
    let tree = hasher.hash()?;
    let disk = own_disk(options, loaded)?;
    let key = |name: &str| {
        let disk = disk.as_ref().map_err(|cause| cause.0.clone())?;
        if jobs::is_dart(name) {
            return dart_key(loaded, &tree, name, disk).map_err(|error| error.0);
        }
        Ok(diff_key(loaded, &tree, name, disk))
    };
    let named = wanted.into_iter().map(|name| (name.to_owned(), key(name)));
    Ok(named.collect())
}

fn own_disk(
    options: &Options,
    loaded: &work::Loaded,
) -> Result<Result<key::Disk, Unnamed>, CheckError> {
    let left_out = left_out(options, &work::absolute(&options.records)?);
    let has_package = loaded.has_package;
    Ok(key::Disk::read(&loaded.root, has_package, None, &left_out))
}

fn diff_key(loaded: &work::Loaded, tree: &str, job: &str, disk: &key::Disk) -> String {
    let diff = (loaded.diff_identity.as_str(), loaded.passed.as_slice());
    crate::check::diff_key(job, &loaded.root, tree, &loaded.base, diff, disk)
}

fn dart_key(
    loaded: &work::Loaded,
    tree: &str,
    job: &str,
    disk: &key::Disk,
) -> Result<String, CheckError> {
    let key = diff_key(loaded, tree, job, disk);
    crate::check::dart_key(&key, &loaded.root, &loaded.dart, None)
}

/// The keys that hold the digests of the coverage reports: of the changed lines and of the test rules.
fn keys_of_reports(
    loaded: &work::Loaded,
    test: &Named,
    (plans, folders): (&[Plan], &[String]),
    reports: &Reports,
) -> Result<[Result<String, String>; 2], CheckError> {
    let folder = work::TempFolder::create("hard-eng-reports")?;
    let mut parts = Vec::new();
    for (number, plan) in plans.iter().enumerate() {
        let path = folder.path().join(number.to_string());
        if let Some(bytes) = reports.get(&number) {
            fs::write(&path, bytes).map_err(io)?;
        }
        parts.push((plan.folder.clone(), path));
    }
    for (number, bytes) in reports.range(plans.len()..) {
        // The numbers of `later_starts`.
        let place = (number - plans.len()).checked_rem(folders.len());
        if let Some(name) = place.and_then(|place| folders.get(place)) {
            let path = folder.path().join(number.to_string());
            fs::write(&path, bytes).map_err(io)?;
            parts.push((name.clone(), path));
        }
    }
    Ok([
        key::coverage(loaded, test, &parts).map_err(|cause| cause.0),
        Ok(test_rules::key(loaded, &test.key, &parts)?),
    ])
}

struct Reuse {
    disk: Result<(key::Disk, Result<(), Unnamed>), Unnamed>,
    store: Option<Store>,
    ci: bool,
    named: Option<Result<Named, Unnamed>>,
    hit: bool,
    damaged: Option<String>,
    refused: Cell<bool>,
    written: Option<String>,
    /// What each test ran when it passed last, for a run on a computer.
    records: Option<RanRecords>,
}

enum Saved {
    Stored,
    Refused(String),
}

impl Reuse {
    fn open(
        options: &Options,
        ci: bool,
        naming: &Naming<'_>,
        hasher: &TreeHasher,
    ) -> Result<(String, Reuse), CheckError> {
        let store = work::open_store(options.tools.store.as_deref(), ci)?;
        naming
            .loaded
            .dart
            .outside(&naming.loaded.root, store.as_ref());
        let (tree, disk, named) = std::thread::scope(|scope| {
            let git = scope.spawn(|| hasher.hash());
            let tree = || {
                git.join()
                    .map_err(|_| CheckError("Git snapshot failed".into()))?
                    .map_err(CheckError::from)
            };
            if naming.plans.is_empty() {
                let disk =
                    key::Disk::read(&naming.loaded.root, true, store.as_ref(), &naming.left_out);
                return Ok::<_, CheckError>((tree()?, disk, None));
            }
            let snapshot = naming.snapshot(store.as_ref());
            let tree = tree()?;
            let (disk, named) = match snapshot {
                Ok(snapshot) => {
                    let (named, disk) = snapshot.finish_with_disk(&tree);
                    (Ok(disk), Ok(named))
                }
                Err(error) => (Err(error.clone()), Err(error)),
            };
            Ok((tree, disk, Some(named)))
        })?;
        let loaded = naming.loaded;
        let disk = disk.map(|disk| {
            let judged = key::judge(&loaded.root, &loaded.pick, &disk);
            (disk, judged)
        });
        Ok((
            tree,
            Reuse {
                disk,
                store,
                ci,
                named,
                hit: false,
                damaged: None,
                refused: Cell::new(false),
                written: None,
                records: None,
            },
        ))
    }

    /// The inputs of the tests could not all be read.
    fn is_unsure(&self) -> bool {
        match &self.named {
            Some(Ok(named)) => named.fault().is_some(),
            Some(Err(_)) => true,
            None => false,
        }
    }

    fn key(&self) -> Option<&str> {
        match &self.named {
            Some(Ok(named)) if named.fault().is_none() => Some(&named.key),
            _ => None,
        }
    }

    fn coverage(
        &self,
        loaded: &work::Loaded,
        bun: &work::Tool,
        dir: &Path,
        source: &Source,
        key: Option<&str>,
    ) -> Result<Coverage, CheckError> {
        if self.hit
            && let (Some(store), Some(key)) = (&self.store, key)
            && let Lookup::Coverage(bytes) = store.lookup(key)
        {
            let evidence = dir.join(crate::store::COVERAGE);
            fs::write(&evidence, bytes).map_err(io)?;
            let outcome = covered::read_evidence(&evidence);
            if matches!(outcome, Outcome::Pass) {
                return Ok((
                    Job {
                        name: jobs::COVERED,
                        outcome,
                        skipped: false,
                        evidence,
                        inputs: key.to_owned(),
                    },
                    true,
                    BTreeSet::new(),
                    None,
                ));
            }
        }
        let (mut job, required, changed) = covered::job(loaded, bun, dir, source)?;
        if let Some(key) = key {
            job.inputs = key.to_owned();
        }
        Ok((job, false, required, Some(changed)))
    }

    fn is_refused(&self) -> bool {
        match &self.disk {
            Ok((_, judged)) => judged.is_err(),
            Err(_) => true,
        }
    }

    fn rule_inputs<'a>(
        &'a self,
        loaded: &'a work::Loaded,
        dir: &'a Path,
        scope: &'a Scope,
        ran: &'a Ran,
        changed: Option<&'a [covered::Changed]>,
        bun: &'a work::Tool,
    ) -> test_rules::Inputs<'a> {
        test_rules::Inputs {
            loaded,
            dir,
            tests: &scope.tests,
            is_part: scope.is_part,
            starts: &ran.starts,
            test_key: self.key(),
            store: self.store.as_ref(),
            is_stored: self.hit,
            changed,
            bun,
        }
    }

    fn obtain(
        &mut self,
        naming: &Naming<'_>,
        dir: &Path,
        scope: &mut Scope,
        beside: &dyn Fn() -> Result<(), CheckError>,
    ) -> Result<(Ran, Job), CheckError> {
        let loaded = naming.loaded;
        let plans = naming.plans;
        if let (Some(store), Some(key)) = (&self.store, self.key()) {
            let key = key.to_owned();
            match store.lookup(&key) {
                Lookup::Hit(outputs) if outputs.len() == plans.len() => {
                    self.hit = true;
                    beside()?;
                    let ran = restore(plans, outputs, dir, &key)?;
                    let tested = test_job(loaded, dir, scope, Some(&ran), self.key())?;
                    return Ok((ran, tested));
                }
                Lookup::Damaged(why) => self.damaged = Some(why),
                _ => {}
            }
        }
        self.records = self.records(naming)?;
        let records = self.records.as_ref();
        if let Some(ran) = restore_settled(plans, dir, records)? {
            beside()?;
            let tested = test_job(loaded, dir, scope, Some(&ran), self.key())?;
            return Ok((ran, tested));
        }
        let is_blamed = Cell::new(false);
        let answer = booking::run_tests(&loaded.root, jobs::TEST, naming.owners, |lease| {
            // After the booking of the tests, so that they get their workers first.
            beside()?;
            let start = || -> Result<(Ran, Job), CheckError> {
                let records = records.filter(|_| !is_blamed.get());
                let ran = run_tests(naming.options, loaded, dir, (plans, records), lease)?;
                let tested = test_job(loaded, dir, scope, Some(&ran), self.key())?;
                Ok((ran, tested))
            };
            let (mut ran, mut tested) = start()?;
            let bun = &naming.options.tools.bun;
            if db_calls::counting(loaded)?.is_to_blame(loaded, bun, &tested.outcome)? {
                (ran, tested) = start()?;
            }
            let is_red = matches!(tested.outcome, Outcome::Findings { .. });
            if is_red && records.is_some_and(|one| one.is_to_blame(&ran.starts)) {
                is_blamed.set(true);
                (ran, tested) = start()?;
            }
            let mut round = 0;
            while tested.outcome == Outcome::Pass
                && !scope.left.is_empty()
                && !crate::js_reach::only_documents(loaded)
            {
                let mut packages = scope.tests.clone();
                packages.extend(scope.left.iter().cloned());
                let short = test_rules::short_of_floor(loaded, &packages, &ran.starts)?;
                if short.is_empty() {
                    break;
                }
                let next = crate::floor_rounds::next(round, &scope.left, &short, |left| {
                    crate::js_reach::loads(loaded, left)
                });
                let more = later_starts(loaded, scope, &next, plans.len(), round);
                scope.take(next);
                let kept = ran.starts.len();
                let mut again = || -> Result<Job, CheckError> {
                    ran.starts.truncate(kept);
                    for (number, plan) in &more {
                        let (mut start, text) =
                            start_bun(lease, naming.options, loaded, (plan, None), dir, *number)?;
                        start.is_later = true;
                        ran.starts.push(start);
                        append(&dir.join(OUTPUT), &text)?;
                    }
                    test_job(loaded, dir, scope, Some(&ran), self.key())
                };
                tested = again()?;
                if db_calls::counting(loaded)?.is_to_blame(loaded, bun, &tested.outcome)? {
                    tested = again()?;
                }
                round += 1;
            }
            let settled = |plan: &Plan| records.is_some_and(|one| one.has_one_of(&plan.expected));
            if tested.outcome != Outcome::Pass
                || scope.is_part && scope.tests.len() < MANY
                || plans.iter().any(settled)
            {
                lease.partial();
            }
            Ok((ran, tested))
        });
        if is_blamed.get() {
            self.records = None;
        }
        answer
    }

    /// On GitHub all tests of the choice run, so that a wrong record of a computer comes to light there.
    fn records(&self, naming: &Naming<'_>) -> Result<Option<RanRecords>, CheckError> {
        let loaded = naming.loaded;
        let (Some(store), Some(Ok(named)), Ok((disk, Ok(())))) =
            (&self.store, &self.named, &self.disk)
        else {
            return Ok(None);
        };
        // A test whose result is kept makes none of the calls that a run counts.
        if naming.in_ci || named.fault().is_some() || db_calls::counting(loaded)?.has_scripts() {
            return Ok(None);
        }
        RanRecords::open(store, loaded, named, disk)
    }

    fn moved(&self, naming: &Naming<'_>, tree: &str) -> Result<Moved, CheckError> {
        let (Some(Ok(before)), Ok((disk, _))) = (&self.named, &self.disk) else {
            return Ok(Moved::Nothing);
        };
        let after = match naming.snapshot(self.store.as_ref()) {
            Ok(after) => after.finish_with_disk(tree),
            Err(cause) => return Ok(Moved::Refused(cause)),
        };
        if after.0.key == before.key {
            return Ok(Moved::Nothing);
        }
        let top = git::repository(&naming.loaded.root)?;
        let is_output = !self.hit && after.0.differs_on_disk_only(before);
        Ok(written::judge(&top, disk, &after.1, is_output))
    }

    fn finish(
        &mut self,
        loaded: &work::Loaded,
        ran: Option<&Ran>,
        outcome: &Outcome,
        (coverage, rules): (Option<&Job>, Option<&Job>),
        required: &BTreeSet<String>,
        refusal: Option<&Unnamed>,
    ) -> Option<String> {
        let named = self.named.as_ref()?;
        if self.ci {
            return Some("result store: off in CI".to_owned());
        }
        let Some(store) = &self.store else {
            return Some("result store: off".to_owned());
        };
        if let Some(cause) = refusal {
            return Some(cause.store_note());
        }
        let named = match named {
            Ok(named) => named,
            Err(cause) => return Some(cause.store_note()),
        };
        if let Some(fault) = named.fault() {
            return Some(fault.store_note());
        }
        let finish = |mut message: String| {
            if let Some(job) = rules
                && let Err(error) = fs::read(&job.evidence)
                    .map_err(io)
                    .and_then(|bytes| store.save_report(&job.inputs, &bytes))
            {
                self.refused.set(true);
                message = format!("{message}; test rules not stored ({error})");
            }
            if let Some(job) = coverage
                && let Err(error) = fs::read(&job.evidence)
                    .map_err(io)
                    .and_then(|bytes| store.save_coverage(&job.inputs, &bytes))
            {
                self.refused.set(true);
                return Some(format!("{message}; coverage not stored ({error})"));
            }
            Some(message)
        };
        if self.hit {
            return finish(format!("result store: hit, key {}", named.key));
        }
        let miss = self.damaged.as_ref().map_or_else(
            || "miss".to_owned(),
            |why| format!("miss, entry damaged: {why}"),
        );
        let refused = |why: &str| Some(format!("result store: {miss}, not stored ({why})"));
        if let Some(what) = &self.written {
            return refused(what);
        }
        let (Some(ran), Outcome::Pass) = (ran, outcome) else {
            return refused("the test job failed");
        };
        match save(store, &named.key, ran, loaded, required) {
            Ok(Saved::Stored) => finish(format!("result store: {miss}, stored, key {}", named.key)),
            Ok(Saved::Refused(why)) => {
                self.refused.set(true);
                refused(&why)
            }
            Err(error) => {
                self.refused.set(true);
                refused(&error.0)
            }
        }
    }
}

fn named_sources(
    loaded: &work::Loaded,
    ran: &Ran,
    outputs: &[Output],
    required: &BTreeSet<String>,
) -> Result<(), String> {
    let top = git::repository(&loaded.root).map_err(|e| e.to_string())?;
    let parts = ran
        .starts
        .iter()
        .zip(outputs)
        .filter_map(|(start, output)| Some((start.folder.as_str(), output.lcov.as_deref()?)));
    let files = report::lcov_files(&loaded.root, parts, required).map_err(|e| match e {
        report::LcovError::Invalid(why) => format!("R4: cannot verify lcov.info: {why}"),
        report::LcovError::Missing { files, .. } => {
            format!("R4: missing coverage sources: {files:?}")
        }
    })?;
    for source in files {
        let outside = || format!("R4: source {:?} is outside the test key", source.file);
        key::input(&top, &loaded.root.join(&source.file)).ok_or_else(outside)?;
    }
    Ok(())
}

fn save(
    store: &Store,
    key: &str,
    ran: &Ran,
    loaded: &work::Loaded,
    required: &BTreeSet<String>,
) -> Result<Saved, CheckError> {
    let needle = loaded.root.as_os_str().as_encoded_bytes();
    let mut outputs = Vec::new();
    for start in &ran.starts {
        let Some(code) = start.code.filter(|code| *code == 0) else {
            return Ok(Saved::Refused("a start did not exit with 0".to_owned()));
        };
        let junit = fs::read(&start.junit).map_err(io)?;
        let lcov = match fs::read(&start.lcov) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(io(error)),
        };
        let holds = |bytes: &[u8]| bytes.windows(needle.len()).any(|part| part == needle);
        if holds(&junit) || lcov.as_deref().is_some_and(holds) {
            return Ok(Saved::Refused(
                "an output holds the checkout path".to_owned(),
            ));
        }
        outputs.push(Output { code, junit, lcov });
    }
    if let Err(why) = named_sources(loaded, ran, &outputs, required) {
        return Ok(Saved::Refused(why));
    }
    store.save(key, &outputs)?;
    Ok(Saved::Stored)
}

fn output_paths(dir: &Path, number: usize) -> (PathBuf, PathBuf) {
    if number == 0 {
        (dir.join(JUNIT), dir.join(COVERAGE))
    } else {
        (
            dir.join(format!("js-test.{number}.junit.xml")),
            dir.join(format!("js-test.{number}.coverage")),
        )
    }
}

fn report_path(dir: &Path, number: usize) -> PathBuf {
    output_paths(dir, number).1.join(LCOV)
}

/// The tree and the start of the coverage report that this archive entry holds.
pub fn report_of(entry: &str) -> Option<(&str, usize)> {
    let (tree, rest) = entry.split_once('/')?;
    let number = match rest.split('.').nth(1)? {
        "coverage/lcov" => 0,
        number => usize::try_from(decimal(number)?).ok()?,
    };
    let holds = crate::forms::is_object_id(tree)
        && report_path(Path::new(tree), number).as_os_str() == entry;
    holds.then_some((tree, number))
}

fn restore(plans: &[Plan], outputs: Vec<Output>, dir: &Path, key: &str) -> Result<Ran, CheckError> {
    let mut starts = Vec::new();
    for (number, (plan, output)) in plans.iter().zip(outputs).enumerate() {
        let (junit, coverage) = output_paths(dir, number);
        remove_stale(fs::remove_file(&junit))?;
        remove_stale(fs::remove_dir_all(&coverage))?;
        fs::write(&junit, &output.junit).map_err(io)?;
        let lcov = coverage.join(LCOV);
        if let Some(bytes) = &output.lcov {
            crate::private::closed_folder(&coverage).map_err(io)?;
            fs::write(&lcov, bytes).map_err(io)?;
        }
        starts.push(Start {
            folder: plan.folder.clone(),
            code: Some(output.code),
            junit,
            lcov,
            expected: plan.expected.clone(),
            is_later: false,
        });
    }
    fs::write(
        dir.join(OUTPUT),
        format!("restored from the result store, key {key}\n"),
    )
    .map_err(io)?;
    Ok(Ran { starts })
}

fn append(path: &Path, text: &[u8]) -> Result<(), CheckError> {
    let mut file = fs::File::options().append(true).open(path).map_err(io)?;
    file.write_all(text).map_err(io)
}

fn remove_stale(result: std::io::Result<()>) -> Result<(), CheckError> {
    match result {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(io(error)),
        _ => Ok(()),
    }
}

fn flag(name: &str, path: &Path) -> String {
    format!("{name}{}", crate::git::shown(path))
}

fn start_bun(
    lease: &Booking<'_>,
    options: &Options,
    loaded: &work::Loaded,
    (plan, records): (&Plan, Option<&RanRecords>),
    dir: &Path,
    number: usize,
) -> Result<(Start, Vec<u8>), CheckError> {
    let (junit, coverage) = output_paths(dir, number);
    let folder = plan.folder.as_str();
    let cwd = if folder.is_empty() {
        loaded.root.clone()
    } else {
        loaded.root.join(folder)
    };
    let own = dir.join(format!("js-test.{number}.bunfig.json"));
    let settings = work::test_settings_file(loaded, folder, own)?;
    let bun = options.tools.bun.fresh_path()?;
    let counting = db_calls::counting(loaded)?;
    let start = |workers| {
        remove_stale(fs::remove_file(&junit))?;
        remove_stale(fs::remove_dir_all(&coverage))?;
        let mut command = work::tool_command(&bun, &cwd);
        command
            .envs(work::TEST_ENV)
            .args(BUN_FLAGS)
            .args(settings.iter().map(|file| flag("--config=", file)));
        counting.join(loaded, &options.tools.bun, &mut command)?;
        if let Some(records) = records {
            records.join(&mut command)?;
        }
        command
            .arg(format!("--parallel={workers}"))
            .arg(flag("--reporter-outfile=", &junit))
            .arg(flag("--coverage-dir=", &coverage))
            .args(&plan.left_to_playwright)
            .args(work::path_args(&plan.paths));
        Ok(command)
    };
    let output = lease.output_of_tests(start)?.map_err(work::bun_error)?;
    counting.leave(&coverage.join(LCOV))?;
    let mut log = format!("start in {}\n", graph::shown(folder)).into_bytes();
    log.extend(output.stdout);
    log.extend_from_slice(&output.stderr);
    Ok((
        Start {
            folder: folder.to_owned(),
            code: output.status.code(),
            junit,
            lcov: coverage.join(LCOV),
            expected: plan.expected.clone(),
            is_later: false,
        },
        log,
    ))
}

pub(crate) fn test_settings(loaded: &work::Loaded, scope: &Scope) -> Result<(), Unnamed> {
    if scope.tests.is_empty() {
        return Ok(());
    }
    let (plans, owners) = plan_starts(loaded, scope);
    key::test_settings(
        loaded,
        &owners,
        plans.iter().map(|plan| plan.folder.as_str()),
    )
}

/// Bun matches these patterns with the path from the folder of the start.
fn ignored(played: &BTreeSet<String>, folder: &str) -> Vec<String> {
    let inside = |file: &String| match folder {
        graph::ONE_PACKAGE => Some(file.clone()),
        _ => Some(file.strip_prefix(folder)?.strip_prefix('/')?.to_owned()),
    };
    let escaped = |path: String| {
        path.chars().fold(String::new(), |mut all, one| {
            if matches!(
                one,
                '*' | '?' | '[' | ']' | '{' | '}' | '(' | ')' | '!' | '\\'
            ) {
                all.push('\\');
            }
            all.push(one);
            all
        })
    };
    let flag = |path| format!("--path-ignore-patterns={}", escaped(path));
    played.iter().filter_map(inside).map(flag).collect()
}

fn plan_starts(loaded: &work::Loaded, scope: &Scope) -> (Vec<Plan>, BTreeSet<String>) {
    let mut owned: BTreeMap<&String, BTreeSet<String>> = BTreeMap::new();
    for file in &scope.tests {
        if let Some(owner) = graph::owner(loaded.head_packages.iter(), file) {
            owned.entry(owner).or_default().insert(file.clone());
        }
    }
    let mut shared: (Vec<String>, BTreeSet<String>) = (Vec::new(), BTreeSet::new());
    let mut plans: Vec<Plan> = Vec::new();
    let mut owners = BTreeSet::new();
    let left = scope.played.union(&scope.of_deno).cloned().collect();
    for (package, files) in owned {
        owners.insert(package.clone());
        let own_file = format!("{package}/{BUNFIG}");
        let named = |inside: &str| -> Vec<String> {
            let named = files.iter().filter_map(|file| file.strip_prefix(inside));
            named
                .map(|file| format!("./{}", file.trim_start_matches('/')))
                .collect()
        };
        if loaded.bunfigs.contains(&own_file) {
            plans.push(Plan {
                folder: package.clone(),
                paths: if scope.is_part {
                    named(package)
                } else {
                    vec!["./".to_owned()]
                },
                left_to_playwright: ignored(&left, package),
                expected: files,
            });
        } else {
            shared.0.extend(match package.as_str() {
                _ if scope.is_part => named(""),
                graph::ONE_PACKAGE => vec!["./".to_owned()],
                _ => vec![format!("./{package}/")],
            });
            shared.1.extend(files);
        }
    }
    if !shared.0.is_empty() {
        plans.insert(
            0,
            Plan {
                folder: String::new(),
                paths: shared.0,
                left_to_playwright: ignored(&left, graph::ONE_PACKAGE),
                expected: shared.1,
            },
        );
    }
    (plans, owners)
}

/// The starts for tests that a run of a part takes later, each with its number, by which `later_folder` knows its folder.
fn later_starts(
    loaded: &work::Loaded,
    scope: &Scope,
    tests: &BTreeSet<String>,
    first: usize,
    round: usize,
) -> Vec<(usize, Plan)> {
    let folders = all_folders(loaded, scope);
    let mut later = scope.with(tests.clone());
    later.is_part = true;
    let plans = plan_starts(loaded, &later).0.into_iter();
    plans
        .filter_map(|plan| {
            let place = folders.iter().position(|folder| *folder == plan.folder)?;
            Some((first + round * folders.len() + place, plan))
        })
        .collect()
}

/// The folder of each start when all tests run.
fn all_folders(loaded: &work::Loaded, scope: &Scope) -> Vec<String> {
    let tests = scope.tests.union(&scope.left).cloned().collect();
    let plans = plan_starts(loaded, &scope.with(tests)).0;
    plans.into_iter().map(|plan| plan.folder).collect()
}

/// The reports of starts whose tests ran none of the code that an edit changed, or `None` when a test must run.
fn restore_settled(
    plans: &[Plan],
    dir: &Path,
    records: Option<&RanRecords>,
) -> Result<Option<Ran>, CheckError> {
    let Some(records) = records else {
        return Ok(None);
    };
    let is_settled = |plan: &Plan| records.settled(&plan.expected) == plan.expected;
    if !plans.iter().all(is_settled) {
        return Ok(None);
    }
    let mut starts = Vec::new();
    for (number, plan) in plans.iter().enumerate() {
        starts.push(settled_start(plan, records, dir, number)?);
    }
    fs::write(dir.join(OUTPUT), SETTLED).map_err(io)?;
    Ok(Some(Ran { starts }))
}

const SETTLED: &str =
    "no test ran, because no edit since their last run changed code that they ran\n";

fn settled_start(
    plan: &Plan,
    records: &RanRecords,
    dir: &Path,
    number: usize,
) -> Result<Start, CheckError> {
    let (junit, coverage) = output_paths(dir, number);
    remove_stale(fs::remove_file(&junit))?;
    remove_stale(fs::remove_dir_all(&coverage))?;
    let start = Start {
        folder: plan.folder.clone(),
        code: Some(0),
        junit,
        lcov: coverage.join(LCOV),
        expected: plan.expected.clone(),
        is_later: false,
    };
    records.complete(&start, &plan.expected)?;
    Ok(start)
}

fn run_tests(
    options: &Options,
    loaded: &work::Loaded,
    dir: &Path,
    (plans, records): (&[Plan], Option<&RanRecords>),
    lease: &Booking<'_>,
) -> Result<Ran, CheckError> {
    let mut starts = Vec::new();
    let mut log = Vec::new();
    for (number, plan) in plans.iter().enumerate() {
        let settled = records.map(|one| one.settled(&plan.expected));
        let settled = settled.unwrap_or_default();
        if let Some(records) = records.filter(|_| settled == plan.expected) {
            starts.push(settled_start(plan, records, dir, number)?);
            log.extend(SETTLED.as_bytes());
            continue;
        }
        let left = plan.without(&settled);
        let left = left.as_ref().unwrap_or(plan);
        let (mut start, text) = start_bun(lease, options, loaded, (left, records), dir, number)?;
        if let Some(records) = records {
            start.expected.clone_from(&plan.expected);
            records.complete(&start, &settled)?;
            work::stat(&format!(
                "js-test: {} of {} test files run again",
                left.expected.len(),
                plan.expected.len()
            ));
        }
        starts.push(start);
        log.extend(text);
    }
    fs::write(dir.join(OUTPUT), log).map_err(io)?;
    Ok(Ran { starts })
}

fn test_identity(loaded: &work::Loaded, tests: &BTreeSet<String>) -> String {
    let changed = loaded.changes.iter().filter(|change| !change.deleted);
    let files: BTreeSet<&String> = tests
        .iter()
        .chain(changed.map(|change| &change.path))
        .collect();
    let files: Vec<String> = files.into_iter().cloned().collect();
    identity(&loaded.root, jobs::TEST, &[], &files)
}

fn test_job(
    loaded: &work::Loaded,
    dir: &Path,
    scope: &Scope,
    ran: Option<&Ran>,
    key: Option<&str>,
) -> Result<Job, CheckError> {
    let inputs = key.map_or_else(|| test_identity(loaded, &scope.tests), str::to_owned);
    let Some(ran) = ran else {
        let evidence = dir.join("js-test.txt");
        if !scope.is_short() {
            // `check` planned this job without the format tool, so a merge waits for its record.
            let is_out_of_reach = scope.is_part && !crate::js_reach::only_documents(loaded);
            let said = if scope.is_format_only {
                "tests in no package, and their folders only got the format\n"
            } else if is_out_of_reach {
                "no test file can reach the change\n"
            } else {
                "no test file in a picked package\n"
            };
            fs::write(&evidence, said).map_err(io)?;
            return Ok(Job {
                name: jobs::TEST,
                outcome: Outcome::Pass,
                skipped: !scope.is_format_only && !is_out_of_reach,
                evidence,
                inputs,
            });
        }
        let missing = scope.missing();
        let text: String = missing
            .iter()
            .map(|one| format!("{} {}\n", one.file, one.rule.as_deref().unwrap_or_default()))
            .collect();
        fs::write(&evidence, text).map_err(io)?;
        return Ok(Job {
            name: jobs::TEST,
            outcome: Outcome::of(missing),
            skipped: false,
            evidence,
            inputs,
        });
    };
    let outcome = crate::dart_jobs::merged(ran.starts.iter().map(|start| {
        let format = report::Format::Junit {
            folder: start.folder.clone(),
            needed: start.expected.clone(),
        };
        match report::read(&format, start.code, &start.junit) {
            Outcome::Invalid(why) => {
                Outcome::Invalid(format!("{why} (start in {})", graph::shown(&start.folder)))
            }
            other => other,
        }
    }));
    let evidence = evidence_of(dir, ran)?;
    Ok(Job {
        name: jobs::TEST,
        outcome: crate::dart_jobs::merged([outcome, Outcome::of(scope.missing())].into_iter()),
        skipped: false,
        evidence,
        inputs,
    })
}

fn evidence_of(dir: &Path, ran: &Ran) -> Result<PathBuf, CheckError> {
    if let [only] = ran.starts.as_slice() {
        return Ok(only.junit.clone());
    }
    let path = dir.join("js-test.evidence.txt");
    let mut text: Vec<u8> = Vec::new();
    for start in &ran.starts {
        text.extend(format!("start in {}\n", graph::shown(&start.folder)).into_bytes());
        text.extend(fs::read(&start.junit).unwrap_or_default());
        text.push(b'\n');
    }
    fs::write(&path, text).map_err(io)?;
    Ok(path)
}
