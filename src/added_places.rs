//! The walk over the added lines of a reviewed diff, for the questions of the review brief.

use crate::git::{self, GitError};
use crate::rules;
use crate::work::has_modules_folder;
use ast_grep_language::{Language as _, LanguageExt, SupportLang as Language};
use std::ops::RangeInclusive;
use std::path::Path;
use tree_sitter::{Node, Parser, Tree};

const TEST_FOLDERS: &str =
    "test tests __tests__ integration_test test_driver e2e fixtures __mocks__ cypress";

pub(crate) fn has(list: &str, name: &str) -> bool {
    list.split(' ').any(|one| one == name)
}

pub(crate) fn is_code(path: &str) -> bool {
    known(path).is_some()
}

fn known(path: &str) -> Option<Language> {
    Language::from_path(path).filter(|language| {
        matches!(
            language,
            Language::TypeScript
                | Language::Tsx
                | Language::JavaScript
                | Language::Python
                | Language::Dart
        )
    })
}

/// The language of a file that a question reads. A test, a dependency and another file have none.
pub(crate) fn language(path: &str) -> Option<Language> {
    known(path).filter(|_| !has_modules_folder(path) && !is_test(path))
}

pub(crate) fn is_test(path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    folders.split('/').any(|folder| has(TEST_FOLDERS, folder))
        || [".test", ".spec", ".e2e", "_test", "_spec"]
            .iter()
            .any(|end| stem.ends_with(end))
        || name.starts_with("test_")
        || name == "conftest.py"
}

pub(crate) fn parse(language: Language, text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&language.get_ts_language()).ok()?;
    parser.parse(text, None)
}

pub(crate) fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.named_children(&mut node.walk())
        .filter(|child| !child.kind().contains("comment"))
        .collect()
}

pub(crate) fn lines(first: Node<'_>, last: Node<'_>) -> RangeInclusive<u32> {
    let line = |row: usize| u32::try_from(row + 1).unwrap_or(u32::MAX);
    line(first.start_position().row)..=line(last.end_position().row)
}

/// For each kind of place, `file:line` of the first added line of each form that `find` gives.
pub(crate) fn added<const KINDS: usize>(
    root: &Path,
    from: &str,
    to: &str,
    find: impl Fn(&str, &str) -> [Vec<RangeInclusive<u32>>; KINDS],
) -> Result<[Vec<String>; KINDS], GitError> {
    let mut places = std::array::from_fn(|_| Vec::new());
    for file in git::texts_between(root, from, to, |path| language(path).is_some())? {
        let mut found = find(&file.path, &file.text);
        if found.iter().all(Vec::is_empty) || rules::is_generated(&file.path, &file.text) {
            continue;
        }
        let added = file.added();
        for (all, forms) in places.iter_mut().zip(&mut found) {
            forms.sort_by_key(|lines| (*lines.start(), *lines.end()));
            all.extend(forms.drain(..).filter_map(|lines| {
                let line = added.range(lines).next()?;
                Some(format!("  {}:{line}\n", file.path))
            }));
            all.dedup();
        }
    }
    Ok(places)
}

/// The question with at most `listed` places and the count of the others, or an empty text without a place.
pub(crate) fn asked(question: &str, places: Vec<String>, listed: usize) -> String {
    if places.is_empty() {
        return String::new();
    }
    let more = places.len().saturating_sub(listed);
    let shown: String = places.into_iter().take(listed).collect();
    let rest = match more {
        0 => String::new(),
        _ => format!("  and {more} more\n"),
    };
    format!("{question}\n{shown}{rest}\n")
}
