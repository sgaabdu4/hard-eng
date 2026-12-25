use super::shell::{Assigned, Call, Part, RUN_TEXT, RUN_TIME, Reading, SPACE, Word};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

/// The combinations that are judged for one command text; a word beyond them counts as built at run time.
pub(super) const MOST: usize = 1000;

/// What `$name` can hold: one word, or the list of `"$@"`.
type Values = BTreeSet<Vec<String>>;

fn unknown() -> Values {
    BTreeSet::from([vec![RUN_TEXT.to_owned()]])
}

/// The call with the words that the shell would build, once for each combination of values.
pub(super) fn calls(reading: &Reading, call: &Call, left: &mut usize) -> Vec<Call> {
    let mut call = call.clone();
    for part in call.words.iter_mut().flat_map(|word| &mut word.parts) {
        if let Part::Variable { name, .. } = part
            && let Some(argument) = reading.argument(name, call.at)
        {
            argument.clone_into(name);
        }
    }
    let function = reading.function(call.at);
    let list = function.map_or_else(unknown, |(_, function)| {
        let uses =
            |part: &Part| matches!(part, Part::Variable { name, .. } if list_name(name) == "@");
        let mut parts = call.words.iter().flat_map(|word| &word.parts);
        if parts.any(uses) {
            arguments(reading, function, left)
        } else {
            unknown()
        }
    });
    with_values(reading, &call, list, left)
}

fn is_argument(name: &str) -> bool {
    matches!(name.as_bytes(), [b'1'..=b'9'])
}

/// The list that a variable takes its words from.
fn list_name(name: &str) -> &str {
    if is_argument(name) { "@" } else { name }
}

fn with_values(reading: &Reading, call: &Call, list: Values, left: &mut usize) -> Vec<Call> {
    let mut lists = BTreeMap::new();
    for part in call.words.iter().flat_map(|word| &word.parts) {
        if let Part::Variable { name, .. } = part {
            for name in ["IFS", list_name(name)] {
                let values = || reading.values(name, call.at);
                lists.entry(name).or_insert_with(values);
            }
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
            .flat_map(|word| {
                if is_folder_alone(word, choice) && reading.sources("PWD", call.at).is_empty() {
                    vec![word.clone()]
                } else {
                    split(word, choice)
                }
            })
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

/// A word whose only variable is the folder of the shell, which the text does not set, keeps its parts.
fn is_folder_alone(word: &Word, choice: &HashMap<&str, Vec<String>>) -> bool {
    let is_folder = |part: &Part| match part {
        Part::Text(_) => true,
        Part::Variable { name, .. } => name == "PWD",
    };
    word.holds("PWD")
        && word.parts.iter().all(is_folder)
        && choice
            .get("PWD")
            .is_some_and(|values| values == &[RUN_TEXT])
}

/// A quoted variable stays one word; an unquoted one is split where `IFS` says and can match file names.
fn split(word: &Word, choice: &HashMap<&str, Vec<String>>) -> Vec<Word> {
    if word.parts.is_empty() {
        return vec![word.clone()];
    }
    let mut found = Vec::new();
    let mut open: Option<String> = None;
    let marks = choice.get("IFS").and_then(|values| values.first());
    let marks = marks.filter(|marks| !marks.contains(RUN_TIME));
    let marks = marks.map_or(SPACE, |marks| marks);
    for part in &word.parts {
        let (name, quoted) = match part {
            Part::Text(text) => {
                open.get_or_insert_default().push_str(text);
                continue;
            }
            Part::Variable { name, quoted } => (name.as_str(), *quoted),
        };
        let mut values = choice.get(list_name(name)).map_or(&[][..], |list| list);
        if values != [RUN_TEXT]
            && let Some(at) = name.parse::<usize>().ok().filter(|_| is_argument(name))
        {
            values = values.get(at - 1..at).unwrap_or_default();
        }
        if quoted && name != "@" {
            open.get_or_insert_default();
        }
        for (at, value) in values.iter().enumerate() {
            if at > 0 {
                found.extend(open.take());
            }
            if quoted {
                open.get_or_insert_default().push_str(value);
                continue;
            }
            for (at, piece) in value.split(|c| marks.contains(c)).enumerate() {
                if at > 0 {
                    found.extend(open.take());
                }
                if !piece.is_empty() {
                    let piece = piece.replace(['*', '?', '['], RUN_TEXT);
                    open.get_or_insert_default().push_str(&piece);
                }
            }
        }
    }
    found.extend(open);
    found.into_iter().map(|text| word.with(text)).collect()
}

impl Reading {
    /// The assignments in the text that can give a variable its value at a place, and whether one of them surely did.
    fn given(&self, name: &str, at: usize) -> (bool, Vec<&Assigned>) {
        if ["*", name]
            .iter()
            .any(|name| self.unfollowed.contains(*name))
        {
            return (false, Vec::new());
        }
        let named = self.assigned.iter().filter(|one| one.name == name);
        let sure = named.clone().filter(|one| one.holds.contains(&at));
        let sure = sure.map(|one| one.at).max();
        let here = self.function(at);
        let is_home = here.is_none() || sure.is_some_and(|sure| self.function(sure) == here);
        let counts = |one: &&Assigned| {
            let there = self.function(one.at).filter(|there| Some(*there) != here);
            let mut locals = self.locals.iter();
            if is_home
                && there.is_some()
                && locals.any(|(range, local)| local == name && range.contains(&one.at))
            {
                return false;
            }
            if one.at < at {
                return there.is_some() || Some(one.at) >= sure;
            }
            let again = |range: &Range<usize>| {
                let is_set = sure.is_some_and(|sure| range.contains(&sure));
                range.contains(&at) && (there.is_some() || !is_set)
            };
            let mut loops = self.loops.iter().map(|one| &one.range);
            loops.any(|range| range.contains(&one.at) && again(range))
                || self.functions.iter().any(|(range, _)| again(range))
        };
        (sure.is_some(), named.filter(counts).collect())
    }

    /// The words in the text that can give a variable its value at a place.
    pub(super) fn sources(&self, name: &str, at: usize) -> Vec<&Word> {
        let given = self.given(name, at).1.into_iter();
        given.flat_map(|one| &one.values).collect()
    }

    /// The argument of the function that is all that a variable can hold at a place.
    fn argument(&self, name: &str, at: usize) -> Option<&str> {
        let (true, given) = self.given(name, at) else {
            return None;
        };
        let [one] = &*given else {
            return None;
        };
        let parts = one.values.iter().flat_map(|value| &value.parts);
        match &*parts.collect::<Vec<_>>() {
            [Part::Variable { name, .. }]
                if is_argument(name) && self.function(one.at) == self.function(at) =>
            {
                Some(name)
            }
            _ => None,
        }
    }

    /// The values that the assignments in the text give a variable at a place.
    fn values(&self, name: &str, at: usize) -> Values {
        let (is_sure, given) = self.given(name, at);
        let values = given.iter().flat_map(|one| &one.values);
        let mut found: Values = values.map(|value| vec![value.text.clone()]).collect();
        if !is_sure && name == "IFS" && given.is_empty() {
            found.insert(vec![SPACE.to_owned()]);
        } else if !is_sure {
            found.extend(unknown());
        }
        found
    }
}
