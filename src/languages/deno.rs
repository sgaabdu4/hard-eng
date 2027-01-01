//! `deno-types`: the types of the code that Deno runs, such as the server functions of Supabase.

use super::before::{old_texts, put};
use super::python_whole::{Fault, new_faults};
use super::{Files, Run, Told, Tools};
use crate::covered::project_path;
use crate::git::{self, EMPTY_TREE};
use crate::graph::{join, shown};
use crate::plain;
use crate::private::PrivateFolder;
use crate::report::Location;
use crate::tsc::{self, STRICT_FLAGS};
use crate::verify::is_test_file;
use crate::work::base_name;
use crate::work::{CheckError, has_modules_folder, io, path_args};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;

pub(super) const TOOL: &str = "deno";
const CONFIGS: [&str; 2] = ["deno.json", "deno.jsonc"];
const LOCK: &str = "deno.lock";
const IMPORTS: &str = "import_map.json";
const OF_NODE: [&str; 2] = ["package.json", ".npmrc"];
/// Supabase runs each file below with Deno, also with no settings of Deno beside it.
const FUNCTIONS: &str = "supabase/functions";
/// Settings that take files out of the check, or that write packages into the project.
const LEFT_OUT: [&str; 6] = [
    "check",
    "exclude",
    "include",
    "nodeModulesDir",
    "test",
    "vendor",
];
/// How the machine reaches the packages. Deno keeps them in its own folder of the home folder.
const REACH: [&str; 7] = [
    "ALL_PROXY",
    "DENO_CERT",
    "DENO_DIR",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "NPM_CONFIG_REGISTRY",
];
const STRICT_OFF: &str = "strict-off";

fn is_functions(folder: &str) -> bool {
    folder == FUNCTIONS || folder.ends_with(&format!("/{FUNCTIONS}"))
}

/// The folder whose settings Deno uses for the file. The compiler of TypeScript judges a file whose nearest settings are a `package.json`.
fn owner(is_there: impl Fn(&str) -> bool, path: &str) -> Option<String> {
    if !tsc::is_source(path) || has_modules_folder(path) || super::is_in_pack(path) {
        return None;
    }
    let above = Path::new(path).ancestors().skip(1);
    let mut functions = None;
    for folder in above.filter_map(Path::to_str) {
        if is_functions(folder) {
            functions = Some(folder.to_owned());
            // Supabase takes this list also when settings stand above.
            if is_there(&join(folder, IMPORTS)) {
                return functions;
            }
        }
        let is_package = functions.is_none() && is_there(&join(folder, "package.json"));
        let has_settings = CONFIGS.iter().any(|name| is_there(&join(folder, name)));
        if has_settings && !is_package {
            return Some(folder.to_owned());
        }
        if is_package {
            return None;
        }
    }
    functions
}

pub(super) fn owner_in(root: &Path, path: &str) -> Option<String> {
    owner(|file| root.join(file).is_file(), path)
}

/// The files of Deno's settings for the file in the project on the disk: its settings, lock and import map.
pub(crate) fn settings_files(root: &Path, path: &str) -> Vec<String> {
    let Some(folder) = owner_in(root, path) else {
        return Vec::new();
    };
    let mut files: Vec<String> = CONFIGS
        .iter()
        .chain([&LOCK, &IMPORTS])
        .map(|name| join(&folder, name))
        .collect();
    let texts = CONFIGS
        .iter()
        .filter_map(|name| git::project_text(root, &join(&folder, name)));
    for held in texts.filter_map(|text| plain::object(&text).ok()) {
        let lock = held
            .get("lock")
            .and_then(|lock| lock.get("path").or(Some(lock)));
        let named = [held.get("importMap"), lock].into_iter().flatten();
        let named = named
            .filter_map(Value::as_str)
            .filter_map(|path| project_path(&folder, path));
        files.extend(named);
    }
    files
}

/// Deno runs this file, so no job of JavaScript judges its types, its tests or its tested lines.
pub(crate) fn is_of_deno(root: &Path, path: &str) -> bool {
    owner_in(root, path).is_some()
}

/// The names that one import map gives to a package or a file, each with what it stands for.
type Names = Vec<(String, String)>;

