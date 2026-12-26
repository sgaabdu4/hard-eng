//! A finished MCP call as the run of a service row. It reads only what the client sent.

use crate::criteria::ServiceCall;
use crate::git;
use crate::service::{self, ServiceRow};
use crate::service_record::{Found, Inputs, Place};
use crate::stored_proof;
use crate::work::CheckError;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// The line for the agent, when a row asks for this tool. `base` is asked for only then.
pub(crate) fn heard(
    root: &Path,
    base: &dyn Fn() -> Option<String>,
    tool: &str,
    input: &Value,
    answer: Option<&Value>,
) -> Option<String> {
    let call = Call {
        root,
        base,
        tool,
        input,
        answer,
    };
    match call.record() {
        Ok(lines) => (!lines.is_empty()).then(|| lines.join("\n")),
        Err(error) => Some(format!(
            "Hard Eng: this call of {tool} could not be recorded: {error}. Next step: repair that, then call the tool again."
        )),
    }
}

struct Call<'a> {
    root: &'a Path,
    /// Not known in a clone with no base branch; then each row counts as one of this change.
    base: &'a dyn Fn() -> Option<String>,
    tool: &'a str,
    input: &'a Value,
    /// None when the client told that the call failed.
    answer: Option<&'a Value>,
}

impl Call<'_> {
    fn record(&self) -> Result<Vec<String>, CheckError> {
        let mut lines = Vec::new();
        for found in git::files_now_holding(self.root, &[self.tool], &["*.json"])? {
            let file = git::plain_path(found.as_bytes());
            let Some(body) = git::read_project_file(self.root, &found) else {
                continue;
            };
            if !stored_proof::is_criteria(&file, &body) {
                continue;
            }
            let Ok(text) = String::from_utf8(body) else {
                continue;
            };
            let reading = service::read(&text);
            for row in service::rows(&reading, &text) {
                if matches!(row.call, ServiceCall::Tool(tool) if tool == self.tool) {
                    lines.extend(self.of_row(&file, row)?);
                }
            }
        }
        Ok(lines)
    }

    fn of_row(&self, file: &str, row: ServiceRow<'_>) -> Result<Option<String>, CheckError> {
        let landed: Vec<String> = (self.base)().into_iter().collect();
        if service::is_settled(self.root, &landed, file, &row.raw)? {
            return Ok(None);
        }
        let (tool, id) = (self.tool, row.id);
        let is_asked = holds(self.input, &row.raw["proof"]["input"]);
        let is_failed = self.answer.is_none_or(is_error);
        let place = Place::of(self.root, file, &row.raw)?;
        let is_held = matches!(place.read(), Found::Record(record) if record.failure.is_none());
        if is_held && is_asked && is_failed {
            let why = format!("the last call of {tool} with the input of the row failed");
            self.write(place, Some(why))?;
            return Ok(Some(format!(
                "Hard Eng: the call of {tool} failed, so row {id} of {file} has no pass any more. Next step: repair what failed, then call the tool again with the input of the row."
            )));
        }
        // The client shows a failed call itself, so it is told only when it takes back a pass.
        let Some(answer) = self.answer else {
            return Ok(None);
        };
        let not = if answer.is_null() {
            Some(format!(
                "the event holds no answer of {tool}, so this call is no record of row {id} of {file}."
            ))
        } else if is_failed {
            Some(format!(
                "the call of {tool} failed, so it is no record of row {id} of {file}."
            ))
        } else if !is_asked {
            Some(format!(
                "row {id} of {file} asks for {tool} with another input, so this call is no record of it."
            ))
        } else {
            None
        };
        if let Some(line) = not {
            // A row that has its record is not told of each later call.
            return Ok((!is_held).then(|| format!("Hard Eng: {line}")));
        }
        self.write(place, None)?;
        Ok(Some(format!(
            "Hard Eng: this call is recorded for row {id} of {file} ({}, {}).",
            row.service, row.environment
        )))
    }

    fn write(&self, place: Place, failure: Option<String>) -> Result<(), CheckError> {
        let commit = git::resolve(self.root, "HEAD")?;
        let tool = self.tool.to_owned();
        let inputs = Inputs::Tool(tool.clone());
        let beside = BTreeMap::new();
        place.write(&commit, inputs, beside, vec![tool], failure)
    }
}

/// The MCP result of a failed call says so.
fn is_error(answer: &Value) -> bool {
    let is_marked = |one: &Value| one["isError"] == true || one["is_error"] == true;
    is_marked(answer) || answer.as_array().into_iter().flatten().any(is_marked)
}

/// Whether `input` has each key of `wanted` with its value; an object may have more keys, at each depth.
fn holds(input: &Value, wanted: &Value) -> bool {
    match wanted {
        Value::Object(wanted) => {
            input.is_object()
                && wanted
                    .iter()
                    .all(|(key, value)| input.get(key).is_some_and(|given| holds(given, value)))
        }
        _ => input == wanted,
    }
}
