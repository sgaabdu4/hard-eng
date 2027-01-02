use crate::by_tool::ByTool;
use crate::deploy_change::{Before, Weighed};
use crate::deploy_start;
use crate::design_parts::ending;
use crate::docs::{self, Project};
use crate::environments;
use crate::file_length;
use crate::foreign;
use crate::git::{self, Added, Change, Texts};
use crate::jobs;
use crate::local_backend;
use crate::pin_files;
use crate::query_columns;
use crate::reformatted::Reformatted;
use crate::report::{JsonType, Location, Outcome};
use crate::rule_exceptions;
use crate::rules::{self, Context, Engine, PartialFile, Reading};
use crate::schema_step;
use crate::self_start;
use crate::server_lists;
use crate::small_faults::python_lock;
use crate::style::{self, Design};
use crate::ui_places::{self, Beyond, LOADING, Places};
use crate::work::{self, CheckError, Job, has_modules_folder, identity, io};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

const WORKERS: usize = 8;
pub(crate) const EVIDENCE: &str = "own-rules.evidence.json";
pub(crate) const PARTS: &str = "parts";
const NOTED_FILES: usize = 10;
const NO_FILE: &str = "the project holds no file for it";
/// The rules about deploys. The program reads them with code of its own and not with a pattern.
const DEPLOYS: [&str; 4] = [
    deploy_start::BY_BRANCH,
    deploy_start::BY_REQUEST,
    deploy_start::MIXED,
    deploy_start::REPEATED,
];

/// Each name that a row can give as its rule.
pub(crate) fn named() -> BTreeSet<String> {
    let mut all = Engine::embedded().map_or_else(|_| BTreeSet::new(), |engine| engine.ids());
    let lists: [&[&str]; 6] = [
        &DEPLOYS,
        &environments::RULES,
        &query_columns::RULES,
        &style::RULES,
        &docs::RULES,
        &[jobs::SECRETS],
    ];
    all.extend(lists.concat().into_iter().map(str::to_owned));
    all
}

/// Why no check reads this rule. `None`: the program holds no such rule.
pub(crate) fn why_not_read(rule: &str) -> Option<&'static str> {
    named().contains(rule).then_some(NO_FILE)
}

/// The one rule that reads settings files and no syntax.
const SHELL_SETTINGS: &str = "shellcheckrc-guard";

/// Each place that a file can have in a project: no screen, a screen, or a shared part.
fn contexts() -> [Context; 3] {
    let ui = Context {
        ui: true,
        ..Context::default()
    };
    let library = Context {
        library: true,
        ..ui
    };
    [Context::default(), ui, library]
}

struct Screens {
    places: Places,
    beyond: Beyond,
}

/// Whether the rule can read this file in one of its possible places.
fn can_read(engine: &Engine, rule: &str, file: &str) -> bool {
    if rule == SHELL_SETTINGS {
        return rules::reading(file) == Some(Reading::Settings);
    }
    contexts()
        .into_iter()
        .any(|context| engine.reads(rule, file, context))
}

/// The rules of `named` that a check reads. With `files`, only the ones that read one of them.
pub(crate) fn read_of(
    named: BTreeSet<String>,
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
                return has(&deploy_start::is_pipeline);
            }
            if query_columns::RULES.contains(&rule.as_str()) {
                return has(&query_columns::is_read);
            }
            if style::RULES.contains(&rule.as_str()) {
                return has(&style::reads);
            }
            if environments::RULES.contains(&rule.as_str()) {
                return has(&environments::is_read);
            }
            if docs::RULES.contains(&rule.as_str()) {
                return has(&|file| docs::is_document(file));
            }
            // `check` reads all new text for them.
            if rule == jobs::SECRETS {
                return has(&|_| true);
            }
            ids.contains(rule) && has(&|file| can_read(&engine, rule, file))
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
    pub(crate) root: &'a Path,
    pub(crate) dir: &'a Path,
    pub(crate) base: &'a str,
    pub(crate) tree: &'a str,
    pub(crate) changes: &'a [Change],
    pub(crate) listed: &'a BTreeSet<String>,
    pub(crate) base_files: &'a [String],
    pub(crate) added: &'a Added,
    pub(crate) reformatted: &'a Reformatted<'a>,
    pub(crate) texts: BTreeMap<String, Texts>,
    pub(crate) base_design: Option<&'a [u8]>,
}

