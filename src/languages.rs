//! The jobs of `check` for Python, shell scripts, stylesheets and workflow files. Each one starts a pinned program and reads its own report.

mod actions;
mod before;
mod deno;
pub(crate) use deno::is_of_deno;
mod deno_tests;
mod python;
mod python_circles;
mod python_code;
mod python_names;
mod python_tests;
pub(crate) mod python_types;
pub(crate) use python_code::is_test_file as is_python_test;
pub(crate) use python_tests::replay as python_replay;
pub(crate) use python_types::hosted_installs;
mod python_version;
mod python_whole;
mod risky_code;
mod shell;
mod started_files;
mod styles;
mod switch_offs;
mod workflows;

use crate::apple;
use crate::booking::{self, Booking};
use crate::git::{self, Added, Change};
use crate::jobs;
use crate::owed::Why;
use crate::reformatted::Reformatted;
use crate::report::{Location, Outcome};
use crate::store::Store;
use crate::supply::{self, Answer};
use crate::tools::Proof;
use crate::work::{self, CheckError, Job, Loaded, TempFolder, has_modules_folder, identity, io};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::thread;

/// Files that an agent pack brings along. They are the work of the pack and not of the project.
const PACKS: [&str; 3] = [".agents/", ".claude/", ".hooks/"];
const NAMED: usize = 3;

pub(crate) struct Run<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dir: &'a Path,
    pub(crate) base: &'a str,
    pub(crate) tree: &'a str,
    pub(crate) changes: &'a [Change],
    pub(crate) added: &'a Added,
    /// Each file that Git lists.
    pub(crate) listed: &'a BTreeSet<String>,
    pub(crate) store: Option<&'a Store>,
    pub(crate) proof: Proof,
    pub(crate) old: &'a before::OldTexts,
}

/// A run beside the other jobs of `check`. No return leaves it behind.
pub(crate) struct Started(Option<thread::JoinHandle<Result<Ended, CheckError>>>);

/// The answers, and the reports to store when the project kept its state: the key and the text.
pub(crate) type Ended = (Vec<Answer>, Vec<Kept>);
type Kept = (String, Vec<u8>);

/// What the run reads, held by its own thread.
pub(crate) struct Own {
    pub(crate) root: PathBuf,
    pub(crate) dir: PathBuf,
    pub(crate) base: String,
    pub(crate) tree: String,
    pub(crate) changes: Vec<Change>,
    pub(crate) added: Arc<Added>,
    pub(crate) listed: BTreeSet<String>,
    pub(crate) store: Option<Store>,
    pub(crate) proof: Proof,
}

impl Started {
    pub(crate) fn new(own: Own) -> Started {
        Started(Some(thread::spawn(move || {
            let old = before::OldTexts::default();
            run(&Run {
                root: &own.root,
                dir: &own.dir,
                base: &own.base,
                tree: &own.tree,
                changes: &own.changes,
                added: &own.added,
                listed: &own.listed,
                store: own.store.as_ref(),
                proof: own.proof,
                old: &old,
            })
        })))
    }

    pub(crate) fn is_over(&self) -> bool {
        self.0.as_ref().is_none_or(thread::JoinHandle::is_finished)
    }

    pub(crate) fn ended(mut self) -> Result<Ended, CheckError> {
        let stopped = || CheckError("the jobs for other languages stopped".into());
        let thread = self.0.take().ok_or_else(stopped)?;
        thread.join().map_err(|_| stopped())?
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        if let Some(thread) = self.0.take() {
            let _ = thread.join();
        }
    }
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
    /// The same, and a deleted file counts because another one can name it.
    Named,
    /// The job judges all files that belong together, so a deleted or a generated file counts too.
    Whole,
}

