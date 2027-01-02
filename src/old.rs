//! The findings that a project had at its start with this program, and how many of them the next
//! request must clear.

mod first;
mod gate;
mod others;
mod renew;
mod set;

use crate::debt::{self, Cohort, Estimate, Fault, Inputs, Kind, Row};
use crate::git::{self, TreeHasher, shell_word, short};
use crate::install::pin::LOCK;
use crate::pin;
use crate::small_change::{parts, small};
use crate::version_only::{self, Answer};
use crate::whole::some;
use crate::work::{CheckError, io};
use others::Others;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) use first::FILE;
pub(crate) use gate::{checked, is_asked, runs_whole};
pub(crate) use renew::{Fate, Judged, fitting, judge, to_write, wanted, with_aside};
pub(crate) use set::{Place, Set};
use set::{Stored, stored, stored_but_types, stored_of};

pub(crate) const USAGE: &str = "usage: hard-eng old --base <commit> [--root <dir>] [--kind ordinary|small|version-only|hotfix] | old start [--root <dir>] | old count --base <commit> [--root <dir>]";
const TOLD: usize = 20;
const NO_RUN: &str = "no finished run of hard-eng whole is stored for";
const NO_TYPES: &str =
    "js-types did not judge all of the base commit, because its type settings are refused";
const NONE_LEFT: &str = "No old finding is left";
const VERSION_ONLY: &str = "version-only";
const SMALL: &str = "small";
const HOTFIX: &str = "hotfix";
/// The begin of the name of a branch that repairs the live version. The host lets it into the
/// branch of a release.
pub(crate) const HOTFIX_BRANCH: &str = "hotfix/";
/// More than this is no urgent repair.
const HOTFIX_FILES: usize = 6;
const HOTFIX_LINES: usize = 200;
const KINDS: [(&str, Kind); 4] = [
    ("ordinary", Kind::Ordinary),
    (SMALL, Kind::Small),
    (VERSION_ONLY, Kind::VersionOnly),
    (HOTFIX, Kind::Hotfix),
];

enum Act {
    Start,
    Count,
    Tell,
}

struct Asked {
    act: Act,
    root: PathBuf,
    base: String,
    /// None when the program finds the kind by itself.
    kind: Option<&'static str>,
    /// The caller is `hard-eng check`, which judges the findings of the change itself.
    is_check: bool,
    /// The new version of the program cannot judge the base commit, so no first count may rise.
    is_base_unjudged: bool,
}

/// The lines for the person, and whether nothing must go.
struct Said {
    lines: Vec<String>,
    is_free: bool,
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let Some(asked) = parse(words) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if let Err(why) = claimed(&asked) {
        eprintln!("hard-eng: {why}");
        return ExitCode::from(2);
    }
    let said = asked
        .root
        .canonicalize()
        .map_err(io)
        .and_then(|root| match asked.act {
            Act::Start => start(&root, &asked),
            Act::Count => count(&root, &asked),
            Act::Tell => tell(&root, &asked),
        });
    match said {
        Ok(said) => {
            for line in said.lines {
                println!("{line}");
            }
            if said.is_free {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("hard-eng: {error}");
            ExitCode::FAILURE
        }
    }
}

/// A caller cannot give a change the kind `version-only` by the word alone.
fn claimed(asked: &Asked) -> Result<(), String> {
    if asked.kind != Some(VERSION_ONLY) {
        return Ok(());
    }
    let root = asked
        .root
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let from = git::compared(&root, &asked.base).map_err(|error| error.0)?;
    if pin::is_moved(&root, &from.from) == Ok(true) {
        return Ok(());
    }
    match version_only::of_work(&root, &asked.base).map_err(|error| error.0)? {
        Answer::Yes(_) => Ok(()),
        Answer::No { file, why } => Err(crate::plain::one_line(&format!(
            "this change is not of the kind {VERSION_ONLY}: {file} {why}"
        ))),
    }
}

fn parse(words: &[&str]) -> Option<Asked> {
    let (act, words) = match words {
        ["start", rest @ ..] => (Act::Start, rest),
        ["count", rest @ ..] => (Act::Count, rest),
        rest => (Act::Tell, rest),
    };
    let (mut root, mut base, mut kind) = (None, None, None);
    let (pairs, []) = words.as_chunks::<2>() else {
        return None;
    };
    for [flag, value] in pairs {
        let slot = match (*flag, &act) {
            ("--root", _) => &mut root,
            ("--base", Act::Count | Act::Tell) => &mut base,
            ("--kind", Act::Tell) => &mut kind,
            _ => return None,
        };
        if slot.replace(*value).is_some() {
            return None;
        }
    }
    let kind = match kind {
        Some(kind) => Some(KINDS.iter().find(|(name, _)| *name == kind)?.0),
        None => None,
    };
    if base.is_none() && !matches!(act, Act::Start) {
        return None;
    }
    Some(Asked {
        act,
        root: PathBuf::from(root.unwrap_or(".")),
        base: base.unwrap_or_default().to_owned(),
        kind,
        is_check: false,
        is_base_unjudged: false,
    })
}

impl Asked {
    /// The kind that the caller names, or else the one that the changed files show.
    fn kind(
        &self,
        root: &Path,
        base: &str,
        tree: &str,
        lines: &mut Vec<String>,
    ) -> Result<(&'static str, Kind), CheckError> {
        if let Some(found) = KINDS.iter().find(|(name, _)| Some(*name) == self.kind) {
            return Ok(*found);
        }
        let edits = git::edits_between(root, base, tree)?;
        let own = git::prefix(root)?;
        if !edits.is_empty() && !edits.iter().any(|edit| edit.path.starts_with(&own)) {
            lines.push(format!(
                "the kind is {SMALL}, because this change touches no file of this project"
            ));
            return Ok((SMALL, Kind::Small));
        }
        // With no changed file the caller asks what the next request owes, and a check has no request.
        let is_asked = self.is_check || !edits.is_empty();
        // The first counts are no work of the change, and each other look at them stays strict.
        let counts = format!("{own}{FILE}");
        let work: Vec<_> = edits
            .iter()
            .filter(|edit| edit.path != counts)
            .cloned()
            .collect();
        let work = if work.is_empty() { edits.clone() } else { work };
        if let Some(why) = small(&work, &parts(root, tree, &work)?).filter(|_| is_asked) {
            lines.push(format!("the kind is {SMALL}, because this is {why}"));
            return Ok((SMALL, Kind::Small));
        }
        if let Some((is_hotfix, line)) = hotfix(root, &work)?.filter(|_| is_asked) {
            lines.push(line);
            if is_hotfix {
                return Ok((HOTFIX, Kind::Hotfix));
            }
        }
        let Answer::Yes(moves) = version_only::between(root, edits, base, tree)? else {
            return Ok(("ordinary", Kind::Ordinary));
        };
        lines.push(format!(
            "the kind is {VERSION_ONLY}, because this change only moves versions ({})",
            some(len(&moves), "move")
        ));
        Ok((VERSION_ONLY, Kind::VersionOnly))
    }

