use super::{Files, Run, text_of};
use crate::report::Location;
use ast_grep_core::AstGrep;
use ast_grep_language::SupportLang;

pub(super) struct Marks {
    language: SupportLang,
    /// The first words of a comment, in lower case. White space may stand at each space and around each colon.
    starts: &'static [&'static str],
    message: &'static str,
}

pub(super) const PYTHON: Marks = Marks {
    language: SupportLang::Python,
    starts: &[
        "noqa",
        "ruff:",
        "flake8:",
        "isort: off",
        "isort: skip",
        "isort: skip_file",
        "pylint: disable",
        "pylint: skip-file",
        "type: ignore",
        "mypy:",
        "pyright:",
        "pyrefly: ignore",
        "pragma: no cover",
        "pragma no cover",
        "nosec",
    ],
    message: "a comment that switches a check off. Fix the code and remove the comment",
};

pub(super) const PYTHON_FORMAT: Marks = Marks {
    language: SupportLang::Python,
    starts: &["fmt: off", "fmt: skip", "yapf: disable"],
    message: "a comment that switches the format off. Remove it",
};

const SHELL_MESSAGE: &str =
    "a comment that switches a check off. Fix the script and remove the comment";
/// The words of a ShellCheck comment that leave findings out.
const SHELL_WORDS: [&str; 2] = ["disable=", "extended-analysis=false"];

impl Marks {
    fn is_in(&self, comment: &str) -> bool {
        comment.to_ascii_lowercase().split('#').any(|part| {
            let part = part.trim_start();
            self.starts.iter().any(|start| {
                after(part, start).is_some_and(|rest| start.ends_with(':') || ends_word(rest))
            })
        })
    }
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
pub(super) fn added(run: &Run<'_>, files: &Files, marks: &Marks) -> Vec<Location> {
    let is_in = |comment: &str| marks.is_in(comment);
    in_comments(run, files, (marks.language, marks.message), is_in)
}

pub(super) fn added_in_shell(run: &Run<'_>, files: &Files) -> Vec<Location> {
    in_comments(run, files, (SupportLang::Bash, SHELL_MESSAGE), is_in_shell)
}

/// A step of a workflow is text for the shell inside of YAML, so each line with a `#` counts.
pub(super) fn added_in_steps(run: &Run<'_>, files: &Files) -> Vec<Location> {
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
    found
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
