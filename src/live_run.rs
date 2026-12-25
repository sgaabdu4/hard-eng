//! `hard-eng live`: the trial and the backup that a script has before it runs with production values.

use crate::cli;
use crate::git;
use crate::guard::{Script, writes_rows};
use crate::service_record::now;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::work::{CheckError, io};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const COMMAND: &str = "live";
/// A backup is of the rows as they were, so an older one misses what people changed since.
const HOURS: u64 = 24;
const HOUR: u64 = 60 * 60 * 1000;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum Kind {
    Reads,
    Changes {
        rows: u64,
        backup: PathBuf,
        bytes: u64,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    /// A path from the top of the repository, or the words that start a module.
    script: String,
    digest: Option<String>,
    /// Milliseconds since 1970.
    at: u64,
    kind: Kind,
}

struct Item {
    top: PathBuf,
    name: String,
    text: Option<Vec<u8>>,
}

impl Item {
    fn file(path: &Path) -> Result<Item, String> {
        let shown = git::shown(path);
        let unread = |error: std::io::Error| format!("`{shown}` cannot be read: {error}");
        let path = fs::canonicalize(path).map_err(unread)?;
        let text = fs::read(&path).map_err(unread)?;
        let folder = path.parent().unwrap_or(&path);
        let top = git::repository(folder)
            .ok()
            .and_then(|top| fs::canonicalize(top).ok());
        let within = top.and_then(|top| {
            let name = path.strip_prefix(&top).ok()?.to_str()?.to_owned();
            Some((top, name))
        });
        let (top, name) = within.ok_or_else(|| format!("`{shown}` is in no Git repository"))?;
        Ok(Item {
            top,
            name,
            text: Some(text),
        })
    }

    fn module(cwd: &Path, name: &str) -> Result<Item, String> {
        let top = git::repository(cwd).map_err(|error| error.0)?;
        Ok(Item {
            top,
            name: name.to_owned(),
            text: None,
        })
    }

    fn digest(&self) -> Option<String> {
        self.text.as_deref().map(sha256_hex)
    }

    fn place(&self) -> Result<PathBuf, CheckError> {
        let data = data_dir_from_env().map_err(|error| CheckError(error.to_string()))?;
        let common = git::common_dir(&self.top)?;
        Ok(data
            .join(COMMAND)
            .join(sha256_hex(common.as_os_str().as_encoded_bytes()))
            .join(format!("{}.json", sha256_hex(self.name.as_bytes()))))
    }

    fn read(&self) -> Option<Record> {
        let bytes = fs::read(self.place().ok()?).ok()?;
        let record: Record = serde_json::from_slice(&bytes).ok()?;
        (record.script == self.name).then_some(record)
    }

    fn is_statements(&self) -> bool {
        let ending = Path::new(&self.name).extension();
        ending.is_some_and(|ending| ending.eq_ignore_ascii_case("sql"))
    }

    fn fault(&self, record: &Record) -> Option<String> {
        let name = &self.name;
        if record.digest != self.digest() {
            return Some(format!("`{name}` changed after its trial"));
        }
        let Kind::Changes { backup, bytes, .. } = &record.kind else {
            return None;
        };
        if now().saturating_sub(record.at) > HOURS * HOUR {
            return Some(format!(
                "the trial of `{name}` is more than {HOURS} hours old, so its backup misses later changes"
            ));
        }
        let is_there = fs::metadata(backup).is_ok_and(|now| now.is_file() && now.len() == *bytes);
        (!is_there).then(|| {
            format!(
                "the backup `{}` of `{name}` is gone or has another size",
                git::shown(backup)
            )
        })
    }
}

/// Why a merged script has no trial that counts, with the step that stores one.
pub(crate) fn untried(cwd: &Path, bases: &[String], script: &Script) -> Option<String> {
    let item = match script {
        Script::Inline | Script::Hidden => return None,
        Script::Module(name) => Item::module(cwd, name),
        Script::File { folder, path } => Item::file(&cwd.join(folder).join(path)),
    };
    let item = match item {
        Ok(item) => item,
        Err(why) => return Some(why),
    };
    if let Some(text) = &item.text
        && !bases.is_empty()
        && !bases.iter().any(|base| {
            let rev = format!("refs/remotes/origin/{base}");
            git::file_at(&item.top, &rev, &item.name).is_ok_and(|held| held.as_ref() == Some(text))
        })
    {
        return Some(format!(
            "`{}` is an older version than the one of the base branch. Next step: `git pull`, then try it again",
            item.name
        ));
    }
    let why = match item.read() {
        None => format!("no trial of `{}` is stored", item.name),
        Some(record) => item.fault(&record)?,
    };
    let name = git::shell_word(Path::new(&item.name));
    Some(format!(
        "{why}. A change of live data needs a trial and a backup first. Next step: count the rows that it will change, with its own `--dry-run` or with `hard-eng rows --ids <file> --before <file>`, save an export of them, and store both: `hard-eng live --script {name} --rows <count> --backup <file>`. When it only reads: `hard-eng live --script {name} --reads`"
    ))
}

struct Asked<'a> {
    script: &'a str,
    /// `None`: the script only reads.
    change: Option<(u64, &'a str)>,
}

fn parse<'a>(words: &[&'a str]) -> Result<Asked<'a>, String> {
    let (script, change) = match *words {
        ["--script", script, "--reads"] => (script, None),
        ["--script", script, "--rows", rows, "--backup", backup] => {
            let rows = rows
                .parse()
                .map_err(|_| "--rows needs the count of the trial, such as 12".to_owned())?;
            (script, Some((rows, backup)))
        }
        _ => {
            return Err("it needs --script, and then --reads, or --rows with --backup".to_owned());
        }
    };
    if script.trim().is_empty() {
        return Err("--script is empty".into());
    }
    Ok(Asked { script, change })
}

