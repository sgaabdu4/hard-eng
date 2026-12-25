use super::old_version::OLDER;
use super::{InstallError, Target, failed, pin, read};
use crate::git::{self, GitError, shell_word, shown};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

const MARKER: &str = "# hard-eng pre-push";
/// How the line of each version starts.
const OURS: [&str; 2] = ["hard_eng=", "command -v hard-eng >/dev/null || "];
const FILE: &str = "pre-push";
const SHELLS: [&str; 5] = ["sh", "bash", "dash", "zsh", "ksh"];
/// The options of `set` that may stand above the line of Hard Eng. `noexec` would skip that line.
const LETTERS: &str = "aefhuvxCE";
const OPTIONS: [&str; 6] = [
    "allexport",
    "errexit",
    "noglob",
    "nounset",
    "pipefail",
    "xtrace",
];

pub(super) struct PushHook {
    pub file: Target,
    top: PathBuf,
    common: PathBuf,
    husky: bool,
}

/// How `core.hooksPath` of the repository at a folder is read.
pub(super) type HooksPath<'a> = &'a dyn Fn(&Path) -> Result<Option<String>, GitError>;

struct Folder {
    path: PathBuf,
    /// husky starts the file through its own shell, so the file needs no mode and no `#!` line.
    husky: bool,
}

/// The line of the project at `prefix` below the top, and the comment that marks it as its line.
fn line_of(prefix: &str) -> (String, String) {
    let (root, mark) = if prefix.is_empty() {
        (String::new(), MARKER.to_owned())
    } else {
        let root = format!(" --root {}", shell_word(Path::new(prefix)));
        (root, format!("{MARKER} {prefix}"))
    };
    let program = shell_word(&Path::new(prefix).join(pin::PROGRAM));
    let lock = shell_word(&Path::new(prefix).join(pin::LOCK));
    // A clone shares its hooks between branches, and some can still hold the older version.
    let line = format!(
        "hard_eng={program}; [ -x \"$hard_eng\" ] || hard_eng=hard-eng; \
         if [ -f {OLDER} ] && [ ! -e {lock} ]; then hard_eng=python3; fi; \
         command -v \"$hard_eng\" >/dev/null || {{ echo \"pre-push: hard-eng is not on PATH, so nothing is pushed. Install it or \
         put it on PATH, then push again.\" >&2; exit 1; }}; if hard_eng_refs=$(mktemp) && \
         cat >\"$hard_eng_refs\" && if [ \"$hard_eng\" = python3 ]; then python3 {OLDER} pre-push; else \
         \"$hard_eng\" push{root} \"$@\"; fi <\"$hard_eng_refs\" && \
         exec <\"$hard_eng_refs\" && rm -f \"$hard_eng_refs\"; then :; else \
         rm -f \"$hard_eng_refs\"; exit 1; fi {mark}"
    );
    (line, mark)
}

/// The folders where projects keep hooks that Git tracks, and point Git at when their packages are installed.
const TRACKED: [&str; 2] = [".githooks", ".husky"];

