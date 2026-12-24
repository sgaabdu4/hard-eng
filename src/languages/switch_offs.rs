use super::{Files, Run, text_of};
use crate::report::Location;
use ast_grep_core::AstGrep;
use ast_grep_language::SupportLang;
use std::collections::BTreeSet;

pub(super) struct Marks {
    language: SupportLang,
    /// The first words of a comment, in lower case and with no space.
    starts: &'static [&'static str],
    message: &'static str,
}

pub(super) const PYTHON: Marks = Marks {
    language: SupportLang::Python,
    starts: &[
        "noqa",
        "ruff:",
        "flake8:",
        "pylint:disable",
        "type:ignore",
        "mypy:",
        "pyright:",
        "pyrefly:ignore",
        "pragma:nocover",
        "nosec",
    ],
    message: "a comment that switches a check off. Fix the code and remove the comment",
};

pub(super) const PYTHON_FORMAT: Marks = Marks {
    language: SupportLang::Python,
    starts: &["fmt:off", "fmt:skip", "yapf:disable"],
    message: "a comment that switches the format off. Remove it",
};

pub(super) const SHELL: Marks = Marks {
    language: SupportLang::Bash,
    starts: &["shellcheckdisable="],
    message: "a comment that switches a check off. Fix the script and remove the comment",
};

impl Marks {
    fn is_in(&self, comment: &str) -> bool {
        comment.split('#').any(|part| {
            let mut text: String = part.chars().filter(|c| !c.is_whitespace()).collect();
            text.make_ascii_lowercase();
            self.starts.iter().any(|start| text.starts_with(start))
        })
    }
}

/// The comments on added lines that switch a check off.
pub(super) fn added(run: &Run<'_>, files: &Files, marks: &Marks) -> Vec<Location> {
    let mut found = Vec::new();
    for file in &files.judged {
        let lines: Option<BTreeSet<u32>> = (!run.added.unknown.contains(file)).then(|| {
            let own = run.added.lines.iter().filter(|line| line.path == *file);
            own.map(|line| line.line).collect()
        });
        let Some(text) = text_of(run.root, file) else {
            continue;
        };
        let tree = AstGrep::new(text, marks.language);
        for node in tree.root().dfs() {
            if node.kind() != "comment" || !marks.is_in(&node.text()) {
                continue;
            }
            let line = u32::try_from(node.start_pos().line() + 1).unwrap_or(u32::MAX);
            if lines.as_ref().is_none_or(|lines| lines.contains(&line)) {
                found.push(Location {
                    file: file.clone(),
                    line: Some(line),
                    rule: Some("switch-off".to_owned()),
                    message: Some(marks.message.to_owned()),
                });
            }
        }
    }
    found
}
