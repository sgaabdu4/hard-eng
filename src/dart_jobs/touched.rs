//! The files whose findings a change can alter, for a tool that judges each file with all that it imports.

use super::uses::{Manifests, Names};
use super::{Files, is_below, is_dart, manifest, owner};
use crate::git;
use crate::graph;
use crate::tool_output::is_generated;
use crate::work::base_name;
use crate::work::{CheckError, has_dot_folder};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Paths = BTreeSet<String>;
type Edges = BTreeMap<String, Paths>;

/// The rules read these too, and a file of any name can be included in the settings of the analyzer.
const SETTINGS: [&str; 3] = ["yaml", "yml", "lock"];

struct Reader<'a> {
    folders: &'a BTreeMap<String, Paths>,
    names: &'a Names,
}

impl Reader<'_> {
    /// The project files that a text names, or none when one of them is not known.
    fn links(&self, file: &str, source: &str) -> Option<Paths> {
        let uris = graph::dart_head(source).or_else(|| graph::dart_uris(source))?;
        let mut found = Paths::new();
        for uri in uris {
            if uri.starts_with("dart:") {
                continue;
            }
            if let Some(rest) = uri.strip_prefix("package:") {
                let (name, rest) = rest.split_once('/')?;
                if self.names.leads_back(name) || rest.contains('%') {
                    return None;
                }
                for dir in self.folders.get(name).into_iter().flatten() {
                    found.insert(graph::local(Path::new(&graph::join(dir, "lib")), rest)?);
                }
            } else if uri.contains([':', '%']) {
                return None;
            } else {
                found.insert(graph::local(Path::new(file).parent()?, &uri)?);
            }
        }
        found.remove(file);
        Some(found)
    }
}

/// Who names each file and what each file names, for every Dart file of the packages and all that they reach.
#[derive(Default)]
struct Imports {
    users: Edges,
    links: Edges,
}

impl Imports {
    /// None when a text is not understood, or an import leads to no file or through a link.
    fn read(files: &Files<'_>, packages: &Paths, reader: &Reader<'_>) -> Option<Self> {
        let is_own = |file: &&String| is_dart(file) && owner(packages, file).is_some();
        let mut pending: Vec<String> = files.listed.iter().filter(is_own).cloned().collect();
        let mut all = Self::default();
        let mut parts = Paths::new();
        while let Some(file) = pending.pop() {
            if all.links.contains_key(&file) {
                continue;
            }
            let bytes = git::read_project_file(files.root, &file)?;
            let source = String::from_utf8(bytes).ok()?;
            let links = reader.links(&file, &source)?;
            for link in &links {
                let users = all.users.entry(link.clone()).or_default();
                users.insert(file.clone());
                pending.push(link.clone());
            }
            if is_part(&source) {
                parts.insert(file.clone());
            }
            all.links.insert(file, links);
        }
        // A part is judged with its library, and an old one names it by no path.
        for part in parts {
            for library in all.users.get(&part).cloned().unwrap_or_default() {
                all.users.entry(library).or_default().insert(part.clone());
            }
        }
        Some(all)
    }
}

fn is_part(source: &str) -> bool {
    let mut lines = source.lines().map(str::trim_start);
    lines.any(|line| {
        line.strip_prefix("part")
            .is_some_and(|rest| rest.trim_start().starts_with("of"))
    })
}

/// The start and all that the edges lead to from there.
fn reached(start: Paths, edges: &Edges) -> Paths {
    let mut pending: Vec<String> = start.iter().cloned().collect();
    let mut found = start;
    while let Some(file) = pending.pop() {
        for next in edges.get(&file).into_iter().flatten() {
            if found.insert(next.clone()) {
                pending.push(next.clone());
            }
        }
    }
    found
}

/// The folders whose presence alone lets a rule judge the files of `test/`.
fn telling_folders<'a>(files: impl Iterator<Item = &'a String>, packages: &Paths) -> Paths {
    let of = |file: &String| {
        let dir = owner(packages, file)?;
        let inside = file.strip_prefix(dir.as_str())?.trim_start_matches('/');
        let mut parts = inside.split('/');
        match (parts.next()?, parts.next()?, parts.next()) {
            ("test", _, _) => Some(graph::join(dir, "test")),
            ("lib", top, Some(_)) => Some(graph::join(dir, &format!("lib/{top}"))),
            _ => None,
        }
    };
    files.filter_map(of).collect()
}

/// The folders that a rule for a whole package passes by, like each folder with a dot in front.
const UNWALKED: [&str; 3] = ["build", "node_modules", "Pods"];

