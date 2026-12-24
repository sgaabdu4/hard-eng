use crate::plain::Object;
use serde_json::Value;
use std::ops::Range;
use toml::Value as Toml;
use toml::de::{DeTable, DeValue};

/// The top table with the comments in their order.
pub(super) fn read(text: &str) -> Result<(Object, Vec<String>), String> {
    let unread = "cannot be read as TOML";
    let table: toml::Table = text.parse().map_err(|_| unread)?;
    let spanned = DeTable::parse(text).map_err(|_| unread)?;
    let mut held = Vec::new();
    spans(spanned.get_ref(), &mut held);
    let plain = plain(&Toml::Table(table));
    match plain.ok_or("has a number that the program does not understand")? {
        Value::Object(object) => Ok((object, comments(text, held))),
        _ => Err(unread.into()),
    }
}

fn plain(value: &Toml) -> Option<Value> {
    Some(match value {
        Toml::String(text) => Value::String(text.clone()),
        Toml::Integer(number) => Value::from(*number),
        Toml::Float(number) => Value::Number(serde_json::Number::from_f64(*number)?),
        Toml::Boolean(value) => Value::Bool(*value),
        // A string cannot be equal to a time, because a time stands in a list of its own form.
        Toml::Datetime(time) => serde_json::json!([["time", time.to_string()]]),
        Toml::Array(items) => Value::Array(items.iter().map(plain).collect::<Option<_>>()?),
        Toml::Table(fields) => {
            let fields = fields
                .iter()
                .map(|(name, value)| Some((name.clone(), plain(value)?)));
            Value::Object(fields.collect::<Option<_>>()?)
        }
    })
}

/// The places of the names and of the values that hold no other one.
fn spans(table: &DeTable<'_>, found: &mut Vec<Range<usize>>) {
    for (name, value) in table.iter() {
        found.push(name.span());
        inner(value.get_ref(), value.span(), found);
    }
}

fn inner(value: &DeValue<'_>, span: Range<usize>, found: &mut Vec<Range<usize>>) {
    match value {
        DeValue::Table(table) => spans(table, found),
        DeValue::Array(items) => {
            for item in items.iter() {
                inner(item.get_ref(), item.span(), found);
            }
        }
        _ => found.push(span),
    }
}

/// A `#` outside each name and value starts a comment.
fn comments(text: &str, mut held: Vec<Range<usize>>) -> Vec<String> {
    held.sort_by_key(|span| span.start);
    let mut held = held.into_iter().peekable();
    let mut found = Vec::new();
    let mut end = 0;
    for (at, _) in text.match_indices('#') {
        while held.next_if(|span| span.end <= at).is_some() {}
        if at < end || held.peek().is_some_and(|span| span.contains(&at)) {
            continue;
        }
        let rest = text.get(at..).unwrap_or_default();
        let comment = rest.lines().next().unwrap_or_default();
        end = at + comment.len();
        found.push(comment.trim().to_owned());
    }
    found
}
