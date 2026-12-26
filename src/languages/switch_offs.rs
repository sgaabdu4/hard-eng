use super::before::old_texts;
use super::{Files, Run, text_of};
use crate::git;
use crate::report::Location;
use crate::work::CheckError;
use ast_grep_core::AstGrep;
use ast_grep_language::SupportLang;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Marks {
    language: SupportLang,
    /// The first words of a comment, in lower case. White space may stand at each space and around each colon.
    starts: &'static [&'static str],
    /// The comment holds a setting that asks for less.
    loosens: fn(&str) -> bool,
    message: &'static str,
}

pub(super) const PYTHON: Marks = Marks {
    language: SupportLang::Python,
    starts: &[
        "noqa",
        "ruff: noqa",
        "ruff: ignore",
        "ruff: file-ignore",
        "ruff: disable",
        "ruff: isort: off",
        "ruff: isort: skip",
        "ruff: isort: skip_file",
        "flake8: noqa",
        "isort: off",
        "isort: skip",
        "isort: skip_file",
        "pylint: disable",
        "pylint: skip-file",
        "type: ignore",
        "pyright: ignore",
        "pyrefly: ignore",
        "pragma: no cover",
        "pragma no cover",
        "nosec",
    ],
    loosens: |part| {
        ["mypy:", "pyright:"]
            .iter()
            .any(|tool| is_loose(part, tool))
    },
    message: "a comment that switches a check off. Fix the code and remove the comment",
};

pub(super) const PYTHON_FORMAT: Marks = Marks {
    language: SupportLang::Python,
    starts: &["fmt: off", "fmt: skip", "yapf: disable"],
    loosens: |_| false,
    message: "a comment that switches the format off. Remove it",
};

const LOOSE_NAMES: [&str; 7] = [
    "allow-",
    "disable-",
    "follow-imports",
    "ignore",
    "implicit-",
    "no-",
    "skip-",
];
const LOOSE_MODES: [&str; 3] = ["basic", "standard", "off"];
/// They turn a setting round, so `ignore-errors = false` is strict.
const LOW_VALUES: [&str; 7] = ["false", "no", "off", "0", "none", "information", "warning"];

const SHELL_MESSAGE: &str =
    "a comment that switches a check off. Fix the script and remove the comment";
/// The words of a ShellCheck comment that leave findings out.
const SHELL_WORDS: [&str; 2] = ["disable=", "extended-analysis=false"];

impl Marks {
    fn is_in(&self, comment: &str) -> bool {
        comment.to_ascii_lowercase().split('#').any(|part| {
            let part = part.trim_start();
            let mut starts = self.starts.iter();
            starts.any(|start| after(part, start).is_some_and(ends_word)) || (self.loosens)(part)
        })
    }
}

/// A setting of mypy or Pyright in a comment, such as `mypy: ignore-errors` or `pyright: reportMissingImports=false`. Words of a sentence are none.
fn is_loose(part: &str, tool: &str) -> bool {
    let Some(settings) = after(part, tool) else {
        return false;
    };
    settings.split(',').any(|setting| {
        let (name, value) = match setting.split_once('=') {
            Some((name, value)) => (name.trim(), value.trim()),
            None => (setting.trim(), ""),
        };
        let name = name.replace('_', "-");
        let is_low = LOW_VALUES.contains(&value.trim_matches('"'));
        let is_open = LOOSE_NAMES.iter().any(|start| name.starts_with(start));
        !name.contains(char::is_whitespace)
            && (is_open && !name.starts_with("no-implicit") || LOOSE_MODES.contains(&name.as_str()))
                != is_low
    })
}

/// The rest of the text behind the words of a start.
fn after<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let mut rest = text;
    for wanted in start.chars() {
        if wanted == ' ' {
            rest = rest.trim_start();
            continue;
        }
        if wanted == ':' {
            rest = rest.trim_start();
        }
        rest = rest.strip_prefix(wanted)?;
    }
    Some(rest)
}

