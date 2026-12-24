use crate::git;
use crate::graph;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::work::{CheckError, io};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FORMAT: u32 = 1;
const LOCKS: [&str; 2] = ["bun.lock", "bun.lockb"];

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Key {
    format: u32,
    /// From the top of the repository, so it names the project too.
    file: String,
    row: String,
}

/// What must stay the same for a run to speak of a later commit.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Inputs {
    /// The script and each file of the project that it imports, with its digest.
    Files(BTreeMap<String, String>),
    /// Of a script with an import that cannot be followed: the files of the commit of the run.
    Tree { unread: String, tree: String },
    /// Of a call of an MCP tool.
    Tool(String),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    key: Key,
    pub(crate) commit: String,
    /// Milliseconds since 1970.
    pub(crate) at: u64,
    lock: Option<String>,
    pub(crate) inputs: Inputs,
    /// The names of the calls, never what they sent or got.
    pub(crate) calls: Vec<String>,
    pub(crate) failure: Option<String>,
}

pub(crate) enum Found {
    Nothing,
    Unreadable,
    Record(Box<Record>),
}

/// Where the record of one row of one criteria file of this project lies.
pub(crate) struct Place {
    path: PathBuf,
    key: Key,
}

pub(crate) fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

impl Place {
    pub(crate) fn of(root: &Path, file: &str, row: &Value) -> Result<Place, CheckError> {
        let key = Key {
            format: FORMAT,
            file: format!("{}{file}", git::prefix(root)?),
            row: sha256_hex(row.to_string().as_bytes()),
        };
        let data = data_dir_from_env().map_err(|error| CheckError(error.to_string()))?;
        let common = git::common_dir(root)?;
        let name = serde_json::to_vec(&key).map_err(|error| CheckError(error.to_string()))?;
        let path = data
            .join("services")
            .join(sha256_hex(common.as_os_str().as_encoded_bytes()))
            .join(format!("{}.json", sha256_hex(&name)));
        Ok(Place { path, key })
    }

    pub(crate) fn read(&self) -> Found {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Found::Nothing,
            Err(_) => return Found::Unreadable,
        };
        match serde_json::from_slice::<Record>(&bytes) {
            Ok(record) if record.key == self.key => Found::Record(Box::new(record)),
            _ => Found::Unreadable,
        }
    }

    /// The commit that the record names.
    pub(crate) fn write(
        self,
        root: &Path,
        inputs: Inputs,
        calls: Vec<String>,
        failure: Option<String>,
    ) -> Result<String, CheckError> {
        let commit = git::resolve(root, "HEAD")?;
        let lock = LOCKS
            .iter()
            .find_map(|name| git::read_project_file(root, name));
        let record = Record {
            key: self.key,
            commit: commit.clone(),
            at: now(),
            lock: lock.map(|bytes| sha256_hex(&bytes)),
            inputs,
            calls,
            failure,
        };
        let text = serde_json::to_vec(&record).map_err(|error| CheckError(error.to_string()))?;
        Store::save_stats(&self.path, &text).map_err(io)?;
        Ok(commit)
    }
}

/// The script, as a file of the project at HEAD.
pub(crate) fn script_name(root: &Path, script: &str) -> Result<Option<String>, CheckError> {
    let files = git::files_at(root, "HEAD", ".")?;
    let name = git::name_of(script).filter(|name| files.contains(name));
    Ok(name.filter(|name| git::is_project_file(root, name)))
}

/// What the script of a working tree at HEAD reads from the project.
pub(crate) fn inputs(root: &Path, name: &str) -> Result<Inputs, CheckError> {
    let files: BTreeSet<String> = git::files_at(root, "HEAD", ".")?.into_iter().collect();
    let followed = graph::closure(root, &files, name).and_then(|found| {
        let digest = |file: &String| {
            let bytes = git::read_project_file(root, file).ok_or_else(|| file.clone())?;
            Ok((git::plain_path(file.as_bytes()), sha256_hex(&bytes)))
        };
        found.iter().map(digest).collect()
    });
    Ok(match followed {
        Ok(digests) => Inputs::Files(digests),
        Err(unread) => Inputs::Tree {
            unread: git::plain_path(unread.as_bytes()),
            tree: git::tree_of(root, "HEAD")?,
        },
    })
}
