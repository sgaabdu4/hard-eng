use crate::booking::{self, Booking, Hashing};
use crate::git::{self, TreeHasher};
use crate::graph;
use crate::jobs;
use crate::planted::{self, CAP, Fault};
use crate::prepared::{Copies, Prepared};
use crate::report::{self, CaseEnd, Ended};
use crate::verify::{self, BUN_FLAGS, is_test_file};
use crate::work::{self, CheckError, TempFolder, io};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const LEAST_LIMIT: Duration = Duration::from_secs(10);
/// 1 GiB in KiB.
const LEAST_MEMORY: u64 = 1024 * 1024;
/// Where Bun puts an error of a file that it could not load.
const NO_CASE: &str = "(unhandled error)";
pub(crate) const DENO_NOT_ASKED: &str = "The tests that only Deno can run were not asked";
const UNHEARD: &str = "Bun ended with an error and its report names no failed test";

pub(crate) struct Bench<'a> {
    prepared: Prepared,
    pub(crate) root: PathBuf,
    loaded: work::Loaded,
    bun: &'a work::Tool,
    lease: &'a Booking<'a>,
    reports: TempFolder,
    /// The project has more ignored source files than a copy gets.
    is_partial: bool,
    /// Which tests Playwright runs is read from the text of each one, so they are looked up one time.
    tests: OnceCell<BTreeSet<String>>,
    /// The tests that Deno runs and that Bun could not load, so they are not asked.
    unloaded: RefCell<BTreeSet<String>>,
    /// Dropped after the copy, so a signal ends the program only when the copy is removed.
    _cleanup: Hashing,
}

#[derive(Default)]
pub(crate) struct Tested {
    pub(crate) cases: Vec<Ended>,
    pub(crate) lines: BTreeMap<String, BTreeSet<u32>>,
    pub(crate) stopped: bool,
    peak: u64,
    pub(crate) unread: Option<String>,
    /// Bun ended before it wrote a report of its cases.
    is_cut: bool,
    failed_start: bool,
}

impl Tested {
    pub(crate) fn failed(&self) -> impl Iterator<Item = &Ended> {
        self.cases
            .iter()
            .filter(|case| matches!(case.end, CaseEnd::Failed(_)))
    }

    fn names(&self) -> Vec<(Option<&str>, &str)> {
        let mut names: Vec<_> = self
            .cases
            .iter()
            .map(|case| (case.file.as_deref(), case.name.as_str()))
            .collect();
        names.sort_unstable();
        names
    }

    fn fault(&self) -> Option<String> {
        if let Some(why) = &self.unread {
            return Some(format!("the tests give no report without a fault: {why}"));
        }
        if let Some(case) = self.failed().next() {
            let file = case.file.as_deref().unwrap_or("a test file");
            return Some(format!(
                "the tests do not pass without a fault: {file}: {}",
                case.name
            ));
        }
        self.failed_start
            .then(|| format!("the tests do not pass without a fault: {UNHEARD}"))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Limit {
    time: Option<Duration>,
    memory: u64,
}

impl Limit {
    pub(crate) const NONE: Limit = Limit {
        time: None,
        memory: u64::MAX,
    };

    /// For tests that may never end against the new code, with no run before them to measure. A test file of a project
    /// has no more than this time either.
    pub(crate) const UNKNOWN: Limit = Limit {
        time: Some(Duration::from_secs(60)),
        memory: 3 * LEAST_MEMORY,
    };
}

pub(crate) struct Clean {
    pub(crate) tested: Tested,
    tests: BTreeSet<String>,
    limit: Limit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    Killed,
    Survived,
    NotJudged(String),
}

pub(crate) fn with_copy<T>(
    loaded: &work::Loaded,
    bun: &work::Tool,
    units: &BTreeSet<&str>,
    work: impl FnOnce(&Bench<'_>) -> Result<T, CheckError>,
) -> Result<T, CheckError> {
    booking::run(&loaded.root, jobs::TEST, units, |lease| {
        lease.partial();
        let cleanup = Hashing::begin().map_err(io)?;
        let root = &loaded.root;
        let tree = TreeHasher::new(root).hash()?;
        let commit = git::unnamed_commit(root, &tree, None)?;
        let program = bun.fresh_path()?;
        let prepared = Prepared::new(root, &commit, &program, |install| lease.output(install))?;
        // Git ignores the code that a generator writes, and tests import it.
        let copies = Copies::read(root, &BTreeSet::from([commit.as_str()]))?;
        copies.write(prepared.root())?;
        let root = fs::canonicalize(prepared.root()).map_err(io)?;
        let loaded = work::load(&root, &commit)?;
        work(&Bench {
            prepared,
            root,
            loaded,
            bun,
            lease,
            is_partial: copies.none_because.is_some(),
            tests: OnceCell::new(),
            unloaded: RefCell::default(),
            reports: TempFolder::create("hard-eng-faults")?,
            _cleanup: cleanup,
        })
    })
}

impl Bench<'_> {
    pub(crate) fn files(&self) -> &BTreeSet<String> {
        &self.loaded.listed
    }

    pub(crate) fn is_generated(&self, file: &str) -> bool {
        self.text(file)
            .is_some_and(|text| crate::rules::is_generated(file, &text))
    }

    pub(crate) fn over<T>(
        &self,
        files: &BTreeMap<String, Vec<u8>>,
        work: impl FnOnce() -> Result<T, CheckError>,
    ) -> Result<T, CheckError> {
        let mut before = Vec::new();
        for (file, bytes) in files {
            let Some(path) = self.place(file) else {
                continue;
            };
            let held = match fs::read(&path) {
                Ok(held) => Some(held),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(io(error)),
            };
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder).map_err(io)?;
            }
            fs::write(&path, bytes).map_err(io)?;
            before.push((path, held));
        }
        let done = work();
        for (path, held) in before {
            match held {
                Some(bytes) => fs::write(path, bytes).map_err(io)?,
                None => fs::remove_file(path).map_err(io)?,
            }
        }
        done
    }

