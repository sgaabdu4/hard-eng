//! The worktrees that were set aside in the Git folder: each lies there for 7 days with its commits.
//! A marker for each one says since when nothing in it may have changed.
use crate::git::{self, shell_word};
use crate::tidy_doubt::INSTALLED;
use crate::tidy_git;
use crate::tidy_merged::{DAY, HOUR, now};
use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const ASIDE: &str = "hard-eng-removed";
/// The markers, by the name of the folder. The name has no dash, so it is no folder of a worktree.
const MARKERS: &str = "markers";
/// Its time says when a run last left a folder that was due.
const ASKED: &str = "asked";
/// What goes is moved here in one step, and only then deleted. So a run that is stopped leaves nothing half deleted.
const TRASH: &str = "trash";
/// Before the name of a folder in which something changed after it was set aside.
const WRITTEN: &str = "kept-";
pub(crate) const REFS: &str = "refs/hard-eng/removed";
const STAYS: u64 = 7 * DAY;
/// A file system can give all changes of some milliseconds the same time.
const TICK: Duration = Duration::from_millis(20);
const NAMED: usize = 3;

pub(crate) fn folder(common: &Path, name: &str) -> PathBuf {
    common.join(ASIDE).join(name)
}

fn marker(common: &Path, name: &str) -> PathBuf {
    common.join(ASIDE).join(MARKERS).join(name)
}

/// The second in the name of a folder.
fn second_of(name: &str) -> Option<u64> {
    name.split_once('-')?.0.parse().ok()
}

fn names(folder: &Path) -> impl Iterator<Item = String> + use<> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter_map(|entry| entry.file_name().into_string().ok())
}

fn old(common: &Path, now: u64) -> impl Iterator<Item = String> + use<> {
    let is_old = move |name: &String| second_of(name).is_some_and(|at| at + STAYS <= now);
    names(&common.join(ASIDE)).filter(is_old)
}

/// Whether a run has to look at an old folder. One that could not go is not asked for again in the same hour.
pub(crate) fn is_due(common: &Path, now: u64) -> bool {
    let rested = || {
        let asked = fs::metadata(folder(common, ASKED)).and_then(|one| one.modified());
        asked.map_or(true, |at| {
            at.elapsed().is_ok_and(|age| age.as_secs() >= HOUR)
        })
    };
    old(common, now).next().is_some() && rested()
}

/// From now on each change in the folder counts. The marker holds the `tie` to the worktree.
fn mark(common: &Path, name: &str, tie: &str) -> std::io::Result<()> {
    std::thread::sleep(TICK);
    fs::create_dir_all(common.join(ASIDE).join(MARKERS))?;
    fs::write(marker(common, name), tie)
}

/// What one worktree has and a later one of the same name has not: the time when Git made its folder.
pub(crate) fn tie(admin: &Path) -> String {
    let made = fs::metadata(admin.join("commondir"));
    made.map_or_else(
        |_| String::new(),
        |one| format!("{}.{}", one.mtime(), one.mtime_nsec()),
    )
}

/// A new empty folder for what is set aside. A rename puts the worktree in its place.
pub(crate) fn place(common: &Path, of: &Path, tie: &str, at: u64) -> Result<String, String> {
    let last = git::shown(Path::new(of.file_name().unwrap_or_default()));
    let is_plain = |one: char| one.is_ascii_alphanumeric() || one == '_';
    let last: String = last
        .chars()
        .map(|one| if is_plain(one) { one } else { '_' })
        .take(60)
        .collect();
    let all = common.join(ASIDE);
    let made = fs::create_dir_all(&all).and_then(|()| {
        let mut name = format!("{at}-{last}");
        for more in 1..100 {
            match fs::create_dir(all.join(&name)) {
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    name = format!("{at}-{last}_{more}");
                }
                made => return made.map(|()| name),
            }
        }
        Err(std::io::ErrorKind::AlreadyExists.into())
    });
    let made = made.and_then(|name| mark(common, &name, tie).map(|()| name));
    made.map_err(|error| format!("{} cannot be written: {error}", git::shown(&all)))
}

/// Commits that only the log of the worktree or its branch holds get a name for as long as the folder stays.
pub(crate) fn keep_commits(anchor: &Path, name: &str, commits: &[String]) -> Result<(), String> {
    let mut commits: Vec<&str> = commits.iter().map(String::as_str).collect();
    commits.sort_unstable();
    commits.dedup();
    // A commit that Git already dropped cannot be kept.
    let there = git::commits_named(anchor, &commits).map_err(|error| error.0)?;
    let there: Vec<(String, String)> = there
        .into_iter()
        .flatten()
        .map(|commit| (format!("{REFS}/{name}/{commit}"), commit))
        .collect();
    git::name_commits(anchor, &there).map_err(|error| error.0)
}

