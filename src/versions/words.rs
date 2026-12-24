//! What a line shows of an address.

const SCHEMES: [&str; 4] = ["http", "https", "ssh", "git"];
const HIDDEN: &str = "(an address that is not shown)";

/// The line without the login in an address, and without what stands behind its question mark,
/// because that can be a key.
pub(super) fn safe(line: &str) -> String {
    let words: Vec<String> = line.split(' ').map(word).collect();
    words.join(" ")
}

fn word(word: &str) -> String {
    let Some((before, rest)) = word.split_once("://") else {
        return word.to_owned();
    };
    let scheme = before
        .rsplit(|sign: char| !sign.is_ascii_alphanumeric())
        .next();
    if !scheme.is_some_and(|scheme| SCHEMES.contains(&scheme.to_ascii_lowercase().as_str())) {
        return word.to_owned();
    }
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at_checked(end).unwrap_or((rest, ""));
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let has_port = |(_, port): (&str, &str)| port.bytes().all(|byte| byte.is_ascii_digit());
    // A password with a slash ends the host too early.
    if path.contains('@') && !host.rsplit_once(':').is_none_or(has_port) {
        return format!("{before}://{HIDDEN}");
    }
    let shown = path.split(['?', '#']).next().unwrap_or_default();
    let last = path.chars().next_back();
    let mark = last.filter(|last| shown.len() < path.len() && ",.:;)\"'".contains(*last));
    let mark = mark.map_or_else(String::new, String::from);
    format!("{before}://{host}{}{mark}", self::word(shown))
}
