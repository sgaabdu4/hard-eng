use super::Scope;
use crate::analyzer::{self, Sdk};
use crate::booking;
use crate::dart_added;
use crate::dart_cover;
use crate::dart_test::{self, LCOV, LOG, Lines, REPORT, Runner, Start};
use crate::git::{Added, Change};
use crate::graph;
use crate::jobs;
use crate::key::Disk;
use crate::report::{Location, Outcome};
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, Job, io};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const LOST: &str = "this package had test files at the base and has none now";
const UNNAMED: &str = "this file holds tests that never run, because its name does not end in _test.dart. Rename it, or import it in a test file";
const HEAD: usize = 3;

pub(crate) struct Ran<'a> {
    pub(crate) scope: &'a Scope,
    pub(crate) root: &'a Path,
    pub(crate) dir: &'a Path,
    pub(crate) tree: &'a str,
    pub(crate) added: &'a Added,
    pub(crate) base: &'a str,
    pub(crate) changes: &'a [Change],
    pub(crate) store: Option<&'a Store>,
    /// Reads the files on the disk again.
    pub(crate) disk: &'a dyn Fn() -> Result<Disk, crate::key::Unnamed>,
}

/// What a run of one package leaves for the next one.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    report: String,
    lcov: Option<String>,
}

/// The tests of one start. Those that measure time get a start of their own.
struct Unit<'a> {
    folder: &'a str,
    tests: BTreeSet<String>,
    /// The files to name, or none when the start runs all tests of the package.
    files: Vec<String>,
    is_alone: bool,
}

