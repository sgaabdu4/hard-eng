use crate::code;
use crate::fallow::{self, Diagnostic, VERSION};
use crate::foreign;
use crate::git;
use crate::report::{Location, Outcome};
use crate::work::{CheckError, TempFolder, io};
use serde::Deserialize;
use serde::de::IgnoredAny;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::RangeInclusive;
use std::path::Path;
use std::process::{Command, Output};
use tree_sitter::Node;

/// A function with this score or more needs more tests or fewer branches. Its score is
/// `complexity² × untested³ + complexity`, where `untested` is the part of its lines that no test runs.
pub const LIMIT: u32 = 30;
/// With these limits Fallow names each function under this rule, and some under others too.
const EACH_FUNCTION: &str = "high-cyclomatic-complexity";
const SETTINGS: &str = r#"{
  "sealed": true,
  "failOnParseError": true,
  "ignorePatterns": ["!**/build/**", "!**/dist/**", "!**/coverage/**", "!**/*.min.js"],
  "health": { "maxCyclomatic": 0, "maxCognitive": 0, "inlineThresholdOverrides": false }
}
"#;

/// How often the tests ran each line of a file.
pub type Cover = BTreeMap<String, BTreeMap<u32, u64>>;

#[derive(Deserialize)]
struct Report {
    kind: String,
    version: String,
    findings: Vec<Finding>,
    summary: Summary,
    workspace_diagnostics: Vec<Diagnostic>,
}

#[derive(Deserialize)]
struct Summary {
    files_analyzed: usize,
    functions_analyzed: usize,
}

#[derive(Deserialize)]
struct Finding {
    rule: String,
    details: Function,
}

#[derive(Deserialize)]
struct Function {
    path: String,
    name: String,
    /// Only the sum of an Angular component has it. Its functions stand in the list too.
    component_rollup: Option<IgnoredAny>,
    line: u32,
    col: u32,
    line_count: u32,
    cyclomatic: u32,
}

impl Function {
    fn end(&self) -> u32 {
        self.line.saturating_add(self.line_count.saturating_sub(1))
    }
}

/// The answers of the two starts: the list of files that Fallow reads, and each function.
pub struct Answers<'a> {
    pub listed: &'a str,
    pub code: Option<i32>,
    pub functions: &'a str,
}

/// The place, the name of the rule and its figures. A name holds no figure, so it stays when the
/// function changes.
type Named = BTreeSet<(String, Option<u32>, String, Option<String>)>;

/// The functions with a score of `LIMIT` or more. `judged` are the source files, without test
/// files, of the packages whose tests all ran, and `cover` is what these runs said. A judged file
/// that `cover` does not hold was loaded by no test.
pub fn read(answers: &Answers<'_>, judged: &BTreeSet<String>, cover: &Cover) -> Outcome {
    scored(answers, judged, cover, |_, _, _| true, None).map_or_else(Outcome::Invalid, outcome)
}

fn outcome(places: Named) -> Outcome {
    let locations = places
        .into_iter()
        .map(|(file, line, rule, message)| Location {
            file,
            line,
            rule: Some(rule),
            message,
        });
    Outcome::of(locations.collect())
}

