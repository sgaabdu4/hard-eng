use crate::covered;
use crate::git::{self, DetachedCheckout};
mod cases;
mod gone;

use crate::graph::{self, Edges};
use crate::planted::{self, Fault};
use crate::planted_run::{self, Bench, Clean, Limit, Tested, Verdict};
use crate::report::{Location, Outcome};
use crate::verify::{self, is_test_file};
use crate::work::{self, CheckError, TempFolder};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

use cases::{Case, Written, only, removed};
use gone::{Dropped, is_code, shim, support, without_gone_imports};

pub(crate) const ENDLESS: &str = "it, or another removed case of its file, does not end against the new code: it was stopped after 60 seconds or at 3 GiB of memory";
pub(crate) const RULE: &str = "removed-test";
/// Files that change how a run works, so a base version of them is never put into the copy.
const SETTINGS: [&str; 5] = [
    "package.json",
    "bunfig.toml",
    "tsconfig.json",
    "bun.lock",
    "bun.lockb",
];

/// A removed test of a whole journey can run much code, so each of the two rounds plants no new fault after this time.
const ROUND: Duration = Duration::from_secs(30);

type Paths = BTreeSet<String>;
pub(crate) type Lines = BTreeMap<String, BTreeSet<u32>>;
type Caught = Vec<(String, Fault, Case)>;
type Over = BTreeMap<String, Vec<u8>>;

pub fn judge(root: &Path, base: &str, bun: &work::Tool) -> Result<Outcome, CheckError> {
    Ok(judge_loaded(&work::load(root, base)?, bun)?.outcome)
}

/// Changed lines of one file that lie one below the other.
pub(crate) type Block = (String, BTreeSet<u32>);

pub(crate) fn blocks(changes: impl IntoIterator<Item = (String, Vec<u32>)>) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    for (path, lines) in changes {
        for line in lines.into_iter().collect::<BTreeSet<u32>>() {
            match blocks.last_mut() {
                Some((file, block)) if *file == path && block.last() == Some(&(line - 1)) => {
                    block.insert(line);
                }
                _ => blocks.push((path.clone(), BTreeSet::from([line]))),
            }
        }
    }
    blocks
}

pub(crate) enum Broken {
    /// It must stay, for this reason.
    Found(String),
    /// It can go, and a line names it.
    Told,
    /// A new or changed test runs each changed block that it ran.
    Meant,
}

/// Whether a removed test that fails against the new code can go. `ran`, `stay` and `new` are the lines that it, the tests that stay and the new or changed tests run.
pub(crate) fn judge_broken(changed: &[Block], ran: &Lines, stay: &Lines, new: &Lines) -> Broken {
    for (file, lines) in ran {
        let by = stay.get(file);
        let is_unrun = |line: &&u32| by.is_none_or(|by| !by.contains(line));
        if let Some(line) = lines.iter().find(is_unrun) {
            return Broken::Found(format!(
                "it fails against the new code, and no test that stays runs {file}:{line}"
            ));
        }
    }
    let mut verdict = Broken::Told;
    for (file, block) in changed {
        let Some(line) = ran.get(file).and_then(|by| by.intersection(block).next()) else {
            continue;
        };
        if new.get(file).is_none_or(|by| by.is_disjoint(block)) {
            return Broken::Found(format!(
                "it fails against the new code, and no new or changed test runs the changed line {file}:{line}"
            ));
        }
        verdict = Broken::Meant;
    }
    verdict
}

pub(crate) struct Told {
    pub(crate) outcome: Outcome,
    /// How many faults were not asked about.
    pub(crate) left: usize,
    /// The removed cases that fail against the new code and ran no changed line.
    pub(crate) broken: Vec<String>,
}

impl Told {
    fn only(outcome: Outcome) -> Told {
        Told {
            outcome,
            left: 0,
            broken: Vec::new(),
        }
    }
}

pub(crate) fn judge_loaded(loaded: &work::Loaded, bun: &work::Tool) -> Result<Told, CheckError> {
    if !loaded.has_package {
        return Ok(Told::only(Outcome::Pass));
    }
    let (removed, written) = removed(loaded)?;
    if removed.is_empty() {
        return Ok(Told::only(Outcome::Pass));
    }
    let units = removed.iter().map(|case| case.file.as_str()).collect();
    planted_run::with_copy(loaded, bun, &units, |bench| {
        let folder = TempFolder::create("hard-eng-removed")?;
        let checkout =
            DetachedCheckout::new(&loaded.root, &folder.path().join("tree"), &loaded.base)?;
        let old = checkout.path().join(git::prefix(&loaded.root)?);
        let base_files: Paths = loaded.base_files.iter().cloned().collect();
        let base = graph::script_edges(&old, &base_files);
        let dropped = gone::dropped(&old, &loaded.base_packages, loaded);
        let mut judge = Judge::new(loaded, bench, base, dropped)?;
        judge.written = written;
        judge.judge(&removed, bun)
    })
}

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
    support: Paths,
    beside: Over,
    findings: BTreeMap<(String, u32), String>,
    clean: BTreeMap<Paths, Clean>,
    /// The old places of the code files that moved.
    moved: Paths,
    dropped: Dropped,
    /// The cases that the change writes or changes.
    written: Written,
    broken: Vec<String>,
    left: usize,
}

