//! Actionlint reads workflows only. So a changed `action.yml` is judged through a workflow that starts it and that has its steps.

use super::workflows::{FOLDER, SYNTAX, is_action, linter, started};
use super::{Run, Tools, text_of};
use crate::git;
use crate::graph::join;
use crate::report::Location;
use crate::work::{CheckError, io};
use ast_grep_core::AstGrep;
use ast_grep_language::SupportLang;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Component, Path};

/// The keys of an action that name a file beside it.
const FILES: [&str; 7] = [
    "main",
    "pre",
    "post",
    "image",
    "entrypoint",
    "pre-entrypoint",
    "post-entrypoint",
];
/// What GitHub knows in a step of an action. A step of a workflow can have more.
const STEP: [&str; 10] = [
    "continue-on-error",
    "env",
    "id",
    "if",
    "name",
    "run",
    "shell",
    "uses",
    "with",
    "working-directory",
];
/// Values that a workflow has and an action does not.
const OF_WORKFLOWS: [&str; 3] = ["needs", "secrets", "vars"];
/// The first line of the steps in the workflow that `workflow` writes.
const STEPS_AT: usize = 3;

type Linted = Result<(Vec<Location>, Value), String>;

/// A file of the project from a path beside an action, or none when it leads out.
fn beside(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(name) => parts.push(name.to_str()?),
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

fn write(place: &Path, text: &str) -> Result<(), CheckError> {
    if let Some(above) = place.parent() {
        fs::create_dir_all(above).map_err(io)?;
    }
    fs::write(place, text).map_err(io)
}

/// The file `lost` as the action names it.
pub(super) fn named(path: &str, action: &Value, lost: &str) -> Vec<String> {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let named = FILES
        .iter()
        .filter_map(|key| action.pointer(&format!("/runs/{key}"))?.as_str());
    named
        .filter(|name| beside(folder, name).as_deref() == Some(lost))
        .map(str::to_owned)
        .collect()
}

/// The action with an empty file for each one that it names and the project has.
fn copy(root: &Path, place: &Path, path: &str, text: &str) -> Result<(), CheckError> {
    write(&place.join(path), text)?;
    let action: Value = yaml_serde::from_str(text).unwrap_or_default();
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let named = FILES
        .iter()
        .filter_map(|key| action.pointer(&format!("/runs/{key}"))?.as_str());
    for file in named.filter_map(|name| beside(folder, name)) {
        if git::is_project_file(root, &file) && !git::is_ignored(root, Path::new(&file))? {
            write(&place.join(file), "")?;
        }
    }
    Ok(())
}

fn table(value: Option<&Value>) -> Map<String, Value> {
    value
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// Actionlint refuses an empty section.
fn with(name: &str, section: Map<String, Value>) -> Map<String, Value> {
    let is_there = !section.is_empty();
    let entry = (name.to_owned(), Value::Object(section));
    is_there.then_some(entry).into_iter().collect()
}

/// One line for the head, one for the start of the action, and one for each of its steps.
fn workflow(path: &str, action: &Value) -> String {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let inputs = table(action.get("inputs"));
    let taken: Map<String, Value> = inputs
        .keys()
        .map(|name| (name.clone(), json!({ "type": "string" })))
        .collect();
    // An old input keeps its name for old callers, and a new one must not use it.
    let is_new = |(_, input): &(&String, &Value)| input.get("deprecationMessage").is_none();
    let given: Map<String, Value> = inputs
        .iter()
        .filter(is_new)
        .map(|(name, _)| (name.clone(), json!("a")))
        .collect();
    let outputs: Map<String, Value> = table(action.get("outputs"))
        .into_iter()
        .filter_map(|(name, output)| Some((name, output.get("value")?.clone())))
        .collect();
    let head = json!({ "workflow_call": with("inputs", taken) });
    let mut start = with("with", given);
    start.insert("uses".to_owned(), json!(format!("./{folder}")));
    let mut job = with("outputs", outputs);
    job.insert("runs-on".to_owned(), json!("ubuntu-latest"));
    // The caller of an action has a matrix or none, so its names are open.
    job.insert(
        "strategy".to_owned(),
        json!({ "matrix": "${{ fromJSON(vars.MATRIX) }}" }),
    );
    let start = Value::Object(start);
    let job = Value::Object(job).to_string();
    let job = job.strip_suffix('}').unwrap_or(&job);
    let mut text = format!(
        "{{\"on\": {head}, \"jobs\": {{\"start\": {{\"runs-on\": \"ubuntu-latest\", \"steps\": [\n{start}\n]}}, \"steps\": {job}, \"steps\": ["
    );
    let steps = action.pointer("/runs/steps").and_then(Value::as_array);
    let steps = steps.map(Vec::as_slice).unwrap_or_default();
    for (number, step) in steps.iter().enumerate() {
        text += if number == 0 { "\n" } else { ",\n" };
        text += &with_plain_shell(step).to_string();
    }
    if steps.is_empty() {
        text += "\n{\"run\": \"true\"}";
    }
    text + "\n]}}}\n"
}

/// An action can take its shell from an input, and a workflow cannot.
fn with_plain_shell(step: &Value) -> Value {
    let mut step = step.clone();
    if let Some(shell) = step.get_mut("shell")
        && shell.as_str().is_some_and(|shell| shell.contains("${{"))
    {
        *shell = json!("bash");
    }
    step
}

/// The line of `runs`, and the line of each of its steps.
fn lines(text: &str) -> (u32, Vec<u32>) {
    let tree = AstGrep::new(text, SupportLang::Yaml);
    let root = tree.root();
    let line = |row: usize| u32::try_from(row + 1).unwrap_or(1);
    let is_pair = |node: &ast_grep_core::Node<'_, _>, name: &str| {
        node.kind() == "block_mapping_pair"
            && node.field("key").is_some_and(|key| key.text() == name)
    };
    let mut nodes = root.dfs();
    let Some(runs) = nodes.find(|node| is_pair(node, "runs")) else {
        return (1, Vec::new());
    };
    let steps = runs.dfs().find(|node| is_pair(node, "steps"));
    let list = steps.and_then(|steps| {
        let mut inner = steps.dfs();
        inner.find(|node| node.kind() == "block_sequence")
    });
    let items = list.map(|list| {
        let items = list
            .children()
            .filter(|item| item.kind() == "block_sequence_item");
        items.map(|item| line(item.start_pos().line())).collect()
    });
    (line(runs.start_pos().line()), items.unwrap_or_default())
}

/// GitHub starts no action with such a step, and actionlint says nothing of it.
fn without_shell(action: &Value) -> Vec<usize> {
    let steps = action.pointer("/runs/steps").and_then(Value::as_array);
    let steps = steps
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .enumerate();
    steps
        .filter(|(_, step)| step.get("run").is_some() && step.get("shell").is_none())
        .map(|(number, _)| number)
        .collect()
}

/// The keys of each step that GitHub refuses in an action.
fn unknown_keys(action: &Value) -> Vec<(usize, String)> {
    let steps = action.pointer("/runs/steps").and_then(Value::as_array);
    let steps = steps.map(Vec::as_slice).unwrap_or_default();
    let keys = steps.iter().enumerate().flat_map(|(number, step)| {
        let keys = step.as_object().into_iter().flat_map(Map::keys);
        keys.map(move |key| (number, key.clone()))
    });
    keys.filter(|(_, key)| !STEP.contains(&key.as_str()))
        .collect()
}

/// GitHub gives an action no secrets. The workflow that stands for it here has them, so actionlint says nothing.
fn of_workflows(text: &str) -> Vec<(u32, &'static str)> {
    let named = |line: &str| {
        let mut inside = line.split("${{").skip(1);
        inside.find_map(|rest| {
            let inner = rest.split("}}").next().unwrap_or(rest);
            // Each second part stands in quotes.
            let inner: Vec<&str> = inner.split('\'').step_by(2).collect();
            let inner = inner.join(" ");
            let mut words = inner.split(|c: char| !(c.is_alphanumeric() || "_-.'".contains(c)));
            words.find_map(|word| {
                let first = word.split('.').next()?;
                OF_WORKFLOWS.into_iter().find(|one| *one == first)
            })
        })
    };
    let code = text.lines().zip(1..);
    code.filter(|(line, _)| !line.trim_start().starts_with('#'))
        .filter_map(|(line, number)| Some((number, named(line)?)))
        .collect()
}

/// The findings of the changed actions.
pub(super) fn lint(
    run: &Run<'_>,
    changed: &[&String],
    tools: &Tools<'_, '_>,
) -> Result<Linted, CheckError> {
    let place = run.dir.join("workflows.actions");
    fs::create_dir_all(place.join(".git")).map_err(io)?;
    for path in run.files(is_action) {
        let text = text_of(run.root, &path).unwrap_or_default();
        copy(run.root, &place, &path, &text)?;
    }
    let mut own = Vec::new();
    let mut silent = Vec::new();
    for (number, path) in changed.iter().enumerate() {
        let text = text_of(run.root, path).unwrap_or_default();
        // The second program names a file that is no YAML.
        let Ok(action) = yaml_serde::from_str::<Value>(&text) else {
            continue;
        };
        let file = join(FOLDER, &format!("{number}.yaml"));
        write(&place.join(&file), &workflow(path, &action))?;
        let at = lines(&text);
        silent.extend(without_shell(&action).into_iter().map(|step| Location {
            file: (*path).clone(),
            line: Some(at.1.get(step).copied().unwrap_or(at.0)),
            rule: Some(SYNTAX.to_owned()),
            message: Some(
                "a step of an action with run needs its own shell, such as shell: bash".to_owned(),
            ),
        }));
        silent.extend(
            unknown_keys(&action)
                .into_iter()
                .map(|(step, key)| Location {
                    file: (*path).clone(),
                    line: Some(at.1.get(step).copied().unwrap_or(at.0)),
                    rule: Some(SYNTAX.to_owned()),
                    message: Some(format!("a step of an action cannot have {key}")),
                }),
        );
        silent.extend(
            of_workflows(&text)
                .into_iter()
                .map(|(line, name)| Location {
                    file: (*path).clone(),
                    line: Some(line),
                    rule: Some("expression".to_owned()),
                    message: Some(format!(
                        "an action has no {name}. Take the value as an input of the action"
                    )),
                }),
        );
        own.push((file, *path, at));
    }
    if own.is_empty() {
        return Ok(Ok((Vec::new(), Value::Null)));
    }
    let mut command = linter(&place, tools)?;
    command.args(own.iter().map(|(file, ..)| file));
    let (found, raw) = match started(command, tools)? {
        Ok(read) => read,
        Err(why) => return Ok(Err(why)),
    };
    let findings = found.into_iter().filter_map(|one| {
        let (_, path, (runs, steps)) = own.iter().find(|(file, ..)| *file == one.filepath)?;
        let step = (one.line as usize).checked_sub(STEPS_AT + 1);
        let line = step.and_then(|step| steps.get(step)).unwrap_or(runs);
        Some(Location {
            file: (*path).clone(),
            line: Some(*line),
            rule: Some(one.kind),
            message: Some(one.message),
        })
    });
    Ok(Ok((findings.chain(silent).collect(), raw)))
}
