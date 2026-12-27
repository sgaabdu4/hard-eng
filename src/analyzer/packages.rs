use super::{CONFIG, OPTIONS};
use crate::git;
use crate::key::{Repair, Unnamed};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use url::Url;
use yaml_serde::Value;

pub(super) fn there(path: &Path) -> bool {
    !matches!(fs::symlink_metadata(path), Err(e) if e.kind() == ErrorKind::NotFound)
}

/// The folders of the links that the Flutter tool makes to the packages of plugins.
const TOOL_LINKS: [&str; 6] = [
    "windows/flutter/ephemeral/.plugin_symlinks",
    "linux/flutter/ephemeral/.plugin_symlinks",
    "ios/.symlinks/plugins",
    "macos/Flutter/ephemeral/.symlinks/plugins",
    "ios/Flutter/ephemeral/Packages/.packages",
    "macos/Flutter/ephemeral/Packages/.packages",
];

fn hidden(rest: &Path) -> bool {
    rest.components().any(
        |part| matches!(part, Component::Normal(name) if name.as_encoded_bytes().starts_with(b".")),
    )
}

/// The package list that Dart finds first, from a folder up. It gives the names in the files of that folder their meaning.
pub(super) struct List {
    pub(super) dir: PathBuf,
    /// Each package folder as the list names it, with its real folder.
    roots: BTreeMap<PathBuf, PathBuf>,
    pub(super) folders: BTreeMap<String, PathBuf>,
    libraries: BTreeMap<String, Url>,
    /// The folder of the list, which is the workspace root for Dart.
    pub(super) holder: PathBuf,
}

/// The list of the app and those of the packages inside it that have their own, such as `example`.
pub(super) struct Packages {
    pub(super) roots: BTreeMap<PathBuf, PathBuf>,
    real: BTreeSet<PathBuf>,
    own: List,
    inner: Vec<List>,
    top: PathBuf,
}

impl List {
    pub(super) fn read(app: &Path, top: &Path) -> Result<Self, String> {
        let holder = app
            .ancestors()
            .find(|dir| there(&dir.join(CONFIG)))
            .ok_or_else(|| format!("no {CONFIG}. Run `dart pub get`"))?;
        let name = git::shown(&holder.join(CONFIG));
        if !holder.starts_with(top) {
            return Err(format!("{name} lies above the repository"));
        }
        let bytes = git::read_project_file(holder, CONFIG)
            .ok_or_else(|| format!("{name} is no regular file of the project"))?;
        let config: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("{name}: {e}"))?;
        if config["configVersion"] != 2 {
            return Err("unsupported package config".into());
        }
        let base = Url::from_file_path(holder.join(CONFIG)).map_err(|()| CONFIG)?;
        let mut roots = BTreeMap::new();
        let mut libraries = BTreeMap::new();
        let mut folders = BTreeMap::new();
        for entry in config["packages"].as_array().ok_or("no package list")? {
            let uri = base
                .join(entry["rootUri"].as_str().ok_or("missing package root")?)
                .map_err(|e| e.to_string())?;
            let dir = uri.to_file_path().map_err(|()| "non-file package root")?;
            let real = dir
                .canonicalize()
                .ok()
                .filter(|real| real.is_dir())
                .ok_or_else(|| format!("missing package root {}", git::shown(&dir)))?;
            let name = entry["name"].as_str().ok_or("missing package name")?;
            let base = Url::from_directory_path(&dir).map_err(|()| CONFIG)?;
            let library = match entry.get("packageUri") {
                Some(value) => base
                    .join(value.as_str().ok_or(CONFIG)?)
                    .map_err(|e| e.to_string())?,
                None => base,
            };
            let library = library.to_file_path().map_err(|()| CONFIG)?;
            if !library.starts_with(&dir) || library.starts_with(dir.join(".git")) {
                return Err(format!("package library outside {}", git::shown(&dir)));
            }
            let library = Url::from_directory_path(library).map_err(|()| CONFIG)?;
            if libraries.insert(name.to_owned(), library).is_some() {
                return Err(format!("duplicate package {name}"));
            }
            folders.insert(name.to_owned(), dir.clone());
            roots.insert(dir, real);
        }
        if !roots.contains_key(app) {
            return Err("package config omits the app".into());
        }
        Ok(Self {
            dir: app.to_owned(),
            roots,
            folders,
            libraries,
            holder: holder.to_owned(),
        })
    }

    fn built(&self) -> PathBuf {
        self.holder.join(".dart_tool/build/generated")
    }

    /// Dart reads a file in the folder of build_runner as if it lay in its package.
    fn source(&self, file: &Path) -> Option<PathBuf> {
        let rest = file.strip_prefix(self.built()).ok()?;
        let name = rest.iter().next()?;
        let folder = self.folders.get(name.to_str()?)?;
        Some(folder.join(rest.strip_prefix(name).ok()?))
    }

    pub(super) fn resolve(&self, file: &Path, uri: &str) -> Option<PathBuf> {
        let url = if let Some(spec) = uri.strip_prefix("package:") {
            let (name, path) = spec.split_once('/')?;
            self.libraries.get(name)?.join(path).ok()?
        } else {
            return beside(file, uri);
        };
        local(&url)
    }
}

