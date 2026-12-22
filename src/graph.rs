mod impact;
pub(crate) use impact::{dart_uris, impact};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Base,
    Head,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Owner { file: String },
    Dependent { on: String },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    UnknownInput {
        path: String,
    },
    UnownedFile {
        path: String,
    },
    UnreadableManifest {
        side: Side,
        path: String,
    },
    UnsupportedWorkspacePattern {
        side: Side,
        pattern: String,
    },
    UnreadableFolder {
        side: Side,
        path: String,
    },
    DuplicateName {
        side: Side,
        name: String,
    },
    UnknownWorkspaceDependency {
        side: Side,
        package: String,
        dependency: String,
    },
    UnknownLink {
        name: String,
    },
    UnsupportedPreload {
        file: String,
        place: String,
        value: String,
    },
    TestSetup {
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Some {
        entries: BTreeMap<String, BTreeSet<Reason>>,
        removed: BTreeSet<String>,
    },
    All {
        causes: Vec<Cause>,
        known: BTreeSet<String>,
        removed: BTreeSet<String>,
    },
}

impl Pick {
    pub fn is_all(&self) -> bool {
        matches!(self, Pick::All { .. })
    }

    pub fn causes(&self) -> &[Cause] {
        match self {
            Pick::Some { .. } => &[],
            Pick::All { causes, .. } => causes,
        }
    }

    pub fn packages(&self) -> BTreeSet<&str> {
        match self {
            Pick::Some { entries, .. } => entries.keys().map(String::as_str).collect(),
            Pick::All { known, removed, .. } => known
                .iter()
                .filter(|dir| !removed.contains(*dir))
                .map(String::as_str)
                .collect(),
        }
    }

    pub fn removed(&self) -> &BTreeSet<String> {
        match self {
            Pick::Some { removed, .. } | Pick::All { removed, .. } => removed,
        }
    }
}

struct Package {
    dir: String,
    name: String,
}

struct State {
    packages: BTreeMap<String, Package>,
    edges: BTreeMap<String, BTreeSet<String>>,
    problems: Vec<Cause>,
}

pub fn pick(base: &Path, head: &Path, links: &[Link], changed: &[String]) -> Pick {
    pick_with(base, head, links, changed, Vec::new())
}

pub fn pick_with(
    base: &Path,
    head: &Path,
    links: &[Link],
    changed: &[String],
    forced: Vec<Cause>,
) -> Pick {
    let real_root = head.canonicalize().unwrap_or_else(|_| head.to_owned());
    let states = [
        load(base, &real_root, Side::Base),
        load(head, &real_root, Side::Head),
    ];
    let mut causes: BTreeSet<Cause> = states
        .iter()
        .flat_map(|state| state.problems.iter().cloned())
        .chain(forced)
        .collect();
    let all: BTreeSet<String> = states
        .iter()
        .flat_map(|state| state.packages.keys().cloned())
        .collect();
    let at_head: BTreeSet<String> = states[1].packages.keys().cloned().collect();

    let mut extra: BTreeSet<(String, String)> = BTreeSet::new();
    for link in links {
        let from = dirs_named(&states, &link.from);
        let to = dirs_named(&states, &link.to);
        for (name, dirs) in [(&link.from, &from), (&link.to, &to)] {
            if dirs.is_empty() {
                causes.insert(Cause::UnknownLink { name: name.clone() });
            }
        }
        for consumer in &from {
            for dependency in &to {
                extra.insert((consumer.clone(), dependency.clone()));
            }
        }
    }

    let mut entries: BTreeMap<String, BTreeSet<Reason>> = BTreeMap::new();
    let mut owners: BTreeSet<String> = BTreeSet::new();
    for path in changed {
        let found: BTreeSet<&String> = states
            .iter()
            .filter_map(|state| owner(state.packages.keys(), path))
            .collect();
        if found.is_empty() {
            causes.insert(Cause::UnownedFile { path: path.clone() });
        }
        for dir in found {
            owners.insert(dir.clone());
            entries
                .entry(dir.clone())
                .or_default()
                .insert(Reason::Owner { file: path.clone() });
        }
    }

    for state in &states {
        let mut dependents: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (consumer, dependencies) in &state.edges {
            for dependency in dependencies {
                dependents.entry(dependency).or_default().insert(consumer);
            }
        }
        for (consumer, dependency) in &extra {
            dependents.entry(dependency).or_default().insert(consumer);
        }
        let mut seen: BTreeSet<&str> = owners.iter().map(String::as_str).collect();
        let mut queue: Vec<&str> = seen.iter().copied().collect();
        while let Some(current) = queue.pop() {
            for &consumer in dependents.get(current).into_iter().flatten() {
                if seen.insert(consumer) {
                    entries
                        .entry(consumer.to_owned())
                        .or_default()
                        .insert(Reason::Dependent {
                            on: current.to_owned(),
                        });
                    queue.push(consumer);
                }
            }
        }
    }

    if causes.is_empty() {
        let removed = entries
            .keys()
            .filter(|dir| !at_head.contains(*dir))
            .cloned()
            .collect();
        entries.retain(|dir, _| at_head.contains(dir));
        Pick::Some { entries, removed }
    } else {
        let removed = all.difference(&at_head).cloned().collect();
        Pick::All {
            causes: causes.into_iter().collect(),
            known: all,
            removed,
        }
    }
}

