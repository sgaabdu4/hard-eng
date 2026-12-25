//! The findings of the pinned Dart Decimate: unused code, copies, cycles and complexity of the Dart packages.

use crate::dart_layers::Layers;
use crate::fallow::{self, Mark, Marked, add};
use crate::git;
use crate::graph;
use crate::work::{CheckError, TempFolder, io};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

pub const VERSION: &str = "0.0.83";
const SCHEMA: &str = "dart-decimate.report.v1";
const COPY: &str = "dart-decimate/code-duplication";
const DEAD_FILE: &str = "dart-decimate/dead-file";
const UNUSED: &str = "no program, test or public library uses this file. Remove it, or use it";
const COMPLEX: &str = "dart-decimate/high-";
/// A package can bring native code, a code generator, a command or a rule set that no Dart file imports.
const PACKAGES: [&str; 3] = [
    "dart-decimate/unused-dependency",
    "dart-decimate/unused-dev-dependency",
    "dart-decimate/test-only-dependency",
];
/// Each of these texts takes a finding away, and no setting stops that.
const MARKS: [&str; 2] = ["dart-decimate-ignore", "fallow-ignore"];
/// Folders that Dart Decimate leaves out by their name alone.
const SKIPPED: [&str; 6] = [
    ".dart_tool",
    ".git",
    ".idea",
    ".pub-cache",
    "build",
    "target",
];
const NOT_READ: &str = "Dart Decimate does not read a folder of this name, so nothing here is checked. Give the folder another name";
const LAYER: &str = "dart-decimate/boundary-violation";
const NO_LAYER: &str = "boundary-coverage";
pub(crate) const PACKAGE_LIST: &str = ".dart_tool/package_config.json";

#[derive(Deserialize)]
struct Refusal {
    message: String,
}

#[derive(Deserialize)]
struct Listed {
    files: Vec<ListedFile>,
}

#[derive(Deserialize)]
struct ListedFile {
    path: String,
}

#[derive(Deserialize)]
struct Report {
    schema_version: String,
    tool: String,
    summary: Summary,
    findings: Vec<Finding>,
    clone_groups: Vec<Group>,
    complexity: Vec<Function>,
}

#[derive(Deserialize)]
struct Summary {
    files: usize,
}

#[derive(Deserialize)]
struct Finding {
    rule_id: String,
    kind: String,
    fingerprint: Option<String>,
    message: String,
    path: String,
    line: u32,
    files: Vec<String>,
    actions: Vec<Action>,
}

#[derive(Deserialize)]
struct Action {
    target_symbol: Option<String>,
}

/// What the Dart files that Git leaves out name. The tool does not read them.
#[derive(Default)]
pub(crate) struct Unlisted {
    files: BTreeSet<String>,
    words: BTreeSet<String>,
}

impl Unlisted {
    pub(crate) fn of(root: &Path, packages: &BTreeSet<String>) -> Result<Self, CheckError> {
        let mut names = BTreeMap::new();
        for dir in packages {
            if let Ok((Some(name), _)) = crate::dart_jobs::manifest(root, dir) {
                names.insert(name, dir);
            }
        }
        let mut found = Self::default();
        for file in git::ignored_paths(root, "*.dart")? {
            let is_far = file.split('/').any(|part| part.starts_with('.'));
            if is_far || is_skipped(&file) || graph::owner(packages.iter(), &file).is_none() {
                continue;
            }
            let bytes = git::read_project_file(root, &file).unwrap_or_default();
            let Ok(text) = String::from_utf8(bytes) else {
                continue;
            };
            let is_word = |char: char| char.is_alphanumeric() || char == '_' || char == '$';
            let words = text.split(|char| !is_word(char));
            found.words.extend(words.map(str::to_owned));
            if text.lines().any(|line| line.starts_with("part of ")) {
                continue;
            }
            let folder = Path::new(&file).parent().unwrap_or(Path::new(""));
            for uri in graph::dart_uris(&text).unwrap_or_default() {
                let target = match uri.strip_prefix("package:") {
                    Some(rest) => rest.split_once('/').and_then(|(name, rest)| {
                        let library = graph::join(names.get(name)?, "lib");
                        graph::local(Path::new(&library), rest)
                    }),
                    None => graph::local(folder, &uri),
                };
                found.files.extend(target);
            }
        }
        Ok(found)
    }