/// The files that carry the findings of a whole package.
fn anchors(files: &Files<'_>, packages: &Paths) -> Result<Paths, CheckError> {
    let mut found = Paths::new();
    for dir in packages {
        let (name, _) = manifest(files.root, dir)?;
        for name in name.iter().map(String::as_str).chain(["main"]) {
            found.insert(graph::join(dir, &format!("lib/{name}.dart")));
        }
        let is_first = |file: &&String| {
            let text = || git::read_project_file(files.root, file).unwrap_or_default();
            let is_code = |folder| is_below(&graph::join(dir, folder), file);
            is_dart(file)
                && (is_code("lib") || is_code("test"))
                && !str::from_utf8(&text()).is_ok_and(|text| is_generated(file, text))
        };
        let is_walked = |file: &&String| {
            let inside = file.strip_prefix(dir.as_str()).unwrap_or(file);
            let is_hidden = |part: &str| part.starts_with('.') || UNWALKED.contains(&part);
            !inside.ends_with(".gen.dart") && !inside.split('/').any(is_hidden)
        };
        let mut candidates = files.listed.iter().filter(is_first);
        let first = candidates.next();
        let walked = first.into_iter().chain(candidates).find(is_walked);
        found.extend(first.into_iter().chain(walked).cloned());
    }
    Ok(found)
}

/// The source that a test is named after.
fn named_after(packages: &Paths, test: &str) -> Option<String> {
    let dir = owner(packages, test)?;
    let inside = test.strip_prefix(dir.as_str())?.trim_start_matches('/');
    let source = inside.strip_prefix("test/")?.strip_suffix("_test.dart")?;
    Some(graph::join(dir, &format!("lib/{source}.dart")))
}

/// Each changed Dart file and what it named on the base commit.
fn before(
    files: &Files<'_>,
    changed: &Paths,
    reader: &Reader<'_>,
) -> Result<Option<Edges>, CheckError> {
    let known: BTreeSet<&str> = files.base.iter().map(String::as_str).collect();
    let old = changed.iter().map(String::as_str);
    let old: Vec<&str> = old.filter(|file| known.contains(file)).collect();
    let texts = git::bytes_at(files.root, files.commit, &old)?;
    let read = |(file, bytes): (&&str, Vec<u8>)| {
        let links = reader.links(file, &String::from_utf8(bytes).ok()?)?;
        Some(((*file).to_owned(), links))
    };
    Ok(old.iter().zip(texts).map(read).collect())
}

/// The present and the former files whose findings the change can alter, or none when it can alter all of them.
pub(crate) fn touched(files: &Files<'_>, packages: &Paths) -> Result<Option<Paths>, CheckError> {
    let is_setting = |file: &str| {
        let ending = base_name(file).rsplit_once('.').map(|(_, ending)| ending);
        ending.is_some_and(|ending| SETTINGS.contains(&ending)) && !has_dot_folder("", file)
    };
    let paths = || files.changes.iter().map(|change| change.path.as_str());
    let folders_before = telling_folders(files.base.iter(), packages);
    let folders_now = telling_folders(files.listed.iter(), packages);
    if paths().any(is_setting) || !folders_now.is_subset(&folders_before) {
        return Ok(None);
    }
    let names = Manifests::read(files.root, packages)?.names;
    let Some(folders) = names.single(packages) else {
        return Ok(None);
    };
    let reader = Reader {
        folders,
        names: &names,
    };
    let Some(now) = Imports::read(files, packages, &reader) else {
        return Ok(None);
    };
    let changed: Paths = paths()
        .filter(|file| is_dart(file))
        .map(str::to_owned)
        .collect();
    let Some(before) = before(files, &changed, &reader)? else {
        return Ok(None);
    };
    // What an unchanged file means can differ on the base in ways that no import of today shows.
    let is_new = |file: &&String| !before.contains_key(*file);
    let users = changed
        .iter()
        .filter(is_new)
        .filter_map(|file| now.users.get(file));
    if users.flatten().any(|user| !changed.contains(user)) {
        return Ok(None);
    }
    let mut lost = Paths::new();
    let mut found = reached(changed.clone(), &now.users);
    for (file, old) in &before {
        let kept = now.links.get(file);
        lost.extend(
            old.iter()
                .filter(|link| !kept.is_some_and(|kept| kept.contains(*link)))
                .cloned(),
        );
        found.extend(old.iter().cloned());
    }
    // A file can lose the test that reached it.
    found.extend(reached(lost, &now.links));
    let gone = changed.iter().filter(|file| !files.listed.contains(*file));
    found.extend(gone.filter_map(|file| named_after(packages, file)));
    found.extend(anchors(files, packages)?);
    Ok(Some(found))
}
