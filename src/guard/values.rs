use super::shell::{Call, Part, RUN_TIME, Reading, Word};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The combinations that are judged for one command text; a word beyond them counts as built at run time.
pub(super) const MOST: usize = 1000;

/// What `$name` can hold: one word, or the list of `"$@"`.
type Values = BTreeSet<Vec<String>>;

fn unknown() -> Values {
    BTreeSet::from([vec![RUN_TIME.to_string()]])
}

/// The call with the words that the shell would build, once for each combination of values.
pub(super) fn calls(reading: &Reading, call: &Call, left: &mut usize) -> Vec<Call> {
    let function = reading.function(call.at);
    let list = function.map_or_else(unknown, |function| {
        let uses = |part: &Part| matches!(part, Part::Variable { name, .. } if name == "@");
        let mut parts = call.words.iter().flat_map(|word| &word.parts);
        if parts.any(uses) {
            arguments(reading, function, left)
        } else {
            unknown()
        }
    });
    with_values(reading, call, list, left)
}

fn with_values(reading: &Reading, call: &Call, list: Values, left: &mut usize) -> Vec<Call> {
    let mut lists = BTreeMap::new();
    for part in call.words.iter().flat_map(|word| &word.parts) {
        if let Part::Variable { name, .. } = part {
            lists.insert(name.as_str(), reading.values(name, call.at));
        }
    }
    if lists.is_empty() {
        return vec![call.clone()];
    }
    lists.entry("@").and_modify(|values| *values = list);
    let mut lists: Vec<_> = lists.into_iter().collect();
    lists.sort_by_key(|(_, list)| list.len());
    let mut all = vec![HashMap::new()];
    for (name, mut list) in lists {
        if all.len() * list.len() > *left {
            list = unknown();
        }
        let with = |choice: &HashMap<_, _>, value: &Vec<String>| {
            let mut choice = choice.clone();
            choice.insert(name, value.clone());
            choice
        };
        all = all
            .iter()
            .flat_map(|choice| list.iter().map(|value| with(choice, value)))
            .collect();
    }
    *left = left.saturating_sub(all.len());
    let made = all.iter().map(|choice| Call {
        words: call
            .words
            .iter()
            .flat_map(|word| split(word, choice))
            .collect(),
        ..call.clone()
    });
    made.collect()
}

/// The lists that the calls of a function in the text give its `"$@"`.
fn arguments(reading: &Reading, function: &str, left: &mut usize) -> Values {
    let mut found = Values::new();
    let mut is_known = !reading.unfollowed.contains(&format!("@{function}"));
    for call in &reading.calls {
        let Some((first, rest)) = call.words.split_first() else {
            continue;
        };
        let starts = !first.is_known() || reading.is_function(&first.text);
        is_known &= !(starts && rest.iter().any(|word| word.text == function));
        if first.is_known() && first.text != function {
            continue;
        }
        for call in with_values(reading, call, unknown(), left) {
            let mut words = call.words.into_iter().map(|word| word.text);
            if words.next().as_deref() == Some(function) {
                found.insert(words.collect());
            }
        }
    }
    if is_known && !found.is_empty() {
        found
    } else {
        unknown()
    }
}

/// A quoted variable stays one word; an unquoted one is split at white space and can match file names.
fn split(word: &Word, choice: &HashMap<&str, Vec<String>>) -> Vec<Word> {
    if word.parts.is_empty() {
        return vec![word.clone()];
    }
    let mut found = Vec::new();
    let mut open: Option<String> = None;
    for part in &word.parts {
        let (name, quoted) = match part {
            Part::Text(text) => {
                open.get_or_insert_default().push_str(text);
                continue;
            }
            Part::Variable { name, quoted } => (name.as_str(), *quoted),
        };
        for (at, value) in choice.get(name).into_iter().flatten().enumerate() {
            if at > 0 {
                found.extend(open.take());
            }
            if quoted {
                open.get_or_insert_default().push_str(value);
                continue;
            }
            for (at, piece) in value.split([' ', '\t', '\n']).enumerate() {
                if at > 0 {
                    found.extend(open.take());
                }
                if !piece.is_empty() {
                    let piece = piece.replace(['*', '?', '['], &RUN_TIME.to_string());
                    open.get_or_insert_default().push_str(&piece);
                }
            }
        }
    }
    found.extend(open);
    found.into_iter().map(|text| word.with(text)).collect()
}

impl Reading {
    /// The values that the assignments in the text give a variable at a place.
    fn values(&self, name: &str, at: usize) -> Values {
        if ["*", name]
            .iter()
            .any(|name| self.unfollowed.contains(*name))
        {
            return unknown();
        }
        let named = self.assigned.iter();
        let named = named.filter(|one| one.name == name || one.name == "*");
        let sure = named.clone().filter(|one| one.holds.contains(&at));
        let sure = sure.map(|one| one.at).max();
        let mut found = if sure.is_some() {
            Values::new()
        } else {
            unknown()
        };
        for one in named {
            let is_later = one.at > at && !self.repeats(at);
            if self.function(one.at).is_some() || Some(one.at) >= sure && !is_later {
                found.extend(one.values.iter().map(|value| vec![value.clone()]));
            }
        }
        found
    }
}
