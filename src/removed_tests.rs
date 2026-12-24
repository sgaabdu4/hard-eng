//! A test case that the change removed must protect nothing that no test which stays protects.
use crate::git::{self, DetachedCheckout};
mod cases;
mod gone;

use crate::graph::{self, Edges};
use crate::planted::{self, Fault};
use crate::planted_run::{self, Bench, Clean, Limit, Tested, Verdict};
use crate::report::{Location, Outcome};
use crate::verify::is_test_file;
use crate::work::{self, CheckError, TempFolder};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use cases::{Case, only, removed};
use gone::{is_code, shim, support, without_gone_imports};

const RULE: &str = "removed-test";
/// Files that change how a run works, so a base version of them is never put into the copy.
const SETTINGS: [&str; 5] = [
    "package.json",
    "bunfig.toml",
    "tsconfig.json",
    "bun.lock",
    "bun.lockb",
];

type Paths = BTreeSet<String>;
/// The lines of files.
type Lines = BTreeMap<String, BTreeSet<u32>>;
/// A fault that a removed case catches, with its file and that case.
type Caught = Vec<(String, Fault, Case)>;
/// The files that the copy holds on top of the new code.
type Over = BTreeMap<String, Vec<u8>>;

/// Judges the test cases that the base has and the head has not, as one set.
pub fn judge(root: &Path, base: &str, bun: &work::Tool) -> Result<Outcome, CheckError> {
    let loaded = work::load(root, base)?;
    if !loaded.has_package {
        return Ok(Outcome::Pass);
    }
    let removed = removed(&loaded)?;
    if removed.is_empty() {
        return Ok(Outcome::Pass);
    }
    let units = removed.iter().map(|case| case.file.as_str()).collect();
    planted_run::with_copy(&loaded, bun, &units, |bench| {
        let folder = TempFolder::create("hard-eng-removed")?;
        let checkout =
            DetachedCheckout::new(&loaded.root, &folder.path().join("tree"), &loaded.base)?;
        let old = checkout.path().join(git::prefix(&loaded.root)?);
        let base_files: Paths = loaded.base_files.iter().cloned().collect();
        let base = graph::script_edges(&old, &base_files);
        Judge::new(&loaded, bench, base)?.judge(&removed)
    })
}

/// The removed cases of one test file, with the base source that loads them against the new code.
struct Wanted {
    file: String,
    source: String,
    cases: Vec<Case>,
}

impl Wanted {
    fn lines(&self) -> BTreeSet<u32> {
        self.cases.iter().map(|case| case.line).collect()
    }

    fn case_on(&self, line: Option<u32>) -> Option<&Case> {
        self.cases.iter().find(|case| Some(case.line) == line)
    }
}

struct Judge<'a> {
    loaded: &'a work::Loaded,
    bench: &'a Bench<'a>,
    base: Edges,
    head: Edges,
    /// Changed or deleted files that only tests used.
    support: Paths,
    /// What each run of a base test needs beside the new code.
    beside: Over,
    findings: BTreeMap<(String, u32), String>,
    clean: BTreeMap<Paths, Clean>,
}

/// Why nothing can be judged.
struct Unjudged(String);

impl<'a> Judge<'a> {
    fn new(
        loaded: &'a work::Loaded,
        bench: &'a Bench<'a>,
        base: Edges,
    ) -> Result<Self, CheckError> {
        let moved: BTreeMap<String, String> = git::renames(&bench.root, &loaded.base, "HEAD")?
            .into_iter()
            .filter(|(old, _)| !bench.files().contains(old) && is_code(old))
            .collect();
        let support = support(loaded, bench.files(), &moved, &base);
        let mut beside = Over::new();
        for file in &loaded.base_files {
            let name = file.rsplit('/').next().unwrap_or(file);
            let is_data = !crate::tsc::is_source(file)
                && !SETTINGS.contains(&name)
                && !bench.files().contains(file);
            if is_data || support.contains(file) {
                beside.insert(
                    file.clone(),
                    git::blob_at(&loaded.root, &loaded.base, file)?,
                );
            }
        }
        for (old, new) in moved {
            if let Some(shim) = shim(&old, &new, bench.text(&new).as_deref()) {
                beside.insert(old, shim.into_bytes());
            }
        }
        Ok(Judge {
            loaded,
            bench,
            head: bench.edges(),
            base,
            support,
            beside,
            findings: BTreeMap::new(),
            clean: BTreeMap::new(),
        })
    }

