//! Lets the tests of `verify` themselves write down their calls, so that no second run is needed.

use super::count::{self, PLACE, Package, RED, Run, TREE, Written};
use super::doors::Files;
use super::judge::Found;
use super::{Base, Said};
use crate::dart_test::{self, Lines, Ran, Runner, Start};
use crate::report::Outcome;
use crate::verify;
use crate::work::{CheckError, Loaded, TempFolder, Tool, io};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Bun ends each start with a line such as ` 2 fail`.
fn failed(said: &str) -> usize {
    let counts = said
        .lines()
        .filter_map(|line| line.trim().strip_suffix(" fail"));
    counts.filter_map(|count| count.parse::<usize>().ok()).sum()
}

/// Starts the tests in the project, or in the copy at this place.
type Go<'a> = &'a dyn Fn(&Start<'_>, Option<&Path>) -> Result<Ran, CheckError>;

/// How far the tests of `verify` counted for a package.
#[derive(Default)]
enum Ride {
    /// They did not run, as when their result was stored.
    #[default]
    None,
    /// The folder with the calls, and the file that Bun loads first or the library of Dart.
    On(TempFolder, PathBuf),
    Lost(String),
}

/// A package with a changed function that asks its database, or leads to one.
pub(super) struct Ready {
    pub(super) package: Package,
    pub(super) base: Base,
    pub(super) files: Files,
    pub(super) written: Written,
    ride: Mutex<Ride>,
}

/// All packages to count, and what is said about the others.
#[derive(Default)]
pub(crate) struct Counting {
    pub(super) ready: Vec<Ready>,
    pub(super) said: Said,
}

impl Ready {
    pub(super) fn new(package: Package, base: Base, files: Files, written: Written) -> Ready {
        Ready {
            package,
            base,
            files,
            written,
            ride: Mutex::default(),
        }
    }

    fn ride(&self) -> MutexGuard<'_, Ride> {
        self.ride.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lose(&self, why: &str) {
        *self.ride() = Ride::Lost(why.to_owned());
    }

    /// The calls that the tests of `verify` wrote down. `None`: they did not run.
    pub(super) fn counted(&self) -> Result<Option<Result<Found, String>>, CheckError> {
        match &*self.ride() {
            Ride::None => Ok(None),
            Ride::Lost(why) => Ok(Some(Err(why.clone()))),
            Ride::On(place, _) => self.written.counted(place.path()).map(Some),
        }
    }
}

fn run<'a>(
    loaded: &'a Loaded,
    bun: &'a Tool,
    ready: &'a Ready,
    tests: &'a BTreeSet<String>,
) -> Run<'a> {
    Run {
        loaded,
        bun,
        package: &ready.package,
        tests,
    }
}

impl Counting {
    fn scripts(&self) -> Option<&Ready> {
        self.ready.iter().find(|one| !one.package.is_dart)
    }

    /// Bun loads the counter before the tests of `verify`, when a change needs it.
    pub(crate) fn join(
        &self,
        loaded: &Loaded,
        bun: &Tool,
        command: &mut Command,
    ) -> Result<(), CheckError> {
        let Some(ready) = self.scripts() else {
            return Ok(());
        };
        let mut ride = ready.ride();
        if matches!(*ride, Ride::None) {
            let place = count::place()?;
            let tests = BTreeSet::new();
            let counter =
                run(loaded, bun, ready, &tests).preload(place.path(), &ready.written, None)?;
            *ride = Ride::On(place, counter);
        }
        if let Ride::On(_, counter) = &*ride {
            count::count_with(command, counter, &loaded.root)?;
        }
        Ok(())
    }

    /// The counter is no code of the project, so its lines leave the coverage.
    pub(crate) fn leave(&self, lcov: &Path) -> Result<(), CheckError> {
        let is_counted = self
            .scripts()
            .is_some_and(|one| matches!(*one.ride(), Ride::On(..)));
        if is_counted && lcov.exists() {
            let bytes = without(fs::read(lcov).map_err(io)?, count::COUNTER);
            fs::write(lcov, bytes).map_err(io)?;
        }
        Ok(())
    }

    /// The tests failed while they counted. True: that can come from the counting, so they must run again without it.
    pub(crate) fn is_to_blame(
        &self,
        loaded: &Loaded,
        bun: &Tool,
        outcome: &Outcome,
    ) -> Result<bool, CheckError> {
        let Some(ready) = self
            .scripts()
            .filter(|one| matches!(*one.ride(), Ride::On(..)))
        else {
            return Ok(false);
        };
        if *outcome == Outcome::Pass {
            return Ok(false);
        }
        ready.lose(RED);
        let Outcome::Findings { count, locations } = outcome else {
            return Ok(true);
        };
        let files = locations.iter().map(|one| &one.file);
        let files: BTreeSet<String> = files
            .filter(|file| verify::is_test_file(file))
            .cloned()
            .collect();
        if files.is_empty() {
            return Ok(true);
        }
        let place = count::place()?;
        let alone = run(loaded, bun, ready, &files);
        let red = alone.scripts(place.path(), &files, None)?;
        Ok(red.err().map_or(0, |red| failed(&red.said)) != *count)
    }

