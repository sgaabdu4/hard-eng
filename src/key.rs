use crate::bunfig;
use crate::git;
use crate::graph;
use crate::jobs;
use crate::jsonc;
use crate::tools::sha256_hex;
use crate::work::{self, KEPT_ENV, TEST_ENV, TOOL_ENV};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const FORMAT: &str = "hard-eng-store 1";
const BUNFIG: &str = "bunfig.toml";
const SETTINGS: [&str; 4] = [BUNFIG, "package.json", "tsconfig.json", "jsconfig.json"];
const ABOVE_ROOT: [&str; 4] = [
    "package.json",
    "tsconfig.json",
    "jsconfig.json",
    "node_modules",
];
const MODE_BITS: u32 = 0o7777;
const EXTENDS_LIMIT: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unnamed(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub key: String,
    pub files: usize,
    packages: BTreeSet<String>,
    other_inputs: String,
    extras: BTreeMap<String, String>,
}

impl Named {
    pub(crate) fn change(&self, store: &crate::store::Store, hit: bool) -> Option<String> {
        let dir = store.dir().join("install-inputs");
        let path = dir.join(&self.other_inputs);
        let previous = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<BTreeMap<String, String>>(&bytes).ok());
        if self.extras.is_empty() && previous.is_none() {
            return None;
        }
        if previous.as_ref() != Some(&self.extras)
            && store.dir().join(&self.key).is_dir()
            && fs::create_dir_all(&dir).is_ok()
        {
            let temp = store.dir().join(format!(
                "incoming-{}-{}",
                std::process::id(),
                work::unique()
            ));
            if let Ok(bytes) = serde_json::to_vec(&self.extras)
                && fs::write(&temp, bytes).is_ok()
            {
                let _ = fs::rename(temp, &path);
            }
        }
        if hit {
            return None;
        }
        let prior = previous.or_else(|| {
            store
                .dir()
                .join(&self.other_inputs)
                .is_dir()
                .then(BTreeMap::new)
        })?;
        let changed = prior
            .keys()
            .chain(self.extras.keys())
            .filter(|path| prior.get(*path) != self.extras.get(*path))
            .min()?;
        Some(format!("result store: miss (S2: {changed})"))
    }
}

pub struct Start<'a> {
    pub folder: &'a str,
    pub paths: &'a [String],
    pub expected: &'a BTreeSet<String>,
}

pub struct Inputs<'a> {
    pub root: &'a Path,
    pub base: &'a str,
    pub bun: &'a str,
    pub flags: &'a [&'a str],
    pub packages: &'a BTreeSet<String>,
    pub starts: Vec<Start<'a>>,
    pub left_out: &'a [PathBuf],
}

#[derive(Default)]
struct Text {
    body: String,
    files: usize,
    extras: BTreeMap<String, String>,
}

impl Text {
    fn finish(mut self, packages: BTreeSet<String>) -> Named {
        let other_inputs = sha256_hex(self.body.as_bytes());
        let key = if self.extras.is_empty() {
            other_inputs.clone()
        } else {
            for (path, digest) in &self.extras {
                self.body
                    .push_str(&format!("install {path:?} {digest:?}\n"));
            }
            sha256_hex(self.body.as_bytes())
        };
        Named {
            key,
            files: self.files,
            packages,
            other_inputs,
            extras: self.extras,
        }
    }

    fn line(&mut self, words: &[&str]) {
        for word in words {
            self.body.push_str(&format!("{word:?} "));
        }
        self.body.push('\n');
    }
}

fn unnamed(why: impl Into<String>) -> Unnamed {
    Unnamed(why.into())
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

fn text_of(path: &Path) -> Result<&str, Unnamed> {
    git::path_text(path).map_err(|error| unnamed(error.0))
}

struct Pin {
    name: String,
    version: String,
    required: bool,
    peers: bool,
}

type Pins = BTreeMap<String, Pin>;

fn registry_version(text: &str) -> bool {
    let (version, suffix) = text
        .split_once('-')
        .map_or((text, None), |(v, s)| (v, Some(s)));
    version.split('.').count() == 3
        && version.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|c| c.is_ascii_digit())
                && (part == "0" || !part.starts_with('0'))
        })
        && suffix.is_none_or(|s| {
            s.split('.').all(|part| {
                !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            })
        })
}

