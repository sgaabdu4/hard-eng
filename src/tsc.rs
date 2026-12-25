use crate::key::{Repair, Unnamed};
use crate::plain::{self, Object};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) const STRICT_FLAGS: [&str; 9] = [
    "alwaysStrict",
    "noImplicitAny",
    "noImplicitThis",
    "strictBindCallApply",
    "strictBuiltinIteratorReturn",
    "strictFunctionTypes",
    "strictNullChecks",
    "strictPropertyInitialization",
    "useUnknownInCatchVariables",
];

pub(crate) type Layer = (String, Object);

const CHAIN_LIMIT: usize = 64;

const WRITING_KEYS: [&str; 1] = ["generateTrace"];

const SOURCE_EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

pub fn is_source(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| SOURCE_EXTENSIONS.contains(&extension))
}

/// Whether the name is one of a settings file of the compiler.
pub(crate) fn is_settings(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    (name.starts_with("tsconfig") || name.starts_with("jsconfig")) && name.ends_with(".json")
}

fn first_entry<'a>(root: &Path, paths: &[&'a str]) -> Result<Option<&'a str>, String> {
    for path in paths {
        match std::fs::symlink_metadata(root.join(path)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            _ if crate::git::is_project_file(root, path) => return Ok(Some(path)),
            _ if path.is_empty() => {
                return Err("the project root is not a regular project file".into());
            }
            _ => return Err(format!("{path} is not a regular project file")),
        }
    }
    Ok(None)
}

fn relative_file(root: &Path, folder: &str, base: &str) -> Result<String, String> {
    let path = crate::covered::project_path(folder, base).ok_or("base leaves the project")?;
    let json = format!("{path}.json");
    let both = [path.as_str(), json.as_str()];
    let files = if path.ends_with(".json") {
        &both[..1]
    } else {
        &both
    };
    let file = first_entry(root, files)?;
    Ok(file.ok_or("no such file")?.to_owned())
}

fn base_file(root: &Path, from: &str, base: &str) -> Result<String, Unnamed> {
    let folder = from.rsplit_once('/').map_or("", |(dir, _)| dir);
    let (repair, why) = if base.starts_with('/') {
        let why = format!("absolute settings base {base} is not supported");
        (Repair::Relative, why)
    } else if !base.starts_with("./") && !base.starts_with("../") {
        (Repair::Relative, "a package path is not followed".into())
    } else if base.contains('\\') {
        let why = "a settings base must have / in place of a backslash";
        (Repair::Relative, why.into())
    } else {
        match relative_file(root, folder, base) {
            Ok(file) => return Ok(file),
            Err(why) => (Repair::ProjectFile, why),
        }
    };
    let refused = format!("{from} extends {base}: cannot resolve settings base {base}");
    Err(repair.refuse(format!("{refused}: {why}")))
}

pub(crate) fn layer(file: &str, bytes: Vec<u8>) -> Result<Object, Unnamed> {
    let text = String::from_utf8(bytes)
        .map_err(|_| Repair::Text.refuse(format!("{file} is not UTF-8 text")))?;
    plain::object(&text)
        .map_err(|why| Repair::Json.refuse(format!("{file} is not a plain JSON object: {why}")))
}

pub(crate) struct Place<'a> {
    pub root: &'a Path,
    pub prefix: &'a str,
}

