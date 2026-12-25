use crate::by_tool::ByTool;
use crate::deploy_change::{Before, Weighed};
use crate::deploy_start;
use crate::design;
use crate::docs::{self, Project};
use crate::foreign;
use crate::git::{self, Added, Change, Texts};
use crate::jobs;
use crate::local_backend;
use crate::own_screens;
use crate::pin_files;
use crate::project::Screens;
use crate::reformatted::Reformatted;
use crate::report::{self, Format, JsonPlaces, JsonSpec, JsonType, Location, Outcome};
use crate::rule_exceptions;
use crate::rule_exceptions::screens::LeftOut;
use crate::rules::{self, Context, Engine, PartialFile, Reading};
use crate::schema_step;
use crate::self_start;
use crate::server_lists;
use crate::style::{self, Design};
use crate::work::{CheckError, Job, has_modules_folder, identity, io};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

const WORKERS: usize = 8;
pub(crate) const EVIDENCE: &str = "own-rules.evidence.json";
const NOTED_FILES: usize = 10;
const EACH_STACK: &[&str] = &["dart", "javascript", "swift", "typescript"];
const WEB: &[&str] = &["javascript", "typescript"];
const NOT_READ: [(&str, &[&str]); 6] = [
    ("ui-atomic-layers", WEB),
    ("ui-base-elements-in-library", WEB),
    ("ui-disclosure-part", WEB),
    ("ui-loading-states", WEB),
    ("ui-screen-styling", EACH_STACK),
    ("ui-typed-values", EACH_STACK),
];
const NO_SCREENS: &str = "the project names no screen folders";
const NO_PAGES: &str = "the project names no page folder";
const NO_LIBRARY: &str = "the project names no library folder";

/// Why a rule reads nothing with these folders. A library part is UI, and it is never a screen.
fn unread_without(rule: &str, screens: &Screens) -> Option<&'static str> {
    let has_pages = !screens.pages.is_empty();
    let has_library = !screens.library.is_empty();
    match rule {
        _ if !has_pages && !has_library => Some(NO_SCREENS),
        "ui-atomic-layers" => (!has_library).then_some(NO_LIBRARY),
        "ui-loading-states" | "ui-typed-values" => None,
        _ => (!has_pages).then_some(NO_PAGES),
    }
}

/// Why the folders of the project let no check read this rule.
fn without_folders(rule: &str, screens: &Screens) -> Option<&'static str> {
    let is_named = |(name, _): &(&str, _)| *name == rule;
    let needs_folders = NOT_READ.iter().any(is_named);
    needs_folders
        .then(|| unread_without(rule, screens))
        .flatten()
}

const NO_FILE: &str = "the project holds no file for it";
/// The rules about deploys. The program reads them with code of its own and not with a pattern.
const DEPLOYS: [&str; 4] = [
    deploy_start::BY_BRANCH,
    deploy_start::BY_REQUEST,
    deploy_start::MIXED,
    deploy_start::REPEATED,
];

/// Why no check reads this rule. `None`: the program holds no such rule.
pub(crate) fn why_not_read(rule: &str, screens: &Screens) -> Option<&'static str> {
    if let Some(why) = without_folders(rule, screens) {
        return Some(why);
    }
    let is_known =
        DEPLOYS.contains(&rule) || Engine::embedded().is_ok_and(|all| all.ids().contains(rule));
    is_known.then_some(NO_FILE)
}

/// The one rule that reads settings files and no syntax.
const SHELL_SETTINGS: &str = "shellcheckrc-guard";

/// Whether the rule can read this file in one of the places that a project can name for it.
fn can_read(engine: &Engine, rule: &str, file: &str) -> bool {
    let library = Context {
        library: true,
        ..Context::default()
    };
    let ui = Context {
        ui: true,
        ..Context::default()
    };
    if rule == SHELL_SETTINGS {
        return rules::reading(file) == Some(Reading::Settings);
    }
    [Context::default(), library, ui]
        .into_iter()
        .any(|context| engine.reads(rule, file, context))
}

/// The rules of `named` that a check reads. With `files`, only the ones that read one of them.
pub(crate) fn read_of(
    named: BTreeSet<String>,
    screens: &Screens,
    files: Option<&BTreeSet<String>>,
) -> Result<BTreeSet<String>, CheckError> {
    let engine = Engine::embedded().map_err(CheckError)?;
    let ids = engine.ids();
    let has = |is_read: &dyn Fn(&str) -> bool| {
        files.is_none_or(|files| files.iter().any(|file| is_read(file)))
    };
    Ok(named
        .into_iter()
        .filter(|rule| {
            if DEPLOYS.contains(&rule.as_str()) {
                return has(&deploy_start::is_deploy_file);
            }
            ids.contains(rule)
                && without_folders(rule, screens).is_none()
                && has(&|file| can_read(&engine, rule, file))
        })
        .collect())
}

