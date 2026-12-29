//! What `hard-eng merge` leaves on this machine goes by itself: a note in the Git folder, and a run of its own that
//! asks what `tidy` asks and more, and sets a worktree aside before it is deleted.
use crate::forms::is_object_id;
use crate::git::{self, shell_word};
use crate::hook;
use crate::learn_store::lock;
use crate::merged_branch::Stands;
use crate::plain::one_line;
use crate::store::Store;
use crate::tidy::{self, Finished, Held, Repository, has_rested};
use crate::tidy_docker::Docker;
use crate::tidy_doubt::INSTALLED;
use crate::tidy_git::{self, Tree};
use crate::tidy_work;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

pub(crate) const RUN: &str = "tidy-merged";
pub(crate) const LATER: &str = "It goes by itself with a later session or merge, when nothing in it would be lost and nothing used it for an hour, then lies 7 days in `hard-eng-removed` of the Git folder, without its installed packages, and then it is deleted for good. `hard-eng tidy` there removes it now.";
pub(crate) const BY_HAND: &str = "After `git fetch origin`, `hard-eng tidy` there removes this worktree when nothing in it would be lost.";
const NOTES: &str = "hard-eng-merged.json";
const ASIDE: &str = "hard-eng-removed";
/// Before the name of a folder that somebody wrote to after it was set aside.
const WRITTEN: &str = "kept-";
const REFS: &str = "refs/hard-eng/removed";
const HOUR: u64 = 60 * 60;
const DAY: u64 = 24 * HOUR;
/// How long a folder that was set aside stays.
const STAYS: u64 = 7 * DAY;
const MOST: usize = 50;
const WAIT: Duration = Duration::from_secs(2);

/// Seconds since 1970.
fn now() -> u64 {
    crate::approval::now() / 1000
}

/// One merged request with something on this machine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Note {
    pub(crate) repo: String,
    pub(crate) pull: u64,
    /// Empty when the host did not name it yet.
    pub(crate) branch: String,
    /// The commit that was merged.
    pub(crate) head: String,
    /// Where the local branch was at the merge: the head, or a commit that the head holds.
    pub(crate) tip: String,
    /// Why the branch must stay for now, and nothing of it goes here.
    pub(crate) needed: Option<String>,
    pub(crate) at: u64,
    pub(crate) due: u64,
    pub(crate) why: Option<String>,
    #[serde(default)]
    pub(crate) told: bool,
}

impl Note {
    pub(crate) fn may_go(&self) -> bool {
        self.needed.is_none()
    }

    fn is_of(&self, tree: &Tree) -> bool {
        match &tree.branch {
            Some(branch) => *branch == self.branch,
            None => tree.head == self.head,
        }
    }

    /// What this merge says of the commit of the worktree.
    pub(crate) fn proves(&self, tree: &Tree) -> Option<Held> {
        match &tree.branch {
            Some(branch) if *branch == self.branch && tree.head == self.tip => Some(Held::Changes),
            None if tree.head == self.head => Some(Held::Commit),
            _ => None,
        }
    }

    fn is_same(&self, other: &Note) -> bool {
        (&self.repo, self.pull) == (&other.repo, other.pull)
    }
}

/// The notes of the repository. A file that is not read holds none, so nothing goes on its word.
pub(crate) fn notes(common: &Path) -> Vec<Note> {
    let text = fs::read(common.join(NOTES)).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or_default()
}

fn change(common: &Path, with: impl FnOnce(&mut Vec<Note>)) -> Option<()> {
    let file = common.join(NOTES);
    let _held = lock(&file, WAIT)?;
    let before = notes(common);
    let mut all = before.clone();
    with(&mut all);
    let most = all.len().saturating_sub(MOST);
    all.drain(..most);
    if all == before {
        return Some(());
    }
    if all.is_empty() {
        return fs::remove_file(file).ok();
    }
    Store::save_stats(&file, &serde_json::to_vec(&all).ok()?).ok()
}

