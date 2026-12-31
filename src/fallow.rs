pub(crate) mod aged;
mod listed;
mod needed;
pub(crate) mod started;

use crate::foreign;
use crate::git;
use crate::graph::{self, DEPENDENCY_SECTIONS};
use crate::layers::Layers;
use crate::tools::sha256_hex;
use crate::tsc;
use crate::work::{self, CheckError, TempFolder, io};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

pub const VERSION: &str = "4.1.0";
/// A function over one of these is a finding. A project cannot move them.
pub const MOST_BRANCHES: u32 = 20;
pub const MOST_COGNITIVE: u32 = 15;
/// With these settings no file of the project gives Fallow other ones. The risk score needs the
/// cover of the tests, so its limit is out of reach here. The patterns make Fallow read the
/// folders that it leaves out by their name alone. A name marked as deprecated can still be in use
/// while its users move, so that is no finding. A comment that raises a limit has no effect here.
const SETTINGS: &str = r#"{
  "sealed": true,
  "keepExportTags": [],
  "failOnParseError": true,
  "ignorePatterns": ["!**/build/**", "!**/dist/**", "!**/coverage/**", "!**/*.min.js"],
  "rules": { "deprecated-export-in-use": "off", "invalid-threshold-override": "off" },
  "duplication": {
    "ignoreDefaults": false,
    "ignoreSymlinks": false,
    "tests": { "ignore": false },
    "ignore": ["**/*.test.*", "**/*.spec.*", "**/__tests__/**", "**/__mocks__/**"]
  },
  "health": { "maxCrap": 1000000000, "inlineThresholdOverrides": false, LIMITS }
}
"#;

fn with_limits() -> String {
    let limits = format!(r#""maxCyclomatic": {MOST_BRANCHES}, "maxCognitive": {MOST_COGNITIVE}"#);
    SETTINGS.replace("LIMITS", &limits)
}

/// What to change first, made from the other findings.
const ADVICE: &str = "fallow/refactoring-target";
const COMPLEX: &str = "fallow/high-";
const MANY_BRANCHES: &str = "fallow/high-cyclomatic-complexity";
/// A function over both limits. Fallow names it twice, once for each limit.
const TOO_COMPLEX: &str = "fallow/high-complexity";
const COPY: &str = "fallow/code-duplication";
pub(crate) const UNUSED_FILE: &str = "fallow/unused-file";
const UNUSED_MEMBER: &str = "fallow/unused-class-member";
const UNUSED_PACKAGES: [&str; 3] = [
    "fallow/unused-dependency",
    "fallow/unused-dev-dependency",
    "fallow/unused-optional-dependency",
];
/// Each of these texts takes a finding away, and no setting stops that.
const MARKS: [&str; 2] = ["fallow-ignore", "@expected-unused"];
const PLUGIN_START: &str = "fallow-plugin-";
const PLUGIN_FOLDER: &str = ".fallow/plugins";
const IGNORE_FILE: &str = ".ignore";
/// These parts read the history of Git, and no finding comes from them.
const HISTORY: [&str; 3] = [
    "hotspots-skipped",
    "change-coupling-skipped",
    "shallow-clone",
];

const NOT_READ: &str = "Fallow does not read this file, so nothing judges it";
const HIDES: &str = "this text hides a finding. Remove it and repair the finding";
const PLUGIN: &str = "a plugin can hide findings. Remove it";
const IGNORES: &str = "this file hides source files from the check. Remove it";
/// Fallow left out a folder whose name starts with a dot.
pub(crate) const HIDDEN_FOLDER: &str = "skipped-source-dotdir";
/// A manifest names a built file, and Fallow finds no source of it.
const UNBUILT: &str = "build-output-entry-unmapped";
pub(crate) const NO_LIST: &str = "Fallow could not list the files of the project";

pub(crate) type Place = (String, Option<u32>, String);
pub(crate) type Places = BTreeSet<Place>;
/// The folder of each manifest that names such a built file, with that file.
pub(crate) type Unbuilt = BTreeMap<String, String>;

/// What stays the same of a finding when the lines above it move.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum Mark {
    Said(String),
    Copied(String),
    Complex {
        function: String,
        cyclomatic: u32,
        cognitive: u32,
    },
}

