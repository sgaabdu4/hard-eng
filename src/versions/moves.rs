//! Moves the due versions in the files of the working tree, and leaves the commit to its caller.
use super::age::Ages;
use super::move_packages::folder_of_lock;
use super::rule::{Known, Verdict};
use super::tell::{Said, left, stays, stored};
use super::tree::{Found, From, Held, Kind, Tree};
use super::{Asked, holds, move_actions, move_packages, move_sdks, now};
use crate::booking::Hold;
use crate::git::{self, GitError, shell_word};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(super) struct Order {
    asked: Asked,
    names: BTreeSet<String>,
    kind: Kind,
}

impl Order {
    pub(super) fn parse(words: &[&str]) -> Option<Order> {
        let (mut root, mut kind) = (None, Kind::Package);
        let mut names = BTreeSet::new();
        let mut words = words.iter();
        while let Some(word) = words.next() {
            match *word {
                "--root" if root.is_none() => root = Some(*words.next()?),
                "--actions" if kind == Kind::Package => kind = Kind::Action,
                name if name.is_empty() || name.starts_with('-') => return None,
                name => {
                    names.insert(name.to_owned());
                }
            }
        }
        Some(Order {
            asked: Asked {
                root: PathBuf::from(root.unwrap_or(".")),
                base: None,
            },
            names,
            kind,
        })
    }

    /// The order with the kind that its names have here: `flutter` and `dart` are SDKs.
    fn of(&self, here: &Found) -> Order {
        let is = |name: &str, kind: Kind| {
            let mut held = here.held.iter();
            held.any(|one| one.kind == kind && one.name == name)
        };
        let are_sdks = self.kind == Kind::Package
            && !self.names.is_empty()
            && self
                .names
                .iter()
                .all(|name| is(name, Kind::Sdk) && !is(name, Kind::Package));
        let mut order = self.clone();
        if are_sdks {
            order.kind = Kind::Sdk;
        }
        order
    }
}

/// One name of one lock, or one action, with the release that all its places go to.
pub(super) struct Step<'a> {
    /// The folder of the lock.
    pub(super) folder: &'a str,
    pub(super) name: &'a str,
    pub(super) to: String,
    /// The commit of the new tag of an action.
    pub(super) commit: Option<&'a str>,
    /// In seconds, the age that Bun is told for the whole lock.
    pub(super) age: u64,
    /// The release is younger than that age: it repairs a known fault, or the project excludes it.
    pub(super) is_young: bool,
    pub(super) held: Vec<&'a Held>,
}

impl Step<'_> {
    fn line(&self) -> String {
        let versions: BTreeSet<&str> = self.held.iter().map(|one| one.version.as_str()).collect();
        let versions: Vec<&str> = versions.into_iter().collect();
        let places: BTreeSet<(&str, Option<usize>)> = self
            .held
            .iter()
            .map(|one| (one.file.as_str(), one.line))
            .collect();
        let places: Vec<String> = places
            .into_iter()
            .map(|(file, line)| line.map_or(file.to_owned(), |line| format!("{file}:{line}")))
            .collect();
        let kind = self.held.first().map_or("", |one| one.kind.word());
        format!(
            "{kind} {} {} -> {} in {}",
            self.name,
            versions.join(", "),
            self.to,
            places.join(", ")
        )
    }
}

/// Why a step cannot be made, line by line.
pub(super) type Why = Vec<String>;

/// The files as they were, so that a failure can give each byte back.
pub(super) struct Before<'a> {
    root: &'a Path,
    texts: BTreeMap<String, String>,
    /// The last text of each file that this program wrote.
    written: RefCell<BTreeMap<String, String>>,
    /// The files whose last write by this program failed.
    cut: RefCell<BTreeSet<String>>,
    dirty: BTreeMap<String, Option<Vec<u8>>>,
}

/// The files that differ from the commit, with their bytes. One that is gone has none.
fn dirty(root: &Path) -> Result<BTreeMap<String, Option<Vec<u8>>>, String> {
    let files = git::uncommitted(root).map_err(|error| error.0)?;
    let read = |file: String| {
        let bytes = std::fs::read(root.join(&file)).ok();
        (file, bytes)
    };
    Ok(files.into_iter().map(read).collect())
}

