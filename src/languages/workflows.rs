use super::{Files, Run, Told, Tools, agrees, report, switch_offs};
use crate::git;
use crate::report::Location;
use crate::work::{CheckError, has_modules_folder, io, path_args};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const LINTER: &str = "actionlint";
const AUDITOR: &str = "zizmor";
const SHELL: &str = super::shell::TOOL;
pub(super) const TOOLS: [&str; 3] = [LINTER, AUDITOR, SHELL];
const FOLDER: &str = ".github/workflows";
const LABEL: &str = "runner-label";
const SYNTAX: &str = "syntax-check";
/// Actionlint asks for the declaration of each runner label of the project, and it refuses the `$/` path that the second one asks for.
const LEFT_OUT: [&str; 2] = ["self-hosted-runner", "self-repository"];
const SETTINGS: [&str; 2] = [".github/actionlint.yaml", ".github/actionlint.yml"];

fn is_yaml(path: &str) -> bool {
    path.ends_with(".yml") || path.ends_with(".yaml")
}

fn is_workflow(path: &str) -> bool {
    is_yaml(path) && Path::new(path).parent() == Some(Path::new(FOLDER))
}

fn is_action(path: &str) -> bool {
    matches!(path.rsplit('/').next(), Some("action.yml" | "action.yaml")) && !is_workflow(path)
}

pub(super) fn is_file(path: &str) -> bool {
    is_workflow(path) || is_action(path) || SETTINGS.contains(&path)
}

#[derive(Deserialize)]
struct Lint {
    message: String,
    filepath: String,
    line: u32,
    kind: String,
}

#[derive(Deserialize)]
struct Audit {
    ident: String,
    desc: String,
    locations: Vec<AuditPlace>,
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

/// One file calls another, so each workflow is judged with each changed action.
pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let all = git::tree_files(run.root, "")?;
    let own = all.into_iter().filter(|path| !has_modules_folder(path));
    let workflows: Vec<String> = own.filter(|path| is_workflow(path)).collect();
    let actions = files
        .judged
        .iter()
        .filter(|path| is_action(path) && git::is_project_file(run.root, path))
        .cloned();
    let audited: Vec<String> = workflows.iter().cloned().chain(actions).collect();
    let mut told = Told::default();
    if !workflows.is_empty() {
        match lint(run, &workflows, tools)? {
            Ok((found, raw)) => {
                told.findings = found;
                told.reports = raw;
            }
            Err(why) => return Ok(Told::fault(why)),
        }
    }
    told.findings
        .extend(switch_offs::added_in_steps(run, files));
    if audited.is_empty() {
        return Ok(told);
    }
    let is_broken = told
        .findings
        .iter()
        .any(|one| one.rule.as_deref() == Some(SYNTAX));
    match audit(run, &audited, tools)? {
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

fn lint(run: &Run<'_>, workflows: &[String], tools: &Tools<'_, '_>) -> Result<Linted, CheckError> {
    let empty = run.dir.join("workflows.settings.yaml");
    fs::write(&empty, "{}\n").map_err(io)?;
    let shell = tools.program(SHELL)?.to_owned();
    let start = |settings: Option<&Path>| -> Result<_, CheckError> {
        let mut command = tools.command(LINTER, run.root)?;
        if let Some(settings) = settings {
            command.arg("-config-file").arg(settings);
        }
        command
            .args([
                "-no-color",
                "-format",
                "{{json .}}",
                "-pyflakes=",
                "-shellcheck",
            ])
            .arg(&shell)
            .args(path_args(workflows));
        let output = tools.output(LINTER, command)?;
        let read = report::<Vec<Lint>>(LINTER, &output, &[0, 1]);
        Ok(read
            .and_then(|(found, raw)| agrees(LINTER, &output, found.len()).map(|()| (found, raw))))
    };
    let (mut found, raw) = match start(Some(&empty))? {
        Ok(read) => read,
        Err(why) => return Ok(Err(why)),
    };
    let mut reports = vec![raw];
    let has_settings = SETTINGS
        .iter()
        .any(|file| git::is_project_file(run.root, file));
    if has_settings && found.iter().any(|one| one.kind == LABEL) {
        // The settings of the project count for its runner labels only, because they can also hide a finding.
        let (known, raw) = match start(None)? {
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
            "--persona=auditor",
            "--format=json-v1",
        ])
        .args(path_args(files));
    let output = tools.output(AUDITOR, command)?;
    // From 11 on the code tells the highest severity of the findings.
    let read = report::<Vec<Audit>>(AUDITOR, &output, &[0, 11, 12, 13, 14]);
    let read =
        read.and_then(|(found, raw)| agrees(AUDITOR, &output, found.len()).map(|()| (found, raw)));
    Ok(read.and_then(|(found, raw)| {
        let own = found
            .into_iter()
            .filter(|one| !LEFT_OUT.contains(&one.ident.as_str()));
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