    /// Where a file of the base goes in the copy. `None`: the new code has a folder there, or a file or a link on the way.
    fn place(&self, file: &str) -> Option<PathBuf> {
        let mut path = self.root.clone();
        let mut parts = std::path::Path::new(file).components().peekable();
        while let Some(part) = parts.next() {
            let std::path::Component::Normal(name) = part else {
                return None;
            };
            path.push(name);
            let Ok(found) = fs::symlink_metadata(&path) else {
                continue;
            };
            let is_right = if parts.peek().is_some() {
                found.is_dir()
            } else {
                found.is_file()
            };
            if !is_right {
                return None;
            }
        }
        Some(path)
    }

    pub(crate) fn text(&self, file: &str) -> Option<String> {
        git::project_text(self.prepared.root(), file)
    }

    pub(crate) fn tests(&self) -> &BTreeSet<String> {
        self.tests.get_or_init(|| self.all_tests())
    }

    fn all_tests(&self) -> BTreeSet<String> {
        let played = self
            .loaded
            .played(self.loaded.listed.iter().filter(|file| is_test_file(file)));
        self.loaded
            .listed
            .iter()
            .filter(|file| {
                is_test_file(file)
                    && !work::has_modules_folder(file)
                    && graph::owner(self.loaded.head_packages.iter(), file)
                        .is_some_and(|package| !work::has_dot_folder(package, file))
                    && !played.contains(*file)
                    && git::is_project_file(&self.root, file)
            })
            .cloned()
            .collect()
    }

    /// When no import leads to `file`, a test can still reach it, so each test is asked.
    pub(crate) fn reaching(&self, edges: &graph::Edges, file: &str) -> BTreeSet<String> {
        let mut targets = edges.unknown.clone();
        targets.insert(file.to_owned());
        let tests = self.tests();
        let found: BTreeSet<String> = edges
            .consumers(targets)
            .intersection(tests)
            .cloned()
            .collect();
        if found.is_empty() {
            tests.clone()
        } else {
            found
        }
    }

    pub(crate) fn edges(&self) -> graph::Edges {
        graph::script_edges(&self.root, &self.loaded.listed)
    }