/// Rules whose findings on real code were mostly wrong in one language. The engine still reads them.
const OFF: [(&str, &str, &str); 2] = [
    (
        "hot-path-sequential-awaits",
        "dart",
        "most findings on real code were waits in an order that the code needs",
    ),
    (
        "ui-loading-states",
        "json",
        "a text in a translation file does not tell how the screen shows it",
    ),
];
const REGEX: &str = "hot-path-regex-in-function";
const CLOCK: &str = "real-clock-tests";
const WAIT: &str = "fixed-waits-tests";
/// How far above a wait the head of its loop can stand.
const LOOP_HEAD: usize = 3;

pub(crate) const GENERATED: &str = "not judged, written by a tool";
pub(crate) fn files(count: usize) -> String {
    let word = if count == 1 { "file" } else { "files" };
    format!("{count} {word}")
}

pub(crate) fn others(count: usize) -> &'static str {
    if count == 1 { "" } else { " and others" }
}

const OVERGROWN: &str = "not judged, larger or deeper than the YAML grammar can read";
const FAILED: &str = "not judged, the engine gave an error";
const TEMPLATE: &str = "not judged in full, a template and not plain YAML";
const DIALECT: &str =
    "not judged in full, with SCSS or Less forms that the CSS grammar cannot read";

pub(crate) struct Run<'a> {
    pub(crate) project: Project<'a>,
    pub(crate) dir: &'a Path,
    pub(crate) base: &'a str,
    pub(crate) tree: &'a str,
    pub(crate) added: &'a Added,
    pub(crate) reformatted: &'a Reformatted<'a>,
    pub(crate) texts: BTreeMap<String, Texts>,
}

pub(crate) fn is_ruled(root: &Path, path: &str) -> bool {
    !has_modules_folder(path)
        && !foreign::is_foreign(root, path)
        && (rules::reading(path).is_some()
            || server_lists::is_list(path)
            || pin_files::is_one(path)
            || schema_step::is_schema(path))
}

fn ruled<'a>(root: &Path, changes: &'a [Change]) -> impl Iterator<Item = &'a str> {
    let left = changes.iter().filter(|change| !change.deleted);
    left.map(|change| change.path.as_str())
        .filter(move |path| is_ruled(root, path))
}

/// A removed path can be the base of a renamed file in another language.
fn languages<'a>(root: &Path, changes: &'a [Change]) -> impl Iterator<Item = &'a str> {
    let paths = changes.iter().map(|change| change.path.as_str());
    paths.filter(move |path| is_ruled(root, path))
}

/// A deleted schema file counts too, because its removal is a finding.
pub(crate) fn reads(project: &Project<'_>) -> bool {
    let changes = project.changes;
    // A lost file of the pin is a finding too.
    ruled(project.root, changes).next().is_some()
        || changes.iter().any(|change| pin_files::is_one(&change.path))
        || local_backend::reads(changes)
        || changes.iter().any(|one| schema_step::may_read(&one.path))
        || crate::plain_http::reads(changes)
        || project.needs_documents()
}

/// Whether the job uses the texts of the changed file.
pub(crate) fn keeps(root: &Path, path: &str) -> bool {
    is_ruled(root, path) || docs::keeps(path)
}

fn ending(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, end)| end)
}

