//! The design library of a project: a new part needs a proof, and its pages use its templates.

use crate::design_imports::Tree;
pub(crate) use crate::design_library::words_of;
use crate::design_library::{Delta, Files, Library, RULES_FILE, deltas, dropped, new_look, under};
use crate::design_own::{self as own, Owned};
use crate::design_pages::{self as pages, Page, Reached, Walker};
use crate::design_proof::{self as proof, Shown};
use crate::design_styles as styles;
use crate::design_twins;
use crate::design_yes::{Standing, record, standing};
use crate::git::{self, Change};
use crate::git_renames::Renames;
use crate::jobs;
use crate::project::{Project, Screens};
use crate::report::{Location, Outcome};
use crate::ui_places::is_usual_library;
use crate::work::{CheckError, Job, identity, io};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub(crate) const EVIDENCE: &str = "design.evidence.json";
const FILE: &str = "hard-eng.json";
const PART_RULE: &str = "design-part";
const TEXT_RULE: &str = "design-rules";
const FOLDER_RULE: &str = "design-folder";
const PAGE_RULE: &str = "page-template";
const BLANK_RULE: &str = "blank-start";
const NAMED: usize = 8;

/// The screen folders at the base and at the head.
pub(crate) struct Config {
    pub base: Screens,
    pub head: Screens,
    note: Option<String>,
}

/// The folders that hold shared parts by their usual names.
fn usual_library(files: &BTreeSet<String>) -> Vec<String> {
    let all = files.iter().filter_map(|file| {
        let ends = file.match_indices('/').map(|(at, _)| at);
        let mut above = ends.filter_map(|at| file.get(..at));
        above.find(|folder| is_usual_library(&format!("{folder}/part")))
    });
    let all: BTreeSet<&str> = all.collect();
    all.into_iter().map(str::to_owned).collect()
}

/// If a file with this ending can draw a part of a screen.
fn is_screen(path: &str) -> bool {
    ["tsx", "jsx", "js", "vue", "svelte", "astro", "dart"]
        .contains(&crate::design_parts::ending(path))
}

/// The next step for a project that changes a screen and has no place for the parts that screens share.
fn no_library(run: &Run<'_>, library: &[String], files: &BTreeSet<String>) -> Option<String> {
    let is_screen = |path: &str| {
        is_screen(path)
            && crate::design_parts::ending(path) != "js"
            && !crate::design_parts::is_aside(path)
    };
    let count = files.iter().filter(|path| is_screen(path)).count();
    let is_due =
        library.is_empty() && count > 1 && run.changes.iter().any(|change| is_screen(&change.path));
    is_due.then(|| {
        format!(
            "{count} files can draw a screen, and no folder holds the parts that they share. Next step: move a part that two of them use, such as a button, to components/atoms beside them, and name that folder as `library` of `screens` in {FILE}"
        )
    })
}

/// The library that the settings name, or the folders with a usual name.
pub(crate) fn library_of(screens: &Screens, files: &BTreeSet<String>) -> Vec<String> {
    if screens.library.is_empty() {
        usual_library(files)
    } else {
        screens.library.clone()
    }
}

/// A project whose pages this job can judge, by the names of its files.
fn has_pages(root: &Path, files: &BTreeSet<String>) -> bool {
    let is_flutter = |text: &str| text.contains("sdk: flutter");
    let read = |file: &String| git::project_text(root, file);
    files
        .iter()
        .any(|file| match file.rsplit('/').next().unwrap_or(file) {
            "pubspec.yaml" => read(file).is_some_and(|text| is_flutter(&text)),
            "package.json" => read(file).is_some_and(|text| pages::names_app(&text)),
            name => pages::starts_app(name),
        })
}

fn project_in(bytes: Option<Vec<u8>>) -> Result<Option<Project>, String> {
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    let text = String::from_utf8(bytes).map_err(|_| "it is not UTF-8".to_owned())?;
    let project = Project::partial(&text).map_err(|why| why.to_string())?;
    Ok(Some(project))
}

fn is_empty(screens: &Screens) -> bool {
    screens.pages.is_empty() && screens.library.is_empty()
}