/// Each place with its marks, and the words for the reader.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Told {
    pub(crate) marks: BTreeSet<Mark>,
    pub(crate) words: BTreeSet<String>,
}

pub(crate) type Marked = BTreeMap<Place, Told>;

pub(crate) fn add(marked: &mut Marked, place: Place, mark: Mark, words: String) {
    let told = marked.entry(place).or_default();
    told.marks.insert(mark);
    told.words.insert(words);
}

fn add_plain(marked: &mut Marked, places: impl IntoIterator<Item = Place>, words: &str) {
    for place in places {
        add(
            marked,
            place,
            Mark::Said(words.to_owned()),
            words.to_owned(),
        );
    }
}

fn is_of_package(rule: &str) -> bool {
    UNUSED_PACKAGES.contains(&rule)
}

#[derive(Deserialize)]
struct Sarif {
    version: String,
    runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    tool: Tool,
    results: Vec<Finding>,
}

#[derive(Deserialize)]
struct Tool {
    driver: Driver,
}

#[derive(Deserialize)]
struct Driver {
    name: String,
    version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Finding {
    rule_id: String,
    message: Message,
    locations: Vec<At>,
}

#[derive(Deserialize)]
struct Message {
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct At {
    physical_location: Physical,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Physical {
    artifact_location: Artifact,
    region: Option<Region>,
}

#[derive(Deserialize)]
struct Artifact {
    uri: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Region {
    start_line: Option<u32>,
}

#[derive(Deserialize)]
struct Facts {
    kind: String,
    version: String,
    dead_code: Dead,
    architecture: Dead,
    duplication: Copies,
    health: Health,
    workspace_diagnostics: Vec<Diagnostic>,
}

#[derive(Deserialize)]
struct Dead {
    total_findings: usize,
}

/// One finding with what its rule knows of it.
#[derive(Deserialize)]
struct Row<T> {
    details: T,
}

#[derive(Deserialize)]
struct Copies {
    stats: CopyCount,
    findings: Vec<Row<Group>>,
}

#[derive(Deserialize)]
struct Group {
    line_count: usize,
    instances: Vec<Instance>,
}

#[derive(Deserialize)]
struct Instance {
    file: String,
    start_line: u32,
    fragment: String,
}

#[derive(Deserialize)]
struct CopyCount {
    clone_instances: usize,
}

#[derive(Deserialize)]
struct Health {
    summary: Summary,
    findings: Vec<Row<Unhealthy>>,
}

/// A finding of a style sheet has no function.
#[derive(Deserialize)]
#[serde(untagged)]
enum Unhealthy {
    Function(Function),
    Other(IgnoredAny),
}

#[derive(Deserialize)]
struct Function {
    path: String,
    name: String,
    line: u32,
    cyclomatic: u32,
    cognitive: u32,
}

#[derive(Deserialize)]
struct Summary {
    files_analyzed: usize,
}

#[derive(Deserialize)]
pub(crate) struct Diagnostic {
    path: String,
    pub(crate) kind: String,
    #[serde(default)]
    degrades_analysis: bool,
    message: Option<String>,
    entry: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    files: BTreeSet<String>,
}

/// The answers of the two starts: the list of files that Fallow reads, and its findings.
pub struct Answers<'a> {
    pub listed: &'a str,
    pub code: Option<i32>,
    pub findings: &'a str,
    pub facts: &'a str,
}

/// The findings of Fallow in every file of the project. `sources` are the JavaScript and
/// TypeScript files that must be read. A `generated` one has only the finding that nothing uses it.
pub fn read(
    answers: &Answers<'_>,
    sources: &BTreeSet<String>,
    generated: &BTreeSet<String>,
) -> Result<Places, String> {
    judged(answers, sources, generated, None).map(|judged| judged.places.into_keys().collect())
}

/// The findings of one start of Fallow, the files that it should read and did not, and those that it did.
struct Judged {
    places: Marked,
    unread: BTreeSet<String>,
    listed: BTreeSet<String>,
    unbuilt: Unbuilt,
}

fn judged(
    answers: &Answers<'_>,
    sources: &BTreeSet<String>,
    generated: &BTreeSet<String>,
    root: Option<&Path>,
) -> Result<Judged, String> {
    let code = answers.code.ok_or("Fallow ended with no exit code")?;
    if code != 0 && code != 1 {
        return Err(format!("Fallow failed with exit code {code}"));
    }
    let facts: Facts = form(answers.facts)?;
    if facts.kind != "combined" || facts.version != VERSION {
        return Err(format!(
            "the facts are not of a whole run of Fallow {VERSION}"
        ));
    }
    all_read(&facts.workspace_diagnostics, root)?;
    if code != 0 {
        return Err("Fallow failed and names no reason".into());
    }
    let listed = listed(answers.listed, facts.health.summary.files_analyzed)?;
    let mut places = findings(answers.findings, &facts, &listed, generated)?;
    let sources = sources.difference(generated).cloned().collect();
    add_plain(&mut places, not_read(&sources, &listed), NOT_READ);
    let unread = sources.difference(&listed).cloned().collect();
    let unbuilt = facts.workspace_diagnostics.iter();
    let unbuilt = unbuilt.filter(|one| one.kind == UNBUILT).map(|one| {
        let folder = one.path.trim_end_matches("package.json");
        let entry = one.entry.clone().unwrap_or_default();
        (folder.trim_end_matches('/').to_owned(), entry)
    });
    Ok(Judged {
        places,
        unread,
        listed,
        unbuilt: unbuilt.collect(),
    })
}

/// Those of `files` whose package is one of `unbuilt`, each with the folder of that package.
pub(crate) fn of_unbuilt<'a>(
    root: &Path,
    all: &BTreeSet<String>,
    unbuilt: &Unbuilt,
    files: impl Iterator<Item = &'a String>,
) -> Vec<(&'a String, String)> {
    if unbuilt.is_empty() {
        return Vec::new();
    }
    let mut packages = graph::packages(root);
    packages.extend(own_packages(root, all));
    packages.extend(unbuilt.keys().cloned());
    let found = files.filter_map(|file| {
        let folder = graph::owner(packages.iter(), file)?;
        unbuilt.contains_key(folder).then(|| (file, folder.clone()))
    });
    found.collect()
}

/// Whether the root package has no dependency and no workspace, so that no install makes a folder.
fn installs_nothing(root: &Path) -> bool {
    let manifest = git::read_project_file(root, "package.json");
    let manifest = manifest.and_then(|text| serde_json::from_slice::<Value>(&text).ok());
    manifest.is_some_and(|manifest| {
        let mut parts = DEPENDENCY_SECTIONS.iter().chain(&["workspaces"]);
        parts.all(|part| manifest.get(part).is_none_or(is_empty))
    })
}

fn is_empty(part: &Value) -> bool {
    part.as_object().is_some_and(serde_json::Map::is_empty)
}

/// Whether the folder holds only files that Git ignores. A change of branch leaves such a folder of a package that the new branch does not have.
fn is_left_over(root: &Path, folder: &str) -> bool {
    git::tree_paths(root, &format!(":(literal){folder}")).is_ok_and(|files| files.is_empty())
}

pub(crate) fn all_read(diagnostics: &[Diagnostic], root: Option<&Path>) -> Result<(), String> {
    let is_needless = |one: &Diagnostic| {
        root.is_some_and(|root| match one.kind.as_str() {
            "node-modules-missing" => one.path == "node_modules" && installs_nothing(root),
            "glob-matched-no-package-json" => is_left_over(root, &one.path),
            // The settings name each such folder with a judged file.
            "undeclared-workspace" => true,
            // Dead code starts Fallow again for such a package, and names it.
            UNBUILT => true,
            _ => false,
        })
    };
    let unsure: Vec<String> = diagnostics
        .iter()
        .filter(|one| one.degrades_analysis || one.kind.starts_with("source-"))
        .filter(|one| !is_needless(one))
        .filter(|one| !HISTORY.contains(&one.kind.as_str()))
        .map(|one| {
            let why = one.message.as_deref().unwrap_or("no reason is given");
            format!("{} ({}: {why})", one.path, one.kind)
        })
        .collect();
    if unsure.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Fallow could not read all that it needs: {}. Next step: when the packages of the project are not installed, install them. Repair each other named cause, then run the check again.",
        unsure.join(", ")
    ))
}

