use super::tables::{Moved, fields, versions};
use crate::plain::Object;
use serde_json::{Map, Value};

pub(super) const SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];
const TABLES: [&str; 8] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
    "catalog",
    "catalogs",
    "overrides",
    "resolutions",
];

pub(super) fn moves(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let mut moved = Vec::new();
    let is_split = |file: &Object| file.get("workspaces").is_some_and(Value::is_object);
    if !(is_split(old) && is_split(new)) {
        fields("", old, new, (&TABLES, versions), &mut moved)?;
        return Ok(moved);
    }
    let split = |file: &Object| {
        let mut rest = file.clone();
        let spaces = rest.remove("workspaces");
        let spaces = spaces.and_then(|spaces| spaces.as_object().cloned());
        (rest, spaces.unwrap_or_default())
    };
    let ((old, old_spaces), (new, new_spaces)) = (split(old), split(new));
    fields("", &old, &new, (&TABLES, versions), &mut moved)?;
    let tables: &[&str] = &["catalog", "catalogs"];
    fields(
        "workspaces ",
        &old_spaces,
        &new_spaces,
        (tables, versions),
        &mut moved,
    )?;
    Ok(moved)
}

fn table(file: &Object, name: &str) -> Object {
    let found = file.get(name).and_then(Value::as_object);
    found.cloned().unwrap_or_default()
}

/// The peers with those that only `peerDependenciesMeta` or the lock names as optional.
fn peers(file: &Object) -> Object {
    let mut found = table(file, "peerDependencies");
    let named = table(file, "peerDependenciesMeta");
    let of_meta = named
        .iter()
        .filter(|(_, meta)| meta.get("optional") == Some(&Value::Bool(true)))
        .map(|(name, _)| name.clone());
    let of_lock = file.get("optionalPeers").and_then(Value::as_array);
    let of_lock = of_lock.into_iter().flatten().filter_map(Value::as_str);
    let optional: Vec<String> = of_meta.chain(of_lock.map(str::to_owned)).collect();
    for name in optional {
        found.entry(name).or_insert_with(|| "*".into());
    }
    found
}

/// The first section where the lock does not hold what the package file says.
pub(super) fn differs(manifest: &Object, held: &Object) -> Option<&'static str> {
    SECTIONS.into_iter().find(|section| {
        if *section == "peerDependencies" {
            peers(manifest) != peers(held)
        } else {
            table(manifest, section) != table(held, section)
        }
    })
}

/// Bun writes the override of a range as `{ ".": "1.2.2" }`, which says the same as the text alone.
fn short(overrides: &mut Map<String, Value>) {
    for value in overrides.values_mut() {
        let own = match value.as_object() {
            Some(inner) if inner.len() == 1 => inner.get(".").filter(|own| own.is_string()),
            _ => None,
        };
        if let Some(own) = own.cloned() {
            *value = own;
        }
    }
}

/// The same for the tables that Bun takes from the package file at the root. It reads
/// `resolutions` only when there are no `overrides`, and `$name` is the range of that dependency.
/// A catalog in `workspaces`, also an empty one, hides each catalog at the top.
pub(super) fn root_differs(manifest: &Object, lock: &Object) -> Option<&'static str> {
    let spaces = table(manifest, "workspaces");
    let has_own = ["catalog", "catalogs"]
        .iter()
        .any(|name| spaces.contains_key(*name));
    let given = |name: &str| table(if has_own { &spaces } else { manifest }, name);
    let mut forced = table(manifest, "overrides");
    if forced.is_empty() {
        forced = table(manifest, "resolutions");
    }
    for value in forced.values_mut() {
        let named = value.as_str().and_then(|text| text.strip_prefix('$'));
        let range = named.and_then(|name| {
            let mut sections = SECTIONS.iter();
            sections.find_map(|section| manifest.get(*section)?.get(name).cloned())
        });
        if let Some(range) = range {
            *value = range;
        }
    }
    let rows: [(&'static str, Map<String, Value>); 3] = [
        ("overrides", forced),
        ("catalog", given("catalog")),
        ("catalogs", given("catalogs")),
    ];
    rows.into_iter()
        .find(|(name, wanted)| {
            let mut held = table(lock, name);
            let mut wanted = wanted.clone();
            if *name == "overrides" {
                short(&mut held);
                short(&mut wanted);
            }
            wanted != held
        })
        .map(|(name, _)| name)
}