    /// Whether a name that the tool calls unused is a word there.
    fn uses(&self, finding: &Finding) -> bool {
        let symbol = |action: &Action| {
            let symbol = action.target_symbol.as_ref()?;
            let name = symbol.rsplit('.').next()?;
            Some(self.words.contains(name))
        };
        let is_use = ["/unused-", "/unrendered-"];
        is_use.iter().any(|rule| finding.rule_id.contains(rule))
            && finding.actions.iter().filter_map(symbol).any(|is| is)
    }
}

/// The Dart files of a project.
pub(crate) struct Sources<'a> {
    pub(crate) packages: &'a BTreeSet<String>,
    /// The folders with a manifest that is data of a test.
    pub(crate) data: &'a BTreeSet<String>,
    pub(crate) files: &'a BTreeSet<String>,
    pub(crate) generated: &'a BTreeSet<String>,
    /// Links to a file. The tool reads each as one more file, and it is judged at its target.
    pub(crate) links: &'a BTreeSet<String>,
    pub(crate) unlisted: &'a Unlisted,
    pub(crate) layers: &'a Layers,
}

#[derive(Deserialize)]
struct Group {
    fingerprint: String,
    line_count: usize,
    instances: Vec<Instance>,
}

#[derive(Deserialize)]
struct Instance {
    path: String,
    start_line: u32,
    end_line: u32,
}

#[derive(Deserialize)]
struct Function {
    rule_id: String,
    path: String,
    symbol: String,
    line: u32,
    cyclomatic_complexity: u32,
    cognitive_complexity: u32,
}

/// The Dart files that Dart Decimate reads, and those that it leaves out by the name of a folder.
fn split(files: &BTreeSet<String>) -> (BTreeSet<String>, BTreeSet<String>) {
    files.iter().cloned().partition(|file| !is_skipped(file))
}

fn is_skipped(file: &str) -> bool {
    let mut folders = file.split('/').rev().skip(1);
    folders.any(|folder| SKIPPED.contains(&folder))
}

/// The folders of a package whose manifest cannot be read, each with a slash at its end. The tool stops at such a manifest, and the Dart jobs name it.
fn broken(root: &Path, packages: &BTreeSet<String>) -> Vec<String> {
    let is_broken = |dir: &&String| crate::dart_jobs::manifest(root, dir).is_err();
    let inner = packages.iter().filter(|dir| !dir.is_empty());
    inner
        .filter(is_broken)
        .map(|dir| format!("{dir}/"))
        .collect()
}

/// The path as a glob that fits only itself.
fn literal(path: &str) -> String {
    let one = |char: char| match char {
        '[' | ']' | '*' | '?' => format!("[{char}]"),
        _ => char.to_string(),
    };
    path.chars().map(one).collect()
}

/// The files of the project that a link leads to.
fn targets(root: &Path, links: &BTreeSet<String>) -> BTreeSet<String> {
    let Ok(root) = fs::canonicalize(root) else {
        return BTreeSet::new();
    };
    let target = |link: &String| {
        let path = fs::canonicalize(root.join(link)).ok()?;
        path.strip_prefix(&root).ok()?.to_str().map(str::to_owned)
    };
    links.iter().filter_map(target).collect()
}

fn has_main(text: &str) -> bool {
    text.lines().any(|line| {
        !line.starts_with(char::is_whitespace)
            && (line.starts_with("main(") || line.contains(" main("))
            && !line.starts_with("//")
    })
}

/// The packages that another package of the project names.
fn needed(root: &Path, packages: &BTreeSet<String>) -> BTreeSet<String> {
    let mut names = BTreeMap::new();
    let mut needs = BTreeSet::new();
    for dir in packages {
        let (name, others) = crate::dart_jobs::manifest(root, dir).unwrap_or_default();
        names.insert(name.unwrap_or_default(), dir.clone());
        needs.extend(others);
    }
    needs
        .iter()
        .filter_map(|name| names.get(name).cloned())
        .collect()
}

/// Each file that something outside the Dart code starts. In an application `lib/` offers nothing to others, so only its programs count there.
fn entries(
    root: &Path,
    packages: &BTreeSet<String>,
    files: &BTreeSet<String>,
) -> Result<BTreeSet<String>, CheckError> {
    let needed = needed(root, packages);
    let text = |file: &str| {
        let bytes = git::read_project_file(root, file).unwrap_or_default();
        String::from_utf8(bytes).unwrap_or_default()
    };
    let is_app = |dir: &String| {
        let library = graph::join(dir, "lib/");
        let is_program = |file: &String| {
            let name = file.strip_prefix(&library);
            name.is_some_and(|name| !name.contains('/')) && has_main(&text(file))
        };
        !needed.contains(dir) && files.iter().any(is_program)
    };
    let apps: BTreeSet<&String> = packages.iter().filter(|dir| is_app(dir)).collect();
    let is_entry = |file: &&String| {
        let dir = graph::owner(packages.iter(), file);
        let inside = dir.map_or(file.as_str(), |dir| {
            file.strip_prefix(dir.as_str())
                .unwrap_or(file)
                .trim_start_matches('/')
        });
        let Some(library) = inside.strip_prefix("lib/") else {
            return inside.ends_with("_test.dart")
                || inside.ends_with("flutter_test_config.dart")
                || has_main(&text(file));
        };
        if dir.is_some_and(|dir| apps.contains(dir)) {
            has_main(&text(file))
        } else {
            !library.starts_with("src/")
        }
    };
    Ok(files.iter().filter(is_entry).cloned().collect())
}

