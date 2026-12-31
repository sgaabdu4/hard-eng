use crate::git::shown;
use crate::hook;
use crate::web_guide;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The folder with a project's own lines for a guide, in a file with the name of the guide.
const OWN: &str = ".agents/guides";
/// The most bytes of one file with a project's own lines.
const MOST_OWN: usize = 2048;

/// A text that an agent reads one time, when its moment comes.
#[derive(Debug, Clone, Copy)]
pub struct Guide {
    pub name: &'static str,
    pub when: &'static str,
    /// The most bytes that the text may have. A text that does not fit gets shorter, not a new limit.
    pub limit: usize,
    pub text: &'static str,
}

macro_rules! guides {
    ($($name:literal, $limit:literal, $when:literal;)*) => {
        pub const GUIDES: &[Guide] = &[$(Guide {
            name: $name,
            when: $when,
            limit: $limit,
            text: include_str!(concat!("../text/guides/", $name, ".md")),
        }),*];
    };
}

guides! {
    "plan", 1820, "before a change that is more than small";
    "build", 850, "before the first edit";
    "screens", 720, "before you build or change a page, a pop-up or a card";
    "ai-calls", 350, "when a change adds or edits a call to a model or another paid service";
    "ci", 160, "when a change adds or edits a CI job";
    "ship", 1650, "before the review and the pull request";
    "learn", 620, "when a failure came twice, local jobs missed a fault, Hard Eng was wrong, or the person corrected you";
    "helpers", 740, "before you start another agent";
    "journeys", 900, "before you write or repair an end-to-end test";
    "agent-texts", 700, "before you write or change a skill, AGENTS.md, CLAUDE.md or an agent's brief";
}

/// A text for the one who sets up a project. The block for agents does not name it, because no change needs it.
#[derive(Debug, Clone, Copy)]
pub struct Page {
    pub name: &'static str,
    pub about: &'static str,
    pub text: &'static str,
}

macro_rules! pages {
    ($($name:literal, $about:literal;)*) => {
        pub const PAGES: &[Page] = &[$(Page {
            name: $name,
            about: $about,
            text: include_str!(concat!("../text/pages/", $name, ".md")),
        }),*];
    };
}

pages! {
    "start", "puts Hard Eng into a project";
    "move", "from the older version, with `.hooks/hard-eng.py`, to this one";
    "update", "to a new version";
    "settings", "each setting of hard-eng.json";
}

fn list() -> String {
    let mut out = String::from("Read a guide with `hard-eng read <guide>`:\n");
    for guide in GUIDES {
        writeln!(out, "- {}: {}.", guide.name, guide.when).ok();
    }
    out.push_str("- web <words>: finds the guide of the web platform, before you build a part of a web page.\n");
    out.push_str("- makers <words>: Supabase, Appwrite.\n");
    out.push_str("To set up a project:\n");
    for page in PAGES {
        writeln!(out, "- {}: {}.", page.name, page.about).ok();
    }
    out
}

/// The most guides that one search shows.
const MOST_FOUND: usize = 8;

/// The guides that one search word of `read` looks through.
struct Shelf {
    word: &'static str,
    kind: &'static str,
    of: &'static str,
    licence: &'static str,
    example: &'static str,
    topics: fn(Option<&str>) -> Result<Vec<web_guide::Topic>, String>,
}

const WEB: Shelf = Shelf {
    word: "web",
    kind: "web",
    of: "the web platform",
    licence: "`hard-eng read web/LICENSE`",
    example: "dialog",
    topics: web_guide::topics,
};

const MAKERS: Shelf = Shelf {
    word: "makers",
    kind: "maker",
    of: "Supabase and Appwrite",
    licence: "`hard-eng read supabase/LICENSE`, `hard-eng read appwrite/LICENSE`",
    example: "row level security",
    topics: web_guide::maker_topics,
};

fn search(shelf: &Shelf, words: &[&str]) -> Result<String, String> {
    const NEXT: &str = "Read one with `hard-eng read <area>/<guide>`.\n";
    let mut out = String::new();
    if words.is_empty() {
        let mut areas: BTreeMap<String, usize> = BTreeMap::new();
        for topic in (shelf.topics)(None)? {
            let area = topic.name.split('/').next().unwrap_or_default();
            *areas.entry(area.to_owned()).or_default() += 1;
        }
        writeln!(
            out,
            "Search the guides of {} with `hard-eng read {} <words>`. Areas:",
            shelf.of, shelf.word
        )
        .ok();
        for (area, count) in areas {
            writeln!(out, "- {area}: {count}").ok();
        }
        writeln!(out, "Licence: {}.", shelf.licence).ok();
        return Ok(out);
    }
    let words = words.join(" ");
    let found = (shelf.topics)(Some(&words))?;
    if found.is_empty() {
        let Shelf {
            word,
            kind,
            example,
            ..
        } = shelf;
        return Err(format!(
            "no {kind} guide fits {}. Next step: use other words, such as `hard-eng read {word} {example}`, or see the areas with `hard-eng read {word}`.",
            shown(Path::new(&words))
        ));
    }
    for topic in found.iter().take(MOST_FOUND) {
        writeln!(
            out,
            "- {} ({} bytes): {}",
            topic.name, topic.bytes, topic.about
        )
        .ok();
    }
    let more: Vec<&str> = found
        .iter()
        .skip(MOST_FOUND)
        .take(MOST_FOUND)
        .map(|topic| topic.name.as_str())
        .collect();
    if !more.is_empty() {
        writeln!(
            out,
            "{} more fit, such as {}.",
            found.len() - MOST_FOUND,
            more.join(", ")
        )
        .ok();
    }
    out.push_str(NEXT);
    Ok(out)
}

