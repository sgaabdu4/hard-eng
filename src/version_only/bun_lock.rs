use super::number::{Version, fits};
use super::package_json::{self, SECTIONS};
use super::tables::{Moved, fields, versions};
use crate::plain::Object;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const FACTS: [&str; 9] = [
    "dependencies",
    "optionalDependencies",
    "peerDependencies",
    "optionalPeers",
    "os",
    "cpu",
    "libc",
    "bin",
    "bundled",
];

struct Entry<'a> {
    value: &'a Value,
    name: &'a str,
    source: &'a str,
    facts: Option<&'a Object>,
    /// The names in the key: the package, and before it those that it is nested in.
    path: Vec<String>,
}

impl Entry<'_> {
    fn version(&self) -> Option<Version> {
        Version::read(self.source)
    }

    /// A package of the standard registry in the known form of four parts.
    fn is_standard(&self) -> bool {
        let Some([_, address, facts, digest]) = self.value.as_array().map(Vec::as_slice) else {
            return false;
        };
        let has_known = |facts: &Object| facts.keys().all(|name| FACTS.contains(&name.as_str()));
        self.version().is_some()
            && address.as_str() == Some("")
            && facts.as_object().is_some_and(has_known)
            && digest.as_str().is_some_and(|text| text.starts_with("sha"))
    }

    fn id(&self) -> (&str, &str) {
        (self.name, self.source)
    }

    /// What must stay with the same version.
    fn content(&self) -> Option<&[Value]> {
        self.value.as_array()?.get(1..)
    }
}

pub(super) struct Lock<'a> {
    file: &'a Object,
    spaces: &'a Object,
    entries: BTreeMap<&'a str, Entry<'a>>,
}

fn path_of(key: &str) -> Vec<String> {
    let mut path: Vec<String> = Vec::new();
    let mut is_scope = false;
    for part in key.split('/') {
        match path.last_mut() {
            Some(last) if is_scope => {
                last.push('/');
                last.push_str(part);
                is_scope = false;
            }
            _ => {
                is_scope = part.starts_with('@');
                path.push(part.to_owned());
            }
        }
    }
    path
}

fn entry<'a>(key: &str, value: &'a Value) -> Option<Entry<'a>> {
    let parts = value.as_array()?;
    let id = parts.first()?.as_str()?;
    let at = id.char_indices().skip(1).find(|(_, sign)| *sign == '@')?.0;
    Some(Entry {
        value,
        name: id.get(..at)?,
        source: id.get(at + 1..)?,
        facts: parts.iter().find_map(Value::as_object),
        path: path_of(key),
    })
}

impl<'a> Lock<'a> {
    pub(super) fn read(file: &'a Object) -> Result<Self, String> {
        let version = file.get("lockfileVersion").and_then(Value::as_u64);
        if !matches!(version, Some(1..=3)) {
            return Err("has a lock version that the program does not know".into());
        }
        let table = |name: &str| {
            let found = file.get(name).and_then(Value::as_object);
            found.ok_or_else(|| format!("has no table {name}"))
        };
        let entries = table("packages")?.iter().map(|(key, value)| {
            let read = entry(key, value);
            let read = read.ok_or_else(|| format!("has an unknown form of the entry {key}"));
            Ok((key.as_str(), read?))
        });
        Ok(Lock {
            file,
            spaces: table("workspaces")?,
            entries: entries.collect::<Result<_, String>>()?,
        })
    }

