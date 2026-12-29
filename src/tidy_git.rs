//! What `tidy` asks Git, with the settings of the person.
use crate::booking;
use crate::git;
use crate::plain::one_line;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

fn output<A: AsRef<OsStr>>(folder: &Path, args: &[A]) -> Result<Output, String> {
    let mut command = git::plain_command(folder).map_err(|error| error.0)?;
    booking::output(command.args(args), Stdio::null()).map_err(|error| {
        let stopped = booking::stopped_by_limit(&error);
        stopped.unwrap_or_else(|| format!("git cannot start: {error}"))
    })
}

fn failed<A: AsRef<OsStr>>(args: &[A], told: &Output) -> String {
    let mut words = args.iter().map(|word| word.as_ref());
    let verb = words
        .find(|word| {
            !matches!(word.as_bytes().first(), Some(b'-')) && !word.as_bytes().contains(&b'=')
        })
        .map(|word| git::shown(Path::new(word)))
        .unwrap_or_default();
    let reason = git::escaped(&told.stderr);
    let reason: Vec<&str> = reason
        .lines()
        .filter(|line| !line.starts_with("hint:"))
        .collect();
    format!("git {verb} failed: {}", one_line(reason.join(" ").trim()))
}

pub(crate) fn read<A: AsRef<OsStr>>(folder: &Path, args: &[A]) -> Result<Vec<u8>, String> {
    let told = output(folder, args)?;
    if told.status.success() {
        Ok(told.stdout)
    } else {
        Err(failed(args, &told))
    }
}

/// The one line that Git prints.
pub(crate) fn line(folder: &Path, args: &[&str]) -> Result<PathBuf, String> {
    let mut told = read(folder, args)?;
    if told.ends_with(b"\n") {
        told.pop();
    }
    Ok(path(&told))
}

pub(crate) fn path(bytes: &[u8]) -> PathBuf {
    PathBuf::from(OsStr::from_bytes(bytes))
}

fn records(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split(|byte| *byte == 0).filter(|one| !one.is_empty())
}

fn text(bytes: &[u8]) -> Result<String, String> {
    std::str::from_utf8(bytes).map(str::to_owned).map_err(|_| {
        format!(
            "Git printed bytes that are not UTF-8: {}",
            bytes.escape_ascii()
        )
    })
}

/// One entry of `git worktree list`.
#[derive(Debug, Default, Clone)]
pub(crate) struct Tree {
    pub(crate) path: PathBuf,
    pub(crate) head: String,
    /// The short name, and none for a detached HEAD.
    pub(crate) branch: Option<String>,
    pub(crate) locked: Option<String>,
    pub(crate) is_bare: bool,
}

/// The main checkout or the bare repository comes first.
pub(crate) fn trees(folder: &Path) -> Result<Vec<Tree>, String> {
    let told = read(folder, &["worktree", "list", "--porcelain", "-z"])?;
    let mut trees: Vec<Tree> = Vec::new();
    for line in records(&told) {
        if let Some(found) = line.strip_prefix(b"worktree ") {
            trees.push(Tree {
                path: path(found),
                ..Tree::default()
            });
            continue;
        }
        let tree = trees
            .last_mut()
            .ok_or("git worktree list printed no worktree line first")?;
        let (key, value) = match line.iter().position(|byte| *byte == b' ') {
            Some(at) => (line.get(..at), line.get(at + 1..)),
            None => (Some(line), None),
        };
        let value = value.unwrap_or_default();
        match key.unwrap_or_default() {
            b"HEAD" => tree.head = text(value)?,
            b"branch" => {
                tree.branch = text(value)?.strip_prefix("refs/heads/").map(str::to_owned);
            }
            b"locked" => tree.locked = Some(one_line(&text(value).unwrap_or_default())),
            b"bare" => tree.is_bare = true,
            b"detached" | b"prunable" => {}
            _ => {
                return Err(format!(
                    "git worktree list printed a line that is not known: {}",
                    line.escape_ascii()
                ));
            }
        }
    }
    Ok(trees)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Changed,
    Untracked,
    Ignored,
}

