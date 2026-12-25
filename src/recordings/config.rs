//! A Playwright settings file: the trace of a failed test, and the folders that a run writes.

use super::Project;
use super::module;
use super::value::{Js, Map};

const KEPT: [&str; 4] = [
    "on",
    "retain-on-failure",
    "retain-on-first-failure",
    "retain-on-failure-and-retries",
];
const RETRY: [&str; 3] = ["on-first-retry", "on-all-retries", "retry-with-trace"];
const FIX: &str = "Set use.trace: 'retain-on-failure'";

pub(super) fn is_settings(name: &str) -> bool {
    name.strip_prefix("playwright.config.")
        .is_some_and(|end| matches!(end, "ts" | "js" | "mts" | "cts" | "mjs" | "cjs"))
}

/// A folder of a setting, relative to the folder of the settings file.
pub(super) enum Folder {
    Default,
    Named(String),
    Computed,
}

#[derive(Default)]
pub(super) struct Read {
    pub(super) problems: Vec<(u32, String)>,
    pub(super) notes: Vec<String>,
    pub(super) outputs: Vec<Folder>,
    /// The reports with the traces that each branch of the settings writes.
    pub(super) reports: Vec<Report>,
}

/// An HTML report or a blob report. Each holds the traces of a failed test.
pub(super) struct Report {
    /// The folder of the report, or its file when `trace` is empty.
    pub(super) place: Folder,
    pub(super) default: &'static str,
    /// A file below the folder that holds traces.
    pub(super) trace: &'static str,
}

pub(super) fn read(project: &Project<'_>, path: &str) -> Option<Read> {
    let module = module::open(project, path, 0)?;
    let mut read = Read::default();
    if module.has_error() {
        read.notes.push(format!(
            "{path} has a syntax error, so its trace setting is not judged"
        ));
        return Some(read);
    }
    let settings = match module.exported("default") {
        Some(Js::Map(map)) => map,
        Some(Js::Unread(text)) => Map {
            unread: vec![text],
            ..Map::default()
        },
        _ => Map {
            unread: vec!["the exported settings".to_owned()],
            ..Map::default()
        },
    };
    trace_problems(path, &settings, &mut read);
    read.outputs = outputs(&settings);
    read.reports = reporter(path, &settings, &mut read.notes);
    Some(read)
}

/// The map under a key, and why parts of it are not known.
fn sub<'a>(map: &'a Map, key: &str, unread: &mut Vec<String>) -> Option<&'a Map> {
    match map.get(key) {
        Some(Js::Map(found)) => {
            unread.extend(found.unread.iter().cloned());
            Some(found)
        }
        Some(Js::Unread(text) | Js::Fallback(_, text)) => {
            unread.push(text.clone());
            None
        }
        Some(Js::Either(..)) => {
            unread.push(format!("{key} with a condition"));
            None
        }
        _ => None,
    }
}

enum Trace {
    Kept,
    /// Only a retry is recorded.
    Retry(String),
    Lost(String),
    Unread(String),
}

fn trace_of(value: &Js) -> Trace {
    match value {
        Js::Text(word) if KEPT.contains(&word.as_str()) => Trace::Kept,
        Js::Text(word) if RETRY.contains(&word.as_str()) => Trace::Retry(word.clone()),
        Js::Text(word) => Trace::Lost(format!("use.trace is '{word}'")),
        Js::Map(map) => match map.get("mode") {
            Some(mode) => trace_of(mode),
            None => match map.unread.first() {
                Some(text) => Trace::Unread(text.clone()),
                None => Trace::Lost("use.trace names no mode".into()),
            },
        },
        Js::Either(one, two) => match (trace_of(one), trace_of(two)) {
            (Trace::Kept, Trace::Kept) => Trace::Kept,
            (Trace::Kept | Trace::Retry(_), Trace::Retry(word))
            | (Trace::Retry(word), Trace::Kept) => Trace::Retry(word),
            (Trace::Unread(text), _) | (_, Trace::Unread(text)) => Trace::Unread(text),
            (Trace::Lost(why), _) | (_, Trace::Lost(why)) => Trace::Lost(why),
        },
        Js::Fallback(behind, text) => match trace_of(behind) {
            kept @ (Trace::Kept | Trace::Retry(_)) => kept,
            _ => Trace::Unread(text.clone()),
        },
        Js::Unread(text) => Trace::Unread(text.clone()),
        _ => Trace::Lost("use.trace is off".into()),
    }
}

/// Whether a failed test runs again. `None` when the text does not say.
fn retries(value: Option<&Js>) -> Option<bool> {
    match value {
        None | Some(Js::Empty) => Some(false),
        Some(Js::Number(count)) => Some(*count > 0.0),
        Some(Js::Either(one, two)) => {
            let one = retries(Some(one))?;
            (retries(Some(two))? == one).then_some(one)
        }
        Some(Js::Fallback(behind, _)) => retries(Some(behind)).filter(|yes| *yes),
        Some(Js::List(items)) => {
            let counted = items.iter().any(|item| match &item.value {
                Js::Map(one) => retries(one.get("count")) == Some(true),
                _ => false,
            });
            counted.then_some(true)
        }
        Some(_) => None,
    }
}

/// One place where Playwright takes a trace setting: the top, or one project.
struct Place<'a> {
    name: String,
    trace: Option<&'a Js>,
    line: u32,
    retries: Option<bool>,
    unread: Vec<String>,
}