/// The findings in every Dart package of the project. A `generated` file has only the finding that nothing uses it.
pub(crate) fn marked(
    program: &Path,
    root: &Path,
    sources: &Sources<'_>,
    mut output: impl FnMut(Command) -> std::io::Result<Output>,
) -> Result<Result<Marked, String>, CheckError> {
    let generated = sources.generated;
    let all = sources.packages.union(sources.data).cloned().collect();
    let broken = broken(root, &all);
    let is_broken = |file: &str| broken.iter().any(|dir| file.starts_with(dir));
    let (mut files, skipped) = split(sources.files);
    files.retain(|file| !is_broken(file));
    let mut marked = Marked::new();
    for file in skipped.difference(generated) {
        let place = (file.clone(), None, "dart-decimate/not-read".to_owned());
        add(
            &mut marked,
            place,
            Mark::Said(String::new()),
            NOT_READ.to_owned(),
        );
    }
    if files.is_empty() {
        return Ok(Ok(marked));
    }
    let mut links = split(sources.links).0;
    links.retain(|link| !is_broken(link));
    let mut entries = entries(root, sources.packages, &files)?;
    let mut named = targets(root, &links);
    named.extend(sources.unlisted.files.iter().cloned());
    entries.extend(files.intersection(&named).cloned());
    let ignored: Vec<String> = broken.iter().map(|dir| literal(dir) + "**").collect();
    let own = TempFolder::create("hard-eng-dart-decimate")?;
    let settings = own.path().join("dart-decimate.json");
    let mut own_settings = json!({ "ignorePatterns": ignored, "cli": { "entry": entries } });
    if let Some(layers) = sources.layers.setting() {
        own_settings["boundaries"] = layers;
    }
    fs::write(&settings, own_settings.to_string()).map_err(io)?;
    let mut run = |words: &[&str]| {
        let mut command = crate::work::tool_command(program, root);
        command
            .args(words)
            .args(["--format", "json", "--config"])
            .arg(&settings);
        output(command).map_err(io)
    };
    let done = run(&["check"])?;
    let said = str::from_utf8(&done.stdout).unwrap_or_default();
    let count = files.len() + links.len();
    let outside = match counted(said) {
        Some(judged) if judged > count => outside(&run(&["list", "--files"])?.stdout),
        _ => 0,
    };
    match read(root, done.status.code(), said, count + outside, sources) {
        Ok(read) => marked.extend(read),
        Err(why) => return Ok(Err(why)),
    }
    let own: BTreeSet<&String> = files.difference(generated).collect();
    marked.extend(fallow::hiding_marks(root, &own, &MARKS)?);
    Ok(Ok(marked))
}

fn counted(text: &str) -> Option<usize> {
    Some(serde_json::from_str::<Report>(text).ok()?.summary.files)
}

/// How many files the tool read in packages outside the project that a manifest names by a path. Only these have a full path.
fn outside(list: &[u8]) -> usize {
    let list = serde_json::from_slice::<Listed>(list);
    let files = list.map(|list| list.files).unwrap_or_default();
    files.iter().filter(|file| is_outside(&file.path)).count()
}

fn is_outside(file: &str) -> bool {
    Path::new(file).is_absolute()
}