fn registry_pin(entry: &[Value]) -> Option<Pin> {
    let [
        Value::String(package),
        Value::String(registry),
        Value::Object(meta),
        Value::String(hash),
    ] = entry
    else {
        return None;
    };
    let (name, version) = package.rsplit_once('@')?;
    let digest = hash.strip_prefix("sha512-")?.strip_suffix("==")?;
    if !registry_version(version)
        || !(registry.is_empty()
            || registry.starts_with("https://")
            || registry.starts_with("http://"))
        || digest.len() != 86
        || !digest
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/'))
    {
        return None;
    }
    let (os, cpu) = crate::tools::platform()?.split_once('-')?;
    let required = meta.get("os").and_then(Value::as_str).is_none_or(|target| {
        !matches!(
            target,
            "linux"
                | "darwin"
                | "win32"
                | "android"
                | "freebsd"
                | "aix"
                | "openbsd"
                | "sunos"
                | "none"
        ) || target == os
    }) && meta
        .get("cpu")
        .and_then(Value::as_str)
        .is_none_or(|target| {
            !matches!(target, "arm" | "arm64" | "x64" | "ppc64" | "s390x" | "none") || target == cpu
        });
    Some(Pin {
        name: name.to_owned(),
        version: version.to_owned(),
        required,
        peers: meta.contains_key("peerDependencies"),
    })
}

fn package_name(key: &str) -> String {
    let mut parts = key.rsplit('/');
    let leaf = parts.next().unwrap_or(key);
    match parts.next() {
        Some(scope) if scope.starts_with('@') => format!("{scope}/{leaf}"),
        _ => leaf.to_owned(),
    }
}

fn dependencies(root: &Path, packages: &BTreeSet<String>) -> Result<Pins, Unnamed> {
    for other in [
        "bun.lockb",
        "package-lock.json",
        "npm-shrinkwrap.json",
        "pnpm-lock.yaml",
        "yarn.lock",
    ] {
        if fs::symlink_metadata(root.join(other)).is_ok() {
            return Err(unnamed(format!("S1 list 1: unexpected lock {other}")));
        }
    }
    let lock = git::read_project_file(root, "bun.lock")
        .and_then(|bytes| jsonc::parse(std::str::from_utf8(&bytes).ok()?))
        .filter(|lock| lock["lockfileVersion"] == 2)
        .ok_or_else(|| unnamed("S1 list 1: missing or unsupported bun.lock"))?;
    if lock.get("patchedDependencies").is_some() {
        return Err(unnamed("S1 list 1: patchedDependencies in bun.lock"));
    }
    let entries = lock["packages"]
        .as_object()
        .ok_or_else(|| unnamed("S1 list 1: no packages in bun.lock"))?;
    let mut pins = Pins::new();
    for (key, entry) in entries {
        let name = package_name(key);
        let refuse = || unnamed(format!("S1 list 1: unproven package {name:?} in bun.lock"));
        let fields = entry.as_array().ok_or_else(refuse)?;
        if let [Value::String(package)] = fields.as_slice()
            && let Some(dir) = package.strip_prefix(&format!("{name}@workspace:"))
            && packages.contains(dir)
            && lock["workspaces"][dir]["name"] == name
            && git::is_project_file(root, &join(dir, "package.json"))
        {
            continue;
        }
        let pin = registry_pin(fields)
            .filter(|pin| pin.name == name)
            .ok_or_else(refuse)?;
        let id = format!("{}@{}", name.replace('/', "+"), pin.version);
        pins.insert(id, pin);
    }
    Ok(pins)
}

fn installed_package(
    root: &Path,
    path: &str,
    folder: &str,
    pins: &mut Pins,
) -> Result<String, Unnamed> {
    let (id, peers) = match folder.rsplit_once('+') {
        Some((id, hash)) if hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) => {
            (id, true)
        }
        _ => (folder, false),
    };
    let refuse = || {
        let unscoped = folder.trim_start_matches('@');
        let name = match unscoped.split_once('@') {
            Some((name, _)) if folder.starts_with('@') => format!("@{}", name.replace('+', "/")),
            Some((name, _)) => name.to_owned(),
            None => "node_modules/.bun".to_owned(),
        };
        unnamed(format!("S1 list 2: unproven install {name:?}"))
    };
    let pin = pins
        .get_mut(id)
        .filter(|pin| !peers || pin.peers)
        .ok_or_else(refuse)?;
    let package = format!("{path}/node_modules/{}", pin.name);
    let manifest = git::read_project_file(root, &join(&package, "package.json"))
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .ok_or_else(refuse)?;
    if manifest["name"] != pin.name || manifest["version"] != pin.version {
        return Err(refuse());
    }
    pin.required = false;
    Ok(package)
}