impl<'a> Before<'a> {
    pub(super) fn read(root: &'a Path, files: BTreeSet<String>) -> Result<Before<'a>, String> {
        let text = |file: String| {
            let text = git::project_text(root, &file);
            text.map(|text| (file.clone(), text))
                .ok_or_else(|| format!("{file} is no regular UTF-8 file"))
        };
        Ok(Before {
            root,
            texts: files.into_iter().map(text).collect::<Result<_, _>>()?,
            written: RefCell::default(),
            cut: RefCell::default(),
            dirty: dirty(root)?,
        })
    }

    pub(super) fn text(&self, file: &str) -> &str {
        self.texts.get(file).map_or("", String::as_str)
    }

    /// If the file holds neither its first text nor the last one of this program, so a person
    /// changed it during the move. Bun writes a lock by itself, so of a lock it is not known.
    fn is_of_another(&self, file: &str) -> bool {
        if folder_of_lock(file).is_some() {
            return false;
        }
        // A write of this program that failed leaves a cut file.
        if self.cut.borrow().contains(file) {
            return false;
        }
        let now = match std::fs::read(self.root.join(file)) {
            Ok(now) => now,
            Err(error) => return error.kind() == std::io::ErrorKind::NotFound,
        };
        let written = self.written.borrow();
        let known = [self.texts.get(file), written.get(file)];
        known.iter().flatten().all(|text| text.as_bytes() != now)
    }

    pub(super) fn write(&self, file: &str, text: &str) -> Result<(), String> {
        if self.is_of_another(file) {
            return Err(format!(
                "{file} was changed by another program during the move"
            ));
        }
        if let Err(error) = std::fs::write(self.root.join(file), text) {
            self.cut.borrow_mut().insert(file.to_owned());
            return Err(format!("{file} cannot be written: {}", error.kind()));
        }
        self.cut.borrow_mut().remove(file);
        let mut written = self.written.borrow_mut();
        written.insert(file.to_owned(), text.to_owned());
        Ok(())
    }

    /// Runs the change. When it fails or a signal comes, each file gets its bytes back. The outer
    /// error ends the command: a signal came, or the tree is not as before.
    pub(super) fn or_restore<E>(
        &self,
        change: impl FnOnce() -> Result<(), E>,
    ) -> Result<Result<(), E>, String> {
        let begin = || Hold::begin().map_err(|error| format!("signal setup: {}", error.kind()));
        let mut hold = begin()?;
        let changed = change();
        let mut has_signal = hold.has_signal();
        if changed.is_ok() && !has_signal {
            has_signal = hold.end();
            if !has_signal {
                return Ok(changed);
            }
            hold = begin()?;
        }
        let restored = self.restore();
        match (hold.end() || has_signal, restored) {
            (true, Ok(())) => Err("interrupted. This step has its old bytes back, and git status shows what moved before it".into()),
            (true, Err(why)) => Err(format!("interrupted, and {why}")),
            (false, Err(why)) => Err(why),
            (false, Ok(())) => Ok(changed),
        }
    }

    /// Gives each file its bytes back. An error means that the tree is not as before.
    fn restore(&self) -> Result<(), String> {
        const REPAIR: &str = "Next step: look at git status, and take back what is not yours";
        let is_same = |file: &str, text: &str| {
            std::fs::read(self.root.join(file)).is_ok_and(|bytes| bytes == text.as_bytes())
        };
        let (others, own): (Vec<_>, Vec<_>) = self
            .texts
            .iter()
            .filter(|(file, text)| !is_same(file, text))
            .partition(|(file, _)| self.is_of_another(file));
        let failed: Vec<String> = own
            .into_iter()
            .filter_map(|(file, text)| self.write(file, text).err())
            .collect();
        if let Some(why) = failed.first() {
            return Err(format!("a move failed, and {why}. {REPAIR}"));
        }
        if !others.is_empty() {
            let names: Vec<&str> = others.iter().map(|(file, _)| file.as_str()).collect();
            let names = names.join(", ");
            return Err(format!(
                "a move failed, and another program changed {names} during it, so what stands there now stays. {REPAIR}"
            ));
        }
        let now = dirty(self.root)?;
        let mut all = now.keys().chain(self.dirty.keys());
        match all.find(|file| now.get(*file) != self.dirty.get(*file)) {
            Some(file) => Err(format!("a move failed and left {file} changed. {REPAIR}")),
            None => Ok(()),
        }
    }
}

/// The branch that the move is made on.
fn branch(root: &Path) -> Result<String, String> {
    const REPAIR: &str = "Next step: git switch -c <new branch>";
    let failed = |error: GitError| error.0;
    let dirty = git::uncommitted(root).map_err(failed)?;
    if let Some(first) = dirty.first() {
        return Err(format!(
            "{first} is not committed, and a move starts from a clean tree. Next step: commit it or take it back"
        ));
    }
    let Some(branch) = git::branch(root).map_err(failed)? else {
        return Err(format!("HEAD names no branch. {REPAIR}"));
    };
    let is_default = match git::origin_default(root).map_err(failed)? {
        Some(default) => default == branch,
        None => ["main", "master"].contains(&branch.as_str()),
    };
    if is_default {
        return Err(format!(
            "{branch} is the default branch, and a move goes through a request. {REPAIR}"
        ));
    }
    Ok(branch)
}

struct Plan<'a> {
    steps: Vec<Step<'a>>,
    lines: Vec<String>,
    /// Each known fault that no step repairs, with its version, the one it moves to and its line.
    faults: Vec<(&'a Held, Option<String>, String)>,
    /// Actions and SDKs that are due while packages move.
    others: BTreeMap<Kind, BTreeSet<&'a str>>,
    /// If a version in use can have a known fault, and it is not known what repairs it.
    is_open: bool,
}

fn plan<'a>(
    order: &Order,
    here: &'a Found,
    names: &'a BTreeMap<String, Result<Known, String>>,
    (holds, ages, read): (&holds::Holds, &Ages<'_>, u64),
) -> Result<Plan<'a>, String> {
    let word = order.kind.word();
    let is_there = |name: &String| {
        here.held
            .iter()
            .any(|one| one.kind == order.kind && one.name == *name)
    };
    if let Some(name) = order.names.iter().find(|name| !is_there(name)) {
        let is_sdk = |one: &Held| one.kind == Kind::Sdk && one.name == *name;
        if here.held.iter().any(is_sdk) {
            return Err(format!(
                "{name} is an SDK, and it moves apart from the packages. Next step: hard-eng versions move {name}"
            ));
        }
        return Err(format!("no {word} {name} is in use here, so nothing moves"));
    }
    let now = now()?;
    let mut steps: BTreeMap<(&str, &str, String), Step<'a>> = BTreeMap::new();
    let mut lines = BTreeSet::new();
    let mut faults = Vec::new();
    let mut others: BTreeMap<Kind, BTreeSet<&str>> = BTreeMap::new();
    let mut is_open = false;
    for held in &here.held {
        let is_named = order.names.contains(&held.name);
        let is_asked = held.kind == order.kind && (is_named || order.names.is_empty());
        let known = match names.get(&held.key()) {
            Some(Ok(known)) => known,
            Some(Err(why)) if is_asked => {
                lines.insert(format!("not known {}: {why}", held.key()));
                continue;
            }
            None if is_asked => {
                let repair = order.asked.repair();
                lines.insert(format!(
                    "not known {}: the last refresh did not ask for it. {repair}",
                    held.key()
                ));
                continue;
            }
            _ => continue,
        };
        let judged = holds.judge(held, known, (ages, read));
        if let Some(kept) = judged.kept.filter(|_| is_asked && judged.fault.is_some()) {
            let to = match &judged.verdict {
                Verdict::Due { to, .. } => Some(to.clone()),
                _ => None,
            };
            faults.push((held, to, left(held, kept)));
        }
        let to = match &judged.verdict {
            Verdict::Due { to, .. } | Verdict::Fault { to, .. } => to.clone(),
            _ => {
                let is_unknown = matches!(judged.verdict, Verdict::NotKnown(_));
                is_open |= is_asked && is_unknown && known.faults.contains_key(&held.version);
                if is_asked && (is_named || is_unknown) {
                    lines.insert(stays(held, judged, known));
                }
                continue;
            }
        };
        if held.kind != order.kind {
            if matches!(held.kind, Kind::Action | Kind::Sdk) {
                others.entry(held.kind).or_default().insert(&held.name);
            }
            continue;
        }
        if !order.names.is_empty() && !is_named {
            continue;
        }
        let folder = match &held.from {
            From::Bun { folder, .. } => folder,
            From::Host { .. } | From::Tool(_) | From::Pub(_) | From::Sdk => "",
        };
        let released = known.releases.get(&to).copied().flatten();
        let age = ages.whole(held);
        let is_young = released.is_none_or(|released| released.saturating_add(age) > now);
        let commit = known.commits.get(&to).map(String::as_str);
        steps
            .entry((folder, &held.name, to.clone()))
            .or_insert_with(|| Step {
                folder,
                name: &held.name,
                to,
                commit,
                age,
                is_young,
                held: Vec::new(),
            })
            .held
            .push(held);
    }
    let mut steps: Vec<Step> = steps.into_values().collect();
    // The highest release of a name goes first, so that the place of a lower one is the only one left for its own step.
    steps.sort_by_cached_key(|step| {
        let to = super::rule::order(&step.to);
        (step.folder, step.name, std::cmp::Reverse(to))
    });
    Ok(Plan {
        steps,
        lines: lines.into_iter().collect(),
        faults,
        others,
        is_open,
    })
}