    /// The table of a workspace folder in the lock.
    pub(super) fn space(&self, folder: &str) -> Option<&'a Object> {
        self.spaces.get(folder).and_then(Value::as_object)
    }

    pub(super) fn file(&self) -> &'a Object {
        self.file
    }

    pub(super) fn folders(&self) -> impl Iterator<Item = &'a String> {
        self.spaces.keys()
    }

    /// The entry that Node would find for the name, from the innermost folder outwards.
    fn found(&self, path: &[String], name: &str) -> Option<&'a str> {
        (0..=path.len()).rev().find_map(|depth| {
            let mut key: Vec<&str> = path.iter().take(depth).map(String::as_str).collect();
            key.push(name);
            let (key, _) = self.entries.get_key_value(key.join("/").as_str())?;
            Some(*key)
        })
    }

    /// The range that a value of the form `catalog:` or `catalog:<name>` stands for.
    fn range<'b>(&'b self, name: &str, range: &'b str) -> Option<&'b str> {
        let table = match range.strip_prefix("catalog:") {
            None => return Some(range),
            Some("") => self.file.get("catalog"),
            Some(which) => self.file.get("catalogs").and_then(|all| all.get(which)),
        };
        table?.get(name)?.as_str()
    }

    /// Each value that an override gives to the package.
    fn forced(&self, name: &str) -> Vec<&str> {
        fn collect<'b>(table: &'b Object, wanted: &str, found: &mut Vec<&'b str>) {
            for (name, value) in table {
                match value {
                    Value::String(range) if name == wanted => found.push(range),
                    Value::Object(inner) => {
                        let own = inner.get(".").and_then(Value::as_str);
                        found.extend(own.filter(|_| name == wanted));
                        collect(inner, wanted, found);
                    }
                    _ => {}
                }
            }
        }
        let mut found = Vec::new();
        if let Some(table) = self.file.get("overrides").and_then(Value::as_object) {
            collect(table, name, &mut found);
        }
        found
    }
}

/// One dependency of a workspace or of an entry.
#[derive(PartialEq)]
struct Link<'a> {
    range: &'a str,
    key: Option<&'a str>,
    id: Option<(&'a str, &'a str)>,
    is_needed: bool,
}

/// By the place that has the dependency, its section and its name.
type Links<'a> = BTreeMap<(String, &'static str, &'a str), Link<'a>>;

fn links<'a>(
    lock: &'a Lock<'a>,
    place: &str,
    path: &[String],
    facts: &'a Object,
    found: &mut Links<'a>,
) -> Result<(), String> {
    for section in SECTIONS {
        let Some(table) = facts.get(section) else {
            continue;
        };
        let unread = || format!("has an unknown form of {section} of {place}");
        for (name, range) in table.as_object().ok_or_else(unread)? {
            let key = lock.found(path, name);
            let link = Link {
                range: range.as_str().ok_or_else(unread)?,
                key,
                id: key.and_then(|key| lock.entries.get(key)).map(Entry::id),
                is_needed: matches!(section, "dependencies" | "devDependencies"),
            };
            found.insert((place.to_owned(), section, name), link);
        }
    }
    Ok(())
}

fn space_place(folder: &str) -> String {
    format!(
        "the workspace {}",
        if folder.is_empty() { "." } else { folder }
    )
}

/// The links of all workspaces, and those of each entry that can be reached from them.
fn reached<'a>(lock: &'a Lock<'a>) -> Result<(Links<'a>, BTreeSet<&'a str>), String> {
    let mut all = Links::new();
    let mut seen = BTreeSet::new();
    for (folder, facts) in lock.spaces {
        let unread = || format!("has an unknown form of {}", space_place(folder));
        let facts = facts.as_object().ok_or_else(unread)?;
        let name = facts.get("name").and_then(Value::as_str);
        let is_nested = !folder.is_empty();
        let path: Vec<String> = name
            .filter(|_| is_nested)
            .map(str::to_owned)
            .into_iter()
            .collect();
        links(lock, &space_place(folder), &path, facts, &mut all)?;
    }
    for (key, entry) in &lock.entries {
        let folder = entry.source.strip_prefix("workspace:");
        if folder.is_some_and(|folder| lock.spaces.contains_key(folder)) {
            seen.insert(*key);
        }
    }
    let mut waiting: Vec<&str> = all.values().filter_map(|link| link.key).collect();
    while let Some(key) = waiting.pop() {
        if !seen.insert(key) {
            continue;
        }
        let Some(entry) = lock.entries.get(key) else {
            continue;
        };
        let Some(facts) = entry.facts else { continue };
        let mut own = Links::new();
        links(lock, key, &entry.path, facts, &mut own)?;
        waiting.extend(own.values().filter_map(|link| link.key));
        all.extend(own);
    }
    Ok((all, seen))
}