struct Kind {
    job: &'static str,
    reach: Reach,
    tools: &'static [&'static str],
    is_wanted: fn(&Path, &str) -> bool,
    /// The answer from the store, when no program has to start for it.
    known: fn(&Run<'_>, &Files) -> Option<Told>,
    start: fn(&Run<'_>, &Files, &mut Tools<'_, '_>) -> Result<Told, CheckError>,
}

const KINDS: [Kind; 9] = [
    Kind {
        job: jobs::PY_FORMAT,
        reach: Reach::File,
        tools: &[python::TOOL],
        is_wanted: |_, path| python::is_source(path),
        known: |_, _| None,
        start: python::format,
    },
    Kind {
        job: jobs::PY_LINT,
        reach: Reach::File,
        tools: &[python::TOOL],
        is_wanted: |_, path| python::is_source(path),
        known: |_, _| None,
        start: python::lint,
    },
    Kind {
        job: jobs::PY_TYPES,
        reach: Reach::Whole,
        tools: &[python_types::TOOL],
        is_wanted: python_types::is_input,
        known: |_, _| None,
        start: python_types::judge,
    },
    Kind {
        job: jobs::PY_WHOLE,
        reach: Reach::Whole,
        tools: &python_whole::TOOLS,
        is_wanted: python_whole::is_input,
        known: |_, _| None,
        start: python_whole::judge,
    },
    Kind {
        job: jobs::DENO_TYPES,
        reach: Reach::Whole,
        tools: &[deno::TOOL],
        is_wanted: deno::is_input,
        known: |_, _| None,
        start: deno::judge,
    },
    Kind {
        job: jobs::WORKFLOWS,
        reach: Reach::Whole,
        tools: &workflows::TOOLS,
        is_wanted: |root, path| {
            workflows::is_file(path) || !started_files::of(root, path).is_empty()
        },
        known: |_, _| None,
        start: workflows::judge,
    },
    Kind {
        job: jobs::SHELL,
        reach: Reach::Named,
        tools: &[shell::TOOL],
        is_wanted: shell::is_wanted,
        known: |_, _| None,
        start: shell::judge,
    },
    Kind {
        job: jobs::STYLES,
        reach: Reach::File,
        tools: &[styles::TOOL],
        is_wanted: |_, path| styles::is_sheet(path),
        known: |_, _| None,
        start: styles::judge,
    },
    Kind {
        job: jobs::RISKY_CODE,
        reach: Reach::File,
        tools: &risky_code::TOOLS,
        is_wanted: risky_code::is_judged,
        known: risky_code::known,
        start: risky_code::judge,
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
            .partition(|path| kind.reach != Reach::Whole && is_generated(root, path));
        Files {
            judged,
            generated,
            packs,
        }
    }

    fn note(&self) -> Option<String> {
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
        (!parts.is_empty()).then(|| parts.join("; "))
    }
}

fn is_in_pack(path: &str) -> bool {
    PACKS.iter().any(|folder| path.starts_with(folder)) || crate::foreign::is_in_skills(path)
}

fn is_generated(root: &Path, path: &str) -> bool {
    text_of(root, path).is_some_and(|text| {
        crate::rules::is_generated(path, &text) || shell::is_written(path, &text)
    })
}

fn text_of(root: &Path, path: &str) -> Option<String> {
    git::read_project_file(root, path).and_then(|bytes| String::from_utf8(bytes).ok())
}

fn changed<'a>(
    kind: &'a Kind,
    root: &'a Path,
    changes: &'a [Change],
) -> impl Iterator<Item = &'a str> {
    let takes_deleted = kind.reach != Reach::File;
    let reached = changes.iter().filter(move |change| {
        let path = &change.path;
        !has_modules_folder(path)
            && (kind.is_wanted)(root, path)
            && (takes_deleted && change.deleted || git::is_project_file(root, path))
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

pub(crate) fn is_shell(root: &Path, path: &str) -> bool {
    shell::is_script(root, path) || shell::is_unread(root, path)
}

/// A file in a language of this module that no job of its language reads.
pub(crate) fn is_passed_over(root: &Path, path: &str) -> bool {
    let is_script = shell::is_script(root, path) || python::is_source(path);
    is_script && is_in_pack(path) || shell::is_unread(root, path)
}

/// A job of `ran` read the file.
pub(crate) fn is_read(root: &Path, path: &str, ran: impl Fn(&str) -> bool) -> bool {
    let reads =
        |kind: &Kind| kind.job != jobs::RISKY_CODE && ran(kind.job) && (kind.is_wanted)(root, path);
    !is_in_pack(path) && !has_modules_folder(path) && KINDS.iter().any(reads)
}

/// What the reports of the programs say. A fault means that no answer can be trusted.
#[derive(Default)]
struct Told {
    findings: Vec<Location>,
    reports: Vec<Value>,
    fault: Option<String>,
    /// What the job could not judge in files that it read.
    note: Option<String>,
    /// The findings that the base commit has on the same lines.
    old: Vec<Location>,
    kept: Vec<Kept>,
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
        // A cause stands on the line behind these words, so it costs none of the four.
        let mut left = 4;
        let said: Vec<&str> = lines
            .take_while(|line| {
                let is_kept = left > 0;
                left -= usize::from(is_kept && !line.ends_with("Caused by:"));
                is_kept
            })
            .collect();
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

fn run(run: &Run<'_>) -> Result<Ended, CheckError> {
    let wanted = wanted(run.root, run.changes);
    let kinds = KINDS.iter().filter(|kind| wanted.contains(&kind.job));
    thread::scope(|scope| {
        let started: Vec<_> = kinds
            .map(|kind| scope.spawn(move || answer(run, kind)))
            .collect();
        let stopped = |_| Err(CheckError("a job for another language stopped".into()));
        let mut ended = Ended::default();
        for one in started {
            let (answer, kept) = one.join().unwrap_or_else(stopped)?;
            ended.0.push(answer);
            ended.1.extend(kept);
        }
        Ok(ended)
    })
}

fn answer(run: &Run<'_>, kind: &Kind) -> Result<(Answer, Vec<Kept>), CheckError> {
    let files = Files::of(kind, run.root, run.changes);
    if let Some(told) = (kind.known)(run, &files) {
        return done(run, kind, &files, told, true);
    }
    let mut programs = Vec::new();
    for name in kind.tools {
        match supply::installed_by(name, run.proof) {
            Ok(program) => programs.push((*name, program)),
            Err(said) => {
                let owed = Answer::Owed {
                    name: kind.job,
                    why: Why::NoTool,
                    said,
                    command: format!("hard-eng tools install {name}"),
                };
                return Ok((owed, Vec::new()));
            }
        }
    }
    let told = if files.judged.is_empty() {
        Told::default()
    } else {
        booking::run(run.root, kind.job, BTreeSet::<&str>::new(), |lease| {
            let mut tools = Tools { programs, lease };
            (kind.start)(run, &files, &mut tools)
        })?
    };
    done(run, kind, &files, told, false)
}

fn done(
    run: &Run<'_>,
    kind: &Kind,
    files: &Files,
    told: Told,
    hit: bool,
) -> Result<(Answer, Vec<Kept>), CheckError> {
    let done = Answer::Done {
        job: answer_of(run.root, run.dir, kind.job, &told, &files.judged)?,
        hit,
        note: joined(kind.job, [told.note, before::note(&told.old), files.note()]),
    };
    Ok((done, told.kept))
}

/// Takes the findings of `risky-code` out in files with no change but the format, as `js-lint` does.
pub(crate) fn without_format_only(
    answers: &mut [Answer],
    reformatted: &Reformatted<'_>,
) -> Result<(), CheckError> {
    for answer in answers {
        let Answer::Done { job, note, .. } = answer else {
            continue;
        };
        let Outcome::Findings { locations, .. } = &job.outcome else {
            continue;
        };
        if job.name != jobs::RISKY_CODE {
            continue;
        }
        let named = locations.iter().map(|one| one.file.as_str()).collect();
        let mut left = reformatted.sides(&named)?;
        left.retain(|_, sides| sides.is_format_only());
        let (dropped, kept): (Vec<Location>, Vec<Location>) = locations
            .iter()
            .cloned()
            .partition(|one| left.contains_key(&one.file));
        if dropped.is_empty() {
            continue;
        }
        let body = fs::read(&job.evidence).map_err(io)?;
        let mut body: Value = serde_json::from_slice(&body).map_err(|error| {
            CheckError(format!("the evidence of {} is not JSON: {error}", job.name))
        })?;
        body["findings"] = findings_json(&kept);
        body["format_only"] = findings_json(&dropped);
        fs::write(&job.evidence, body.to_string()).map_err(io)?;
        let (file, finding) = (some(left.len(), "file"), some(dropped.len(), "finding"));
        let said = format!("{file} with no change but the format, {finding} left out");
        *note = Some(match note.take() {
            Some(first) => format!("{first}; {said}"),
            None => format!("{}: {said}", job.name),
        });
        job.outcome = Told {
            findings: kept,
            ..Told::default()
        }
        .outcome();
    }
    Ok(())
}

fn some(count: usize, what: &str) -> String {
    format!("{count} {what}{}", if count == 1 { "" } else { "s" })
}

fn findings_json(findings: &[Location]) -> Value {
    let found = findings.iter().map(|place| {
        json!({
            "file": place.file,
            "line": place.line,
            "rule": place.rule,
            "message": place.message,
        })
    });
    found.collect()
}

fn joined(job: &str, parts: [Option<String>; 3]) -> Option<String> {
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    (!parts.is_empty()).then(|| format!("{job}: {}", parts.join("; ")))
}

fn answer_of(
    root: &Path,
    dir: &Path,
    name: &'static str,
    told: &Told,
    files: &[String],
) -> Result<Job, CheckError> {
    let body = json!({
        "files": files,
        "findings": findings_json(&told.findings),
        "old": findings_json(&told.old),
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
    let mut wanted = python_tests::wanted(loaded);
    wanted.extend((!matches!(apple::due(loaded), Ok(None))).then_some(jobs::APPLE));
    wanted.extend(deno_tests::wanted(loaded));
    wanted
}

/// The changed Python files that no job of `verify` reads.
pub(crate) fn untested(loaded: &Loaded) -> BTreeSet<String> {
    python_tests::untested(loaded)
}

/// Runs the tests of the languages in this module.
pub(crate) fn verify(loaded: &Loaded, dir: &Path) -> Result<python_tests::Verified, CheckError> {
    let mut verified = python_tests::Verified::default();
    if wanted_tests(loaded).is_empty() {
        return Ok(verified);
    }
    let added = git::added_lines(&loaded.root, &loaded.base, &loaded.changes)?;
    if !python_tests::wanted(loaded).is_empty() {
        verified = python_tests::run(loaded, dir, &added)?;
    }
    if let Some(asked) = apple::due(loaded)? {
        verified.jobs.extend(apple::job(asked, dir)?);
    }
    let of_deno = deno_tests::run(loaded, dir, &added)?;
    verified.jobs.extend(of_deno.jobs);
    verified.notes.extend(of_deno.notes);
    Ok(verified)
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
pub(crate) fn format(loaded: &Loaded) -> Result<Option<Result<String, String>>, CheckError> {
    let (root, changes) = (loaded.root.as_path(), loaded.changes.as_slice());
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
    let place = TempFolder::create("hard-eng-format")?;
    let tree = if changes.iter().any(|change| change.deleted) {
        git::TreeHasher::new(root).hash()?
    } else {
        String::new()
    };
    let run = Run {
        root,
        dir: place.path(),
        base: &loaded.base,
        tree: &tree,
        changes,
        added: &Added::default(),
        listed: &git::tree_paths(root, "")?.into_iter().collect(),
        store: None,
        proof: Proof::Content,
        old: &before::OldTexts::default(),
    };
    python::write_format(&run, &program, &files.judged).map(Some)
}