    fn of_check(root: &Path, base: &str) -> Asked {
        Asked {
            act: Act::Tell,
            root: root.to_owned(),
            base: base.to_owned(),
            kind: None,
            is_check: true,
            is_base_unjudged: false,
        }
    }

    fn count_step(&self) -> String {
        format!(
            "hard-eng old count{}{}",
            self.base_flag(),
            git::root_flag(&self.root)
        )
    }

    fn base_flag(&self) -> String {
        format!(" --base {}", shell_word(Path::new(&self.base)))
    }
}

/// If a branch named `hotfix/...` is small enough to be one, and the line that says so. Its size
/// must not grow by the repair of old findings, so the next request owes them.
fn hotfix(root: &Path, edits: &[git::Edit]) -> Result<Option<(bool, String)>, CheckError> {
    let named = crate::origin::request_branch(|name| std::env::var(name).ok());
    let branch = named.map_or_else(|| git::branch(root), |named| Ok(Some(named)))?;
    let Some(branch) = branch.filter(|name| name.starts_with(HOTFIX_BRANCH)) else {
        return Ok(None);
    };
    let lines = edits.iter().filter_map(|edit| edit.lines);
    let lines: usize = lines.map(|(added, removed)| added + removed).sum();
    let files = edits.len();
    let size = format!("{files} files, {lines} lines");
    let branch = crate::plain::one_line(&branch);
    let is_hotfix = files <= HOTFIX_FILES && lines <= HOTFIX_LINES;
    let line = if is_hotfix {
        format!(
            "the kind is {HOTFIX}, because the branch is {branch} and the change is small enough for one ({size})"
        )
    } else {
        format!(
            "the branch is {branch}, but a {HOTFIX} has at most {HOTFIX_FILES} files and {HOTFIX_LINES} lines, and this change has {size}. So it owes as each other request"
        )
    };
    Ok(Some((is_hotfix, line)))
}

fn asked_kind_owes(root: &Path, asked: &Asked, base: &str, tree: &str) -> Result<bool, CheckError> {
    let (_, kind) = asked.kind(root, base, tree, &mut Vec::new())?;
    Ok(kind.owes())
}

fn refused(of: &str, why: &str) -> CheckError {
    CheckError(format!("{FILE}{of} cannot be read: {why}"))
}

fn is_there(root: &Path) -> bool {
    fs::symlink_metadata(root.join(FILE)).is_ok()
}

/// The first counts in the present files, or none when there is no such file.
fn here(root: &Path) -> Result<Option<Vec<Cohort>>, CheckError> {
    if !is_there(root) {
        return Ok(None);
    }
    let bytes = git::read_project_file(root, FILE)
        .ok_or_else(|| refused("", "it is not a regular file"))?;
    first::read(&bytes)
        .map(Some)
        .map_err(|why| refused("", &why))
}

fn at(root: &Path, commit: &str) -> Result<Option<Vec<Cohort>>, CheckError> {
    let Some(bytes) = git::file_at(root, commit, FILE)? else {
        return Ok(None);
    };
    first::read(&bytes)
        .map(Some)
        .map_err(|why| refused(" of the base commit", &why))
}

/// Where the first counts of the base commit are.
enum Start {
    Here(Vec<Cohort>),
    /// The project was in another folder, such as `apps/shop/`.
    Moved(String, Vec<Cohort>),
    /// Only a later commit of the base holds them.
    Later,
    None,
}

/// A moved project folder is no way to get new first counts. `now` is the tree or commit of now.
fn started(root: &Path, base: &str, tip: &str, now: &str) -> Result<Start, CheckError> {
    if let Some(cohorts) = at(root, base)? {
        return Ok(Start::Here(cohorts));
    }
    if tip != base && at(root, tip)?.is_some() {
        return Ok(Start::Later);
    }
    let top = git::repository(root)?;
    let Some(place) = moved_from(&top, &git::prefix(root)?, base, now)? else {
        return Ok(Start::None);
    };
    let file = format!("{place}{FILE}");
    // A folder that still has the file is a project of its own.
    if git::file_at(&top, now, &file)?.is_some() {
        return Ok(Start::None);
    }
    let Some(bytes) = git::file_at(&top, base, &file)? else {
        return Ok(Start::None);
    };
    let cohorts = first::read(&bytes).map_err(|why| {
        let file = crate::plain::one_line(&file);
        CheckError(format!("{file} of the base commit cannot be read: {why}"))
    })?;
    Ok(Start::Moved(place, cohorts))
}

/// The files of the base commit by their object, to find those that stand in more than one project.
struct Twins(BTreeMap<String, Vec<String>>);

impl Twins {
    fn read(top: &Path, base: &str) -> Result<(BTreeMap<String, String>, Twins), CheckError> {
        let objects = git::objects_at(top, base)?;
        let mut same: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (path, object) in &objects {
            same.entry(object.clone()).or_default().push(path.clone());
        }
        Ok((objects, Twins(same)))
    }