fn judge_link(lock: &Lock<'_>, place: &str, name: &str, link: &Link<'_>) -> Result<(), String> {
    let Some((found, source)) = link.id else {
        return if link.is_needed {
            Err(format!("has no entry of {name}, which {place} needs"))
        } else {
            Ok(())
        };
    };
    let range = lock.range(name, link.range);
    if source.starts_with("workspace:")
        && range.is_some_and(|range| range.starts_with("workspace:"))
    {
        return Ok(());
    }
    let unknown = || {
        format!(
            "has {found}@{source} for {} of {name} in {place}, and the program does not understand that",
            link.range
        )
    };
    let version = Version::read(source).ok_or_else(unknown)?;
    let renamed = range.and_then(|range| range.strip_prefix("npm:")?.rsplit_once('@'));
    let ranges = match renamed {
        Some((of, range)) if of == found => vec![Some(range)],
        None if found == name => {
            let forced = lock.forced(name).into_iter().map(Some);
            forced.chain([range]).collect()
        }
        _ => return Err(unknown()),
    };
    let ranges = ranges.into_iter();
    let answers: Vec<Option<bool>> = ranges.map(|range| fits(range?, &version)).collect();
    if answers.contains(&Some(true)) {
        return Ok(());
    }
    if answers.contains(&None) {
        return Err(unknown());
    }
    Err(format!(
        "has {found}@{source}, which is not in the range {} of {place}",
        link.range
    ))
}

type Versions<'a> = BTreeMap<&'a str, Vec<(Version, &'a str)>>;

/// The versions of each package that only the first lock holds.
fn only_in<'a>(one: &'a Lock<'a>, other: &Lock<'_>) -> Versions<'a> {
    let there: BTreeSet<(&str, &str)> = other.entries.values().map(Entry::id).collect();
    let mut found = Versions::new();
    for entry in one.entries.values() {
        if !there.contains(&entry.id())
            && let Some(version) = entry.version()
        {
            let held = found.entry(entry.name).or_default();
            held.push((version, entry.source));
        }
    }
    for held in found.values_mut() {
        held.sort();
        held.dedup();
    }
    found
}

fn highest(lock: &Lock<'_>, name: &str) -> Option<Version> {
    let of_name = lock.entries.values().filter(|entry| entry.name == name);
    of_name.filter_map(Entry::version).max()
}

fn judge_entries(old: &Lock<'_>, new: &Lock<'_>) -> Result<(), String> {
    let known: BTreeMap<_, Vec<_>> = old.entries.values().fold(BTreeMap::new(), |mut all, one| {
        all.entry(one.id())
            .or_insert_with(Vec::new)
            .push(one.content());
        all
    });
    let mut brought = BTreeMap::new();
    let changed = |one: &Lock<'_>, key: &str, value: &Value| {
        one.entries
            .get(key)
            .is_none_or(|entry| entry.value != value)
    };
    for (key, entry) in &new.entries {
        if !changed(old, key, entry.value) {
            continue;
        }
        let (name, version) = entry.id();
        if let Some(held) = known.get(&entry.id()) {
            if !held.contains(&entry.content()) {
                return Err(format!(
                    "changes the entry of {name}@{version}, and its version stays"
                ));
            }
        } else if *brought.entry(entry.id()).or_insert(entry.content()) != entry.content() {
            return Err(format!("has two different entries of {name}@{version}"));
        }
    }
    for (one, other) in [(new, old), (old, new)] {
        for (key, entry) in &one.entries {
            if !changed(other, key, entry.value) {
                continue;
            }
            if !entry.is_standard() {
                return Err(format!(
                    "changes the entry {key}, which is no package of the standard registry in the known form"
                ));
            }
        }
    }
    Ok(())
}