pub(crate) fn chain(
    place: &Place<'_>,
    file: &str,
    is_allowed: impl Fn(&Path, &str) -> bool,
    read: &mut dyn FnMut(&str) -> Result<Object, Unnamed>,
) -> Result<Vec<Layer>, Unnamed> {
    let root = place.root;
    let mut layers: Vec<Layer> = Vec::new();
    let mut next = Some(file.to_owned());
    while let Some(file) = next {
        if layers.iter().any(|(seen, _)| *seen == file) {
            return Err(Repair::Circle.refuse(format!("circular extends at {file}")));
        }
        if layers.len() == CHAIN_LIMIT {
            return Err(Repair::Chain.refuse(format!("{file} extends too many files")));
        }
        if !plain::is_inside(Path::new(&file)) {
            let why = layers.last().map_or_else(
                || format!("the key does not read {file}, because it is or lies in .git"),
                |(from, _)| format!("{from} extends {file}, and the key does not read .git"),
            );
            return Err(Repair::GitFolder.refuse(why));
        }
        if !is_allowed(root, &file) {
            let why = format!("{file} is not a regular project file");
            return Err(Repair::ProjectFile.refuse(why));
        }
        let config = read(&file)?;
        next = match config.get("extends") {
            None => None,
            Some(_) if !crate::git::is_project_file(root, &file) => {
                return Err(Repair::ProjectFile.refuse(format!(
                    "{file} is a link, or lies behind a link, and has an extends value"
                )));
            }
            Some(Value::String(base)) => Some(base_file(root, &file, base)?),
            Some(value) => {
                return Err(Repair::Extends.refuse(format!(
                    "{file} has an extends value that is not text: {value}"
                )));
            }
        };
        layers.push((file, config));
    }
    judge_paths(place.prefix, &layers, |name| {
        !FREE_VALUES.iter().any(|(free, _)| *free == name)
    })?;
    Ok(layers)
}

const FREE_VALUES: [(&str, &str); 15] = [
    ("extends", "the chain reader judges it"),
    (
        "references",
        "the type job judges each one, and bun test opens none",
    ),
    ("$schema", "only an editor reads it"),
    ("display", "it is a title for a person"),
    ("exclude", "it only takes files away"),
    ("watchOptions", "no job watches files"),
    ("typeAcquisition", "only an editor reads it"),
    ("compilerOptions.outDir", "no job writes output"),
    ("compilerOptions.outFile", "no job writes output"),
    ("compilerOptions.declarationDir", "no job writes output"),
    ("compilerOptions.tsBuildInfoFile", "no job is incremental"),
    ("compilerOptions.rootDir", "it only shapes the output"),
    ("compilerOptions.mapRoot", "it is text in the output"),
    ("compilerOptions.sourceRoot", "it is text in the output"),
    ("compilerOptions.plugins", "only an editor loads them"),
];

pub(crate) const INSTALLED_VALUES: [&str; 2] = ["compilerOptions.baseUrl", "compilerOptions.paths"];

fn texts<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| texts(item, found)),
        Value::Object(items) => items.values().for_each(|item| texts(item, found)),
        _ => {}
    }
}

fn named_values(config: &Object) -> Vec<(String, &Value)> {
    let mut found = Vec::new();
    for (name, value) in config {
        match (name.as_str(), value) {
            ("compilerOptions", Value::Object(options)) => found.extend(
                options
                    .iter()
                    .map(|(option, value)| (format!("{name}.{option}"), value)),
            ),
            _ => found.push((name.clone(), value)),
        }
    }
    found
}

pub(crate) fn judge_paths(
    prefix: &str,
    layers: &[Layer],
    is_judged: impl Fn(&str) -> bool,
) -> Result<(), Unnamed> {
    let folder_of = |file: &str| {
        let own = file.rsplit_once('/').map_or("", |(dir, _)| dir);
        crate::covered::project_path(prefix, own).unwrap_or_default()
    };
    let judge = |file: &str, name: &str, folder: &str, value: &Value| {
        let mut found = Vec::new();
        texts(value, &mut found);
        match found
            .into_iter()
            .find_map(|text| Some((text, plain::wrong_path(folder, text)?)))
        {
            None => Ok(()),
            Some((text, why)) => {
                Err(Repair::Path.refuse(format!("{file} sets {name} to {text}, which {why}")))
            }
        }
    };
    let mut bases = Vec::new();
    let mut is_unset = false;
    for (file, config) in layers {
        let folder = folder_of(file);
        for (name, value) in named_values(config) {
            if name != "compilerOptions.paths" && is_judged(&name) {
                judge(file, &name, &folder, value)?;
            }
        }
        if let Some(value) = config.get("compilerOptions").and_then(|o| o.get("baseUrl")) {
            let base = value
                .as_str()
                .and_then(|base| crate::covered::project_path(&folder, base));
            is_unset |= base.is_none();
            bases.extend(base);
        }
    }
    for (file, config) in layers {
        let Some(paths) = config.get("compilerOptions").and_then(|o| o.get("paths")) else {
            continue;
        };
        let own = (bases.is_empty() || is_unset).then(|| folder_of(file));
        for folder in bases.iter().chain(&own) {
            judge(file, "compilerOptions.paths", folder, paths)?;
        }
    }
    Ok(())
}