/// The names that an import map gives to code at `file`, the nearest first: those of the scopes that hold the file, then
/// those of the whole map. `text` is that map, or settings of Deno that hold one, in `folder`.
fn mapped(folder: &str, text: &str, file: &str) -> Vec<Names> {
    let held = plain::object(text).unwrap_or_default();
    let names = |map: &Value| {
        let map = map.as_object().into_iter().flatten();
        map.map(|(name, target)| (name.clone(), target.as_str().unwrap_or_default().to_owned()))
            .collect()
    };
    let is_around = |scope: &str| {
        let is_folder = scope.ends_with('/');
        project_path(folder, scope)
            .is_some_and(|place| place == file || is_folder && Path::new(file).starts_with(&place))
    };
    let scopes = held.get("scopes").and_then(Value::as_object);
    let mut scopes: Vec<_> = scopes
        .into_iter()
        .flatten()
        .filter(|(scope, _)| is_around(scope))
        .collect();
    scopes.sort_by_key(|(scope, _)| std::cmp::Reverse(scope.len()));
    let maps = scopes.into_iter().map(|(_, map)| map);
    maps.chain(held.get("imports")).map(names).collect()
}

/// The names that the settings of Deno give to a file that it runs, the nearest map first: those of its folder, the import
/// map that they point to, and those of the workspace around them.
fn names_for(root: &Path, file: &str) -> Vec<Names> {
    let Some(folder) = owner_in(root, file) else {
        return Vec::new();
    };
    let config = |folder: &str| {
        let mut all = CONFIGS.iter().map(|name| join(folder, name));
        let text = all.find_map(|path| git::project_text(root, &path))?;
        Some((folder.to_owned(), text))
    };
    let own = config(&folder);
    let pointed = own.as_ref().and_then(|(_, text)| {
        let held = plain::object(text).ok()?;
        let path = project_path(&folder, held.get("importMap")?.as_str()?)?;
        let place = Path::new(&path).parent()?.to_str()?.to_owned();
        Some((place, git::project_text(root, &path)?))
    });
    let beside = || {
        let text = git::project_text(root, &join(&folder, IMPORTS))?;
        Some((folder.clone(), text))
    };
    let above = Path::new(&folder).ancestors().skip(1);
    let around = above.filter_map(Path::to_str).filter_map(config);
    let around = around
        .filter(|(_, text)| plain::object(text).is_ok_and(|held| held.contains_key("workspace")));
    let texts = own.or_else(beside).into_iter().chain(pointed).chain(around);
    texts
        .flat_map(|(place, text)| mapped(&place, &text, file))
        .collect()
}

/// Deno runs the file, and its settings name the package.
pub(crate) fn lists(root: &Path, file: &str, package: &str) -> bool {
    let below = format!("{package}/");
    names_for(root, file)
        .iter()
        .flatten()
        .any(|(name, _)| name == package || name.starts_with(&below))
}

/// Whether Bun could not load a file of Deno for something that only Deno knows: its global object, an address of a package,
/// or a name that its settings give to one. A name for a file of the project can be missing because of the change. `kind` and `said` are what Bun reports.
pub(crate) fn is_only_for_deno(root: &Path, file: &str, kind: &str, said: &str) -> bool {
    if kind == "ReferenceError" {
        return said == "Deno is not defined";
    }
    let is_address = |name: &str| {
        let mut all = ["jsr:", "npm:", "https://", "http://"].iter();
        all.any(|start| name.starts_with(start))
    };
    if let Some(read) = said.strip_prefix("Could not read \"") {
        return is_address(read);
    }
    let mut starts = ["Cannot find module '", "Cannot find package '"].iter();
    let Some((name, from)) = starts
        .find_map(|start| said.strip_prefix(start))
        .and_then(|rest| rest.split_once("' from '"))
    else {
        return false;
    };
    let from = Path::new(from.trim_end_matches('\''));
    let from = from.strip_prefix(root).ok().and_then(Path::to_str);
    let is_named = |(given, _): &&(String, String)| {
        let below = name.strip_prefix(given.as_str());
        let is_it = |rest: &str| rest.is_empty() || rest.starts_with('/') || given.ends_with('/');
        below.is_some_and(is_it)
    };
    // The nearest map that holds the name tells what it stands for, and there the longest name.
    let maps = names_for(root, from.unwrap_or(file));
    let target = maps.iter().find_map(|names| {
        let named = names.iter().filter(is_named);
        named.max_by_key(|(given, _)| given.len())
    });
    is_address(name) || target.is_some_and(|(_, target)| is_address(target))
}

