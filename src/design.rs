//! The design library of a project: its parts need the person's yes, and its pages use its templates.

use crate::design_imports::Tree;
pub(crate) use crate::design_library::words_of;
use crate::design_library::{
    Delta, Files, Library, RULES_FILE, What, deltas, dropped_pages, new_rules, under,
};
use crate::design_own::{self as own, Owned};
use crate::design_pages::{self as pages, Page, Reached, Walker};
use crate::design_styles as styles;
use crate::design_yes::{Standing, record, said, split, standings};
use crate::git::{self, Change};
use crate::jobs;
use crate::project::{Project, Screens};
use crate::report::{Location, Outcome};
use crate::work::{CheckError, Job, identity, io};
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub(crate) const EVIDENCE: &str = "design.evidence.json";
const FILE: &str = "hard-eng.json";
const PART_RULE: &str = "design-part";
const TEXT_RULE: &str = "design-rules";
const PAGE_RULE: &str = "page-template";
const NAMED: usize = 8;

/// The screen folders at the base and at the head.
pub(crate) struct Config {
    pub base: Screens,
    pub head: Screens,
    note: Option<String>,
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

/// `None`: neither the base nor the head names a screen folder, so there is no job.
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
    let is_off = is_empty(&before) && is_empty(&head);
    Ok((!is_off).then_some(Config {
        base: before,
        head,
        note,
    }))
}

pub(crate) fn expected(config: Option<&Config>) -> Option<jobs::Expected> {
    config.map(|_| jobs::Expected {
        workflow: jobs::WORKFLOW.to_owned(),
        job: jobs::DESIGN.to_owned(),
    })
}

fn texts_at(root: &Path, rev: &str, folders: &[String]) -> Result<Files, CheckError> {
    let found = git::texts_at(root, rev, folders)?.into_iter();
    Ok(found
        .map(|(path, bytes)| (path, String::from_utf8(bytes).ok()))
        .collect())
}

fn read_at(root: &Path, rev: &str, path: &str) -> Option<String> {
    let bytes = git::file_at(root, rev, path).ok().flatten()?;
    String::from_utf8(bytes).ok()
}

pub(crate) fn read_now(root: &Path, path: &str) -> Option<String> {
    String::from_utf8(git::read_project_file(root, path)?).ok()
}

/// The files of the folders as they stand on the disk, and a note for each folder with none.
pub(crate) fn files_now(
    root: &Path,
    folders: &[String],
    notes: &mut Vec<String>,
) -> Result<Files, CheckError> {
    let mut found = BTreeMap::new();
    for folder in folders {
        let paths = git::tree_paths(root, folder)?;
        if paths.is_empty() {
            notes.push(format!("the screen folder {folder} holds no file"));
        }
        for path in paths {
            let text = read_now(root, &path);
            found.insert(path, text);
        }
    }
    Ok(found.into_iter().collect())
}

/// The changes that the integration branch took in between the base and the head. A task that starts from this branch has none, and a release has them all.
fn landed(root: &Path, base: &str, head: &str) -> Result<Vec<Delta>, CheckError> {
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
    match point {
        Some(point) if point != base => between(root, base, &point),
        _ => Ok(Vec::new()),
    }
}

fn message(delta: &Delta, standing: &Standing) -> String {
    let nearest = match (&delta.closest, delta.what) {
        (Some(part), _) => format!(". Closest part: {}", part.shown()),
        (None, What::Variant) => format!(". It has these: {}", delta.more),
        (None, _) => String::new(),
    };
    let answered = answered(standing);
    format!("{} needs the person's yes{answered}{nearest}", said(delta))
}