/// The files that Fallow listed, when it judged each of them.
pub(crate) fn listed(text: &str, judged: usize) -> Result<BTreeSet<String>, String> {
    let listed: Listed = form(text)?;
    if judged != listed.files.len() {
        return Err(format!(
            "Fallow judged {judged} of the {} files that it listed",
            listed.files.len()
        ));
    }
    Ok(listed.files)
}

pub(crate) fn not_read(sources: &BTreeSet<String>, listed: &BTreeSet<String>) -> Places {
    let unread = sources.difference(listed).cloned();
    unread
        .map(|file| (file, None, "fallow/not-read".to_owned()))
        .collect()
}

pub(crate) fn form<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, String> {
    serde_json::from_str(text)
        .map_err(|error| format!("a report of Fallow has not the expected form: {error}"))
}

/// The copies and the complex functions by their file and first line.
struct Details {
    copies: BTreeMap<(String, u32), Vec<(Mark, String)>>,
    complex: BTreeMap<(String, u32), BTreeSet<Mark>>,
}

impl Details {
    fn of(facts: &Facts) -> Details {
        let mut found = Details {
            copies: BTreeMap::new(),
            complex: BTreeMap::new(),
        };
        for Row { details: group } in &facts.duplication.findings {
            for (number, one) in group.instances.iter().enumerate() {
                let other = group.instances.iter().enumerate();
                let other = other
                    .filter(|(at, _)| *at != number)
                    .map(|(_, other)| format!("{}:{}", other.file, other.start_line))
                    .next()
                    .unwrap_or_default();
                let words = format!(
                    "copied code, {} lines, also in {other}. Keep one of them and use it in both places",
                    group.line_count
                );
                found
                    .copies
                    .entry((one.file.clone(), one.start_line))
                    .or_default()
                    .push((Mark::Copied(plain(&one.fragment)), words));
            }
        }
        for row in &facts.health.findings {
            let Unhealthy::Function(one) = &row.details else {
                continue;
            };
            found
                .complex
                .entry((one.path.clone(), one.line))
                .or_default()
                .insert(Mark::Complex {
                    function: one.name.clone(),
                    cyclomatic: one.cyclomatic,
                    cognitive: one.cognitive,
                });
        }
        found
    }
}

