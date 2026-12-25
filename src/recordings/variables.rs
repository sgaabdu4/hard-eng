//! Whether a GitLab job reads a value that can be secret.

use std::collections::BTreeMap;
use yaml_serde::Value;

/// Set by the shell, and never a secret.
const SHELL: [&str; 3] = ["HOME", "PATH", "PWD"];
/// The predefined variables that GitLab's reference lists and whose value is no secret.
const PREDEFINED: &str = include_str!("predefined.txt");

/// The values that the YAML gives a name. `None` for a value that is set for the run.
#[derive(Default)]
pub(super) struct Variables(BTreeMap<String, Vec<Option<String>>>);

fn literal(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Mapping(_) => {
            let expands = value.get("expand").and_then(Value::as_bool) != Some(false);
            let found = literal(value.get("value")?)?;
            Some(if expands { found } else { String::new() })
        }
        _ => None,
    }
}

fn entries(map: Option<&Value>) -> impl Iterator<Item = (&str, &Value)> {
    let found = map.and_then(Value::as_mapping).into_iter().flatten();
    found.filter_map(|(key, value)| Some((key.as_str()?, value)))
}

fn names(text: &str) -> impl Iterator<Item = &str> {
    text.split('$').skip(1).filter_map(|rest| {
        let rest = rest.strip_prefix('{').unwrap_or(rest);
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
        let name = rest.get(..end.unwrap_or(rest.len()))?;
        let is_name = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
        is_name.then_some(name)
    })
}

fn is_plain(name: &str) -> bool {
    SHELL.contains(&name) || PREDEFINED.lines().any(|line| line == name)
}

impl Variables {
    /// The variables of the pipeline, of the job, of its matrix and of its rules.
    pub(super) fn of(
        global: Option<&Value>,
        job: &Value,
        own: Option<&Value>,
        ruled: &[&Value],
    ) -> Self {
        let inherit = job.get("inherit").and_then(|it| it.get("variables"));
        let takes = |name: &str| match inherit {
            Some(Value::Sequence(list)) => list.iter().any(|one| one.as_str() == Some(name)),
            other => other.and_then(Value::as_bool) != Some(false),
        };
        let mut found = BTreeMap::new();
        let global = entries(global).filter(|(name, _)| takes(name));
        for (name, value) in global.chain(entries(own)) {
            found.insert(name.to_owned(), vec![literal(value)]);
        }
        let matrix = job.get("parallel").and_then(|it| it.get("matrix"));
        let matrix = matrix.and_then(Value::as_sequence).into_iter().flatten();
        for (name, value) in matrix.flat_map(|one| entries(Some(one))) {
            let values = match value {
                Value::Sequence(list) => list.iter().map(literal).collect(),
                one => vec![literal(one)],
            };
            found.entry(name.to_owned()).or_default().extend(values);
        }
        // A rule sets its value only when it matches, so the name can also come from outside.
        for (name, value) in ruled.iter().flat_map(|one| entries(Some(one))) {
            let outside = || if is_plain(name) { vec![] } else { vec![None] };
            let values = found.entry(name.to_owned()).or_insert_with(outside);
            values.push(literal(value));
        }
        Variables(found)
    }

    fn can_be_secret<'a>(&'a self, name: &'a str, path: &mut Vec<&'a str>) -> bool {
        let values = self.0.get(name).filter(|_| !path.contains(&name));
        let Some(values) = values else {
            return !is_plain(name);
        };
        path.push(name);
        let found = values.iter().any(|value| match value {
            Some(text) => names(text).any(|next| self.can_be_secret(next, path)),
            None => true,
        });
        path.pop();
        found
    }

    /// The first name that the scripts or the values read and that can be secret.
    pub(super) fn secret(&self, scripts: &[String]) -> Option<String> {
        let values = self.0.values().flatten().flatten();
        let mut read = scripts.iter().chain(values).flat_map(|text| names(text));
        read.find(|name| self.can_be_secret(name, &mut Vec::new()))
            .map(str::to_owned)
    }
}