/// The pre-push hooks that this project needs, or none where no push of it can run one.
pub(super) fn plan(root: &Path, hooks_path: HooksPath<'_>) -> Result<Vec<PushHook>, InstallError> {
    let Ok(root) = root.canonicalize() else {
        return Ok(Vec::new());
    };
    let holds_git = |folder: &Path| fs::symlink_metadata(folder.join(".git")).is_ok();
    if !root.ancestors().any(holds_git) {
        return Ok(Vec::new());
    }
    let top = git::repository(&root).map_err(failed)?;
    let Ok(below) = root.strip_prefix(&top) else {
        return Ok(Vec::new());
    };
    if !below.as_os_str().is_empty() && git::is_ignored(&top, &root).map_err(failed)? {
        return Ok(Vec::new());
    }
    let prefix = git::path_text(below).map_err(failed)?;
    if prefix.chars().any(char::is_control) {
        return Err(InstallError::new(
            format!(
                "the path of the project folder, {}, holds a control character.",
                shown(below)
            ),
            "rename that folder".into(),
        ));
    }
    let (line, mark) = line_of(prefix);
    let common = git::common_dir(&root).map_err(failed)?;
    let set = hooks_path(&top).map_err(failed)?;
    let mut folders = Vec::new();
    if set.is_none() {
        // This clone can be without the packages that set core.hooksPath, and each other clone gets them.
        for name in TRACKED {
            let path = top.join(name);
            if fs::symlink_metadata(&path).is_ok_and(|found| found.is_dir())
                && git::is_tracked(&top, &path).map_err(failed)?
            {
                let husky = name == ".husky";
                folders.push(Folder { path, husky });
            }
        }
    }
    let held = |folder| hook_in(folder, &top, &common, (&line, &mark));
    // Git runs no hook of such a folder here, so one that cannot take the line stops nothing.
    let mut hooks: Vec<PushHook> = folders.into_iter().flat_map(&held).collect();
    let run = folder(&top, set, &common, &line, &mark)?;
    if let Some(folder) = run {
        hooks.push(held(folder)?);
    }
    Ok(hooks)
}

fn hook_in(
    folder: Folder,
    top: &Path,
    common: &Path,
    (line, mark): (&str, &str),
) -> Result<PushHook, InstallError> {
    let path = folder.path.join(FILE);
    let name = shown(path.strip_prefix(top).unwrap_or(&path));
    let old = read(&path, &name)?;
    let new = match &old {
        None => Some((
            format!("#!/bin/sh\n{line}\n"),
            fs::Permissions::from_mode(0o755),
        )),
        Some(found) => {
            if !folder.husky {
                is_run(&name, &found.permissions)?;
            }
            let held = Held {
                name: &name,
                text: &found.text,
                husky: folder.husky,
                in_tree: (!path.starts_with(common) && path.starts_with(top))
                    .then_some((top, path.as_path())),
            };
            held.with(line, mark)?
                .map(|text| (text, found.permissions.clone()))
        }
    };
    let new = new.map(|(text, mode)| (text, Some(mode)));
    Ok(PushHook {
        file: Target {
            name,
            path,
            old,
            new,
        },
        top: top.to_owned(),
        common: common.to_owned(),
        husky: folder.husky,
    })
}

fn is_run(name: &str, permissions: &fs::Permissions) -> Result<(), InstallError> {
    if permissions.mode() & 0o111 != 0 {
        return Ok(());
    }
    Err(InstallError::new(
        format!("Git skips {name}, because it is not executable."),
        format!("run `chmod +x {}`", shell_word(Path::new(name))),
    ))
}

/// The folder whose `pre-push` Git runs for this repository, as far as install may write there.
/// `None`: the folder is outside the repository and already calls the program.
fn folder(
    top: &Path,
    set: Option<String>,
    common: &Path,
    line: &str,
    mark: &str,
) -> Result<Option<Folder>, InstallError> {
    let Some(set) = set else {
        refuse_links(common, Path::new("hooks"))?;
        return Ok(Some(Folder {
            path: common.join("hooks"),
            husky: false,
        }));
    };
    if set.is_empty() {
        return Err(InstallError::new(
            "core.hooksPath is set to nothing.".into(),
            "set it to the folder of the hooks, or run `git config --unset core.hooksPath`".into(),
        ));
    }
    let mut path = top.join(set);
    let parent = path.parent().filter(|parent| parent.ends_with(".husky"));
    let husky = path.ends_with("_") && parent.is_some();
    if husky {
        path.pop();
    }
    // The shortest way in: a link below the top or the Git folder is then seen as a link.
    let mut ways: Vec<&Path> = path.ancestors().collect();
    ways.reverse();
    let inside = ways.into_iter().find_map(|way| {
        let real = way.canonicalize().ok()?;
        let anchor = [top, common].into_iter().find(|anchor| real == *anchor)?;
        Some((anchor, path.strip_prefix(way).ok()?))
    });
    let Some((anchor, rest)) = inside else {
        let file = path.join(FILE);
        if let Ok(text) = fs::read_to_string(&file)
            && text.lines().any(|held| held == line)
        {
            let name = shown(&file);
            if !husky {
                let found =
                    fs::metadata(&file).map_err(|error| failed(GitError(error.to_string())))?;
                is_run(&name, &found.permissions())?;
            }
            let held = Held {
                name: &name,
                text: &text,
                husky,
                in_tree: None,
            };
            held.with(line, mark)?;
            return Ok(None);
        }
        return Err(InstallError::new(
            format!(
                "core.hooksPath is {}, set in {}, which is outside the repository, and install writes nothing there.",
                shown(&path),
                shown(Path::new(&git::hooks_path_origin(top).map_err(failed)?))
            ),
            format!(
                "give this repository its own hooks folder with `git config core.hooksPath .githooks`, or, when each repository that uses that folder has Hard Eng, add this line to {}:\n{line}\nsave that",
                shown(&path.join(FILE))
            ),
        ));
    };
    refuse_links(anchor, rest)?;
    Ok(Some(Folder {
        path: anchor.join(rest),
        husky,
    }))
}