struct Unjudged(String);

impl<'a> Judge<'a> {
    fn new(
        loaded: &'a work::Loaded,
        bench: &'a Bench<'a>,
        base: Edges,
        dropped: Dropped,
    ) -> Result<Self, CheckError> {
        let moved: BTreeMap<String, String> = git::renames(&bench.root, &loaded.base, "HEAD")?
            .into_iter()
            .filter(|(old, _)| !bench.files().contains(old) && is_code(old))
            .collect();
        let support = support(loaded, bench.files(), &base);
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
        for (old, new) in &moved {
            if let Some(shim) = shim(old, new, bench.text(new).as_deref()) {
                beside.insert(old.clone(), shim.into_bytes());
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
            moved: moved.into_keys().collect(),
            dropped,
            written: Written::new(),
            broken: Vec::new(),
            left: 0,
        })
    }

    fn judge(mut self, removed: &[Case], bun: &work::Tool) -> Result<Told, CheckError> {
        let outcome = self.verdict(removed, bun)?;
        if let Some(Unjudged(why)) = outcome {
            return Ok(Told::only(Outcome::Invalid(format!("{RULE}: {why}"))));
        }
        if self.findings.is_empty() {
            return Ok(Told {
                outcome: Outcome::Pass,
                left: self.left,
                broken: self.broken,
            });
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
        Ok(Told {
            outcome: Outcome::Findings {
                count: locations.len(),
                locations,
            },
            left: self.left,
            broken: self.broken,
        })
    }

    fn find(&mut self, case: &Case, message: &str) {
        self.findings
            .entry((case.file.clone(), case.line))
            .or_insert_with(|| format!("{}: {message}", case.title));
    }

    fn verdict(
        &mut self,
        removed: &[Case],
        bun: &work::Tool,
    ) -> Result<Option<Unjudged>, CheckError> {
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
            if tested.stopped {
                for case in &wanted.cases {
                    self.find(case, ENDLESS);
                }
                continue;
            }
            let loaded = tested
                .cases
                .iter()
                .any(|case| case.name != "(unhandled error)");
            if !loaded || tested.unread.is_some() {
                if self.reads_changed_text(file)? {
                    self.tell(&wanted.cases);
                } else if !self.imports_are_gone(file)? {
                    for case in &wanted.cases {
                        self.find(case, "its test file of the base gives no result against the new code, although no code that it imports changed");
                    }
                } else if self.is_of_moved_code(file) {
                    self.tell(&wanted.cases);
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
                if ran.stopped || ran.unread.is_some() {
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
        if let Some(why) = self.still_run(&failing, bun)? {
            return Ok(Some(why));
        }
        self.still_caught(&passing)
    }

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
            .over(&over, || self.bench.run(&tests, Limit::UNKNOWN, false))
    }

    /// Whether the test, or code that it imports, names a changed file that is no code, such as a workflow that it reads as text.
    fn reads_changed_text(&self, file: &str) -> Result<bool, CheckError> {
        let changes = self
            .loaded
            .changes
            .iter()
            .map(|change| change.path.as_str());
        let texts: Vec<&str> = changes
            .filter(|path| !crate::tsc::is_source(path) && !work::has_modules_folder(path))
            .collect();
        if texts.is_empty() {
            return Ok(false);
        }
        let used = self.base.sources(Paths::from([file.to_owned()]));
        let used: Vec<&str> = used.iter().map(String::as_str).collect();
        let sources = git::bytes_at(&self.loaded.root, &self.loaded.base, &used)?;
        let names = |source: Vec<u8>| {
            String::from_utf8(source)
                .is_ok_and(|source| texts.iter().any(|text| verify::tells(&source, text)))
        };
        Ok(sources.into_iter().any(names))
    }

    /// Also when an import of the file cannot be read and some code moved.
    fn is_of_moved_code(&self, file: &str) -> bool {
        let used = self.base.sources(Paths::from([file.to_owned()]));
        let is_unread = !used.is_disjoint(&self.base.unknown);
        !used.is_disjoint(&self.moved) || is_unread && !self.moved.is_empty()
    }

    fn imports_are_gone(&self, file: &str) -> Result<bool, CheckError> {
        let used = self.base.sources(Paths::from([file.to_owned()]));
        if !self.dropped.is_empty() {
            let used: Vec<&str> = used.iter().map(String::as_str).collect();
            let texts = git::bytes_at(&self.loaded.root, &self.loaded.base, &used)?;
            for (path, bytes) in used.into_iter().zip(texts) {
                let package = graph::owner(self.loaded.base_packages.iter(), path);
                let names = self.dropped.get(package.map_or("", String::as_str));
                if let (Some(names), Ok(text)) = (names, String::from_utf8(bytes))
                    && gone::names(&text, names)
                {
                    return Ok(true);
                }
            }
        }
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
        let is_deleted = |change: &git::Change| change.deleted && is_code(&change.path);
        Ok(gone || unread && self.loaded.changes.iter().any(is_deleted))
    }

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

    fn still_run(
        &mut self,
        failing: &[(Vec<Case>, Lines)],
        bun: &work::Tool,
    ) -> Result<Option<Unjudged>, CheckError> {
        if failing.iter().all(|(_, ran)| ran.is_empty()) {
            self.tell(failing.iter().flat_map(|(cases, _)| cases));
            return Ok(None);
        }
        let all = self.bench.tests();
        if let Some(why) = self.asked(&all)? {
            return Ok(Some(why));
        }
        let Some(stay) = self.clean.get(&all) else {
            return Ok(None);
        };
        let changed = self.changed(bun)?;
        let new = self.new_run()?;
        let (mut found, mut told) = (Vec::new(), Vec::new());
        for (cases, ran) in failing {
            match judge_broken(&changed, ran, &stay.tested.lines, &new) {
                Broken::Found(message) => {
                    found.extend(cases.iter().map(|case| (case.clone(), message.clone())));
                }
                Broken::Told => told.extend(cases),
                Broken::Meant => {}
            }
        }
        self.tell(told);
        for (case, message) in found {
            self.find(&case, &message);
        }
        Ok(None)
    }

    fn tell<'c>(&mut self, cases: impl IntoIterator<Item = &'c Case>) {
        let place = |case: &Case| format!("{}:{} {}", case.file, case.line, case.title);
        self.broken.extend(cases.into_iter().map(place));
    }

    /// The changed blocks without the lines of a formatter.
    fn changed(&self, bun: &work::Tool) -> Result<Vec<Block>, CheckError> {
        let all = covered::changed_source(self.loaded)?;
        let files = all.iter().map(|change| change.file.as_str()).collect();
        let changes = covered::without_format(self.loaded, bun, &files)?.unwrap_or(all);
        let lines = changes.into_iter().map(|one| (one.file, one.lines));
        Ok(blocks(lines))
    }

    /// The lines that the new and changed cases run without the others.
    fn new_run(&self) -> Result<Lines, CheckError> {
        let mut over = Over::new();
        for (file, lines) in &self.written {
            if let Some(source) = self.bench.text(file) {
                over.insert(file.clone(), only(file, &source, lines).into_bytes());
            }
        }
        if over.is_empty() {
            return Ok(Lines::new());
        }
        let tests: Paths = over.keys().cloned().collect();
        let run = || self.bench.run(&tests, Limit::NONE, false);
        Ok(self.bench.over(&over, run)?.lines)
    }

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
            Ok((caught, left)) => {
                self.left += left;
                caught
            }
            Err(why) => return Ok(Some(why)),
        };
        let started = Instant::now();
        for (number, (file, fault, case)) in caught.into_iter().enumerate() {
            if number > 0 && started.elapsed() > ROUND {
                self.left += 1;
                continue;
            }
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

    fn caught(
        &self,
        passing: &[Wanted],
        tests: &Paths,
    ) -> Result<Result<(Caught, usize), Unjudged>, CheckError> {
        let unjudged = |why: &str| {
            Ok(Err(Unjudged(format!(
                "the removed tests prove nothing when they run without the others: {why}"
            ))))
        };
        let clean = match self.bench.clean(tests)? {
            Ok(clean) => clean,
            Err(why) => return unjudged(&why),
        };
        let mut all = Vec::new();
        for (file, lines) in self.production(&clean.tested.lines) {
            let source = self.bench.text(&file);
            let Some(Ok(faults)) = source.map(|source| planted::faults(&file, &source, &lines))
            else {
                return unjudged(&format!("{file} does not parse"));
            };
            all.extend(faults.into_iter().map(|fault| (file.clone(), fault)));
        }
        let mut found = Vec::new();
        let mut left = all.len();
        let started = Instant::now();
        for (file, fault) in planted::in_turns(all).into_iter().take(planted::CAP) {
            if started.elapsed() > ROUND {
                break;
            }
            left -= 1;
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
                        found.push((file, fault, case.clone()));
                    }
                }
            }
        }
        if self.bench.clean(tests)?.is_err() {
            return unjudged("they fail after the faults also without one");
        }
        Ok(Ok((found, left)))
    }
}
