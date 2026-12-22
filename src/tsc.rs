use crate::key::{Repair, Unnamed};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const STRICT_FLAGS: [&str; 9] = [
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

type Layer = serde_json::Map<String, Value>;

const CHAIN_LIMIT: usize = 64;

const WRITING_KEYS: [&str; 1] = ["generateTrace"];

const SOURCE_EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

pub fn is_source(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| SOURCE_EXTENSIONS.contains(&extension))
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

fn layer(root: &Path, file: &str) -> Result<Layer, Unnamed> {
    let bytes = std::fs::read(root.join(file))
        .map_err(|why| Repair::Read.refuse(format!("{file} cannot be read: {why}")))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| Repair::Text.refuse(format!("{file} is not UTF-8 text")))?;
    let text = text.trim_start_matches('\u{feff}');
    jsonc_parser::parse_to_serde_value(text, &Default::default())
        .map_err(|why| Repair::Json.refuse(format!("{file} is not a JSON object: {why}")))
}

pub(crate) fn chain(
    root: &Path,
    file: &str,
    is_allowed: impl Fn(&Path, &str) -> bool,
) -> Result<Vec<Layer>, Unnamed> {
    let mut layers = Vec::new();
    let mut seen = Vec::new();
    let mut next = Some(file.to_owned());
    while let Some(file) = next {
        if seen.contains(&file) {
            return Err(Repair::Circle.refuse(format!("circular extends at {file}")));
        }
        if layers.len() == CHAIN_LIMIT {
            return Err(Repair::Chain.refuse(format!("{file} extends too many files")));
        }
        if file.split('/').any(crate::plain::is_git) {
            let why = format!("the key does not read {file}, because it is or lies in .git");
            return Err(Repair::GitFolder.refuse(why));
        }
        if !is_allowed(root, &file) {
            let why = format!("{file} is not a regular project file");
            return Err(Repair::ProjectFile.refuse(why));
        }
        let config = layer(root, &file)?;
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
        seen.push(file);
        layers.push(config);
    }
    Ok(layers)
}

pub fn settings(root: &Path, file: &str) -> Result<String, String> {
    let layers = chain(root, file, crate::git::is_project_file)
        .map_err(|why| format!("{}. {}", why.0, why.1.step()))?;
    let mut effective = serde_json::Map::new();
    let mut options = serde_json::Map::new();
    for mut layer in layers.into_iter().rev() {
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
