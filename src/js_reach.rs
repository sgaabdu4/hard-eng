//! The JavaScript tests that a change can reach, by import and by name.

use crate::covered::project_path;
use crate::graph::{self, Edges};
use crate::small_change::is_text_for_people;
use crate::verify::is_test_file;
use crate::{bunfig, documents, git, languages, tsc, work};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;

type Paths = BTreeSet<String>;

/// A file with one of these can run code that no import of it names.
const LOADS: [&str; 12] = [
    "entrypoints",
    "entryPoints",
    "= Worker",
    "Bun.build",
    "Bun.$",
    "await $`",
    "{ $ }",
    "{ $,",
    ", $ }",
    "new Worker(",
    "import.meta.glob",
    "require.context",
];
const STARTS: [&str; 4] = ["child_process", "Bun.spawn", "execa", "spawn"];
const CALLS: [&str; 9] = [
    "spawn(",
    "spawnSync(",
    "execFile(",
    "execFileSync(",
    "exec(",
    "execSync(",
    "fork(",
    "execa(",
    "execaSync(",
];
/// Programs that can run code of the project.
const RUNNERS: [&str; 20] = [
    "bun",
    "bunx",
    "node",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "deno",
    "tsx",
    "ts-node",
    "vite",
    "vitest",
    "tsc",
    "next",
    "playwright",
    "sh",
    "bash",
    "zsh",
    "make",
    "env",
];

/// Whether the file can run code of the project that no import of it names. With `any_program`, each program that it
/// starts counts, as `find` and `git grep` read every file.
fn is_open(text: &str, any_program: bool) -> bool {
    if LOADS.iter().any(|word| text.contains(word)) {
        return true;
    }
    if !STARTS.iter().any(|word| text.contains(word)) {
        return false;
    }
    if any_program {
        return true;
    }
    let mut count = 0;
    let calls = CALLS
        .iter()
        .flat_map(|call| text.match_indices(call).map(|(at, call)| at + call.len()));
    for start in calls {
        count += 1;
        let rest = text.get(start..).unwrap_or_default().trim_start();
        let rest = rest.strip_prefix('[').unwrap_or(rest).trim_start();
        let named = rest.strip_prefix(['"', '\'']);
        let program = named.and_then(|rest| rest.split(['"', '\'', ' ']).next());
        let is_foreign = program.is_some_and(|program| {
            !program.is_empty() && !program.contains('/') && !RUNNERS.contains(&program)
        });
        if !is_foreign {
            return true;
        }
    }
    let is_script = |named: &str| [".py", ".sh", ".R"].iter().any(|end| named.ends_with(end));
    count == 0 || graph::quoted(text).any(|(_, named)| is_script(named))
}

/// The text with each import that names only a folder left out, and these folders.
fn folders(file: &str, text: &str) -> (String, Vec<String>) {
    const OPEN: &str = "import(`";
    let mut parts = text.split(OPEN);
    let mut kept = parts.next().unwrap_or_default().to_owned();
    let mut found = Vec::new();
    for part in parts {
        let place = part.split_once("${").and_then(|(start, _)| {
            let (folder, _) = start.rsplit_once('/')?;
            let is_near = folder.starts_with('.') && !folder.contains('`');
            let own = file.rsplit_once('/').map_or("", |(dir, _)| dir);
            is_near.then(|| project_path(own, folder)).flatten()
        });
        match (place, part.split_once('`')) {
            (Some(place), Some((_, rest))) => {
                found.push(place);
                kept.push_str("import(\"node:fs\"");
                kept.push_str(rest);
            }
            _ => {
                kept.push_str(OPEN);
                kept.push_str(part);
            }
        }
    }
    (kept, found)
}

/// Whether each changed file is a text that people read.
pub(crate) fn only_documents(loaded: &work::Loaded) -> bool {
    let mut paths = loaded.changes.iter().map(|change| &change.path);
    paths.all(|path| is_text_for_people(path))
}

/// Whether Deno runs each changed file that people do not read.
pub(crate) fn only_deno(loaded: &work::Loaded) -> bool {
    let mut paths = loaded.changes.iter().map(|change| &change.path);
    paths.all(|path| is_text_for_people(path) || languages::is_of_deno(&loaded.root, path))
}

/// The tests of `tests` that the change can reach, or why all of them must run.
pub(crate) fn reached(loaded: &work::Loaded, tests: &Paths) -> Result<Paths, String> {
    let mut changed = Paths::new();
    for change in &loaded.changes {
        let is_known = tsc::is_source(&change.path)
            || is_text_for_people(&change.path)
            || documents::is_plan(&loaded.root, &change.path);
        if change.deleted {
            return Err(format!("{} is gone", change.path));
        }
        if !is_known || !git::is_project_file(&loaded.root, &change.path) {
            return Err(format!("any test can depend on {}", change.path));
        }
        changed.insert(change.path.clone());
    }
    if loaded.own_names.is_none() {
        return Err("a package from outside can load one of the project".to_owned());
    }
    Project::read(loaded).reached(tests, &changed)
}

