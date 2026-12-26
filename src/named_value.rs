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
        let (name, value) = (part("name"), part("value"));
        let (front, behind) = all.rsplit_once(value).unwrap_or_default();
        let [front, behind] = [front, behind].map(|side| "\n".repeat(side.matches('\n').count()));
        format!("{front}{value}; {name} = {value}{behind}")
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

/// The public half of a web push key: an uncompressed point of 65 bytes, the first of them 4, in
/// 87 signs of base64url. Each visitor gets it, and the secret half has 43 signs.
fn is_public_push_key(value: &str) -> bool {
    let value = value.strip_suffix('=').unwrap_or(value).as_bytes();
    value.len() == 87
        && matches!(value, [b'B', b'A'..=b'P', .., last] if b"AEIMQUYcgkosw048".contains(last))
        && value
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(byte))
}

/// The hash of a package, as a tool writes it in a lock file: in hex digits, or in base64 for 32, 48
/// or 64 bytes. `Podfile.lock`, `deno.lock`, `go.sum` and `go.work.sum` have it beside the name of
/// the package, and a package can be named `auth`. It is a whole value: a key in an address has no
/// blank before it, or a `=` before the blank.
fn is_sum(path: &str, front: &str, value: &str) -> bool {
    let front = front.strip_suffix('"').unwrap_or(front);
    let front = front.strip_suffix("h1:").unwrap_or(front);
    let is_whole = front.ends_with(' ') && !front.trim_end().ends_with('=');
    let name = path.rsplit('/').next().unwrap_or_default();
    let value = value.strip_prefix("h1:").unwrap_or(value);
    let is_sign = |byte: u8| byte.is_ascii_alphanumeric() || b"+/".contains(&byte);
    let signs = value.trim_end_matches('=');
    let is_base64 = [(43, 44), (64, 64), (86, 88)].contains(&(signs.len(), value.len()))
        && signs.bytes().all(is_sign);
    is_whole
        && ["Podfile.lock", "deno.lock", "go.sum", "go.work.sum"].contains(&name)
        && (is_id(value) || is_base64)
}

/// The words of a name in small letters: `authUserId`, `AUTH_USER_ID` and `auth-user-id` have three.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut is_after_small = false;
    for one in name.chars() {
        let is_mark = one == '_' || one == '-';
        if is_mark || is_after_small && one.is_uppercase() {
            words.push(String::new());
        }
        if !is_mark && let Some(word) = words.last_mut() {
            word.extend(one.to_lowercase());
        }
        is_after_small = one.is_lowercase() || one.is_ascii_digit();
    }
    words.retain(|word| !word.is_empty());
    words
}

/// The name says that its value names something, or is a hash of it. Its end decides, because the
/// front says only whose value it is: `cacheKey` names an entry, and `cacheToken` opens a cache.
fn names_an_id(name: &str) -> bool {
    let words = words(name);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if ["secret", "password"]
        .iter()
        .any(|word| words.contains(word))
    {
        return false;
    }
    matches!(
        words.as_slice(),
        [
            ..,
            "id" | "hash" | "digest" | "checksum" | "fingerprint" | "etag"
        ] | [.., "idempotency" | "cache", "key"]
    )
}

/// Whether the value from `start` to `end` of the line is an ID, a hash or a public key, and no secret. A test makes
/// up a UUID for a key too.
pub(crate) fn is_no_secret(
    line: &str,
    (start, end): (usize, usize),
    path: &str,
    is_test: bool,
) -> bool {
    let (Some(front), Some(value)) = (line.get(..start), line.get(start..end)) else {
        return false;
    };
    let is_word = |one: char| one.is_alphanumeric() || one == '_' || one == '-';
    let name = front.trim_end_matches(|one| !is_word(one));
    let name = name.rsplit(|one| !is_word(one)).next().unwrap_or_default();
    is_public_push_key(value)
        || is_sum(path, front, value)
        || is_id(value) && (names_an_id(name) || is_test && value.contains('-'))
}