/// The folders that were set aside, with the second of each.
fn aside(common: &Path) -> impl Iterator<Item = (u64, PathBuf)> + use<> {
    let entries = fs::read_dir(common.join(ASIDE)).into_iter().flatten();
    entries.flatten().filter_map(|entry| {
        let name = entry.file_name();
        let (at, _) = name.to_str()?.split_once('-')?;
        Some((at.parse().ok()?, entry.path()))
    })
}

/// Starts the run when something waits for it. With nothing to do this reads two missing files.
pub(crate) fn start_when_due(root: &Path) {
    let Ok(common) = git::common_dir(root) else {
        return;
    };
    let now = now();
    let is_due = |note: &Note| note.may_go() && note.due <= now;
    if notes(&common).iter().any(is_due) || aside(&common).any(|(at, _)| at + STAYS <= now) {
        hook::start_alone(&common, RUN);
    }
}

/// Where a note goes. The host is asked about the newest ones, so one that it was asked about goes to the start.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Turn {
    Own,
    Again,
}

/// Keeps what the merge left here and starts the run. Gives whether something waits.
pub(crate) fn merged(
    root: &Path,
    turn: Turn,
    (repo, pull, head): (&str, u64, &str),
    branch: &str,
    stands: &Stands,
) -> Result<bool, String> {
    let needed = match stands {
        Stands::Lasting(_) => return Ok(false),
        Stands::Needed(why) => Some(why.clone()),
        Stands::Gone | Stands::Deleted | Stands::NotOurs(_) => None,
    };
    let trees = tidy_git::trees(root)?;
    // `tidy` needs a main checkout.
    if trees.first().is_none_or(|main| main.is_bare) {
        return Ok(false);
    }
    let common = git::common_dir(root).map_err(|error| error.0)?;
    let local = git::resolve(root, &format!("refs/heads/{branch}")).ok();
    let has_tree = trees
        .iter()
        .skip(1)
        .any(|tree| tree.branch.is_none() && tree.head == head);
    let is_held = |tip: &String| git::merge_base(root, tip, head).is_ok_and(|base| base == *tip);
    let note = Note {
        repo: repo.to_owned(),
        pull,
        branch: branch.to_owned(),
        head: head.to_owned(),
        tip: local.clone().filter(is_held).unwrap_or_else(|| head.into()),
        at: now(),
        due: now(),
        why: None,
        told: false,
        needed,
    };
    let waits = local.is_some() || has_tree;
    let is_kept = waits || note.needed.is_some();
    change(&common, |all| {
        let before = all.iter().find(|one| one.is_same(&note));
        let at = before.map_or(note.at, |one| one.at);
        all.retain(|one| !one.is_same(&note));
        if is_kept {
            let place = if turn == Turn::Own { all.len() } else { 0 };
            all.insert(place, Note { at, ..note });
        }
    })
    .ok_or("the notes of merged requests cannot be written")?;
    start_when_due(root);
    Ok(waits)
}

/// A line for each folder that somebody wrote to after it was set aside, and one for what `open` names.
pub(crate) fn left(root: &Path) -> Vec<String> {
    let Ok(common) = git::common_dir(root) else {
        return Vec::new();
    };
    let entries = fs::read_dir(common.join(ASIDE)).into_iter().flatten();
    let folders = entries.flatten().map(|one| one.path());
    let is_written = |one: &PathBuf| {
        let name = one.file_name().and_then(|name| name.to_str());
        name.is_some_and(|name| name.starts_with(WRITTEN))
    };
    let told = folders.filter(is_written).map(|folder| {
        format!(
            "hard-eng merge: somebody wrote to {} after it was set aside, so it stays. Next step: take out what you need, then delete the folder.",
            shell_word(&folder)
        )
    });
    told.chain(open(&common)).collect()
}

