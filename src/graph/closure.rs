use super::impact::{relative, script_grammar, script_spec, visit};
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

pub(crate) fn is_script(file: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(_, ending)| SCRIPTS.contains(&ending))
}

/// The files of `files` that `start` imports, directly or through others, and `start` itself. A package of the
/// project that a script imports by its name brings all its files. The error is a file with an import that
/// cannot be followed.
pub(crate) fn closure(root: &Path, files: &Paths, start: &str) -> Result<Paths, String> {
    let own: BTreeMap<String, String> = packages(root)
        .into_iter()
        .filter_map(|dir| {
            let manifest = read_json(root, &join(&dir, "package.json"))?;
            Some((manifest["name"].as_str()?.to_owned(), dir))
        })
        .collect();
    let mut seen = Paths::from([start.to_owned()]);
    let mut queue = vec![start.to_owned()];
    while let Some(file) = queue.pop() {
        if !is_script(&file) {
            continue;
        }
        let found = imports(root, files, &own, &file).ok_or_else(|| file.clone())?;
        for next in found {
            if seen.insert(next.clone()) {
                queue.push(next);
            }
        }
    }
    Ok(seen)
}

fn imports(
    root: &Path,
    files: &Paths,
    own: &BTreeMap<String, String>,
    file: &str,
) -> Option<Paths> {
    let source = String::from_utf8(crate::git::read_project_file(root, file)?).ok()?;
    let mut found = Paths::new();
    visit(&source, script_grammar(file), |node| {
        let Some(spec) = script_spec(&source, node)? else {
            return Some(());
        };
        if spec.starts_with('.') {
            let matches = relative(files, file, spec)?;
            let is_found = !matches.is_empty();
            found.extend(matches);
            return is_found.then_some(());
        }
        let name = package_of(spec);
        if spec.starts_with("node:") || spec.starts_with("bun:") || name == "bun" {
            return Some(());
        }
        if let Some(dir) = own.get(name) {
            let inside = |held: &&String| dir.is_empty() || held.starts_with(&format!("{dir}/"));
            found.extend(files.iter().filter(inside).cloned());
            return Some(());
        }
        (BUILT_IN.contains(&name) || is_from_registry(root, file, name)).then_some(())
    })?;
    Some(found)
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