pub struct Snapshot {
    text: Text,
    packages: BTreeSet<String>,
}

impl Snapshot {
    pub fn finish(mut self, tree: &str) -> Named {
        self.text.line(&["tree", tree]);
        self.text.finish(self.packages)
    }
}

pub fn snapshot(inputs: &Inputs<'_>) -> Result<Snapshot, Unnamed> {
    let mut text = Text::default();
    header(inputs, &mut text);
    above_root(inputs.root)?;
    let packages = graph::packages(inputs.root);
    let pins = dependencies(inputs.root, &packages)?;
    let closure = graph::with_dependencies(inputs.root, inputs.packages).ok_or_else(|| {
        unnamed("the package graph cannot name the packages that the tests depend on")
    })?;
    let top = git::repository(inputs.root).map_err(|e| unnamed(e.0))?;
    if inputs.left_out.iter().any(|path| path.starts_with(&top)) {
        return Err(unnamed("the store or records folder is inside the project"));
    }
    folders(&top, inputs.root, Some(&packages), &mut text)?;
    settings(inputs, &closure, &mut text)?;
    installed(inputs.root, &packages, pins, &mut text)?;
    Ok(Snapshot {
        text,
        packages: closure,
    })
}

pub fn coverage(
    loaded: &work::Loaded,
    test: &Named,
    reports: &[(String, PathBuf)],
) -> Result<String, Unnamed> {
    let mut text = Text::default();
    text.line(&[FORMAT, "job", jobs::COVERED, "rules", "1"]);
    text.line(&["test", &test.key]);
    text.line(&["base-to-tree", &loaded.base, &loaded.diff_identity]);
    text.line(&crate::covered::PROBE);
    for (folder, report) in reports {
        let digest = match fs::read(report) {
            Ok(bytes) => sha256_hex(&bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => "absent".to_owned(),
            Err(error) => return Err(unnamed(error.to_string())),
        };
        text.line(&["lcov", folder, &digest]);
    }
    let packages = loaded.pick.packages();
    for package in &packages {
        text.line(&["picked", package]);
    }
    let mut dirs = BTreeSet::new();
    for change in &loaded.changes {
        let path = &change.path;
        if change.deleted || !crate::covered::counted(&packages, path) {
            continue;
        }
        if !git::is_project_file(&loaded.root, path)
            || graph::owner(test.packages.iter(), path).is_none()
        {
            return Err(unnamed(format!("{path} is outside the named source files")));
        }
        let (digest, mode) = digest_of(&loaded.root.join(path))?;
        text.line(&["source", path, &format!("{mode:o}"), &digest]);
        for parent in Path::new(path).ancestors().skip(1) {
            dirs.insert(text_of(parent)?.to_owned());
        }
    }
    let mut settings = config_paths(&loaded.root, &dirs)?;
    settings.extend(env_files(&loaded.root, "")?);
    write_settings(&loaded.root, &settings, &mut text)?;
    Ok(sha256_hex(text.body.as_bytes()))
}

pub struct Check<'a> {
    pub root: &'a Path,
    pub tree: &'a str,
    pub base: &'a str,
    pub bun: &'a str,
    pub packages: &'a BTreeSet<String>,
    pub files: &'a [String],
}

