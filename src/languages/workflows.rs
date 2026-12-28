use super::actions::{copy_all, write};
use super::before::leave_old;
use super::{
    Files, Run, Told, Tools, actions, agrees, report, started_files, switch_offs, text_of,
};
use crate::git;
use crate::report::Location;
use crate::work::{CheckError, has_modules_folder, io, is_yaml, path_args};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LINTER: &str = "actionlint";
const AUDITOR: &str = "zizmor";
const SHELL: &str = super::shell::TOOL;
pub(super) const TOOLS: [&str; 3] = [LINTER, AUDITOR, SHELL];
pub(super) const FOLDER: &str = ".github/workflows";
const LABEL: &str = "runner-label";
pub(super) const SYNTAX: &str = "syntax-check";
/// It asks for the `$/` path, which a project can write and need not.
const LEFT_OUT: &str = "self-repository";
/// A right to write for all jobs counts also when the workflow has one job, though the program calls that an opinion.
const RIGHTS: &str = "excessive-permissions";
const SETTINGS: [&str; 2] = [".github/actionlint.yaml", ".github/actionlint.yml"];

fn is_workflow(path: &str) -> bool {
    is_yaml(path) && Path::new(path).parent() == Some(Path::new(FOLDER))
}

pub(super) fn is_action(path: &str) -> bool {
    matches!(path.rsplit('/').next(), Some("action.yml" | "action.yaml")) && !is_workflow(path)
}

pub(super) fn is_file(path: &str) -> bool {
    is_workflow(path) || is_action(path) || SETTINGS.contains(&path)
}

#[derive(Deserialize)]
pub(super) struct Lint {
    pub(super) message: String,
    pub(super) filepath: String,
    pub(super) line: u32,
    pub(super) kind: String,
}

#[derive(Deserialize)]
struct Audit {
    ident: String,
    determinations: Weight,
    desc: String,
    locations: Vec<AuditPlace>,
}

#[derive(Deserialize)]
struct Weight {
    severity: String,
    persona: String,
}

impl Audit {
    /// The other answers of a stricter reader are opinions, such as a comment for each right.
    fn counts(&self) -> bool {
        let is_right_to_write = self.ident == RIGHTS && self.determinations.severity == "High";
        self.ident != LEFT_OUT && (self.determinations.persona == "Regular" || is_right_to_write)
    }
}

#[derive(Deserialize)]
struct AuditPlace {
    symbolic: Symbolic,
    concrete: Concrete,
}

#[derive(Deserialize)]
struct Symbolic {
    key: Key,
    annotation: String,
    kind: String,
}

#[derive(Deserialize)]
enum Key {
    Local { verbatim_path: String },
}

#[derive(Deserialize)]
struct Concrete {
    location: Span,
}

#[derive(Deserialize)]
struct Span {
    start_point: Point,
}

#[derive(Deserialize)]
struct Point {
    row: u32,
}

/// One file calls another, so the first program judges each workflow. The second one judges each file alone, so it reads the changed ones.
pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let workflows = run.files(|path| !has_modules_folder(path) && is_workflow(path));
    let own = files
        .judged
        .iter()
        .filter(|path| is_workflow(path) || is_action(path));
    let own = own.filter(|path| git::is_project_file(run.root, path));
    let audited: Vec<String> = own.cloned().collect();
    let mut told = programs(run, tools, &workflows, &audited)?;
    if told.fault.is_some() {
        return Ok(told);
    }
    leave_old(run, &mut told, |run, before| {
        let known = |paths: &[String]| -> Vec<String> {
            let files = paths.iter().filter_map(|path| before.files.get(path));
            files.map(|was| was.path.clone()).collect()
        };
        let run = before.run(run);
        Ok(programs(&run, tools, &known(&workflows), &known(&audited))?.findings)
    })?;
    told.findings
        .extend(switch_offs::added_in_steps(run, files)?);
    let lost = files.judged.iter();
    told.findings
        .extend(lost.flat_map(|path| started_files::of(run.root, path)));
    Ok(told)
}

fn programs(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    workflows: &[String],
    audited: &[String],
) -> Result<Told, CheckError> {
    let mut told = Told::default();
    if !workflows.is_empty() {
        match lint(run, workflows, tools)? {
            Ok((found, raw)) => {
                told.findings = found;
                told.reports = raw;
            }
            Err(why) => return Ok(Told::fault(why)),
        }
    }
    let actions: Vec<&String> = audited.iter().filter(|path| is_action(path)).collect();
    if !actions.is_empty() {
        match actions::lint(run, &actions, tools)? {
            Ok((found, raw)) => {
                told.findings.extend(found);
                told.reports.push(raw);
            }
            Err(why) => return Ok(Told::fault(why)),
        }
    }
    if audited.is_empty() {
        return Ok(told);
    }
    let is_broken = told
        .findings
        .iter()
        .any(|one| one.rule.as_deref() == Some(SYNTAX));
    match audit(run, audited, tools)? {
        Ok((found, raw)) => {
            told.findings.extend(found);
            told.reports.push(raw);
        }
        // It reads no file with a syntax fault, and the first program named the fault.
        Err(_) if is_broken => {}
        Err(why) => return Ok(Told::fault(why)),
    }
    Ok(told)
}

type Linted = Result<(Vec<Location>, Vec<Value>), String>;

/// The settings of the project count for its runner labels only, because they can also hide a finding. A pattern can fit each label, so it counts for none.
fn labels(root: &Path) -> Vec<String> {
    let texts = SETTINGS.iter().filter_map(|file| text_of(root, file));
    let settings = texts.filter_map(|text| yaml_serde::from_str::<Value>(&text).ok());
    let mut found = Vec::new();
    for settings in settings {
        let named = settings.pointer("/self-hosted-runner/labels");
        let named = named.and_then(Value::as_array).into_iter().flatten();
        let named = named.filter_map(Value::as_str);
        let plain = named.filter(|label| !label.contains(['*', '?', '[', '\\']));
        found.extend(plain.map(str::to_owned));
    }
    found
}

