//! Counts what each request of a test asks the database, and stops new code that asks the same twice or row by row.
//! A copy of the code tells each call while the tests run. A run that does not pass is told and judges nothing.

mod count;
mod doors;
mod functions;
mod judge;
mod rewrite;

use crate::git;
use crate::jobs;
use crate::report::{Location, Outcome};
use crate::work::{self, CheckError, Job, Loaded, Tool, io};
use count::{Counted, Package};
use doors::{Doors, Files, Read, Texts, read_all, words};
use functions::Functions;
use judge::{Shown, Waste};
use rewrite::Site;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const TWICE: &str = "database-asked-twice";
const ONE_BY_ONE: &str = "database-one-by-one";
const EVIDENCE: &str = "database-calls.txt";
/// A function or an answer whose name holds one of these words is read again on purpose.
const ON_PURPOSE: [&str; 4] = ["fresh", "again", "latest", "reread"];
/// A function whose name holds this word asks for each row alone on purpose.
const EACH: &str = "each";

/// The change touches code beside a file that talks to a database, and that code has tests.
pub(crate) fn is_due(loaded: &Loaded) -> bool {
    let is_source = |file: &str| file.ends_with(".dart") || count::is_script(file);
    let changed = loaded.changes.iter().filter(|change| !change.deleted);
    let mut changed = changed.map(|change| change.path.as_str());
    changed.any(|file| is_source(file) && !rewrite::is_of_tests(file))
        && packages(loaded).is_ok_and(|found| !found.is_empty())
}

/// The packages with a changed source, a test that runs and a file that talks to a database.
fn packages(loaded: &Loaded) -> Result<Vec<Package>, CheckError> {
    let mut found = count::packages(loaded)?;
    found.retain(|package| {
        let mut changed = loaded.changes.iter().filter(|change| !change.deleted);
        changed.any(|change| package.sources.contains(&change.path))
            && package.asks_a_database(loaded)
    });
    Ok(found)
}

/// What one run of `verify` says about the database.
#[derive(Default)]
struct Said {
    findings: Vec<Location>,
    /// Lines that are no findings.
    notes: Vec<String>,
    evidence: Vec<String>,
}

/// The job, and the lines that say what was not judged.
pub(crate) fn run(
    loaded: &Loaded,
    bun: &Tool,
    dir: &Path,
) -> Result<Option<(Job, Vec<String>)>, CheckError> {
    if !is_due(loaded) {
        return Ok(None);
    }
    let mut said = Said::default();
    for package in packages(loaded)? {
        judge_package(loaded, bun, &package, &mut said)?;
    }
    let evidence = dir.join(EVIDENCE);
    fs::write(&evidence, said.evidence.join("\n") + "\n").map_err(io)?;
    let outcome = if said.findings.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Findings {
            count: said.findings.len(),
            locations: said.findings,
        }
    };
    let job = Job {
        name: jobs::DATABASE_CALLS,
        outcome,
        skipped: false,
        evidence,
        inputs: work::identity(&loaded.root, jobs::DATABASE_CALLS, &[], &[]),
    };
    Ok(Some((job, said.notes)))
}

fn judge_package(
    loaded: &Loaded,
    bun: &Tool,
    package: &Package,
    said: &mut Said,
) -> Result<(), CheckError> {
    let shown = crate::graph::shown(&package.folder);
    let texts: Texts = package
        .sources
        .iter()
        .filter_map(|file| Some((file.clone(), loaded.text(file)?)))
        .collect();
    let mut sites = Vec::new();
    let files = read_all(texts);
    let doors = Doors::read(&files);
    let written = count::written(&files, &doors, &mut sites);
    if sites.is_empty() {
        said.evidence
            .push(format!("{shown}: no call of its database was found"));
        return Ok(());
    }
    let base = Base::read(loaded, package)?;
    let code = Source::read(&files);
    if !code.touches_a_call(&base, &sites) {
        said.evidence
            .push(format!("{shown}: no changed function asks the database"));
        return Ok(());
    }
    let tests = package.tests(loaded)?;
    let run = count::Run {
        loaded,
        bun,
        package,
        tests: &tests,
    };
    let counted = match run.count(&written, sites, &code, None)? {
        Ok(counted) => counted,
        Err(why) => {
            said.notes.push(format!(
                "not judged: {}: {shown}: {why}",
                jobs::DATABASE_CALLS
            ));
            said.evidence.push(format!("{shown}: {why}"));
            return Ok(());
        }
    };
    said.evidence.push(format!(
        "{shown}: {} calls from {} places while {} test files ran",
        counted.found.calls,
        counted.sites.len(),
        counted.tests
    ));
    let mut new: Vec<(&Waste, &Shown)> = counted
        .found
        .waste()
        .filter(|(waste, shown)| code.is_of_the_change(&base, &counted, waste, shown))
        .collect();
    if new.is_empty() {
        return Ok(());
    }
    let tests = new.iter().flat_map(|(_, shown)| shown.tests.iter());
    match base.count(&run, &files, &tests.cloned().collect())? {
        Ok(before) => {
            new.retain(|(waste, _)| !before.found.has(waste));
        }
        Err(why) => {
            let line = format!(
                "{shown}: the code before the change cannot be counted, so nothing is judged: {why}"
            );
            said.notes
                .push(format!("not judged: {}: {line}", jobs::DATABASE_CALLS));
            said.evidence.push(line);
            return Ok(());
        }
    }
    let mut told = BTreeSet::new();
    for (waste, shown) in new {
        if told.insert((shown.again, matches!(waste, Waste::Twice { .. }))) {
            said.findings.extend(finding(waste, shown, &counted.sites));
        }
    }
    Ok(())
}