/// The rule that a function breaks. Old findings keep the one name for a function over both limits.
fn too_complex(mark: &Mark) -> Option<&'static str> {
    let Mark::Complex {
        cyclomatic,
        cognitive,
        ..
    } = mark
    else {
        return None;
    };
    match (*cyclomatic > MOST_BRANCHES, *cognitive > MOST_COGNITIVE) {
        (true, true) => Some(TOO_COMPLEX),
        (true, false) => Some(MANY_BRANCHES),
        (false, true) => Some("fallow/high-cognitive-complexity"),
        (false, false) => None,
    }
}

/// A piece of code without what a formatter changes.
pub(crate) fn plain(code: &str) -> String {
    code.chars()
        .filter(|one| {
            !one.is_whitespace() && !matches!(one, ';' | ',' | '(' | ')' | '"' | '\'' | '`')
        })
        .collect()
}

fn findings(
    text: &str,
    facts: &Facts,
    listed: &BTreeSet<String>,
    generated: &BTreeSet<String>,
) -> Result<Marked, String> {
    let sarif: Sarif = form(text)?;
    if sarif.version != "2.1.0" || sarif.runs.is_empty() {
        return Err("the report of Fallow is no SARIF report of a run".into());
    }
    let details = Details::of(facts);
    let (mut copies, mut others) = (0, 0);
    let mut marked = Marked::new();
    for run in sarif.runs {
        if run.tool.driver.name != "fallow" || run.tool.driver.version != VERSION {
            return Err(format!("the report is not of Fallow {VERSION}"));
        }
        for finding in run.results {
            if finding.locations.is_empty() {
                return Err(format!("Fallow names no place for {}", finding.rule_id));
            }
            match finding.rule_id.as_str() {
                COPY => copies += 1,
                ADVICE => continue,
                _ => others += 1,
            }
            for place in finding.locations {
                let place = place.physical_location;
                let mut file = place.artifact_location.uri;
                if !listed.contains(&file) {
                    // Fallow writes the path as a part of a web address.
                    file = git::name_of(&file).unwrap_or(file);
                }
                if finding.rule_id != UNUSED_FILE && generated.contains(&file) {
                    continue;
                }
                let line = place.region.and_then(|region| region.start_line);
                let at = (file.clone(), line.unwrap_or(0));
                let words = &finding.message.text;
                let place = (file, line, finding.rule_id.clone());
                match (details.copies.get(&at), details.complex.get(&at)) {
                    (Some(all), _) if finding.rule_id == COPY => {
                        for (mark, words) in all {
                            add(&mut marked, place.clone(), mark.clone(), words.clone());
                        }
                    }
                    (_, Some(all)) if finding.rule_id.starts_with(COMPLEX) => {
                        let named = all
                            .iter()
                            .filter_map(|mark| Some((mark, too_complex(mark)?)));
                        let said = finding.rule_id.as_str();
                        let own = named.filter(|(_, rule)| [said, TOO_COMPLEX].contains(rule));
                        let own: Vec<_> = own.collect();
                        if own.is_empty() {
                            return Err(format!("Fallow names no function for {said}"));
                        }
                        for (mark, rule) in own {
                            let place = (place.0.clone(), place.1, rule.to_owned());
                            add(&mut marked, place, mark.clone(), words.clone());
                        }
                    }
                    _ => add(&mut marked, place, Mark::Said(words.clone()), words.clone()),
                }
            }
        }
    }
    // One fault can have several places in the report, but none can be left out.
    let least = facts.dead_code.total_findings
        + facts.architecture.total_findings
        + facts.health.findings.len();
    if copies != facts.duplication.stats.clone_instances || others < least {
        return Err("the two reports of Fallow do not hold the same findings".into());
    }
    Ok(marked)
}

