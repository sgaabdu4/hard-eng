//! Puts each source file that no type compile reads into a settings file of its package.

use crate::check::{self, Compiler, NO_SETTINGS, Package, UNLISTED};
use crate::setup::{Change, in_object};
use crate::work::{CheckError, TempFolder, io};
use crate::{by_tool, covered, git, graph, tsc};
use jsonc_parser::cst::{CstInputValue, CstObject};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const SETTINGS: &str = "tsconfig.json";
const SIBLING: &str = "jsconfig.json";
const EVERY: &str = "**/*";
const TYPES: [&str; 2] = ["bun", "node"];
const NAMED: usize = 20;

type Changes = BTreeMap<String, Change>;

/// Whether a finding of the types job can mean that a settings file leaves a source out.
pub(crate) fn can_repair(why: &str) -> bool {
    why == UNLISTED || why == NO_SETTINGS || tsc::repair(why).is_some()
}

pub(crate) fn repair(
    options: &check::Options,
    changes: &mut Changes,
    lines: &mut Vec<String>,
) -> Result<(), CheckError> {
    check::with_compiler(options, |compiler, packages| {
        for package in packages.iter().filter(|package| !package.left.is_empty()) {
            if package.has_settings {
                into_settings(compiler, package, changes, lines)?;
            } else {
                new_settings(compiler, package, changes, lines)?;
            }
        }
        Ok(())
    })
    .map(drop)
}

fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The rest of `file` below `folder`, or none when it does not lie there.
fn below<'a>(folder: &str, file: &'a str) -> Option<&'a str> {
    match folder {
        "" => Some(file),
        _ => file.strip_prefix(folder)?.strip_prefix('/'),
    }
}

fn from_folder(folder: &str, file: &str) -> String {
    let mut up: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let mut down: Vec<&str> = file.split('/').collect();
    while !up.is_empty() && down.len() > 1 && up.first() == down.first() {
        up.remove(0);
        down.remove(0);
    }
    let mut parts = vec![".."; up.len()];
    parts.extend(down);
    parts.join("/")
}

fn named(files: &[String]) -> String {
    let shown: Vec<&str> = files.iter().take(NAMED).map(String::as_str).collect();
    match files.len().saturating_sub(NAMED) {
        0 => shown.join(", "),
        more => format!("{} and {more} more", shown.join(", ")),
    }
}

/// The files that a settings file of these contents reads, wherever it lies.
fn probe(compiler: &Compiler<'_>, config: &Value) -> Result<Option<BTreeSet<String>>, CheckError> {
    let folder = TempFolder::create("hard-eng-settings")?;
    let file = folder.path().join(SETTINGS);
    fs::write(&file, config.to_string()).map_err(io)?;
    compiler.reads(&file, &[])
}

fn absolute(compiler: &Compiler<'_>, path: &str) -> Result<String, CheckError> {
    Ok(git::path_text(&compiler.root().join(path))?.to_owned())
}

/// The settings file that takes a left out file, or none when two are as near or none is near.
fn target<'a>(package: &'a Package, own: &'a str, file: &str) -> Option<&'a str> {
    if !package.is_referenced {
        return Some(own);
    }
    let holders = package
        .settings
        .iter()
        .filter(|settings| below(folder_of(settings), file).is_some());
    let depth = |settings: &&String| folder_of(settings).len();
    let nearest = holders.clone().map(|settings| depth(&settings)).max()?;
    let mut tied = holders.filter(|settings| depth(settings) == nearest);
    let first = tied.next()?;
    match tied.next() {
        None => Some(first),
        Some(_) => {
            let is_tied = |one: &String| one == own && folder_of(one).len() == nearest;
            package.settings.iter().any(is_tied).then_some(own)
        }
    }
}

