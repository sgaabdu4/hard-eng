//! The things that a config file states beside the ones that a server holds.
//! Only what the file states is asked, because the server adds settings of its own.

use crate::plain::Object;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Name = (String, String);

/// The tables and buckets of the server, as it gives them.
#[derive(Default)]
pub(super) struct Held {
    pub(super) databases: BTreeSet<String>,
    pub(super) tables: BTreeMap<Name, Object>,
    pub(super) buckets: BTreeMap<String, Object>,
}

#[derive(Default)]
pub(super) struct Stated {
    pub(super) has_tables: bool,
    pub(super) has_buckets: bool,
    pub(super) databases: BTreeSet<String>,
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
const COLUMN_SHAPE: [&str; 4] = ["array", "format", "relatedTable", "type"];
const COLUMN: [&str; 9] = [
    "default",
    "elements",
    "encrypt",
    "max",
    "min",
    "onDelete",
    "relationType",
    "required",
    "size",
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
    pub(super) fn is_empty(&self) -> bool {
        !self.has_tables && !self.has_buckets
    }

    pub(super) fn of(file: &Object) -> Result<Stated, String> {
        let mut stated = Stated::default();
        for list in ["databases", "tablesDB"] {
            let held = entries(file, list, "$id")?.unwrap_or_default();
            stated.databases.extend(held.into_keys());
        }
        for list in ["collections", "tables"] {
            let Some(Value::Array(tables)) = file.get(list) else {
                continue;
            };
            stated.has_tables = true;
            for table in tables {
                let name = |id: &str| Some(table.get(id)?.as_str()?.to_owned());
                let (Some(database), Some(id), Some(table)) =
                    (name("databaseId"), name("$id"), table.as_object())
                else {
                    return Err(format!("{list} holds an entry with no $id and databaseId"));
                };
                stated.databases.insert(database.clone());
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
            let Some(wanted) = get(stated, name) else {
                continue;
            };
            let absent = Value::Null;
            let there = get(held, name).unwrap_or(&absent);
            let is_empty =
                |value: &Value| value == false || value.as_array().is_some_and(Vec::is_empty);
            if is_same(name, wanted, there) || there.is_null() && is_empty(wanted) {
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
            self.settings(Kind::Shape, &thing, &COLUMN_SHAPE, &column, live);
            // A server can write the moment of a default in another form.
            let is_moment = text(live, "type") == Some("datetime");
            let names: Vec<&str> = COLUMN
                .into_iter()
                .filter(|name| !(is_moment && *name == "default"))
                .collect();
            self.settings(Kind::Setting, &thing, &names, &column, live);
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
    if stated.has_tables {
        for id in stated.databases.difference(&held.databases) {
            found.add(Kind::Shape, format!("the database {id}: live lacks it"));
        }
        for id in held.databases.difference(&stated.databases) {
            found.add(Kind::More, format!("the database {id}"));
        }
    }
    for (key, table) in &stated.tables {
        let name = format!("{}.{}", key.0, key.1);
        match held.tables.get(key) {
            Some(live) => found.table(&name, table, live)?,
            // The line of the database says it for all its tables.
            None if !held.databases.contains(&key.0) => {}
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