fn scored(
    answers: &Answers<'_>,
    judged: &BTreeSet<String>,
    cover: &Cover,
    keep: impl Fn(&str, u32, u32) -> bool,
    root: Option<&Path>,
) -> Result<Named, String> {
    if !matches!(answers.code, Some(0 | 1)) {
        return Err("Fallow could not list the functions of the project".into());
    }
    let mut report: Report = fallow::form(answers.functions)?;
    if report.kind != "health" || report.version != VERSION {
        return Err(format!("the list of functions is not of Fallow {VERSION}"));
    }
    // A judged file in such a folder is read, and the others change no function of it.
    let others = |one: &Diagnostic| one.kind != fallow::HIDDEN_FOLDER;
    report.workspace_diagnostics.retain(others);
    fallow::all_read(&report.workspace_diagnostics, root)?;
    let listed = fallow::listed(answers.listed, report.summary.files_analyzed)?;
    let functions: Vec<&Function> = report
        .findings
        .iter()
        .filter(|one| one.rule == EACH_FUNCTION)
        .map(|one| &one.details)
        .filter(|one| one.component_rollup.is_none())
        .collect();
    if functions.len() != report.summary.functions_analyzed {
        return Err(format!(
            "Fallow names {} of the {} functions that it read. Next step: remove each fallow-ignore comment, then run the check again.",
            functions.len(),
            report.summary.functions_analyzed
        ));
    }
    if !judged.iter().any(|file| cover.contains_key(file)) {
        return Err("the tests gave no cover for these files, so no function is judged".into());
    }
    let mut places: Named = fallow::not_read(judged, &listed)
        .into_iter()
        .map(|(file, line, rule)| (file, line, rule, None))
        .collect();
    let mut files: BTreeMap<&str, Vec<&Function>> = BTreeMap::new();
    for function in functions {
        // No test calls a template that stands as text in a source file.
        if function.name != "<template>" && judged.contains(&function.path) {
            files.entry(&function.path).or_default().push(function);
        }
    }
    let unloaded = BTreeMap::new();
    for (file, mut functions) in files {
        functions.sort_by_key(|one| (one.line, std::cmp::Reverse(one.end()), one.col));
        let hits = cover.get(file).unwrap_or(&unloaded);
        let loaded = root.map_or_else(Vec::new, |root| loaded_parameters(root, file));
        for (function, lines) in functions.iter().zip(own_lines(&functions, hits, &loaded)) {
            if let Some((rule, figures)) = fault(function.cyclomatic, &lines)
                && keep(file, function.line, function.end())
            {
                let place = (file.to_owned(), Some(function.line));
                places.insert((place.0, place.1, rule.to_owned(), Some(figures)));
            }
        }
    }
    Ok(places)
}

/// The lines of each parameter with a decorator or a property of its class, below the first line of
/// its function. They run when the file is loaded, so they prove no call.
fn loaded_parameters(root: &Path, file: &str) -> Vec<RangeInclusive<u32>> {
    let text = git::read_project_file(root, file).and_then(|text| String::from_utf8(text).ok());
    let Some(tree) = text.and_then(|text| code::tree(file, &text)) else {
        return Vec::new();
    };
    let is_loaded = |node: &Node<'_>| {
        let parts = code::children(*node);
        let is_part =
            |part: &Node<'_>| matches!(part.kind(), "decorator" | "accessibility_modifier");
        node.kind().ends_with("_parameter") && parts.iter().any(is_part)
    };
    let rows = |node: Node<'_>| {
        let first = node.start_position().row;
        let is_below = node.parent()?.start_position().row < first;
        let line = |row: usize| u32::try_from(row + 1).ok();
        is_below.then_some(line(first)?..=line(node.end_position().row)?)
    };
    let all = code::below(tree.root_node()).into_iter();
    all.filter(is_loaded).filter_map(rows).collect()
}

/// The hits of the lines of one function. The first line also runs when the file is loaded, so it
/// proves no call.
#[derive(Clone, Default)]
struct Lines {
    first: Option<u64>,
    others: Vec<u64>,
}

