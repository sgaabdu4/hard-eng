use url::{Host, Url};

/// Whether an address that holds a password names this machine, or a host with no dot such as a
/// service of a compose file. The password stands at these two columns, which count UTF-16 units
/// from 1. `None`: the address cannot be read.
pub(crate) fn is_local(line: &str, start: u32, end: u32) -> Option<bool> {
    is_local_at(line, offset(line, start)?, offset(line, end)?)
}

/// Whether the line holds the address of a database on another host with a password.
pub(crate) fn opens_database(line: &str) -> bool {
    line.match_indices("://").any(|(at, mark)| {
        let start = at + mark.len();
        let (Some(front), Some(rest)) = (line.get(..at), line.get(start..)) else {
            return false;
        };
        let in_scheme = |one: char| one.is_ascii_alphanumeric() || "+-._".contains(one);
        let scheme = front.trim_start_matches(front.trim_end_matches(in_scheme));
        let scheme = scheme.split('+').next().unwrap_or_default();
        let ends = |one: char| one.is_whitespace() || "/?#\"'`\\".contains(one);
        let password = rest.split(ends).next().and_then(|host| {
            let (login, _) = host.rsplit_once('@')?;
            login.split_once(':')
        });
        DATABASES
            .iter()
            .any(|name| scheme.eq_ignore_ascii_case(name))
            && password.is_some_and(|(user, password)| {
                let first = start + rest.find(':').unwrap_or_default() + 1;
                !is_example(user, password)
                    && !is_filled_in(password)
                    && is_local_at(line, first, first + password.len()) != Some(true)
            })
    })
}

const EXAMPLES: [&str; 14] = [
    "changeme",
    "changethis",
    "dbpassword",
    "example",
    "mypassword",
    "pass",
    "passwd",
    "password",
    "placeholder",
    "pw",
    "pwd",
    "redacted",
    "secret",
    "yourpassword",
];

fn is_example(user: &str, password: &str) -> bool {
    let letters = password.chars().filter(|one| one.is_alphanumeric());
    let word = letters.collect::<String>().to_lowercase();
    password == user
        || EXAMPLES.contains(&word.as_str())
        || password.chars().all(|one| "xX*.".contains(one))
}

/// A value such as `${NAME}`, `<name>` or `%s`. In an address, `%` and two hex digits are one character.
fn is_filled_in(password: &str) -> bool {
    let format = password.strip_prefix('%').unwrap_or("00");
    password.contains(['{', '<'])
        || password.starts_with('$')
        || !format.starts_with(|one: char| one.is_ascii_hexdigit())
}

const DATABASES: [&str; 4] = ["postgres", "postgresql", "mysql", "mongodb"];

fn is_local_at(line: &str, start: usize, end: usize) -> Option<bool> {
    let (front, _) = line.split_at_checked(start)?;
    let (front, _) = front.rsplit_once("://")?;
    let from = front
        .trim_end_matches(|one: char| one.is_ascii_alphanumeric())
        .len();
    let (before, after) = line.split_at_checked(end)?;
    let after = whole(after);
    // One finding of the scanner can span two addresses that a comma joins. In Ruby `#{` in the
    // host is a value, and a URL reader takes it for the end of the host.
    if after.contains("://") || after.split(['/', '?']).next()?.contains("#{") {
        return None;
    }
    let url = Url::parse(&format!("{}{after}", before.get(from..)?)).ok()?;
    url.password()?;
    // A client takes the host or the socket that such a parameter names instead.
    let mut names = url.query_pairs().map(|(name, _)| name);
    if names.any(|name| ["host", "hostaddr", "socket"].contains(&name.as_ref())) {
        return Some(false);
    }
    Some(match Host::parse(url.host_str()?).ok()? {
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => ip.is_loopback(),
        Host::Domain(name) => {
            let in_name = |one: char| one.is_ascii_alphanumeric() || "-_".contains(one);
            name.chars().all(in_name) && !name.ends_with(['-', '_'])
        }
    })
}

/// The rest of the address: up to a character that ends it in a text or in source code. A closing
/// brace behind an opening one belongs to a value such as `${NAME}`.
fn whole(after: &str) -> &str {
    let mut is_open = false;
    let end = after.find(|one: char| {
        is_open |= one == '{';
        one.is_whitespace() || "\"'`>)\\".contains(one) || (one == '}' && !is_open)
    });
    let whole = end.and_then(|end| after.get(..end)).unwrap_or(after);
    whole.trim_end_matches([',', ';'])
}

fn offset(line: &str, column: u32) -> Option<usize> {
    let mut at = 1;
    for (offset, one) in line.char_indices() {
        if at == column {
            return Some(offset);
        }
        at += u32::from(one > '\u{ffff}') + 1;
    }
    (at == column).then_some(line.len())
}
