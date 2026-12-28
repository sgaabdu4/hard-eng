//! The tests that a run of a part still needs, so that it shows the least part of each package that its tests run.

use std::collections::{BTreeMap, BTreeSet};

type Names = BTreeSet<String>;

/// A package whose tests ran too few of its lines so far.
#[derive(Debug)]
pub(crate) struct Short {
    /// The lines that are missing to the floor.
    pub(crate) missing: usize,
    /// Each file with the lines that no test ran.
    pub(crate) files: BTreeMap<String, usize>,
}

/// A test runs only some lines of the files that it loads.
const SPARE: usize = 3;
/// After these rounds all other tests run.
const ROUNDS: usize = 2;

/// The next tests, of which each one loads the most lines that no other one of them loads.
pub(crate) fn next(
    round: usize,
    left: &Names,
    short: &[Short],
    loads: impl FnOnce(&Names) -> Option<BTreeMap<String, Names>>,
) -> Names {
    if round >= ROUNDS {
        return left.clone();
    }
    let Some(loads) = loads(left) else {
        return left.clone();
    };
    let mut found = Names::new();
    for package in short {
        let mut open = package.files.clone();
        let mut wanted = package.missing * SPARE;
        let count = |open: &BTreeMap<String, usize>, test: &String| -> usize {
            let files = loads.get(test).into_iter().flatten();
            files.filter_map(|file| open.get(file)).sum()
        };
        for test in &found {
            wanted = wanted.saturating_sub(count(&open, test));
            open.retain(|file, _| loads.get(test).is_none_or(|files| !files.contains(file)));
        }
        while wanted > 0 {
            let tests = left.iter().filter(|test| !found.contains(*test));
            let best = tests
                .map(|test| (count(&open, test), test))
                .max_by_key(|(lines, _)| *lines);
            let Some((lines @ 1.., test)) = best else {
                // No other file helps, so only more tests of the same files can.
                return left.clone();
            };
            wanted = wanted.saturating_sub(lines);
            open.retain(|file, _| loads.get(test).is_none_or(|files| !files.contains(file)));
            found.insert(test.clone());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Names, Short, next};
    use std::collections::BTreeMap;

    fn names(all: &[&str]) -> Names {
        all.iter().map(|one| (*one).to_owned()).collect()
    }

    #[test]
    fn the_tests_that_load_the_most_open_lines_come_first_and_all_come_in_the_end() {
        let left = names(&["a", "b", "c", "d"]);
        let loads = |_: &Names| {
            Some(BTreeMap::from([
                ("a".to_owned(), names(&["one.ts"])),
                ("b".to_owned(), names(&["one.ts", "two.ts"])),
                ("c".to_owned(), names(&["three.ts"])),
            ]))
        };
        let files = [("one.ts", 10), ("two.ts", 20), ("three.ts", 5)];
        let short = |missing| {
            let files = files.map(|(file, lines)| (file.to_owned(), lines)).into();
            [Short { missing, files }]
        };
        assert_eq!(next(0, &left, &short(10), loads), names(&["b"]));
        assert_eq!(next(1, &left, &short(11), loads), names(&["b", "c"]));
        assert_eq!(next(1, &left, &short(12), loads), left);
        assert_eq!(next(2, &left, &short(1), loads), left);
        assert_eq!(next(0, &left, &short(1), |_| None), left);
    }
}
