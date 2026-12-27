//! What is kept of the looks at the screens of one clone.
use super::{Look, Name, Taken, fault};
use crate::git;
use crate::screen_run::pictures::Pictured;
use crate::store::Store;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::work::{CheckError, io};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

const FORMAT: u32 = 1;
const MOST_TAKEN: usize = 40;
const MOST_LOOKS: usize = 2000;
const FILE: &str = "looks.json";

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct State {
    format: u32,
    pub taken: Vec<Taken>,
    pub looks: Vec<Look>,
    /// The starts of the diffs whose pictures could not be taken.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tried: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed<T> {
    digest: String,
    state: T,
}

impl State {
    pub fn taken(&self, tree: &str, start: &str) -> Option<&Taken> {
        let is_it = |one: &&Taken| one.tree == tree && one.start == start;
        self.taken.iter().rev().find(is_it)
    }

    pub fn keep(&mut self, taken: Taken) {
        self.taken.push(taken);
        let more = self.taken.len().saturating_sub(MOST_TAKEN);
        self.taken.drain(..more);
        let more = self.looks.len().saturating_sub(MOST_LOOKS);
        self.looks.drain(..more);
    }

    pub fn could_not_take(&mut self, start: &str) {
        self.tried.retain(|one| one != start);
        self.tried.push(start.to_owned());
        let more = self.tried.len().saturating_sub(MOST_TAKEN);
        self.tried.drain(..more);
    }

    pub fn next_number(&self) -> u32 {
        let points = self.looks.iter().flat_map(|look| &look.points);
        points.map(|point| point.number).max().unwrap_or(0) + 1
    }

    fn digest(&self) -> Result<String, CheckError> {
        serde_json::to_vec(self)
            .map(|bytes| sha256_hex(&bytes))
            .map_err(|error| fault(error.to_string()))
    }
}

fn folder(root: &Path) -> Result<PathBuf, CheckError> {
    let data = data_dir_from_env().map_err(|error| fault(error.to_string()))?;
    let common = git::common_dir(root)?;
    let of_project = format!("{}\n{}", git::shown(&common), git::prefix(root)?);
    Ok(data.join("looks").join(sha256_hex(of_project.as_bytes())))
}

pub(super) fn read(root: &Path) -> Result<State, CheckError> {
    let file = folder(root)?.join(FILE);
    let bytes = match crate::private::read_kept(&file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(State {
                format: FORMAT,
                ..State::default()
            });
        }
        Err(error) if error.kind() != std::io::ErrorKind::Other => return Err(io(error)),
        read => read.map_err(|error| {
            fault(format!(
                "the stored looks {} cannot be read ({error}), so no look counts. Next step: run rm {}, and then the same command again.",
                git::shown(&file),
                git::shell_word(&file)
            ))
        })?,
    };
    let sealed: Option<Sealed<State>> = serde_json::from_slice(&bytes).ok();
    let whole = sealed.filter(|sealed| {
        sealed.state.format == FORMAT
            && sealed
                .state
                .digest()
                .is_ok_and(|digest| digest == sealed.digest)
    });
    whole.map(|sealed| sealed.state).ok_or_else(|| {
        fault(format!(
            "the stored looks {} are damaged, so no look counts. Next step: run rm {}, and then the same command again.",
            git::shown(&file),
            git::shell_word(&file)
        ))
    })
}

/// The looks of one clone. The lock ends with this value.
pub(super) struct Shelf {
    folder: PathBuf,
    pub state: State,
    _lock: fs::File,
}

impl Shelf {
    pub fn open(root: &Path) -> Result<Self, CheckError> {
        let folder = folder(root)?;
        // The pictures can show data of people, so only this account may look into it.
        let mut maker = fs::DirBuilder::new();
        maker
            .recursive(true)
            .mode(0o700)
            .create(&folder)
            .map_err(io)?;
        let lock = fs::File::create(folder.join("lock")).map_err(io)?;
        lock.lock().map_err(io)?;
        Ok(Self {
            state: read(root)?,
            folder,
            _lock: lock,
        })
    }

    pub fn save(&self) -> Result<(), CheckError> {
        let written = Sealed {
            digest: self.state.digest()?,
            state: &self.state,
        };
        let bytes = serde_json::to_vec(&written).map_err(|error| fault(error.to_string()))?;
        Store::save_stats(&self.folder.join(FILE), &bytes).map_err(io)?;
        self.clear()
    }

    /// Removes each folder of pictures that no kept list names, and what a killed run was writing.
    fn clear(&self) -> Result<(), CheckError> {
        let screens = self.state.taken.iter().flat_map(|taken| &taken.screens);
        let named: BTreeSet<&str> = screens.map(|seen| seen.files.as_str()).collect();
        for entry in fs::read_dir(&self.folder).map_err(io)? {
            let entry = entry.map_err(io)?;
            let name = entry.file_name();
            let is_named = name.to_str().is_some_and(|name| named.contains(name));
            let is_left = name.as_encoded_bytes().starts_with(b"writing-");
            if entry.file_type().map_err(io)?.is_dir() && !is_named {
                fs::remove_dir_all(entry.path()).map_err(io)?;
            } else if is_left {
                fs::remove_file(entry.path()).map_err(io)?;
            }
        }
        Ok(())
    }

    pub fn path(&self, files: &str) -> PathBuf {
        self.folder.join(files)
    }

    /// Copies the pictures of one screen into a folder of its own and gives its name.
    pub fn keep_files(
        &self,
        from: &Path,
        name: &Name,
        picture: &Pictured,
    ) -> Result<String, CheckError> {
        let parts = format!("{name:?}\n{}\n{:?}", picture.look, picture.moved);
        let folder = sha256_hex(parts.as_bytes());
        let folder: String = folder.chars().take(16).collect();
        let place = self.path(&folder);
        fs::create_dir_all(&place).map_err(io)?;
        for file in picture.head.iter().chain(&picture.base) {
            fs::copy(from.join(file), place.join(file)).map_err(io)?;
        }
        Ok(folder)
    }
}
