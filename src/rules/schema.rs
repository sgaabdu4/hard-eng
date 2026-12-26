use super::from_str;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
pub enum Scope {
    Production,
    Web,
    Colour,
    Jsx,
    Library,
    Base,
    Screen,
    Typed,
    Loading,
    Test,
    TestOrE2e,
    Journey,
    Owned,
    OwnedSource,
    Module,
    Localization,
    Json,
    Workflow,
    Pipeline,
}

pub fn documents<'a>(name: &str, text: &'a str) -> Result<(Value, &'a str, Scope), String> {
    let (yaml, examples) = text
        .split_once("\n---\n")
        .ok_or("missing --- before examples")?;
    let mut config: Value = from_str(yaml).map_err(|e| e.to_string())?;
    let scope = match config.as_object_mut().and_then(|o| o.remove("scope")) {
        None => Scope::Production,
        Some(value) => match value.as_str() {
            Some("web") => Scope::Web,
            Some("colour") => Scope::Colour,
            Some("jsx") => Scope::Jsx,
            Some("library") => Scope::Library,
            Some("base") => Scope::Base,
            Some("screen") => Scope::Screen,
            Some("typed") => Scope::Typed,
            Some("loading") => Scope::Loading,
            Some("test") => Scope::Test,
            Some("test-or-e2e") => Scope::TestOrE2e,
            Some("journey") => Scope::Journey,
            Some("owned") => Scope::Owned,
            Some("owned-source") => Scope::OwnedSource,
            Some("module") => Scope::Module,
            Some("localization") => Scope::Localization,
            Some("json") => Scope::Json,
            Some("workflow") => Scope::Workflow,
            Some("pipeline") => Scope::Pipeline,
            _ => return Err(format!("unknown scope {value}")),
        },
    };
    keys(
        &config,
        &[
            "id",
            "language",
            "rule",
            "constraints",
            "constants",
            "when",
            "imports",
            "facts",
            "requiresImport",
            "requiresText",
            "fileRule",
            "syntax",
            "oncePerLine",
            "tokens",
            "through",
            "unreadContext",
        ],
    )?;
    let id = config["id"].as_str().ok_or("missing rule id")?;
    if id.is_empty() || id.contains(['.', '/', '\\']) || id.contains(char::is_whitespace) {
        return Err(format!("invalid rule id {id:?}"));
    }
    let language = config["language"]
        .as_str()
        .ok_or("missing language")?
        .to_ascii_lowercase();
    let suffix = match language.as_str() {
        "typescript" | "ts" => "typescript",
        "javascript" | "js" | "jsx" => "javascript",
        "python" => "python",
        "dart" => "dart",
        "bash" => "bash",
        "json" => "json",
        "html" => "html",
        "css" => "css",
        "yaml" => "yaml",
        "rust" => "rust",
        "swift" => "swift",
        _ => return Err("unsupported rule language".into()),
    };
    let expected = format!("{id}.{suffix}.yml");
    if config.get("facts").is_some() {
        keys(&config, &["id", "language", "rule", "constraints", "facts"])?;
        if suffix != "json" || scope != Scope::Production || !config["facts"].is_string() {
            return Err("project facts need a named input and JSON without a file scope".into());
        }
    }
    if name != expected {
        return Err(format!("expected filename {expected}"));
    }
    matcher(&config["rule"], None)?;
    if let Some(guard) = config.get("fileRule") {
        keys(guard, &["capture", "rule"])?;
        matcher(&guard["rule"], None)?;
    }
    if let Some(constraints) = config.get("constraints") {
        for rule in constraints
            .as_object()
            .ok_or("expected a constraints mapping")?
            .values()
        {
            matcher(rule, None)?;
        }
    }
    if let Some(constants) = config.get("constants") {
        for condition in constants
            .as_object()
            .ok_or("expected a constants mapping")?
            .values()
        {
            if matches!(
                condition.as_str(),
                Some("dartPattern" | "pythonPattern" | "moveEvent" | "loopIndependent")
            ) {
                continue;
            }
            keys(condition, &["below", "between", "unlessText"])?;
            if let Some(text) = condition.get("unlessText") {
                keys(text, &["characters", "words"])?;
            }
        }
    }
    let samples: Value = from_str(examples).map_err(|e| e.to_string())?;
    keys(&samples, &["bad", "good", "near"])?;
    for bad in samples["bad"].as_array().ok_or("expected bad examples")? {
        keys(bad, &["source", "lines", "path"])?;
    }
    Ok((config, examples, scope))
}

fn keys(value: &Value, supported: &[&str]) -> Result<(), String> {
    for key in value.as_object().ok_or("expected a mapping")?.keys() {
        if !supported.contains(&key.as_str()) {
            return Err(format!("unsupported key {key}"));
        }
    }
    Ok(())
}

fn matcher(value: &Value, relation: Option<&str>) -> Result<(), String> {
    for (key, child) in value.as_object().ok_or("expected a rule mapping")? {
        match key.as_str() {
            "kind" | "regex" if child.is_string() => (),
            "pattern" if child.is_string() => (),
            "pattern" => keys(child, &["context", "selector", "strictness"])?,
            "all" | "any" => {
                for item in child
                    .as_array()
                    .ok_or_else(|| format!("expected a list for {key}"))?
                {
                    matcher(item, None)?;
                }
            }
            "not" => matcher(child, None)?,
            "inside" | "has" | "follows" | "precedes" => matcher(child, Some(key))?,
            "field" if matches!(relation, Some("inside" | "has")) && child.is_string() => (),
            "stopBy" if relation.is_some() => {
                if !child.is_string() {
                    matcher(child, None)?;
                }
            }
            _ => return Err(format!("unsupported rule key {key}")),
        }
    }
    Ok(())
}
