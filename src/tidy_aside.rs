//! The worktrees that were set aside in the Git folder: each lies there for 7 days with its commits.
//! A marker for each one says how it looked then. It is written one time, and what looks different stays for good.
use crate::git::{self, shell_word};
use crate::tidy_doubt::{INSTALLED, is_kept_data};
use crate::tidy_git;
use crate::tidy_merged::{DAY, HOUR, now};
use crate::tidy_mount::refuse_mount;
use crate::tools::sha256_hex;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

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

fn is_there(common: &Path, name: &str) -> bool {
    folder(common, name).symlink_metadata().is_ok()
}

/// Whether the folder stays for good. Its marker and commits go when a person has deleted it.
fn is_kept(common: &Path, name: &str) -> bool {
    is_there(common, &format!("{WRITTEN}{name}"))
}

fn old(folder: &Path, now: u64) -> impl Iterator<Item = String> + use<> {
    let is_old = move |name: &String| second_of(name).is_some_and(|at| at + STAYS <= now);
    names(folder).filter(is_old)
}

/// Whether a run has something left to do here. What could not go is not asked for again in the same hour.
pub(crate) fn is_due(common: &Path, now: u64) -> bool {
    let rested = || {
        let asked = fs::metadata(folder(common, ASKED)).and_then(|one| one.modified());
        asked.map_or(true, |at| {
            at.elapsed().is_ok_and(|age| age.as_secs() >= HOUR)
        })
    };
    is_open(common, now) && rested()
}

/// An old folder, a marker whose folder is gone, or a trash that a stopped run did not empty.
fn is_open(common: &Path, now: u64) -> bool {
    old(&common.join(ASIDE), now).next().is_some()
        || old(&common.join(ASIDE).join(MARKERS), now).any(|name| !is_kept(common, &name))
        || folder(common, TRASH).symlink_metadata().is_ok()
}

/// The text of the marker of a worktree that is at `at` now.
pub(crate) fn mark(admin: &Path, at: &Path) -> Result<String, String> {
    let seen =
        look(at).ok_or("not each file in it can be read, or a part of it is on another disk")?;
    Ok(format!("{} {seen}", tie(admin)))
}

/// What one worktree has and a later one of the same name has not: the time when Git made its folder.
fn tie(admin: &Path) -> String {
    let made = fs::metadata(admin.join("commondir"));
    made.map_or_else(
        |_| String::new(),
        |one| format!("{}.{}", one.mtime(), one.mtime_nsec()),
    )
}

/// How a folder or file looks: each name in it with its number, size, rights and the time of the last write. Each
/// write and each move into it changes that, whatever the clock says. The other time of a file changes also when a
/// second name of it goes, so it does not count. No answer when something cannot be read or is on another disk.
fn look(at: &Path) -> Option<String> {
    let top = at.symlink_metadata().ok()?;
    let mut seen = format!("{} {}.{}", top.ino(), top.mtime(), top.mtime_nsec()).into_bytes();
    if top.is_dir() {
        look_in(at, top.dev(), &mut seen)?;
    }
    Some(sha256_hex(&seen))
}

fn look_in(folder: &Path, disk: u64, seen: &mut Vec<u8>) -> Option<()> {
    let entries: Result<Vec<_>, _> = fs::read_dir(folder).ok()?.collect();
    let mut entries = entries.ok()?;
    entries.sort_unstable_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let one = entry.metadata().ok()?;
        seen.extend_from_slice(entry.file_name().as_encoded_bytes());
        let (number, size, mode) = (one.ino(), one.size(), one.mode());
        let (wrote, wrote_nsec) = (one.mtime(), one.mtime_nsec());
        let line = format!("\0{number} {size} {mode} {wrote}.{wrote_nsec}\n");
        seen.extend_from_slice(line.as_bytes());
        if one.is_dir() {
            // Not each system tells what is mounted.
            if one.dev() != disk {
                return None;
            }
            look_in(&entry.path(), disk, seen)?;
        }
    }
    // The end of a folder, so that a file cannot stand for one in the next folder.
    seen.push(0);
    Some(())
}

/// A new empty folder for what is set aside. A rename puts the worktree in its place.
pub(crate) fn place(common: &Path, of: &Path, marked: &str, at: u64) -> Result<String, String> {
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
    let made = made.and_then(|name| {
        fs::create_dir_all(all.join(MARKERS))?;
        fs::write(marker(common, &name), marked).map(|()| name)
    });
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

/// What a tool makes again in a worktree, each with its look.
pub(crate) struct Made(Vec<(PathBuf, String)>);

pub(crate) fn made(tree: &Path) -> Made {
    // Packages can be committed, and without them Git sees deleted files.
    let Ok(tracked) = tidy_git::tracked(tree) else {
        return Made(Vec::new());
    };
    let look_at = |one: PathBuf| {
        let inside = one.strip_prefix(tree).ok()?;
        let is_tracked = tracked.iter().any(|file| file.starts_with(inside));
        (!is_tracked && !holds_data(&one)).then_some((inside.to_owned(), look(&one)?))
    };
    Made(made_in(tree).into_iter().filter_map(look_at).collect())
}

/// Whether a database or settings with secrets lie in it. A person or an app can have put them there, so the folder
/// stays for the days of the worktree. What is not read counts too.
fn holds_data(folder: &Path) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return true;
    };
    entries.into_iter().any(|entry| {
        let Ok((path, kind)) = entry.and_then(|one| Ok((one.path(), one.file_type()?))) else {
            return true;
        };
        if kind.is_dir() {
            holds_data(&path)
        } else {
            is_kept_data(&path)
        }
    })
}