fn into_settings(
    compiler: &Compiler<'_>,
    package: &Package,
    changes: &mut Changes,
    lines: &mut Vec<String>,
) -> Result<(), CheckError> {
    let own = graph::join(&package.name, SETTINGS);
    let mut wanted: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
    let mut unsure = Vec::new();
    for file in &package.left {
        if by_tool::is_made_types(compiler.root(), file) {
            continue;
        }
        match target(package, &own, file) {
            Some(settings) => wanted.entry(settings).or_default().push(file),
            None => unsure.push(file.clone()),
        }
    }
    if !unsure.is_empty() {
        lines.push(format!(
            "setup cannot tell which settings file of {own} should read these files, so it changed none for them: {}. Next step: add each one to the files of one referenced settings file.",
            named(&unsure)
        ));
    }
    for (settings, files) in wanted {
        widen(compiler, package, settings, &files, changes, lines)?;
    }
    Ok(())
}

/// The top folders of the package that include can name as a whole, and the files that each one holds.
fn whole_folders<'a>(
    compiler: &Compiler<'_>,
    package: &Package,
    settings: &str,
    files: &[&'a String],
) -> Result<BTreeMap<String, Vec<&'a String>>, CheckError> {
    let mut folders: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for file in files {
        if let Some((top, _)) = below(&package.name, file).and_then(|rest| rest.split_once('/')) {
            folders.entry(top.to_owned()).or_default().push(file);
        }
    }
    let extended = absolute(compiler, settings)?;
    let mut whole = BTreeMap::new();
    for (top, held) in folders {
        let folder = graph::join(&package.name, &top);
        let all = package
            .sources
            .iter()
            .filter(|source| below(&folder, source).is_some())
            .count();
        if held.len() < 2 || held.len() != all || top.contains(['*', '?']) {
            continue;
        }
        let config = json!({
            "extends": extended,
            "compilerOptions": { "allowJs": true, "types": [] },
            "files": [],
            "include": [absolute(compiler, &folder)?],
        });
        let Some(read) = probe(compiler, &config)? else {
            continue;
        };
        let inside = read.iter().filter(|file| below(&folder, file).is_some());
        if inside.eq(held.iter().copied()) {
            whole.insert(top, held);
        }
    }
    Ok(whole)
}

/// The files that `rootDir` allows. One other file in the compile makes the compiler check no file at all.
fn held_by_root_dir<'a>(
    settings: &str,
    layers: &[tsc::Layer],
    files: &[&'a String],
    lines: &mut Vec<String>,
) -> Vec<&'a String> {
    const OWN_FOLDER: &str = "${configDir}";
    let set = layers.iter().find_map(|(file, layer)| {
        let value = layer.get("compilerOptions")?.get("rootDir")?.as_str()?;
        Some(match value.strip_prefix(OWN_FOLDER) {
            Some(rest) => (folder_of(settings), format!(".{rest}")),
            None => (folder_of(file), value.to_owned()),
        })
    });
    // A rootDir that leaves the project holds each file of it.
    let Some(root) = set.and_then(|(base, value)| covered::project_path(base, &value)) else {
        return files.to_vec();
    };
    let is_declaration = |file: &str| {
        [".d.ts", ".d.mts", ".d.cts"]
            .iter()
            .any(|ending| file.ends_with(ending))
    };
    let (held, outside): (Vec<&String>, Vec<&String>) = files
        .iter()
        .copied()
        .partition(|file| is_declaration(file) || below(&root, file).is_some());
    if !outside.is_empty() {
        let outside: Vec<String> = outside.into_iter().cloned().collect();
        lines.push(format!(
            "{settings}: its rootDir does not hold these files, and the compiler would check nothing with one of them, so setup added none: {}. Next step: move them, or read them with a settings file of their own.",
            named(&outside)
        ));
    }
    held
}