pub(super) fn run(order: &Order) -> Result<Said, String> {
    let root = order
        .asked
        .root
        .canonicalize()
        .map_err(|error| format!("the project folder cannot be read: {error}"))?;
    let branch = branch(&root)?;
    let copy = stored(&root, &order.asked)?;
    let here = Tree::present(&root)?.read();
    let order = &order.of(&here);
    let holds = holds::read(&root, copy.read / super::rule::DAY);
    let Plan {
        steps,
        mut lines,
        faults,
        others,
        is_open,
    } = plan(
        order,
        &here,
        &copy.names,
        (&holds, &Ages::read(&root, &here), copy.read),
    )?;
    let mut files = BTreeSet::new();
    let done = match order.kind {
        Kind::Action => move_actions::run(&root, &steps)?,
        Kind::Sdk => {
            let done = move_sdks::run(&root, &steps)?;
            files.extend(done.files);
            lines.extend(done.lines);
            done.whys
        }
        Kind::Package | Kind::Tool | Kind::Dart => move_packages::run(&root, &steps)?,
    };
    // Another package that moved can need the faulty one no more.
    if !faults.is_empty() {
        let now = Tree::present(&root).map(|tree| tree.read().held);
        let stays = |(held, to, line): (&Held, Option<String>, String)| {
            let is_same = |one: &Held| {
                (one.key(), &one.file) == (held.key(), &held.file)
                    && (one.version == held.version || to.as_ref() == Some(&one.version))
            };
            let is_there = now.as_ref().map_or(true, |now| now.iter().any(is_same));
            is_there.then_some(line)
        };
        let stay: BTreeSet<String> = faults.into_iter().filter_map(stays).collect();
        lines.extend(stay);
    }
    let word = order.kind.word();
    if steps.is_empty() {
        let beside = if lines.is_empty() {
            ""
        } else {
            " of those that are known"
        };
        lines.push(format!("hard-eng versions move: no {word}{beside} is due"));
    }
    let mut is_late = is_open;
    for (step, why) in steps.iter().zip(done) {
        match why {
            None => {
                lines.push(format!("moved {}", step.line()));
                files.extend(step.held.iter().map(|one| one.file.clone()));
                if order.kind == Kind::Package {
                    files.insert(move_packages::lock(step.folder));
                }
            }
            Some(why) => {
                is_late = true;
                lines.push(format!("cannot move {}:", step.line()));
                lines.extend(why.into_iter().map(|line| format!("  {line}")));
            }
        }
    }
    if !files.is_empty() {
        lines.extend(steps_of_git(order, &branch, &files));
    }
    for (kind, names) in others {
        let (word, are) = match names.len() {
            1 => (format!("1 {}", kind.word()), "is"),
            count => (format!("{count} {}s", kind.word()), "are"),
        };
        let what = if kind == Kind::Action {
            "--actions".to_owned()
        } else {
            Vec::from_iter(names).join(" ")
        };
        lines.push(format!(
            "{word} {are} due too. Next step on a branch of its own: hard-eng versions move {what}"
        ));
    }
    Ok(Said { lines, is_late })
}

