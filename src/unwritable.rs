//! Names a folder that refuses a write, after a run stopped.

use crate::git::{self, shown};
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(crate) fn told(root: &Path, records: &Path) -> Option<String> {
    let objects = git::common_dir(root).ok().map(|dir| dir.join("objects"));
    let closed: Vec<PathBuf> = objects
        .into_iter()
        .chain([records.to_owned()])
        .filter(|folder| refuses(folder))
        .collect();
    let first = closed.first()?;
    let names: Vec<String> = closed.iter().map(|folder| shown(folder)).collect();
    let git = if first.ends_with("objects") {
        " A commit needs the Git folder too, and a push starts its own checks."
    } else {
        ""
    };
    Some(format!(
        "{} cannot be written by this command, so no answer was stored and none counts.{git} Next step: run the same command outside its sandbox. In Codex, approve that, or name each folder in writable_roots under [sandbox_workspace_write] in ~/.codex/config.toml.",
        names.join(" and ")
    ))
}

fn refuses(folder: &Path) -> bool {
    let Some(folder) = folder.ancestors().find(|one| one.is_dir()) else {
        return false;
    };
    let probe = folder.join(format!("tmp_obj_hard-eng-{}", std::process::id()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(probe);
            false
        }
        Err(error) => matches!(
            error.kind(),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
        ),
    }
}
