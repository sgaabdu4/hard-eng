//! What is kept of the looks at the screens of one clone.
use super::{Look, Name, Seen, Taken, fault};
use crate::git;
use crate::screen_run::pictures::Pictured;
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
/// The folders of the pictures that `request write` tells to attach. They stay, also after a later look.
pub(crate) const MARKED: &str = "marked";
pub(crate) const KEPT: &str = "kept";
/// The name under which a picture holds the first commit that looked like it, when the list of that commit is gone. An older
/// program in another worktree reads no field that it does not know.
const FIRST: &str = "first commit";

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
        for old in self.taken.drain(..more).collect::<Vec<_>>() {
            for seen in old.screens {
                let same = |one: &&mut Seen| one.is_as(&seen.name, &seen.picture.look);
                let mut left = self.taken.iter_mut().flat_map(|taken| &mut taken.screens);
                if let Some(next) = left.find(same) {
                    let first = seen.picture.names.get(FIRST).unwrap_or(&old.head);
                    next.picture.names.insert(FIRST.to_owned(), first.clone());
                }
            }
        }
        let more = self.looks.len().saturating_sub(MOST_LOOKS);
        self.looks.drain(..more);
    }

    /// The oldest commit whose page looked as in this look. The reader saw that one or a later one, so a change since then
    /// can be one that the reader did not see.
    pub fn first_with(&self, look: &Look) -> Option<&str> {
        self.taken.iter().find_map(|taken| {
            let mut screens = taken.screens.iter();
            let seen = screens.find(|seen| seen.is_as(&look.name, &look.look))?;
            Some(
                seen.picture
                    .names
                    .get(FIRST)
                    .unwrap_or(&taken.head)
                    .as_str(),
            )
        })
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

pub(crate) fn folder(root: &Path) -> Result<PathBuf, CheckError> {
    let data = data_dir_from_env().map_err(|error| fault(error.to_string()))?;
    let common = git::common_dir(root)?;
    let of_project = format!("{}\n{}", git::shown(&common), git::prefix(root)?);
    Ok(data.join("looks").join(sha256_hex(of_project.as_bytes())))
}

/// The folder of the looks, made and held for as long as the file stays open.
pub(crate) fn locked(root: &Path) -> Result<(PathBuf, fs::File), CheckError> {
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
    Ok((folder, lock))
}

pub(super) fn read(root: &Path) -> Result<State, CheckError> {
    let file = folder(root)?.join(FILE);
    let bytes = match fs::read(&file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(State {
                format: FORMAT,
                ..State::default()
            });
        }
        read => read.map_err(io)?,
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
        let (folder, lock) = locked(root)?;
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
        let new = self.folder.join("looks.new");
        fs::write(&new, bytes).map_err(io)?;
        fs::rename(&new, self.folder.join(FILE)).map_err(io)?;
        self.clear()
    }

    /// Removes each folder of pictures that no kept list names, and that no request attaches.
    fn clear(&self) -> Result<(), CheckError> {
        let screens = self.state.taken.iter().flat_map(|taken| &taken.screens);
        let named: BTreeSet<&str> = screens.map(|seen| seen.files.as_str()).collect();
        for entry in fs::read_dir(&self.folder).map_err(io)? {
            let entry = entry.map_err(io)?;
            let name = entry.file_name();
            let is_named = name
                .to_str()
                .is_some_and(|name| [MARKED, KEPT].contains(&name) || named.contains(name));
            if entry.file_type().map_err(io)?.is_dir() && !is_named {
                fs::remove_dir_all(entry.path()).map_err(io)?;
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

#[cfg(test)]
mod tests {
    use super::{MOST_TAKEN, State};
    use crate::look::{Look, Name, Seen, Taken};
    use crate::screen_run::pictures::Pictured;

    #[test]
    fn the_first_commit_of_a_look_stays_known_when_its_list_is_gone() {
        let name = Name {
            app: ".".to_owned(),
            route: "/a".to_owned(),
            state: None,
            width: 390,
        };
        let taken = |at: usize, look: &str| Taken {
            head: format!("commit {at}"),
            tree: format!("tree {at}"),
            start: "start".to_owned(),
            screens: vec![Seen {
                name: name.clone(),
                files: String::new(),
                picture: Pictured {
                    look: look.to_owned(),
                    ..Pictured::default()
                },
                like: None,
            }],
        };
        let look = |look: &str| Look {
            branch: "work".to_owned(),
            name: name.clone(),
            look: look.to_owned(),
            points: Vec::new(),
            rounds: 0,
        };
        let mut state = State::default();
        for at in 0..MOST_TAKEN + 5 {
            state.keep(taken(at, if at == 3 { "other" } else { "same" }));
        }
        assert_eq!(state.taken.len(), MOST_TAKEN);
        assert_eq!(state.first_with(&look("same")), Some("commit 0"));
        assert_eq!(state.first_with(&look("other")), None);
        assert_eq!(state.first_with(&look("new")), None);
    }
}