/// `None`: neither the base nor the head names a screen folder, and no page can be judged.
pub(crate) fn config(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Option<Config>, CheckError> {
    let head = Project::screens(root).map_err(|why| CheckError(why.to_string()))?;
    let head = head.unwrap_or_default();
    let mut note = None;
    let before = if changes.iter().any(|change| change.path == FILE) {
        let read = project_in(git::file_at(root, base, FILE)?);
        let project = read.unwrap_or_else(|why| {
            note = Some(format!("{FILE} of the base cannot be read: {why}"));
            None
        });
        project
            .and_then(|project| project.screens)
            .unwrap_or_default()
    } else {
        head.clone()
    };
    let is_named = !(is_empty(&before) && is_empty(&head));
    let config = Config {
        base: before,
        head,
        note,
    };
    if is_named {
        return Ok(Some(config));
    }
    let is_due = |change: &Change| {
        change.path == FILE || is_screen(&change.path) || pages::is_start(&change.path)
    };
    if !changes.iter().any(is_due) && !are_rules_changed(root, changes) {
        return Ok(None);
    }
    let mut files = git::tracked(root)?;
    files.extend(changes.iter().map(|change| change.path.clone()));
    Ok(has_pages(root, &files).then_some(config))
}

pub(crate) fn expected(config: Option<&Config>) -> Option<jobs::Expected> {
    config.map(|_| jobs::Expected {
        job: jobs::DESIGN.to_owned(),
    })
}

fn texts_at(root: &Path, rev: &str, folders: &[String]) -> Result<Files, CheckError> {
    let found = git::texts_at(root, rev, folders)?.into_iter();
    Ok(found
        .map(|(path, bytes)| (path, String::from_utf8(bytes).ok()))
        .collect())
}

/// The texts at the base of the library folders, and of the changed parts outside them that no other rule of the job
/// reads. One start of Git reads both, so the rule on parts built twice needs none.
fn base_texts(
    run: &Run<'_>,
    before: &git::Listed,
    folders: &[String],
) -> Result<(Files, Files), CheckError> {
    let more = design_twins::unstyled(before, run.changes, folders);
    let regular = before.files.difference(&before.irregular);
    let library: Vec<&str> = regular
        .map(String::as_str)
        .filter(|path| !more.is_empty() && under(folders, path))
        .collect();
    if library.is_empty() {
        return Ok((texts_at(run.root, run.base, folders)?, Files::new()));
    }
    let asked: Vec<&str> = library.iter().chain(&more).copied().collect();
    let read = git::bytes_at(run.root, run.base, &asked)?;
    let mut read = asked.into_iter().zip(read).map(|(path, bytes)| {
        let text = String::from_utf8(bytes).ok();
        (path.to_owned(), text)
    });
    let texts = read.by_ref().take(library.len()).collect();
    Ok((texts, read.collect()))
}

fn read_at(root: &Path, rev: &str, path: &str) -> Option<String> {
    let bytes = git::file_at(root, rev, path).ok().flatten()?;
    String::from_utf8(bytes).ok()
}

/// The files of the folders as they stand on the disk, and a note for each folder with none.
pub(crate) fn files_now(folders: &[String], tree: &Tree<'_>, notes: &mut Vec<String>) -> Files {
    for folder in folders {
        let inside = std::slice::from_ref(folder);
        if !tree.files.iter().any(|path| under(inside, path)) {
            notes.push(format!("the screen folder {folder} holds no file"));
        }
    }
    let inside = tree.files.iter().filter(|path| under(folders, path));
    inside
        .map(|path| (path.clone(), (tree.read)(path)))
        .collect()
}

/// Where the integration branch and the head part, when that is after the base. A task that starts from this branch has none, and in a release it holds what landed.
fn landed(root: &Path, base: &str, head: &str) -> Result<Option<String>, CheckError> {
    // The base names it, so that a request cannot name its own branch.
    let project = project_at(root, base).ok().flatten();
    let integration = match project.and_then(|project| project.base_branch) {
        Some(branch) => Some(branch),
        None => git::origin_default(root)?,
    };
    let point = integration.and_then(|branch| {
        let tip = git::resolve(root, &format!("refs/remotes/origin/{branch}")).ok()?;
        git::merge_base(root, &tip, head).ok()
    });
    Ok(point.filter(|point| point != base))
}

/// The path that `DESIGN.md` stands for, when it is a link to a file of the project.
fn target(text: &str) -> Option<String> {
    let mut found: Vec<&str> = Vec::new();
    for part in text.split('/') {
        match part {
            "." => {}
            ".." => {
                found.pop()?;
            }
            "" => return None,
            name => found.push(name),
        }
    }
    Some(found.join("/"))
}

fn rules_at(root: &Path, rev: &str) -> Result<Option<String>, CheckError> {
    let Some(text) = read_at(root, rev, RULES_FILE) else {
        return Ok(None);
    };
    if !git::is_link_at(root, rev, RULES_FILE)? {
        return Ok(Some(text));
    }
    let linked = target(&text).and_then(|path| read_at(root, rev, &path));
    Ok(Some(linked.unwrap_or_default()))
}

/// Whether the design rules are among the changes, also where `DESIGN.md` is a link to them.
fn are_rules_changed(root: &Path, changes: &[Change]) -> bool {
    let link = fs::read_link(root.join(RULES_FILE)).ok();
    let linked = link.and_then(|link| target(link.to_str()?));
    changes
        .iter()
        .any(|change| change.path == RULES_FILE || Some(&change.path) == linked.as_ref())
}

fn rules_now(root: &Path) -> Option<String> {
    match fs::read_link(root.join(RULES_FILE)) {
        Ok(link) => git::project_text(root, &target(link.to_str()?)?),
        Err(_) => git::project_text(root, RULES_FILE),
    }
}

/// The library at the base, read in the folders of both states.
fn library_at(root: &Path, rev: &str, folders: &[String]) -> Result<Library, CheckError> {
    let files = texts_at(root, rev, folders)?;
    Ok(Library::read(folders, &files, &|path| {
        read_at(root, rev, path)
    }))
}

fn project_at(root: &Path, rev: &str) -> Result<Option<Project>, CheckError> {
    project_in(git::file_at(root, rev, FILE)?).map_err(|why| CheckError(format!("{FILE}: {why}")))
}

fn screens_at(root: &Path, rev: &str) -> Result<Screens, CheckError> {
    let project = project_at(root, rev)?;
    Ok(project
        .and_then(|project| project.screens)
        .unwrap_or_default())
}

/// The new parts from one commit to a later one, with the library that holds them.
fn between(root: &Path, base: &str, head: &str) -> Result<(Vec<Delta>, Library), CheckError> {
    let screens = screens_at(root, head)?;
    let files = if screens.library.is_empty() {
        git::readable_at(root, head)?
    } else {
        BTreeSet::new()
    };
    let folders = library_of(&screens, &files);
    if folders.is_empty() {
        return Ok((Vec::new(), Library::default()));
    }
    let named = project_at(root, base).ok().flatten();
    let named = named.and_then(|project| project.screens);
    let named = named.unwrap_or_default().library;
    let before = library_at(root, base, &union(&named, &folders))?;
    let after = library_at(root, head, &folders)?;
    let all = deltas(&folders, &before, &after);
    Ok((proof::owed(all, &[], &before, &after), after))
}

/// The new parts and variants of a request, each with the sentences of its proof.
pub(crate) fn new_parts(
    root: &Path,
    base: &str,
    head: &str,
) -> Result<Vec<(String, Vec<String>)>, CheckError> {
    let (all, library) = between(root, base, head)?;
    Ok(all
        .iter()
        .map(|delta| proof::told(delta, &library))
        .collect())
}

const QUESTION: &str = "This change adds to the design library. For each part or variant below, open the close parts that exist and answer: could one of them, or a small variant of it, do this job? Is its sentence true for the code of the part that it names? Does a screen really draw it? A yes to the first and a no to another one are each a finding at the new part.";
const RULES_QUESTION: &str = "This change edits DESIGN.md. For each changed rule: do the screens follow it now, and is it better for the product than the old one? A rule that was only loosened so that a screen passes, and one that no screen follows, are each a finding.";

/// The questions of the brief on new parts and changed design rules, or an empty text without one.
pub(crate) fn questions(root: &Path, from: &str, to: &str) -> Result<String, CheckError> {
    let mut asked = String::new();
    let parts = new_parts(root, from, to)?;
    if !parts.is_empty() {
        asked.push_str(QUESTION);
        for (name, said) in parts {
            asked.push_str(&format!("\n  {name}"));
            said.iter()
                .for_each(|one| asked.push_str(&format!("\n    {one}")));
        }
        asked.push_str("\n\n");
    }
    if rules_at(root, from)? != rules_at(root, to)? {
        asked.push_str(RULES_QUESTION);
        asked.push_str("\n\n");
    }
    Ok(asked)
}

/// What `hard-eng decide` still needs from the person: a yes to a plainly new look, which no CI run holds.
pub(crate) fn unsettled(
    root: &Path,
    base: &str,
    head: &str,
    branch: Option<&str>,
) -> Result<Option<String>, CheckError> {
    let look = |from: &str, to: &str| -> Result<Option<String>, CheckError> {
        let [old, new] = [rules_at(root, from)?, rules_at(root, to)?];
        Ok(new_look(old.as_deref(), new.as_deref()))
    };
    let Some(texts) = look(base, head)? else {
        return Ok(None);
    };
    if let Some(point) = landed(root, base, head)?
        && look(&point, head)?.is_none()
    {
        return Ok(None);
    }
    let is_yes = matches!(standing(root, &texts, branch)?, Standing::Yes);
    Ok((!is_yes).then(|| format!("the new look in {RULES_FILE}")))
}

/// Both lists, each folder one time.
fn union(one: &[String], two: &[String]) -> Vec<String> {
    let all: BTreeSet<&String> = one.iter().chain(two).collect();
    all.into_iter().cloned().collect()
}

pub(crate) struct Run<'a> {
    pub root: &'a Path,
    pub dir: &'a Path,
    pub base: &'a str,
    /// The tree of the work tree, which shows where a new file came from.
    pub tree: Option<&'a str>,
    pub changes: &'a [Change],
    pub config: &'a Config,
    /// A CI runner holds no answer of a person.
    pub in_ci: bool,
}