/// Fallow does not see the use of a class member through a name with no known type. So a member
/// is unused only when no file reads its name from any value.
fn drop_read_members(
    root: &Path,
    read: &BTreeSet<&String>,
    places: &mut Marked,
) -> Result<(), CheckError> {
    if !places.keys().any(|place| place.2 == UNUSED_MEMBER) {
        return Ok(());
    }
    let texts = read
        .iter()
        .map(|file| text_of(root, file))
        .collect::<Result<Vec<_>, _>>()?;
    let is_read = |words: &str| {
        let member = words.split('\'').nth(1);
        let member = member.and_then(|name| name.rsplit_once('.'));
        member.is_some_and(|(_, name)| texts.iter().any(|text| reads_member(text, name)))
    };
    places.retain(|place, told| {
        if place.2 == UNUSED_MEMBER {
            told.words.retain(|words| !is_read(words));
            let is_unread = |mark: &Mark| !matches!(mark, Mark::Said(words) if is_read(words));
            told.marks.retain(is_unread);
        }
        !told.words.is_empty()
    });
    Ok(())
}

fn text_of(root: &Path, file: &str) -> Result<Vec<u8>, CheckError> {
    git::read_project_file(root, file)
        .ok_or_else(|| CheckError(format!("{file} is not a regular file of the project")))
}