fn widen(
    compiler: &Compiler<'_>,
    package: &Package,
    settings: &str,
    files: &[&String],
    changes: &mut Changes,
    lines: &mut Vec<String>,
) -> Result<(), CheckError> {
    let cannot = |why: String| CheckError(format!("{settings} cannot be changed: {why}"));
    let layers = tsc::layers(compiler.root(), settings).map_err(cannot)?;
    let Some((_, own)) = layers.first() else {
        return Err(cannot("it cannot be read".into()));
    };
    let folder = folder_of(settings);
    let files = held_by_root_dir(settings, &layers, files, lines);
    let (files, types) = with_types(compiler.root(), package, settings, files, &layers, lines);
    let files = files.as_slice();
    let is_set = |key: &str| layers.iter().any(|(_, layer)| layer.contains_key(key));
    let whole = match own.get("include") {
        Some(Value::Array(_)) if folder == package.name => {
            whole_folders(compiler, package, settings, files)?
        }
        _ => BTreeMap::new(),
    };
    let in_folder: BTreeSet<&String> = whole.values().flatten().copied().collect();
    let mut listed: Vec<String> = files
        .iter()
        .filter(|file| !in_folder.contains(*file))
        .map(|file| from_folder(folder, file))
        .collect();
    let mut include: Vec<String> = whole.into_keys().collect();
    if !listed.is_empty() && !own.contains_key("files") {
        let inherited = layers.iter().find_map(|(file, layer)| {
            let entries = layer.get("files")?.as_array()?;
            Some((folder_of(file), entries))
        });
        if let Some((base, entries)) = inherited {
            let entries = entries.iter().filter_map(Value::as_str);
            let carried = entries.filter_map(|entry| covered::project_path(base, entry));
            listed.extend(carried.map(|file| from_folder(folder, &file)));
        }
        if !is_set("include") && !is_set("files") {
            include.push(EVERY.to_owned());
        }
    }
    listed.sort();
    listed.dedup();
    if include.is_empty() && listed.is_empty() {
        return Ok(());
    }
    let held = match changes.get(settings) {
        Some(change) => change.new.clone(),
        None => git::read_project_file(compiler.root(), settings)
            .ok_or_else(|| cannot("it is no regular file of the project".into()))?,
    };
    let text = String::from_utf8(held).map_err(|_| cannot("it is no UTF-8 text".into()))?;
    let gained = Gained {
        include: !include.is_empty(),
        files: !listed.is_empty(),
        types: !types.is_empty(),
    };
    keep_heirs(compiler, settings, &gained, changes, lines)?;
    let new = in_object(&text, |object| {
        append(object, "include", &include)?;
        append(object, "files", &listed)?;
        if types.is_empty() {
            return Ok(());
        }
        let options = object.object_value_or_create("compilerOptions");
        append(
            &options.ok_or("its compilerOptions is no object")?,
            "types",
            &types,
        )
    })
    .map_err(cannot)?
    .into_bytes();
    let gained: Vec<String> = [("include", &include), ("files", &listed), ("types", &types)]
        .into_iter()
        .filter(|(_, added)| !added.is_empty())
        .map(|(key, added)| format!("{key} gained {}", named(added)))
        .collect();
    lines.push(format!("{settings}: {}", gained.join("; ")));
    changes
        .entry(settings.to_owned())
        .or_insert_with(|| Change {
            old: Some(text.into_bytes()),
            new: Vec::new(),
        })
        .new = new;
    Ok(())
}

struct Gained {
    include: bool,
    files: bool,
    types: bool,
}

