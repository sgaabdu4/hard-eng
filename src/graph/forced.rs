use super::{
    Dependency, Lock, ONE_PACKAGE, Side, alias_in_spec, catalog_tables, catalog_values,
    collect_deps, impact, map_path, owner, path_in_spec, texts,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Known<'a> = BTreeMap<&'a str, Vec<(&'a str, &'a Dependency)>>;

pub(super) struct Reader<'a> {
    pub root: &'a Path,
    pub real_root: &'a Path,
    pub side: Side,
    pub manifest: &'a Value,
    pub dependencies: &'a BTreeMap<String, Vec<Dependency>>,
    pub by_name: &'a BTreeMap<String, String>,
}

impl Reader<'_> {
    pub fn links(&self, dir: &str, dependency: &Dependency) -> (Vec<String>, bool) {
        let named = self.by_name.get(&dependency.name);
        let mut found: Vec<String> = named.into_iter().cloned().collect();
        let is_own = |name: &str| name == dependency.name;
        let specs = match catalog_values(self.manifest, &dependency.spec, is_own) {
            Some(values) => values.into_iter().map(|value| ("", value)).collect(),
            None => vec![(dir, dependency.spec.as_str())],
        };
        let mut is_unmapped = false;
        for (from, spec) in specs {
            let alias = alias_in_spec(spec).and_then(|name| self.by_name.get(name));
            found.extend(alias.cloned());
            is_unmapped |= match path_in_spec(spec) {
                Some(rest) => {
                    let is_allowed =
                        !rest.starts_with('/') || self.side == Side::Head && !spec.starts_with('/');
                    let target = is_allowed
                        .then(|| map_path(self.root, self.real_root, from, rest))
                        .flatten()
                        .and_then(|to| self.package_at(to));
                    found.extend(target.iter().cloned());
                    target.is_none()
                }
                None => named.or(alias).is_none() && spec.starts_with("workspace:"),
            };
        }
        (found, is_unmapped)
    }

    /// With no workspaces, each folder of the project is in the root or in a listed folder.
    fn package_at(&self, dir: String) -> Option<String> {
        if self.dependencies.contains_key(ONE_PACKAGE) {
            return owner(self.dependencies.keys(), &dir).cloned();
        }
        self.dependencies.contains_key(&dir).then_some(dir)
    }

    pub fn forced(&self) -> BTreeSet<String> {
        let mut entries = Vec::new();
        let is_read = ["overrides", "resolutions"]
            .into_iter()
            .filter_map(|field| self.manifest.get(field))
            .all(|table| entries_of("", table, &mut entries));
        let mut own = Vec::new();
        let mut known: Known<'_> = BTreeMap::new();
        let mut is_own_read = true;
        if !entries.is_empty() {
            is_own_read = collect_deps(self.manifest, &mut own);
            let packages = self.dependencies.iter();
            let from_packages =
                packages.flat_map(|(dir, all)| all.iter().map(|one| (dir.as_str(), one)));
            for (dir, one) in own.iter().map(|one| ("", one)).chain(from_packages) {
                known.entry(&one.name).or_default().push((dir, one));
            }
        }
        let found: Option<Vec<_>> = entries
            .into_iter()
            .map(|(key, value)| self.entry(&known, &key, value))
            .collect();
        match found.filter(|_| is_read && is_own_read) {
            Some(links) => links.into_iter().flatten().collect(),
            None => self.every(),
        }
    }

    fn every(&self) -> BTreeSet<String> {
        self.dependencies.keys().cloned().collect()
    }

    pub fn reached(&self, lock: Option<&Lock>) -> BTreeSet<String> {
        let mut own = Vec::new();
        let is_read = collect_deps(self.manifest, &mut own);
        let Some(lock) = lock.filter(|_| is_read) else {
            return self.every();
        };
        let mut found = BTreeSet::new();
        for one in &lock.stated {
            let names = [Some(one.name.as_str()), alias_in_spec(&one.spec)];
            let dirs = names.into_iter().flatten();
            found.extend(dirs.filter_map(|name| self.by_name.get(name)).cloned());
        }
        for one in own.iter().chain(&lock.placed) {
            let Some(links) = self.root_links(one) else {
                return self.every();
            };
            found.extend(links);
        }
        found
    }

    /// Whether no package from outside leads to a package of the project. `forced` holds those that an override names.
    pub fn is_apart(&self, forced: &BTreeSet<String>, lock: Option<&Lock>) -> bool {
        let Some(lock) = lock.filter(|_| forced.is_empty()) else {
            return false;
        };
        let is_own = |name: &str| self.by_name.contains_key(name);
        let leads =
            |one: &Dependency| is_own(&one.name) || alias_in_spec(&one.spec).is_some_and(is_own);
        let is_far = |one: &Dependency| self.root_links(one).is_some_and(|links| links.is_empty());
        !lock.stated.iter().any(leads) && lock.placed.iter().all(is_far)
    }

    /// The names under which the root takes a package of the project.
    pub fn root_names(&self) -> BTreeSet<String> {
        let mut own = Vec::new();
        collect_deps(self.manifest, &mut own);
        let is_near = |one: &Dependency| self.root_links(one).is_none_or(|links| !links.is_empty());
        own.retain(is_near);
        own.into_iter().map(|one| one.name).collect()
    }

    fn root_links(&self, one: &Dependency) -> Option<Vec<String>> {
        let mut found = self.links("", one).0;
        let is_own = |name: &str| name == one.name;
        let values = catalog_values(self.manifest, &one.spec, is_own)
            .unwrap_or_else(|| vec![one.spec.as_str()]);
        for value in values {
            let text = value.trim();
            let path = path_in_spec(text);
            let mut near = self.places(text);
            let own = path
                .and_then(|rest| map_path(self.real_root, self.real_root, "", rest))
                .filter(|dir| self.dependencies.contains_key(dir));
            let is_package = own.is_some();
            near.extend(own);
            let is_known = match path {
                Some(rest) if self.is_outside(rest) => true,
                Some(_) if text.starts_with("link:") && !is_package => return None,
                Some(_) => false,
                None => !found.is_empty() || !text.starts_with("workspace:"),
            };
            if near.is_empty() && !is_known {
                return None;
            }
            found.extend(near);
        }
        Some(found)
    }

    fn is_outside(&self, rest: &str) -> bool {
        let place = self.real_root.join(rest);
        match place.canonicalize() {
            Ok(real) => !real.starts_with(self.real_root) && !self.real_root.starts_with(&real),
            Err(_) if Path::new(rest).is_absolute() => !place.starts_with(self.real_root),
            Err(_) => rest.starts_with("~/") || impact::local(Path::new(""), rest).is_none(),
        }
    }

    fn entry(&self, known: &Known<'_>, key: &str, value: &str) -> Option<Vec<String>> {
        let name = name_in_key(key)?;
        let keyed = self.by_name.iter().filter(|(name, _)| is_key_of(key, name));
        let mut found: Vec<String> = keyed.map(|(_, dir)| dir.clone()).collect();
        let held = |name: &str| known.get(name).into_iter().flatten();
        let is_second = !self.by_name.contains_key(name)
            && held(name).any(|(dir, one)| !self.links(dir, one).0.is_empty());
        if is_second {
            return None;
        }
        let specs: Vec<&str> = match value.strip_prefix('$') {
            Some(name) => held(name).map(|(_, one)| one.spec.as_str()).collect(),
            None => vec![value],
        };
        let mut values = Vec::new();
        for spec in specs {
            match catalog_tables(self.manifest, spec) {
                None => values.push(spec),
                Some(_) if spec.contains(char::is_whitespace) => return None,
                Some(tables) => {
                    let mut is_own = false;
                    for (entry, held) in tables
                        .into_iter()
                        .flat_map(texts)
                        .filter(|(entry, _)| is_key_of(key, entry))
                    {
                        is_own |= entry == name;
                        values.push(held?);
                    }
                    if !is_own {
                        return None;
                    }
                }
            }
        }
        if values.is_empty() {
            return None;
        }
        let is_keyed = !found.is_empty();
        for value in values {
            found.extend(self.value(value, is_keyed)?);
        }
        Some(found)
    }

    fn value(&self, value: &str, is_keyed: bool) -> Option<Vec<String>> {
        let is_named = |name: &str| self.by_name.contains_key(name);
        let is_other = self.npm_name(value).is_some_and(|name| !is_named(name));
        if is_range(value) || self.is_tag(value) || is_other {
            return Some(Vec::new());
        }
        let text = value.trim();
        let mut found = self.places(text);
        let range = text.strip_prefix("workspace:");
        if is_keyed && range.is_some_and(|text| matches!(text, "^" | "~") || is_range(text)) {
            return Some(found);
        }
        if found.is_empty() && !self.npm_name(text).is_some_and(is_named) {
            return None;
        }
        let alias = alias_in_spec(text).and_then(|name| self.by_name.get(name));
        found.extend(alias.cloned());
        Some(found)
    }

    fn npm_name<'v>(&self, value: &'v str) -> Option<&'v str> {
        let (name, end) = plain_name(value.strip_prefix("npm:")?)?;
        let is_read = |text: &str| is_range(text) || self.is_tag(text);
        (end.is_empty() || end.strip_prefix('@').is_some_and(is_read)).then_some(name)
    }

    fn is_tag(&self, text: &str) -> bool {
        let is_next = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_');
        text.starts_with(|letter: char| letter.is_ascii_alphabetic())
            && text.chars().all(is_next)
            && !self.by_name.contains_key(text)
    }

    fn places(&self, value: &str) -> Vec<String> {
        let text = value.replace('\\', "/");
        let Some(rest) = text
            .strip_prefix("workspace:")
            .or_else(|| path_in_spec(&text))
        else {
            return Vec::new();
        };
        let inside = Path::new(rest).strip_prefix(self.real_root).ok();
        let inside = inside.and_then(Path::to_str).unwrap_or(rest);
        let as_text = impact::local(Path::new(""), inside);
        let real = map_path(self.root, self.real_root, "", rest);
        let Some(places) = as_text.zip(real).map(|(text, real)| [text, real]) else {
            return Vec::new();
        };
        let is_near = |dir: &&String| {
            places
                .iter()
                .any(|place| Path::new(place).starts_with(dir) || Path::new(dir).starts_with(place))
        };
        self.dependencies.keys().filter(is_near).cloned().collect()
    }
}

