//! `hard-eng tidy`: finished linked worktrees go, everything else stays.
use crate::git::{self, ObjectGit, TreeJoin, shell_word};
use crate::plain::one_line;
use crate::project::Project;
use crate::tidy_docker::{Docker, Stacks};
use crate::tidy_git::{self, Tree};
use crate::tidy_ignored::Places;
use crate::tidy_merged::{self, Note};
use crate::tidy_mount;
use crate::tidy_work::{self, Why, names, unread, why};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

struct Asked {
    root: PathBuf,
    is_dry: bool,
}

fn parse(words: &[&str]) -> Option<Asked> {
    let mut root = None;
    let mut is_dry = false;
    let mut rest = words.iter();
    while let Some(word) = rest.next() {
        match *word {
            "--dry-run" if !is_dry => is_dry = true,
            "--root" if root.is_none() => root = Some(PathBuf::from(rest.next()?)),
            _ => return None,
        }
    }
    Some(Asked {
        root: root.unwrap_or_else(|| ".".into()),
        is_dry,
    })
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let Some(asked) = parse(words) else {
        eprintln!("usage: hard-eng {}", crate::cli::usage_of("tidy"));
        return ExitCode::from(2);
    };
    git::stop_fetches();
    match run(&asked) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(stop) => {
            eprintln!(
                "hard-eng tidy: {}. Nothing was removed. Next step: {}.",
                one_line(&stop.what),
                stop.next
            );
            ExitCode::FAILURE
        }
    }
}

/// The base branch as `origin` has it, when the clone is sure of it.
struct Base {
    name: String,
    tip: String,
    objects: ObjectGit,
}

pub(crate) struct Repository {
    /// The main checkout.
    pub(crate) anchor: PathBuf,
    pub(crate) common: PathBuf,
    main: Option<PathBuf>,
    /// The main checkout first, then each linked worktree.
    pub(crate) trees: Vec<Tree>,
    /// What `hard-eng merge` merged and nobody else needs.
    pub(crate) merged: Vec<Note>,
    start: PathBuf,
    /// The local branches that stay: the base branch and the default branch of `origin`.
    long_lived: Vec<String>,
    base: Result<Base, Why>,
    removed: BTreeSet<PathBuf>,
    /// The table of what is mounted.
    mounts: PathBuf,
}

/// The base branch is found as the hooks find it, in the main checkout.
fn base_of(anchor: &Path, project: &Path) -> (Vec<String>, Result<Base, Why>) {
    const NAME_IT: &str = "run `git remote set-head origin --auto`, or name `base_branch` in the hard-eng.json of the main checkout";
    let unknown =
        |problem: String| why(format!("the base branch is not known: {problem}"), NAME_IT);
    let default = git::origin_default(anchor);
    let named = Project::base_branch(project)
        .map_err(|error| unknown(error.to_string()))
        .and_then(|named| match (named, &default) {
            (Some(named), _) => Ok(named),
            (None, Ok(Some(found))) => Ok(found.clone()),
            (None, Ok(None)) => Err(why("the base branch is not known", NAME_IT)),
            (None, Err(error)) => Err(unknown(error.0.clone())),
        });
    let long_lived = named
        .iter()
        .cloned()
        .chain(default.ok().flatten())
        .collect();
    let base = named.and_then(|name| {
        let remote = format!("refs/remotes/origin/{name}");
        let tip = git::resolve(anchor, &remote).map_err(|_| {
            why(
                format!("this clone has no commit of origin/{name}"),
                "run `git fetch origin`",
            )
        })?;
        if git::is_shallow(anchor) {
            return Err(why(
                format!("this clone is shallow, so it is not sure what origin/{name} holds"),
                "run `git fetch --unshallow`",
            ));
        }
        let objects = ObjectGit::open(anchor)
            .map_err(|_| unread("Git cannot read the objects of the repository".into()))?;
        Ok(Base { name, tip, objects })
    });
    (long_lived, base)
}

/// Why the whole command stops.
fn stopped(problem: impl Into<String>) -> Why {
    why(problem, "repair that, then run the command again")
}

fn bare() -> Why {
    why(
        "this repository is bare, and tidy needs its main checkout",
        "remove a finished worktree with `git worktree remove <folder>`",
    )
}