fn beside(file: &Path, uri: &str) -> Option<PathBuf> {
    local(&Url::from_file_path(file).ok()?.join(uri).ok()?)
}

fn local(url: &Url) -> Option<PathBuf> {
    let path = url.to_file_path().ok()?;
    (!path.components().any(|part| part == Component::ParentDir)).then_some(path)
}

/// The files that the settings in `file` include, for the package in `app`.
pub(crate) fn included(app: &Path, top: &Path, file: &Path, settings: &Value) -> Vec<PathBuf> {
    let uris = list(settings.get("include")).iter();
    uris.filter_map(Value::as_str)
        .filter_map(|uri| {
            if uri.starts_with("package:") {
                Packages::read(app, top).ok()?.of(file).resolve(file, uri)
            } else {
                beside(file, uri)
            }
        })
        .collect()
}

/// The folders below the app with a manifest and a package list of their own.
fn inner(app: &Path) -> Result<Vec<PathBuf>, String> {
    let files = git::tree_files(app, ".").map_err(|e| e.0)?;
    let dirs = files.iter().filter_map(|file| {
        let dir = file.strip_suffix("/pubspec.yaml")?;
        (!hidden(Path::new(dir))).then(|| app.join(dir))
    });
    Ok(dirs.filter(|dir| there(&dir.join(CONFIG))).collect())
}

impl Packages {
    pub(super) fn read(app: &Path, top: &Path) -> Result<Self, String> {
        let own = List::read(app, top)?;
        // Without its list such a package stays a nested one, which `nested` refuses when Dart reads it.
        let inner: Vec<List> = inner(app)?
            .iter()
            .filter_map(|dir| List::read(dir, top).ok())
            .collect();
        let mut roots = own.roots.clone();
        roots.extend(inner.iter().flat_map(|list| list.roots.clone()));
        Ok(Self {
            real: roots.values().cloned().collect(),
            roots,
            own,
            inner,
            top: top.to_owned(),
        })
    }

    fn lists(&self) -> impl Iterator<Item = &List> {
        std::iter::once(&self.own).chain(&self.inner)
    }

    /// The list for a file that Dart reads by itself. What such a file reads takes its names from the same list.
    pub(super) fn of(&self, file: &Path) -> &List {
        self.lists()
            .filter(|list| file.starts_with(&list.dir) || file.starts_with(list.built()))
            .max_by_key(|list| list.dir.components().count())
            .unwrap_or(&self.own)
    }

    pub(super) fn source(&self, file: &Path) -> Option<PathBuf> {
        self.of(file).source(file)
    }

    pub(super) fn in_repository(&self, path: &Path) -> bool {
        path.starts_with(&self.top)
    }

    /// The real package folders outside the repository.
    pub(super) fn outside(&self) -> impl Iterator<Item = &PathBuf> {
        self.real.iter().filter(|dir| !dir.starts_with(&self.top))
    }

