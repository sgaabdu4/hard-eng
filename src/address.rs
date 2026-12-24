use url::{Host, Url};

/// Whether an address that holds a password names this machine, or a host with no dot such as a
/// service of a compose file. The password stands at these two columns, which count UTF-16 units
/// from 1. `None`: the address cannot be read.
pub(crate) fn is_local(line: &str, start: u32, end: u32) -> Option<bool> {
    let (front, _) = line.split_at_checked(offset(line, start)?)?;
    let (front, _) = front.rsplit_once("://")?;
    let from = front
        .trim_end_matches(|one: char| one.is_ascii_alphanumeric())
        .len();
    let (before, after) = line.split_at_checked(offset(line, end)?)?;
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