    /// The folders that hold this content at the path `below` them.
    fn places(&self, object: Option<&String>, below: &str) -> BTreeSet<&str> {
        let files = object.and_then(|object| self.0.get(object));
        let places = files.into_iter().flatten();
        places
            .filter_map(|file| file.strip_suffix(below))
            .filter(|place| place.is_empty() || place.ends_with('/'))
            .collect()
    }
}

/// The folder that gave more than half of the files of this one, when the base commit does not
/// have this one. The top folder is never such a folder. Git takes any one of the projects that
/// hold the same content at the same path, so such a file tells nothing and does not count.
fn moved_from(top: &Path, here: &str, base: &str, now: &str) -> Result<Option<String>, CheckError> {
    if here.is_empty() || !git::files_at(top, base, here)?.is_empty() {
        return Ok(None);
    }
    let files = git::files_at(top, now, here)?;
    let wanted = files.iter().map(String::as_str).collect();
    let renamed = git::renamed(top, base, now, &wanted)?;
    if renamed.is_empty() {
        return Ok(None);
    }
    let (objects, twins) = Twins::read(top, base)?;
    let present = git::objects_at(top, now)?;
    let mut given: BTreeMap<&str, usize> = BTreeMap::new();
    let mut shared = BTreeSet::new();
    let mut left = 0;
    for file in &files {
        let Some(below) = file.strip_prefix(here) else {
            continue;
        };
        let from = renamed.get(file).map(|(from, _)| from);
        let object = from.map_or_else(|| present.get(file), |from| objects.get(from));
        let places = twins.places(object, below);
        if places.len() > 1 {
            shared.extend(places.into_iter().filter(|place| !place.is_empty()));
            continue;
        }
        left += 1;
        let place = from.and_then(|from| from.strip_suffix(below));
        if let Some(place) = place.filter(|place| place.ends_with('/')) {
            *given.entry(place).or_default() += 1;
        }
    }
    let most = given.iter().find(|(_, count)| **count * 2 > left);
    if let Some((place, _)) = most {
        return Ok(Some((*place).to_owned()));
    }
    if left == 0 {
        given.extend(shared.into_iter().map(|place| (place, 0)));
    }
    if given.len() < 2 {
        return Ok(None);
    }
    let places: Vec<String> = given
        .keys()
        .map(|place| crate::plain::one_line(place))
        .collect();
    Err(CheckError(format!(
        "it is not clear from which folder this project moved, because more than one gave files and none gave more than half: {}. Next step: move each project folder in a request of its own",
        places.join(", ")
    )))
}

fn counted_once_more(cohorts: &[Cohort]) -> Vec<Cohort> {
    let raised = cohorts.iter().map(|one| Cohort {
        counted: Kind::Ordinary.counted_after(one.counted),
        ..one.clone()
    });
    raised.collect()
}

/// The first counts of the present files before their last request, when they hold at least one
/// request more than those of the base commit. A release brings several requests at once, and one
/// that also moves the version can bring a rule that no request has counted yet.
fn before_last(cohorts: &[Cohort], present: &[Cohort], is_renewed: bool) -> Option<Vec<Cohort>> {
    let is_one = |(old, new): (&Cohort, &Cohort)| (&old.rule, old.first) == (&new.rule, new.first);
    let pairs = || cohorts.iter().zip(present);
    let mut raised = pairs().map(|(old, new)| new.counted > old.counted);
    let is_raised = if is_renewed {
        raised.any(|is_raised| is_raised) && pairs().all(|(old, new)| new.counted >= old.counted)
    } else {
        raised.all(|is_raised| is_raised)
    };
    let is_same = cohorts.len() == present.len() && pairs().all(is_one);
    let before = pairs().map(|(old, new)| {
        if new.counted > old.counted {
            before_last_of(new)
        } else {
            new.clone()
        }
    });
    (is_same && is_raised).then(|| before.collect())
}

/// The first counts of the base commit, or the lower ones of the present files. A lower one allows less at each later
/// request, and 0 allows nothing. So a branch can bring its file down to what the branch that it is released into held.
/// An entry stays, because without one nobody asks for a finding that comes back.
fn lowered(cohorts: Vec<Cohort>, present: Option<&[Cohort]>) -> Vec<Cohort> {
    let first = |one: &Cohort| {
        let now = present?.iter().find(|now| now.rule == one.rule)?;
        Some(one.first.min(now.first))
    };
    let lower = |one: Cohort| Cohort {
        first: first(&one).unwrap_or(one.first),
        ..one
    };
    cohorts.into_iter().map(lower).collect()
}

/// An entry with first 0 for a rule that the base file does not hold allows nothing. So it is set aside before the
/// present file is compared with that file. Gives the other entries, and those set aside.
fn set_aside(base: &[Cohort], present: &[Cohort]) -> (Vec<Cohort>, Vec<Cohort>) {
    let is_compared = |now: &Cohort| now.first > 0 || base.iter().any(|one| one.rule == now.rule);
    present.iter().cloned().partition(is_compared)
}

/// What the file of a branch must say before its release can pass: each first count that is above `given`, with the count
/// to write. No command of the release can do it, because the branch asks for its own file again. A rule with the first
/// count of the `base` file, with or without requests counted on it, was changed by nobody, so the branch has nothing to
/// write for it.
fn to_lower(base: &[Cohort], given: &[Cohort], present: &[Cohort]) -> Vec<String> {
    let is_of_base = |now: &Cohort| {
        let mut all = base.iter();
        all.any(|one| {
            (&one.rule, one.first) == (&now.rule, now.first) && now.counted >= one.counted
        })
    };
    let lower = present.iter().filter(|now| !is_of_base(now));
    let lower = lower.filter_map(|now| {
        let of_given = given.iter().find(|one| one.rule == now.rule);
        let first = of_given.map_or(0, |one| one.first);
        let rule = crate::plain::one_line(&now.rule);
        (now.first > first).then(|| format!("{rule}: first {first}"))
    });
    let lower: Vec<String> = lower.collect();
    let head = format!(
        "If this request releases a branch, write these lower counts into {FILE} of that branch first, in a request of its own. It clears what is above them. An ordinary request clears its own share too and is counted with hard-eng old count:"
    );
    let head = (!lower.is_empty()).then_some(head);
    head.into_iter().chain(lower).collect()
}

/// If the present file is that of the base commit.
pub(crate) fn is_of_base(base: &[Cohort], present: &[Cohort]) -> bool {
    set_aside(base, present).0 == base
}

fn before_last_of(one: &Cohort) -> Cohort {
    Cohort {
        counted: one.counted.saturating_sub(1),
        ..one.clone()
    }
}

/// The first counts of the base commit and those of the present files.
pub(crate) struct Ground {
    pub(crate) base: Vec<Cohort>,
    pub(crate) present: Option<Vec<Cohort>>,
}

pub(crate) fn ground(root: &Path, base: &str, tip: &str) -> Result<Ground, CheckError> {
    if tip != base && at(root, base)?.is_none() && at(root, tip)?.is_some() {
        return Err(CheckError(later(tip)));
    }
    Ok(Ground {
        base: at(root, base)?.unwrap_or_default(),
        present: here(root)?,
    })
}

/// What a run over the whole project knows.
pub(crate) enum Found<'a> {
    All(&'a Set),
    /// Only js-types did not judge all of it, because the project refuses to be compiled as it is.
    AllButTypes(&'a Set),
    Part,
}

/// Enough to ask if a first count is that of the base commit: a finding of js-types that is not
/// known there only makes the answer stricter.
pub(crate) fn is_ground_known(root: &Path, tree: &str) -> Result<bool, CheckError> {
    let but_types = || stored_but_types(&git::prefix(root)?, tree);
    Ok(known(root, tree)?.is_some() || but_types()?.is_some())
}

/// The findings of the last finished run of this program over this tree.
pub(crate) fn known(root: &Path, tree: &str) -> Result<Option<Set>, CheckError> {
    Ok(match stored(root, tree)? {
        Stored::Set(set) => Some(set),
        Stored::None | Stored::Damaged(_) => None,
    })
}

/// Writes the first counts of a moved version in place of those of the base commit.
pub(crate) fn renew(root: &Path, cohorts: &[Cohort]) -> Result<(), CheckError> {
    if git::is_ignored(root, Path::new(FILE))? {
        return Err(CheckError(format!(
            "nothing is written, because Git ignores {FILE}"
        )));
    }
    write(root, cohorts, false).map(|_| ())
}

/// Writes the file. The stored findings of the files before it are also those of the files with
/// it, because no job judges this file, and Git shows that nothing else differs.
fn write(root: &Path, cohorts: &[Cohort], is_new: bool) -> Result<bool, CheckError> {
    let text = first::text(cohorts).map_err(CheckError)?;
    let hasher = TreeHasher::new(root);
    let before = hasher.hash()?;
    fs::OpenOptions::new()
        .write(true)
        .create_new(is_new)
        .create(true)
        .truncate(true)
        .open(root.join(FILE))
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(io)?;
    let after = hasher.hash()?;
    let Stored::Set(set) = stored(root, &before)? else {
        return Ok(false);
    };
    let only = [format!("{}{FILE}", git::prefix(root)?)];
    let differs = git::changed_between(root, &before, &after, "")?;
    if differs.is_empty() || differs == only {
        set.save(root, &after)?;
        return Ok(true);
    }
    Ok(false)
}

fn start(root: &Path, asked: &Asked) -> Result<Said, CheckError> {
    let flag = git::root_flag(&asked.root);
    let refuse = |why: String| Err(CheckError(format!("no first count is written, {why}")));
    if is_there(root) {
        return refuse(format!(
            "because {FILE} is there already, and old start raises no first count"
        ));
    }
    if git::file_at(root, "HEAD", FILE)?.is_some() {
        return refuse(format!(
            "because the last commit holds {FILE}, and old start raises no first count. Next step: git checkout HEAD -- {FILE}"
        ));
    }
    if git::is_ignored(root, Path::new(FILE))? {
        return refuse(format!("because Git ignores {FILE}"));
    }
    let set = match stored(root, &TreeHasher::new(root).hash()?)? {
        Stored::Set(set) => set,
        Stored::None => {
            return refuse(format!(
                "because {NO_RUN} the present files. Next step: hard-eng whole{flag}, and repair each line that starts with stopped"
            ));
        }
        Stored::Damaged(why) => {
            return refuse(format!(
                "because the stored run is damaged ({why}). Next step: hard-eng whole{flag}"
            ));
        }
    };
    let cohorts: Vec<Cohort> = set
        .counts()
        .into_iter()
        .filter(|(rule, _)| first::never(rule).is_none())
        .map(|(rule, first)| Cohort {
            rule,
            first,
            counted: 0,
        })
        .collect();
    let mut lines = Vec::new();
    if cohorts.is_empty() {
        lines.push(format!(
            "hard-eng old: no finding is old, so no {FILE} is written"
        ));
    } else {
        write(root, &cohorts, true)?;
        let sum: u64 = cohorts.iter().map(|one| one.first).sum();
        lines.push(format!(
            "hard-eng old: {FILE} is written, and {} of {} count as old",
            some(sum, "finding"),
            some(len(&cohorts), "rule")
        ));
    }
    let never = set.told(|rule| first::never(rule).is_some());
    let is_free = never.is_empty();
    if !is_free {
        lines.push("a finding of the jobs secrets and switch-offs-added is never old:".into());
        lines.extend(cut(never));
    }
    lines.push(match (is_free, cohorts.is_empty()) {
        (true, true) => "Next step: none".into(),
        (false, true) => "Next step: clear the findings above".into(),
        (true, false) => format!("Next step: commit {FILE}"),
        (false, false) => format!("Next step: commit {FILE}, and clear the findings above"),
    });
    Ok(Said { lines, is_free })
}

fn len<T>(all: &[T]) -> u64 {
    u64::try_from(all.len()).unwrap_or(u64::MAX)
}

/// At most the first findings, and how many more there are.
fn cut(mut told: Vec<String>) -> Vec<String> {
    let more = told.len().saturating_sub(TOLD);
    if more > 0 {
        told.drain(TOLD..);
        told.push(format!("and {more} more"));
    }
    told.into_iter().map(|line| format!("  {line}")).collect()
}

fn count(root: &Path, asked: &Asked) -> Result<Said, CheckError> {
    let git::Compared {
        asked: tip, from, ..
    } = git::compared(root, &asked.base)?;
    let tree = TreeHasher::new(root).hash()?;
    let why = match started(root, &from, &tip, &tree)? {
        Start::Here(cohorts) | Start::Moved(_, cohorts) => Ok(cohorts),
        Start::Later => Err(later(&tip)),
        Start::None => Err(format!("the base commit holds no {FILE}")),
    };
    let cohorts = why.map_err(|why| CheckError(format!("nothing is counted, because {why}")))?;
    if is_there(root) && !git::is_project_file(root, FILE) {
        return Err(refused("", "it is not a regular file"));
    }
    let present = here(root);
    let is_read = present.is_ok();
    let present = present.ok().flatten().unwrap_or_default();
    let (kept, aside) = set_aside(&cohorts, &present);
    let cohorts = match renewal(root, &from, &cohorts, asked)? {
        Renewal::Known(judged, _) if is_read => fitting(&judged, &present).unwrap_or(cohorts),
        Renewal::None => lowered(cohorts, Some(&present)),
        _ => cohorts,
    };
    let mut lines = Vec::new();
    let kind = asked.kind(root, &from, &tree, &mut lines)?.0;
    if kind == SMALL || kind == HOTFIX {
        let is_right = kept == cohorts || before_last(&cohorts, &kept, false).is_some();
        let (what, next) = if is_right {
            ("stays as it is", "none".to_owned())
        } else {
            write(root, &with_aside(cohorts, &aside), false)?;
            (
                "is written again from the base commit",
                format!("commit {FILE}"),
            )
        };
        lines.push(format!(
            "A request of the kind {kind} owes nothing, so it is not counted, and {FILE} {what}"
        ));
        lines.push(format!("Next step: {next}"));
        return Ok(Said {
            lines,
            is_free: true,
        });
    }
    let raised = with_aside(counted_once_more(&cohorts), &aside);
    let is_known = write(root, &raised, false)?;
    let mut lines = vec![format!(
        "hard-eng old: {FILE} counts this request, one more than the base commit {}",
        short(&from)
    )];
    lines.push(if is_known {
        format!("Next step: commit {FILE}")
    } else {
        format!("Next step: hard-eng whole{}", git::root_flag(&asked.root))
    });
    Ok(Said {
        lines,
        is_free: true,
    })
}

/// What a moved program means for the first counts.
enum Renewal {
    /// The program stays, so the first counts of the base commit hold.
    None,
    /// What this version gives, and the command that writes it.
    Known(Vec<Judged>, String),
    NotKnown(Vec<String>),
}

/// A first count rises only here: the lock names this program, the lock of the base commit names
/// another one, and a finished run of this program over the base commit is stored.
fn renewal(
    root: &Path,
    base: &str,
    cohorts: &[Cohort],
    asked: &Asked,
) -> Result<Renewal, CheckError> {
    match pin::is_moved(root, base) {
        Ok(false) => return Ok(Renewal::None),
        Ok(true) => {}
        Err(why) => return Ok(Renewal::NotKnown(vec![why])),
    }
    let step = pin::step(&asked.base, &git::root_flag(&asked.root));
    let (of_base, step) = match known(root, &git::tree_of(root, base)?)? {
        Some(set) => (set, step),
        None if asked.is_base_unjudged => (
            Set::default(),
            format!("take {FILE} from the base commit {}", short(base)),
        ),
        None => return Ok(Renewal::NotKnown(moved_and_not_known(&step))),
    };
    let of_present = known(root, &TreeHasher::new(root).hash()?)?;
    let judged = judge(cohorts, &of_base, of_present.as_ref()).map_err(CheckError)?;
    Ok(Renewal::Known(judged, step))
}

fn moved_and_not_known(step: &str) -> Vec<String> {
    vec![
        format!(
            "{LOCK} moves the program, and it is not known what this version finds on the base commit"
        ),
        format!("Next step: {step}"),
    ]
}

fn not_of_base(count: &str) -> String {
    format!(
        "{FILE} is not that of the base commit, and it does not count one request more. This command writes it from the base commit: {count}"
    )
}

/// A complete set has no finding of a rule that it does not name.
fn estimated(cohorts: &[Cohort], now: &Set) -> Estimate {
    debt::estimate(&Inputs {
        cohorts: cohorts.to_vec(),
        counts: now.counts(),
    })
}

fn must_go(row: &Row) -> u64 {
    row.as_ref().map_or(0, |numbers| numbers.must_go)
}

fn row_text(rule: &str, row: &Row) -> String {
    let said = match row {
        Ok(row) => format!(
            "first {}, counted {}, now {}, allowed {}, must go {}",
            row.first, row.counted, row.now, row.allowed, row.must_go
        ),
        Err(Fault::NoCohort { now }) => match first::never(rule) {
            Some(job) => format!(
                "now {now}, and a finding of the job {job} is never old, so all of them must go"
            ),
            None => format!("now {now}, and it has no first count, so none of them is old"),
        },
        Err(Fault::AboveFirst { first, now }) => {
            let more = now.saturating_sub(*first);
            let verb = if more == 1 { "is" } else { "are" };
            format!(
                "now {now} is above the first count {first}, so at least {} {verb} not old",
                some(more, "finding")
            )
        }
        Err(Fault::TooLarge) => "the first count is too large to take a tenth of it".into(),
    };
    format!("{}: {said}", crate::plain::one_line(rule))
}

/// What the request must clear, as the end of a sentence.
fn dues(estimate: &Estimate) -> (u64, String) {
    let sum = estimate.rows.values().map(must_go).sum();
    let faults = estimate.rows.values().filter(|row| row.is_err()).count();
    let mut said = some(sum, "finding");
    if faults > 0 {
        let count = u64::try_from(faults).unwrap_or(u64::MAX);
        said.push_str(&format!(
            ", and the findings that are not old of {}",
            some(count, "rule")
        ));
    }
    (sum, said)
}

fn later(tip: &str) -> String {
    format!(
        "{FILE} came with a later commit of the base, up to {}. Next step: bring the branch up to date",
        short(tip)
    )
}

/// The commands that store a run for the base commit. `place` is the folder of the project in it.
fn make_base(asked: &Asked, base: &str, place: &str) -> Vec<String> {
    let folder = git::temp_dir().join(format!("hard-eng-{}", short(base)));
    let git = if asked.root == Path::new(".") {
        "git".to_owned()
    } else {
        format!("git -C {}", shell_word(&asked.root))
    };
    let project = folder.join(place);
    let project = project.components().collect::<PathBuf>();
    let folder = shell_word(&folder);
    vec![
        "These commands store one. When the project has packages, install them in that folder before the second one:".into(),
        format!("  {git} worktree add --detach {folder} {}", short(base)),
        format!("  hard-eng whole --root {}", shell_word(&project)),
        format!("  {git} worktree remove {folder}"),
    ]
}

/// A request that brings the first counts may count no finding that the base commit does not have,
/// and may bring no finding that they do not hold.
fn brought(present: &[Cohort], of_base: Option<&Set>, now: Stored, asked: &Asked) -> Said {
    let flag = git::root_flag(&asked.root);
    let mut lines = Vec::new();
    let mut next = None;
    if let Some(set) = of_base {
        let counts = set.counts();
        for one in present {
            let held = counts.get(&one.rule).copied().unwrap_or(0);
            let rule = crate::plain::one_line(&one.rule);
            if one.first > held {
                lines.push(format!(
                    "{rule}: the first count is {}, and the base commit holds {held}",
                    one.first
                ));
            }
        }
        if !lines.is_empty() {
            next = Some(format!(
                "Next step: write into {FILE} at most the counts of the base commit, and 0 for a rule with no finding there. A branch that is released can lower its file so in a request of its own first"
            ));
        }
    } else {
        lines.push(format!(
            "This request brings {FILE}. It is not known if each finding in it is old, because that needs the findings of the base commit"
        ));
    }
    match now {
        Stored::Set(set) => {
            let rows = estimated(present, &set).rows;
            let is_not_old = |rule: &str, row: &Row| {
                row.is_err_and(|fault| !asked.is_check || !gate::is_left_to_check(rule, fault))
            };
            let not_old = rows.iter().filter(|(rule, row)| is_not_old(rule, row));
            let not_old: Vec<String> = not_old.map(|(rule, row)| row_text(rule, row)).collect();
            // Each request that counted on another branch, such as before a release, has paid.
            let last: Vec<Cohort> = present
                .iter()
                .filter(|one| one.counted > 0)
                .map(before_last_of)
                .collect();
            let paid = estimated(&last, &set).rows;
            let owed = last.iter().filter_map(|one| paid.get_key_value(&one.rule));
            let owed: Vec<String> = owed
                .filter(|(_, row)| must_go(row) > 0)
                .map(|(rule, row)| row_text(rule, row))
                .collect();
            if !owed.is_empty() {
                lines.extend(owed);
                next.get_or_insert(format!(
                    "Next step: clear what must go, or write counted 0, then hard-eng whole{flag}"
                ));
            }
            if !not_old.is_empty() {
                lines.extend(not_old);
                next.get_or_insert(format!(
                    "Next step: clear the findings that are not old, then hard-eng whole{flag}"
                ));
            }
        }
        none => {
            lines.push(format!(
                "It is not known if this request brings findings that are not old, because {}",
                why(none, "the present files")
            ));
            next.get_or_insert(format!("Next step: hard-eng whole{flag}"));
        }
    }
    let is_free = lines.is_empty();
    if is_free {
        lines.push(format!(
            "This request brings the first counts, so it owes nothing. The base commit holds no {FILE}"
        ));
    }
    lines.extend(next);
    Said { lines, is_free }
}

fn tell(root: &Path, asked: &Asked) -> Result<Said, CheckError> {
    let git::Compared {
        asked: tip,
        from: base,
        ..
    } = git::compared(root, &asked.base)?;
    let flag = git::root_flag(&asked.root);
    let base_tree = git::tree_of(root, &base)?;
    let tree = TreeHasher::new(root).hash()?;
    let start = started(root, &base, &tip, &tree)?;
    let present = here(root)?;
    let place = match &start {
        Start::Moved(place, _) => place.clone(),
        _ => git::prefix(root)?,
    };
    let mut lines = Vec::new();
    // A folder that the base commit does not have held no finding.
    let is_new =
        !place.is_empty() && git::files_at(&git::repository(root)?, &base, &place)?.is_empty();
    let mut found = if is_new {
        Stored::Set(Set::default())
    } else {
        stored_of(&place, &base_tree)?
    };
    // The request that brings the first counts often brings the first good type settings too.
    if matches!(
        (&found, &start, &present),
        (Stored::None, Start::None, Some(_))
    ) && let Some(set) = stored_but_types(&place, &base_tree)?
    {
        lines.push(format!("{NO_TYPES}, so a first count of it can be refused"));
        found = Stored::Set(set);
    }
    let is_without_counts = matches!((&start, &present), (Start::None, None));
    let is_clear =
        is_without_counts && matches!(stored(root, &tree)?, Stored::Set(set) if set.total() == 0);
    let of_base = match found {
        Stored::Set(set) => {
            lines.push(format!(
                "hard-eng old: the base commit {} holds {}",
                short(&base),
                some(set.total(), "finding")
            ));
            Some(set)
        }
        none => {
            lines.push(format!(
                "hard-eng old: the findings of the base commit {} are not known, because {}",
                short(&base),
                why(none, "it")
            ));
            if base_tree != tree && !asked.is_base_unjudged && !is_clear {
                lines.extend(make_base(asked, &base, &place));
            }
            None
        }
    };
    if tip != base {
        lines.push(format!(
            "the branch started from {}, and {} is a later commit of the base. The numbers hold for the start. Bring the branch up to date to see those of the later commit",
            short(&base),
            short(&tip)
        ));
    }
    let cohorts = match (start, &present) {
        (Start::Here(cohorts), _) => cohorts,
        (Start::Moved(place, cohorts), _) => {
            lines.push(format!(
                "{} moved here, so its first counts hold",
                crate::plain::one_line(&format!("{place}{FILE}"))
            ));
            cohorts
        }
        (Start::Later, _) => {
            lines.push(later(&tip));
            return Ok(Said {
                lines,
                is_free: false,
            });
        }
        (Start::None, Some(present)) => {
            let said = brought(present, of_base.as_ref(), stored(root, &tree)?, asked);
            lines.extend(said.lines);
            return Ok(Said {
                lines,
                is_free: said.is_free,
            });
        }
        (Start::None, None) if is_clear => {
            lines.push(format!(
                "now: 0 findings, so nothing is owed and this project needs no {FILE}"
            ));
            return Ok(Said {
                lines,
                is_free: true,
            });
        }
        (Start::None, None) if of_base.as_ref().is_some_and(|set| set.total() == 0) => {
            lines.push(match stored(root, &tree)? {
                Stored::Set(set) => format!(
                    "now: {}. There is no {FILE}, so none of them is old. Next step: clear them, then hard-eng whole{flag}",
                    some(set.total(), "finding")
                ),
                none => format!(
                    "The findings of the present files are not known, because {}. Next step: hard-eng whole{flag}",
                    why(none, "the present files")
                ),
            });
            return Ok(Said {
                lines,
                is_free: false,
            });
        }
        (Start::None, None) => {
            lines.push(format!(
                "There is no {FILE}, so no finding is old. Next step: hard-eng whole{flag}, then hard-eng old start{flag}"
            ));
            return Ok(Said {
                lines,
                is_free: false,
            });
        }
    };
    let of_present = match stored(root, &tree)? {
        Stored::Set(set) => {
            lines.push("now: counted in the present files".into());
            Some(set)
        }
        none => {
            let why = why(none, "the present files");
            lines.push(if of_base.is_some() {
                format!("now: counted in the base commit, because {why}")
            } else {
                format!("now: not known, because {why}")
            });
            None
        }
    };
    if let (Some(base), Some(now)) = (&of_base, &of_present) {
        lines.push(format!(
            "against the base: {} gone, {} new",
            some(base.beyond(now), "finding"),
            now.beyond(base)
        ));
    }
    let renewal = renewal(root, &base, &cohorts, asked)?;
    let (kept, aside) = match &present {
        Some(present) => {
            let (kept, aside) = set_aside(&cohorts, present);
            (Some(kept), aside)
        }
        None => (None, Vec::new()),
    };
    let is_renewed = matches!(renewal, Renewal::Known(..));
    let (named, kind) = if is_renewed && asked.kind.is_none_or(|kind| kind == VERSION_ONLY) {
        lines.push(format!(
            "the kind is {VERSION_ONLY}, because this change moves {}",
            LOCK
        ));
        (VERSION_ONLY, Kind::VersionOnly)
    } else {
        asked.kind(root, &base, &tree, &mut lines)?
    };
    let of_file = cohorts.clone();
    // What this version gives for each rule, which a request can only lower.
    let (cohorts, given) = match renewal {
        Renewal::None => (lowered(cohorts.clone(), present.as_deref()), cohorts),
        Renewal::NotKnown(why) => {
            lines.extend(why);
            return Ok(Said {
                lines,
                is_free: false,
            });
        }
        Renewal::Known(judged, step) => {
            let Some(held) = fitting(&judged, present.as_deref().unwrap_or_default()) else {
                lines.push(format!(
                    "{FILE} is not that of the base commit with what this version finds there"
                ));
                let present = present.as_deref().unwrap_or_default();
                lines.extend(to_lower(&of_file, &wanted(&judged), present));
                lines.push(format!("Next step: {step}"));
                return Ok(Said {
                    lines,
                    is_free: false,
                });
            };
            let not_known: Vec<String> = judged
                .iter()
                .filter(|one| asked.is_base_unjudged && !gate::grows(&one.rule))
                .filter(|one| one.beyond() > 0)
                .map(|one| {
                    format!(
                        "{}: it is not known if this is old in the present files: {}",
                        crate::plain::one_line(&one.rule),
                        some(one.beyond(), "finding")
                    )
                })
                .collect();
            if !not_known.is_empty() {
                lines.extend(not_known);
                lines.push(format!("Next step: clear these findings too, or first repair what stops the run over the base commit in a request that does not move {LOCK}"));
                return Ok(Said {
                    lines,
                    is_free: false,
                });
            }
            (held, wanted(&judged))
        }
    };
    let is_lower = |one: &&Cohort| {
        let of_version = given.iter().find(|given| given.rule == one.rule);
        of_version.is_some_and(|given| one.first < given.first)
    };
    let brought_down: BTreeSet<String> = cohorts
        .iter()
        .filter(is_lower)
        .chain(&aside)
        .map(|one| one.rule.clone())
        .collect();
    let is_same = kept.as_ref() == Some(&cohorts);
    let raised = kept
        .as_deref()
        .and_then(|present| before_last(&cohorts, present, is_renewed));
    // A rule that no request counted since the base commit has nothing to pay here.
    let counted: BTreeSet<String> = cohorts
        .iter()
        .zip(kept.iter().flatten())
        .filter(|(old, new)| new.counted > old.counted)
        .map(|(old, _)| old.rule.clone())
        .collect();
    let is_counted = raised.is_some();
    let is_one_more = raised.as_ref() == Some(&cohorts);
    let cohorts = with_aside(raised.unwrap_or(cohorts), &aside);
    let count = asked.count_step();
    let is_kept = is_same || is_counted;
    let over = of_present.as_ref().and_then(|now| {
        let rows = estimated(&cohorts, now).rows;
        // A finding of a rule with no first count was never an old one.
        let is_over = rows.values().all(|row| match row {
            Ok(row) => row.now == 0,
            Err(fault) => asked.is_check && matches!(fault, Fault::NoCohort { .. }),
        });
        (is_over && !rows.is_empty()).then_some(rows)
    });
    // With nothing left the file has no more use, so it may go and nobody has to count any more.
    if let Some(rows) = over
        && (is_kept || present.as_ref().is_none_or(Vec::is_empty))
    {
        lines.extend(rows.iter().map(|(rule, row)| row_text(rule, row)));
        lines.push("This request must clear 0 findings".into());
        lines.push(format!("{NONE_LEFT}, so {FILE} can be deleted"));
        lines.push("Next step: none".into());
        return Ok(Said {
            lines,
            is_free: true,
        });
    }
    if !is_kept {
        lines.push(not_of_base(&count));
        lines.extend(to_lower(
            &of_file,
            &given,
            present.as_deref().unwrap_or_default(),
        ));
    }
    let Some(now) = of_present.as_ref().or(of_base.as_ref()) else {
        lines.push(if kind.owes() {
            "It is not known what this request must clear".into()
        } else {
            free(named, "It is not known what the next request must clear")
        });
        lines.push(format!("Next step: hard-eng whole{flag}"));
        return Ok(Said {
            lines,
            is_free: !kind.owes() && is_kept && brought_down.is_empty(),
        });
    };
    let estimate = estimated(&cohorts, now);
    lines.extend(estimate.rows.iter().map(|(rule, row)| row_text(rule, row)));
    let (sum, must) = dues(&estimate);
    // A first count that this request brings down holds what the files have, also after the counted requests. Nobody
    // could raise it again, and a new version would give the findings above it new steps.
    // The merged file holds the present counts, so a request that owes nothing is asked by them.
    let present_counted = |rule: &str| {
        let mut all = present.iter().flatten().filter(|_| !kind.owes());
        all.find(|one| one.rule == rule).map(|one| one.counted)
    };
    let is_below = estimate.rows.iter().any(|(rule, row)| {
        let is_above = |held: &debt::Numbers| {
            let counted = present_counted(rule).unwrap_or(held.counted);
            debt::allowed(held.first, counted).is_ok_and(|allowed| held.now > allowed)
        };
        brought_down.contains(rule) && row.as_ref().map_or(true, is_above)
    });
    let is_old = !is_below
        && estimate.rows.iter().all(|(rule, row)| match row {
            Ok(_) => true,
            Err(fault) => asked.is_check && gate::is_left_to_check(rule, *fault),
        });
    let is_paid = is_old && estimate.rows.values().all(|row| must_go(row) == 0);
    let is_known = of_present.is_some();
    let unpaid: u64 = estimate
        .rows
        .iter()
        .filter(|(rule, _)| counted.contains(*rule))
        .map(|(_, row)| must_go(row))
        .sum();
    // Each request that a release brings has paid. A single one more is not asked here.
    let is_unpaid = !kind.owes()
        && is_kept
        && !(is_same || is_one_more)
        && !(is_known && is_old && unpaid == 0);
    // The first counts of a new version are those of the base commit, so what is above them is of
    // this request, and the next one could not pass with it.
    let is_open = is_renewed && !kind.owes() && !(is_known && is_old);
    let is_too_low = is_below || !brought_down.is_empty() && !is_known;
    lines.push(if kind.owes() && is_known {
        format!("This request must clear {must}")
    } else if kind.owes() {
        format!(
            "It is not known what this request must clear. For the findings of the base commit it is {must}"
        )
    } else {
        free(
            named,
            &format!("The next request that owes must clear {must}"),
        )
    });
    let is_last = |row: &Row| {
        row.as_ref()
            .is_ok_and(|row| row.allowed == 0 && row.must_go > 0)
    };
    if kind.owes() && estimate.rows.values().any(is_last) {
        lines.push("This is the last step for a rule with allowed 0. A request that only clears its old findings can land first, and then this one owes nothing for it".into());
    }
    let others = if kind.owes() && !is_paid {
        Others::read(root, (&base, &tip), of_base.as_ref())
    } else {
        Others::default()
    };
    lines.extend(others.told(now, &estimate));
    let is_due = |rule: &str| {
        let row = estimate.rows.get(rule);
        row.is_some_and(|row| row.is_err() || must_go(row) > 0)
    };
    let mut told = now.told_beside(&others.taken, is_due);
    told.extend(now.told_beside(&others.taken, |rule| !is_due(rule)));
    if !told.is_empty() {
        lines.push(others.head(now));
        lines.extend(cut(told));
    }
    let is_free = !kind.owes() && is_kept && !is_open && !is_too_low && !is_unpaid;
    lines.push(if is_free {
        "Next step: none".into()
    } else if !is_known {
        format!("Next step: hard-eng whole{flag}")
    } else if is_too_low {
        format!(
            "Next step: write no first count into {FILE} that allows less than the present files have, or clear the findings above it, then hard-eng whole{flag}"
        )
    } else if is_unpaid && unpaid > 0 && !is_open {
        format!(
            "Next step: clear {} that the counted requests had to clear, then hard-eng whole{flag}",
            some(unpaid, "finding")
        )
    } else if kind.owes() && !is_paid || is_open || is_unpaid {
        let clear = if sum > 0 && !is_open {
            format!("clear {}", some(sum, "finding"))
        } else {
            "clear the findings that are not old".into()
        };
        format!("Next step: {clear}, then hard-eng whole{flag}")
    } else if is_counted {
        "Next step: none".into()
    } else {
        format!("Next step: {count}")
    });
    Ok(Said {
        lines,
        // A request that pays and does not count would leave the next one with nothing to clear.
        is_free: if kind.owes() {
            is_known && is_paid && if asked.is_check { is_counted } else { is_kept }
        } else {
            is_free
        },
    })
}

fn free(kind: &str, next: &str) -> String {
    format!("A request of the kind {kind} owes nothing. {next}")
}

fn why(none: Stored, place: &str) -> String {
    match none {
        Stored::Damaged(why) => format!("the stored run is damaged ({why})"),
        _ => format!("{NO_RUN} {place}"),
    }
}

/// Stores the findings of a finished run, and gives the line about the old ones for its end.
/// `set` is none when a job stopped, and then nothing is stored.
pub(crate) fn after_whole(root: &Path, tree: &str, found: &Found<'_>) -> Option<String> {
    let line = |said: String| Some(format!("old findings: {said}"));
    let (set, saved) = match found {
        Found::All(set) => (Some(set), set.save(root, tree)),
        Found::AllButTypes(set) => (None, set.save_but_types(root, tree)),
        Found::Part => (None, Ok(())),
    };
    if let Err(error) = saved {
        return line(format!("the findings of this run are not stored: {error}"));
    }
    let cohorts = match here(root) {
        Ok(cohorts) => cohorts?,
        Err(error) => return line(error.to_string()),
    };
    let Some(set) = set else {
        return line("what is owed is not known, because the run is not complete, and its findings are not stored".into());
    };
    let estimate = estimated(&cohorts, set);
    let (sum, must) = dues(&estimate);
    let mut said = format!(
        "the next request that owes must clear {}",
        must.replacen(
            &some(sum, "finding"),
            &format!("{sum} of {}", set.total()),
            1
        )
    );
    let owing: Vec<String> = estimate
        .rows
        .iter()
        .filter(|(_, row)| row.is_err() || must_go(row) > 0)
        .map(|(rule, row)| match row {
            Ok(row) => format!("{} {rule}", row.must_go),
            Err(_) => row_text(rule, row),
        })
        .collect();
    if !owing.is_empty() {
        said.push_str(&format!(": {}", owing.join("; ")));
    }
    line(said)
}
