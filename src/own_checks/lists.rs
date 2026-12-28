//! If a list of hooks of `pre-commit`, `lefthook` or `overcommit` starts the program and nothing else.

use super::{HOOKS, is_ours};
use crate::deploy_start::yaml;
use yaml_serde::{Mapping, Value as Yaml};

/// What else `pre-commit` calls a stage that can stop.
const OLD_STAGES: [&str; 3] = ["commit", "merge-commit", "push"];

fn lefthook_job(job: &Yaml, all: &mut Vec<String>) -> Option<()> {
    if let Some(run) = job.get("run") {
        all.push(run.as_str()?.to_owned());
        return Some(());
    }
    let group = job.get("group")?.get("jobs")?.as_sequence()?;
    group.iter().try_for_each(|job| lefthook_job(job, all))
}

/// Each command of the hooks that can stop. `None`: the list is not understood.
fn lefthook(list: &Mapping) -> Option<Vec<String>> {
    // These bring commands from a place that is not read.
    if ["extends", "remote", "remotes"]
        .iter()
        .any(|key| list.get(*key).is_some())
    {
        return None;
    }
    let mut all = Vec::new();
    for section in HOOKS.iter().filter_map(|hook| list.get(*hook)) {
        if section.is_null() {
            continue;
        }
        let section = section.as_mapping()?;
        if section.get("scripts").is_some() {
            return None;
        }
        let before = all.len();
        if let Some(commands) = section.get("commands") {
            for (_, command) in commands.as_mapping()? {
                all.push(command.get("run")?.as_str()?.to_owned());
            }
        }
        for jobs in ["jobs", "setup"].iter().filter_map(|key| section.get(*key)) {
            let jobs = jobs.as_sequence()?;
            jobs.iter()
                .try_for_each(|job| lefthook_job(job, &mut all))?;
        }
        if all.len() == before && !section.is_empty() {
            return None;
        }
    }
    Some(all)
}

fn words(value: &Yaml) -> Option<Vec<&str>> {
    value.as_sequence()?.iter().map(Yaml::as_str).collect()
}

/// `pre-push` as `overcommit` writes it: `PrePush`.
fn camel(hook: &str) -> String {
    let parts = hook.split('-').map(|part| {
        let mut letters = part.chars();
        let first = letters.next().map(|first| first.to_ascii_uppercase());
        first.into_iter().chain(letters).collect::<String>()
    });
    parts.collect()
}

fn overcommit(list: &Mapping) -> Option<Vec<String>> {
    let mut all = Vec::new();
    let sections = HOOKS
        .iter()
        .filter_map(|hook| list.get(camel(hook).as_str()));
    for section in sections.filter(|section| !section.is_null()) {
        for (name, entry) in section.as_mapping()? {
            let is_on = entry.get("enabled").and_then(Yaml::as_bool);
            let command = entry.get("command");
            // `ALL` holds settings for each hook, and starts none without these.
            if is_on == Some(false)
                || name.as_str() == Some("ALL") && is_on.is_none() && command.is_none()
            {
                continue;
            }
            let command = command?;
            all.push(match command.as_str() {
                Some(text) => text.to_owned(),
                None => words(command)?.join(" "),
            });
        }
    }
    Some(all)
}

fn pre_commit(list: &Mapping) -> Option<Vec<String>> {
    let can_stop = |stage: &&str| HOOKS.contains(stage) || OLD_STAGES.contains(stage);
    let usual = list.get("default_stages");
    let mut all = Vec::new();
    for repo in list.get("repos")?.as_sequence()? {
        let is_local = repo.get("repo")?.as_str()? == "local";
        for hook in repo.get("hooks")?.as_sequence()? {
            if let Some(stages) = hook.get("stages").or(usual) {
                let stages = words(stages)?;
                if !stages.is_empty() && !stages.iter().any(can_stop) {
                    continue;
                }
            }
            if !is_local {
                return None;
            }
            let mut command = vec![hook.get("entry")?.as_str()?];
            if let Some(args) = hook.get("args") {
                command.extend(words(args)?);
            }
            all.push(command.join(" "));
        }
    }
    Some(all)
}

pub(super) fn is_our_list(path: &str, text: &str) -> bool {
    if text.trim().is_empty() {
        return true;
    }
    let list = match path.ends_with(".json") {
        true => serde_json::from_str::<Yaml>(text).ok(),
        false => yaml(text).ok(),
    };
    let list = match list {
        Some(Yaml::Null) => return true,
        Some(Yaml::Mapping(list)) => list,
        _ => return false,
    };
    let commands = match path {
        _ if list.is_empty() => return true,
        ".overcommit.yml" => overcommit(&list),
        ".pre-commit-config.yaml" => pre_commit(&list),
        _ => lefthook(&list),
    };
    let is_own = |command: &String| !command.trim().is_empty() && is_ours(command);
    commands.is_some_and(|all| all.iter().all(is_own))
}
