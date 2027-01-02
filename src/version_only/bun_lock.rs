use super::hash::has_npm_word;
use super::number::{Version, fits};
use super::overrides::{self, Rule, Wants, is_unread, wants};
use super::package_json;
use super::sets;
use super::tables::{Moved, fields, versions};
use crate::graph::DEPENDENCY_SECTIONS;
use crate::plain::Object;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const SCRIPT: &str = "hasInstallScript";
const FACTS: [&str; 11] = [
    "dependencies",
    "optionalDependencies",
    "peerDependencies",
    "optionalPeers",
    "os",
    "cpu",
    "libc",
    "bin",
    "binDir",
    "bundled",
    SCRIPT,
];

struct Entry<'a> {
    value: &'a Value,
    name: &'a str,
    source: &'a str,
    facts: Option<&'a Object>,
    /// The names in the key: the package, and before it those that it is nested in.
    path: Vec<String>,
}

impl<'a> Entry<'a> {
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
            && digest.as_str().is_some_and(has_npm_word)
    }

    fn has_script(&self) -> bool {
        self.facts.is_some_and(|facts| facts.contains_key(SCRIPT))
    }

    fn id(&self) -> (&str, &str) {
        (self.name, self.source)
    }

    fn hash(&self) -> Option<&'a str> {
        let hash = self.value.as_array()?.get(3)?.as_str();
        hash.filter(|_| self.is_standard())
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
    rules: Vec<Rule<'a>>,
}

/// The names in a key of the packages of a lock: the package, and before it those that it is nested in.
pub(crate) fn path_of(key: &str) -> Vec<String> {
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
            rules: overrides::rules(file)?,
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
}

/// One dependency of a workspace or of an entry.
#[derive(PartialEq)]
struct Link<'a> {
    range: &'a str,
    wants: Wants<'a>,
    key: Option<&'a str>,
    id: Option<(&'a str, &'a str)>,
    is_needed: bool,
    /// False for an optional peer, which nothing has to hold.
    is_asked: bool,
}

/// By the place that has the dependency, its section and its name.
type Links<'a> = BTreeMap<(String, &'static str, &'a str), Link<'a>>;

fn links<'a>(
    lock: &'a Lock<'a>,
    place: &str,
    (path, owner): (&[String], [&str; 2]),
    facts: &'a Object,
    found: &mut Links<'a>,
) -> Result<(), String> {
    let optional = facts.get("optionalPeers").and_then(Value::as_array);
    for section in DEPENDENCY_SECTIONS {
        let Some(table) = facts.get(section) else {
            continue;
        };
        let unread = || format!("has an unknown form of {section} of {place}");
        for (name, range) in table.as_object().ok_or_else(unread)? {
            let key = lock.found(path, name);
            let range = range.as_str().ok_or_else(unread)?;
            let link = Link {
                range,
                wants: wants(lock.file, &lock.rules, owner, (name, range)),
                key,
                id: key.and_then(|key| lock.entries.get(key)).map(Entry::id),
                is_needed: matches!(section, "dependencies" | "devDependencies"),
                is_asked: section != "peerDependencies"
                    || !optional.is_some_and(|all| all.iter().any(|one| one == name)),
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

/// A package that a workspace asks for by itself, with what the lock holds for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Direct {
    pub folder: String,
    /// The name in the package file. The held one differs for an alias.
    pub name: String,
    pub range: String,
    pub held: Option<Entered>,
}

/// An entry of the lock. The source is the version, or where else the package comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entered {
    pub name: String,
    pub source: String,
    /// The second part of an entry of a registry, `None` for each other entry.
    pub address: Option<String>,
}

impl Entry<'_> {
    fn entered(&self) -> Entered {
        let parts = self.value.as_array().map(Vec::as_slice);
        let address = match parts {
            Some([_, address, _, _]) => address.as_str().map(str::to_owned),
            _ => None,
        };
        Entered {
            name: self.name.to_owned(),
            source: self.source.to_owned(),
            address: address
                .filter(|_| self.source.starts_with(|sign: char| sign.is_ascii_digit())),
        }
    }
}

/// Peers are left out: the range of a peer is a promise to others and holds no version.
pub(crate) fn direct(file: &Object) -> Result<Vec<Direct>, String> {
    let lock = Lock::read(file)?;
    let mut found = Vec::new();
    for (folder, facts) in lock.spaces {
        let place = space_place(folder);
        let facts = facts
            .as_object()
            .ok_or_else(|| format!("has an unknown form of {place}"))?;
        let mut all = Links::new();
        of_space(&lock, folder, facts, &mut all)?;
        for ((_, section, name), link) in all {
            if section == "peerDependencies" {
                continue;
            }
            found.push(Direct {
                folder: folder.clone(),
                name: name.to_owned(),
                range: link.range.to_owned(),
                held: link
                    .key
                    .and_then(|key| lock.entries.get(key))
                    .map(Entry::entered),
            });
        }
    }
    Ok(found)
}

/// Each entry of the lock that a package finds under this name.
pub(crate) fn entered(file: &Object, name: &str) -> Result<Vec<Entered>, String> {
    let lock = Lock::read(file)?;
    let of_name = lock
        .entries
        .values()
        .filter(|entry| entry.path.last().is_some_and(|own| own == name));
    Ok(of_name.map(Entry::entered).collect())
}

/// Who takes one version of a package.
#[derive(Default)]
pub(crate) struct Takers {
    /// If a workspace of the project is one of them.
    pub is_own: bool,
    pub needs: BTreeSet<Need>,
}

/// The range that a package itself asks for, whatever an override makes of it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Need {
    pub owner: String,
    pub range: String,
}