fn dirs_named(states: &[State], name: &str) -> BTreeSet<String> {
    states
        .iter()
        .flat_map(|state| state.packages.values())
        .filter(|package| package.name == name)
        .map(|package| package.dir.clone())
        .collect()
}

pub fn packages(root: &Path) -> BTreeSet<String> {
    let real_root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    load(root, &real_root, Side::Head)
        .packages
        .into_keys()
        .collect()
}

pub fn with_dependencies(
    root: &Path,
    dirs: &BTreeSet<String>,
) -> Result<BTreeSet<String>, Option<Cause>> {
    let real_root = root.canonicalize().map_err(|_| None)?;
    let state = load(root, &real_root, Side::Head);
    if let Some(cause) = state.problems.into_iter().next() {
        return Err(Some(cause));
    }
    let mut found = BTreeSet::new();
    let mut queue: Vec<&str> = dirs.iter().map(String::as_str).collect();
    while let Some(dir) = queue.pop() {
        if !state.packages.contains_key(dir) {
            return Err(None);
        }
        if found.insert(dir.to_owned()) {
            queue.extend(
                state
                    .edges
                    .get(dir)
                    .into_iter()
                    .flatten()
                    .map(String::as_str),
            );
        }
    }
    Ok(found)
}

pub fn owner<'a>(dirs: impl Iterator<Item = &'a String>, path: &str) -> Option<&'a String> {
    let clean = path.strip_prefix("./").unwrap_or(path);
    let parts: Vec<&str> = clean.split('/').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || *part == "." || *part == "..")
    {
        return None;
    }
    dirs.filter(|dir| {
        let dir_parts: Vec<&str> = dir.split('/').collect();
        parts.len() >= dir_parts.len() && parts[..dir_parts.len()] == dir_parts[..]
    })
    .max_by_key(|dir| dir.len())
}

fn read_json(root: &Path, relative: &str) -> Option<Value> {
    let bytes = crate::git::read_project_file(root, relative)?;
    serde_json::from_str(&String::from_utf8(bytes).ok()?).ok()
}

