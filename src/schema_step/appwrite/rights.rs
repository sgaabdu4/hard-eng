//! Which tables and buckets a change opens to everybody or to every signed-in person.

use super::super::{OPEN_BUCKET, OPEN_TABLE, Told};
use super::model::{At, Lines, Model};
use crate::plain::Object;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Read,
    Create,
    Update,
    Delete,
}

impl Kind {
    fn verb(self, of_files: bool) -> &'static str {
        match self {
            Kind::Read => "read",
            Kind::Create if of_files => "upload",
            Kind::Create => "add",
            Kind::Update => "change",
            Kind::Delete => "delete",
        }
    }
}

/// A permission that opens a kind, and whether it is for everybody or for signed-in people.
struct Open {
    everybody: bool,
    text: String,
}

/// The kinds that the `$permissions` of one table or bucket opens.
#[derive(Default)]
pub(super) struct Rights {
    at: At,
    open: BTreeMap<Kind, Open>,
}

impl Rights {
    /// Adds what a second entry of the same table or bucket opens.
    pub(super) fn add(&mut self, other: Rights) {
        if self.open.is_empty() {
            self.at = other.at;
        }
        for (kind, open) in other.open {
            if open.everybody || !self.open.contains_key(&kind) {
                self.open.insert(kind, open);
            }
        }
    }
}

/// The kinds and the role of `read("any")`, where `write` stands for create, update and delete.
fn permission(text: &str) -> Option<(&'static [Kind], &str)> {
    let (kind, role) = text.strip_suffix("\")")?.split_once("(\"")?;
    let kinds: &[Kind] = match kind {
        "read" => &[Kind::Read],
        "create" => &[Kind::Create],
        "update" => &[Kind::Update],
        "delete" => &[Kind::Delete],
        "write" => &[Kind::Create, Kind::Update, Kind::Delete],
        _ => return None,
    };
    Some((kinds, role))
}

/// The open kinds of one entry. A part that is `enabled: false` is closed to all but the server.
pub(super) fn rights(entry: &Object, mut at: At, of: &str, unread: &mut Vec<String>) -> Rights {
    at.push(("$permissions", usize::MAX));
    let mut rights = Rights {
        at,
        open: BTreeMap::new(),
    };
    let Some(list) = entry.get("$permissions") else {
        return rights;
    };
    let Some(list) = list.as_array() else {
        unread.push(format!("the permissions of {of} are not a list"));
        return rights;
    };
    for (number, value) in list.iter().enumerate() {
        let text = value.as_str().unwrap_or_default();
        let Some((kinds, role)) = permission(text) else {
            let number = number + 1;
            unread.push(format!("permission {number} of {of} is not kind(\"role\")"));
            continue;
        };
        let everybody = matches!(role, "any" | "guests");
        if !everybody && role != "users" && !role.starts_with("users/") {
            continue;
        }
        for &kind in kinds {
            // A row that a signed-in person adds is the normal case.
            if kind == Kind::Create && !everybody {
                continue;
            }
            let open = Open {
                everybody,
                text: text.to_owned(),
            };
            match rights.open.get(&kind) {
                Some(held) if held.everybody || !everybody => {}
                _ => {
                    rights.open.insert(kind, open);
                }
            }
        }
    }
    if entry.get("enabled").and_then(Value::as_bool) == Some(false) {
        rights.open.clear();
    }
    rights
}

/// `a`, `a and b`, or `a, b and c`.
fn listed(words: &[&str]) -> String {
    match words {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => words.concat(),
    }
}

/// The one message of a table or bucket, when the change opens a kind that no file of the base
/// opened. Reading a part that is new passes, because it holds nothing stored yet.
fn judged(
    rights: &Rights,
    held: &[&Rights],
    of_files: bool,
    of: &str,
    lines: &Lines<'_>,
    told: &mut Told,
) {
    let gained: Vec<(Kind, &Open)> = rights
        .open
        .iter()
        .filter(|(kind, _)| **kind != Kind::Read || !held.is_empty())
        .filter(|(kind, _)| !held.iter().any(|one| one.open.contains_key(kind)))
        .map(|(kind, open)| (*kind, open))
        .collect();
    if gained.is_empty() {
        return;
    }
    let mut who = Vec::new();
    for (everybody, name) in [(true, "everybody"), (false, "every signed-in person")] {
        let verbs: Vec<&str> = gained
            .iter()
            .filter(|(_, open)| open.everybody == everybody)
            .map(|(kind, _)| kind.verb(of_files))
            .collect();
        if !verbs.is_empty() {
            who.push(format!("{name} can {}", listed(&verbs)));
        }
    }
    let mut texts: Vec<&str> = Vec::new();
    for (_, open) in &gained {
        if !texts.contains(&open.text.as_str()) {
            texts.push(&open.text);
        }
    }
    let (rows, one, security) = if of_files {
        ("files", "file", "fileSecurity")
    } else {
        ("rows", "row", "rowSecurity")
    };
    let per_part = format!("grant it per {one}, with {security} on");
    let signed_in = "give create to \"users\"";
    let adds = gained.iter().any(|(kind, _)| *kind == Kind::Create);
    let fix = match (adds, gained.len()) {
        (true, 1) => format!("{signed_in} instead"),
        (true, _) => format!("{per_part}, and {signed_in}"),
        (false, _) => per_part,
    };
    let (who, texts, rule) = (
        who.join(" and "),
        listed(&texts),
        if of_files { OPEN_BUCKET } else { OPEN_TABLE },
    );
    let said = format!("in {of}, {who} {rows}, by {texts}; {fix}");
    told.find(lines.line(&rights.at), rule, said);
}

/// What the base held for one table or bucket: what this file's own base says, or, when that
/// lacks it, what each other config file of the base says.
fn held<'a>(
    own: Option<&'a Model>,
    others: &'a [Model],
    of: impl Fn(&'a Model) -> Option<&'a Rights>,
) -> Vec<&'a Rights> {
    match own.and_then(&of) {
        Some(rights) => vec![rights],
        None => others.iter().filter_map(of).collect(),
    }
}

/// The findings for what `now` opens. A copy, a rename or a move between files is no new opening,
/// and what another file opens does not open what this file held closed.
pub(super) fn opened(
    own: Option<&Model>,
    others: &[Model],
    now: &Model,
    lines: &Lines<'_>,
    told: &mut Told,
) {
    for (key, table) in &now.tables {
        let before = held(own, others, |model| {
            model.tables.get(key).map(|table| &table.rights)
        });
        let of = format!("{}.{}", key.0, key.1);
        judged(&table.rights, &before, false, &of, lines, told);
    }
    for (id, rights) in &now.bucket_rights {
        let before = held(own, others, |model| model.bucket_rights.get(id));
        let of = format!("the bucket {id}");
        judged(rights, &before, true, &of, lines, told);
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, permission};

    #[test]
    fn a_permission_is_a_kind_and_a_role_and_write_is_three_kinds() {
        let read = |text| permission(text).map(|(kinds, role)| (kinds.to_vec(), role));
        assert_eq!(
            read("write(\"users/verified\")"),
            Some((
                vec![Kind::Create, Kind::Update, Kind::Delete],
                "users/verified"
            ))
        );
        assert_eq!(read("read(\"team:a\")"), Some((vec![Kind::Read], "team:a")));
        for bad in [
            "read(any)",
            "read( \"any\")",
            "Read(\"any\")",
            "all(\"any\")",
            "",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
}
