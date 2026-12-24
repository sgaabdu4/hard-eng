//! Where a secret stands behind its name, and which values under such a name are none.
use fancy_regex::{Captures, Regex};
use std::borrow::Cow;
use std::sync::OnceLock;

/// `TOKEN ?? "value"`, `env["TOKEN"] || "value"` and `environ.get("TOKEN") or "value"`.
const FALLBACK: &str = r#"(?x)
    (?: [A-Za-z0-9_$.?!]+ [\[(] ["'] )?
    (?: [A-Za-z0-9_$]+ [?!]? \. )*
    (?P<name> [A-Za-z0-9_$-]+ ) ["']? [\])]? !?
    (?: \s* (?: \?\?=? | \|\|=? ) | \s+ or \b )
    \s* (?P<value> "[^"\s]{8,}" | '[^'\s]{8,}' | `[^`\s]{8,}` )
"#;
/// `getenv("TOKEN", "value")`.
const DEFAULT: &str = r#"(?x)
    (?: [A-Za-z0-9_$]+ \. )*
    (?: getenv | environ\.get | env\.get | fromEnvironment )
    \( \s* ["'] (?P<name> [A-Za-z0-9_-]+ ) ["'] \s* , \s*
    (?: (?: default | defaultValue ) \s* [:=] \s* )?
    (?P<value> "[^"\s]{8,}" | '[^'\s]{8,}' )
    \s* ,? \s* \)
"#;
/// `token: string = "value"`. A line end stays where it is.
const TYPED: &str = r#"(?x)
    (?P<name> [A-Za-z0-9_$] ) [?!]? [\ \t]* : [\ \t]*
    (?: string | String | str ) (?: [\ \t]* \| [\ \t]* (?: undefined | null | None ) )*
    [\ \t]* = (?P<value> \s* ["'`] )
"#;

fn compiled(slot: &'static OnceLock<Option<Regex>>, pattern: &str) -> Option<&'static Regex> {
    slot.get_or_init(|| Regex::new(pattern).ok()).as_ref()
}

/// The text with each value directly behind its name, where the rules of the scanner look for it.
/// Each value stays on its line. `None`: the text has no other form.
pub(crate) fn beside_its_name(text: &[u8]) -> Option<Vec<u8>> {
    static PATTERNS: [OnceLock<Option<Regex>>; 3] = [const { OnceLock::new() }; 3];
    let text = str::from_utf8(text).ok()?;
    let [fallback, default, typed] = &PATTERNS;
    let mut new = Cow::Borrowed(text);
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    let value_first = |found: &Captures<'_, str>| {
        let part = |name: &str| found.name(name).map_or("", |part| part.as_str());
        let all = found.get(0).map_or("", |all| all.as_str());
        let lines = "\n".repeat(all.matches('\n').count());
        let (name, value) = (part("name"), part("value"));
        format!("{lines}{value}; {name} = {value}")
    };
    if has(&["??", "||", " or "]) {
        let done = compiled(fallback, FALLBACK)?.replace_all(&new, value_first);
        new = Cow::Owned(done.into_owned());
    }
    if has(&["getenv", "env", "Environment"]) {
        let done = compiled(default, DEFAULT)?.replace_all(&new, value_first);
        new = Cow::Owned(done.into_owned());
    }
    if has(&["str"]) || has(&["String"]) {
        let done = compiled(typed, TYPED)?.replace_all(&new, "${name} =${value}");
        new = Cow::Owned(done.into_owned());
    }
    (new != text).then(|| new.into_owned().into_bytes())
}

/// A UUID, or a hash in hex digits.
fn is_id(value: &str) -> bool {
    let is_hex = |part: &str| part.bytes().all(|byte| byte.is_ascii_hexdigit());
    let parts: Vec<&str> = value.split('-').collect();
    let lengths: Vec<usize> = parts.iter().map(|part| part.len()).collect();
    let is_length = match lengths.as_slice() {
        [one] => [32, 40, 64, 96, 128].contains(one),
        all => all == [8, 4, 4, 4, 12],
    };
    is_length && parts.into_iter().all(is_hex)
}

/// The name says that its value names something, or is a hash of it.
fn names_an_id(name: &str) -> bool {
    let is_id = ["Id", "ID", "_id", "-id"]
        .iter()
        .any(|end| name.ends_with(end));
    let name = name.to_lowercase();
    let words = [
        "idempotency",
        "cache",
        "hash",
        "digest",
        "checksum",
        "fingerprint",
        "etag",
    ];
    is_id || name == "id" || words.iter().any(|word| name.contains(word))
}

/// Whether the value from `start` to `end` of the line is an ID or a hash, and no key. A test makes
/// up a UUID for a key too.
pub(crate) fn is_made_up_id(line: &str, start: usize, end: usize, is_test: bool) -> bool {
    let (Some(front), Some(value)) = (line.get(..start), line.get(start..end)) else {
        return false;
    };
    let is_word = |one: char| one.is_alphanumeric() || one == '_' || one == '-';
    let name = front.trim_end_matches(|one| !is_word(one));
    let name = name.rsplit(|one| !is_word(one)).next().unwrap_or_default();
    is_id(value) && (names_an_id(name) || is_test && value.contains('-'))
}
