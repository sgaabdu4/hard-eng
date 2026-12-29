use url::{Host, Url};

/// Whether an address that holds a password names this machine, or a host with no dot such as a
/// service of a compose file. The password stands at these two columns, which count UTF-16 units
/// from 1. `None`: the address cannot be read.
pub(crate) fn is_local(line: &str, start: u32, end: u32) -> Option<bool> {
    is_local_at(line, offset(line, start)?, offset(line, end)?)
}

/// Whether the host of such an address is reserved for examples, so that no login works there.
pub(crate) fn is_example_login(line: &str, start: u32, end: u32) -> Option<bool> {
    is_example_at(line, offset(line, start)?, offset(line, end)?)
}

/// The same for a rule that gives the place of the whole address and not that of its password.
pub(crate) fn is_example_address(line: &str, start: u32, end: u32) -> Option<bool> {
    let (start, end) = (offset(line, start)?, offset(line, end)?);
    let (front, _) = line.get(start..end)?.split_once('@')?;
    let (scheme, login) = front.split_once("://")?;
    let (user, _) = login.split_once(':')?;
    let password = start + scheme.len() + "://".len() + user.len() + 1;
    // With a second sign it is not known where the password ends.
    let is_one = !line.get(start + front.len() + 1..end)?.contains('@');
    Some(is_one && is_example_at(line, password, start + front.len())?)
}

fn is_example_at(line: &str, start: usize, end: usize) -> Option<bool> {
    let (_, login) = line.get(..start)?.rsplit_once("://")?;
    let after = line.get(end..)?;
    let is_weak = is_example(login.strip_suffix(':')?, line.get(start..end)?);
    let is_one = after.starts_with('@') && !whole(after).contains("://");
    // A name can go on behind another sign, as in `example.com{suffix}`.
    let hosts = whole(after).split(CLOSING).next().unwrap_or_default();
    let is_plain = |one: char| one.is_ascii_alphanumeric() || ".-,:@".contains(one);
    Some(
        is_one
            && hosts.chars().all(is_plain)
            && (is_example_host(after) || is_weak && is_example_for_words(after)),
    )
}

/// Whether the line holds an address with one of these schemes, with a password, on another host.
pub(crate) fn opens(line: &str, schemes: &[&str]) -> bool {
    line.match_indices("://").any(|(at, mark)| {
        let start = at + mark.len();
        let (Some(front), Some(rest)) = (line.get(..at), line.get(start..)) else {
            return false;
        };
        let in_scheme = |one: char| one.is_ascii_alphanumeric() || "+-._".contains(one);
        let scheme = front.get(front.trim_end_matches(in_scheme).len()..);
        let scheme = scheme.unwrap_or_default().split('+').next();
        let scheme = scheme.unwrap_or_default();
        let ends = |one: char| one.is_whitespace() || "/?#\"'`\\".contains(one);
        let password = rest.split(ends).next().and_then(|host| {
            let (login, _) = host.rsplit_once('@')?;
            login.split_once(':')
        });
        schemes.iter().any(|name| scheme.eq_ignore_ascii_case(name))
            && password.is_some_and(|(user, password)| {
                let first = start + rest.find(':').unwrap_or_default() + 1;
                let after = line.get(first + password.len()..).unwrap_or_default();
                let is_weak = is_example(user, password) && is_example_for_words(after);
                !is_no_password(password)
                    && !is_weak
                    && !is_filled_in(password)
                    && !is_example_host(after)
                    && is_local_at(line, first, first + password.len()) != Some(true)
            })
    })
}

/// They are passwords all the same on a host that is no example.
const EXAMPLES: [&str; 12] = [
    "changeme",
    "changethis",
    "dbpass",
    "dbpassword",
    "mypassword",
    "pass",
    "passwd",
    "password",
    "pw",
    "pwd",
    "secret",
    "test",
];

/// They ask for a password.
const REQUESTS: [&str; 4] = ["example", "placeholder", "redacted", "yourpassword"];

fn word(password: &str) -> String {
    let letters = password.chars().filter(|one| one.is_alphanumeric());
    letters.collect::<String>().to_lowercase()
}

fn is_example(user: &str, password: &str) -> bool {
    password == user || EXAMPLES.contains(&word(password).as_str())
}

fn is_no_password(password: &str) -> bool {
    REQUESTS.contains(&word(password).as_str())
        || password.chars().all(|one| "xX*.-".contains(one))
        || names_a_value(password)
}

/// The name of a setting such as `DB_PASS`, or a request such as `your-password-here`.
fn names_a_value(password: &str) -> bool {
    let words: Vec<&str> = password.split(['_', '-']).collect();
    let is_name = !password.contains(|one: char| !one.is_ascii_uppercase() && one != '_');
    let is_secret = |word: &&str| ["PASS", "PASSWORD", "PASSWD", "PWD", "SECRET"].contains(word);
    (is_name && words.len() > 1 && words.iter().any(is_secret))
        || words.split_first().is_some_and(|(first, rest)| {
            let asked = |word: &&str| ASKED.iter().any(|one| word.eq_ignore_ascii_case(one));
            first.eq_ignore_ascii_case("your") && !rest.is_empty() && rest.iter().all(asked)
        })
}

