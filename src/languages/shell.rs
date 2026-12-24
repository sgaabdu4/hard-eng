use super::{Files, Run, Told, Tools, agrees, report, switch_offs};
use crate::git;
use crate::report::Location;
use crate::work::{CheckError, path_args};
use serde::Deserialize;
use std::path::Path;

pub(super) const TOOL: &str = "shellcheck";
const ENDINGS: [&str; 4] = ["sh", "bash", "dash", "ksh"];
const SHELLS: [&str; 5] = ["sh", "bash", "dash", "ksh", "busybox"];

/// By its ending, or by its first line when the name has none.
pub(super) fn is_script(root: &Path, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((stem, ending)) if !stem.is_empty() => ENDINGS.contains(&ending),
        _ => git::read_project_file(root, path).is_some_and(|bytes| starts_a_shell(&bytes)),
    }
}

fn starts_a_shell(bytes: &[u8]) -> bool {
    let line = bytes.split(|byte| *byte == b'\n').next();
    let line = line.and_then(|line| line.strip_prefix(b"#!"));
    let Some(line) = line.and_then(|line| std::str::from_utf8(line).ok()) else {
        return false;
    };
    let program = |word: &str| word.rsplit('/').next().unwrap_or(word).to_owned();
    let mut words = line.split_whitespace().map(program);
    let first = words.next().unwrap_or_default();
    let is_option = |word: &String| word.starts_with('-') || word.contains('=');
    let started = if first == "env" {
        words.find(|word| !is_option(word)).unwrap_or_default()
    } else {
        first
    };
    SHELLS.contains(&started.as_str())
}

#[derive(Deserialize)]
struct Report {
    comments: Vec<Comment>,
}

#[derive(Deserialize)]
struct Comment {
    file: String,
    line: u32,
    code: u32,
    message: String,
}

pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let mut command = tools.command(TOOL, run.root)?;
    command
        .args([
            "--norc",
            "--external-sources",
            "--source-path=SCRIPTDIR",
            "--format=json1",
        ])
        .args(path_args(&files.judged));
    let output = tools.output(TOOL, command)?;
    let (found, raw) = match report::<Report>(TOOL, &output, &[0, 1]) {
        Ok(read) => read,
        Err(why) => return Ok(Told::fault(why)),
    };
    if let Err(why) = agrees(TOOL, &output, found.comments.len()) {
        return Ok(Told::fault(why));
    }
    let mut findings: Vec<Location> = found
        .comments
        .into_iter()
        .map(|one| Location {
            file: one.file,
            line: Some(one.line),
            rule: Some(format!("SC{}", one.code)),
            message: Some(one.message),
        })
        .collect();
    findings.extend(switch_offs::added(run, files, &switch_offs::SHELL));
    Ok(Told {
        findings,
        reports: vec![raw],
        fault: None,
    })
}
