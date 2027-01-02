//! The stored things that a config file names.

use super::super::Source;
use super::rights::{Rights, rights};
use crate::plain::{self, Object};
use jsonc_parser::ast;
use jsonc_parser::common::Ranged;
use jsonc_parser::{CollectOptions, ParseOptions, parse_to_ast};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The names and numbers that lead to one entry of the file.
pub(super) type At = Vec<(&'static str, usize)>;

pub(super) struct Column {
    pub(super) at: At,
    pub(super) value: Object,
}

pub(super) struct Table {
    pub(super) at: At,
    pub(super) name: Option<String>,
    pub(super) columns: BTreeMap<String, Column>,
    pub(super) rights: Rights,
    /// A column of the list has no name, so a column that is not in `columns` may still be there.
    pub(super) has_unread: bool,
}

/// The stored things of a config file. A collection and a table are the same thing under two names.
#[derive(Default)]
pub(super) struct Model {
    pub(super) project: Option<String>,
    pub(super) databases: BTreeMap<String, At>,
    pub(super) tables: BTreeMap<(String, String), Table>,
    pub(super) buckets: BTreeMap<String, At>,
    pub(super) bucket_names: BTreeMap<String, String>,
    pub(super) bucket_rights: BTreeMap<String, Rights>,
    /// The line of the first list of each kind, for an entry that is gone from it.
    pub(super) lists: BTreeMap<&'static str, At>,
}

/// The lists of a config file that hold stored things.
pub(in super::super) const LISTS: [&str; 5] =
    ["databases", "tablesDB", "tables", "collections", "buckets"];
const DATABASES: [&str; 2] = ["databases", "tablesDB"];

impl Model {
    /// The names by which code can mean a column, table or bucket.
    pub(super) fn names(&self) -> Vec<String> {
        let tables = self.tables.iter().flat_map(|((_, id), table)| {
            let columns = table.columns.iter().flat_map(|(key, column)| {
                let other_side = text_of(&column.value, "twoWayKey");
                std::iter::once(key.as_str()).chain(other_side)
            });
            let named = [Some(id.as_str()), table.name.as_deref()];
            named.into_iter().flatten().chain(columns)
        });
        let buckets = self.buckets.keys().chain(self.bucket_names.values());
        let buckets = buckets.map(String::as_str);
        tables.chain(buckets).map(str::to_owned).collect()
    }
}
const TABLES: [(&str, &str); 2] = [("tables", "columns"), ("collections", "attributes")];

fn entries<'a>(
    holder: &'a Object,
    name: &str,
    id: &str,
    unread: &mut Vec<String>,
) -> Vec<(usize, &'a str, &'a Object)> {
    let Some(list) = holder.get(name) else {
        return Vec::new();
    };
    let Some(list) = list.as_array() else {
        unread.push(format!("{name} is not a list"));
        return Vec::new();
    };
    let mut found = Vec::new();
    for (at, entry) in list.iter().enumerate() {
        let named = entry
            .as_object()
            .and_then(|entry| Some((entry.get(id)?.as_str()?, entry)));
        match named {
            Some((named, entry)) => found.push((at, named, entry)),
            None => unread.push(format!("entry {} of {name} has no {id}", at + 1)),
        }
    }
    found
}

