use crate::booking::{self, Booking, Hashing};
use crate::git::{self, TreeHasher};
use crate::graph;
use crate::jobs;
use crate::planted::{self, CAP, Fault};
use crate::prepared::Prepared;
use crate::report::{self, CaseEnd, Ended};
use crate::verify::{self, BUN_FLAGS, is_test_file};
use crate::work::{self, CheckError, TempFolder, io};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const LEAST_LIMIT: Duration = Duration::from_secs(10);
/// 1 GiB, in the KiB that memory is counted in.
const LEAST_MEMORY: u64 = 1024 * 1024;
const UNHEARD: &str = "Bun ended with an error and its report names no failed test";

/// The project as it is now, with its own packages, in a folder that is removed at the end.
pub(crate) struct Bench<'a> {
    prepared: Prepared,
    pub(crate) root: PathBuf,
    loaded: work::Loaded,
    bun: &'a work::Tool,
    lease: &'a Booking<'a>,
    reports: TempFolder,
    /// Dropped after the copy, so a signal ends the program only when the copy is removed.
    _cleanup: Hashing,
}

/// What the starts of one test run said.
#[derive(Default)]
pub(crate) struct Tested {
    pub(crate) cases: Vec<Ended>,
    /// The lines of each file that ran.
    pub(crate) lines: BTreeMap<String, BTreeSet<u32>>,
    /// A start was stopped at its limit of time or memory.
    pub(crate) stopped: bool,
    /// The most memory of one start, in KiB.
    peak: u64,
    /// Why a start gave no report that can be read.
    pub(crate) unread: Option<String>,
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