#[derive(Default)]
struct Judged {
    findings: Vec<Location>,
    notes: Vec<String>,
}

fn named(list: &[String]) -> String {
    let mut shown: Vec<&str> = list.iter().take(NAMED).map(String::as_str).collect();
    let more = format!(
        "{} more, listed in {EVIDENCE}",
        list.len().saturating_sub(NAMED)
    );
    if list.len() > NAMED {
        shown.push(&more);
    }
    shown.join(", ")
}

impl Judged {
    /// The new parts, and the folders that leave the settings.
    /// `before`: the files at the base, none when the base is no commit. Also gives the texts at the base that were read.
    fn parts(
        &mut self,
        run: &Run<'_>,
        before: Option<&git::Listed>,
        folders: &[String],
        head: &Library,
        tree: &Tree<'_>,
    ) -> Result<Files, CheckError> {
        // The empty tree, against which the whole project is judged, is no commit, and nothing is new since it.
        let Some(before) = before else {
            return Ok(Files::new());
        };
        let config = run.config;
        // A part of a folder that the settings named before is an old one, also when the folder moved.
        let all_folders = union(&config.base.library, folders);
        let (texts, others) = base_texts(run, before, &all_folders)?;
        let old = Library::read(&all_folders, &texts, &|path| {
            read_at(run.root, run.base, path)
        });
        let mut all = deltas(folders, &old, head);
        if !all.is_empty() {
            let now = git::resolve(run.root, "HEAD")?;
            let point = landed(run.root, run.base, &now)?;
            let before = point
                .map(|point| between(run.root, run.base, &point))
                .transpose()?;
            let before = before.map_or(Vec::new(), |(all, _)| all);
            all = proof::owed(all, &before, &old, head);
        }
        let shown = Shown {
            old: &old,
            new: head,
            folders,
            files: &tree.files,
            read: tree.read,
        };
        for fault in proof::judge(&all, &shown) {
            self.findings.push(Location {
                file: fault.file,
                line: fault.line,
                rule: Some(PART_RULE.to_owned()),
                message: Some(fault.message),
            });
        }
        let is_used = |folder: &str| {
            tree.files
                .iter()
                .any(|path| under(&[folder.to_owned()], path))
        };
        for (name, before, now) in [
            ("pages", &config.base.pages, &config.head.pages),
            ("library", &config.base.library, &config.head.library),
        ] {
            for folder in dropped(before, now, &is_used) {
                self.findings.push(Location {
                    file: FILE.to_owned(),
                    line: None,
                    rule: Some(FOLDER_RULE.to_owned()),
                    message: Some(format!(
                        "{folder} still holds files, so it stays in `{name}` of `screens`, or folders inside it do"
                    )),
                });
            }
        }
        Ok(texts.into_iter().chain(others).collect())
    }

