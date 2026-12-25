//! The text of an address as far as its file shows it, and where such a text leads.

use super::address::Address;
use url::Host;

/// The values that one `+` chain or one template can be.
const CHOICES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Seg {
    Text(String),
    /// A part that the text does not show.
    Unknown,
    Setting(String),
    /// The address of the page that runs the code.
    Page,
}

pub(super) type Text = Vec<Seg>;

/// The text that a raw piece of a string or a template stands for. `None`: an escape is not read.
pub(super) fn decoded(raw: &str) -> Option<String> {
    let mut found = String::new();
    let mut rest = raw.chars();
    while let Some(one) = rest.next() {
        if one != '\\' {
            found.push(one);
            continue;
        }
        let code = |digits: &str| char::from_u32(u32::from_str_radix(digits, 16).ok()?);
        let take = |rest: &mut std::str::Chars<'_>, count| {
            let digits: String = rest.by_ref().take(count).collect();
            (digits.len() == count && digits.bytes().all(|one| one.is_ascii_hexdigit()))
                .then_some(digits)
        };
        match rest.next()? {
            'n' => found.push('\n'),
            't' => found.push('\t'),
            'r' => found.push('\r'),
            'b' => found.push('\u{8}'),
            'f' => found.push('\u{c}'),
            'v' => found.push('\u{b}'),
            '0' if !rest
                .clone()
                .next()
                .is_some_and(|next| next.is_ascii_digit()) =>
            {
                found.push('\0');
            }
            '0'..='9' => return None,
            'x' => found.push(code(&take(&mut rest, 2)?)?),
            'u' if rest.clone().next() == Some('{') => {
                rest.next();
                let digits: String = rest.by_ref().take_while(|one| *one != '}').collect();
                found.push(code(&digits)?);
            }
            'u' => found.push(code(&take(&mut rest, 4)?)?),
            '\r' => {
                if rest.clone().next() == Some('\n') {
                    rest.next();
                }
            }
            '\n' | '\u{2028}' | '\u{2029}' => {}
            other => found.push(other),
        }
    }
    Some(found)
}

pub(super) fn is_end(one: char) -> bool {
    matches!(one, '/' | '?' | '#' | '\\')
}

/// What follows the scheme of a whole or a protocol-relative address. A `://` in a path or a query is none.
fn after_scheme(text: &str) -> Option<(&str, &str)> {
    let whole = || {
        text.split_once("://")
            .filter(|(scheme, _)| !scheme.contains(is_end))
    };
    text.strip_prefix("//")
        .map(|after| ("https", after))
        .or_else(whole)
}

/// A text that a later part can complete to a scheme and a host.
fn is_scheme_start(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    ["http://", "https://", "ws://", "wss://"]
        .iter()
        .any(|scheme| text.len() > 1 && scheme.starts_with(&text))
}

/// Whether what follows can no longer change where the text leads.
fn is_settled(text: &[Seg]) -> bool {
    let Some(Seg::Text(first)) = text.first() else {
        return !text.is_empty();
    };
    match after_scheme(first) {
        Some((_, after)) => text
            .iter()
            .skip(1)
            .fold(after.contains(is_end), |found, seg| {
                found || matches!(seg, Seg::Text(more) if more.contains(is_end))
            }),
        None => first.contains(is_end) && !is_scheme_start(first),
    }
}

fn push(text: &mut Text, seg: &Seg) {
    match (text.last_mut(), seg) {
        (_, Seg::Text(more)) if more.is_empty() => {}
        (Some(Seg::Text(last)), Seg::Text(more)) => last.push_str(more),
        _ => text.push(seg.clone()),
    }
}

fn size(text: &[Seg]) -> usize {
    let bytes = |seg: &Seg| match seg {
        Seg::Text(text) | Seg::Setting(text) => text.len(),
        Seg::Unknown | Seg::Page => 1,
    };
    text.iter().map(bytes).sum()
}

/// Each of the first texts with each of the next ones after it, and what that cost.
pub(super) fn join(first: Vec<Text>, next: &[Text], long: usize) -> (Vec<Text>, usize) {
    let open = first.iter().filter(|text| !is_settled(text)).count();
    let is_too_many = open.saturating_mul(next.len()) > CHOICES;
    let unread = [vec![Seg::Unknown]];
    let next = if is_too_many { &unread } else { next };
    let mut found = Vec::new();
    let mut cost = 0;
    for start in first {
        if is_settled(&start) {
            found.push(start);
            continue;
        }
        for end in next {
            let mut text = start.clone();
            for seg in end {
                push(&mut text, seg);
            }
            let bytes = size(&text);
            cost += 1 + bytes / 16;
            // A longer text is not kept, and its end counts as not shown.
            if bytes > long {
                text = start.clone();
                push(&mut text, &Seg::Unknown);
            }
            found.push(text);
        }
    }
    (found, cost)
}