/// The starts that measure time come last, after those of all packages.
fn units<'a>(
    tests: &'a BTreeMap<String, BTreeSet<String>>,
    narrowed: &BTreeSet<String>,
) -> Vec<Unit<'a>> {
    let mut found = Vec::new();
    for (folder, tests) in tests {
        let inside = |file: &String| {
            let rest = file.strip_prefix(folder.as_str()).unwrap_or(file);
            rest.trim_start_matches('/').to_owned()
        };
        let (alone, others): (BTreeSet<String>, BTreeSet<String>) = tests
            .iter()
            .cloned()
            .partition(|file| dart_test::measures_time(&inside(file)));
        let is_named = narrowed.contains(folder) || !alone.is_empty() && !others.is_empty();
        for (tests, is_alone) in [(others, false), (alone, true)] {
            if tests.is_empty() {
                continue;
            }
            let files = if is_named {
                tests.iter().map(inside).collect()
            } else {
                Vec::new()
            };
            found.push(Unit {
                folder,
                tests,
                files,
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

fn said(log: &Path) -> String {
    let text = fs::read(log).unwrap_or_default();
    let text = crate::check::escaped_output(&text);
    let mut seen = BTreeSet::new();
    let lines = text.lines().map(str::trim);
    let lines = lines.filter(|line| !line.is_empty() && seen.insert(*line));
    lines.take(HEAD).collect::<Vec<_>>().join(" ")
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
        files: &[String],
        disk: &str,
    ) -> Result<String, String> {
        let outside = analyzer::outside(package, sdk, self.store, self.dir, is_flutter)?;
        let parts = (
            (env!("PROGRAM_BUILD"), jobs::DART_TEST),
            (std::env::consts::OS, std::env::consts::ARCH),
            (package, self.tree, disk, is_flutter),
            work::KEPT_ENV.map(std::env::var_os),
            (std::env::var_os("PUB_CACHE"), files),
            outside,
        );
        Ok(sha256_hex(format!("{parts:?}").as_bytes()))
    }

    fn digest(&self) -> Result<String, String> {
        (self.disk)()
            .map(|disk| disk.digest().to_owned())
            .map_err(|why| why.0)
    }

    fn part(&self, sdk: &Sdk, number: usize, unit: &Unit<'_>) -> Result<Part, CheckError> {
        let folder = unit.folder;
        let package = self.root.join(folder);
        let is_flutter = dart_test::uses_flutter(&package)?;
        let out = self.dir.join(jobs::DART_TEST).join(number.to_string());
        let report = out.join(REPORT);
        let judged = |bytes: &[u8], lines, code| {
            dart_test::read(self.root, folder, (bytes, lines), code, &unit.tests).outcome
        };
        let lines = if is_flutter {
            Lines::EventsAndText
        } else {
            Lines::Events
        };
        let key = |digest: Result<String, String>| {
            digest.and_then(|disk| self.key(sdk, &package, is_flutter, &unit.files, &disk))
        };
        let before = self.store.map(|store| (store, key(self.digest())));
        if let Some((store, Ok(key))) = &before
            && let Lookup::Report(bytes) = store.lookup(key)
            && let Ok(kept) = serde_json::from_slice::<Kept>(&bytes)
            && judged(kept.report.as_bytes(), lines, Some(0)) == Outcome::Pass
        {
            fs::create_dir_all(&out).map_err(io)?;
            fs::write(&report, &kept.report).map_err(io)?;
            work::stat(&format!("dart-test {}: hit", graph::shown(folder)));
            return Ok(Part {
                folder: folder.to_owned(),
                outcome: Outcome::Pass,
                lcov: kept.lcov.map(String::into_bytes),
                evidence: report,
                is_hit: true,
            });
        }
        if !crate::dart_format::resolved(&package) {
            let why = format!("{} {}", graph::shown(folder), dart_test::UNRESOLVED);
            fs::create_dir_all(&out).map_err(io)?;
            fs::write(&report, format!("{why}\n")).map_err(io)?;
            return Ok(Part {
                folder: folder.to_owned(),
                outcome: Outcome::Invalid(why),
                lcov: None,
                evidence: report,
                is_hit: false,
            });
        }
        let (dart, flutter) = (sdk.dart(), sdk.flutter());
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
        // Another run of the same state writes the same evidence at the same time.
        let own = work::TempFolder::create("hard-eng-dart-test")?;
        let alone = unit.is_alone.then_some("alone");
        let units = std::iter::once(folder).chain(alone);
        let ran = booking::run_tests(self.root, jobs::DART_TEST, units, |lease| {
            if unit.is_alone {
                lease.workers = 1;
            }
            let start = Start {
                runner,
                package: &package,
                out: own.path(),
                files: &unit.files,
                workers: lease.workers,
            };
            dart_test::run(&start, |command| lease.output(command))
        })?;
        move_evidence(own.path(), &out)?;
        let mut outcome = judged(&ran.report, ran.lines, ran.code);
        if let Outcome::Invalid(why) = &mut outcome {
            *why = format!("{why} ({})", graph::shown(folder));
            let said = said(&own.path().join(LOG));
            let has_start = String::from_utf8(ran.report.clone())
                .is_ok_and(|text| text.contains(r#""type":"start""#));
            if !has_start && !said.is_empty() {
                why.push_str(&format!(": {said}"));
            }
        }
        if outcome == Outcome::Pass {
            let note = match before {
                None => "result store: off".to_owned(),
                Some((_, Err(why))) => format!("result store: not used ({why})"),
                Some((store, Ok(before))) if key(self.digest()).as_ref() == Ok(&before) => {
                    let text = |bytes: Vec<u8>| String::from_utf8(bytes).ok();
                    let kept = text(ran.report).map(|report| Kept {
                        report,
                        lcov: ran.lcov.clone().and_then(text),
                    });
                    let bytes = kept.and_then(|kept| serde_json::to_vec(&kept).ok());
                    match bytes.map(|bytes| store.save_report(&before, &bytes)) {
                        Some(Ok(())) => "miss, stored".to_owned(),
                        _ => "miss, not stored".to_owned(),
                    }
                }
                Some(_) => "miss, not stored (a file changed during the tests)".to_owned(),
            };
            work::stat(&format!("dart-test {}: {note}", graph::shown(folder)));
        }
        Ok(Part {
            folder: folder.to_owned(),
            outcome,
            lcov: ran.lcov,
            evidence: report,
            is_hit: false,
        })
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
        let mut outcome = merged(parts.iter().map(|part| part.outcome.clone()));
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
        let lost: Vec<Location> = lost.chain(unnamed).collect();
        if !lost.is_empty() {
            let lost = Outcome::Findings {
                count: lost.len(),
                locations: lost,
            };
            outcome = merged([outcome, lost].into_iter());
        }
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

    fn covered(&self, parts: &[Part], tested: Option<&Outcome>) -> Result<Job, CheckError> {
        let outcome = if let Some(Outcome::Invalid(why)) = tested {
            Outcome::Invalid(format!(
                "the test run is not proven, so no line is judged: {why}"
            ))
        } else {
            let reports: Vec<(&str, &[u8])> = parts
                .iter()
                .filter_map(|part| Some((part.folder.as_str(), part.lcov.as_deref()?)))
                .collect();
            let narrowed = dart_added::narrowed(self.root, self.base, self.changes, self.added)?;
            let (added, quiet) = (&narrowed.added, &narrowed.quiet);
            dart_cover::judge_beside(self.root, &self.scope.picked, added, quiet, &reports).outcome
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
            parts.push(ran.part(&sdk, number, unit)?);
        }
    }
    let mut done = Vec::new();
    if ran.scope.has_tests() {
        let is_hit = !parts.is_empty() && parts.iter().all(|part| part.is_hit);
        done.push((ran.tested(&parts)?, is_hit));
    }
    if ran.scope.has_source(ran.added) {
        let tested = done.first().map(|(job, _)| &job.outcome);
        done.push((ran.covered(&parts, tested)?, false));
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
            .map(|unit| unit.files.iter().map(String::as_str).collect())
            .collect();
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
