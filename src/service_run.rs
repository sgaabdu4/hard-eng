//! `hard-eng service`: the program runs the script of a row itself and writes what the script reports.

use crate::booking;
use crate::cli;
use crate::criteria::{RowResult, ServiceCall};
use crate::forms;
use crate::git::{self, TreeHasher};
use crate::limits::Reached;
use crate::plan_run;
use crate::service::{self, ServiceRow};
use crate::service_record::{self as record, Place};
use crate::work::{self, CheckError, Summary, TempFolder, Tool};
use serde_json::Value;
use std::fs;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

const JOB: &str = "service";
const SHOWN_LINES: usize = 20;
const SHOWN_CALLS: usize = 50;
const MOST_REPORT: u64 = 1 << 20;
const MOST_NAME: usize = 200;
const FORM: &str = r#"the report is not a JSON list of calls, each {"call": text, "status": text or number, "ok": true or false}"#;
const AGAIN: &str = "Next step: repair what failed, commit, then run the same command again.";

struct Config {
    root: PathBuf,
    base: String,
    file: String,
    row: String,
}

fn parse(words: &[&str]) -> Result<Config, String> {
    let (mut root, mut base, mut file, mut row) = (None, None, None, None);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = cli::value_of(&mut rest).ok_or_else(|| format!("{flag} has no value"))?;
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--file" => &mut file,
            "--row" => &mut row,
            other => return Err(format!("{other} is not a flag of service")),
        };
        if slot.replace(value).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    let file = file.ok_or("--file is required")?;
    let file = file.strip_prefix("./").unwrap_or(file);
    if !forms::is_path(file) {
        return Err("--file must be the path of the criteria file from the project root, with no . or .. part and each special byte as %XX".into());
    }
    Ok(Config {
        root: PathBuf::from(root.unwrap_or(".")),
        base: base.ok_or("--base is required")?.to_owned(),
        file: file.to_owned(),
        row: row.ok_or("--row is required")?.to_owned(),
    })
}

pub(crate) fn command(words: &[&str], bun: impl FnOnce() -> Result<Tool, String>) -> ExitCode {
    let config = match parse(words) {
        Ok(config) => config,
        Err(problem) => {
            eprintln!(
                "hard-eng: {problem}\nusage: hard-eng {}",
                cli::usage_of(JOB)
            );
            return ExitCode::from(2);
        }
    };
    match run(&config, bun) {
        Ok(summary) if summary.passed => {
            for line in summary.lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Ok(summary) => {
            for line in summary.lines {
                eprintln!("{line}");
            }
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("hard-eng: {error}");
            eprintln!("hard-eng service: stopped, so no run is recorded.");
            ExitCode::FAILURE
        }
    }
}

fn run(config: &Config, bun: impl FnOnce() -> Result<Tool, String>) -> Result<Summary, CheckError> {
    let root = config.root.canonicalize().map_err(work::io)?;
    git::compared(&root, &config.base)?;
    git::refuse_hidden(&root)?;
    let head = git::resolve(&root, "HEAD")?;
    if TreeHasher::new(&root).hash()? != git::tree_of(&root, &head)? {
        return Err(CheckError(
            "the working tree is not the tree of HEAD, and the record is about commits. Next step: commit or remove every change, then run the same command again.".into(),
        ));
    }
    let text = git::name_of(&config.file)
        .and_then(|name| git::read_project_file(&root, &name))
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| {
            CheckError(format!(
                "{} is not a text file of the project. Next step: give --file the path of the criteria file from the project root.",
                config.file
            ))
        })?;
    let reading = service::read(&text)?;
    let row = asked_row(config, &text, &reading)?;
    let script = match row.call {
        ServiceCall::Script(script) => script,
        ServiceCall::Tool(tool) => {
            return Err(CheckError(format!(
                "row {} asks for a call of the MCP tool {tool}, and this command runs only a script. Next step: call the tool in the agent client with the input of the row, with the agent working in the folder that holds this row; the hook of Hard Eng writes the record.",
                config.row
            )));
        }
    };
    let name = record::script_name(&root, script)?.ok_or_else(|| {
        CheckError(format!(
            "{script} is not a file of the commit at HEAD. Next step: add the script and commit it."
        ))
    })?;
    let inputs = record::inputs(&root, &name)?;
    let bun = bun().map_err(CheckError)?;
    let ran = start(&root, &row, &name, &bun)?;
    let is_moved = record::inputs(&root, &name)? != inputs || git::resolve(&root, "HEAD")? != head;
    // A failed run counts also then, so that no earlier pass stays in its place.
    if is_moved && ran.failure.is_none() {
        return Err(CheckError(
            "what the script reads changed while it ran, so the run proves no commit. Next step: leave the files of the project as they are until the run ends, then run the same command again.".into(),
        ));
    }
    // Read after the run, so that a file that the script writes itself does not make its own record stale.
    let beside = record::beside(&root, &root, &name)?;
    let place = Place::of(&root, &config.file, &row.raw)?;
    let count = ran.calls.len();
    let (calls, failure) = (ran.calls.clone(), ran.failure.clone());
    place.write(&root, &head, inputs, beside, calls, failure)?;
    if let Some(why) = ran.failure {
        return Ok(Summary {
            passed: false,
            lines: vec![format!("hard-eng service: failed: {why}. {AGAIN}")],
        });
    }
    let plural = if count == 1 { "call" } else { "calls" };
    let mut lines = vec![format!(
        "hard-eng service: passed; {count} {plural} against {} ({}), recorded for row {} at the commit {head}.",
        row.service, row.environment, row.id
    )];
    let names = ran.calls.iter().take(SHOWN_CALLS);
    lines.extend(names.map(|name| format!("  {name}")));
    Ok(Summary {
        passed: true,
        lines,
    })
}