fn answered(standing: &Standing) -> String {
    match standing {
        Standing::No(id) => format!(". The person said no (question {id})"),
        Standing::Open(id) => format!(". Question {id} waits for the answer"),
        _ => String::new(),
    }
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

fn rules_now(root: &Path) -> Option<String> {
    match fs::read_link(root.join(RULES_FILE)) {
        Ok(link) => read_now(root, &target(link.to_str()?)?),
        Err(_) => read_now(root, RULES_FILE),
    }
}

/// What changed in the parts. A library that is the same at both states is not read a second time.
fn library_changes(
    root: &Path,
    base: &str,
    config: &Config,
    head_files: &Files,
    head: &Library,
    has_outside: bool,
) -> Result<Vec<Delta>, CheckError> {
    // An old part of a new library folder is no new part, so the base is read there too.
    let folders = union(&config.base.library, &config.head.library);
    let mut files = texts_at(root, base, &folders)?;
    files.sort();
    let is_same = config.base.library == config.head.library && files == *head_files;
    if is_same && !has_outside {
        return Ok(Vec::new());
    }
    let before = Library::read(&folders, &files, &|path| read_at(root, base, path));
    Ok(deltas(&config.base, &config.head, &before, head))
}

/// The changes of the library from the base to the head, which is the work tree.
fn library_now(
    root: &Path,
    base: &str,
    config: &Config,
    notes: &mut Vec<String>,
) -> Result<(Vec<Delta>, Library), CheckError> {
    let head_files = files_now(root, &config.head.library, notes)?;
    let has_outside = Cell::new(false);
    let head = Library::read(&config.head.library, &head_files, &|path| {
        has_outside.set(true);
        read_now(root, path)
    });
    // The empty tree, against which the whole project is judged, is no commit, and nothing changed since it.
    if git::resolve(root, base).is_err() {
        return Ok((Vec::new(), head));
    }
    let mut found = library_changes(root, base, config, &head_files, &head, has_outside.get())?;
    let is_used = |folder: &str| git::tree_paths(root, folder).is_ok_and(|all| !all.is_empty());
    found.extend(dropped_pages(&config.base, &config.head, &is_used));
    found.extend(new_rules(
        rules_at(root, base)?.as_deref(),
        rules_now(root).as_deref(),
    ));
    Ok((found, head))
}

fn project_at(root: &Path, rev: &str) -> Result<Option<Project>, CheckError> {
    project_in(git::file_at(root, rev, FILE)?).map_err(|why| CheckError(format!("{FILE}: {why}")))
}

/// The changes of the library from one commit to a later one.
fn between(root: &Path, base: &str, head: &str) -> Result<Vec<Delta>, CheckError> {
    let screens = |project: Option<Project>| project.and_then(|project| project.screens);
    let config = Config {
        base: screens(project_at(root, base).ok().flatten()).unwrap_or_default(),
        head: screens(project_at(root, head)?).unwrap_or_default(),
        note: None,
    };
    if is_empty(&config.base) && is_empty(&config.head) {
        return Ok(Vec::new());
    }
    let library = |rev: &str, folders: &[String]| {
        let files = texts_at(root, rev, folders)?;
        Ok::<_, CheckError>(Library::read(folders, &files, &|path| {
            read_at(root, rev, path)
        }))
    };
    let folders = union(&config.base.library, &config.head.library);
    let before = library(base, &folders)?;
    let after = library(head, &config.head.library)?;
    let mut found = deltas(&config.base, &config.head, &before, &after);
    let is_used = |folder: &str| git::files_at(root, head, folder).is_ok_and(|all| !all.is_empty());
    found.extend(dropped_pages(&config.base, &config.head, &is_used));
    let [old, new] = [rules_at(root, base)?, rules_at(root, head)?];
    found.extend(new_rules(old.as_deref(), new.as_deref()));
    Ok(found)
}

/// What `hard-eng decide` still needs from the person: the CI run that it reads holds no answer.
pub(crate) fn unsettled(
    root: &Path,
    base: &str,
    head: &str,
    branch: Option<&str>,
) -> Result<Vec<String>, CheckError> {
    let landed = || landed(root, base, head);
    let all = standings(root, between(root, base, head)?, branch, landed)?;
    let owed = all
        .iter()
        .filter(|(_, standing)| !matches!(standing, Standing::Yes));
    let (many, single) = split(root, owed.collect(), branch)?;
    let each = single
        .iter()
        .map(|(delta, _)| format!("the {}", said(delta)));
    let mut said: Vec<String> = each.collect();
    if let Some(many) = many {
        said.push(format!("the change of {} parts", many.deltas.len()));
    }
    Ok(said)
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
    fn parts(&mut self, run: &Run<'_>, deltas: Vec<Delta>) -> Result<(), CheckError> {
        if run.in_ci {
            let owed: Vec<String> = deltas
                .iter()
                .map(|delta| format!("{} ({})", said(delta), delta.file))
                .collect();
            if !owed.is_empty() {
                self.notes.push(format!(
                    "{} changes of the library need the person's yes, which a CI runner does not hold, so `hard-eng decide` and `hard-eng merge` judge them on the person's machine: {}",
                    owed.len(),
                    named(&owed)
                ));
            }
            return Ok(());
        }
        let branch = git::branch(run.root)?;
        let mut asks = Vec::new();
        let landed = || landed(run.root, run.base, &git::resolve(run.root, "HEAD")?);
        let mut all = standings(run.root, deltas, branch.as_deref(), landed)?;
        all.retain(|(_, standing)| !matches!(standing, Standing::Yes));
        let (many, single) = split(run.root, all.iter().collect(), branch.as_deref())?;
        if let Some(many) = &many
            && let Some(first) = many.deltas.first()
        {
            self.findings.push(Location {
                file: first.file.clone(),
                line: first.line,
                rule: Some(PART_RULE.to_owned()),
                message: Some(format!(
                    "{} changes of parts need the person's yes{}: {}",
                    many.deltas.len(),
                    answered(&many.standing),
                    many.said
                )),
            });
            if !matches!(many.standing, Standing::No(_)) {
                asks.push(format!(
                    "take the changes back that the task does not need. For the others ask the person one time:\nhard-eng ask <<'ASK'\n{}\nASK",
                    many.record
                ));
            }
        }
        for (delta, standing) in single {
            let rule = match delta.what {
                What::Rules => TEXT_RULE,
                What::Pages => PAGE_RULE,
                _ => PART_RULE,
            };
            self.findings.push(Location {
                file: delta.file.clone(),
                line: delta.line,
                rule: Some(rule.to_owned()),
                message: Some(message(delta, standing)),
            });
            if !matches!(standing, Standing::No(_)) {
                let exists = match delta.what {
                    What::Rules => ", or use a value that it already holds",
                    What::Pages => "",
                    _ => ", or use a part and a variant that exist",
                };
                let change = match delta.what {
                    What::Rules => format!("change of {RULES_FILE}"),
                    _ => said(delta),
                };
                asks.push(format!(
                    "take the {change} back when the task does not need it{exists}. Only when that is not enough, ask the person:\nhard-eng ask <<'ASK'\n{}\nASK",
                    record(delta, branch.as_deref())
                ));
            }
        }
        self.notes.extend(asks);
        Ok(())
    }
}

/// The pages that are not at the base under their path or under the path that they came from.
fn new_pages<'p>(
    run: &Run<'_>,
    tree: &Tree<'_>,
    folders: &[String],
    found: &'p [String],
) -> Result<BTreeSet<&'p str>, CheckError> {
    let all = found.iter().map(String::as_str);
    if git::resolve(run.root, run.base).is_err() {
        return Ok(all.collect());
    }
    let before: BTreeSet<String> = git::files_at(run.root, run.base, ".")?
        .into_iter()
        .collect();
    let mut new: BTreeSet<&str> = all.filter(|path| !before.contains(*path)).collect();
    if let Some(now) = run.tree
        && run.changes.iter().any(|change| change.deleted)
        && !new.is_empty()
    {
        for (path, (from, _)) in git::renamed(run.root, run.base, now, &new)? {
            if under(folders, &from) && matches!(pages::page_of(tree, &from), Page::Yes(_)) {
                new.remove(path.as_str());
            }
        }
    }
    Ok(new)
}