/// Settings of Deno beside a `package.json` count for functions below and for the parts of a workspace, and for no other code.
fn runs_code(root: &Path, folder: &str) -> bool {
    let is_there = |name: &str| root.join(folder).join(name).exists();
    let is_above = folder == "supabase" || folder.ends_with("/supabase");
    let is_workspace = || {
        CONFIGS.iter().any(|name| {
            let text = git::project_text(root, &join(folder, name)).unwrap_or_default();
            plain::object(&text).is_ok_and(|held| held.contains_key("workspace"))
        })
    };
    !is_there("package.json")
        || is_there(FUNCTIONS)
        || is_above && is_there("functions")
        || is_workspace()
}

/// The file holds settings of Deno, and Deno runs code there. Other programs use some of these names too.
fn is_settings(root: &Path, path: &str) -> bool {
    let name = base_name(path);
    let is_config = CONFIGS.contains(&name);
    if !(is_config || name == LOCK || name == IMPORTS)
        || has_modules_folder(path)
        || super::is_in_pack(path)
    {
        return false;
    }
    let mut above = Path::new(path).ancestors().skip(1).filter_map(Path::to_str);
    if above.clone().any(is_functions) {
        return true;
    }
    let has_config = |folder: &&str| {
        let mut all = CONFIGS.iter();
        all.any(|name| root.join(folder).join(name).is_file())
    };
    // A deleted settings file still tells which folder it was for.
    let folder = if is_config {
        above.next()
    } else {
        above.find(has_config)
    };
    folder.is_some_and(|folder| runs_code(root, folder))
}

pub(super) fn is_input(root: &Path, path: &str) -> bool {
    is_of_deno(root, path) || is_settings(root, path)
}

/// The names that `deno test` takes, and those of other test tools, so that no such file is passed over.
pub(super) fn is_test(path: &str) -> bool {
    let (stem, _) = base_name(path).rsplit_once('.').unwrap_or_default();
    stem == "test" || is_test_file(path)
}

/// The files of the project now or at the base.
pub(super) struct View<'a> {
    pub(super) listed: BTreeSet<String>,
    pub(super) read: &'a dyn Fn(&str) -> Option<Vec<u8>>,
}

/// The files that one start of Deno judges together.
#[derive(Clone)]
pub(super) struct Unit {
    pub(super) folder: String,
    pub(super) files: Vec<String>,
    /// The files above and what they import from the project.
    pub(super) reached: BTreeSet<String>,
    pub(super) settings: Option<String>,
    imports: Option<String>,
    lock: Option<String>,
}

