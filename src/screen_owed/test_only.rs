//! The files that no page and no server loads: those that only tests and the settings of a test runner import, and the notes of this program.

use super::{Paths, Read, SCRIPTS, Tree, has};
use crate::git;
use crate::graph::stem;
use crate::verify::is_test_file;
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

const RUNNERS: &str = "playwright playwright-ct vitest jest cypress";
/// A script that starts from one of these is a test, whatever its name is.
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

fn is_own_note(name: &str) -> bool {
    name == "criteria.json" || name.starts_with("hard-eng.") && name.ends_with(".json")
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn ending_of(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, ending)| ending)
}

fn is_test(source: &str) -> bool {
    TEST_LIBRARIES.iter().any(|library| {
        ['"', '\'']
            .iter()
            .any(|quote| source.contains(&format!("{quote}{library}{quote}")))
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
    /// Whether nothing but tests uses the file, read from what imports it. A script that nothing imports is not known.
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

    fn only_tests(&self, file: &str) -> bool {
        let mut seen = Paths::from([file.to_owned()]);
        let mut pending = vec![file.to_owned()];
        let mut is_tested = false;
        while let Some(target) = pending.pop() {
            let is_library_user = || self.texts().get(&target).is_some_and(|text| is_test(text));
            if is_test_file(&target) || is_runner(name_of(&target)) || is_library_user() {
                is_tested = true;
                continue;
            }
            if !has(SCRIPTS, ending_of(&target)) || self.is_named_by_a_package(&target) {
                return false;
            }
            let users = self.users_of(&target);
            if users.is_empty() {
                if !self.starts_tests(&target) {
                    return false;
                }
                is_tested = true;
            }
            for user in users {
                if seen.insert(user.clone()) {
                    pending.push(user);
                }
            }
        }
        is_tested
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
        self.texts()
            .iter()
            .any(|(file, text)| name_of(file) == "package.json" && text.contains(name))
    }

    /// Whether the script, or one that it imports, takes from a test library.
    fn starts_tests(&self, file: &str) -> bool {
        let mut seen = Paths::from([file.to_owned()]);
        let mut pending = vec![file.to_owned()];
        while let Some(one) = pending.pop() {
            let read = self.known(&one);
            if is_test(&read.source) {
                return true;
            }
            let new = read
                .found
                .iter()
                .filter(|next| seen.insert((*next).clone()));
            pending.extend(new.cloned());
        }
        false
    }
}
