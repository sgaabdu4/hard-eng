//! What a name or a value of a settings file is: an address, a placeholder, a secret. No function here gives a value back for a message.
use serde_json::Value;
use std::net::{IpAddr, Ipv4Addr};
use url::{Host, Url};

/// The names from the top of a file down to one setting. `[]` stands for each entry of a list.
pub(super) type Key = Vec<String>;

const SECRETS: [&str; 10] = [
    "bearer",
    "credential",
    "credentials",
    "hmac",
    "passwd",
    "password",
    "passwords",
    "pwd",
    "secret",
    "secrets",
];
const JOINED: [&str; 14] = [
    "accesskey",
    "apikey",
    "authkey",
    "certkey",
    "connectionstring",
    "databaseurl",
    "dburl",
    "encryptionkey",
    "masterkey",
    "privatekey",
    "servicerole",
    "servicerolekey",
    "signingkey",
    "webhookkey",
];
/// An API key with one of these words is made for the public.
const PUBLIC: [&str; 5] = ["firebase", "public", "publishable", "site", "vapid"];
/// Tokens of a model are a number and no secret.
const COUNTED: [&str; 11] = [
    "budget",
    "chunk",
    "completion",
    "context",
    "input",
    "max",
    "min",
    "output",
    "prompt",
    "total",
    "window",
];
const ADDRESSES: [&str; 3] = ["endpoint", "uri", "url"];
/// A name with such an end tells about a secret and does not hold it.
const ABOUT: [&str; 26] = [
    "alg",
    "algorithm",
    "claim",
    "days",
    "endpoint",
    "expiry",
    "format",
    "header",
    "headername",
    "hours",
    "issuer",
    "length",
    "lifetime",
    "maxlength",
    "minlength",
    "minutes",
    "ms",
    "name",
    "policy",
    "prefix",
    "seconds",
    "ttl",
    "type",
    "uri",
    "url",
    "version",
];
const STARTS: [&str; 22] = [
    "github_pat_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "glpat-",
    "gloas-",
    "glrt-",
    "rk_live_",
    "rk_test_",
    "sb_secret_",
    "sbp_",
    "sk_live_",
    "sk_test_",
    "whsec_",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "xoxs-",
    "sk-ant-",
    "sk-proj-",
];
const HOOKS: [(&str, &str); 6] = [
    ("hooks.slack.com", "/services/"),
    ("hooks.slack-gov.com", "/services/"),
    ("discord.com", "/webhooks/"),
    ("discordapp.com", "/webhooks/"),
    ("api.telegram.org", "/bot"),
    ("webhook.office.com", "/webhookb2/"),
];
const SIGNED: [&str; 11] = [
    "sas",
    "sastoken",
    "sharedaccesssignature",
    "sig",
    "signature",
    "x-amz-credential",
    "x-amz-security-token",
    "x-amz-signature",
    "x-goog-credential",
    "x-goog-signature",
    "x-vercel-protection-bypass",
];
const WEB: [&str; 5] = ["ftp", "http", "https", "ws", "wss"];
const PLACES: [&str; 8] = [
    "TODO",
    "FIXME",
    "TBD",
    "CHANGEME",
    "REPLACE_ME",
    "REPLACE-ME",
    "REPLACEME",
    "PLACEHOLDER",
];

/// The lower-case words of a name such as `apiKey`, `api_key` or `api-key`.
pub(super) fn words(name: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut was_small = false;
    for sign in name.chars() {
        let is_cut = matches!(sign, '.' | '_' | '/' | '-');
        if is_cut || was_small && sign.is_ascii_uppercase() {
            all.push(String::new());
        }
        if !is_cut && let Some(last) = all.last_mut() {
            last.extend(sign.to_lowercase());
        }
        was_small = sign.is_ascii_lowercase() || sign.is_ascii_digit();
    }
    all.retain(|word| !word.is_empty());
    all
}