fn unreadable(side: Side, path: &str) -> Cause {
    Cause::UnreadableManifest {
        side,
        path: path.to_owned(),
    }
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

fn load(root: &Path, real_root: &Path, side: Side) -> State {
    let mut state = State {
        packages: BTreeMap::new(),
        edges: BTreeMap::new(),
        problems: Vec::new(),
    };
    let Some(manifest) = read_json(root, "package.json") else {
        state.problems.push(unreadable(side, "package.json"));
        return state;
    };
    let Some(patterns) = workspace_patterns(&manifest) else {
        state.problems.push(unreadable(side, "package.json"));
        return state;
    };

    let mut dirs: BTreeSet<String> = BTreeSet::new();
    for pattern in patterns {
        match expand(root, &pattern) {
            Ok(found) => dirs.extend(found),
            Err(Failure::Pattern) => state
                .problems
                .push(Cause::UnsupportedWorkspacePattern { side, pattern }),
            Err(Failure::Folder(path)) => {
                state.problems.push(Cause::UnreadableFolder { side, path })
            }
        }
    }

    let mut dependencies: BTreeMap<String, Vec<Dependency>> = BTreeMap::new();
    let mut by_name: BTreeMap<String, String> = BTreeMap::new();
    for dir in dirs {
        let manifest_path = join(&dir, "package.json");
        let (name, deps) = match manifest_dependencies(root, &dir) {
            Some((Some(name), deps)) => (name, deps),
            _ => {
                state.problems.push(unreadable(side, &manifest_path));
                (dir.clone(), Vec::new())
            }
        };
        if by_name.insert(name.clone(), dir.clone()).is_some() {
            state.problems.push(Cause::DuplicateName {
                side,
                name: name.clone(),
            });
        }
        dependencies.insert(dir.clone(), deps);
        state.packages.insert(dir.clone(), Package { dir, name });
    }

    let forced = forced_targets(root, real_root, &manifest, &dependencies, &by_name);
    for (dir, deps) in dependencies {
        let mut targets = forced.clone();
        for dependency in deps {
            let named = by_name.get(&dependency.name);
            targets.extend(named.cloned());
            let is_own = |name: &str| name == dependency.name;
            let specs = match catalog_values(&manifest, &dependency.spec, is_own) {
                Some(values) => values.into_iter().map(|value| ("", value)).collect(),
                None => vec![(dir.as_str(), dependency.spec.as_str())],
            };
            let mut unmapped = false;
            for (from, spec) in specs {
                let alias = alias_in_spec(spec).and_then(|name| by_name.get(name));
                targets.extend(alias.cloned());
                unmapped |= match path_in_spec(spec) {
                    Some(rest) => {
                        let is_allowed =
                            !rest.starts_with('/') || side == Side::Head && !spec.starts_with('/');
                        let target = is_allowed
                            .then(|| map_path(root, real_root, from, rest))
                            .flatten()
                            .filter(|to| state.packages.contains_key(to));
                        targets.extend(target.iter().cloned());
                        target.is_none()
                    }
                    None => named.or(alias).is_none() && spec.starts_with("workspace:"),
                };
            }
            if unmapped {
                state.problems.push(Cause::UnknownWorkspaceDependency {
                    side,
                    package: dir.clone(),
                    dependency: dependency.name,
                });
            }
        }
        state.edges.insert(dir, targets);
    }
    state
}

struct Dependency {
    name: String,
    spec: String,
}

fn manifest_dependencies(root: &Path, dir: &str) -> Option<(Option<String>, Vec<Dependency>)> {
    let manifest = read_json(root, &join(dir, "package.json"))?;
    let mut deps = Vec::new();
    let name = manifest
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_owned);
    collect_deps(&manifest, &mut deps).then_some((name, deps))
}

fn alias_in_spec(spec: &str) -> Option<&str> {
    let spec = spec.trim();
    let npm = spec.strip_prefix("npm:");
    let text = npm.or_else(|| spec.strip_prefix("workspace:"))?;
    match text
        .char_indices()
        .skip(1)
        .find(|(_, letter)| *letter == '@')
    {
        Some((end, _)) => text.get(..end),
        None => npm,
    }
}

fn texts(table: Option<&Value>) -> impl Iterator<Item = (&str, &str)> {
    let entries = table.and_then(Value::as_object).into_iter().flatten();
    entries.filter_map(|(name, value)| Some((name.as_str(), value.as_str()?)))
}