/// Writes what a settings file took from `settings` into the file itself, so it does not take the new entries too.
fn keep_heirs(
    compiler: &Compiler<'_>,
    settings: &str,
    gained: &Gained,
    changes: &mut Changes,
    lines: &mut Vec<String>,
) -> Result<(), CheckError> {
    const OWN_FOLDER: &str = "${configDir}";
    let root = compiler.root();
    let files = git::tree_files(root, ".").map_err(|error| CheckError(error.to_string()))?;
    for heir in files.iter().filter(|file| tsc::is_settings(file)) {
        let Ok(layers) = tsc::layers(root, heir) else {
            continue;
        };
        if layers.get(1).is_none_or(|(file, _)| file != settings) {
            continue;
        }
        let folder = folder_of(heir);
        let taken = |key: &str| {
            let (at, file, value) = layers.iter().enumerate().find_map(|(at, (file, layer))| {
                Some((at, file.as_str(), layer.get(key)?.as_array()?))
            })?;
            let base = folder_of(file);
            let rebased = value.iter().filter_map(Value::as_str).filter_map(|entry| {
                if entry.starts_with(OWN_FOLDER) {
                    return Some(entry.to_owned());
                }
                let path = covered::project_path(base, entry)?;
                Some(from_folder(folder, &path))
            });
            Some((at, rebased.collect::<Vec<_>>()))
        };
        let (include, listed) = (taken("include"), taken("files"));
        let is_open = include.is_none() && listed.is_none();
        let mut kept: Vec<(&str, Vec<String>)> = Vec::new();
        if gained.include && include.as_ref().is_none_or(|(at, _)| *at > 0) {
            let old = include.map(|(_, entries)| entries);
            kept.push((
                "include",
                old.unwrap_or_else(|| match is_open {
                    true => vec![EVERY.to_owned()],
                    false => Vec::new(),
                }),
            ));
        }
        if gained.files && listed.as_ref().is_none_or(|(at, _)| *at > 0) {
            kept.push((
                "files",
                listed.map(|(_, entries)| entries).unwrap_or_default(),
            ));
        }
        let types = layers.iter().enumerate().find_map(|(at, (_, layer))| {
            let list = layer.get("compilerOptions")?.get("types")?.as_array()?;
            let names = list.iter().filter_map(Value::as_str).map(str::to_owned);
            Some((at, names.collect::<Vec<_>>()))
        });
        let types = types.filter(|(at, _)| gained.types && *at > 0);
        if kept.is_empty() && types.is_none() {
            continue;
        }
        let cannot = |why: String| CheckError(format!("{heir} cannot be changed: {why}"));
        let held = match changes.get(heir) {
            Some(change) => change.new.clone(),
            None => git::read_project_file(root, heir)
                .ok_or_else(|| cannot("it is no regular file of the project".into()))?,
        };
        let text = String::from_utf8(held).map_err(|_| cannot("it is no UTF-8 text".into()))?;
        let new = in_object(&text, |object| {
            for (key, entries) in &kept {
                set_if_absent(object, key, entries);
            }
            if let Some((_, names)) = &types {
                let options = object.object_value_or_create("compilerOptions");
                let options = options.ok_or("its compilerOptions is no object")?;
                set_if_absent(&options, "types", names);
            }
            Ok(())
        })
        .map_err(cannot)?;
        lines.push(format!(
            "{heir}: holds its own list of files now, because it extends {settings}"
        ));
        changes
            .entry(heir.clone())
            .or_insert_with(|| Change {
                old: Some(text.into_bytes()),
                new: Vec::new(),
            })
            .new = new.into_bytes();
    }
    Ok(())
}

fn set_if_absent(object: &CstObject, key: &str, entries: &[String]) {
    if object.get(key).is_none() {
        let values = entries.iter().cloned().map(CstInputValue::String);
        object.append(key, CstInputValue::Array(values.collect()));
    }
}

fn append(object: &CstObject, key: &str, entries: &[String]) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    match object.get(key) {
        Some(held) => {
            let list = held.array_value();
            let list = list.ok_or_else(|| format!("its {key} is no list"))?;
            let old: BTreeSet<String> = list
                .elements()
                .iter()
                .filter_map(|one| one.as_string_lit()?.decoded_value().ok())
                .collect();
            for entry in entries.iter().filter(|entry| !old.contains(*entry)) {
                list.append(CstInputValue::String(entry.clone()));
            }
        }
        None => {
            let values = entries.iter().cloned().map(CstInputValue::String);
            let held = object.append(key, CstInputValue::Array(values.collect()));
            if let Some(list) = held.array_value().filter(|_| key == "files") {
                list.ensure_multiline();
            }
        }
    }
    Ok(())
}

/// The type packages that the compiler finds from the folder of the package.
fn installed_types(root: &Path, package: &str) -> Vec<&'static str> {
    let top = git::repository(root).unwrap_or_else(|_| root.to_owned());
    let folder = root.join(package);
    let is_there = |name: &&str| {
        folder
            .ancestors()
            .take_while(|folder| folder.starts_with(&top))
            .any(|folder| folder.join("node_modules/@types").join(name).is_dir())
    };
    TYPES.into_iter().filter(is_there).collect()
}

