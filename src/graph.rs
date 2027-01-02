mod by_path;
mod closure;
mod directives;
mod forced;
mod impact;
mod installed;
mod loaders;
mod played;
use crate::project::Project;
pub(crate) use by_path::{ByPath, Names, Texts, by_path, parted, quoted};
pub(crate) use closure::{closure, is_built_in};
pub(crate) use directives::{always as dart_imports, head as dart_head, test_on};
pub(crate) use impact::{
    Edges, Resolver, dart_uris, impact, imports_file, literal, local, named_by, named_edges,
    passes_names_on, relative, script_edges, script_grammar, script_imports_of, script_spec, visit,
    walk,
};
use installed::Lock;
pub(crate) use played::{names, names_playwright, played};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The folder of the package of a project that has no `workspaces` field: its root.
pub const ONE_PACKAGE: &str = "";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Base,
    Head,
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
    OldLock {
        path: String,
    },
    /// The bun.lock of a folder of `packages` does not match its package.json, or cannot be read.
    SeparateLock {
        folder: String,
    },
    LinkedPackage {
        path: String,
    },
    /// The project changed between one package and workspaces, so an owner at the base says nothing about the head.
    OtherShape,
    /// The project root is no JavaScript package, so no package owns a file.
    NoPackage,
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
        entries: BTreeSet<String>,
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
            Pick::Some { entries, .. } => entries.iter().map(String::as_str).collect(),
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

struct State {
    packages: BTreeSet<String>,
    edges: BTreeMap<String, BTreeSet<String>>,
    problems: Vec<Cause>,
    names: Option<BTreeSet<String>>,
}

/// The names under which a package or the root takes another package of the project. None when a package from outside can lead to one.
pub(crate) type OwnNames = Option<BTreeSet<String>>;

pub fn pick(base: &Path, head: &Path, changed: &[String]) -> Pick {
    let listed = separate(head);
    pick_with(base, head, changed, Vec::new(), ByPath::new(), &listed).0
}

pub(crate) fn pick_with(
    base: &Path,
    head: &Path,
    changed: &[String],
    forced: Vec<Cause>,
    by_path: ByPath,
    listed: &BTreeSet<String>,
) -> (Pick, OwnNames) {
    let real_root = head.canonicalize().unwrap_or_else(|_| head.to_owned());
    let lock = installed::lock(head);
    let mut states = [
        load(base, &real_root, Side::Base, lock.as_ref(), listed),
        load(head, &real_root, Side::Head, lock.as_ref(), listed),
    ];
    let unmatched = listed_locks(head, listed, &mut states);
    let names = states[1].names.clone();
    let mut causes: BTreeSet<Cause> = states
        .iter()
        .flat_map(|state| state.problems.iter().cloned())
        .chain(forced)
        .chain(unmatched)
        .collect();
    let all: BTreeSet<String> = states
        .iter()
        .flat_map(|state| state.packages.iter().cloned())
        .collect();
    let at_head: BTreeSet<String> = states[1].packages.clone();
    let [was_one, is_one] = states
        .each_ref()
        .map(|state| state.packages.contains(ONE_PACKAGE));
    if was_one != is_one || separate(base) != *listed {
        causes.insert(Cause::OtherShape);
    }

    let mut entries: BTreeSet<String> = BTreeSet::new();
    let mut owners: BTreeSet<String> = BTreeSet::new();
    for path in changed {
        let found: BTreeSet<&String> = states
            .iter()
            .filter_map(|state| owner(state.packages.iter(), path))
            .collect();
        if found.is_empty() {
            causes.insert(Cause::UnownedFile { path: path.clone() });
        }
        for dir in found {
            owners.insert(dir.clone());
            entries.insert(dir.clone());
        }
    }

    for state in &states {
        let mut dependents: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (consumer, dependencies) in &state.edges {
            for dependency in dependencies {
                dependents.entry(dependency).or_default().insert(consumer);
            }
        }
        for (consumer, dependency) in &by_path {
            dependents.entry(dependency).or_default().insert(consumer);
        }
        let mut seen: BTreeSet<&str> = owners.iter().map(String::as_str).collect();
        let mut queue: Vec<&str> = seen.iter().copied().collect();
        while let Some(current) = queue.pop() {
            for &consumer in dependents.get(current).into_iter().flatten() {
                if seen.insert(consumer) {
                    entries.insert(consumer.to_owned());
                    queue.push(consumer);
                }
            }
        }
    }

    let pick = if causes.is_empty() {
        let removed = entries
            .iter()
            .filter(|dir| !at_head.contains(*dir))
            .cloned()
            .collect();
        entries.retain(|dir| at_head.contains(dir));
        Pick::Some { entries, removed }
    } else {
        let removed = all.difference(&at_head).cloned().collect();
        Pick::All {
            causes: causes.into_iter().collect(),
            known: all,
            removed,
        }
    };
    (pick, names)
}