/// One line for what still stays a day after its merge, told one time.
fn open(common: &Path) -> Option<String> {
    let is_open = |note: &Note| !note.told && note.at + DAY < now() && note.why.is_some();
    let open: Vec<Note> = notes(common).into_iter().filter(is_open).collect();
    let named: Vec<String> = open
        .iter()
        .take(3)
        .filter_map(|note| {
            Some(format!(
                "{} ({})",
                one_line(&note.branch),
                note.why.as_ref()?
            ))
        })
        .collect();
    if named.is_empty() {
        return None;
    }
    change(common, |all| {
        for note in all.iter_mut().filter(|note| is_open(note)) {
            note.told = true;
        }
    })?;
    let more = open.len() - named.len();
    let more = if more == 0 {
        String::new()
    } else {
        format!(" and {more} more")
    };
    Some(format!(
        "hard-eng merge: of earlier merges these stay on this machine: {}{more}. Next step: `hard-eng tidy --dry-run` says what each worktree needs.",
        named.join(", ")
    ))
}

pub(crate) fn command() -> ExitCode {
    git::stop_fetches();
    match run(Path::new(".")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("hard-eng tidy: {why}");
            ExitCode::FAILURE
        }
    }
}

/// The run stands in the Git folder, so that it stands in no worktree.
fn run(common: &Path) -> Result<(), String> {
    let common = common.canonicalize().map_err(|error| error.to_string())?;
    let Some(_held) = lock(&common.join(RUN), Duration::ZERO) else {
        return Ok(());
    };
    let root = main_of(&common)?;
    // A stopped run can have left one, and its branch can be another one now.
    for tree in tidy_git::trees(&root)?.iter().skip(1) {
        bring_back(&tree.path).ok();
    }
    let is_due = |note: &&Note| note.may_go() && note.due <= now();
    let due: Vec<Note> = notes(&common).iter().filter(is_due).cloned().collect();
    for note in due.iter().rev() {
        let mut repository = tidy::open(&root).map_err(|why| why.what)?;
        // Only its own note speaks for a branch, also when a name came back.
        repository.merged = vec![note.clone()];
        let left = settle(&mut repository, note).err();
        change(&common, |all| match left {
            None => all.retain(|one| one != note),
            Some(why) => {
                for one in all.iter_mut().filter(|one| *one == note) {
                    // What waits for long is asked less often.
                    one.due = now() + HOUR.max((now().saturating_sub(one.at)) / 4);
                    one.why = Some(why.clone());
                }
            }
        });
    }
    delete_old(&root, &common);
    Ok(())
}

fn main_of(common: &Path) -> Result<PathBuf, String> {
    let trees = tidy_git::trees(common)?;
    let main = trees.first().filter(|main| !main.is_bare);
    Ok(main
        .ok_or("this repository has no main checkout")?
        .path
        .clone())
}

/// Sets aside each worktree of the merge and deletes its local branch, or says why something stays.
fn settle(repository: &mut Repository, note: &Note) -> Result<(), String> {
    if repository.common.join("reftable").is_dir() {
        return Err(
            "this repository keeps its log as a reftable, so only `hard-eng tidy` by hand cleans it".into(),
        );
    }
    let own: Vec<Tree> = repository.trees.iter().skip(1).cloned().collect();
    for tree in own.iter().filter(|tree| note.is_of(tree)) {
        bring_back(&tree.path)?;
        if note.proves(tree).is_none() {
            return Err("its branch has commits that were not merged".into());
        }
        if finish(repository, tree)? {
            continue;
        }
        // A folder that is not there can be moved or on a disk that is away, so `assess` keeps it until Git prunes it.
        let done = repository.assess(tree).map_err(|why| why.what)?;
        refuse_worker(&done)?;
        refuse_containers(repository, &done)?;
        // Docker can take seconds, and somebody can begin to work in that time.
        let done = repository.look_again(tree).map_err(|why| why.what)?;
        refuse_worker(&done)?;
        set_aside(repository, tree, &done, note)?;
    }
    delete_branch(repository, note)
}

/// Where a worktree is while it is looked at for the last time. Beside its place its own relative links hold.
pub(crate) fn beside(tree: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from(".hard-eng-");
    name.push(tree.file_name().unwrap_or_default());
    tree.with_file_name(name)
}