pub fn check(inputs: &Check<'_>, job: &str, flags: &[&str], rules: &str) -> Result<Named, Unnamed> {
    let mut text = Text::default();
    text.line(&[FORMAT, "job", job, "rules", "1", rules]);
    tool_header(&mut text, inputs.bun, flags, &[]);
    text.line(&["tree", inputs.tree]);
    text.line(&["base", inputs.base]);
    let root = inputs.root;
    above_root(root)?;
    let pins = dependencies(root, inputs.packages)?;
    let mut dirs = BTreeSet::from([String::new()]);
    for path in inputs.files {
        text.line(&["path", path]);
        for dir in Path::new(path).ancestors().skip(1) {
            dirs.insert(text_of(dir)?.to_owned());
        }
    }
    let mut wanted = config_paths(root, &dirs)?;
    wanted.extend(env_files(root, "")?);
    wanted.extend(inputs.files.iter().cloned());
    wanted.insert("bun.lock".to_owned());
    write_settings(root, &wanted, &mut text)?;
    installed(root, inputs.packages, pins, &mut text)?;
    let top = git::repository(root).map_err(|e| unnamed(e.0))?;
    if job == jobs::TYPES || root != top {
        folders(&top, root, None, &mut text)?;
    }
    Ok(text.finish(BTreeSet::new()))
}

fn kept_value(name: &str) -> String {
    match std::env::var_os(name) {
        None => "unset".to_owned(),
        Some(_) if name == "TMPDIR" => git::shown(&git::temp_dir()),
        Some(value) => value.as_encoded_bytes().escape_ascii().to_string(),
    }
}

fn tool_header(text: &mut Text, bun: &str, flags: &[&str], extra: &[(&str, &str)]) {
    text.line(&["program", env!("CARGO_PKG_VERSION"), env!("PROGRAM_BUILD")]);
    text.line(&["platform", std::env::consts::OS, std::env::consts::ARCH]);
    text.line(&["tool", "bun", bun]);
    for flag in flags {
        text.line(&["flag", flag]);
    }
    for name in KEPT_ENV {
        text.line(&["kept", name, &kept_value(name)]);
    }
    for (name, value) in TOOL_ENV.iter().chain(extra) {
        text.line(&["fixed", name, value]);
    }
}

fn header(inputs: &Inputs<'_>, text: &mut Text) {
    text.line(&[FORMAT, "job", jobs::TEST]);
    tool_header(text, inputs.bun, inputs.flags, &TEST_ENV);
    text.line(&["base", inputs.base]);
    for (number, start) in inputs.starts.iter().enumerate() {
        text.line(&["start", &number.to_string(), start.folder]);
        for path in start.paths {
            text.line(&["path", path]);
        }
        for test in start.expected {
            text.line(&["test", test]);
        }
    }
}

fn above_root(root: &Path) -> Result<(), Unnamed> {
    for dir in root.ancestors().skip(1) {
        for name in ABOVE_ROOT {
            let found = dir.join(name);
            if fs::symlink_metadata(&found).is_ok() {
                return Err(unnamed(format!(
                    "{} lies above the project root and Bun reads it",
                    git::shown(&found)
                )));
            }
        }
    }
    Ok(())
}

fn digest_of(path: &Path) -> Result<(String, u32), Unnamed> {
    let bytes = fs::read(path)
        .map_err(|error| unnamed(format!("{} cannot be read: {error}", git::shown(path))))?;
    let mode = fs::metadata(path)
        .map_err(|error| unnamed(format!("{} cannot be read: {error}", git::shown(path))))?
        .permissions()
        .mode()
        & MODE_BITS;
    Ok((sha256_hex(&bytes), mode))
}

fn folders(
    root: &Path,
    project: &Path,
    separate_installs: Option<&BTreeSet<String>>,
    text: &mut Text,
) -> Result<(), Unnamed> {
    let mut files = Vec::new();
    let prefix = project
        .strip_prefix(root)
        .map_err(|_| unnamed("project is outside the repository"))?;
    if root != project {
        text.line(&["project", text_of(prefix)?]);
    }
    walk(root, prefix, "", separate_installs, &mut files, text)?;
    text.files += files.len();
    let workers = files.len().div_ceil(256).clamp(1, 4);
    std::thread::scope(|scope| {
        let mut tasks = Vec::new();
        for slot in 0..workers {
            let paths = files.iter().skip(slot).step_by(workers);
            tasks.push(scope.spawn(move || {
                let mut part = String::new();
                for path in paths {
                    let (digest, mode) = digest_of(&root.join(path))?;
                    part.push_str(&format!("file {path:?} {mode:o} {digest}\n"));
                }
                Ok::<_, Unnamed>(part)
            }));
        }
        for task in tasks {
            let part = task
                .join()
                .map_err(|_| unnamed("a file could not be hashed"))??;
            text.body.push_str(&part);
        }
        Ok(())
    })
}

