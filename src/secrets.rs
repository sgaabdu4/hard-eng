use crate::git::{self, Added};
use crate::report::{Location, Outcome};
use crate::work::{self, TempFolder};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Output;

const FOUND_EXIT: i32 = 10;
const REDACTED: &str = "REDACTED";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub size: u64,
    /// `None`: the changed lines are not known, so every finding in the file counts.
    pub added: Option<BTreeSet<u32>>,
}

// The fields that hold the secret are not declared, so they are never copied out of the report.
#[derive(Deserialize)]
struct Report {
    schema_version: String,
    findings: Vec<Finding>,
    scan: Scan,
}

#[derive(Deserialize)]
struct Finding {
    rule_id: String,
    location: Place,
}

#[derive(Deserialize)]
struct Place {
    path: String,
    start_line: u32,
    end_line: u32,
}

#[derive(Deserialize)]
struct Scan {
    state: String,
    bytes_scanned: u64,
    num_findings: usize,
}

type Places = BTreeSet<(String, Option<u32>, String)>;

pub fn read(report: &str, exit: Option<i32>, files: &[File]) -> Outcome {
    judged(report, exit, files).map_or_else(Outcome::Invalid, outcome)
}

fn outcome(places: Places) -> Outcome {
    if places.is_empty() {
        return Outcome::Pass;
    }
    Outcome::Findings {
        count: places.len(),
        locations: places
            .into_iter()
            .map(|(file, line, rule)| Location {
                file,
                line,
                rule: Some(rule),
            })
            .collect(),
    }
}

fn judged(text: &str, exit: Option<i32>, files: &[File]) -> Result<Places, String> {
    let code = exit.ok_or("the secret scanner ended with no exit code")?;
    if code != 0 && code != FOUND_EXIT {
        return Err(format!("the secret scanner failed with exit code {code}"));
    }
    // A parser message can quote the report, so it is dropped.
    let report: Report = serde_json::from_str(text)
        .map_err(|_| "the secret scanner wrote no report in the expected JSON form".to_owned())?;
    if report.schema_version != "1" {
        return Err("the secret scanner report has an unknown schema version".into());
    }
    if report.scan.state != "complete" {
        return Err("the secret scan did not complete".into());
    }
    if report.scan.num_findings != report.findings.len() {
        return Err("the secret scanner report does not hold its own count of findings".into());
    }
    if (code == FOUND_EXIT) == report.findings.is_empty() {
        return Err("the exit code of the secret scanner and its report disagree".into());
    }
    let size = files
        .iter()
        .map(|file| file.added.is_some().then_some(file.size))
        .sum::<Option<u64>>();
    if let Some(size) = size
        && report.scan.bytes_scanned != size
    {
        return Err(format!(
            "the secret scanner read {} of {size} bytes of the changed files",
            report.scan.bytes_scanned
        ));
    }
    let mut places = Places::new();
    for finding in report.findings {
        let Place {
            path,
            start_line,
            end_line,
        } = finding.location;
        let path = path.strip_prefix("./").unwrap_or(&path);
        let Some(file) = named(files, path) else {
            if !path.contains(REDACTED) {
                return Err("the secret scanner names a file that it was not given".into());
            }
            places.insert((path.to_owned(), Some(start_line), finding.rule_id));
            continue;
        };
        match &file.added {
            None => {
                places.insert((file.path.clone(), None, finding.rule_id));
            }
            Some(added) => {
                let line = added
                    .iter()
                    .find(|line| (start_line..=end_line).contains(line));
                if let Some(line) = line {
                    places.insert((file.path.clone(), Some(*line), finding.rule_id));
                }
            }
        }
    }
    Ok(places)
}

fn named<'a>(files: &'a [File], shown: &str) -> Option<&'a File> {
    let exact = files.iter().find(|file| file.path == shown);
    let archive = || {
        let (outer, _) = shown.split_once('!')?;
        files
            .iter()
            .find(|file| file.added.is_none() && file.path == outer)
    };
    // The scanner replaces the secret text everywhere, also inside a path.
    let redacted = || {
        let mut fitting = files.iter().filter(|file| fits(&file.path, shown));
        let first = fitting.next()?;
        fitting.next().is_none().then_some(first)
    };
    exact.or_else(archive).or_else(redacted)
}