/// What an added line in an unread part of the file means.
#[derive(PartialEq, Eq)]
enum Unread {
    Blocks,
    Named,
    NotJudged(&'static str),
}

/// Only a language whose valid files the grammar read in full blocks, see the table in limits.md.
fn unread_in(path: &str, text: &str) -> Unread {
    match ending(path) {
        "dart" => Unread::Blocks,
        "yml" | "yaml" if is_template(path, text) => Unread::NotJudged(TEMPLATE),
        "yml" | "yaml" => Unread::Blocks,
        "scss" | "less" => Unread::NotJudged(DIALECT),
        _ => Unread::Named,
    }
}

/// A host reads its workflows and actions as plain YAML, with `${{ }}` for its own values.
fn is_template(path: &str, text: &str) -> bool {
    let is_marked = |(at, _): (usize, &str)| !text.get(..at).is_some_and(|it| it.ends_with('$'));
    !path.starts_with(".github/")
        && path != ".gitlab-ci.yml"
        && (text.contains("{%") || text.match_indices("{{").any(is_marked))
}

/// The YAML grammar counts lines and columns in 16 bits, a CRLF as two lines, and stops the program at 254 open blocks.
/// Each mark that can open a block counts as open until a line starts at its column or before it, so the count is never too low.
fn outgrows(path: &str, text: &str) -> bool {
    const PLACES: usize = 32_767;
    const BLOCKS: usize = 250;
    if !matches!(ending(path), "yml" | "yaml") {
        return false;
    }
    if text.matches(['\r', '\n']).count() > PLACES {
        return true;
    }
    let is_blank = |c: char| matches!(c, ' ' | '\t');
    let mut open: Vec<(usize, bool)> = Vec::new();
    for line in text.split(['\r', '\n', '\0']) {
        let body = line.trim_start_matches(' ');
        if body.chars().all(is_blank) {
            continue;
        }
        let start = line.len() - body.len();
        let is_note = body.starts_with('#');
        if !body.starts_with('\t') {
            open.retain(|(at, note)| *at < start || (is_note && !note));
        }
        open.extend([(start, is_note); 2]);
        let next = line.chars().skip(1).map(Some).chain([None]);
        for (at, (mark, next)) in line.chars().zip(next).enumerate() {
            let is_end = next.is_none_or(is_blank);
            let column = match mark {
                '-' | '?' if is_end => at,
                ':' if is_end => start,
                '|' | '>' if is_end || matches!(next, Some('+' | '-' | '1'..='9')) => start,
                _ => continue,
            };
            if at > PLACES {
                return true;
            }
            open.push((column, is_note));
        }
        if open.len() > BLOCKS {
            return true;
        }
    }
    false
}

/// Bun makes a regular expression literal once for each function, so only a constructor costs time on each call.
fn is_wrong(place: &Location, line: &str, above: &[&str]) -> bool {
    let rule = place.rule.as_deref().unwrap_or_default();
    let end = match ending(&place.file) {
        "arb" => "json",
        other => other,
    };
    OFF.iter()
        .any(|(off, language, _)| *off == rule && *language == end)
        || rule == REGEX
            && crate::tsc::is_source(&place.file)
            && !line.contains("RegExp")
            && !line.trim_end().ends_with("new")
        || rule == CLOCK && runs_for_real(&place.file)
        || rule == WAIT && is_in_poll(line, above)
}

/// Tests of a whole running product, where a deadline, a unique name and a measured time need the real clock.
fn runs_for_real(path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    folders
        .split('/')
        .any(|part| part == "integration_test" || part == "e2e" || part.starts_with("e2e-"))
        || name.contains(".e2e.")
        || name.contains("_e2e_test.")
}

/// The text between the brackets of a loop head.
fn loop_head(line: &str) -> Option<&str> {
    let line = line.trim();
    let rest = line
        .strip_prefix("while (")
        .or_else(|| line.strip_prefix("for ("))?;
    let mut open = 1;
    for (at, mark) in rest.char_indices() {
        match mark {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        if open == 0 {
            return rest.get(..at);
        }
    }
    Some(rest)
}

/// A short wait in a loop that asks for a condition each time, such as `while (!ready())`.
fn is_in_poll(line: &str, above: &[&str]) -> bool {
    let asks = |head: &str| {
        !head.contains(" of ")
            && head.split('!').skip(1).any(|rest| {
                let name =
                    rest.find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$' | '.'));
                name.is_some_and(|end| {
                    end > 0 && rest.get(end..).is_some_and(|it| it.starts_with('('))
                })
            })
    };
    let polls = |text: &str| loop_head(text).is_some_and(asks);
    let depth = |text: &str| text.len() - text.trim_start().len();
    let mut inner = depth(line);
    polls(line)
        || above
            .iter()
            .rev()
            .take(LOOP_HEAD)
            .filter(|text| !text.trim().is_empty())
            .any(|text| {
                let is_outer = depth(text) < inner;
                inner = inner.min(depth(text));
                is_outer && polls(text)
            })
}

type Sources = BTreeMap<String, String>;
type Contexts = BTreeMap<String, Context>;
/// The file, the rule and the trimmed text of the line, or what a document names.
pub(crate) type Group = (String, String, String);

#[derive(Default)]
struct Scanned {
    found: Vec<Location>,
    partial: BTreeMap<String, Part>,
}

/// The unread parts of one file as first and last lines.
struct Part {
    ranges: Vec<(u32, u32)>,
    why: Option<String>,
}

impl Part {
    fn of(file: &PartialFile, text: &str) -> Part {
        let line = |at: &usize| u32::try_from(*at).unwrap_or(u32::MAX);
        let ranges: Vec<_> = file
            .ranges
            .iter()
            .map(|range| (line(range.lines.start()), line(range.lines.end())))
            .collect();
        if ranges.is_empty() {
            return Part::whole(text, None);
        }
        Part { ranges, why: None }
    }

    fn whole(text: &str, why: Option<String>) -> Part {
        let last = u32::try_from(text.lines().count().max(1)).unwrap_or(u32::MAX);
        Part {
            ranges: vec![(1, last)],
            why,
        }
    }

    fn shown(&self) -> String {
        let (first, last) = self.ranges.first().copied().unwrap_or((1, 1));
        let place = if first == last {
            format!("line {first}")
        } else {
            format!("lines {first} to {last}")
        };
        match self.ranges.len() {
            0 | 1 => place,
            count => format!("{place}, first of {count} parts"),
        }
    }
}

fn scan(engine: &Engine, texts: &Sources, contexts: &Contexts) -> Result<Scanned, CheckError> {
    let files: Vec<(&str, &str, Context)> = texts
        .iter()
        .map(|(path, text)| {
            let context = contexts.get(path).copied().unwrap_or_default();
            (path.as_str(), text.as_str(), context)
        })
        .collect();
    let next = AtomicUsize::new(0);
    let read = || {
        let mut scans = Vec::new();
        while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            scans.push((*file, engine.scan_with_context([*file])));
        }
        scans
    };
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let scans = std::thread::scope(|scope| {
        let others: Vec<_> = (1..workers.min(files.len()).min(WORKERS))
            .map(|_| scope.spawn(read))
            .collect();
        let mut scans = read();
        for other in others {
            scans.extend(other.join().map_err(|_| "a rule stopped the scan")?);
        }
        Ok::<_, String>(scans)
    })
    .map_err(CheckError)?;
    let mut all = Scanned::default();
    for ((path, text, _), scan) in scans {
        match scan.map(rules::Scan::into_parts) {
            Ok((places, files)) => {
                all.found.extend(places);
                let parts = files.iter().map(|file| Part::of(file, text));
                all.partial
                    .extend(parts.map(|part| (path.to_owned(), part)));
            }
            Err(why) => {
                let part = Part::whole(text, Some(why));
                all.partial.insert(path.to_owned(), part);
            }
        }
    }
    let settings: Sources = texts
        .iter()
        .filter(|(path, _)| rules::reading(path) == Some(Reading::Settings))
        .map(|(path, text)| (path.clone(), text.clone()))
        .collect();
    for (path, text) in settings {
        match engine.scan_project(&Sources::from([(path.clone(), text.clone())])) {
            Ok(scan) => all.found.extend(scan.into_parts().0),
            Err(why) => {
                all.partial.insert(path, Part::whole(&text, Some(why)));
            }
        }
    }
    Ok(all)
}

fn grouped(
    found: Vec<Location>,
    texts: &Sources,
    mut screen: LeftOut<'_>,
) -> BTreeMap<Group, BTreeSet<u32>> {
    let lines: BTreeMap<&str, Vec<&str>> = texts
        .iter()
        .map(|(path, text)| (path.as_str(), text.split('\n').collect()))
        .collect();
    let asked: Vec<(&str, &str, u32)> = found
        .iter()
        .map(|place| {
            let rule = place.rule.as_deref().unwrap_or_default();
            (place.file.as_str(), rule, place.line.unwrap_or(1))
        })
        .collect();
    let held = rule_exceptions::held(texts, &asked);
    let mut groups: BTreeMap<Group, BTreeSet<u32>> = BTreeMap::new();
    for (place, is_held) in found.into_iter().zip(held) {
        let line = place.line.unwrap_or(1);
        let all = lines
            .get(place.file.as_str())
            .map_or(&[][..], Vec::as_slice);
        let at = usize::try_from(line).unwrap_or(1).saturating_sub(1);
        let raw = all.get(at).copied().unwrap_or_default();
        let text = raw.trim();
        let rule = place.rule.as_deref().unwrap_or_default();
        if is_held
            || is_wrong(&place, raw, all.get(..at).unwrap_or_default())
            || texts
                .get(&place.file)
                .is_some_and(|whole| screen.holds(&place.file, whole, rule, line))
        {
            continue;
        }
        let group = (place.file, place.rule.unwrap_or_default(), text.to_owned());
        groups.entry(group).or_default().insert(line);
    }
    groups
}

/// The added lines of each file. `None` stands for a file whose lines Git cannot compare or numbers in another way.
pub(crate) struct Fresh(BTreeMap<String, Option<BTreeSet<u32>>>);

impl Fresh {
    fn of(added: &Added) -> Fresh {
        let mut files: BTreeMap<String, Option<BTreeSet<u32>>> = BTreeMap::new();
        for line in &added.lines {
            if let Some(lines) = files
                .entry(line.path.clone())
                .or_insert_with(|| Some(BTreeSet::new()))
            {
                lines.insert(line.line);
            }
        }
        files.extend(added.unknown.iter().map(|path| (path.clone(), None)));
        Fresh(files)
    }

