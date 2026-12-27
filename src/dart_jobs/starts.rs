//! In which starts the tests of one Flutter package run. The tests that reach the changed lines run first, with coverage,
//! each file in a process of its own. All others share one process, and a file that does not pass there runs again by itself.

use super::reach::Near;
use super::uses::Names;
use crate::dart_test::together;
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::Path;

/// For fewer files the one big compile takes longer than it saves.
const FEWEST: usize = 12;
/// How many more tests of each file with an open line run in each round. After the last one all of them run.
const ROUNDS: [usize; 2] = [6, 24];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// Each file in a process of its own, with coverage.
    Measured,
    /// All files in one process, with no coverage.
    Together,
    /// Each file in a process of its own, with no coverage.
    Again,
}

pub(super) struct Next {
    pub(super) tests: BTreeSet<String>,
    pub(super) way: Way,
}

pub(super) struct Package<'a> {
    pub(super) root: &'a Path,
    pub(super) folder: &'a str,
    pub(super) all: &'a BTreeSet<String>,
    pub(super) packages: &'a BTreeSet<String>,
    pub(super) names: &'a Names,
}

impl<'a> Package<'a> {
    fn near(&self) -> Option<Near<'a>> {
        let tests = (self.folder, self.all);
        Near::of(self.root, self.packages, self.names, tests)
    }
}

pub(super) struct Plan<'a> {
    package: Package<'a>,
    /// The tests that can share a process. With none, all tests run in one start.
    joined: BTreeSet<String>,
    near: OnceCell<Option<Near<'a>>>,
    round: usize,
    /// The tests that have a result which counts.
    ended: BTreeSet<String>,
    measured: BTreeSet<String>,
}

impl<'a> Plan<'a> {
    pub(super) fn new(package: Package<'a>, can_join: bool) -> Self {
        let near = OnceCell::new();
        let mut joined = BTreeSet::new();
        if can_join
            && package.all.len() >= FEWEST
            && let Some(near) = near.get_or_init(|| package.near())
        {
            joined = together::joinable(package.all);
            for file in near.changing_the_process(package.root) {
                joined.remove(file);
            }
            if joined.len() < FEWEST {
                joined.clear();
            }
        }
        Self {
            package,
            joined,
            near,
            round: 0,
            ended: BTreeSet::new(),
            measured: BTreeSet::new(),
        }
    }

    /// Files that gave no result which counts are never joined again.
    pub(super) fn ran(&mut self, next: &Next, aside: &BTreeSet<String>) {
        let ended = next.tests.difference(aside);
        self.ended.extend(ended.cloned());
        match next.way {
            Way::Measured => self.measured.extend(next.tests.iter().cloned()),
            Way::Together => self.joined.clear(),
            Way::Again => {}
        }
    }

    /// `open` holds the changed files with a line that no measured test reaches yet.
    pub(super) fn next(&mut self, open: &BTreeSet<String>) -> Option<Next> {
        let all = self.package.all;
        let measured = |tests| Next {
            tests,
            way: Way::Measured,
        };
        if self.ended.is_empty() && self.joined.is_empty() {
            return Some(measured(all.clone()));
        }
        let mut tests = self.reaching(open);
        let rest: BTreeSet<String> = all.difference(&self.ended).cloned().collect();
        let joined: BTreeSet<String> = rest.intersection(&self.joined).cloned().collect();
        if !tests.is_empty() {
            if !joined.is_empty() {
                // They need a process of their own anyway, so they save a start of their own.
                tests.extend(rest.difference(&joined).cloned());
            }
            return Some(measured(tests));
        }
        if joined.len() >= FEWEST {
            return Some(Next {
                tests: joined,
                way: Way::Together,
            });
        }
        (!rest.is_empty()).then_some(Next {
            tests: rest,
            way: Way::Again,
        })
    }

    /// The start of other tests that can run at the same time as this one. Its results count whatever this one says.
    pub(super) fn beside(&self, next: &Next) -> Option<Next> {
        let rest = self.package.all.difference(&self.ended);
        let rest = rest.filter(|test| !next.tests.contains(*test));
        let (tests, way): (BTreeSet<String>, Way) = match next.way {
            Way::Measured => {
                let joined = rest.filter(|test| self.joined.contains(*test));
                (joined.cloned().collect(), Way::Together)
            }
            Way::Together => (rest.cloned().collect(), Way::Again),
            Way::Again => return None,
        };
        let fewest = if way == Way::Together { FEWEST } else { 1 };
        (tests.len() >= fewest).then_some(Next { tests, way })
    }

    fn reaching(&mut self, open: &BTreeSet<String>) -> BTreeSet<String> {
        if open.is_empty() || self.package.all.is_subset(&self.measured) {
            return BTreeSet::new();
        }
        let more = ROUNDS.get(self.round).copied().unwrap_or(usize::MAX);
        self.round += 1;
        let all = self.package.all;
        let near = self.near.get_or_init(|| self.package.near());
        let is_new = |test: &&&String| !self.measured.contains(**test);
        let Some(near) = near else {
            return all.iter().filter(|test| is_new(&test)).cloned().collect();
        };
        let nearest = |file: &String| {
            let tests = near.loading(file);
            let tests = tests.into_iter().filter(|test| is_new(&test));
            tests.take(more).cloned().collect::<Vec<_>>()
        };
        open.iter().flat_map(nearest).collect()
    }
}
