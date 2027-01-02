//! `hard-eng look`: a separate reader looks at the pictures of each screen that a change alters, one time for each finished screen.
mod brief;
mod shelf;

use crate::approval::{self, Answer};
use crate::decision::Reason;
use crate::find_first;
use crate::git::{self, shell_word};
use crate::hook::handed;
use crate::project::{Project, ProjectError, ScreenApp};
use crate::record::decimal;
use crate::request_pictures::Pair;
use crate::review_run::is_documents_since;
use crate::screen_job;
use crate::screen_owed::{self, Before, Owed, drawing, format, owed_between};
use crate::screen_run::pictures::{LIST, Pictured};
use crate::work::{CheckError, TempFolder, io, load};
use serde::{Deserialize, Serialize};
pub(crate) use shelf::{KEPT, MARKED, locked};
use shelf::{Shelf, State};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The act of a yes that stands in for the look. Its scope is the tree of the head commit.
pub(crate) const WITHOUT_LOOK: &str = "merge-without-look";
/// After so many looks at one screen that still has a point, the person says how it goes on.
const MOST_LOOKS: usize = 3;

struct Args {
    root: PathBuf,
    base: String,
    /// Pictures that the person said yes to.
    approved: Vec<PathBuf>,
    act: Act,
}

enum Act {
    Show,
    Reply(PathBuf),
    Decline { point: u32, reason: String },
}

fn fault(what: impl Into<String>) -> CheckError {
    CheckError(what.into())
}

/// One screen of one app, by what names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Name {
    pub app: String,
    pub route: String,
    pub state: Option<String>,
    pub width: u32,
}

impl Name {
    fn text(&self) -> String {
        let of = if self.app == "." {
            String::new()
        } else {
            format!(" of {}", self.app)
        };
        let screen = crate::screen_run::screen_text(&self.route, self.state.as_deref(), self.width);
        format!("{screen}{of}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stand {
    Open,
    Gone,
    Declined(String),
}

/// What the reader found on a screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    number: u32,
    rule: String,
    place: String,
    claim: String,
    remedy: String,
    stand: Stand,
}

/// One look at one state of a screen.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Look {
    branch: String,
    name: Name,
    /// The digest of all that the screen showed.
    look: String,
    points: Vec<Point>,
    /// How many looks at this screen in a row had a point, with this one.
    rounds: usize,
}

impl Look {
    fn open(&self) -> impl Iterator<Item = &Point> {
        self.points
            .iter()
            .filter(|point| point.stand == Stand::Open)
    }
}

/// A screen that the change alters, with its pictures in the folder `files`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Seen {
    name: Name,
    files: String,
    picture: Pictured,
    /// Another screen of the list with the same change, whose look is good for this one too.
    like: Option<Name>,
}

impl Seen {
    fn is_as(&self, name: &Name, look: &str) -> bool {
        self.name == *name && self.picture.look == look
    }
}

/// The screens that one tree changes over one start of its diff.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Taken {
    head: String,
    tree: String,
    start: String,
    screens: Vec<Seen>,
}

struct Change {
    root: PathBuf,
    /// The folder and the base as the person typed them.
    asked: (PathBuf, String),
    base: String,
    start: String,
    head: String,
    tree: String,
    branch: String,
    approved: Vec<PathBuf>,
    again: String,
}

impl Change {
    fn read(args: &Args) -> Result<Self, CheckError> {
        let root = args.root.canonicalize().map_err(io)?;
        let head = git::resolve(&root, "HEAD")?;
        let branch = git::branch(&root)?.ok_or_else(|| {
            fault("HEAD is detached, and the looks belong to a branch. Next step: run git switch -c <name>, and then the same command again.")
        })?;
        let base = git::resolve(&root, &args.base)?;
        let start = git::merge_base(&root, &base, &head).map_err(|_| {
            fault(format!(
                "HEAD and --base {} have no single merge base. Next step: give the branch that this one started from as --base.",
                args.base
            ))
        })?;
        let approved = args.approved.iter().map(|file| {
            let is_there = file.is_file();
            let missing = || fault(format!("--approved {} is no file", git::shown(file)));
            is_there
                .then(|| file.canonicalize())
                .ok_or_else(missing)?
                .map_err(io)
        });
        let approved = approved.collect::<Result<_, _>>()?;
        let again = format!(
            "hard-eng look --base {}{}",
            shell_word(Path::new(&args.base)),
            git::root_flag(&args.root)
        );
        let named = args
            .approved
            .iter()
            .map(|file| format!(" --approved {}", shell_word(file)));
        let again = again + &named.collect::<String>();
        Ok(Self {
            tree: git::tree_of(&root, &head)?,
            root,
            asked: (args.root.clone(), args.base.clone()),
            base,
            start,
            head,
            branch,
            approved,
            again,
        })
    }

