//! What the installed Git and the settings of the person say, for the guard: which names Git runs as its own commands,
//! and what an alias runs.

use super::git_names::BUILT_IN;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};

/// Names that Git still runs as an alias: commands that newer Git versions no longer run by default.
const GIVEN_UP: [&str; 2] = ["whatchanged", "pack-redundant"];

/// Whether Git runs a command of its own by this name and never an alias: a built-in command, or one installed beside
/// Git or on PATH. Git runs those first, an alias only after. Found by the files alone, so it starts no Git.
pub(super) fn is_git_command(name: &str) -> bool {
    if GIVEN_UP.contains(&name) {
        return false;
    }
    if BUILT_IN.contains(&name) || ["push", "send-pack", "http-push"].contains(&name) {
        return true;
    }
    !name.is_empty()
        && !name.contains(['/', '\\'])
        && folders()
            .iter()
            .any(|folder| is_program(&folder.join(format!("git-{name}"))))
}

/// The folders where Git looks for a command `git-<name>`: its own folder of commands, then PATH.
fn folders() -> &'static [PathBuf] {
    static FOLDERS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    FOLDERS.get_or_init(|| {
        let mut found: Vec<PathBuf> = std::env::var_os("GIT_EXEC_PATH")
            .map(PathBuf::from)
            .into_iter()
            .collect();
        let program = std::env::current_dir()
            .ok()
            .and_then(|here| crate::git::trusted_git(&here).ok());
        if let Some(program) = program.map(|program| program.canonicalize().unwrap_or(program)) {
            let top = program.parent().and_then(Path::parent);
            for below in ["libexec/git-core", "lib/git-core"] {
                found.extend(top.map(|top| top.join(below)));
            }
        }
        // Apple's Git is started through /usr/bin/git, and its commands lie with the developer tools.
        for folder in [
            "/Library/Developer/CommandLineTools/usr/libexec/git-core",
            "/Applications/Xcode.app/Contents/Developer/usr/libexec/git-core",
        ] {
            found.push(PathBuf::from(folder));
        }
        found.extend(
            std::env::var_os("PATH")
                .iter()
                .flat_map(std::env::split_paths),
        );
        found
    })
}

fn is_program(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file() || path.with_extension("exe").is_file()
    }
}

/// What the alias of this name runs in `folder`, from the settings of the clone, the person and the machine.
/// Each alias is looked up once for a command.
/// `home` names the folders of the person's settings that the command sets.
pub(super) fn alias(
    folder: &Path,
    (git_dir, home): (Option<&str>, &[(String, String)]),
    name: &str,
) -> Option<String> {
    type Asked = (PathBuf, Option<String>, Vec<(String, String)>, String);
    type Known = Mutex<HashMap<Asked, Option<String>>>;
    static KNOWN: OnceLock<Known> = OnceLock::new();
    let asked = (
        folder.to_owned(),
        git_dir.map(str::to_owned),
        home.to_vec(),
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
    let found = listed_in(folder, &args, home)
        .map(|words| words.join("\n"))
        .filter(|alias| !alias.is_empty());
    known.lock().ok()?.insert(asked, found.clone());
    found
}

/// What the alias of this name runs from the settings of the person and the machine alone.
pub(super) fn own_alias(name: &str, home: &[(String, String)]) -> Option<String> {
    let key = format!("alias.{name}");
    let here = std::env::current_dir().ok()?;
    ["--global", "--system"].into_iter().find_map(|scope| {
        let words = listed_in(&here, &["config", "--includes", scope, "--get", &key], home)?;
        Some(words.join("\n")).filter(|alias| !alias.is_empty())
    })
}

/// The lines that Git prints, with the settings of the person: Git runs an alias with them too.
fn listed_in(folder: &Path, args: &[&str], home: &[(String, String)]) -> Option<Vec<String>> {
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
    for (name, value) in home {
        command.env(name, folder.join(value));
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

/// The texts of the aliases that one command runs, each with the count of aliases that led to it, and that count for
/// the text that is read now.
#[derive(Default)]
pub(crate) struct Expanded {
    depth_of: std::cell::RefCell<HashMap<String, usize>>,
    now: std::cell::Cell<usize>,
}

/// The most aliases that one command may run, each one through another.
const MOST_ALIASES: usize = 32;

/// The most texts of aliases that one command may run in all.
const MOST_TEXTS: usize = 512;

impl Expanded {
    /// The text that the guard reads next.
    pub(super) fn reading(&self, text: &str) {
        let depth = self.depth_of.borrow().get(text).copied().unwrap_or(0);
        self.now.set(depth);
    }

    /// The texts that the aliases of the text read now run. An alias that names itself, or one that names it back,
    /// gives a new text each time without an end: Git stops it, the guard too.
    pub(super) fn ran(&self, texts: &[String]) -> Result<(), super::Refusal> {
        let depth = self.now.get() + 1;
        let mut depth_of = self.depth_of.borrow_mut();
        for text in texts {
            depth_of.entry(text.clone()).or_insert(depth);
        }
        if depth > MOST_ALIASES {
            return Err(super::Refusal::Named(format!(
                "This command runs more than {MOST_ALIASES} Git aliases one through another, so one names itself or another names it back. Write the whole git command."
            )));
        }
        if depth_of.len() > MOST_TEXTS {
            return Err(super::Refusal::Named(format!(
                "This command runs Git aliases in more than {MOST_TEXTS} ways. Split it into shorter commands."
            )));
        }
        Ok(())
    }
}
