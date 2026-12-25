//! The syntax of stylesheets, as the formatter of the pinned Bun reads it. Another format of a stylesheet is no finding.

use super::before::leave_old;
use super::{Files, Run, Told, Tools};
use crate::report::Location;
use crate::work::{CheckError, path_args};
use serde_json::Value;
use std::path::Path;

pub(super) const TOOL: &str = "bun";
const ENDINGS: [&str; 3] = ["css", "scss", "less"];
const ARGS: [&str; 8] = [
    "--config=/dev/null",
    "fmt",
    "--check",
    "--no-script",
    "--no-config",
    "--no-editorconfig",
    "--ignore-path",
    "/dev/null",
];
const RULE: &str = "syntax";
const CAUSE: &str = "error: ";
const PLACE: &str = "    at ";
/// One or more files could not be read.
const UNREAD: i32 = 2;

pub(super) fn is_sheet(path: &str) -> bool {
    let ending = Path::new(path).extension().and_then(|end| end.to_str());
    ending.is_some_and(|ending| ENDINGS.iter().any(|one| ending.eq_ignore_ascii_case(one)))
}

/// Each cause with its file, and with its line when the text has one.
fn places(said: &str, files: &[String]) -> Vec<Location> {
    let mut found = Vec::new();
    let mut cause = None;
    for line in said.lines() {
        if let Some(text) = line.strip_prefix(CAUSE) {
            cause = Some(text.to_owned());
        } else if let Some(place) = line.strip_prefix(PLACE)
            && let Some(text) = cause.take()
            && let Some((file, line)) = place_of(place, files)
        {
            found.push(Location {
                file,
                line,
                rule: Some(RULE.to_owned()),
                message: Some(text),
            });
        }
    }
    found
}

/// `web/a.css:3:1`, or only the file.
fn place_of(place: &str, files: &[String]) -> Option<(String, Option<u32>)> {
    let place = place.strip_prefix("./").unwrap_or(place);
    let file = files
        .iter()
        .filter(|file| place.starts_with(file.as_str()))
        .max_by_key(|file| file.len())?;
    let rest = place.get(file.len()..)?;
    let line = rest.split(':').nth(1).and_then(|line| line.parse().ok());
    Some((file.clone(), line))
}

/// Whether the tool read each file, and each cause that it named has its place.
fn is_read(code: Option<i32>, said: &str, places: usize) -> bool {
    let causes = said.lines().filter(|line| line.starts_with(CAUSE)).count();
    matches!(code, Some(0 | 1)) && causes == 0
        || code == Some(UNREAD) && causes > 0 && causes == places
}

fn found(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    files: &[String],
) -> Result<Result<(Vec<Location>, String), String>, CheckError> {
    let mut command = tools.command(TOOL, run.root)?;
    command.args(ARGS).args(path_args(files));
    let output = tools.output(TOOL, command)?;
    let said = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
    let Ok(said) = String::from_utf8(said) else {
        return Ok(Err("the report of bun fmt is not text".to_owned()));
    };
    let findings = places(&said, files);
    let code = output.status.code();
    if is_read(code, &said, findings.len()) {
        return Ok(Ok((findings, said)));
    }
    let said = crate::check::escaped_output(said.as_bytes());
    let lines: Vec<&str> = said.lines().filter(|line| !line.is_empty()).collect();
    let end = lines.get(lines.len().saturating_sub(4)..).unwrap_or(&[]);
    let code = code.map_or_else(|| "no code".to_owned(), |code| format!("code {code}"));
    Ok(Err(format!("bun fmt ended with {code}: {}", end.join(" "))))
}

pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let (findings, said) = match found(run, tools, &files.judged)? {
        Ok(read) => read,
        Err(why) => return Ok(Told::fault(why)),
    };
    let mut told = Told {
        findings,
        reports: vec![Value::String(said)],
        ..Told::default()
    };
    leave_old(run, &mut told, |run, before| {
        let found = found(&before.run(run), tools, &before.paths())?;
        Ok(found.map(|(findings, _)| findings).unwrap_or_default())
    })?;
    Ok(told)
}

#[cfg(test)]
mod tests {
    use super::{is_read, places};

    #[test]
    fn a_cause_with_no_place_is_no_pass() {
        let files = ["a.css".to_owned()];
        let is_read = |code, said: &str| is_read(Some(code), said, places(said, &files).len());
        let named = "error: Unexpected end\n    at a.css:3:1\n";
        assert!(is_read(0, "") && is_read(1, "a.css\n") && is_read(2, named));
        assert!(!is_read(2, &format!("{named}error: Out of memory\n")));
        assert!(!is_read(2, "") && !is_read(1, named));
    }
}
