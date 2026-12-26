//! Which browser tests of the project a job starts. A test that nothing starts can be broken for weeks, and each release is green.

use crate::graph::{self, ONE_PACKAGE, join};
use crate::work::Loaded;
use serde_json::Value;
use std::collections::BTreeSet;

/// The hosted run starts a script with this name.
const HOSTED: &str = "test:ui";
const PLAYWRIGHT: &str = "playwright";

/// The files of `played`, first the ones that nothing starts and then the ones that the hosted run or a workflow of the project starts.
pub(crate) fn split(
    loaded: &Loaded,
    played: BTreeSet<String>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    if played.is_empty() {
        return (played, BTreeSet::new());
    }
    let scripts = |folder: &str| -> Option<Value> {
        let text = loaded.text(&join(folder, "package.json"))?;
        Some(serde_json::from_str::<Value>(&text).ok()?["scripts"].take())
    };
    let is_hosted = |folder: &str| scripts(folder).is_some_and(|all| all[HOSTED].is_string());
    if is_hosted(ONE_PACKAGE) || is_in_a_workflow(loaded, &scripts) {
        return (BTreeSet::new(), played);
    }
    played.into_iter().partition(|file| {
        graph::owner(loaded.head_packages.iter(), file).is_none_or(|dir| !is_hosted(dir))
    })
}

/// Whether a workflow of the project names Playwright, or a script that starts it.
fn is_in_a_workflow(loaded: &Loaded, scripts: &dyn Fn(&str) -> Option<Value>) -> bool {
    let is_flow =
        |file: &&String| file.starts_with(".github/workflows/") || file.starts_with(".gitlab-ci");
    let flows: Vec<String> = loaded
        .listed
        .iter()
        .filter(is_flow)
        .filter_map(|file| loaded.text(file))
        .collect();
    if flows.is_empty() {
        return false;
    }
    let mut words = BTreeSet::from([PLAYWRIGHT.to_owned()]);
    for file in &loaded.listed {
        let folder = file.strip_suffix("package.json");
        let folder = folder.filter(|folder| folder.is_empty() || folder.ends_with('/'));
        let Some(Value::Object(all)) =
            folder.and_then(|folder| scripts(folder.trim_end_matches('/')))
        else {
            continue;
        };
        let starts = |(_, command): &(String, Value)| {
            command
                .as_str()
                .is_some_and(|text| text.contains(PLAYWRIGHT))
        };
        words.extend(all.into_iter().filter(starts).map(|(name, _)| name));
    }
    let is_part = |sign: char| sign.is_alphanumeric() || "-_:.".contains(sign);
    let mut all = flows
        .iter()
        .flat_map(|text| text.split(|sign| !is_part(sign)));
    all.any(|word| words.contains(word))
}