pub(super) fn below(key: &[String], name: &str) -> Key {
    key.iter().cloned().chain([name.to_owned()]).collect()
}

pub(super) fn last_words(key: &[String]) -> Vec<String> {
    key.last().map(|name| words(name)).unwrap_or_default()
}

fn has(words: &[String], list: &[&str]) -> bool {
    words.iter().any(|word| list.contains(&word.as_str()))
}

fn tail(words: &[String], count: usize) -> String {
    let from = words.len().saturating_sub(count);
    words.get(from..).unwrap_or_default().concat()
}

fn is_joined(text: &str) -> bool {
    JOINED.contains(&text.strip_suffix('s').unwrap_or(text)) || JOINED.contains(&text)
}

fn is_about(words: &[String]) -> bool {
    words.len() > 1 && [1, 2].iter().any(|n| ABOUT.contains(&&*tail(words, *n)))
}

fn is_api_key(text: &str) -> bool {
    matches!(text, "apikey" | "apikeys")
}

fn is_private_key(words: &[String]) -> bool {
    has(words, &["private"]) && has(words, &["key", "keys"])
}

fn is_open_api_key(words: &[String]) -> bool {
    is_api_key(&tail(words, 2)) && !has(words, &PUBLIC)
}

fn ends_joined(words: &[String]) -> bool {
    let is_one = |text: String| is_joined(&text) && !is_api_key(&text);
    is_one(tail(words, 2)) || is_one(tail(words, 3))
}

fn is_token(words: &[String]) -> bool {
    let Some((last, before)) = words.split_last() else {
        return false;
    };
    let is_counted = before
        .last()
        .is_some_and(|word| COUNTED.contains(&word.as_str()));
    last == "token" || last == "tokens" && !is_counted
}

/// A section such as `secrets` makes each setting below it one, but for its length, its age and the like.
fn hides(section: &[String], setting: &[String]) -> bool {
    let last = setting.last().map_or("", String::as_str);
    let is_measure = !ADDRESSES.contains(&last)
        && [1, 2]
            .iter()
            .any(|count| ABOUT.contains(&&*tail(setting, *count)));
    if section.is_empty() || is_about(section) || is_measure {
        return false;
    }
    let joined = section.concat();
    let is_public = is_api_key(&joined) && has(section, &PUBLIC);
    ends_joined(section)
        || !is_public
            && (has(section, &SECRETS)
                || joined == "private"
                || is_joined(&joined)
                || is_private_key(section)
                || is_open_api_key(section)
                || is_token(section))
}

/// If the names of a setting say that it holds a secret.
pub(super) fn names_secret(key: &[String]) -> bool {
    let Some((name, sections)) = key.split_last() else {
        return false;
    };
    if key.iter().any(|part| holds_secret(part, &[])) {
        return true;
    }
    let setting = words(name);
    if sections.iter().any(|part| hides(&words(part), &setting)) {
        return true;
    }
    if setting.is_empty() {
        return false;
    }
    let joined = setting.concat();
    if is_joined(&joined) {
        let in_firebase = sections
            .last()
            .is_some_and(|part| has(&words(part), &["firebase"]));
        return !(is_api_key(&joined) && in_firebase);
    }
    ends_joined(&setting)
        || !is_about(&setting)
            && (has(&setting, &SECRETS)
                || is_private_key(&setting)
                || is_open_api_key(&setting)
                || is_token(&setting))
}

fn is_plain(sign: char) -> bool {
    sign.is_ascii_alphanumeric() || matches!(sign, '_' | '-')
}

/// The three parts of a signed web token: two JSON objects and a signature.
fn is_signed_token(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    let [head, body, sign] = parts.as_slice() else {
        return false;
    };
    // An object in base64 starts with these letters: `{"`.
    head.starts_with("eyJ")
        && body.starts_with("eyJ")
        && [head, body, sign]
            .iter()
            .all(|part| part.chars().all(is_plain))
        && (sign.is_empty() || sign.len() >= 8)
}

