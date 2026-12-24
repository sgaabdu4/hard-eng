use crate::debt::Cohort;
use crate::jobs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const FILE: &str = "hard-eng.old.json";

/// A finding of these jobs stops each change, so none of them is ever old.
const NEVER: [&str; 2] = [jobs::SECRETS, jobs::SWITCH_OFFS];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    rule: String,
    first: u64,
    counted: u64,
}

/// The job of this rule, when its findings are never old.
pub(crate) fn never(rule: &str) -> Option<&'static str> {
    let job = rule.split(' ').next();
    NEVER.into_iter().find(|name| job == Some(name))
}

pub(crate) fn read(bytes: &[u8]) -> Result<Vec<Cohort>, String> {
    let entries: Vec<Entry> = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    let mut found = BTreeMap::new();
    for Entry {
        rule,
        first,
        counted,
    } in entries
    {
        let said = crate::plain::one_line(&rule);
        if rule.is_empty() {
            return Err("an entry has no rule".into());
        }
        if first == 0 {
            return Err(format!("the first count of the rule {said} is 0"));
        }
        if let Some(job) = never(&rule) {
            return Err(format!(
                "it counts {said}, and a finding of the job {job} is never old"
            ));
        }
        if found.insert(rule, (first, counted)).is_some() {
            return Err(format!("it has two entries of the rule {said}"));
        }
    }
    let cohorts = found.into_iter().map(|(rule, (first, counted))| Cohort {
        rule,
        first,
        counted,
    });
    Ok(cohorts.collect())
}

/// One entry on each line, in the order of the rules.
pub(crate) fn text(cohorts: &[Cohort]) -> Result<String, String> {
    let entries: BTreeMap<&str, String> = cohorts
        .iter()
        .map(|one| {
            let entry = serde_json::to_string(&Entry {
                rule: one.rule.clone(),
                first: one.first,
                counted: one.counted,
            });
            Ok((one.rule.as_str(), format!("  {}", entry?)))
        })
        .collect::<Result<_, serde_json::Error>>()
        .map_err(|error| error.to_string())?;
    let entries: Vec<String> = entries.into_values().collect();
    Ok(format!("[\n{}\n]\n", entries.join(",\n")))
}