fn refuse_links(anchor: &Path, rest: &Path) -> Result<(), InstallError> {
    let mut path = anchor.to_owned();
    for part in rest.components() {
        match part {
            Component::CurDir => continue,
            Component::Normal(name) => path.push(name),
            _ => {
                return Err(InstallError::new(
                    format!("core.hooksPath holds `..`: {}.", shown(&anchor.join(rest))),
                    "set core.hooksPath to the folder itself".into(),
                ));
            }
        }
        if fs::symlink_metadata(&path).is_ok_and(|found| found.file_type().is_symlink()) {
            return Err(InstallError::new(
                format!(
                    "{} is a symbolic link. Install never writes through a link.",
                    shown(&path)
                ),
                "put a plain folder in its place".into(),
            ));
        }
    }
    Ok(())
}

/// A pre-push hook that is already there.
struct Held<'a> {
    name: &'a str,
    text: &'a str,
    husky: bool,
    /// The top and the path of a hook that Git may track.
    in_tree: Option<(&'a Path, &'a Path)>,
}

impl Held<'_> {
    /// The new text of the hook, or `None` when it already calls the program.
    fn with(&self, line: &str, mark: &str) -> Result<Option<String>, InstallError> {
        let mut lines: Vec<&str> = self.text.split_inclusive('\n').collect();
        let plain = |held: &str| held.trim_end_matches(['\n', '\r']).to_owned();
        let first = lines.first().copied().unwrap_or_default();
        if !self.husky && first.starts_with("#!") && !is_shell(first) {
            return Err(InstallError::new(
                format!(
                    "{} is not a POSIX shell script, so install cannot add its line.",
                    self.name
                ),
                format!(
                    "make {} a shell script that starts your own program",
                    self.name
                ),
            ));
        }
        let new = format!("{line}\n");
        let called = lines.iter().position(|held| {
            let held = plain(held);
            held == line || (is_ours(&held) && held.ends_with(mark))
        });
        if let Some(at) = called {
            if !lines.iter().take(at).all(|held| reads_no_refs(held)) {
                return Err(InstallError::new(
                    format!(
                        "{} calls hard-eng below other commands, which can end the hook or read the pushed refs first.",
                        self.name
                    ),
                    format!("move that line of {} up to the second line", self.name),
                ));
            }
            return Ok(match lines.get_mut(at) {
                Some(held) if plain(held) != line => {
                    *held = &new;
                    Some(lines.concat())
                }
                _ => None,
            });
        }
        let ours = lines.iter().enumerate().all(|(at, held)| {
            held.trim().is_empty()
                || (at == 0 && held.starts_with("#!"))
                || (is_ours(held) && held.contains(MARKER))
        });
        let is_tracked = match self.in_tree {
            Some((top, path)) if !ours => git::is_tracked(top, path).map_err(failed)?,
            _ => false,
        };
        if !ours && !is_tracked {
            return Err(InstallError::new(
                format!(
                    "{} is a pre-push hook of your own, which Git does not track, and install never overwrites one.",
                    self.name
                ),
                format!(
                    "add this line as the second line of {}:\n{line}\nsave the file",
                    self.name
                ),
            ));
        }
        let after = usize::from(first.starts_with("#!"));
        let head = lines.get(..after).unwrap_or_default().concat();
        let rest = lines.get(after..).unwrap_or_default().concat();
        let gap = if head.is_empty() || head.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        Ok(Some(format!("{head}{gap}{new}{rest}")))
    }
}