    fn judge(mut self, removed: &[Case]) -> Result<Outcome, CheckError> {
        let outcome = self.verdict(removed)?;
        if let Some(Unjudged(why)) = outcome {
            return Ok(Outcome::Invalid(format!("{RULE}: {why}")));
        }
        if self.findings.is_empty() {
            return Ok(Outcome::Pass);
        }
        let locations: Vec<Location> = self
            .findings
            .into_iter()
            .map(|((file, line), message)| Location {
                file,
                line: Some(line),
                rule: Some(RULE.to_owned()),
                message: Some(message),
            })
            .collect();
        Ok(Outcome::Findings {
            count: locations.len(),
            locations,
        })
    }

    fn find(&mut self, case: &Case, message: &str) {
        self.findings
            .entry((case.file.clone(), case.line))
            .or_insert_with(|| format!("{}: {message}", case.title));
    }

    fn verdict(&mut self, removed: &[Case]) -> Result<Option<Unjudged>, CheckError> {
        let mut files: BTreeMap<&str, Vec<&Case>> = BTreeMap::new();
        for case in removed {
            files.entry(&case.file).or_default().push(case);
        }
        let mut passing = Vec::new();
        let mut failing = Vec::new();
        for (file, cases) in files {
            let Some(wanted) = self.wanted(file, &cases)? else {
                continue;
            };
            let tested = self.base_run(&wanted, &wanted.lines())?;
            let loaded = tested
                .cases
                .iter()
                .any(|case| case.name != "(unhandled error)");
            if !loaded || tested.unread.is_some() {
                if !self.imports_are_gone(file) {
                    for case in &wanted.cases {
                        self.find(case, "its test file of the base gives no result against the new code, although no code that it imports changed");
                    }
                }
                continue;
            }
            let failed: BTreeSet<u32> = tested
                .failed()
                .filter_map(|case| wanted.case_on(case.line).map(|one| one.line))
                .collect();
            let (broken, kept): (Vec<Case>, Vec<Case>) = wanted
                .cases
                .iter()
                .cloned()
                .partition(|case| failed.contains(&case.line));
            if !broken.is_empty() {
                let ran = self.base_run(&wanted, &failed)?;
                if ran.unread.is_some() {
                    for case in &broken {
                        self.find(case, "it fails against the new code, and a run of it gives no report that can be read");
                    }
                } else {
                    failing.push((broken, self.production(&ran.lines)));
                }
            }
            if !kept.is_empty() {
                passing.push(Wanted {
                    cases: kept,
                    ..wanted
                });
            }
        }
        if let Some(why) = self.still_run(&failing)? {
            return Ok(Some(why));
        }
        self.still_caught(&passing)
    }

    /// The cases of a file whose code is still there, with a source that imports nothing that is gone.
    fn wanted(&self, file: &str, cases: &[&Case]) -> Result<Option<Wanted>, CheckError> {
        let bytes = git::blob_at(&self.loaded.root, &self.loaded.base, file)?;
        let Ok(source) = String::from_utf8(bytes) else {
            return Ok(None);
        };
        let mut universe = self.bench.files().clone();
        universe.extend(self.beside.keys().cloned());
        let read = |module: &str| match self.beside.get(module) {
            Some(bytes) => String::from_utf8(bytes.clone()).ok(),
            None => self.bench.text(module),
        };
        let (source, gone) = without_gone_imports(&universe, &read, file, &source);
        let cases: Vec<Case> = cases
            .iter()
            .filter(|case| case.uses.is_disjoint(&gone))
            .map(|case| (*case).clone())
            .collect();
        Ok((!cases.is_empty()).then(|| Wanted {
            file: file.to_owned(),
            source,
            cases,
        }))
    }

