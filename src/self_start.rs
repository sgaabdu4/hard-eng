//! A backend function that writes to a source of its own events starts itself again with each write.

mod circle;
mod code;
mod events;
mod names;
mod reader;
mod web;

use crate::covered::walked;
use crate::git::{self, Change, Texts};
use crate::graph::folder_of;
use crate::own_rules::Fresh;
use crate::plain;
use crate::project;
use crate::rules;
use crate::verify;
use crate::work::{CheckError, has_modules_folder};
use circle::Part;
use events::{Ids, Parsed};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The key of `hard-eng.json` for what the settings and the code of a function do not tell.
const NAMED: &str = "functions";
const CONFIGS: [&str; 2] = ["appwrite.json", "appwrite.config.json"];
const SHOWN: usize = 10;

pub(crate) fn cut(all: &mut Vec<String>, about: &str) {
    let more = all.len().saturating_sub(SHOWN);
    if more > 0 {
        all.truncate(SHOWN);
        all.push(format!(
            "{more} more lines about {about}, listed in the evidence"
        ));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Rule {
    SelfStartingFunction,
    FunctionsInACircle,
    EventsNotNamed,
}

impl Rule {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Rule::SelfStartingFunction => "self-starting-function",
            Rule::FunctionsInACircle => "functions-in-a-circle",
            Rule::EventsNotNamed => "events-not-named",
        }
    }
}

struct Function {
    config: String,
    id: String,
    folder: String,
    events: Vec<String>,
    /// The tables that its hidden writes go to.
    writes: Vec<String>,
}

impl Function {
    /// The folder of the settings file, which stands for one project of the server. The project file says nothing about it.
    fn server(&self) -> Option<String> {
        let folder = self
            .config
            .rsplit_once('/')
            .map_or("", |(folder, _)| folder);
        (self.config != project::FILE).then(|| folder.to_owned())
    }
}

#[derive(Serialize)]
pub(crate) struct Found {
    pub(crate) file: String,
    pub(crate) line: u32,
    pub(crate) rule: Rule,
    function: String,
    method: String,
    /// The event that the write fires, and in a circle the function that it starts.
    event: String,
    #[serde(skip)]
    target: Option<Ids>,
}

#[derive(Default)]
pub(crate) struct Weighed {
    pub(crate) new: Vec<Found>,
    pub(crate) old: Vec<Found>,
    /// The file, the function and the method of a call that can be a write or not.
    unsure: BTreeSet<(String, String, String)>,
    /// The config, the function and the event.
    forms: BTreeSet<(String, String, String)>,
    /// The file and the reason.
    pub(crate) unread: BTreeSet<(String, String)>,
}

pub(crate) struct Before {
    root: PathBuf,
    base: String,
    configs: BTreeSet<String>,
    changed: BTreeMap<String, Option<String>>,
}

/// One state of the project: the text of a file and the files of a folder.
struct State<'a> {
    text: &'a dyn Fn(&str) -> Result<Option<String>, CheckError>,
    files: &'a dyn Fn(&str) -> Result<Vec<String>, CheckError>,
}

fn utf8(bytes: Option<Vec<u8>>) -> Option<String> {
    bytes.and_then(|bytes| String::from_utf8(bytes).ok())
}

fn is_config(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    CONFIGS.contains(&name)
}