fn fits(path: &str, shown: &str) -> bool {
    let mut parts = shown.split(REDACTED);
    let Some(mut rest) = path.strip_prefix(parts.next().unwrap_or_default()) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        return false;
    };
    for part in middle {
        let Some((_, after)) = rest.split_once(part) else {
            return false;
        };
        rest = after;
    }
    rest.ends_with(last)
}

pub fn scan(scanner: &Path, root: &Path, added: &Added) -> Outcome {
    scanned(scanner, root, added).map_or_else(Outcome::Invalid, outcome)
}

fn scanned(scanner: &Path, root: &Path, added: &Added) -> Result<Places, String> {
    let (text, whole) = changed_files(root, added)?;
    let mut places = Places::new();
    if text.is_empty() && whole.is_empty() {
        return Ok(places);
    }
    let temp = TempFolder::create("secrets").map_err(|error| error.0)?;
    let config = temp.path().join("scanner.toml");
    let shown = start(scanner, root, &work::os(&["config", "show", "toml"]))?;
    if !shown.status.success() {
        return Err("the secret scanner cannot show its settings".into());
    }
    let shown = String::from_utf8(shown.stdout)
        .map_err(|_| "the settings of the secret scanner are not UTF-8".to_owned())?;
    fs::write(&config, without_prefilter(&shown)?).map_err(|error| error.to_string())?;
    let mut setting = OsString::from("--config=");
    setting.push(&config);
    for (files, is_text) in [(text, true), (whole, false)] {
        if files.is_empty() {
            continue;
        }
        let mut args = work::os(&[
            "filesystem",
            "--no-banner",
            "--log-level=error",
            "--redact",
            "--validate=false",
            "--no-allow-signatures",
            "--output=-",
        ]);
        args.push(format!("--exit-code={FOUND_EXIT}").into());
        args.push(setting.clone());
        if is_text {
            args.push("--max-archive-depth=0".into());
        }
        args.extend(files.iter().map(|file| format!("./{}", file.path).into()));
        let run = start(scanner, root, &args)?;
        let report = String::from_utf8(run.stdout)
            .map_err(|_| "the secret scanner report is not UTF-8".to_owned())?;
        places.extend(judged(&report, run.status.code(), &files)?);
    }
    Ok(places)
}

fn changed_files(root: &Path, added: &Added) -> Result<(Vec<File>, Vec<File>), String> {
    let mut lines: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    for line in &added.lines {
        lines.entry(&line.path).or_default().insert(line.line);
    }
    let size = |path: &str| {
        fs::metadata(root.join(path))
            .map(|found| found.len())
            .map_err(|error| format!("the changed file {path} cannot be read: {error}"))
    };
    let mut text = Vec::new();
    for (path, added) in lines {
        text.push(File {
            path: path.to_owned(),
            size: size(path)?,
            added: Some(added),
        });
    }
    let mut whole = Vec::new();
    for path in &added.unknown {
        // A link or a submodule holds no file content of its own.
        if !git::is_project_file(root, path) {
            continue;
        }
        refuse_utf16(root, path)?;
        whole.push(File {
            path: path.clone(),
            size: size(path)?,
            added: None,
        });
    }
    Ok((text, whole))
}

fn refuse_utf16(root: &Path, path: &str) -> Result<(), String> {
    let mut start = Vec::new();
    fs::File::open(root.join(path))
        .and_then(|file| file.take(2).read_to_end(&mut start))
        .map_err(|error| format!("the changed file {path} cannot be read: {error}"))?;
    if start == [0xff, 0xfe] || start == [0xfe, 0xff] {
        return Err(format!(
            "{path} is UTF-16 text, which the secret scanner does not read. Next step: save it as UTF-8."
        ));
    }
    Ok(())
}

// The default settings skip lock files, vendor folders and more by path, without a word in the report.
fn without_prefilter(settings: &str) -> Result<String, String> {
    let table = toml::de::DeTable::parse(settings)
        .map_err(|_| "the settings of the secret scanner do not parse as TOML".to_owned())?;
    let mut kept = settings.to_owned();
    let entry = table
        .get_ref()
        .iter()
        .find(|(key, _)| key.get_ref() == "prefilter");
    if let Some((key, value)) = entry {
        kept.replace_range(key.span().start..value.span().end, "");
    }
    Ok(kept)
}

// The error output of the scanner can hold the secret, so it is never repeated.
fn start(scanner: &Path, root: &Path, args: &[OsString]) -> Result<Output, String> {
    work::tool_command(scanner, root)
        .args(args)
        .output()
        .map_err(|error| format!("the secret scanner cannot start: {}", error.kind()))
}