pub(crate) fn is_ruled(root: &Path, path: &str) -> bool {
    !has_modules_folder(path)
        && !foreign::is_foreign(root, path)
        && (rules::reading(path).is_some()
            || server_lists::is_list(path)
            || (style::holds_only_colours(path) && style::names_colours(root))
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
/// Whether the job uses the texts of the changed file.
pub(crate) fn keeps(root: &Path, path: &str) -> bool {
    is_ruled(root, path) || docs::keeps(path)
}

pub(crate) fn reads(project: &Project<'_>) -> bool {
    let Project { root, changes, .. } = *project;
    // A lost file of the pin is a finding too.
    ruled(root, changes).next().is_some()
        || pin_files::reads(root, changes)
        || changes
            .iter()
            .any(|change| !change.deleted && file_length::is_sized(root, &change.path))
        || local_backend::reads(changes)
        || changes.iter().any(|one| one.path == style::DESIGN)
        || python_lock::reads(changes)
        || environments::reads(changes)
        || changes.iter().any(|one| schema_step::may_read(&one.path))
        || crate::plain_http::reads(changes)
        || query_columns::reads(changes)
        || project.needs_documents()
}

/// What an added line in an unread part of the file means.
#[derive(PartialEq, Eq)]
enum Unread {
    Blocks,
    Named,
    NotJudged(&'static str),
}

/// Only a language whose valid files the grammar read in full blocks.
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

fn scan(engine: &Engine, screens: &Screens, texts: &Sources) -> Result<Scanned, CheckError> {
    let files: Vec<(&str, &str)> = texts
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let next = AtomicUsize::new(0);
    let places = &screens.places;
    let read = || {
        let mut scans = Vec::new();
        while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            let (path, text) = *file;
            let context = places.context(path, text);
            scans.push((*file, engine.scan_with_context([(path, text, context)])));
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
    for ((path, text), scan) in scans {
        match scan.map(rules::Scan::into_parts) {
            Ok((found, files)) => {
                let kept = screens.beyond.kept(engine, places, path, text, found)?;
                all.found.extend(kept);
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
    let is_settings = |path: &str| rules::reading(path) == Some(Reading::Settings);
    for (path, text) in texts.iter().filter(|(path, _)| is_settings(path)) {
        match engine.scan_project(&Sources::from([(path.clone(), text.clone())])) {
            Ok(scan) => all.found.extend(scan.into_parts().0),
            Err(why) => {
                all.partial
                    .insert(path.clone(), Part::whole(text, Some(why)));
            }
        }
    }
    Ok(all)
}

fn grouped(found: Vec<Location>, texts: &Sources) -> BTreeMap<Group, BTreeSet<u32>> {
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
        if is_held || is_wrong(&place, raw, all.get(..at).unwrap_or_default()) {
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
    /// How many parts of a line one rule found, so that a count stays the same when the line is split.
    parts: BTreeMap<(String, u32, String), u64>,
    old: usize,
    files: Vec<String>,
    unread: Vec<Value>,
    not_judged: BTreeMap<&'static str, BTreeSet<String>>,
    deploys: Weighed,
    self_starts: self_start::Weighed,
    servers: server_lists::Weighed,
    settings: environments::Weighed,
    queries: query_columns::Weighed,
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

    fn name_own_skeletons(
        &mut self,
        beyond: &Beyond,
        listed: &BTreeSet<String>,
    ) -> Result<(), CheckError> {
        let is_waiting = |(.., rule): &&(String, u32, String)| rule == LOADING;
        let places: Vec<_> = self.findings.iter().filter(is_waiting).cloned().collect();
        if places.is_empty() {
            return Ok(());
        }
        let skeletons = beyond.skeletons()?;
        for (file, line, rule) in places {
            if let Some((name, home)) = ui_places::skeleton_for(&skeletons, listed, &file)
                && let Some(words) = crate::rule_words::of(LOADING)
            {
                let said = format!("{words}. This project has {name} in {home}");
                self.report(&file, line, &rule, said);
            }
        }
        Ok(())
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
        notes.extend(self.settings.notes());
        notes.extend(self.queries.notes());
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

    fn body(&self, scanned: usize) -> Value {
        let findings: Vec<Value> = self
            .findings
            .iter()
            .flat_map(|key| {
                let (file, line, rule) = key;
                let mut place = json!({ "file": file, "line": line, "rule": rule });
                if let Some(parts) = self.parts.get(key).filter(|parts| **parts > 1) {
                    place[PARTS] = json!(parts);
                }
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
        let off = OFF.map(
            |(rule, language, why)| json!({ "rule": rule, "languages": [language], "why": why }),
        );
        json!({
            "scanned": scanned,
            "old": self.old,
            "findings": findings,
            "unread": self.unread,
            "deploys": self.deploys.body(),
            "self_starts": self.self_starts.body(),
            "not_judged": not_judged,
            "rules_not_read": off,
            "notes": self.notes(),
        })
    }
}

/// The base of each renamed file that has a finding or an unread part.
fn moved(
    run: &Run<'_>,
    files: &BTreeSet<&str>,
) -> Result<BTreeMap<String, (String, Option<String>)>, CheckError> {
    if files.is_empty() || !run.changes.iter().any(|change| change.deleted) {
        return Ok(BTreeMap::new());
    }
    Ok(git::renamed(run.root, run.base, run.tree, files)?)
}

/// The text of each file that a rule reads, and the base text that Git gave with it.
fn read(
    run: &mut Run<'_>,
    engine: &Engine,
    judged: &mut Judged,
) -> Result<[Sources; 2], CheckError> {
    let [mut texts, mut bases] = [Sources::new(), Sources::new()];
    let [mut marked, mut unknown] = [BTreeSet::new(), BTreeSet::new()];
    for path in ruled(run.root, run.changes) {
        let is_read = |context| engine.reads_file(path, context);
        let is_ruled = contexts().into_iter().any(is_read);
        // A picture or a manifest is read for its colours only.
        if !is_ruled && !style::holds_only_colours(path) {
            continue;
        }
        let text = if let Some(both) = run.texts.remove(path) {
            if let Some(before) = both.before {
                bases.insert(path.to_owned(), before);
            }
            Some(both.now)
        } else if git::is_project_file(run.root, path) {
            String::from_utf8(fs::read(run.root.join(path)).map_err(io)?).ok()
        } else if !is_ruled {
            continue;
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
            None if is_ruled => drop(unknown.insert(path.to_owned())),
            None => {}
        }
    }
    for path in ByTool::of(run.root, run.base, marked)?.written {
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
    let place = run.root.join(style::DESIGN);
    if !texts.keys().any(|path| style::reads(path)) {
        return Ok(Design::default());
    }
    if !git::is_project_file(run.root, style::DESIGN) {
        if fs::symlink_metadata(&place).is_ok() {
            judged.skip(style::DESIGN, style::NO_FILE);
        }
        return Ok(Design::default());
    }
    let bytes = fs::read(&place).map_err(io)?;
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
    (screens, design): (&Screens, &Design),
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
    let mut found = scan(engine, screens, &tidy)?.found;
    found.extend(styled(&tidy, design));
    Ok(grouped(found, &tidy))
}

pub(crate) fn job(mut run: Run<'_>) -> Result<(Job, Vec<String>), CheckError> {
    let engine = Engine::embedded_for(languages(run.root, run.changes)).map_err(CheckError)?;
    let screens = Screens {
        places: Places::of(run.root)?,
        beyond: Beyond::new(run.root),
    };
    let mut judged = Judged::default();
    for (path, line) in file_length::findings(run.root, run.base, run.changes, run.reformatted)? {
        judged.block(&path, line, file_length::RULE);
    }
    let before_deploys = Before::of(run.root, run.base, run.changes, &run.texts);
    let before_starts = self_start::Before::of(run.root, run.base, run.changes, &run.texts)?;
    let servers = server_lists::weigh(run.root, run.base, run.changes)?;
    let documents = documents(&run, &mut judged)?;
    let [texts, mut bases] = read(&mut run, &engine, &mut judged)?;
    schema_step::judge(run.root, run.base, run.changes, &mut judged)?;
    let Scanned { mut found, partial } = scan(&engine, &screens, &texts)?;
    crate::recordings::drop_open_uploads(run.root, run.tree, &mut found)?;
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
        if foreign::is_foreign(run.root, &from) {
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
    for place in &found {
        let rule = place.rule.clone().unwrap_or_default();
        let key = (place.file.clone(), place.line.unwrap_or(1), rule);
        *judged.parts.entry(key).or_default() += 1;
    }
    let worded: Vec<_> = found
        .iter()
        .filter_map(|place| {
            let key = (place.file.clone(), place.line?, place.rule.clone()?);
            Some((
                key,
                place
                    .message
                    .clone()
                    .filter(|_| place.rule.as_deref() == Some(style::OUTSIDE))?,
            ))
        })
        .collect();
    let groups = grouped(found, &texts);
    let mut asked: BTreeSet<String> = groups
        .iter()
        .filter(|((file, ..), lines)| lines.iter().any(|line| !fresh.has(file, *line)))
        .map(|((file, ..), _)| from(file))
        .collect();
    asked.extend(partial.keys().map(|file| from(file)));
    bases.retain(|path, text| asked.contains(path) && !outgrows(path, text));
    let mut before = scan(&engine, &screens, &bases)?;
    before.found.extend(styled(&bases, &design));
    let held = grouped(before.found, &bases);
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
        (&screens, &design),
        &blamed.collect(),
        &mut fresh,
    )?;
    judged.weigh(groups, &fresh, |file, rule, text| {
        count(&held, file, rule, text).max(count(&tidy_held, file, rule, text))
    });
    for (key, said) in worded {
        if judged.findings.contains(&key) {
            judged.said.entry(key).or_default().insert(said);
        }
    }
    for (file, line, said) in style::stale(run.root, run.base_design)? {
        judged.report(&file, line, style::OUTSIDE, said);
    }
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
    judged.old += starts.old.len();
    for found in &starts.new {
        judged.block(&found.file, found.line, found.rule.name());
    }
    judged.self_starts = starts;
    judged.old += servers.old;
    for found in &servers.new {
        judged.block(&found.file, found.line, found.rule);
    }
    judged.servers = servers;
    local_backend::judge(
        run.root,
        run.changes,
        &mut judged.findings,
        &mut judged.files,
    )?;
    let settings = environments::weigh(run.root, run.base, run.changes)?;
    judged.old += settings.old;
    for (file, rule) in settings.places() {
        judged.block(file, 1, rule);
    }
    judged.settings = settings;
    let queries = query_columns::weigh(run.root, run.base, run.changes)?;
    judged.old += queries.old;
    for found in &queries.new {
        judged.block(&found.file, found.line, found.rule);
    }
    judged.queries = queries;
    judged.pinned = pin_files::strange(run.root, run.base, run.changes)?;
    for (file, _) in judged.pinned.clone() {
        judged.block(&file, 1, pin_files::RULE);
    }
    judged.add(crate::recordings::judge(
        run.root,
        run.base,
        run.tree,
        run.changes,
    )?);
    judged.add(crate::plain_http::judge(
        run.root,
        run.changes,
        |file, line| fresh.has(file, line),
    ));
    let mut small = crate::small_faults::judge(
        &texts,
        |file, line| fresh.has(file, line),
        || {
            let is_manifest = |file: &&String| crate::work::base_name(file) == "package.json";
            let all = run.listed.iter().filter(is_manifest);
            all.filter_map(|file| crate::git::project_text(run.root, file))
                .collect()
        },
        || crate::git::project_text(run.root, style::DESIGN),
    );
    // The lines of a file that only moved stay as old as they were.
    let files: BTreeSet<String> = small.findings.iter().map(|one| one.file.clone()).collect();
    let bases = moved(&run, &files.iter().map(String::as_str).collect())?;
    let all = small.findings.len();
    small.findings.retain(|one| {
        let line = texts.get(&one.file).and_then(|text| {
            let at = usize::try_from(one.line).unwrap_or(1).saturating_sub(1);
            text.lines().nth(at)
        });
        let base = bases
            .get(&one.file)
            .and_then(|(_, before)| before.as_deref());
        !base.is_some_and(|base| base.lines().any(|old| Some(old) == line))
    });
    small.old += all - small.findings.len();
    judged.add(small);
    judged.add(crate::recordings::Found {
        findings: python_lock::judge(run.root, run.base, run.changes)?,
        ..Default::default()
    });
    judged.add(crate::recordings::Found {
        findings: crate::analyzer::loose_packages(run.root, run.base, run.changes)?,
        ..Default::default()
    });
    judged.add(crate::same_list::judge(
        run.root,
        run.base,
        run.changes,
        |file, line| fresh.has(file, line),
    )?);
    judged.name_own_skeletons(&screens.beyond, run.listed)?;
    let body = judged.body(texts.len() + documents);
    Ok((written(&run, &body)?, judged.notes()))
}

/// Judges the documents of the project and gives their count.
fn documents(run: &Run<'_>, judged: &mut Judged) -> Result<usize, CheckError> {
    let project = Project {
        root: run.root,
        changes: run.changes,
        listed: run.listed,
        base_files: run.base_files,
    };
    let lost = docs::lost_names(project, run.base, run.tree, &run.texts)?;
    if lost.is_empty() && !project.needs_documents() {
        return Ok(0);
    }
    let found = docs::findings(project, run.base, run.tree, &run.texts, &lost)?;
    for path in &found.generated {
        judged.skip(path, GENERATED);
    }
    for path in &found.unread {
        judged.block(path, 1, "unread-file");
    }
    judged.also.extend(found.unknown.iter().map(|document| {
        format!(
            "not judged: whether {document} names a file that an older commit removed, because this clone does not hold the whole history. Next step: git fetch --unshallow"
        )
    }));
    let mut fresh = Fresh::of(run.added);
    let moved = found.fresh.into_iter();
    fresh
        .0
        .extend(moved.map(|(path, lines)| (path, Some(lines))));
    let mut named: BTreeMap<(String, u32, String), Vec<String>> = BTreeMap::new();
    for ((file, rule, what), lines) in &found.now {
        for line in lines.iter().filter(|_| !what.is_empty()) {
            let place = (file.clone(), *line, rule.clone());
            named.entry(place).or_default().push(format!("`{what}`"));
        }
    }
    let mut trial = Judged::default();
    trial.weigh(found.now, &fresh, |file, rule, what| {
        let group = (file.to_owned(), rule.to_owned(), what.to_owned());
        found.before.get(&group).map_or(0, BTreeSet::len)
    });
    judged.old += trial.old;
    for place in trial.findings {
        let (file, line, rule) = &place;
        match named.get(&place) {
            Some(whats) => judged.report(file, *line, rule, whats.join(", ")),
            None => judged.block(file, *line, rule),
        }
    }
    Ok(found.scanned)
}

fn written(run: &Run<'_>, body: &Value) -> Result<Job, CheckError> {
    let text = body.to_string();
    let inputs = identity(run.root, jobs::OWN_RULES, std::slice::from_ref(&text), &[]);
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
    let required = &[
        ("scanned", JsonType::Number),
        ("old", JsonType::Number),
        ("unread", JsonType::Array),
        ("not_judged", JsonType::Array),
        ("notes", JsonType::Array),
        ("rules_not_read", JsonType::Array),
    ];
    work::placed_job(
        dir.join(EVIDENCE),
        jobs::OWN_RULES,
        required,
        report,
        inputs,
    )
}
