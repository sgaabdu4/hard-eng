use super::rule::Known;
use crate::git;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const FORMAT: &str = "hard-eng-versions 1";

/// What the last refresh learned, with its time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copy {
    /// The second in Unix time at which the refresh began.
    pub read: u64,
    /// Why the known faults were not read.
    pub no_faults: Option<String>,
    /// By kind and name. An error is the reason why a name is not known.
    pub names: BTreeMap<String, Result<Known, String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stored {
    Copy(Copy),
    None,
    Damaged(String),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed {
    format: String,
    sha256: String,
    copy: Copy,
}

fn seal(copy: &Copy) -> Result<String, String> {
    let bytes = serde_json::to_vec(copy).map_err(|error| error.to_string())?;
    Ok(sha256_hex(&bytes))
}

/// One file for each repository, so each worktree of a clone reads the same copy.
pub(crate) fn file(root: &Path) -> Result<PathBuf, String> {
    let data = data_dir_from_env().map_err(|error| error.to_string())?;
    let common = git::common_dir(root).map_err(|error| error.0)?;
    let project = sha256_hex(common.as_os_str().as_encoded_bytes());
    Ok(data.join("versions").join(format!("{project}.json")))
}

pub fn save(file: &Path, copy: &Copy) -> Result<(), String> {
    let sealed = Sealed {
        format: FORMAT.to_owned(),
        sha256: seal(copy)?,
        copy: copy.clone(),
    };
    let bytes = serde_json::to_vec(&sealed).map_err(|error| error.to_string())?;
    Store::save_stats(file, &bytes)
        .map_err(|error| format!("the copy of the versions cannot be stored: {error}"))
}

pub fn read(file: &Path) -> Stored {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Stored::None,
        Err(error) => return Stored::Damaged(error.to_string()),
    };
    let Ok(sealed) = serde_json::from_slice::<Sealed>(&bytes) else {
        return Stored::Damaged("it has not the form that this program writes".into());
    };
    if sealed.format != FORMAT || seal(&sealed.copy).as_ref() != Ok(&sealed.sha256) {
        return Stored::Damaged("its content does not match its seal".into());
    }
    Stored::Copy(sealed.copy)
}
