use crate::covered::{self, Source, in_folder};
use crate::git::{self, TreeHasher};
use crate::graph;
use crate::jobs;
use crate::origin;
use crate::report::{self, Format, Location, Outcome};
use crate::work::{
    self, INSTALL_STEPS, Job, Stamp, describe, has_modules_folder, identity, io, write_record,
};
pub use crate::work::{CheckError, Summary};

pub struct Tools {
    pub bun: work::Tool,
}

pub type Options = work::Options<Tools>;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const JUNIT: &str = "js-test.junit.xml";
const COVERAGE: &str = "js-test.coverage";
const BUNFIG: &str = "bunfig.toml";
const LOST: &str = "this package had test files at the base and has none now";
const BUN_TEST_EXTENSIONS: [&str; 4] = ["js", "jsx", "ts", "tsx"];

struct Start {
    folder: String,
    code: Option<i32>,
    junit: PathBuf,
    lcov: PathBuf,
    expected: BTreeSet<String>,
}

struct Ran {
    starts: Vec<Start>,
}

fn label(folder: &str) -> &str {
    if folder.is_empty() {
        "the project root"
    } else {
        folder
    }
}

pub fn is_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    BUN_TEST_EXTENSIONS.contains(&extension)
        && ["test", "spec"]
            .iter()
            .any(|kind| stem.ends_with(&format!(".{kind}")) || stem.ends_with(&format!("_{kind}")))
}

pub struct Scope {
    pub tests: BTreeSet<String>,
    pub vanished: Vec<String>,
}

impl Scope {
    pub fn runs(&self) -> bool {
        !self.tests.is_empty() || !self.vanished.is_empty()
    }
}

fn is_counted_test(file: &str) -> bool {
    is_test_file(file) && !has_modules_folder(file)
}

pub fn scope(loaded: &work::Loaded) -> Result<Scope, CheckError> {
    let mut found = Scope {
        tests: BTreeSet::new(),
        vanished: Vec::new(),
    };
    for package in loaded.pick.packages() {
        let now: Vec<String> = git::tree_files(&loaded.root, package)?
            .into_iter()
            .filter(|file| is_counted_test(file) && owns(&loaded.head_packages, package, file))
            .collect();
        let had = git::files_at(&loaded.root, &loaded.base, package)?
            .iter()
            .any(|file| is_counted_test(file) && owns(&loaded.base_packages, package, file));
        if now.is_empty() && had {
            found.vanished.push(package.to_owned());
        }
        found.tests.extend(now);
    }
    Ok(found)
}

pub fn owns(packages: &BTreeSet<String>, package: &str, file: &str) -> bool {
    graph::owner(packages.iter(), file).is_some_and(|owner| owner == package)
}

pub fn run(options: &Options) -> Result<Summary, CheckError> {
    let writer = origin::current()?;
    let loaded = work::load(&options.root, &options.base)?;
    if loaded.changes.is_empty() {
        return Ok(Summary {
            passed: true,
            lines: vec!["hard-eng verify: pass, no file changed".into()],
        });
    }
    if !loaded.root.join("node_modules").is_dir() {
        return Err(CheckError(format!(
            "no packages are installed in {}. Next step: {INSTALL_STEPS}.",
            crate::git::shown(&loaded.root)
        )));
    }
    let hasher = TreeHasher::new(&loaded.root);
    let tree = hasher.hash()?;
    let dir = work::absolute(&options.records)?.join(&tree);
    fs::create_dir_all(&dir).map_err(io)?;

    let scope = scope(&loaded)?;
    let tests = scope.tests.clone();
    let ran = if tests.is_empty() {
        None
    } else {
        Some(run_tests(options, &loaded, &dir, &tests)?)
    };

    let tested = test_job(&loaded, &dir, &scope, ran.as_ref())?;
    let source = match (&ran, &tested.outcome) {
        (None, _) => Source::NoRun,
        (Some(_), Outcome::Invalid(why)) => Source::NotProven(why.clone()),
        (Some(ran), _) => Source::Report(
            ran.starts
                .iter()
                .map(|start| (start.folder.clone(), start.lcov.clone()))
                .collect(),
        ),
    };
    let covered = covered::job(&loaded, &options.tools.bun, &dir, &source)?;
    if hasher.hash()? != tree {
        return Ok(Summary {
            passed: false,
            lines: vec![
                "a file changed during the run, so no record was written".to_owned(),
                "Next step: finish the edit, then run hard-eng verify again.".to_owned(),
            ],
        });
    }
    let stamp = Stamp {
        writer: &writer,
        dir: &dir,
        tree: &tree,
        base: &loaded.base,
        changes: &loaded.changes,
    };
    let finished = [tested, covered];
    for job in &finished {
        write_record(&stamp, job)?;
    }
    let mut lines: Vec<String> = finished
        .iter()
        .filter(|job| !job.skipped)
        .flat_map(describe)
        .collect();
    if lines.is_empty() {
        return Ok(Summary {
            passed: true,
            lines: vec![format!(
                "hard-eng verify: pass ({} jobs, {} test files, {} packages). Records: {}",
                finished.len(),
                tests.len(),
                loaded.pick.packages().len(),
                crate::git::shown(&dir)
            )],
        });
    }
    lines.push(format!(
        "Next step: fix the findings above, then run hard-eng verify again. Evidence is in {}.",
        crate::git::shown(&dir)
    ));
    Ok(Summary {
        passed: false,
        lines,
    })
}