    fn first(&self, file: &str, from: u32, to: u32) -> Option<u32> {
        match self.0.get(file)? {
            None => Some(from),
            Some(lines) => lines.range(from..=to.max(from)).next().copied(),
        }
    }

    pub(crate) fn has(&self, file: &str, line: u32) -> bool {
        self.first(file, line, line).is_some()
    }

    fn first_in(&self, file: &str, part: &Part) -> Option<u32> {
        part.ranges
            .iter()
            .find_map(|(first, last)| self.first(file, *first, *last))
    }
}

#[derive(Default)]
pub(crate) struct Judged {
    findings: BTreeSet<(String, u32, String)>,
    /// The words of the findings that do not take those of their rule.
    said: BTreeMap<(String, u32, String), BTreeSet<String>>,
    old: usize,
    files: Vec<String>,
    unread: Vec<Value>,
    not_judged: BTreeMap<&'static str, BTreeSet<String>>,
    deploys: Weighed,
    self_starts: self_start::Weighed,
    servers: server_lists::Weighed,
    pinned: Vec<(String, String)>,
    let_through: Vec<String>,
    also: Vec<String>,
}

impl Judged {
    fn block(&mut self, file: &str, line: u32, rule: &str) {
        self.findings
            .insert((file.to_owned(), line, rule.to_owned()));
    }