/// The types of the Workers runtime declare the same globals as the types of Bun.
fn is_of_workers(name: &str) -> bool {
    ["workers-types", "worker-configuration"]
        .iter()
        .any(|part| name.contains(part))
}

/// The files that the settings can take, and the types of Bun when one of them needs these, they are
/// installed and the settings do not name them.
fn with_types<'a>(
    root: &Path,
    package: &Package,
    settings: &str,
    files: Vec<&'a String>,
    layers: &[tsc::Layer],
    lines: &mut Vec<String>,
) -> (Vec<&'a String>, Vec<String>) {
    const BUN: &str = "bun";
    let starts = |quote: char| [format!("{quote}bun:"), format!("{quote}bun{quote}")];
    let words = [starts('"'), starts('\'')].concat();
    let needs_bun = |file: &&String| {
        let bytes = git::read_project_file(root, file);
        let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
        text.is_some_and(|text| words.iter().any(|word| text.contains(word)))
    };
    let set = layers.iter().enumerate().find_map(|(at, (_, layer))| {
        let list = layer.get("compilerOptions")?.get("types")?.as_array()?;
        let names = list.iter().filter_map(Value::as_str).map(str::to_owned);
        Some((at, names.collect::<Vec<_>>()))
    });
    let (at, mut names) = set.unwrap_or_default();
    if names
        .iter()
        .any(|name| [BUN, "*", "bun-types"].contains(&name.as_str()))
    {
        return (files, Vec::new());
    }
    let is_written = |file: &&String| {
        let name = file.rsplit('/').next();
        name == Some("worker-configuration.d.ts")
    };
    let of_workers = names.iter().find(|name| is_of_workers(name));
    let of_workers = of_workers.or_else(|| package.sources.iter().find(is_written));
    if let Some(of_workers) = of_workers {
        let (of_bun, others): (Vec<&String>, Vec<&String>) = files.into_iter().partition(needs_bun);
        if !of_bun.is_empty() {
            let of_bun: Vec<String> = of_bun.into_iter().cloned().collect();
            lines.push(format!(
                "{settings}: it reads the types of the Workers runtime ({of_workers}), and these files need the types of Bun. Both declare the same globals, so setup added none of the files: {}. Next step: split {settings} in three. Move what it holds to tsconfig.src.json. Write a tsconfig.json for these files in their folder that extends that one, with \"types\": [\"bun\"] and an \"include\" of the folder and of the sources that they import. Give both \"composite\": true, \"noEmit\": false and \"emitDeclarationOnly\": true. Leave {settings} with \"files\": [] and \"references\" to the two.",
                named(&of_bun)
            ));
        }
        return (others, Vec::new());
    }
    if !installed_types(root, &package.name).contains(&BUN) || !files.iter().any(needs_bun) {
        return (files, Vec::new());
    }
    // An own list hides the inherited one, so its names come along.
    if at == 0 {
        names.clear();
    }
    names.push(BUN.to_owned());
    (files, names)
}

/// Why setup writes no settings file for this package, when it must not.
fn held_back(compiler: &Compiler<'_>, package: &Package) -> Result<Option<String>, CheckError> {
    let root = compiler.root();
    let own = graph::join(&package.name, SETTINGS);
    if fs::symlink_metadata(root.join(&own)).is_ok() {
        return Ok(Some(format!("{own} is no regular file of the project")));
    }
    let sibling = graph::join(&package.name, SIBLING);
    if git::is_project_file(root, &sibling) {
        return Ok(Some(format!(
            "{sibling} holds settings that a new file would hide"
        )));
    }
    let mut above = package.name.as_str();
    while !above.is_empty() {
        above = folder_of(above);
        for name in [SETTINGS, SIBLING] {
            let settings = graph::join(above, name);
            if !git::is_project_file(root, &settings) {
                continue;
            }
            match reads_with_references(compiler, &settings)? {
                None => {
                    return Ok(Some(format!(
                        "the compiler cannot tell which files {settings} above reads"
                    )));
                }
                Some(read) if package.sources.iter().any(|file| read.contains(file)) => {
                    return Ok(Some(format!("{settings} above already reads its files")));
                }
                Some(_) => {}
            }
        }
    }
    if git::is_ignored(root, Path::new(&own))? {
        return Ok(Some(format!("Git ignores {own}")));
    }
    Ok(None)
}

