//! The release that ends an advisory for one installed version, from the ranges of the advisory.
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) type Events = [BTreeMap<String, Value>];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
}

/// A version in the order of semver. A release comes after each version before it, and the build
/// metadata after `+` has no order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Version {
    numbers: [u64; 3],
    is_release: bool,
    before: Vec<Part>,
}

impl Version {
    fn read(text: &str) -> Option<Version> {
        let text = text.split('+').next().unwrap_or(text);
        // In an advisory this is the lowest of all versions.
        if text == "0" {
            return Some(Version {
                numbers: [0; 3],
                is_release: false,
                before: Vec::new(),
            });
        }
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
            numbers,
            is_release: before.is_none(),
            before: before.map_or_else(Vec::new, |all| all.split('.').map(part).collect()),
        })
    }
}

/// `None` when a range that holds the version names no release that ends it, or when a version
/// cannot be read: a wrong release would send the reader to a faulty one.
pub(crate) fn release(installed: &str, ranges: &[&Events]) -> Option<String> {
    let installed = Version::read(installed)?;
    let mut last: Option<(Version, String)> = None;
    for events in ranges {
        let mut starts = Vec::new();
        let mut ends = Vec::new();
        for (kind, text) in events.iter().flatten() {
            let text = text.as_str()?;
            let at = Version::read(text)?;
            match kind.as_str() {
                "introduced" => starts.push(at),
                "fixed" => ends.push((at, text.to_owned())),
                _ => return None,
            }
        }
        let Some(start) = starts.into_iter().filter(|at| *at <= installed).max() else {
            continue;
        };
        // The range ended before this version.
        if ends.iter().any(|(at, _)| start < *at && *at <= installed) {
            continue;
        }
        let end = ends.into_iter().filter(|(at, _)| *at > installed).min()?;
        last = last.max(Some(end));
    }
    last.map(|(_, text)| text)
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
                release(installed, &all).as_deref(),
                wanted,
                "{installed} {ranges:?}"
            );
        }
    }
}