pub fn packages(root: &Path) -> BTreeSet<String> {
    packages_of(root, &separate(root))
}

pub(crate) fn packages_of(root: &Path, listed: &BTreeSet<String>) -> BTreeSet<String> {
    let real_root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let lock = Lock::default();
    load(root, &real_root, Side::Head, Some(&lock), listed).packages
}

/// The list `packages` of hard-eng.json. A file that cannot be read lists none, and `work::load` refuses it.
type Stamp = (PathBuf, Option<std::time::SystemTime>, u64);

static SEPARATE: std::sync::Mutex<BTreeMap<Stamp, BTreeSet<String>>> =
    std::sync::Mutex::new(BTreeMap::new());

/// The file as it stands now, so a list read before a change of it is not taken.
fn stamp(root: &Path) -> Stamp {
    let file = root.join(crate::project::FILE);
    let meta = fs::metadata(&file).ok();
    let changed = meta.as_ref().and_then(|meta| meta.modified().ok());
    (file, changed, meta.map_or(0, |meta| meta.len()))
}

/// The list is read once for each state of hard-eng.json in a run, because many parts ask for it.
pub(crate) fn separate(root: &Path) -> BTreeSet<String> {
    let mut read = SEPARATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let listed = read.entry(stamp(root)).or_insert_with(|| {
        let project = Project::optional(root).ok().flatten();
        project
            .into_iter()
            .flat_map(|project| project.packages)
            .collect()
    });
    listed.clone()
}

/// The list that a caller read itself, kept for the others.
pub(crate) fn keep_separate(root: &Path, listed: &BTreeSet<String>) {
    let mut read = SEPARATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    read.insert(stamp(root), listed.clone());
}

/// Judges the lock of each folder of `packages` and adds the folders that its packages come from by a path.
/// Only a caller with the real root lock asks, because a lock can be big.
/// Whether the bun.lock of a folder of `packages` reads and matches its package.json.
pub(crate) fn lock_matches(root: &Path, folder: &str) -> bool {
    let manifest = read_json(root, &join(folder, "package.json"));
    let lock = installed::lock(&root.join(folder));
    manifest
        .zip(lock)
        .is_some_and(|(manifest, lock)| lock.differs(&[("", &manifest)]).is_none())
}

fn listed_locks(root: &Path, listed: &BTreeSet<String>, states: &mut [State]) -> Vec<Cause> {
    let real_root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let head = states.last().map(|state| state.packages.clone());
    let mut causes = Vec::new();
    for folder in listed.intersection(&head.unwrap_or_default()) {
        let manifest = read_json(root, &join(folder, "package.json"));
        let lock = installed::lock(&root.join(folder));
        let held = manifest
            .zip(lock)
            .filter(|(manifest, lock)| lock.differs(&[("", manifest)]).is_none());
        let Some((_, lock)) = held else {
            causes.push(Cause::SeparateLock {
                folder: folder.clone(),
            });
            continue;
        };
        let paths = lock.placed.iter().filter_map(|one| path_in_spec(&one.spec));
        let dirs: Vec<String> = paths
            .filter_map(|rest| map_path(root, &real_root, folder, rest))
            .collect();
        for state in states.iter_mut() {
            let owners = dirs
                .iter()
                .filter_map(|dir| owner(state.packages.iter(), dir));
            let owners: Vec<String> = owners.cloned().collect();
            if let Some(edges) = state.edges.get_mut(folder) {
                edges.extend(owners);
            }
        }
    }
    causes
}

pub fn with_dependencies(
    root: &Path,
    dirs: &BTreeSet<String>,
) -> Result<BTreeSet<String>, Option<Cause>> {
    with_listed(root, &separate(root), dirs)
}

pub(crate) fn with_listed(
    root: &Path,
    listed: &BTreeSet<String>,
    dirs: &BTreeSet<String>,
) -> Result<BTreeSet<String>, Option<Cause>> {
    let real_root = root.canonicalize().map_err(|_| None)?;
    let lock = installed::lock(root);
    let mut state = load(root, &real_root, Side::Head, lock.as_ref(), listed);
    let unmatched = listed_locks(root, listed, std::slice::from_mut(&mut state));
    if let Some(cause) = state.problems.into_iter().chain(unmatched).next() {
        return Err(Some(cause));
    }
    let mut found = BTreeSet::new();
    let mut queue: Vec<&str> = dirs.iter().map(String::as_str).collect();
    while let Some(dir) = queue.pop() {
        if !state.packages.contains(dir) {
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
        if dir.as_str() == ONE_PACKAGE {
            return true;
        }
        let dir_parts: Vec<&str> = dir.split('/').collect();
        parts.len() >= dir_parts.len() && parts[..dir_parts.len()] == dir_parts[..]
    })
    .max_by_key(|dir| dir.len())
}

