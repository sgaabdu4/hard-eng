//! The jobs of `check` for Python, shell scripts and workflow files. Each one starts a pinned program and reads its own report.

mod python;
mod python_tests;
mod python_types;
mod python_version;
mod shell;
mod switch_offs;
mod workflows;

use crate::booking::{self, Booking};
use crate::git::{self, Added, Change};
use crate::jobs;
use crate::owed::Why;
use crate::report::{Location, Outcome};
use crate::supply::{self, Answer};
use crate::work::{self, CheckError, Job, Loaded, has_modules_folder, identity, io};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// Files that an agent pack brings along. They are the work of the pack and not of the project.
const PACKS: [&str; 3] = [".agents/", ".claude/", ".hooks/"];
const NAMED: usize = 3;

pub(crate) struct Run<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dir: &'a Path,
    pub(crate) changes: &'a [Change],
    pub(crate) added: &'a Added,
    /// Each file that Git lists.
    pub(crate) listed: &'a BTreeSet<String>,
}

impl Run<'_> {
    /// The files of the project that `is_one` accepts.
    fn files(&self, is_one: impl Fn(&str) -> bool) -> Vec<String> {
        let found = self.listed.iter().filter(|path| is_one(path));
        found
            .filter(|path| git::is_project_file(self.root, path))
            .cloned()
            .collect()
    }
}

/// What a changed file means for a job.
#[derive(PartialEq)]
enum Reach {
    /// The job judges this file only.
    File,
    /// The job judges all files that belong together, so a deleted or a generated file counts too.
    Whole,
}

struct Kind {
    job: &'static str,
    reach: Reach,
    tools: &'static [&'static str],
    is_wanted: fn(&Path, &str) -> bool,
    start: fn(&Run<'_>, &Files, &mut Tools<'_, '_>) -> Result<Told, CheckError>,
}

const KINDS: [Kind; 5] = [
    Kind {
        job: jobs::PY_FORMAT,
        reach: Reach::File,
        tools: &[python::TOOL],
        is_wanted: |_, path| python::is_source(path),
        start: python::format,
    },
    Kind {
        job: jobs::PY_LINT,
        reach: Reach::File,
        tools: &[python::TOOL],
        is_wanted: |_, path| python::is_source(path),
        start: python::lint,
    },
    Kind {
        job: jobs::PY_TYPES,
        reach: Reach::Whole,
        tools: &[python_types::TOOL],
        is_wanted: |_, path| python_types::is_input(path),
        start: python_types::judge,
    },
    Kind {
        job: jobs::WORKFLOWS,
        reach: Reach::Whole,
        tools: &workflows::TOOLS,
        is_wanted: |_, path| workflows::is_file(path),
        start: workflows::judge,
    },
    Kind {
        job: jobs::SHELL,
        reach: Reach::File,
        tools: &[shell::TOOL],
        is_wanted: shell::is_script,
        start: shell::judge,
    },
];

/// The changed files of one job.
struct Files {
    judged: Vec<String>,
    generated: Vec<String>,
    packs: Vec<String>,
}

impl Files {
    fn of(kind: &Kind, root: &Path, changes: &[Change]) -> Files {
        let (packs, own): (Vec<String>, Vec<String>) = changed(kind, root, changes)
            .map(str::to_owned)
            .partition(|path| is_in_pack(path));
        let (generated, judged) = own
            .into_iter()
            .partition(|path| kind.reach == Reach::File && is_generated(root, path));
        Files {
            judged,
            generated,
            packs,
        }
    }

    fn note(&self, job: &str) -> Option<String> {
        let told = [
            (&self.generated, "written by a tool"),
            (&self.packs, "in a folder of an agent pack"),
        ];
        let parts: Vec<String> = told
            .into_iter()
            .filter(|(files, _)| !files.is_empty())
            .map(|(files, why)| {
                let named: Vec<&str> = files.iter().take(NAMED).map(String::as_str).collect();
                let more = match files.len().saturating_sub(NAMED) {
                    0 => String::new(),
                    more => format!(" and {more} more"),
                };
                let count = files.len();
                let word = if count == 1 { "file" } else { "files" };
                format!(
                    "{count} {word} not judged, {why}: {}{more}",
                    named.join(", ")
                )
            })
            .collect();
        (!parts.is_empty()).then(|| format!("{job}: {}", parts.join("; ")))
    }
}

fn is_in_pack(path: &str) -> bool {
    PACKS.iter().any(|folder| path.starts_with(folder)) || crate::foreign::is_in_skills(path)
}