pub(crate) fn open(root: &Path) -> Result<Repository, Why> {
    let top = git::repository(root).map_err(|error| {
        let is_bare =
            tidy_git::trees(root).is_ok_and(|trees| trees.first().is_some_and(|one| one.is_bare));
        if is_bare { bare() } else { stopped(error.0) }
    })?;
    let trees = tidy_git::trees(&top).map_err(stopped)?;
    let first = trees
        .first()
        .ok_or_else(|| stopped("git worktree list is empty"))?;
    if first.is_bare {
        return Err(bare());
    }
    let anchor = first.path.clone();
    let main = anchor.canonicalize().ok();
    let below = git::prefix(root).map_err(|error| stopped(error.0))?;
    let project = main
        .as_ref()
        .map(|main| main.join(&below))
        .filter(|folder| folder.is_dir())
        .unwrap_or_else(|| anchor.clone());
    let (long_lived, base) = base_of(&anchor, &project);
    let start = std::env::current_dir()
        .and_then(|folder| folder.canonicalize())
        .map_err(|error| stopped(format!("the folder of the command is not known: {error}")))?;
    let common = git::common_dir(&anchor).map_err(|error| stopped(error.0))?;
    let mut merged = tidy_merged::notes(&common);
    merged.retain(Note::may_go);
    Ok(Repository {
        merged,
        anchor,
        common,
        main,
        trees,
        start,
        long_lived,
        base,
        removed: BTreeSet::new(),
        mounts: tidy_mount::TABLE.into(),
    })
}

/// How a commit stands to the base.
pub(crate) enum Held {
    /// The base has the commit itself.
    Commit,
    /// The base has what the commit changes: joining it changes nothing.
    Changes,
}

fn held(base: &Base, head: &str) -> Result<Held, Why> {
    let out = |what: String| {
        why(
            what,
            "merge it, then run `git fetch origin` and `hard-eng tidy` again",
        )
    };
    let missing = || out(format!("its work is not in origin/{}", base.name));
    let shared = base
        .objects
        .merge_bases(head, &base.tip)
        .map_err(|error| unread(error.0))?;
    match shared.as_slice() {
        [one] if one == head => Ok(Held::Commit),
        [one] => {
            let joined = base
                .objects
                .join_read(git::EMPTY_TREE, [one, &base.tip, head])
                .map_err(|error| unread(error.0))?;
            let tip = base
                .objects
                .tree_of(&base.tip)
                .map_err(|error| unread(error.0))?;
            if joined == TreeJoin::Tree(tip) {
                Ok(Held::Changes)
            } else {
                Err(missing())
            }
        }
        [] => Err(missing()),
        _ => Err(out(format!(
            "it shares more than one commit with origin/{}, so it is not sure that its work is there",
            base.name
        ))),
    }
}

/// A worktree that passed every check.
pub(crate) struct Finished {
    pub(crate) path: PathBuf,
    pub(crate) admin: PathBuf,
}

/// Whether nothing was committed, staged or checked out in the worktree for so long.
pub(crate) fn has_rested(admin: &Path, long: Duration) -> bool {
    ["HEAD", "index", "logs/HEAD"]
        .iter()
        .filter_map(|name| fs::metadata(admin.join(name)).ok()?.modified().ok())
        .all(|at| at.elapsed().is_ok_and(|age| age > long))
}

impl Repository {
    fn others<'a>(&'a self, tree: &'a Tree) -> impl Iterator<Item = &'a Tree> {
        self.trees
            .iter()
            .filter(|other| other.path != tree.path && !self.removed.contains(&other.path))
    }

    fn linked(&self) -> Vec<PathBuf> {
        let linked = self.trees.iter().skip(1);
        linked
            .filter_map(|tree| tree.path.canonicalize().ok())
            .collect()
    }

