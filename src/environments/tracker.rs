//! The address of the error tracker: each hosted environment has one that names it, and local sends nothing.
use super::text::{self, Address, Key};
use super::values::named;
use super::{Files, Found, LOCAL, TRACKER, no_tracker, path_of};
use serde_json::Value;
use std::collections::BTreeSet;
use url::Url;

const TAG: &str = "environment";
const USUAL: &str = "sentry.dsn";

/// `https://<key>@<host>/<project id>`.
pub(super) fn is_address(key: &[String], url: &Url) -> bool {
    let path = url.path().trim_end_matches('/');
    let id = path.rsplit('/').next().unwrap_or_default();
    let is_id = !id.is_empty() && id.chars().all(|sign| sign.is_ascii_digit());
    let host = url.host_str().unwrap_or_default();
    let words: Vec<String> = key.iter().flat_map(|part| text::words(part)).collect();
    let has = |word: &str| words.iter().any(|it| it == word);
    matches!(url.scheme(), "http" | "https")
        && !url.username().is_empty()
        && url.password().is_none()
        && is_id
        && (host == "sentry.io" || host.ends_with(".sentry.io") || has("sentry") && has("dsn"))
}

struct Sent<'v> {
    key: Key,
    text: &'v str,
    tag: Option<&'v str>,
}

fn all<'v>(value: &'v Value, key: &Key, sent: &mut Vec<Sent<'v>>) {
    match value {
        Value::Object(inner) => {
            let tag = inner.get(TAG).and_then(Value::as_str);
            for (name, value) in inner {
                let key = text::below(key, name);
                let Some(text) = value.as_str() else {
                    all(value, &key, sent);
                    continue;
                };
                if matches!(text::address(text), Address::Good(url) if is_address(&named(&key), &url))
                {
                    sent.push(Sent { key, text, tag });
                }
            }
        }
        Value::Array(items) => {
            for item in items.iter().filter(|item| item.is_object()) {
                all(item, &text::below(key, "[]"), sent);
            }
        }
        _ => {}
    }
}

fn of(top: &Value) -> Vec<Sent<'_>> {
    let mut sent = Vec::new();
    all(top, &Vec::new(), &mut sent);
    sent
}

/// Why the errors of this environment do not arrive under its name, with the setting.
fn fault(name: &str, sent: &[Sent<'_>], usual: &BTreeSet<Key>) -> Option<(String, String)> {
    if sent.is_empty() {
        let keys: Vec<String> = usual.iter().map(|key| text::shown(key)).collect();
        let keys = if keys.is_empty() {
            USUAL.to_owned()
        } else {
            keys.join(" and ")
        };
        let why = format!(
            "has no address of an error tracker (a Sentry DSN), with `{TAG}` set to \"{name}\" beside it"
        );
        return Some((why, keys));
    }
    sent.iter().find_map(|one| {
        let is_plain = ["https://", "http://"]
            .iter()
            .any(|start| one.text.starts_with(start));
        if !is_plain || one.text.ends_with('/') {
            let why = "holds an address of an error tracker that its kit cannot read. Write it as https://<key>@<host>/<project id> with no slash at the end";
            return Some((why.to_owned(), text::shown(&one.key)));
        }
        let why = format!("needs `{TAG}` set to \"{name}\" beside the address of the error tracker");
        (one.tag != Some(name)).then(|| (why, text::shown(&one.key)))
    })
}

/// If the errors of this environment arrive under its name.
pub(super) fn is_set(name: &str, top: &Value) -> bool {
    fault(name, &of(top), &BTreeSet::new()).is_none()
}

/// If these settings name no error tracker at all, not even one with a fault.
pub(super) fn has_none(top: &Value) -> bool {
    of(top).is_empty()
}

fn has_value(value: &Value, key: &[String]) -> bool {
    let Some((name, rest)) = key.split_first() else {
        return !value.is_null();
    };
    match value {
        Value::Array(items) if name == "[]" => items.iter().any(|item| has_value(item, rest)),
        value => value.get(name).is_some_and(|inner| has_value(inner, rest)),
    }
}

pub(super) fn judge(files: &Files, found: &mut Vec<Found>) {
    let hosted: Vec<(&String, Vec<Sent<'_>>)> = files
        .iter()
        .filter(|(name, _)| *name != LOCAL)
        .map(|(name, top)| (name, of(top)))
        .collect();
    let usual: BTreeSet<Key> = hosted
        .iter()
        .flat_map(|(_, sent)| sent.iter().map(|one| one.key.clone()))
        .collect();
    for (name, sent) in &hosted {
        if let Some((why, key)) = fault(name, sent, &usual) {
            let cause = sent.is_empty().then(|| no_tracker(name));
            found.push(Found {
                cause,
                ..Found::new(TRACKER, &path_of(name), &why, key)
            });
        }
    }
    let Some(top) = files.get(LOCAL) else {
        return;
    };
    for key in usual.iter().filter(|key| has_value(top, key)) {
        let why = "has to be null here, so that this machine sends no errors";
        found.push(Found::new(TRACKER, &path_of(LOCAL), why, text::shown(key)));
    }
}
