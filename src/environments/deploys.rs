//! Which hosted environments the project deploys to, read from the CI files and from the files of a host.
use super::{PRODUCTION, STAGING};
use crate::deploy_start::GITLAB_FILE;
use std::collections::BTreeMap;
use yaml_serde::Value as Yaml;

const HOSTS: [&str; 5] = [
    "codemagic.yaml",
    "vercel.json",
    "wrangler.json",
    "wrangler.jsonc",
    "wrangler.toml",
];
const APPWRITE: [&str; 2] = ["appwrite.config.json", "appwrite.json"];
const INSTALLER: &str = ".iss";
const APART: [&str; 19] = [
    ".agents",
    ".claude",
    ".codex",
    ".hooks",
    "__fixtures__",
    "__mocks__",
    "__tests__",
    "e2e",
    "fixture",
    "fixtures",
    "integration_test",
    "mock",
    "mocks",
    "node_modules",
    "test",
    "test_driver",
    "testdata",
    "tests",
    "vendor",
];
const NO_JOB: [&str; 5] = ["default", "include", "stages", "variables", "workflow"];
const SCRIPTS: [&str; 3] = ["after_script", "before_script", "script"];
/// The tool that sends a Mac app to Apple, which is a release.
const NOTARY: &str = "notarytool";

fn is_workflow(path: &str) -> bool {
    path != crate::deploy_start::STORE_FILE && crate::deploy_start::is_pipeline(path)
}

/// A file that can say where the project deploys to.
pub(super) fn is_sign(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    is_workflow(path)
        || !is_apart(path)
            && (HOSTS.contains(&name)
                || APPWRITE.contains(&name)
                || name.to_lowercase().ends_with(INSTALLER))
}

/// A file in a folder of tests, examples or code of others.
pub(crate) fn is_apart(path: &str) -> bool {
    let folders = path.rsplit_once('/').map_or("", |(folders, _)| folders);
    folders.split('/').any(|part| APART.contains(&part))
}

fn texts<'y>(value: &'y Yaml, all: &mut Vec<&'y str>) {
    match value {
        Yaml::String(text) => all.push(text),
        Yaml::Sequence(items) => items.iter().for_each(|item| texts(item, all)),
        _ => {}
    }
}

/// The words of an environment, without the names of branches in an expression.
fn environments(value: &Yaml) -> Vec<&'static str> {
    let named = value.get("name").unwrap_or(value);
    let Some(text) = named.as_str() else {
        return Vec::new();
    };
    let parts = text.split(|sign: char| sign.is_whitespace() || "'\"`)},(".contains(sign));
    let words: Vec<String> = parts
        .filter(|part| !part.to_lowercase().contains("refs/"))
        .flat_map(|part| part.split(|sign: char| !sign.is_alphabetic()))
        .map(str::to_lowercase)
        .collect();
    [PRODUCTION, STAGING]
        .into_iter()
        .filter(|name| words.iter().any(|word| word == name))
        .collect()
}

fn is_notary(script: &str) -> bool {
    script.contains(NOTARY)
        && crate::guard::programs(script).iter().any(|words| {
            let mut words = words.iter().map(String::as_str);
            let first = words.next().unwrap_or_default();
            let rest: Vec<&str> = words.take_while(|word| *word != NOTARY).collect();
            let is_run = !rest.iter().any(|word| matches!(*word, "-f" | "--find"));
            first == NOTARY || first == "xcrun" && is_run
        })
}

fn of_job(job: &Yaml, is_gitlab: bool) -> Vec<&'static str> {
    let mut found = job.get("environment").map(environments).unwrap_or_default();
    let mut scripts = Vec::new();
    if is_gitlab {
        for name in SCRIPTS {
            job.get(name)
                .into_iter()
                .for_each(|it| texts(it, &mut scripts));
        }
    } else {
        let steps = job.get("steps").and_then(Yaml::as_sequence);
        let runs = steps
            .into_iter()
            .flatten()
            .filter_map(|step| step.get("run"));
        runs.for_each(|run| texts(run, &mut scripts));
    }
    if scripts.into_iter().any(is_notary) {
        found.push(PRODUCTION);
    }
    found
}

fn has_hosting(text: &str) -> bool {
    let config: Option<serde_json::Value> = serde_json::from_str(text).ok();
    config.is_some_and(|config| {
        ["functions", "sites"].iter().any(|name| {
            let list = config.get(name).and_then(serde_json::Value::as_array);
            list.is_some_and(|list| !list.is_empty())
        })
    })
}

/// Each environment with the file that deploys to it, and the job when there is one.
pub(super) fn of(
    files: &[String],
    read: &dyn Fn(&str) -> Option<String>,
) -> BTreeMap<&'static str, (String, Option<String>)> {
    let mut all = BTreeMap::new();
    let mut hosts = Vec::new();
    for path in files.iter().filter(|path| is_sign(path)) {
        let name = path.rsplit('/').next().unwrap_or(path);
        if !is_workflow(path) {
            if !APPWRITE.contains(&name) || read(path).is_some_and(|text| has_hosting(&text)) {
                hosts.push(path);
            }
            continue;
        }
        // A file that cannot be read is told by the rules about deploys.
        let Some(file) = read(path).and_then(|text| crate::deploy_start::yaml(&text).ok()) else {
            continue;
        };
        let is_gitlab = path == GITLAB_FILE;
        let jobs = if is_gitlab {
            Some(&file)
        } else {
            file.get("jobs")
        };
        for (name, job) in jobs.and_then(Yaml::as_mapping).into_iter().flatten() {
            let name = name.as_str().unwrap_or_default();
            if is_gitlab && NO_JOB.contains(&name) {
                continue;
            }
            for environment in of_job(job, is_gitlab) {
                all.entry(environment)
                    .or_insert_with(|| (path.clone(), Some(name.to_owned())));
            }
        }
    }
    if let Some(path) = hosts.first() {
        all.entry(PRODUCTION)
            .or_insert_with(|| ((*path).clone(), None));
    }
    all
}