    fn refuse_dirty(&self) -> Result<(), CheckError> {
        git::refuse_hidden(&self.root)?;
        let names = git::uncommitted(&self.root)?;
        if names.is_empty() {
            return Ok(());
        }
        let shown: Vec<String> = names.iter().take(5).cloned().collect();
        Err(fault(format!(
            "the working tree has changes that are in no commit, and the pictures are of commits: {}{}. Next step: commit these files or remove them, and then run {} again.",
            shown.join(", "),
            if names.len() > 5 { " and more" } else { "" },
            self.again
        )))
    }

    /// What comes before new pictures, or none.
    fn waits(&self, state: &State) -> Result<Option<String>, CheckError> {
        let (root, start, head) = (&self.asked.0, &self.start, &self.head);
        if state.has_open(&self.branch) {
            let of = (head.as_str(), self.branch.as_str());
            if let Some(why) = find_first::review_before(root, &self.asked.1, start, of)? {
                return Ok(Some(why));
            }
        }
        find_first::unchecked(&self.root, start, head)
    }

    /// The clean looks of this branch that still hold: no file in Git changed since then that can alter the screen, so another
    /// picture shows another moment of the same page.
    fn kept(&self, state: &State, taken: &Taken) -> Result<Vec<Look>, CheckError> {
        let mut kept = Vec::new();
        let mut known: BTreeMap<(&str, &str), Option<Owed>> = BTreeMap::new();
        for seen in taken.screens.iter().filter(|seen| seen.like.is_none()) {
            let Stands::Owed(Some(before)) = state.stands(seen, &self.branch) else {
                continue;
            };
            let Some(head) = state
                .first_with(before)
                .filter(|_| before.open().next().is_none())
            else {
                continue;
            };
            let app = seen.name.app.as_str();
            let key = (app, head);
            let owed = match known.entry(key) {
                Entry::Occupied(owed) => owed.into_mut(),
                Entry::Vacant(place) => place.insert(self.changed_since(app, head)?),
            };
            if owed
                .as_ref()
                .is_some_and(|owed| owed.leaves(&seen.name.route))
            {
                kept.push(Look {
                    look: seen.picture.look.clone(),
                    ..before.clone()
                });
            }
        }
        Ok(kept)
    }

    /// What the files that changed since this commit can alter. None: its app was started in another way or reads
    /// data beside Git, or the clone has the commit no more.
    fn changed_since(&self, app: &str, head: &str) -> Result<Option<Owed>, CheckError> {
        if git::resolve(&self.root, head).is_err() {
            return Ok(None);
        }
        let of = |apps: Vec<ScreenApp>| apps.into_iter().find(|one| one.app == app);
        let error = |error: ProjectError| fault(error.to_string());
        let now = of(Project::screen_apps(&self.root).map_err(error)?);
        let before = of(Project::screen_apps_at(&self.root, head).map_err(error)?);
        // A file of `--data` can change the page, and Git does not know it.
        let holds = |now: &ScreenApp| {
            before.as_ref() == Some(now) && now.after("--data", 1).next().is_none()
        };
        let Some(entry) = now.filter(holds) else {
            return Ok(None);
        };
        let starts = entry.starts();
        let owed = owed_between(&self.root, head, app, [&starts, &starts], &Before::new())?;
        Ok(Some(owed))
    }