    /// What the copy holds for a run of these base cases.
    fn base_files(&self, wanted: &Wanted, lines: &BTreeSet<u32>) -> Result<Over, CheckError> {
        let mut over = self.beside.clone();
        let source = only(&wanted.file, &wanted.source, lines);
        over.insert(wanted.file.clone(), source.into_bytes());
        let (folder, name) = wanted
            .file
            .rsplit_once('/')
            .unwrap_or(("", wanted.file.as_str()));
        let snapshot = graph::join(folder, &format!("__snapshots__/{name}.snap"));
        if self.loaded.base_files.contains(&snapshot) {
            let bytes = git::blob_at(&self.loaded.root, &self.loaded.base, &snapshot)?;
            over.insert(snapshot, bytes);
        }
        Ok(over)
    }

    fn base_run(&self, wanted: &Wanted, lines: &BTreeSet<u32>) -> Result<Tested, CheckError> {
        let over = self.base_files(wanted, lines)?;
        let tests = Paths::from([wanted.file.clone()]);
        self.bench
            .over(&over, || self.bench.run(&tests, Limit::NONE, false))
    }

    fn imports_are_gone(&self, file: &str) -> bool {
        let used = self.base.sources(Paths::from([file.to_owned()]));
        let changed: BTreeSet<&str> = self
            .loaded
            .changes
            .iter()
            .map(|change| change.path.as_str())
            .collect();
        let is_code = |path: &str| !is_test_file(path) && !self.support.contains(path);
        let gone = used
            .iter()
            .any(|path| is_code(path) && changed.contains(path.as_str()));
        let unread = !used.is_disjoint(&self.base.unknown);
        gone || unread
            && self
                .loaded
                .changes
                .iter()
                .any(|change| change.deleted && is_code(&change.path))
    }

    /// The lines of the production files of the new code among these.
    fn production(&self, lines: &Lines) -> Lines {
        let packages: BTreeSet<&str> = self
            .loaded
            .head_packages
            .iter()
            .map(String::as_str)
            .collect();
        lines
            .iter()
            .filter(|(file, lines)| {
                !lines.is_empty()
                    && self.bench.files().contains(*file)
                    && !self.beside.contains_key(*file)
                    && crate::covered::counted(&packages, file)
                    && !self.loaded.tool_configs.contains(*file)
                    && !self.bench.is_generated(file)
            })
            .map(|(file, lines)| (file.clone(), lines.clone()))
            .collect()
    }

    /// The clean run of these tests of the new code, each set one time.
    fn asked(&mut self, tests: &Paths) -> Result<Option<Unjudged>, CheckError> {
        if !self.clean.contains_key(tests) {
            match self.bench.clean(tests)? {
                Ok(clean) => {
                    self.clean.insert(tests.clone(), clean);
                }
                Err(why) => {
                    return Ok(Some(Unjudged(format!(
                        "the tests that stay prove nothing: {why}"
                    ))));
                }
            }
        }
        Ok(None)
    }

    /// A case that fails for new behaviour can go only when a test that stays runs the same lines.
    fn still_run(
        &mut self,
        failing: &[(Vec<Case>, Lines)],
    ) -> Result<Option<Unjudged>, CheckError> {
        if failing.iter().all(|(_, ran)| ran.is_empty()) {
            return Ok(None);
        }
        let all = self.bench.tests();
        if let Some(why) = self.asked(&all)? {
            return Ok(Some(why));
        }
        let Some(stay) = self.clean.get(&all) else {
            return Ok(None);
        };
        let mut found = Vec::new();
        for (cases, ran) in failing {
            let unrun = ran.iter().find_map(|(file, lines)| {
                let by = stay.tested.lines.get(file);
                let line = lines
                    .iter()
                    .find(|line| by.is_none_or(|by| !by.contains(line)))?;
                Some(format!("{file}:{line}"))
            });
            if let Some(place) = unrun {
                let message =
                    format!("it fails against the new code, and no test that stays runs {place}");
                found.extend(cases.iter().map(|case| (case.clone(), message.clone())));
            }
        }
        for (case, message) in found {
            self.find(&case, &message);
        }
        Ok(None)
    }

