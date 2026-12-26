//! A backend function that writes to a source of its own events starts itself again with each write.

mod code;
mod events;

use crate::git::{self, Change, Texts};
use crate::own_rules::Fresh;
use crate::plain;
use crate::rules;
use crate::verify;
use crate::work::{CheckError, has_modules_folder};
use events::{Ids, Parsed};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) const RULE: &str = "self-starting-function";
const CONFIGS: [&str; 2] = ["appwrite.json", "appwrite.config.json"];
const SHOWN: usize = 10;

struct Function {
    config: String,
    id: String,
    folder: String,
    events: Vec<String>,
}

#[derive(Serialize)]
pub(crate) struct Found {
    pub(crate) file: String,
    pub(crate) line: u32,
    function: String,
    method: String,
    event: String,
    #[serde(skip)]
    target: Option<Ids>,
}

#[derive(Default)]
pub(crate) struct Weighed {
    pub(crate) new: Vec<Found>,
    pub(crate) old: Vec<Found>,
    /// The file and the function.
    unknown: Vec<(String, String)>,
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

fn joined(config: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = config.split('/').collect();
    parts.pop();
    for part in path.split('/') {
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

/// The functions that have events.
fn functions(config: &str, text: &str, unread: &mut BTreeSet<(String, String)>) -> Vec<Function> {
    let read = plain::object(text).unwrap_or_else(|why| {
        unread.insert((config.to_owned(), why));
        plain::Object::new()
    });
    let listed = read.get("functions").and_then(Value::as_array);
    if listed.is_none() && read.contains_key("functions") {
        let why = "`functions` is no list";
        unread.insert((config.to_owned(), why.to_owned()));
    }
    let mut all = Vec::new();
    for entry in listed.into_iter().flatten() {
        let id = entry["$id"].as_str().unwrap_or_default().to_owned();
        let events = match entry.get("events") {
            None => Some(Vec::new()),
            Some(listed) => Vec::<String>::deserialize(listed).ok(),
        };
        let Some(events) = events else {
            let why = format!("function `{id}` has events that are no list of texts");
            unread.insert((config.to_owned(), why));
            continue;
        };
        if events.is_empty() {
            continue;
        }
        match entry["path"].as_str().and_then(|path| joined(config, path)) {
            Some(folder) => all.push(Function {
                config: config.to_owned(),
                id,
                folder,
                events,
            }),
            None => {
                let why = format!("function `{id}` has events and no folder in the project");
                unread.insert((config.to_owned(), why));
            }
        }
    }
    all
}

/// Adds what the events and the code of one function say.
fn judge(function: &Function, state: &State<'_>, weighed: &mut Weighed) -> Result<(), CheckError> {
    let mut fired = Vec::new();
    for name in &function.events {
        match events::parse(name) {
            Parsed::Fired(event) => fired.push((name, event)),
            Parsed::ByNoWrite => {}
            Parsed::NotUnderstood => {
                let form = (function.config.clone(), function.id.clone(), name.clone());
                weighed.forms.insert(form);
            }
        }
    }
    if fired.is_empty() {
        return Ok(());
    }
    let mut files = BTreeMap::new();
    for path in (state.files)(&function.folder)? {
        if is_code(&function.folder, &path)
            && let Some(text) = (state.text)(&path)?
            && !rules::is_generated(&path, &text)
        {
            files.insert(path, text);
        }
    }
    let (writes, partial) = code::read(&files);
    let why = "the grammar did not read all of it";
    let partial = partial.into_iter().map(|path| (path, why.to_owned()));
    weighed.unread.extend(partial);
    let mut unknown = None;
    for write in writes {
        let mut is_unknown = false;
        let loops = fired.iter().find(|(_, event)| {
            let fit = event.fit(write.kind, write.action, write.ids.as_ref());
            is_unknown |= fit == events::Fit::NotKnown;
            fit == events::Fit::Yes
        });
        match loops {
            Some((event, _)) => weighed.new.push(Found {
                file: write.file,
                line: write.line,
                function: function.id.clone(),
                method: write.method,
                event: (*event).clone(),
                target: write.ids.map(|mut ids| {
                    ids.pop();
                    ids
                }),
            }),
            None if is_unknown => {
                unknown.get_or_insert(write.file);
            }
            None => {}
        }
    }
    let unknown = unknown.map(|file| (file, function.id.clone()));
    weighed.unknown.extend(unknown);
    Ok(())
}

impl Before {
    /// Taken before the texts go to the rules.
    pub(crate) fn of(
        root: &Path,
        base: &str,
        changes: &[Change],
        texts: &BTreeMap<String, Texts>,
    ) -> Before {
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
        let paths = changes.iter().map(|change| change.path.as_str());
        let changed = paths
            .filter(|_| !configs.is_empty())
            .filter(|path| is_config(path) || code::language(path).is_some())
            .map(|path| {
                let text = texts.get(path).and_then(|both| both.before.clone());
                (path.to_owned(), text)
            })
            .collect();
        Before {
            root: root.to_path_buf(),
            base: base.to_owned(),
            configs,
            changed,
        }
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
        let mut now = Weighed::default();
        let mut judged = BTreeSet::new();
        for config in &self.configs {
            let Some(text) = self.head(config) else {
                continue;
            };
            let state = State {
                text: &|path| Ok(self.head(path)),
                files: &|folder| Ok(git::tree_files(&self.root, folder)?),
            };
            for function in functions(config, &text, &mut now.unread) {
                let is_touched = self.changed.contains_key(config)
                    || self
                        .changed
                        .keys()
                        .any(|path| is_code(&function.folder, path));
                if is_touched {
                    judge(&function, &state, &mut now)?;
                    judged.insert(function.id);
                }
            }
        }
        if now.new.is_empty() && now.unknown.is_empty() {
            return Ok(now);
        }
        let was = self.before(&judged)?;
        Ok(self.compared(now, was, fresh))
    }

    fn before(&self, judged: &BTreeSet<String>) -> Result<Weighed, CheckError> {
        let state = State {
            text: &|path| self.read(path),
            files: &|folder| {
                let under = if folder.is_empty() { "." } else { folder };
                Ok(git::files_at(&self.root, &self.base, under)?)
            },
        };
        let mut was = Weighed::default();
        for config in &self.configs {
            let Some(text) = self.read(config)? else {
                continue;
            };
            for function in functions(config, &text, &mut was.unread) {
                if judged.contains(&function.id) {
                    judge(&function, &state, &mut was)?;
                }
            }
        }
        Ok(was)
    }

    fn compared(&self, mut now: Weighed, mut was: Weighed, fresh: &Fresh) -> Weighed {
        for one in std::mem::take(&mut now.new) {
            // A file that moved keeps its old places, and all of its lines count as added.
            let old = was.new.iter().position(|old| {
                (&one.function, &one.method, &one.target)
                    == (&old.function, &old.method, &old.target)
                    && if one.file == old.file {
                        !fresh.has(&one.file, one.line)
                    } else {
                        !self.root.join(&old.file).exists()
                    }
            });
            match old {
                Some(at) => {
                    was.new.swap_remove(at);
                    now.old.push(one);
                }
                None => now.new.push(one),
            }
        }
        now.unknown
            .retain(|(_, function)| !was.unknown.iter().any(|(_, old)| old == function));
        now
    }
}

impl Weighed {
    pub(crate) fn notes(&self) -> Vec<String> {
        let told = |one: &Found| {
            format!(
                "{}: function `{}` writes with `{}` and runs on `{}`",
                one.file, one.function, one.method, one.event
            )
        };
        let refused = self.new.iter().map(told);
        // Such a function can start itself thousands of times, so a count alone says too little.
        let old = self.old.iter().map(|one| {
            format!(
                "{}, so each write starts it again. It does not stop this change",
                told(one)
            )
        });
        let unknown = self.unknown.iter().map(|(file, function)| {
            format!(
                "{file}: not known if function `{function}` writes to the source of its own event"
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
            .chain(unknown)
            .chain(forms)
            .chain(unread)
            .collect();
        let more = all.len().saturating_sub(SHOWN);
        if more > 0 {
            all.drain(SHOWN..);
            all.push(format!(
                "{more} more lines about self-starting functions, listed in the evidence"
            ));
        }
        all
    }

    pub(crate) fn body(&self) -> Value {
        json!({
            "refused": self.new,
            "old": self.old,
            "not_known": self.unknown,
            "events_not_understood": self.forms,
            "unread": self.unread,
        })
    }
}