pub(crate) struct Entry {
    pub(crate) kind: Kind,
    /// From the top of the work tree. A folder ends with `/`.
    pub(crate) name: PathBuf,
}

/// Each file that is not as HEAD has it, the ignored ones too.
pub(crate) fn status(folder: &Path) -> Result<Vec<Entry>, String> {
    let told = read(
        folder,
        &[
            "-c",
            "core.untrackedCache=false",
            "status",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignored=matching",
            "--ignore-submodules=none",
        ],
    )?;
    records(&told)
        .map(|record| match record {
            [first, second, b' ', name @ ..] => Ok(Entry {
                kind: match (first, second) {
                    (b'!', b'!') => Kind::Ignored,
                    (b'?', b'?') => Kind::Untracked,
                    _ => Kind::Changed,
                },
                name: path(name),
            }),
            _ => Err(format!(
                "git status printed a record that cannot be read: {}",
                record.escape_ascii()
            )),
        })
        .collect()
}

/// A file that the index hides from `git status`.
pub(crate) fn hidden(folder: &Path) -> Result<Option<PathBuf>, String> {
    let told = read(folder, &["ls-files", "-v", "-z"])?;
    for (tag, name) in git::tagged(&told).map_err(|error| error.to_string())? {
        let name = path(name);
        let is_there = || folder.join(&name).symlink_metadata().is_ok();
        if tag.is_ascii_lowercase() || tag == b'S' && is_there() {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

pub(crate) fn tracked(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let told = read(folder, &["ls-files", "-z"])?;
    Ok(records(&told).map(path).collect())
}

/// The object of each file in the commit of the worktree. None when Git does not tell, so nothing counts as held.
pub(crate) fn blobs(folder: &Path) -> HashSet<Vec<u8>> {
    let told = read(folder, &["ls-tree", "-r", "-z", "--full-tree", "HEAD"]).unwrap_or_default();
    // A record is `100644 blob <object>`, a tab and the path. A link begins with 120000.
    records(&told)
        .filter(|record| record.starts_with(b"100"))
        .filter_map(|record| record.split(|byte| b" \t".contains(byte)).nth(2))
        .map(<[u8]>::to_owned)
        .collect()
}

/// The object that the bytes of the file would have.
pub(crate) fn blob_of(folder: &Path, file: &Path) -> Option<Vec<u8>> {
    let args = ["hash-object", "--no-filters", "--"].map(OsStr::new);
    let told = read(folder, &[&args, [file.as_os_str()].as_slice()].concat()).ok()?;
    told.strip_suffix(b"\n").map(<[u8]>::to_owned)
}

/// The folders of the submodules that the index names.
pub(crate) fn gitlinks(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let told = read(folder, &["ls-files", "--stage", "-z"])?;
    let mut found = Vec::new();
    for record in records(&told) {
        if record.starts_with(b"160000 ") {
            let at = record
                .iter()
                .position(|byte| *byte == b'\t')
                .ok_or("git ls-files printed an entry with no path")?;
            found.push(path(record.get(at + 1..).unwrap_or_default()));
        }
    }
    found.dedup();
    Ok(found)
}

/// The commits of HEAD that this worktree made itself, as its own log of HEAD says.
pub(crate) fn made_here(folder: &Path) -> Result<Vec<String>, String> {
    let told = read(
        folder,
        &[
            "log",
            "--walk-reflogs",
            "--no-show-signature",
            "--format=%H %gs",
            "HEAD",
            "--",
        ],
    )?;
    let makes = |subject: &str| {
        ["commit", "cherry-pick:", "revert:"]
            .iter()
            .any(|start| subject.starts_with(start))
            || ["(pick)", "(reword)", "(squash)", "(fixup)", "Merge made by"]
                .iter()
                .any(|part| subject.contains(part))
    };
    Ok(text(&told)?
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(_, subject)| makes(subject))
        .map(|(commit, _)| commit.to_owned())
        .collect())
}

/// Each stash as its first parent and its words.
pub(crate) fn stashes(folder: &Path) -> Result<Vec<(String, String)>, String> {
    let asked = ["rev-parse", "--verify", "--quiet", "refs/stash"];
    let found = output(folder, &asked)?;
    if found.status.code() == Some(1) {
        return Ok(Vec::new());
    }
    if !found.status.success() {
        return Err(failed(&asked, &found));
    }
    let told = read(
        folder,
        &[
            "log",
            "--walk-reflogs",
            "--no-show-signature",
            "--format=%P%x09%gs",
            "refs/stash",
            "--",
        ],
    )?;
    let told = git::escaped(&told);
    Ok(told
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(parents, words)| {
            let first = parents.split(' ').next().unwrap_or_default();
            (first.to_owned(), words.to_owned())
        })
        .collect())
}

/// A commit that only this Git folder holds: no remote-tracking branch of its `origin` reaches it.
pub(crate) fn only_here(anchor: &Path, git_dir: &Path) -> Result<Option<String>, String> {
    let flag = |name: &str| {
        let mut word = OsString::from(name);
        word.push(git_dir);
        word
    };
    let mut args = vec![flag("--git-dir="), flag("--work-tree=")];
    let words = [
        "rev-list",
        "--max-count=1",
        "--branches",
        "--reflog",
        "HEAD",
        "--not",
        "--remotes=origin",
        "--",
    ];
    args.extend(words.iter().map(OsString::from));
    let told = text(&read(anchor, &args)?)?;
    Ok(told.lines().next().map(str::to_owned))
}

/// Git checks the worktree for changed and new files once more, because nothing forces it.
pub(crate) fn remove(anchor: &Path, tree: &Path) -> Result<(), String> {
    let words = [
        "-c",
        "status.showUntrackedFiles=all",
        "-c",
        "core.untrackedCache=false",
        "worktree",
        "remove",
        "--",
    ];
    let mut args: Vec<OsString> = words.iter().map(OsString::from).collect();
    args.push(tree.into());
    read(anchor, &args).map(drop)
}

/// Whether a rebase or a bisect of some checkout will come back to the branch.
pub(crate) fn has_work_on(common: &Path, branch: &str) -> bool {
    let name = format!("refs/heads/{branch}");
    let linked = fs::read_dir(common.join("worktrees")).into_iter().flatten();
    linked
        .flatten()
        .map(|one| one.path())
        .chain([common.to_owned()])
        .any(|admin| {
            let says = |file: &str, wanted: &str| {
                fs::read_to_string(admin.join(file)).is_ok_and(|text| text.trim_end() == wanted)
            };
            // A rebase with `--update-refs` moves these branches at its end.
            let moves = fs::read_to_string(admin.join("rebase-merge/update-refs"))
                .is_ok_and(|text| text.lines().any(|line| line == name));
            moves
                || says("rebase-merge/head-name", &name)
                || says("rebase-apply/head-name", &name)
                || says("BISECT_START", branch)
        })
}

/// Deletes the branch while it names `head`. Git refuses one that a checkout uses.
pub(crate) fn delete_branch(anchor: &Path, branch: &str, head: &str) -> Result<(), String> {
    let name = format!("refs/heads/{branch}");
    let place = ["for-each-ref", "--format=%(worktreepath)", &name];
    if !text(&read(anchor, &place)?)?.trim().is_empty() {
        return Err("a worktree stands on it now".into());
    }
    // Git compares and deletes in one step.
    read(anchor, &["update-ref", "--no-deref", "-d", &name, head])?;
    let settings = format!("branch.{branch}");
    read(
        anchor,
        &["config", "--local", "--remove-section", &settings],
    )
    .ok();
    Ok(())
}
