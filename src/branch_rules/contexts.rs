use crate::deploy_start::yaml;
use crate::host::{Host, HostError};
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value;

pub(super) const LEAST_HEADS: usize = 3;
const REQUEST: &str = "pull_request";
const TYPES: [&str; 3] = ["opened", "synchronize", "reopened"];

pub(super) struct Seen {
    pub usable: usize,
    pub empty: usize,
    pub asked: BTreeSet<String>,
    /// Each name that is not asked, with why it runs only for some requests.
    pub filtered: BTreeMap<String, String>,
    /// The names that are on every request and never judged anything.
    pub silent: BTreeSet<String>,
    /// Each name that a check run of any app or a commit status gave a head.
    pub all: BTreeSet<String>,
}

#[derive(Default)]
struct Name {
    heads: BTreeSet<usize>,
    speaks: bool,
    waits: bool,
    /// The heads on which each workflow made it.
    paths: BTreeMap<String, BTreeSet<usize>>,
}

pub(super) fn seen(host: &Host, repo: &str, branch: &str) -> Result<Seen, String> {
    read(host, repo, branch).map_err(|error| error.0)
}

fn read(host: &Host, repo: &str, branch: &str) -> Result<Seen, HostError> {
    let mut names: BTreeMap<String, Name> = BTreeMap::new();
    let mut all = BTreeSet::new();
    let mut usable = Vec::new();
    let mut empty = 0;
    for head in host.merged_heads(repo, branch)? {
        let checks = host.check_runs(repo, &head)?;
        all.extend(checks.iter().map(|check| check.name.clone()));
        let states = host.states(repo, &head)?;
        all.extend(states.into_iter().map(|state| state.context));
        let runs = host.all_runs(repo, &head)?;
        let suites: BTreeMap<u64, &str> = runs
            .iter()
            .filter(|run| run.event == REQUEST)
            .filter(|run| run.conclusion.as_deref() != Some("action_required"))
            .filter_map(|run| Some((run.check_suite_id?, run.path.as_str())))
            .collect();
        if suites.is_empty() {
            empty += 1;
            continue;
        }
        for check in checks {
            let Some(path) = suites.get(&check.check_suite.id) else {
                continue;
            };
            let name = names.entry(check.name).or_default();
            let made = name.paths.entry((*path).to_owned()).or_default();
            made.insert(usable.len());
            name.heads.insert(usable.len());
            let ended = check.conclusion.as_deref();
            name.speaks |= !matches!(ended, Some("skipped" | "neutral"));
            name.waits |= check.status == "waiting";
        }
        usable.push(head);
    }
    let mut seen = Seen {
        usable: usable.len(),
        empty,
        asked: BTreeSet::new(),
        filtered: BTreeMap::new(),
        silent: BTreeSet::new(),
        all,
    };
    let mut workflows: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (text, name) in names {
        let span = name.heads.last().map_or(0, |oldest| oldest + 1);
        if name.heads.len() != span || span < LEAST_HEADS {
            let why = format!("{} of {} heads", name.heads.len(), usable.len());
            seen.filtered.insert(text, why);
            continue;
        }
        if !name.speaks {
            seen.silent.insert(text);
            continue;
        }
        if name.waits {
            continue;
        }
        // Only a workflow that made the name on every head of the span vouches for the next request.
        let mut first = Some("no one workflow made it on each of those heads".to_owned());
        let mut every = false;
        let steady = name
            .paths
            .into_iter()
            .filter(|(_, made)| made.len() == span);
        for (path, _) in steady {
            let why = match workflows.get(&path) {
                Some(why) => why.clone(),
                None => {
                    // The tip is what the next request starts from.
                    let why = match host.file_text_at(repo, &path, branch) {
                        Ok(file) => some_requests(&path, file.as_deref()),
                        Err(error) => Some(unread(&path, &error.0)),
                    };
                    workflows.insert(path, why.clone());
                    why
                }
            };
            match why {
                Some(why) => first = Some(why),
                None => {
                    every = true;
                    break;
                }
            }
        }
        match first {
            Some(why) if !every => {
                seen.filtered.insert(text, why);
            }
            _ => {
                seen.asked.insert(text);
            }
        }
    }
    Ok(seen)
}

fn unread(path: &str, why: &str) -> String {
    format!("unread workflow {}: {why}", path.escape_default())
}

/// Why the workflow does not start on every request, `None` when it does.
fn some_requests(path: &str, file: Option<&str>) -> Option<String> {
    let unread = || Some(format!("unread workflow {}", path.escape_default()));
    let Some(Ok(workflow)) = file.map(yaml) else {
        return unread();
    };
    let on = workflow
        .get("on")
        .or_else(|| workflow.as_mapping()?.get(Value::Bool(true)));
    let is_request = |event: &Value| event.as_str() == Some(REQUEST);
    match on {
        Some(event) if is_request(event) => None,
        Some(Value::Sequence(events)) if events.iter().any(is_request) => None,
        Some(Value::Mapping(events)) => match events.get(REQUEST) {
            Some(Value::Null) => None,
            Some(Value::Mapping(filters)) => {
                if filters.contains_key("paths") || filters.contains_key("paths-ignore") {
                    return Some("paths".to_owned());
                }
                let types = filters.get("types")?;
                let listed = types.as_sequence().map_or(&[][..], Vec::as_slice);
                let has = |wanted: &str| listed.iter().any(|one| one.as_str() == Some(wanted));
                (!TYPES.into_iter().all(has)).then(|| "types".to_owned())
            }
            _ => unread(),
        },
        _ => unread(),
    }
}
