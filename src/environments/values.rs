//! What one settings file may hold. A message names the setting and never its value.
use super::text::{self, Address, Key};
use super::{Found, LOCAL, PRODUCTION, SECRET, VALUE};
use serde_json::Value;

const HOSTS: [&str; 7] = [
    "domain", "endpoint", "host", "hostname", "origin", "uri", "url",
];
/// With a scheme such as these, a text with one `:` is no host with a port.
const NO_HOST: [&str; 8] = [
    "about",
    "blob",
    "data",
    "javascript",
    "mailto",
    "sms",
    "tel",
    "urn",
];

/// Each setting that holds no object with settings of its own, and each entry of a list.
pub(super) fn leaves<'v>(value: &'v Value, key: &Key, each: &mut dyn FnMut(&Key, &'v Value)) {
    let below = |name: &str| {
        key.iter()
            .cloned()
            .chain([name.to_owned()])
            .collect::<Key>()
    };
    match value {
        Value::Object(inner) if !inner.is_empty() => {
            for (name, value) in inner {
                leaves(value, &below(name), each);
            }
        }
        Value::Array(items) if !items.is_empty() => {
            for item in items {
                leaves(item, &below("[]"), each);
            }
        }
        other => each(key, other),
    }
}

pub(super) fn names_host(key: &[String]) -> bool {
    let words = text::last_words(key);
    words.iter().any(|word| HOSTS.contains(&word.as_str()))
}

/// The names without the marks of lists.
pub(super) fn named(key: &[String]) -> Vec<String> {
    let is_name = |part: &&String| *part != "[]";
    key.iter().filter(is_name).cloned().collect()
}

fn host_fault(key: &[String], text: &str, is_local: bool) -> Option<&'static str> {
    const HERE: &str = "names this machine as the host, which no other machine can reach";
    match text::address(text) {
        Address::Wrong => return Some("holds an address that cannot be read"),
        Address::Good(url) => {
            let is_here = url.host_str().is_some_and(text::is_here);
            return (is_here && !is_local).then_some(HERE);
        }
        Address::None => {}
    }
    if !names_host(key) || text.contains(|sign: char| sign == '/' || sign.is_whitespace()) {
        return None;
    }
    if let Some((host, _)) = text::bare_host(text) {
        return (!is_local && !text.is_empty() && text::is_here(host)).then_some(HERE);
    }
    let (start, _) = text.split_once(':')?;
    let is_other = NO_HOST.contains(&start.to_lowercase().as_str());
    let is_host = text.starts_with('[')
        || text.matches(':').count() == 1
            && (start.is_empty()
                || start.contains('.')
                || start.eq_ignore_ascii_case("localhost")
                || text::last_words(key)
                    .iter()
                    .any(|word| ["host", "hostname", "domain"].contains(&word.as_str())));
    (!is_other && is_host).then_some("holds a host with a port that cannot be read")
}

pub(super) fn judge(name: &str, file: &str, top: &Value, found: &mut Vec<Found>) {
    let is_local = name == LOCAL;
    leaves(top, &Vec::new(), &mut |key, value| {
        let plain = named(key);
        let mut add = |rule, why: &str| {
            found.push(Found::new(rule, file, why, text::shown(key)));
        };
        if text::names_secret(&plain) {
            add(SECRET, "has a name that says it holds a secret");
        }
        if value.is_null() && !is_local {
            add(VALUE, "is null, and a hosted environment needs a value");
        }
        let Some(text) = value.as_str() else {
            return;
        };
        let text = text.trim();
        if text::holds_secret(text, &plain) {
            add(SECRET, "holds a secret");
        }
        if !is_local && text.is_empty() {
            add(VALUE, "is empty, and a hosted environment needs a value");
        } else if !is_local && text::is_placeholder(text) {
            add(VALUE, "still holds a text that somebody has to replace");
            return;
        }
        if let Some(why) = host_fault(&plain, text, is_local) {
            add(VALUE, why);
        }
        if name == PRODUCTION
            && ["pk_test_", "rk_test_"]
                .iter()
                .any(|it| text.starts_with(it))
        {
            add(VALUE, "holds a key for tests");
        }
        if name != PRODUCTION && text.starts_with("pk_live_") {
            add(VALUE, "holds the key of the live service");
        }
    });
}