fn catalog_values<'a>(
    root: &'a Value,
    spec: &str,
    is_wanted: impl Fn(&str) -> bool,
) -> Option<Vec<&'a str>> {
    let name = spec.trim().strip_prefix("catalog:")?.trim();
    let place = root
        .get("workspaces")
        .filter(|held| held.get("catalog").or(held.get("catalogs")).is_some())
        .unwrap_or(root);
    let named = |name| place.get("catalogs").and_then(|tables| tables.get(name));
    let tables = match name {
        "" | "default" => vec![place.get("catalog"), named(""), named("default")],
        _ => vec![named(name)],
    };
    let entries = tables.into_iter().flat_map(texts);
    Some(
        entries
            .filter(|(name, _)| is_wanted(name))
            .map(|(_, value)| value.trim_start())
            .collect(),
    )
}

fn forced_entries<'a>(parent: &'a str, table: &'a Value, found: &mut Vec<(&'a str, &'a str)>) {
    for (key, value) in table.as_object().into_iter().flatten() {
        let key = if key == "." { parent } else { key };
        match value {
            Value::String(text) => found.push((key, text)),
            _ => forced_entries(key, value, found),
        }
    }
}

fn is_key_of(key: &str, name: &str) -> bool {
    key.match_indices(name).any(|(at, _)| {
        let before = key.get(..at).unwrap_or(key).trim_end();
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

fn forced_targets(
    root: &Path,
    real_root: &Path,
    manifest: &Value,
    dependencies: &BTreeMap<String, Vec<Dependency>>,
    by_name: &BTreeMap<String, String>,
) -> BTreeSet<String> {
    let mut entries = Vec::new();
    for field in ["overrides", "resolutions"] {
        if let Some(table) = manifest.get(field) {
            forced_entries("", table, &mut entries);
        }
    }
    let mut own = Vec::new();
    collect_deps(manifest, &mut own);
    let mut found = BTreeSet::new();
    for (key, value) in entries {
        let keyed = by_name.iter().filter(|(name, _)| is_key_of(key, name));
        found.extend(keyed.map(|(_, dir)| dir.clone()));
        let specs = match value.trim().strip_prefix('$') {
            Some(name) => own
                .iter()
                .chain(dependencies.values().flatten())
                .filter(|dependency| dependency.name == name)
                .map(|dependency| dependency.spec.as_str())
                .collect(),
            None => vec![value],
        };
        for spec in specs {
            let is_own = |name: &str| is_key_of(key, name);
            for value in catalog_values(manifest, spec, is_own).unwrap_or_else(|| vec![spec]) {
                found.extend(
                    alias_in_spec(value)
                        .and_then(|name| by_name.get(name))
                        .cloned(),
                );
                let places = root_places(root, real_root, value);
                let is_near = |dir: &&String| {
                    places
                        .iter()
                        .any(|place| place.starts_with(dir) || Path::new(dir).starts_with(place))
                };
                found.extend(by_name.values().filter(is_near).cloned());
            }
        }
    }
    found
}

fn root_places(root: &Path, real_root: &Path, value: &str) -> Vec<PathBuf> {
    let text = value.trim().replace('\\', "/");
    let Some(rest) = text
        .strip_prefix("workspace:")
        .or_else(|| path_in_spec(&text))
    else {
        return Vec::new();
    };
    let inside = Path::new(rest).strip_prefix(real_root).ok();
    let as_text = impact::local(Path::new(""), inside.and_then(Path::to_str).unwrap_or(rest));
    let real = map_path(root, real_root, "", rest);
    as_text.into_iter().chain(real).map(PathBuf::from).collect()
}

fn path_in_spec(spec: &str) -> Option<&str> {
    let is_path = |text: &&str| text.starts_with(['.', '/']) || text.starts_with(HOME);
    match spec.strip_prefix("workspace:") {
        Some(rest) => Some(rest).filter(is_path),
        None => spec
            .strip_prefix("file:")
            .or_else(|| spec.strip_prefix("link:"))
            .or_else(|| Some(spec).filter(is_path)),
    }
}

const HOME: &str = "~/";

fn map_path(root: &Path, real_root: &Path, from: &str, rest: &str) -> Option<String> {
    if rest.starts_with(HOME) {
        return None;
    }
    let (target, base) = if rest.starts_with('/') {
        (PathBuf::from(rest), real_root.to_owned())
    } else {
        (root.join(from).join(rest), root.canonicalize().ok()?)
    };
    let resolved = target.canonicalize().ok()?;
    let parts: Vec<String> = resolved
        .strip_prefix(&base)
        .ok()?
        .components()
        .map(|part| part.as_os_str().to_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn workspace_patterns(manifest: &Value) -> Option<Vec<String>> {
    let list = match manifest.get("workspaces") {
        None => return Some(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(Value::Object(object)) => object.get("packages")?.as_array()?,
        Some(_) => return None,
    };
    list.iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect()
}

const DEPENDENCY_SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

fn collect_deps(manifest: &Value, out: &mut Vec<Dependency>) -> bool {
    for section in DEPENDENCY_SECTIONS {
        match manifest.get(section) {
            None => {}
            Some(Value::Object(object)) => {
                for (name, version) in object {
                    match version.as_str() {
                        Some(text) => out.push(Dependency {
                            name: name.clone(),
                            spec: text.trim_start().to_owned(),
                        }),
                        None => return false,
                    }
                }
            }
            Some(_) => return false,
        }
    }
    true
}

enum Failure {
    Pattern,
    Folder(String),
}

fn expand(root: &Path, pattern: &str) -> Result<Vec<String>, Failure> {
    let trimmed = pattern.trim_start_matches("./").trim_end_matches('/');
    let segments: Vec<&str> = trimmed.split('/').collect();
    let supported = segments.iter().all(|segment| {
        !segment.is_empty()
            && *segment != "."
            && *segment != ".."
            && *segment != "node_modules"
            && (*segment == "*"
                || *segment == "**"
                || !segment.contains(['*', '?', '[', ']', '{', '}', '(', ')', '!', '|', '\\']))
    });
    if !supported {
        return Err(Failure::Pattern);
    }
    let mut dirs = BTreeSet::from([String::new()]);
    for segment in segments {
        let mut next = BTreeSet::new();
        for dir in &dirs {
            match segment {
                "*" => next.extend(subdirs(root, dir)?),
                "**" => descend(root, dir, &mut next)?,
                literal => match fs::symlink_metadata(root.join(dir).join(literal)) {
                    Ok(found) if found.is_dir() => {
                        next.insert(join(dir, literal));
                    }
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        return Err(Failure::Folder(join(dir, literal)));
                    }
                    _ => {}
                },
            }
        }
        dirs = next;
    }
    let mut found = Vec::new();
    for dir in dirs.into_iter().filter(|dir| !dir.is_empty()) {
        match fs::symlink_metadata(root.join(&dir).join("package.json")) {
            Ok(manifest) if manifest.is_file() => found.push(dir),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(Failure::Folder(dir)),
        }
    }
    Ok(found)
}

fn subdirs(root: &Path, dir: &str) -> Result<Vec<String>, Failure> {
    let failed = || Failure::Folder(dir.to_owned());
    let mut found = Vec::new();
    for entry in fs::read_dir(root.join(dir)).map_err(|_| failed())? {
        let entry = entry.map_err(|_| failed())?;
        let name = entry.file_name().into_string().map_err(|name| {
            Failure::Folder(join(
                dir,
                &name.as_encoded_bytes().escape_ascii().to_string(),
            ))
        })?;
        if entry.file_type().map_err(|_| failed())?.is_dir()
            && name != "node_modules"
            && !name.starts_with('.')
        {
            found.push(join(dir, &name));
        }
    }
    Ok(found)
}

fn descend(root: &Path, dir: &str, found: &mut BTreeSet<String>) -> Result<(), Failure> {
    if found.insert(dir.to_owned()) {
        for child in subdirs(root, dir)? {
            descend(root, &child, found)?;
        }
    }
    Ok(())
}
