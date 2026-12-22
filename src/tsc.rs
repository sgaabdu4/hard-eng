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

const CHAIN_LIMIT: usize = 64;

const WRITING_KEYS: [&str; 1] = ["generateTrace"];

const SOURCE_EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

pub fn is_source(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| SOURCE_EXTENSIONS.contains(&extension))
}

fn is_absent(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    matches!(error.kind(), NotFound | NotADirectory)
}

fn first_entry<'a>(root: &Path, paths: &'a [String]) -> Result<Option<&'a String>, String> {
    for path in paths {
        match std::fs::symlink_metadata(root.join(path)) {
            Err(error) if is_absent(&error) => {}
            _ if crate::git::is_project_file(root, path) => return Ok(Some(path)),
            _ => return Err(format!("{path} is not a regular project file")),
        }
    }
    Ok(None)
}

fn manifest(root: &Path, path: &str) -> Result<Value, String> {
    let bytes = match std::fs::read(root.join(path)) {
        Err(error) if is_absent(&error) => return Ok(Value::Null),
        found => found.map_err(|error| format!("{path} cannot be read: {error}"))?,
    };
    String::from_utf8(bytes)
        .ok()
        .and_then(|text| crate::jsonc::parse(&text))
        .ok_or_else(|| format!("{path} is not valid JSON"))
}

fn mapped(exports: &Value, request: &str) -> Option<String> {
    let mut targets = exports
        .as_object()?
        .iter()
        .filter_map(|(key, target)| {
            let middle = match key.split_once('*') {
                Some((start, end)) => request.strip_prefix(start)?.strip_suffix(end)?,
                None if key.ends_with('/') && request.starts_with(key) => return Some(None),
                None => (request == key).then_some("")?,
            };
            Some(target.as_str().map(|target| target.replace('*', middle)))
        })
        .collect::<Option<BTreeSet<_>>>()?;
    let target = targets.pop_first();
    target.filter(|_| targets.is_empty())
}

fn package_file(root: &Path, folder: &str, base: &str) -> Result<Option<String>, String> {
    let parts: Vec<&str> = base.split('/').collect();
    if base.starts_with('#') || parts.iter().any(|part| matches!(*part, "" | "." | "..")) {
        return Ok(None);
    }
    let named = parts.len().min(if base.starts_with('@') { 2 } else { 1 });
    let (name, inside) = (parts[..named].join("/"), parts[named..].join("/"));
    let is_mapped = |package: &Value| !package["exports"].is_null();
    let path = |dir: &Path, file: &str| {
        crate::git::path_text(&dir.join(file))
            .map(str::to_owned)
            .map_err(|error| error.to_string())
    };
    for dir in Path::new(folder).ancestors() {
        let own = path(dir, "package.json")?;
        let package = manifest(root, &own)?;
        if package["name"] == *name && is_mapped(&package) {
            return Err(format!("{own} maps its own files"));
        }
    }
    for dir in Path::new(folder).ancestors() {
        if dir.ends_with("node_modules") {
            continue;
        }
        let plain = path(dir, &format!("node_modules/{base}"))?;
        let mut files = [plain.clone(), format!("{plain}.json")];
        let mut request = format!("./{inside}");
        let extensionless = !base.ends_with(".json");
        if extensionless {
            files.reverse();
        }
        let own = path(dir, &format!("node_modules/{name}/package.json"))?;
        let package = manifest(root, &own)?;
        if !package["typesVersions"].is_null() {
            return Err(format!("{own} maps its files"));
        }
        if is_mapped(&package) {
            let target = mapped(&package["exports"], &request);
            if extensionless {
                request.push_str(".json");
            }
            return match first_entry(root, &files[..1])? {
                Some(file) if target == Some(request) => Ok(Some(file.clone())),
                _ => Err(format!("{own} maps its files")),
            };
        }
        match first_entry(root, &files)? {
            Some(file) if extensionless && *file == plain => {
                return Err(format!("the compiler does not read {file}"));
            }
            Some(file) => return Ok(Some(file.clone())),
            None => {}
        }
    }
    Ok(None)
}

pub(crate) fn base_file(root: &Path, from: &str, base: &str) -> Result<String, String> {
    if base.starts_with('/') {
        return Err(format!("absolute settings base {base} is not supported"));
    }
    let folder = from.rsplit_once('/').map_or("", |(dir, _)| dir);
    let found = if base.contains('\\') {
        Ok(None)
    } else if base.starts_with("./") || base.starts_with("../") {
        let path = crate::covered::project_path(folder, base).ok_or("base leaves the project")?;
        let mut files = vec![path.clone()];
        if !path.ends_with(".json") {
            files.push(format!("{path}.json"));
        }
        first_entry(root, &files).map(|file| file.cloned())
    } else {
        package_file(root, folder, base)
    };
    let refused = format!("cannot resolve settings base {base}");
    match found {
        Ok(Some(file)) => Ok(file),
        Ok(None) => Err(refused),
        Err(why) => Err(format!("{refused}: {why}")),
    }
}

pub(crate) fn is_next(seen: &mut BTreeSet<String>, file: &str) -> Result<bool, String> {
    let next = seen.insert(file.to_owned());
    if seen.len() > CHAIN_LIMIT {
        return Err(format!("{file} extends too many files"));
    }
    Ok(next)
}

pub fn settings(root: &Path, file: &str) -> Result<String, String> {
    let mut current = file.to_owned();
    let mut layers = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        if !is_next(&mut seen, &current)? {
            return Err(format!("circular extends at {current}"));
        }
        let bytes = crate::git::read_project_file(root, &current)
            .ok_or_else(|| format!("cannot read {current}"))?;
        let text = crate::git::strict_text(&bytes, &current).map_err(|e| e.to_string())?;
        let config: serde_json::Map<String, Value> = jsonc_parser::parse_to_serde_value(
            text.trim_start_matches('\u{feff}'),
            &Default::default(),
        )
        .map_err(|e| format!("{current}: {e}"))?;
        let base = config
            .get("extends")
            .map(|value| {
                value
                    .as_str()
                    .ok_or("extends must name a single settings file")
            })
            .transpose()?
            .map(str::to_owned);
        layers.push(config);
        let Some(base) = base else { break };
        current = base_file(root, &current, &base)?;
    }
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