    pub(crate) fn report(&mut self, file: &str, line: u32, rule: &str, said: String) {
        self.block(file, line, rule);
        let place = (file.to_owned(), line, rule.to_owned());
        self.said.entry(place).or_default().insert(said);
    }

    /// A removal of stored data that passes, each one with a note of its own.
    pub(crate) fn let_through(&mut self, said: String) {
        self.let_through.push(said);
    }

    /// A line of a schema file that was not judged, where `why` starts with what happened to it.
    pub(crate) fn named(&mut self, file: &str, line: u32, why: &str) {
        let place = json!({ "file": file, "first": line, "last": line, "why": why });
        self.unread.push(place);
        self.files.push(format!("{file}:{line} {why}"));
    }

    fn skip(&mut self, file: &str, why: &'static str) {
        let files = self.not_judged.entry(why).or_default();
        files.insert(file.to_owned());
    }

    /// A page whose style is not read, named like any other part that is not read.
    fn crowded(&mut self, file: &str, line: u32) {
        let why = style::CROWDED;
        let place = json!({ "file": file, "first": line, "last": line, "why": why });
        self.unread.push(place);
        self.files
            .push(format!("{file} not fully read (line {line}, {why})"));
    }

    fn weigh(
        &mut self,
        groups: BTreeMap<Group, BTreeSet<u32>>,
        fresh: &Fresh,
        base: impl Fn(&str, &str, &str) -> usize,
    ) {
        for ((file, rule, text), lines) in groups {
            let (new, rest): (Vec<u32>, Vec<u32>) =
                lines.iter().partition(|line| fresh.has(&file, **line));
            let is_covered =
                rest.is_empty() || lines.len() <= base(&file, &rule, &text) + new.len();
            for line in &new {
                self.block(&file, *line, &rule);
            }
            if is_covered {
                self.old += rest.len();
            } else {
                for line in rest {
                    self.block(&file, line, &rule);
                }
            }
        }
    }

    fn add(&mut self, found: crate::recordings::Found) {
        for finding in found.findings {
            self.report(&finding.file, finding.line, finding.rule, finding.message);
        }
        self.old += found.old;
        self.also.extend(found.notes);
    }

    /// `was_read` tells that the base file was read in full, so the change itself made the part unreadable.
    fn unread(
        &mut self,
        partial: &BTreeMap<String, Part>,
        texts: &Sources,
        fresh: &Fresh,
        was_read: impl Fn(&str) -> bool,
    ) {
        for (file, part) in partial {
            for (first, last) in &part.ranges {
                let mut place = json!({ "file": file, "first": first, "last": last });
                if let Some(why) = &part.why {
                    place["why"] = json!(why);
                }
                self.unread.push(place);
            }
            let text = texts.get(file).map_or("", String::as_str);
            let meaning = match part.why {
                Some(_) => Unread::NotJudged(FAILED),
                None => unread_in(file, text),
            };
            let line = match meaning {
                Unread::NotJudged(why) => {
                    self.skip(file, why);
                    continue;
                }
                Unread::Named => None,
                Unread::Blocks => fresh
                    .first_in(file, part)
                    .or_else(|| fresh.first(file, 1, u32::MAX).filter(|_| was_read(file))),
            };
            match line {
                Some(line) => self.block(file, line, "unread-syntax"),
                None => self
                    .files
                    .push(format!("{file} not fully read ({})", part.shown())),
            }
        }
    }

    fn notes(&self) -> Vec<String> {
        let mut notes: Vec<String> = self.files.iter().take(NOTED_FILES).cloned().collect();
        notes.extend(self.also.iter().cloned());
        if let Some(more) = self.files.len().checked_sub(NOTED_FILES)
            && more > 0
        {
            notes.push(format!("{more} more like these, listed in {EVIDENCE}"));
        }
        for (why, files) in &self.not_judged {
            let first = files.first().map_or("", String::as_str);
            let (count, others) = (self::files(files.len()), others(files.len()));
            notes.push(format!("{count} {why}: {first}{others}"));
        }
        notes.extend(self.deploys.notes());
        notes.extend(self.self_starts.notes());
        notes.extend(self.servers.notes());
        let told = self.pinned.iter();
        notes.extend(told.map(|(file, why)| format!("{file}: {why}")));
        if self.old > 0 {
            let word = if self.old == 1 { "finding" } else { "findings" };
            notes.push(format!(
                "{} old {word} on lines that this change does not touch",
                self.old
            ));
        }
        notes.extend(self.let_through.iter().cloned());
        notes
            .into_iter()
            .map(|note| format!("{}: {note}", jobs::OWN_RULES))
            .collect()
    }