/// The files of the project that can name another file, with their texts.
struct Project<'a> {
    loaded: &'a work::Loaded,
    texts: Vec<(&'a String, String)>,
    edges: OnceLock<Edges>,
}

impl<'a> Project<'a> {
    fn read(loaded: &'a work::Loaded) -> Self {
        let files = loaded.listed.iter().filter(|file| documents::is_code(file));
        let read = |file: &String| match loaded.texts.get(file) {
            Some(text) => text.clone(),
            None => loaded.text(file),
        };
        let texts = files.filter_map(|file| Some((file, read(file)?)));
        Self {
            loaded,
            texts: texts.collect(),
            edges: OnceLock::new(),
        }
    }

    /// The changed files and those that read one of them by its name.
    fn readers(&self, changed: &Paths) -> Paths {
        let mut found = changed.clone();
        let mut next = changed.clone();
        while !next.is_empty() {
            let readers = self.texts.iter().filter(|(file, text)| {
                !found.contains(*file) && next.iter().any(|one| documents::reads(file, text, one))
            });
            let readers: Paths = readers.map(|(file, _)| (*file).clone()).collect();
            found.extend(readers.iter().cloned());
            // An import leads on from a script. Only a name leads on from another file.
            next = readers
                .into_iter()
                .filter(|file| !tsc::is_source(file))
                .collect();
        }
        found
    }

    /// The imports. An import of any file of a folder is one of each file in it.
    fn edges(&self) -> Edges {
        let loaded = self.loaded;
        let settings = self
            .texts
            .iter()
            .filter(|(file, _)| file.ends_with(".json"));
        let settings = settings.map(|(file, text)| ((*file).clone(), Some(text.clone())));
        let own = loaded.own_names.clone().unwrap_or_default();
        let mut edges = graph::named_edges(&loaded.root, &loaded.listed, &own, settings.collect());
        for file in std::mem::take(&mut edges.unknown) {
            let text = loaded.text(&file).unwrap_or_default();
            let (text, folders) = folders(&file, &text);
            let scripts = BTreeMap::from([(file.clone(), text)]);
            let named = (!folders.is_empty())
                .then(|| graph::named_by(&loaded.root, &loaded.listed, &scripts))
                .flatten();
            let Some(named) = named else {
                edges.unknown.insert(file);
                continue;
            };
            let is_inside = |one: &&String| {
                let mut folders = folders.iter();
                folders.any(|folder| Path::new(one).starts_with(folder))
            };
            let inside = loaded.listed.iter().filter(is_inside).cloned();
            let all = named.into_iter().chain(inside);
            edges.imports.extend(all.map(|one| (file.clone(), one)));
        }
        edges
    }

    fn reached(&self, tests: &Paths, changed: &Paths) -> Result<Paths, String> {
        let mut targets = self.readers(changed);
        let only_documents = changed.iter().all(|file| is_text_for_people(file));
        if targets == *changed && only_documents {
            return Ok(Paths::new());
        }
        let edges = self.edges.get_or_init(|| self.edges());
        targets.extend(edges.unknown.iter().cloned());
        let is_plan = |file: &String| !tsc::is_source(file) && !is_text_for_people(file);
        // Another program can start Deno, as the one of Supabase does.
        let is_run_from_outside =
            |file: &String| is_plan(file) || languages::is_of_deno(&self.loaded.root, file);
        let has_plan = changed.iter().any(is_run_from_outside);
        let open = self.texts.iter();
        let open = open.filter(|(_, text)| is_open(text, has_plan));
        targets.extend(open.map(|(file, _)| (*file).clone()));
        let reached = edges.consumers(targets);
        if let Some(file) = preloaded(self.loaded, edges).intersection(&reached).next() {
            return Err(format!("each test loads {file} first"));
        }
        let is_loose = |file: &&String| {
            tsc::is_source(file)
                && !is_test_file(file)
                && !languages::is_of_deno(&self.loaded.root, file)
                && edges
                    .consumers(Paths::from([(*file).clone()]))
                    .is_disjoint(tests)
        };
        if let Some(file) = changed.iter().find(is_loose) {
            return Err(format!("no test imports {file}"));
        }
        Ok(tests.intersection(&reached).cloned().collect())
    }
}

fn preloaded(loaded: &work::Loaded, edges: &Edges) -> Paths {
    let mut found = Paths::new();
    for file in &loaded.bunfigs {
        let dir = file.rsplit_once('/').map_or("", |(dir, _)| dir);
        let items = loaded.text(file).map(|text| bunfig::preloads(&text));
        for item in items.into_iter().flatten().flatten() {
            let path = item.path.as_deref();
            found.extend(path.and_then(|path| work::preload_target(&loaded.root, dir, path)));
        }
    }
    edges.sources(found)
}