impl View<'_> {
    fn text(&self, path: &str) -> Option<String> {
        String::from_utf8((self.read)(path)?).ok()
    }

    fn has(&self, path: &str) -> bool {
        self.listed.contains(path)
    }

    fn first(&self, folder: &str, names: &[&str]) -> Option<String> {
        let mut all = names.iter().map(|name| join(folder, name));
        all.find(|path| self.has(path))
    }

    /// The files of the project that a text names by a path from its own place.
    fn named_in(&self, file: &str, text: &str) -> Vec<String> {
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        let mut found = Vec::new();
        for part in text.split(['"', '\'', '`']) {
            let is_near = part.starts_with("./") || part.starts_with("../");
            if !is_near || part.contains(char::is_whitespace) {
                continue;
            }
            let Some(path) = project_path(folder, part) else {
                continue;
            };
            if self.has(&path) {
                found.push(path);
            } else if part.ends_with('/') {
                let below = format!("{}/", path.trim_end_matches('/'));
                let below = self.listed.iter().filter(|one| one.starts_with(&below));
                found.extend(below.filter(|one| tsc::is_source(one)).cloned());
            }
        }
        found
    }

    /// The settings of a workspace of Deno around the folder, and of each part of it. A part imports another one by its name.
    fn workspace(&self, folder: &str) -> Vec<String> {
        let is_workspace = |path: &String| {
            let text = self.text(path).unwrap_or_default();
            plain::object(&text).is_ok_and(|held| held.contains_key("workspace"))
        };
        let above = Path::new(folder).ancestors().filter_map(Path::to_str);
        for top in above {
            if self.first(top, &CONFIGS).as_ref().is_some_and(is_workspace) {
                let is_part = |path: &&String| {
                    CONFIGS.contains(&base_name(path)) && Path::new(path).starts_with(top)
                };
                return self.listed.iter().filter(is_part).cloned().collect();
            }
        }
        Vec::new()
    }

    fn unit(&self, folder: String, files: Vec<String>) -> Unit {
        let settings = self.first(&folder, &CONFIGS);
        let imports = settings
            .is_none()
            .then(|| self.first(&folder, &[IMPORTS]))
            .flatten();
        let above = Path::new(&folder).ancestors().filter_map(Path::to_str);
        let lock = settings
            .as_ref()
            .and_then(|_| above.into_iter().find_map(|one| self.first(one, &[LOCK])));
        let mut left = files.clone();
        left.extend(settings.iter().chain(&imports).cloned());
        if settings.is_some() {
            left.extend(self.workspace(&folder));
        }
        let mut reached: BTreeSet<String> = left.iter().cloned().collect();
        while let Some(file) = left.pop() {
            let is_text = tsc::is_source(&file) || file.ends_with(".json") || file.ends_with("c");
            let Some(text) = self.text(&file).filter(|_| is_text) else {
                continue;
            };
            for path in self.named_in(&file, &text) {
                if reached.insert(path.clone()) {
                    left.push(path);
                }
            }
        }
        Unit {
            folder,
            files,
            reached,
            settings,
            imports,
            lock,
        }
    }

    pub(super) fn units(&self) -> Vec<Unit> {
        let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for path in &self.listed {
            if let Some(folder) = owner(|file| self.has(file), path) {
                found.entry(folder).or_default().push(path.clone());
            }
        }
        let units = found.into_iter();
        let (mut units, plain): (Vec<Unit>, Vec<Unit>) = units
            .map(|(folder, files)| self.unit(folder, files))
            .partition(|unit| unit.settings.is_some());
        for unit in plain {
            // Code that functions share is judged with the settings of the functions that import it.
            let is_left = |file: &String| {
                !units
                    .iter()
                    .any(|one| one.folder.starts_with(&unit.folder) && one.reached.contains(file))
            };
            let files: Vec<String> = unit.files.into_iter().filter(is_left).collect();
            if !files.is_empty() {
                units.push(self.unit(unit.folder, files));
            }
        }
        units
    }
}

impl Unit {
    pub(super) fn reads(&self, path: &str) -> bool {
        self.reached.contains(path)
            || [&self.settings, &self.imports, &self.lock]
                .iter()
                .any(|one| one.as_deref() == Some(path))
    }

    /// A `package.json` beside settings that stand above the functions belongs to a program of JavaScript.
    pub(super) fn has_own_packages(&self) -> bool {
        let mut above = Path::new(&self.folder).ancestors().filter_map(Path::to_str);
        above.any(is_functions)
    }

    pub(super) fn inside(&self, files: &[String]) -> Vec<OsString> {
        let inside = files.iter().map(|path| {
            let rest = Path::new(path).strip_prefix(&self.folder).ok();
            rest.and_then(Path::to_str).unwrap_or(path).to_owned()
        });
        path_args(&inside.collect::<Vec<_>>())
    }

    /// The flags that tell Deno which settings and which packages count.
    pub(super) fn flags(&self, root: &Path) -> Vec<OsString> {
        let mut flags: Vec<OsString> = vec!["--node-modules-dir=none".into()];
        flags.push(if self.lock.is_some() {
            "--frozen".into()
        } else {
            "--no-lock".into()
        });
        if self.settings.is_none() {
            flags.push("--no-config".into());
        }
        if let Some(imports) = &self.imports {
            let mut flag = OsString::from("--import-map=");
            flag.push(root.join(imports));
            flags.push(flag);
        }
        flags
    }