fn read(
    root: &Path,
    code: Option<i32>,
    text: &str,
    files: usize,
    sources: &Sources<'_>,
) -> Result<Marked, String> {
    if !matches!(code, Some(0 | 1)) {
        let why = serde_json::from_str::<Refusal>(text).map(|refusal| refusal.message);
        return Err(format!(
            "Dart Decimate failed: {}",
            why.unwrap_or_else(|_| "it names no reason".to_owned())
        ));
    }
    let report: Report = serde_json::from_str(text).map_err(|error| {
        format!("the report of Dart Decimate has not the expected form: {error}")
    })?;
    if report.schema_version != SCHEMA || report.tool != format!("dart-decimate {VERSION}") {
        return Err(format!("the report is not of Dart Decimate {VERSION}"));
    }
    if report.summary.files != files {
        return Err(format!(
            "Dart Decimate judged {} of the {files} Dart files of the project",
            report.summary.files
        ));
    }
    if code == Some(1) && report.findings.is_empty() {
        return Err("Dart Decimate failed and names no finding".to_owned());
    }
    let mut marked = Marked::new();
    copies(root, &report, sources, &mut marked)?;
    for finding in &report.findings {
        if finding.rule_id == COPY
            || is_outside(&finding.path)
            || finding.rule_id != DEAD_FILE && sources.generated.contains(&finding.path)
            || sources.links.contains(&finding.path)
            || PACKAGES.contains(&finding.rule_id.as_str())
            || sources.unlisted.uses(finding)
            || finding.kind == NO_LAYER && !sources.layers.needs_one(&finding.path)
        {
            continue;
        }
        let place = (
            finding.path.clone(),
            Some(finding.line),
            finding.rule_id.clone(),
        );
        let mut words = finding.message.clone();
        if finding.rule_id == DEAD_FILE {
            UNUSED.clone_into(&mut words);
        } else if finding.files.len() > 1 && finding.rule_id != LAYER {
            words.push_str(&format!(": {}", finding.files.join(", ")));
        }
        let mark = if finding.rule_id.starts_with(COMPLEX) {
            complex(&report, finding)?
        } else {
            Mark::Said(words.replace(&finding.path, ""))
        };
        add(&mut marked, place, mark, words);
    }
    Ok(marked)
}

fn complex(report: &Report, finding: &Finding) -> Result<Mark, String> {
    let is_same = |one: &&Function| {
        (&one.rule_id, &one.path, one.line) == (&finding.rule_id, &finding.path, finding.line)
    };
    let one = report
        .complexity
        .iter()
        .find(is_same)
        .ok_or("the two lists of Dart Decimate do not hold the same functions")?;
    Ok(Mark::Complex {
        function: one.symbol.clone(),
        cyclomatic: one.cyclomatic_complexity,
        cognitive: one.cognitive_complexity,
    })
}

fn copies(
    root: &Path,
    report: &Report,
    sources: &Sources<'_>,
    marked: &mut Marked,
) -> Result<(), String> {
    let named: BTreeSet<&str> = report
        .findings
        .iter()
        .filter(|finding| finding.rule_id == COPY)
        .filter_map(|finding| finding.fingerprint.as_deref())
        .collect();
    let groups: BTreeSet<&str> = report
        .clone_groups
        .iter()
        .map(|group| group.fingerprint.as_str())
        .collect();
    if named != groups {
        return Err("the two lists of Dart Decimate do not hold the same copies".to_owned());
    }
    for group in &report.clone_groups {
        let is_own = |one: &&Instance| !sources.links.contains(&one.path);
        let places: Vec<&Instance> = group.instances.iter().filter(is_own).collect();
        if places.len() < 2 {
            continue;
        }
        for (number, one) in places.iter().enumerate() {
            if is_outside(&one.path) || sources.generated.contains(&one.path) {
                continue;
            }
            let other = places
                .iter()
                .enumerate()
                .find(|(at, _)| *at != number)
                .map(|(_, other)| format!("{}:{}", other.path, other.start_line));
            let words = format!(
                "copied code, {} lines, also in {}. Keep one of them and use it in both places",
                group.line_count,
                other.unwrap_or_default()
            );
            let text = git::read_project_file(root, &one.path)
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .ok_or_else(|| format!("{} cannot be read", one.path))?;
            let code: Vec<&str> = (1..)
                .zip(text.lines())
                .filter(|(line, _)| (one.start_line..=one.end_line).contains(line))
                .map(|(_, line)| line)
                .collect();
            let place = (one.path.clone(), Some(one.start_line), COPY.to_owned());
            let mark = Mark::Copied(fallow::plain(&code.join("\n")));
            add(marked, place, mark, words);
        }
    }
    Ok(())
}

/// Puts the package lists of the project into a checkout of its base, so that both name the same packages.
pub(crate) fn link_packages(from: &Path, to: &Path, folder: &str) -> Result<(), CheckError> {
    let (from, to) = (
        from.join(folder).join(PACKAGE_LIST),
        to.join(folder).join(PACKAGE_LIST),
    );
    if !from.is_file() {
        return Ok(());
    }
    fs::create_dir_all(to.parent().unwrap_or(&to)).map_err(io)?;
    fs::copy(&from, &to).map(|_| ()).map_err(io)
}
