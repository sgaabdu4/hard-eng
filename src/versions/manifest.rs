//! Sets the versions of packages in the text of a `package.json`, each at its exact place.
use super::rule::order;
use crate::version_only::number::{SIGNS, split};
use jsonc_parser::ast::{Object, ObjectProp, Value};
use jsonc_parser::common::Ranged;
use jsonc_parser::{CollectOptions, ParseOptions, parse_to_ast};
use std::collections::BTreeMap;

/// A range for peers is a promise to others, so it stays.
const TABLES: [&str; 6] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "catalog",
    "overrides",
    "resolutions",
];

/// How a value is written: as the version alone, or behind the sign that it had.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    Exact,
    Signed,
}

fn tables<'a, 'b>(file: &'b Object<'a>) -> Vec<&'b ObjectProp<'a>> {
    let inner = file.get_object("workspaces");
    let mut found = Vec::new();
    for object in [Some(file), inner].into_iter().flatten() {
        for table in TABLES.iter().filter_map(|name| object.get_object(name)) {
            found.extend(&table.properties);
        }
        let named = object.get_object("catalogs");
        for catalog in named.iter().flat_map(|all| &all.properties) {
            if let Value::Object(catalog) = &catalog.value {
                found.extend(&catalog.properties);
            }
        }
    }
    found
}

/// `to` holds the wanted version of each name. A place that already has it, or a higher one,
/// stays.
pub(super) fn moved(text: &str, to: &BTreeMap<&str, &str>, form: Form) -> Result<String, String> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parsed = parse_to_ast(body, &CollectOptions::default(), &ParseOptions::default())
        .map_err(|why| format!("package.json cannot be read: {why}"))?;
    let Some(Value::Object(file)) = parsed.value else {
        return Err("package.json holds no object".into());
    };
    let mut edits = Vec::new();
    for place in tables(&file) {
        let Value::StringLit(value) = &place.value else {
            continue;
        };
        let alias = value.value.strip_prefix("npm:");
        let (name, range) = match alias {
            Some(alias) => match alias.rsplit_once('@') {
                Some((name, range)) if !name.is_empty() => (name, range),
                _ => (alias, ""),
            },
            None => (place.name.as_str(), &*value.value),
        };
        let Some(wanted) = to.get(name) else { continue };
        if ["catalog:", "workspace:"]
            .iter()
            .any(|start| range.starts_with(start))
        {
            continue;
        }
        let (sign, old) = split(range, &SIGNS);
        let Some(old) = order(old).filter(|_| !old.starts_with('v')) else {
            return Err(format!(
                "the value {} of {name} is no plain version of three numbers",
                value.value
            ));
        };
        if Some(old) >= order(wanted) {
            continue;
        }
        let sign = if form == Form::Signed { sign } else { "" };
        let new = match alias {
            Some(_) => format!("npm:{name}@{sign}{wanted}"),
            None => format!("{sign}{wanted}"),
        };
        edits.push((value.range(), format!("\"{new}\"")));
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut moved = body.to_owned();
    for (range, new) in edits.into_iter().rev() {
        moved.replace_range(range.start..range.end, &new);
    }
    let mark = text.strip_suffix(body).unwrap_or_default();
    Ok(format!("{mark}{moved}"))
}