fn walk(
    root: &Path,
    prefix: &Path,
    dir: &str,
    separate_installs: Option<&BTreeSet<String>>,
    files: &mut Vec<String>,
    text: &mut Text,
) -> Result<(), Unnamed> {
    for (name, kind) in listing(&root.join(dir))? {
        if name == ".git" {
            if dir.is_empty() {
                continue;
            }
            return Err(unnamed(format!(
                "{dir} is a submodule or nested repository"
            )));
        }
        if name == "node_modules"
            && let Ok(local) = Path::new(dir).strip_prefix(prefix)
            && separate_installs.is_some_and(|packages| {
                local.as_os_str().is_empty() || packages.contains(&git::shown(local))
            })
        {
            continue;
        }
        let relative = join(dir, &name);
        match kind {
            Kind::Link => {
                if !prefix.as_os_str().is_empty()
                    && Path::new(&relative).starts_with(prefix)
                    && !root
                        .join(&relative)
                        .canonicalize()
                        .is_ok_and(|p| p.starts_with(root.join(prefix)))
                {
                    return Err(unnamed(format!(
                        "R2: the link {relative} points outside the project"
                    )));
                }
                let rule = if Path::new(&relative).starts_with(prefix) {
                    "R2"
                } else {
                    "R3"
                };
                let line = link_line(root, &relative, separate_installs.is_none())
                    .map_err(|Unnamed(why)| unnamed(format!("{rule}: {why}")))?;
                text.body.push_str(&line);
            }
            Kind::Folder => {
                text.line(&["folder", &relative]);
                walk(root, prefix, &relative, separate_installs, files, text)?;
            }
            Kind::Other => files.push(relative),
        }
    }
    Ok(())
}

fn link_line(root: &Path, relative: &str, includes_installs: bool) -> Result<String, Unnamed> {
    let full = root.join(relative);
    let link = fs::read_link(&full)
        .map_err(|error| unnamed(format!("{relative} cannot be read: {error}")))?;
    let target = fs::canonicalize(&full)
        .map_err(|_| unnamed(format!("the link {relative} points at nothing")))?;
    if !target.starts_with(root) {
        return Err(unnamed(format!(
            "the link {relative} points outside the project"
        )));
    }
    let resolved = target
        .strip_prefix(root)
        .map_err(|_| unnamed("link leaves the project"))?;
    if resolved.starts_with(".git")
        || (!includes_installs && work::has_modules_folder(text_of(resolved)?))
    {
        return Err(unnamed(format!(
            "the link {relative} points outside the named files"
        )));
    }
    if target.is_dir() && target != root {
        return Ok(format!(
            "{:?}\n",
            ["folder link", relative, text_of(&link)?, text_of(resolved)?]
        ));
    }
    let regular = fs::metadata(&target).is_ok_and(|found| found.is_file());
    if !regular {
        return Err(unnamed(format!(
            "the link {relative} points at something that is not a regular file"
        )));
    }
    let (digest, _) = digest_of(&target)?;
    Ok(format!(
        "{:?} {digest}\n",
        ["link", relative, text_of(&link)?]
    ))
}

fn settings(
    inputs: &Inputs<'_>,
    closure: &BTreeSet<String>,
    text: &mut Text,
) -> Result<(), Unnamed> {
    let root = inputs.root;
    let mut dirs: BTreeSet<String> = BTreeSet::from([String::new()]);
    for dir in closure {
        let mut walked = String::new();
        for part in dir.split('/') {
            walked = join(&walked, part);
            dirs.insert(walked.clone());
        }
    }
    let mut wanted = config_paths(root, &dirs)?;
    for start in &inputs.starts {
        wanted.extend(env_files(root, start.folder)?);
        wanted.extend(preloads(root, start.folder)?);
    }
    wanted.insert("bun.lock".to_owned());
    write_settings(root, &wanted, text)
}

fn config_paths(root: &Path, dirs: &BTreeSet<String>) -> Result<BTreeSet<String>, Unnamed> {
    let mut wanted = BTreeSet::new();
    for dir in dirs {
        for name in SETTINGS {
            let relative = join(dir, name);
            if fs::symlink_metadata(root.join(&relative)).is_ok() {
                if name == "tsconfig.json" || name == "jsconfig.json" {
                    chase(root, &relative, &mut BTreeSet::new(), &mut wanted)?;
                }
                wanted.insert(relative);
            }
        }
    }
    Ok(wanted)
}

