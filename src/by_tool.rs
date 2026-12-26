use crate::git::{self, GitError};
use crate::{rules, tool_output};
use std::collections::BTreeSet;
use std::path::Path;

/// Files with the name or the header of a tool's output.
#[derive(Default)]
pub(crate) struct ByTool {
    pub(crate) written: BTreeSet<String>,
    /// The base holds these files as work of a person, so a header or a name that the change gives them switches nothing off.
    pub(crate) claimed: BTreeSet<String>,
}

/// Declarations that a tool wrote are of the program that names them: their types are global, so in
/// another one they hide its own.
pub(crate) fn is_made_types(root: &Path, file: &str) -> bool {
    let is_types = [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|ending| file.ends_with(ending));
    let text = is_types
        .then(|| git::read_project_file(root, file))
        .flatten();
    let text = text.and_then(|text| String::from_utf8(text).ok());
    text.is_some_and(|text| rules::is_generated(file, &text))
}

impl ByTool {
    /// `marked` holds the files that `tool_output::is_generated` knows.
    pub(crate) fn of(
        root: &Path,
        base: &str,
        marked: BTreeSet<String>,
    ) -> Result<ByTool, GitError> {
        ByTool::by(root, base, marked, tool_output::is_generated)
    }

    /// The same with another way to know the output of a tool.
    pub(crate) fn by(
        root: &Path,
        base: &str,
        marked: BTreeSet<String>,
        is_generated: impl Fn(&str, &str) -> bool,
    ) -> Result<ByTool, GitError> {
        let names = marked.iter().map(String::as_str).collect();
        let before = git::before(root, base, &names)?;
        let is_own = |file: &String| {
            before.get(file).is_some_and(|(path, text)| {
                !is_generated(path, text.as_deref().unwrap_or_default())
            })
        };
        let (claimed, written) = marked.into_iter().partition(is_own);
        Ok(ByTool { written, claimed })
    }
}