    /// The unit with no lock file, to ask about the code when the lock file is wrong.
    pub(super) fn unlocked(&self) -> Unit {
        Unit {
            lock: None,
            ..self.clone()
        }
    }

    /// The settings files of Deno in the folder and above it, which can make one workspace.
    fn about(&self, view: &View<'_>) -> BTreeSet<String> {
        let above = Path::new(&self.folder).ancestors().filter_map(Path::to_str);
        let mut found: BTreeSet<String> = BTreeSet::new();
        for folder in above {
            let names = CONFIGS.iter().chain([&LOCK]);
            let all = names.map(|name| join(folder, name));
            found.extend(all.filter(|path| view.has(path)));
        }
        if self.has_own_packages() {
            let near = OF_NODE.map(|name| join(&self.folder, name));
            found.extend(near.into_iter().filter(|path| view.has(path)));
        }
        found
    }
}

/// The settings of Deno with nothing that takes a file out, and the strict options that they switch off.
fn settings_of(text: &str) -> Result<(String, Vec<String>), String> {
    let mut held = plain::object(text)?;
    held.retain(|key, _| !LEFT_OUT.contains(&key.as_str()));
    let options = held.get("compilerOptions").and_then(Value::as_object);
    let is_off = |name: &&str| {
        options.is_some_and(|options| options.get(*name) == Some(&Value::Bool(false)))
    };
    let names = std::iter::once("strict").chain(STRICT_FLAGS);
    let off = names.filter(is_off).map(str::to_owned).collect();
    Ok((json!(held).to_string(), off))
}