fn parts_address() -> Address {
    Address::Outside("an address built from parts".into())
}

fn is_host_char(one: char) -> bool {
    one.is_ascii_alphanumeric() || matches!(one, '.' | '-' | '_')
}

/// The host of a name that holds only host characters.
pub(super) fn of_host(name: &str) -> Option<Address> {
    let inside = name
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    let is_plain = match inside {
        Some(inside) => inside
            .chars()
            .all(|one| one.is_ascii_hexdigit() || matches!(one, ':' | '.')),
        None => name.chars().all(is_host_char),
    };
    if !is_plain || name.is_empty() {
        return None;
    }
    let is_own = match Host::parse(name).ok()? {
        Host::Ipv4(ip) => ip.is_loopback() || ip.is_unspecified(),
        Host::Ipv6(ip) => ip.is_loopback() || ip.is_unspecified(),
        // A name with no dot is a service beside the app, such as one of a compose file.
        Host::Domain(name) => !name.contains('.') || name.ends_with(".localhost"),
    };
    Some(if is_own {
        Address::Own
    } else {
        Address::Outside(name.to_ascii_lowercase())
    })
}

/// The host and the port of an authority with no user part.
pub(super) fn split_port(host: &str) -> (&str, &str) {
    let end = match host.strip_prefix('[') {
        Some(inside) => inside.find(']').map(|at| at + 2),
        // An IPv6 address of this machine that a constant holds without its brackets.
        None if host == "::1" || host.starts_with("::1:") => Some(3),
        None => host.find(':'),
    };
    host.split_at_checked(end.unwrap_or(host.len()))
        .unwrap_or((host, ""))
}

/// A part that is not shown, in an authority.
const HIDDEN: char = '\0';

/// The host is named only when it is read to its end and nothing after it can make it a user part.
fn authority(after: &str, rest: &[Seg]) -> Address {
    let mut found = String::new();
    let mut settings = Vec::new();
    let first = Seg::Text(after.to_owned());
    for seg in std::iter::once(&first).chain(rest) {
        match seg {
            Seg::Text(text) => {
                if let Some((before, _)) = text.split_once(is_end) {
                    found.push_str(before);
                    break;
                }
                found.push_str(text);
            }
            Seg::Setting(name) => {
                settings.push((found.len(), name));
                found.push(HIDDEN);
            }
            Seg::Unknown | Seg::Page => found.push(HIDDEN),
        }
    }
    let from = found.rfind('@').map_or(0, |at| at + 1);
    let host = found.get(from..).unwrap_or_default();
    let (name, port) = split_port(host);
    let digits = port.strip_prefix(':');
    let is_port = port.is_empty()
        || digits.is_some_and(|digits| {
            !digits.is_empty() && digits.bytes().all(|one| one.is_ascii_digit())
        });
    // This machine is never printed, so a port that is not shown does not matter.
    let is_hidden_port = digits.is_some_and(|digits| {
        digits
            .chars()
            .all(|one| one.is_ascii_digit() || one == HIDDEN)
    });
    let bare = if name == "::1" { "[::1]" } else { name };
    match of_host(bare) {
        Some(Address::Own) if port.is_empty() || is_hidden_port => return Address::Own,
        Some(Address::Outside(name)) if is_port => return Address::Outside(name),
        _ => {}
    }
    let within = from..from + name.len();
    let setting = settings.iter().find(|(at, _)| within.contains(at));
    match setting {
        Some((_, name)) if is_port || is_hidden_port => Address::Outside(format!("setting {name}")),
        _ => parts_address(),
    }
}

/// Where one text leads.
pub(super) fn classify(text: &[Seg]) -> Address {
    let Some((first, rest)) = text.split_first() else {
        return Address::Path;
    };
    let lead = match first {
        Seg::Text(lead) => lead,
        Seg::Setting(name) => return Address::Outside(format!("setting {name}")),
        Seg::Unknown => return Address::Unread,
        Seg::Page => return Address::Path,
    };
    let Some((scheme, after)) = after_scheme(lead) else {
        let has_later_scheme = rest
            .iter()
            .any(|seg| matches!(seg, Seg::Text(text) if text.contains("://")));
        let is_unread = !rest.is_empty()
            && (is_scheme_start(lead) || !lead.contains(is_end) && has_later_scheme);
        return if is_unread {
            Address::Unread
        } else {
            Address::Path
        };
    };
    if !["http", "https", "ws", "wss"]
        .iter()
        .any(|one| scheme.eq_ignore_ascii_case(one))
    {
        return Address::Unread;
    }
    // Slashes before the host are passed over, as in a browser.
    let after = after.trim_start_matches(['/', '\\']);
    if after.is_empty() && rest.is_empty() {
        return Address::Unread;
    }
    authority(after, rest)
}