    /// A plainly new look is the choice of the person.
    fn look(&mut self, run: &Run<'_>, has_base: bool) -> Result<(), CheckError> {
        if !are_rules_changed(run.root, run.changes) || !has_base {
            return Ok(());
        }
        let now = rules_now(run.root);
        let old = rules_at(run.root, run.base)?;
        let Some(texts) = new_look(old.as_deref(), now.as_deref()) else {
            return Ok(());
        };
        if let Some(point) = landed(run.root, run.base, &git::resolve(run.root, "HEAD")?)?
            && new_look(rules_at(run.root, &point)?.as_deref(), now.as_deref()).is_none()
        {
            return Ok(());
        }
        if run.in_ci {
            self.notes.push(format!("{RULES_FILE} gives the product a new look. The person's yes is not on a CI runner, so `hard-eng decide` and `hard-eng merge` judge it on the person's machine"));
            return Ok(());
        }
        let branch = git::branch(run.root)?;
        let answered = match standing(run.root, &texts, branch.as_deref())? {
            Standing::Yes => return Ok(()),
            Standing::No(id) => format!(". The person said no (question {id})"),
            Standing::Open(id) => format!(". Question {id} waits for the answer"),
            Standing::NotAsked => {
                self.notes.push(format!(
                    "keep the rules that still hold. Only for a new look of the product, ask the person:\nhard-eng ask <<'ASK'\n{}\nASK",
                    record(&texts, branch.as_deref())
                ));
                String::new()
            }
        };
        self.findings.push(Location {
            file: RULES_FILE.to_owned(),
            line: None,
            rule: Some(TEXT_RULE.to_owned()),
            message: Some(format!("more than half of the design rules go, which is a new look and needs the person's yes{answered}")),
        });
        Ok(())
    }
}