fn write_settings(root: &Path, wanted: &BTreeSet<String>, text: &mut Text) -> Result<(), Unnamed> {
    for relative in wanted {
        if !git::is_project_file(root, relative) {
            return Err(unnamed(format!(
                "{relative} is a link, or lies behind a link, or is not a regular file"
            )));
        }
        let (digest, mode) = digest_of(&root.join(relative))?;
        text.line(&["setting", relative, &format!("{mode:o}"), &digest]);
        text.files += 1;
    }
    Ok(())
}

fn env_files(root: &Path, folder: &str) -> Result<Vec<String>, Unnamed> {
    let listing = fs::read_dir(root.join(folder))
        .map_err(|error| unnamed(format!("the folder {folder} cannot be read: {error}")))?;
    let mut found = Vec::new();
    for entry in listing {
        let entry =
            entry.map_err(|error| unnamed(format!("the folder cannot be read: {error}")))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| unnamed(format!("a file name in {folder} is not UTF-8")))?;
        if name.starts_with(".env") {
            found.push(join(folder, &name));
        }
    }
    Ok(found)
}

fn preloads(root: &Path, folder: &str) -> Result<Vec<String>, Unnamed> {
    let file = join(folder, BUNFIG);
    let Some(bytes) = git::read_project_file(root, &file) else {
        return Ok(Vec::new());
    };
    let text =
        String::from_utf8(bytes).map_err(|_| unnamed(format!("{file} is not UTF-8 text")))?;
    let found =
        bunfig::preloads(&text).map_err(|why| unnamed(format!("{file} cannot be read: {why}")))?;
    found
        .into_iter()
        .map(|item| {
            item.path
                .as_deref()
                .and_then(|value| work::preload_target(root, folder, value))
                .ok_or_else(|| {
                    unnamed(format!(
                        "the preload {} in {file} is not a plain path to a project file",
                        item.value
                    ))
                })
        })
        .collect()
}

fn chase(
    root: &Path,
    relative: &str,
    seen: &mut BTreeSet<String>,
    found: &mut BTreeSet<String>,
) -> Result<(), Unnamed> {
    if !seen.insert(relative.to_owned()) {
        return Ok(());
    }
    if seen.len() > EXTENDS_LIMIT {
        return Err(unnamed(format!("{relative} extends too many files")));
    }
    let bytes = git::read_project_file(root, relative)
        .ok_or_else(|| unnamed(format!("{relative} is not a regular project file")))?;
    let value = String::from_utf8(bytes)
        .ok()
        .and_then(|text| jsonc::parse(&text))
        .ok_or_else(|| unnamed(format!("{relative} is not valid JSON")))?;
    let items: Vec<&str> = match value.get("extends") {
        None => return Ok(()),
        Some(Value::String(one)) => vec![one.as_str()],
        Some(Value::Array(many)) => many
            .iter()
            .map(|item| {
                item.as_str().ok_or_else(|| {
                    unnamed(format!("{relative} has an extends entry that is not text"))
                })
            })
            .collect::<Result<_, _>>()?,
        Some(_) => {
            return Err(unnamed(format!(
                "{relative} has an extends value that is not text"
            )));
        }
    };
    for item in items {
        if !item.ends_with(".json") {
            return Err(unnamed(format!(
                "{relative} extends {item} without an explicit .json file"
            )));
        }
        let target = extended_file(relative, item).ok_or_else(|| {
            unnamed(format!(
                "{relative} extends {item}, which is not a relative file inside the project"
            ))
        })?;
        found.insert(target.clone());
        chase(root, &target, seen, found)?;
    }
    Ok(())
}