fn entries_of<'a>(parent: &str, table: &'a Value, found: &mut Vec<(String, &'a str)>) -> bool {
    let Some(table) = table.as_object() else {
        return false;
    };
    table.iter().all(|(key, value)| {
        let key = match (parent, key.as_str()) {
            ("", key) => key.to_owned(),
            (_, ".") => parent.to_owned(),
            (_, key) => format!("{parent}>{key}"),
        };
        match value {
            Value::String(text) => {
                found.push((key, text));
                true
            }
            _ => {
                let is_filled = value.as_object().is_some_and(|held| !held.is_empty());
                is_filled && name_in_key(&key).is_some() && entries_of(&key, value, found)
            }
        }
    })
}

fn is_key_of(key: &str, name: &str) -> bool {
    key.match_indices(name).any(|(at, _)| {
        let before = key.get(..at).unwrap_or(key);
        let rest = key.get(at..).and_then(|rest| rest.strip_prefix(name));
        let after = rest.unwrap_or(key);
        let is_in_scope = before
            .strip_suffix('/')
            .and_then(|parents| parents.rsplit(['/', '>']).next())
            .is_some_and(|parent| parent.starts_with('@'));
        (before.is_empty() || before.ends_with(['/', '>']))
            && !is_in_scope
            && (after.is_empty() || after.starts_with('@'))
    })
}