pub(super) fn command(program: &Path, folder: &Path) -> Command {
    let mut command = crate::work::tool_command(program, folder);
    command
        .env("DENO_NO_UPDATE_CHECK", "1")
        .env("DENO_TLS_CA_STORE", "mozilla,system");
    for name in REACH {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

/// `at file:///shop/a.ts:3:7`, as a path in the project and a line.
fn place_of(root: &Path, line: &str) -> Option<(String, u32)> {
    let (_, address) = line.trim().split_once("file://")?;
    let mut parts = address.trim_end_matches(')').rsplitn(3, ':');
    let (_, line, path) = (parts.next()?, parts.next()?, parts.next()?);
    let path = git::name_of(path).unwrap_or_else(|| path.to_owned());
    let inside = Path::new(&path).strip_prefix(root).ok()?.to_str()?;
    Some((inside.to_owned(), line.parse().ok()?))
}

/// The faults that Deno names with a file of the project.
pub(super) fn faults_of(root: &Path, said: &str) -> Vec<Location> {
    // A message names a file by its place in the project, also when Deno read a copy.
    let here = format!("file://{}/", git::path_text(root).unwrap_or_default());
    let mut found = Vec::new();
    let mut open: Option<(String, String)> = None;
    for line in said.lines() {
        let line = line.trim_end();
        if let Some((code, text)) = line.split_once(" [ERROR]: ") {
            open = Some((code.trim().to_lowercase(), text.to_owned()));
        } else if let Some(text) = line.strip_prefix("error: ") {
            open = Some(("not-loaded".to_owned(), text.to_owned()));
        } else if line.trim_start().starts_with("at ")
            && let Some((file, number)) = place_of(root, line)
            && let Some((rule, message)) = open.take()
        {
            found.push(Location {
                file,
                line: Some(number),
                rule: Some(rule),
                message: Some(message.replace(&here, "")),
            });
        }
    }
    found
}

pub(super) fn text_of(output: &Output) -> String {
    let text = [output.stdout.as_slice(), b"\n", output.stderr.as_slice()].concat();
    crate::git::escaped(&text)
}

pub(super) fn wrong_lock(unit: &Unit, said: &str) -> Option<Location> {
    let lock = unit.lock.as_ref()?;
    said.contains("lockfile is out of date").then(|| Location {
        file: lock.clone(),
        line: None,
        rule: Some("lock-out-of-date".to_owned()),
        message: Some(format!(
            "this file does not name the packages that the code asks for. Run deno install in {}",
            shown(&unit.folder)
        )),
    })
}

/// Why Deno gave no answer that counts.
pub(super) fn no_answer(unit: &Unit, said: &str) -> String {
    let lines: Vec<&str> = said
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("Download "))
        .take(4)
        .collect();
    format!(
        "Deno gave no answer for {}: {}",
        shown(&unit.folder),
        lines.join(" ")
    )
}

/// A copy of the files that the units need. The settings in it leave no file out.
fn copy(view: &View<'_>, units: &[Unit]) -> Result<(PrivateFolder, PathBuf, Told), CheckError> {
    let folder = PrivateFolder::create(&git::temp_dir(), "hard-eng-deno").map_err(io)?;
    let root = folder.path().canonicalize().map_err(io)?;
    let mut told = Told::default();
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    for unit in units {
        wanted.extend(unit.reached.iter().cloned());
        wanted.extend(unit.about(view));
    }
    for path in wanted {
        let Some(bytes) = (view.read)(&path) else {
            continue;
        };
        if !CONFIGS.contains(&base_name(&path)) {
            put(&root, &path, &bytes)?;
            continue;
        }
        let read = String::from_utf8(bytes).map_err(|why| why.to_string());
        match read.and_then(|text| settings_of(&text)) {
            Ok((text, off)) => {
                put(&root, &path, text.as_bytes())?;
                told.findings.extend(off.into_iter().map(|name| Location {
                    file: path.clone(),
                    line: None,
                    rule: Some(STRICT_OFF.to_owned()),
                    message: Some(format!("{name} is off. Take this line out")),
                }));
            }
            Err(why) => told.fault = Some(format!("{path} cannot be read: {why}")),
        }
    }
    Ok((folder, root, told))
}

fn ask(view: &View<'_>, units: &[Unit], tools: &Tools<'_, '_>) -> Result<Told, CheckError> {
    let (_folder, root, mut told) = copy(view, units)?;
    if told.fault.is_some() {
        return Ok(told);
    }
    let program = tools.program(TOOL)?;
    let start = |unit: &Unit| {
        let mut command = command(program, &root.join(&unit.folder));
        command
            .arg("check")
            .args(unit.flags(&root))
            .args(unit.inside(&unit.files));
        tools.output(TOOL, command)
    };
    let count = usize::try_from(tools.lease.workers).unwrap_or(1).max(1);
    for some in units.chunks(count) {
        let ended: Vec<Result<Output, CheckError>> = thread::scope(|scope| {
            let started: Vec<_> = some
                .iter()
                .map(|unit| scope.spawn(|| start(unit)))
                .collect();
            let lost = |_| Err(CheckError("a type check of Deno stopped".into()));
            let ended = started.into_iter();
            ended.map(|one| one.join().unwrap_or_else(lost)).collect()
        });
        for (unit, output) in some.iter().zip(ended) {
            let output = output?;
            if output.status.success() {
                continue;
            }
            let mut said = text_of(&output);
            if let Some(found) = wrong_lock(unit, &said) {
                told.findings.push(found);
                let output = start(&unit.unlocked())?;
                if output.status.success() {
                    continue;
                }
                said = text_of(&output);
            }
            let found = faults_of(&root, &said);
            if found.is_empty() {
                return Ok(Told::fault(no_answer(unit, &said)));
            }
            told.findings.extend(found);
        }
    }
    // Two functions that share a file tell its faults two times.
    let mut seen = BTreeSet::new();
    told.findings.retain(|one| {
        seen.insert((
            one.file.clone(),
            one.line,
            one.rule.clone(),
            one.message.clone(),
        ))
    });
    Ok(told)
}

fn as_faults(found: Vec<Location>, moved: &BTreeMap<String, String>) -> Vec<Fault> {
    let named = found.into_iter().map(|mut place| {
        if let Some(now) = moved.get(&place.file) {
            now.clone_into(&mut place.file);
        }
        Fault {
            name: place.message.clone().unwrap_or_default(),
            place,
            owner: None,
        }
    });
    named.collect()
}

pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let now = View {
        listed: run.files(|_| true).into_iter().collect(),
        read: &|path| git::read_project_file(run.root, path),
    };
    let is_gone = run
        .changes
        .iter()
        .any(|change| change.deleted && files.judged.contains(&change.path));
    let is_touched = |unit: &Unit| is_gone || files.judged.iter().any(|path| unit.reads(path));
    let units: Vec<Unit> = now.units().into_iter().filter(is_touched).collect();
    let mut told = ask(&now, &units, tools)?;
    if told.fault.is_some() || told.findings.is_empty() || run.base == EMPTY_TREE {
        return Ok(told);
    }
    let texts = old_texts(run)?;
    let changed: BTreeSet<&str> = run.changes.iter().map(|one| one.path.as_str()).collect();
    let same = now
        .listed
        .iter()
        .filter(|path| !changed.contains(path.as_str()));
    let before = View {
        listed: same.chain(texts.held.keys()).cloned().collect(),
        read: &|path| match texts.held.get(path) {
            Some(bytes) => Some(bytes.clone()),
            None => git::read_project_file(run.root, path),
        },
    };
    let is_same = |one: &Unit| units.iter().any(|unit| unit.folder == one.folder);
    let old: Vec<Unit> = before.units().into_iter().filter(is_same).collect();
    // What the base cannot tell counts as new.
    let base = ask(&before, &old, tools)?.findings;
    let moved = texts.moved.iter();
    let moved = moved.map(|(now, (old, _))| (old.clone(), now.clone()));
    let added = run.added.lines.iter();
    let added = added.map(|one| (one.path.as_str(), one.line)).collect();
    let found = as_faults(std::mem::take(&mut told.findings), &BTreeMap::new());
    (told.findings, told.old) = new_faults(found, &as_faults(base, &moved.collect()), &added);
    Ok(told)
}