fn is_secret_word(text: &str, may_be_google: bool) -> bool {
    let long = |start: &str, least: usize| {
        text.strip_prefix(start)
            .is_some_and(|rest| rest.chars().take_while(|sign| is_plain(*sign)).count() >= least)
    };
    let wrapped = text.split_once(char::is_whitespace);
    STARTS.iter().any(|start| text.starts_with(start))
        || ["AKIA", "ASIA"].iter().any(|start| long(start, 16))
        || long("SG.", 10)
        || long("re_", 16)
        || text.starts_with("-----BEGIN") && text.contains("PRIVATE KEY")
        || !may_be_google && long("AIza", 20) && text.chars().all(is_plain)
        || is_signed_token(text)
        || wrapped.is_some_and(|(kind, rest)| {
            let rest = rest.trim();
            ["bearer", "basic", "token"].contains(&kind.to_lowercase().as_str())
                && rest.len() >= 8
                && !rest.contains(char::is_whitespace)
        })
}

/// If the value itself is a secret, whatever its name says.
pub(super) fn holds_secret(text: &str, key: &[String]) -> bool {
    let text = text.trim();
    let all: Vec<String> = key.iter().flat_map(|part| words(part)).collect();
    let may_be_google = has(&all, &["firebase", "public", "publishable"]);
    if text.is_empty() {
        return false;
    }
    if is_secret_word(text, may_be_google) {
        return true;
    }
    let Address::Good(url) = address(text) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default();
    let is_hook = HOOKS.iter().any(|(known, path)| {
        (host == *known || host.ends_with(&format!(".{known}")))
            && url
                .path()
                .split_once(path)
                .is_some_and(|(_, rest)| rest.len() >= 16)
    });
    let is_signed = url.query_pairs().any(|(name, value)| {
        SIGNED.contains(&name.to_lowercase().as_str()) && value.trim().len() >= 8
            || is_secret_word(value.trim(), may_be_google)
    });
    is_hook
        || is_signed
        || url.password().is_some_and(|word| !word.is_empty())
        || is_secret_word(url.username(), false)
}

/// The names of a setting for a message. A name that is a secret itself is left out.
pub(super) fn shown(key: &[String]) -> String {
    let mut all = String::new();
    for part in key {
        if !all.is_empty() && part != "[]" {
            all.push('.');
        }
        if holds_secret(part, &[]) {
            all.push_str("<hidden name>");
        } else {
            all.push_str(&crate::plain::one_line(part));
        }
    }
    all
}

pub(super) enum Address {
    None,
    Wrong,
    Good(Box<Url>),
}

/// Reads a text with `scheme://`, or one that starts with `//` as `https`.
pub(super) fn address(text: &str) -> Address {
    let text = text.trim();
    let scheme = text.split_once("://").map(|(scheme, _)| scheme);
    let has_scheme = scheme.is_some_and(|scheme| {
        scheme.starts_with(|sign: char| sign.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|sign| sign.is_ascii_alphanumeric() || "+.-".contains(sign))
    });
    if !has_scheme && !text.starts_with("//") {
        let start = text.split_once(':').map_or("", |(start, _)| start);
        let is_cut = ["http", "https", "ws", "wss"].contains(&start.to_lowercase().as_str());
        return if is_cut {
            Address::Wrong
        } else {
            Address::None
        };
    }
    if text.contains(|sign: char| sign.is_whitespace() || sign.is_control()) {
        return Address::Wrong;
    }
    let whole = if has_scheme {
        text.to_owned()
    } else {
        format!("https:{text}")
    };
    let Ok(url) = Url::parse(&whole) else {
        return Address::Wrong;
    };
    let after = whole.split_once("://").map_or("", |(_, rest)| rest);
    let place = after.split(['/', '?', '#']).next().unwrap_or_default();
    let is_web = WEB.contains(&url.scheme());
    // The parser reads `https:///a` as the host `a`.
    if is_web && (place.is_empty() || url.host_str().is_none_or(str::is_empty))
        || place.contains(['{', '}', '"', '<', '>', '`', '|', '^', '\\'])
        || url.port() == Some(0)
    {
        return Address::Wrong;
    }
    Address::Good(Box::new(url))
}

