//! What the installed Git and the settings of the person say, for the guard: which names Git runs as its own commands,
//! and what an alias runs.

use super::git_names::BUILT_IN;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};

/// Whether Git runs a command of its own by this name and never an alias: a built-in command, or one installed beside
/// Git or on PATH. Git runs those first, an alias only after.
pub(super) fn is_git_command(name: &str) -> bool {
    if BUILT_IN.contains(&name) || ["push", "send-pack"].contains(&name) {
        return true;
    }
    static LISTED: OnceLock<Vec<String>> = OnceLock::new();
    LISTED
        .get_or_init(|| listed(&["--list-cmds=main,others,nohelpers"]).unwrap_or_default())
        .iter()
        .any(|listed| listed == name)
}

/// What the alias of this name runs in `folder`, from the settings of the clone, the person and the machine.
/// Each alias is looked up once for a command.
pub(super) fn alias(folder: &Path, git_dir: Option<&str>, name: &str) -> Option<String> {
    type Known = Mutex<HashMap<(PathBuf, Option<String>, String), Option<String>>>;
    static KNOWN: OnceLock<Known> = OnceLock::new();
    let asked = (
        folder.to_owned(),
        git_dir.map(str::to_owned),
        name.to_owned(),
    );
    let known = KNOWN.get_or_init(Known::default);
    if let Some(found) = known.lock().ok()?.get(&asked) {
        return found.clone();
    }
    let key = format!("alias.{name}");
    let dir = git_dir.map(|dir| format!("--git-dir={dir}"));
    let mut args: Vec<&str> = dir.iter().map(String::as_str).collect();
    args.extend(["config", "--get", &key]);
    let found = listed_in(folder, &args)
        .map(|words| words.join("\n"))
        .filter(|alias| !alias.is_empty());
    known.lock().ok()?.insert(asked, found.clone());
    found
}

/// What the alias of this name runs from the settings of the person and the machine alone.
pub(super) fn own_alias(name: &str) -> Option<String> {
    let key = format!("alias.{name}");
    ["--global", "--system"].into_iter().find_map(|scope| {
        let words = listed(&["config", "--includes", scope, "--get", &key])?;
        Some(words.join("\n")).filter(|alias| !alias.is_empty())
    })
}

fn listed(args: &[&str]) -> Option<Vec<String>> {
    listed_in(&std::env::current_dir().ok()?, args)
}

/// The lines that Git prints, with the settings of the person: Git runs an alias with them too.
fn listed_in(folder: &Path, args: &[&str]) -> Option<Vec<String>> {
    let program = crate::git::trusted_git(folder).ok()?;
    let mut command = crate::git::closed_git(&program, folder);
    for name in [
        "GIT_CONFIG_NOSYSTEM",
        "GIT_CONFIG_SYSTEM",
        "GIT_CONFIG_GLOBAL",
    ] {
        command.env_remove(name);
    }
    for name in [
        "PATH",
        "HOME",
        "XDG_CONFIG_HOME",
        "GIT_CONFIG_NOSYSTEM",
        "GIT_CONFIG_SYSTEM",
        "GIT_CONFIG_GLOBAL",
        "GIT_EXEC_PATH",
    ] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let output = command
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output
        .status
        .success()
        .then(|| text.lines().map(str::to_owned).collect())
}