    /// Starts both apps of each entry that is due and takes the pictures of the screens that look different.
    fn take(&self, shelf: &Shelf) -> Result<Taken, CheckError> {
        let loaded = load(&self.root, &self.base)?;
        let mut screens: Vec<Seen> = Vec::new();
        for (app, mut command) in screen_job::commands(&loaded)? {
            let folder = TempFolder::create("he-look")?;
            command.arg("--pictures").arg(folder.path());
            eprintln!("look: both states of the app {app} are started and compared");
            let _until_ended = crate::booking::Hashing::begin().map_err(io)?;
            let out = crate::booking::Hashing::output(command).map_err(io)?;
            let list = folder.path().join(LIST);
            if !out.status.success() {
                eprint!("{}", crate::git::escaped(&out.stderr));
                return Err(fault(format!(
                    "the screens of {app} are not ready for a look. Next step: repair what stands above, commit it, and then run {} again. {}",
                    self.again,
                    no_look_here(&self.tree)
                )));
            }
            if !list.exists() {
                continue;
            }
            let taken: Vec<Pictured> = serde_json::from_slice(&fs::read(&list).map_err(io)?)
                .map_err(|error| {
                    fault(format!("the list of the pictures cannot be read: {error}"))
                })?;
            for picture in taken {
                let name = Name {
                    app: app.clone(),
                    route: picture.route.clone(),
                    state: picture.state.clone(),
                    width: picture.width,
                };
                let same = |one: &&Seen| {
                    one.like.is_none()
                        && one.name.width == name.width
                        && one.name.app == name.app
                        && !picture.moved.is_empty()
                        && one.picture.moved == picture.moved
                        && one.picture.change == picture.change
                        && one.picture.left_out == 0
                };
                let like = screens.iter().find(same).map(|one| one.name.clone());
                let files = if like.is_none() {
                    shelf.keep_files(folder.path(), &name, &picture)?
                } else {
                    String::new()
                };
                screens.push(Seen {
                    name,
                    files,
                    picture,
                    like,
                });
            }
        }
        Ok(Taken {
            head: self.head.clone(),
            tree: self.tree.clone(),
            start: self.start.clone(),
            screens,
        })
    }
}

/// The way on where the app or its browser cannot run.
fn no_look_here(tree: &str) -> String {
    format!(
        "Only when the app cannot run on this machine, show the person why, and ask with hard-eng ask: a question of the kind act, with the act {WITHOUT_LOOK} and the scope {tree}."
    )
}

