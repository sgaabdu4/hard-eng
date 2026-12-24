//! The lowest Python 3 that a project names. Ruff and Pyrefly each take one version and know only some, so no range of a project reaches them.

/// The versions of Python 3 that both pinned programs take.
const KNOWN: (u32, u32) = (7, 15);

/// The version of a `requires-python` or Poetry text, `None` when it names no lowest one.
pub(super) fn of_range(asked: &str) -> Result<Option<u32>, String> {
    let unknown = || format!("the Python version {asked} names no version of Python 3");
    let ways = asked.split('|').filter(|way| !way.trim().is_empty());
    let mut found = Vec::new();
    for way in ways {
        found.extend(of_way(way).ok_or_else(unknown)?);
    }
    // A way without a lowest version takes each one, so it is the lowest of all.
    match found.iter().min() {
        Some(least) => Ok(least.map(known)),
        None => Err(unknown()),
    }
}

/// The version of a Ruff target such as `py39`.
pub(super) fn of_target(target: &str) -> Result<Option<u32>, String> {
    let minor = target
        .strip_prefix("py3")
        .and_then(|rest| rest.parse().ok());
    minor
        .map(|minor| Some(known(minor)))
        .ok_or_else(|| format!("target-version {target} names no Python 3"))
}

fn known(minor: u32) -> u32 {
    minor.clamp(KNOWN.0, KNOWN.1)
}

/// What one way of a range asks for: no text of a version, only Python 2, or a lowest Python 3.
type Way = Option<Option<Option<u32>>>;

/// All parts of a way count together, so the highest of its lowest versions wins.
fn of_way(way: &str) -> Way {
    let mut least = None;
    let mut rest = way.trim_start();
    while !rest.is_empty() {
        let (sign, after) = cut(rest, |c| "<>=!~^".contains(c));
        let (number, after) = cut(after.trim_start(), |c| {
            c.is_ascii_alphanumeric() || ".*+-".contains(c)
        });
        rest = after.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
        let mut parts = number.split('.');
        let major = parts.next()?;
        if major == "*" {
            continue;
        }
        let major: u32 = major.parse().ok()?;
        let minor = parts.next().unwrap_or("0");
        let minor = cut(minor, |c| c.is_ascii_digit()).0.parse().unwrap_or(0);
        match sign {
            "!=" => {}
            "<" if (major, minor) <= (3, 0) => return Some(None),
            "<=" if major < 3 => return Some(None),
            "<" | "<=" => {}
            ">" | ">=" if major < 3 => least = least.max(Some(0)),
            ">" | ">=" | "=" | "==" | "===" | "~=" | "~" | "^" | "" if major == 3 => {
                least = least.max(Some(minor));
            }
            "=" | "==" | "===" | "~=" | "~" | "^" | "" if major < 3 => return Some(None),
            _ => return None,
        }
    }
    Some(Some(least))
}

fn cut(text: &str, is_in: impl Fn(char) -> bool) -> (&str, &str) {
    let end = text.find(|c| !is_in(c)).unwrap_or(text.len());
    text.split_at_checked(end).unwrap_or((text, ""))
}
