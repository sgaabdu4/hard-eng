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
    /// Each file that Git ignores and that the script imports by a relative path, with its digest.
    pub(crate) beside: BTreeMap<String, String>,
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

    pub(crate) fn write(
        self,
        root: &Path,
        commit: &str,
        inputs: Inputs,
        beside: BTreeMap<String, String>,
        calls: Vec<String>,
        failure: Option<String>,
    ) -> Result<(), CheckError> {
        let lock = LOCKS
            .iter()
            .find_map(|name| git::read_project_file(root, name));
        let record = Record {
            key: self.key,
            commit: commit.to_owned(),
            at: now(),
            lock: lock.map(|bytes| sha256_hex(&bytes)),
            inputs,
            beside,
            calls,
            failure,
        };
        let text = serde_json::to_vec(&record).map_err(|error| CheckError(error.to_string()))?;
        Store::save_stats(&self.path, &text).map_err(io)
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
    let found = graph::closure(root, root, &files, &BTreeSet::new(), name);
    let followed = match found.unread {
        Some(unread) => Err(unread),
        None => found
            .files
            .iter()
            .map(|file| digest(root, file).ok_or_else(|| file.clone()))
            .collect(),
    };
    Ok(match followed {
        Ok(digests) => Inputs::Files(digests),
        Err(unread) => Inputs::Tree {
            unread: git::plain_path(unread.as_bytes()),
            tree: git::tree_of(root, "HEAD")?,
        },
    })
}

fn digest(folder: &Path, name: &str) -> Option<(String, String)> {
    let bytes = git::read_project_file(folder, name)?;
    Some((git::plain_path(name.as_bytes()), sha256_hex(&bytes)))
}

/// The files that Git ignores in `disk` and that the script of the tree of `root` imports by a relative path.
pub(crate) fn beside(
    root: &Path,
    disk: &Path,
    name: &str,
) -> Result<BTreeMap<String, String>, CheckError> {
    let files: BTreeSet<String> = git::files_at(root, "HEAD", ".")?.into_iter().collect();
    let ignored: BTreeSet<String> = git::ignored_files(disk)?.into_iter().collect();
    let found = graph::closure(root, disk, &files, &ignored, name).files;
    let read = found.intersection(&ignored);
    let read = read.filter(|file| !files.contains(*file));
    Ok(read.filter_map(|file| digest(disk, file)).collect())
}

/// The first file of `then` that `disk` lacks or holds with another content, or else one that the script
/// imports there now and `then` does not name.
pub(crate) fn changed_beside(
    root: &Path,
    disk: &Path,
    script: &str,
    then: &BTreeMap<String, String>,
) -> Result<Option<String>, CheckError> {
    // By its name, so that a file whose ignore rule is gone still counts as there.
    let is_other = |(name, then): &(&String, &String)| {
        let now = git::name_of(name).and_then(|raw| digest(disk, &raw));
        now.is_none_or(|(_, now)| now != **then)
    };
    if let Some((name, _)) = then.iter().find(is_other) {
        return Ok(Some(name.clone()));
    }
    let mut now = beside(root, disk, script)?.into_keys();
    Ok(now.find(|name| !then.contains_key(name)))
}
