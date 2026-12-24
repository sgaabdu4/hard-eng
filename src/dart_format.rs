use crate::git;
use crate::report::{Location, Outcome};
use crate::work::{self, CheckError, io};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Output};

#[derive(Deserialize)]
struct Formatted {
    path: String,
    source: String,
}

/// If the package of this folder has its own list of packages.
pub(crate) fn has_list(dir: &Path) -> bool {
    dir.join(".dart_tool/package_config.json").is_file()
}

pub fn resolved(dir: &Path) -> bool {
    dir.ancestors().any(has_list)
}

fn head(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes).map_or_else(
        |_| "text that is not UTF-8".into(),
        |text| {
            let lines = text.lines().filter(|line| !line.is_empty()).take(2);
            lines.collect::<Vec<_>>().join(" ")
        },
    )
}

pub fn read(
    sources: &BTreeMap<String, Vec<u8>>,
    code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> Outcome {
    changed(sources, code, stdout, stderr).map_or_else(Outcome::Invalid, |files| {
        if files.is_empty() {
            return Outcome::Pass;
        }
        Outcome::Findings {
            count: files.len(),
            locations: files
                .into_iter()
                .map(|file| Location {
                    file,
                    line: None,
                    rule: Some("format".into()),
                    message: Some("not in the standard format. Run `dart format` on it".into()),
                })
                .collect(),
        }
    })
}

fn changed(
    sources: &BTreeMap<String, Vec<u8>>,
    code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> Result<BTreeSet<String>, String> {
    let code = code.ok_or("dart format ended with no exit code")?;
    if code != 0 {
        return Err(format!(
            "dart format exited with code {code}: {}",
            head(stderr)
        ));
    }
    if !stderr.is_empty() {
        return Err(format!("dart format warned: {}", head(stderr)));
    }
    let text = std::str::from_utf8(stdout).map_err(|_| "the format report is not UTF-8 text")?;
    let mut waiting: BTreeSet<&str> = sources.keys().map(String::as_str).collect();
    let mut changed = BTreeSet::new();
    for line in text.lines() {
        let unread = || format!("a line of the format report cannot be read: {line}");
        let file: Formatted = serde_json::from_str(line).map_err(|_| unread())?;
        if !waiting.remove(file.path.as_str()) {
            return Err(unread());
        }
        let bytes = sources.get(&file.path).ok_or_else(unread)?;
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        if bytes != file.source.as_bytes() {
            changed.insert(file.path);
        }
    }
    match waiting.first() {
        Some(file) => Err(format!("dart format gave no result for {file}")),
        None => Ok(changed),
    }
}

pub fn run(
    dart: &Path,
    root: &Path,
    files: &[String],
    output: impl FnOnce(Command) -> std::io::Result<Output>,
) -> Result<Outcome, CheckError> {
    if files.is_empty() {
        return Ok(Outcome::Pass);
    }
    let mut sources = BTreeMap::new();
    for file in files {
        let bytes = git::read_project_file(root, file)
            .ok_or_else(|| CheckError(format!("{file} is not a regular file of the project")))?;
        if !root.join(file).parent().is_some_and(resolved) {
            return Err(CheckError(format!(
                "{file} has no resolved packages. Next step: run dart pub get."
            )));
        }
        sources.insert(file.clone(), bytes);
    }
    let files: Vec<String> = sources.keys().cloned().collect();
    let mut command = work::tool_command(dart, root);
    command
        .args(["--suppress-analytics", "format", "--output=json"])
        .args(work::path_args(&files));
    let done = output(command).map_err(io)?;
    Ok(read(
        &sources,
        done.status.code(),
        &done.stdout,
        &done.stderr,
    ))
}