    /// A place counts only when its real path lies in a folder that the key covers.
    pub(super) fn covered(&self, path: &Path) -> bool {
        path.canonicalize().is_ok_and(|real| {
            real.ancestors()
                .filter(|dir| *dir == self.top || self.real.contains(*dir))
                .any(|dir| !real.starts_with(dir.join(".git")))
        })
    }

    /// The Flutter tool rewrites these links on each run, and Dart finds the packages behind them by the list.
    pub(super) fn tool_link(&self, link: &Path, app: &Path) -> bool {
        let shown = |dir: &Path| dir.strip_prefix(&self.top).is_ok_and(|rest| !hidden(rest));
        shown(app)
            && link.parent().is_some_and(|folder| {
                self.real
                    .iter()
                    .filter(|dir| shown(dir))
                    .filter_map(|dir| folder.strip_prefix(dir).ok())
                    .any(|rest| TOOL_LINKS.iter().any(|place| rest == Path::new(place)))
            })
    }

    fn holds(&self, dir: &Path) -> bool {
        self.roots.contains_key(dir) || self.real.contains(dir)
    }

    /// Dart can give the names in such a package another meaning than the list of the app does.
    pub(super) fn nested(&self, file: &Path, app: &Path, markers: &[&str]) -> Result<(), String> {
        for dir in file.ancestors().skip(1) {
            let inside = dir.starts_with(app) && dir != app;
            let listed = self.holds(dir);
            let has_known_list = self.inner.iter().any(|list| list.dir == dir);
            if dir == app || has_known_list || !inside && (listed || dir.starts_with(&self.top)) {
                break;
            }
            for name in markers {
                let marker = dir.join(name);
                if there(&marker) && !(listed && *name == "pubspec.yaml") {
                    return Err(format!(
                        "{} is under a nested package at {}",
                        git::shown(file),
                        git::shown(&marker)
                    ));
                }
            }
            if listed {
                break;
            }
        }
        Ok(())
    }