fn extended_file(from: &str, item: &str) -> Option<String> {
    if !(item.starts_with("./") || item.starts_with("../")) {
        return None;
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in item.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

fn installed(
    root: &Path,
    packages: &BTreeSet<String>,
    mut pins: Pins,
    text: &mut Text,
) -> Result<(), Unnamed> {
    names_in(root, "node_modules", text, Layout::Modules, &mut pins)?;
    if !root.join("node_modules/.bun").is_dir() {
        return Err(unnamed(
            "S1 list 2: node_modules has no .bun folder, so nothing of Bun's isolated layout is installed",
        ));
    }
    if let Some(pin) = pins.values().find(|pin| pin.required) {
        return Err(unnamed(format!("S1 list 2: no install for {:?}", pin.name)));
    }
    for dir in packages {
        text.line(&["package", dir]);
        let own = join(dir, "node_modules");
        if fs::symlink_metadata(root.join(&own)).is_ok() {
            text.line(&["folder", &own]);
            names_in(root, &own, text, Layout::Modules, &mut pins)?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Folder,
    Link,
    Other,
}

fn listing(dir: &Path) -> Result<Vec<(String, Kind)>, Unnamed> {
    let read = fs::read_dir(dir).map_err(|_| {
        unnamed(format!(
            "{} cannot be read: nothing is installed",
            git::shown(dir)
        ))
    })?;
    let mut found = Vec::new();
    for entry in read {
        let entry = entry
            .map_err(|error| unnamed(format!("{} cannot be read: {error}", git::shown(dir))))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| unnamed(format!("a name in {} is not UTF-8", git::shown(dir))))?;
        let kind = entry
            .file_type()
            .map_err(|error| unnamed(format!("{} cannot be read: {error}", git::shown(dir))))?;
        let kind = if kind.is_symlink() {
            Kind::Link
        } else if kind.is_dir() {
            Kind::Folder
        } else if kind.is_file() {
            Kind::Other
        } else {
            return Err(unnamed(format!("{name} is not a regular file")));
        };
        found.push((name, kind));
    }
    found.sort();
    Ok(found)
}

fn install_link(root: &Path, path: &str) -> Result<String, Unnamed> {
    link_line(root, path, true).map_err(|Unnamed(why)| unnamed(format!("R2: {why}")))
}

enum Layout<'a> {
    Modules,
    Store,
    Contents,
    Wrapper(&'a str),
    Registry,
}

fn names_in(
    root: &Path,
    dir: &str,
    text: &mut Text,
    layout: Layout<'_>,
    pins: &mut Pins,
) -> Result<(), Unnamed> {
    let folder = root.join(dir);
    if matches!(layout, Layout::Modules) && folder.is_symlink() {
        text.line(&["install", &install_link(root, dir)?]);
        return Ok(());
    }
    for (name, kind) in listing(&folder)? {
        let path = join(dir, &name);
        if matches!(layout, Layout::Store) && name != "node_modules" {
            let package = installed_package(root, &path, &name, pins)?;
            text.line(&["install", &path]);
            names_in(root, &path, text, Layout::Wrapper(&package), pins)?;
            continue;
        }
        if kind == Kind::Link {
            text.line(&["install", &install_link(root, &path)?]);
            continue;
        }
        let next = match layout {
            Layout::Modules if name == ".bun" => Layout::Store,
            Layout::Modules if name.starts_with('@') => Layout::Modules,
            Layout::Modules if kind == Kind::Folder && !name.starts_with('.') => {
                return Err(unnamed(format!(
                    "S1 list 2: {name} in a node_modules folder is not a link, so the install is not Bun's isolated layout"
                )));
            }
            Layout::Store => Layout::Modules,
            Layout::Wrapper(package) if package == path => Layout::Registry,
            Layout::Wrapper(package) if Path::new(package).starts_with(&path) => {
                Layout::Wrapper(package)
            }
            Layout::Registry => Layout::Registry,
            _ => Layout::Contents,
        };
        if !matches!(next, Layout::Registry) {
            if kind == Kind::Folder {
                let link_folder = matches!(layout, Layout::Modules | Layout::Wrapper(_))
                    && (name == ".bin" || name.starts_with('@'));
                if matches!(next, Layout::Contents) && !link_folder {
                    text.extras.insert(path.clone(), "folder".to_owned());
                } else {
                    text.line(&["folder", &path]);
                }
            } else {
                let (digest, mode) = digest_of(&root.join(&path))?;
                text.extras
                    .insert(path.clone(), format!("{mode:o} {digest}"));
                text.files += 1;
            }
        }
        if kind == Kind::Folder {
            names_in(root, &path, text, next, pins)?;
        }
    }
    Ok(())
}