fn parse(words: &[&str]) -> Option<Args> {
    let (mut root, mut base) = (None, None);
    let (mut reply, mut decline, mut reason) = (None, None, None);
    let mut approved = Vec::new();
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        if *flag == "--approved" {
            approved.push(crate::cli::value_of(&mut rest)?.into());
            continue;
        }
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--reply" => &mut reply,
            "--decline" => &mut decline,
            "--reason" => &mut reason,
            _ => return None,
        };
        let value = match *flag {
            "--reason" => rest.next().copied()?,
            _ => crate::cli::value_of(&mut rest)?,
        };
        if slot.replace(value.to_owned()).is_some() {
            return None;
        }
    }
    let act = match (reply, decline, reason) {
        (None, None, None) => Act::Show,
        (Some(file), None, None) => Act::Reply(file.into()),
        (None, Some(point), Some(reason)) => Act::Decline {
            point: decimal(&point)?.try_into().ok()?,
            reason,
        },
        _ => return None,
    };
    Some(Args {
        root: root.unwrap_or_else(|| ".".into()).into(),
        base: base?,
        approved,
        act,
    })
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let Some(args) = parse(words) else {
        eprintln!("usage: hard-eng {}", crate::cli::usage_of("look"));
        return ExitCode::from(2);
    };
    match run(&args) {
        Ok((text, is_fine)) => {
            let printed = crate::start::as_it_is(&text);
            if is_fine && printed.is_ok() {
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

fn run(args: &Args) -> Result<(String, bool), CheckError> {
    let change = Change::read(args)?;
    change.refuse_dirty()?;
    let mut shelf = Shelf::open(&change.root)?;
    let kept = shelf.state.taken(&change.tree, &change.start).cloned();
    let taken = match (&args.act, kept) {
        (_, Some(taken)) => taken,
        (Act::Show, None) => {
            if let Some(why) = change.waits(&shelf.state)? {
                return Err(fault(why));
            }
            let taken = match change.take(&shelf) {
                Ok(taken) => taken,
                Err(error) => {
                    shelf.state.could_not_take(&change.start);
                    shelf.save()?;
                    return Err(error);
                }
            };
            let kept = change.kept(&shelf.state, &taken)?;
            for look in &kept {
                eprintln!(
                    "look: {} keeps its look, because no file in Git changed that can alter it",
                    look.name.text()
                );
            }
            shelf.state.looks.extend(kept);
            shelf.state.keep(taken.clone());
            shelf.save()?;
            taken
        }
        (_, None) => {
            return Err(fault(format!(
                "no brief was printed for this commit. Next step: run {}.",
                change.again
            )));
        }
    };
    let mut who = String::new();
    match &args.act {
        Act::Show => {}
        Act::Reply(file) => {
            let text = fs::read(file)
                .map_err(|error| fault(format!("{} cannot be read: {error}", git::shown(file))))?;
            let looks = brief::read(&change, &shelf.state, &taken, &text).map_err(|faults| {
                fault(format!(
                    "the reply is not stored: {}. Next step: give these lines to the same reader, and then run the same command again with the new reply.",
                    faults.join("; ")
                ))
            })?;
            shelf.state.looks.extend(looks);
            shelf.save()?;
            // The look is stored already, so a fault of the note is only told.
            who = handed::note(&change.root, handed::Answer::Look, &change.head)
                .unwrap_or_else(|why| format!("{why}\n"));
        }
        Act::Decline { point, reason } => {
            if reason.split_whitespace().count() < 3 {
                return Err(fault(
                    "--reason must say in three words or more why the point is wrong",
                ));
            }
            let looks = shelf.state.looks.iter_mut();
            let points = looks.flat_map(|look| &mut look.points);
            let mut declined = 0;
            // A later look repeats an open point of the look before.
            for one in points.filter(|one| one.number == *point && one.stand == Stand::Open) {
                one.stand = Stand::Declined(reason.clone());
                declined += 1;
            }
            if declined == 0 {
                return Err(fault(format!("no open point has the number {point}")));
            }
            shelf.save()?;
        }
    }
    let (root, base) = (&args.root, &args.base);
    let review = || find_first::review_beside(root, base, &change.start, &change.head);
    let unseen = if taken.screens.is_empty() {
        unseen(&change)?
    } else {
        None
    };
    let top = git::repository(&change.root)?;
    let paths = git::changed_between(&top, &change.start, &change.head, "")?;
    let native = screen_owed::native_screens(&top, paths.iter().map(String::as_str));
    let not_looked = screen_job::unseen(&native);
    let (text, is_fine) = brief::answer(
        &change,
        &shelf,
        &taken,
        unseen,
        not_looked.as_deref(),
        review,
    );
    Ok((who + &text, is_fine))
}

/// The first changed file that draws a part of a page, and how many more do, when an app is due.
fn unseen(change: &Change) -> Result<Option<String>, CheckError> {
    let loaded = load(&change.root, &change.base)?;
    if screen_job::commands(&loaded)?.is_empty() {
        return Ok(None);
    }
    let paths = loaded.changes.iter().map(|change| change.path.as_str());
    let mut drawn = drawing(&change.root, &change.start, paths);
    let is_script = |path: &&String| path.ends_with(".tsx") || path.ends_with(".jsx");
    let scripts: Vec<String> = drawn.iter().filter(is_script).cloned().collect();
    for (path, before) in git::texts_at(&change.root, &change.start, &scripts)? {
        let now = git::read_project_file(&change.root, &path);
        if now.is_some_and(|now| format::is_same_code(&path, &before, &now)) {
            drawn.remove(&path);
        }
    }
    let more = drawn.len().saturating_sub(1);
    Ok(drawn.into_iter().next().map(|first| match more {
        0 => first,
        _ => format!("{first} (and {more} more)"),
    }))
}

/// How one screen stands.
enum Stands<'a> {
    Clean,
    Open(&'a Look),
    /// It needs a look. With it, the last look at this screen on this branch.
    Owed(Option<&'a Look>),
}

impl State {
    /// Whether the last look of this branch at a screen has an open point.
    fn has_open(&self, branch: &str) -> bool {
        let mut last = BTreeMap::new();
        for look in self.looks.iter().filter(|look| look.branch == branch) {
            last.insert(&look.name, look);
        }
        last.values().any(|look| look.open().next().is_some())
    }

    fn stands(&self, seen: &Seen, branch: &str) -> Stands<'_> {
        let of_screen = |look: &&Look| look.name == seen.name;
        let newest = || self.looks.iter().rev().filter(of_screen);
        match newest().find(|look| look.look == seen.picture.look) {
            Some(look) if look.open().next().is_some() => Stands::Open(look),
            Some(_) => Stands::Clean,
            None => Stands::Owed(newest().find(|look| look.branch == branch)),
        }
    }
}

/// Whether a screen of the head still needs a look. A project that names no app is asked for none.
pub(crate) fn is_owed(root: &Path, start: &str, head: &str) -> Result<bool, CheckError> {
    let open = of_an_app(root, start, head)?;
    Ok(matches!(open, Some(Reason::LookMissing { .. })))
}

/// What the looks still lack, when the project names an app and the change alters one of its screens.
fn of_an_app(root: &Path, start: &str, head: &str) -> Result<Option<Reason>, CheckError> {
    if !screen_job::names_an_app(root)? {
        return Ok(None);
    }
    let open = unsettled(root, start, head)?;
    if matches!(open, Some(Reason::LookMissing { .. }))
        && !screen_job::is_due(&load(&root.canonicalize().map_err(io)?, start)?)?
    {
        return Ok(None);
    }
    Ok(open)
}

/// The same at a push. Which screens a change alters is read from the files on the disk, so nothing is told while
/// another commit is checked out.
pub(crate) fn owed_at_push(
    root: &Path,
    start: &str,
    head: &str,
) -> Result<Option<Reason>, CheckError> {
    if !screen_job::names_an_app(root)? || git::resolve(root, "HEAD")? != head {
        return Ok(None);
    }
    of_an_app(root, start, head)
}

/// The same, where no pictures of any head over this start were taken or tried.
pub(crate) fn was_never_tried(root: &Path, start: &str, head: &str) -> Result<bool, CheckError> {
    if !screen_job::names_an_app(root)? {
        return Ok(false);
    }
    let state = shelf::read(root)?;
    let is_start = |one: &str| one == start;
    let is_tried = state.tried.iter().any(|one| is_start(one))
        || state.taken.iter().any(|one| is_start(&one.start));
    Ok(!is_tried && is_owed(root, start, head)?)
}

/// The pictures of each screen that HEAD changes over `start`, where they were taken: the first view that is not the same.
pub(crate) fn pairs(root: &Path, start: &str) -> Result<Vec<Pair>, CheckError> {
    let (state, head) = (shelf::read(root)?, git::resolve(root, "HEAD")?);
    let Some(taken) = held(&state, root, start, &head)? else {
        return Ok(Vec::new());
    };
    let folder = shelf::folder(root)?;
    let mut pairs = Vec::new();
    for seen in taken.screens.iter().filter(|seen| seen.like.is_none()) {
        let file =
            |name: &String| Some(folder.join(&seen.files).join(name)).filter(|file| file.is_file());
        let (old, new) = (&seen.picture.base, &seen.picture.head);
        let bytes =
            |name: Option<&String>| name.and_then(file).and_then(|file| fs::read(file).ok());
        let at = (0..new.len()).find(|at| bytes(old.get(*at)) != bytes(new.get(*at)));
        let at = at.unwrap_or_default();
        if let Some(after) = new.get(at).and_then(file) {
            pairs.push(Pair {
                name: seen.name.text(),
                before: old.get(at).or(old.last()).and_then(file),
                after,
            });
        }
    }
    Ok(pairs)
}

/// The pictures of this head, or of one since which only documents changed.
fn held<'a>(
    state: &'a State,
    root: &Path,
    start: &str,
    head: &str,
) -> Result<Option<&'a Taken>, CheckError> {
    let tree = git::tree_of(root, head)?;
    if let Some(taken) = state.taken(&tree, start) {
        return Ok(Some(taken));
    }
    for one in state.taken.iter().rev().filter(|one| one.start == start) {
        if is_documents_since(root, &one.head, head)? {
            return Ok(Some(one));
        }
    }
    Ok(None)
}

/// Why the looks do not let the head land, when its screens are to be compared.
pub(crate) fn unsettled(root: &Path, base: &str, head: &str) -> Result<Option<Reason>, CheckError> {
    let Ok(start) = git::merge_base(root, base, head) else {
        return Ok(None);
    };
    let tree = git::tree_of(root, head)?;
    if let Answer::Yes(_) = approval::find(root, WITHOUT_LOOK, &tree).map_err(CheckError)? {
        return Ok(None);
    }
    let next = format!(
        "in a working tree of the head commit, run hard-eng look --base {base}, and do what it prints. {}",
        no_look_here(&tree)
    );
    let state = shelf::read(root)?;
    let Some(taken) = held(&state, root, &start, head)? else {
        return Ok(Some(Reason::LookMissing { next }));
    };
    let (mut points, mut owed) = (0, false);
    for seen in taken.screens.iter().filter(|seen| seen.like.is_none()) {
        match state.stands(seen, "") {
            Stands::Clean => {}
            Stands::Open(look) => points += look.open().count(),
            Stands::Owed(_) => owed = true,
        }
    }
    Ok(match (points, owed) {
        (0, false) => None,
        (0, true) => Some(Reason::LookMissing { next }),
        _ => Some(Reason::LookOpen { points, next }),
    })
}