/// The pages that are not at the base under their path or under the path that they came from.
fn new_pages<'p>(
    run: &Run<'_>,
    before: Option<&git::Listed>,
    renames: &Renames<'_>,
    tree: &Tree<'_>,
    is_in: &dyn Fn(&str) -> bool,
    found: &'p [String],
) -> Result<BTreeSet<&'p str>, CheckError> {
    let all = found.iter().map(String::as_str);
    let Some(before) = before else {
        return Ok(all.collect());
    };
    let mut new: BTreeSet<&str> = all.filter(|path| !before.files.contains(*path)).collect();
    if run.changes.iter().any(|change| change.deleted) && !new.is_empty() {
        for (path, from) in renames.sources(&new)? {
            if is_in(&from) && matches!(pages::page_of(tree, &from), Page::Yes(_)) {
                new.remove(path.as_str());
            }
        }
    }
    Ok(new)
}

impl Judged {
    fn styles(
        &mut self,
        run: &Run<'_>,
        renames: &Renames<'_>,
        tree: &Tree<'_>,
    ) -> Result<BTreeMap<String, Option<String>>, CheckError> {
        let library = union(&run.config.base.library, &run.config.head.library);
        let styled = styles::judge(run.root, run.base, run.changes, &library, tree, renames)?;
        self.findings.extend(styled.findings);
        if !styled.unjudged.is_empty() {
            self.notes.push(format!(
                "styles of parts not judged: {}",
                named(&styled.unjudged)
            ));
        }
        Ok(styled.before)
    }

    /// The dialogs and page frames that stand outside the library.
    fn own(
        &mut self,
        run: &Run<'_>,
        library: &[String],
        head: &Library,
        tree: &Tree<'_>,
    ) -> Result<(), CheckError> {
        let parts = head.parts.iter();
        let owned = Owned::of(parts.map(|((lang, name), entry)| (*lang, &**name, &*entry.file)));
        self.findings.extend(own::judge(
            run.root,
            run.base,
            run.changes,
            library,
            &owned,
            &run.config.head.alone,
            tree,
        )?);
        Ok(())
    }

