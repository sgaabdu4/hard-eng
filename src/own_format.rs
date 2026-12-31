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

/// The files that a mark in `.gitattributes` names by their folder or name. A mark that a made-up
/// file of the same ending gets too, beside the folder of its `.gitattributes`, is one for every file, and it leaves no file out.
fn marked(root: &Path, files: &[String]) -> Result<BTreeSet<String>, GitError> {
    // Most projects give no such mark, and then Git need not start.
    let folders: BTreeSet<&Path> = files
        .iter()
        .flat_map(|file| Path::new(file).ancestors().skip(1))
        .filter(|folder| {
            let text = std::fs::read(root.join(folder).join(".gitattributes")).unwrap_or_default();
            MARKS
                .iter()
                .any(|mark| text.windows(mark.len()).any(|part| part == mark.as_bytes()))
        })
        .collect();
    if folders.is_empty() {
        return Ok(BTreeSet::new());
    }
    let probes = |file: &str| {
        let ending = Path::new(file)
            .extension()
            .and_then(|ending| ending.to_str());
        let name = ending.map_or_else(|| "own".to_owned(), |ending| format!("own.{ending}"));
        let above = folders
            .iter()
            .filter(|folder| Path::new(file).starts_with(folder));
        // A mark of a folder's own `.gitattributes` is a folder mark, so its probe stands one folder up.
        above
            .map(|folder| {
                folder
                    .parent()
                    .unwrap_or(folder)
                    .join(format!("hard-eng-probe-{}", std::process::id()))
                    .join(&name)
            })
            .filter_map(|probe| probe.to_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let asked: BTreeSet<String> = files
        .iter()
        .flat_map(|file| probes(file))
        .chain(files.iter().cloned())
        .collect();
    let given = git::attributes(root, &Vec::from_iter(asked), &MARKS)?;
    let is_narrow = |file: &&String| {
        let probes = probes(file);
        MARKS.iter().any(|mark| {
            let has = |path: &str| given.contains(&(path.to_owned(), (*mark).to_owned()));
            has(file) && !probes.iter().any(|probe| has(probe))
        })
    };
    Ok(files.iter().filter(is_narrow).cloned().collect())
}