fn is_generated(root: &Path, path: &str) -> bool {
    text_of(root, path).is_some_and(|text| crate::rules::is_generated(path, &text))
}

fn text_of(root: &Path, path: &str) -> Option<String> {
    git::read_project_file(root, path).and_then(|bytes| String::from_utf8(bytes).ok())
}

fn changed<'a>(
    kind: &'a Kind,
    root: &'a Path,
    changes: &'a [Change],
) -> impl Iterator<Item = &'a str> {
    let is_whole = kind.reach == Reach::Whole;
    let reached = changes.iter().filter(move |change| {
        let path = &change.path;
        !has_modules_folder(path)
            && (kind.is_wanted)(root, path)
            && (is_whole && change.deleted || git::is_project_file(root, path))
    });
    reached.map(|change| change.path.as_str())
}

/// The jobs that this change needs.
pub(crate) fn wanted(root: &Path, changes: &[Change]) -> Vec<&'static str> {
    let needs = |kind: &&Kind| changed(kind, root, changes).any(|path| !is_in_pack(path));
    KINDS.iter().filter(needs).map(|kind| kind.job).collect()
}

/// The types job reads this file.
pub(crate) fn is_typed(path: &str) -> bool {
    python::is_source(path) && !is_in_pack(path) && !has_modules_folder(path)
}

/// A job of `ran` read the file.
pub(crate) fn is_read(root: &Path, path: &str, ran: impl Fn(&str) -> bool) -> bool {
    let reads = |kind: &Kind| ran(kind.job) && (kind.is_wanted)(root, path);
    !is_in_pack(path) && !has_modules_folder(path) && KINDS.iter().any(reads)
}

/// What the reports of the programs say. A fault means that no answer can be trusted.
#[derive(Default)]
struct Told {
    findings: Vec<Location>,
    reports: Vec<Value>,
    fault: Option<String>,
}

impl Told {
    fn fault(why: String) -> Told {
        Told {
            fault: Some(why),
            ..Told::default()
        }
    }

    fn outcome(&self) -> Outcome {
        if let Some(why) = &self.fault {
            return Outcome::Invalid(why.clone());
        }
        if self.findings.is_empty() {
            return Outcome::Pass;
        }
        Outcome::Findings {
            count: self.findings.len(),
            locations: self.findings.clone(),
        }
    }
}

/// The installed programs of one job, started one after the other under one booking.
struct Tools<'a, 'b> {
    programs: Vec<(&'static str, std::path::PathBuf)>,
    lease: &'a Booking<'b>,
}

impl Tools<'_, '_> {
    fn program(&self, name: &str) -> Result<&Path, CheckError> {
        let found = self.programs.iter().find(|(known, _)| *known == name);
        found
            .map(|(_, path)| path.as_path())
            .ok_or_else(|| CheckError(format!("{name} has no program")))
    }

    fn command(&self, name: &str, folder: &Path) -> Result<Command, CheckError> {
        let mut command = work::tool_command(self.program(name)?, folder);
        command.env("RAYON_NUM_THREADS", self.lease.workers.to_string());
        Ok(command)
    }

    fn output(&self, name: &str, command: Command) -> Result<Output, CheckError> {
        self.lease.output(command).map_err(|error| {
            if error.kind() == std::io::ErrorKind::Interrupted {
                CheckError(format!("{name} was interrupted"))
            } else if error.kind() == std::io::ErrorKind::ArgumentListTooLong {
                CheckError(format!(
                    "the list of files is too long for one start of {name}, so this job judged nothing. A change with fewer files can be judged."
                ))
            } else {
                io(error)
            }
        })
    }
}

/// The report of a program that ended with one of the codes that go with it.
fn report<T: DeserializeOwned>(
    name: &str,
    output: &Output,
    codes: &[i32],
) -> Result<(T, Value), String> {
    let ended = output.status.code();
    if !ended.is_some_and(|code| codes.contains(&code)) {
        let said = crate::check::escaped_output(&output.stderr);
        let lines = said.lines().map(str::trim).filter(|line| !line.is_empty());
        let said: Vec<&str> = lines.take(4).collect();
        let code = ended.map_or_else(|| "no code".to_owned(), |code| format!("code {code}"));
        return Err(format!("{name} ended with {code}: {}", said.join(" ")));
    }
    let raw: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("the report of {name} is not JSON: {error}"))?;
    let read = T::deserialize(&raw)
        .map_err(|error| format!("the report of {name} has another form: {error}"))?;
    Ok((read, raw))
}