fn remove_stale(result: std::io::Result<()>) -> Result<(), CheckError> {
    match result {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(io(error)),
        _ => Ok(()),
    }
}

fn flag(name: &str, path: &Path) -> String {
    format!("{name}{}", crate::git::shown(path))
}

fn start_bun(
    options: &Options,
    loaded: &work::Loaded,
    folder: &str,
    paths: &[String],
    dir: &Path,
    number: usize,
    expected: &BTreeSet<String>,
) -> Result<(Start, Vec<u8>), CheckError> {
    let (junit, coverage) = if number == 0 {
        (dir.join(JUNIT), dir.join(COVERAGE))
    } else {
        (
            dir.join(format!("js-test.{number}.junit.xml")),
            dir.join(format!("js-test.{number}.coverage")),
        )
    };
    remove_stale(fs::remove_file(&junit))?;
    remove_stale(fs::remove_dir_all(&coverage))?;
    let cwd = if folder.is_empty() {
        loaded.root.clone()
    } else {
        loaded.root.join(folder)
    };
    let mut command = work::tool_command(&options.tools.bun.fresh_path()?, &cwd);
    command
        .env("CI", "true")
        .args(["test", "--no-install", "--reporter=junit"])
        .arg(flag("--reporter-outfile=", &junit))
        .args(["--coverage", "--coverage-reporter=lcov"])
        .arg(flag("--coverage-dir=", &coverage))
        .args(work::path_args(paths));
    let output = command.output().map_err(|error| {
        CheckError(format!(
            "bun cannot start: {error}. Next step: {INSTALL_STEPS}."
        ))
    })?;
    let mut log = format!("start in {}\n", label(folder)).into_bytes();
    log.extend(output.stdout);
    log.extend_from_slice(&output.stderr);
    Ok((
        Start {
            folder: folder.to_owned(),
            code: output.status.code(),
            junit,
            lcov: coverage.join("lcov.info"),
            expected: expected.clone(),
        },
        log,
    ))
}

fn run_tests(
    options: &Options,
    loaded: &work::Loaded,
    dir: &Path,
    tests: &BTreeSet<String>,
) -> Result<Ran, CheckError> {
    let mut owned: BTreeMap<&String, BTreeSet<String>> = BTreeMap::new();
    for file in tests {
        if let Some(owner) = graph::owner(loaded.head_packages.iter(), file) {
            owned.entry(owner).or_default().insert(file.clone());
        }
    }
    let mut shared: (Vec<String>, BTreeSet<String>) = (Vec::new(), BTreeSet::new());
    let mut plan: Vec<(String, Vec<String>, BTreeSet<String>)> = Vec::new();
    for (package, files) in owned {
        let own_file = format!("{package}/{BUNFIG}");
        if loaded.bunfigs.contains(&own_file) && git::is_project_file(&loaded.root, &own_file) {
            plan.push((package.clone(), vec!["./".to_owned()], files));
        } else {
            shared.0.push(format!("./{package}/"));
            shared.1.extend(files);
        }
    }
    if !shared.0.is_empty() {
        plan.insert(0, (String::new(), shared.0, shared.1));
    }
    let mut starts = Vec::new();
    let mut log = Vec::new();
    for (number, (folder, paths, expected)) in plan.iter().enumerate() {
        let (start, text) = start_bun(options, loaded, folder, paths, dir, number, expected)?;
        starts.push(start);
        log.extend(text);
    }
    fs::write(dir.join("js-test.output.txt"), log).map_err(io)?;
    Ok(Ran { starts })
}

pub fn unreported(starts: &[(BTreeSet<String>, BTreeSet<String>)]) -> BTreeSet<String> {
    starts
        .iter()
        .flat_map(|(expected, reported)| expected.difference(reported).cloned())
        .collect()
}

