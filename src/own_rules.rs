use crate::git::{self, Added, Change};
use crate::jobs;
use crate::report::{self, Format, JsonPlaces, JsonSpec, JsonType, Location};
use crate::rules::{self, Engine, PartialFile, Reading};
use crate::tsc;
use crate::work::{CheckError, Job, has_modules_folder, identity, io};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

const WORKERS: usize = 8;
const EVIDENCE: &str = "own-rules.evidence.json";
const NOT_READ: [&str; 6] = [
    "ui-atomic-layers",
    "ui-base-elements-in-library",
    "ui-disclosure-part",
    "ui-loading-states",
    "ui-screen-styling",
    "ui-typed-values",
];
const NOT_READ_WHY: &str = "the project names no screen folders";

pub(crate) struct Run<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dir: &'a Path,
    pub(crate) base: &'a str,
    pub(crate) tree: &'a str,
    pub(crate) changes: &'a [Change],
    pub(crate) added: &'a Added,
}

fn ruled(changes: &[Change]) -> impl Iterator<Item = &str> {
    changes
        .iter()
        .filter(|change| !change.deleted && !has_modules_folder(&change.path))
        .map(|change| change.path.as_str())
        .filter(|path| rules::reading(path).is_some())
}

pub(crate) fn reads(changes: &[Change]) -> bool {
    ruled(changes).next().is_some()
}

type Texts = BTreeMap<String, String>;
/// The file, the rule and the trimmed text of the line.
type Group = (String, String, String);

fn scan(engine: &Engine, texts: &Texts) -> Result<(Vec<Location>, Vec<PartialFile>), CheckError> {
    let files: Vec<(&str, &str)> = texts
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let next = AtomicUsize::new(0);
    let read = || {
        let mut scans = Vec::new();
        while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            scans.push(engine.scan([*file])?.into_parts());
        }
        Ok::<_, String>(scans)
    };
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let scans = std::thread::scope(|scope| {
        let others: Vec<_> = (1..workers.min(files.len()).min(WORKERS))
            .map(|_| scope.spawn(read))
            .collect();
        let mut scans = read()?;
        for other in others {
            scans.extend(other.join().map_err(|_| "a rule stopped the scan")??);
        }
        Ok::<_, String>(scans)
    })
    .map_err(CheckError)?;
    let (mut found, mut partial) = (Vec::new(), Vec::new());
    for (places, files) in scans {
        found.extend(places);
        partial.extend(files);
    }
    partial.sort_by(|a: &PartialFile, b| a.file.cmp(&b.file));
    let settings: Texts = texts
        .iter()
        .filter(|(path, _)| rules::reading(path) == Some(Reading::Settings))
        .map(|(path, text)| (path.clone(), text.clone()))
        .collect();
    let (more, _) = engine
        .scan_project(&settings)
        .map_err(CheckError)?
        .into_parts();
    found.extend(more);
    Ok((found, partial))
}

fn grouped(found: Vec<Location>, texts: &Texts) -> BTreeMap<Group, BTreeSet<u32>> {
    let lines: BTreeMap<&str, Vec<&str>> = texts
        .iter()
        .map(|(path, text)| (path.as_str(), text.split('\n').collect()))
        .collect();
    let mut groups: BTreeMap<Group, BTreeSet<u32>> = BTreeMap::new();
    for place in found {
        let line = place.line.unwrap_or(1);
        let text = lines
            .get(place.file.as_str())
            .and_then(|lines| lines.get(usize::try_from(line).ok()?.checked_sub(1)?))
            .map_or("", |text| text.trim());
        let group = (place.file, place.rule.unwrap_or_default(), text.to_owned());
        groups.entry(group).or_default().insert(line);
    }
    groups
}

/// The added lines of each file. `None` stands for a file whose lines Git cannot compare or numbers in another way.
struct Fresh(BTreeMap<String, Option<BTreeSet<u32>>>);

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

    fn has(&self, file: &str, line: u32) -> bool {
        self.first(file, line, line).is_some()
    }
}

#[derive(Default)]
struct Judged {
    findings: BTreeSet<(String, u32, String)>,
    old: usize,
    notes: Vec<String>,
    unread: Vec<Value>,
}

