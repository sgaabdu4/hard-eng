//! New files that no test can load, told from the texts alone, before a test runs.

use crate::booking::Booking;
use crate::covered;
use crate::git;
use crate::graph::{self, ONE_PACKAGE, quoted};
use crate::tsc;
use crate::verify::is_test_file;
use crate::work::{CheckError, has_modules_folder};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const RULE: &str = "hard-eng/no-test";
const WORDS: &str = "no test loads this new file, so the push will refuse it. Write a test that imports it and checks what it does";
/// With one of these a script can load each file of its own folder without the name of one.
const OWN_FOLDER: [&str; 3] = ["import.meta.dir", "import.meta.url", "__dirname"];
const JSX: &str = "jsxImportSource";

pub(crate) struct Asked {
    /// The files that the base does not have and that owe a test.
    pub(crate) files: BTreeSet<String>,
    /// The settings files of the test runner. They can load a file before each test.
    pub(crate) settings: Vec<String>,
    pub(crate) bun: PathBuf,
}

/// A file is named only when no test leads to it by any text, so a name that means two files counts for both.
pub(crate) fn findings(
    (root, base): (&Path, &str),
    changes: &[git::Change],
    listed: &BTreeSet<String>,
    asked: &Asked,
    lease: &Booking<'_>,
) -> Result<Vec<Value>, CheckError> {
    let Some(loaded) = Project::of(root, listed).loaded(&asked.settings) else {
        return Ok(Vec::new());
    };
    let new = asked.files.iter().map(String::as_str);
    let left: BTreeSet<&str> = new.filter(|file| !loaded.contains(file)).collect();
    if left.is_empty() {
        return Ok(Vec::new());
    }
    let moved = git::moved_texts(root, base, changes, &left)?;
    let mut found = Vec::new();
    for file in left {
        if !moved.contains_key(file) && !covered::has_no_code(lease, &asked.bun, root, file)? {
            found.push(json!({ "file": file, "line": 1, "rule": RULE, "message": WORDS }));
        }
    }
    Ok(found)
}

/// The scripts of a project by each part of a path that can mean them.
struct Project<'a> {
    root: &'a Path,
    listed: &'a BTreeSet<String>,
    by_stem: BTreeMap<&'a str, Vec<&'a str>>,
    /// Without the folders above a package, because each of its files lies in them.
    by_folder: BTreeMap<&'a str, Vec<&'a str>>,
    /// The package lists by the name of their package, each with its path and text.
    packages: BTreeMap<String, (String, String)>,
}

/// The name of a file without all of its endings, or the last part of an import.
fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split('.').next().unwrap_or(name)
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn is_import(before: &str) -> bool {
    let before = before.trim_end();
    let before = before.strip_suffix('(').map_or(before, str::trim_end);
    ["from", "import", "require", "require.resolve"]
        .iter()
        .any(|word| before.ends_with(word))
}

/// Whether a call loads a file that the text does not name.
fn hides_a_file(text: &str) -> bool {
    if text.contains("`./${") || text.contains("`../${") {
        return true;
    }
    ["import(", "require("].iter().any(|call| {
        let after = text.match_indices(call).map(|(at, _)| at + call.len());
        let mut after = after.filter_map(|at| text.get(at..));
        after.any(|after| !after.trim_start().starts_with(['"', '\'', '`']))
    })
}

impl<'a> Project<'a> {
    fn of(root: &'a Path, listed: &'a BTreeSet<String>) -> Self {
        let dirs = graph::packages(root);
        let mut project = Self {
            root,
            listed,
            by_stem: BTreeMap::new(),
            by_folder: BTreeMap::new(),
            packages: BTreeMap::new(),
        };
        for file in listed {
            if !tsc::is_source(file) || has_modules_folder(file) {
                continue;
            }
            project.by_stem.entry(stem(file)).or_default().push(file);
            let package = graph::owner(dirs.iter(), file).map_or(ONE_PACKAGE, String::as_str);
            let inner = file.strip_prefix(package).unwrap_or(file);
            let folders: BTreeSet<&str> = folder(inner).split('/').collect();
            for one in folders.into_iter().filter(|one| !one.is_empty()) {
                project.by_folder.entry(one).or_default().push(file);
            }
        }
        for dir in &dirs {
            let list_path = graph::join(dir, "package.json");
            let Some(text) = project.text(&list_path) else {
                continue;
            };
            let list = serde_json::from_str::<Value>(&text).unwrap_or_default();
            if let Some(name) = list["name"].as_str() {
                project.packages.insert(name.to_owned(), (list_path, text));
            }
        }
        project
    }