fn places(settings: &Map) -> Vec<Place<'_>> {
    let mut unread = settings.unread.clone();
    let top = sub(settings, "use", &mut unread);
    let trace = top.and_then(|map| map.get("trace"));
    let line = top
        .and_then(|map| map.line("trace"))
        .or_else(|| settings.line("use"))
        .or_else(|| {
            settings
                .fields
                .values()
                .map(|field| field.line)
                .find(|at| *at > 0)
        })
        .unwrap_or(1);
    let top_retries = retries(settings.get("retries"));
    let here = |unread| Place {
        name: String::new(),
        trace,
        line,
        retries: top_retries,
        unread,
    };
    let items = match settings.get("projects") {
        Some(Js::List(items)) => items.as_slice(),
        _ => return vec![here(unread)],
    };
    let mut found = Vec::new();
    let mut all_known = !items.is_empty();
    for item in items {
        let Js::Map(project) = &item.value else {
            all_known = false;
            continue;
        };
        let mut own = unread.clone();
        own.extend(project.unread.iter().cloned());
        let used = sub(project, "use", &mut own);
        let own_trace = used.and_then(|map| map.get("trace"));
        let own_retries = project.get("retries").map(|value| retries(Some(value)));
        let name = match project.get("name") {
            Some(Js::Text(name)) => format!("project {name}: "),
            _ => "one project: ".to_owned(),
        };
        let own_line = used
            .and_then(|map| map.line("trace"))
            .or_else(|| project.line("retries"));
        let is_own = own_trace.is_some() || own_retries.is_some();
        found.push(Place {
            name: if is_own { name } else { String::new() },
            trace: own_trace.or(trace),
            line: own_line.unwrap_or(line),
            retries: own_retries.unwrap_or(top_retries),
            unread: own,
        });
    }
    if !all_known {
        found.push(here(unread));
    }
    found
}

fn trace_problems(path: &str, settings: &Map, read: &mut Read) {
    for place in places(settings) {
        let why = match place.trace.map(trace_of) {
            Some(Trace::Kept) => continue,
            Some(Trace::Retry(word)) => match place.retries {
                Some(true) => continue,
                Some(false) => format!(
                    "'{word}' records only a retry, and retries is 0. {FIX} or retries above 0"
                ),
                None => {
                    read.notes.push(format!(
                        "{path} sets retries with a value that cannot be read, so '{word}' is not judged"
                    ));
                    continue;
                }
            },
            Some(Trace::Lost(why)) => format!("{why}, so a failed test leaves no trace. {FIX}"),
            Some(Trace::Unread(text)) => unreadable(&text),
            None => match place.unread.first() {
                Some(text) => unreadable(text),
                None => format!("use.trace is not set, so a failed test leaves no trace. {FIX}"),
            },
        };
        let problem = (place.line, format!("{}{why}", place.name));
        if !read.problems.iter().any(|(at, _)| *at == problem.0) {
            read.problems.push(problem);
        }
    }
}

fn unreadable(text: &str) -> String {
    format!("cannot read `{text}` and nothing else shows a trace. {FIX} as plain text")
}

fn folder(value: &Js) -> Folder {
    match value {
        Js::Text(path) => Folder::Named(path.clone()),
        Js::Empty => Folder::Default,
        _ => Folder::Computed,
    }
}

fn outputs(settings: &Map) -> Vec<Folder> {
    let top = settings.get("outputDir").map_or(Folder::Default, folder);
    let projects = match settings.get("projects") {
        Some(Js::List(items)) => items.as_slice(),
        _ => &[],
    };
    let own = projects.iter().filter_map(|item| match &item.value {
        Js::Map(project) => project.get("outputDir").map(folder),
        _ => None,
    });
    let mut found: Vec<Folder> = own.collect();
    if found.is_empty() || found.len() < projects.len() {
        found.insert(0, top);
    }
    found
}

/// The report that a reporter of this name writes with its options.
pub(super) fn report_of(name: &str, options: Option<&Js>) -> Option<Report> {
    let given = |key: &str| match options {
        Some(Js::Map(map)) => map.get(key).map(folder),
        _ => None,
    };
    let report = |place: Option<Folder>, default, trace| Report {
        place: place.unwrap_or(Folder::Default),
        default,
        trace,
    };
    match name {
        "html" => Some(report(
            given("outputFolder"),
            "playwright-report",
            "data/4f1c9a.zip",
        )),
        "blob" => Some(match given("outputFile") {
            Some(file) => report(Some(file), "blob-report", ""),
            None => report(given("outputDir"), "blob-report", "report.zip"),
        }),
        _ => None,
    }
}

fn reports_of(value: &Js, unread: &mut Vec<String>) -> Vec<Report> {
    match value {
        Js::Text(name) => report_of(name, None).into_iter().collect(),
        Js::List(items) => {
            let mut found = Vec::new();
            for item in items {
                match &item.value {
                    Js::List(pair) => {
                        let options = pair.get(1).map(|field| &field.value);
                        if let Some(Js::Text(name)) = pair.first().map(|field| &field.value) {
                            found.extend(report_of(name, options));
                        }
                    }
                    other => found.extend(reports_of(other, unread)),
                }
            }
            found
        }
        Js::Either(one, two) => {
            let (mut one, two) = (reports_of(one, unread), reports_of(two, unread));
            if one.is_empty() || two.is_empty() {
                return Vec::new();
            }
            one.extend(two);
            one
        }
        Js::Fallback(_, text) | Js::Unread(text) => {
            unread.push(text.clone());
            Vec::new()
        }
        _ => Vec::new(),
    }
}

fn reporter(path: &str, settings: &Map, notes: &mut Vec<String>) -> Vec<Report> {
    let mut unread = Vec::new();
    let Some(value) = settings.get("reporter") else {
        return Vec::new();
    };
    let found = reports_of(value, &mut unread);
    if let Some(text) = unread.first() {
        notes.push(format!(
            "{path} has a reporter that cannot be read (`{text}`), so its report folder is not judged"
        ));
    }
    found
}