fn store(cwd: &Path, asked: &Asked<'_>) -> Result<String, CheckError> {
    let script = asked.script;
    // The refusal names the script from the top of the repository.
    let top = git::repository(cwd)?;
    let file = [cwd, &top]
        .into_iter()
        .map(|folder| folder.join(script))
        .find(|path| path.is_file());
    let is_path = script.contains('/') || Path::new(script).extension().is_some();
    let item = match &file {
        Some(path) => Item::file(path),
        None if is_path => Err(format!("`{script}` is no file of this repository")),
        None => Item::module(cwd, script),
    }
    .map_err(CheckError)?;
    let (kind, said) = match asked.change {
        None => {
            let text = item.text.as_deref().map(std::str::from_utf8);
            // Text that cannot be read is not known to only read.
            let changes = text.is_some_and(|text| text.map_or(true, writes_rows));
            if item.is_statements() && changes {
                return Err(CheckError(format!(
                    "`{}` holds a statement that changes rows, or is no UTF-8 text, so it is not known to only read. Next step: give --rows and --backup.",
                    item.name
                )));
            }
            (Kind::Reads, "it only reads".to_owned())
        }
        Some((rows, backup)) => {
            let path = cwd.join(backup);
            let found = fs::metadata(&path).ok().filter(fs::Metadata::is_file);
            let bytes = found.map_or(0, |found| found.len());
            if bytes == 0 {
                return Err(CheckError(format!(
                    "the backup `{backup}` is not there or is empty. Next step: export the rows as they are now into a file, and name that file."
                )));
            }
            let backup = fs::canonicalize(&path).map_err(io)?;
            let said = format!(
                "a trial of {rows} row{}, with the backup `{}`. It counts for {HOURS} hours",
                if rows == 1 { "" } else { "s" },
                git::shown(&backup)
            );
            let kind = Kind::Changes {
                rows,
                backup,
                bytes,
            };
            (kind, said)
        }
    };
    let record = Record {
        script: item.name.clone(),
        digest: item.digest(),
        at: now(),
        kind,
    };
    let text = serde_json::to_vec(&record).map_err(|error| CheckError(error.to_string()))?;
    Store::save_stats(&item.place()?, &text).map_err(io)?;
    Ok(format!(
        "hard-eng live: stored for `{}`: {said}.",
        item.name
    ))
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let asked = match parse(words) {
        Ok(asked) => asked,
        Err(why) => {
            eprintln!(
                "hard-eng live: {why}\nusage: hard-eng {}",
                cli::usage_of(COMMAND)
            );
            return ExitCode::from(2);
        }
    };
    let told = crate::work::absolute(Path::new(".")).and_then(|cwd| store(&cwd, &asked));
    match told {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("hard-eng live: {error}");
            ExitCode::FAILURE
        }
    }
}