/// A line in two functions belongs to the inner one, except when all of the inner one is on it.
/// The `loaded` parameters of a function count only when it has no other line to judge it by.
fn own_lines(
    functions: &[&Function],
    hits: &BTreeMap<u32, u64>,
    loaded: &[RangeInclusive<u32>],
) -> Vec<Lines> {
    let mut owners: BTreeMap<u32, usize> = BTreeMap::new();
    for (index, function) in functions.iter().enumerate() {
        if function.line_count > 1 {
            let lines = hits.range(function.line..=function.end());
            owners.extend(lines.map(|(line, _)| (*line, index)));
        }
    }
    let mut own = vec![Lines::default(); functions.len()];
    let mut parameters = vec![Vec::new(); functions.len()];
    for (line, index) in owners {
        if let (Some(lines), Some(hit)) = (own.get_mut(index), hits.get(&line)) {
            let start = functions.get(index).map_or(line, |one| one.line);
            // A function inside such a parameter starts in it, and only a call runs its lines.
            let is_loaded =
                |rows: &RangeInclusive<u32>| start < *rows.start() && rows.contains(&line);
            if start == line {
                lines.first = Some(*hit);
            } else if loaded.iter().any(is_loaded) {
                if let Some(held) = parameters.get_mut(index) {
                    held.push(*hit);
                }
            } else {
                lines.others.push(*hit);
            }
        }
    }
    for (lines, parameters) in own.iter_mut().zip(parameters) {
        if lines.others.is_empty() {
            lines.others = parameters;
        }
    }
    for (function, lines) in functions.iter().zip(&mut own) {
        if lines.first.is_none() && lines.others.is_empty() {
            lines.first = hits.get(&function.line).copied();
        }
    }
    own
}

fn fault(complexity: u32, lines: &Lines) -> Option<(&'static str, String)> {
    let run = |hits: &&u64| **hits > 0;
    let others = lines.others.iter().filter(run).count();
    let first = lines.first.iter().filter(run).count();
    let tested = if others == 0 { 0 } else { others + first };
    let all = lines.others.len() + usize::from(lines.first.is_some());
    if !reaches_limit(complexity, all - tested, all) {
        return None;
    }
    Some(if first == 1 && lines.others.is_empty() {
        (
            "hard-eng.risk-not-measured",
            format!("complexity {complexity} on one line: put the body on lines of its own"),
        )
    } else {
        (
            "hard-eng.risk",
            format!("complexity {complexity}, tests run {tested} of its {all} lines"),
        )
    })
}

fn reaches_limit(complexity: u32, untested: usize, lines: usize) -> bool {
    let complexity = u128::from(complexity);
    let cube = |count: usize| u128::try_from(count).unwrap_or(u128::MAX).saturating_pow(3);
    let (untested, all) = if lines == 0 {
        (1, 1)
    } else {
        (cube(untested), cube(lines))
    };
    let score = complexity * complexity * untested + complexity * all;
    score >= u128::from(LIMIT) * all
}

/// Lists each function of the project and judges those in `judged` that `keep` names by their file,
/// first line and last line.
pub fn run(
    fallow: &Path,
    root: &Path,
    judged: &BTreeSet<String>,
    cover: &Cover,
    keep: impl Fn(&str, u32, u32) -> bool,
    mut output: impl FnMut(Command) -> std::io::Result<Output>,
) -> Result<Outcome, CheckError> {
    let judged: BTreeSet<String> = judged
        .iter()
        .filter(|file| !foreign::is_foreign(root, file))
        .cloned()
        .collect();
    if judged.is_empty() {
        return Ok(Outcome::Pass);
    }
    let own = TempFolder::create("hard-eng-risk")?;
    let settings = own.path().join("fallow.json");
    let read = fallow::settings(root, SETTINGS, &judged, &BTreeSet::new())?;
    fs::write(&settings, read).map_err(io)?;
    let listed = output(fallow::list_files(fallow, root, &settings)).map_err(io)?;
    if !listed.status.success() {
        return Ok(Outcome::Invalid(fallow::NO_LIST.into()));
    }
    let mut list = fallow::command(fallow, root, &settings);
    list.args(["--format", "json", "health", "--complexity"]);
    let done = output(list).map_err(io)?;
    let answers = Answers {
        listed: str::from_utf8(&listed.stdout).unwrap_or_default(),
        code: done.status.code(),
        functions: str::from_utf8(&done.stdout).unwrap_or_default(),
    };
    Ok(scored(&answers, &judged, cover, keep, Some(root)).map_or_else(Outcome::Invalid, outcome))
}