/// The one form of an address, with no user, no last slash and no usual port.
pub(super) fn one_form(url: &Url) -> Option<String> {
    let host = url.host_str()?.trim_end_matches('.').to_lowercase();
    let port = url
        .port()
        .map(|port| format!(":{port}"))
        .unwrap_or_default();
    let path = url.path().trim_end_matches('/');
    let query = url.query().map(|it| format!("?{it}")).unwrap_or_default();
    (!host.is_empty()).then(|| format!("{}://{host}{port}{path}{query}", url.scheme()))
}

/// If the host is this machine.
pub(super) fn is_here(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let host = host.trim_end_matches('.').to_lowercase();
    let is_own = |ip: Ipv4Addr| ip.is_loopback() || ip.is_unspecified();
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => is_own(ip),
        Ok(IpAddr::V6(ip)) => {
            ip.is_loopback() || ip.is_unspecified() || ip.to_ipv4_mapped().is_some_and(is_own)
        }
        // Also the short forms, such as `127.1`. A bare word is a name and no number.
        Err(_) => {
            host.contains('.') && matches!(Host::parse(&host), Ok(Host::Ipv4(ip)) if is_own(ip))
        }
    }
}

/// `host` and `host:port` with no scheme. `None` when the text is not such a one.
pub(super) fn bare_host(text: &str) -> Option<(&str, Option<u16>)> {
    let text = text.trim();
    if text.is_empty() || text.contains(|sign: char| sign.is_whitespace() || sign == '/') {
        return None;
    }
    let port = |text: &str| text.parse::<u16>().ok().filter(|port| *port > 0);
    if let Some((host, rest)) = text.strip_prefix('[').and_then(|text| text.split_once(']')) {
        return match rest.strip_prefix(':') {
            Some(rest) => port(rest).map(|port| (host, Some(port))),
            None => rest.is_empty().then_some((host, None)),
        };
    }
    match text.split_once(':') {
        Some((host, rest)) if !rest.contains(':') => port(rest).map(|port| (host, Some(port))),
        _ => Some((text, None)),
    }
}

/// A name such as `app.example.com`, in small letters.
pub(super) fn domain(host: &str) -> Option<String> {
    let host = host.trim_end_matches('.').to_lowercase();
    let is_part = |part: &str| {
        (1..=63).contains(&part.len())
            && !part.starts_with('-')
            && !part.ends_with('-')
            && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let (_, end) = host.rsplit_once('.')?;
    let is_end = end.starts_with("xn--")
        || (2..=24).contains(&end.len()) && !end.contains(|c: char| !c.is_ascii_alphabetic());
    (is_end && host.split('.').all(is_part)).then_some(host)
}

/// A text that somebody still has to fill in.
pub(super) fn is_placeholder(text: &str) -> bool {
    let is_marked = |text: &str| {
        text.split_once('<')
            .and_then(|(_, rest)| rest.split_once('>'))
            .is_some_and(|(inner, _)| !inner.is_empty())
    };
    let upper = text.trim().to_uppercase();
    let place = text.split_once("://").map(|(_, rest)| rest);
    let place = place.and_then(|rest| rest.split(['/', '?', '#']).next());
    PLACES.contains(&upper.as_str())
        || upper.starts_with("YOUR_")
        || upper.starts_with("YOUR-")
        || upper.starts_with('<') && upper.ends_with('>') && is_marked(&upper)
        || place.is_some_and(is_marked)
}

/// The kind of a value. The words stand in messages in its place.
pub(super) fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "a text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}