fn steps_of_git(order: &Order, branch: &str, files: &BTreeSet<String>) -> Vec<String> {
    let at = |program: &str, flag: &str| {
        if order.asked.root == Path::new(".") {
            program.to_owned()
        } else {
            format!("{program} {flag} {}", shell_word(&order.asked.root))
        }
    };
    let git = at("git", "-C");
    let named: Vec<String> = files
        .iter()
        .map(|file| shell_word(Path::new(file)))
        .collect();
    let mut lines = vec!["Nothing is committed. Next steps:".to_owned()];
    if order.kind == Kind::Package {
        let folders = files.iter().filter_map(|file| folder_of_lock(file));
        for folder in folders {
            let folder = order.asked.root.join(folder);
            let place = if folder.as_path() == Path::new(".") || folder.as_os_str().is_empty() {
                String::new()
            } else {
                format!(" --cwd {}", shell_word(&folder))
            };
            lines.push(format!(
                "  bun install --frozen-lockfile --ignore-scripts{place}"
            ));
        }
    }
    if order.kind == Kind::Sdk {
        lines.push(
            "  get the new SDK on this machine, and run its pub get in each package. When `hard-eng version-only` then says no, the request needs a plan".to_owned(),
        );
    }
    lines.extend([
        format!("  {git} diff"),
        format!("  {git} add -- {}", named.join(" ")),
        format!("  {git} commit -m 'Move versions'"),
        format!("  {git} push -u origin {}", shell_word(Path::new(branch))),
        "  open the request with your own sign-in, so that its checks start".to_owned(),
    ]);
    let what = match order.kind {
        Kind::Action => "packages",
        Kind::Sdk => "packages that pub get does not move by itself",
        _ => return lines,
    };
    lines.push(format!(
        "Keep {what} out of this request: decide keeps a change of a workflow for a person"
    ));
    lines
}
