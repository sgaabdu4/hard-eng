//! Bun climbs from a folder to the package file whose workspaces hold it, also out of the project.
//! It then runs the scanner that the settings there name, and writes the lock there.
use super::bun::{self, INSTALL};
use crate::git;
use crate::packages::tool;
use crate::plain;
use crate::work::{TempFolder, os};
use serde_json::{Value, json};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

const MANIFEST: &str = "package.json";

/// Why a lock in this folder cannot be moved, `None` when Bun stays in the folder.
pub(super) fn stops(program: &Path, root: &Path, folder: &str) -> Option<String> {
    let own = if folder.is_empty() {
        root.to_owned()
    } else {
        root.join(folder)
    };
    own.ancestors().skip(1).find_map(|above| {
        let file = above.join(MANIFEST);
        let name = git::shown(file.strip_prefix(root).unwrap_or(&file));
        match covers(program, &file, (above, &own)) {
            Ok(false) => None,
            Ok(true) => Some(format!(
                "{name} covers the folder of this lock with its workspaces, so Bun would read the settings there and write the lock there. Next step: take the folder out of these workspaces, or remove its own lock"
            )),
            Err(why) => Some(format!(
                "{name} {why}, so it is not known if its workspaces cover the folder of this lock"
            )),
        }
    })
}

fn covers(program: &Path, file: &Path, folders: (&Path, &Path)) -> Result<bool, String> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("cannot be read: {}", error.kind())),
    };
    let mut manifest = plain::object(&text).map_err(|why| format!("cannot be read: {why}"))?;
    let Some(spaces) = manifest.remove("workspaces") else {
        return Ok(false);
    };
    let list = spaces.as_array();
    let list = list.or_else(|| spaces.get("packages")?.as_array());
    let list: Option<Vec<&str>> = list.and_then(|all| all.iter().map(Value::as_str).collect());
    let Some(list) = list else {
        return climbs(program, folders, &spaces);
    };
    // One that names no folder can make Bun fail, so each one is asked alone. Those that take
    // folders out stay, in their order.
    let takes_out = |one: &str| one.starts_with('!');
    for wanted in list.iter().filter(|one| !takes_out(one)) {
        if wanted.starts_with('/') {
            return Ok(true);
        }
        let some: Vec<&&str> = list
            .iter()
            .filter(|one| one == &wanted || takes_out(one))
            .collect();
        if climbs(program, folders, &json!(some))? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Asks the pinned Bun itself, with two empty package files at the same paths in a folder of its
/// own. So no setting of the project or of the user counts, and there is no package to ask for.
fn climbs(program: &Path, (above, own): (&Path, &Path), spaces: &Value) -> Result<bool, String> {
    let failed = |error: std::io::Error| format!("cannot be judged: {}", error.kind());
    let apart = TempFolder::create("hard-eng-above").map_err(|error| error.0)?;
    let place = |folder: &Path| {
        apart
            .path()
            .join(folder.strip_prefix("/").unwrap_or(folder))
    };
    let (above, own) = (place(above), place(own));
    fs::create_dir_all(&own).map_err(failed)?;
    let outer = json!({ "name": "above", "workspaces": spaces });
    fs::write(above.join(MANIFEST), outer.to_string()).map_err(failed)?;
    fs::write(own.join(MANIFEST), r#"{"name": "own"}"#).map_err(failed)?;
    let words = os(&["install", "--lockfile-only", "--ignore-scripts"]);
    let mut command = tool(program, &own, &words);
    command.env("HOME", apart.path());
    let run = bun::run(command, INSTALL).map_err(|why| format!("cannot be judged: {why}"))?;
    if above.join("bun.lock").exists() {
        return Ok(true);
    }
    if run.status.success() {
        return Ok(false);
    }
    Err("cannot be judged by Bun".into())
}