    pub(crate) fn run(
        &self,
        tests: &BTreeSet<String>,
        limit: Limit,
        bail: bool,
    ) -> Result<Tested, CheckError> {
        let mut tested = Tested::default();
        let started = Instant::now();
        for (number, (folder, files)) in starts(&self.loaded, tests).into_iter().enumerate() {
            let out = self.reports.path().join(number.to_string());
            match fs::remove_dir_all(&out) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(io(error));
                }
                _ => fs::create_dir(&out).map_err(io)?,
            }
            let junit = out.join("junit.xml");
            let cwd = self.root.join(folder);
            let settings = work::test_settings_file(&self.loaded, folder, out.join("bunfig.json"))?;
            let mut command = work::tool_command(&self.bun.fresh_path()?, &cwd);
            command
                .envs(work::TEST_ENV)
                .args(BUN_FLAGS)
                .args(bail.then_some("--bail"))
                .arg(format!("--parallel={}", self.lease.workers))
                .arg(format!("--reporter-outfile={}", git::path_text(&junit)?))
                .arg(format!("--coverage-dir={}", git::path_text(&out)?));
            if let Some(file) = settings {
                command.arg(format!("--config={}", git::path_text(&file)?));
            }
            let paths: Vec<String> = files.iter().map(|file| format!("./{file}")).collect();
            command.args(work::path_args(&paths));
            let peak = Arc::default();
            let bound = booking::Bound {
                deadline: limit.time.map(|time| started + time),
                memory: limit.memory,
                peak: Arc::clone(&peak),
            };
            let output = self
                .lease
                .output_within(command, bound)
                .map_err(work::bun_error)?;
            tested.peak = tested.peak.max(peak.load(Ordering::Relaxed));
            let Some(output) = output else {
                tested.stopped = true;
                break;
            };
            tested.failed_start |= !output.status.success();
            match fs::read_to_string(&junit) {
                Ok(text) => match report::junit_ended(&text) {
                    Ok(cases) => tested.cases.extend(cases.into_iter().map(|case| {
                        Ended {
                            file: case
                                .file
                                .and_then(|file| crate::covered::project_path(folder, &file)),
                            ..case
                        }
                    })),
                    Err(why) => {
                        tested.unread = Some(why);
                        tested.is_cut = true;
                    }
                },
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    tested.unread = Some("Bun wrote no report".to_owned());
                    tested.is_cut = true;
                }
                Err(error) => return Err(io(error)),
            }
            self.add_lines(folder, &out, &mut tested)?;
            if bail && tested.failed().next().is_some() {
                break;
            }
        }
        Ok(tested)
    }

    fn add_lines(
        &self,
        folder: &str,
        out: &std::path::Path,
        tested: &mut Tested,
    ) -> Result<(), CheckError> {
        let bytes = match fs::read(out.join("lcov.info")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(io(error)),
        };
        let parts = [(folder, bytes.as_slice())];
        match report::lcov_files(&self.root, parts, &BTreeSet::new()) {
            Ok(records) => {
                for record in records {
                    if let Some(file) = record.project_path {
                        let ran = record.lines.iter().filter(|(_, hits)| *hits > 0);
                        let lines = tested.lines.entry(file).or_default();
                        lines.extend(ran.map(|(line, _)| *line));
                    }
                }
            }
            Err(report::LcovError::Invalid(why)) => tested.unread = Some(why),
            Err(report::LcovError::Missing { .. }) => {}
        }
        Ok(())
    }

    /// `Err`: why the run proves nothing, so no fault can be judged.
    pub(crate) fn clean(
        &self,
        tests: &BTreeSet<String>,
    ) -> Result<Result<Clean, String>, CheckError> {
        let started = Instant::now();
        let tested = self.run(tests, Limit::NONE, false)?;
        Ok(match tested.fault() {
            Some(why) if self.is_partial => Err(format!(
                "{why}. The copy has none of the source files that Git ignores, because they are too many"
            )),
            Some(why) => Err(why),
            None => {
                let limit = Limit {
                    time: Some(LEAST_LIMIT.max(started.elapsed() * 3)),
                    memory: LEAST_MEMORY.max(tested.peak.saturating_mul(3)),
                };
                Ok(Clean {
                    tested,
                    tests: tests.clone(),
                    limit,
                })
            }
        })
    }

    /// Whether these tests still pass without a fault. None is left out here, or one that a fault broke would be.
    pub(crate) fn still_passes(&self, clean: &Clean) -> Result<bool, CheckError> {
        Ok(self.clean(&clean.tests)?.is_ok())
    }

    /// Those of these tests that Bun cannot load, each for something that only Deno knows.
    fn only_for_deno(&self, tests: &BTreeSet<String>) -> Result<BTreeSet<String>, CheckError> {
        self.run(tests, Limit::NONE, false)?;
        let mut unloaded = BTreeSet::new();
        let mut others = BTreeSet::new();
        for (number, (folder, _)) in starts(&self.loaded, tests).into_iter().enumerate() {
            let junit = self
                .reports
                .path()
                .join(number.to_string())
                .join("junit.xml");
            let text = fs::read_to_string(junit).unwrap_or_default();
            for case in report::junit_with_unloaded(&text).unwrap_or_default() {
                let file = case
                    .file
                    .and_then(|file| crate::covered::project_path(folder, &file));
                let Some(file) = file else {
                    continue;
                };
                let is_for_deno = case.name == NO_CASE
                    && matches!((&case.end, &case.said), (CaseEnd::Failed(Some(kind)), Some(said))
                        if crate::languages::is_only_for_deno(&self.root, &file, kind, said));
                if is_for_deno {
                    unloaded.insert(file);
                } else {
                    others.insert(file);
                }
            }
        }
        Ok(&(&unloaded - &others) & tests)
    }

    /// The same for tests that stay. A test of Deno that Bun cannot load is left out, so it catches no fault.
    pub(crate) fn clean_of_staying(
        &self,
        tests: &BTreeSet<String>,
    ) -> Result<Result<Clean, String>, CheckError> {
        loop {
            let asked = tests - &*self.unloaded.borrow();
            let clean = self.clean(&asked)?;
            if clean.is_ok() {
                return Ok(clean);
            }
            let is_of_deno = |file: &&String| crate::languages::is_of_deno(&self.root, file);
            let deno: BTreeSet<String> = asked.iter().filter(is_of_deno).cloned().collect();
            if deno.is_empty() {
                return Ok(clean);
            }
            let gone = self.only_for_deno(&deno)?;
            if gone.is_empty() {
                return Ok(clean);
            }
            self.unloaded.borrow_mut().extend(gone);
        }
    }

    pub(crate) fn left_to_deno(&self) -> Vec<String> {
        self.unloaded.borrow().iter().cloned().collect()
    }

    /// What a finding adds when tests of Deno were left out.
    pub(crate) fn deno_not_asked(&self) -> Option<&'static str> {
        (!self.unloaded.borrow().is_empty()).then_some(DENO_NOT_ASKED)
    }

    pub(crate) fn planted(
        &self,
        file: &str,
        fault: &Fault,
        clean: &Clean,
    ) -> Result<(Verdict, Tested), CheckError> {
        let source = self.text(file);
        let planted = source.as_deref().and_then(|text| fault.planted(text));
        let (Some(source), Some(planted)) = (source, planted) else {
            return Err(CheckError(format!("{file} cannot be changed in the copy")));
        };
        let path = self.root.join(file);
        fs::write(&path, planted).map_err(io)?;
        let tested = self.run(&clean.tests, clean.limit, true);
        fs::write(&path, source).map_err(io)?;
        let tested = tested?;
        // The run without the fault wrote a report, so a fault that ends Bun before that is noticed.
        let is_noticed = tested.stopped || tested.is_cut || tested.failed().next().is_some();
        let verdict = if is_noticed {
            Verdict::Killed
        } else if let Some(why) = &tested.unread {
            Verdict::NotJudged(why.clone())
        } else if tested.failed_start {
            Verdict::NotJudged(UNHEARD.to_owned())
        } else if tested.names() != clean.tested.names() {
            Verdict::NotJudged("other tests ran than without a fault".to_owned())
        } else {
            Verdict::Survived
        };
        Ok((verdict, tested))
    }
}