pub(crate) fn shown(dir: &str) -> &str {
    if dir.is_empty() {
        "the project root"
    } else {
        dir
    }
}

fn read_json(root: &Path, relative: &str) -> Option<Value> {
    serde_json::from_str(&crate::git::project_text(root, relative)?).ok()
}

fn unreadable(side: Side, path: &str) -> Cause {
    Cause::UnreadableManifest {
        side,
        path: path.to_owned(),
    }
}

pub(crate) fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

pub(crate) fn below<'a>(folder: &str, path: &'a str) -> Option<&'a str> {
    if folder.is_empty() {
        return Some(path);
    }
    path.strip_prefix(folder)?.strip_prefix('/')
}

pub(crate) fn within<'a>(folder: &str, path: &'a str) -> Option<&'a str> {
    if folder.is_empty() {
        return Some(path);
    }
    let rest = path.strip_prefix(folder)?;
    rest.strip_prefix('/').or(rest.is_empty().then_some(rest))
}

pub(crate) fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

pub(crate) fn stem(file: &str) -> &str {
    let name = crate::work::base_name(file);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

fn load(
    root: &Path,
    real_root: &Path,
    side: Side,
    lock: Option<&Lock>,
    separate: &BTreeSet<String>,
) -> State {
    let mut state = State {
        packages: BTreeSet::new(),
        edges: BTreeMap::new(),
        problems: Vec::new(),
        names: None,
    };
    let Some(manifest) = read_json(root, "package.json").filter(Value::is_object) else {
        state.problems.push(unreadable(side, "package.json"));
        return state;
    };
    let Some(patterns) = workspace_patterns(&manifest) else {
        state.problems.push(unreadable(side, "package.json"));
        return state;
    };

    let mut dirs: BTreeSet<String> = BTreeSet::new();
    if manifest.get("workspaces").is_none() {
        dirs.insert(ONE_PACKAGE.to_owned());
        let is_there = |dir: &&String| root.join(dir).join("package.json").is_file();
        dirs.extend(separate.iter().filter(is_there).cloned());
    }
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

    let mut manifests: BTreeMap<String, Value> = BTreeMap::new();
    let mut dependencies: BTreeMap<String, Vec<Dependency>> = BTreeMap::new();
    let mut by_name: BTreeMap<String, String> = BTreeMap::new();
    for dir in dirs {
        let manifest_path = join(&dir, "package.json");
        let held = read_json(root, &manifest_path);
        let (name, deps) = match held.as_ref().and_then(stated) {
            Some((Some(name), deps)) => (name, deps),
            Some((None, deps)) if dir == ONE_PACKAGE || separate.contains(&dir) => {
                (dir.clone(), deps)
            }
            _ => {
                state.problems.push(unreadable(side, &manifest_path));
                (dir.clone(), Vec::new())
            }
        };
        // A folder with an install of its own is taken by its path only, so it may share a name.
        if !separate.contains(&dir) && by_name.insert(name.clone(), dir.clone()).is_some() {
            state.problems.push(Cause::DuplicateName { side, name });
        }
        dependencies.insert(dir.clone(), deps);
        manifests.extend(held.map(|held| (dir.clone(), held)));
        state.packages.insert(dir);
    }

    let reader = forced::Reader {
        root,
        real_root,
        side,
        manifest: &manifest,
        dependencies: &dependencies,
        by_name: &by_name,
    };
    let mut forced = reader.forced();
    let mut names = reader.is_apart(&forced, lock).then(|| reader.root_names());
    forced.extend(reader.reached(lock));
    let is_read = state.problems.is_empty();
    for (dir, deps) in &dependencies {
        // An override and the lock of the root do not reach a folder with an install of its own.
        let mut targets = if separate.contains(dir) {
            BTreeSet::new()
        } else {
            forced.clone()
        };
        for dependency in deps {
            let (links, is_unmapped) = reader.links(dir, dependency);
            if !links.is_empty() || is_unmapped {
                names.iter_mut().for_each(|names| {
                    names.insert(dependency.name.clone());
                });
            }
            targets.extend(links);
            if is_unmapped {
                state.problems.push(Cause::UnknownWorkspaceDependency {
                    side,
                    package: dir.clone(),
                    dependency: dependency.name.clone(),
                });
            }
        }
        state.edges.insert(dir.clone(), targets);
    }
    state.names = names;
    if side == Side::Head && is_read {
        let own = manifests
            .iter()
            .filter(|(dir, _)| !separate.contains(*dir))
            .map(|(dir, held)| (dir.as_str(), held));
        let every: Vec<_> = [("", &manifest)].into_iter().chain(own).collect();
        let dir = lock.and_then(|lock| lock.differs(&every));
        state.problems.extend(dir.map(|dir| {
            let real = root.join(&dir).canonicalize();
            if real.is_ok_and(|real| real != real_root.join(&dir)) {
                return Cause::LinkedPackage { path: dir };
            }
            let path = join(&dir, "package.json");
            Cause::OldLock { path }
        }));
    }
    state
}

/// Whether the text of a lock can be read and says what each of these package files says.
pub(crate) fn lock_says(text: &str, manifests: &[(&str, &Value)]) -> bool {
    installed::of_text(text).is_some_and(|lock| lock.differs(manifests).is_none())
}

struct Dependency {
    name: String,
    spec: String,
}

/// The names of the packages that the manifest of a folder asks for.
pub(crate) fn dependencies(root: &Path, dir: &str) -> Vec<String> {
    let stated = manifest_dependencies(root, dir);
    let all = stated.into_iter().flat_map(|(_, all)| all);
    all.map(|one| one.name).collect()
}

fn manifest_dependencies(root: &Path, dir: &str) -> Option<(Option<String>, Vec<Dependency>)> {
    stated(&read_json(root, &join(dir, "package.json"))?)
}

fn stated(manifest: &Value) -> Option<(Option<String>, Vec<Dependency>)> {
    let mut deps = Vec::new();
    let name = manifest
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_owned);
    collect_deps(manifest, &mut deps).then_some((name, deps))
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

fn texts(table: Option<&Value>) -> impl Iterator<Item = (&str, Option<&str>)> {
    let entries = table.and_then(Value::as_object).into_iter().flatten();
    entries.map(|(name, value)| (name.as_str(), value.as_str()))
}

fn catalog_tables<'a>(root: &'a Value, spec: &str) -> Option<Vec<Option<&'a Value>>> {
    let name = spec.trim().strip_prefix("catalog:")?.trim();
    let place = root
        .get("workspaces")
        .filter(|held| held.get("catalog").or(held.get("catalogs")).is_some())
        .unwrap_or(root);
    let named = |name| place.get("catalogs").and_then(|tables| tables.get(name));
    Some(match name {
        "" | "default" => vec![place.get("catalog"), named(""), named("default")],
        _ => vec![named(name)],
    })
}

