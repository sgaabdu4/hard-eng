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

const WRITING_KEYS: [&str; 1] = ["generateTrace"];

const SOURCE_EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

pub fn is_source(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| SOURCE_EXTENSIONS.contains(&extension))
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

pub fn job_flags(own_report: &str) -> Vec<String> {
    let mut flags: Vec<String> = ["--noEmit", "--incremental", "false", "--composite", "false"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let declaration = serde_json::from_str::<Value>(own_report)
        .ok()
        .and_then(|value| {
            value
                .get("compilerOptions")
                .and_then(|options| options.get("declaration"))
                .and_then(Value::as_bool)
        })
        == Some(true);
    if declaration {
        flags.extend(["--declaration", "true"].map(str::to_owned));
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
        if line.starts_with('/') && !is_finding(line) {
            files.push(line);
        } else {
            rest.push(line);
        }
    }
    (files.join("\n"), rest.join("\n") + "\n")
}
