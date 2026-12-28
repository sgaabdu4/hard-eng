//! The things that a config file states beside the ones that a server holds.
//! Only what the file states is asked, because the server adds settings of its own.

use crate::plain::Object;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Name = (String, String);

/// The tables and buckets of the server, as it gives them.
#[derive(Default)]
pub(super) struct Held {
    pub(super) databases: BTreeMap<String, Object>,
    pub(super) tables: BTreeMap<Name, Object>,
    pub(super) buckets: BTreeMap<String, Object>,
}

#[derive(Default)]
pub(super) struct Stated {
    pub(super) has_databases: bool,
    pub(super) has_tables: bool,
    pub(super) has_buckets: bool,
    /// A table can name a database that no list holds.
    pub(super) databases: BTreeMap<String, Object>,
    tables: BTreeMap<Name, Object>,
    buckets: BTreeMap<String, Object>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// It is not there, or holds another type of value, so code that uses it fails.
    Shape,
    Setting,
    /// Live holds it and the file does not.
    More,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Difference {
    pub(crate) kind: Kind,
    pub(crate) said: String,
}

/// The two names of each list and setting: the older one of a collection, and the one of a table.
const NAMES: [(&str, &str); 6] = [
    ("attributes", "columns"),
    ("collections", "tables"),
    ("databases", "tablesDB"),
    ("documentSecurity", "rowSecurity"),
    ("relatedCollection", "relatedTable"),
    ("relatedCollectionId", "relatedTable"),
];
const TABLE: [&str; 3] = ["$permissions", "enabled", "rowSecurity"];
const BUCKET: [&str; 8] = [
    "$permissions",
    "allowedFileExtensions",
    "antivirus",
    "compression",
    "enabled",
    "encryption",
    "fileSecurity",
    "maximumFileSize",
];
/// A change of these makes a column anew.
const COLUMN_SHAPE: [&str; 7] = [
    "array",
    "format",
    "relatedTable",
    "relationType",
    "twoWay",
    "twoWayKey",
    "type",
];
const COLUMN: [&str; 8] = [
    "default", "elements", "encrypt", "max", "min", "onDelete", "required", "size",
];
const INDEX: [&str; 3] = ["columns", "orders", "type"];
/// Lists in which the order means nothing.
const SETS: [&str; 3] = ["$permissions", "allowedFileExtensions", "elements"];

fn get<'o>(of: &'o Object, name: &str) -> Option<&'o Value> {
    let older = || {
        let mut names = NAMES.iter().filter(|(_, new)| *new == name);
        names.find_map(|(old, _)| of.get(*old))
    };
    of.get(name).or_else(older).filter(|value| !value.is_null())
}

/// A default that the file sets to nothing is stated too.
fn wanted<'o>(of: &'o Object, name: &str) -> Option<&'o Value> {
    get(of, name).or_else(|| (name == "default").then(|| of.get(name)).flatten())
}

/// The minute in UTC, counted from one fixed day, and the seconds. A text with no clock of its own counts as UTC.
fn moment(value: &Value) -> Option<(i64, String)> {
    let text = value.as_str()?.trim().replacen(' ', "T", 1);
    let (day, clock) = text.split_once('T').unwrap_or((&text, "00:00"));
    let number = |text: &str| text.parse::<i64>().ok();
    let hours = |text: &str| {
        let (hour, minute) = text.split_once(':').unwrap_or((text, "0"));
        Some(number(hour)? * 60 + number(minute)?)
    };
    let clock = clock.trim_end_matches('Z');
    let (clock, ahead) = if let Some((clock, zone)) = clock.split_once('+') {
        (clock, hours(zone)?)
    } else if let Some((clock, zone)) = clock.split_once('-') {
        (clock, -hours(zone)?)
    } else {
        (clock, 0)
    };
    let mut parts = clock.splitn(3, ':');
    let minutes = number(parts.next()?)? * 60 + number(parts.next()?)?;
    let seconds = parts.next().unwrap_or("00");
    let (whole, part) = seconds.split_once('.').unwrap_or((seconds, ""));
    let seconds = format!("{whole}.{}", part.trim_end_matches('0'));
    let mut parts = day.splitn(3, '-').map(number);
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    // The year begins in March, so that the day of a leap year is its last one.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let leaps = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    let days = year * 365 + leaps + (month * 153 + 2) / 5 + day;
    Some((days * 1440 + minutes - ahead, seconds))
}

fn text<'o>(of: &'o Object, name: &str) -> Option<&'o str> {
    get(of, name).and_then(Value::as_str)
}