fn catalog_values<'a>(
    root: &'a Value,
    spec: &str,
    is_wanted: impl Fn(&str) -> bool,
) -> Option<Vec<&'a str>> {
    let entries = catalog_tables(root, spec)?.into_iter().flat_map(texts);
    Some(
        entries
            .filter(|(name, _)| is_wanted(name))
            .filter_map(|(_, value)| value.map(str::trim_start))
            .collect(),
    )
}

fn path_in_spec(spec: &str) -> Option<&str> {
    let is_path = |text: &&str| text.starts_with(['.', '/']) || text.starts_with(HOME);
    match spec.strip_prefix("workspace:") {
        Some(rest) => Some(rest).filter(is_path),
        None => spec
            .strip_prefix("file:")
            .or_else(|| spec.strip_prefix("link:"))
            .or_else(|| Some(spec).filter(|text| is_path(text) || is_archive(text))),
    }
}

fn is_archive(spec: &str) -> bool {
    let text = spec.trim_end();
    !text.contains(':') && [".tgz", ".tar.gz"].iter().any(|end| text.ends_with(end))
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

pub(crate) const DEPENDENCY_SECTIONS: [&str; 4] = [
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
    out.extend(optional_peers(manifest).map(|name| Dependency {
        name: name.clone(),
        spec: "*".to_owned(),
    }));
    true
}

fn optional_peers(manifest: &Value) -> impl Iterator<Item = &String> {
    let peers = manifest.get("peerDependencies");
    let meta = manifest
        .get("peerDependenciesMeta")
        .and_then(Value::as_object);
    meta.into_iter()
        .flatten()
        .filter(|(_, one)| one.get("optional") == Some(&Value::Bool(true)))
        .map(|(name, _)| name)
        .filter(move |name| peers.and_then(|peers| peers.get(name)).is_none())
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
