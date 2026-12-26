//! Which packages of the project a package uses, by its manifest, its imports and the packages outside.

use super::{Files, is_dart, is_in, manifest, owner};
use crate::analyzer;
use crate::git;
use crate::graph;
use crate::work::CheckError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use yaml_serde::Value;

type Dirs = BTreeSet<String>;

/// The folders of the project behind each package name, also behind a package outside that needs one of them.
#[derive(Default)]
pub(super) struct Names {
    own: BTreeMap<String, Dirs>,
    outer: BTreeMap<String, Dirs>,
}

fn needs(folder: &Path) -> Vec<String> {
    let spec = std::fs::read(folder.join(super::PUBSPEC)).ok();
    let spec = spec.and_then(|bytes| yaml_serde::from_slice::<Value>(&bytes).ok());
    let section = spec.as_ref().and_then(|spec| spec.get("dependencies"));
    let keys = section
        .and_then(Value::as_mapping)
        .into_iter()
        .flat_map(|all| all.keys());
    keys.filter_map(|key| key.as_str().map(str::to_owned))
        .collect()
}

/// The packages outside the project of each list that a package of it uses.
fn outside(root: &Path, packages: &Dirs) -> BTreeMap<String, BTreeSet<PathBuf>> {
    let holders = packages.iter().filter_map(|dir| {
        let mut above = Path::new(dir).ancestors();
        above.find(|dir| root.join(dir).join(analyzer::CONFIG).is_file())
    });
    let mut found: BTreeMap<String, BTreeSet<PathBuf>> = BTreeMap::new();
    for holder in holders.collect::<BTreeSet<_>>() {
        for (name, folder) in analyzer::outside_packages(&root.join(holder)) {
            found.entry(name).or_default().insert(folder);
        }
    }
    found
}

impl Names {
    pub(super) fn read(root: &Path, packages: &Dirs, own: BTreeMap<String, Dirs>) -> Self {
        let outside = outside(root, packages);
        let mut users: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (name, folders) in &outside {
            for need in folders.iter().flat_map(|folder| needs(folder)) {
                users.entry(need).or_default().insert(name.clone());
            }
        }
        let mut outer: BTreeMap<String, Dirs> = BTreeMap::new();
        for (name, dirs) in &own {
            let mut pending = vec![name];
            let mut seen = BTreeSet::new();
            while let Some(name) = pending.pop() {
                for user in users.get(name).into_iter().flatten() {
                    if seen.insert(user) {
                        let known = outer.entry(user.clone()).or_default();
                        known.extend(dirs.iter().cloned());
                        pending.push(user);
                    }
                }
            }
        }
        Self { own, outer }
    }

    fn of(&self, name: &str) -> impl Iterator<Item = &String> {
        let all = [self.own.get(name), self.outer.get(name)];
        all.into_iter().flatten().flatten()
    }

    /// The other packages with the name of this one.
    pub(super) fn beside(&self, dir: &str) -> impl Iterator<Item = &String> {
        let mut own = self.own.values();
        let twins = own.find(|dirs| dirs.contains(dir)).into_iter().flatten();
        twins.filter(move |other| *other != dir)
    }

    /// The one folder behind each name, or none when two packages share one or a package has none.
    pub(super) fn single(&self, packages: &Dirs) -> Option<&BTreeMap<String, Dirs>> {
        (self.own.len() == packages.len())
            .then(|| self.every(packages))
            .flatten()
    }

    /// The folders behind each name, or none when a package has no name.
    pub(super) fn every(&self, packages: &Dirs) -> Option<&BTreeMap<String, Dirs>> {
        let named: usize = self.own.values().map(BTreeSet::len).sum();
        (named == packages.len()).then_some(&self.own)
    }

    /// True for a package outside the project that uses one of the project.
    pub(super) fn leads_back(&self, name: &str) -> bool {
        self.outer.contains_key(name)
    }
}

