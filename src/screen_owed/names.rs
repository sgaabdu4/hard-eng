//! What an import name can mean: an alias of the build, or a package that the repository holds.

use super::{dependencies, json, setting};
use crate::git;
use crate::graph::{join, literal, local, packages, relative, script_grammar, visit};
use crate::verify;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type Paths = BTreeSet<String>;

const ENTRY_KEYS: &str = "source svelte style module main browser";
/// Script, style, markup, data, image and font, with the sound and video that a page plays.
const LOADABLE: &str = "ts tsx js jsx mts cts mjs cjs wasm vue svelte astro html htm mdx \
    css scss sass less styl pcss postcss json jsonc json5 yaml yml toml csv tsv xml graphql gql \
    png jpg jpeg gif webp avif svg ico bmp tif tiff apng woff woff2 ttf otf eot mp3 mp4 ogg wav webm";
const TEST_FOLDERS: &str = "__tests__ __mocks__ __fixtures__ e2e cypress playwright";
const NOT_LOADED: &str =
    "README CHANGELOG CONTRIBUTING LICENSE azure-pipelines bitbucket-pipelines docker-compose";

/// Whether a page can load a file that no import names: by its kind, and not a test, a setting,
/// CI or a note.
pub(super) fn loadable(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, ""));
    let is_kind = LOADABLE
        .split(' ')
        .any(|one| ending.eq_ignore_ascii_case(one));
    let is_apart = path
        .split('/')
        .any(|part| part.starts_with('.') || TEST_FOLDERS.split(' ').any(|one| one == part));
    let is_noted = NOT_LOADED.split(' ').any(|one| one == stem);
    is_kind && !is_apart && !is_noted && !verify::is_test_file(name) && setting(name).is_none()
}

/// The packages that the repository holds.
pub(super) struct Packages {
    /// Each with its folder and manifest. With neither: a dependency names it as local, and no
    /// manifest has that name.
    by_name: BTreeMap<String, Option<(String, Value)>>,
    /// Each folder whose manifest has a name, in the workspaces or not.
    folders: Paths,
}

impl Packages {
    /// `around` holds the folders from the app up to the top. The workspaces can lie in each of them.
    pub(super) fn new(root: &Path, files: &Paths, around: &[&str]) -> Self {
        let members: Paths = around
            .iter()
            .filter(|dir| files.contains(&join(dir, "package.json")))
            .flat_map(|dir| {
                let held = packages(&root.join(dir));
                held.into_iter().map(|one| join(dir, &one))
            })
            .collect();
        let manifests: Vec<(&str, Value)> = files
            .iter()
            .filter(|file| !file.split('/').any(|part| part == "node_modules"))
            .filter_map(|file| {
                let dir = file.strip_suffix("package.json")?;
                let dir = dir.strip_suffix('/').or(dir.is_empty().then_some(dir))?;
                Some((dir, json(git::read_project_file(root, file))?))
            })
            .collect();
        let local: Paths = manifests
            .iter()
            .flat_map(|(_, manifest)| local_names(manifest))
            .collect();
        let mut found: BTreeMap<_, _> = local.iter().map(|name| (name.clone(), None)).collect();
        let named = manifests
            .iter()
            .filter(|(_, held)| held["name"].is_string());
        let folders = named.map(|(dir, _)| (*dir).to_owned()).collect();
        for (dir, manifest) in manifests {
            let Some(name) = manifest["name"].as_str().map(str::to_owned) else {
                continue;
            };
            // The root imports itself by name only through `exports`.
            let is_member =
                members.contains(dir) && (!dir.is_empty() || !manifest["exports"].is_null());
            if is_member || local.contains(&name) && found.get(&name).is_none_or(Option::is_none) {
                found.insert(name, Some((dir.to_owned(), manifest)));
            }
        }
        Self {
            by_name: found,
            folders,
        }
    }