/// Takes back the names that `keep_commits` gave, and the marker. Gives whether no name is left.
pub(crate) fn drop_names(anchor: &Path, common: &Path, name: &str) -> bool {
    let of = format!("{REFS}/{name}/");
    let Ok(refs) = tidy_git::read(anchor, &["for-each-ref", "--format=%(refname)", &of]) else {
        return false;
    };
    let is_gone = |one: &str| tidy_git::read(anchor, &["update-ref", "-d", one]).is_ok();
    let is_done = git::escaped(&refs).lines().all(is_gone);
    if is_done {
        fs::remove_file(marker(common, name)).ok();
    }
    is_done
}

/// After the worktree lies in its folder: what a tool makes again goes, unless somebody wrote since the last look.
pub(crate) fn close(common: &Path, name: &str) {
    let (place, own) = (folder(common, name), marker(common, name));
    let Ok(since) = fs::metadata(&own) else {
        return;
    };
    if is_written(&place, &since) {
        return keep_written(common, name);
    }
    let made = made_in(&place);
    if made.is_empty() {
        return;
    }
    let tie = fs::read_to_string(&own).unwrap_or_default();
    for one in made {
        throw_away(common, &one);
    }
    mark(common, name, &tie).ok();
    empty_trash(common);
}

/// Moves it to the trash. Gives whether it is there.
fn throw_away(common: &Path, what: &Path) -> bool {
    let trash = common.join(ASIDE).join(TRASH);
    fs::create_dir_all(&trash).ok();
    let mut free = (0..).map(|number: u32| trash.join(number.to_string()));
    let free = free.find(|to| to.symlink_metadata().is_err());
    free.is_some_and(|to| fs::rename(what, to).is_ok())
}

fn empty_trash(common: &Path) {
    fs::remove_dir_all(common.join(ASIDE).join(TRASH)).ok();
}

/// Ends the removal of a worktree that a stopped run had already put into the Git folder. Its files were looked at.
pub(crate) fn finish(anchor: &Path, common: &Path, tree: &Path) -> Result<bool, String> {
    if tree.symlink_metadata().is_ok() {
        return Ok(false);
    }
    let is_its = |name: &String| {
        let link = fs::read_to_string(folder(common, name).join(".git")).ok();
        let id = link
            .as_ref()
            .and_then(|link| Path::new(link.trim_end()).file_name());
        id.is_some_and(|id| {
            let admin = common.join("worktrees").join(id);
            let tied = fs::read_to_string(marker(common, name));
            let is_tied = tied.is_ok_and(|tied| !tied.is_empty() && tied == tie(&admin));
            is_tied && is_admin_of(&admin, tree)
        })
    };
    let mut all = names(&common.join(ASIDE)).filter(|name| second_of(name).is_some());
    let Some(name) = all.find(is_its) else {
        return Ok(false);
    };
    tidy_git::remove(anchor, tree)?;
    close(common, &name);
    Ok(true)
}

/// Whether Git's folder of a worktree names this place. The path in it can be relative to that folder.
fn is_admin_of(admin: &Path, tree: &Path) -> bool {
    let text = fs::read_to_string(admin.join("gitdir")).unwrap_or_default();
    let Some(named) = Path::new(text.trim_end()).parent() else {
        return false;
    };
    let outer = |path: &Path| path.parent().and_then(|outer| outer.canonicalize().ok());
    let found = outer(&admin.join(named));
    named.file_name() == tree.file_name() && found.is_some() && found == outer(tree)
}

/// What a tool installs or compiles again. It fills a disk in days, so it does not wait with the rest.
fn made_in(folder: &Path) -> Vec<PathBuf> {
    let is_cargo = folder.join("CACHEDIR.TAG").is_file();
    let mut made = Vec::new();
    for (name, path) in folders(folder) {
        if INSTALLED.contains(&name.as_str()) {
            made.push(path);
        } else if is_cargo {
            // A build for another machine lies one folder deeper.
            let deeper = folders(&path).map(|(_, path)| path);
            let deeper = deeper.filter(|one| one.join(".fingerprint").is_dir());
            for profile in deeper.chain([path.clone()]) {
                let parts = ["deps", "build", "incremental", ".fingerprint"];
                let parts = parts.iter().map(|part| profile.join(part));
                made.extend(parts.filter(|part| part.is_dir()));
                made.extend(linked_files(&profile));
            }
        } else if name != ".git" {
            made.extend(made_in(&path));
        }
    }
    made
}

