use crate::covered;
use crate::git::{self, DetachedCheckout};
mod cases;
mod form;
mod gone;
mod unstarted;

use crate::graph::{self, Edges};
use crate::planted::{self, Fault};
use crate::planted_run::{self, Bench, Clean, Limit, Tested, Verdict};
use crate::report::{Location, Outcome};
use crate::verify::{self, is_test_file};
use crate::work::{self, CheckError, TempFolder};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

pub(crate) use cases::Reported;
use cases::{Case, Written, only, removed};
pub(crate) use gone::exported_names;
use gone::{Arrived, Dropped, is_code, shim, support, without_gone_imports};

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
    Ok(judge_loaded(&work::load(root, base)?, bun, None)?.outcome)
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
    /// The removed cases that did not start against the new code, because a step before them fails.
    pub(crate) unstarted: Vec<String>,
    /// The removed cases behind a step that fails before it runs a line of the project.
    pub(crate) unproven: Vec<String>,
    /// The removed cases whose file does not load against the new code.
    pub(crate) unloaded: Vec<String>,
    /// The changed test files whose old text cannot be read.
    pub(crate) unread: Vec<String>,
    /// The tests that stay and that only Deno can run.
    pub(crate) left_to_deno: Vec<String>,
}

impl Told {
    fn only(outcome: Outcome) -> Told {
        Told {
            outcome,
            left: 0,
            broken: Vec::new(),
            unstarted: Vec::new(),
            unproven: Vec::new(),
            unloaded: Vec::new(),
            unread: Vec::new(),
            left_to_deno: Vec::new(),
        }
    }
}

/// `reported`: what the run of the tests reports, when there was one.
pub(crate) fn judge_loaded(
    loaded: &work::Loaded,
    bun: &work::Tool,
    reported: Option<&Reported>,
) -> Result<Told, CheckError> {
    if !loaded.has_package {
        return Ok(Told::only(Outcome::Pass));
    }
    let cases::Removed {
        cases: removed,
        written,
        unread,
    } = removed(loaded, reported)?;
    if removed.is_empty() {
        return Ok(Told {
            unread,
            ..Told::only(Outcome::Pass)
        });
    }
    let units = removed.iter().map(|case| case.file.as_str()).collect();
    let told = planted_run::with_copy(loaded, bun, &units, |bench| {
        let folder = TempFolder::create("hard-eng-removed")?;
        let checkout =
            DetachedCheckout::new(&loaded.root, &folder.path().join("tree"), &loaded.base)?;
        let old = checkout.path().join(git::prefix(&loaded.root)?);
        let base_files: Paths = loaded.base_files.iter().cloned().collect();
        let base = graph::script_edges(&old, &base_files, &loaded.separate);
        let dropped = gone::dropped(&old, &loaded.base_packages, loaded);
        let mut judge = Judge::new(loaded, bench, base, dropped)?;
        judge.written = written;
        judge.judge(&removed, bun)
    })?;
    if !matches!(told.outcome, Outcome::Pass) && loaded.undone().is_some() {
        return Ok(Told {
            unread,
            ..Told::only(Outcome::Pass)
        });
    }
    Ok(Told { unread, ..told })
}

fn place(case: &Case) -> String {
    format!("{}:{} {}", case.file, case.line, case.title)
}

/// The old line of each line that the change did not write.
fn same_lines(old: &str, new: &str) -> BTreeMap<u32, u32> {
    let kept = |text: &str, changed: BTreeSet<u32>| {
        let count = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
        (1..=count).filter(move |line| !changed.contains(line))
    };
    let olds = kept(old, git::inserted_lines(new, old));
    kept(new, git::inserted_lines(old, new)).zip(olds).collect()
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
    /// The files that `preload` loads before each test, and that no code of the project uses.
    set_up: Paths,
    findings: BTreeMap<(String, u32), String>,
    clean: BTreeMap<Paths, Clean>,
    /// The sets of tests that ran with a fault.
    faulted: BTreeSet<Paths>,
    /// The old places of the code files that moved.
    moved: Paths,
    dropped: Dropped,
    /// The cases that the change writes or changes.
    written: Written,
    /// The names that moved to another module.
    arrived: Arrived,
    broken: Vec<String>,
    unstarted: Vec<String>,
    unproven: Vec<String>,
    unloaded: Vec<String>,
    left: usize,
    /// The time of the first tests that did not catch a fault. All others were asked too then.
    asked_twice: Duration,
}

/// Removed cases of one file that fail against the new code, with the lines that they ran there.
struct Failing {
    file: String,
    cases: Vec<Case>,
    ran: Lines,
    /// For cases that did not start: the new lines in the place of each old line that they ran at the base and that the change
    /// wrote anew.
    instead: Vec<unstarted::Instead>,
    has_started: bool,
}

