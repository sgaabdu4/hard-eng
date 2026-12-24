use crate::by_tool::ByTool;
use crate::git::{self, GitError};
use crate::{jobs, own_rules, tool_output};
use std::collections::BTreeSet;
use std::path::Path;

const MARKS: [&str; 2] = ["linguist-generated", "linguist-vendored"];

/// The files that get a format, and those that a tool wrote or that are not the project's own work.
/// A file that a tool wrote gets no lint either. The other ones still get each other job.
#[derive(Default)]
pub(crate) struct Split {
    pub(crate) judged: Vec<String>,
    pub(crate) left: Vec<String>,
    pub(crate) linted: Vec<String>,
    pub(crate) by_tool: ByTool,
}

impl Split {
    pub(crate) fn of(root: &Path, base: &str, files: &[String]) -> Result<Split, GitError> {
        let marked = git::marked(root, files, &MARKS)?;
        let has_words = |file: &&String| {
            git::read_project_file(root, file)
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .is_some_and(|text| tool_output::is_generated(file, &text))
        };
        let named: BTreeSet<String> = files.iter().filter(has_words).cloned().collect();
        let by_tool = ByTool::of(root, base, named)?;
        let is_written = |file: &String| by_tool.written.contains(file);
        let is_left = |file: &String| {
            file.ends_with(".min.js")
                || format!("/{file}").contains("/.yarn/releases/")
                || marked.contains(file)
                || is_written(file)
        };
        let (left, judged) = files.iter().cloned().partition(is_left);
        let linted = files
            .iter()
            .filter(|file| !is_written(file))
            .cloned()
            .collect();
        Ok(Split {
            judged,
            left,
            linted,
            by_tool,
        })
    }

    pub(crate) fn lint_note(&self) -> Option<String> {
        let written = &self.by_tool.written;
        let first = written.first()?;
        Some(format!(
            "{}: {} {}: {first}{}",
            jobs::LINT,
            own_rules::files(written.len()),
            own_rules::GENERATED,
            own_rules::others(written.len())
        ))
    }

    pub(crate) fn notes(&self) -> Vec<String> {
        let claimed = self.by_tool.claimed.iter().map(|file| {
            format!("{file} is judged as the project's own work: this change gives it the header or the name of a tool's output")
        });
        let left = self.note().into_iter().chain(self.lint_note());
        left.chain(claimed).collect()
    }

    pub(crate) fn note(&self) -> Option<String> {
        const NAMED: usize = 10;
        let count = self.left.len();
        let word = if count == 1 { "file" } else { "files" };
        let named: Vec<&str> = self.left.iter().take(NAMED).map(String::as_str).collect();
        let more = match count.saturating_sub(NAMED) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        (count > 0).then(|| {
            format!(
                "{}: {count} {word} not formatted, written by a tool or marked as generated or vendored: {}{more}",
                jobs::FORMAT,
                named.join(", ")
            )
        })
    }
}
