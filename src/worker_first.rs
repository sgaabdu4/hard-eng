//! The settings of a Cloudflare Worker that send each request for a plain file through its code.

use crate::environments;
use crate::git::{self, Change};
use crate::work::CheckError;
use jsonc_parser::ast;
use jsonc_parser::common::Ranged;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use toml::de::{DeTable, DeValue};

const FILES: [&str; 3] = ["wrangler.json", "wrangler.jsonc", "wrangler.toml"];
pub(crate) const RULE: &str = "worker-runs-first";
pub(crate) const BROKEN: &str = "not judged, Worker settings that do not parse";
const CATCH_ALL: [&str; 4] = ["/*", "/**", "*", "**"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Always,
    EveryPath,
    NotUnderstood,
    NotDirect,
    Site,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Found {
    pub(crate) file: String,
    pub(crate) line: u32,
    worker: String,
    env: String,
    kind: Kind,
}

impl Found {
    fn why(&self) -> String {
        let place = if self.env.is_empty() {
            String::new()
        } else {
            format!("env.{}.", self.env)
        };
        match self.kind {
            Kind::Always => format!("`{place}assets.run_worker_first` is true"),
            Kind::EveryPath => format!(
                "`{place}assets.run_worker_first` sends every path to the Worker and leaves none out"
            ),
            Kind::NotUnderstood => format!(
                "`{place}assets.run_worker_first` is neither true, false nor a list of paths, so this check does not understand it"
            ),
            Kind::NotDirect => format!("`{place}assets.experimental_serve_directly` is false"),
            Kind::Site => format!("`{place}site.bucket` lets the Worker serve every file"),
        }
    }
}

#[derive(Default)]
pub(crate) struct Weighed {
    pub(crate) new: Vec<Found>,
    pub(crate) old: usize,
    pub(crate) broken: Vec<String>,
}

impl Weighed {
    pub(crate) fn notes(&self) -> Vec<String> {
        let line = |found: &Found| format!("{}: {}", found.file, found.why());
        self.new.iter().map(line).collect()
    }
}

fn is_settings(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    FILES.contains(&name) && !environments::is_apart(path)
}

#[derive(Default)]
struct Read {
    found: Vec<Found>,
    envs: BTreeMap<String, BTreeSet<String>>,
}

/// What the Worker settings of the change send through code that those of the base did not.
pub(crate) fn weigh(
    root: &Path,
    base: &str,
    changes: &[Change],
    base_files: &[String],
) -> Result<Weighed, CheckError> {
    let changed: Vec<&str> = changes
        .iter()
        .filter(|change| !change.deleted && is_settings(&change.path))
        .map(|change| change.path.as_str())
        .collect();
    if changed.is_empty() {
        return Ok(Weighed::default());
    }
    let mut weighed = Weighed::default();
    let mut now = Read::default();
    for path in changed {
        let text =
            git::read_project_file(root, path).and_then(|bytes| String::from_utf8(bytes).ok());
        if !text.is_some_and(|text| judged(path, &text, &mut now)) {
            weighed.broken.push(path.to_owned());
        }
    }
    let mut before = Read::default();
    for path in base_files.iter().filter(|path| is_settings(path)) {
        let text = git::file_at(root, base, path)?.and_then(|bytes| String::from_utf8(bytes).ok());
        if let Some(text) = text {
            judged(path, &text, &mut before);
        }
    }
    let is_old = |found: &Found| {
        let had = before.envs.get(&found.worker);
        let is_renamed = had.is_none_or(|envs| !envs.contains(&found.env));
        before.found.iter().any(|one| {
            let is_same_place = (&one.file, &one.env) == (&found.file, &found.env);
            one.kind == found.kind
                && (is_same_place
                    || one.worker == found.worker && (one.env == found.env || is_renamed))
        })
    };
    for found in now.found {
        if is_old(&found) {
            weighed.old += 1;
        } else {
            weighed.new.push(found);
        }
    }
    Ok(weighed)
}

enum Value {
    Flag(bool),
    Text(String),
    List(Vec<Value>),
    Table(Vec<(String, u32, Value)>),
    Other,
}

impl Value {
    fn get(&self, key: &str) -> Option<(u32, &Value)> {
        let Value::Table(fields) = self else {
            return None;
        };
        let mut all = fields.iter();
        all.find(|(name, ..)| name == key)
            .map(|(_, line, value)| (*line, value))
    }
}

/// `false`: the file does not parse.
fn judged(path: &str, text: &str, read: &mut Read) -> bool {
    let top = if path.ends_with(".toml") {
        of_toml(text)
    } else {
        of_json(text)
    };
    let Some(top) = top else {
        return false;
    };
    let worker = match top.get("name") {
        Some((_, Value::Text(name))) => name.clone(),
        _ => path.to_owned(),
    };
    let mut places = vec![(String::new(), &top)];
    if let Some((_, Value::Table(envs))) = top.get("env") {
        places.extend(envs.iter().map(|(env, _, table)| (env.clone(), table)));
    }
    let envs = read.envs.entry(worker.clone()).or_default();
    envs.extend(places.iter().map(|(env, _)| env.clone()));
    for (env, table) in places {
        for (line, kind) in kinds(table) {
            read.found.push(Found {
                file: path.to_owned(),
                line,
                worker: worker.clone(),
                env: env.clone(),
                kind,
            });
        }
    }
    true
}

fn kinds(table: &Value) -> Vec<(u32, Kind)> {
    let mut kinds = Vec::new();
    if let Some((_, assets @ Value::Table(_))) = table.get("assets") {
        match assets.get("run_worker_first") {
            Some((line, Value::Flag(true))) => kinds.push((line, Kind::Always)),
            Some((_, Value::Flag(false))) | None => {}
            Some((line, Value::List(paths))) => {
                let words: Option<Vec<&str>> = paths
                    .iter()
                    .map(|path| match path {
                        Value::Text(word) => Some(word.as_str()),
                        _ => None,
                    })
                    .collect();
                match words {
                    None => kinds.push((line, Kind::NotUnderstood)),
                    Some(words)
                        if words.iter().any(|word| CATCH_ALL.contains(word))
                            && !words.iter().any(|word| word.starts_with('!')) =>
                    {
                        kinds.push((line, Kind::EveryPath));
                    }
                    Some(_) => {}
                }
            }
            Some((line, _)) => kinds.push((line, Kind::NotUnderstood)),
        }
        if let Some((line, Value::Flag(false))) = assets.get("experimental_serve_directly") {
            kinds.push((line, Kind::NotDirect));
        }
    }
    if let Some((_, site)) = table.get("site")
        && let Some((line, _)) = site.get("bucket")
    {
        kinds.push((line, Kind::Site));
    }
    kinds
}

fn line_at(text: &str, at: usize) -> u32 {
    let before = text.get(..at).unwrap_or_default();
    u32::try_from(before.matches('\n').count() + 1).unwrap_or(u32::MAX)
}

fn of_toml(text: &str) -> Option<Value> {
    let table = DeTable::parse(text).ok()?;
    Some(toml_table(text, table.get_ref()))
}

fn toml_table(text: &str, table: &DeTable<'_>) -> Value {
    let fields = table.iter().map(|(key, value)| {
        let line = line_at(text, key.span().start);
        (
            key.get_ref().to_string(),
            line,
            toml_value(text, value.get_ref()),
        )
    });
    Value::Table(fields.collect())
}

fn toml_value(text: &str, value: &DeValue<'_>) -> Value {
    match value {
        DeValue::Boolean(flag) => Value::Flag(*flag),
        DeValue::String(word) => Value::Text(word.to_string()),
        DeValue::Array(items) => {
            let items = items.iter().map(|item| toml_value(text, item.get_ref()));
            Value::List(items.collect())
        }
        DeValue::Table(table) => toml_table(text, table),
        _ => Value::Other,
    }
}

fn of_json(text: &str) -> Option<Value> {
    let parsed = jsonc_parser::parse_to_ast(text, &Default::default(), &Default::default()).ok()?;
    match parsed.value? {
        top @ ast::Value::Object(_) => Some(json_value(text, &top)),
        _ => None,
    }
}

fn json_value(text: &str, value: &ast::Value<'_>) -> Value {
    match value {
        ast::Value::BooleanLit(flag) => Value::Flag(flag.value),
        ast::Value::StringLit(word) => Value::Text(word.value.to_string()),
        ast::Value::Array(items) => {
            let items = items.elements.iter().map(|item| json_value(text, item));
            Value::List(items.collect())
        }
        ast::Value::Object(object) => {
            let fields = object.properties.iter().map(|item| {
                let line = line_at(text, item.range().start);
                (
                    item.name.as_str().to_owned(),
                    line,
                    json_value(text, &item.value),
                )
            });
            Value::Table(fields.collect())
        }
        _ => Value::Other,
    }
}