/// Puts a worktree back that is still beside its place, also after a run that was stopped.
fn bring_back(tree: &Path) -> Result<(), String> {
    let moved = beside(tree);
    if moved.join(".git").symlink_metadata().is_err() {
        return Ok(());
    }
    if fs::read_link(tree).is_ok_and(|to| to.file_name() == moved.file_name()) {
        fs::remove_file(tree).ok();
    }
    fs::rename(&moved, tree).map_err(|error| {
        format!(
            "it is in {} and cannot go back to its place: {error}",
            shell_word(&moved)
        )
    })
}

/// Ends the removal of a worktree that a stopped run had already put into the Git folder. Its files were looked at.
fn finish(repository: &mut Repository, tree: &Tree) -> Result<bool, String> {
    if tree.path.symlink_metadata().is_ok() {
        return Ok(false);
    }
    let place = tree.path.join(".git");
    let is_its = |folder: &PathBuf| {
        let link = fs::read_to_string(folder.join(".git")).ok();
        let admin = link.as_ref().and_then(|link| link.strip_prefix("gitdir: "));
        let back =
            admin.map(|admin| fs::read_to_string(Path::new(admin.trim_end()).join("gitdir")));
        back.is_some_and(|back| back.is_ok_and(|back| Path::new(back.trim_end()) == place))
    };
    let mut all = aside(&repository.common).map(|(_, folder)| folder);
    let Some(folder) = all.find(is_its) else {
        return Ok(false);
    };
    tidy_git::remove(&repository.anchor, &tree.path)?;
    repository.trees.retain(|one| one.path != tree.path);
    drop_made(&folder);
    Ok(true)
}

/// What a run that nobody watches asks beyond `tidy`.
fn refuse_worker(done: &Finished) -> Result<(), String> {
    if !has_rested(&done.admin, Duration::from_secs(HOUR)) {
        return Err("it was used in the last hour".into());
    }
    // A session keeps its place under the folder of its project, and a repository can hold more than one.
    let files = tidy_git::tracked(&done.path)?;
    let agents = files.iter().filter(|file| file.ends_with("AGENTS.md"));
    let projects = agents.filter_map(|file| Some(done.path.join(file.parent()?)));
    let mut folders = std::iter::once(done.path.clone()).chain(projects);
    if let Some(client) = folders.find_map(|folder| hook::at_work(&folder)) {
        return Err(format!("a session is open in it (process {client})"));
    }
    Ok(())
}

fn refuse_containers(repository: &Repository, done: &Finished) -> Result<(), String> {
    let Some(docker) = Docker::on_path(&repository.anchor, &repository.trees) else {
        return Ok(());
    };
    docker.refuse_elsewhere().map_err(|why| why.what)?;
    match docker.stacks(&done.path, 0) {
        Ok(stacks) if stacks.is_none() => Ok(()),
        Ok(_) => Err(
            "containers were started from it, and only `hard-eng tidy` by hand removes them".into(),
        ),
        // With no server no container runs.
        Err(problem) if is_off(&problem.to_lowercase()) => Ok(()),
        Err(problem) => Err(problem),
    }
}

/// A server that this account may not ask can run containers all the same.
fn is_off(problem: &str) -> bool {
    let words = [
        "cannot connect to the docker daemon",
        "failed to connect to the docker api",
    ];
    words.iter().any(|one| problem.contains(one)) && !problem.contains("permission denied")
}

fn set_aside(
    repository: &mut Repository,
    tree: &Tree,
    done: &Finished,
    note: &Note,
) -> Result<(), String> {
    if !is_one_disk(&repository.common, &done.path) {
        return Err("it is on another disk than the Git folder".into());
    }
    let moved = beside(&done.path);
    if moved.symlink_metadata().is_ok() {
        return Err(format!("{} is in the way", shell_word(&moved)));
    }
    fs::rename(&done.path, &moved).map_err(|error| format!("it cannot be moved: {error}"))?;
    let to = put_away(repository, tree, done, note, &moved).map_err(|problem| {
        let back = bring_back(&done.path).err();
        back.map_or(problem.clone(), |more| format!("{problem}; {more}"))
    })?;
    repository.trees.retain(|one| one.path != tree.path);
    drop_made(&to);
    Ok(())
}

