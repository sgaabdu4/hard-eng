//! The range that Bun takes for a need: that of its override, of its catalog or its own.

use super::number::are_apart;
use crate::plain::Object;
use serde_json::Value;

/// One override. A key such as `a@^1` names some versions only, and the program does not know if
/// it holds for a need.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Rule<'a> {
    /// The package whose own needs it is for, or empty for all.
    parent: &'a str,
    pub name: &'a str,
    pub value: &'a str,
    /// The versions that the key names, or empty for all.
    versions: &'a str,
    is_sure: bool,
}

#[derive(PartialEq)]
pub(super) struct Wants<'a> {
    /// The one range that counts beside the rules that may hold.
    pub range: &'a str,
    pub maybe: Vec<Rule<'a>>,
}

/// The catalog that a range names, as Bun reads it.
fn catalog(range: &str) -> Option<&str> {
    range.trim().strip_prefix("catalog:").map(str::trim)
}

/// If a range that `resolved` gave still names a catalog, because none has the package.
pub(super) fn is_unread(range: &str) -> bool {
    catalog(range).is_some()
}

/// The range that a value of the form `catalog:` or `catalog:<name>` stands for. One that is not
/// there stays as it is. For Bun `catalog` and `catalogs.default` are one table.
pub(crate) fn resolved<'a>(file: &'a Object, name: &str, range: &'a str) -> &'a str {
    let Some(which) = catalog(range) else {
        return range;
    };
    let of_name = |which: &str| file.get("catalogs").and_then(|all| all.get(which));
    let found = if matches!(which, "" | "default") {
        let mut tables = [file.get("catalog"), of_name("default")]
            .into_iter()
            .flatten();
        tables.find_map(|table| table.get(name)?.as_str())
    } else {
        of_name(which).and_then(|table| table.get(name)?.as_str())
    };
    found.unwrap_or(range)
}

/// The package of a key, and if the key names all its versions.
pub(crate) fn package(key: &str) -> Option<(&str, bool)> {
    let at = key.char_indices().skip(1).find(|(_, sign)| *sign == '@');
    let name = key.get(..at.map_or(key.len(), |(at, _)| at))?;
    let has_scope = name.starts_with('@');
    let is_plain = !name.is_empty() && !name.contains('*');
    let is_name = is_plain && name.matches('/').count() == usize::from(has_scope);
    is_name.then_some((name, at.is_none()))
}

pub(super) fn rules(file: &Object) -> Result<Vec<Rule<'_>>, String> {
    fn collect<'a>(
        file: &'a Object,
        table: &'a Object,
        (parent, is_sure): (&'a str, bool),
        found: &mut Vec<Rule<'a>>,
    ) -> Result<(), String> {
        for (key, value) in table.iter().filter(|(key, _)| *key != ".") {
            let unread = || format!("has an override {key} in an unknown form");
            let (name, is_whole) = package(key).ok_or_else(unread)?;
            let is_sure = is_sure && is_whole;
            let own = match value {
                Value::String(own) => Some(own.as_str()),
                Value::Object(inner) => {
                    let is_first = parent.is_empty();
                    collect(file, inner, (name, is_sure && is_first), found)?;
                    let own = inner.get(".");
                    own.map(|own| own.as_str().ok_or_else(unread)).transpose()?
                }
                _ => return Err(unread()),
            };
            found.extend(own.map(|own| Rule {
                parent,
                name,
                value: resolved(file, name, own),
                versions: key.get(name.len() + 1..).unwrap_or_default(),
                is_sure,
            }));
        }
        Ok(())
    }
    let mut found = Vec::new();
    if let Some(table) = file.get("overrides").and_then(Value::as_object) {
        collect(file, table, ("", true), &mut found)?;
    }
    Ok(found)
}

/// What counts for one need. The owner has two names when its key in the lock is an alias. An
/// override for one owner goes before one for all, and Bun gives none to a need with an alias.
pub(super) fn wants<'a>(
    file: &'a Object,
    rules: &[Rule<'a>],
    owner: [&str; 2],
    (name, range): (&str, &'a str),
) -> Wants<'a> {
    let has_alias = range.starts_with("npm:");
    let holds = rules.iter().filter(|rule| {
        !has_alias
            && rule.name == name
            && (rule.parent.is_empty() || owner.contains(&rule.parent))
            && (rule.versions.is_empty() || !are_apart(rule.versions, resolved(file, name, range)))
    });
    let is_sure =
        |rule: &&Rule<'_>| rule.is_sure && (rule.parent.is_empty() || owner == [rule.parent; 2]);
    let (sure, maybe): (Vec<&Rule<'a>>, Vec<_>) = holds.partition(is_sure);
    let of_owner = sure.iter().find(|rule| !rule.parent.is_empty());
    let forced = of_owner.or(sure.first()).map(|rule| rule.value);
    Wants {
        range: forced.unwrap_or_else(|| resolved(file, name, range)),
        maybe: maybe.into_iter().copied().collect(),
    }
}