/// The settings file and each one that it extends, the nearest first.
pub(crate) fn layers(root: &Path, file: &str) -> Result<Vec<Layer>, String> {
    let prefix = prefix(root);
    let place = Place {
        root,
        prefix: &prefix,
    };
    layers_in(&place, file, &mut |file| std::fs::read(root.join(file)))
}

/// The folder of the project in its repository.
pub(crate) fn prefix(root: &Path) -> String {
    let top = crate::git::repository(root).ok();
    top.and_then(|top| Some(root.canonicalize().ok()?.strip_prefix(top).ok()?.to_owned()))
        .and_then(|prefix| prefix.to_str().map(str::to_owned))
        .unwrap_or_default()
}

fn layers_in(
    place: &Place<'_>,
    file: &str,
    bytes_of: &mut dyn FnMut(&str) -> std::io::Result<Vec<u8>>,
) -> Result<Vec<Layer>, String> {
    let mut read = |file: &str| {
        let bytes = bytes_of(file)
            .map_err(|why| Repair::Read.refuse(format!("{file} cannot be read: {why}")))?;
        layer(file, bytes)
    };
    chain(place, file, crate::git::is_project_file, &mut read)
        .map_err(|why| format!("{}. {}", why.0, why.1.step()))
}

pub fn settings(root: &Path, file: &str) -> Result<String, String> {
    let layers = layers(root, file)?;
    let mut effective = serde_json::Map::new();
    let mut options = serde_json::Map::new();
    for (_, mut layer) in layers.into_iter().rev() {
        effective.remove("references");
        if let Some(flags) = layer.remove("compilerOptions") {
            options.extend(
                flags
                    .as_object()
                    .ok_or("compilerOptions must be an object")?
                    .clone(),
            );
        }
        effective.extend(layer);
    }
    if let Some(refs) = effective.get("references") {
        for entry in refs.as_array().ok_or("references must be an array")? {
            entry["path"]
                .as_str()
                .ok_or("a reference needs a text path")?;
        }
    }
    effective.insert("compilerOptions".into(), Value::Object(options));
    Ok(Value::Object(effective).to_string())
}

pub fn has_inputs(shown: &str) -> bool {
    serde_json::from_str::<Value>(shown).is_ok_and(|config| {
        config.get("files").is_none()
            || lists_files(shown)
            || config["include"].as_array().is_some_and(|a| !a.is_empty())
    })
}

pub fn major(version: &str) -> Option<u32> {
    version.split('.').next()?.trim().parse().ok()
}

pub fn judge(show_config: &str, default_strict: bool) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<Value>(show_config) else {
        return vec!["the effective settings cannot be read from the compiler".into()];
    };
    let none = serde_json::Map::new();
    let options = value
        .get("compilerOptions")
        .and_then(Value::as_object)
        .unwrap_or(&none);
    let flag = |name: &str| options.get(name).and_then(Value::as_bool);
    let mut problems = Vec::new();
    match flag("strict") {
        Some(true) => {}
        Some(false) => problems.push("strict is off".to_owned()),
        None if default_strict => {}
        None => problems.push("strict is not set, and this compiler version has it off".to_owned()),
    }
    for name in STRICT_FLAGS {
        if flag(name) == Some(false) {
            problems.push(format!("{name} is off"));
        }
    }
    if flag("allowJs") == Some(false) {
        problems.push("allowJs is off".to_owned());
    }
    if flag("checkJs") != Some(true) {
        problems.push("checkJs is not on".to_owned());
    }
    if flag("noCheck") == Some(true) {
        problems.push("noCheck is on".to_owned());
    }
    for key in WRITING_KEYS {
        if options.contains_key(key) {
            problems.push(format!(
                "{key} is set, so the compiler would write files into the project although no emit is asked"
            ));
        }
    }
    problems
}

