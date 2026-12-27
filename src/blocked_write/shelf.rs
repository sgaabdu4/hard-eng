use crate::blocked::{Blocked, Facts};
use crate::git::{self, GitError};
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

const FORMAT: u32 = 1;

/// A review whose brief was printed and whose reply has not come.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Asked {
    pub head: String,
    pub start: String,
    /// Milliseconds since 1970.
    pub at: u64,
}

/// What is stored for one branch.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Kept {
    format: u32,
    branch: String,
    /// The blocked record of each project folder, by its path from the top of the repository.
    pub stops: BTreeMap<String, String>,
    /// The word that named the base of each stop, by the same path. A record of an earlier build has none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, String>,
    pub asked: Option<Asked>,
}

/// A record with the digest of its own JSON, so that a damaged file is never read as a record.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed<T> {
    digest: String,
    record: T,
}

fn digest(record: &impl Serialize) -> Option<String> {
    Some(sha256_hex(&serde_json::to_vec(record).ok()?))
}

pub(crate) fn seal(record: impl Serialize) -> Option<Vec<u8>> {
    let digest = digest(&record)?;
    serde_json::to_vec(&Sealed { digest, record }).ok()
}

pub(crate) fn unseal<T: Serialize + DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    let sealed: Sealed<T> = serde_json::from_slice(bytes).ok()?;
    (digest(&sealed.record)? == sealed.digest).then_some(sealed.record)
}

/// The file of one branch of one repository in a folder of the data folder.
pub(crate) fn place(root: &Path, folder: &str, branch: &str) -> Result<PathBuf, String> {
    let data = data_dir_from_env().map_err(|error| error.to_string())?;
    let common = git::common_dir(root).map_err(|GitError(why)| why)?;
    let project = sha256_hex(common.as_os_str().as_encoded_bytes());
    let name = format!("{}.json", sha256_hex(branch.as_bytes()));
    Ok(data.join(folder).join(project).join(name))
}

impl Kept {
    fn new(branch: &str) -> Kept {
        Kept {
            format: FORMAT,
            branch: branch.to_owned(),
            stops: BTreeMap::new(),
            words: BTreeMap::new(),
            asked: None,
        }
    }

    fn read(bytes: &[u8], branch: &str) -> Option<Kept> {
        let record: Kept = unseal(bytes)?;
        let is_whole = record.format == FORMAT
            && record.branch == branch
            && record.stops.values().all(|stop| facts(stop).is_some());
        is_whole.then_some(record)
    }
}

pub(super) fn facts(stop: &str) -> Option<Facts> {
    Some(Blocked::from_json(stop).ok()?.facts().clone())
}

/// The place of what is stored for one branch of one repository.
pub(super) struct Shelf {
    file: PathBuf,
    branch: String,
}

/// The lock ends with this value.
pub(super) struct Held<'a> {
    shelf: &'a Shelf,
    pub kept: Kept,
    _lock: File,
}

impl Shelf {
    /// None when no stop of any project was ever stored. It then starts no Git.
    pub(super) fn known(root: &Path) -> Option<Shelf> {
        let folder = data_dir_from_env().ok()?.join("blocked");
        folder.is_dir().then_some(())?;
        Shelf::of(root, &git::branch(root).ok()??).ok()
    }

    pub(super) fn of(root: &Path, branch: &str) -> Result<Shelf, String> {
        Ok(Shelf {
            file: place(root, "blocked", branch)?,
            branch: branch.to_owned(),
        })
    }

    pub(super) fn is_used(&self) -> bool {
        self.file.symlink_metadata().is_ok()
    }

    /// A file that is no whole record is named, and never read as one with no stop.
    pub(super) fn read(&self) -> Result<Kept, String> {
        let bytes = match crate::private::read_kept(&self.file) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(Kept::new(&self.branch));
            }
            read => read.ok(),
        };
        bytes
            .and_then(|bytes| Kept::read(&bytes, &self.branch))
            .ok_or_else(|| {
                format!(
                    "the stored stop of this branch cannot be read, so it is not known if a run is blocked: {}. Next step: remove that file, and record the stop again when it is still there.",
                    git::shown(&self.file)
                )
            })
    }

    pub(super) fn hold(&self) -> Result<Held<'_>, String> {
        let lock = self.file.with_extension("lock");
        let lock = crate::private::closed_folder(lock.parent().unwrap_or(&lock))
            .and_then(|()| File::create(&lock))
            .and_then(|file| file.lock().map(|()| file))
            .map_err(|error| self.unwritten(&error))?;
        Ok(Held {
            shelf: self,
            kept: self.read()?,
            _lock: lock,
        })
    }

    fn unwritten(&self, error: &io::Error) -> String {
        format!(
            "{} cannot be written: {error}. Next step: make that folder writable, and then run the same command again.",
            git::shown(&self.file)
        )
    }
}

impl Held<'_> {
    pub(super) fn save(mut self) -> Result<(), String> {
        let Kept { stops, words, .. } = &mut self.kept;
        words.retain(|place, _| stops.contains_key(place));
        let file = &self.shelf.file;
        let written = if self.kept.stops.is_empty() && self.kept.asked.is_none() {
            match fs::remove_file(file) {
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                removed => removed,
            }
        } else {
            seal(self.kept)
                .ok_or_else(|| io::Error::other("it has no JSON form"))
                .and_then(|bytes| Store::save_stats(file, &bytes))
        };
        written.map_err(|error| self.shelf.unwritten(&error))
    }
}