impl Judged {
    fn styles(&mut self, run: &Run<'_>, tree: &Tree<'_>) -> Result<(), CheckError> {
        let library = union(&run.config.base.library, &run.config.head.library);
        let (findings, unjudged) =
            styles::judge(run.root, run.base, run.tree, run.changes, &library, tree)?;
        self.findings.extend(findings);
        if !unjudged.is_empty() {
            self.notes
                .push(format!("styles of parts not judged: {}", named(&unjudged)));
        }
        Ok(())
    }

    fn pages(&mut self, run: &Run<'_>, tree: Tree<'_>) -> Result<(), CheckError> {
        let config = run.config;
        let folders = union(&config.base.pages, &config.head.pages);
        let library = union(&config.base.library, &config.head.library);
        if folders.is_empty() {
            return Ok(());
        }
        let read = |path: &str| read_now(run.root, path);
        let library_files: Files = tree
            .files
            .iter()
            .filter(|path| under(&library, path))
            .map(|path| (path.clone(), read(path)))
            .collect();
        let templates = pages::templates(&library, &library_files);
        let found: Vec<String> = tree
            .files
            .iter()
            .filter(|path| under(&folders, path) && !under(&library, path))
            .cloned()
            .collect();
        let new = new_pages(run, &tree, &folders, &found)?;
        let is_changed = |path: &str| run.changes.iter().any(|change| change.path == path);
        let mut walker = Walker::new(tree, &templates);
        let (mut old, mut unjudged, mut unjudged_old) = (Vec::new(), Vec::new(), 0);
        let mut without_frame = Vec::new();
        for path in &found {
            let app = match pages::page_of(&walker.tree, path) {
                Page::Yes(app) => app,
                Page::Unjudged(why) if is_changed(path) => {
                    unjudged.push(format!("{path} ({why})"));
                    continue;
                }
                Page::Unjudged(_) | Page::No => continue,
            };
            let Some(frame) = pages::usable(&walker.tree, &templates, app, path) else {
                without_frame.push(path.clone());
                continue;
            };
            let frame = format!("{} ({})", frame.name, frame.file);
            match walker.page(app, path) {
                Reached::Template | Reached::Nothing => {}
                Reached::Bare if new.contains(path.as_str()) => self.findings.push(Location {
                    file: path.clone(),
                    line: None,
                    rule: Some(PAGE_RULE.to_owned()),
                    message: Some(format!(
                        "the page uses no template of the library. Use {frame}, directly or through its layout, or add a template that fits this page"
                    )),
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
        if !without_frame.is_empty() {
            self.notes.push(format!(
                "the library holds no page template that these pages can import, so they are not judged: {}",
                named(&without_frame)
            ));
        }
        Ok(())
    }
}

pub(crate) fn job(run: &Run<'_>) -> Result<(Job, Vec<String>), CheckError> {
    let mut judged = Judged::default();
    judged.notes.extend(run.config.note.clone());
    let (deltas, head) = library_now(run.root, run.base, run.config, &mut judged.notes)?;
    let unread: Vec<String> = head
        .unread
        .iter()
        .filter(|(file, _)| run.changes.iter().any(|change| change.path == **file))
        .map(|(file, why)| format!("{file} {why}"))
        .collect();
    if !unread.is_empty() {
        judged.notes.push(named(&unread));
    }
    judged.parts(run, deltas)?;
    let read = |path: &str| read_now(run.root, path);
    let tree = Tree::new(git::tree_paths(run.root, ".")?.into_iter().collect(), &read);
    judged.styles(run, &tree)?;
    let parts = head.parts.iter();
    let owned = Owned::of(parts.map(|((lang, name), entry)| (*lang, &**name, &*entry.file)));
    let library = union(&run.config.base.library, &run.config.head.library);
    judged.findings.extend(own::judge(
        run.root,
        run.base,
        run.changes,
        &library,
        &owned,
        &read,
    )?);
    judged.pages(run, tree)?;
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
    let outcome = match judged.findings.len() {
        0 => Outcome::Pass,
        count => Outcome::Findings {
            count,
            locations: judged.findings,
        },
    };
    let job = Job {
        name: jobs::DESIGN,
        outcome,
        skipped: false,
        inputs,
        evidence,
    };
    Ok((job, notes))
}