fn reads_member(text: &[u8], name: &str) -> bool {
    let wanted = format!(".{name}");
    let goes_on = |byte: &u8| byte.is_ascii_alphanumeric() || b"_$".contains(byte);
    let mut parts = text.windows(wanted.len()).enumerate();
    parts.any(|(at, part)| {
        part == wanted.as_bytes() && !text.get(at + part.len()).is_some_and(goes_on)
    })
}

/// Each line of these files that holds one of the texts.
pub(crate) fn hiding_marks(
    root: &Path,
    files: &BTreeSet<&String>,
    marks: &[&str],
) -> Result<Marked, CheckError> {
    let mut places = Marked::new();
    for file in files {
        let bytes = text_of(root, file)?;
        for (number, line) in (1..).zip(bytes.split(|byte| *byte == b'\n')) {
            for mark in marks {
                let mut parts = line.windows(mark.len());
                if parts.any(|part| part == mark.as_bytes()) {
                    let place = ((*file).clone(), Some(number), (*mark).to_owned());
                    let own = Mark::Said(sha256_hex(line.trim_ascii()));
                    add(&mut places, place, own, HIDES.to_owned());
                }
            }
        }
    }
    Ok(places)
}

/// What a project can still use to hide a finding from Fallow: a comment in a file that it reads, a
/// plugin that names each file as a start of the program, and an ignore file.
fn hiding(
    root: &Path,
    read: &BTreeSet<&String>,
    unread: &BTreeSet<String>,
) -> Result<Marked, CheckError> {
    let mut places = hiding_marks(root, read, &MARKS)?;
    for (folder, start) in [("", PLUGIN_START), (PLUGIN_FOLDER, "")] {
        for name in names(&root.join(folder))? {
            if name.starts_with(start) {
                let path = Path::new(folder).join(name);
                let place = (git::shown(&path), None, "fallow/plugin".to_owned());
                add_plain(&mut places, [place], PLUGIN);
            }
        }
    }
    for folder in unread
        .iter()
        .flat_map(|file| Path::new(file).ancestors().skip(1))
    {
        let path = folder.join(IGNORE_FILE);
        if fs::symlink_metadata(root.join(&path)).is_ok() {
            let place = (git::shown(&path), None, "fallow/ignore-file".to_owned());
            add_plain(&mut places, [place], IGNORES);
        }
    }
    Ok(places)
}

