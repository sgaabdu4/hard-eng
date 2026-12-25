//! The release that ends an advisory for one installed version, from the ranges of the advisory.
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) type Events = [BTreeMap<String, Value>];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
}

/// How the versions of a registry follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    Semver,
    Python,
}

/// A release comes after each version before it, and the build metadata after `+` has no order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Version {
    /// With no zero at the end, because `1.0` and `1.0.0` are one version of Python.
    numbers: Vec<u64>,
    is_release: bool,
    /// What tells two versions with these numbers apart.
    before: Vec<Part>,
}

impl Version {
    fn read(order: Order, text: &str) -> Option<Version> {
        let text = text.split('+').next().unwrap_or(text);
        // In an advisory this is the lowest of all versions.
        if text == "0" {
            return Some(Version {
                numbers: Vec::new(),
                is_release: false,
                before: Vec::new(),
            });
        }
        match order {
            Order::Semver => Version::semver(text),
            Order::Python => Version::python(text),
        }
    }

    /// The forms of PEP 440 with one word behind the numbers.
    fn python(text: &str) -> Option<Version> {
        let text = text.to_lowercase();
        let is_word = |one: char| !one.is_ascii_digit() && one != '.';
        let end = text.find(is_word).unwrap_or(text.len());
        let (numbers, rest) = text.split_at_checked(end)?;
        let numbers = numbers.trim_end_matches('.').split('.');
        let numbers = trimmed(
            numbers
                .map(|part| part.parse().ok())
                .collect::<Option<_>>()?,
        );
        let rest = rest.trim_start_matches(['-', '_', '.']);
        if rest.is_empty() {
            return Some(Version {
                numbers,
                is_release: true,
                before: Vec::new(),
            });
        }
        let at = rest.find(|one: char| !one.is_ascii_lowercase());
        let (word, count) = rest.split_at_checked(at.unwrap_or(rest.len()))?;
        let count = count.trim_start_matches(['-', '_', '.']);
        let count = if count.is_empty() {
            0
        } else {
            count.parse().ok()?
        };
        let rank = match word {
            "dev" => 0,
            "a" | "alpha" => 1,
            "b" | "beta" => 2,
            "c" | "rc" | "pre" | "preview" => 3,
            // It comes after the release.
            "post" | "rev" | "r" => 4,
            _ => return None,
        };
        Some(Version {
            numbers,
            is_release: rank == 4,
            before: vec![Part::Number(rank), Part::Number(count)],
        })
    }

    fn semver(text: &str) -> Option<Version> {
        let (numbers, before) = match text.split_once('-') {
            Some((numbers, before)) => (numbers, Some(before)),
            None => (text, None),
        };
        let mut parts = numbers.split('.').map(|part| part.parse().ok());
        let numbers = [parts.next()??, parts.next()??, parts.next()??];
        if parts.next().is_some() {
            return None;
        }
        let part = |part: &str| {
            part.parse()
                .map_or_else(|_| Part::Word(part.to_owned()), Part::Number)
        };
        Some(Version {
            numbers: trimmed(numbers.to_vec()),
            is_release: before.is_none(),
            before: before.map_or_else(Vec::new, |all| all.split('.').map(part).collect()),
        })
    }
}

fn trimmed(mut numbers: Vec<u64>) -> Vec<u64> {
    while numbers.last() == Some(&0) {
        numbers.pop();
    }
    numbers
}

/// What a range says at one version. At the same version a fault that starts again comes after the
/// fix, and the last faulty version is faulty itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Event {
    Fixed,
    Introduced,
    LastAffected,
}

struct Range {
    events: Vec<(Version, Event, String)>,
}

impl Range {
    fn read(order: Order, events: &Events) -> Option<Range> {
        let mut read = Vec::new();
        for (kind, text) in events.iter().flatten() {
            let kind = match kind.as_str() {
                "introduced" => Event::Introduced,
                "fixed" => Event::Fixed,
                "last_affected" => Event::LastAffected,
                _ => return None,
            };
            let text = text.as_str()?;
            read.push((Version::read(order, text)?, kind, text.to_owned()));
        }
        read.sort();
        Some(Range { events: read })
    }

    fn holds(&self, version: &Version) -> bool {
        let is_past = |(at, kind, _): &&(Version, Event, String)| {
            at < version || at == version && *kind != Event::LastAffected
        };
        let last = self.events.iter().take_while(is_past).last();
        last.is_some_and(|(_, kind, _)| *kind == Event::Introduced)
    }
}

