//! The JavaScript tests that a change can reach, by import and by name.

#[path = "free_reads.rs"]
mod free_reads;

use crate::covered::project_path;
use crate::graph::{self, Edges};
use crate::small_change::is_text_for_people;
use crate::verify::is_test_file;
use crate::{bunfig, documents, git, languages, tsc, work};
use free_reads::Reads;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;

type Paths = BTreeSet<String>;

/// A file with one of these can run code that no import of it names.
const LOADS: [&str; 10] = [
    "entrypoints",
    "entryPoints",
    "Bun.build",
    "Bun.$",
    "await $`",
    "{ $ }",
    "{ $,",
    ", $ }",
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
/// Each use of one of these names can start a file, whatever object or variable it is taken from.
const WORKERS: [&str; 2] = ["Worker", "SharedWorker"];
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
    let holds = |name: &&str| free_reads::uses(text, name).next().is_some();
    if LOADS.iter().any(|word| text.contains(word)) || WORKERS.iter().any(holds) {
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

/// The tests of `tests` that the change can reach, or why all of them must run.
pub(crate) fn reached(loaded: &work::Loaded, tests: &Paths) -> Result<Paths, String> {
    let changed = all_known(loaded)?;
    Project::read(loaded)?.reached(tests, &changed)
}

/// The same for a run that nobody repeats, so a test that can read a changed file by a name that it puts together runs too.
pub(crate) fn surely_reached(loaded: &work::Loaded, tests: &Paths) -> Result<Paths, String> {
    let changed = all_known(loaded)?;
    if changed.len() > FOLLOWED {
        return Err(format!("{} files changed", changed.len()));
    }
    let project = Project::read(loaded)?;
    let mut found = project.reached(tests, &changed)?;
    let each: Vec<_> = std::thread::scope(|scope| {
        let project = &project;
        let started: Vec<_> = changed
            .iter()
            .map(|file| scope.spawn(move || (file, project.stale(tests, file))))
            .collect();
        started.into_iter().map(|one| one.join()).collect()
    });
    for one in each {
        let Ok((file, reached)) = one else {
            return Err("the choice stopped".to_owned());
        };
        found.extend(reached.ok_or_else(|| format!("each test can load {file}"))?);
    }
    // Then no start says how much the tests of the package run.
    if found.is_empty() && changed.iter().any(|file| tsc::is_source(file)) {
        return Err("a script changed and no test reaches it".to_owned());
    }
    Ok(found)
}

/// The files that each test loads by its imports, or `None` when that cannot be known.
pub(crate) fn loads(loaded: &work::Loaded, tests: &Paths) -> Option<BTreeMap<String, Paths>> {
    let edges = Project::read(loaded).ok()?.edges();
    let loads = tests.iter().map(|test| {
        let files = edges.sources(Paths::from([test.clone()]));
        (test.clone(), files)
    });
    Some(loads.collect())
}

fn all_known(loaded: &work::Loaded) -> Result<Paths, String> {
    let changes = loaded.changes.iter();
    changes.map(|one| known(loaded, one).cloned()).collect()
}

/// Whether no tool of the tests takes the file by a rule of its own, so that each reader names it or its folder.
fn is_only_read_by_name(path: &str) -> bool {
    const ENDINGS: [&str; 12] = [
        "md", "dart", "css", "png", "jpg", "jpeg", "webp", "avif", "svg", "gif", "ico", "woff2",
    ];
    let name = path.rsplit('/').next().unwrap_or(path);
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    !path.starts_with(".he/")
        && (["pubspec.yaml", "pubspec.lock"].contains(&name)
            || ending.is_some_and(|ending| ENDINGS.contains(&ending)))
}

/// The path of a change whose readers can be found.
fn known<'a>(loaded: &work::Loaded, change: &'a git::Change) -> Result<&'a String, String> {
    let path = &change.path;
    let is_known = tsc::is_source(path)
        || is_text_for_people(path)
        || is_only_read_by_name(path)
        || documents::is_plan(&loaded.root, path);
    if change.deleted {
        return Err(format!("{path} is gone"));
    }
    if loaded.root.join(path).is_symlink() {
        return Err(format!("{path} is a link"));
    }
    if !is_known || !git::is_project_file(&loaded.root, path) {
        return Err(format!("any test can depend on {path}"));
    }
    Ok(path)
}

/// More changed files than this cost more time to follow one by one than their tests save.
const FOLLOWED: usize = 60;

