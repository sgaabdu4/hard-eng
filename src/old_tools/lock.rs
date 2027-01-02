//! The package files and the lock of Bun without the packages of a tool, as text: each line that stays is the
//! same byte for byte.

use crate::graph::{self, DEPENDENCY_SECTIONS};
use crate::plain::{self, Object};
use crate::version_only::bun_lock::{self, path_of};
use jsonc_parser::cst::{CstInputValue, CstObject, CstRootNode};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) const NAME: &str = "bun.lock";

/// The tables of a package file that name a package with a choice about it.
pub(super) const CHOICES: [&str; 3] = ["overrides", "resolutions", "patchedDependencies"];
const TRUSTED: &str = "trustedDependencies";

/// The package of a key such as `a@1.2.3` of a table of choices.
pub(super) fn package_of(key: &str) -> &str {
    let at = key.char_indices().skip(1).find(|(_, sign)| *sign == '@');
    at.and_then(|(at, _)| key.get(..at)).unwrap_or(key)
}

fn parsed(text: &str) -> Result<(&str, CstRootNode, CstObject), String> {
    let (mark, text) = match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    };
    let root = CstRootNode::parse(text, &Default::default()).map_err(|error| error.to_string())?;
    let object = root.object_value().ok_or("it holds no object")?;
    Ok((mark, root, object))
}

/// Takes the entries with these names out of a table, and the table with its last entry.
fn cut(object: &CstObject, table: &str, is_gone: impl Fn(&str) -> bool) {
    let Some(held) = object.get(table) else {
        return;
    };
    let Some(entries) = held.object_value() else {
        return;
    };
    let mut is_cut = false;
    for entry in entries.properties() {
        let name = entry.name().and_then(|name| name.decoded_value().ok());
        if name.is_some_and(|name| is_gone(&name)) {
            entry.remove();
            is_cut = true;
        }
    }
    if is_cut && entries.properties().is_empty() {
        held.remove();
    }
}

/// An empty list of trusted packages stays: without one Bun trusts its own list.
fn cut_trusted(object: &CstObject, packages: &BTreeSet<String>) {
    let Some(held) = object.get(TRUSTED) else {
        return;
    };
    let Some(list) = held.value().and_then(|value| value.as_array()) else {
        return;
    };
    let mut is_cut = false;
    for one in list.elements() {
        let name = one
            .as_string_lit()
            .and_then(|name| name.decoded_value().ok());
        if name.is_some_and(|name| packages.contains(&name)) {
            one.remove();
            is_cut = true;
        }
    }
    if is_cut && list.elements().is_empty() {
        held.set_value(CstInputValue::Array(Vec::new()));
    }
}

fn cut_choices(object: &CstObject, packages: &BTreeSet<String>) {
    cut_trusted(object, packages);
    for table in CHOICES {
        cut(object, table, |key| packages.contains(package_of(key)));
    }
}

fn cut_sections(object: &CstObject, packages: &BTreeSet<String>) {
    for section in DEPENDENCY_SECTIONS {
        cut(object, section, |name| packages.contains(name));
    }
}

/// A package file without these packages and scripts.
pub(super) fn manifest(
    text: &str,
    packages: &BTreeSet<String>,
    scripts: &BTreeSet<&str>,
) -> Result<String, String> {
    let (mark, root, object) = parsed(text)?;
    cut_sections(&object, packages);
    cut(&object, "scripts", |name| scripts.contains(name));
    cut_choices(&object, packages);
    Ok(format!("{mark}{root}"))
}

/// Why the lock stays as it is.
pub(super) enum Fault {
    /// A package that stays asks for one that should go.
    Asks {
        place: String,
        package: String,
    },
    Unsure(String),
}

fn table<'a>(file: &'a mut Object, name: &str) -> Option<&'a mut Object> {
    file.get_mut(name)?.as_object_mut()
}

/// The name of the package of an entry, from its first part `name@version`.
fn entry_name(entry: &Value) -> Option<&str> {
    let id = entry.get(0)?.as_str()?;
    let at = id.char_indices().skip(1).find(|(_, sign)| *sign == '@')?.0;
    id.get(..at)
}

