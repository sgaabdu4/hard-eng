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
    let (Some(old), Some(new)) = (old.as_object(), new.as_object()) else {
        return Err(format!("{place} changes its form"));
    };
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

/// Reads the named tables of both sides as tables of versions. Every other field is equal.
pub(super) fn fields(
    place: &str,
    old: &Object,
    new: &Object,
    tables: &[&str],
    moved: &mut Vec<Moved>,
) -> Result<(), String> {
    for name in names(old, new) {
        match (old.get(name), new.get(name)) {
            (Some(old), Some(new)) if old == new => {}
            (Some(old), Some(new)) if tables.contains(&name.as_str()) => {
                versions(&format!("{place}{name}"), old, new, moved)?;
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
