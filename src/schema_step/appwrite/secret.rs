//! A column that holds a secret, in a table whose rows an app can be given to read.

use super::super::{SHOWN, Told};
use super::model::{Lines, Model, text_of};
use crate::delicate::words;
use crate::plain::Object;

/// A name that ends so names a secret, and one with more words behind, such as `apiKeyPrefix`, does not.
const ENDS: &str = "accesskey accesstoken apikey authtoken bearertoken encryptionkey hashedpassword otp \
    passcode passphrase passwd password passwordhash pinhash privatekey refreshtoken resettoken secret \
    secretkey sessiontoken signingkey tokenhash totp verificationtoken";
/// The codes that open an account. Other codes, such as that of an invitation, are made to be shown.
const CODES: &str = "access backup login recovery reset setup verification";
const NO_TEXT: [&str; 8] = [
    "bigint",
    "boolean",
    "datetime",
    "double",
    "enum",
    "float",
    "integer",
    "relationship",
];

fn is_secret(name: &str) -> bool {
    let words = words(name);
    if words.iter().any(|word| word == "public") {
        return false;
    }
    let ends: Vec<String> = (0..words.len()).map(|at| words[at..].concat()).collect();
    let names = |end: &str| {
        ends.iter()
            .any(|one| one == end || one == &format!("{end}s"))
    };
    ENDS.split_whitespace().any(&names)
        || CODES
            .split_whitespace()
            .any(|code| names(&format!("{code}code")) || names(&format!("{code}codehash")))
}

fn is_text_secret(key: &str, column: &Object) -> bool {
    let kind = text_of(column, "type").unwrap_or_default();
    !NO_TEXT.contains(&kind) && is_secret(key)
}

/// Whether a table that an app can read holds a secret, new or old.
pub(super) fn holds(model: &Model) -> bool {
    let mut readable = model.tables.values().filter(|table| table.is_readable);
    readable.any(|table| {
        let mut columns = table.columns.iter();
        columns.any(|(key, column)| is_text_secret(key, &column.value))
    })
}

/// `past` holds what the base held of the changed files, so what only moved to another file is not new.
pub(super) fn shown(past: &[Model], now: &Model, lines: &Lines<'_>, told: &mut Told) {
    for (id, table) in now.tables.iter().filter(|(_, table)| table.is_readable) {
        for (key, column) in &table.columns {
            let mut same = past.iter().filter(|past| past.project == now.project);
            let is_old = same.any(|past| {
                let old = past.tables.get(id).filter(|old| old.is_readable);
                old.is_some_and(|old| old.columns.contains_key(key))
            });
            if is_old || !is_text_secret(key, &column.value) {
                continue;
            }
            let said = format!(
                "the column {}.{key} holds a secret, and an app can be given the rows of this table to read, always with all columns; keep the secret in a table of its own with `rowSecurity` off and no `read` right, which only the server reads",
                id.1
            );
            told.find(lines.line(&column.at), SHOWN, said);
        }
    }
}