    /// Runs the tests of a Dart package in a copy that counts, when a change needs it.
    pub(crate) fn run_dart(
        &self,
        (loaded, bun): (&Loaded, &Tool),
        folder: &str,
        start: &Start<'_>,
        go: Go<'_>,
    ) -> Result<Ran, CheckError> {
        let ready = self.ready.iter().find(|one| one.package.folder == folder);
        let is_dart =
            matches!(start.runner, Runner::Dart(_)) && crate::dart_format::resolved(start.package);
        let Some(ready) = ready.filter(|one| one.package.is_dart && is_dart) else {
            return go(start, None);
        };
        let place = {
            let mut ride = ready.ride();
            if matches!(*ride, Ride::None) {
                let place = count::place()?;
                let tests = BTreeSet::new();
                let made = run(loaded, bun, ready, &tests);
                *ride = match made.copy(place.path(), &ready.written, None)? {
                    Ok(library) => Ride::On(place, library.into()),
                    Err(why) => Ride::Lost(why),
                };
            }
            match &*ride {
                Ride::On(place, _) => place.path().to_path_buf(),
                _ => return go(start, None),
            }
        };
        let copy = place.join(TREE);
        let before = count::written_files(&copy)?;
        let package = copy.join(folder);
        let counting = Start {
            package: &package,
            ..*start
        };
        let mut ran = go(&counting, Some(&place))?;
        let after = count::written_files(&copy)?;
        let mut files = after.keys().chain(before.keys());
        if let Some(file) = files.find(|file| before.get(*file) != after.get(*file)) {
            let file = crate::git::shown(file.strip_prefix(&copy).unwrap_or(file));
            ready.lose(&format!("the tests write into the project: {file}"));
            return go(start, None);
        }
        ran = in_project(ran, &copy, loaded, start.out)?;
        if ran.code == Some(0) {
            return Ok(ran);
        }
        ready.lose(RED);
        let needed = BTreeSet::new();
        let failed = |ran: &Ran| {
            let report = (ran.report.as_slice(), Lines::Events);
            let report = dart_test::read(&loaded.root, folder, report, ran.code, &needed);
            let cases = report.tally.failed.into_iter().chain(report.tally.errored);
            cases
                .map(|one| (one.file, one.name))
                .collect::<BTreeSet<_>>()
        };
        let red = failed(&ran);
        let inner = |file: &String| {
            let inner = file.strip_prefix(folder).unwrap_or(file);
            inner.trim_start_matches('/').to_owned()
        };
        let files: BTreeSet<String> = red.iter().map(|(file, _)| inner(file)).collect();
        if !files.is_empty() && files.iter().all(|file| dart_test::is_test_file(file)) {
            let files: Vec<String> = files.into_iter().collect();
            let out = start.out.join("alone");
            let alone = Start {
                files: &files,
                out: &out,
                coverage: false,
                ..*start
            };
            if failed(&go(&alone, None)?) == red {
                return Ok(ran);
            }
        }
        go(start, None)
    }
}

/// An lcov report without the records of this file.
fn without(lcov: Vec<u8>, file: &str) -> Vec<u8> {
    match String::from_utf8(lcov) {
        Ok(text) => {
            let records = text.split_inclusive("end_of_record\n");
            let is_other = |record: &&str| {
                let mut lines = record.lines();
                !lines.any(|line| line.starts_with("SF:") && line.ends_with(file))
            };
            records.filter(is_other).collect::<String>().into_bytes()
        }
        Err(error) => error.into_bytes(),
    }
}

/// The report as the project itself gives it.
fn in_project(ran: Ran, copy: &Path, loaded: &Loaded, out: &Path) -> Result<Ran, CheckError> {
    let real = fs::canonicalize(copy).map_err(io)?;
    let names = [real.as_path(), copy].map(crate::git::shown);
    let root = crate::git::shown(&loaded.root);
    let moved = |bytes: Vec<u8>| match String::from_utf8(bytes) {
        Ok(mut text) => {
            for name in &names {
                text = text.replace(name.as_str(), &root);
            }
            text.into_bytes()
        }
        Err(error) => error.into_bytes(),
    };
    let ran = Ran {
        report: moved(ran.report),
        lcov: ran.lcov.map(|lcov| without(moved(lcov), count::LIBRARY)),
        ..ran
    };
    fs::write(out.join(dart_test::REPORT), &ran.report).map_err(io)?;
    if let Some(lcov) = &ran.lcov {
        fs::write(out.join(dart_test::LCOV), lcov).map_err(io)?;
    }
    Ok(ran)
}

/// Tells the tests where they write down their calls.
pub(crate) fn counts_in(command: &mut Command, place: Option<&Path>) {
    if let Some(place) = place {
        command.env(PLACE, place);
    }
}