fn reads_with_references(
    compiler: &Compiler<'_>,
    settings: &str,
) -> Result<Option<BTreeSet<String>>, CheckError> {
    let Ok(shown) = tsc::settings(compiler.root(), settings) else {
        return Ok(None);
    };
    let mut files = vec![settings.to_owned()];
    for reference in tsc::references(&shown) {
        let Some(path) = covered::project_path(folder_of(settings), &reference) else {
            return Ok(None);
        };
        files.push(if compiler.root().join(&path).is_dir() {
            graph::join(&path, SETTINGS)
        } else {
            path
        });
    }
    let mut read = BTreeSet::new();
    for file in files {
        if !tsc::settings(compiler.root(), &file).is_ok_and(|shown| tsc::has_inputs(&shown)) {
            continue;
        }
        let Some(files) = compiler.reads(file.as_ref(), &[])? else {
            return Ok(None);
        };
        read.extend(files);
    }
    Ok(Some(read))
}

type Options = serde_json::Map<String, Value>;

/// What the settings above say to Bun at run time. It takes the nearest file, so a new one hides them.
/// The rest of that file is left out: it can loosen a check or be about another folder.
fn at_run_time(root: &Path, package: &str) -> Result<Options, String> {
    const PLAIN: [&str; 8] = [
        "emitDecoratorMetadata",
        "experimentalDecorators",
        "jsx",
        "jsxFactory",
        "jsxFragmentFactory",
        "jsxImportSource",
        "useDefineForClassFields",
        "verbatimModuleSyntax",
    ];
    let mut above = package;
    while !above.is_empty() {
        above = folder_of(above);
        let mut files = [SETTINGS, SIBLING]
            .into_iter()
            .map(|name| graph::join(above, name));
        let Some(file) = files.find(|file| git::is_project_file(root, file)) else {
            continue;
        };
        let layers = tsc::layers(root, &file)?;
        let set = |key: &str| {
            layers.iter().find_map(|(file, layer)| {
                Some((folder_of(file), layer.get("compilerOptions")?.get(key)?))
            })
        };
        let moved = |folder: &str, path: &str| {
            let (folder, path) = match path.strip_prefix("${configDir}/") {
                Some(rest) => (above, rest),
                None => (folder, path),
            };
            let place = covered::project_path(folder, path)?;
            let path = from_folder(package, &place);
            Some(if path.starts_with("../") {
                path
            } else {
                format!("./{path}")
            })
        };
        let mut found = Options::new();
        for key in PLAIN {
            found.extend(set(key).map(|(_, value)| (key.to_owned(), value.clone())));
        }
        if !found.contains_key("jsxFactory") {
            found.remove("jsxFragmentFactory");
        } else if !found.contains_key("jsx") {
            found.insert("jsx".into(), json!("react"));
        }
        let base = set("baseUrl").and_then(|(folder, value)| Some((folder, value.as_str()?)));
        if let Some((folder, path)) = base {
            let outside = || format!("baseUrl of {file} above names a folder outside the project.");
            let path = moved(folder, path).ok_or_else(outside)?;
            found.insert("baseUrl".into(), json!(path));
        }
        if let Some((folder, Value::Object(paths))) = set("paths") {
            let mut paths = paths.clone();
            let places = paths.values_mut().filter_map(Value::as_array_mut).flatten();
            for place in places.filter(|_| base.is_none()) {
                let outside =
                    || format!("paths of {file} above names a place outside the project.");
                let path = place.as_str().and_then(|path| moved(folder, path));
                *place = json!(path.ok_or_else(outside)?);
            }
            found.insert("paths".into(), Value::Object(paths));
        }
        return Ok(found);
    }
    Ok(Options::new())
}