    fn text(&self, file: &str) -> Option<String> {
        git::read_project_file(self.root, file).and_then(|text| String::from_utf8(text).ok())
    }

    /// Each script that a test can load. `None`: a test loads a file that nobody can read from the text.
    fn loaded(&self, settings: &[String]) -> Option<BTreeSet<&'a str>> {
        let tests = self.by_stem.values().flatten();
        let mut found: BTreeSet<&str> = tests.filter(|one| is_test_file(one)).copied().collect();
        for file in settings {
            let text = self.text(file).unwrap_or_default();
            for (_, named) in quoted(&text) {
                self.import(file, named, &mut found);
            }
        }
        for (_, text) in self.packages.values() {
            for (_, named) in quoted(text) {
                if named.starts_with("link:") || named.starts_with("file:") {
                    let of_part = self.by_folder.get(named.rsplit('/').next()?);
                    found.extend(of_part.into_iter().flatten());
                }
            }
        }
        let is_compiler = |file: &&String| matches!(stem(file), "tsconfig" | "jsconfig");
        for file in self.listed.iter().filter(is_compiler) {
            let text = self.text(file).unwrap_or_default();
            let compiler =
                jsonc_parser::parse_to_serde_value::<Value>(&text, &Default::default()).ok()?;
            let options = &compiler["compilerOptions"];
            if let Some(source) = options[JSX].as_str() {
                self.import(file, source, &mut found);
            }
            let paths = options["paths"].as_object().into_iter().flatten();
            for target in paths
                .filter_map(|(_, targets)| targets.as_array())
                .flatten()
            {
                let target = target.as_str()?;
                match stem(target) {
                    "*" => {}
                    // A part of the name comes from the import, so the two names differ.
                    name if name.contains('*') => return None,
                    _ => self.import(file, target, &mut found),
                }
            }
        }
        let mut next: Vec<&str> = found.iter().copied().collect();
        while let Some(file) = next.pop() {
            let mut named = BTreeSet::new();
            let text = self.text(file)?;
            if hides_a_file(&text) {
                return None;
            }
            self.named(file, &text, &mut named);
            for one in named {
                if found.insert(one) {
                    next.push(one);
                }
            }
        }
        Some(found)
    }

    /// The scripts that an import can mean.
    fn import(&self, from: &str, spec: &str, found: &mut BTreeSet<&'a str>) {
        let of_stem = |name: &str| self.by_stem.get(name).into_iter().flatten().copied();
        let relative = |from: &str, spec: &str| -> Vec<&'a str> {
            let files = graph::relative(self.listed, from, spec).unwrap_or_default();
            let listed = files.iter().filter_map(|file| self.listed.get(file));
            listed.map(String::as_str).collect()
        };
        let own = relative(from, spec);
        if !own.is_empty() {
            found.extend(own);
            return;
        }
        for (package, (list, text)) in &self.packages {
            let rest = spec.strip_prefix(package.as_str());
            if spec.starts_with('#')
                || rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            {
                found.extend(relative(list, "./index"));
                for (_, path) in quoted(text).filter(|(_, path)| path.contains('/')) {
                    found.extend(relative(
                        list,
                        &format!("./{}", path.trim_start_matches("./")),
                    ));
                }
            }
        }
        let name = stem(spec);
        found.extend(of_stem(name));
        let is_index = |file: &&str| folder(file).rsplit('/').next() == Some(name);
        found.extend(of_stem("index").filter(is_index));
    }

    fn named(&self, file: &str, text: &str, found: &mut BTreeSet<&'a str>) {
        for (end, named) in quoted(text) {
            let before = end.checked_sub(named.len() + 1);
            let before = before.and_then(|at| text.get(..at)).unwrap_or_default();
            if is_import(before) && !named.contains("${") && !named.ends_with('/') {
                self.import(file, named, found);
                continue;
            }
            // Any other text can be a part of a path, a folder that a package loads or a pattern.
            for part in named.split('/') {
                let of_part = [self.by_stem.get(stem(part)), self.by_folder.get(part)];
                found.extend(of_part.into_iter().flatten().flatten());
            }
        }
        if OWN_FOLDER.iter().any(|word| text.contains(word)) {
            let own = folder(file);
            let is_below = |one: &&&str| one.strip_prefix(own).is_some();
            found.extend(self.by_stem.values().flatten().filter(is_below));
        }
        for (at, _) in text.match_indices(JSX) {
            let after = text.get(at + JSX.len()..).unwrap_or_default();
            if let Some(source) = after.split_whitespace().next() {
                self.import(file, source, found);
            }
        }
    }
}