/// The packages of the lock that moved, came or went.
fn packages(old: &Lock<'_>, new: &Lock<'_>) -> Result<Vec<Moved>, String> {
    let (mut gone, mut come) = (only_in(old, new), only_in(new, old));
    let names: BTreeSet<&str> = gone.keys().chain(come.keys()).copied().collect();
    let mut moved = Vec::new();
    for name in names {
        if let (Some(was), Some(is)) = (highest(old, name), highest(new, name))
            && is < was
        {
            return Err(format!("moves {name} to a lower version"));
        }
        let (gone, come) = (
            gone.remove(name).unwrap_or_default(),
            come.remove(name).unwrap_or_default(),
        );
        if gone.len() == come.len() {
            for ((_, from), (_, to)) in gone.iter().zip(&come) {
                moved.push((name.to_owned(), (*from).to_owned(), (*to).to_owned()));
            }
            continue;
        }
        for (_, from) in gone {
            moved.push((name.to_owned(), from.to_owned(), String::new()));
        }
        for (_, to) in come {
            moved.push((name.to_owned(), String::new(), to.to_owned()));
        }
    }
    Ok(moved)
}

/// The packages that moved. An empty version stands for none.
pub(super) fn moves(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let (was, is) = (Lock::read(old)?, Lock::read(new)?);
    let mut in_ranges = Vec::new();
    let outer = |file: &Object| {
        let mut rest = file.clone();
        rest.remove("packages");
        rest.remove("workspaces");
        rest
    };
    let tables: &[&str] = &["overrides", "catalog", "catalogs"];
    fields(
        "",
        &outer(old),
        &outer(new),
        (tables, versions),
        &mut in_ranges,
    )?;
    let folders: BTreeSet<&String> = was.folders().chain(is.folders()).collect();
    for folder in folders {
        let place = space_place(folder);
        let (Some(was), Some(is)) = (was.space(folder), is.space(folder)) else {
            return Err(format!("adds or removes {place}, or its form is unknown"));
        };
        fields(
            &format!("{place} "),
            was,
            is,
            (&SECTIONS, versions),
            &mut in_ranges,
        )?;
    }
    judge_entries(&was, &is)?;
    let ((before, _), (after, seen)) = (reached(&was)?, reached(&is)?);
    if let Some(key) = is.entries.keys().find(|key| !seen.contains(*key)) {
        return Err(format!("has the entry {key}, which no package needs"));
    }
    for ((place, section, name), link) in &after {
        let held = before.get(&(place.clone(), *section, *name));
        if held != Some(link) {
            judge_link(&is, place, name, link)?;
        }
        let version = |link: &Link<'_>| Version::read(link.id?.1);
        if place.starts_with("the workspace ") && held.and_then(version) > version(link) {
            return Err(format!("moves {name} of {place} to a lower version"));
        }
    }
    packages(&was, &is)
}

/// Where the lock does not say what a package file says.
pub(super) fn disagrees(lock: &Object, folder: &str, manifest: &Object) -> Option<String> {
    let lock = Lock::read(lock).ok()?;
    let place = space_place(folder);
    let Some(held) = lock.space(folder) else {
        return Some(format!("does not name {place}"));
    };
    let section = package_json::differs(manifest, held).or_else(|| {
        let is_root = folder.is_empty();
        is_root
            .then(|| package_json::root_differs(manifest, lock.file()))
            .flatten()
    })?;
    Some(format!("does not hold the {section} of {place}"))
}

/// The workspace folders for which the lock says something else than before.
pub(super) fn changed_spaces<'a>(old: &'a Object, new: &'a Object) -> BTreeSet<&'a str> {
    let table = |file: &'a Object, name: &str| file.get(name).and_then(Value::as_object);
    let (was, is) = (table(old, "workspaces"), table(new, "workspaces"));
    let all = was.into_iter().chain(is).flat_map(|all| all.keys());
    let mut found: BTreeSet<&str> = all
        .filter(|folder| {
            was.and_then(|all| all.get(*folder)) != is.and_then(|all| all.get(*folder))
        })
        .map(String::as_str)
        .collect();
    let of_root = ["overrides", "catalog", "catalogs"];
    if of_root.iter().any(|name| old.get(*name) != new.get(*name)) {
        found.insert("");
    }
    found
}