    fn body(&self, scanned: usize, screens: &Screens) -> Value {
        let findings: Vec<Value> = self
            .findings
            .iter()
            .flat_map(|key| {
                let (file, line, rule) = key;
                let place = json!({ "file": file, "line": line, "rule": rule });
                let Some(words) = self.said.get(key) else {
                    return vec![place];
                };
                let worded = words.iter().map(|said| {
                    let mut place = place.clone();
                    place["message"] = json!(said);
                    place
                });
                worded.collect()
            })
            .collect();
        let not_judged: Vec<Value> = self
            .not_judged
            .iter()
            .flat_map(|(why, files)| {
                let place = move |file| json!({ "file": file, "why": why });
                files.iter().map(place)
            })
            .collect();
        let unnamed: Vec<Value> = NOT_READ
            .iter()
            .filter_map(|(rule, languages)| {
                let why = unread_without(rule, screens)?;
                Some(json!({ "rule": rule, "languages": languages, "why": why }))
            })
            .collect();
        let off = OFF.map(
            |(rule, language, why)| json!({ "rule": rule, "languages": [language], "why": why }),
        );
        let not_read = [&unnamed[..], &off[..]].concat();
        json!({
            "scanned": scanned,
            "old": self.old,
            "findings": findings,
            "unread": self.unread,
            "deploys": self.deploys.body(),
            "self_starts": self.self_starts.body(),
            "not_judged": not_judged,
            "rules_not_read": not_read,
            "notes": self.notes(),
        })
    }
}

/// The base of each renamed file that has a finding or an unread part.
fn moved(
    run: &Run<'_>,
    files: &BTreeSet<&str>,
) -> Result<BTreeMap<String, (String, Option<String>)>, CheckError> {
    if files.is_empty() || !run.project.changes.iter().any(|change| change.deleted) {
        return Ok(BTreeMap::new());
    }
    Ok(git::renamed(run.project.root, run.base, run.tree, files)?)
}

/// The text of each file that a rule reads, and the base text that Git gave with it.
fn read(
    run: &mut Run<'_>,
    engine: &Engine,
    judged: &mut Judged,
) -> Result<[Sources; 2], CheckError> {
    let [mut texts, mut bases] = [Sources::new(), Sources::new()];
    let [mut marked, mut unknown] = [BTreeSet::new(), BTreeSet::new()];
    for path in ruled(run.project.root, run.project.changes) {
        if !engine.reads_file(path, Context::default()) {
            continue;
        }
        let text = if let Some(both) = run.texts.remove(path) {
            if let Some(before) = both.before {
                bases.insert(path.to_owned(), before);
            }
            Some(both.now)
        } else if git::is_project_file(run.project.root, path) {
            String::from_utf8(fs::read(run.project.root.join(path)).map_err(io)?).ok()
        } else {
            let place = json!({ "file": path, "first": 1, "last": 1, "why": "no regular file" });
            judged.unread.push(place);
            judged
                .files
                .push(format!("{path} is no regular file and was not read"));
            continue;
        };
        let known = text.as_deref().unwrap_or_default();
        if outgrows(path, known) {
            judged.skip(path, OVERGROWN);
            continue;
        }
        if crate::tool_output::is_generated(path, known) {
            marked.insert(path.to_owned());
        }
        match text {
            Some(text) => drop(texts.insert(path.to_owned(), text)),
            None => drop(unknown.insert(path.to_owned())),
        }
    }
    for path in ByTool::of(run.project.root, run.base, marked)?.written {
        texts.remove(&path);
        unknown.remove(&path);
        judged.skip(&path, GENERATED);
    }
    for path in unknown {
        judged.block(&path, 1, "unread-file");
    }
    Ok([texts, bases])
}

/// The colours and fonts of the project, read only when a file of the change can use them.
fn design(run: &Run<'_>, texts: &Sources, judged: &mut Judged) -> Result<Design, CheckError> {
    let is_used = texts.keys().any(|path| style::reads(path));
    if !is_used {
        return Ok(Design::default());
    }
    if !git::is_project_file(run.project.root, style::DESIGN) {
        if fs::symlink_metadata(run.project.root.join(style::DESIGN)).is_ok() {
            judged.skip(style::DESIGN, style::NO_FILE);
        }
        return Ok(Design::default());
    }
    let bytes = fs::read(run.project.root.join(style::DESIGN)).map_err(io)?;
    let known = std::str::from_utf8(&bytes).ok().and_then(Design::of);
    let Some(design) = known else {
        judged.skip(style::DESIGN, style::MALFORMED);
        return Ok(Design::default());
    };
    if design.has_unread_colour() {
        judged.skip(style::DESIGN, style::NO_COLOUR);
    }
    if design.has_unread_font() {
        judged.skip(style::DESIGN, style::NO_FONT);
    }
    Ok(design)
}

fn styled(texts: &Sources, design: &Design) -> impl Iterator<Item = Location> {
    let found = move |(path, text): (&String, &String)| style::findings(path, text, design).0;
    texts.iter().flat_map(found)
}

/// A line that only the format changed is not fresh, and the formatted base holds old findings.
fn reformat(
    run: &Run<'_>,
    engine: &Engine,
    design: &Design,
    (screens, contexts): (&Screens, &Contexts),
    blamed: &BTreeSet<&str>,
    fresh: &mut Fresh,
) -> Result<BTreeMap<Group, BTreeSet<u32>>, CheckError> {
    let Some(narrowed) = run.reformatted.narrowed(run.added, blamed)? else {
        return Ok(BTreeMap::new());
    };
    let mut real = Fresh::of(&narrowed.added);
    let mut tidy = Sources::new();
    for (file, sides) in narrowed.files {
        let lines = real
            .0
            .remove(&file)
            .unwrap_or_else(|| Some(BTreeSet::new()));
        fresh.0.insert(file.clone(), lines);
        tidy.insert(file, sides.tidy.clone());
    }
    let mut found = scan(engine, &tidy, contexts)?.found;
    found.extend(styled(&tidy, design));
    let left_out = LeftOut::new(engine, screens, contexts);
    Ok(grouped(found, &tidy, left_out))
}

pub(crate) fn job(mut run: Run<'_>) -> Result<(Job, Vec<String>), CheckError> {
    let languages = languages(run.project.root, run.project.changes);
    let engine = Engine::embedded_for(languages).map_err(CheckError)?;
    let mut judged = Judged::default();
    let documents = if run.project.needs_documents() {
        docs::findings(run.project, run.base, run.tree, &run.texts)?
    } else {
        docs::Found::default()
    };
    for path in &documents.generated {
        judged.skip(path, GENERATED);
    }
    for path in &documents.unread {
        judged.block(path, 1, "unread-file");
    }
    let before_deploys = Before::of(run.project.root, run.base, run.project.changes, &run.texts);
    let before_starts =
        self_start::Before::of(run.project.root, run.base, run.project.changes, &run.texts);
    let servers = server_lists::weigh(run.project.root, run.base, run.project.changes)?;
    let [texts, mut bases] = read(&mut run, &engine, &mut judged)?;
    let (root, changes) = (run.project.root, run.project.changes);
    schema_step::judge(root, run.base, changes, &mut judged)?;
    // A broken `hard-eng.json` stops `check` before this job, and `whole` still runs the other rules.
    let config = design::config(root, run.base, changes).ok().flatten();
    let screens = config.map(|config| config.head).unwrap_or_default();
    let mut contexts = own_screens::contexts(root, &screens, texts.keys())?;
    let Scanned { mut found, partial } = scan(&engine, &texts, &contexts)?;
    crate::recordings::drop_open_uploads(root, run.tree, &mut found)?;
    let design = design(&run, &texts, &mut judged)?;
    for (path, text) in &texts {
        let (places, crowded) = style::findings(path, text, &design);
        found.extend(places);
        if let Some(line) = crowded {
            judged.crowded(path, line);
        }
    }
    let mut fresh = Fresh::of(run.added);
    let named: BTreeSet<&str> = found
        .iter()
        .map(|place| place.file.as_str())
        .chain(partial.keys().map(String::as_str))
        .collect();
    let mut origins = BTreeMap::new();
    for (path, (from, before)) in moved(&run, &named)? {
        // A foreign file was never judged, so nothing in it is old.
        if foreign::is_foreign(run.project.root, &from) {
            continue;
        }
        if let (Some(before), Some(now)) = (before, texts.get(&path)) {
            let lines = git::inserted_lines(&before, now);
            fresh.0.insert(path.clone(), Some(lines));
            bases.insert(from.clone(), before);
        }
        origins.insert(path, from);
    }
    for path in named {
        let is_uncounted = |text: &String| rules::has_own_line_ends(text);
        if texts.get(path).is_some_and(is_uncounted) {
            fresh.0.insert(path.to_owned(), None);
        }
    }
    let from = |path: &str| origins.get(path).map_or(path, String::as_str).to_owned();
    let groups = grouped(found, &texts, LeftOut::new(&engine, &screens, &contexts));
    let mut asked: BTreeSet<String> = groups
        .iter()
        .filter(|((file, ..), lines)| lines.iter().any(|line| !fresh.has(file, *line)))
        .map(|((file, ..), _)| from(file))
        .collect();
    asked.extend(partial.keys().map(|file| from(file)));
    bases.retain(|path, text| asked.contains(path) && !outgrows(path, text));
    // The base text is judged as the file is judged now, so that naming a folder makes no old line new.
    for (path, was) in &origins {
        if let Some(context) = contexts.get(path).copied() {
            contexts.insert(was.clone(), context);
        } else {
            contexts.remove(was);
        }
    }
    let mut before = scan(&engine, &bases, &contexts)?;
    before.found.extend(styled(&bases, &design));
    let left_out = || LeftOut::new(&engine, &screens, &contexts);
    let held = grouped(before.found, &bases, left_out());
    let count = |held: &BTreeMap<Group, BTreeSet<u32>>, file: &str, rule: &str, text: &str| {
        let group = (from(file), rule.to_owned(), text.to_owned());
        held.get(&group).map_or(0, BTreeSet::len)
    };
    let mut trial = Judged::default();
    trial.weigh(groups.clone(), &fresh, |file, rule, text| {
        count(&held, file, rule, text)
    });
    let blamed = trial.findings.iter().map(|(file, ..)| file.as_str());
    let tidy_held = reformat(
        &run,
        &engine,
        &design,
        (&screens, &contexts),
        &blamed.collect(),
        &mut fresh,
    )?;
    judged.weigh(groups, &fresh, |file, rule, text| {
        count(&held, file, rule, text).max(count(&tidy_held, file, rule, text))
    });
    let moved = documents.fresh.into_iter();
    fresh
        .0
        .extend(moved.map(|(path, lines)| (path, Some(lines))));
    judged.weigh(documents.now, &fresh, |file, rule, what| {
        let group = (file.to_owned(), rule.to_owned(), what.to_owned());
        documents.before.get(&group).map_or(0, BTreeSet::len)
    });
    judged.unread(&partial, &texts, &fresh, |file| {
        let base = from(file);
        bases.contains_key(&base) && !before.partial.contains_key(&base)
    });
    let mut deploys = before_deploys.weigh(&fresh)?;
    deploys.unread.retain(|path, _| !partial.contains_key(path));
    judged.old += deploys.old;
    for found in &deploys.new {
        judged.block(&found.file, found.line, found.rule);
    }
    judged.deploys = deploys;
    let mut starts = before_starts.weigh(&fresh)?;
    starts
        .unread
        .retain(|(path, _)| !partial.contains_key(path));
    judged.old += starts.old;
    for found in &starts.new {
        judged.block(&found.file, found.line, self_start::RULE);
    }
    judged.self_starts = starts;
    judged.old += servers.old;
    for found in &servers.new {
        judged.block(&found.file, found.line, found.rule);
    }
    judged.servers = servers;
    local_backend::judge(
        run.project.root,
        run.project.changes,
        &mut judged.findings,
        &mut judged.files,
    )?;
    judged.pinned = pin_files::strange(run.project.root, run.base, run.project.changes)?;
    for (file, _) in judged.pinned.clone() {
        judged.block(&file, 1, pin_files::RULE);
    }
    judged.add(crate::recordings::judge(root, run.tree, changes)?);
    judged.add(crate::plain_http::judge(root, changes, |file, line| {
        fresh.has(file, line)
    }));
    let body = judged.body(texts.len() + documents.scanned, &screens);
    Ok((written(&run, &body)?, judged.notes()))
}

fn written(run: &Run<'_>, body: &Value) -> Result<Job, CheckError> {
    let text = body.to_string();
    let inputs = identity(
        run.project.root,
        jobs::OWN_RULES,
        std::slice::from_ref(&text),
        &[],
    );
    placed(run.dir, text.as_bytes(), inputs)
}

/// The job that wrote `report` for the same key, and its notes.
pub(crate) fn restored(
    dir: &Path,
    report: &[u8],
    key: &str,
) -> Result<Option<(Job, Vec<String>)>, CheckError> {
    #[derive(serde::Deserialize)]
    struct Noted {
        notes: Vec<String>,
    }
    let Ok(noted) = serde_json::from_slice::<Noted>(report) else {
        return Ok(None);
    };
    let job = placed(dir, report, key.to_owned())?;
    let is_whole = !matches!(job.outcome, Outcome::Invalid(_));
    Ok(is_whole.then_some((job, noted.notes)))
}

fn placed(dir: &Path, report: &[u8], inputs: String) -> Result<Job, CheckError> {
    let evidence = dir.join(EVIDENCE);
    fs::write(&evidence, report).map_err(io)?;
    let spec = Format::Json(JsonSpec {
        required: vec![
            ("scanned".into(), JsonType::Number),
            ("old".into(), JsonType::Number),
            ("unread".into(), JsonType::Array),
            ("not_judged".into(), JsonType::Array),
            ("notes".into(), JsonType::Array),
            ("rules_not_read".into(), JsonType::Array),
        ],
        findings: "findings".into(),
        places: Some(JsonPlaces {
            file: "file".into(),
            line: "line".into(),
            rule: Some("rule".into()),
        }),
    });
    let outcome = report::read(&spec, Some(0), &evidence);
    Ok(Job {
        name: jobs::OWN_RULES,
        outcome,
        skipped: false,
        inputs,
        evidence,
    })
}