    /// The files that an import means when a package of the repository has its name. No file:
    /// the import cannot be read.
    pub(super) fn files(&self, files: &Paths, spec: &str) -> Option<Paths> {
        let before_sub = usize::from(spec.starts_with('@'));
        let parts: Vec<&str> = spec.splitn(before_sub + 2, '/').collect();
        let (name, sub) = parts.split_at(parts.len().min(before_sub + 1));
        let (name, sub) = (name.join("/"), sub.concat());
        let held = self.by_name.get(&name)?.as_ref();
        Some(held.map_or_else(Paths::new, |(dir, manifest)| {
            entry(files, dir, manifest, &sub)
        }))
    }

    /// The folders of the packages that these names depend on, at any depth.
    pub(super) fn depended(&self, mut names: Vec<String>) -> Paths {
        let mut found = Paths::new();
        while let Some(name) = names.pop() {
            if let Some(Some((dir, manifest))) = self.by_name.get(&name)
                && found.insert(dir.clone())
            {
                names.extend(dependencies(manifest));
            }
        }
        found
    }

    /// Whether an import of the app that cannot be read can mean the file: it is in the app, in a
    /// package that the app depends on, or beside a file that the page does use.
    pub(super) fn near(&self, app: &str, depended: &Paths, used: &Paths, file: &str) -> bool {
        let folders = self.folders.iter().map(String::as_str);
        let owner = folders
            .chain([app])
            .filter(|dir| Path::new(file).starts_with(dir))
            .max_by_key(|dir| dir.len());
        let inside = owner.and_then(|dir| file.strip_prefix(dir));
        let inside = inside.unwrap_or(file).trim_start_matches('/');
        if inside.starts_with("test/") || inside.starts_with("tests/") {
            return false;
        }
        let used_below = |dir: &str| used.iter().any(|one| Path::new(one).starts_with(dir));
        match owner {
            Some(dir) if dir == app || depended.contains(dir) => true,
            Some(dir) if !dir.is_empty() => used_below(dir),
            _ => file.split_once('/').is_some_and(|(top, _)| used_below(top)),
        }
    }

    /// Each package with its folder and the names that it may import.
    pub(super) fn imports(&self) -> impl Iterator<Item = (&str, Vec<String>)> {
        let held = self.by_name.values().flatten();
        held.map(|(dir, manifest)| (dir.as_str(), dependencies(manifest)))
    }

    /// The folders of the packages whose name a text holds.
    pub(super) fn held_in<'a>(&'a self, source: &str) -> impl Iterator<Item = &'a str> {
        let held = self
            .by_name
            .iter()
            .filter(|(name, _)| source.contains(name.as_str()));
        let folders = held.filter_map(|(_, held)| Some(held.as_ref()?.0.as_str()));
        folders.filter(|dir| !dir.is_empty())
    }
}

fn local_names(manifest: &Value) -> impl Iterator<Item = String> {
    let tables = manifest
        .as_object()
        .into_iter()
        .flat_map(|held| held.values());
    let entries = tables.filter_map(Value::as_object).flatten();
    entries
        .filter(|(_, spec)| {
            let spec = spec.as_str().unwrap_or_default();
            ["workspace:", "file:", "link:"]
                .iter()
                .any(|start| spec.starts_with(start))
        })
        .map(|(name, _)| name.clone())
}

/// `exports` first, then the fields of the root entry, then the subpath as it is written.
fn entry(files: &Paths, dir: &str, manifest: &Value, sub: &str) -> Paths {
    let at = |path: &str| -> Paths {
        let path = local(Path::new(dir), path);
        let found = path.and_then(|path| relative(files, "_", &format!("./{path}")));
        found.unwrap_or_default()
    };
    let mut found: Paths = exported(&manifest["exports"], sub)
        .iter()
        .filter(|target| !target.ends_with(".d.ts"))
        .flat_map(|target| at(target))
        .collect();
    if found.is_empty() && sub.is_empty() {
        let keys = ENTRY_KEYS.split(' ');
        found = keys
            .filter_map(|key| manifest[key].as_str())
            .flat_map(at)
            .collect();
    }
    if found.is_empty() {
        found = at(if sub.is_empty() { "." } else { sub });
    }
    found
}