/// Actionlint with its report as JSON and with the pinned ShellCheck.
pub(super) fn linter(folder: &Path, tools: &Tools<'_, '_>) -> Result<Command, CheckError> {
    let mut command = tools.command(LINTER, folder)?;
    command
        .args([
            "-no-color",
            "-format",
            "{{json .}}",
            "-pyflakes=",
            "-shellcheck",
        ])
        .arg(tools.program(SHELL)?);
    Ok(command)
}

pub(super) fn started(
    command: Command,
    tools: &Tools<'_, '_>,
) -> Result<Result<(Vec<Lint>, Value), String>, CheckError> {
    let output = tools.output(LINTER, command)?;
    let read = report::<Vec<Lint>>(LINTER, &output, &[0, 1]);
    Ok(read.and_then(|(found, raw)| agrees(LINTER, &output, found.len()).map(|()| (found, raw))))
}

/// The text with `./` for `$/`, the place in the own repository that actionlint does not know, or none when it holds no such place.
fn with_known_places(text: &str) -> Option<String> {
    let mut is_changed = false;
    let lines = text.split_inclusive('\n').map(|line| {
        let rest = line.trim_start_matches([' ', '-', '{']);
        let named = rest
            .strip_prefix("uses:")
            .map(|rest| rest.trim_start_matches([' ', '"', '\'']));
        if named.is_none_or(|named| !named.starts_with("$/")) {
            return line.to_owned();
        }
        is_changed = true;
        line.replacen("$/", "./", 1)
    });
    let text = lines.collect();
    is_changed.then_some(text)
}

/// The project, or a copy of its workflows and actions when one of `workflows` has a place that actionlint does not know.
fn folder_to_read(run: &Run<'_>, workflows: &[String]) -> Result<PathBuf, CheckError> {
    let text = |file: &str| text_of(run.root, file).unwrap_or_default();
    let mut known = workflows.iter().map(|file| with_known_places(&text(file)));
    if !known.any(|text| text.is_some()) {
        return Ok(run.root.to_owned());
    }
    let place = run.dir.join("workflows.known");
    copy_all(run, &place)?;
    for file in run.files(is_workflow) {
        let text = text(&file);
        write(
            &place.join(&file),
            &with_known_places(&text).unwrap_or(text),
        )?;
    }
    Ok(place)
}

fn lint(run: &Run<'_>, workflows: &[String], tools: &Tools<'_, '_>) -> Result<Linted, CheckError> {
    let folder = folder_to_read(run, workflows)?;
    let start = |labels: &[String]| -> Result<_, CheckError> {
        let settings = run.dir.join("workflows.settings.yaml");
        let text = json!({ "self-hosted-runner": { "labels": labels } }).to_string();
        fs::write(&settings, text).map_err(io)?;
        let mut command = linter(&folder, tools)?;
        command.arg("-config-file").arg(settings);
        command.args(path_args(workflows));
        started(command, tools)
    };
    let (mut found, raw) = match start(&[])? {
        Ok(read) => read,
        Err(why) => return Ok(Err(why)),
    };
    let mut reports = vec![raw];
    let labels = labels(run.root);
    if !labels.is_empty() && found.iter().any(|one| one.kind == LABEL) {
        let (known, raw) = match start(&labels)? {
            Ok(read) => read,
            Err(why) => return Ok(Err(why)),
        };
        let place = |one: &Lint| (one.filepath.clone(), one.line);
        let unknown: BTreeSet<_> = known
            .iter()
            .filter(|one| one.kind == LABEL)
            .map(place)
            .collect();
        found.retain(|one| one.kind != LABEL || unknown.contains(&place(one)));
        reports.push(raw);
    }
    let findings = found.into_iter().map(|one| Location {
        file: one.filepath,
        line: Some(one.line),
        rule: Some(one.kind),
        message: Some(one.message),
    });
    Ok(Ok((findings.collect(), reports)))
}

fn audit(
    run: &Run<'_>,
    files: &[String],
    tools: &Tools<'_, '_>,
) -> Result<Result<(Vec<Location>, Value), String>, CheckError> {
    let mut command = tools.command(AUDITOR, run.root)?;
    command
        .args([
            "--offline",
            "--no-config",
            "--no-ignores",
            "--no-progress",
            "--strict-collection",
            "--persona=pedantic",
            "--format=json-v1",
        ])
        .args(path_args(files));
    let output = tools.output(AUDITOR, command)?;
    // From 11 on the code tells the highest severity of the findings.
    let read = report::<Vec<Audit>>(AUDITOR, &output, &[0, 11, 12, 13, 14]);
    let read =
        read.and_then(|(found, raw)| agrees(AUDITOR, &output, found.len()).map(|()| (found, raw)));
    Ok(read.and_then(|(found, raw)| {
        let own = found.into_iter().filter(Audit::counts);
        let findings: Result<Vec<Location>, String> = own.map(place).collect();
        Ok((findings?, raw))
    }))
}

fn place(one: Audit) -> Result<Location, String> {
    let main = one
        .locations
        .iter()
        .find(|place| place.symbolic.kind == "Primary")
        .ok_or_else(|| format!("{AUDITOR} names no place for {}", one.ident))?;
    let Key::Local { verbatim_path } = &main.symbolic.key;
    Ok(Location {
        file: verbatim_path.clone(),
        line: Some(main.concrete.location.start_point.row + 1),
        rule: Some(one.ident),
        message: Some(format!("{}: {}", one.desc, main.symbolic.annotation)),
    })
}
