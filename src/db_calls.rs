//! Counts what each request of a test asks the database, and stops new code that asks the same twice or row by row.
//! A copy of the code tells each call while the tests run. A run that does not pass is told and judges nothing.

mod count;
mod doors;
mod functions;
mod judge;
mod rewrite;
mod ride;

use crate::git;
use crate::jobs;
use crate::report::{Location, Outcome};
use crate::store::{Lookup, Store};
use crate::unjudged;
use crate::work::{self, CheckError, Job, Loaded, Tool, io};
use count::{Package, Written};
use doors::{Files, Read, Texts, at_once, read_all, words};
use functions::{Function, Functions};
use judge::{Found, Shown, Waste};
use rewrite::Site;
use ride::Ready;
pub(crate) use ride::{Counting, counts_in};
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const TWICE: &str = "database-asked-twice";
const ONE_BY_ONE: &str = "database-one-by-one";
pub(crate) const EVIDENCE: &str = "database-calls.txt";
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
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Said {
    findings: Vec<Location>,
    /// Lines that are no findings.
    notes: Vec<String>,
    evidence: Vec<String>,
}

/// What there is to count, worked out once.
pub(crate) fn counting(loaded: &Loaded) -> Result<&Counting, CheckError> {
    let read = || prepare(loaded).map_err(|why| why.0);
    let counting = loaded.counting.get_or_init(read).as_ref();
    counting.map_err(|why| CheckError(why.clone()))
}

fn prepare(loaded: &Loaded) -> Result<Counting, CheckError> {
    let mut counting = Counting::default();
    if !is_due(loaded) {
        return Ok(counting);
    }
    for package in packages(loaded)? {
        let shown = crate::graph::shown(&package.folder).to_owned();
        match ready(loaded, package)? {
            Ok(one) => counting.ready.push(one),
            Err(why) => counting.said.evidence.push(format!("{shown}: {why}")),
        }
    }
    Ok(counting)
}

/// `Err`: why nothing has to be counted.
fn ready(loaded: &Loaded, package: Package) -> Result<Result<Ready, &'static str>, CheckError> {
    let base = Base::read(loaded, &package)?;
    if !base.is_changed {
        return Ok(Err("no function changed"));
    }
    let texts = package.sources.iter();
    let texts: Texts = texts
        .filter_map(|file| Some((file.clone(), loaded.text(file)?)))
        .collect();
    let files = read_all(texts);
    let written = Written::read(&files);
    if !written.sites.iter().any(|site| site.is_question) {
        return Ok(Err("no call of its database was found"));
    }
    if !written.code.touches_a_call(&base, &written.sites) {
        return Ok(Err("no changed function asks the database"));
    }
    Ok(Ok(Ready::new(package, base, files, written)))
}