/// Looks for the last time, and puts the worktree into the Git folder. After a fault it is at `moved`.
fn put_away(
    repository: &Repository,
    tree: &Tree,
    done: &Finished,
    note: &Note,
    moved: &Path,
) -> Result<PathBuf, String> {
    let anchor = &repository.anchor;
    // The Git folder of a submodule names the place of its checkout, so the old place leads here for this look.
    let links = tidy_git::gitlinks(moved)?;
    let is_set_up = |link: &PathBuf| moved.join(link).join(".git").symlink_metadata().is_ok();
    let has_modules = links.iter().any(is_set_up);
    if has_modules {
        std::os::unix::fs::symlink(moved, &done.path).map_err(|error| error.to_string())?;
    }
    let looked = repository.look_at_moved(tree, &done.admin, moved);
    if has_modules {
        fs::remove_file(&done.path).map_err(|error| error.to_string())?;
    }
    looked.map_err(|why| why.what)?;
    let mut commits = logged(anchor, &done.admin.join("logs/HEAD"), &note.tip)?;
    // Names that only this worktree has go with it.
    let own = ["for-each-ref", "--format=%(objectname)", "refs/worktree/"];
    let own = git::escaped(&tidy_git::read(moved, &own)?);
    commits.extend(own.lines().map(str::to_owned));
    let name = place(&repository.common, &done.path, now())?;
    let to = repository.common.join(ASIDE).join(&name);
    let put = keep_commits(anchor, &name, &commits)
        .and_then(|()| fs::rename(moved, &to).map_err(|error| error.to_string()))
        .and_then(|()| tidy_git::remove(anchor, &tree.path));
    put.map(|()| to.clone()).inspect_err(|_| {
        // An empty folder stays when the worktree did not come this far.
        if fs::remove_dir(&to).is_ok() || fs::rename(&to, moved).is_ok() {
            drop_names(anchor, &name);
        }
    })
}

/// The merged commit and each one in the log that no branch reaches.
fn logged(anchor: &Path, log: &Path, tip: &str) -> Result<Vec<String>, String> {
    let log = fs::read(log).unwrap_or_default();
    let log = git::escaped(&log);
    let ids = log.lines().flat_map(|line| line.split(' ').take(2));
    let is_one = |id: &&str| is_object_id(id) && id.bytes().any(|byte| byte != b'0');
    let mut ids: Vec<&str> = ids.filter(is_one).collect();
    ids.sort_unstable();
    ids.dedup();
    // What another folder keeps goes with that one, maybe earlier.
    let aside = format!("--exclude={REFS}/*");
    let lost = git::unreached(anchor, &ids, &[tip, &aside, "--all"]).map_err(|error| error.0)?;
    Ok(lost.into_iter().chain([tip]).map(str::to_owned).collect())
}

/// A new empty folder for what is set aside. A rename puts the worktree in its place.
fn place(common: &Path, of: &Path, at: u64) -> Result<String, String> {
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
    made.map_err(|error| format!("{} cannot be written: {error}", git::shown(&all)))
}

/// Commits that only the log of the worktree or its branch holds get a name for as long as the folder stays.
fn keep_commits(anchor: &Path, name: &str, commits: &[String]) -> Result<(), String> {
    let mut commits: Vec<&str> = commits.iter().map(String::as_str).collect();
    commits.sort_unstable();
    commits.dedup();
    for commit in commits {
        let kept = format!("{REFS}/{name}/{commit}");
        // A commit that Git already dropped cannot be kept.
        if git::resolve(anchor, commit).is_ok() {
            tidy_git::read(anchor, &["update-ref", &kept, commit])?;
        }
    }
    Ok(())
}

/// What a tool installs or compiles again fills a disk in days, so it does not wait with the rest.
fn drop_made(folder: &Path) {
    let is_cargo = folder.join("CACHEDIR.TAG").is_file();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let name = entry.file_name();
        let path = entry.path();
        if name.to_str().is_some_and(|name| INSTALLED.contains(&name)) {
            fs::remove_dir_all(path).ok();
        } else if is_cargo {
            for part in ["deps", "build", "incremental", ".fingerprint"] {
                fs::remove_dir_all(path.join(part)).ok();
            }
        } else if name != ".git" {
            drop_made(&path);
        }
    }
}