pub(crate) fn takers(file: &Object, name: &str, version: &str) -> Result<Takers, String> {
    let lock = Lock::read(file)?;
    let mut found = Takers::default();
    for ((place, _, need), link) in reached(&lock)?.0 {
        let is_it = link.id.is_some_and(|(_, source)| source == version);
        if need != name || !is_it || link.range.starts_with("npm:") {
            continue;
        }
        match lock.entries.get(place.as_str()) {
            Some(owner) => {
                found.needs.insert(Need {
                    owner: owner.name.to_owned(),
                    range: link.range.to_owned(),
                });
            }
            None => found.is_own = true,
        }
    }
    Ok(found)
}

/// The links of one workspace. The lock can hold packages of its own under its name.
fn of_space<'a>(
    lock: &'a Lock<'a>,
    folder: &str,
    facts: &'a Object,
    all: &mut Links<'a>,
) -> Result<(), String> {
    let name = facts.get("name").and_then(Value::as_str);
    let own = name.filter(|_| !folder.is_empty());
    let path: Vec<String> = own.map(str::to_owned).into_iter().collect();
    let owner = [name.unwrap_or_default(); 2];
    links(lock, &space_place(folder), (&path, owner), facts, all)
}

/// One dependency of a workspace or of a reached entry: the place that has it, the name it asks for, if the
/// lock holds an entry for it, and if something has to hold one.
pub(crate) struct Asked {
    pub place: String,
    pub name: String,
    pub is_held: bool,
    pub is_asked: bool,
}

/// The keys of the entries that a workspace reaches, and what each reached place asks for.
pub(crate) fn walk(file: &Object) -> Result<(BTreeSet<String>, Vec<Asked>), String> {
    let lock = Lock::read(file)?;
    let (links, seen) = reached(&lock)?;
    let asked = links.into_iter().map(|((place, _, name), link)| Asked {
        place,
        name: name.to_owned(),
        is_held: link.key.is_some(),
        is_asked: link.is_asked,
    });
    let asked = asked.collect();
    Ok((seen.into_iter().map(str::to_owned).collect(), asked))
}

/// The links of all workspaces, and those of each entry that can be reached from them.
fn reached<'a>(lock: &'a Lock<'a>) -> Result<(Links<'a>, BTreeSet<&'a str>), String> {
    let mut all = Links::new();
    let mut seen = BTreeSet::new();
    for (folder, facts) in lock.spaces {
        let unread = || format!("has an unknown form of {}", space_place(folder));
        let facts = facts.as_object().ok_or_else(unread)?;
        of_space(lock, folder, facts, &mut all)?;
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
        let owner = [entry.path.last().map_or("", String::as_str), entry.name];
        links(lock, key, (&entry.path, owner), facts, &mut own)?;
        waiting.extend(own.values().filter_map(|link| link.key));
        all.extend(own);
    }
    Ok((all, seen))
}

/// If the entry is what the range asks for, or none for a range that is not understood.
fn is_in(range: &str, name: &str, (found, source): (&str, &str)) -> Option<bool> {
    if source.starts_with("workspace:") {
        return range.starts_with("workspace:").then_some(true);
    }
    let (of, range) = match range.strip_prefix("npm:") {
        Some(renamed) => renamed.rsplit_once('@')?,
        None => (name, range),
    };
    let version = Version::read(source)?;
    (of == found).then(|| fits(range, &version)).flatten()
}