/// The entries of a list by their id. A file with an entry that has none is not known.
fn entries(of: &Object, list: &str, id: &str) -> Result<Option<BTreeMap<String, Object>>, String> {
    let Some(value) = get(of, list) else {
        return Ok(None);
    };
    let wrong = || format!("{list} holds an entry that is no object with {id}");
    let list = value.as_array().ok_or_else(wrong)?;
    let entries = list.iter().map(|entry| {
        let entry = entry.as_object().ok_or_else(wrong)?;
        let name = entry.get(id).and_then(Value::as_str).ok_or_else(wrong)?;
        Ok((name.to_owned(), entry.clone()))
    });
    entries.collect::<Result<_, String>>().map(Some)
}

impl Stated {
    /// The kinds of things that the file states.
    pub(super) fn kinds(&self) -> Vec<&'static str> {
        [
            (self.has_databases, "databases"),
            (self.has_tables, "tables"),
            (self.has_buckets, "buckets"),
        ]
        .into_iter()
        .filter_map(|(has, name)| has.then_some(name))
        .collect()
    }

    pub(super) fn of(file: &Object) -> Result<Stated, String> {
        let mut stated = Stated::default();
        for list in ["databases", "tablesDB"] {
            if let Some(held) = entries(file, list, "$id")? {
                stated.has_databases = true;
                stated.databases.extend(held);
            }
        }
        for list in ["collections", "tables"] {
            let tables = match file.get(list) {
                None | Some(Value::Null) => continue,
                Some(Value::Array(tables)) => tables,
                Some(_) => return Err(format!("{list} is no list")),
            };
            stated.has_tables = true;
            // A list with no table states that live has none.
            stated.has_databases = true;
            for table in tables {
                let name = |id: &str| Some(table.get(id)?.as_str()?.to_owned());
                let (Some(database), Some(id), Some(table)) =
                    (name("databaseId"), name("$id"), table.as_object())
                else {
                    return Err(format!("{list} holds an entry with no $id and databaseId"));
                };
                stated.databases.entry(database.clone()).or_default();
                stated.tables.insert((database, id), table.clone());
            }
        }
        if let Some(buckets) = entries(file, "buckets", "$id")? {
            stated.has_buckets = true;
            stated.buckets = buckets;
        }
        Ok(stated)
    }
}

/// `write(...)` stands for three rights, and the server gives them one by one.
fn rights(value: &str) -> Vec<String> {
    match value.strip_prefix("write(") {
        Some(role) => ["create", "delete", "update"]
            .map(|right| format!("{right}({role}"))
            .to_vec(),
        None => vec![value.to_owned()],
    }
}

fn is_same(name: &str, stated: &Value, held: &Value) -> bool {
    let set = |value: &Value| -> Option<BTreeSet<String>> {
        let list = value.as_array()?;
        let texts = list.iter().map(|one| Some(rights(one.as_str()?)));
        Some(
            texts
                .collect::<Option<Vec<_>>>()?
                .concat()
                .into_iter()
                .collect(),
        )
    };
    if name == "orders" {
        return stated.to_string().eq_ignore_ascii_case(&held.to_string());
    }
    if SETS.contains(&name) {
        return set(stated).is_some() && set(stated) == set(held);
    }
    match (stated.as_f64(), held.as_f64()) {
        // The CLI writes the ends of a 64-bit number as a rounded one.
        (Some(stated), Some(held)) => stated.total_cmp(&held).is_eq() || stated == held,
        _ => stated == held,
    }
}

/// The value on one line, cut when it is long.
fn shown(value: &Value) -> String {
    const LONGEST: usize = 60;
    let text = value.to_string();
    if text.chars().count() <= LONGEST {
        return text;
    }
    text.chars().take(LONGEST).chain("...".chars()).collect()
}

struct Found(Vec<Difference>);

impl Found {
    fn add(&mut self, kind: Kind, said: String) {
        self.0.push(Difference { kind, said });
    }

    fn settings(
        &mut self,
        kind: Kind,
        thing: &str,
        names: &[&str],
        stated: &Object,
        held: &Object,
    ) {
        for name in names {
            let Some(wanted) = wanted(stated, name) else {
                continue;
            };
            let absent = Value::Null;
            let there = get(held, name).unwrap_or(&absent);
            let is_empty = |value: &Value| {
                value == false || value == "" || value.as_array().is_some_and(Vec::is_empty)
            };
            if is_same(name, wanted, there)
                || there.is_null() && is_empty(wanted) && *name != "default"
            {
                continue;
            }
            self.add(
                kind,
                format!(
                    "{thing}: live has {name} {}, the file {}",
                    shown(there),
                    shown(wanted)
                ),
            );
        }
    }

    /// A column or an index that the server did not finish.
    fn status(&mut self, thing: &str, held: &Object) {
        if let Some(status) = text(held, "status").filter(|status| *status != "available") {
            let why = text(held, "error").filter(|why| !why.is_empty());
            let why = why.map(|why| format!(": {why}")).unwrap_or_default();
            self.add(Kind::Shape, format!("{thing}: live calls it {status}{why}"));
        }
    }