    /// What holds for the folder before Git is asked about its files.
    fn place(&self, tree: &Tree) -> Result<PathBuf, Why> {
        let path = tree.path.canonicalize().map_err(|_| {
            let moved = crate::tidy_merged::beside(&tree.path);
            if moved.exists() {
                let (moved, place) = (git::shell_word(&moved), git::shell_word(&tree.path));
                return why(
                    format!("a clean-up that was stopped left it in {moved}"),
                    format!("run `mv {moved} {place}`"),
                );
            }
            why(
                "its folder is not there",
                "run `git worktree prune` when the folder is gone for good",
            )
        })?;
        if let Some(reason) = &tree.locked {
            let what = if reason.is_empty() {
                "it is locked".to_owned()
            } else {
                format!("it is locked: {reason}")
            };
            return Err(why(what, "run `git worktree unlock` when nothing needs it"));
        }
        if self.start.starts_with(&path) {
            return Err(why(
                "the command was started in it",
                "run `hard-eng tidy` from the main checkout",
            ));
        }
        let inside = self.others(tree).find(|other| {
            other
                .path
                .canonicalize()
                .is_ok_and(|other| other.starts_with(&path))
        });
        if let Some(inside) = inside {
            return Err(why(
                format!(
                    "another checkout of this repository lies in it: {}",
                    shell_word(&inside.path)
                ),
                "remove or move that one first",
            ));
        }
        if let Some(branch) = &tree.branch
            && self.long_lived.contains(branch)
        {
            return Err(why(
                format!("it holds the base branch {branch}"),
                "run `git worktree remove` when nothing needs it",
            ));
        }
        Ok(path)
    }

    pub(crate) fn assess(&self, tree: &Tree) -> Result<Finished, Why> {
        let path = self.place(tree)?;
        tidy_mount::refuse_mount(&self.mounts, &path)?;
        let admin = tidy_work::git_folder(&path, &self.common)?;
        if tree.head.bytes().all(|byte| byte == b'0') {
            return Err(why(
                "it has no commit yet",
                "run `git worktree remove` when nothing needs it",
            ));
        }
        let held = match self.merged.iter().find_map(|note| note.proves(tree)) {
            Some(held) => held,
            None => held(self.base.as_ref().map_err(Why::clone)?, &tree.head)?,
        };
        let linked = self.linked();
        let places = Places {
            tree: &path,
            main: self.main.as_deref(),
            linked: &linked,
            held: OnceCell::new(),
        };
        tidy_work::contents(&places, Path::new(""))?;
        let made = tidy_git::made_here(&path).map_err(unread)?;
        tidy_work::stash(&path, tree.branch.as_deref(), &made)?;
        tidy_work::submodule_commits(&self.anchor, &path, &admin)?;
        let has_work = matches!(held, Held::Changes) || made.contains(&tree.head);
        if !has_work && !has_rested(&admin, DAY) {
            return Err(why(
                "it has no commit of its own and changed in the last 24 hours",
                "run `hard-eng tidy` again later",
            ));
        }
        tidy_work::can_be_removed(&path)?;
        crate::tidy_live::refuse_in_use(&self.anchor, &path, tree.branch.as_deref())?;
        Ok(Finished { path, admin })
    }

    /// The worktree as Git lists it now. A new commit, branch or lock since the first look counts.
    pub(crate) fn look_again(&mut self, tree: &Tree) -> Result<Finished, Why> {
        self.trees = tidy_git::trees(&self.anchor).map_err(unread)?;
        let now = self.trees.iter().find(|now| now.path == tree.path);
        let is_same = |now: &&Tree| {
            now.locked.is_some() || now.head == tree.head && now.branch == tree.branch
        };
        let Some(now) = now.filter(is_same).cloned() else {
            return Err(why(
                "it changed while tidy looked at it",
                "run `hard-eng tidy` again",
            ));
        };
        self.assess(&now)
    }

    /// The worktree after it was moved to `at`: what a program that stood in it still wrote counts too.
    pub(crate) fn look_at_moved(&self, tree: &Tree, admin: &Path, at: &Path) -> Result<(), Why> {
        let head = tidy_git::line(at, &["rev-parse", "HEAD"]).map_err(unread)?;
        if head != tree.head {
            return Err(why("it got a commit", "run `hard-eng tidy` again"));
        }
        let mut linked = self.linked();
        linked.push(at.to_owned());
        let places = Places {
            tree: at,
            main: self.main.as_deref(),
            linked: &linked,
            held: OnceCell::new(),
        };
        tidy_work::contents(&places, Path::new(""))?;
        tidy_work::submodule_commits(&self.anchor, at, admin)
    }