pub(super) fn model(source: &Source, unread: &mut Vec<String>) -> Result<Model, String> {
    let mut file = plain::object(&source.text)?;
    for (list, part) in &source.included {
        let part = plain::value(part.as_ref()?)?;
        let part = part.ok_or_else(|| format!("the included {list} holds no value"))?;
        file.insert((*list).to_owned(), part);
    }
    let mut model = Model {
        project: text_of(&file, "projectId").map(str::to_owned),
        ..Model::default()
    };
    // A database that is `enabled: false` is closed to all but the server, with its tables.
    let mut closed = BTreeSet::new();
    for name in DATABASES {
        for (at, id, entry) in entries(&file, name, "$id", unread) {
            if is_disabled(entry) {
                closed.insert(id);
            }
            model.databases.insert(id.to_owned(), vec![(name, at)]);
        }
        if file.contains_key(name) {
            model
                .lists
                .entry("databases")
                .or_insert_with(|| vec![(name, usize::MAX)]);
        }
    }
    for (name, inner) in TABLES {
        for (at, id, entry) in entries(&file, name, "$id", unread) {
            let database = text_of(entry, "databaseId").unwrap_or_default();
            let of = format!("{database}.{id}");
            let opens = rights(entry, vec![(name, at)], &of, unread);
            let table = model
                .tables
                .entry((database.to_owned(), id.to_owned()))
                .or_insert_with(|| Table {
                    at: vec![(name, at)],
                    name: text_of(entry, "name").map(str::to_owned),
                    columns: BTreeMap::new(),
                    rights: Rights::default(),
                    has_unread: false,
                });
            if !closed.contains(database) {
                table.rights.add(opens);
            }
            let unread_before = unread.len();
            for (column, key, value) in entries(entry, inner, "key", unread) {
                let held = Column {
                    at: vec![(name, at), (inner, column)],
                    value: value.clone(),
                };
                table.columns.insert(key.to_owned(), held);
            }
            table.has_unread |= unread.len() > unread_before;
        }
        if file.contains_key(name) {
            model
                .lists
                .entry("tables")
                .or_insert_with(|| vec![(name, usize::MAX)]);
        }
    }
    for (at, id, entry) in entries(&file, "buckets", "$id", unread) {
        if let Some(name) = text_of(entry, "name") {
            model.bucket_names.insert(id.to_owned(), name.to_owned());
        }
        model.buckets.insert(id.to_owned(), vec![("buckets", at)]);
        let of = format!("the bucket {id}");
        let opens = rights(entry, vec![("buckets", at)], &of, unread);
        model
            .bucket_rights
            .entry(id.to_owned())
            .or_default()
            .add(opens);
    }
    if file.contains_key("buckets") {
        model.lists.insert("buckets", vec![("buckets", usize::MAX)]);
    }
    Ok(model)
}

pub(super) fn is_disabled(entry: &Object) -> bool {
    entry.get("enabled").and_then(Value::as_bool) == Some(false)
}

pub(super) fn text_of<'a>(of: &'a Object, name: &str) -> Option<&'a str> {
    of.get(name).and_then(Value::as_str)
}

/// The present file, parsed once, so that each finding can tell its line.
pub(super) struct Lines<'a> {
    text: &'a str,
    value: Option<ast::Value<'a>>,
}

impl<'a> Lines<'a> {
    pub(super) fn of(source: Option<&'a Source>) -> Lines<'a> {
        let text = source.map_or("", |source| source.text.as_str());
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let parsed = parse_to_ast(text, &CollectOptions::default(), &ParseOptions::default());
        let value = parsed.ok().and_then(|parsed| parsed.value);
        Lines { text, value }
    }

    /// The line of the entry at `at`, or of the list when the number is `usize::MAX`. An entry of
    /// an included file is not in this text, so it has line 1.
    pub(super) fn line(&self, at: &[(&'static str, usize)]) -> u32 {
        let start = || {
            let mut value = self.value.as_ref()?;
            let mut start = 0;
            for (name, number) in at {
                let ast::Value::Object(object) = value else {
                    return None;
                };
                let property = object.get(name)?;
                (start, value) = (property.range.start, &property.value);
                if *number == usize::MAX {
                    break;
                }
                let ast::Value::Array(array) = value else {
                    return None;
                };
                value = array.elements.get(*number)?;
                start = value.range().start;
            }
            Some(start)
        };
        let before = start().and_then(|start| self.text.get(..start));
        let count = before.map_or(0, |before| before.matches('\n').count());
        u32::try_from(count + 1).unwrap_or(u32::MAX)
    }
}