    fn table(&mut self, name: &str, stated: &Object, held: &Object) -> Result<(), String> {
        self.settings(
            Kind::Setting,
            &format!("the table {name}"),
            &TABLE,
            stated,
            held,
        );
        let there = entries(held, "columns", "key")?.unwrap_or_default();
        let mut known = BTreeSet::new();
        for (key, column) in entries(stated, "columns", "key")?.unwrap_or_default() {
            let thing = format!("the column {name}.{key}");
            known.insert(key.clone());
            let Some(live) = there.get(&key) else {
                let before =
                    text(&column, "previousKey").filter(|before| there.contains_key(*before));
                if let Some(before) = before {
                    known.insert(before.to_owned());
                    self.add(
                        Kind::Shape,
                        format!("{thing}: live still calls it {before}"),
                    );
                } else {
                    self.add(Kind::Shape, format!("{thing}: live lacks it"));
                }
                continue;
            };
            self.status(&thing, live);
            // The name of the other side counts only when there is one.
            let is_two_way = get(&column, "twoWay") == Some(&Value::Bool(true));
            let shape = COLUMN_SHAPE
                .into_iter()
                .filter(|name| *name != "twoWayKey" || is_two_way);
            self.settings(
                Kind::Shape,
                &thing,
                &shape.collect::<Vec<_>>(),
                &column,
                live,
            );
            let both = (column.get("default"), live.get("default"));
            let is_one_moment = text(live, "type") == Some("datetime")
                && matches!(both, (Some(Value::String(_)), Some(Value::String(_))))
                && match (both.0.and_then(moment), both.1.and_then(moment)) {
                    (Some(stated), Some(held)) => stated == held,
                    _ => false,
                };
            // The server gives no size for a type that has none, and no push can set one.
            let has_no_size = get(live, "size").is_none();
            let names = COLUMN.into_iter().filter(|name| {
                !(is_one_moment && *name == "default" || has_no_size && *name == "size")
            });
            self.settings(
                Kind::Setting,
                &thing,
                &names.collect::<Vec<_>>(),
                &column,
                live,
            );
        }
        // The other side of a two-way relation is made by the server, and the file of its table need not state it.
        for (key, live) in &there {
            if !known.contains(key) && text(live, "side") != Some("child") {
                self.add(Kind::More, format!("the column {name}.{key}"));
            }
        }
        let there = entries(held, "indexes", "key")?.unwrap_or_default();
        let stated = entries(stated, "indexes", "key")?.unwrap_or_default();
        for (key, index) in &stated {
            let thing = format!("the index {name}.{key}");
            let Some(live) = there.get(key) else {
                self.add(Kind::Setting, format!("{thing}: live lacks it"));
                continue;
            };
            self.status(&thing, live);
            self.settings(Kind::Setting, &thing, &INDEX, index, live);
        }
        for key in there.keys().filter(|key| !stated.contains_key(*key)) {
            self.add(Kind::More, format!("the index {name}.{key}"));
        }
        Ok(())
    }
}

pub(super) fn compare(stated: &Stated, held: &Held) -> Result<Vec<Difference>, String> {
    let mut found = Found(Vec::new());
    for (id, database) in &stated.databases {
        let thing = format!("the database {id}");
        match held.databases.get(id) {
            Some(live) => found.settings(Kind::Setting, &thing, &["enabled"], database, live),
            None => found.add(Kind::Shape, format!("{thing}: live lacks it")),
        }
    }
    for id in held.databases.keys() {
        if !stated.databases.contains_key(id) {
            found.add(Kind::More, format!("the database {id}"));
        }
    }
    for (key, table) in &stated.tables {
        let name = format!("{}.{}", key.0, key.1);
        match held.tables.get(key) {
            Some(live) => found.table(&name, table, live)?,
            // The line of the database says it for all its tables.
            None if !held.databases.contains_key(&key.0) => {}
            None => found.add(Kind::Shape, format!("the table {name}: live lacks it")),
        }
    }
    for key in held.tables.keys() {
        if !stated.tables.contains_key(key) {
            found.add(Kind::More, format!("the table {}.{}", key.0, key.1));
        }
    }
    for (id, bucket) in &stated.buckets {
        let thing = format!("the bucket {id}");
        match held.buckets.get(id) {
            Some(live) => found.settings(Kind::Setting, &thing, &BUCKET, bucket, live),
            None => found.add(Kind::Shape, format!("{thing}: live lacks it")),
        }
    }
    for id in held.buckets.keys() {
        if !stated.buckets.contains_key(id) {
            found.add(Kind::More, format!("the bucket {id}"));
        }
    }
    Ok(found.0)
}
