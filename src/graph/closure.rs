use super::impact::{local, relative, script_grammar, script_spec, visit};
use super::{DEPENDENCY_SECTIONS, join, packages, read_json};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Paths = BTreeSet<String>;

const SCRIPTS: [&str; 8] = ["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs"];

/// The modules of Node.js that a script can name with no `node:` before them.
const BUILT_IN: [&str; 40] = [
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "repl",
    "stream",
    "string_decoder",
    "timers",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "v8",
    "vm",
    "worker_threads",
    "zlib",
];

/// Bun takes its own module for such a name, also when a package has it.
pub(crate) fn is_built_in(name: &str) -> bool {
    BUILT_IN.contains(&name)
}

pub(crate) fn is_script(file: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(_, ending)| SCRIPTS.contains(&ending))
}

pub(crate) struct Closure {
    /// `start` and each file of the project that it imports, directly or through others.
    pub(crate) files: Paths,
    /// The first file found with an import that cannot be followed.
    pub(crate) unread: Option<String>,
}

/// A package of the project that a script imports by its name brings all its files of `files`, which are read
/// in `root`. A relative import can also name a file of `ignored`, which is read in `disk`.
pub(crate) fn closure(
    root: &Path,
    disk: &Path,
    files: &Paths,
    ignored: &Paths,
    start: &str,
) -> Closure {
    let own: BTreeMap<String, String> = packages(root)
        .into_iter()
        .filter_map(|dir| {
            let manifest = read_json(root, &join(&dir, "package.json"))?;
            Some((manifest["name"].as_str()?.to_owned(), dir))
        })
        .collect();
    let project = Project {
        root,
        disk,
        files,
        ignored,
        own,
    };
    let mut seen = Paths::from([start.to_owned()]);
    let mut queue = vec![start.to_owned()];
    let mut unread = None;
    while let Some(file) = queue.pop() {
        if !is_script(&file) {
            continue;
        }
        let mut found = Paths::new();
        if project.imports(&file, &mut found).is_none() {
            unread.get_or_insert(file);
        }
        for next in found {
            if seen.insert(next.clone()) {
                queue.push(next);
            }
        }
    }
    Closure {
        files: seen,
        unread,
    }
}

struct Project<'a> {
    root: &'a Path,
    disk: &'a Path,
    files: &'a Paths,
    ignored: &'a Paths,
    /// Each package of the project by its name, with its folder.
    own: BTreeMap<String, String>,
}

impl Project<'_> {
    fn folder_of(&self, file: &str) -> &Path {
        if self.files.contains(file) {
            self.root
        } else {
            self.disk
        }
    }

    /// Adds what `file` imports to `found`. None when one of its imports cannot be followed.
    fn imports(&self, file: &str, found: &mut Paths) -> Option<()> {
        let bytes = crate::git::read_project_file(self.folder_of(file), file)?;
        let source = String::from_utf8(bytes).ok()?;
        let mut is_whole = true;
        visit(&source, script_grammar(file), |node| {
            match script_spec(&source, node) {
                Some(Some(spec)) => is_whole &= self.follow(file, spec, found),
                Some(None) => {}
                None => is_whole = false,
            }
            Some(())
        })?;
        is_whole.then_some(())
    }

    /// Whether the import is one that is known.
    fn follow(&self, file: &str, spec: &str, found: &mut Paths) -> bool {
        if spec.starts_with('.') {
            let matches: Paths = [self.files, self.ignored]
                .into_iter()
                .filter_map(|files| relative(files, file, spec))
                .flatten()
                .collect();
            let is_found = !matches.is_empty();
            found.extend(matches);
            return match self.named_by_folder(file, spec, found) {
                Some(is_named) => is_named,
                None => is_found,
            };
        }
        let name = package_of(spec);
        if spec.starts_with("node:") || spec.starts_with("bun:") || name == "bun" {
            return true;
        }
        if let Some(dir) = self.own.get(name) {
            let inside = |held: &&String| dir.is_empty() || held.starts_with(&format!("{dir}/"));
            found.extend(self.files.iter().filter(inside).cloned());
            return true;
        }
        BUILT_IN.contains(&name) || is_from_registry(self.root, file, name)
    }

    /// The files that the manifest of an imported folder names, which count before its index. None when no
    /// manifest names one.
    fn named_by_folder(&self, file: &str, spec: &str, found: &mut Paths) -> Option<bool> {
        let folder = local(Path::new(file).parent()?, spec)?;
        let manifest = join(&folder, "package.json");
        if !self.files.contains(&manifest) && !self.ignored.contains(&manifest) {
            return None;
        }
        found.insert(manifest.clone());
        let fields = read_json(self.folder_of(&manifest), &manifest)?;
        let mut is_named = None;
        for entry in ["module", "main"]
            .iter()
            .filter_map(|key| fields[key].as_str())
        {
            let spec = format!("./{entry}");
            let matches: Paths = [self.files, self.ignored]
                .into_iter()
                .filter_map(|files| relative(files, &manifest, &spec))
                .flatten()
                .collect();
            is_named = Some(is_named.unwrap_or(true) && !matches.is_empty());
            found.extend(matches);
        }
        is_named
    }
}

fn package_of(spec: &str) -> &str {
    let parts = if spec.starts_with('@') { 2 } else { 1 };
    match spec.match_indices('/').nth(parts - 1) {
        Some((end, _)) => spec.get(..end).unwrap_or(spec),
        None => spec,
    }
}

/// Whether a `package.json` from the folder of `file` up to the root names the package with no path.
fn is_from_registry(root: &Path, file: &str, name: &str) -> bool {
    let folders = Path::new(file).ancestors().skip(1);
    folders.filter_map(Path::to_str).any(|folder| {
        let manifest = read_json(root, &join(folder, "package.json")).unwrap_or_default();
        DEPENDENCY_SECTIONS.iter().any(|section| {
            let spec = manifest[section].get(name).and_then(Value::as_str);
            spec.is_some_and(|spec| {
                !["file:", "link:", "workspace:", ".", "/"]
                    .iter()
                    .any(|local| spec.starts_with(local))
            })
        })
    })
}