    /// Why this run of the code without a fault proves nothing.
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

/// What a run may use.
#[derive(Clone, Copy)]
pub(crate) struct Limit {
    time: Option<Duration>,
    memory: u64,
}

impl Limit {
    /// The limits of the job alone.
    pub(crate) const NONE: Limit = Limit {
        time: None,
        memory: u64::MAX,
    };
}

pub(crate) struct Clean {
    pub(crate) tested: Tested,
    limit: Limit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    Killed,
    Survived,
    NotJudged(String),
}

/// Runs `work` with a copy of the project. The user's files are only read.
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
        let root = fs::canonicalize(prepared.root()).map_err(io)?;
        let loaded = work::load(&root, &commit)?;
        work(&Bench {
            prepared,
            root,
            loaded,
            bun,
            lease,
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

    /// Runs `work` while the copy holds these files, and puts back what was there.
    pub(crate) fn over<T>(
        &self,
        files: &BTreeMap<String, Vec<u8>>,
        work: impl FnOnce() -> Result<T, CheckError>,
    ) -> Result<T, CheckError> {
        let mut before = Vec::new();
        for (file, bytes) in files {
            let path = self.inside(file)?;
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

    /// The place of a file of the copy. A link on the way could lead out of the copy.
    fn inside(&self, file: &str) -> Result<PathBuf, CheckError> {
        let mut path = self.root.clone();
        for part in std::path::Path::new(file).components() {
            let std::path::Component::Normal(name) = part else {
                return Err(CheckError(format!("{file} is no path in the project")));
            };
            path.push(name);
            if fs::symlink_metadata(&path).is_ok_and(|found| found.is_symlink()) {
                return Err(CheckError(format!(
                    "{file} lies behind a link, so the copy is not written there"
                )));
            }
        }
        Ok(path)
    }

    pub(crate) fn text(&self, file: &str) -> Option<String> {
        String::from_utf8(git::read_project_file(self.prepared.root(), file)?).ok()
    }

    /// The test files that Bun runs.
    pub(crate) fn tests(&self) -> BTreeSet<String> {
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

    /// The test files whose imports lead to `file`. When none does, each test can still reach it in
    /// a way that no import shows, so all of them are asked.
    pub(crate) fn reaching(&self, edges: &graph::Edges, file: &str) -> BTreeSet<String> {
        let mut targets = edges.unknown.clone();
        targets.insert(file.to_owned());
        let tests = self.tests();
        let found: BTreeSet<String> = edges
            .consumers(targets)
            .intersection(&tests)
            .cloned()
            .collect();
        if found.is_empty() { tests } else { found }
    }

    pub(crate) fn edges(&self) -> graph::Edges {
        graph::script_edges(&self.root, &self.loaded.listed)
    }

    /// Each package with its own settings gets a start in its folder, and the other files get one.
    fn starts<'b>(&self, tests: &'b BTreeSet<String>) -> BTreeMap<&str, Vec<&'b str>> {
        let mut starts: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for file in tests {
            let inner = graph::owner(self.loaded.head_packages.iter(), file)
                .filter(|package| {
                    let settings = format!("{package}/bunfig.toml");
                    self.loaded.bunfigs.contains(&settings)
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

    pub(crate) fn run(
        &self,
        tests: &BTreeSet<String>,
        limit: Limit,
        bail: bool,
    ) -> Result<Tested, CheckError> {
        let mut tested = Tested::default();
        let started = Instant::now();
        for (number, (folder, files)) in self.starts(tests).into_iter().enumerate() {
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
                    Err(why) => tested.unread = Some(why),
                },
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    tested.unread = Some("Bun wrote no report".to_owned());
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

    /// The run of the code without a fault. `Err`: it proves nothing, so no fault can be judged.
    pub(crate) fn clean(
        &self,
        tests: &BTreeSet<String>,
    ) -> Result<Result<Clean, String>, CheckError> {
        let started = Instant::now();
        let tested = self.run(tests, Limit::NONE, false)?;
        Ok(match tested.fault() {
            Some(why) => Err(why),
            None => {
                let limit = Limit {
                    time: Some(LEAST_LIMIT.max(started.elapsed() * 3)),
                    memory: LEAST_MEMORY.max(tested.peak.saturating_mul(3)),
                };
                Ok(Clean { tested, limit })
            }
        })
    }

    /// Runs `tests` with the fault in `file` of the copy, and puts the file back.
    pub(crate) fn planted(
        &self,
        file: &str,
        fault: &Fault,
        tests: &BTreeSet<String>,
        clean: &Clean,
    ) -> Result<(Verdict, Tested), CheckError> {
        let source = self.text(file);
        let planted = source.as_deref().and_then(|text| fault.planted(text));
        let (Some(source), Some(planted)) = (source, planted) else {
            return Err(CheckError(format!("{file} cannot be changed in the copy")));
        };
        let path = self.root.join(file);
        fs::write(&path, planted).map_err(io)?;
        let tested = self.run(tests, clean.limit, true);
        fs::write(&path, source).map_err(io)?;
        let tested = tested?;
        let verdict = if tested.stopped || tested.failed().next().is_some() {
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

/// Each fault with its file.
type Placed = Vec<(String, Fault)>;

/// The faults of the changed lines of the production files, and what could not be read.
fn changed_faults(loaded: &work::Loaded) -> Result<(Placed, Vec<String>), CheckError> {
    let packages: BTreeSet<&str> = loaded.head_packages.iter().map(String::as_str).collect();
    let added = git::added_lines_matching(&loaded.root, &loaded.base, &loaded.changes, |path| {
        crate::covered::counted(&packages, path) && !loaded.tool_configs.contains(path)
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
        let source = git::read_project_file(&loaded.root, file)
            .and_then(|bytes| String::from_utf8(bytes).ok());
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

/// A verdict for each fault, in their order.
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
            clean.insert(tests.clone(), bench.clean(&tests)?);
        }
        let verdict = match clean.get(&tests) {
            Some(Ok(clean)) => bench.planted(file, fault, &tests, clean)?.0,
            Some(Err(why)) => Verdict::NotJudged(why.clone()),
            None => Verdict::NotJudged("no run without a fault".to_owned()),
        };
        found.push((tests, verdict));
    }
    for (tests, before) in &clean {
        if before.is_ok() && bench.clean(tests)?.is_err() {
            let why = "the tests fail in the copy after the faults also without one, so a test leaves something behind";
            for (_, verdict) in found.iter_mut().filter(|(of, _)| of == tests) {
                *verdict = Verdict::NotJudged(why.to_owned());
            }
        }
    }
    Ok(found.into_iter().map(|(_, verdict)| verdict).collect())
}

/// The report of the faults in the changed lines that the tests do not notice. It blocks nothing.
pub(crate) fn report(options: &verify::Options) -> Result<work::Summary, CheckError> {
    let loaded = work::load(&options.root, &options.base)?;
    let (all, unread) = changed_faults(&loaded)?;
    let (chosen, left) = planted::capped(all);
    let verdicts = if chosen.is_empty() {
        Vec::new()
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
            judged(bench, &chosen)
        })?
    };
    Ok(work::Summary {
        passed: true,
        lines: told(&chosen, &verdicts, left, unread),
    })
}

fn told(
    chosen: &[(String, Fault)],
    verdicts: &[Verdict],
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
    lines.extend(unread.into_iter().map(|why| format!("not judged: {why}")));
    if left > 0 {
        lines.push(format!(
            "{left} more faults were left out: one run plants at most {CAP}, in turns from each changed function"
        ));
    }
    lines.push("This report blocks nothing.".to_owned());
    lines
}