/// One of the ranges that count holds the version, and so does each override that moved.
fn judge_link(old: &Lock<'_>, place: &str, name: &str, link: &Link<'_>) -> Result<(), String> {
    let Some((found, source)) = link.id else {
        return if link.is_needed {
            Err(format!("has no entry of {name}, which {place} needs"))
        } else {
            Ok(())
        };
    };
    let judged = |range: &str| match is_in(range, name, (found, source)) {
        Some(true) => Ok(()),
        Some(false) => Err(format!(
            "has {found}@{source}, which is not in the range {range} of {place}"
        )),
        None => Err(format!(
            "has {found}@{source} for {} of {name} in {place}, and the program does not understand that",
            link.range
        )),
    };
    let maybe = &link.wants.maybe;
    for rule in maybe.iter().filter(|rule| !old.rules.contains(rule)) {
        judged(rule.value)?;
    }
    let by_range = judged(link.wants.range);
    if maybe.iter().any(|rule| judged(rule.value).is_ok()) {
        return Ok(());
    }
    by_range
}

fn judge_entries(old: &Lock<'_>, new: &Lock<'_>) -> Result<(), String> {
    let known: BTreeMap<_, Vec<_>> = old.entries.values().fold(BTreeMap::new(), |mut all, one| {
        all.entry(one.id())
            .or_insert_with(Vec::new)
            .push(one.content());
        all
    });
    let hashes: BTreeSet<&str> = old.entries.values().filter_map(Entry::hash).collect();
    // An older Bun wrote no sign of an install script, and no later one adds it to an entry that stays. The project
    // names the packages whose script may run.
    let trusted = old
        .file
        .get("trustedDependencies")
        .and_then(Value::as_array);
    let is_trusted = |name: &str| trusted.is_some_and(|all| all.iter().any(|one| one == name));
    let had_script = |entry: &&Entry<'_>| entry.has_script() || is_trusted(entry.name);
    let scripts = old.entries.values().filter(had_script);
    let scripts: BTreeSet<&str> = scripts.map(|entry| entry.name).collect();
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
        } else if entry.hash().is_some_and(|hash| hashes.contains(hash)) {
            return Err(format!(
                "gives {name}@{version} the hash of another package"
            ));
        } else if entry.has_script() && !scripts.contains(name) {
            let before = if old.entries.values().any(|entry| entry.name == name) {
                "this lock names none for the version before, and trustedDependencies does not name it"
            } else {
                "no version of it had one"
            };
            return Err(format!(
                "brings {name}@{version} with an install script, and {before}"
            ));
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

/// The package or the workspace at this place of the lock: its name, and its source or an empty text.
fn owner_of<'p, 'a: 'p>(lock: &Lock<'a>, place: &'p str) -> (&'p str, &'p str) {
    let entry = lock.entries.get(place);
    entry.map_or((place, ""), |entry| (entry.name, entry.source))
}

/// By the place of each owner of one name: its source, and what it got for one dependency.
type Held<'a> = BTreeMap<&'a str, (&'a str, Vec<&'a str>)>;

/// The first package of which a place gets an older version now, though its range or an override takes the one that it
/// had. A place whose package stays is compared with itself, or with the same version of the package elsewhere. One
/// whose package climbs takes over from itself and from the places that are gone, and of these the highest version
/// that is not above its own counts. With none of them each place of the package counts in that way.
/// One that asks for it for the first time is compared with the versions that the lock holds no more.
fn lower<'a>(
    (was, before): (&Lock<'a>, &'a Links<'a>),
    (is, after): (&Lock<'a>, &'a Links<'a>),
) -> Option<&'a str> {
    let mut all: BTreeMap<(&str, &str, &str), Held<'a>> = BTreeMap::new();
    for ((place, _, need), link) in before {
        let Some((name, source)) = link.id else {
            continue;
        };
        let owner = owner_of(was, place);
        let held = all.entry((owner.0, need, name)).or_default();
        let of_place = held.entry(place).or_insert((owner.1, Vec::new()));
        of_place.1.push(source);
    }
    let stays: BTreeSet<_> = is.entries.values().map(Entry::id).collect();
    let mut gone: BTreeMap<&str, Vec<Version>> = BTreeMap::new();
    for entry in was
        .entries
        .values()
        .filter(|one| !stays.contains(&one.id()))
    {
        gone.entry(entry.name).or_default().extend(entry.version());
    }
    let highest_of = |lock: &Lock<'_>, name: &str| {
        let entries = lock.entries.values().filter(|entry| entry.name == name);
        entries.filter_map(Entry::version).max()
    };
    let mut found = after.iter().filter_map(|((place, _, need), link)| {
        let (name, source) = link.id?;
        let now = Version::read(source)?;
        let owner = owner_of(is, place);
        let takes = |version: &Version| {
            let rules = link.wants.maybe.iter().map(|rule| rule.value);
            let mut ranges = rules.chain([link.wants.range]);
            ranges.any(|range| fits(range, version) != Some(false))
        };
        // When the lock has no version as high as before, an owner that asks for a lower one now is a fall too.
        let is_whole = highest_of(is, name) < highest_of(was, name);
        let has_fallen = |had: &[Version], is_whole: bool| {
            let mut had_higher = had.iter().filter(|version| **version > now);
            !had.contains(&now) && had_higher.any(|version| is_whole || takes(version))
        };
        let Some(held) = all.get(&(owner.0, need, name)) else {
            let had = gone.get(name).map_or(&[][..], Vec::as_slice);
            let mut before = was.entries.values().map(Entry::id);
            let is_new = !before.any(|id| id == (name, source));
            return has_fallen(had, is_whole && is_new).then_some(name);
        };
        let of = |is_it: &dyn Fn(&str, &str) -> bool| -> Vec<&str> {
            let of_places = held.iter().filter(|(at, (old, _))| is_it(at, old));
            of_places
                .flat_map(|(_, (_, got))| got.iter().copied())
                .collect()
        };
        let own = Version::read(owner.1);
        let highest = |is_it: &dyn Fn(&str) -> bool| -> Vec<&str> {
            let olds = held.iter().filter(|(at, _)| is_it(at));
            let olds = olds.filter_map(|(_, (old, _))| Version::read(old));
            let nearest = olds
                .filter(|old| own.as_ref().is_some_and(|own| old <= own))
                .max();
            nearest.map_or_else(Vec::new, |nearest| {
                of(&|at, old| is_it(at) && Version::read(old).as_ref() == Some(&nearest))
            })
        };
        let takes_over = |at: &str| at == place || owner_of(is, at).0 != owner.0;
        let ways: [&dyn Fn() -> Vec<&'a str>; 5] = [
            &|| of(&|at, old| at == place && old == owner.1),
            &|| of(&|_, old| old == owner.1),
            &|| highest(&takes_over),
            &|| highest(&|_| true),
            &|| of(&|_, _| true),
        ];
        let sources = ways
            .iter()
            .map(|way| way())
            .find(|sources| !sources.is_empty())?;
        let had: Vec<Version> = sources.into_iter().filter_map(Version::read).collect();
        has_fallen(&had, is_whole).then_some(name)
    });
    found.next()
}

