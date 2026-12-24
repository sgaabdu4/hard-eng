use crate::git::{self, GitError};
use crate::jobs;
use std::path::Path;

const MARKS: [&str; 2] = ["linguist-generated", "linguist-vendored"];

/// The files that get a format, and those that a tool wrote or that are not the project's own work.
/// The second ones still get each other job.
#[derive(Default)]
pub(crate) struct Split {
    pub(crate) judged: Vec<String>,
    pub(crate) left: Vec<String>,
}

impl Split {
    pub(crate) fn of(root: &Path, files: &[String]) -> Result<Split, GitError> {
        let marked = git::marked(root, files, &MARKS)?;
        let is_left = |file: &String| {
            file.ends_with(".min.js")
                || format!("/{file}").contains("/.yarn/releases/")
                || marked.contains(file)
                || git::read_project_file(root, file)
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .is_some_and(|text| crate::tool_output::is_generated(file, &text))
        };
        let (left, judged) = files.iter().cloned().partition(is_left);
        Ok(Split { judged, left })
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