fn is_ours(line: &str) -> bool {
    OURS.iter().any(|start| line.starts_with(start))
}

/// Whether the line leaves the refs, the arguments and the next line to the line of Hard Eng.
fn reads_no_refs(line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || (is_ours(line) && line.contains(MARKER)) {
        return true;
    }
    // Two commands, a command inside a value, a redirection, or a value that goes on below.
    if line.contains([';', '&', '|', '`', '<', '>', '(', '\\', '\'']) {
        return false;
    }
    // A quoted part counts as one letter, so the words are those of the shell.
    let outside = line.split('"').step_by(2).collect::<Vec<_>>().join("q");
    if !line.matches('"').count().is_multiple_of(2) {
        return false;
    }
    let mut words = outside.split_whitespace();
    match words.next() {
        Some("export") => true,
        Some("set") => sets_harmless_options(words),
        Some(word) => word.starts_with("PATH=") && words.next().is_none(),
        None => false,
    }
}

fn sets_harmless_options<'a>(mut words: impl Iterator<Item = &'a str>) -> bool {
    while let Some(word) = words.next() {
        let Some(letters) = word.strip_prefix(['-', '+']) else {
            return false;
        };
        let (letters, is_named) = match letters.split_once('o') {
            Some((before, after)) => (format!("{before}{after}"), true),
            None => (letters.to_owned(), false),
        };
        if !letters.chars().all(|letter| LETTERS.contains(letter))
            || (letters.is_empty() && !is_named)
            || (is_named && !words.next().is_some_and(|name| OPTIONS.contains(&name)))
        {
            return false;
        }
    }
    true
}

fn is_shell(first: &str) -> bool {
    let mut words = first.trim_start_matches("#!").split_whitespace();
    let base = |word: &str| word.rsplit('/').next().unwrap_or(word).to_owned();
    let program = words.next().map(base);
    let program = match program {
        Some(env) if env == "env" => words.find(|word| !word.starts_with('-')).map(base),
        other => other,
    };
    program.is_some_and(|program| SHELLS.contains(&program.as_str()))
}

impl PushHook {
    pub(super) fn is_in_git_folder(&self) -> bool {
        self.file.path.starts_with(&self.common)
    }

    /// What the person must know about the file that install writes.
    pub(super) fn note(&self) -> Result<String, InstallError> {
        note(
            &self.top,
            &self.common,
            &self.file.path,
            &self.file.name,
            self.husky,
        )
    }
}

fn note(
    top: &Path,
    common: &Path,
    path: &Path,
    name: &str,
    husky: bool,
) -> Result<String, InstallError> {
    let mut note = if path.starts_with(common) {
        format!("{name} is in no commit: run `hard-eng install` in each clone.")
    } else if git::is_ignored(top, path).map_err(failed)? {
        format!("Git ignores {name}, so no commit holds it: run `hard-eng install` in each clone.")
    } else {
        format!(
            "Commit {name} with the other files of this setup, so that each clone has the hook."
        )
    };
    if husky && !top.join(".husky/_").join(FILE).exists() {
        note.push_str(
            "\nhusky has not written .husky/_/pre-push here, so Git runs no hook yet: install the project's packages.",
        );
    }
    Ok(note)
}