/// The test files by the folder that they start in: a package with settings of its own, or the root.
pub(crate) fn starts<'a>(
    loaded: &'a work::Loaded,
    tests: &'a BTreeSet<String>,
) -> BTreeMap<&'a str, Vec<&'a str>> {
    let mut starts: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for file in tests {
        let inner = graph::owner(loaded.head_packages.iter(), file)
            .filter(|package| {
                let settings = format!("{package}/bunfig.toml");
                loaded.bunfigs.contains(&settings)
            })
            .and_then(|package| {
                let inner = file.strip_prefix(package.as_str())?.strip_prefix('/')?;
                Some((package.as_str(), inner))
            });
        let (folder, inner) = inner.unwrap_or(("", file));
        starts.entry(folder).or_default().push(inner);
    }
    starts
}

type Placed = Vec<(String, Fault)>;

fn changed_faults(loaded: &work::Loaded) -> Result<(Placed, Vec<String>), CheckError> {
    let packages: BTreeSet<&str> = loaded.head_packages.iter().map(String::as_str).collect();
    let added = git::added_lines_matching(&loaded.root, &loaded.base, &loaded.changes, |path| {
        crate::covered::owes(loaded, &packages, path)
    })?;
    let mut lines: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    for line in &added.lines {
        lines.entry(&line.path).or_default().insert(line.line);
    }
    let mut unread: Vec<String> = added
        .unknown
        .iter()
        .filter(|path| crate::covered::counted(&packages, path))
        .map(|path| format!("git cannot show the changed lines of {path}"))
        .collect();
    let mut all = Vec::new();
    for (file, lines) in lines {
        let source = git::project_text(&loaded.root, file);
        let found = source.map(|source| planted::faults(file, &source, &lines));
        match found {
            Some(Ok(faults)) => {
                all.extend(faults.into_iter().map(|fault| (file.to_owned(), fault)));
            }
            _ => unread.push(format!("{file} does not parse")),
        }
    }
    Ok((all, unread))
}