fn asked_row<'a>(
    config: &Config,
    text: &str,
    reading: &'a crate::criteria::Reading,
) -> Result<ServiceRow<'a>, CheckError> {
    let (file, id) = (&config.file, &config.row);
    let at = plan_run::rows_of(text)
        .iter()
        .position(|row| row["id"] == **id)
        .ok_or_else(|| {
            CheckError(format!(
                "{file} holds no row with the ID {id}. Next step: give --row the ID of a service row of that file."
            ))
        })?;
    if let Some(row) = service::rows(reading, text)
        .into_iter()
        .find(|row| row.id == id)
    {
        return Ok(row);
    }
    let what = match reading.rows().get(at) {
        Some(RowResult::Ready(_) | RowResult::Waiting(_)) => "is not a service row",
        _ => "is out of form",
    };
    Err(CheckError(format!(
        "row {id} of {file} {what}. Next step: run `hard-eng plan --base {} --file {} --moment plan`, and give --row the ID of a service row.",
        config.base,
        git::shell_word(Path::new(file))
    )))
}

struct Ran {
    calls: Vec<String>,
    failure: Option<String>,
}

/// Runs the script with the environment of the person, which holds its keys.
fn start(root: &Path, row: &ServiceRow<'_>, script: &str, bun: &Tool) -> Result<Ran, CheckError> {
    let out = TempFolder::create("hard-eng-service")?;
    let report = out.path().join("report.json");
    let closed = fs::Permissions::from_mode(0o700);
    fs::set_permissions(out.path(), closed).map_err(work::io)?;
    let output = booking::run(root, JOB, [row.id], |lease| {
        lease.partial();
        let mut command = Command::new(bun.fresh_path()?);
        command
            .current_dir(root)
            .env_remove("BUN_OPTIONS")
            .envs(work::TOOL_ENV)
            .env("HARD_ENG_SERVICE_ENVIRONMENT", row.environment)
            .env("HARD_ENG_SERVICE_REPORT", &report)
            .args(["run", "--no-install"])
            .arg(format!("./{script}"));
        Ok(lease.output(command))
    })?;
    let output = match output {
        Ok(output) => output,
        Err(error) if error.get_ref().is_some_and(|inner| inner.is::<Reached>()) => {
            return Ok(Ran {
                calls: Vec::new(),
                failure: Some(error.to_string()),
            });
        }
        Err(error) => return Err(work::bun_error(error)),
    };
    show(&output);
    Ok(judged(&output, &report))
}