fn names(folder: &Path) -> Result<Vec<String>, CheckError> {
    match fs::read_dir(folder) {
        Ok(entries) => entries
            .map(|entry| Ok(git::shown(Path::new(&entry.map_err(io)?.file_name()))))
            .collect(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(io(error)),
    }
}

/// The settings with each folder of the files that lies in a hidden folder, because Fallow leaves
/// hidden folders out by their name. A folder beside it stays out, as that of a skill. `starts` are
/// the files that a text starts.
pub(crate) fn settings(
    root: &Path,
    text: &str,
    files: &BTreeSet<String>,
    starts: &BTreeSet<String>,
) -> Result<String, CheckError> {
    let bad = |error: serde_json::Error| CheckError(format!("the settings of Fallow: {error}"));
    let mut settings: Value = serde_json::from_str(text).map_err(bad)?;
    let folders: BTreeSet<String> = files
        .iter()
        .filter_map(|file| hidden_folder(file))
        .map(literal)
        .collect();
    if let Some(patterns) = settings["ignorePatterns"].as_array_mut() {
        patterns.extend(folders.iter().map(|name| format!("!{name}/*").into()));
        patterns.extend(foreign::unread_by_fallow(root).map(Value::from));
    }
    // A text that Fallow does not read starts the scripts of such a folder.
    let folders = folders.iter().map(|name| format!("{name}/*"));
    let starts: Vec<String> = folders
        .chain(starts.iter().map(|file| literal(file)))
        .collect();
    settings["entry"] = starts.into();
    let own: Vec<String> = own_packages(root, files)
        .iter()
        .map(|one| literal(one))
        .collect();
    if !own.is_empty() {
        settings["workspaces"] = serde_json::json!({ "patterns": own });
    }
    Ok(settings.to_string())
}

/// Each folder above the files with a named manifest that is in no package of the project, such as the package of a
/// supplier or an example. It is a package of its own for Fallow too, so nobody must add it to the workspaces. Files
/// beside a manifest with no name belong to the package above: the entry files of a package are never unused.
fn own_packages(root: &Path, files: &BTreeSet<String>) -> BTreeSet<String> {
    let packages = graph::packages(root);
    let folders: BTreeSet<&str> = files
        .iter()
        .flat_map(|file| Path::new(file).ancestors().skip(1))
        .filter_map(Path::to_str)
        .filter(|folder| !folder.is_empty())
        .collect();
    let mut own = BTreeSet::new();
    // A folder comes before those in it.
    for folder in folders {
        let is_in = |packages: &BTreeSet<String>| graph::owner(packages.iter(), folder).is_some();
        if !is_in(&packages) && !is_in(&own) && has_name(root, folder) {
            own.insert(folder.to_owned());
        }
    }
    own
}

fn has_name(root: &Path, folder: &str) -> bool {
    git::read_project_file(root, &format!("{folder}/package.json"))
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .is_some_and(|manifest| manifest["name"].is_string())
}

/// A pattern for this path alone.
fn literal(path: &str) -> String {
    path.replace(['*', '?', '[', ']', '{', '}', '!', '\\'], "?")
}

fn hidden_folder(file: &str) -> Option<&str> {
    let (folder, _) = file.rsplit_once('/')?;
    folder
        .split('/')
        .any(|name| name.starts_with('.'))
        .then_some(folder)
}

pub(crate) fn command(fallow: &Path, root: &Path, settings: &Path) -> Command {
    let mut command = work::tool_command(fallow, root);
    if let Some(empty) = settings.parent() {
        // The Git settings of the person can name files that Fallow then leaves out.
        command.env("HOME", empty).env("XDG_CONFIG_HOME", empty);
    }
    command
        .env("FALLOW_TELEMETRY_DISABLED", "1")
        .env("FALLOW_UPDATE_CHECK", "off")
        // Without a commit it takes the time of day, and calls its own result unsure.
        .env("FALLOW_CLOCK_EPOCH", "1")
        .args(["--root", ".", "--quiet", "--no-cache"])
        .args(["--max-file-size", "0"])
        .arg("--config")
        .arg(settings);
    command
}

pub(crate) fn list_files(fallow: &Path, root: &Path, settings: &Path) -> Command {
    let mut list = command(fallow, root, settings);
    list.args(["--format", "json", "project", "info", "--files"]);
    list
}

/// Judges dead code, copies and complexity in the whole project. It needs no result of a test.
pub fn run(
    fallow: &Path,
    root: &Path,
    sources: &BTreeSet<String>,
    generated: &BTreeSet<String>,
    output: impl FnMut(Command) -> std::io::Result<Output>,
) -> Result<Result<Places, String>, CheckError> {
    let layers = Layers::read(root, sources);
    Ok(marked(
        fallow,
        root,
        (sources, generated),
        (&layers, &BTreeSet::new()),
        output,
    )?
    .map(|(marked, _)| marked.into_keys().collect()))
}

/// The findings with what a comparison needs. The inner error is a run that is not proved.
pub(crate) fn marked(
    fallow: &Path,
    root: &Path,
    (sources, generated): (&BTreeSet<String>, &BTreeSet<String>),
    (layers, starts): (&Layers, &BTreeSet<String>),
    mut output: impl FnMut(Command) -> std::io::Result<Output>,
) -> Result<Result<(Marked, Unbuilt), String>, CheckError> {
    let sources: BTreeSet<String> = sources
        .iter()
        .filter(|file| tsc::is_source(file) && !root.join(file).is_symlink())
        .filter(|file| !foreign::is_foreign(root, file))
        .cloned()
        .collect();
    if sources.is_empty() {
        return Ok(Ok((Marked::new(), Unbuilt::new())));
    }
    let own = TempFolder::create("hard-eng-fallow")?;
    let (settings, facts) = (
        own.path().join("fallow.json"),
        own.path().join("facts.json"),
    );
    let mut own_settings: Value = serde_json::from_str(&with_limits())
        .map_err(|error| CheckError(format!("the settings of Fallow: {error}")))?;
    let layers_setting = layers.setting();
    let has_layers = layers_setting.is_some();
    if let Some(setting) = layers_setting {
        own_settings["boundaries"] = setting;
    }
    let own_settings = own_settings.to_string();
    let mut starts = starts.clone();
    // Fallow names no such entry any more when its files are starts, so the first names stay.
    let mut unbuilt = Unbuilt::new();
    let done = loop {
        let read = self::settings(root, &own_settings, &sources, &starts)?;
        fs::write(&settings, read).map_err(io)?;
        let listed = output(list_files(fallow, root, &settings)).map_err(io)?;
        if !listed.status.success() {
            let said = serde_json::from_slice::<Value>(&listed.stdout).ok();
            let said = said
                .as_ref()
                .and_then(|said| said["message"].as_str())
                .unwrap_or_default();
            return Ok(Err(if has_layers {
                let said: Vec<&str> = said.lines().map(str::trim).collect();
                format!(
                    "Fallow cannot use the layers of the project, `boundaries` in .fallowrc.json: {}",
                    said.join(" ")
                )
            } else {
                NO_LIST.into()
            }));
        }
        let mut judge = command(fallow, root, &settings);
        judge
            .args(["--no-production", "--no-baseline", "--no-package-baselines"])
            .arg("--report-only")
            .args(["--format", "sarif", "--json-file"])
            .arg(&facts)
            // Without Git it cannot read the whole history for advice that is no finding, and that
            // takes most of its time.
            .env("PATH", own.path());
        let done = output(judge).map_err(io)?;
        let answers = Answers {
            listed: str::from_utf8(&listed.stdout).unwrap_or_default(),
            code: done.status.code(),
            findings: str::from_utf8(&done.stdout).unwrap_or_default(),
            facts: &fs::read_to_string(&facts).unwrap_or_default(),
        };
        let mut done = match judged(&answers, &sources, generated, Some(root)) {
            Ok(done) => done,
            Err(why) => return Ok(Err(why)),
        };
        unbuilt.append(&mut done.unbuilt);
        // What no start reaches in a package with an unbuilt entry can be the source of that entry.
        let unused = done.places.keys().filter(|place| place.2 == UNUSED_FILE);
        let unused = of_unbuilt(root, &sources, &unbuilt, unused.map(|place| &place.0));
        let more: Vec<String> = unused
            .into_iter()
            .map(|(file, _)| file.clone())
            .filter(|file| !starts.contains(file))
            .collect();
        if more.is_empty() {
            break done;
        }
        starts.extend(more);
    };
    let Judged {
        mut places,
        unread,
        listed,
        ..
    } = done;
    places.retain(|(file, _, rule), _| layers.is_asked(file, rule));
    let read = sources.union(&listed);
    let read: BTreeSet<&String> = read
        .filter(|file| !generated.contains(*file) && !root.join(file).is_symlink())
        .collect();
    drop_read_members(root, &read, &mut places)?;
    needed::drop_needed(root, &mut places);
    listed::drop_listed_by_deno(root, &mut places);
    places.extend(hiding(root, &read, &unread)?);
    Ok(Ok((places, unbuilt)))
}