fn judged(bench: &Bench<'_>, faults: &[(String, Fault)]) -> Result<Vec<Verdict>, CheckError> {
    let edges = bench.edges();
    let mut clean: BTreeMap<BTreeSet<String>, Result<Clean, String>> = BTreeMap::new();
    let mut found: Vec<(BTreeSet<String>, Verdict)> = Vec::new();
    for (file, fault) in faults {
        let tests = bench.reaching(&edges, file);
        if tests.is_empty() {
            found.push((tests, Verdict::Survived));
            continue;
        }
        if !clean.contains_key(&tests) {
            clean.insert(tests.clone(), bench.clean_of_staying(&tests)?);
        }
        let verdict = match clean.get(&tests) {
            Some(Ok(clean)) => bench.planted(file, fault, clean)?.0,
            Some(Err(why)) => Verdict::NotJudged(why.clone()),
            None => Verdict::NotJudged("no run without a fault".to_owned()),
        };
        found.push((tests, verdict));
    }
    for (tests, before) in &clean {
        if let Ok(before) = before
            && !bench.still_passes(before)?
        {
            let why = "the tests fail in the copy after the faults also without one, so a test leaves something behind";
            for (_, verdict) in found.iter_mut().filter(|(of, _)| of == tests) {
                *verdict = Verdict::NotJudged(why.to_owned());
            }
        }
    }
    Ok(found.into_iter().map(|(_, verdict)| verdict).collect())
}

pub(crate) fn report(options: &verify::Options) -> Result<work::Summary, CheckError> {
    let loaded = work::load(&options.root, &options.base)?;
    let (all, unread) = changed_faults(&loaded)?;
    let (chosen, left) = planted::capped(all);
    let (verdicts, deno) = if chosen.is_empty() {
        (Vec::new(), None)
    } else {
        let units = chosen.iter().map(|(file, _)| file.as_str()).collect();
        with_copy(&loaded, &options.tools.bun, &units, |bench| {
            for (file, _) in &chosen {
                if bench.text(file).map(String::into_bytes)
                    != git::read_project_file(&loaded.root, file)
                {
                    return Err(CheckError(format!(
                        "{file} changed while the copy was made. Next step: run the command again."
                    )));
                }
            }
            Ok((judged(bench, &chosen)?, bench.deno_not_asked()))
        })?
    };
    Ok(work::Summary {
        passed: true,
        lines: told(&chosen, &verdicts, deno, left, unread),
    })
}

fn told(
    chosen: &[(String, Fault)],
    verdicts: &[Verdict],
    deno: Option<&str>,
    left: usize,
    unread: Vec<String>,
) -> Vec<String> {
    let count = |wanted: fn(&Verdict) -> bool| verdicts.iter().filter(|one| wanted(one)).count();
    let mut lines = vec![if chosen.is_empty() {
        "hard-eng faults: no fault can be planted in the changed lines".to_owned()
    } else {
        format!(
            "hard-eng faults: {} planted in the changed lines: {} killed, {} survived, {} not judged",
            chosen.len(),
            count(|one| *one == Verdict::Killed),
            count(|one| *one == Verdict::Survived),
            count(|one| matches!(one, Verdict::NotJudged(_))),
        )
    }];
    for ((file, fault), verdict) in chosen.iter().zip(verdicts) {
        let place = format!("{file}:{}:{} {}", fault.line, fault.column, fault.name);
        match verdict {
            Verdict::Killed => {}
            Verdict::Survived => lines.push(format!("survived: {place}")),
            Verdict::NotJudged(why) => lines.push(format!("not judged: {place}: {why}")),
        }
    }
    if let Some(deno) = deno.filter(|_| verdicts.contains(&Verdict::Survived)) {
        lines.push(format!("{deno}."));
    }
    lines.extend(unread.into_iter().map(|why| format!("not judged: {why}")));
    if left > 0 {
        lines.push(format!(
            "{left} more faults were left out: one run plants at most {CAP}, in turns from each changed function"
        ));
    }
    lines.push("This report blocks nothing.".to_owned());
    lines
}
