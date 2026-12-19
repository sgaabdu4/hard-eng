mod scratch;

use hard_eng::check::OXLINT_SETTINGS;
use scratch::scratch;
use serde_json::Value;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn oxlint() -> Result<PathBuf, Box<dyn Error>> {
    let found = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["tools", "path", "oxlint"])
        .output()?;
    if !found.status.success() {
        return Err("oxlint is not installed: run hard-eng tools install".into());
    }
    Ok(PathBuf::from(String::from_utf8(found.stdout)?.trim()))
}

fn run(dir: &Path, settings: &Value, extra: &[&str]) -> Result<Output, Box<dyn Error>> {
    let file = dir.join("settings.json");
    fs::write(&file, settings.to_string())?;
    fs::write(dir.join("a.ts"), "export const a = 1;\n")?;
    Ok(Command::new(oxlint()?)
        .current_dir(dir)
        .args(["--disable-nested-config", "--no-ignore=cli,config", "-c"])
        .arg(&file)
        .args(extra)
        .arg("a.ts")
        .output()?)
}

fn list() -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(OXLINT_SETTINGS)?)
}

fn names(rules: &Value) -> BTreeSet<String> {
    rules
        .as_object()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default()
}

fn printed(dir: &Path, settings: &Value) -> Result<Value, Box<dyn Error>> {
    let out = run(dir, settings, &["--print-config"])?;
    assert!(
        out.status.success(),
        "{}{}",
        escaped(&out.stdout),
        escaped(&out.stderr)
    );
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn escaped(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
}

#[test]
fn every_rule_of_the_list_is_active_and_no_other_rule_is() -> Result<(), Box<dyn Error>> {
    let settings = list()?;
    let wanted = names(&settings["rules"]);
    assert!(wanted.len() > 100, "{}", wanted.len());
    let dir = scratch("lint-rules-active")?;
    let config = printed(&dir, &settings)?;
    let active: BTreeSet<String> = config["rules"]
        .as_object()
        .map(|map| {
            map.iter()
                .filter(|(_, level)| !matches!(level.as_str(), Some("allow" | "off")))
                .map(|(name, _)| name.clone())
                .collect()
        })
        .unwrap_or_default();
    let missing: Vec<&String> = wanted.difference(&active).collect();
    let extra: Vec<&String> = active.difference(&wanted).collect();
    assert!(missing.is_empty(), "listed but not active: {missing:?}");
    assert!(extra.is_empty(), "active but not listed: {extra:?}");
    let categories = config["categories"].as_object().ok_or("no categories")?;
    assert!(
        categories
            .values()
            .all(|level| matches!(level.as_str(), Some("allow" | "off"))),
        "{categories:?}"
    );
    Ok(())
}

#[test]
fn every_rule_of_the_list_runs_so_none_needs_type_data() -> Result<(), Box<dyn Error>> {
    let settings = list()?;
    let dir = scratch("lint-rules-run")?;
    let out = run(&dir, &settings, &["-f", "json"])?;
    assert!(out.status.success());
    let report: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(
        report["number_of_rules"].as_u64(),
        Some(u64::try_from(names(&settings["rules"]).len())?)
    );
    Ok(())
}

#[test]
fn a_wrong_rule_name_is_refused_by_the_tool_itself() -> Result<(), Box<dyn Error>> {
    let mut settings = list()?;
    settings["rules"]["no-such-rule-x"] = Value::String("error".into());
    let dir = scratch("lint-rules-wrong-name")?;
    let out = run(&dir, &settings, &[])?;
    assert_eq!(out.status.code(), Some(1));
    let said = format!("{}{}", escaped(&out.stdout), escaped(&out.stderr));
    assert!(
        said.contains("Rule 'no-such-rule-x' not found in plugin 'eslint'"),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_rule_whose_plugin_is_not_loaded_is_dropped_in_silence_and_the_comparison_sees_it()
-> Result<(), Box<dyn Error>> {
    let mut settings = list()?;
    let wanted = names(&settings["rules"]);
    let plugins = settings["plugins"].as_array_mut().ok_or("no plugins")?;
    plugins.retain(|plugin| plugin.as_str() != Some("unicorn"));
    let dir = scratch("lint-rules-dropped")?;
    let out = run(&dir, &settings, &["-f", "json"])?;
    assert!(out.status.success());
    let config = printed(&dir, &settings)?;
    let active = names(&config["rules"]);
    let dropped: Vec<&String> = wanted.difference(&active).collect();
    assert!(
        dropped.iter().any(|name| name.starts_with("unicorn/")),
        "{dropped:?}"
    );
    Ok(())
}
