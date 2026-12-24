//! Whether a file of the start of a stack can have given its compose project a name.
use crate::git::shell_word;
use serde::Deserialize;
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use yaml_serde::{Deserializer, Value};

const VARIABLE: &str = "COMPOSE_PROJECT_NAME";
/// A compose or environment file is far smaller.
const LIMIT: usize = 1 << 20;

/// The text of a file that lies in the worktree and does not hold the variable.
fn text_of(tree: &Path, file: &Path) -> Result<String, String> {
    let shown = shell_word(file);
    let unread = || format!("{shown} was not read");
    if !file.is_absolute() {
        return Err(unread());
    }
    let real = file.canonicalize().map_err(|_| unread())?;
    if !real.starts_with(tree) {
        return Err(format!("{shown} is not in the worktree"));
    }
    if !real.metadata().is_ok_and(|one| one.is_file()) {
        return Err(unread());
    }
    let mut text = String::new();
    File::open(&real)
        .and_then(|open| open.take(LIMIT as u64 + 1).read_to_string(&mut text))
        .map_err(|_| unread())?;
    if text.len() > LIMIT {
        return Err(unread());
    }
    if text.contains(VARIABLE) {
        return Err(format!("{shown} holds {VARIABLE}"));
    }
    Ok(text)
}

fn compose_file(tree: &Path, file: &Path) -> Result<(), String> {
    let text = text_of(tree, file)?;
    let shown = shell_word(file);
    let unread = || format!("{shown} was not read as a compose file");
    for part in Deserializer::from_str(&text) {
        match Value::deserialize(part).map_err(|_| unread())? {
            Value::Null => {}
            Value::Mapping(top) if top.contains_key("name") => {
                return Err(format!("{shown} gives the project a name"));
            }
            Value::Mapping(top) if top.contains_key("<<") => {
                return Err(format!(
                    "{shown} merges a part into its top, which can name the project"
                ));
            }
            Value::Mapping(_) => {}
            _ => return Err(unread()),
        }
    }
    Ok(())
}

/// The `.env` that compose reads by itself from a folder. It passes over a folder of that name.
fn dot_env(tree: &Path, folder: &Path) -> Result<(), String> {
    let file = folder.join(".env");
    match fs::symlink_metadata(&file) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        _ if file.is_dir() => Ok(()),
        _ => text_of(tree, &file).map(drop),
    }
}

/// The reason is why it is not sure that the folder gave the name. The labels are those of compose.
pub(crate) fn no_file_names_it(
    tree: &Path,
    folder: Option<&str>,
    compose_files: Option<&str>,
    env_files: Option<&str>,
) -> Result<(), String> {
    let listed = |label: Option<&str>| -> Vec<PathBuf> {
        let parts = label.unwrap_or_default().split(',');
        parts
            .filter(|part| !part.is_empty())
            .map(PathBuf::from)
            .collect()
    };
    let compose_files = listed(compose_files);
    if compose_files.is_empty() {
        return Err("a container of it lists no compose file".to_owned());
    }
    for file in &compose_files {
        compose_file(tree, file)?;
    }
    for file in listed(env_files) {
        text_of(tree, &file)?;
    }
    let beside = compose_files.iter().filter_map(|file| file.parent());
    for folder in beside.chain(folder.map(Path::new)) {
        dot_env(tree, folder)?;
    }
    Ok(())
}
