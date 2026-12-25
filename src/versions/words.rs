//! What a line shows of an address.

const MARK: &str = "://";
const HIDDEN: &str = "(an address that is not shown)";

/// The line without the login in an address, and without what stands behind its question mark,
/// because that can be a key.
pub(super) fn safe(line: &str) -> String {
    let words: Vec<String> = line.split(' ').map(word).collect();
    words.join(" ")
}

/// Where the scheme before a mark starts.
fn scheme(before: &str) -> usize {
    let is_part = |sign: char| sign.is_ascii_alphanumeric() || "+-.".contains(sign);
    before.trim_end_matches(is_part).len()
}

/// One word can hold more than one address.
fn word(word: &str) -> String {
    let Some((before, rest)) = word.split_once(MARK) else {
        return word.to_owned();
    };
    let next = rest.split_once(MARK).map(|(one, _)| scheme(one));
    let (own, more) = rest
        .split_at_checked(next.unwrap_or(rest.len()))
        .unwrap_or((rest, ""));
    // What stands before a second address can be the start of a login.
    if own.contains('@') || !more.contains('@') {
        return format!("{before}{MARK}{}{}", address(own), self::word(more));
    }
    let is_apart = own.ends_with([',', ';', '|', '(', '[', '=', '"', '\'', '?', '#', '&']);
    if is_apart {
        return format!("{before}{MARK}{}{}", address(own), self::word(more));
    }
    format!("{before}{MARK}{HIDDEN}")
}

/// What stands behind the scheme.
fn address(rest: &str) -> String {
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at_checked(end).unwrap_or((rest, ""));
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    // A login with a slash ends the host too early. The name of a package starts with the sign.
    let is_login = |(at, _): (usize, &str)| !path.get(..at).is_some_and(|left| left.ends_with('/'));
    // A password that ends with a slash leaves its start where a port stands.
    let has_port = |port: &str| port.bytes().all(|byte| byte.is_ascii_digit());
    let is_cut = host.contains(':') && !host.ends_with(']') && path.contains('@') && {
        let port = host.rsplit(':').next().unwrap_or_default();
        !has_port(port)
    };
    if is_cut || path.match_indices('@').any(is_login) {
        return HIDDEN.to_owned();
    }
    let shown = path.split(['?', '#']).next().unwrap_or_default();
    let last = path.chars().next_back();
    let mark = last.filter(|last| shown.len() < path.len() && ",.:;)\"'".contains(*last));
    let mark = mark.map_or_else(String::new, String::from);
    format!("{host}{shown}{mark}")
}

#[cfg(test)]
mod tests {
    use super::safe;

    #[test]
    fn no_form_of_a_login_is_shown() {
        for line in [
            "ftp://u:SECRET@h/a",
            "file://a,https://u:SECRET@h",
            "https://h,https://u:SECRET@g",
            "https://u:12/SECRET@h",
            "https://SECRET/en@h",
            "https://u:SECRET@h?key=SECRET",
            "https://u:SECRET/@h",
            "'https://a/b?x=https://u:SECRET@h/c'",
            "https://u:SECREThttps://x@h",
        ] {
            let said = safe(line);
            assert!(!said.contains("SECRET"), "{line}: {said}");
        }
        for line in [
            "GET https://npm.test/@scope/tool/-/tool-1.0.0.tgz failed",
            "docker://alpine:3 and a@b",
            "GET http://localhost:4873/@scope/tool failed",
        ] {
            assert_eq!(safe(line), line);
        }
    }
}