/// No letter goes on, so `nosec` is not in `no seconds`. The name of a rule may follow with no space, as in `nosecB101`.
fn ends_word(rest: &str) -> bool {
    let word = rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    let word = word.into_iter().next().unwrap_or_default();
    let digits = word.trim_start_matches(|c: char| c.is_ascii_lowercase());
    word.is_empty()
        || digits.len() < word.len()
            && !digits.is_empty()
            && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_in_shell(comment: &str) -> bool {
    comment.to_ascii_lowercase().split('#').any(|part| {
        let mut words = part.split_whitespace();
        words.next() == Some("shellcheck")
            && words.any(|word| SHELL_WORDS.iter().any(|start| word.starts_with(start)))
    })
}

/// The comments on added lines that switch a check off.
pub(super) fn added(
    run: &Run<'_>,
    files: &Files,
    marks: &Marks,
) -> Result<Vec<Location>, CheckError> {
    let is_in = |comment: &str| marks.is_in(comment);
    let found = in_comments(run, files, (marks.language, marks.message), is_in);
    not_moved(run, found)
}

pub(super) fn added_in_shell(run: &Run<'_>, files: &Files) -> Result<Vec<Location>, CheckError> {
    let shell = (SupportLang::Bash, SHELL_MESSAGE);
    not_moved(run, in_comments(run, files, shell, is_in_shell))
}

/// A line that came with its file from another path is old.
fn not_moved(run: &Run<'_>, mut found: Vec<Location>) -> Result<Vec<Location>, CheckError> {
    if found.is_empty() {
        return Ok(found);
    }
    let texts = old_texts(run)?;
    let files: BTreeSet<&str> = found.iter().map(|one| one.file.as_str()).collect();
    let own: BTreeMap<String, BTreeSet<u32>> = files
        .into_iter()
        .filter_map(|file| {
            let (_, before) = texts.moved.get(file)?;
            let text = text_of(run.root, file)?;
            Some((
                file.to_owned(),
                git::inserted_lines(before.as_ref()?, &text),
            ))
        })
        .collect();
    found.retain(|one| {
        let own = own.get(&one.file).zip(one.line);
        own.is_none_or(|(own, line)| own.contains(&line))
    });
    Ok(found)
}

/// A step of a workflow is text for the shell inside of YAML, so each line with a `#` counts.
pub(super) fn added_in_steps(run: &Run<'_>, files: &Files) -> Result<Vec<Location>, CheckError> {
    let mut found = Vec::new();
    for file in &files.judged {
        let text = text_of(run.root, file).unwrap_or_default();
        for (line, number) in text.lines().zip(1..) {
            let is_comment = line
                .split_once('#')
                .is_some_and(|(_, rest)| is_in_shell(rest));
            if is_comment && is_added(run, file, number) {
                found.push(place(file, number, SHELL_MESSAGE));
            }
        }
    }
    not_moved(run, found)
}

fn in_comments(
    run: &Run<'_>,
    files: &Files,
    (language, message): (SupportLang, &str),
    is_in: impl Fn(&str) -> bool,
) -> Vec<Location> {
    let mut found = Vec::new();
    for file in &files.judged {
        let Some(text) = text_of(run.root, file) else {
            continue;
        };
        let tree = AstGrep::new(text, language);
        for node in tree.root().dfs() {
            if node.kind() != "comment" || !is_in(&node.text()) {
                continue;
            }
            let line = u32::try_from(node.start_pos().line() + 1).unwrap_or(u32::MAX);
            if is_added(run, file, line) {
                found.push(place(file, line, message));
            }
        }
    }
    found
}

fn is_added(run: &Run<'_>, file: &str, line: u32) -> bool {
    let mut unknown = run.added.unknown.iter();
    let mut own = run.added.lines.iter();
    unknown.any(|one| one == file) || own.any(|one| one.path == *file && one.line == line)
}

fn place(file: &str, line: u32, message: &str) -> Location {
    Location {
        file: file.to_owned(),
        line: Some(line),
        rule: Some("switch-off".to_owned()),
        message: Some(message.to_owned()),
    }
}
