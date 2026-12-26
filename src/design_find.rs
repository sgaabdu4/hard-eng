//! `hard-eng parts`: the parts and templates of the library that fit a job in plain words, with no network and no model.

use crate::design::{self, words_of};
use crate::design_imports::Tree;
use crate::design_pages::templates;
use crate::design_parts::{self as parts, Lang};
use crate::git;
use crate::project::Project;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

const MOST: usize = 8;
const USAGE: &str = "usage: hard-eng parts <job in plain words>";

const IN_JOB_AND_ROLE: i32 = 30;
const IN_JOB_AND_KIND: i32 = 20;
const IN_NAME: usize = 3;
const IN_USE: usize = 2;
const SMALL: [&str; 46] = [
    "a", "an", "and", "any", "are", "as", "at", "be", "before", "by", "can", "each", "for", "from",
    "has", "have", "i", "if", "in", "is", "it", "its", "my", "of", "on", "one", "or", "our", "so",
    "some", "that", "the", "their", "them", "then", "there", "they", "this", "to", "we", "when",
    "with", "you", "your", "page", "screen",
];

/// The words of a job, the names of the parts made for it, and the last words of other parts that do it.
type Job = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);
const JOBS: [Job; 21] = [
    (
        "confirm confirmation delete remove discard erase destroy",
        &["ConfirmDialog", "ConfirmationDialog"],
        &["Dialog", "Modal"],
    ),
    (
        "password",
        &["PasswordField", "PasswordInput"],
        &["Field", "Input"],
    ),
    (
        "search find filter",
        &["SearchField", "SearchBar", "SearchInput"],
        &["Search"],
    ),
    ("empty nothing none", &["EmptyState"], &["Empty"]),
    (
        "error fail failure wrong invalid",
        &["ErrorMessage", "FieldError"],
        &["Error", "Alert", "Banner"],
    ),
    (
        "dialog popup modal window overlay",
        &["DetailDialog", "DetailModal"],
        &["Dialog", "Modal", "Sheet", "Drawer"],
    ),
    ("list row", &["ListCard"], &["List", "Table"]),
    ("table column compare", &[], &["Table"]),
    ("form", &["FormCard"], &["Form"]),
    (
        "panel aside",
        &["SplitView", "SidePanel", "MasterDetail"],
        &["Panel"],
    ),
    ("button press click tap submit save send", &[], &["Button"]),
    (
        "type enter write input text",
        &[],
        &["TextField", "TextInput", "Input", "Field", "Textarea"],
    ),
    (
        "choose choice pick select option",
        &[],
        &["Select", "Combobox", "RadioGroup", "Dropdown", "Picker"],
    ),
    (
        "toggle switch enable disable",
        &[],
        &["Switch", "Toggle", "Checkbox"],
    ),
    (
        "date day calendar",
        &[],
        &["DatePicker", "DateField", "Calendar"],
    ),
    (
        "load wait busy progress",
        &[],
        &["Spinner", "Skeleton", "Loader", "Progress"],
    ),
    (
        "notify notification success warn",
        &[],
        &["Toast", "Snackbar", "Alert", "Banner"],
    ),
    (
        "upload attach file",
        &[],
        &["Dropzone", "Uploader", "Upload"],
    ),
    (
        "menu navigate navigation tab",
        &[],
        &["Menu", "Tabs", "Navigation", "Sidebar"],
    ),
    (
        "image photo picture",
        &[],
        &["Image", "Avatar", "Thumbnail"],
    ),
    (
        "status tag label help hint explain",
        &[],
        &["Badge", "Tag", "Chip", "Tooltip", "Popover", "Hint"],
    ),
];

/// A word with no ending, so that `deletes`, `deleted` and `deleting` are one word.
fn stem(word: &str) -> String {
    let endings = [
        ("ies", "y"),
        ("ied", "y"),
        ("ing", ""),
        ("ed", ""),
        ("es", ""),
        ("s", ""),
    ];
    let mut word = word.to_owned();
    for (end, kept) in endings {
        let is_double = end == "s" && word.ends_with("ss");
        if let Some(start) = word.strip_suffix(end)
            && start.len() > 2
            && !is_double
        {
            word = format!("{start}{kept}");
            break;
        }
    }
    let mut letters = word.chars().rev();
    let (last, before) = (letters.next(), letters.next());
    if last == before && !matches!(last, Some('s' | 'l')) {
        word.pop();
    }
    word.strip_suffix('e').unwrap_or(&word).to_owned()
}

fn stems(text: &str) -> BTreeSet<String> {
    let words = text
        .split(|c: char| !c.is_alphanumeric())
        .flat_map(words_of);
    words
        .filter(|word| !SMALL.contains(&word.as_str()))
        .map(|word| stem(&word))
        .collect()
}