fn finding(waste: &Waste, shown: &Shown, sites: &[Site]) -> Option<Location> {
    let (first, again) = (sites.get(shown.first)?, sites.get(shown.again)?);
    let name = |function: &str| function.rsplit(':').next().unwrap_or(function).to_owned();
    let place = if first.file == again.file {
        format!("line {}", first.line)
    } else {
        format!("{}:{}", work::base_name(&first.file), first.line)
    };
    let (rule, message) = match waste {
        Waste::Twice { method, first, .. } => (
            TWICE,
            format!(
                "`{method}{}` was already asked in {} ({place}). Pass that on, or name this one fresh... to read again",
                shown.asked,
                name(first)
            ),
        ),
        Waste::OneByOne { method, list, .. } => (
            ONE_BY_ONE,
            format!(
                "`{method}{}` was asked {} times, once for each row of `{list}` ({place}). Ask once for all of them, or put `each` in the name of this function",
                shown.asked, shown.calls
            ),
        ),
    };
    Some(Location {
        file: again.file.clone(),
        line: Some(again.line),
        rule: Some(rule.to_owned()),
        message: Some(message),
    })
}

/// The functions of a package by file.
pub(crate) struct Source(BTreeMap<String, Functions>);

impl Source {
    fn read(files: &Files) -> Source {
        let read = |(file, one): (&String, &Read)| (file.clone(), Functions::read(one));
        Source(files.iter().map(read).collect())
    }

    fn name_at(&self, file: &str, line: u32) -> String {
        let function = self.0.get(file).and_then(|all| all.at(line));
        let name = function.map(|one| one.name.as_str()).unwrap_or_default();
        format!("{file}:{name}")
    }

    /// The change wrote this function. What lies in none counts with the file.
    fn is_changed(&self, base: &Base, file: &str, line: u32) -> bool {
        base.changed.contains(file)
            && self
                .0
                .get(file)
                .and_then(|all| all.at(line))
                .is_none_or(|one| !base.functions.contains(one.code()))
    }

    /// A changed function that asks the database, or that leads to one by the names in it.
    fn touches_a_call(&self, base: &Base, sites: &[Site]) -> bool {
        let mut asking: BTreeSet<String> = BTreeSet::new();
        for site in sites {
            if self.is_changed(base, &site.file, site.line) {
                return true;
            }
            let all = self.0.get(&site.file);
            asking.extend(
                all.and_then(|all| all.at(site.line))
                    .map(|one| one.name.clone()),
            );
        }
        let mut open: Vec<String> = asking.iter().cloned().collect();
        while let Some(name) = open.pop() {
            for (file, all) in &self.0 {
                for one in all.iter().filter(|one| one.uses(&name)) {
                    if base.changed.contains(file) && !base.functions.contains(one.code()) {
                        return true;
                    }
                    if asking.insert(one.name.clone()) {
                        open.push(one.name.clone());
                    }
                }
            }
        }
        false
    }

