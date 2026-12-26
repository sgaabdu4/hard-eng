//! The files that no page and no server loads: tests with their helpers and the settings of their runner, and the notes of this program.
//! A test beside a file proves nothing: a real part with a test has the same shape when its user cannot be seen.

use super::{Pages, Paths, Read, SCRIPTS, Tree, has};
use crate::browser_helpers::lies_with_tests;
use crate::git;
use crate::graph::stem;
use crate::verify::is_test_file;
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

const RUNNERS: &str = "playwright playwright-ct vitest jest cypress";
/// A script that takes from one of these belongs to the tests, whatever its name is.
const TEST_LIBRARIES: [&str; 6] = [
    "@playwright/test",
    "@playwright/experimental-ct-react",
    "vitest",
    "@jest/globals",
    "bun:test",
    "node:test",
];
/// Files that can import a script.
const IMPORTING: &str = "ts tsx js jsx mts cts mjs cjs vue svelte astro html htm mdx";

/// The settings of a test runner. No name of an app starts them.
fn is_runner(name: &str) -> bool {
    let mut parts = name.split('.');
    parts.next().is_some_and(|first| has(RUNNERS, first)) && parts.next() == Some("config")
}

/// A runner starts these, and no other code does.
fn is_start(path: &str) -> bool {
    is_test_file(path) || is_runner(name_of(path))
}

fn is_own_note(name: &str) -> bool {
    name == "criteria.json" || name.starts_with("hard-eng.") && name.ends_with(".json")
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn ending_of(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, ending)| ending)
}

fn takes_from_a_test_library(source: &str) -> bool {
    TEST_LIBRARIES.iter().any(|library| {
        ['"', '\'']
            .iter()
            .any(|quote| source.contains(&format!("from {quote}{library}{quote}")))
    })
}

/// What was read of the project to tell the files of its tests, each file one time.
#[derive(Default)]
pub(super) struct Seen {
    apart: RefCell<BTreeMap<String, bool>>,
    /// Each file that can import a script, and each manifest.
    texts: OnceCell<BTreeMap<String, String>>,
    reads: RefCell<BTreeMap<String, Rc<Read>>>,
}

impl Tree<'_> {
    /// Whether the file belongs to the tests and nothing else is seen to import it.
    /// A file that a page is seen to load counts before this is asked. One that this state no longer holds is loaded by nothing.
    pub(super) fn is_apart(&self, file: &str) -> bool {
        if let Some(known) = self.seen.apart.borrow().get(file) {
            return *known;
        }
        let answer = is_own_note(name_of(file))
            || !git::is_project_file(self.root, file)
            || self.only_tests(file);
        let mut apart = self.seen.apart.borrow_mut();
        apart.insert(file.to_owned(), answer);
        answer
    }

    /// The pages without the files that belong to the tests: scripts that only tests load, and data in their folders.
    pub(super) fn without_tests(&self, pages: &Pages) -> Pages {
        let is_part = |file: &&String| {
            let is_data = !has(SCRIPTS, ending_of(file));
            !self.is_apart(file) && !(is_data && lies_with_tests(file) == Some(true))
        };
        let entries = pages.entries.iter().map(|(route, files)| {
            let files = files.iter().filter(is_part).cloned().collect();
            (route.clone(), files)
        });
        Pages {
            entries: entries.collect(),
            wide: pages.wide.clone(),
        }
    }

    fn only_tests(&self, file: &str) -> bool {
        let mut seen = Paths::from([file.to_owned()]);
        let mut pending = vec![file.to_owned()];
        while let Some(target) = pending.pop() {
            if !self.is_of_tests(&target) || self.is_named_by_a_package(&target) {
                return false;
            }
            for user in self.users_of(&target) {
                if !is_start(&user) && seen.insert(user.clone()) {
                    pending.push(user);
                }
            }
        }
        true
    }

    /// Told by what the script is or by where it lies.
    fn is_of_tests(&self, file: &str) -> bool {
        let text = || self.texts().get(file);
        has(SCRIPTS, ending_of(file))
            && (is_start(file)
                || lies_with_tests(file) == Some(true)
                || text().is_some_and(|text| takes_from_a_test_library(text)))
    }

    fn texts(&self) -> &BTreeMap<String, String> {
        self.seen.texts.get_or_init(|| {
            let is_wanted =
                |file: &&String| has(IMPORTING, ending_of(file)) || name_of(file) == "package.json";
            let wanted = self.files.iter().filter(is_wanted);
            wanted
                .filter_map(|file| Some((file.clone(), git::project_text(self.root, file)?)))
                .collect()
        })
    }

    fn known(&self, file: &str) -> Rc<Read> {
        if let Some(read) = self.seen.reads.borrow().get(file) {
            return Rc::clone(read);
        }
        let read = Rc::new(self.read(file));
        let mut reads = self.seen.reads.borrow_mut();
        reads.insert(file.to_owned(), Rc::clone(&read));
        read
    }

    /// Each file that imports the target, or that names it and cannot be read whole.
    fn users_of(&self, target: &str) -> Vec<String> {
        let name = stem(target);
        let folder = target.rsplit('/').nth(1).unwrap_or_default();
        let imported = format!("/{name}");
        let is_user = |(file, text): &(&String, &String)| {
            let is_named = text.contains(&imported);
            if *file == target
                || name_of(file) == "package.json"
                || !is_named && !(name == "index" && text.contains(folder))
            {
                return false;
            }
            let read = self.known(file);
            read.found.contains(target) || is_named && read.is_unknown
        };
        let users = self.texts().iter().filter(is_user);
        users.map(|(file, _)| file.clone()).collect()
    }

    fn is_named_by_a_package(&self, target: &str) -> bool {
        let name = name_of(target);
        let mut texts = self.texts().iter();
        !is_start(target)
            && texts.any(|(file, text)| name_of(file) == "package.json" && text.contains(name))
    }
}