    /// The branch that goes with the worktree.
    fn own_branch<'a>(&self, tree: &'a Tree) -> Option<&'a str> {
        let branch = tree.branch.as_ref()?;
        let is_shared = self
            .others(tree)
            .any(|other| other.branch.as_ref() == Some(branch))
            || tidy_git::has_work_on(&self.common, branch);
        (!is_shared).then_some(branch.as_str())
    }
}

/// What became of one worktree.
enum Fate {
    /// The second value says that a step after the removal failed.
    Removed(Vec<String>, bool),
    Kept(Why),
    /// A step of the removal failed, and the steps after it did not run.
    Failed(Why),
}

struct Run {
    repository: Repository,
    docker: Option<Docker>,
    /// Why Docker is not used. That is found one time in a run.
    silent: Option<Why>,
    is_dry: bool,
    images: BTreeMap<String, String>,
    gone: BTreeSet<String>,
}

/// A worktree that stays after its containers went still says which volumes are left.
fn with_volumes(mut fate: Fate, stacks: &Stacks) -> Fate {
    if let Fate::Kept(kept) | Fate::Failed(kept) = &mut fate {
        for line in stacks.volumes_that_stay() {
            kept.what.push_str("; ");
            kept.what.push_str(&line);
        }
    }
    fate
}