    /// The change wrote a function between the call and the one that both calls share, and none of them reads again on purpose.
    fn is_of_the_change(
        &self,
        base: &Base,
        counted: &Counted,
        waste: &Waste,
        shown: &Shown,
    ) -> bool {
        let place = |frame: &String| {
            let (file, line) = frame.rsplit_once(':')?;
            Some((file.to_owned(), line.parse::<u32>().ok()?))
        };
        let site = |at: usize| {
            let site = counted.sites.get(at)?;
            Some((site.file.clone(), site.line))
        };
        let chain = |frames: &[String], at: usize| -> Vec<(String, u32)> {
            let mut chain: Vec<_> = site(at).into_iter().collect();
            chain.extend(frames.iter().filter_map(place));
            chain
        };
        let again = chain(&shown.frames, shown.again);
        let first = chain(&shown.first_frames, shown.first);
        let named = |(file, line): &(String, u32)| self.name_at(file, *line);
        let others: BTreeSet<String> = first.iter().map(named).collect();
        let shared = again.iter().position(|one| others.contains(&named(one)));
        let ends = shared.unwrap_or(0);
        let root = again.get(ends).map(named);
        let own = again.get(..=ends).unwrap_or_default();
        let before = first.iter().take_while(|one| Some(named(one)) != root);
        let before = before.take(if shared.is_some() { first.len() } else { 1 });
        let mut names: Vec<String> = own.iter().map(named).collect();
        names.extend(
            counted
                .sites
                .get(shown.again)
                .map(|site| site.answer.clone()),
        );
        let is_meant = names.iter().any(|name| {
            let name = name.rsplit(':').next().unwrap_or_default();
            let is_meant = |word: &String| match waste {
                Waste::Twice { .. } => ON_PURPOSE.contains(&word.as_str()),
                Waste::OneByOne { .. } => word == EACH,
            };
            words(name).iter().any(is_meant)
        });
        !is_meant
            && own
                .iter()
                .chain(before)
                .any(|(file, line)| self.is_changed(base, file, *line))
    }
}

/// The code before the change.
pub(crate) struct Base {
    /// The changed files that are still there.
    changed: BTreeSet<String>,
    /// The code of each function in the changed files, in whatever file it stood.
    functions: BTreeSet<String>,
    /// Each changed file with its bytes, or nothing when it is new.
    files: BTreeMap<String, Option<Vec<u8>>>,
    has_lost_source: bool,
}

impl Base {
    fn read(loaded: &Loaded, package: &Package) -> Result<Base, CheckError> {
        let held: BTreeSet<&str> = loaded.base_files.iter().map(String::as_str).collect();
        let changed = loaded.changes.iter().map(|change| change.path.as_str());
        let old: Vec<&str> = changed.clone().filter(|file| held.contains(file)).collect();
        let bytes = git::bytes_at(&loaded.root, &loaded.base, &old)?;
        let mut files: BTreeMap<String, Option<Vec<u8>>> =
            changed.map(|file| (file.to_owned(), None)).collect();
        files.extend(
            old.into_iter()
                .map(str::to_owned)
                .zip(bytes.into_iter().map(Some)),
        );
        let mut functions = BTreeSet::new();
        let text = |bytes: &Option<Vec<u8>>| String::from_utf8(bytes.clone()?).ok();
        let old = files
            .iter()
            .filter_map(|(file, bytes)| Some((file.clone(), text(bytes)?)));
        for one in read_all(old.collect()).values() {
            let all = Functions::read(one);
            functions.extend(all.iter().map(|one| one.code().to_owned()));
        }
        let is_left = |change: &&git::Change| !change.deleted;
        Ok(Base {
            changed: loaded
                .changes
                .iter()
                .filter(is_left)
                .map(|change| change.path.clone())
                .filter(|file| package.sources.contains(file))
                .collect(),
            functions,
            files,
            has_lost_source: loaded.changes.iter().any(|change| {
                change.deleted && count::is_script(&change.path) && !change.path.ends_with(".dart")
            }),
        })
    }

    fn text(&self, file: &str) -> Option<String> {
        String::from_utf8(self.files.get(file)?.clone()?).ok()
    }

    fn count(
        &self,
        run: &count::Run<'_>,
        files: &Files,
        tests: &BTreeSet<String>,
    ) -> Result<Result<Counted, String>, CheckError> {
        if self.has_lost_source && !run.package.is_dart {
            return Ok(Err(
                "the change removes a file that this code can need".to_owned()
            ));
        }
        let mut old: Files = files.clone();
        old.retain(|file, _| !self.files.contains_key(file));
        let changed = self.files.keys().filter(|file| run.package.is_source(file));
        let changed = changed.filter_map(|file| Some((file.clone(), self.text(file)?)));
        old.extend(read_all(changed.collect()));
        let mut sites = Vec::new();
        let written = count::written(&old, &Doors::read(&old), &mut sites);
        run.count(&written, sites, &Source::read(&old), Some((self, tests)))
    }
}
