use crate::by_tool::ByTool;
use crate::git::{self, GitError};
use crate::plain::first_of;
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
        let marked = marked(root, files)?;
        let has_words = |file: &&String| {
            git::project_text(root, file).is_some_and(|text| tool_output::is_generated(file, &text))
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
        (count > 0).then(|| {
            format!(
                "{}: {count} {word} not formatted, written by a tool or marked as generated or vendored: {}",
                jobs::FORMAT,
                first_of(&Vec::from_iter(&self.left), NAMED)
            )
        })
    }
}

/// The files that a mark in `.gitattributes` names by their folder or name. A mark that every file of the
/// same ending gets, from a line of the top `.gitattributes` with no folder in its pattern, is one for every file, and it leaves no file out.
fn marked(root: &Path, files: &[String]) -> Result<BTreeSet<String>, GitError> {
    let has_mark = |text: &[u8]| {
        MARKS
            .iter()
            .any(|mark| text.windows(mark.len()).any(|part| part == mark.as_bytes()))
    };
    // Most projects give no such mark, and then Git need not start.
    let is_marked = files
        .iter()
        .flat_map(|file| Path::new(file).ancestors().skip(1))
        .any(|folder| {
            has_mark(&std::fs::read(root.join(folder).join(".gitattributes")).unwrap_or_default())
        });
    if !is_marked {
        return Ok(BTreeSet::new());
    }
    let top = std::fs::read_to_string(root.join(".gitattributes")).unwrap_or_default();
    let given = git::attributes(root, files, &MARKS)?;
    let is_narrow = |file: &&String| {
        let name = Path::new(file.as_str())
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let ending = Path::new(name)
            .extension()
            .and_then(|ending| ending.to_str());
        let made_up = ending.map_or_else(|| "own".to_owned(), |ending| format!("own.{ending}"));
        MARKS.iter().any(|mark| {
            given.contains(&((*file).clone(), (*mark).to_owned()))
                && !is_for_every_file(&top, mark, &made_up)
        })
    };
    Ok(files.iter().filter(is_narrow).cloned().collect())
}

/// Whether a line of the top `.gitattributes` sets `mark` with a pattern that has no folder and fits `name`, as it fits every file of that ending.
fn is_for_every_file(text: &str, mark: &str, name: &str) -> bool {
    text.lines().any(|line| {
        let mut words = line.split_whitespace();
        let Some(pattern) = words.next() else {
            return false;
        };
        // `**/` in front fits every folder, as no folder does.
        let pattern = pattern.trim_start_matches("**/");
        if pattern.starts_with('#') || pattern.contains('/') {
            return false;
        }
        let sets = words.any(|word| word == mark || word == format!("{mark}=true"));
        let glob = globset::GlobBuilder::new(pattern)
            .literal_separator(true)
            .build();
        sets && glob.is_ok_and(|glob| glob.compile_matcher().is_match(name))
    })
}