fn test_job(
    loaded: &work::Loaded,
    dir: &Path,
    scope: &Scope,
    ran: Option<&Ran>,
) -> Result<Job, CheckError> {
    let tests = &scope.tests;
    let mut files: Vec<String> = tests.iter().cloned().collect();
    files.extend(
        loaded
            .changes
            .iter()
            .filter(|change| !change.deleted)
            .map(|change| change.path.clone()),
    );
    files.sort();
    files.dedup();
    let inputs = identity(&loaded.root, jobs::TEST, &[], &files);
    let Some(ran) = ran else {
        let evidence = dir.join("js-test.txt");
        if scope.vanished.is_empty() {
            fs::write(&evidence, "no test file in a picked package\n").map_err(io)?;
            return Ok(Job {
                name: jobs::TEST,
                outcome: Outcome::Pass,
                skipped: true,
                evidence,
                inputs,
            });
        }
        fs::write(
            &evidence,
            format!("{LOST}: {}\n", scope.vanished.join(", ")),
        )
        .map_err(io)?;
        return Ok(Job {
            name: jobs::TEST,
            outcome: with_vanished(Outcome::Pass, &scope.vanished),
            skipped: false,
            evidence,
            inputs,
        });
    };
    let mut outcome = Outcome::Pass;
    let mut reports: Vec<(BTreeSet<String>, BTreeSet<String>)> = Vec::new();
    let mut invalid: Vec<String> = Vec::new();
    for start in &ran.starts {
        let mut part = report::read(
            &Format::Junit { needed: Vec::new() },
            start.code,
            &start.junit,
        );
        if let Outcome::Findings { count, locations } = part {
            part = Outcome::Findings {
                count,
                locations: locations
                    .into_iter()
                    .map(|place| Location {
                        file: in_folder(&start.folder, &place.file),
                        ..place
                    })
                    .collect(),
            };
        }
        if let Outcome::Invalid(why) = &part {
            invalid.push(format!("{why} (start in {})", label(&start.folder)));
            reports.push((start.expected.clone(), BTreeSet::new()));
            continue;
        }
        if let Ok(skipped) = report::junit_skipped(&start.junit) {
            part = with_places(
                part,
                skipped
                    .into_iter()
                    .map(|place| Location {
                        file: in_folder(&start.folder, &place.file),
                        ..place
                    })
                    .collect(),
            );
        }
        let reported = report::junit_ran_files(&start.junit)
            .map(|files| {
                files
                    .iter()
                    .filter_map(|file| covered::project_path(&start.folder, file))
                    .collect()
            })
            .unwrap_or_default();
        reports.push((start.expected.clone(), reported));
        outcome = match (outcome, part) {
            (Outcome::Pass, other) | (other, Outcome::Pass) => other,
            (
                Outcome::Findings {
                    count,
                    mut locations,
                },
                Outcome::Findings {
                    count: more,
                    locations: extra,
                },
            ) => {
                locations.extend(extra);
                Outcome::Findings {
                    count: count + more,
                    locations,
                }
            }
            (first, _) => first,
        };
    }
    if !invalid.is_empty() {
        outcome = Outcome::Invalid(invalid.join("; "));
    }
    if !matches!(outcome, Outcome::Findings { .. }) {
        let missing = unreported(&reports);
        if !missing.is_empty() {
            outcome = Outcome::Invalid(format!(
                "no test ran in these files: {}",
                missing
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    let evidence = evidence_of(dir, ran)?;
    Ok(Job {
        name: jobs::TEST,
        outcome: with_vanished(outcome, &scope.vanished),
        skipped: false,
        evidence,
        inputs,
    })
}

fn evidence_of(dir: &Path, ran: &Ran) -> Result<PathBuf, CheckError> {
    if let [only] = ran.starts.as_slice() {
        return Ok(only.junit.clone());
    }
    let path = dir.join("js-test.evidence.txt");
    let mut text: Vec<u8> = Vec::new();
    for start in &ran.starts {
        text.extend(format!("start in {}\n", label(&start.folder)).into_bytes());
        text.extend(fs::read(&start.junit).unwrap_or_default());
        text.push(b'\n');
    }
    fs::write(&path, text).map_err(io)?;
    Ok(path)
}

fn with_vanished(outcome: Outcome, vanished: &[String]) -> Outcome {
    with_places(
        outcome,
        vanished
            .iter()
            .map(|package| Location {
                file: package.clone(),
                line: None,
                rule: Some(LOST.to_owned()),
            })
            .collect(),
    )
}

fn with_places(outcome: Outcome, places: Vec<Location>) -> Outcome {
    match outcome {
        Outcome::Pass if !places.is_empty() => Outcome::Findings {
            count: places.len(),
            locations: places,
        },
        Outcome::Findings {
            count,
            mut locations,
        } => {
            let added = places.len();
            locations.extend(places);
            Outcome::Findings {
                count: count + added,
                locations,
            }
        }
        other => other,
    }
}
