use super::starts::{Next, Package, Plan, Way};
use super::{Scope, copies};
use crate::analyzer::{self, Sdk};
use crate::booking;
use crate::dart_added::{self, Narrowed};
use crate::dart_cover;
use crate::dart_test::{self, LCOV, LOG, Lines, REPORT, Runner, Start, together};
use crate::db_calls;
use crate::git::{Added, Change};
use crate::graph;
use crate::jobs;
use crate::key::Disk;
use crate::machine_programs;
use crate::report::{Location, Outcome};
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, Job, io};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

const LOST: &str = "this package had test files at the base and has none now";
const UNNAMED: &str = "this file holds tests that never run, because its name does not end in _test.dart. Rename it, or import it in a test file";
const HEAD: usize = 3;

pub(crate) struct Ran<'a> {
    pub(crate) scope: &'a Scope,
    pub(crate) loaded: &'a work::Loaded,
    pub(crate) bun: &'a work::Tool,
    pub(crate) root: &'a Path,
    pub(crate) dir: &'a Path,
    pub(crate) tree: &'a str,
    pub(crate) added: &'a Added,
    pub(crate) base: &'a str,
    pub(crate) changes: &'a [Change],
    pub(crate) store: Option<&'a Store>,
    /// Reads the files on the disk again.
    pub(crate) disk: &'a (dyn Fn() -> Result<Disk, crate::key::Unnamed> + Sync),
}

/// What a run of one package leaves for the next one.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    starts: Vec<KeptStart>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptStart {
    tests: BTreeSet<String>,
    /// The tests of another start, which count from there.
    aside: BTreeSet<String>,
    is_measured: bool,
    report: String,
    lcov: Option<String>,
}

/// The tests of one start. Those that measure time get a start of their own.
struct Unit<'a> {
    folder: &'a str,
    tests: BTreeSet<String>,
    /// Whether the package has tests that this start leaves out.
    is_named: bool,
    is_alone: bool,
}

fn inside<'a>(folder: &str, file: &'a str) -> &'a str {
    let rest = file.strip_prefix(folder).unwrap_or(file);
    rest.trim_start_matches('/')
}

/// The starts that measure time come last, after those of all packages.
fn units<'a>(
    tests: &'a BTreeMap<String, BTreeSet<String>>,
    narrowed: &BTreeSet<String>,
) -> Vec<Unit<'a>> {
    let mut found = Vec::new();
    for (folder, tests) in tests {
        let (alone, others): (BTreeSet<String>, BTreeSet<String>) = tests
            .iter()
            .cloned()
            .partition(|file| dart_test::measures_time(inside(folder, file)));
        let is_named = narrowed.contains(folder) || !alone.is_empty() && !others.is_empty();
        for (tests, is_alone) in [(others, false), (alone, true)] {
            if tests.is_empty() {
                continue;
            }
            found.push(Unit {
                folder,
                tests,
                is_named,
                is_alone,
            });
        }
    }
    found.sort_by_key(|unit| unit.is_alone);
    found
}

struct Part {
    folder: String,
    outcome: Outcome,
    lcov: Option<Vec<u8>>,
    evidence: PathBuf,
    is_hit: bool,
}

impl Part {
    fn coverage(&self) -> Option<(&str, &[u8])> {
        Some((&self.folder, self.lcov.as_deref()?))
    }
}

/// One start that gave a result.
struct Done {
    part: Part,
    next: Next,
    aside: BTreeSet<String>,
    report: Vec<u8>,
}

/// The lines that owe a test, with the coverage of the starts before.
struct Owed<'a> {
    lines: Option<&'a Narrowed>,
    before: &'a [Part],
}

fn said(log: &Path) -> String {
    let text = fs::read(log).unwrap_or_default();
    let text = crate::git::escaped(&text);
    let mut seen = BTreeSet::new();
    let lines = text.lines().map(str::trim);
    let lines = lines.filter(|line| !line.is_empty() && seen.insert(*line));
    lines.take(HEAD).collect::<Vec<_>>().join(" ")
}

/// Tells the second start how the first one ended. When it broke off, also by a panic, the second one starts nothing.
#[derive(Default)]
struct First(OnceLock<bool>);

struct Ending<'a> {
    first: &'a First,
    is_right: bool,
}

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        self.first.0.get_or_init(|| self.is_right);
    }
}