struct Listed {
    name: String,
    files: Vec<String>,
    use_line: String,
}

/// How well a part fits the words of a job; 0 is no fit.
fn points(part: &Listed, job: &BTreeSet<String>) -> i32 {
    let tied = JOBS.iter().filter_map(|(told, roles, last)| {
        if stems(told).is_disjoint(job) {
            return None;
        }
        if roles.iter().any(|role| part.name.ends_with(role)) {
            return Some(IN_JOB_AND_ROLE);
        }
        let place = last.iter().position(|word| part.name.ends_with(word))?;
        Some(IN_JOB_AND_KIND - i32::try_from(place).unwrap_or(0))
    });
    let shared = |text: &str| stems(text).intersection(job).count();
    let named = IN_NAME * shared(&part.name) + IN_USE * shared(&part.use_line);
    tied.max().unwrap_or(0) + i32::try_from(named).unwrap_or(i32::MAX / 2)
}

fn told(parts: &[&Listed]) -> Vec<String> {
    let mut lines = Vec::new();
    for (number, part) in parts.iter().take(MOST).enumerate() {
        let about = if part.use_line.is_empty() {
            "no comment above it says when to use it"
        } else {
            &part.use_line
        };
        lines.push(format!("{}. {} — {about}", number + 1, part.name));
        lines.push(format!("   File: {}", part.files.join(", ")));
    }
    if let Some(more) = parts.len().checked_sub(MOST).filter(|more| *more > 0) {
        lines.push(format!("{more} more are not shown."));
    }
    lines
}

/// The list, and the lines on the files that are not read.
fn listed(root: &Path, job: &str) -> Result<Vec<String>, String> {
    let screens = Project::screens(root).map_err(|why| why.to_string())?;
    let read = |path: &str| git::project_text(root, path);
    let paths = git::tree_paths(root, ".").map_err(|why| why.to_string())?;
    let tree = Tree::new(paths.into_iter().collect(), &read);
    let library = design::library_of(&screens.unwrap_or_default(), &tree.files);
    let no_library = "hard-eng.json names no screens.library folder, and no folder has a usual name. Next step: add it, such as \"screens\": {\"library\": [\"src/components/ui\"]}.";
    if library.is_empty() {
        return Err(no_library.into());
    }
    let mut notes = Vec::new();
    let files = design::files_now(&library, &tree, &mut notes);
    let mut every: BTreeMap<(Lang, String), Listed> = BTreeMap::new();
    for (file, text) in &files {
        let Some(read) = text.as_deref().and_then(|text| parts::read(file, text)) else {
            continue;
        };
        notes.extend(read.unread.map(|why| format!("{file} {why}")));
        for part in read.parts {
            let entry = every
                .entry((part.lang, part.name.clone()))
                .or_insert_with(|| Listed {
                    name: part.name,
                    files: Vec::new(),
                    use_line: String::new(),
                });
            if part.is_declared {
                entry.files.push(file.clone());
                if entry.use_line.is_empty() {
                    entry.use_line = part.use_line;
                }
            }
        }
    }
    every.retain(|_, part| !part.files.is_empty());
    if every.is_empty() {
        let folders = library.join(", ");
        notes.push(format!("No part is found in {folders}."));
        return Err(notes.join("\n"));
    }
    let frames: BTreeSet<String> = templates(&library, &files)
        .into_iter()
        .map(|template| template.name)
        .collect();
    let asked = stems(job);
    let mut ranked: Vec<(i32, &Listed)> = every
        .values()
        .map(|part| (points(part, &asked), part))
        .collect();
    ranked.sort_by(|one, two| two.0.cmp(&one.0).then_with(|| one.1.name.cmp(&two.1.name)));
    let is_frame = |part: &Listed| frames.contains(&part.name);
    let fit: Vec<&Listed> = ranked
        .iter()
        .filter(|(points, part)| *points > 0 && !is_frame(part))
        .map(|(_, part)| *part)
        .collect();
    let pages: Vec<&Listed> = ranked
        .iter()
        .map(|(_, part)| *part)
        .filter(|part| is_frame(part))
        .collect();
    let mut lines = Vec::new();
    if fit.is_empty() {
        lines.push(format!("No part fits the words {job:?}."));
    } else {
        lines.push(format!("Parts for {job:?}, best first:"));
        lines.extend(told(&fit));
    }
    if pages.is_empty() {
        lines.push("The library holds no template.".to_owned());
    } else {
        lines.push("Templates, best first:".to_owned());
        lines.extend(told(&pages));
    }
    lines.extend(notes);
    Ok(lines)
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let job = words.join(" ");
    let job = job.trim();
    if job.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    match listed(Path::new("."), job) {
        Ok(lines) => {
            println!("{}", lines.join("\n"));
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("hard-eng parts: {why}");
            ExitCode::FAILURE
        }
    }
}