fn name_in_key(key: &str) -> Option<&str> {
    let mut rest = key;
    loop {
        if let Some(below) = rest.strip_prefix("**/") {
            rest = below;
            continue;
        }
        let (name, end) = plain_name(rest)?;
        let end = match end.strip_prefix('@') {
            Some(range) if is_range(range) => return Some(name),
            Some(range) => {
                let at = range.find(['/', '>'])?;
                range
                    .get(at..)
                    .filter(|_| range.get(..at).is_some_and(is_range))?
            }
            None => end,
        };
        if end.is_empty() {
            return Some(name);
        }
        rest = end.strip_prefix(['/', '>'])?;
    }
}

fn plain_name(text: &str) -> Option<(&str, &str)> {
    let part = |text: &str| {
        let is_first = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit();
        let is_next = |letter: char| is_first(letter) || matches!(letter, '-' | '_' | '.');
        let length = text.find(|letter| !is_next(letter)).unwrap_or(text.len());
        text.starts_with(is_first).then_some(length)
    };
    let length = match text.strip_prefix('@') {
        Some(scoped) => {
            let scope = part(scoped)?;
            scope + 2 + part(scoped.get(scope..)?.strip_prefix('/')?)?
        }
        None => part(text)?,
    };
    Some((text.get(..length)?, text.get(length..)?))
}

fn is_range(text: &str) -> bool {
    text.split(" || ")
        .flat_map(|range| range.split(' '))
        .all(|part| {
            let signs = [">=", "<=", ">", "<", "=", "^", "~"];
            let sign = signs.into_iter().find_map(|sign| part.strip_prefix(sign));
            is_version(sign.unwrap_or(part))
        })
}

fn is_version(text: &str) -> bool {
    let is_number =
        |part: &str| !part.is_empty() && part.chars().all(|letter| letter.is_ascii_digit());
    let is_word = |part: &str| {
        let is_letter = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        !part.is_empty() && part.chars().all(is_letter)
    };
    let (numbers, label) = text.split_once('-').unwrap_or((text, "0"));
    let mut label = label.split('.');
    numbers.split('.').count() <= 3
        && numbers
            .split('.')
            .all(|part| is_number(part) || matches!(part, "*" | "x" | "X"))
        && label.next().is_some_and(is_word)
        && label.all(is_number)
}