fn as_input(value: &Value) -> CstInputValue {
    match value {
        Value::Null => CstInputValue::Null,
        Value::Bool(is_on) => CstInputValue::Bool(*is_on),
        Value::Number(number) => CstInputValue::Number(number.to_string()),
        Value::String(text) => CstInputValue::String(text.clone()),
        Value::Array(all) => CstInputValue::Array(all.iter().map(as_input).collect()),
        Value::Object(all) => {
            let all = all
                .iter()
                .map(|(key, value)| (key.clone(), as_input(value)));
            CstInputValue::Object(all.collect())
        }
    }
}

fn put_options(object: &CstObject, options: &Options) -> Result<(), String> {
    let held = object.object_value("compilerOptions");
    let held = held.ok_or("it has no compilerOptions")?;
    for (key, value) in options {
        match held.get(key) {
            Some(old) => old.set_value(as_input(value)),
            None => {
                held.append(key, as_input(value));
            }
        }
    }
    Ok(())
}

fn new_settings(
    compiler: &Compiler<'_>,
    package: &Package,
    changes: &mut Changes,
    lines: &mut Vec<String>,
) -> Result<(), CheckError> {
    let own = graph::join(&package.name, SETTINGS);
    if let Some(why) = held_back(compiler, package)? {
        lines.push(format!("setup writes no {own}, because {why}."));
        return Ok(());
    }
    let above = match at_run_time(compiler.root(), &package.name) {
        Ok(above) => above,
        Err(why) => {
            lines.push(format!("setup writes no {own}, because {why}"));
            return Ok(());
        }
    };
    let types = installed_types(compiler.root(), &package.name);
    let types = json!(types).to_string();
    let mut text = format!(
        r#"{{
  "compilerOptions": {{
    "strict": true,
    "allowJs": true,
    "checkJs": true,
    "noEmit": true,
    "module": "Preserve",
    "moduleResolution": "bundler",
    "allowImportingTsExtensions": true,
    "jsx": "react-jsx",
    "target": "ESNext",
    "skipLibCheck": true,
    "types": {types}
  }},
  "include": ["{EVERY}"]
}}
"#
    );
    let every = absolute(compiler, &package.name)?;
    let config = json!({
        "compilerOptions": { "allowJs": true, "noEmit": true, "types": [] },
        "include": [format!("{}/{EVERY}", every.trim_end_matches('/'))],
    });
    if let Some(read) = probe(compiler, &config)? {
        let listed: Vec<String> = package
            .left
            .iter()
            .filter(|file| !read.contains(*file))
            .map(|file| from_folder(&package.name, file))
            .collect();
        text = in_object(&text, |object| append(object, "files", &listed))
            .map_err(|why| CheckError(format!("{own} cannot be written: {why}")))?;
    }
    text = in_object(&text, |object| put_options(object, &above))
        .map_err(|why| CheckError(format!("{own} cannot be written: {why}")))?;
    lines.push(format!(
        "{own}: new, for the source files that no settings file read"
    ));
    let new = text.into_bytes();
    changes.insert(own, Change { old: None, new });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Package, target};

    #[test]
    fn the_nearest_settings_file_takes_a_file_and_two_as_near_take_none() {
        let package = |settings: &[&str]| Package {
            name: "a".into(),
            has_settings: true,
            is_referenced: true,
            settings: settings.iter().map(|file| (*file).to_owned()).collect(),
            sources: Vec::new(),
            left: Vec::new(),
        };
        let own = "a/tsconfig.json";
        let two = package(&[own, "a/test/tsconfig.app.json", "a/test/tsconfig.node.json"]);
        assert_eq!(target(&two, own, "a/x.ts"), Some(own));
        assert_eq!(target(&two, own, "a/test/x.ts"), None);
        let one = package(&[own, "a/tsconfig.node.json", "a/test/tsconfig.json"]);
        assert_eq!(target(&one, own, "a/x.ts"), Some(own));
        assert_eq!(
            target(&one, own, "a/test/x.ts"),
            Some("a/test/tsconfig.json")
        );
    }
}