impl Judged {
    fn block(&mut self, file: &str, line: u32, rule: &str) {
        self.findings
            .insert((file.to_owned(), line, rule.to_owned()));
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

    fn unread(&mut self, partial: Vec<PartialFile>, fresh: &Fresh) {
        for mut file in partial {
            let name = file.file.clone();
            let is_judged_elsewhere = tsc::is_source(&name);
            file.ranges.retain(|range| {
                let line = |at: &usize| u32::try_from(*at).unwrap_or(u32::MAX);
                let (first, last) = (line(range.lines.start()), line(range.lines.end()));
                self.unread
                    .push(json!({ "file": name, "first": first, "last": last }));
                match fresh.first(&name, first, last) {
                    Some(line) if !is_judged_elsewhere => {
                        self.block(&name, line, "unread-syntax");
                        false
                    }
                    _ => true,
                }
            });
            if !file.ranges.is_empty() {
                self.notes.push(format!(
                    "own-rules: {file}; a finding that needs this part can be missing"
                ));
            }
        }
    }
}

/// The base file of each file that has a finding or an unread part on a line that Git calls new.
fn moved(run: &Run<'_>, files: &BTreeSet<&str>) -> Result<BTreeMap<String, String>, CheckError> {
    if files.is_empty() || !run.changes.iter().any(|change| change.deleted) {
        return Ok(BTreeMap::new());
    }
    let mut found = git::renames(run.root, run.base, run.tree)?;
    found.retain(|path, _| files.contains(path.as_str()));
    Ok(found)
}

pub(crate) fn job(run: &Run<'_>) -> Result<(Job, Vec<String>), CheckError> {
    let engine = Engine::embedded().map_err(CheckError)?;
    let mut judged = Judged::default();
    let mut texts = Texts::new();
    for path in ruled(run.changes) {
        if !git::is_project_file(run.root, path) {
            judged.notes.push(format!(
                "own-rules: {path} is no regular file and was not read"
            ));
            continue;
        }
        let bytes = fs::read(run.root.join(path)).map_err(io)?;
        match String::from_utf8(bytes) {
            Ok(text) => drop(texts.insert(path.to_owned(), text)),
            Err(_) => judged.block(path, 1, "unread-file"),
        }
    }
    let (found, partial) = scan(&engine, &texts)?;
    let mut fresh = Fresh::of(run.added);
    for place in &found {
        let is_uncounted = |text: &String| rules::has_own_line_ends(text);
        if texts.get(&place.file).is_some_and(is_uncounted) {
            fresh.0.insert(place.file.clone(), None);
        }
    }
    let on_new: BTreeSet<&str> = found
        .iter()
        .filter(|place| fresh.has(&place.file, place.line.unwrap_or(1)))
        .map(|place| place.file.as_str())
        .chain(partial.iter().map(|file| file.file.as_str()))
        .collect();
    let mut sources = Texts::new();
    let moved = moved(run, &on_new)?;
    for (path, from) in &moved {
        if let (Some(before), Some(now)) = (base_text(run, from)?, texts.get(path))
            && !rules::has_own_line_ends(now)
        {
            let lines = git::inserted_lines(&before, now);
            fresh.0.insert(path.clone(), Some(lines));
            sources.insert(from.clone(), before);
        }
    }
    let from = |path: &str| moved.get(path).map_or(path, String::as_str).to_owned();
    let groups = grouped(found, &texts);
    for ((file, ..), lines) in &groups {
        let base_path = from(file);
        if !sources.contains_key(&base_path)
            && lines.iter().any(|line| !fresh.has(file, *line))
            && let Some(before) = base_text(run, &base_path)?
        {
            sources.insert(base_path, before);
        }
    }
    let held = grouped(scan(&engine, &sources)?.0, &sources);
    judged.weigh(groups, &fresh, |file, rule, text| {
        let group = (from(file), rule.to_owned(), text.to_owned());
        held.get(&group).map_or(0, BTreeSet::len)
    });
    judged.unread(partial, &fresh);
    if judged.old > 0 {
        let word = if judged.old == 1 {
            "finding"
        } else {
            "findings"
        };
        judged.notes.push(format!(
            "own-rules: {} old {word} on lines that this change does not touch",
            judged.old
        ));
    }
    let findings: Vec<Value> = judged
        .findings
        .iter()
        .map(|(file, line, rule)| json!({ "file": file, "line": line, "rule": rule }))
        .collect();
    let body = json!({
        "scanned": texts.len(),
        "old": judged.old,
        "findings": findings,
        "unread": judged.unread,
        "rules_not_read": NOT_READ.map(|rule| json!({ "rule": rule, "why": NOT_READ_WHY })),
    });
    Ok((written(run, &body)?, judged.notes))
}

fn base_text(run: &Run<'_>, path: &str) -> Result<Option<String>, CheckError> {
    let bytes = git::blob_at(run.root, run.base, path)?;
    Ok(String::from_utf8(bytes).ok())
}

fn written(run: &Run<'_>, body: &Value) -> Result<Job, CheckError> {
    let evidence = run.dir.join(EVIDENCE);
    let text = body.to_string();
    fs::write(&evidence, &text).map_err(io)?;
    let spec = Format::Json(JsonSpec {
        required: vec![
            ("scanned".into(), JsonType::Number),
            ("old".into(), JsonType::Number),
            ("unread".into(), JsonType::Array),
            ("rules_not_read".into(), JsonType::Array),
        ],
        findings: "findings".into(),
        places: Some(JsonPlaces {
            file: "file".into(),
            line: "line".into(),
            rule: Some("rule".into()),
        }),
    });
    Ok(Job {
        name: jobs::OWN_RULES,
        outcome: report::read(&spec, Some(0), &evidence),
        skipped: false,
        inputs: identity(run.root, jobs::OWN_RULES, &[text], &[]),
        evidence,
    })
}