/// The keys of the entries that go with these packages: theirs, and each that nothing else reaches.
fn gone(file: &Object, packages: &BTreeSet<String>) -> Result<BTreeSet<String>, Fault> {
    let keys = |file: &Object| -> BTreeSet<String> {
        let entries = file.get("packages").and_then(Value::as_object);
        entries
            .into_iter()
            .flat_map(|all| all.keys().cloned())
            .collect()
    };
    let all = keys(file);
    let (before, _) = bun_lock::walk(file).map_err(Fault::Unsure)?;
    if let Some(lost) = all.iter().find(|key| !before.contains(*key)) {
        return Err(Fault::Unsure(format!(
            "no package reaches the entry {lost}"
        )));
    }
    let mut without = file.clone();
    for space in table(&mut without, "workspaces")
        .into_iter()
        .flat_map(|all| all.values_mut())
    {
        for section in DEPENDENCY_SECTIONS {
            let held = space.get_mut(section).and_then(Value::as_object_mut);
            if let Some(held) = held {
                held.retain(|name, _| !packages.contains(name));
            }
        }
    }
    if let Some(entries) = table(&mut without, "packages") {
        entries.retain(|_, entry| entry_name(entry).is_none_or(|name| !packages.contains(name)));
    }
    let (kept, asked) = bun_lock::walk(&without).map_err(Fault::Unsure)?;
    if let Some(one) = asked.iter().find(|one| packages.contains(&one.name)) {
        return Err(Fault::Asks {
            place: one.place.clone(),
            package: one.name.clone(),
        });
    }
    if let Some(one) = asked.iter().find(|one| one.is_asked && !one.is_held) {
        return Err(Fault::Unsure(format!(
            "{} would find no entry of {}",
            one.place, one.name
        )));
    }
    let gone: BTreeSet<String> = all
        .iter()
        .filter(|key| !kept.contains(*key))
        .cloned()
        .collect();
    // Bun would move a nested entry up into a place that gets free, which is not worked out here.
    let is_freed = |key: &str| {
        let path = path_of(key);
        gone.iter().any(|one| {
            let above = path_of(one);
            above.last() == path.last() && above.len() < path.len()
        })
    };
    if let Some(key) = kept.iter().find(|key| all.contains(*key) && is_freed(key)) {
        return Err(Fault::Unsure(format!("Bun would move the entry {key}")));
    }
    Ok(gone)
}

/// The entries of a lock stand one blank line apart. A gap that a removal leaves is closed.
fn closed(text: &str) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let is_blank = |line: Option<&&str>| line.is_some_and(|line| line.trim().is_empty());
    let mut found: Vec<&str> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            let last = found.last();
            let opens = last.is_some_and(|last| last.trim_end().ends_with('{'));
            let next = lines.get(at + 1..).unwrap_or_default().iter();
            let closes = next
                .map(|line| line.trim())
                .find(|line| !line.is_empty())
                .is_some_and(|line| line.starts_with('}'));
            if is_blank(last) || opens || closes {
                continue;
            }
        }
        found.push(line);
    }
    found.concat()
}

/// The lock without these packages and what only they reach. `manifests` are the package files beside it, by
/// their folder, as they are after the removal.
pub(super) fn prune(
    text: &str,
    packages: &BTreeSet<String>,
    manifests: &[(&str, &Value)],
) -> Result<String, Fault> {
    let file = plain::object(text).map_err(Fault::Unsure)?;
    let gone = gone(&file, packages)?;
    let (mark, root, object) = parsed(text).map_err(Fault::Unsure)?;
    if let Some(spaces) = object.object_value("workspaces") {
        for space in spaces
            .properties()
            .iter()
            .filter_map(|space| space.object_value())
        {
            cut_sections(&space, packages);
        }
    }
    cut(&object, "packages", |key| gone.contains(key));
    cut_choices(&object, packages);
    let pruned = closed(&format!("{mark}{root}"));
    if !graph::lock_says(&pruned, manifests) {
        return Err(Fault::Unsure("it would not match the package files".into()));
    }
    Ok(pruned)
}