/// The words that may follow `your-` in a request for a password. Any other word is a finding.
const ASKED: [&str; 27] = [
    "admin",
    "app",
    "database",
    "db",
    "here",
    "key",
    "mongo",
    "mongodb",
    "mysql",
    "own",
    "pass",
    "passwd",
    "password",
    "pg",
    "postgres",
    "postgresql",
    "pw",
    "pwd",
    "root",
    "secret",
    "secure",
    "strong",
    "super",
    "token",
    "user",
    "username",
    "value",
];

/// A value such as `${NAME}`, `<name>` or `%s`. In an address, `%` and two hex digits are one character.
fn is_filled_in(password: &str) -> bool {
    let format = password.strip_prefix('%').unwrap_or("00");
    password.contains(['{', '<'])
        || password.starts_with('$')
        || password.starts_with("env(")
        || password.len() == 2 && password.starts_with('%')
        || !format.starts_with(|one: char| one.is_ascii_hexdigit())
}

pub(crate) const DATABASES: [&str; 6] = [
    "postgres",
    "postgresql",
    "mysql",
    "mysql2",
    "mariadb",
    "mongodb",
];

pub(crate) const SERVICES: [&str; 13] = [
    "http", "https", "redis", "rediss", "amqp", "amqps", "ldap", "ldaps", "smtp", "smtps", "ftp",
    "ftps", "ssh",
];

/// Hosts that no database can have, because they are reserved for examples.
const EXAMPLE_HOSTS: [&str; 3] = ["example.com", "example.net", "example.org"];

/// Endings of hosts where a weak password is an example too. Beside a strong one such a name can stand for a real host.
const EXAMPLE_ENDINGS: [&str; 3] = ["example.test", "example", "invalid"];

fn is_example_host(after: &str) -> bool {
    ends_in(after, &EXAMPLE_HOSTS)
}

fn is_example_for_words(after: &str) -> bool {
    is_example_host(after) || ends_in(after, &EXAMPLE_ENDINGS)
}

/// What ends the hosts of an address in a URL, a list, a table or marked words.
const CLOSING: [char; 6] = ['/', '?', '#', ']', '|', '*'];

/// Whether each host of the address is one of these names or ends in one.
fn ends_in(after: &str, names: &[&str]) -> bool {
    let address = whole(after);
    let address = address.strip_prefix('@').unwrap_or(address);
    let ends = |one: char| !one.is_ascii_alphanumeric() && !".-,:@".contains(one);
    let hosts = address.split(ends).next().unwrap_or_default();
    let is_reserved = |one: &str| {
        let (host, port) = one.split_once(':').unwrap_or((one, ""));
        let host = host.to_ascii_lowercase();
        let host = host.strip_suffix('.').unwrap_or(&host);
        let is_named = |name: &&str| {
            let front = host.strip_suffix(*name);
            front.is_some_and(|front| front.is_empty() || front.ends_with('.'))
        };
        !host.contains('@') && !port.contains('@') && names.iter().any(is_named)
    };
    !names_a_host(address) && hosts.split(',').all(is_reserved)
}

/// Whether a parameter names a host or a socket. A client goes there instead.
fn names_a_host(address: &str) -> bool {
    let mut parameters = address.split(['?', '&']).skip(1);
    parameters.any(|one| {
        let name = one.split('=').next().unwrap_or_default();
        HOST_PARAMETERS.contains(&name)
    })
}

const HOST_PARAMETERS: [&str; 3] = ["host", "hostaddr", "socket"];

/// The address with no port, because a port that is filled in later stops a URL reader. `None`:
/// it names more than one host.
fn without_port(after: &str) -> Option<String> {
    let (hosts, rest) = after.split_at_checked(after.find(['/', '?']).unwrap_or(after.len()))?;
    let name = hosts.find(']').map_or(0, |at| at + 1);
    let end = hosts
        .get(name..)?
        .find(':')
        .map_or(hosts.len(), |at| name + at);
    (!hosts.contains(',')).then(|| format!("{}{rest}", hosts.get(..end).unwrap_or_default()))
}

fn is_local_at(line: &str, start: usize, end: usize) -> Option<bool> {
    let (front, _) = line.split_at_checked(start)?;
    let (front, _) = front.rsplit_once("://")?;
    let from = front
        .trim_end_matches(|one: char| one.is_ascii_alphanumeric())
        .len();
    let (before, after) = line.split_at_checked(end)?;
    // Two addresses in one text cannot be read, so no more than the next mark is of use.
    let next = after.find("://").map_or(after.len(), |at| at + 3);
    let after = without_port(whole(after.get(..next)?))?;
    // One finding of the scanner can span two addresses that a comma joins. In Ruby `#{` in the
    // host is a value, and a URL reader takes it for the end of the host.
    if after.contains("://") || after.split(['/', '?']).next()?.contains("#{") {
        return None;
    }
    let url = Url::parse(&format!("{}{after}", before.get(from..)?)).ok()?;
    url.password()?;
    // A client takes the host or the socket that such a parameter names instead.
    let mut names = url.query_pairs().map(|(name, _)| name);
    if names.any(|name| HOST_PARAMETERS.contains(&name.as_ref())) {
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

/// Where a column of the secret scanner starts in its line. It counts UTF-16 units from 1.
pub(crate) fn offset(line: &str, column: u32) -> Option<usize> {
    let mut at = 1;
    for (offset, one) in line.char_indices() {
        if at == column {
            return Some(offset);
        }
        at += u32::from(one > '\u{ffff}') + 1;
    }
    (at == column).then_some(line.len())
}