/// Each target of a subpath, of every condition, as the build can take any of them.
fn exported(exports: &Value, sub: &str) -> Vec<String> {
    let key = if sub.is_empty() {
        ".".to_owned()
    } else {
        format!("./{sub}")
    };
    let subpaths = exports
        .as_object()
        .filter(|map| map.keys().any(|key| key.starts_with('.')));
    let Some(map) = subpaths else {
        return if sub.is_empty() {
            targets(exports, "")
        } else {
            Vec::new()
        };
    };
    if let Some(value) = map.get(&key) {
        return targets(value, "");
    }
    let patterns = map.iter().filter_map(|(pattern, value)| {
        let (before, after) = pattern.split_once('*')?;
        let middle = key.strip_prefix(before)?.strip_suffix(after)?;
        Some((before.len(), middle, value))
    });
    let best = patterns.max_by_key(|(length, ..)| *length);
    best.map_or_else(Vec::new, |(_, middle, value)| targets(value, middle))
}

fn targets(value: &Value, middle: &str) -> Vec<String> {
    match value {
        Value::String(target) => vec![target.replace('*', middle)],
        Value::Array(all) => all.iter().flat_map(|one| targets(one, middle)).collect(),
        Value::Object(all) => all.values().flat_map(|one| targets(one, middle)).collect(),
        _ => Vec::new(),
    }
}

/// The files that a computed name can mean: its start and its end are written, the rest is not.
/// An end with no ending of a file does not say the kind, so only a kind that a page loads counts.
pub(super) fn fitting(files: &Paths, starts: &[String], end: &str) -> Paths {
    let is_said = end
        .rsplit('/')
        .next()
        .is_some_and(|last| last.contains('.'));
    let fits = |path: &&String| {
        let stem = path
            .rsplit_once('.')
            .map_or(path.as_str(), |(stem, _)| stem);
        let folder = stem.strip_suffix("/index").unwrap_or(stem);
        let name = path.rsplit('/').next().unwrap_or(path);
        starts.iter().any(|start| path.starts_with(start))
            && [path, stem, folder].iter().any(|one| one.ends_with(end))
            && (loadable(path) || is_said && setting(name).is_none())
    };
    files.iter().filter(fits).cloned().collect()
}

/// The folder of each page of the app, and the app folder.
pub(super) fn folders(files: &Paths, app: &str) -> Paths {
    let pages = files.iter().filter(|file| {
        (file.ends_with(".html") || file.ends_with(".htm")) && Path::new(file).starts_with(app)
    });
    let folders = pages.map(|file| file.rsplit_once('/').map_or("", |(dir, _)| dir));
    folders.chain([app]).map(str::to_owned).collect()
}

/// The files whose path a text holds, from one of the folders or from its own: a script can load
/// each of them. A page is left out, as a link to it loads nothing.
pub(super) fn named(files: &Paths, folders: &Paths, file: &str, source: &str) -> Paths {
    if folders.is_empty() {
        return Paths::new();
    }
    let own = file.rsplit_once('/').map_or("", |(dir, _)| dir);
    // A name with a space stands between quotes only.
    let quoted = source.split(['"', '\'', '`', '(', ')', '<', '>']);
    let words = source.split(|c: char| c.is_whitespace() || "\"'`()<>=,".contains(c));
    let paths: BTreeSet<&str> = quoted
        .chain(words)
        .filter_map(|word| {
            let path = word
                .split(['?', '#'])
                .next()?
                .trim()
                .trim_start_matches('/');
            let (_, ending) = path.rsplit_once('.')?;
            let is_file = !ending.is_empty() && ending.chars().all(|c| c.is_ascii_alphanumeric());
            is_file.then_some(path)
        })
        .collect();
    paths
        .into_iter()
        .flat_map(|path| {
            let folders = folders.iter().map(String::as_str).chain([own]);
            folders.filter_map(move |folder| local(Path::new(folder), path))
        })
        .filter(|found| {
            let name = found.rsplit('/').next().unwrap_or(found);
            !found.ends_with(".html")
                && !found.ends_with(".htm")
                && setting(name).is_none()
                && files.contains(found)
        })
        .collect()
}

