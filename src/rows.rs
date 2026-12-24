use serde::Deserialize;
use serde::de::{Deserializer, Error, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};
use std::fs;
use std::process::ExitCode;

/// How many rows a report names. The file with the rows before the change holds them all.
const MOST: usize = 20;

/// The fields as they stand in the file, so that no digit of a number is lost.
#[derive(PartialEq)]
struct Row(BTreeMap<String, String>);

impl<'de> Deserialize<'de> for Row {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Row, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = Row;

            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("a row, which is an object")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Row, M::Error> {
                let mut fields = BTreeMap::new();
                while let Some((name, value)) = map.next_entry::<String, Box<RawValue>>()? {
                    match fields.entry(name) {
                        Entry::Vacant(free) => free.insert(value.get().to_owned()),
                        Entry::Occupied(used) => {
                            let name = used.key();
                            return Err(M::Error::custom(format!("{name} stands two times")));
                        }
                    };
                }
                Ok(Row(fields))
            }
        }
        from.deserialize_map(Fields)
    }
}

impl Row {
    fn id(&self) -> Option<String> {
        let id = self.0.get("id")?;
        if id.starts_with('"') {
            return serde_json::from_str(id).ok();
        }
        id.starts_with(|c: char| c == '-' || c.is_ascii_digit())
            .then(|| id.clone())
    }

    fn text(&self) -> String {
        let fields = self.0.iter();
        let fields: Vec<String> = fields
            .map(|(name, value)| format!("{}:{value}", serde_json::Value::from(&**name)))
            .collect();
        format!("{{{}}}", fields.join(","))
    }
}

type Rows = BTreeMap<String, Row>;

fn read(file: &str) -> Result<Rows, String> {
    let told = |error: &dyn fmt::Display| format!("{file} cannot be read as rows: {error}");
    let text = fs::read_to_string(file).map_err(|error| told(&error))?;
    if text.trim().is_empty() {
        return Err(format!("{file} is empty. An export with no row is []"));
    }
    let list: Vec<Row> = if text.trim_start().starts_with('[') {
        serde_json::from_str(&text).map_err(|error| told(&error))?
    } else {
        let lines = serde_json::Deserializer::from_str(&text).into_iter();
        let list: Result<_, _> = lines.collect();
        list.map_err(|error: serde_json::Error| told(&error))?
    };
    let mut rows = Rows::new();
    for row in list {
        let id = row
            .id()
            .ok_or_else(|| told(&"a row has no id that is a text or a number"))?;
        if rows.contains_key(&id) {
            return Err(told(&format!("row {id} stands two times")));
        }
        rows.insert(id, row);
    }
    Ok(rows)
}

/// What changed in one row, with the step that takes it back.
fn change(before: Option<&Row>, after: Option<&Row>) -> Option<String> {
    let (before, after) = match (before, after) {
        (Some(before), Some(after)) if before == after => return None,
        (Some(before), Some(after)) => (&before.0, &after.0),
        (Some(before), None) => return Some(format!("is gone. Undo: add {}", before.text())),
        (None, Some(_)) => return Some("is new. Undo: delete it".into()),
        (None, None) => return None,
    };
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let changed = names
        .into_iter()
        .filter(|name| before.get(*name) != after.get(*name));
    let (names, undo): (Vec<&str>, Vec<String>) = changed
        .map(|name| match before.get(name) {
            Some(value) => (&**name, format!("set {name} to {value}")),
            None => (&**name, format!("take {name} away")),
        })
        .unzip();
    let (names, undo) = (names.join(", "), undo.join(", "));
    Some(format!("changed in {names}. Undo: {undo}"))
}

fn counted(count: usize) -> String {
    format!("{count} row{}", if count == 1 { "" } else { "s" })
}

fn listed(ids: &[&String]) -> String {
    let mut text = String::new();
    for (at, id) in ids.iter().take(MOST).enumerate() {
        let between = if at == 0 { "" } else { ", " };
        let _ = write!(text, "{between}{id}");
    }
    if ids.len() > MOST {
        let _ = write!(text, " and {} more", ids.len() - MOST);
    }
    text
}

struct Asked<'a> {
    ids: &'a str,
    before: &'a str,
    after: Option<&'a str>,
}

fn compare(asked: &Asked) -> Result<String, String> {
    let ids = fs::read_to_string(asked.ids)
        .map_err(|error| format!("{} cannot be read: {error}", asked.ids))?;
    let lines = ids.lines().map(str::trim).filter(|line| !line.is_empty());
    let ids: BTreeSet<String> = lines.map(str::to_owned).collect();
    if ids.is_empty() {
        return Err(format!("{} names no row", asked.ids));
    }
    let before = read(asked.before)?;
    let after = asked.after.map(read).transpose()?;
    if before.is_empty() {
        return Err(format!("{} holds no row", asked.before));
    }
    let is_held = |id: &&String| {
        before.contains_key(*id) || after.as_ref().is_some_and(|rows| rows.contains_key(*id))
    };
    let unknown: Vec<&String> = ids.iter().filter(|id| !is_held(id)).collect();
    if !unknown.is_empty() {
        return Err(format!(
            "no file holds row {} of the list",
            listed(&unknown)
        ));
    }
    let Some(after) = after else {
        return Ok(format!(
            "{} of {} are in the list.",
            ids.len(),
            counted(before.len())
        ));
    };
    let all: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let changes: Vec<(&String, String)> = all
        .into_iter()
        .filter_map(|id| Some((id, change(before.get(id), after.get(id))?)))
        .collect();
    let outside: Vec<_> = changes
        .iter()
        .filter(|(id, _)| !ids.contains(*id))
        .collect();
    if !outside.is_empty() {
        let mut text = String::new();
        for (id, what) in outside.iter().take(MOST) {
            let _ = writeln!(text, "row {id} is not in the list and {what}");
        }
        let _ = write!(
            text,
            "{} outside the list changed. The file {} holds each row as it was.",
            counted(outside.len()),
            asked.before
        );
        return Err(text);
    }
    let changed: BTreeSet<&String> = changes.iter().map(|(id, _)| *id).collect();
    let same: Vec<&String> = ids.iter().filter(|id| !changed.contains(id)).collect();
    let missing = |rows: &Rows| changed.iter().filter(|id| !rows.contains_key(**id)).count();
    let mut text = format!(
        "{} changed ({} new, {} gone), and each one is in the list. The file {} holds them as they were.",
        counted(changed.len()),
        missing(&before),
        missing(&after),
        asked.before
    );
    if !same.is_empty() {
        let _ = write!(
            text,
            "\n{} of the list did not change: {}",
            counted(same.len()),
            listed(&same)
        );
    }
    Ok(text)
}

/// Compares the rows of an export from before a change of live data with one from after it.
pub(crate) fn command(words: &[&str]) -> ExitCode {
    let (ids, before, after) = match words {
        ["--ids", ids, "--before", before] => (ids, before, None),
        ["--ids", ids, "--before", before, "--after", after] => (ids, before, Some(*after)),
        _ => {
            eprintln!("usage: hard-eng {}", crate::cli::usage_of("rows"));
            return ExitCode::from(2);
        }
    };
    match compare(&Asked { ids, before, after }) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("hard-eng rows: {why}");
            ExitCode::FAILURE
        }
    }
}