    /// Dart looks for the files that a manifest names, so each text that is a path out of the known folders counts.
    fn manifest(&self, path: &Path) -> Result<(), Unnamed> {
        let folder = path.parent().unwrap_or(path);
        let manifest = yaml(path)?;
        let mut pending = vec![&manifest];
        while let Some(value) = pending.pop() {
            match value {
                Value::Sequence(values) => pending.extend(values),
                Value::Mapping(values) => pending.extend(values.values()),
                Value::Tagged(value) => pending.push(&value.value),
                Value::String(text) if self.leads_out(folder, text) => {
                    return Err(Repair::ProjectFile.refuse(format!(
                        "{} names {text} outside analyzer inputs",
                        git::shown(path)
                    )));
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn leads_out(&self, folder: &Path, text: &str) -> bool {
        let joined = folder.join(text);
        let mut plain = PathBuf::new();
        for part in joined.components() {
            if part == Component::ParentDir {
                plain.pop();
            } else {
                plain.push(part);
            }
        }
        [joined, plain].iter().any(|path| {
            let known = path.ancestors().find(|place| place.exists());
            known.is_none_or(|place| !self.covered(place))
        })
    }

    fn settings(&self, path: &Path) -> Result<Value, Unnamed> {
        self.settings_by(self.of(path), path, &mut BTreeSet::new())
    }

    fn settings_by(
        &self,
        list_of: &List,
        path: &Path,
        chain: &mut BTreeSet<PathBuf>,
    ) -> Result<Value, Unnamed> {
        let shown = git::shown(path);
        if !chain.insert(path.to_owned()) {
            return Err(Repair::Read.refuse(format!("{shown} includes itself")));
        }
        let settings = yaml(path)?;
        for layer in layers(&settings) {
            for value in list(layer.get("include")) {
                let uri = value.as_str().ok_or_else(|| {
                    Repair::Read.refuse(format!("an include in {shown} is no text"))
                })?;
                let target = list_of
                    .resolve(path, uri)
                    .filter(|target| target.is_file() && self.covered(target))
                    .ok_or_else(|| {
                        Repair::ProjectFile.refuse(format!("unresolved include {uri} in {shown}"))
                    })?;
                self.settings_by(list_of, &target, chain)?;
            }
        }
        chain.remove(path);
        Ok(settings)
    }

    /// The plugins that the settings of the app name. The analyzer starts without them, so they are only told.
    pub(super) fn plugins(app: &Path, top: &Path) -> BTreeSet<String> {
        let by_file = Self::plugins_by_file(app, top);
        by_file.into_iter().flat_map(|(_, names)| names).collect()
    }

    /// The plugins that each settings file names, also through the files that it includes.
    pub(super) fn plugins_by_file(app: &Path, top: &Path) -> Vec<(PathBuf, BTreeSet<String>)> {
        let packages = Self::read(app, top).ok();
        let above = app.ancestors().take_while(|dir| dir.starts_with(top));
        let first = above.map(|dir| dir.join(OPTIONS)).find(|path| there(path));
        let below = git::tree_files(app, ".").unwrap_or_default();
        let below = below
            .into_iter()
            .filter(|file| Path::new(file).ends_with(OPTIONS) && !hidden(Path::new(file)))
            .map(|file| app.join(file));
        let mut by_file = Vec::new();
        for entry in first.into_iter().chain(below) {
            let mut found = BTreeSet::new();
            let list_of = packages.as_ref().map(|packages| packages.of(&entry));
            let mut seen = BTreeSet::new();
            let mut pending = vec![entry.clone()];
            while let Some(path) = pending.pop() {
                let Some(settings) = yaml(&path).ok().filter(|_| seen.insert(path.clone())) else {
                    continue;
                };
                for layer in layers(&settings) {
                    let parts = layer.get("analyzer").map(layers).unwrap_or_default();
                    let parts = std::iter::once(layer).chain(parts);
                    found.extend(parts.filter_map(|part| part.get("plugins")).flat_map(names));
                    let includes = list(layer.get("include")).iter().filter_map(Value::as_str);
                    pending.extend(includes.filter_map(|uri| match list_of {
                        Some(list_of) => list_of.resolve(&path, uri),
                        None => Some(path.with_file_name(uri)),
                    }));
                }
            }
            by_file.push((entry, found));
        }
        by_file
    }
}

pub(super) fn yaml(path: &Path) -> Result<Value, Unnamed> {
    let shown = git::shown(path);
    let bytes =
        fs::read(path).map_err(|e| Repair::Read.refuse(format!("{shown} cannot be read: {e}")))?;
    yaml_serde::from_slice(&bytes)
        .map_err(|_| Repair::Read.refuse(format!("{shown} cannot be read as YAML")))
}

pub(super) fn list(value: Option<&Value>) -> &[Value] {
    match value {
        None | Some(Value::Null) => &[],
        Some(Value::Sequence(values)) => values,
        Some(value) => std::slice::from_ref(value),
    }
}

/// Dart reads `<<` as a plain key. What it names is judged too, so no reader of merges can see more.
pub(super) fn layers(value: &Value) -> Vec<&Value> {
    let mut found = vec![value];
    let mut at = 0;
    while let Some(layer) = found.get(at) {
        found.extend(list(layer.get("<<")));
        at += 1;
    }
    found
}

fn names(plugins: &Value) -> Vec<String> {
    let name = |value: &Value| value.as_str().unwrap_or("without a name").to_owned();
    match plugins {
        Value::Null => Vec::new(),
        Value::Sequence(all) => all.iter().map(name).collect(),
        Value::Mapping(all) => all.keys().map(name).collect(),
        one => vec![name(one)],
    }
}

/// The part of the app that the analyzer reads by itself.
pub(super) struct Scope {
    app: PathBuf,
    excluded: Vec<PathBuf>,
    built: Vec<PathBuf>,
}

impl Scope {
    pub(super) fn read(app: &Path, packages: &Packages) -> Result<Self, Unnamed> {
        let mut scope = Self {
            app: app.to_owned(),
            excluded: Vec::new(),
            built: packages.lists().map(List::built).collect(),
        };
        let first = |dir: &Path| {
            dir.ancestors()
                .map(|dir| dir.join(OPTIONS))
                .find(|path| there(path))
        };
        let judged = |path: &Path| {
            if !path.starts_with(&packages.top) {
                return Err(Repair::ProjectFile
                    .refuse(format!("{} lies above the repository", git::shown(path))));
            }
            packages.settings(path)
        };
        let Some(path) = first(app) else {
            return Ok(scope);
        };
        let settings = judged(&path)?;
        // Dart takes the exclude list of the workspace root too.
        if let Some(root) = first(&packages.own.holder).filter(|root| *root != path) {
            judged(&root)?;
        }
        let exclude = settings
            .get("analyzer")
            .and_then(|analyzer| analyzer.get("exclude"));
        for pattern in list(exclude).iter().filter_map(Value::as_str) {
            if let Some(folder) = pattern.strip_suffix("/**")
                && plain(folder)
            {
                let folder = path.with_file_name(folder);
                if folder.starts_with(app) && folder != app {
                    scope.excluded.push(folder);
                }
            }
        }
        Ok(scope)
    }

    fn reads(&self, path: &Path) -> bool {
        path.strip_prefix(&self.app).is_ok_and(|rest| !hidden(rest))
            && !self.excluded.iter().any(|dir| path.starts_with(dir))
    }

    /// Judges one entry of the repository and gives each Dart file that Dart reads there by itself.
    pub(super) fn judge(
        &self,
        path: &Path,
        is_link: bool,
        packages: &Packages,
        inspect: &mut dyn FnMut(&Path),
    ) -> Result<(), Unnamed> {
        let is_built = self.built.iter().any(|dir| path.starts_with(dir));
        if is_link && (is_built || self.built.iter().any(|dir| dir.starts_with(path))) {
            return Err(Repair::Link.refuse(format!(
                "{} is a link in the folder of built files",
                git::shown(path)
            )));
        }
        if !is_built && !self.reads(path) {
            return Ok(());
        }
        if is_link && path.is_dir() {
            return self.behind(path, packages, inspect);
        }
        if !is_built {
            self.file(path, packages)?;
        }
        if path.extension().is_some_and(|ext| ext == "dart") {
            inspect(path);
        }
        Ok(())
    }

    /// The walk notes a link and stays outside, but Dart goes in and reads each file at the place of the link.
    fn behind(
        &self,
        folder: &Path,
        packages: &Packages,
        inspect: &mut dyn FnMut(&Path),
    ) -> Result<(), Unnamed> {
        let failed = |e: std::io::Error| {
            Repair::Read.refuse(format!("{} cannot be read: {e}", git::shown(folder)))
        };
        for entry in fs::read_dir(folder).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let path = entry.path();
            let kind = entry.file_type().map_err(failed)?;
            if !self.reads(&path) {
                continue;
            }
            if kind.is_dir() {
                self.behind(&path, packages, inspect)?;
            } else if kind.is_symlink() && path.is_dir() {
                return Err(Repair::Link.refuse(format!(
                    "{} is a folder link behind a link",
                    git::shown(&path)
                )));
            } else {
                self.judge(&path, false, packages, inspect)?;
            }
        }
        Ok(())
    }

    /// The settings file that counts for the app itself was judged before.
    fn file(&self, path: &Path, packages: &Packages) -> Result<(), Unnamed> {
        if path.ends_with("pubspec.yaml") {
            return packages.manifest(path);
        }
        if !path.ends_with(OPTIONS) || path.parent() == Some(&self.app) {
            return Ok(());
        }
        packages
            .nested(path, &self.app, &[CONFIG])
            .map_err(|why| Repair::ProjectFile.refuse(why))?;
        packages.settings(path).map(drop)
    }
}

/// A pattern of names alone means the same folder in each reader of globs.
fn plain(folder: &str) -> bool {
    folder.split('/').all(|name| {
        !matches!(name, "" | "." | "..")
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    })
}