/// A package that the lock held and holds no more, although one of its places still asks for it.
fn lost(was: &Lock<'_>, is: &Lock<'_>, after: &Links<'_>) -> Option<String> {
    let had = |name: &str| {
        let mut all = was.entries.values();
        all.any(|entry| entry.path.last().is_some_and(|own| own == name))
    };
    let ((place, _, name), _) = after
        .iter()
        .find(|((_, _, name), link)| link.is_asked && link.key.is_none() && had(name))?;
    let owner = owner_of(is, place).0;
    Some(format!(
        "{name} is gone from its place in bun.lock, but {owner} still asks for it. Next step: run the install again so that the lock holds it"
    ))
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
            (&DEPENDENCY_SECTIONS, versions),
            &mut in_ranges,
        )?;
    }
    judge_entries(&was, &is)?;
    let ((before, _), (after, seen)) = (reached(&was)?, reached(&is)?);
    if let Some(why) = lost(&was, &is, &after) {
        return Err(why);
    }
    if let Some(key) = is.entries.keys().find(|key| !seen.contains(*key)) {
        return Err(format!("has the entry {key}, which no package needs"));
    }
    // A range of a catalog that is not found hides which version it asks for.
    if ["catalog", "catalogs"]
        .iter()
        .any(|one| old.get(*one) != new.get(*one))
    {
        let of_links = after
            .iter()
            .map(|((_, _, name), link)| (*name, link.wants.range));
        let of_rules = is.rules.iter().map(|rule| (rule.name, rule.value));
        let mut all = of_links.chain(of_rules);
        if let Some((name, range)) = all.find(|(_, range)| is_unread(range)) {
            return Err(format!(
                "moves a catalog, and it has none that gives the {range} of {name}"
            ));
        }
    }
    for ((place, section, name), link) in &after {
        let held = before.get(&(place.clone(), *section, *name));
        if held != Some(link) {
            judge_link(&was, place, name, link)?;
        }
        let version = |link: &Link<'_>| Version::read(link.id?.1);
        if place.starts_with("the workspace ") && held.and_then(version) > version(link) {
            return Err(format!("moves {name} of {place} to a lower version"));
        }
    }
    let standard = |lock: &'_ Lock<'_>| -> BTreeSet<(String, String)> {
        let entries = lock
            .entries
            .values()
            .filter(|entry| entry.version().is_some());
        entries
            .map(|entry| (entry.name.to_owned(), entry.source.to_owned()))
            .collect()
    };
    // One place can get an older version while the highest one of the package stays, or while both stay in the lock.
    if let Some(name) = lower((&was, &before), (&is, &after)) {
        return Err(format!("moves {name} to a lower version"));
    }
    sets::moves(&standard(&was), &standard(&is), false)
}

/// Where the lock does not say what a package file says.
pub(crate) fn disagrees(lock: &Object, folder: &str, manifest: &Object) -> Option<String> {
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
