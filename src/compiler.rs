use crate::work::INSTALL_STEPS;
use jsonc_parser::ast::{ObjectPropName, Value};
use jsonc_parser::{CollectOptions, ParseOptions, parse_to_ast};
use std::fs;
use std::path::{Component, Path, PathBuf};

const LOCK: &str = "bun.lock";
const PACKAGE: &str = "typescript";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiler {
    pub version: String,
    pub script: PathBuf,
}

pub fn prove(root: &Path) -> Result<Compiler, String> {
    let entry = lock_entry(root)?;
    let version = registry_version(&entry)?;
    installed(root, &entry, &version)
}

fn lock_entry(root: &Path) -> Result<String, String> {
    let text = fs::read_to_string(root.join(LOCK)).map_err(|error| {
        format!(
            "{LOCK} cannot be read in {} ({error}), so the compiler is not proven. Next step: {INSTALL_STEPS}.",
            root.display()
        )
    })?;
    let strict = ParseOptions {
        allow_comments: false,
        allow_loose_object_property_names: false,
        allow_trailing_commas: true,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    let parsed = parse_to_ast(&text, &CollectOptions::default(), &strict)
        .map_err(|error| format!("{LOCK} is not valid: {error}. Next step: {INSTALL_STEPS}."))?;
    let Some(Value::Object(top)) = parsed.value else {
        return Err(format!(
            "{LOCK} is not an object. Next step: {INSTALL_STEPS}."
        ));
    };
    let Some(Value::Object(packages)) = top
        .properties
        .into_iter()
        .find(|prop| name_of(&prop.name) == "packages")
        .map(|prop| prop.value)
    else {
        return Err(format!(
            "{LOCK} has no packages table. Next step: {INSTALL_STEPS}."
        ));
    };
    let mut found = packages
        .properties
        .into_iter()
        .filter(|prop| name_of(&prop.name) == PACKAGE);
    let Some(first) = found.next() else {
        return Err(format!(
            "{LOCK} has no {PACKAGE} entry, so the compiler is not proven. Next step: add {PACKAGE} to the root dev dependencies, then run bun install."
        ));
    };
    if found.next().is_some() {
        return Err(format!(
            "{LOCK} has more than one {PACKAGE} entry, so the compiler is not proven. Next step: {INSTALL_STEPS}."
        ));
    }
    match first.value {
        Value::Array(items) => match items.elements.into_iter().next() {
            Some(Value::StringLit(text)) => Ok(text.value.into_owned()),
            _ => Err(format!(
                "the {PACKAGE} entry of {LOCK} does not start with a text. Next step: {INSTALL_STEPS}."
            )),
        },
        _ => Err(format!(
            "the {PACKAGE} entry of {LOCK} is not a list. Next step: {INSTALL_STEPS}."
        )),
    }
}

fn name_of<'a>(name: &'a ObjectPropName<'_>) -> &'a str {
    match name {
        ObjectPropName::String(lit) => &lit.value,
        ObjectPropName::Word(lit) => lit.value,
    }
}

fn registry_version(entry: &str) -> Result<String, String> {
    let refusal = || {
        format!(
            "the {PACKAGE} entry of {LOCK} is \"{entry}\", which is not the registry package {PACKAGE} at a version. An alias, a path, a git address and a tarball address are refused, because they can name another compiler. Next step: put {PACKAGE} at an exact version in the root dev dependencies, then run bun install."
        )
    };
    let version = entry
        .strip_prefix(PACKAGE)
        .and_then(|rest| rest.strip_prefix('@'))
        .ok_or_else(refusal)?;
    if plain_version(version) {
        Ok(version.to_owned())
    } else {
        Err(refusal())
    }
}

fn plain_version(text: &str) -> bool {
    let (core, extra) = text.split_at(text.find(['-', '+']).unwrap_or(text.len()));
    let numbers: Vec<&str> = core.split('.').collect();
    numbers.len() == 3
        && numbers
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        && (extra.is_empty() || extra.len() > 1)
        && extra
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

fn installed(root: &Path, entry: &str, version: &str) -> Result<Compiler, String> {
    let modules = root.join("node_modules");
    let missing = || {
        format!(
            "{PACKAGE} is not installed in {}. Next step: {INSTALL_STEPS}.",
            root.display()
        )
    };
    let package = fs::canonicalize(modules.join(PACKAGE)).map_err(|_| missing())?;
    let manifest = fs::read_to_string(package.join("package.json")).map_err(|_| missing())?;
    let manifest: serde_json::Value = serde_json::from_str(&manifest).map_err(|error| {
        format!(
            "node_modules/{PACKAGE}/package.json is not valid: {error}. Next step: {INSTALL_STEPS}."
        )
    })?;
    let text = |key: &str| manifest.get(key).and_then(serde_json::Value::as_str);
    if text("name") != Some(PACKAGE) || text("version") != Some(version) {
        return Err(format!(
            "the installed package in node_modules/{PACKAGE} is {}@{}, but {LOCK} says {entry}. Next step: {INSTALL_STEPS}.",
            text("name").unwrap_or("(no name)"),
            text("version").unwrap_or("(no version)")
        ));
    }
    let script = script_of(&manifest, &package)?;
    Ok(Compiler {
        version: version.to_owned(),
        script,
    })
}

fn script_of(manifest: &serde_json::Value, package: &Path) -> Result<PathBuf, String> {
    let named = match manifest.get("bin") {
        Some(serde_json::Value::String(path)) => Some(path.as_str()),
        Some(serde_json::Value::Object(map)) => map.get("tsc").and_then(serde_json::Value::as_str),
        _ => None,
    };
    let refusal = |why: &str| {
        format!(
            "the compiler script of node_modules/{PACKAGE} cannot be used: {why}. Next step: {INSTALL_STEPS}."
        )
    };
    let named = named.ok_or_else(|| refusal("package.json names no tsc script"))?;
    let relative = Path::new(named);
    if relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err(refusal("the script path leaves the package folder"));
    }
    let script = fs::canonicalize(package.join(relative))
        .map_err(|error| refusal(&format!("{named}: {error}")))?;
    if !script.starts_with(package) || !script.is_file() {
        return Err(refusal(
            "the script is not a file inside the package folder",
        ));
    }
    Ok(script)
}
