//! What the installed Git and the settings of the person say, for the guard: which names Git runs as its own commands,
//! and what an alias runs.

use super::git_names::BUILT_IN;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;

/// Names that Git still runs as an alias: commands that newer Git versions no longer run by default.
const GIVEN_UP: [&str; 2] = ["whatchanged", "pack-redundant"];

/// Whether Git runs a command of its own by this name and never an alias: a built-in command, or one installed beside
/// Git or on PATH. Git runs those first, an alias only after. Found by the files alone, so it starts no Git.
pub(super) fn is_git_command(name: &str) -> bool {
    if GIVEN_UP.contains(&name) {
        return false;
    }
    if BUILT_IN.contains(&name) || super::git::SENDS.contains(&name) {
        return true;
    }
    // A disk that reads names in any capitals finds git-push for PUSH, so such a name is judged as an alias too.
    if name.is_empty() || name != name.to_ascii_lowercase() || name.contains(['/', '\\']) {
        return false;
    }
    // One command can name the same alias many times, and the files stay the same while the guard reads it.
    thread_local! {
        static FOUND: std::cell::RefCell<HashMap<String, bool>> = std::cell::RefCell::default();
    }
    FOUND.with_borrow_mut(|found| {
        *found.entry(name.to_owned()).or_insert_with(|| {
            folders()
                .iter()
                .any(|folder| is_program(&folder.join(format!("git-{name}"))))
        })
    })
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
/// `home` names the folders of the person's settings that the command sets.
pub(super) fn alias(
    folder: Option<&Path>,
    (git_dir, home): (Option<&str>, &[(String, String)]),
    name: &str,
) -> Vec<String> {
    // Settings that neither reading gives can hold anything.
    let Some(kept) = super::aliases::of(folder, git_dir, home) else {
        return vec![super::shell::RUN_TIME.to_string()];
    };
    let values = kept.aliases.get(name).cloned();
    values
        .unwrap_or_default()
        .into_iter()
        .filter(|alias| !alias.is_empty())
        .collect()
}

/// What Git prints, with the settings of the person: Git runs an alias with them too.
pub(super) fn output_in(
    program: &Path,
    folder: &Path,
    args: &[&str],
    home: &[(String, String)],
) -> Option<Vec<u8>> {
    let mut command = crate::git::closed_git(program, folder);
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
    output.status.success().then_some(output.stdout)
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
