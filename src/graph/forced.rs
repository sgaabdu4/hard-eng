use super::{
    Dependency, Side, alias_in_spec, catalog_tables, catalog_values, collect_deps, impact,
    map_path, path_in_spec, texts,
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
                        .filter(|to| self.dependencies.contains_key(to));
                    found.extend(target.iter().cloned());
                    target.is_none()
                }
                None => named.or(alias).is_none() && spec.starts_with("workspace:"),
            };
        }
        (found, is_unmapped)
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
            .map(|(key, value)| self.entry(&known, key, value))
            .collect();
        match found.filter(|_| is_read && is_own_read) {
            Some(links) => links.into_iter().flatten().collect(),
            None => self.dependencies.keys().cloned().collect(),
        }
    }

    fn entry(&self, known: &Known<'_>, key: &str, value: &str) -> Option<Vec<String>> {
        let name = name_in_key(key)?;
        let keyed = self.by_name.iter().filter(|(name, _)| is_key_of(key, name));
        let mut found: Vec<String> = keyed.map(|(_, dir)| dir.clone()).collect();
        let is_keyed = !found.is_empty();
        let held = |name: &str| known.get(name).into_iter().flatten();
        if !is_keyed && held(name).any(|(dir, one)| !self.links(dir, one).0.is_empty()) {
            return None;
        }
        let specs: Vec<&str> = match value.trim().strip_prefix('$') {
            Some(name) => held(name).map(|(_, one)| one.spec.as_str()).collect(),
            None => vec![value],
        };
        let mut values = Vec::new();
        for spec in specs {
            match catalog_tables(self.manifest, spec) {
                None => values.push(spec),
                Some(tables) => {
                    for (_, held) in tables
                        .into_iter()
                        .flat_map(texts)
                        .filter(|(name, _)| is_key_of(key, name))
                    {
                        values.push(held?);
                    }
                }
            }
        }
        if values.is_empty() {
            return None;
        }
        for value in values {
            found.extend(self.value(value, is_keyed)?);
        }
        Some(found)
    }

    fn value(&self, value: &str, is_keyed: bool) -> Option<Vec<String>> {
        let is_named = |name: &str| self.by_name.contains_key(name);
        let word = npm_name(value).or_else(|| Some(value).filter(|text| is_tag(text)));
        if is_range(value) || word.is_some_and(|name| !is_named(name)) {
            return Some(Vec::new());
        }
        let text = value.trim();
        let workspace = text.strip_prefix("workspace:");
        let mut found = self.places(text);
        if is_keyed && workspace.is_some_and(is_workspace_range) {
            return Some(found);
        }
        let is_alias = npm_name(text).or_else(|| workspace.and_then(workspace_name));
        if found.is_empty() && !is_alias.is_some_and(is_named) {
            return None;
        }
        let alias = alias_in_spec(text).and_then(|name| self.by_name.get(name));
        found.extend(alias.cloned());
        Some(found)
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

fn entries_of<'a>(parent: &'a str, table: &'a Value, found: &mut Vec<(&'a str, &'a str)>) -> bool {
    let Some(table) = table.as_object() else {
        return false;
    };
    table.iter().all(|(key, value)| {
        let key = if key == "." { parent } else { key };
        match value {
            Value::String(text) => {
                found.push((key, text));
                true
            }
            _ => {
                let is_filled = value.as_object().is_some_and(|held| !held.is_empty());
                is_filled && name_in_key(key).is_some() && entries_of(key, value, found)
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

fn npm_name(value: &str) -> Option<&str> {
    let (name, end) = plain_name(value.strip_prefix("npm:")?)?;
    let is_read = |text: &str| is_range(text) || is_tag(text);
    (end.is_empty() || end.strip_prefix('@').is_some_and(is_read)).then_some(name)
}

fn workspace_name(text: &str) -> Option<&str> {
    let (name, end) = plain_name(text)?;
    is_workspace_range(end.strip_prefix('@')?).then_some(name)
}

fn is_tag(text: &str) -> bool {
    let is_next = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_');
    text.starts_with(|letter: char| letter.is_ascii_alphabetic()) && text.chars().all(is_next)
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

fn is_workspace_range(text: &str) -> bool {
    matches!(text, "^" | "~") || is_range(text)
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