    /// The start pages of apps that draw nothing until their script runs.
    fn starts(
        &mut self,
        run: &Run<'_>,
        renames: &Renames<'_>,
        tree: &Tree<'_>,
    ) -> Result<(), CheckError> {
        let is_new_blank = |path: &&str| {
            let is_blank_at_base =
                || read_at(run.root, run.base, path).is_some_and(|text| pages::is_blank(&text));
            (tree.read)(path).is_some_and(|text| pages::is_blank(&text))
                && !pages::is_drawn_by_the_build(tree, path)
                && !is_blank_at_base()
        };
        let starts = run.changes.iter().map(|change| change.path.as_str());
        let starts = starts.filter(|path| pages::is_start(path));
        let mut blank: BTreeSet<&str> = starts.filter(is_new_blank).collect();
        if !blank.is_empty() && run.changes.iter().any(|change| change.deleted) {
            for (path, from) in renames.sources(&blank)? {
                if pages::is_start(&from)
                    && read_at(run.root, run.base, &from).is_some_and(|text| pages::is_blank(&text))
                {
                    blank.remove(path.as_str());
                }
            }
        }
        self.findings.extend(blank.into_iter().map(|path| Location {
            file: path.to_owned(),
            line: None,
            rule: Some(BLANK_RULE.to_owned()),
            message: Some("the screen stays blank until the script of the app has loaded and run. Put the frame that each page shows, such as the header and the place of the menu, as plain HTML into the element that the app fills, or let the build write each page".to_owned()),
        }));
        Ok(())
    }

    fn pages(
        &mut self,
        run: &Run<'_>,
        before: Option<&git::Listed>,
        renames: &Renames<'_>,
        library: &[String],
        tree: Tree<'_>,
    ) -> Result<(), CheckError> {
        let config = run.config;
        let folders = union(&config.base.pages, &config.head.pages);
        // With no folder named, each page of an app counts.
        let is_in = |path: &str| folders.is_empty() || under(&folders, path);
        let read = |path: &str| git::project_text(run.root, path);
        let library_files: Files = tree
            .files
            .iter()
            .filter(|path| under(library, path))
            .map(|path| (path.clone(), read(path)))
            .collect();
        let templates = pages::templates(library, &library_files);
        let found: Vec<String> = tree
            .files
            .iter()
            .filter(|path| is_in(path) && !under(library, path))
            .cloned()
            .collect();
        let new = new_pages(run, before, renames, &tree, &is_in, &found)?;
        let is_changed = |path: &str| run.changes.iter().any(|change| change.path == path);
        let mut walker = Walker::new(tree, &templates);
        let (mut old, mut unjudged, mut unjudged_old) = (Vec::new(), Vec::new(), 0);
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for path in &found {
            if matches!(pages::page_of(&walker.tree, path), Page::Yes(_)) {
                *count.entry(walker.tree.home(path).to_owned()).or_default() += 1;
            }
        }
        let mut alone = Vec::new();
        for path in &found {
            let app = match pages::page_of(&walker.tree, path) {
                Page::Yes(app) => app,
                Page::Unjudged(why) if is_changed(path) => {
                    unjudged.push(format!("{path} ({why})"));
                    continue;
                }
                Page::Unjudged(_) | Page::No => continue,
            };
            if config.head.alone.contains_key(path) {
                alone.push(path.clone());
                continue;
            }
            let step = match pages::usable(&walker.tree, &templates, app, path) {
                Some(frame) => format!(
                    "Use {} ({}), directly or through its layout, or add a template that fits this page",
                    frame.name, frame.file
                ),
                // One page alone shares its frame with nobody.
                None if count.get(walker.tree.home(path)).is_none_or(|all| *all < 2)
                    || pages::shares_a_layout(&walker.tree, app, path) =>
                {
                    continue;
                }
                None => format!(
                    "The library holds none, so make one, such as PageFrame in {}, and use it on each page. A page with a good reason to stand alone goes with that reason into `alone` of `screens` in {FILE}",
                    library.first().map_or_else(
                        || "components/templates".to_owned(),
                        |folder| format!("{folder}/templates")
                    )
                ),
            };
            match walker.page(app, path) {
                Reached::Template | Reached::Nothing => {}
                Reached::Bare if new.contains(path.as_str()) => self.findings.push(Location {
                    file: path.clone(),
                    line: None,
                    rule: Some(PAGE_RULE.to_owned()),
                    message: Some(format!("the page uses no template of the library. {step}")),
                }),
                Reached::Bare => old.push(path.clone()),
                Reached::Unjudged(why) if is_changed(path) => {
                    unjudged.push(format!("{path} ({why})"));
                }
                Reached::Unjudged(_) => unjudged_old += 1,
            }
        }
        if !unjudged.is_empty() {
            self.notes
                .push(format!("pages not judged: {}", named(&unjudged)));
        }
        if unjudged_old > 0 {
            self.notes.push(format!(
                "{unjudged_old} pages that this change does not touch are not judged"
            ));
        }
        if !old.is_empty() {
            self.notes.push(format!(
                "{} old pages use no template of the library: {}",
                old.len(),
                named(&old)
            ));
        }
        if !alone.is_empty() {
            self.notes.push(format!(
                "{FILE} says that these pages stand alone: {}",
                named(&alone)
            ));
        }
        Ok(())
    }
}