/// The last lines go to the caller as they are, and nowhere else.
fn show(output: &Output) {
    let mut terminal = std::io::stderr().lock();
    for bytes in [&output.stdout, &output.stderr] {
        let text = bytes.strip_suffix(b"\n").unwrap_or(bytes);
        let lines: Vec<&[u8]> = text.split(|byte| *byte == b'\n').collect();
        let last = lines.iter().skip(lines.len().saturating_sub(SHOWN_LINES));
        for line in last.filter(|_| !text.is_empty()) {
            let cut = line.get(..work::LINE_BYTES).unwrap_or(line);
            let told = [&b"  | "[..], cut, b"\n"].concat();
            terminal.write_all(&told).ok();
        }
    }
}

/// Passed: exit 0, a report in form, at least one call, and each call ok.
fn judged(output: &Output, report: &Path) -> Ran {
    let exit = match output.status.code() {
        Some(0) => None,
        Some(code) => Some(format!("the script ended with exit code {code}")),
        None => Some("the script was ended by a signal".into()),
    };
    let read = read_report(report);
    let calls: Vec<String> = match &read {
        Ok(calls) => calls.iter().map(|(name, _)| name.clone()).collect(),
        Err(_) => Vec::new(),
    };
    let fault = read.map(|calls| {
        let mut bad = calls.iter().filter(|(_, ok)| !ok);
        let first = bad.next()?;
        let more = bad.count();
        let others = match more {
            0 => String::new(),
            _ => format!(" (and {more} more)"),
        };
        Some(format!("the call \"{}\" is not ok{others}", first.0))
    });
    let failure = exit.or_else(|| fault.unwrap_or_else(Some));
    Ran { calls, failure }
}

/// Each call with its name and whether it was ok, or why the report does not count.
fn read_report(report: &Path) -> Result<Vec<(String, bool)>, String> {
    let unread = |error: std::io::Error| match error.kind() {
        ErrorKind::NotFound => {
            "the script wrote no report into the file of HARD_ENG_SERVICE_REPORT".to_owned()
        }
        _ => format!("the report cannot be read: {error}"),
    };
    if fs::metadata(report).map_err(unread)?.len() > MOST_REPORT {
        return Err("the report is larger than 1 MiB".into());
    }
    calls_of(&fs::read(report).map_err(unread)?)
}

/// No value of the report goes into a message, because it can hold data of people.
fn calls_of(bytes: &[u8]) -> Result<Vec<(String, bool)>, String> {
    let Ok(Value::Array(entries)) = serde_json::from_slice(bytes) else {
        return Err(FORM.into());
    };
    if entries.is_empty() {
        return Err("the report names no call".into());
    }
    let of_entry = |(at, entry): (usize, &Value)| {
        let fields = entry.as_object().filter(|fields| fields.len() == 3);
        let call = fields.and_then(|fields| fields.get("call")?.as_str());
        let status = fields.and_then(|fields| fields.get("status"));
        let ok = fields.and_then(|fields| fields.get("ok")?.as_bool());
        let has_status = status.is_some_and(|status| status.is_string() || status.is_number());
        let (Some(call), Some(ok), true) = (call, ok, has_status) else {
            return Err(format!("{FORM} (entry {})", at + 1));
        };
        let number = at + 1;
        if call.chars().count() > MOST_NAME {
            return Err(format!(
                "the name of call {number} is longer than {MOST_NAME} characters"
            ));
        }
        if call.is_empty() || call.chars().any(char::is_control) {
            return Err(format!(
                "the name of call {number} is empty or holds a line end or another control character"
            ));
        }
        Ok((call.to_owned(), ok))
    };
    entries.iter().enumerate().map(of_entry).collect()
}
