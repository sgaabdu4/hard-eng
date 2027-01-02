use crate::by_tool::ByTool;
use crate::git::{self, GitError};
use crate::mark_patterns::Patterns;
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
        let marked = marked(root, base, files)?;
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

/// The first characters of the made-up names, so that a pattern which leaves out one of them cannot leave out all.
const FIRSTS: [char; 4] = ['a', 'm', 'z', '0'];

/// The files that a mark names by their folder or name. Git says which files have a mark. A mark that each
/// made-up file of the same ending has too, those beside the file and those at the top of the repository, is one
/// for every file, and it leaves no file out. So is a mark whose lines in the project have only broad patterns.
fn marked(root: &Path, base: &str, files: &[String]) -> Result<BTreeSet<String>, GitError> {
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
    let up = up_to_top(root);
    let stem = format!("hard-eng-probe-{}", base.get(..12).unwrap_or(base));
    let probes = |file: &String| -> Vec<String> {
        let ending = Path::new(file)
            .extension()
            .and_then(|ending| ending.to_str());
        let names = FIRSTS.map(|first| match ending {
            Some(ending) => format!("{first}-{stem}.{ending}"),
            None => format!("{first}-{stem}"),
        });
        let beside = names.iter().map(|name| {
            let beside = Path::new(file).with_file_name(name);
            beside.to_str().unwrap_or_default().to_owned()
        });
        let top = names.iter().map(|name| format!("{up}{name}"));
        beside.chain(top).collect()
    };
    // One start of Git answers for the files and the made-up names.
    let mut asked: BTreeSet<String> = files.iter().flat_map(probes).collect();
    asked.extend(files.iter().cloned());
    let given = git::attributes(root, &Vec::from_iter(asked), &MARKS)?;
    let has = |path: &String, mark: &str| given.contains(&(path.clone(), mark.to_owned()));
    let mut patterns = Patterns::of(root, up.len() / "../".len(), &MARKS);
    let is_narrow = |file: &&String| {
        let probes = probes(file);
        MARKS.iter().any(|mark| {
            has(file, mark)
                && !probes.iter().all(|probe| has(probe, mark))
                && patterns.allow(file, mark)
        })
    };
    Ok(files.iter().filter(is_narrow).cloned().collect())
}

/// The way from the project folder up to the top of its repository, as `../` for each folder.
fn up_to_top(root: &Path) -> String {
    let Ok(place) = root.canonicalize() else {
        return String::new();
    };
    let depth = place
        .ancestors()
        .position(|folder| folder.join(".git").exists());
    "../".repeat(depth.unwrap_or(0))
}
