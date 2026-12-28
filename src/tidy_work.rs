//! What a worktree holds that would be lost with it.
use crate::git::{self, shell_word};
use crate::plain::one_line;
use crate::tidy_git::{self, Entry, Kind};
use crate::tidy_ignored::{NAMED, Places};
use nix::unistd::{AccessFlags, access};
use std::cell::OnceCell;
use std::fs;
use std::path::{Path, PathBuf};

/// Why a worktree stays, and what to do about it.
#[derive(Debug, Clone)]
pub(crate) struct Why {
    pub(crate) what: String,
    pub(crate) next: String,
}

pub(crate) fn why(what: impl Into<String>, next: impl Into<String>) -> Why {
    Why {
        what: what.into(),
        next: next.into(),
    }
}

/// A question that Git did not answer keeps the worktree.
pub(crate) fn unread(problem: String) -> Why {
    why(
        problem,
        "repair what is named, then run `hard-eng tidy` again",
    )
}

fn named(path: &Path) -> String {
    one_line(&git::shown(path))
}

/// The Git folder of the linked worktree. A folder that lost or replaced its `.git` file is none.
pub(crate) fn git_folder(tree: &Path, common: &Path) -> Result<PathBuf, Why> {
    let admin = tidy_git::line(tree, &["rev-parse", "--absolute-git-dir"]).map_err(unread)?;
    let real = |path: PathBuf| path.canonicalize().ok();
    let is_listed = real(common.join("worktrees")).is_some_and(|listed| {
        real(admin.clone()).is_some_and(|admin| admin.parent() == Some(&listed))
    });
    let points_back = fs::read(admin.join("gitdir")).is_ok_and(|bytes| {
        let named = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
        let found = real(admin.join(tidy_git::path(named)));
        found.is_some() && found == real(tree.join(".git"))
    });
    if is_listed && points_back {
        Ok(admin)
    } else {
        Err(why(
            "its folder is not the worktree that Git lists here",
            "look at what is in it, then run `git worktree repair` or delete the folder by hand",
        ))
    }
}

/// The first folder that this account cannot empty. Git would remove what it can, and then
/// forget the worktree.
fn fixed_folder(folder: &Path) -> Option<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Some(folder.to_owned());
    };
    let mut has_entries = false;
    for entry in entries {
        let Ok(entry) = entry else {
            return Some(folder.to_owned());
        };
        has_entries = true;
        if entry.file_type().is_ok_and(|kind| kind.is_dir())
            && let Some(found) = fixed_folder(&entry.path())
        {
            return Some(found);
        }
    }
    (has_entries && !can_change(folder)).then(|| folder.to_owned())
}

fn can_change(folder: &Path) -> bool {
    access(folder, AccessFlags::W_OK | AccessFlags::X_OK).is_ok()
}

/// Refuses a worktree of which Git could remove only a part.
pub(crate) fn can_be_removed(tree: &Path) -> Result<(), Why> {
    let outer = tree.parent().filter(|outer| !can_change(outer));
    let Some(found) = outer.map(Path::to_owned).or_else(|| fixed_folder(tree)) else {
        return Ok(());
    };
    let inside = found.strip_prefix(tree).ok();
    let shown = inside.filter(|one| !one.as_os_str().is_empty());
    Err(why(
        format!(
            "this account cannot empty the folder {}",
            named(shown.unwrap_or(&found))
        ),
        "take the folder back with `chown` or `chmod`, or delete it with the account that made it",
    ))
}

/// Refuses a change that is not committed, a new file, a hidden change, a half done operation and an
/// ignored file that nothing gives again. `prefix` is the place of this checkout in the worktree.
fn checkout(places: &Places<'_>, prefix: &Path) -> Result<(), Why> {
    let tree = places.tree;
    let admin = tidy_git::line(tree, &["rev-parse", "--absolute-git-dir"]).map_err(unread)?;
    if let Some(work) = git::half_done_in(&admin) {
        return Err(why(
            format!("{work} is half done in it"),
            "finish or abort it",
        ));
    }
    let entries = tidy_git::status(tree).map_err(unread)?;
    let of = |kind: Kind| entries.iter().find(|entry| entry.kind == kind);
    if let Some(entry) = of(Kind::Changed) {
        return Err(why(
            format!(
                "it holds a change that is not committed: {}",
                named(&prefix.join(&entry.name))
            ),
            "commit or discard it",
        ));
    }
    if let Some(entry) = of(Kind::Untracked) {
        return Err(why(
            format!(
                "it holds an untracked file: {}",
                named(&prefix.join(&entry.name))
            ),
            "commit, move or delete it",
        ));
    }
    if let Some(name) = tidy_git::hidden(tree).map_err(unread)? {
        return Err(why(
            format!(
                "the index has {} hidden from `git status`, so a change in it is not seen",
                named(&prefix.join(name))
            ),
            "clear the mark with `git update-index --no-assume-unchanged` or `--no-skip-worktree`",
        ));
    }
    let lost = places.lost(&ignored(&entries)).map_err(unread)?;
    if lost.is_empty() {
        Ok(())
    } else {
        Err(why(
            format!(
                "it holds ignored files that only it has: {}",
                names(prefix, &lost)
            ),
            "copy what you need to the main checkout, and delete by hand what is not needed",
        ))
    }
}

fn ignored(entries: &[Entry]) -> Vec<PathBuf> {
    entries
        .iter()
        .filter(|entry| entry.kind == Kind::Ignored)
        .map(|entry| entry.name.clone())
        .collect()
}

