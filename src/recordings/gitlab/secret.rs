//! Why the output of a GitLab job can hold a secret: what the job is given, reads and writes out.

use super::{Pipeline, Variables, Walk};
use std::collections::BTreeSet;
use yaml_serde::Value;

/// The keys that a job takes from `default` or from the top of the file when it has none.
const GIVEN: [&str; 10] = [
    "after_script",
    "artifacts",
    "before_script",
    "cache",
    "hooks",
    "id_tokens",
    "identity",
    "image",
    "services",
    "tags",
];
/// The keys that hand a credential to the job.
const CREDENTIALS: [&str; 3] = ["secrets", "id_tokens", "identity"];

fn texts(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Sequence(items) => items.iter().for_each(|item| texts(item, into)),
        Value::Mapping(map) => map.values().for_each(|item| texts(item, into)),
        Value::Tagged(tagged) => texts(&tagged.value, into),
        _ => {}
    }
}

/// The `variables` of each rule, also of rules that `!reference` puts in a list of their own.
fn of_rules<'v>(rules: &'v Value, into: &mut Vec<&'v Value>) {
    match rules {
        Value::Sequence(items) => items.iter().for_each(|item| of_rules(item, into)),
        other => into.extend(other.get("variables")),
    }
}

impl Pipeline {
    fn variables(&self, job: &Value) -> Variables {
        let expanded = |found: Option<&Value>| {
            found.map(|value| self.expanded(value, &mut BTreeSet::new(), 0))
        };
        let global = expanded(self.keys.get("variables"));
        let own = expanded(job.get("variables"));
        let workflow = self.keys.get("workflow").and_then(|it| it.get("rules"));
        let rules = [expanded(workflow), expanded(job.get("rules"))];
        let mut ruled = Vec::new();
        for rule in rules.iter().flatten() {
            of_rules(rule, &mut ruled);
        }
        Variables::of(global.as_ref(), job, own.as_ref(), &ruled)
    }

    /// The job with all that the file gives it, but its `variables`.
    fn whole(&self, job: &Value) -> Value {
        let mut files = BTreeSet::new();
        let mut whole = self.expanded(job, &mut files, 0);
        if let Value::Mapping(map) = &mut whole {
            for key in GIVEN {
                if let Some(value) = self.inherited(job, key, &mut files) {
                    map.insert(key.into(), value);
                }
            }
            map.remove("variables");
        }
        whole
    }

    pub(super) fn secret(
        &self,
        job: &Value,
        scripts: &[Vec<String>],
        walk: &Walk<'_>,
    ) -> Option<String> {
        let whole = self.whole(job);
        let given = |key: &&str| whole.get(*key).is_some_and(|value| !value.is_null());
        if let Some(key) = CREDENTIALS.into_iter().find(given) {
            return Some(format!("has {key}"));
        }
        let mut read = scripts.concat();
        texts(&whole, &mut read);
        read.extend(walk.printed.iter().map(|name| format!("${name}")));
        if let Some(name) = self.variables(job).secret(&read) {
            return Some(format!("reads a stored variable (${name})"));
        }
        let dump = walk.dump.as_ref();
        dump.map(|command| format!("prints the environment ({command})"))
    }
}