/// The starts of the paths of content: the usual folders, and each `base` that a loader names.
pub(super) fn content(root: &Path, files: &Paths, app: &str) -> Vec<String> {
    let usual = ["src/content/", "src/data/", "src/content.config."];
    let mut found: Vec<String> = usual.map(|start| join(app, start)).into();
    let settings = ["src/content.config.", "src/content/config."].map(|start| join(app, start));
    let named = files
        .iter()
        .filter(|file| settings.iter().any(|start| file.starts_with(start)));
    for source in named.filter_map(|file| git::read_project_file(root, file)) {
        let Ok(source) = String::from_utf8(source) else {
            continue;
        };
        let text = |node: tree_sitter::Node<'_>| source.get(node.byte_range());
        visit(&source, script_grammar("x.ts"), |node| {
            if node.kind() == "pair"
                && text(node.child_by_field_name("key")?)? == "base"
                && let Some(base) = text(node.child_by_field_name("value")?).and_then(literal)
                && let Some(dir) = local(Path::new(app), base)
                && !dir.is_empty()
                && dir != app
            {
                found.push(format!("{dir}/"));
            }
            Some(())
        });
    }
    found
}

#[derive(Default)]
struct Aliases {
    base_url: Option<String>,
    paths: Vec<(String, Vec<String>)>,
}

/// The paths that an alias of the build can mean, for an import in this file.
pub(super) fn aliased(
    root: &Path,
    files: &Paths,
    app: &str,
    file: &str,
    spec: &str,
) -> Vec<String> {
    if spec.starts_with(['.', '/']) {
        return Vec::new();
    }
    let mut found = Vec::new();
    if let Some(rest) = spec.strip_prefix("$lib") {
        found.push(join(app, &format!("src/lib{rest}")));
    }
    let config = Path::new(file).ancestors().skip(1).find_map(|dir| {
        let dir = dir.to_str()?;
        ["tsconfig.json", "jsconfig.json"]
            .iter()
            .map(|name| join(dir, name))
            .find(|path| files.contains(path))
    });
    let mut aliases = Aliases::default();
    if let Some(config) = config {
        read(root, files, &config, &mut aliases, 0);
    }
    let matching = aliases.paths.iter().filter_map(|(pattern, to)| {
        let (before, after) = pattern.split_once('*').unwrap_or((pattern, ""));
        let middle = spec.strip_prefix(before)?.strip_suffix(after)?;
        (pattern.contains('*') || middle.is_empty()).then_some((before.len(), middle, to))
    });
    if let Some((_, middle, to)) = matching.max_by_key(|(length, ..)| *length) {
        found.extend(to.iter().map(|target| target.replace('*', middle)));
    }
    found.extend(aliases.base_url.map(|base| join(&base, spec)));
    found
}

fn read(root: &Path, files: &Paths, path: &str, aliases: &mut Aliases, depth: u8) {
    let Some(config) = json(git::read_project_file(root, path)) else {
        return;
    };
    let dir = Path::new(path).parent().unwrap_or(Path::new(""));
    let extends = &config["extends"];
    let extended = extends
        .as_array()
        .map_or(vec![extends], |all| all.iter().collect());
    let referenced = config["references"].as_array().into_iter().flatten();
    for named in extended
        .into_iter()
        .chain(referenced.map(|one| &one["path"]))
        .filter_map(Value::as_str)
        .filter(|named| named.starts_with('.') && depth < 4)
    {
        let Some(next) = local(dir, named) else {
            continue;
        };
        let found = [
            next.clone(),
            format!("{next}.json"),
            join(&next, "tsconfig.json"),
        ];
        if let Some(next) = found.iter().find(|path| files.contains(*path)) {
            read(root, files, next, aliases, depth + 1);
        }
    }
    let options = &config["compilerOptions"];
    let base = options["baseUrl"]
        .as_str()
        .and_then(|base| local(dir, base));
    aliases.base_url = base.or(aliases.base_url.take());
    let from = aliases.base_url.clone().map(PathBuf::from);
    let from = from.unwrap_or_else(|| dir.to_owned());
    for (pattern, targets) in options["paths"].as_object().into_iter().flatten() {
        let targets = targets.as_array().into_iter().flatten();
        let targets = targets.filter_map(|target| local(&from, target.as_str()?));
        aliases.paths.push((pattern.clone(), targets.collect()));
    }
}