/// The files of the project that can name another file, with their texts.
struct Project<'a> {
    loaded: &'a work::Loaded,
    texts: Vec<(&'a String, String)>,
    /// Each link that Git holds, with the file or folder of the project that it leads to.
    links: Vec<(&'a String, String)>,
    edges: OnceLock<Edges>,
    reads: OnceLock<Vec<(&'a String, Reads)>>,
    /// What `is_open` accepts, and what it accepts with each program.
    open: [OnceLock<Paths>; 2],
}

impl<'a> Project<'a> {
    fn read(loaded: &'a work::Loaded) -> Result<Self, String> {
        if loaded.own_names.is_none() {
            return Err("a package from outside can load one of the project".to_owned());
        }
        let files = loaded.listed.iter().filter(|file| documents::is_code(file));
        let read = |file: &String| match loaded.texts.get(file) {
            Some(text) => text.clone(),
            None => loaded.text(file),
        };
        let texts: Vec<_> = files.filter_map(|file| Some((file, read(file)?))).collect();
        let is_hidden = |(file, text): &&(&String, String)| {
            file.ends_with(".toml") && text.contains("jsxImportSource")
                || file.ends_with("package.json") && text.contains("jsx-import-source")
        };
        if let Some((file, _)) = texts.iter().find(is_hidden) {
            return Err(format!("{file} names what each page loads"));
        }
        let top = loaded.root.canonicalize().map_err(|why| why.to_string())?;
        let links = loaded.listed.iter().filter_map(|file| {
            let link = loaded.root.join(file);
            let target = link.is_symlink().then(|| link.canonicalize().ok())??;
            let target = target.strip_prefix(&top).ok()?.to_str()?.to_owned();
            Some((file, target))
        });
        Ok(Self {
            loaded,
            links: links.collect(),
            texts,
            edges: OnceLock::new(),
            reads: OnceLock::new(),
            open: Default::default(),
        })
    }

    /// The files with each name that a link gives them.
    fn names(&self, files: &Paths) -> Paths {
        // A link into its own folder gives names without end, and its first ones say all.
        const ROUNDS: usize = 4;
        let mut found = files.clone();
        for _ in 0..ROUNDS {
            let more = found.iter().flat_map(|file| {
                self.links.iter().filter_map(move |(link, target)| {
                    let inside = match target.as_str() {
                        "" => file.as_str(),
                        target if target == file => return Some((*link).clone()),
                        target => file.strip_prefix(target)?.strip_prefix('/')?,
                    };
                    Some(format!("{link}/{inside}"))
                })
            });
            let more: Paths = more.collect();
            if more.is_subset(&found) {
                break;
            }
            found.extend(more);
        }
        found
    }

    /// The changed files and those that read one of them by its name.
    fn readers(&self, changed: &Paths) -> Paths {
        let mut found = self.names(changed);
        let mut next = found.clone();
        while !next.is_empty() {
            let readers = self.texts.iter().filter(|(file, text)| {
                !found.contains(*file) && next.iter().any(|one| documents::reads(file, text, one))
            });
            let readers: Paths = readers.map(|(file, _)| (*file).clone()).collect();
            found.extend(readers.iter().cloned());
            // An import leads on from a script. Only a name leads on from another file.
            let texts = readers.into_iter().filter(|file| !tsc::is_source(file));
            next = self.names(&texts.collect());
            found.extend(next.iter().cloned());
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
        let links = self.links.iter();
        let links = links.map(|(link, target)| ((*link).clone(), target.clone()));
        edges.imports.extend(links);
        edges
    }

    /// The files that lead to a target, with each one that can run code that no import names.
    fn consumers(&self, mut targets: Paths, any_program: bool) -> Paths {
        let edges = self.edges.get_or_init(|| self.edges());
        targets.extend(edges.unknown.iter().cloned());
        let [open, with_programs] = &self.open;
        let open = if any_program { with_programs } else { open };
        let open = open.get_or_init(|| {
            let open = self
                .texts
                .iter()
                .filter(|(_, text)| is_open(text, any_program));
            open.map(|(file, _)| (*file).clone()).collect()
        });
        targets.extend(open.iter().cloned());
        edges.consumers(targets)
    }

    /// The file, those that name it, and those that can read it by a name that does not stand in them.
    fn leading(&self, file: &str) -> Paths {
        let names = self.names(&Paths::from([file.to_owned()]));
        let mut found = self.readers(&names);
        let reads = self.reads.get_or_init(|| {
            let scripts = self.texts.iter().filter(|(one, _)| can_run(one));
            let own = self.loaded.own_names.clone().unwrap_or_default();
            scripts
                .map(|(one, text)| (*one, Reads::of(one, text, &own)))
                .collect()
        });
        let free = reads
            .iter()
            .filter(|(_, reads)| names.iter().any(|name| reads.holds(name)));
        found.extend(free.map(|(one, _)| (*one).clone()));
        found
    }

    /// The tests whose earlier result says nothing after an edit of the file, or `None` for each test.
    fn stale(&self, tests: &Paths, file: &str) -> Option<Paths> {
        let changed = Paths::from([file.to_owned()]);
        let reached = self.reached(tests, &changed).ok()?;
        let base = &self.loaded.base_files;
        let is_new = |folder: &&str| {
            let inside = format!("{folder}/");
            !folder.is_empty() && !base.iter().any(|old| old.starts_with(&inside))
        };
        let folders = Path::new(file).ancestors().skip(1).filter_map(Path::to_str);
        let names: Vec<&str> = folders
            .filter(is_new)
            .filter_map(|folder| folder.rsplit('/').next())
            .collect();
        let mut targets = self.leading(file);
        if !names.is_empty() {
            let names_one = |text: &str| {
                graph::quoted(text)
                    .flat_map(|(_, named)| named.split('/'))
                    .any(|part| names.iter().any(|name| part.eq_ignore_ascii_case(name)))
            };
            let named = self.texts.iter().filter(|(_, text)| names_one(text));
            targets.extend(named.map(|(file, _)| (*file).clone()));
        }
        let all = self.consumers(targets, true);
        let edges = self.edges.get_or_init(|| self.edges());
        if !preloaded(self.loaded, edges).is_disjoint(&all) {
            return None;
        }
        Some(tests.intersection(&all).chain(&reached).cloned().collect())
    }

    fn reached(&self, tests: &Paths, changed: &Paths) -> Result<Paths, String> {
        let targets = self.readers(changed);
        let only_documents = changed.iter().all(|file| is_text_for_people(file));
        if targets == self.names(changed) && only_documents {
            return Ok(Paths::new());
        }
        let edges = self.edges.get_or_init(|| self.edges());
        let is_plan = |file: &String| !tsc::is_source(file) && !is_text_for_people(file);
        let reached = self.consumers(targets, changed.iter().any(is_plan));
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

fn can_run(file: &str) -> bool {
    tsc::is_source(file)
        || [".vue", ".svelte", ".astro"]
            .iter()
            .any(|end| file.ends_with(end))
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