/// True when a text can lead out of the package of the file. It spares most files the reader of directives.
fn can_lead_out(source: &str, names: &Names, dir: &str, file: &str) -> bool {
    let rest = |at: usize, text: &str| source.get(at + text.len()..).unwrap_or_default();
    let is_other = |(at, text): (usize, &str)| {
        let name = rest(at, text).split(['/', '\'', '"']).next();
        let name = name.unwrap_or_default();
        name.is_empty() || names.of(name).any(|other| other != dir)
    };
    let depth = file
        .strip_prefix(dir)
        .unwrap_or(file)
        .trim_start_matches('/');
    let depth = depth.matches('/').count();
    let is_above = |(at, _): (usize, &str)| {
        let mut rest = source.get(at..).unwrap_or_default();
        let mut count = 0;
        while let Some(next) = rest.strip_prefix("../") {
            (rest, count) = (next, count + 1);
        }
        count > depth
    };
    source.match_indices("package:").any(is_other) || source.match_indices("../").any(is_above)
}

/// The packages that a Dart file names, or none when its imports cannot be read.
fn named(
    files: &Files<'_>,
    packages: &Dirs,
    names: &Names,
    (dir, file): (&str, &str),
) -> Option<Dirs> {
    let bytes = git::read_project_file(files.root, file)?;
    let source = String::from_utf8(bytes).ok()?;
    if !can_lead_out(&source, names, dir, file) {
        return Some(Dirs::new());
    }
    let uris = graph::dart_head(&source).or_else(|| graph::dart_uris(&source))?;
    let mut found = Dirs::new();
    for uri in uris {
        if let Some(rest) = uri.strip_prefix("package:") {
            let name = rest.split('/').next().unwrap_or(rest);
            found.extend(names.of(name).cloned());
        } else if uri.starts_with("../") {
            let path = graph::local(Path::new(file).parent()?, &uri);
            found.extend(path.and_then(|path| owner(packages, &path).cloned()));
        }
    }
    Some(found)
}

/// The packages of the project by their name, with what the manifest of each one needs.
#[derive(Default)]
pub(super) struct Manifests {
    pub(super) names: Arc<Names>,
    needs: BTreeMap<String, BTreeSet<String>>,
}

impl Manifests {
    pub(super) fn read(root: &Path, packages: &Dirs) -> Result<Self, CheckError> {
        let mut own: BTreeMap<String, Dirs> = BTreeMap::new();
        let mut all = BTreeMap::new();
        for dir in packages {
            let (name, needs) = manifest(root, dir)?;
            if let Some(name) = name {
                own.entry(name).or_default().insert(dir.clone());
            }
            all.insert(dir.clone(), needs);
        }
        Ok(Self {
            names: Arc::new(Names::read(root, packages, own)),
            needs: all,
        })
    }

    /// Adds each package that uses a found one. In a workspace an import needs no word in a manifest, so the files are read too.
    pub(super) fn add_users(&self, files: &Files<'_>, data: &Dirs, found: &mut Dirs) {
        let packages: Dirs = self.needs.keys().cloned().collect();
        let mut uses: BTreeMap<&String, Dirs> = BTreeMap::new();
        for (dir, needs) in &self.needs {
            let dirs = needs.iter().flat_map(|need| self.names.of(need));
            uses.insert(dir, dirs.cloned().collect());
        }
        spread(&uses, found);
        if found.is_empty() || found.len() == packages.len() {
            return;
        }
        let dart = files.listed.iter().filter(|file| is_dart(file));
        for file in dart.filter(|file| !is_in(data, file)) {
            let Some(dir) = owner(&packages, file).filter(|dir| !found.contains(*dir)) else {
                continue;
            };
            let named = named(files, &packages, &self.names, (dir, file));
            let known = uses.entry(dir).or_default();
            known.extend(named.unwrap_or_else(|| packages.clone()));
        }
        spread(&uses, found);
    }
}

fn spread(uses: &BTreeMap<&String, Dirs>, found: &mut Dirs) {
    loop {
        let is_user = |dirs: &Dirs| dirs.iter().any(|dir| found.contains(dir));
        let new = uses.iter().filter(|(dir, _)| !found.contains(**dir));
        let new: Vec<String> = new
            .filter(|(_, dirs)| is_user(dirs))
            .map(|(dir, _)| (*dir).clone())
            .collect();
        if new.is_empty() {
            return;
        }
        found.extend(new);
    }
}
