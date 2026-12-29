//! Sets the versions of packages in the text of a `package.json`, each at its exact place.
use super::rule::order;
use crate::version_only::number::{SIGNS, Version, fits, split};
use crate::version_only::overrides::package;
use jsonc_parser::ast::{Object, ObjectProp, Value};
use jsonc_parser::common::Ranged;
use jsonc_parser::{CollectOptions, ParseOptions, parse_to_ast};
use std::collections::{BTreeMap, BTreeSet};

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

/// The wanted version, and those that it replaces.
pub(super) struct Wanted<'a> {
    pub(super) to: &'a str,
    pub(super) from: Vec<&'a str>,
}

impl Wanted<'_> {
    /// Whether the range of a place takes one of the versions that go. Another place of the same package stays.
    fn is_of(&self, range: &str) -> bool {
        let takes = |from: &&str| order(from).is_none_or(|from| fits(range, &from) != Some(false));
        self.from.iter().any(takes)
    }

    /// Whether the value of an override for some versions only, such as `ws@8`, goes along.
    fn is_for(&self, versions: &str, old: &Version) -> bool {
        let takes = |version: &Version| fits(versions, version) != Some(false);
        order(self.to).is_some_and(|to| takes(&to) || !takes(old))
    }
}

/// The version of a value that a move can write, behind its sign.
pub(super) fn plain_version(range: &str) -> Option<(&str, Version)> {
    let (sign, version) = split(range, &SIGNS);
    let version = order(version).filter(|_| !version.starts_with('v'))?;
    Some((sign, version))
}

/// `to` holds the wanted version of each name. A place that already has it, or a higher one,
/// stays.
pub(super) fn moved(
    text: &str,
    to: &BTreeMap<&str, Wanted<'_>>,
    form: Form,
) -> Result<String, String> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parsed = parse_to_ast(body, &CollectOptions::default(), &ParseOptions::default())
        .map_err(|why| format!("package.json cannot be read: {why}"))?;
    let Some(Value::Object(file)) = parsed.value else {
        return Err("package.json holds no object".into());
    };
    let mut edits = Vec::new();
    // A range that takes the new version stays when another place of the package moves.
    let mut open: Vec<(String, String)> = Vec::new();
    let mut written = BTreeSet::new();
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
        let some = package(name).filter(|(_, is_whole)| alias.is_none() && !is_whole);
        let versions = some.and_then(|(own, _)| name.get(own.len() + 1..));
        let name = some.map_or(name, |(own, _)| own);
        let Some(wanted) = to.get(name) else { continue };
        // `$ws` of an override takes the version that the project asks for itself.
        let is_elsewhere = ["catalog:", "workspace:", "$"]
            .iter()
            .any(|start| range.starts_with(start));
        if is_elsewhere || !wanted.is_of(range) {
            continue;
        }
        let Some((sign, old)) = plain_version(range) else {
            let why = format!(
                "the value {} of {name} is no plain version of three numbers",
                value.value
            );
            let takes = |to: Version| fits(range, &to) == Some(true);
            if !order(wanted.to).is_some_and(takes) {
                return Err(why);
            }
            open.push((name.to_owned(), why));
            continue;
        };
        if versions.is_some_and(|range| !wanted.is_for(range, &old)) {
            continue;
        }
        let wanted = wanted.to;
        if Some(old) >= order(wanted) {
            continue;
        }
        let sign = if form == Form::Signed { sign } else { "" };
        let new = match alias {
            Some(_) => format!("npm:{name}@{sign}{wanted}"),
            None => format!("{sign}{wanted}"),
        };
        edits.push((value.range(), format!("\"{new}\"")));
        written.insert(name.to_owned());
    }
    if let Some((_, why)) = open.into_iter().find(|(name, _)| !written.contains(name)) {
        return Err(why);
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut moved = body.to_owned();
    for (range, new) in edits.into_iter().rev() {
        moved.replace_range(range.start..range.end, &new);
    }
    let mark = text.strip_suffix(body).unwrap_or_default();
    Ok(format!("{mark}{moved}"))
}