fn delete_branch(repository: &Repository, note: &Note) -> Result<(), String> {
    let anchor = &repository.anchor;
    let name = format!("refs/heads/{}", note.branch);
    let Ok(tip) = git::resolve(anchor, &name) else {
        return Ok(());
    };
    if tip != note.tip {
        return Err("its branch has commits that were not merged".into());
    }
    let is_out = |tree: &Tree| tree.branch.as_ref() == Some(&note.branch);
    if repository.trees.iter().any(is_out) {
        return Err("the main checkout stands on it".into());
    }
    if tidy_git::has_work_on(&repository.common, &note.branch) {
        return Err("a rebase or a bisect comes back to it".into());
    }
    tidy_work::stash(anchor, Some(&note.branch), &[]).map_err(|why| why.what)?;
    let kept = place(&repository.common, Path::new(&note.branch), now())?;
    let log = repository.common.join("logs").join(&name);
    keep_commits(anchor, &kept, &logged(anchor, &log, &tip)?)?;
    tidy_git::delete_branch(anchor, &note.branch, &tip)?;
    let remote = format!("refs/remotes/origin/{}", note.branch);
    // Git deletes it only while it is at the merged head.
    tidy_git::read(anchor, &["update-ref", "-d", &remote, &note.head]).ok();
    Ok(())
}

fn delete_old(anchor: &Path, common: &Path) {
    for (at, folder) in aside(common).filter(|(at, _)| at + STAYS <= now()) {
        let Some(name) = folder.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if crate::tidy_live::refuse_in_use(anchor, &folder, None).is_err() {
            continue;
        }
        if is_written_after(&folder, at) {
            // Under this name no later run looks at it, and `left` names it.
            fs::rename(&folder, folder.with_file_name(format!("{WRITTEN}{name}"))).ok();
            continue;
        }
        if drop_names(anchor, name) {
            fs::remove_dir_all(&folder).ok();
        }
    }
}

/// Whether a file in the folder changed after that second. What is not read counts as changed.
fn is_written_after(folder: &Path, at: u64) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return true;
    };
    entries.into_iter().any(|entry| {
        let Ok((path, found)) = entry.and_then(|one| Ok((one.path(), one.metadata()?))) else {
            return true;
        };
        if found.is_dir() {
            is_written_after(&path, at)
        } else {
            u64::try_from(found.ctime()).is_ok_and(|changed| changed > at)
        }
    })
}

/// Takes back the names that `keep_commits` gave. Gives whether none is left.
fn drop_names(anchor: &Path, name: &str) -> bool {
    let of = format!("{REFS}/{name}/");
    let Ok(refs) = tidy_git::read(anchor, &["for-each-ref", "--format=%(refname)", &of]) else {
        return false;
    };
    let is_gone = |one: &str| tidy_git::read(anchor, &["update-ref", "-d", one]).is_ok();
    git::escaped(&refs).lines().all(is_gone)
}

fn is_one_disk(one: &Path, other: &Path) -> bool {
    let disk = |path: &Path| fs::metadata(path).ok().map(|one| one.dev());
    disk(one).is_some() && disk(one) == disk(other)
}

/// A folder on another disk cannot be moved to the Git folder in one step, so a person removes it.
pub(crate) fn how(common: &Path, tree: &Path) -> &'static str {
    if is_one_disk(common, tree) {
        LATER
    } else {
        BY_HAND
    }
}

/// The line for what waits when the merge did not start in the worktree.
pub(crate) fn waits(root: &Path, branch: &str) -> Option<String> {
    let trees = tidy_git::trees(root).ok()?;
    let is_own = |tree: &&Tree| tree.branch.as_deref() == Some(branch);
    let own = trees.iter().skip(1).find(is_own)?;
    let common = git::common_dir(root).ok()?;
    Some(format!(
        "hard-eng merge: the worktree {} is done; the main checkout is {}. {}",
        shell_word(&own.path),
        shell_word(&trees.first()?.path),
        how(&common, &own.path)
    ))
}