/// A program ends with 0 only when its report is empty.
fn agrees(name: &str, output: &Output, findings: usize) -> Result<(), String> {
    if output.status.success() == (findings == 0) {
        return Ok(());
    }
    Err(format!(
        "{name} ended with {}, but its report has {findings} findings",
        output.status
    ))
}

pub(crate) fn run(run: &Run<'_>) -> Result<Vec<Answer>, CheckError> {
    let wanted = wanted(run.root, run.changes);
    let kinds = KINDS.iter().filter(|kind| wanted.contains(&kind.job));
    kinds.map(|kind| answer(run, kind)).collect()
}

fn answer(run: &Run<'_>, kind: &Kind) -> Result<Answer, CheckError> {
    let mut programs = Vec::new();
    for name in kind.tools {
        match supply::installed(name) {
            Ok(program) => programs.push((*name, program)),
            Err(said) => {
                return Ok(Answer::Owed {
                    name: kind.job,
                    why: Why::NoTool,
                    said,
                    command: format!("hard-eng tools install {name}"),
                });
            }
        }
    }
    let files = Files::of(kind, run.root, run.changes);
    let told = if files.judged.is_empty() {
        Told::default()
    } else {
        booking::run(run.root, kind.job, BTreeSet::<&str>::new(), |lease| {
            let mut tools = Tools { programs, lease };
            (kind.start)(run, &files, &mut tools)
        })?
    };
    Ok(Answer::Done {
        job: answer_of(run.root, run.dir, kind.job, &told, &files.judged)?,
        hit: false,
        note: files.note(kind.job),
    })
}

fn answer_of(
    root: &Path,
    dir: &Path,
    name: &'static str,
    told: &Told,
    files: &[String],
) -> Result<Job, CheckError> {
    let findings: Vec<Value> = told
        .findings
        .iter()
        .map(|place| {
            json!({
                "file": place.file,
                "line": place.line,
                "rule": place.rule,
                "message": place.message,
            })
        })
        .collect();
    let body = json!({
        "files": files,
        "findings": findings,
        "fault": told.fault,
        "reports": told.reports,
    })
    .to_string();
    let evidence = dir.join(format!("{name}.evidence.json"));
    fs::write(&evidence, &body).map_err(io)?;
    Ok(Job {
        name,
        outcome: told.outcome(),
        skipped: false,
        evidence,
        inputs: identity(root, name, &[body], files),
    })
}

/// The jobs of `verify` that this change needs.
pub(crate) fn wanted_tests(loaded: &Loaded) -> Vec<&'static str> {
    python_tests::wanted(loaded)
}

/// The changed Python files that no job of `verify` reads.
pub(crate) fn untested(loaded: &Loaded) -> BTreeSet<String> {
    python_tests::untested(loaded)
}

/// Runs the tests of the languages in this module.
pub(crate) fn verify(loaded: &Loaded, dir: &Path) -> Result<Vec<Job>, CheckError> {
    if wanted_tests(loaded).is_empty() {
        return Ok(Vec::new());
    }
    let added = git::added_lines(&loaded.root, &loaded.base, &loaded.changes)?;
    python_tests::run(loaded, dir, &added)
}

/// `hard-eng format` repairs a finding of this job.
pub(crate) fn is_format(job: &Job) -> bool {
    let Outcome::Findings { locations, .. } = &job.outcome else {
        return false;
    };
    let is_order = |place: &Location| place.rule.as_deref() == Some(python::IMPORT_ORDER);
    job.name == jobs::PY_FORMAT || job.name == jobs::PY_LINT && locations.iter().any(is_order)
}

/// Writes the format of the changed Python files. The answer is one line, or the text of the failure.
pub(crate) fn format(
    root: &Path,
    changes: &[Change],
) -> Result<Option<Result<String, String>>, CheckError> {
    let Some(kind) = KINDS.iter().find(|kind| kind.job == jobs::PY_FORMAT) else {
        return Ok(None);
    };
    let files = Files::of(kind, root, changes);
    if files.judged.is_empty() {
        return Ok(None);
    }
    let program = supply::installed(python::TOOL).map_err(|said| {
        CheckError(format!(
            "{said}. Next step: run hard-eng tools install {}.",
            python::TOOL
        ))
    })?;
    python::write_format(&program, root, &files.judged).map(Some)
}
