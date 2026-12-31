//! Calls to the API of the host through curl or wget, judged as `gh api` and `glab api` judge them.
use super::Refusal;
use super::host::api;
use super::shell::{RUN_TIME, Word};

/// Short options of curl that take a value.
const CURL_VALUES: &str = "AbcCdDeEFhHKmoPQrtTuUwxXyYz";

/// Short options of wget that take a value; none of them sets the method or the body.
const WGET_VALUES: &str = "aABDeiIlOoPQRtTUwXY";

/// Long options of curl whose value is the method, the body, the address, a header or a file of options, and the two
/// that take none but change the call. Any other long option is read as one that takes no value, so its next word is
/// judged as an address too.
const CURL_LONG: [&str; 16] = [
    "request",
    "upload-file",
    "header",
    "url",
    "config",
    "json",
    "data",
    "data-ascii",
    "data-binary",
    "data-raw",
    "data-urlencode",
    "form",
    "form-string",
    "get",
    "next",
    "head",
];

/// The same for wget.
const WGET_LONG: [&str; 6] = [
    "method",
    "header",
    "body-data",
    "body-file",
    "post-data",
    "post-file",
];

/// Paths of the API of a host that merge or move a branch, for an address whose host is not known.
const DELICATE_PATHS: [&str; 4] = ["/merge", "/git/refs", "/branches/", "/rename"];

/// A call to the API of the host through curl or wget, judged as `gh api` and `glab api` judge it.
/// Each part of a curl call after `--next` has options of its own.
pub(super) fn web(
    program: &str,
    words: &[Word],
    input: &[Word],
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
    let is_next = |word: &Word| {
        program == "curl"
            && (word.text == "-:"
                || word
                    .text
                    .strip_prefix("--")
                    .is_some_and(|name| long_name(true, name) == Some("next")))
    };
    words
        .split(is_next)
        .find_map(|part| web_part(program, part, input, base))
}

/// The option that a long name means: the whole name, or a start of it that fits only one, as curl and wget take it.
fn long_name(is_curl: bool, name: &str) -> Option<&'static str> {
    let names: &[&'static str] = if is_curl { &CURL_LONG } else { &WGET_LONG };
    if let Some(whole) = names.iter().find(|one| **one == name) {
        return Some(whole);
    }
    let mut fits = names
        .iter()
        .filter(|one| name.len() >= 3 && one.starts_with(name));
    let first = fits.next()?;
    // A start that fits more than one name is no option of curl; `--dat` still sends a body.
    Some(fits.next().map_or(first, |_| {
        if first.starts_with("data") {
            "data"
        } else {
            first
        }
    }))
}