/// The project's own lines for a guide, or none when it has no such file.
fn own(root: &Path, name: &str) -> Result<Option<String>, String> {
    let mut path = root.to_owned();
    let (mut bytes_there, mut is_plain) = (0, false);
    for part in OWN.split('/').chain([format!("{name}.md").as_str()]) {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(found) if found.file_type().is_symlink() => {
                return Err(format!(
                    "{} is a symbolic link, so its lines are not shown. Next step: put a plain file or folder in its place.",
                    shown(&path)
                ));
            }
            Ok(found) => (bytes_there, is_plain) = (found.len(), found.is_file()),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(unread(&path, &error.to_string())),
        }
    }
    // A read of a pipe can wait for ever.
    if !is_plain {
        return Err(format!(
            "{} is not a plain file, so its lines are not shown. Next step: put a plain file in its place.",
            shown(&path)
        ));
    }
    let mut bytes = Vec::new();
    File::open(&path)
        .and_then(|file| file.take(MOST_OWN as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| unread(&path, &error.to_string()))?;
    if bytes.len() > MOST_OWN {
        return Err(format!(
            "{} has {} bytes, and at most {MOST_OWN} are shown to an agent. Next step: shorten it.",
            shown(&path),
            bytes_there.max(bytes.len() as u64)
        ));
    }
    let text = String::from_utf8(bytes).map_err(|_| unread(&path, "it is not UTF-8 text"))?;
    Ok(Some(text).filter(|text| !text.trim().is_empty()))
}

/// Names each file among the own lines that no guide takes, because its writer believes that it holds.
fn name_strays(root: &Path) {
    let folder = root.join(OWN);
    let Ok(entries) = fs::read_dir(&folder) else {
        return;
    };
    let is_taken = |name: &str| {
        let guide = name.strip_suffix(".md");
        name.starts_with('.') || GUIDES.iter().any(|one| Some(one.name) == guide)
    };
    let mut strays: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_str().is_some_and(is_taken))
        .map(|entry| shown(&entry.path()))
        .collect();
    strays.sort();
    for stray in strays {
        eprintln!(
            "hard-eng: {stray} has the name of no guide, so no one reads it. Next step: give it the name of a guide, such as plan.md, which `hard-eng read` lists."
        );
    }
}

fn unread(path: &Path, why: &str) -> String {
    format!(
        "{} cannot be read: {why}. Next step: make it a readable text file.",
        shown(path)
    )
}

/// The folder whose own lines are shown when no `--root` names one.
fn project_here() -> PathBuf {
    let here = PathBuf::from(".");
    match hook::project_of(&here) {
        Ok(found) => found.unwrap_or(here),
        Err(why) => {
            eprintln!("hard-eng: own lines are looked for in this folder only. {why}");
            here
        }
    }
}

fn told(result: Result<String, String>) -> ExitCode {
    match result {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("hard-eng: {why}");
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let (words, root) = match words {
        [rest @ .., "--root", root] => (rest, Some(*root)),
        _ => (words, None),
    };
    match words {
        [] => {
            print!("{}", list());
            ExitCode::SUCCESS
        }
        ["web", words @ ..] if !words.iter().any(|word| word.starts_with('-')) => {
            told(search(&WEB, words))
        }
        ["makers", words @ ..] if !words.iter().any(|word| word.starts_with('-')) => {
            told(search(&MAKERS, words))
        }
        [name] if name.contains('/') => told(web_guide::text(name)),
        [name] if let Some(page) = PAGES.iter().find(|page| page.name == *name) => {
            print!("{}", page.text);
            ExitCode::SUCCESS
        }
        [name] if !name.starts_with('-') => {
            let Some(guide) = GUIDES.iter().find(|guide| guide.name == *name) else {
                if let Some(found) = web_guide::by_last_word(name) {
                    return told(web_guide::text(&found));
                }
                eprint!(
                    "hard-eng: there is no guide {}. Next step: choose one of these.\n{}",
                    shown(Path::new(name)),
                    list()
                );
                return ExitCode::FAILURE;
            };
            print!("{}", guide.text);
            let root = root.map_or_else(project_here, PathBuf::from);
            match own(&root, guide.name) {
                Ok(lines) => {
                    if let Some(lines) = lines {
                        println!("\nLines of this project:\n{}", lines.trim_end());
                    }
                    name_strays(&root);
                    ExitCode::SUCCESS
                }
                Err(why) => {
                    eprintln!("hard-eng: {why}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("usage: hard-eng {}", crate::cli::usage_of("read"));
            ExitCode::from(2)
        }
    }
}