/// The ignored files of the worktree that only it has.
pub(crate) fn lost_ignored(places: &Places<'_>) -> Result<Vec<PathBuf>, String> {
    places.lost(&ignored(&tidy_git::status(places.tree)?))
}

pub(crate) fn names(prefix: &Path, found: &[PathBuf]) -> String {
    let mut all: Vec<String> = found.iter().map(|one| named(&prefix.join(one))).collect();
    if found.len() >= NAMED {
        all.push("and maybe more".into());
    }
    all.join(", ")
}

/// The checkout and each submodule in it, the nested ones too.
pub(crate) fn contents(places: &Places<'_>, prefix: &Path) -> Result<(), Why> {
    checkout(places, prefix)?;
    for link in tidy_git::gitlinks(places.tree).map_err(unread)? {
        let folder = places.tree.join(&link);
        let name = prefix.join(&link);
        if folder.join(".git").symlink_metadata().is_err() {
            let is_empty = match fs::read_dir(&folder) {
                Ok(mut entries) => entries.next().is_none(),
                Err(error) => error.kind() == std::io::ErrorKind::NotFound,
            };
            if !is_empty {
                return Err(why(
                    format!(
                        "it holds files in {}, the folder of a submodule that is not set up",
                        named(&name)
                    ),
                    "move or delete them",
                ));
            }
            continue;
        }
        let main = places.main.map(|main| main.join(&link));
        let inner = Places {
            tree: &folder,
            main: main.as_deref(),
            linked: places.linked,
            steps: OnceCell::new(),
        };
        contents(&inner, &name)?;
    }
    Ok(())
}

/// The stashes of its branch. A stash on no branch counts when this worktree made its commit.
pub(crate) fn stash(tree: &Path, branch: Option<&str>, own: &[String]) -> Result<(), Why> {
    for (parent, words) in tidy_git::stashes(tree).map_err(unread)? {
        let of = words
            .strip_prefix("WIP on ")
            .or_else(|| words.strip_prefix("On "))
            .and_then(|rest| rest.split_once(':'))
            .map(|(branch, _)| branch)
            .filter(|branch| *branch != "(no branch)");
        let is_its = match of {
            Some(of) => Some(of) == branch,
            None => own.contains(&parent),
        };
        if is_its {
            return Err(why(
                format!("a stash was made on it: {}", one_line(&words)),
                "apply or drop that stash (`git stash list`)",
            ));
        }
    }
    Ok(())
}

/// The Git folders of the submodules of a worktree. Git deletes them with the worktree.
fn module_folders(folder: &Path, name: &Path, found: &mut Vec<(PathBuf, PathBuf)>) {
    let is_git_folder = folder.join("HEAD").is_file() && folder.join("objects").is_dir();
    if is_git_folder {
        found.push((name.to_owned(), folder.to_owned()));
        module_folders(&folder.join("modules"), name, found);
        return;
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            module_folders(&entry.path(), &name.join(entry.file_name()), found);
        }
    }
}

/// A submodule that has its Git folder inside the worktree and not beside its other ones.
fn own_folders(tree: &Path, at: &Path, found: &mut Vec<(PathBuf, PathBuf)>) -> Result<(), String> {
    for link in tidy_git::gitlinks(&tree.join(at))? {
        let name = at.join(link);
        let folder = tree.join(&name);
        let dot = folder.join(".git");
        if dot.is_dir() {
            found.push((name.clone(), dot.clone()));
            module_folders(&dot.join("modules"), &name, found);
        }
        if dot.symlink_metadata().is_ok() {
            own_folders(tree, &name, found)?;
        }
    }
    Ok(())
}

/// Refuses a commit of a submodule that its `origin` does not have. A stash is such a commit.
pub(crate) fn submodule_commits(anchor: &Path, tree: &Path, admin: &Path) -> Result<(), Why> {
    let mut folders = Vec::new();
    module_folders(&admin.join("modules"), Path::new(""), &mut folders);
    own_folders(tree, Path::new(""), &mut folders).map_err(unread)?;
    for (name, folder) in folders {
        if let Some(commit) = tidy_git::only_here(anchor, &folder).map_err(unread)? {
            return Err(why(
                format!(
                    "the submodule {} holds a commit or a stash that its origin does not have ({commit})",
                    named(&name)
                ),
                format!(
                    "push it, or look at it with `git --git-dir={} log {commit}`",
                    shell_word(&folder)
                ),
            ));
        }
    }
    Ok(())
}

/// Git removes no worktree with a submodule. Each one was found clean, so its folder is emptied
/// and the Git folders go, which Git then allows without force.
pub(crate) fn empty_submodules(tree: &Path, admin: &Path) -> Result<bool, String> {
    let said = |path: &Path, error: std::io::Error| {
        format!("{} cannot be removed: {error}", git::shown(path))
    };
    let top = tree.canonicalize().map_err(|error| said(tree, error))?;
    let mut has_emptied = false;
    for link in tidy_git::gitlinks(tree)? {
        let folder = tree.join(link);
        let is_inside = folder
            .canonicalize()
            .is_ok_and(|found| found != top && found.starts_with(&top));
        if folder.join(".git").symlink_metadata().is_ok() && is_inside {
            fs::remove_dir_all(&folder)
                .and_then(|()| fs::create_dir(&folder))
                .map_err(|error| said(&folder, error))?;
            has_emptied = true;
        }
    }
    let modules = admin.join("modules");
    if modules.symlink_metadata().is_ok() {
        fs::remove_dir_all(&modules).map_err(|error| said(&modules, error))?;
        has_emptied = true;
    }
    Ok(has_emptied)
}
