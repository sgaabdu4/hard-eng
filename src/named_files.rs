//! The files of a project that name a changed file by its path, as a test does that reads or starts code of another language. No import tells of it.

use crate::covered::project_path;
use crate::git;
use crate::graph;
use std::collections::BTreeSet;
use std::path::Path;

/// Here a text ends that is known before the program runs.
const OPEN: [char; 5] = ['$', '{', '*', '?', '%'];
const WALKS: [&str; 9] = [
    "listSync(",
    ".list(",
    "Glob(",
    "glob(",
    "iterdir(",
    "walk(",
    "scandir(",
    "listdir(",
    "ls-files",
];
const STARTS: [&str; 4] = ["Process.", "subprocess", "os.system", "Popen"];
const MANIFESTS: [&str; 3] = ["package.json", "pubspec.yaml", "pyproject.toml"];

/// The files of one project, whose tests start in `folder`.
pub(crate) struct Readers<'a> {
    pub(crate) root: &'a Path,
    pub(crate) folder: &'a str,
    pub(crate) files: Vec<&'a String>,
}

struct Text<'a> {
    file: &'a String,
    text: String,
    /// It works out a folder above the project.
    is_above: bool,
}

fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn parts(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|part| !matches!(*part, "" | "."))
}

fn is_below(folder: &str, path: &str) -> bool {
    Path::new(path).starts_with(folder)
}

/// The path up to the first part that only the running program knows, without a start that it alone knows.
fn known(named: &str) -> &str {
    let named = if named.starts_with(OPEN) {
        named.split_once('/').map_or("", |(_, rest)| rest)
    } else {
        named
    };
    match named.find(OPEN) {
        Some(end) => folder_of(named.get(..end).unwrap_or_default()),
        None => named.trim_end_matches('/'),
    }
}

/// How many folders a Python file goes up from its own place.
fn steps_up(text: &str) -> usize {
    let each = |word: &str| text.matches(word).count();
    let listed = text.split(".parents[").skip(1).map(|rest| {
        let number = rest.split(']').next();
        number.and_then(|number| number.trim().parse::<usize>().ok())
    });
    let listed: usize = listed
        .map(|number| number.map_or(usize::MAX / 1024, |n| n + 1))
        .sum();
    each(".parent") - each(".parents") + each("dirname(") + listed
}

impl Readers<'_> {
    fn leads_above(&self, file: &str, text: &str) -> bool {
        if text.contains("rev-parse") {
            return true;
        }
        let is_dart = file.ends_with(".dart");
        if is_dart && !text.contains("dart:io") {
            return false;
        }
        let up = |named: &str| {
            let named = known(named);
            parts(named).any(|part| part == "..")
                && [self.folder, folder_of(file)].iter().any(|from| {
                    let place = project_path(from, named);
                    place.is_some_and(|place| place != self.folder && is_below(&place, self.folder))
                })
        };
        if graph::quoted(text).any(|(_, named)| up(named)) {
            return true;
        }
        if is_dart {
            return text.contains("current.parent") || text.contains("Platform.script");
        }
        let is_placed = text.contains("__file__") || text.contains("cwd(");
        let inside = file.strip_prefix(self.folder).unwrap_or(file);
        is_placed && steps_up(text) > parts(inside).count()
    }

    fn read<'b>(&self, file: &'b String) -> Option<Text<'b>> {
        let text = String::from_utf8(git::read_project_file(self.root, file)?).ok()?;
        Some(Text {
            is_above: self.leads_above(file, &text),
            file,
            text,
        })
    }

    /// The package of a file that a test starts, because the file can use all of it.
    fn package_of(&self, file: &str) -> String {
        let mut folder = folder_of(file);
        while !folder.is_empty() {
            let has = |name: &&str| self.root.join(folder).join(name).is_file();
            if MANIFESTS.iter().any(has) {
                return folder.to_owned();
            }
            folder = folder_of(folder);
        }
        folder_of(file).to_owned()
    }

    fn names(&self, one: &Text<'_>, path: &str, is_above: bool) -> bool {
        // What the path adds to the last folder that it shares with the project.
        let shared = parts(self.folder).zip(parts(path));
        let shared = shared.take_while(|(own, other)| own == other).count();
        let added: Vec<&str> = parts(path).skip(shared).collect();
        let starts = STARTS.iter().any(|word| one.text.contains(word));
        let leads_to = |place: &str| {
            !place.is_empty() && !is_below(place, self.folder) && is_below(place, path)
        };
        let is_named = |named: &str| {
            let named = known(named);
            if named.is_empty() || named.contains(char::is_whitespace) && !path.contains(named) {
                return false;
            }
            let from = [self.folder, folder_of(one.file)];
            let places = from.iter().filter_map(|from| project_path(from, named));
            let is_found = |place: String| {
                leads_to(&place)
                    || starts
                        && self.root.join(&place).is_file()
                        && leads_to(&self.package_of(&place))
            };
            if places.into_iter().any(is_found) {
                return true;
            }
            let written: Vec<&str> = parts(named).collect();
            let is_end = |at: usize| {
                let rest = written.get(at..).unwrap_or_default();
                added.starts_with(rest) && (rest.len() > 1 || rest.len() == 1 && is_above)
            };
            (0..written.len()).any(is_end)
        };
        if graph::quoted(&one.text).any(|(_, named)| is_named(named)) {
            return true;
        }
        one.is_above && WALKS.iter().any(|word| one.text.contains(word)) && {
            let mut ends = graph::quoted(&one.text)
                .filter_map(|(_, named)| named.rsplit_once('*'))
                .map(|(_, end)| end)
                .peekable();
            ends.peek().is_none() || ends.any(|end| path.ends_with(end))
        }
    }

    /// The files that name one of these paths.
    pub(crate) fn of(&self, changed: &[&str]) -> BTreeSet<String> {
        if changed.is_empty() {
            return BTreeSet::new();
        }
        let texts = self.files.iter().filter_map(|file| self.read(file));
        let texts: Vec<Text<'_>> = texts.collect();
        let is_above = texts.iter().any(|one| one.is_above);
        let names = |one: &&Text<'_>| changed.iter().any(|path| self.names(one, path, is_above));
        texts
            .iter()
            .filter(names)
            .map(|one| one.file.clone())
            .collect()
    }
}