/// Cargo gives a program in `deps` a second name beside it. When the first one goes, the time of the second changes.
fn linked_files(profile: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let entries = fs::read_dir(profile).into_iter().flatten().flatten();
    let is_linked = |one: &Metadata| one.is_file() && one.nlink() > 1;
    let linked = entries.filter(move |entry| entry.metadata().is_ok_and(|one| is_linked(&one)));
    linked.map(|entry| entry.path())
}

fn folders(folder: &Path) -> impl Iterator<Item = (String, PathBuf)> + use<> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let folders = entries.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()));
    folders.map(|entry| (git::shown(Path::new(&entry.file_name())), entry.path()))
}

/// Deletes what lay here for its days. What somebody uses waits, and what changed or was moved there stays.
pub(crate) fn delete_old(anchor: &Path, common: &Path) {
    empty_trash(common);
    for name in old(common, now()) {
        let place = folder(common, &name);
        if crate::tidy_live::refuse_in_use(anchor, &place, None).is_err() {
            continue;
        }
        // Without its worktree a branch has an empty folder, which holds its names.
        let is_gone = fs::remove_dir(&place).is_ok()
            || match fs::metadata(marker(common, &name)) {
                Ok(since) if !is_written(&place, &since) => {
                    let age = since.modified().ok().and_then(|at| at.elapsed().ok());
                    age.is_some_and(|age| age.as_secs() >= STAYS) && throw_away(common, &place)
                }
                Err(error) if error.kind() != ErrorKind::NotFound => false,
                _ => {
                    keep_written(common, &name);
                    false
                }
            };
        if is_gone {
            drop_names(anchor, common, &name);
        }
    }
    empty_trash(common);
    drop_orphans(anchor, common);
    if old(common, now()).next().is_some() {
        fs::write(folder(common, ASKED), "").ok();
    }
}

/// The commits of a folder that a person deleted go after the same days.
fn drop_orphans(anchor: &Path, common: &Path) {
    let list = [
        "for-each-ref",
        "--format=%(refname:lstrip=3)",
        &format!("{REFS}/"),
    ];
    let refs = tidy_git::read(anchor, &list).unwrap_or_default();
    let refs = git::escaped(&refs);
    let named = refs
        .lines()
        .filter_map(|line| Some(line.split_once('/')?.0.to_owned()));
    let mut all: Vec<String> = named
        .chain(names(&common.join(ASIDE).join(MARKERS)))
        .collect();
    all.sort_unstable();
    all.dedup();
    let is_there = |name: &str| folder(common, name).symlink_metadata().is_ok();
    let is_orphan = |name: &&String| {
        second_of(name).is_some_and(|at| at + STAYS <= now())
            && !is_there(name)
            && !is_there(&format!("{WRITTEN}{name}"))
    };
    for name in all.iter().filter(is_orphan) {
        drop_names(anchor, common, name);
    }
}

/// Under its new name no later run looks at the folder, and `written` names it.
fn keep_written(common: &Path, name: &str) {
    let kept = folder(common, &format!("{WRITTEN}{name}"));
    fs::rename(folder(common, name), kept).ok();
}

/// Whether something in the folder changed at or after the time of its marker. What is not read counts as changed.
fn is_written(folder: &Path, since: &Metadata) -> bool {
    let since = (since.ctime(), since.ctime_nsec());
    // To move the folder itself changes the other time of it.
    let top = fs::metadata(folder).map(|one| (one.mtime(), one.mtime_nsec()));
    top.map_or(true, |at| at >= since) || has_later(folder, since)
}

fn has_later(folder: &Path, since: (i64, i64)) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return true;
    };
    entries.into_iter().any(|entry| {
        let Ok((path, found)) = entry.and_then(|one| Ok((one.path(), one.metadata()?))) else {
            return true;
        };
        (found.ctime(), found.ctime_nsec()) >= since || found.is_dir() && has_later(&path, since)
    })
}

/// One line on the folders in which something changed.
pub(crate) fn written(common: &Path) -> Option<String> {
    let mut all: Vec<String> = names(&common.join(ASIDE))
        .filter(|name| name.starts_with(WRITTEN))
        .collect();
    all.sort_unstable();
    let shown: Vec<String> = all
        .iter()
        .take(NAMED)
        .map(|name| shell_word(&folder(common, name)))
        .collect();
    let more = match all.len() - shown.len() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    (!shown.is_empty()).then(|| {
        format!(
            "hard-eng merge: something in {}{more} changed after it was set aside, so it stays. Next step: take out what you need, then delete the folder.",
            shown.join(", ")
        )
    })
}