fn made_at(admin: &Path) -> Result<i64, Why> {
    fs::metadata(admin.join("commondir"))
        .and_then(|one| one.modified())
        .ok()
        .and_then(|at| i64::try_from(at.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok())
        .ok_or_else(|| unread("it is not known when the worktree was made".into()))
}

impl Run {
    fn stacks(&mut self, done: &Finished) -> Result<Stacks, Why> {
        let Some(docker) = &self.docker else {
            return Ok(Stacks::default());
        };
        let made = made_at(&done.admin)?;
        if let Some(silent) = &self.silent {
            return Err(silent.clone());
        }
        let answer = docker.refuse_elsewhere().and_then(|()| {
            docker
                .stacks(&done.path, made)
                .map_err(|problem| why(problem, "start Docker, then run `hard-eng tidy` again"))
        });
        let stacks = answer.inspect_err(|silent| self.silent = Some(silent.clone()))?;
        if let Some(refused) = stacks.refused {
            return Err(refused);
        }
        self.images.extend(stacks.images.clone());
        Ok(stacks)
    }

    fn fate(&mut self, tree: &Tree) -> Fate {
        let done = match self.repository.assess(tree) {
            Ok(done) => done,
            Err(kept) => return Fate::Kept(kept),
        };
        let stacks = match self.stacks(&done) {
            Ok(stacks) => stacks,
            Err(kept) => return Fate::Kept(kept),
        };
        let branch = self.repository.own_branch(tree).map(str::to_owned);
        let with = branch
            .as_ref()
            .map(|branch| format!("with its branch {branch}"));
        let mut told: Vec<String> = with.into_iter().collect();
        told.extend(stacks.told());
        let mut has_failed = false;
        if !self.is_dry {
            if let Err(fate) = self.remove(tree, &stacks) {
                return fate;
            }
            let anchor = &self.repository.anchor;
            if let Some(branch) = branch
                && let Err(problem) = tidy_git::delete_branch(anchor, &branch, &tree.head)
            {
                has_failed = true;
                told[0] = format!(
                    "its branch {branch} stays: {problem}. Next step: look at that branch, then delete it with `git branch -d`"
                );
            }
        }
        self.gone.extend(stacks.removed().iter().cloned());
        self.repository.removed.insert(tree.path.clone());
        Fate::Removed(told, has_failed)
    }

    /// Containers first, then the checks once more, then Git removes the worktree.
    fn remove(&mut self, tree: &Tree, stacks: &Stacks) -> Result<(), Fate> {
        let failed = |problem: String, next: &str| Fate::Failed(why(problem, next));
        if let Some(docker) = &self.docker
            && !stacks.is_empty()
        {
            docker.remove(stacks).map_err(|problem| {
                with_volumes(
                    failed(problem, "repair that, then run `hard-eng tidy` again"),
                    stacks,
                )
            })?;
        }
        let done = self.repository.look_again(tree).map_err(|mut kept| {
            if !stacks.is_empty() {
                kept.what.push_str("; its containers are already removed");
            }
            with_volumes(Fate::Kept(kept), stacks)
        })?;
        let emptied = tidy_work::empty_submodules(&done.path, &done.admin)
            .map_err(|problem| failed(problem, "repair that, then run `hard-eng tidy` again"))?;
        let anchor = &self.repository.anchor;
        tidy_git::remove(anchor, &tree.path).map_err(|problem| {
            let is_listed = tidy_git::trees(anchor)
                .is_ok_and(|trees| trees.iter().any(|one| one.path == tree.path));
            let next = if !is_listed {
                "Git removed a part and no longer lists it, so delete the rest of the folder by hand"
            } else if emptied {
                "repair that; `git submodule update --init` in the worktree brings its submodules back"
            } else {
                "repair that, then run `hard-eng tidy` again"
            };
            failed(problem, next)
        })
    }

    /// A compose project whose folder somebody deleted: a session, a person or another tool.
    fn lost_stacks(&self) -> BTreeMap<String, String> {
        let asked = self.docker.as_ref().filter(|_| self.silent.is_none());
        let asked = asked.filter(|docker| docker.refuse_elsewhere().is_ok());
        asked
            .and_then(|docker| docker.lost(&self.gone).ok())
            .unwrap_or_default()
    }

    /// Images are never removed. This counts those that no container needs after the run.
    fn unused_images(&self) -> usize {
        let used: BTreeSet<&String> = self
            .images
            .iter()
            .filter(|(container, _)| !self.gone.contains(*container))
            .map(|(_, image)| image)
            .collect();
        let gone = self.gone.iter().filter_map(|id| self.images.get(id));
        let unused: BTreeSet<&String> = gone.filter(|image| !used.contains(image)).collect();
        unused.len()
    }
}

/// How many days ago the clone last heard of the base branch, when that is over a day.
fn days_since_heard(anchor: &Path, branch: &str) -> Option<u64> {
    let common = git::common_dir(anchor).ok()?;
    let written = |path: PathBuf| fs::metadata(path).ok()?.modified().ok();
    let linked = fs::read_dir(common.join("worktrees")).into_iter().flatten();
    let remote = format!("refs/remotes/origin/{branch}");
    let heard = linked
        .flatten()
        .map(|one| one.path().join("FETCH_HEAD"))
        .chain([
            common.join("FETCH_HEAD"),
            common.join(&remote),
            common.join("logs").join(&remote),
        ])
        .filter_map(written)
        .max()
        .or_else(|| written(common.join("packed-refs")))?;
    let age = SystemTime::now().duration_since(heard).ok()?;
    (age > DAY).then(|| age.as_secs() / DAY.as_secs())
}

fn run(asked: &Asked) -> Result<bool, Why> {
    // The clean-up after a merge moves worktrees too, and each of the two would take the other one for a person.
    let common = git::common_dir(&asked.root).ok();
    let own = common.map(|common| common.join(crate::tidy_merged::RUN));
    let lock = |own: &PathBuf| crate::learn_store::lock(own, Duration::from_secs(10));
    let held = own.as_ref().and_then(lock);
    if let Some(own) = own
        && held.is_none()
        && !asked.is_dry
    {
        let file = git::shell_word(&own.with_extension("lock"));
        return Err(why(
            format!("the clean-up after a merge works at this moment, or {file} cannot be opened"),
            "run `hard-eng tidy` again in a minute, and when it says the same, look at that file",
        ));
    }
    let repository = open(&asked.root)?;
    if asked.is_dry {
        println!("hard-eng tidy: this is a dry run, so nothing is changed.");
    }
    if let Ok(base) = &repository.base
        && let Some(days) = days_since_heard(&repository.anchor, &base.name)
    {
        println!(
            "hard-eng tidy: origin/{} was last updated {days} days ago, and this command fetches nothing. Next step: run `git fetch origin` to see later merges.",
            base.name
        );
    }
    let linked: Vec<Tree> = repository.trees.iter().skip(1).cloned().collect();
    if linked.is_empty() {
        println!("hard-eng tidy: this repository has no linked worktree.");
    }
    let mut run = Run {
        docker: Docker::on_path(&repository.anchor, &repository.trees),
        silent: None,
        repository,
        is_dry: asked.is_dry,
        images: BTreeMap::new(),
        gone: BTreeSet::new(),
    };
    let mut is_clean = true;
    for tree in &linked {
        let shown = shell_word(&tree.path);
        let (kept, has_failed) = match run.fate(tree) {
            Fate::Removed(told, has_failed) => {
                is_clean &= !has_failed;
                let colon = if told.is_empty() { "" } else { ": " };
                println!("hard-eng tidy: removed {shown}{colon}{}", told.join("; "));
                continue;
            }
            Fate::Kept(kept) => (kept, false),
            Fate::Failed(kept) => (kept, true),
        };
        is_clean &= !has_failed;
        println!(
            "hard-eng tidy: kept {shown}: {}. Next step: {}.",
            kept.what, kept.next
        );
    }
    for (project, folder) in run.lost_stacks() {
        println!(
            "hard-eng tidy: the containers of the compose project {project} stay, and the folder {} that started them is gone. Next step: `docker compose --project-name {} down` removes them and keeps their volumes.",
            shell_word(Path::new(&folder)),
            shell_word(Path::new(&project))
        );
    }
    let unused = run.unused_images();
    if unused > 0 {
        let (s, is) = if unused == 1 {
            ("", "is")
        } else {
            ("s", "are")
        };
        println!(
            "hard-eng tidy: {unused} image{s} {is} used only by removed projects and stays. Next step: `docker image prune --all` removes the images that no container uses."
        );
    }
    Ok(is_clean)
}

pub(crate) fn after_merge(folder: &Path, head: &str, base: &str, by: By) -> Option<String> {
    after_merge_with(Path::new(tidy_mount::TABLE), folder, (head, base), by)
}

/// What removes the worktree of a merge.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum By {
    Itself,
    Hand,
}