/// The setting that ends a problem of `judge`, and its value.
pub(crate) fn repair(problem: &str) -> Option<(&'static str, bool)> {
    let is_off = |name: &&&str| problem.strip_suffix(" is off") == Some(**name);
    match problem {
        "allowJs is off" => Some(("allowJs", true)),
        "checkJs is not on" => Some(("checkJs", true)),
        "noCheck is on" => Some(("noCheck", false)),
        "strict is off" => Some(("strict", true)),
        _ if problem.starts_with("strict is not set") => Some(("strict", true)),
        _ => STRICT_FLAGS.iter().find(is_off).map(|name| (*name, true)),
    }
}

pub fn left_out(root: &Path, listed: &str, sources: &[String]) -> Vec<String> {
    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let known: BTreeSet<PathBuf> = listed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect();
    sources
        .iter()
        .filter(|source| {
            !known.contains(&canonical.join(source)) && !known.contains(&root.join(source))
        })
        .cloned()
        .collect()
}

pub fn references(show_config: &str) -> Vec<String> {
    serde_json::from_str::<Value>(show_config)
        .ok()
        .and_then(|value| value.get("references").and_then(Value::as_array).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| entry.get("path").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

pub fn lists_files(show_config: &str) -> bool {
    serde_json::from_str::<Value>(show_config)
        .ok()
        .and_then(|value| {
            value
                .get("files")
                .and_then(Value::as_array)
                .map(|list| !list.is_empty())
        })
        .unwrap_or(false)
}

pub const JOB_FLAGS: [&str; 7] = [
    "--noEmit",
    "--incremental",
    "false",
    "--composite",
    "false",
    "--noUnusedLocals",
    "--noUnusedParameters",
];
pub const DECLARATION: [&str; 2] = ["--declaration", "true"];

pub fn job_flags(own_report: &str) -> Vec<String> {
    let mut flags: Vec<String> = JOB_FLAGS.into_iter().map(str::to_owned).collect();
    let options = serde_json::from_str::<Value>(own_report).unwrap_or_default();
    let flags_in_file = &options["compilerOptions"];
    if flags_in_file["declaration"]
        .as_bool()
        .unwrap_or(flags_in_file["composite"] == true)
    {
        flags.extend(DECLARATION.map(str::to_owned));
    }
    flags
}

fn code_follows(text: &str) -> bool {
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && text.chars().nth(digits) == Some(':')
}

fn is_place(text: &str) -> bool {
    text.split_once(',').is_some_and(|(line, column)| {
        let number = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
        number(line) && number(column)
    })
}

fn is_finding(line: &str) -> bool {
    if let Some(rest) = line.strip_prefix("error TS") {
        return code_follows(rest);
    }
    line.split_once("): error TS").is_some_and(|(head, tail)| {
        code_follows(tail)
            && head
                .rsplit_once('(')
                .is_some_and(|(_, place)| is_place(place))
    })
}

pub fn split_listing(output: &str) -> (String, String) {
    let mut files = Vec::new();
    let mut rest = Vec::new();
    for line in output.lines() {
        if (line.starts_with('/') || line.starts_with("bundled:///libs/")) && !is_finding(line) {
            files.push(line);
        } else {
            rest.push(line);
        }
    }
    (files.join("\n"), rest.join("\n") + "\n")
}
