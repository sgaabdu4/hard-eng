use super::{InstallError, Target, read};
use crate::git::{self, GitError, shell_word, shown};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

const MARKER: &str = "# hard-eng pre-push";
const OURS: &str = "command -v hard-eng >/dev/null || ";
const FILE: &str = "pre-push";
const SHELLS: [&str; 5] = ["sh", "bash", "dash", "zsh", "ksh"];
/// The first words of a line that may run before the line of Hard Eng: none of them reads the refs.
const BEFORE: [&str; 2] = ["set", "export"];

pub(super) struct PushHook {
    pub file: Target,
    pub note: String,
}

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
    let line = format!(
        "{OURS}{{ echo \"pre-push: hard-eng is not on PATH, so nothing is pushed. Install it or \
         put it on PATH, then push again.\" >&2; exit 1; }}; hard_eng_refs=$(mktemp) && \
         cat >\"$hard_eng_refs\" && hard-eng push{root} \"$@\" <\"$hard_eng_refs\" && \
         exec <\"$hard_eng_refs\" && rm -f \"$hard_eng_refs\" || {{ rm -f \"$hard_eng_refs\"; \
         exit 1; }} {mark}"
    );
    (line, mark)
}

/// The pre-push hook that this project needs, or `None` where no push of it can run one.
pub(super) fn plan(root: &Path) -> Result<Option<PushHook>, InstallError> {
    let Ok(root) = root.canonicalize() else {
        return Ok(None);
    };
    let holds_git = |folder: &Path| fs::symlink_metadata(folder.join(".git")).is_ok();
    if !root.ancestors().any(holds_git) {
        return Ok(None);
    }
    let top = git::repository(&root).map_err(failed)?;
    let Ok(below) = root.strip_prefix(&top) else {
        return Ok(None);
    };
    if !below.as_os_str().is_empty() && git::is_ignored(&top, &root).map_err(failed)? {
        return Ok(None);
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
    let Some(folder) = folder(&top, &common, &line)? else {
        return Ok(None);
    };
    let path = folder.path.join(FILE);
    let name = shown(path.strip_prefix(&top).unwrap_or(&path));
    let old = read(&path, &name)?;
    let new = match &old {
        None => Some((
            format!("#!/bin/sh\n{line}\n"),
            fs::Permissions::from_mode(0o755),
        )),
        Some(found) => {
            if !folder.husky && found.permissions.mode() & 0o111 == 0 {
                return Err(InstallError::new(
                    format!("Git skips {name}, because it is not executable."),
                    format!("run `chmod +x {}`", shell_word(Path::new(&name))),
                ));
            }
            let held = Held {
                name: &name,
                text: &found.text,
                husky: folder.husky,
                tracked: !path.starts_with(&common)
                    && path.starts_with(&top)
                    && git::is_tracked(&top, &path).map_err(failed)?,
            };
            held.with(&line, &mark)?
                .map(|text| (text, found.permissions.clone()))
        }
    };
    let note = if new.is_none() {
        String::new()
    } else {
        note(&top, &common, &path, &name, folder.husky)?
    };
    let new = new.map(|(text, mode)| (text, Some(mode)));
    Ok(Some(PushHook {
        file: Target {
            name,
            path,
            old,
            new,
        },
        note,
    }))
}

fn failed(error: GitError) -> InstallError {
    InstallError::new(error.0, "repair that fault".into())
}

/// The folder whose `pre-push` Git runs for this repository, as far as install may write there.
/// `None`: the folder is outside the repository and already calls the program.
fn folder(top: &Path, common: &Path, line: &str) -> Result<Option<Folder>, InstallError> {
    let Some(set) = git::hooks_path(top).map_err(failed)? else {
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
        let held = fs::read_to_string(path.join(FILE))
            .is_ok_and(|text| text.lines().any(|held| held == line));
        if held {
            return Ok(None);
        }
        return Err(InstallError::new(
            format!(
                "core.hooksPath is {}, which is outside the repository, and install writes nothing there.",
                shown(&path)
            ),
            format!(
                "give this repository its own hooks folder with `git config core.hooksPath .githooks`, or add this line to {}:\n{line}\nsave that",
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
    tracked: bool,
}

impl Held<'_> {
    /// The new text of the hook, or `None` when it already calls the program.
    fn with(&self, line: &str, mark: &str) -> Result<Option<String>, InstallError> {
        let mut lines: Vec<&str> = self.text.split_inclusive('\n').collect();
        let plain = |held: &str| held.trim_end_matches(['\n', '\r']).to_owned();
        let new = format!("{line}\n");
        let called = lines.iter().position(|held| {
            let held = plain(held);
            held == line || (held.starts_with(OURS) && held.ends_with(mark))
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
        let ours = lines.iter().enumerate().all(|(at, held)| {
            held.trim().is_empty()
                || (at == 0 && held.starts_with("#!"))
                || (held.starts_with(OURS) && held.contains(MARKER))
        });
        if !ours && !self.tracked {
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

fn reads_no_refs(line: &str) -> bool {
    let line = line.trim();
    let first = line.split_whitespace().next().unwrap_or_default();
    line.is_empty()
        || line.starts_with('#')
        || BEFORE.contains(&first)
        || first.starts_with("PATH=")
        || (line.starts_with(OURS) && line.contains(MARKER))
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

/// What the person must know about the file that install writes.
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