/// Flutter makes the folder with the assets of the tests anew, and all starts of a package share it. A second start
/// finds it ready once the first one has kept its first compiled file, and then leaves it alone.
/// The answer is whether the second one can start.
fn wait_for_the_first_build(package: &Path, since: SystemTime, first: &First) -> bool {
    let kept = package.join("build/test_cache/build");
    let is_ready = || {
        let files = fs::read_dir(&kept).into_iter().flatten().flatten();
        let mut times = files.filter_map(|file| file.metadata().ok()?.modified().ok());
        times.any(|time| time >= since)
    };
    loop {
        if let Some(&is_right) = first.0.get() {
            return is_right;
        }
        if is_ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Each file comes in one step, so no reader finds a half one.
fn move_evidence(from: &Path, to: &Path) -> Result<(), CheckError> {
    fs::create_dir_all(to).map_err(io)?;
    for name in [REPORT, LCOV, LOG] {
        let source = from.join(name);
        if source.is_file() {
            let next = to.join(format!(".{name}-{}-{}", std::process::id(), work::unique()));
            fs::copy(&source, &next).map_err(io)?;
            fs::rename(&next, to.join(name)).map_err(io)?;
        }
    }
    Ok(())
}

impl Ran<'_> {
    fn key(
        &self,
        sdk: &Sdk,
        package: &Path,
        is_flutter: bool,
        files: &[&str],
        disk: &str,
    ) -> Result<String, String> {
        let outside = analyzer::outside(package, sdk, self.store, self.dir, is_flutter)?;
        let parts = (
            (env!("PROGRAM_BUILD"), jobs::DART_TEST),
            (std::env::consts::OS, std::env::consts::ARCH),
            (package, self.tree, disk, is_flutter),
            work::KEPT_ENV.map(std::env::var_os),
            (std::env::var_os("PUB_CACHE"), files),
            self.store.map(|_| machine_programs::named(self.root)),
            outside,
        );
        Ok(sha256_hex(format!("{parts:?}").as_bytes()))
    }

    fn digest(&self) -> Result<String, String> {
        (self.disk)()
            .map(|disk| disk.digest().to_owned())
            .map_err(|why| why.0)
    }

    fn judged(
        &self,
        folder: &str,
        next: &Next,
        aside: &BTreeSet<String>,
        report: (&[u8], Lines, Option<i32>),
    ) -> Outcome {
        let (bytes, lines, code) = report;
        let needed = next.tests.difference(aside).cloned().collect();
        let tests = (&needed, aside);
        dart_test::read_beside(self.root, folder, (bytes, lines), code, tests).outcome
    }

    /// The changed files with a line that the starts until now do not reach. After a broken start no line is judged.
    fn open(&self, owed: &Owed<'_>, done: &[Done]) -> BTreeSet<String> {
        let parts = || owed.before.iter().chain(done.iter().map(|one| &one.part));
        let is_broken = parts().any(|part| matches!(part.outcome, Outcome::Invalid(_)));
        let Some(lines) = owed.lines.filter(|_| !is_broken) else {
            return BTreeSet::new();
        };
        let reports: Vec<(&str, &[u8])> = parts().filter_map(Part::coverage).collect();
        let lines = (&lines.added, &lines.quiet);
        dart_cover::lacking(self.root, &self.scope.picked, lines, &reports)
    }

    /// The kept starts of this unit, when each one still counts as a pass.
    fn kept(
        &self,
        unit: &Unit<'_>,
        (store, key): (&Store, &str),
        (place, lines): (&dyn Fn(usize) -> PathBuf, Lines),
    ) -> Result<Vec<Done>, CheckError> {
        let Lookup::Report(bytes) = store.lookup(key) else {
            return Ok(Vec::new());
        };
        let Ok(kept) = serde_json::from_slice::<Kept>(&bytes) else {
            return Ok(Vec::new());
        };
        let mut done = Vec::new();
        for start in kept.starts {
            let next = Next {
                way: if start.is_measured {
                    Way::Measured
                } else {
                    Way::Again
                },
                tests: start.tests,
            };
            let report = (start.report.as_bytes(), lines, Some(0));
            let outcome = self.judged(unit.folder, &next, &start.aside, report);
            if outcome != Outcome::Pass {
                return Ok(Vec::new());
            }
            done.push(Done {
                part: Part {
                    folder: unit.folder.to_owned(),
                    outcome,
                    lcov: start.lcov.map(String::into_bytes),
                    evidence: place(done.len()).join(REPORT),
                    is_hit: true,
                },
                next,
                aside: start.aside,
                report: start.report.into_bytes(),
            });
        }
        let counted = |one: &Done| -> Vec<String> {
            one.next.tests.difference(&one.aside).cloned().collect()
        };
        if done.iter().flat_map(counted).collect::<BTreeSet<_>>() != unit.tests {
            return Ok(Vec::new());
        }
        for (number, one) in done.iter().enumerate() {
            fs::create_dir_all(place(number)).map_err(io)?;
            fs::write(&one.part.evidence, &one.report).map_err(io)?;
        }
        Ok(done)
    }

    /// None when no part of a joined run counts, so its tests run again.
    fn started(
        &self,
        unit: &Unit<'_>,
        (runner, package, out): (Runner<'_>, &Path, &Path),
        next: Next,
    ) -> Result<Result<Done, Next>, CheckError> {
        let folder = unit.folder;
        let is_joined = next.way == Way::Together;
        let is_all = !unit.is_named && next.tests == unit.tests && !is_joined;
        let named = next
            .tests
            .iter()
            .map(|file| inside(folder, file).to_owned());
        let files: Vec<String> = if is_all { Vec::new() } else { named.collect() };
        let alone = unit.is_alone.then_some("alone");
        // Another run of the same state writes the same evidence at the same time.
        let own = work::TempFolder::create("hard-eng-dart-test")?;
        let counting = db_calls::counting(self.loaded)?;
        let run = || {
            let units = std::iter::once(folder).chain(alone);
            let units = units.chain(is_joined.then_some("together"));
            booking::run_tests(self.root, jobs::DART_TEST, units, |lease| {
                if unit.is_alone {
                    lease.workers = 1;
                }
                let start = Start {
                    runner,
                    package,
                    out: own.path(),
                    files: &files,
                    workers: lease.workers,
                    coverage: next.way == Way::Measured,
                    together: is_joined,
                };
                counting.run_dart((self.loaded, self.bun), folder, &start, &|start, place| {
                    dart_test::run(start, |mut command| {
                        db_calls::counts_in(&mut command, place);
                        lease.output(command)
                    })
                })
            })
        };
        let mut ran = run()?;
        if dart_test::lost_a_process(&ran.report) {
            work::stat(&format!(
                "dart-test {}: Dart lost a test process, so all start again",
                graph::shown(folder)
            ));
            ran = run()?;
        }
        move_evidence(own.path(), out)?;
        let mut aside = BTreeSet::new();
        if is_joined {
            let unsure = together::unsure(self.root, folder, &ran.report, &next.tests);
            let judged = |aside: &BTreeSet<String>| {
                let report = (&*ran.report, ran.lines, ran.code);
                self.judged(folder, &next, aside, report) == Outcome::Pass
            };
            match unsure {
                Ok(files) if files.len() < next.tests.len() && judged(&files) => aside = files,
                _ => return Ok(Err(next)),
            }
        }
        let mut outcome = self.judged(folder, &next, &aside, (&ran.report, ran.lines, ran.code));
        if let Outcome::Invalid(why) = &mut outcome {
            *why = format!("{why} ({})", graph::shown(folder));
            let said = said(&own.path().join(LOG));
            let has_start = String::from_utf8(ran.report.clone())
                .is_ok_and(|text| text.contains(r#""type":"start""#));
            if !has_start && !said.is_empty() {
                why.push_str(&format!(": {said}"));
            }
        }
        Ok(Ok(Done {
            part: Part {
                folder: folder.to_owned(),
                outcome,
                lcov: ran.lcov,
                evidence: out.join(REPORT),
                is_hit: false,
            },
            next,
            aside,
            report: ran.report,
        }))
    }

    fn parts(
        &self,
        sdk: &Sdk,
        number: usize,
        unit: &Unit<'_>,
        owed: &Owed<'_>,
    ) -> Result<Vec<Part>, CheckError> {
        let folder = unit.folder;
        let package = self.root.join(folder);
        let is_flutter = dart_test::uses_flutter(&package)?;
        let out = self.dir.join(jobs::DART_TEST).join(number.to_string());
        let place = |start: usize| {
            if start == 0 {
                out.clone()
            } else {
                out.join(start.to_string())
            }
        };
        let lines = if is_flutter {
            Lines::EventsAndText
        } else {
            Lines::Events
        };
        let files: Vec<&str> = if unit.is_named {
            let tests = unit.tests.iter();
            tests.map(|file| inside(folder, file)).collect()
        } else {
            Vec::new()
        };
        let key = |digest: Result<String, String>| {
            digest.and_then(|disk| self.key(sdk, &package, is_flutter, &files, &disk))
        };
        let (dart, flutter) = (sdk.dart(), sdk.flutter());
        let can_join =
            is_flutter && !unit.is_alone && flutter.as_deref().is_some_and(together::is_known);
        if can_join {
            // Flutter needs it and does not make it. A folder that comes later would end the record.
            fs::create_dir_all(package.join("build")).map_err(io)?;
        }
        let before = self.store.map(|store| (store, key(self.digest())));
        let mut done = match &before {
            Some((store, Ok(key))) => self.kept(unit, (store, key), (&place, lines))?,
            _ => Vec::new(),
        };
        let kept = done.len();
        if kept > 0 {
            work::stat(&format!("dart-test {}: hit", graph::shown(folder)));
        } else if !crate::dart_format::resolved(&package) {
            let why = format!("{} {}", graph::shown(folder), dart_test::UNRESOLVED);
            let report = out.join(REPORT);
            fs::create_dir_all(&out).map_err(io)?;
            fs::write(&report, format!("{why}\n")).map_err(io)?;
            return Ok(vec![Part {
                folder: folder.to_owned(),
                outcome: Outcome::Invalid(why),
                lcov: None,
                evidence: report,
                is_hit: false,
            }]);
        }
        let mut plan = Plan::new(
            Package {
                root: self.root,
                folder,
                all: &unit.tests,
                packages: &self.scope.packages,
                names: &self.scope.names,
            },
            can_join,
        );
        for one in &done {
            plan.ran(&one.next, &one.aside);
        }
        let mut tries = done.len();
        while let Some(next) = plan.next(&self.open(owed, &done)) {
            let runner = match (is_flutter, &flutter) {
                (false, _) => Runner::Dart(&dart),
                (true, Some(flutter)) => Runner::Flutter(flutter),
                (true, None) => {
                    return Err(CheckError(format!(
                        "{} needs Flutter for its tests, and only Dart was found. Next step: put flutter on PATH.",
                        graph::shown(folder)
                    )));
                }
            };
            let beside = if can_join && booking::has_room_for_two() {
                plan.beside(&next)
            } else {
                None
            };
            let out = place(tries);
            tries += 1;
            let mut ends = Vec::new();
            if let Some(beside) = beside {
                let out_beside = place(tries);
                tries += 1;
                let state = First::default();
                let stops = booking::Shared::stops();
                let since = SystemTime::now();
                let (first, second) = std::thread::scope(|scope| {
                    let second = scope.spawn(|| {
                        let _shared = booking::Shared::since(stops);
                        if !wait_for_the_first_build(&package, since, &state) {
                            return Ok(None);
                        }
                        self.started(unit, (runner, &package, &out_beside), beside)
                            .map(Some)
                    });
                    let mut ending = Ending {
                        first: &state,
                        is_right: false,
                    };
                    let _shared = booking::Shared::since(stops);
                    let first = self.started(unit, (runner, &package, &out), next);
                    let is_invalid = |one: &Done| matches!(one.part.outcome, Outcome::Invalid(_));
                    ending.is_right = match &first {
                        Ok(Ok(one)) => !is_invalid(one),
                        first => first.is_ok(),
                    };
                    drop(ending);
                    (first, second.join())
                });
                ends.push(first?);
                let second = second.map_err(|_| CheckError("a start of tests broke off".into()));
                // One that did not begin says nothing: the first one tells why.
                ends.extend(second??);
            } else {
                ends.push(self.started(unit, (runner, &package, &out), next)?);
            }
            let mut is_broken = false;
            for end in ends {
                match end {
                    Ok(one) => {
                        plan.ran(&one.next, &one.aside);
                        is_broken |= matches!(one.part.outcome, Outcome::Invalid(_));
                        done.push(one);
                    }
                    Err(next) => plan.ran(&next, &next.tests),
                }
            }
            if is_broken {
                break;
            }
        }
        if done.len() > kept && done.iter().all(|one| one.part.outcome == Outcome::Pass) {
            let note = match before {
                None => "result store: off".to_owned(),
                Some((_, Err(why))) => format!("result store: not used ({why})"),
                Some((store, Ok(before))) if key(self.digest()).as_ref() == Ok(&before) => {
                    match keep(&done).map(|bytes| store.replace_report(&before, &bytes)) {
                        Some(Ok(())) => "miss, stored".to_owned(),
                        _ => "miss, not stored".to_owned(),
                    }
                }
                Some(_) => "miss, not stored (a file changed during the tests)".to_owned(),
            };
            work::stat(&format!("dart-test {}: {note}", graph::shown(folder)));
        }
        Ok(done.into_iter().map(|one| one.part).collect())
    }

    /// The one part of a run that starts no test.
    fn unread(&self, why: &str) -> Result<Part, CheckError> {
        let evidence = self.dir.join("dart-test.evidence.txt");
        fs::write(&evidence, format!("{why}\n")).map_err(io)?;
        Ok(Part {
            folder: String::new(),
            outcome: Outcome::Invalid(why.to_owned()),
            lcov: None,
            evidence,
            is_hit: false,
        })
    }

    fn tested(&self, parts: &[Part]) -> Result<Job, CheckError> {
        let lost = self.scope.vanished.iter().map(|dir| Location {
            file: graph::join(dir, super::PUBSPEC),
            line: None,
            rule: Some(LOST.to_owned()),
            message: None,
        });
        let unnamed = self.scope.unnamed.iter().map(|file| Location {
            file: file.clone(),
            line: None,
            rule: Some(UNNAMED.to_owned()),
            message: None,
        });
        let outcomes = parts.iter().map(|part| part.outcome.clone());
        let outcome = merged(outcomes.chain([Outcome::of(lost.chain(unnamed).collect())]));
        let evidence = match parts {
            [only] => only.evidence.clone(),
            _ => {
                let path = self.dir.join("dart-test.evidence.txt");
                let mut text = Vec::new();
                for part in parts {
                    text.extend(format!("start in {}\n", graph::shown(&part.folder)).into_bytes());
                    text.extend(fs::read(&part.evidence).unwrap_or_default());
                }
                for file in &self.scope.unnamed {
                    text.extend(format!("{UNNAMED}: {file}\n").into_bytes());
                }
                for dir in &self.scope.vanished {
                    text.extend(format!("{LOST}: {}\n", graph::shown(dir)).into_bytes());
                }
                fs::write(&path, text).map_err(io)?;
                path
            }
        };
        Ok(Job {
            name: jobs::DART_TEST,
            outcome,
            skipped: false,
            evidence,
            inputs: String::new(),
        })
    }

    fn covered(
        &self,
        parts: &[Part],
        tested: Option<&Outcome>,
        owed: &Narrowed,
    ) -> Result<Job, CheckError> {
        let outcome = if let Some(Outcome::Invalid(why)) = tested {
            Outcome::Invalid(format!(
                "the test run is not proven, so no line is judged: {why}"
            ))
        } else {
            let reports: Vec<_> = parts.iter().filter_map(Part::coverage).collect();
            let (added, quiet) = (&owed.added, &owed.quiet);
            dart_cover::judge(self.root, &self.scope.picked, added, quiet, &reports).outcome
        };
        let evidence = self.dir.join("dart-lines-covered.txt");
        let mut job = Job {
            name: jobs::DART_COVERED,
            outcome,
            skipped: false,
            evidence,
            inputs: String::new(),
        };
        let lines = work::describe(&job);
        let text = if lines.is_empty() {
            "a test reaches each changed line\n".to_owned()
        } else {
            lines.join("\n")
        };
        fs::write(&job.evidence, text).map_err(io)?;
        job.evidence = fs::canonicalize(&job.evidence).map_err(io)?;
        Ok(job)
    }
}

/// None when a report is no text.
fn keep(done: &[Done]) -> Option<Vec<u8>> {
    let text = |bytes: &[u8]| std::str::from_utf8(bytes).ok().map(str::to_owned);
    let start = |one: &Done| {
        Some(KeptStart {
            tests: one.next.tests.clone(),
            aside: one.aside.clone(),
            is_measured: one.next.way == Way::Measured,
            report: text(&one.report)?,
            lcov: one.part.lcov.as_deref().and_then(text),
        })
    };
    let starts = done.iter().map(start).collect::<Option<_>>()?;
    serde_json::to_vec(&Kept { starts }).ok()
}

/// One outcome for all. A part that cannot be trusted counts more than a finding.
pub(crate) fn merged(parts: impl Iterator<Item = Outcome>) -> Outcome {
    let mut found = Vec::new();
    let mut total = 0;
    let mut unread = Vec::new();
    for part in parts {
        match part {
            Outcome::Pass => {}
            Outcome::Findings { count, locations } => {
                total += count;
                found.extend(locations);
            }
            Outcome::Invalid(why) if unread.contains(&why) => {}
            Outcome::Invalid(why) => unread.push(why),
        }
    }
    if !unread.is_empty() {
        return Outcome::Invalid(unread.join("; "));
    }
    if total == 0 {
        return Outcome::Pass;
    }
    Outcome::Findings {
        count: total,
        locations: found,
    }
}

/// The test job and the coverage job, each with whether it is answered from the store.
pub(crate) fn run(ran: &Ran<'_>) -> Result<Vec<(Job, bool)>, CheckError> {
    let mut parts = Vec::new();
    let has_source = ran.scope.has_source(ran.added);
    let owed = has_source
        .then(|| dart_added::narrowed(ran.root, ran.base, ran.changes, ran.added))
        .transpose()?
        .map(|owed| copies::moved(owed, &ran.scope.originals));
    if !ran.scope.tests.is_empty() {
        let sdk = analyzer::dart_sdk(ran.root, ran.store)?;
        let stale = ran.scope.stale(ran.root, &sdk, ran.store)?;
        let units = match &stale {
            Some(why) => {
                parts.push(ran.unread(why)?);
                Vec::new()
            }
            None => units(&ran.scope.tests, &ran.scope.narrowed),
        };
        for (number, unit) in units.iter().enumerate() {
            let owed = Owed {
                lines: owed.as_ref(),
                before: &parts,
            };
            let more = ran.parts(&sdk, number, unit, &owed)?;
            parts.extend(more);
        }
    }
    let mut done = Vec::new();
    if ran.scope.has_tests() {
        let is_hit = !parts.is_empty() && parts.iter().all(|part| part.is_hit);
        done.push((ran.tested(&parts)?, is_hit));
    }
    if let Some(owed) = &owed {
        let tested = done.first().map(|(job, _)| &job.outcome);
        done.push((ran.covered(&parts, tested, owed)?, false));
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::{merged, units};
    use crate::report::Outcome;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn only_a_folder_or_a_name_that_says_so_measures_time() {
        let alone = [
            "test/benchmarks/a_test.dart",
            "test/performance/deep/a_test.dart",
            "test/scroll_performance_test.dart",
            "test/benchmark_test.dart",
        ];
        let others = [
            "test/a_test.dart",
            "test/performance_page/a_test.dart",
            "test/nonperformance_test.dart",
            "test/performance_card_test.dart",
        ];
        let in_app = |file: &&str| format!("app/{file}");
        let tests = alone.iter().chain(&others).map(in_app).collect();
        let tests = BTreeMap::from([("app".to_owned(), tests)]);
        let found = units(&tests, &BTreeSet::new());
        let files: Vec<BTreeSet<&str>> = found
            .iter()
            .map(|unit| {
                unit.tests
                    .iter()
                    .map(|file| super::inside("app", file))
                    .collect()
            })
            .collect();
        assert!(found.iter().all(|unit| unit.is_named));
        assert_eq!(files, [others, alone].map(BTreeSet::from));
    }

    #[test]
    fn a_part_that_cannot_be_trusted_is_never_hidden_by_a_finding() {
        let found = || Outcome::Findings {
            count: 2,
            locations: Vec::new(),
        };
        let bad = || Outcome::Invalid("cut".into());
        let all = |parts: Vec<Outcome>| merged(parts.into_iter());
        assert_eq!(all(vec![found(), bad(), Outcome::Pass]), bad());
        assert_eq!(all(vec![bad(), bad()]), bad());
        assert_eq!(all(vec![Outcome::Pass, found()]), found());
        assert_eq!(all(vec![Outcome::Pass]), Outcome::Pass);
    }
}