/// The first `fixed` release after the installed one that no range holds and that the advisory does
/// not list as faulty. `None` also when a range or a version cannot be read: a wrong release would
/// send the reader to a faulty one.
pub(crate) fn release(
    order: Order,
    installed: &str,
    ranges: &[&Events],
    faulty: &[&str],
) -> Option<String> {
    let ranges: Vec<Range> = ranges
        .iter()
        .map(|events| Range::read(order, events))
        .collect::<Option<_>>()?;
    let installed = Version::read(order, installed)?;
    let is_held = |version: &Version| ranges.iter().any(|range| range.holds(version));
    if !is_held(&installed) {
        return None;
    }
    let events = ranges.iter().flat_map(|range| &range.events);
    let fixed = events.filter(|(at, kind, text)| {
        *kind == Event::Fixed && *at > installed && !is_held(at) && !faulty.contains(&text.as_str())
    });
    fixed.min().map(|(_, _, text)| text.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(events: &str) -> Vec<BTreeMap<String, Value>> {
        let event = |text: &str| {
            let (kind, at) = text.split_once(' ').unwrap_or((text, ""));
            BTreeMap::from([(kind.to_owned(), Value::from(at))])
        };
        events.split(", ").map(event).collect()
    }

    #[test]
    fn a_release_that_the_advisory_lists_as_faulty_is_not_named() {
        let events = range("introduced 0, fixed 1.5.0, introduced 1.5.1, fixed 1.6.0");
        let release = |faulty: &[&str]| release(Order::Semver, "1.0.0", &[&events], faulty);
        assert_eq!(release(&["1.0.0"]).as_deref(), Some("1.5.0"));
        assert_eq!(release(&["1.5.0"]).as_deref(), Some("1.6.0"));
        assert_eq!(release(&["1.5.0", "1.6.0"]), None);
    }

    #[test]
    fn versions_of_python_are_read_in_their_own_order() {
        for (installed, events, wanted) in [
            ("2.4.1", "introduced 0, fixed 2.11", Some("2.11")),
            ("4.2", "introduced 4.2, fixed 4.2.1.1", Some("4.2.1.1")),
            ("3.0rc1", "introduced 0, fixed 3.0", Some("3.0")),
            ("3.0.dev4", "introduced 0, fixed 3.0a1", Some("3.0a1")),
            ("3.0", "introduced 0, fixed 3.0.post1", Some("3.0.post1")),
            ("1.0.0", "introduced 0, fixed 1.0", None),
            ("1.0", "introduced 0, fixed 1.0.unknown3", None),
            ("1!1.0", "introduced 0, fixed 2.0", None),
        ] {
            let found = release(Order::Python, installed, &[&range(events)], &[]);
            assert_eq!(found.as_deref(), wanted, "{installed} {events}");
        }
    }

    #[test]
    fn the_release_is_the_end_of_the_range_that_holds_the_version() {
        for (installed, ranges, wanted) in [
            (
                "1.2.0",
                &["introduced 0, fixed 0.2.1", "introduced 1.0.0, fixed 1.2.3"][..],
                Some("1.2.3"),
            ),
            (
                "0.2.0",
                &["introduced 1.0.0, fixed 1.2.6", "introduced 0, fixed 0.2.4"],
                Some("0.2.4"),
            ),
            ("1.9.0", &["introduced 0, fixed 1.10.0"], Some("1.10.0")),
            (
                "2.5.0",
                &["introduced 0, fixed 1.1.0, introduced 2.0.0, fixed 2.6.0"],
                Some("2.6.0"),
            ),
            (
                "2.0.0-rc.2",
                &["introduced 0, fixed 2.0.0-rc.10"],
                Some("2.0.0-rc.10"),
            ),
            ("2.0.0-rc.2", &["introduced 0, fixed 2.0.0"], Some("2.0.0")),
            ("0.0.0-a", &["introduced 0, fixed 1.0.0"], Some("1.0.0")),
            (
                "1.0.0+build",
                &["introduced 1.0.0, fixed 1.0.1"],
                Some("1.0.1"),
            ),
            // Two ranges hold it: only the later end repairs both.
            (
                "1.0.0",
                &["introduced 0, fixed 1.1.0", "introduced 0, fixed 1.10.0"],
                Some("1.10.0"),
            ),
            // The end of one range lies in another one, or the fault starts again there.
            (
                "1.0.0",
                &["introduced 0, fixed 1.5.0", "introduced 1.5.0, fixed 2.0.0"],
                Some("2.0.0"),
            ),
            (
                "1.0.0",
                &["introduced 0, fixed 1.5.0", "introduced 1.2.0, fixed 2.0.0"],
                Some("2.0.0"),
            ),
            (
                "1.0.0",
                &["introduced 0, fixed 1.5.0, introduced 1.5.0, fixed 1.7.0"],
                Some("1.7.0"),
            ),
            (
                "1.0.0",
                &["introduced 0, fixed 1.5.0", "introduced 1.4.0"],
                None,
            ),
            (
                "1.0.0",
                &[
                    "introduced 0, last_affected 1.3.0",
                    "introduced 0, fixed 1.5.0",
                ],
                Some("1.5.0"),
            ),
            (
                "1.4.0",
                &[
                    "introduced 0, last_affected 1.3.0",
                    "introduced 0, fixed 1.5.0",
                ],
                Some("1.5.0"),
            ),
            (
                "1.0.0",
                &[
                    "introduced 0, fixed 1.5.0",
                    "introduced 1.4.0, last_affected 1.5.0",
                ],
                None,
            ),
            // One range that holds it has no end.
            (
                "0.1.1",
                &["introduced 3.3.6, fixed 4.0.0", "introduced 0"],
                None,
            ),
            (
                "1.0.0",
                &["introduced 0, fixed 1.1.0", "introduced 0"],
                None,
            ),
            ("1.0.0", &["introduced 0, last_affected 1.3.0"], None),
            ("1.0.0", &["introduced 0, fixed 1.0.0"], None),
            ("1.0.0", &["introduced 0, fixed next"], None),
            ("next", &["introduced 0, fixed 1.0.0"], None),
            ("1.0.0", &[], None),
        ] {
            let all: Vec<_> = ranges.iter().map(|events| range(events)).collect();
            let all: Vec<&Events> = all.iter().map(Vec::as_slice).collect();
            assert_eq!(
                release(Order::Semver, installed, &all, &[]).as_deref(),
                wanted,
                "{installed} {ranges:?}"
            );
        }
    }
}
