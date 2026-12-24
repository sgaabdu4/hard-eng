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

/// Takes the warnings about an `include` that a package does not name out of the text, and gives the files that they are about.
fn unresolved(sources: &BTreeMap<String, Vec<u8>>, stderr: &[u8]) -> (BTreeSet<String>, Vec<u8>) {
    const START: &str =
        "Warning: Package resolution error when reading \"analysis_options.yaml\" file for \"";
    const CAUSE: &str = "Failed to resolve package URI \"";
    let mut files = BTreeSet::new();
    let Ok(text) = std::str::from_utf8(stderr) else {
        return (files, stderr.to_vec());
    };
    let mut others = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let file = line
            .strip_prefix(START)
            .and_then(|rest| rest.strip_suffix("\":"))
            .filter(|file| sources.contains_key(*file));
        match file.zip(lines.next_if(|next| file.is_some() && next.starts_with(CAUSE))) {
            Some((file, _)) => {
                files.insert(file.to_owned());
            }
            None => {
                others.push_str(line);
                others.push('\n');
            }
        }
    }
    (files, others.into_bytes())
}

/// The includes that nothing resolves, when Dart formats with the standard settings and the project asks for no others.
fn standard(root: &Path, files: &BTreeSet<String>) -> Result<BTreeSet<String>, String> {
    let mut lost = BTreeSet::new();
    for file in files {
        let found = crate::analyzer::lost_settings(&root.join(file)).map_err(|why| {
            format!(
                "Dart formats {file} with the standard settings, because its package does not name each package that analysis_options.yaml includes, but {why}. Next step: add the included package to dev_dependencies there, then run dart pub get"
            )
        })?;
        lost.extend(found);
    }
    Ok(lost)
}

/// The judgment, and a line about the settings that nobody could read.
pub fn run(
    dart: &Path,
    root: &Path,
    files: &[String],
    output: impl FnOnce(Command) -> std::io::Result<Output>,
) -> Result<(Outcome, Option<String>), CheckError> {
    if files.is_empty() {
        return Ok((Outcome::Pass, None));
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
    let (unresolved, others) = unresolved(&sources, &done.stderr);
    let lost = match standard(root, &unresolved) {
        Ok(lost) => lost,
        Err(why) => return Ok((Outcome::Invalid(why), None)),
    };
    let outcome = read(&sources, done.status.code(), &done.stdout, &others);
    let lost: Vec<String> = lost.into_iter().collect();
    let line = (!lost.is_empty()).then(|| {
        format!(
            "{}{}: settings for the formatter in {}, which cannot be resolved, so the standard format counts",
            crate::unjudged::START,
            crate::jobs::DART_FORMAT,
            lost.join(", ")
        )
    });
    Ok((outcome, line))
}
