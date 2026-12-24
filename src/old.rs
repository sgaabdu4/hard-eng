//! The findings that a project had at its start with this program, and how many of them the next
//! request must clear.

mod first;
mod others;
mod renew;
mod set;

use crate::debt::{self, Cohort, Estimate, Fault, Inputs, Kind, Row};
use crate::git::{self, TreeHasher, shell_word};
use crate::install::pin::LOCK;
use crate::pin;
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
pub(crate) use renew::{Fate, Judged, fitting, judge, wanted};
pub(crate) use set::{Place, Set};
use set::{Stored, stored, stored_of};

const USAGE: &str = "usage: hard-eng old --base <commit> [--root <dir>] [--kind ordinary|small|version-only|hotfix] | old start [--root <dir>] | old count --base <commit> [--root <dir>]";
const TOLD: usize = 20;
const NO_RUN: &str = "no finished run of hard-eng whole is stored for";
const VERSION_ONLY: &str = "version-only";
const KINDS: [(&str, Kind); 4] = [
    ("ordinary", Kind::Ordinary),
    ("small", Kind::Small),
    (VERSION_ONLY, Kind::VersionOnly),
    ("hotfix", Kind::Hotfix),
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
        let Answer::Yes(moves) = version_only::between(root, edits, base, tree)? else {
            return Ok(("ordinary", Kind::Ordinary));
        };
        lines.push(format!(
            "the kind is {VERSION_ONLY}, because this change only moves versions ({})",
            some(len(&moves), "move")
        ));
        Ok((VERSION_ONLY, Kind::VersionOnly))
    }

    /// The flag that names the same project in another command.
    fn root_flag(&self) -> String {
        if self.root == Path::new(".") {
            String::new()
        } else {
            format!(" --root {}", shell_word(&self.root))
        }
    }

    fn base_flag(&self) -> String {
        format!(" --base {}", shell_word(Path::new(&self.base)))
    }
}

fn short(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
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
    let flag = asked.root_flag();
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
    let cohorts = match (renewal(root, &from, &cohorts, asked)?, here(root)) {
        (Renewal::Known(judged, _), Ok(present)) => {
            fitting(&judged, present.as_deref().unwrap_or_default()).unwrap_or(cohorts)
        }
        _ => cohorts,
    };
    let raised = counted_once_more(&cohorts);
    let is_known = write(root, &raised, false)?;
    let mut lines = vec![format!(
        "hard-eng old: {FILE} counts this request, one more than the base commit {}",
        short(&from)
    )];
    lines.push(if is_known {
        format!("Next step: commit {FILE}")
    } else {
        format!("Next step: hard-eng whole{}", asked.root_flag())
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
    let step = pin::step(&asked.base, &asked.root_flag());
    let Some(of_base) = known(root, &git::tree_of(root, base)?)? else {
        return Ok(Renewal::NotKnown(vec![
            format!(
                "{} moves the program, and it is not known what this version finds on the base commit",
                LOCK
            ),
            format!("Next step: {step}"),
        ]));
    };
    let of_present = known(root, &TreeHasher::new(root).hash()?)?;
    let judged = judge(cohorts, &of_base, of_present.as_ref()).map_err(CheckError)?;
    Ok(Renewal::Known(judged, step))
}

/// A complete set has no finding of a rule that it does not name.
fn estimated(base: &str, kind: Kind, cohorts: &[Cohort], now: &Set) -> Estimate {
    let mut counts: BTreeMap<String, u64> =
        cohorts.iter().map(|one| (one.rule.clone(), 0)).collect();
    counts.extend(now.counts());
    debt::estimate(&Inputs {
        base: base.to_owned(),
        kind,
        cohorts: cohorts.to_vec(),
        counts,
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
        Err(fault) => format!("no number ({fault:?})"),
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
fn brought(present: &[Cohort], of_base: Option<&Set>, now: Stored, flag: &str) -> Said {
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
            if one.counted > 0 {
                lines.push(format!(
                    "{rule}: counted is {}, and no request has counted yet",
                    one.counted
                ));
            }
        }
        if !lines.is_empty() {
            next = Some(format!(
                "Next step: write into {FILE} at most the counts of the base commit with counted 0, and no entry for a rule with 0 findings there"
            ));
        }
    } else {
        lines.push(format!(
            "This request brings {FILE}. It is not known if each finding in it is old, because that needs the findings of the base commit"
        ));
    }
    match now {
        Stored::Set(set) => {
            let rows = estimated("the present files", Kind::Ordinary, present, &set).rows;
            let not_old = rows.iter().filter(|(_, row)| row.is_err());
            let not_old: Vec<String> = not_old.map(|(rule, row)| row_text(rule, row)).collect();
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
    let flag = asked.root_flag();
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
    let found = if is_new {
        Stored::Set(Set::default())
    } else {
        stored_of(&place, &base_tree)?
    };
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
            if base_tree != tree {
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
            let said = brought(present, of_base.as_ref(), stored(root, &tree)?, &flag);
            lines.extend(said.lines);
            return Ok(Said {
                lines,
                is_free: said.is_free,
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
    let cohorts = match renewal {
        Renewal::None => cohorts,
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
                lines.push(format!("Next step: {step}"));
                return Ok(Said {
                    lines,
                    is_free: false,
                });
            };
            held
        }
    };
    let is_same = present.as_ref() == Some(&cohorts);
    let is_counted = present.as_ref() == Some(&counted_once_more(&cohorts));
    let count = format!("hard-eng old count{}{flag}", asked.base_flag());
    let is_kept = is_same || is_counted;
    if !is_kept {
        lines.push(format!(
            "{FILE} is not that of the base commit, and it does not count one request more. This command writes it from the base commit: {count}"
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
            is_free: !kind.owes() && is_kept,
        });
    };
    let estimate = estimated(&base, kind, &cohorts, now);
    lines.extend(estimate.rows.iter().map(|(rule, row)| row_text(rule, row)));
    let (sum, must) = dues(&estimate);
    let is_paid = estimate
        .rows
        .values()
        .all(|row| row.is_ok_and(|row| row.must_go == 0));
    let is_known = of_present.is_some();
    // The first counts of a new version are those of the base commit, so what is above them is of
    // this request, and the next one could not pass with it.
    let is_open =
        is_renewed && !kind.owes() && (!is_known || estimate.rows.values().any(Result::is_err));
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
    lines.push(if !kind.owes() && is_kept && !is_open {
        "Next step: none".into()
    } else if !is_known {
        format!("Next step: hard-eng whole{flag}")
    } else if kind.owes() && !is_paid || is_open {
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
        is_free: is_kept && !is_open && ((is_known && is_paid) || !kind.owes()),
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
pub(crate) fn after_whole(root: &Path, tree: &str, set: Option<&Set>) -> Option<String> {
    let line = |said: String| Some(format!("old findings: {said}"));
    if let Some(set) = set
        && let Err(error) = set.save(root, tree)
    {
        return line(format!("the findings of this run are not stored: {error}"));
    }
    let cohorts = match here(root) {
        Ok(cohorts) => cohorts?,
        Err(error) => return line(error.to_string()),
    };
    let Some(set) = set else {
        return line("what is owed is not known, because the run is not complete, and its findings are not stored".into());
    };
    let estimate = estimated("the present files", Kind::Ordinary, &cohorts, set);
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
