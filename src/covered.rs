use crate::booking::{self, Booking};
use crate::git;
use crate::graph;
use crate::jobs;
use crate::reformatted::{Reformatted, Texts, formatted};
use crate::report::{self, Format, JsonPlaces, JsonSpec, JsonType, Outcome};
use crate::rules;
use crate::screen_owed::format::is_same_code;
use crate::tsc;
use crate::verify::is_test_file;
use crate::work::{self, CheckError, Job, Loaded, has_modules_folder, identity, io};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const UNCOVERED: &str = "no test reaches this line";
const NOT_LOADED: &str = "no test loads this file";
const UNKNOWN: &str = "git cannot show the changed lines of this file";
pub const PROBE: [&str; 2] = ["build", "--no-bundle"];

pub enum Source {
    NoRun,
    NotProven(String),
    Report(Vec<(String, PathBuf)>),
}

pub fn in_folder(folder: &str, file: &str) -> String {
    if folder.is_empty() || file.starts_with('/') {
        file.to_owned()
    } else {
        format!("{folder}/{file}")
    }
}

pub fn project_path(folder: &str, file: &str) -> Option<String> {
    if file.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(file.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

pub(crate) struct Changed {
    pub(crate) file: String,
    pub(crate) lines: Vec<u32>,
    pub(crate) unknown: bool,
    pub(crate) repair: Option<String>,
}

fn separator(bytes: &[u8]) -> Option<String> {
    std::str::from_utf8(bytes)
        .ok()?
        .split_inclusive('\n')
        .enumerate()
        .find_map(|(row, line)| {
            let (column, c) = line
                .strip_suffix("\r\n")
                .unwrap_or(line)
                .chars()
                .enumerate()
                .find(|(_, c)| matches!(c, '\r' | '\u{2028}' | '\u{2029}'))?;
            Some(format!(
                "remove U+{:04X} at LF line {}, column {}",
                u32::from(c),
                row + 1,
                column + 1
            ))
        })
}

/// The tools whose settings stand in one file at the root of a package. Another `NAME.config.ts` is
/// source like each other file, because its name does not show who reads it.
const TOOLS: [&str; 56] = [
    "app",
    "astro",
    "ava",
    "babel",
    "capacitor",
    "cdk",
    "codegen",
    "commitlint",
    "contentlayer",
    "craco",
    "cypress",
    "docusaurus",
    "drizzle",
    "esbuild",
    "eslint",
    "gatsby",
    "hardhat",
    "jest",
    "karma",
    "keystatic",
    "knip",
    "lint-staged",
    "metro",
    "next",
    "next-sitemap",
    "nuxt",
    "open-next",
    "orval",
    "panda",
    "playwright",
    "postcss",
    "prettier",
    "prisma",
    "react-router",
    "release",
    "rolldown",
    "rollup",
    "rsbuild",
    "rspack",
    "sanity",
    "solid",
    "stylelint",
    "svelte",
    "svgr",
    "tailwind",
    "trigger",
    "tsdown",
    "tsup",
    "uno",
    "unocss",
    "vite",
    "vitest",
    "vue",
    "wdio",
    "webpack",
    "wxt",
];

pub fn is_tool_config(package: &str, path: &str) -> bool {
    let name = if package.is_empty() {
        Some(path)
    } else {
        path.strip_prefix(package)
            .and_then(|rest| rest.strip_prefix('/'))
    };
    name.filter(|name| !name.contains('/') && tsc::is_source(name))
        .and_then(|name| name.split_once(".config."))
        .is_some_and(|(tool, extension)| TOOLS.contains(&tool) && !extension.contains('.'))
}

/// The changed tool settings that no code of the project imports. Only its tool reads such a file.
pub(crate) fn unnamed_configs<'a>(
    root: &Path,
    packages: &BTreeSet<&str>,
    all: &BTreeSet<String>,
    changed: impl Iterator<Item = &'a str>,
    listed: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut found: BTreeSet<String> = changed
        .filter(|path| packages.iter().any(|one| is_tool_config(one, path)))
        .map(str::to_owned)
        .collect();
    if found.is_empty() {
        return found;
    }
    let every = all.iter().map(String::as_str).collect();
    for file in listed {
        if !counted(&every, file) || all.iter().any(|one| is_tool_config(one, file)) {
            continue;
        }
        let text = git::read_project_file(root, file).and_then(|raw| String::from_utf8(raw).ok());
        found.retain(|setting| {
            !text
                .as_deref()
                .is_none_or(|text| graph::imports_file(file, text, setting))
        });
    }
    found
}

pub(crate) fn owes(loaded: &Loaded, packages: &BTreeSet<&str>, path: &str) -> bool {
    let is_foreign = crate::foreign::is_foreign(&loaded.root, path);
    // Nothing loads a file that only declares types.
    let is_declaration = [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|end| path.ends_with(end));
    counted(packages, path)
        && !is_declaration
        && !is_foreign
        && !crate::languages::is_of_deno(&loaded.root, path)
        && !loaded.tool_configs.contains(path)
        && !loaded
            .untested()
            .iter()
            .any(|(_, files)| files.contains(path))
}

pub(crate) type Untested = [(&'static str, BTreeSet<String>); 4];

/// The changed scripts that need no test, by cause. A header that this change puts above old code frees nothing.
pub(crate) fn untested(loaded: &Loaded) -> Untested {
    let is_generated = |path: &str, text: Option<Vec<u8>>| {
        text.and_then(|bytes| String::from_utf8(bytes).ok())
            .is_some_and(|text| crate::rules::is_generated(path, &text))
    };
    let was_generated = |path: &str| match git::file_at(&loaded.root, &loaded.base, path) {
        Ok(None) => true,
        Ok(text) => is_generated(path, text),
        Err(_) => false,
    };
    let is_story = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        name.contains(".stories.") && loaded.names("storybook")
    };
    let mut found = [
        ("written by a tool", BTreeSet::new()),
        ("stories of Storybook", BTreeSet::new()),
        (
            "browser tests use these helpers, and no job starts them",
            BTreeSet::new(),
        ),
        (
            "tests name these scripts by their path to start them, and no report shows them",
            BTreeSet::new(),
        ),
    ];
    let [(_, generated), (_, stories), (_, helpers), (_, started)] = &mut found;
    let mut others = BTreeSet::new();
    for change in &loaded.changes {
        let path = change.path.as_str();
        if change.deleted || !tsc::is_source(path) || has_modules_folder(path) {
            continue;
        }
        if is_story(path) {
            stories.insert(path.to_owned());
        } else if is_generated(path, git::read_project_file(&loaded.root, path))
            && was_generated(path)
        {
            generated.insert(path.to_owned());
        } else if !is_test_file(path) {
            others.insert(path.to_owned());
        }
    }
    [*helpers, *started] = crate::browser_helpers::found(loaded, &others);
    found
}

pub fn counted(packages: &BTreeSet<&str>, path: &str) -> bool {
    tsc::is_source(path)
        && !is_test_file(path)
        && !has_modules_folder(path)
        && packages.iter().any(|package| {
            package.is_empty()
                || path
                    .strip_prefix(package)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
}

fn owed_added(loaded: &Loaded) -> Result<git::Added, CheckError> {
    let packages = loaded.pick.packages();
    let owed = |path: &str| owes(loaded, &packages, path);
    Ok(git::added_lines_matching(
        &loaded.root,
        &loaded.base,
        &loaded.changes,
        owed,
    )?)
}

pub(crate) fn changed_source(loaded: &Loaded) -> Result<Vec<Changed>, CheckError> {
    from_added(loaded, &owed_added(loaded)?)
}

/// The changed lines without those that only the format changed. `None`: no file of `files` got the format.
pub(crate) fn without_format(
    loaded: &Loaded,
    bun: &work::Tool,
    files: &BTreeSet<&str>,
) -> Result<Option<Vec<Changed>>, CheckError> {
    let reformatted = Reformatted::new(&loaded.root, &loaded.base, bun);
    match reformatted.narrowed(&owed_added(loaded)?, files)? {
        Some(narrowed) => Ok(Some(from_added(loaded, &narrowed.added)?)),
        None => Ok(None),
    }
}

fn from_added(loaded: &Loaded, added: &git::Added) -> Result<Vec<Changed>, CheckError> {
    let packages = loaded.pick.packages();
    let mut found: BTreeMap<String, Changed> = BTreeMap::new();
    let mut starts: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    for line in added
        .lines
        .iter()
        .filter(|line| owes(loaded, &packages, &line.path))
    {
        let path = line.path.as_str();
        let start = starts.entry(path).or_insert_with(|| {
            let text = loaded.text(path).unwrap_or_default();
            crate::start_block::lines(path, &text)
        });
        if start.contains(&line.line) {
            continue;
        }
        found
            .entry(line.path.clone())
            .or_insert_with(|| Changed {
                file: line.path.clone(),
                lines: Vec::new(),
                unknown: false,
                repair: None,
            })
            .lines
            .push(line.line);
    }
    for path in added
        .unknown
        .iter()
        .filter(|path| owes(loaded, &packages, path))
    {
        found
            .entry(path.clone())
            .or_insert_with(|| Changed {
                file: path.clone(),
                lines: Vec::new(),
                unknown: false,
                repair: None,
            })
            .unknown = true;
    }
    for change in &loaded.changes {
        let path = &change.path;
        if change.deleted
            || !owes(loaded, &packages, path)
            || !git::is_project_file(&loaded.root, path)
        {
            continue;
        }
        let bytes = fs::read(loaded.root.join(path)).map_err(io)?;
        if let Some(repair) = separator(&bytes) {
            let count = bytes.split_inclusive(|b| *b == b'\n').count();
            let item = found.entry(path.clone()).or_insert_with(|| Changed {
                file: path.clone(),
                lines: Vec::new(),
                unknown: false,
                repair: None,
            });
            item.repair = Some(repair);
            item.lines = (1..=u32::try_from(count)
                .map_err(|_| CheckError("too many source lines".into()))?)
                .collect();
        }
    }
    Ok(found.into_values().collect())
}

fn file_inputs(loaded: &Loaded, files: &[String]) -> String {
    identity(&loaded.root, jobs::COVERED, &[], files)
}

pub fn has_changed_source(loaded: &Loaded) -> Result<bool, CheckError> {
    Ok(!changed_source(loaded)?.is_empty())
}

pub(crate) fn has_added_source(loaded: &Loaded, added: &git::Added) -> Result<bool, CheckError> {
    Ok(!from_added(loaded, added)?.is_empty())
}

/// Why an added line can be old code.
#[derive(Clone, Copy)]
enum Old {
    Format,
    Move,
    Indent,
    Code,
}

/// The added lines without those of a blamed file that only got another indent. A line stays when the file also got a
/// new line with its text, because no comparison of texts tells which of the two is the new one.
fn without_indent(
    loaded: &Loaded,
    reformatted: &Reformatted<'_>,
    added: &git::Added,
    blamed: &BTreeSet<&str>,
) -> Result<Option<git::Added>, CheckError> {
    if blamed.is_empty() {
        return Ok(None);
    }
    let mut olds: BTreeMap<String, String> =
        git::modified_texts(&loaded.root, &loaded.base, blamed)?;
    olds.extend(reformatted.tidied(blamed)?);
    let plain = |text: &str| -> String {
        let lines = text.lines().map(|line| format!("{}\n", line.trim()));
        lines.collect()
    };
    let mut new: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (file, old) in &olds {
        let Some(now) = loaded.text(file) else {
            continue;
        };
        if rules::has_own_line_ends(old) || rules::has_own_line_ends(&now) {
            continue;
        }
        let now = plain(&now);
        let lines = git::inserted(&plain(old), &now);
        new.insert(file, lines.into_iter().map(|(_, text)| text).collect());
    }
    let is_new = |line: &&git::AddedLine| {
        new.get(line.path.as_str())
            .is_none_or(|texts| texts.contains(line.text.trim()))
    };
    Ok(Some(git::Added {
        lines: added.lines.iter().filter(is_new).cloned().collect(),
        unknown: added.unknown.clone(),
    }))
}

/// The added lines without those of the files that no test loads and that only got other comments.
fn without_same_code(
    loaded: &Loaded,
    added: &git::Added,
    unread: &BTreeSet<&str>,
) -> Result<Option<git::Added>, CheckError> {
    if unread.is_empty() {
        return Ok(None);
    }
    let mut same = BTreeSet::new();
    for (file, old) in git::modified_texts(&loaded.root, &loaded.base, unread)? {
        if loaded
            .text(&file)
            .is_some_and(|now| is_same_code(&file, old.as_bytes(), now.as_bytes()))
        {
            same.insert(file);
        }
    }
    let lines = added.lines.iter().filter(|line| !same.contains(&line.path));
    Ok(Some(git::Added {
        lines: lines.cloned().collect(),
        unknown: added.unknown.clone(),
    }))
}

/// The added lines without those that a file brought from its old place, or `None` when no blamed file moved.
fn without_moved(
    loaded: &Loaded,
    bun: &work::Tool,
    added: &git::Added,
    blamed: &BTreeSet<&str>,
) -> Result<Option<git::Added>, CheckError> {
    let olds =
        git::moved_texts_beside_their_tests(&loaded.root, &loaded.base, &loaded.changes, blamed)?;
    if olds.is_empty() {
        return Ok(None);
    }
    let inserted = |file: &String, old: &str| Some(git::inserted_lines(old, &loaded.text(file)?));
    let mut new: BTreeMap<&str, BTreeSet<u32>> = olds
        .iter()
        .filter_map(|(file, old)| Some((file.as_str(), inserted(file, old)?)))
        .collect();
    // The old text can have had another format.
    let texts: Texts = olds
        .iter()
        .filter(|(file, _)| {
            new.get(file.as_str())
                .is_some_and(|lines| !lines.is_empty())
        })
        .map(|(file, old)| (file.clone(), old.clone().into_bytes()))
        .collect();
    let (tidy, _) = formatted(bun, &texts)?;
    for (file, lines) in &mut new {
        let old = tidy
            .get(*file)
            .and_then(|old| std::str::from_utf8(old).ok());
        let less = old.and_then(|old| inserted(&(*file).to_owned(), old));
        if let Some(less) = less.filter(|less| less.len() < lines.len()) {
            *lines = less;
        }
    }
    let is_new = |line: &&git::AddedLine| {
        new.get(line.path.as_str())
            .is_none_or(|lines| lines.contains(&line.line))
    };
    Ok(Some(git::Added {
        lines: added.lines.iter().filter(is_new).cloned().collect(),
        unknown: added.unknown.clone(),
    }))
}

pub(crate) fn listed_lines(
    root: &Path,
    parts: &[(String, PathBuf)],
    expected: &BTreeSet<String>,
) -> Result<BTreeMap<String, BTreeMap<u32, u64>>, String> {
    let mut reports = Vec::new();
    for (folder, lcov) in parts {
        if matches!(fs::symlink_metadata(lcov),Err(e) if e.kind()==ErrorKind::NotFound) {
            continue;
        }
        let bytes =
            fs::read(lcov).map_err(|e| format!("the coverage report cannot be read: {e}"))?;
        reports.push((folder.as_str(), bytes));
    }
    let parts = reports
        .iter()
        .map(|(folder, bytes)| (*folder, bytes.as_slice()));
    let (records, missing) = match report::lcov_files(root, parts, expected) {
        Ok(records) => (records, BTreeSet::new()),
        Err(report::LcovError::Missing { files, records }) => (records, files),
        Err(report::LcovError::Invalid(why)) => {
            return Err(format!("the coverage report cannot be trusted: {why}"));
        }
    };
    let mut listed: BTreeMap<_, BTreeMap<u32, u64>> = expected
        .difference(&missing)
        .map(|path| (path.clone(), BTreeMap::new()))
        .collect();
    for record in records {
        if let Some(slot) = record.project_path.as_ref().and_then(|p| listed.get_mut(p)) {
            for (number, hits) in record.lines {
                let known = slot.entry(number).or_default();
                *known = known.saturating_add(hits);
            }
        }
    }
    Ok(listed)
}

fn has_no_code(
    lease: &Booking<'_>,
    bun: &work::Tool,
    root: &Path,
    file: &str,
) -> Result<bool, CheckError> {
    let Some(text) = git::read_project_file(root, file) else {
        return Ok(false);
    };
    if String::from_utf8(text).is_ok_and(|text| graph::passes_names_on(file, &text)) {
        return Ok(true);
    }
    let mut cmd = work::tool_command(&bun.fresh_path()?, root);
    cmd.args(PROBE).args(work::path_args(&[file.to_owned()]));
    match lease.output(cmd) {
        Ok(output) => Ok(output.status.success() && output.stdout.trim_ascii().is_empty()),
        Err(error) if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::TimedOut) => {
            Err(work::bun_error(error))
        }
        Err(_) => Ok(false),
    }
}

/// The file, the line and the rule of each finding. A file that has no code leaves `required`.
fn uncovered(
    changed: &[Changed],
    listed: &BTreeMap<String, BTreeMap<u32, u64>>,
    required: &mut BTreeSet<String>,
    has_no_code: &mut dyn FnMut(&str) -> Result<bool, CheckError>,
) -> Result<Vec<(String, u32, String)>, CheckError> {
    let mut findings = Vec::new();
    for item in changed {
        let mut found = |line: u32, rule: String| findings.push((item.file.clone(), line, rule));
        if item.unknown {
            found(1, UNKNOWN.to_owned());
            continue;
        }
        match (listed.get(&item.file), &item.repair) {
            (Some(hits), Some(repair)) => {
                for (line, _) in hits.iter().filter(|(_, hits)| **hits == 0) {
                    found(*line, format!("{UNCOVERED} (Bun line {line}, {repair})"));
                }
            }
            (Some(hits), None) => {
                for line in item.lines.iter().filter(|line| hits.get(line) == Some(&0)) {
                    found(*line, UNCOVERED.to_owned());
                }
            }
            (None, Some(repair)) => found(1, format!("{NOT_LOADED} ({repair})")),
            (None, None) if has_no_code(&item.file)? => {
                required.remove(&item.file);
            }
            (None, None) => {
                let first = item.lines.first().copied().unwrap_or(1);
                found(first, NOT_LOADED.to_owned());
            }
        }
    }
    Ok(findings)
}

fn finding(file: &str, line: u32, rule: &str) -> serde_json::Value {
    serde_json::json!({ "file": file, "line": line, "rule": rule })
}

pub fn job(
    loaded: &Loaded,
    bun: &work::Tool,
    dir: &Path,
    source: &Source,
) -> Result<(Job, BTreeSet<String>), CheckError> {
    let (job, required, _) = job_and_lines(loaded, bun, dir, source)?;
    Ok((job, required))
}

/// The job, the files that a test must load, and the changed lines, so the test rules do not read them again.
pub(crate) fn job_and_lines(
    loaded: &Loaded,
    bun: &work::Tool,
    dir: &Path,
    source: &Source,
) -> Result<(Job, BTreeSet<String>, Vec<Changed>), CheckError> {
    booking::run(
        &loaded.root,
        jobs::COVERED,
        loaded.pick.packages(),
        |lease| judge(loaded, bun, dir, source, lease),
    )
}

fn judge(
    loaded: &Loaded,
    bun: &work::Tool,
    dir: &Path,
    source: &Source,
    lease: &Booking<'_>,
) -> Result<(Job, BTreeSet<String>, Vec<Changed>), CheckError> {
    let added = owed_added(loaded)?;
    let mut changed = from_added(loaded, &added)?;
    let files: Vec<String> = changed.iter().map(|item| item.file.clone()).collect();
    let inputs = file_inputs(loaded, &files);
    let evidence = dir.join(crate::store::COVERAGE);
    let mut required: BTreeSet<_> = files.into_iter().collect();
    if changed.is_empty() {
        fs::write(&evidence, "no changed source line in a picked package\n").map_err(io)?;
        return Ok((
            Job {
                name: jobs::COVERED,
                outcome: Outcome::Pass,
                skipped: true,
                evidence,
                inputs,
            },
            required,
            changed,
        ));
    }
    let listed = match source {
        Source::NoRun => Ok(BTreeMap::new()),
        Source::NotProven(why) => Err(format!(
            "the test run is not proven, so no line is judged: {why}"
        )),
        Source::Report(parts) => listed_lines(&loaded.root, parts, &required),
    };
    let outcome = match listed {
        Err(why) => {
            fs::write(&evidence, format!("{why}\n")).map_err(io)?;
            Outcome::Invalid(why)
        }
        Ok(listed) => {
            let mut known: BTreeMap<String, bool> = BTreeMap::new();
            let mut probe = |file: &str| {
                if let Some(found) = known.get(file) {
                    return Ok(*found);
                }
                let found = has_no_code(lease, bun, &loaded.root, file)?;
                known.insert(file.to_owned(), found);
                Ok(found)
            };
            let mut findings = uncovered(&changed, &listed, &mut required, &mut probe)?;
            let reformatted = Reformatted::new(&loaded.root, &loaded.base, bun);
            let mut added = added;
            for old in [Old::Format, Old::Move, Old::Indent, Old::Code] {
                let blamed = findings.iter().map(|(file, ..)| file.as_str()).collect();
                let less = match old {
                    Old::Format => {
                        let narrowed = reformatted.narrowed(&added, &blamed)?;
                        narrowed.map(|narrowed| narrowed.added)
                    }
                    Old::Move => without_moved(loaded, bun, &added, &blamed)?,
                    Old::Indent => without_indent(loaded, &reformatted, &added, &blamed)?,
                    Old::Code => {
                        let is_unread = |rule: &str| rule == NOT_LOADED;
                        let unread = findings.iter().filter(|(.., rule)| is_unread(rule));
                        let unread = unread.map(|(file, ..)| file.as_str()).collect();
                        without_same_code(loaded, &added, &unread)?
                    }
                };
                let Some(less) = less else { continue };
                changed = from_added(loaded, &less)?;
                let is_left = |file: &String| changed.iter().any(|item| item.file == *file);
                required.retain(|file| listed.contains_key(file) || is_left(file));
                findings = uncovered(&changed, &listed, &mut required, &mut probe)?;
                added = less;
            }
            let findings: Vec<_> = findings
                .iter()
                .map(|(file, line, rule)| finding(file, *line, rule))
                .collect();
            let total: usize = changed.iter().map(|item| item.lines.len()).sum();
            let body = serde_json::json!({ "changed_lines": total, "findings": findings });
            fs::write(&evidence, body.to_string()).map_err(io)?;
            read_evidence(&evidence)
        }
    };
    Ok((
        Job {
            name: jobs::COVERED,
            outcome,
            skipped: false,
            evidence,
            inputs,
        },
        required,
        changed,
    ))
}

pub fn read_evidence(evidence: &Path) -> Outcome {
    let spec = Format::Json(JsonSpec {
        required: vec![("changed_lines".into(), JsonType::Number)],
        findings: "findings".into(),
        places: Some(JsonPlaces {
            file: "file".into(),
            line: "line".into(),
            rule: Some("rule".into()),
        }),
    });
    report::read(&spec, Some(0), evidence)
}