fn web_part(
    program: &str,
    words: &[Word],
    input: &[Word],
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
    let is_curl = program == "curl";
    let mut method: Option<Word> = None;
    let mut asked = Vec::new();
    let mut places = Vec::new();
    let mut is_get = false;
    let mut iter = words.iter();
    while let Some(word) = iter.next() {
        let text = word.text.as_str();
        let mut take = |name: &str, value: Word| match name {
            "X" if is_curl => method = Some(value),
            "request" | "method" => method = Some(value),
            "T" if is_curl => method = Some(Word::plain("PUT")),
            "upload-file" => method = Some(Word::plain("PUT")),
            "H" if is_curl => asked.extend([Word::plain("-H"), value]),
            "header" => asked.extend([Word::plain("-H"), value]),
            "url" => places.push(value),
            "K" if is_curl => places.push(Word::plain(CONFIG_FILE)),
            "config" if is_curl => places.push(Word::plain(CONFIG_FILE)),
            "d" | "F" if is_curl => asked.extend([Word::plain("-f"), value]),
            "json" | "form" | "form-string" | "body-data" | "body-file" | "post-data"
            | "post-file" => asked.extend([Word::plain("-f"), value]),
            name if name.starts_with("data") => asked.extend([Word::plain("-f"), value]),
            _ => {}
        };
        if let Some(long) = text.strip_prefix("--") {
            let (name, value) = long
                .split_once('=')
                .map_or((long, None), |(n, v)| (n, Some(v)));
            match long_name(is_curl, name) {
                Some("get") => is_get |= is_curl,
                Some("next" | "head") | None => {}
                Some(name) => {
                    let value = value.map(Word::plain).or_else(|| iter.next().cloned());
                    take(name, value.unwrap_or_default());
                }
            }
            continue;
        }
        if let Some(short) = text.strip_prefix('-').filter(|short| !short.is_empty()) {
            let values = if is_curl { CURL_VALUES } else { WGET_VALUES };
            for (at, flag) in short.char_indices() {
                is_get |= is_curl && flag == 'G';
                if values.contains(flag) {
                    let rest = short.get(at + flag.len_utf8()..).unwrap_or_default();
                    let value = if rest.is_empty() {
                        iter.next().cloned()
                    } else {
                        Some(Word::plain(rest))
                    };
                    take(&flag.to_string(), value.unwrap_or_default());
                    break;
                }
            }
            continue;
        }
        places.push(word.clone());
    }
    // `-G` sends the body in the address, but a method that is named wins.
    if is_get && method.is_none() {
        method = Some(Word::plain("GET"));
        asked.retain(|word| word.text != "-f");
    }
    let writes = match &method {
        Some(method) => !["GET", "HEAD"].contains(&&*method.text.to_ascii_uppercase()),
        None => asked.iter().any(|word| word.text == "-f"),
    };
    let mut found = None;
    for place in &places {
        if place.text == CONFIG_FILE {
            return Some(Refusal::Named(
                "curl reads its options from a file here, so the guard cannot see what it sends. Give the options in the command."
                    .to_owned(),
            ));
        }
        let Some((program, path)) = host_path(&place.text) else {
            // A host that the guard cannot read is judged only for a write on a path that merges or moves a branch.
            let known = place.text.to_ascii_lowercase();
            let is_delicate = DELICATE_PATHS.iter().any(|mark| known.contains(mark));
            if writes && is_delicate && !has_known_host(&place.text) {
                return Some(Refusal::Hidden("the address of this call to the host"));
            }
            continue;
        };
        let mut one = vec![Word::plain(&path)];
        if let Some(method) = &method {
            one.extend([Word::plain("-X"), method.clone()]);
        }
        one.extend(asked.iter().cloned());
        found = found.or_else(|| api(program, &one, input, base));
    }
    found
}

/// Whether the host of an address is plain text, so that `host_path` has judged it.
fn has_known_host(address: &str) -> bool {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split('/').next().unwrap_or(rest);
    let host = host.rsplit('@').next().unwrap_or(host);
    let name = host.split(':').next().unwrap_or(host);
    !name.is_empty() && !name.contains(RUN_TIME)
}

/// Stands for a file of curl options, whose address and method the guard cannot read.
const CONFIG_FILE: &str = "\u{0}config";

/// The program whose API an address reaches, and the path under it: only the hosts of GitHub and GitLab.
fn host_path(address: &str) -> Option<(&'static str, String)> {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let host = host
        .split(':')
        .next()
        .unwrap_or_default()
        .trim_end_matches('.');
    let lower = path.to_ascii_lowercase();
    let under = |mark: &str| {
        lower
            .strip_prefix(mark)
            .map(|_| path.get(mark.len()..).unwrap_or_default().to_owned())
    };
    let is_own = host == "localhost"
        || host.starts_with("127.")
        || host.starts_with('[')
        || host == "0.0.0.0"
        || host.ends_with(".localhost");
    if is_own {
        return None;
    }
    if host == "api.github.com" || host.starts_with("api.") && host.ends_with(".ghe.com") {
        return Some(("gh", path.to_owned()));
    }
    if let Some(path) =
        under("api/v3/").filter(|path| path.to_ascii_lowercase().starts_with("repos/"))
    {
        return Some(("gh", path));
    }
    if host == "gitlab.com" || under("api/v4/projects/").is_some() {
        return under("api/v4/").map(|path| ("glab", path));
    }
    None
}
