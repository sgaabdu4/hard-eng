use crate::fallow::{self, Diagnostic, VERSION};
use crate::foreign;
use crate::report::Outcome;
use crate::work::{CheckError, TempFolder, io};
use serde::Deserialize;
use serde::de::IgnoredAny;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// A function with this score or more needs more tests or fewer branches. Its score is
/// `complexity² × untested³ + complexity`, where `untested` is the part of its lines that no test runs.
pub const LIMIT: u32 = 30;
/// With these limits Fallow names each function.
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
    findings: Vec<Function>,
    summary: Summary,
    workspace_diagnostics: Vec<Diagnostic>,
}

#[derive(Deserialize)]
struct Summary {
    files_analyzed: usize,
    functions_analyzed: usize,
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

/// The functions with a score of `LIMIT` or more. `judged` are the source files, without test
/// files, of the packages whose tests all ran, and `cover` is what these runs said. A judged file
/// that `cover` does not hold was loaded by no test.
pub fn read(answers: &Answers<'_>, judged: &BTreeSet<String>, cover: &Cover) -> Outcome {
    scored(answers, judged, cover).map_or_else(Outcome::Invalid, fallow::outcome)
}

fn scored(
    answers: &Answers<'_>,
    judged: &BTreeSet<String>,
    cover: &Cover,
) -> Result<fallow::Places, String> {
    if !matches!(answers.code, Some(0 | 1)) {
        return Err("Fallow could not list the functions of the project".into());
    }
    let report: Report = fallow::form(answers.functions)?;
    if report.kind != "health" || report.version != VERSION {
        return Err(format!("the list of functions is not of Fallow {VERSION}"));
    }
    fallow::all_read(&report.workspace_diagnostics)?;
    let listed = fallow::listed(answers.listed, report.summary.files_analyzed)?;
    let functions: Vec<&Function> = report
        .findings
        .iter()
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
    let mut places = fallow::not_read(judged, &listed);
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
        for (function, lines) in functions.iter().zip(own_lines(&functions, hits)) {
            if let Some(rule) = fault(function.cyclomatic, &lines) {
                places.insert((file.to_owned(), Some(function.line), rule));
            }
        }
    }
    Ok(places)
}

/// The hits of the lines of one function. The first line also runs when the file is loaded, so it
/// proves no call.
#[derive(Clone, Default)]
struct Lines {
    first: Option<u64>,
    others: Vec<u64>,
}

/// A line in two functions belongs to the inner one, except when all of the inner one is on it.
fn own_lines(functions: &[&Function], hits: &BTreeMap<u32, u64>) -> Vec<Lines> {
    let mut owners: BTreeMap<u32, usize> = BTreeMap::new();
    for (index, function) in functions.iter().enumerate() {
        if function.line_count > 1 {
            let lines = hits.range(function.line..=function.end());
            owners.extend(lines.map(|(line, _)| (*line, index)));
        }
    }
    let mut own = vec![Lines::default(); functions.len()];
    for (line, index) in owners {
        if let (Some(lines), Some(hit)) = (own.get_mut(index), hits.get(&line)) {
            if functions.get(index).is_some_and(|one| one.line == line) {
                lines.first = Some(*hit);
            } else {
                lines.others.push(*hit);
            }
        }
    }
    for (function, lines) in functions.iter().zip(&mut own) {
        if lines.first.is_none() && lines.others.is_empty() {
            lines.first = hits.get(&function.line).copied();
        }
    }
    own
}

fn fault(complexity: u32, lines: &Lines) -> Option<String> {
    let run = |hits: &&u64| **hits > 0;
    let others = lines.others.iter().filter(run).count();
    let first = lines.first.iter().filter(run).count();
    let tested = if others == 0 { 0 } else { others + first };
    let all = lines.others.len() + usize::from(lines.first.is_some());
    if !reaches_limit(complexity, all - tested, all) {
        return None;
    }
    Some(if first == 1 && lines.others.is_empty() {
        format!(
            "hard-eng.risk-not-measured (complexity {complexity} on one line: put the body on lines of its own)"
        )
    } else {
        format!("hard-eng.risk (complexity {complexity}, tests run {tested} of its {all} lines)")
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

/// Lists each function of the project and judges those in `judged`.
pub fn run(
    fallow: &Path,
    root: &Path,
    judged: &BTreeSet<String>,
    cover: &Cover,
    _keep: impl Fn(&str, u32, u32) -> bool,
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
    fs::write(&settings, foreign::unread_by_fallow(root, SETTINGS)?).map_err(io)?;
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
    Ok(read(&answers, &judged, cover))
}