/// What was moved to the trash: where it was, and where it is.
pub(crate) struct Thrown(Vec<(PathBuf, PathBuf)>);

impl Thrown {
    pub(crate) fn put_back(self, common: &Path) {
        for (from, to) in self.0.into_iter().rev() {
            back(common, &to, &from);
        }
    }
}

/// Out of the trash to its place, or to a folder that stays when something new is at its place.
fn back(common: &Path, thrown: &Path, place: &Path) {
    if fs::rename(thrown, place).is_ok() {
        return;
    }
    let mut free = (0..).map(|more: u32| folder(common, &format!("{WRITTEN}{}-{more}", now())));
    if let Some(kept) = free.find(|one| one.symlink_metadata().is_err()) {
        fs::rename(thrown, kept).ok();
    }
}

/// Throws away what was made in the worktree that is at `at` now. What changed after the look stays in it.
pub(crate) fn throw_made(common: &Path, at: &Path, made: &Made) -> Thrown {
    let thrown = made.0.iter().filter_map(|(inside, seen)| {
        let from = at.join(inside);
        let to = throw_away(common, &from, seen)?;
        Some((from, to))
    });
    Thrown(thrown.collect())
}

/// Moves it to the trash when it still looks like that, also after the move. Gives its place there.
fn throw_away(common: &Path, what: &Path, seen: &str) -> Option<PathBuf> {
    let looks_so = |at: &Path| look(at).is_some_and(|now| now == seen);
    if !looks_so(what) {
        return None;
    }
    let trash = folder(common, TRASH);
    fs::create_dir_all(&trash).ok()?;
    let mut free = (0..).map(|number: u32| trash.join(number.to_string()));
    let to = free.find(|to| to.symlink_metadata().is_err())?;
    fs::rename(what, &to).ok()?;
    if looks_so(&to) {
        return Some(to);
    }
    back(common, &to, what);
    None
}

/// A disk that is mounted in it would be emptied too, so then it waits.
fn empty_trash(common: &Path, mounts: &Path) {
    let trash = folder(common, TRASH);
    if refuse_mount(mounts, &trash).is_ok() {
        fs::remove_dir_all(trash).ok();
    }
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
            let is_tied = tied.is_ok_and(|tied| {
                let own = tied.split(' ').next().unwrap_or_default();
                !own.is_empty() && own == tie(&admin)
            });
            is_tied && is_admin_of(&admin, tree)
        })
    };
    let mut all = names(&common.join(ASIDE)).filter(|name| second_of(name).is_some());
    if !all.any(|name| is_its(&name)) {
        return Ok(false);
    }
    tidy_git::remove(anchor, tree)?;
    Ok(true)
}

/// Whether Git's folder of a worktree names this place. The path in it can be relative to that folder.
pub(crate) fn is_admin_of(admin: &Path, tree: &Path) -> bool {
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
            }
        } else if name != ".git" && path.join(".git").symlink_metadata().is_err() {
            // What a submodule tracks is not known here, so it keeps all until its days are over.
            made.extend(made_in(&path));
        }
    }
    made
}

fn folders(folder: &Path) -> impl Iterator<Item = (String, PathBuf)> + use<> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let folders = entries.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()));
    folders.map(|entry| (git::shown(Path::new(&entry.file_name())), entry.path()))
}

/// Deletes what lay here for its days. What somebody uses waits, and what changed or was moved there stays.
pub(crate) fn delete_old(anchor: &Path, common: &Path, mounts: &Path) {
    for name in old(&common.join(ASIDE), now()) {
        let place = folder(common, &name);
        if refuse_mount(mounts, &place).is_err()
            || crate::tidy_live::refuse_in_use(anchor, &place, None).is_err()
        {
            continue;
        }
        let marked = fs::read_to_string(marker(common, &name)).unwrap_or_default();
        let seen = marked.split_once(' ').map_or("", |(_, seen)| seen);
        // Without its worktree a branch has an empty folder, which holds its names.
        if fs::remove_dir(&place).is_ok() || throw_away(common, &place, seen).is_some() {
            drop_names(anchor, common, &name);
        } else {
            keep_written(common, &name);
        }
    }
    drop_orphans(anchor, common);
    // It goes last: as long as it is there, a stopped run is taken up again.
    empty_trash(common, mounts);
    if is_open(common, now()) {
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
    let is_orphan = |name: &&String| {
        let is_old = second_of(name).is_some_and(|at| at + STAYS <= now());
        is_old && !is_there(common, name) && !is_kept(common, name)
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
            "hard-eng merge: {}{more} does not look as it did when it was set aside, so it stays. Next step: take out what you need, then delete the folder.",
            shown.join(", ")
        )
    })
}
