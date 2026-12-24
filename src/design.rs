//! The design library of a project: its parts need the person's yes, and its pages use its templates.

use crate::approval::{self, Answer, Approved, Given};
use crate::design_imports::Tree;
use crate::design_own::{self as own, Owned};
use crate::design_pages::{self as pages, Page, Reached, Walker};
use crate::design_parts::{self as parts, Lang};
use crate::design_styles as styles;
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
const RULES_FILE: &str = "DESIGN.md";
const PART_RULE: &str = "design-part";
const TEXT_RULE: &str = "design-rules";
const PAGE_RULE: &str = "page-template";
const PART_ACT: &str = "design-part:";
const RULES_ACT: &str = "design-rules:";
/// The act of one yes to all parts that a branch changes.
const MANY_ACT: &str = "design-library";
/// The most changes of parts that are asked for one by one.
const MOST_ASKED: usize = 8;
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

fn under(folders: &[String], path: &str) -> bool {
    folders.iter().any(|folder| {
        path.strip_prefix(folder.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

struct Entry {
    /// The files that declare the part, without the ending of a platform.
    declared: BTreeSet<String>,
    file: String,
    line: u32,
    use_line: String,
}

/// The parts of the library folders at one state.
#[derive(Default)]
struct Library {
    parts: BTreeMap<(Lang, String), Entry>,
    unread: BTreeMap<String, &'static str>,
    /// The variants that each file writes out, with the line of the first of them.
    variants: BTreeMap<String, (BTreeSet<String>, u32)>,
}

/// `Button.native.tsx` and `Button.tsx` are one part on two platforms.
fn without_platform(path: &str) -> String {
    let (stem, end) = path.rsplit_once('.').unwrap_or((path, ""));
    let platforms = [".web", ".native", ".ios", ".android", ".server", ".client"];
    let stem = platforms
        .iter()
        .find_map(|platform| stem.strip_suffix(platform))
        .unwrap_or(stem);
    format!("{stem}.{end}")
}

/// The files that a relative import of `export * from` can mean.
fn beside(file: &str, spec: &str) -> Option<Vec<String>> {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    let path = parts.join("/");
    let endings = ["tsx", "ts", "jsx", "js"];
    let mut found = vec![path.clone()];
    found.extend(endings.iter().map(|end| format!("{path}.{end}")));
    found.extend(endings.iter().map(|end| format!("{path}/index.{end}")));
    Some(found)
}

impl Library {
    fn add(&mut self, file: &str, part: parts::Part) {
        let key = (part.lang, part.name);
        let entry = self.parts.entry(key).or_insert_with(|| Entry {
            declared: BTreeSet::new(),
            file: file.to_owned(),
            line: part.line,
            use_line: part.use_line.clone(),
        });
        if part.is_declared {
            if entry.declared.is_empty() {
                entry.file = file.to_owned();
                entry.line = part.line;
                entry.use_line = part.use_line;
            }
            entry.declared.insert(without_platform(file));
        }
    }

    /// `other` reads a file outside the library that a `export * from` line names.
    fn read(
        folders: &[String],
        files: &[(String, Option<String>)],
        other: &dyn Fn(&str) -> Option<String>,
    ) -> Library {
        let mut library = Library::default();
        for (file, text) in files {
            let Some(text) = text else {
                if parts::read(file, "").is_some() {
                    library
                        .unread
                        .insert(file.clone(), "not read, because it is no regular text file");
                }
                continue;
            };
            let Some(read) = parts::read(file, text) else {
                continue;
            };
            if let Some(why) = read.unread {
                library.unread.insert(file.clone(), why);
            }
            if let Some(line) = read.variants_at {
                let found = (read.variants, line);
                library.variants.insert(file.clone(), found);
            }
            for part in read.parts {
                library.add(file, part);
            }
            for spec in read.stars {
                let relative = spec.starts_with('.').then(|| beside(file, &spec)).flatten();
                let Some(candidates) = relative else {
                    let why = "not read in full, because it hands on all names of a package";
                    library.unread.insert(file.clone(), why);
                    continue;
                };
                if candidates.iter().any(|one| under(folders, one)) {
                    continue;
                }
                let found = candidates
                    .iter()
                    .find_map(|one| Some((one, parts::read(one, &other(one)?)?)));
                match found {
                    Some((from, read)) => {
                        for mut part in read.parts {
                            part.is_declared = false;
                            library.add(from, part);
                        }
                    }
                    None => {
                        let why = "not read in full, because a file that it hands on is not found";
                        library.unread.insert(file.clone(), why);
                    }
                }
            }
        }
        library
    }
}

/// One thing of the library that needs the person's yes.
#[derive(Clone)]
struct Delta {
    /// The part, or the folder.
    subject: String,
    what: &'static str,
    file: String,
    line: Option<u32>,
    /// The folder of the library that holds it.
    folder: String,
    closest: Option<Nearest>,
    /// The variants that a part has at the base, or the digest of the new design rules.
    more: String,
}

/// An existing part, as a finding and a question name it.
#[derive(Clone)]
struct Nearest {
    name: String,
    file: String,
    use_line: String,
}

impl Nearest {
    fn of(name: &str, entry: &Entry) -> Nearest {
        Nearest {
            name: name.to_owned(),
            file: entry.file.clone(),
            use_line: entry.use_line.clone(),
        }
    }

    fn shown(&self) -> String {
        let (name, file) = (&self.name, &self.file);
        if self.use_line.is_empty() {
            format!("{name} ({file})")
        } else {
            format!("{name} ({file}: {})", self.use_line)
        }
    }
}

const ADDED: &str = "new part";
const REMOVED: &str = "removal of the part";
const FOLDER: &str = "new library folder";
const VARIANT: &str = "new variant of the part";
const RULES: &str = "change of the design rules in";

/// The words of a name such as `PromoSpinner` or `promo_spinner`.
pub(crate) fn words_of(name: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut before = ' ';
    for letter in name.chars() {
        if !letter.is_alphanumeric() {
            before = ' ';
            continue;
        }
        let is_new = before == ' ' || letter.is_uppercase() && before.is_lowercase();
        match words.last_mut() {
            Some(word) if !is_new => word.extend(letter.to_lowercase()),
            _ => words.push(letter.to_lowercase().collect()),
        }
        before = letter;
    }
    words
}

fn closest(library: &Library, lang: Lang, name: &str) -> Option<Nearest> {
    let words = words_of(name);
    let score = |(other_lang, other): &(Lang, String)| {
        let shared = words_of(other)
            .iter()
            .filter(|word| words.contains(word))
            .count();
        let (one, two) = (name.to_lowercase(), other.to_lowercase());
        let letters = similar::TextDiff::from_chars(one.as_str(), two.as_str()).ratio();
        (*other_lang == lang, shared, (letters * 1000.0) as u32)
    };
    let others = library.parts.iter().filter(|((_, other), _)| other != name);
    others
        .max_by_key(|(key, _)| score(key))
        .map(|((_, other), entry)| Nearest::of(other, entry))
}

fn folder_of(folders: &[String], file: &str) -> String {
    let found = folders
        .iter()
        .find(|folder| under(std::slice::from_ref(folder), file));
    found.cloned().unwrap_or_else(|| file.to_owned())
}

fn deltas(config: &Config, base: &Library, head: &Library) -> Vec<Delta> {
    let mut found = Vec::new();
    for folder in &config.head.library {
        if !config.base.library.contains(folder) && !under(&config.base.library, folder) {
            found.push(Delta {
                subject: folder.clone(),
                what: FOLDER,
                file: folder.clone(),
                line: None,
                folder: folder.clone(),
                closest: None,
                more: String::new(),
            });
        }
    }
    for (key, entry) in &head.parts {
        let before = base.parts.get(key);
        let is_new = before.is_none_or(|old| entry.declared.len() > old.declared.len().max(1));
        if !is_new || before.is_none() && base.unread.contains_key(&entry.file) {
            continue;
        }
        let fresh = entry
            .declared
            .iter()
            .find(|file| before.is_none_or(|old| !old.declared.contains(*file)));
        let file = fresh.cloned().unwrap_or_else(|| entry.file.clone());
        let second = before.map(|old| Nearest::of(&key.1, old));
        found.push(Delta {
            subject: key.1.clone(),
            what: ADDED,
            line: Some(entry.line),
            folder: folder_of(&config.head.library, &file),
            closest: second.or_else(|| closest(base, key.0, &key.1)),
            file,
            more: String::new(),
        });
    }
    for (key, entry) in &base.parts {
        if head.parts.contains_key(key) || head.unread.contains_key(&entry.file) {
            continue;
        }
        found.push(Delta {
            subject: key.1.clone(),
            what: REMOVED,
            file: entry.file.clone(),
            line: None,
            folder: folder_of(&config.base.library, &entry.file),
            closest: closest(head, key.0, &key.1),
            more: String::new(),
        });
    }
    found.extend(new_variants(config, base, head));
    found
}

/// The variants that a file gains over the base. A file that moved is found again by a part that it declares.
fn new_variants(config: &Config, base: &Library, head: &Library) -> Vec<Delta> {
    let gained = head.variants.iter().filter_map(|(file, (now, line))| {
        let own = without_platform(file);
        let declared = |(_, entry): &(&(Lang, String), &Entry)| entry.declared.contains(&own);
        let parts: Vec<_> = head.parts.iter().filter(declared).map(|it| it.0).collect();
        let moved = || {
            let old = parts.iter().filter_map(|key| base.parts.get(*key));
            old.map(|entry| &entry.file)
                .find_map(|file| base.variants.get(file))
        };
        // A part with no written variants at the base only gets a list of what it does.
        let (before, _) = base.variants.get(file).or_else(moved)?;
        let new: Vec<&str> = now.difference(before).map(String::as_str).collect();
        if new.is_empty() {
            return None;
        }
        let name = parts
            .first()
            .map_or_else(|| parts::file_name_of(file), |(_, name)| name.clone());
        let before: Vec<&str> = before.iter().map(String::as_str).collect();
        Some(Delta {
            subject: format!("{name} {}", new.join(" ")),
            what: VARIANT,
            file: file.clone(),
            line: Some(*line),
            folder: folder_of(&config.head.library, file),
            closest: None,
            more: before.join(" "),
        })
    });
    gained.collect()
}

/// The words of a text, where both marks of a list are one.
fn rule_words(text: &str) -> Vec<&str> {
    let lines = text.lines().map(|line| {
        let line = line.trim_start();
        line.strip_prefix("* ")
            .map_or(("", line), |rest| ("-", rest))
    });
    lines
        .flat_map(|(mark, rest)| mark.split_whitespace().chain(rest.split_whitespace()))
        .collect()
}

/// The written design rules are a part of the design. A line that only breaks elsewhere is no change.
fn new_rules(before: Option<String>, now: Option<String>) -> Option<Delta> {
    let before = before?;
    let now = now.unwrap_or_default();
    (rule_words(&before) != rule_words(&now)).then(|| Delta {
        subject: RULES_FILE.to_owned(),
        what: RULES,
        file: RULES_FILE.to_owned(),
        line: None,
        folder: RULES_FILE.to_owned(),
        closest: None,
        more: crate::tools::sha256_hex(now.as_bytes()),
    })
}

type Files = Vec<(String, Option<String>)>;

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

fn scope(branch: Option<&str>, folder: &str) -> String {
    let scope = branch.map_or_else(
        || format!("library {folder}"),
        |branch| format!("branch {branch}"),
    );
    if scope.chars().count() <= 200 {
        return scope;
    }
    format!("branch {}", crate::tools::sha256_hex(scope.as_bytes()))
}

enum Standing {
    Yes,
    No(String),
    Open(String),
    NotAsked,
}

/// The act of a question. It holds at most 200 characters.
fn act(delta: &Delta) -> String {
    if delta.what == RULES {
        let digest = delta.more.get(..12).unwrap_or(&delta.more);
        return format!("{RULES_ACT}{digest}");
    }
    let act = format!("{PART_ACT}{}", delta.subject);
    if act.chars().count() <= 200 {
        return act;
    }
    format!("{PART_ACT}{}", crate::tools::sha256_hex(act.as_bytes()))
}

fn standing(root: &Path, delta: &Delta, branch: Option<&str>) -> Result<Standing, CheckError> {
    let scope = scope(branch, &delta.folder);
    let answer = approval::find(root, &act(delta), &scope).map_err(CheckError)?;
    Ok(match answer {
        Answer::Yes(given) if is_own(delta, &scope, &given)? => Standing::Yes,
        Answer::Yes(_) => Standing::NotAsked,
        Answer::No(given) | Answer::Chosen(given) => Standing::No(given.id),
        Answer::Open(id) => Standing::Open(id),
        Answer::NotAsked => Standing::NotAsked,
    })
}

/// Whether the person answered the question of this delta. The file and the closest part can be others by now, and no other word can.
fn is_own(delta: &Delta, scope: &str, given: &Given) -> Result<bool, CheckError> {
    let (question, ..) = words(delta);
    let start = question
        .split_once('(')
        .map_or(question.as_str(), |(start, _)| start);
    let id = approval::id_of(&record(delta, scope, &given.question)).map_err(CheckError)?;
    Ok(given.question.starts_with(start) && id == given.id)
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

/// Whether the answers of other branches hold a yes to this change. The variants of a part can come from more than one task.
fn is_approved(delta: &Delta, answers: &[Approved]) -> Result<bool, CheckError> {
    if delta.what != RULES {
        for answer in answers.iter().filter(|answer| answer.act == MANY_ACT) {
            if is_for_many(&answer.scope, &answer.given)? {
                return Ok(true);
            }
        }
    }
    let whole = act(delta);
    let mut open: BTreeSet<&str> = delta.subject.split_whitespace().skip(1).collect();
    for Approved {
        act: own,
        scope,
        given,
    } in answers
    {
        if *own == whole && is_own(delta, scope, given)? {
            return Ok(true);
        }
        let mut part = delta.clone();
        if let Some(subject) = own.strip_prefix(PART_ACT) {
            subject.clone_into(&mut part.subject);
        }
        let mut words = part.subject.split_whitespace();
        if delta.what == VARIANT
            && words.next() == delta.subject.split_whitespace().next()
            && is_own(&part, scope, given)?
        {
            for word in words {
                open.remove(word);
            }
        }
    }
    Ok(delta.what == VARIANT && open.is_empty())
}

const MANY_START: &str = "Let this branch change the design library in many places?";

/// The question on all changes of parts at once. Its counts are those of the time when it was asked.
fn many_record(scope: &str, question: &str) -> String {
    json!({
        "act": MANY_ACT,
        "scope": scope,
        "question": question,
        "options": [
            {"label": "Yes", "consequence": "Each change of a part in this branch stands, also a later one."},
            {"label": "No", "consequence": "The library keeps its parts, and the task uses them."},
        ],
        "recommended": 2,
        "kind": "act",
    })
    .to_string()
}

fn is_for_many(scope: &str, given: &Given) -> Result<bool, CheckError> {
    let id = approval::id_of(&many_record(scope, &given.question)).map_err(CheckError)?;
    Ok(given.question.starts_with(MANY_START) && id == given.id)
}

/// What the person said to the question on all changes of parts.
fn standing_of_many(root: &Path, scope: &str) -> Result<Standing, CheckError> {
    let answer = approval::find(root, MANY_ACT, scope).map_err(CheckError)?;
    Ok(match answer {
        Answer::Yes(given) if is_for_many(scope, &given)? => Standing::Yes,
        Answer::No(given) => Standing::No(given.id),
        Answer::Open(id) => Standing::Open(id),
        _ => Standing::NotAsked,
    })
}

/// The number of the changes of each kind, and the first names.
fn many_said(deltas: &[&Delta]) -> String {
    let kinds = [
        (ADDED, "new parts"),
        (VARIANT, "parts with new variants"),
        (REMOVED, "removed parts"),
        (FOLDER, "new library folders"),
    ];
    let counts = kinds.iter().filter_map(|(what, words)| {
        let count = deltas.iter().filter(|delta| delta.what == *what).count();
        (count > 0).then(|| format!("{count} {words}"))
    });
    let counts: Vec<String> = counts.collect();
    let names = deltas.iter().take(NAMED).map(|delta| {
        let name = delta.subject.split_whitespace().next().unwrap_or_default();
        name.chars().take(60).collect::<String>()
    });
    let names: Vec<String> = names.collect();
    format!("{}. The first are {}", counts.join(", "), names.join(", "))
}

/// What the person said to each change. The yes of a task also counts in a release, for a change that landed as the person saw it.
fn standings(
    root: &Path,
    deltas: Vec<Delta>,
    branch: Option<&str>,
    landed: impl FnOnce() -> Result<Vec<Delta>, CheckError>,
) -> Result<Vec<Asked>, CheckError> {
    let mut all = Vec::new();
    for delta in deltas {
        let standing = standing(root, &delta, branch)?;
        all.push((delta, standing));
    }
    let is_open = |standing: &Standing| matches!(standing, Standing::NotAsked | Standing::Open(_));
    if !all.iter().any(|(_, standing)| is_open(standing)) {
        return Ok(all);
    }
    let has_all = match branch {
        Some(_) => matches!(standing_of_many(root, &scope(branch, ""))?, Standing::Yes),
        None => false,
    };
    if has_all {
        for (delta, standing) in &mut all {
            if is_open(standing) && delta.what != RULES {
                *standing = Standing::Yes;
            }
        }
    }
    let landed = landed()?;
    if landed.is_empty() {
        return Ok(all);
    }
    let starts = [PART_ACT, RULES_ACT, MANY_ACT];
    let wanted = |act: &str| starts.iter().any(|start| act.starts_with(start));
    let answers = approval::approved(root, &wanted).map_err(CheckError)?;
    for (delta, standing) in &mut all {
        let is_same =
            |old: &Delta| (old.what, &old.file, act(old)) == (delta.what, &delta.file, act(delta));
        if is_open(standing) && landed.iter().any(is_same) && is_approved(delta, &answers)? {
            *standing = Standing::Yes;
        }
    }
    Ok(all)
}

/// The question on one delta, and what a yes and a no do.
fn words(delta: &Delta) -> (String, &'static str, &'static str) {
    let (subject, file) = (&delta.subject, &delta.file);
    let nearest = delta.closest.as_ref().map_or_else(
        || "The library holds no other part.".to_owned(),
        |part| format!("The closest part is {}.", part.shown()),
    );
    let (question, yes, no) = match delta.what {
        VARIANT => (
            format!(
                "Add new variants to a part of the design library: {subject} ({file})? It has these: {}.",
                delta.more
            ),
            "The part has these variants too.",
            "The task uses the variants that exist.",
        ),
        RULES => (
            format!("Change the design rules in {subject} as this change does?"),
            "Each screen follows the changed rules.",
            "The design rules stay as they are.",
        ),
        ADDED => (
            format!("Add the new part {subject} ({file}) to the design library? {nearest}"),
            "The part stays in the library.",
            "The task uses the parts that exist.",
        ),
        REMOVED => (
            format!("Remove the part {subject} ({file}) from the design library? {nearest}"),
            "The part leaves the library.",
            "The part stays.",
        ),
        _ => (
            format!("Make the folder {subject} a part of the design library?"),
            "Its parts are parts of the design.",
            "The library keeps its folders.",
        ),
    };
    let question: String = question.chars().take(1000).collect();
    (question.trim().to_owned(), yes, no)
}

/// The record of `hard-eng ask` for one delta.
fn record(delta: &Delta, scope: &str, question: &str) -> String {
    let (_, yes, no) = words(delta);
    json!({
        "act": act(delta),
        "scope": scope,
        "question": question,
        "options": [
            {"label": "Yes", "consequence": yes},
            {"label": "No", "consequence": no},
        ],
        "recommended": 2,
        "kind": "act",
    })
    .to_string()
}

fn said(delta: &Delta) -> String {
    match delta.what {
        FOLDER => FOLDER.to_owned(),
        what => format!("{what} {}", delta.subject),
    }
}

fn answered(standing: &Standing) -> String {
    match standing {
        Standing::No(id) => format!(". The person said no (question {id})"),
        Standing::Open(id) => format!(". Question {id} waits for the answer"),
        _ => String::new(),
    }
}

fn message(delta: &Delta, standing: &Standing) -> String {
    let answered = answered(standing);
    let nearest = match (&delta.closest, delta.what) {
        (Some(part), _) => format!(". Closest part: {}", part.shown()),
        (None, VARIANT) => format!(". It has these: {}", delta.more),
        (None, _) => String::new(),
    };
    format!("{} needs the person's yes{answered}{nearest}", said(delta))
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
    let mut base_files = texts_at(root, base, &config.base.library)?;
    base_files.sort();
    let is_same = config.base.library == config.head.library && base_files == head_files;
    let mut deltas = if is_same && !has_outside.get() {
        Vec::new()
    } else {
        let before = Library::read(&config.base.library, &base_files, &|path| {
            read_at(root, base, path)
        });
        deltas(config, &before, &head)
    };
    let rules = read_at(root, base, RULES_FILE);
    deltas.extend(new_rules(rules, read_now(root, RULES_FILE)));
    Ok((deltas, head))
}

type Asked = (Delta, Standing);

/// The changes of parts that get one question together, and those that get their own.
fn many_of(owed: Vec<&Asked>) -> (Vec<&Delta>, Vec<&Asked>) {
    let is_one_of_many =
        |(delta, standing): &Asked| delta.what != RULES && !matches!(standing, Standing::No(_));
    let count = owed.iter().filter(|one| is_one_of_many(one)).count();
    if count <= MOST_ASKED {
        return (Vec::new(), owed);
    }
    let (many, single): (Vec<_>, Vec<_>) = owed.into_iter().partition(|one| is_one_of_many(one));
    (many.into_iter().map(|(delta, _)| delta).collect(), single)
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
    let before = library(base, &config.base.library)?;
    let after = library(head, &config.head.library)?;
    let [rules, new] = [base, head].map(|rev| read_at(root, rev, RULES_FILE));
    let mut deltas = deltas(&config, &before, &after);
    deltas.extend(new_rules(rules, new));
    Ok(deltas)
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
    let (many, single) = many_of(owed.collect());
    let mut said: Vec<String> = single
        .iter()
        .map(|(delta, _)| format!("the {} {}", delta.what, delta.subject))
        .collect();
    if !many.is_empty() {
        said.push(format!("the change of {} parts", many.len()));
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
        // With no branch each folder has its own scope, so each change keeps its own question.
        let (many, single) = match branch {
            Some(_) => many_of(all.iter().collect()),
            None => (Vec::new(), all.iter().collect()),
        };
        if let Some(first) = many.first() {
            let scope = scope(branch.as_deref(), "");
            let standing = standing_of_many(run.root, &scope)?;
            let said = many_said(&many);
            self.findings.push(Location {
                file: first.file.clone(),
                line: first.line,
                rule: Some(PART_RULE.to_owned()),
                message: Some(format!(
                    "{} changes of parts need the person's yes{}: {said}",
                    many.len(),
                    answered(&standing)
                )),
            });
            if !matches!(standing, Standing::No(_)) {
                let question = format!(
                    "{MANY_START} It has {said}. The yes also holds for the parts that this branch changes later."
                );
                asks.push(format!(
                    "take the changes back that the task does not need. For the others ask the person one time:\nhard-eng ask <<'ASK'\n{}\nASK",
                    many_record(&scope, &question)
                ));
            }
        }
        for (delta, standing) in single {
            let rule = if delta.what == RULES {
                TEXT_RULE
            } else {
                PART_RULE
            };
            self.findings.push(Location {
                file: delta.file.clone(),
                line: delta.line,
                rule: Some(rule.to_owned()),
                message: Some(message(delta, standing)),
            });
            if !matches!(standing, Standing::No(_)) {
                let (change, exists) = match delta.what {
                    RULES => (
                        format!("change of {RULES_FILE}"),
                        "a value that it already holds",
                    ),
                    _ => (said(delta), "a part and a variant that exist"),
                };
                asks.push(format!(
                    "take the {change} back when the task does not need it, or use {exists}. Only when neither is enough, ask the person:\nhard-eng ask <<'ASK'\n{}\nASK",
                    record(delta, &scope(branch.as_deref(), &delta.folder), &words(delta).0)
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
        let (findings, unjudged) = styles::judge(run.root, run.base, run.changes, &library, tree)?;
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