/// The line that `merge` adds when it was started in a linked worktree whose work is merged.
/// A worktree that stands on a commit of the base before the merge holds none of that work.
fn after_merge_with(
    table: &Path,
    folder: &Path,
    (head, base): (&str, &str),
    by: By,
) -> Option<String> {
    let top = git::repository(folder).ok()?.canonicalize().ok()?;
    let trees = tidy_git::trees(&top).ok()?;
    let (main, linked) = trees.split_first()?;
    // `tidy` needs a main checkout, so a bare repository gets no line.
    if main.is_bare {
        return None;
    }
    let own = linked
        .iter()
        .find(|tree| tree.path.canonicalize().is_ok_and(|path| path == top))?;
    let is_below = |commit: &str| {
        tidy_git::read(&top, &["merge-base", "--is-ancestor", &own.head, commit]).is_ok()
    };
    if own.head != head && (!is_below(head) || is_below(base)) {
        return None;
    }
    let how = match (by, git::common_dir(&top)) {
        (By::Itself, Ok(common)) => tidy_merged::how(&common, &top),
        _ => tidy_merged::BY_HAND,
    };
    let mut line = format!(
        "hard-eng merge: this worktree is done: run later steps from the main checkout at {}. {how}",
        shell_word(&main.path)
    );
    let canonical: Vec<PathBuf> = linked
        .iter()
        .filter_map(|tree| tree.path.canonicalize().ok())
        .collect();
    let checkout = main.path.canonicalize().ok();
    let places = Places {
        tree: &top,
        main: checkout.as_deref(),
        linked: &canonical,
        held: OnceCell::new(),
    };
    if let Err(mounted) = tidy_mount::refuse_mount(table, &top) {
        line.push_str(&format!(
            " It stays while {}. Next step: {}.",
            mounted.what, mounted.next
        ));
        return Some(line);
    }
    match tidy_work::lost_ignored(&places) {
        Ok(lost) if lost.is_empty() => {}
        Ok(lost) => line.push_str(&format!(
            " It stays while these ignored files are only here: {}. Next step: copy what you still need to the main checkout, then delete them.",
            names(Path::new(""), &lost)
        )),
        Err(problem) => line.push_str(&format!(" Its ignored files were not read: {problem}.")),
    }
    Some(line)
}

#[cfg(all(test, target_os = "linux"))]
#[path = "tidy_mount_tests.rs"]
mod mount_tests;