#[cfg(test)]
mod tests {
    use super::{faults_of, settings_of, wrong_lock};
    use std::collections::BTreeSet;
    use std::path::Path;

    #[test]
    fn a_fault_has_its_place_in_the_project_and_a_place_elsewhere_is_none() {
        let said = "TS2322 [ERROR]: Type 'string' is not a 'number'.\n  a = \"b\"\n  ~\n    at file:///shop/a%20b/one.ts:3:7\n\n    TS6500 [ERROR]: x\n        at https://example.invalid/mod.ts:1:1\n";
        let found = faults_of(Path::new("/shop"), said);
        let places: Vec<_> = found
            .iter()
            .map(|one| (one.file.as_str(), one.line, one.rule.as_deref()))
            .collect();
        assert_eq!(places, [("a b/one.ts", Some(3), Some("ts2322"))]);
    }

    #[test]
    fn a_lock_file_that_names_other_packages_is_told_only_where_there_is_one() {
        let said = "error: The lockfile is out of date. Run `deno install --frozen=false`";
        let unit = |lock: Option<&str>| super::Unit {
            folder: "shop".into(),
            files: Vec::new(),
            reached: BTreeSet::new(),
            settings: None,
            imports: None,
            lock: lock.map(str::to_owned),
        };
        let found = wrong_lock(&unit(Some("shop/deno.lock")), said);
        assert_eq!(found.map(|one| one.file).as_deref(), Some("shop/deno.lock"));
        assert!(wrong_lock(&unit(None), said).is_none());
        assert!(wrong_lock(&unit(Some("shop/deno.lock")), "error: other").is_none());
    }

    #[test]
    fn settings_lose_what_leaves_files_out_and_name_each_strict_option_that_is_off() {
        let text = "{ // why\n \"exclude\": [\"a.ts\"], \"imports\": {\"x\": \"./x.ts\"}, \"compilerOptions\": {\"strict\": false, \"noImplicitAny\": true, \"strictNullChecks\": false}}";
        let (left, off) = settings_of(text).unwrap_or_default();
        assert!(
            !left.contains("exclude") && left.contains("./x.ts"),
            "{left}"
        );
        assert_eq!(off, ["strict", "strictNullChecks"]);
    }
}