/// The job, and the lines that say what was not judged. `kept` holds what an earlier run said about the same files.
pub(crate) fn run(
    loaded: &Loaded,
    bun: &Tool,
    dir: &Path,
    kept: Option<(&Store, &str)>,
) -> Result<Option<(Job, Vec<String>)>, CheckError> {
    if !is_due(loaded) {
        return Ok(None);
    }
    let counting = counting(loaded)?;
    let mut said = counting.said.clone();
    let stored = kept.filter(|_| !counting.ready.is_empty());
    let stored = stored.and_then(|(store, key)| match store.lookup(key) {
        Lookup::Report(bytes) => serde_json::from_slice::<Said>(&bytes).ok(),
        _ => None,
    });
    if let Some(stored) = stored {
        said = stored;
    } else {
        for one in &counting.ready {
            judge_package(loaded, bun, one, &mut said)?;
        }
        if let (Some((store, key)), true) = (kept, said.notes.is_empty())
            && let Ok(bytes) = serde_json::to_vec(&said)
            && let Err(why) = store.save_report(key, &bytes)
        {
            work::stat(&format!("{} not stored: {}", jobs::DATABASE_CALLS, why.0));
        }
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
    ready: &Ready,
    said: &mut Said,
) -> Result<(), CheckError> {
    let Ready {
        package,
        base,
        files,
        written,
        ..
    } = ready;
    let shown = crate::graph::shown(&package.folder);
    // Which tests reach the change takes seconds to say, and a run that counted already needs it only for old code.
    let tests = OnceCell::new();
    let run = |tests| count::Run {
        loaded,
        bun,
        package,
        tests,
    };
    let reached = || -> Result<&BTreeSet<String>, CheckError> {
        if let Some(tests) = tests.get() {
            return Ok(tests);
        }
        let read = package.tests(loaded)?;
        Ok(tests.get_or_init(|| read))
    };
    let (found, how) = match ready.counted()? {
        Some(found) => (found, "the tests ran"),
        None => {
            let found = run(reached()?).count(written, None)?;
            (found, "the tests ran once more")
        }
    };
    let found = match found {
        Ok(found) => found,
        Err(why) => {
            said.notes.push(format!(
                "not judged: {}: {shown}: {why}",
                jobs::DATABASE_CALLS
            ));
            said.evidence.push(format!("{shown}: {why}"));
            return Ok(());
        }
    };
    let (sites, code) = (&written.sites, &written.code);
    said.evidence.push(format!(
        "{shown}: {} calls from {} places while {how}",
        found.calls,
        sites.len()
    ));
    let mut new: Vec<(&Waste, &Shown)> = found
        .waste()
        .filter(|(waste, shown)| code.is_of_the_change(base, sites, waste, shown))
        .collect();
    if new.is_empty() {
        return Ok(());
    }
    let asked = new.iter().flat_map(|(_, shown)| shown.tests.iter());
    match base.count(&run(reached()?), files, &asked.cloned().collect())? {
        Ok(before) => {
            new.retain(|(waste, shown)| !before.has(waste) && !code.was_there(base, sites, shown));
        }
        Err(why) => {
            new.retain(|(_, shown)| !code.was_there(base, sites, shown));
            let mut places: Vec<String> = Vec::new();
            let asked = new.iter().flat_map(|(_, one)| [one.first, one.again]);
            for site in asked.filter_map(|at| sites.get(at)) {
                let place = format!("{}:{}", site.file, site.line);
                if !places.contains(&place) {
                    places.push(place);
                }
            }
            let mut line = format!(
                "{shown}: the code before the change cannot be counted, so nothing is judged: {why}"
            );
            if !places.is_empty() {
                let more = places.len().saturating_sub(3);
                places.truncate(3);
                let mut named = places.join(", ");
                if more > 0 {
                    named.push_str(&format!(" and {more} more"));
                }
                line = format!(
                    "{shown}: the code before the change cannot be counted: {why}. This change can have added a repeated question at: {named}. Next step: read them; when one is new, ask once."
                );
                // The turn end reads this line, as the record says success.
                said.evidence.push(format!(
                    "{}{}: {named}",
                    unjudged::START,
                    jobs::DATABASE_CALLS
                ));
            }
            said.notes
                .push(format!("not judged: {}: {line}", jobs::DATABASE_CALLS));
            said.evidence.push(line);
            return Ok(());
        }
    }
    let mut told = BTreeSet::new();
    for (waste, shown) in new {
        if told.insert((shown.again, matches!(waste, Waste::Twice { .. }))) {
            said.findings.extend(finding(waste, shown, sites));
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
#[derive(Default, Clone)]
pub(crate) struct Source(BTreeMap<String, Functions>);

impl Source {
    fn read(files: &Files) -> Source {
        let all: Vec<(&String, &Read)> = files.iter().collect();
        let read = |(file, one): &(&String, &Read)| Some(((*file).clone(), Functions::read(one)));
        Source(at_once(&all, read).into_iter().collect())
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
        for site in sites.iter().filter(|site| site.is_question) {
            if self.is_changed(base, &site.file, site.line) {
                return true;
            }
            let all = self.0.get(&site.file);
            asking.extend(
                all.and_then(|all| all.at(site.line))
                    .map(|one| one.name.clone()),
            );
        }
        // From the changed functions to all that they name.
        let mut held: BTreeMap<&str, Vec<&Function>> = BTreeMap::new();
        for one in self.0.values().flat_map(Functions::iter) {
            held.entry(&one.name).or_default().push(one);
        }
        let changed = self
            .0
            .iter()
            .filter(|(file, _)| base.changed.contains(*file));
        let changed = changed.flat_map(|(_, all)| all.iter());
        let mut open: Vec<&Function> = changed
            .filter(|one| !base.functions.contains(one.code()))
            .collect();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        while let Some(one) = open.pop() {
            for name in one.names().filter(|name| held.contains_key(name)) {
                if asking.contains(name) {
                    return true;
                }
                if seen.insert(name) {
                    open.extend(held.get(name).into_iter().flatten());
                }
            }
        }
        false
    }

    /// The places from both calls up to the function that both share, those of the second call apart.
    fn between(&self, sites: &[Site], shown: &Shown) -> (Vec<Place>, Vec<Place>) {
        let place = |frame: &String| {
            let (file, line) = frame.rsplit_once(':')?;
            Some((file.to_owned(), line.parse::<u32>().ok()?))
        };
        let site = |at: usize| {
            let site = sites.get(at)?;
            Some((site.file.clone(), site.line))
        };
        let chain = |frames: &[String], at: usize| -> Vec<Place> {
            let mut chain: Vec<_> = site(at).into_iter().collect();
            chain.extend(frames.iter().filter_map(place));
            chain
        };
        let mut again = chain(&shown.frames, shown.again);
        let first = chain(&shown.first_frames, shown.first);
        let named = |(file, line): &Place| self.name_at(file, *line);
        let others: BTreeSet<String> = first.iter().map(named).collect();
        let shared = again.iter().position(|one| others.contains(&named(one)));
        let ends = shared.unwrap_or(0);
        let root = again.get(ends).map(named);
        let is_own = |one: &Place| Some(named(one)) != root;
        // The shared function is there with the line of each of the two.
        let own = first.iter().take_while(|one| is_own(one)).count();
        let size = if shared.is_some() { own + 1 } else { 1 };
        again.truncate(ends + 1);
        (again, first.into_iter().take(size).collect())
    }

    /// The change wrote a function between the two calls, and none of them reads again on purpose.
    fn is_of_the_change(&self, base: &Base, sites: &[Site], waste: &Waste, shown: &Shown) -> bool {
        let (own, first) = self.between(sites, shown);
        let site = sites.get(shown.again);
        let functions = own.iter().map(|(file, line)| self.name_at(file, *line));
        let mut names = functions.chain(site.map(|site| site.answer.clone()));
        let is_meant = names.any(|name| {
            let name = name.rsplit(':').next().unwrap_or_default();
            let is_meant = |word: &String| match waste {
                Waste::Twice { .. } => ON_PURPOSE.contains(&word.as_str()),
                Waste::OneByOne { .. } => word == EACH,
            };
            words(name).iter().any(is_meant)
        });
        let mut both = own.iter().chain(&first);
        !is_meant && both.any(|(file, line)| self.is_changed(base, file, *line))
    }

    /// Each line that leads to the two calls stood in its function before, so only a test for them is new.
    fn was_there(&self, base: &Base, sites: &[Site], shown: &Shown) -> bool {
        let (own, first) = self.between(sites, shown);
        own.iter().chain(&first).all(|(file, line)| {
            let Some(all) = self.0.get(file) else {
                return false;
            };
            let text = all.line(*line);
            all.at(*line).is_some_and(|function| {
                let now = all.times(function, text);
                let mut old = base.old.0.values().flat_map(|all| {
                    let same = all.iter().filter(|one| one.name == function.name);
                    same.map(|one| all.times(one, text))
                });
                !self.is_changed(base, file, *line) || old.any(|times| times >= now)
            })
        })
    }
}

type Place = (String, u32);

fn files_at_base<'a>(
    loaded: &Loaded,
    files: impl Iterator<Item = &'a str>,
) -> Result<BTreeMap<String, Option<Vec<u8>>>, CheckError> {
    let held: BTreeSet<&str> = loaded.base_files.iter().map(String::as_str).collect();
    let (old, new): (Vec<&str>, Vec<&str>) = files.partition(|file| held.contains(file));
    let bytes = git::bytes_at(&loaded.root, &loaded.base, &old)?;
    let old = old.into_iter().zip(bytes.into_iter().map(Some));
    let new = new.into_iter().map(|file| (file, None));
    Ok(old
        .chain(new)
        .map(|(file, bytes)| (file.to_owned(), bytes))
        .collect())
}

/// The code before the change.
#[derive(Clone)]
pub(crate) struct Base {
    /// The changed files that are still there.
    changed: BTreeSet<String>,
    /// The code of each function in the changed files, in whatever file it stood.
    functions: BTreeSet<String>,
    /// The changed sources as they were.
    old: Source,
    /// The change wrote a function, or code outside of all functions.
    is_changed: bool,
    /// Each changed source with its bytes, or nothing when it is new. A run needs the other files too.
    files: BTreeMap<String, Option<Vec<u8>>>,
    has_lost_source: bool,
}

impl Base {
    fn read(loaded: &Loaded, package: &Package) -> Result<Base, CheckError> {
        let sources = loaded.changes.iter().map(|change| change.path.as_str());
        let files = files_at_base(loaded, sources.filter(|file| package.is_source(file)))?;
        let text = |bytes: &Option<Vec<u8>>| String::from_utf8(bytes.clone()?).ok();
        let old = files
            .iter()
            .filter_map(|(file, bytes)| Some((file.clone(), text(bytes)?)));
        let old = read_all(old.collect());
        let now = files
            .keys()
            .filter_map(|file| Some((file.clone(), loaded.text(file)?)));
        let now = read_all(now.collect());
        let code = |one: &Read| -> Vec<String> {
            let all = Functions::read(one);
            all.iter().map(|one| one.code().to_owned()).collect()
        };
        let functions: BTreeSet<String> = old.values().flat_map(code).collect();
        let is_changed = now.iter().any(|(file, one)| {
            code(one).iter().any(|one| !functions.contains(one))
                || old.get(file).map(functions::outside) != Some(functions::outside(one))
        });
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
            old: Source::read(&old),
            is_changed,
            files,
            has_lost_source: loaded.changes.iter().any(|change| {
                change.deleted && count::is_script(&change.path) && !change.path.ends_with(".dart")
            }),
        })
    }

    /// With each other changed file too, as a run needs it.
    fn whole(&self, loaded: &Loaded) -> Result<Base, CheckError> {
        let changed = loaded.changes.iter().map(|change| change.path.as_str());
        let others = changed.filter(|file| !self.files.contains_key(*file));
        let mut base = self.clone();
        base.files.extend(files_at_base(loaded, others)?);
        Ok(base)
    }

    fn text(&self, file: &str) -> Option<String> {
        String::from_utf8(self.files.get(file)?.clone()?).ok()
    }

    fn count(
        &self,
        run: &count::Run<'_>,
        files: &Files,
        tests: &BTreeSet<String>,
    ) -> Result<Result<Found, String>, CheckError> {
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
        run.count(
            &Written::read(&old),
            Some((&self.whole(run.loaded)?, tests)),
        )
    }
}