    /// Each fault that the removed cases catch must be caught by a test that stays.
    fn still_caught(&mut self, passing: &[Wanted]) -> Result<Option<Unjudged>, CheckError> {
        if passing.is_empty() {
            return Ok(None);
        }
        let mut over = Over::new();
        for wanted in passing {
            over.extend(self.base_files(wanted, &wanted.lines())?);
        }
        let tests: Paths = passing.iter().map(|wanted| wanted.file.clone()).collect();
        let bench = self.bench;
        let caught = bench.over(&over, || self.caught(passing, &tests))?;
        let caught = match caught {
            Ok(caught) => caught,
            Err(why) => return Ok(Some(why)),
        };
        for (file, fault, case) in caught {
            if self.findings.contains_key(&(case.file.clone(), case.line)) {
                continue;
            }
            let stay = self.bench.reaching(&self.head, &file);
            if let Some(why) = self.asked(&stay)? {
                return Ok(Some(why));
            }
            let Some(clean) = self.clean.get(&stay) else {
                continue;
            };
            let place = format!("{file}:{}:{} {}", fault.line, fault.column, fault.name);
            match self.bench.planted(&file, &fault, &stay, clean)?.0 {
                Verdict::Killed => {}
                Verdict::Survived => {
                    self.find(&case, &format!("no test that stays catches {place}"));
                }
                Verdict::NotJudged(why) => {
                    self.find(
                        &case,
                        &format!("no test that stays can be asked about {place}: {why}"),
                    );
                }
            }
        }
        for tests in self.clean.keys() {
            if self.bench.clean(tests)?.is_err() {
                return Ok(Some(Unjudged(
                    "the tests that stay fail in the copy after the faults also without one"
                        .to_owned(),
                )));
            }
        }
        Ok(None)
    }

    /// The faults in the lines that the passing removed cases run, which one of them catches.
    fn caught(
        &self,
        passing: &[Wanted],
        tests: &Paths,
    ) -> Result<Result<Caught, Unjudged>, CheckError> {
        let unjudged = |why: &str| {
            Ok(Err(Unjudged(format!(
                "the removed tests prove nothing when they run without the others: {why}"
            ))))
        };
        let clean = match self.bench.clean(tests)? {
            Ok(clean) => clean,
            Err(why) => return unjudged(&why),
        };
        let mut found = Vec::new();
        for (file, lines) in self.production(&clean.tested.lines) {
            let source = self.bench.text(&file);
            let Some(Ok(faults)) = source.map(|source| planted::faults(&file, &source, &lines))
            else {
                return unjudged(&format!("{file} does not parse"));
            };
            for fault in faults {
                let (verdict, tested) = self.bench.planted(&file, &fault, tests, &clean)?;
                match verdict {
                    Verdict::Survived => {}
                    Verdict::NotJudged(why) => return unjudged(&why),
                    Verdict::Killed => {
                        let named = tested.failed().find_map(|failed| {
                            passing
                                .iter()
                                .filter(|wanted| Some(&wanted.file) == failed.file.as_ref())
                                .find_map(|wanted| wanted.case_on(failed.line))
                        });
                        let first = passing.iter().find_map(|wanted| wanted.cases.first());
                        if let Some(case) = named.or(first) {
                            found.push((file.clone(), fault, case.clone()));
                        }
                    }
                }
            }
        }
        if self.bench.clean(tests)?.is_err() {
            return unjudged("they fail after the faults also without one");
        }
        Ok(Ok(found))
    }
}
