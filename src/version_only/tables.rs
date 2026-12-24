use super::number::{SIGNS, rises};
use crate::plain::Object;
use serde_json::Value;
use std::collections::BTreeSet;

/// A version value that moves: the package, the old and the new value.
pub(super) type Moved = (String, String, String);

fn names<'a>(old: &'a Object, new: &'a Object) -> BTreeSet<&'a String> {
    old.keys().chain(new.keys()).collect()
}

/// Each name stands on both sides, and only version values differ. Tables in it are read too.
pub(super) fn versions(
    place: &str,
    old: &Value,
    new: &Value,
    moved: &mut Vec<Moved>,
) -> Result<(), String> {
    if old == new {
        return Ok(());
    }
    let (old, new) = objects(place, old, new)?;
    for name in names(old, new) {
        match (old.get(name), new.get(name)) {
            (Some(old), Some(new)) if old == new => {}
            (Some(Value::String(old)), Some(Value::String(new))) => {
                rises(old, new, &SIGNS).map_err(|why| format!("{name} in {place} {why}"))?;
                moved.push((name.clone(), old.clone(), new.clone()));
            }
            (Some(old), Some(new)) => versions(&format!("{place} {name}"), old, new, moved)?,
            (None, _) => return Err(format!("{name} is added to {place}")),
            (_, None) => return Err(format!("{name} is removed from {place}")),
        }
    }
    Ok(())
}

pub(super) fn objects<'a>(
    place: &str,
    old: &'a Value,
    new: &'a Value,
) -> Result<(&'a Object, &'a Object), String> {
    old.as_object()
        .zip(new.as_object())
        .ok_or_else(|| format!("{place} changes its form"))
}

/// As `versions`, for a table where a package has a version, or a table with a `version`. No other
/// value of that table can move, such as a Git tag.
pub(super) fn specs(
    place: &str,
    old: &Value,
    new: &Value,
    signs: &[&str],
    moved: &mut Vec<Moved>,
) -> Result<(), String> {
    let (old, new) = objects(place, old, new)?;
    for name in names(old, new) {
        let (old, new) = match (old.get(name), new.get(name)) {
            (Some(old), Some(new)) if old == new => continue,
            (Some(Value::Object(old)), Some(Value::Object(new))) => {
                let mut fields = names(old, new).into_iter();
                let other =
                    fields.find(|field| *field != "version" && old.get(*field) != new.get(*field));
                if let Some(field) = other {
                    return Err(format!("{field} of {name} in {place} changes"));
                }
                (old.get("version"), new.get("version"))
            }
            (None, _) => return Err(format!("{name} is added to {place}")),
            (_, None) => return Err(format!("{name} is removed from {place}")),
            both => both,
        };
        let (Some(Value::String(old)), Some(Value::String(new))) = (old, new) else {
            return Err(format!("{name} in {place} changes its form"));
        };
        rises(old, new, signs).map_err(|why| format!("{name} in {place} {why}"))?;
        moved.push((name.clone(), old.clone(), new.clone()));
    }
    Ok(())
}

pub(super) type Reader = fn(&str, &Value, &Value, &mut Vec<Moved>) -> Result<(), String>;

/// Reads the named tables of both sides with the reader. Every other field is equal.
pub(super) fn fields(
    place: &str,
    old: &Object,
    new: &Object,
    (tables, read): (&[&str], Reader),
    moved: &mut Vec<Moved>,
) -> Result<(), String> {
    for name in names(old, new) {
        match (old.get(name), new.get(name)) {
            (Some(old), Some(new)) if old == new => {}
            (Some(old), Some(new)) if tables.contains(&name.as_str()) => {
                read(&format!("{place}{name}"), old, new, moved)?;
            }
            (Some(_), Some(_)) => {
                return Err(format!(
                    "{place}{name} changes, and it is no table of versions"
                ));
            }
            (None, _) => return Err(format!("{place}{name} is added")),
            (_, None) => return Err(format!("{place}{name} is removed")),
        }
    }
    Ok(())
}