pub(crate) fn job(run: &Run<'_>) -> Result<(Job, Vec<String>), CheckError> {
    let mut judged = Judged::default();
    let renames = Renames::new(run.root, run.base, run.tree);
    judged.notes.extend(run.config.note.clone());
    let read = |path: &str| git::project_text(run.root, path);
    let tree = Tree::new(git::tree_paths(run.root, ".")?.into_iter().collect(), &read);
    let screens = &run.config.head;
    let folders = library_of(screens, &tree.files);
    judged.notes.extend(no_library(run, &folders, &tree.files));
    let head_files = files_now(&folders, &tree, &mut judged.notes);
    let head = Library::read(&folders, &head_files, &read);
    let library = union(&run.config.base.library, &folders);
    let unread: Vec<String> = head
        .unread
        .iter()
        .filter(|(file, _)| run.changes.iter().any(|change| change.path == **file))
        .map(|(file, why)| format!("{file} {why}"))
        .collect();
    if !unread.is_empty() {
        judged.notes.push(named(&unread));
    }
    let has_base = git::resolve(run.root, run.base).is_ok();
    let before = has_base
        .then(|| git::listed(run.root, run.base))
        .transpose()?;
    let mut texts: BTreeMap<String, Option<String>> = judged
        .parts(run, before.as_ref(), &folders, &head, &tree)?
        .into_iter()
        .collect();
    let at = judged.findings.len();
    judged.look(run, has_base)?;
    texts.extend(judged.styles(run, &renames, &tree)?);
    let twins = design_twins::judge(
        &design_twins::Seen {
            root: run.root,
            base: run.base,
            before: before.as_ref(),
            texts: &texts,
            renames: &renames,
            changes: run.changes,
            files: &tree.files,
            read: &read,
        },
        screens,
        &folders,
    )?;
    judged.findings.splice(at..at, twins);
    judged.starts(run, &renames, &tree)?;
    judged.own(run, &library, &head, &tree)?;
    judged.pages(run, before.as_ref(), &renames, &library, tree)?;
    written(run, judged)
}

fn written(run: &Run<'_>, judged: Judged) -> Result<(Job, Vec<String>), CheckError> {
    let findings: Vec<Value> = judged
        .findings
        .iter()
        .map(|found| {
            json!({ "file": found.file, "line": found.line, "rule": found.rule, "message": found.message })
        })
        .collect();
    let notes: Vec<String> = judged
        .notes
        .iter()
        .map(|note| format!("{}: {note}", jobs::DESIGN))
        .collect();
    let text = json!({ "findings": findings, "notes": notes }).to_string();
    let evidence = run.dir.join(EVIDENCE);
    fs::write(&evidence, &text).map_err(io)?;
    let inputs = identity(run.root, jobs::DESIGN, std::slice::from_ref(&text), &[]);
    let job = Job {
        name: jobs::DESIGN,
        outcome: Outcome::of(judged.findings),
        skipped: false,
        inputs,
        evidence,
    };
    Ok((job, notes))
}