/// A round with the time of the first tests that caught nothing, at most as long again.
fn round(asked_twice: Duration) -> Duration {
    ROUND + asked_twice.min(ROUND)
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
        let is_beside = |file: &&str| {
            let name = file.rsplit('/').next().unwrap_or(file);
            let is_data = !crate::tsc::is_source(file)
                && !SETTINGS.contains(&name)
                && !bench.files().contains(*file);
            is_data || support.contains(*file)
        };
        let old: Vec<&str> = loaded.base_files.iter().map(String::as_str).collect();
        let old: Vec<&str> = old.into_iter().filter(is_beside).collect();
        let texts = git::bytes_at(&loaded.root, &loaded.base, &old)?;
        let names = old.into_iter().map(str::to_owned);
        let mut beside: Over = names.zip(texts).collect();
        for (old, new) in &moved {
            if let Some(shim) = shim(old, new, bench.text(new).as_deref()) {
                beside.insert(old.clone(), shim.into_bytes());
            }
        }
        let changed = loaded.changes.iter().map(|change| change.path.as_str());
        let before = |file: &str| loaded.base_text(file);
        let code = changed.filter(|file| !support.contains(*file));
        let arrived = gone::arrived(bench.files(), code, &before, &|file| bench.text(file));
        let head = bench.edges();
        let folders = loaded.head_packages.iter().map(String::as_str);
        let set_up: Paths = folders
            .chain([""])
            .filter_map(|folder| crate::key::preloads(&loaded.root, folder).ok())
            .flatten()
            .filter(|file| {
                let mut users = head.imports.iter().filter(|(_, to)| to == file);
                users.all(|(from, _)| is_test_file(from))
            })
            .collect();
        Ok(Judge {
            loaded,
            bench,
            head,
            base,
            support,
            beside,
            set_up,
            findings: BTreeMap::new(),
            clean: BTreeMap::new(),
            faulted: BTreeSet::new(),
            moved: moved.into_keys().collect(),
            dropped,
            written: Written::new(),
            arrived,
            broken: Vec::new(),
            unstarted: Vec::new(),
            unproven: Vec::new(),
            unloaded: Vec::new(),
            left: 0,
            asked_twice: Duration::ZERO,
        })
    }

    fn judge(mut self, removed: &[Case], bun: &work::Tool) -> Result<Told, CheckError> {
        let outcome = self.verdict(removed, bun)?;
        if let Some(Unjudged(why)) = outcome {
            return Ok(Told::only(Outcome::Invalid(format!("{RULE}: {why}"))));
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
            outcome: Outcome::of(locations),
            left: self.left,
            broken: self.broken,
            unstarted: self.unstarted,
            unproven: self.unproven,
            unloaded: self.unloaded,
            unread: Vec::new(),
            left_to_deno: self.bench.left_to_deno(),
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
                if self.reads_changed_text(file)? || self.deno_imports_changed(file)? {
                    self.unloaded.extend(wanted.cases.iter().map(place));
                } else if !self.imports_are_gone(file)? {
                    for case in &wanted.cases {
                        self.find(case, "its test file of the base gives no result against the new code, although no code that it imports changed");
                    }
                } else if self.is_of_moved_code(file) {
                    self.unloaded.extend(wanted.cases.iter().map(place));
                }
                continue;
            }
            let failed: BTreeSet<u32> = tested
                .failed()
                .filter_map(|case| wanted.case_on(case.line).map(|one| one.line))
                .collect();
            let (broken, mut kept): (Vec<Case>, Vec<Case>) = wanted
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
                    failing.push(Failing {
                        file: wanted.file.clone(),
                        cases: broken,
                        ran: self.production(&ran.lines),
                        instead: Vec::new(),
                        has_started: true,
                    });
                }
            }
            match self.behind_a_step(&wanted, &tested, &mut kept)? {
                Ok(one) => failing.extend(one),
                Err(why) => return Ok(Some(why)),
            }
            // With no line of the project, no fault can be planted for them.
            if !kept.is_empty() && self.runs_code(file, &tested.lines) {
                passing.push(Wanted {
                    cases: kept,
                    ..wanted
                });
            }
        }
        if let Some(why) = self.still_run(failing, bun)? {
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
        let (source, gone) = without_gone_imports(&universe, &read, file, &source, &self.arrived);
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

    fn base_files(
        &self,
        file: &str,
        source: &str,
        lines: &BTreeSet<u32>,
    ) -> Result<Over, CheckError> {
        let mut over = self.beside.clone();
        over.insert(file.to_owned(), only(file, source, lines).into_bytes());
        let (folder, name) = file.rsplit_once('/').unwrap_or(("", file));
        let snapshot = graph::join(folder, &format!("__snapshots__/{name}.snap"));
        if self.loaded.base_files.contains(&snapshot) {
            let bytes = git::blob_at(&self.loaded.root, &self.loaded.base, &snapshot)?;
            over.insert(snapshot, bytes);
        }
        Ok(over)
    }

    fn base_run(&self, wanted: &Wanted, lines: &BTreeSet<u32>) -> Result<Tested, CheckError> {
        let over = self.base_files(&wanted.file, &wanted.source, lines)?;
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

    /// Bun cannot load a test of Deno, so its relative imports are read from its text. Imports of those files are not followed.
    fn deno_imports_changed(&self, file: &str) -> Result<bool, CheckError> {
        if !crate::languages::deno::is_of_deno(&self.loaded.root, file) {
            return Ok(false);
        }
        let bytes = git::blob_at(&self.loaded.root, &self.loaded.base, file)?;
        let Some(imported) = String::from_utf8(bytes)
            .ok()
            .and_then(|source| graph::relative_imports(file, &source))
        else {
            return Ok(false);
        };
        let is_code = |path: &str| !is_test_file(path) && !self.support.contains(path);
        Ok(self
            .loaded
            .changes
            .iter()
            .any(|change| is_code(&change.path) && imported.contains(&change.path)))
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

    /// A file of `preload` runs before each test. It counts only for a test that imports it.
    fn runs_code(&self, file: &str, lines: &Lines) -> bool {
        let used = self.base.sources(Paths::from([file.to_owned()]));
        let is_open = !used.is_disjoint(&self.base.unknown);
        let ran = self.production(lines);
        ran.keys()
            .any(|ran| is_open || used.contains(ran) || !self.set_up.contains(ran))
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
            match self.bench.clean_of_staying(tests)? {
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

    /// The test files that the change writes, and these.
    fn near<'f>(&self, files: impl Iterator<Item = &'f str>) -> Paths {
        let written = self.written.keys().cloned();
        written.chain(files.map(str::to_owned)).collect()
    }

    fn lines_of(&self, tests: &Paths) -> Lines {
        let clean = self.clean.get(tests);
        clean
            .map(|clean| clean.tested.lines.clone())
            .unwrap_or_default()
    }

    /// Whether the few tests in the files of `near` catch the fault.
    fn caught_near(&mut self, file: &str, fault: &Fault, near: &Paths) -> Result<bool, CheckError> {
        let all = self.bench.reaching(&self.head, file);
        let near: Paths = near.intersection(&all).cloned().collect();
        // Tests that pass only beside the others are asked with them.
        if near.is_empty() || near.len() == all.len() || self.asked(&near)?.is_some() {
            return Ok(false);
        }
        self.faulted.insert(near.clone());
        let Some(clean) = self.clean.get(&near) else {
            return Ok(false);
        };
        let started = Instant::now();
        let is_caught = self.bench.planted(file, fault, clean)?.0 == Verdict::Killed;
        if !is_caught {
            self.asked_twice += started.elapsed();
        }
        Ok(is_caught)
    }

    /// What the tests that stay say about a fault. Those in the files of `near` come first, because the others can be all tests of the project.
    fn asked_about(
        &mut self,
        file: &str,
        fault: &Fault,
        near: &Paths,
    ) -> Result<Result<Verdict, Unjudged>, CheckError> {
        let all = self.bench.reaching(&self.head, file);
        if self.caught_near(file, fault, near)? {
            return Ok(Ok(Verdict::Killed));
        }
        if let Some(why) = self.asked(&all)? {
            return Ok(Err(why));
        }
        let Some(clean) = self.clean.get(&all) else {
            return Ok(Ok(Verdict::NotJudged("no run without a fault".to_owned())));
        };
        self.faulted.insert(all.clone());
        Ok(Ok(self.bench.planted(file, fault, clean)?.0))
    }

    fn still_run(
        &mut self,
        failing: Vec<Failing>,
        bun: &work::Tool,
    ) -> Result<Option<Unjudged>, CheckError> {
        let has_none = |one: &Failing| one.ran.is_empty() && one.instead.is_empty();
        if failing.iter().all(has_none) {
            self.tell(&failing);
            return Ok(None);
        }
        // No other test can run a line that the cases ran.
        let ran: Paths = failing
            .iter()
            .flat_map(|one| {
                one.ran
                    .keys()
                    .chain(one.instead.iter().map(|new| &new.file))
            })
            .cloned()
            .collect();
        let reaching = |file: &String| self.bench.reaching(&self.head, file);
        let all: Paths = ran.iter().flat_map(reaching).collect();
        // The changed test files are few, and what they run the whole set runs too.
        let near: Paths = self.near(failing.iter().map(|one| one.file.as_str()));
        let near: Paths = near.intersection(&all).cloned().collect();
        let mut stay = Lines::new();
        if !near.is_empty() && self.asked(&near)?.is_none() {
            stay = self.lines_of(&near);
        }
        let is_run = |one: &Failing| {
            let mut ran = one.ran.iter();
            ran.all(|(file, lines)| stay.get(file).is_some_and(|by| lines.is_subset(by)))
                && one.instead.is_empty()
        };
        if !failing.iter().all(is_run) {
            if let Some(why) = self.asked(&all)? {
                return Ok(Some(why));
            }
            stay = self.lines_of(&all);
        }
        let changed = self.changed(bun)?;
        let new = self.new_run()?;
        for mut one in failing {
            self.leave_new_ways(&mut one, &stay)?;
            one.ask_instead(self.bench, &stay);
            let message = match judge_broken(&changed, &one.ran, &stay, &new) {
                Broken::Found(message) => Some(message),
                Broken::Told => {
                    if one.has_started {
                        self.tell([&one]);
                    }
                    None
                }
                Broken::Meant => match self.unnoticed(&changed, &one.ran)? {
                    Ok(message) => message,
                    Err(why) => return Ok(Some(why)),
                },
            };
            let message = message.map(|message| self.with_deno(one.in_words(message)));
            if message.is_none() && !one.has_started {
                self.tell([&one]);
            }
            for (case, message) in one.cases.iter().zip(message.iter().cycle()) {
                self.find(case, message);
            }
        }
        Ok(None)
    }

    /// Takes out each old line that no test that stays runs and that the cases did not run at the base either. The change sends them there, so nothing is lost with them.
    fn leave_new_ways(&self, one: &mut Failing, stay: &Lines) -> Result<(), CheckError> {
        let mut open = Lines::new();
        for (file, lines) in &one.ran {
            let by = stay.get(file);
            let is_unrun = |line: &u32| by.is_none_or(|by| !by.contains(line));
            let lines: BTreeSet<u32> = lines.iter().copied().filter(is_unrun).collect();
            if !lines.is_empty() && self.loaded.base_files.contains(file) {
                open.insert(file.clone(), lines);
            }
        }
        if open.is_empty() {
            return Ok(());
        }
        let Some(before) = self.run_at_base(one)? else {
            return Ok(());
        };
        for (file, lines) in open {
            let old = git::blob_at(&self.loaded.root, &self.loaded.base, &file)?;
            let (Ok(old), Some(new)) = (String::from_utf8(old), self.bench.text(&file)) else {
                continue;
            };
            let places = match one.has_started {
                true => same_lines(&old, &new),
                false => same_lines(&unstarted::trimmed(&old), &unstarted::trimmed(&new)),
            };
            let ran = before.get(&file);
            let is_new_way = |line: &u32| {
                let place = places.get(line);
                place.is_some_and(|old| ran.is_none_or(|ran| !ran.contains(old)))
            };
            if let Some(asked) = one.ran.get_mut(&file) {
                asked.retain(|line| !lines.contains(line) || !is_new_way(line));
            }
        }
        Ok(())
    }

    /// The lines that the cases ran at the base. `None`: they do not pass in the copy with the old code.
    fn run_at_base(&self, one: &Failing) -> Result<Option<Lines>, CheckError> {
        let at_base = |file: &str| git::blob_at(&self.loaded.root, &self.loaded.base, file);
        let Ok(source) = String::from_utf8(at_base(&one.file)?) else {
            return Ok(None);
        };
        let lines: BTreeSet<u32> = one.cases.iter().map(|case| case.line).collect();
        let mut over = self.base_files(&one.file, &source, &lines)?;
        let is_old = |file: &&str| {
            let name = file.rsplit('/').next().unwrap_or(file);
            // A step can read a data file that the change edits.
            let is_data = !one.has_started && !SETTINGS.contains(&name);
            (is_code(file) || is_data && !crate::tsc::is_source(file))
                && self.loaded.base_files.contains(&(*file).to_owned())
        };
        let changes = self.loaded.changes.iter();
        let olds: Vec<&str> = changes
            .map(|change| change.path.as_str())
            .filter(is_old)
            .collect();
        let texts = git::bytes_at(&self.loaded.root, &self.loaded.base, &olds)?;
        over.extend(olds.into_iter().map(str::to_owned).zip(texts));
        let tests = Paths::from([one.file.clone()]);
        let run = || self.bench.run(&tests, Limit::UNKNOWN, false);
        let tested = self.bench.over(&over, run)?;
        let passed = !tested.stopped
            && tested.unread.is_none()
            && !tested.cases.is_empty()
            && tested.failed().next().is_none();
        Ok(passed.then_some(tested.lines))
    }

    /// A new test that runs the changed lines and checks nothing takes the place of no other one.
    fn unnoticed(
        &mut self,
        changed: &[Block],
        ran: &Lines,
    ) -> Result<Result<Option<String>, Unjudged>, CheckError> {
        let mut all = Vec::new();
        for (file, block) in changed {
            let lines = ran.get(file).into_iter().flatten().copied();
            let lines: BTreeSet<u32> = lines.filter(|line| block.contains(line)).collect();
            let text = self.bench.text(file);
            let faults = text.and_then(|text| planted::faults(file, &text, &lines).ok());
            let faults = faults.into_iter().flatten();
            all.extend(faults.map(|fault| (file.clone(), fault)));
        }
        let mut first = None;
        let faults: Vec<_> = planted::in_turns(all)
            .into_iter()
            .take(planted::CAP)
            .collect();
        let near = self.near(std::iter::empty());
        let started = Instant::now();
        for (file, fault) in &faults {
            if started.elapsed() > ROUND {
                break;
            }
            if self.caught_near(file, fault, &near)? {
                return Ok(Ok(None));
            }
        }
        let started = Instant::now();
        for (file, fault) in faults {
            if first.is_some() && started.elapsed() > ROUND {
                break;
            }
            let verdict = match self.asked_about(&file, &fault, &Paths::new())? {
                Ok(verdict) => verdict,
                Err(why) => return Ok(Err(why)),
            };
            match verdict {
                Verdict::Survived if first.is_none() => {
                    let place = format!("{file}:{}:{}", fault.line, fault.column);
                    first = Some(format!("{place} {}", fault.name));
                }
                Verdict::Survived => {}
                Verdict::Killed | Verdict::NotJudged(_) => return Ok(Ok(None)),
            }
        }
        let message = "it fails against the new code, and no test notices a fault in the changed lines that it ran, such as";
        Ok(Ok(first.map(|fault| format!("{message} {fault}"))))
    }

    fn with_deno(&self, message: String) -> String {
        match self.bench.deno_not_asked() {
            Some(deno) => format!("{message}. {deno}"),
            None => message,
        }
    }

    fn tell<'c>(&mut self, all: impl IntoIterator<Item = &'c Failing>) {
        for one in all {
            let list = match one.has_started {
                true => &mut self.broken,
                false => &mut self.unstarted,
            };
            list.extend(one.cases.iter().map(place));
        }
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
            over.extend(self.base_files(&wanted.file, &wanted.source, &wanted.lines())?);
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
        self.asked_twice = Duration::ZERO;
        for (number, (file, fault, case)) in caught.into_iter().enumerate() {
            if number > 0 && started.elapsed() > round(self.asked_twice) {
                self.left += 1;
                continue;
            }
            if self.findings.contains_key(&(case.file.clone(), case.line)) {
                continue;
            }
            let near = self.near([case.file.as_str()].into_iter());
            let place = format!("{file}:{}:{} {}", fault.line, fault.column, fault.name);
            let verdict = match self.asked_about(&file, &fault, &near)? {
                Ok(verdict) => verdict,
                Err(why) => return Ok(Some(why)),
            };
            match verdict {
                Verdict::Killed => {}
                Verdict::Survived => {
                    let message = format!("no test that stays catches {place}");
                    self.find(&case, &self.with_deno(message));
                }
                Verdict::NotJudged(why) => {
                    self.find(
                        &case,
                        &format!("no test that stays can be asked about {place}: {why}"),
                    );
                }
            }
        }
        for clean in self
            .faulted
            .iter()
            .filter_map(|tests| self.clean.get(tests))
        {
            if !self.bench.still_passes(clean)? {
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
            let (verdict, tested) = self.bench.planted(&file, &fault, &clean)?;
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

#[cfg(test)]
mod tests {
    use super::{Duration, ROUND, round};

    #[test]
    fn the_time_of_first_tests_that_caught_nothing_makes_a_round_longer_up_to_twice() {
        let second = Duration::from_secs(1);
        assert_eq!(round(Duration::ZERO), ROUND);
        assert_eq!(round(second), ROUND + second);
        assert_eq!(round(ROUND * 3), ROUND * 2);
    }
}