fn is_below(folder: &str, path: &str) -> bool {
    folder.is_empty()
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Code that runs in the function: no test, no installed module.
fn is_code(folder: &str, path: &str) -> bool {
    if !is_below(folder, path) || code::language(path).is_none() || has_modules_folder(path) {
        return false;
    }
    let inner = path.strip_prefix(folder).unwrap_or(path);
    let inner = inner.trim_start_matches('/');
    rules::production(inner) && !verify::is_test_file(inner)
}

/// The functions that a settings file lists, also those with no events.
fn functions(config: &str, text: &str, unread: &mut BTreeSet<(String, String)>) -> Vec<Function> {
    let [name, folder] = if config == project::FILE {
        ["folder", "folder"]
    } else {
        ["$id", "path"]
    };
    let read = plain::object(text).unwrap_or_else(|why| {
        unread.insert((config.to_owned(), why));
        plain::Object::new()
    });
    let listed = read.get(NAMED).and_then(Value::as_array);
    if listed.is_none() && read.contains_key(NAMED) {
        let why = format!("`{NAMED}` is no list");
        unread.insert((config.to_owned(), why));
    }
    let mut all = Vec::new();
    for entry in listed.into_iter().flatten() {
        let id = entry[name].as_str().unwrap_or_default().to_owned();
        let events = match entry.get("events") {
            None => Some(Vec::new()),
            Some(listed) => Vec::<String>::deserialize(listed).ok(),
        };
        let Some(events) = events else {
            let why = format!("function `{id}` has events that are no list of texts");
            unread.insert((config.to_owned(), why));
            continue;
        };
        let writes = entry.get("writes").filter(|_| config == project::FILE);
        let writes = writes.and_then(|listed| Vec::deserialize(listed).ok());
        match entry[folder]
            .as_str()
            .and_then(|path| walked(folder_of(config), path))
        {
            Some(folder) => all.push(Function {
                config: config.to_owned(),
                id,
                folder,
                events,
                writes: writes.unwrap_or_default(),
            }),
            None if events.is_empty() => {}
            None => {
                let why = format!("function `{id}` has events and no folder in the project");
                unread.insert((config.to_owned(), why));
            }
        }
    }
    all
}

/// The functions with each one listed once. What the project file says goes to the function of the settings in that folder.
fn merged(listed: Vec<Function>) -> Vec<Function> {
    let (own, listed): (Vec<_>, Vec<_>) = listed
        .into_iter()
        .partition(|one| one.config == project::FILE);
    let add = |all: &mut Vec<String>, more: Vec<String>| {
        for one in more {
            if !all.contains(&one) {
                all.push(one);
            }
        }
    };
    let mut all: Vec<Function> = Vec::new();
    for one in listed {
        let known = all.iter_mut().find(|known| {
            known.id == one.id && known.folder == one.folder && known.server() == one.server()
        });
        match known {
            Some(known) => add(&mut known.events, one.events),
            None => all.push(one),
        }
    }
    for one in own {
        let mut has_events = false;
        for known in all.iter_mut().filter(|known| known.folder == one.folder) {
            add(&mut known.writes, one.writes.clone());
            has_events = true;
        }
        let first = all.iter_mut().find(|known| known.folder == one.folder);
        match first.filter(|_| has_events) {
            Some(known) => add(&mut known.events, one.events),
            None => all.push(one),
        }
    }
    all
}

/// The writes with the tables that the project names in place of those that the code hides.
fn told(writes: Vec<code::Write>, function: &Function) -> Vec<code::Write> {
    let places: Vec<_> = function
        .writes
        .iter()
        .filter_map(|name| events::place(name))
        .collect();
    let mut all = Vec::new();
    for write in writes {
        let is_hidden = write.ids.as_ref().is_none_or(|ids| {
            ids.split_last()
                .is_none_or(|(_, place)| place.contains(&None))
        });
        let fits = |ids: &Ids| {
            let shown = write.ids.iter().flatten();
            let mut pairs = shown.zip(ids);
            pairs.all(|(shown, named)| shown.is_none() || named.is_none() || shown == named)
        };
        let named = places
            .iter()
            .filter(|(kind, ids)| is_hidden && *kind == write.kind && fits(ids))
            .map(|(_, ids)| ids.clone())
            .collect::<BTreeSet<_>>();
        if named.is_empty() {
            all.push(write);
            continue;
        }
        let is_guess = write.is_guess || named.len() > 1;
        all.extend(named.into_iter().map(|ids| code::Write {
            is_guess,
            file: write.file.clone(),
            line: write.line,
            method: write.method.clone(),
            kind: write.kind,
            action: write.action,
            ids: Some(ids),
        }));
    }
    all
}

/// The events of a function that a write fires. Those of an unknown form are noted.
fn fired(function: &Function, weighed: &mut Weighed) -> Vec<(String, events::Event)> {
    let mut fired = Vec::new();
    for name in &function.events {
        match events::parse(name) {
            Parsed::Fired(event) => fired.push((name.clone(), event)),
            Parsed::ByNoWrite => {}
            Parsed::NotUnderstood => {
                let form = (function.config.clone(), function.id.clone(), name.clone());
                weighed.forms.insert(form);
            }
        }
    }
    fired
}

/// The writes in the folder of a function, and the files that the grammar did not read in full.
fn writes(folder: &str, state: &State<'_>) -> Result<(Vec<code::Write>, Vec<String>), CheckError> {
    let mut files = BTreeMap::new();
    for path in (state.files)(folder)? {
        if is_code(folder, &path)
            && let Some(text) = (state.text)(&path)?
            && !rules::is_generated(&path, &text)
        {
            files.insert(path, text);
        }
    }
    Ok(code::read(&files))
}

/// Adds what the events and the writes of one function say.
fn judge(part: &Part, weighed: &mut Weighed) {
    for write in &part.writes {
        let fit = |wanted| {
            part.events.iter().find(|(_, event)| {
                event.fit(write.kind, write.action, write.ids.as_ref()) == wanted
            })
        };
        let own = fit(events::Fit::Yes);
        if let Some((event, _)) = own.filter(|_| !write.is_guess) {
            let found = Found::of(write, Rule::SelfStartingFunction, part, event.clone());
            weighed.new.push(found);
        } else if own.or_else(|| fit(events::Fit::NotKnown)).is_some() {
            // It can be a call of another service or a method of the code itself, so it stops nothing.
            let call = (write.file.clone(), part.id.clone(), write.method.clone());
            weighed.unsure.insert(call);
        }
    }
}

impl Found {
    fn of(write: &code::Write, rule: Rule, part: &Part, event: String) -> Found {
        Found {
            file: write.file.clone(),
            line: write.line,
            rule,
            function: part.id.clone(),
            method: write.method.clone(),
            event,
            target: write.ids.clone().map(|mut ids| {
                ids.pop();
                ids
            }),
        }
    }

    fn note(&self) -> String {
        let Found {
            file,
            function,
            method,
            event,
            ..
        } = self;
        match self.rule {
            Rule::SelfStartingFunction => {
                format!(
                    "{file}: function `{function}` writes with `{method}` and runs on `{event}`"
                )
            }
            Rule::FunctionsInACircle => {
                format!("{file}: function `{function}` writes with `{method}` and starts {event}")
            }
            Rule::EventsNotNamed => format!(
                "{file}: the code reads the event that started it, and nothing in the project names the events of this function"
            ),
        }
    }
}

/// Whether the project file names events here or named them on the base.
fn names_events(text: Option<&str>) -> bool {
    text.is_some_and(|text| text.contains(&format!("\"{NAMED}\"")))
}

impl Before {
    /// Taken before the texts go to the rules.
    pub(crate) fn of(
        root: &Path,
        base: &str,
        changes: &[Change],
        texts: &BTreeMap<String, Texts>,
    ) -> Result<Before, CheckError> {
        let mut configs = BTreeSet::new();
        for change in changes {
            let path = change.path.as_str();
            if is_config(path) {
                configs.insert(path.to_owned());
            } else if code::language(path).is_some() && !has_modules_folder(path) {
                for folder in Path::new(path).ancestors().skip(1) {
                    let names = CONFIGS.iter().map(|name| folder.join(name));
                    let there = names
                        .filter_map(|it| it.to_str().map(str::to_owned))
                        .filter(|it| git::is_project_file(root, it));
                    configs.extend(there);
                }
            }
        }
        let head = utf8(git::read_project_file(root, project::FILE));
        let base_text = texts
            .get(project::FILE)
            .and_then(|both| both.before.as_deref());
        if names_events(head.as_deref()) || names_events(base_text) {
            configs.insert(project::FILE.to_owned());
            // What it says goes to the functions of the settings, wherever these stand.
            if changes.iter().any(|change| change.path == project::FILE) {
                let all = git::tree_files(root, "")?;
                configs.extend(all.into_iter().filter(|path| is_config(path)));
            }
        }
        let paths = changes.iter().map(|change| change.path.as_str());
        let changed = paths
            .filter(|path| {
                is_config(path) || *path == project::FILE || code::language(path).is_some()
            })
            .map(|path| {
                let text = texts.get(path).and_then(|both| both.before.clone());
                (path.to_owned(), text)
            })
            .collect();
        Ok(Before {
            root: root.to_path_buf(),
            base: base.to_owned(),
            configs,
            changed,
        })
    }

    fn head(&self, path: &str) -> Option<String> {
        utf8(git::read_project_file(&self.root, path))
    }

    fn read(&self, path: &str) -> Result<Option<String>, CheckError> {
        match self.changed.get(path) {
            None => Ok(self.head(path)),
            Some(Some(before)) => Ok(Some(before.clone())),
            Some(None) => Ok(utf8(git::file_at(&self.root, &self.base, path)?)),
        }
    }

    pub(crate) fn weigh(&self, fresh: &Fresh) -> Result<Weighed, CheckError> {
        let state = State {
            text: &|path| Ok(self.head(path)),
            files: &|folder| Ok(git::tree_files(&self.root, folder)?),
        };
        let now = self.state(&state)?;
        if now.new.is_empty() {
            return Ok(now);
        }
        let state = State {
            text: &|path| self.read(path),
            files: &|folder| {
                let under = if folder.is_empty() { "." } else { folder };
                Ok(git::files_at(&self.root, &self.base, under)?)
            },
        };
        let was = self.state(&state)?;
        self.compared(now, was, fresh)
    }

    fn is_touched(&self, function: &Function) -> bool {
        let is_changed = |config: &str| self.changed.contains_key(config);
        is_changed(&function.config)
            || is_changed(project::FILE) && self.configs.contains(project::FILE)
            || self
                .changed
                .keys()
                .any(|path| is_code(&function.folder, path))
    }

    fn state(&self, state: &State<'_>) -> Result<Weighed, CheckError> {
        let mut found = Weighed::default();
        let mut listed = Vec::new();
        for config in &self.configs {
            if let Some(text) = (state.text)(config)? {
                listed.extend(functions(config, &text, &mut found.unread));
            }
        }
        let listed = merged(listed);
        let mut parts = Vec::new();
        for function in &listed {
            let events = fired(function, &mut found);
            if !events.is_empty() {
                parts.push((function, events));
            }
        }
        if parts.iter().any(|(function, _)| self.is_touched(function)) {
            self.judge_writes(parts, state, &mut found)?;
        }
        found.new.extend(self.unnamed(state)?);
        Ok(found)
    }

    fn judge_writes(
        &self,
        listed: Vec<(&Function, Vec<(String, events::Event)>)>,
        state: &State<'_>,
        found: &mut Weighed,
    ) -> Result<(), CheckError> {
        let mut parts = Vec::new();
        for (function, events) in listed {
            let (writes, partial) = writes(&function.folder, state)?;
            let is_touched = self.is_touched(function);
            if is_touched {
                let why = "the grammar did not read all of it";
                let partial = partial.into_iter().map(|path| (path, why.to_owned()));
                found.unread.extend(partial);
            }
            let writes = told(writes, function);
            let part = Part {
                id: function.id.clone(),
                server: function.server(),
                folder: function.folder.clone(),
                events,
                writes,
            };
            if is_touched {
                judge(&part, found);
            }
            parts.push((part, is_touched));
        }
        let (parts, touched): (Vec<Part>, Vec<bool>) = parts.into_iter().unzip();
        for (at, _) in touched
            .iter()
            .enumerate()
            .filter(|(_, is_touched)| **is_touched)
        {
            let Some(part) = parts.get(at) else { continue };
            let sure = circle::find(&parts, at, false);
            for (write, ..) in circle::find(&parts, at, true) {
                if !sure.iter().any(|(one, ..)| std::ptr::eq(*one, write)) {
                    let call = (write.file.clone(), part.id.clone(), write.method.clone());
                    found.unsure.insert(call);
                }
            }
            for (write, next, event) in sure {
                let event = format!("function `{next}` by `{event}`, which leads back to it");
                found
                    .new
                    .push(Found::of(write, Rule::FunctionsInACircle, part, event));
            }
        }
        Ok(())
    }

    /// The readers of an event in the changed files, and in all files when a settings file changed.
    fn unnamed(&self, state: &State<'_>) -> Result<Vec<Found>, CheckError> {
        let is_settings = |path: &String| is_config(path) || self.configs.contains(path);
        let all = if self.changed.keys().any(is_settings) {
            (state.files)("")?
        } else {
            self.changed.keys().cloned().collect()
        };
        let functions = || {
            let mut listed = Vec::new();
            let configs = (state.files)("")?
                .into_iter()
                .filter(|path| is_config(path) || path == project::FILE);
            for config in configs {
                if let Some(text) = (state.text)(&config)? {
                    listed.extend(functions(&config, &text, &mut BTreeSet::new()));
                }
            }
            Ok(listed)
        };
        reader::find(all.iter().map(String::as_str), state, functions)
    }

    /// Whether the code went from one file to the other, and is not that of a new function. The third: both have one function.
    fn is_moved(&self, (old, one, is_known): &(String, String, bool)) -> Result<bool, CheckError> {
        if self.root.join(old).exists() {
            return Ok(false);
        }
        if *is_known {
            return Ok(true);
        }
        let before = self.read(old)?.unwrap_or_default();
        let after = self.head(one).unwrap_or_default();
        let known: BTreeSet<&str> = before.lines().map(str::trim).collect();
        let lines = after.lines().map(str::trim).filter(|line| line.len() > 3);
        let (same, other): (Vec<&str>, Vec<&str>) = lines.partition(|line| known.contains(line));
        Ok(same.len() > other.len())
    }

    fn compared(
        &self,
        mut now: Weighed,
        mut was: Weighed,
        fresh: &Fresh,
    ) -> Result<Weighed, CheckError> {
        let mut moved: BTreeMap<(String, String, bool), bool> = BTreeMap::new();
        for one in std::mem::take(&mut now.new) {
            // A file that moved keeps its old places, and all of its lines count as added.
            let mut found = None;
            for (at, old) in was.new.iter().enumerate() {
                let is_same =
                    (one.rule, &one.method, &one.target) == (old.rule, &old.method, &old.target);
                let is_old = if one.file == old.file {
                    is_same && !fresh.has(&one.file, one.line)
                } else {
                    let is_known = !one.function.is_empty() && one.function == old.function;
                    let pair = (old.file.clone(), one.file.clone(), is_known);
                    is_same
                        && match moved.get(&pair) {
                            Some(known) => *known,
                            None => {
                                let is_moved = self.is_moved(&pair)?;
                                moved.insert(pair, is_moved);
                                is_moved
                            }
                        }
                };
                if is_old {
                    found = Some(at);
                    break;
                }
            }
            match found {
                Some(at) => {
                    was.new.swap_remove(at);
                    now.old.push(one);
                }
                None => now.new.push(one),
            }
        }
        Ok(now)
    }
}

impl Weighed {
    pub(crate) fn notes(&self) -> Vec<String> {
        let refused = self.new.iter().map(Found::note);
        // Such a function can start itself thousands of times, so a count alone says too little.
        let is_loop = |one: &&Found| {
            matches!(
                one.rule,
                Rule::SelfStartingFunction | Rule::FunctionsInACircle
            )
        };
        let old = self.old.iter().filter(is_loop).map(|one| {
            format!(
                "{}, so each write starts it again. It does not stop this change",
                one.note()
            )
        });
        let unsure = self.unsure.iter().map(|(file, function, method)| {
            format!(
                "{file}: not judged whether function `{function}` starts itself with `{method}`, because neither the code nor `functions` of {} shows the one table that it writes",
                project::FILE
            )
        });
        let forms = self.forms.iter().map(|(config, function, event)| {
            format!(
                "{config}: function `{function}` has the event `{event}`, and its form is not understood"
            )
        });
        let unread = self
            .unread
            .iter()
            .map(|(path, why)| format!("{path}: not judged for self-starting functions, {why}"));
        let mut all: Vec<String> = refused
            .chain(old)
            .chain(unsure)
            .chain(forms)
            .chain(unread)
            .collect();
        cut(&mut all, "self-starting functions");
        all
    }

    pub(crate) fn body(&self) -> Value {
        json!({
            "refused": self.new,
            "old": self.old,
            "unsure": self.unsure,
            "events_not_understood": self.forms,
            "unread": self.unread,
        })
    }
}
