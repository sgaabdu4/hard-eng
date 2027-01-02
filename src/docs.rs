//! What the documents of a project say about its files, scripts and pages, judged at the head and at the base.

mod commands;
mod names;
mod page;

use crate::by_tool::ByTool;
use crate::git::{self, Change, GitError, Texts};
use crate::missing::OTHERS;
use crate::own_rules::Group;
use crate::rules;
use crate::work::{CheckError, has_modules_folder};
use commands::Manifests;
use names::{is_forbidden, made_in, names_in};
use page::{Code, Page};
use percent_encoding::percent_decode_str;
use serde_json::Value;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const LINK: &str = "doc-link";
const REMOVED: &str = "doc-removed-name";
const NOT_NAMED: &str = "doc-not-named";
const SKILL: &str = "skill-form";
const SIZE: &str = "agent-text-size";
/// The rules that read each document.
pub(crate) const RULES: [&str; 3] = [LINK, REMOVED, NOT_NAMED];

const CORE: [&str; 9] = [
    "agents.md",
    "agents.override.md",
    "architecture.md",
    "claude.md",
    "contributing.md",
    "design.md",
    "product.md",
    "readme.md",
    "ui-library.md",
];
/// Claude Code loads these pages like a CLAUDE.md.
const CLAUDE_RULES: &str = ".claude/rules/";
const COPILOT: &str = ".github/copilot-instructions.md";
const PLANS: [&str; 3] = ["docs/plans/", "docs/planning/", "features/"];
const HISTORY: [&str; 7] = [
    "adr",
    "adrs",
    "changelog",
    "changelogs",
    "decisions",
    "handover",
    "handovers",
];
/// Folders with one page for each decision.
const DECISIONS: [&str; 3] = ["adr", "adrs", "decisions"];
/// Folders whose documents speak of the project that a user will make from them.
const TEMPLATES: [&str; 2] = ["template", "templates"];
/// Folders of tests and their data, whose pages a test reads by itself.
const TESTS: [&str; 7] = [
    "__mocks__",
    "__snapshots__",
    "__tests__",
    "e2e",
    "spec",
    "test",
    "tests",
];
/// Folders whose pages are found by their place.
const FOUND: [&str; 2] = ["pull_request_template", "rfcs"];
/// Names that a reader or a host looks for without a link, next to the core documents.
const KNOWN: [&str; 30] = [
    "_coverpage.md",
    "_navbar.md",
    "_sidebar.md",
    "agent.md",
    "authors.md",
    "changes.md",
    "code_of_conduct.md",
    "codeowners.md",
    "contributors.md",
    "credits.md",
    "decision.md",
    "gemini.md",
    "governance.md",
    "history.md",
    "index.md",
    "install.md",
    "issue_template.md",
    "maintainers.md",
    "news.md",
    "plan.md",
    "pull_request_template.md",
    "release_notes.md",
    "releases.md",
    "roadmap.md",
    "summary.md",
    "support.md",
    "third_party_notices.md",
    "todo.md",
    "upgrading.md",
    "warp.md",
];
/// Starts of such names, with any end: `LICENSE-MIT.md`, `CHANGELOG-2.md`.
const KNOWN_STARTS: [&str; 7] = [
    "changelog",
    "license",
    "notice",
    "privacy",
    "security",
    "skill",
    "terms",
];
/// Codes of languages into which a README is often translated.
const LANGUAGES: [&str; 74] = [
    "af", "ar", "az", "be", "bg", "bn", "bs", "ca", "cs", "cy", "da", "de", "el", "en", "eo", "es",
    "et", "eu", "fa", "fi", "fil", "fr", "ga", "gl", "he", "hi", "hr", "hu", "hy", "id", "is",
    "it", "ja", "ka", "kk", "km", "kn", "ko", "ky", "lo", "lt", "lv", "mk", "ml", "mn", "mr", "ms",
    "my", "nb", "ne", "nl", "no", "pa", "pl", "pt", "ro", "ru", "si", "sk", "sl", "sq", "sr", "sv",
    "sw", "ta", "te", "th", "tl", "tr", "uk", "ur", "uz", "vi", "zh",
];
const REQUIREMENTS: &str = "docs/requirements.md";
const SKILLS: [&str; 3] = [".agents/skills/", ".claude/skills/", ".codex/skills/"];
/// Files in which an installer lists the skills that it wrote.
const RECORDS: [&str; 2] = [".hooks/hard-eng-source.json", "skills-lock.json"];
const DESCRIPTION: usize = 1024;
/// The most bytes of a text that a host puts whole into a session.
const LOADED_BYTES: usize = 8_000;
/// Files that a host loads into each session.
const INSTRUCTIONS: [&str; 3] = ["agents.md", "agents.override.md", "claude.md"];
/// Codex cuts the middle out of a longer answer of a tool, and a page of a skill is read by one.
const PAGE_BYTES: usize = 36_000;
/// Words that stand for an address in an example.
const EXAMPLES: [&str; 4] = ["href", "link", "path", "url"];
/// Words of a program that lists the files of a folder.
const LISTS: [&str; 7] = [
    "glob", "iterdir", "listdir", "read_dir", "readdir", "scandir", "walk",
];
/// Endings of programs, next to those of JavaScript and TypeScript.
const PROGRAMS: [&str; 10] = [
    "astro", "dart", "go", "php", "py", "rb", "rs", "sh", "svelte", "vue",
];
/// No system opens a longer path, so such a link is dead and nobody is asked about it.
const PATH_BYTES: usize = 4096;
/// How many names one start of Git looks for.
const NAMES: usize = 1000;

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn beside(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        return name.to_owned();
    }
    format!("{folder}/{name}")
}

fn is_page(path: &str) -> bool {
    path.ends_with(".md")
}

/// A page that describes the project of today: no plan, no history, no example and nothing in a dot folder.
fn is_living(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let is_left_out = |part: &str| {
        part.starts_with('.') || [&HISTORY[..], &OTHERS, &TEMPLATES].concat().contains(&part)
    };
    !PLANS.iter().any(|folder| path.starts_with(folder))
        && !folder_of(&path).split('/').any(is_left_out)
}

fn is_core(path: &str) -> bool {
    path == COPILOT
        || path.starts_with(CLAUDE_RULES) && is_page(path)
        || CORE.contains(&name_of(path).to_ascii_lowercase().as_str()) && is_living(path)
}

/// The folder of the skill that holds the path.
fn skill_of(path: &str) -> Option<&str> {
    let root = SKILLS.iter().find(|root| path.starts_with(**root))?;
    let (name, _) = path.get(root.len()..)?.split_once('/')?;
    path.get(..root.len() + name.len())
}

/// A page that a skill copies into another project, or data of its own tests.
fn is_sample(skill: &str, path: &str) -> bool {
    let below = path.get(skill.len()..).unwrap_or_default();
    let below = below.trim_start_matches('/').to_ascii_lowercase();
    let is_of_others = |part: &str| TEMPLATES.contains(&part) || OTHERS.contains(&part);
    let stem = name_of(&below).trim_end_matches(".md");
    folder_of(&below).split('/').any(is_of_others)
        || ["-template", "_template", ".template"]
            .iter()
            .any(|end| stem.ends_with(end))
}

/// A core document, or a page in the folder of a skill.
pub(crate) fn is_document(path: &str) -> bool {
    let is_of_skill = || skill_of(path).is_some_and(|skill| !is_sample(skill, path));
    is_page(path) && !has_modules_folder(path) && is_of_skill() || is_core(path)
}

/// A page in a folder of decisions.
fn is_decision(path: &str) -> bool {
    let folder = folder_of(path).to_ascii_lowercase();
    is_page(path) && !path.starts_with('.') && folder.split('/').any(|it| DECISIONS.contains(&it))
}

/// The lines outside code blocks and comments, with their number.
fn prose(text: &str) -> impl Iterator<Item = (u32, &str)> {
    let mut end: Option<&str> = None;
    (1..).zip(text.lines()).filter(move |(_, line)| {
        let line = line.trim();
        if let Some(mark) = end {
            let is_over = if mark == "-->" {
                line.contains(mark)
            } else {
                line.starts_with(mark)
            };
            if is_over {
                end = None;
            }
            return false;
        }
        end = ["```", "~~~"]
            .into_iter()
            .find(|mark| line.starts_with(mark));
        if line.starts_with("<!--") {
            end = (!line.contains("-->")).then_some("-->");
            return false;
        }
        end.is_none()
    })
}

/// A status line without a date in front that names its month, such as `Jan 20, 2026: Accepted` or `20 January 2026`.
fn after_date(line: &str) -> &str {
    const MONTHS: &str = "january february march april may june july august september october november december \
        jan feb mar apr jun jul aug sep sept oct nov dec";
    let is_month = |word: &str| MONTHS.split_whitespace().any(|month| month == word);
    let (mut has_month, mut has_day, mut has_year) = (false, false, false);
    let mut rest = line;
    loop {
        let from = rest.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
        let word = from
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or_default();
        let after = from.strip_prefix(word).unwrap_or_default();
        let number = ["st", "nd", "rd", "th"]
            .iter()
            .find_map(|end| word.strip_suffix(end))
            .unwrap_or(word);
        if is_month(word) {
            has_month = true;
        } else if !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) {
            has_year |= number.len() == 4;
            has_day |= number.len() < 3;
        } else {
            break;
        }
        rest = after;
    }
    if has_month && has_day && has_year {
        rest
    } else {
        line
    }
}

/// The files and folders that a decision holds for, with their line. Only one form counts: `Applies to: `src/pay/`, `src/bill.ts``. A decision that no longer counts holds for none.
/// The second value says that nobody accepted the page yet: its status says proposed or draft, and no line of it starts with a word that accepts.
/// The status is the `Status` section, or a `Status` line above the first section.
fn holds_for(text: &str) -> (Vec<(u32, &str)>, bool) {
    const OVER: [&str; 5] = [
        "superseded",
        "deprecated",
        "obsolete",
        "rejected",
        "withdrawn",
    ];
    // Marks of a list, a table, a quote and a number, such as `1. Status`.
    const AROUND: [char; 16] = [
        '-', '|', ' ', '>', '.', ')', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9',
    ];
    let bare = |line: &str| {
        line.replace(['*', '#', '_'], "")
            .trim()
            .to_ascii_lowercase()
    };
    // What stands behind the name of a line, such as `Status:` or a heading `Status`.
    let after = |line: &str, name: &str| {
        let line = bare(line);
        let rest = line.trim_start_matches(AROUND).strip_prefix(name)?;
        let is_named = rest.is_empty() || rest.trim_start().starts_with([':', '|']);
        is_named.then(|| rest.trim_matches([':', '|', ' ']).to_owned())
    };
    let is_over = |status: &str| {
        // "Accepted; the rights are superseded in part by 6" still holds, and so does "parts superseded by 6".
        // "As part of other work" names no part of the decision.
        let is_end = |clause: &str| {
            clause.starts_with("replaced") || OVER.iter().any(|word| clause.contains(word))
        };
        let names_a_part = |clause: &str| {
            let words: Vec<&str> = clause
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect();
            words.iter().enumerate().any(|(at, word)| {
                let is_as_part = at > 0 && words[at - 1] == "as" && *word == "part";
                ["part", "parts", "partly", "partially"].contains(word) && !is_as_part
            })
        };
        let is_in_part = status.starts_with("accepted")
            && status
                .split(';')
                .any(|clause| is_end(clause) && names_a_part(clause));
        if is_in_part {
            return false;
        }
        status.starts_with("replaced")
            || OVER.iter().any(|word| status.contains(word))
            || ["replaced by", "replaced with"]
                .iter()
                .any(|word| status.contains(word))
    };
    // A line of its own that names the later decision, such as `> Superseded by 4` or the field `superseded-by: 4`.
    let is_followed = |line: &str| {
        let line = bare(line).replace('-', " ");
        let rest = line.trim_start_matches(AROUND).strip_prefix("superseded");
        let rest = rest.and_then(|rest| rest.trim_start().strip_prefix("by"));
        rest.is_some_and(|by| by.contains(|c: char| c.is_ascii_digit()) || by.contains(".md"))
    };
    let mut places = Vec::new();
    // Below the bare word stands the history of the status, up to the next heading.
    let mut in_status = false;
    let mut is_title = false;
    let mut in_body = false;
    // The first heading is the title, at any level, where no status stands before it.
    let mut is_begun = false;
    let mut counts_section = false;
    let mut says_proposed = false;
    let mut says_accepted = false;
    for (at, line) in prose(text).filter(|(_, line)| !line.trim().is_empty()) {
        let is_underline = ["---", "==="].iter().any(|mark| line.starts_with(mark));
        if line.starts_with('#') || is_underline && !is_title {
            in_status = false;
        }
        let status = after(line, "status");
        // A `Status` line in the body below a section names a state of the work, not of the decision.
        let is_own = status.is_some() && (!in_body || line.starts_with('#'));
        in_body |= is_begun && line.starts_with("##");
        is_begun |= line.starts_with('#') || line.starts_with("===") || status.is_some();
        if status.as_deref() == Some("") {
            counts_section = is_own;
        }
        in_status |= status.as_deref() == Some("");
        let counts = is_own || in_status && counts_section;
        let told = status.or_else(|| in_status.then(|| bare(line)));
        let told = told.filter(|_| counts);
        if is_followed(line) || told.as_deref().is_some_and(is_over) {
            return (Vec::new(), false);
        }
        if let Some(told) = told {
            // The status is the first word of its line, behind a list mark or a date. "Not yet accepted" accepts nothing.
            // Struck text no longer holds, and of states joined by an arrow the last one does.
            let kept: String = told.split("~~").step_by(2).collect();
            let last = kept.rsplit("->").next().unwrap_or_default();
            let last = last.rsplit('→').next().unwrap_or_default();
            let first = after_date(last.trim_start())
                .split(|c: char| !c.is_ascii_alphabetic())
                .find(|word| !word.is_empty())
                .unwrap_or_default();
            says_proposed |= ["proposed", "draft"]
                .iter()
                .any(|word| first.starts_with(word));
            says_accepted |= ["accepted", "approved", "adopted", "implemented"].contains(&first);
        }
        if after(line, "applies to").is_some() {
            places.extend(line.split('`').skip(1).step_by(2).map(|it| (at, it)));
        }
        is_title = after(line, "status").as_deref() == Some("");
    }
    (places, says_proposed && !says_accepted)
}

/// The decisions of `rev` that name a changed path or a folder above it, each with that name.
pub(crate) fn decisions_on(
    top: &Path,
    rev: &str,
    changed: &[String],
) -> Result<Vec<(String, String)>, GitError> {
    let files = git::readable_at(top, rev)?;
    let pages = files
        .iter()
        .filter(|page| is_decision(page) && !has_modules_folder(page));
    let pages: Vec<String> = pages.cloned().collect();
    let is_below = |path: &str, place: &str| {
        let rest = path.strip_prefix(place);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let mut found = Vec::new();
    for (page, text) in git::texts_at(top, rev, &pages)? {
        // A page that is no text holds for nothing, as in the other rules of this file.
        let Some(text) = std::str::from_utf8(&text).ok() else {
            continue;
        };
        let (places, is_proposed) = holds_for(text);
        if is_proposed {
            continue;
        }
        let named = places.into_iter().find(|(_, place)| {
            let part = place.trim_start_matches("./").trim_end_matches('/');
            // It counts from the package of the decision, or from the top folder. The nearest one that stands is meant.
            let folders = Path::new(&page).ancestors().skip(1);
            let above: Vec<String> = folders
                .filter_map(Path::to_str)
                .map(|folder| beside(folder, part))
                .collect();
            let stands = |place: &&String| files.iter().any(|file| is_below(file, place));
            let meant = above.iter().find(stands).or(above.last());
            !part.is_empty()
                && meant.is_some_and(|place| {
                    let place = git::plain_path(place.as_bytes());
                    changed.iter().any(|path| is_below(path, &place))
                })
        });
        if let Some((_, place)) = named {
            found.push((page, place.to_owned()));
        }
    }
    Ok(found)
}

/// Both texts of such a changed file are worth keeping for the rules of this file.
pub(crate) fn keeps(path: &str) -> bool {
    is_page(path) || commands::is_makefile(path)
}

/// The changed files, and all files of the head and of the base.
#[derive(Clone, Copy)]
pub(crate) struct Project<'a> {
    pub(crate) root: &'a Path,
    pub(crate) changes: &'a [Change],
    pub(crate) listed: &'a BTreeSet<String>,
    pub(crate) base_files: &'a [String],
}

impl Project<'_> {
    fn read(&self, path: &str) -> Option<String> {
        let bytes = git::read_project_file(self.root, path)?;
        String::from_utf8(bytes).ok()
    }

    /// The changed paths that can have a finding or cause one in an unchanged document.
    pub(crate) fn needs_documents(&self) -> bool {
        let mut pages = Vec::new();
        let mut is_cause = false;
        for Change { path, deleted } in self.changes {
            if has_modules_folder(path) {
                continue;
            }
            if *deleted || commands::is_manifest(path) {
                is_cause = true;
            } else if is_document(path) {
                return true;
            } else if is_page(path) {
                if self.base_files.contains(path) {
                    pages.push(path.as_str());
                } else if needs_a_name(path) {
                    return true;
                }
            }
        }
        if !is_cause && pages.is_empty() {
            return false;
        }
        if is_cause {
            let mut listed = self.listed.iter();
            return listed.any(|path| is_document(path) || is_decision(path));
        }
        let mut documents = self.listed.iter().filter(|path| is_document(path));
        documents.any(|document| self.has_heading_link(document, &pages))
    }

    fn has_heading_link(&self, document: &str, pages: &[&str]) -> bool {
        let is_hit = |target: &Target| {
            let is_one = |path: &String| pages.contains(&path.as_str());
            target.fragment.is_some() && target.paths.iter().any(is_one)
        };
        self.read(document)
            .filter(|text| text.contains(".md#"))
            .is_some_and(|text| {
                let page = Page::of(&text);
                let mut links = page.links.iter();
                links.any(|(_, link)| Target::of(document, link).as_ref().is_some_and(is_hit))
            })
    }
}

/// The place in the project that a link names. A page itself has no path.
struct Target {
    /// As written and with its percent signs read. One of them is enough.
    paths: Vec<String>,
    fragment: Option<String>,
    /// From the top of the project, which on a site is the top of the site.
    is_rooted: bool,
}

fn decoded(text: &str) -> String {
    percent_decode_str(text).decode_utf8_lossy().into_owned()
}

/// The path from the project root, or `None` when it leaves the project.
fn joined(folder: &str, path: &str) -> Option<String> {
    let from = if path.starts_with('/') { "" } else { folder };
    let mut parts: Vec<&str> = Vec::new();
    for part in from.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

impl Target {
    /// `None` for an address of another place and for text that only stands for an address.
    fn of(document: &str, link: &str) -> Option<Target> {
        let is_scheme = |start: &str| {
            start.starts_with(|sign: char| sign.is_ascii_alphabetic())
                && start
                    .chars()
                    .all(|sign| sign.is_ascii_alphanumeric() || matches!(sign, '+' | '.' | '-'))
        };
        let is_elsewhere = link.starts_with("//")
            || link
                .split_once(':')
                .is_some_and(|(start, _)| is_scheme(start));
        let is_example = link.contains(['{', '}', '<', '>', '$', '*', '|', '\\', '…'])
            || link.contains("...")
            || link.trim_start_matches("./").starts_with("path/to/")
            || EXAMPLES.contains(&link.to_ascii_lowercase().as_str());
        if link.is_empty() || is_elsewhere || is_example {
            return None;
        }
        let (rest, fragment) = match link.split_once('#') {
            Some((rest, fragment)) => (rest, Some(decoded(fragment))),
            None => (link, None),
        };
        let path = rest.split('?').next().unwrap_or_default();
        let mut paths = Vec::new();
        if !path.is_empty() {
            paths.push(joined(folder_of(document), path)?);
            paths.extend(joined(folder_of(document), &decoded(path)));
            paths.dedup();
        }
        Some(Target {
            paths,
            fragment,
            is_rooted: path.starts_with('/'),
        })
    }
}

/// The project at the head or at the base.
struct World<'a> {
    project: Project<'a>,
    texts: &'a BTreeMap<String, Texts>,
    changed: &'a BTreeSet<&'a str>,
    /// The commit of the base, and none at the head.
    base: Option<&'a str>,
    files: BTreeSet<&'a str>,
    manifests: OnceCell<Manifests>,
    /// The pages that a link with a heading leads to. `None` stands for one that is no text.
    pages: RefCell<BTreeMap<String, Option<Page>>>,
}

impl<'a> World<'a> {
    fn text(&self, path: &str) -> Option<String> {
        let known = self.texts.get(path);
        match self.base {
            None => known.map_or_else(|| self.project.read(path), |texts| Some(texts.now.clone())),
            Some(_) if !self.changed.contains(path) => self.project.read(path),
            Some(base) => match known {
                Some(texts) => texts.before.clone(),
                None => {
                    let bytes = git::blob_at(self.project.root, base, path).ok()?;
                    String::from_utf8(bytes).ok()
                }
            },
        }
    }

    fn has(&self, path: &str) -> bool {
        let below = format!("{path}/");
        path.is_empty()
            || self.files.contains(path)
            || self
                .files
                .range(below.as_str()..)
                .next()
                .is_some_and(|file| file.starts_with(&below))
    }

    /// A site can leave out the ending of a page.
    fn opens(&self, path: &str) -> bool {
        let stem = path.strip_suffix(".html").unwrap_or(path);
        self.has(path)
            || [".md", ".mdx"]
                .iter()
                .any(|end| self.files.contains(format!("{stem}{end}").as_str()))
    }

    fn has_heading(&self, path: &str, fragment: &str) -> bool {
        let mut pages = self.pages.borrow_mut();
        pages
            .entry(path.to_owned())
            .or_insert_with(|| self.text(path).map(|text| Page::of(&text)))
            .as_ref()
            .is_none_or(|page| page.has(fragment))
    }

    fn manifests(&self) -> &Manifests {
        self.manifests.get_or_init(|| Manifests::of(self))
    }
}

/// The names of code that the change took out of the project, for each core document that still holds them.
pub(crate) type Lost = BTreeMap<String, BTreeSet<String>>;

/// Names that a changed or deleted file made at the base and that stand in no file but Markdown now.
pub(crate) fn lost_names(
    project: Project<'_>,
    base: &str,
    tree: &str,
    texts: &BTreeMap<String, Texts>,
) -> Result<Lost, CheckError> {
    let mut lost = Lost::new();
    for path in project.listed.iter().filter(|path| is_core(path)) {
        let text = match texts.get(path) {
            Some(texts) => Some(texts.now.clone()),
            None => project.read(path),
        };
        let text = text.unwrap_or_default();
        let held: BTreeSet<String> = names_in(&text).map(str::to_owned).collect();
        if !held.is_empty() {
            lost.insert(path.clone(), held);
        }
    }
    if lost.is_empty() {
        return Ok(lost);
    }
    let deleted: BTreeSet<&str> = project
        .changes
        .iter()
        .filter(|change| change.deleted && !is_page(&change.path))
        .map(|change| change.path.as_str())
        .collect();
    let deleted = if deleted.is_empty() {
        BTreeMap::new()
    } else {
        git::deleted_texts(project.root, base, &deleted)?
    };
    let code = || texts.iter().filter(|(path, _)| !is_page(path));
    let mut gone: BTreeSet<&str> = deleted.values().flat_map(|text| made_in(text)).collect();
    gone.extend(
        code()
            .filter_map(|(_, texts)| texts.before.as_deref())
            .flat_map(made_in),
    );
    let now = code().flat_map(|(_, texts)| names_in(&texts.now));
    for name in now.chain(project.listed.iter().flat_map(|path| names_in(path))) {
        gone.remove(name);
    }
    for names in lost.values_mut() {
        names.retain(|name| gone.contains(name.as_str()));
    }
    let asked: BTreeSet<String> = lost.values().flatten().cloned().collect();
    let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
    for part in asked.chunks(NAMES) {
        let words = part.iter().copied();
        let standing = git::words_standing(project.root, tree, words, ":!*.md")?;
        for names in lost.values_mut() {
            names.retain(|name| !standing.contains(name));
        }
    }
    lost.retain(|_, names| !names.is_empty());
    Ok(lost)
}

/// One fault of a document, before the ignore rules and the links of the project are asked.
struct Fault {
    document: String,
    line: u32,
    rule: &'static str,
    /// What the text names. The same words at the base make the finding an old one.
    what: String,
    /// The paths that would excuse it when the project keeps them out of Git.
    absent: Vec<String>,
}

struct Removed {
    paths: BTreeSet<String>,
    /// The clone lacks older commits, so more paths can have been removed.
    is_cut: bool,
}

fn is_asked_of_history(world: &World<'_>, document: &str, path: &str) -> bool {
    path.contains('/') && name_of(path).contains('.') && world.changed.contains(document)
}

struct Reader<'a> {
    now: World<'a>,
    before: World<'a>,
    /// The files that an older commit removed, read when a changed document names a path that is not there.
    history: OnceCell<Removed>,
    /// The first document that names a path of which this clone cannot say if an older commit removed it.
    unknown: OnceCell<String>,
    lost: &'a Lost,
}

impl<'a> Reader<'a> {
    /// The change removed the path, or an older commit did and a changed document still names it.
    fn is_gone(&self, world: &World<'_>, document: &str, path: &str) -> bool {
        if path.is_empty() || world.has(path) {
            return false;
        }
        if world.base.is_none() && self.before.has(path) {
            return true;
        }
        is_asked_of_history(world, document, path) && self.history().paths.contains(path)
    }

    /// Whether only a commit that this clone does not hold could say that the path was removed.
    fn is_unknown(&self, world: &World<'_>, document: &str, path: &str) -> bool {
        world.base.is_none()
            && is_asked_of_history(world, document, path)
            && self.history().is_cut
            && Target::of(document, path).is_some()
    }

    fn history(&self) -> &Removed {
        let root = self.now.project.root;
        self.history.get_or_init(|| {
            let paths = git::removed_ever(root);
            Removed {
                is_cut: paths.is_err() || git::is_shallow(root),
                paths: paths.unwrap_or_default(),
            }
        })
    }

    fn links(&self, world: &World<'_>, document: &str, page: &Page, faults: &mut Vec<Fault>) {
        for (line, link) in &page.links {
            let Some(target) = Target::of(document, link) else {
                continue;
            };
            let opened = target.paths.iter().find(|path| world.opens(path));
            let is_site = |path: &String| {
                let top = path.split('/').next().unwrap_or_default();
                target.is_rooted && (top == path || !self.now.has(top) && !self.before.has(top))
            };
            if opened.is_none() && !target.paths.is_empty() {
                if !target.paths.iter().any(is_site) {
                    faults.push(Fault {
                        document: document.to_owned(),
                        line: *line,
                        rule: LINK,
                        what: link.clone(),
                        absent: target.paths,
                    });
                }
                continue;
            }
            let Some(fragment) = &target.fragment else {
                continue;
            };
            let has_heading = match opened {
                None => page.has(fragment),
                Some(path) if is_page(path) => world.has_heading(path, fragment),
                Some(_) => true,
            };
            if !has_heading {
                faults.push(Fault {
                    document: document.to_owned(),
                    line: *line,
                    rule: LINK,
                    what: link.clone(),
                    absent: Vec::new(),
                });
            }
        }
    }

    /// The removed file or folder that a word of the document names, beside it or from the project root.
    fn removed(
        &self,
        world: &World<'_>,
        document: &str,
        word: &str,
        is_whole_span: bool,
    ) -> Option<String> {
        let word = word.trim_matches(['"', '\'', '(', ')', ',', ';', '[', ']']);
        let word = word.split('#').next().unwrap_or_default();
        let word = word.split_once(':').map_or(word, |(path, line)| {
            if line.starts_with(|sign: char| sign.is_ascii_digit()) {
                path
            } else {
                word
            }
        });
        let word = word.trim_end_matches(['.', ',', ':']);
        let is_bare = !word.contains('/');
        // A drawing of folders in a code block names each one without the folders above it.
        if !is_whole_span && !word.trim_end_matches('/').contains('/') && !word.contains('.') {
            return None;
        }
        let is_route = word.starts_with('/') && !name_of(word.trim_end_matches('/')).contains('.');
        if is_route {
            return None;
        }
        let near = joined(folder_of(document), word)?;
        let end = format!("/{}", word.trim_start_matches("./").trim_end_matches('/'));
        let inside = format!("{end}/");
        let stands = || {
            let mut files = world.files.iter();
            files.any(|file| file.ends_with(&end) || file.contains(&inside))
        };
        let path = if self.is_gone(world, document, &near) {
            near
        } else {
            let top = joined("", word)?;
            if world.has(&near) {
                return None;
            }
            if !self.is_gone(world, document, &top) {
                let is_open = !is_bare && !world.has(&top);
                if is_open && self.is_unknown(world, document, word) && !stands() {
                    self.unknown.get_or_init(|| document.to_owned());
                }
                return None;
            }
            top
        };
        if is_bare {
            // Such a name also stands for the kind of file, in a rule about all of them.
            if INSTRUCTIONS.contains(&word.to_ascii_lowercase().as_str()) {
                return None;
            }
            let is_file = self.before.files.contains(path.as_str());
            let is_shared = || world.files.iter().any(|file| name_of(file) == word);
            return (is_file && !is_shared()).then_some(path);
        }
        (!stands()).then_some(path)
    }

    fn removed_names(
        &self,
        world: &World<'_>,
        document: &str,
        page: &Page,
        faults: &mut Vec<Fault>,
    ) {
        for code in &page.code {
            let words: Vec<&str> = code.text.split_whitespace().collect();
            let is_whole_span = code.span.is_some() && words.len() == 1;
            for word in words {
                if !code.span.is_some() && !word.contains('/') {
                    continue;
                }
                if let Some(path) = self.removed(world, document, word, is_whole_span) {
                    faults.push(Fault {
                        document: document.to_owned(),
                        line: code.line,
                        rule: REMOVED,
                        what: path.clone(),
                        absent: vec![path],
                    });
                }
            }
        }
    }

    fn lost_names(&self, document: &str, text: &str, page: &Page, faults: &mut Vec<Fault>) {
        let Some(lost) = self.lost.get(document) else {
            return;
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let is_asked = |code: &&Code| {
            let span = code.span.as_ref();
            span.is_some_and(|span| !is_forbidden(text, span))
        };
        for code in page.code.iter().filter(is_asked) {
            // A path is the matter of the removed files.
            let words = code.text.split(|sign: char| !is_in_word(sign));
            let words = words.filter(|word| !word.contains('/'));
            for name in words.flat_map(names_in).filter(|name| lost.contains(*name)) {
                faults.push(Fault {
                    document: document.to_owned(),
                    line: code.line,
                    rule: REMOVED,
                    what: name.to_owned(),
                    absent: Vec::new(),
                });
            }
        }
    }

    /// Each place of an unchanged or changed decision whose last file the change removed.
    fn decisions(&self, faults: &mut Vec<Fault>) {
        let world = &self.now;
        for document in world.files.iter().filter(|path| is_decision(path)) {
            let Some(text) = world.text(document) else {
                continue;
            };
            for (line, place) in holds_for(&text).0 {
                let part = place.trim_start_matches("./").trim_end_matches('/');
                if part.is_empty() {
                    continue;
                }
                // It counts from the package of the decision, or from the top folder.
                let folders = Path::new(document).ancestors().skip(1);
                let above = folders.filter_map(Path::to_str);
                let mut had = above
                    .map(|folder| beside(folder, part))
                    .filter(|path| self.before.has(path));
                // The page does not say which of them it means, so one that stands is enough.
                let first = had.next();
                let is_gone = |path: &String| !world.has(path) && !had.any(|path| world.has(&path));
                if let Some(path) = first.filter(is_gone) {
                    faults.push(Fault {
                        document: (*document).to_owned(),
                        line,
                        rule: REMOVED,
                        what: place.to_owned(),
                        absent: vec![path],
                    });
                }
            }
        }
    }

    fn commands(&self, world: &World<'_>, document: &str, page: &Page, faults: &mut Vec<Fault>) {
        for code in page.code.iter().filter(|code| code.span.is_some()) {
            for command in commands::named(&code.text) {
                let had =
                    || world.base.is_none() && self.before.manifests().hold(document, &command);
                if world.manifests().lack(world, document, &command, had) {
                    faults.push(Fault {
                        document: document.to_owned(),
                        line: code.line,
                        rule: REMOVED,
                        what: command.name.clone(),
                        absent: Vec::new(),
                    });
                }
            }
        }
    }

    fn document(&self, world: &World<'_>, path: &str, text: &str, faults: &mut Vec<Fault>) {
        let page = Page::of(text);
        self.links(world, path, &page, faults);
        if !is_core(path) {
            return;
        }
        self.removed_names(world, path, &page, faults);
        self.commands(world, path, &page, faults);
        if world.base.is_none() {
            self.lost_names(path, text, &page, faults);
        }
    }

    /// The paths that are no part of the project on purpose: ignored ones, those in a submodule and those behind a link out of it.
    fn kept_out(&self, faults: &[Fault]) -> Result<BTreeSet<String>, CheckError> {
        let root = self.now.project.root;
        let paths: BTreeSet<&String> = faults.iter().flat_map(|fault| &fault.absent).collect();
        let mut kept_out = BTreeSet::new();
        if paths.is_empty() {
            return Ok(kept_out);
        }
        let modules = git::submodules(root)?;
        let is_inside = |path: &str| {
            modules.iter().any(|module| {
                path.strip_prefix(module.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        };
        let mut open = Vec::new();
        for path in paths {
            if path.len() > PATH_BYTES {
                continue;
            }
            match real(root, path) {
                Some(real) if !is_inside(&real) && !self.now.opens(&real) => {
                    open.push((real, path));
                }
                _ => {
                    kept_out.insert(path.clone());
                }
            }
        }
        let both = |(real, _): &(String, &String)| [(real.clone(), false), (real.clone(), true)];
        let ignored = git::ignored(root, &open.iter().flat_map(both).collect::<Vec<_>>());
        let is_ignored = |(real, _): &(String, &String)| ignored.contains(real);
        let left = open.into_iter().filter(is_ignored);
        kept_out.extend(left.map(|(_, path)| path.clone()));
        Ok(kept_out)
    }

    /// The added pages that no other file names, neither by the file name nor as `folder/name` without the ending.
    fn not_named(&self, tree: &str) -> Result<BTreeSet<String>, CheckError> {
        let project = &self.now.project;
        let has_header = |path: &&str| {
            let text = self.now.text(path);
            text.is_none_or(|text| text.trim_start_matches('\u{feff}').starts_with("---"))
        };
        let sites = site_folders(&self.now.files, |path| self.now.text(path));
        let pages: Vec<&str> = project
            .changes
            .iter()
            .filter(|change| !change.deleted)
            .map(|change| change.path.as_str())
            .filter(|path| needs_a_name(path) && !self.before.files.contains(path))
            .filter(|path| !sites.iter().any(|site| path.starts_with(site.as_str())))
            .filter(|path| git::is_project_file(project.root, path) && !has_header(path))
            .collect();
        let assets = self.asset_folders(!pages.is_empty());
        let pages: Vec<&str> = pages
            .into_iter()
            .filter(|page| !assets.contains(folder_of(page)))
            .collect();
        let mut words: BTreeSet<String> = BTreeSet::new();
        for page in &pages {
            words.extend(self::words(page));
        }
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let is_written_as_is = |sign: char| sign.is_ascii_alphanumeric() || "_.+-/".contains(sign);
        // A link can write other signs with `%` or as an HTML entity, so such a file is read too.
        let is_coded = !words.iter().all(|word| word.chars().all(is_written_as_is));
        let coded = ["%", "&"].into_iter().filter(|_| is_coded);
        let asked: Vec<&str> = words.iter().copied().chain(coded).collect();
        let mut files = BTreeSet::new();
        for part in asked.chunks(NAMES) {
            files.extend(git::files_holding(
                project.root,
                tree,
                part.iter().copied(),
                ".",
            )?);
        }
        let mut readers: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        for file in &files {
            let Some(text) = project.read(file) else {
                continue;
            };
            let targets = if is_page(file) && text.contains(['%', '&']) {
                link_targets(&text)
            } else {
                String::new()
            };
            for word in words.iter().filter(|word| !is_plain(word)) {
                if text.contains(word) || targets.contains(word) {
                    readers.entry((*word).to_owned()).or_default().insert(file);
                }
            }
            for word in named_in(&text) {
                if words.binary_search(&word.as_str()).is_ok() {
                    readers.entry(word).or_default().insert(file);
                }
            }
        }
        let is_named = |page: &str| {
            self::words(page).iter().any(|word| {
                readers
                    .get(word)
                    .is_some_and(|files| files.iter().any(|file| *file != page))
            })
        };
        let mut left: BTreeSet<String> = pages
            .into_iter()
            .filter(|page| !is_named(page))
            .map(str::to_owned)
            .collect();
        let names: BTreeSet<&str> = left.iter().flat_map(|page| folders(page)).collect();
        let (listed, held) = self.listed_folders(tree, &names)?;
        left.retain(|page| {
            !held.contains(name_of(folder_of(page)))
                && !folders(page).any(|folder| listed.contains(folder))
        });
        let linked = self.linked_folders(tree, &left)?;
        left.retain(|page| {
            let files = linked.get(folder_of(page));
            !files.is_some_and(|files| files.iter().any(|file| file != page))
        });
        Ok(left)
    }

    /// The folders that a `pubspec.yaml` puts into its app as a whole.
    fn asset_folders(&self, is_asked: bool) -> BTreeSet<String> {
        let files = self.now.files.iter().filter(|_| is_asked);
        let manifests = files.filter(|path| name_of(path) == "pubspec.yaml");
        let texts = manifests.filter_map(|path| Some((folder_of(path), self.now.text(path)?)));
        texts
            .flat_map(|(home, text)| {
                let entries = text.lines().filter_map(|line| {
                    let entry = line.trim().strip_prefix("- ")?.trim();
                    let entry = entry.strip_prefix("path:").unwrap_or(entry);
                    let entry = entry.trim().trim_matches(['"', '\'']);
                    Some(beside(home, entry.strip_suffix('/')?))
                });
                entries.collect::<Vec<_>>()
            })
            .collect()
    }

    /// The folders of the pages that a link of a Markdown file leads to, each with these files.
    fn linked_folders(
        &self,
        tree: &str,
        pages: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, BTreeSet<String>>, CheckError> {
        let project = &self.now.project;
        let folders: BTreeSet<&str> = pages
            .iter()
            .map(|page| folder_of(page))
            .filter(|folder| !folder.is_empty())
            .collect();
        let mut linked: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        if folders.is_empty() {
            return Ok(linked);
        }
        // A link can write the name with `%` or as an HTML entity.
        let names = folders.iter().map(|folder| name_of(folder));
        for file in git::files_holding(project.root, tree, names.chain(["%", "&"]), ".")? {
            let Some(text) = project.read(&file).filter(|_| is_page(&file)) else {
                continue;
            };
            for (_, link) in Page::of(&text).links {
                let paths = Target::of(&file, &link).map(|target| target.paths);
                let named = paths.into_iter().flatten();
                for folder in named.filter(|path| folders.contains(path.as_str())) {
                    linked.entry(folder).or_default().insert(file.clone());
                }
            }
        }
        Ok(linked)
    }

    /// The folders that a line of a program lists by name, so it reads each page in them.
    /// Then those that a program which reads a folder holds as a whole quoted string.
    fn listed_folders(
        &self,
        tree: &str,
        folders: &BTreeSet<&str>,
    ) -> Result<(BTreeSet<String>, BTreeSet<String>), CheckError> {
        let project = &self.now.project;
        let mut listed = BTreeSet::new();
        let mut held = BTreeSet::new();
        if folders.is_empty() {
            return Ok((listed, held));
        }
        let words = LISTS.into_iter().chain(["Glob", ".md`"]);
        for file in git::files_holding(project.root, tree, words, ".")? {
            let ending = file.rsplit_once('.').map_or("", |(_, ending)| ending);
            let is_code = crate::tsc::is_source(&file) || PROGRAMS.contains(&ending);
            let Some(text) = project.read(&file).filter(|_| is_code) else {
                continue;
            };
            for line in text.lines().filter(|line| lists_pages(line)) {
                let literals = line.split(['"', '\'', '`']).skip(1).step_by(2);
                let known = literals.map(|text| {
                    let top = text.split('*').next().unwrap_or_default();
                    name_of(top.trim_end_matches('/'))
                });
                listed.extend(
                    known
                        .filter(|name| folders.contains(name))
                        .map(str::to_owned),
                );
            }
            let reads = |line: &str| {
                lists_pages(line) || line.contains("Glob(") || templates(line).next().is_some()
            };
            if !text.lines().any(reads) {
                continue;
            }
            let is_held = |folder: &&&str| {
                ['"', '\'', '`'].iter().any(|quote| {
                    text.contains(&format!("{quote}{folder}{quote}"))
                        || text.contains(&format!("{quote}{folder}/{quote}"))
                })
            };
            held.extend(folders.iter().filter(is_held).map(|it| (*it).to_owned()));
            let before_name = text.lines().flat_map(templates).filter_map(|template| {
                let (path, _) = template.split_once("/${")?;
                folders.get(name_of(path))
            });
            held.extend(before_name.map(|it| (*it).to_owned()));
        }
        Ok((listed, held))
    }
}

/// The targets of the links of a page as its parser reads them, with percent signs read, one on each line.
fn link_targets(text: &str) -> String {
    let links = Page::of(text).links;
    let targets: Vec<String> = links.iter().map(|(_, link)| decoded(link)).collect();
    targets.join("\n")
}

/// The path with each symbolic link on it followed, or `None` when a link leads out of the project or to nothing.
fn real(root: &Path, path: &str) -> Option<String> {
    let mut folder = String::new();
    let link = path.split('/').find_map(|part| {
        folder = beside(&folder, part);
        root.join(&folder).is_symlink().then(|| folder.clone())
    });
    let Some(link) = link else {
        return Some(path.to_owned());
    };
    let real = root.join(&link).canonicalize().ok()?;
    let inside = git::path_text(real.strip_prefix(root).ok()?).ok()?;
    joined(inside, path.get(link.len()..)?.trim_start_matches('/'))
}

/// The folders whose pages a documentation site of the project lists by itself, each with its end `/`.
fn site_folders(files: &BTreeSet<&str>, read: impl Fn(&str) -> Option<String>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for file in files.iter().filter(|file| !has_modules_folder(file)) {
        let (folder, name) = (folder_of(file), name_of(file));
        let stem = name.split_once('.').map_or(name, |(stem, _)| stem);
        let is_site_folder = ["doc", "docs", "site", "website"]
            .contains(&name_of(folder).to_ascii_lowercase().as_str());
        let under = |at: &str, below: &str| format!("{}/", beside(at, below));
        let is_index = stem == "index" && name_of(folder) == "config";
        let config = if is_index { folder_of(folder) } else { folder };
        if name_of(config) == ".vitepress" && (stem == "config" || is_index) {
            let top = folder_of(config);
            if top.is_empty() {
                found.insert(under("", "docs"));
            } else {
                found.insert(format!("{top}/"));
            }
        } else if name == "_sidebar.md" && !folder.is_empty() {
            found.insert(format!("{folder}/"));
        } else if matches!(name, "_sidebar.md" | "mkdocs.yml" | "mkdocs.yaml")
            || matches!(stem, "docusaurus" | "rspress") && name.contains(".config.")
        {
            found.insert(under(folder, "docs"));
            found.insert(under(folder, "versioned_docs"));
            if stem == "mkdocs" {
                let text = read(file).unwrap_or_default();
                let mut lines = text.lines();
                if let Some(value) = lines.find_map(|line| line.strip_prefix("docs_dir:")) {
                    let value = value.split('#').next().unwrap_or_default();
                    let value = value.trim().trim_matches(['"', '\'']);
                    let below = joined(folder, value).filter(|below| !below.is_empty());
                    found.extend(below.map(|below| format!("{below}/")));
                }
            }
            if is_site_folder {
                found.insert(format!("{folder}/"));
                if stem == "docusaurus" {
                    found.insert(under(folder_of(folder), "docs"));
                }
            }
        }
    }
    found
}

/// A page outside the well known names and folders, which a person finds only through a name in another file.
fn needs_a_name(path: &str) -> bool {
    let name = name_of(path).to_ascii_lowercase();
    is_page(path)
        && is_living(path)
        && !path.eq_ignore_ascii_case(REQUIREMENTS)
        && !folder_of(path).split('/').any(|part| {
            let part = part.to_ascii_lowercase();
            TESTS.contains(&part.as_str()) || FOUND.contains(&part.as_str())
        })
        && !is_translation(&name)
        && !KNOWN_STARTS.iter().any(|start| name.starts_with(start))
        && !CORE.contains(&name.as_str())
        && !KNOWN.contains(&name.as_str())
}

/// `readme.de.md` and `readme.zh-cn.md`.
fn is_translation(name: &str) -> bool {
    let language = name
        .strip_prefix("readme.")
        .and_then(|rest| rest.strip_suffix(".md"));
    language.is_some_and(|language| {
        let (main, region) = language.split_once(['-', '_']).unwrap_or((language, "xx"));
        let is_region = region.len() == 2 && region.chars().all(|sign| sign.is_ascii_alphabetic());
        LANGUAGES.contains(&main) && (is_region || matches!(region, "hans" | "hant"))
    })
}

/// The folder of the page and the one above it.
fn folders(page: &str) -> impl Iterator<Item = &str> {
    let parts = folder_of(page).rsplit('/').take(2);
    parts.filter(|part| !part.is_empty())
}

/// Whether the line calls a function that lists files, with no pattern for files of another kind.
fn lists_pages(line: &str) -> bool {
    let is_call = |word: &&str| {
        line.split(word).skip(1).any(|rest| {
            rest.trim_start_matches(|sign: char| sign.is_ascii_alphanumeric() || sign == '_')
                .starts_with('(')
        })
    };
    LISTS.iter().any(is_call) && (!line.contains('*') || line.contains(".md"))
}

/// The template strings of the line that build the name of a page.
fn templates(line: &str) -> impl Iterator<Item = &str> {
    let strings = line.split('`').skip(1).step_by(2);
    strings.filter(|text| text.contains("${") && text.contains(".md"))
}

fn is_in_word(sign: char) -> bool {
    sign.is_alphanumeric() || matches!(sign, '_' | '.' | '+' | '-' | '%' | '/')
}

fn is_plain(word: &str) -> bool {
    !word.contains('%') && word.chars().all(is_in_word)
}

/// The two forms in which another file can name the page.
fn words(page: &str) -> Vec<String> {
    let stem = page.strip_suffix(".md").unwrap_or(page);
    let folder = name_of(folder_of(page));
    let mut words = vec![name_of(page).to_owned()];
    if !folder.is_empty() {
        words.push(format!("{folder}/{}", name_of(stem)));
    }
    words
}

/// Each file name in the text, and the last two parts of each path without the ending of a page.
fn named_in(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for word in text.split(|sign: char| !is_in_word(sign)) {
        if !word.contains('/') && !word.contains(".md") {
            continue;
        }
        let word = decoded(word);
        for word in [
            word.trim_matches(['.', '/']),
            word.trim_matches(['.', '/', '_', '-', '+']),
        ] {
            found.insert(name_of(word).to_owned());
            let stem = word.strip_suffix(".md").unwrap_or(word);
            if let Some((folders, name)) = stem.rsplit_once('/') {
                found.insert(format!("{}/{name}", name_of(folders)));
            }
        }
    }
    found
}

/// A changed page of a skill that is the project's own: no record of an installer names it, or the change edits it by hand.
pub(crate) fn is_judged_skill_page(
    root: &Path,
    changes: &[Change],
    base_files: &[String],
    path: &str,
) -> bool {
    let read = |record: &str| {
        let bytes = git::read_project_file(root, record)?;
        String::from_utf8(bytes).ok()
    };
    is_page(path)
        && !has_modules_folder(path)
        && skill_of(path).is_some_and(|skill| {
            !is_sample(skill, path)
                && git::is_project_file(root, &format!("{skill}/SKILL.md"))
                && !is_installers(&installed(read), changes, base_files, skill)
        })
}

/// An installer that renews a skill renews its record too, so an edit of the old skill alone is the project's own.
/// A new folder can come with a record that already stood there.
fn is_installers(
    installed: &BTreeSet<(&'static str, String)>,
    changes: &[Change],
    base_files: &[String],
    skill: &str,
) -> bool {
    let name = name_of(skill);
    let mut records = installed
        .iter()
        .filter(|(_, listed)| listed == name)
        .map(|(record, _)| *record)
        .peekable();
    let is_changed = |record: &str| changes.iter().any(|it| it.path == record);
    records.peek().is_some()
        && (records.any(is_changed)
            || !base_files.contains(&format!("{skill}/SKILL.md"))
            || !changes
                .iter()
                .any(|it| is_page(&it.path) && skill_of(&it.path) == Some(skill)))
}

/// The names of the skills that the installers list, each with the record that lists it.
fn installed(read: impl Fn(&str) -> Option<String>) -> BTreeSet<(&'static str, String)> {
    let mut found = BTreeSet::new();
    for record in RECORDS {
        let mut names: Vec<String> = Vec::new();
        let Some(body) = read(record).and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            continue;
        };
        let words = |key: &str| {
            let list = body.get(key).and_then(Value::as_array);
            list.into_iter().flatten().filter_map(Value::as_str)
        };
        names.extend(
            words("files")
                .filter_map(skill_of)
                .map(|it| name_of(it).to_owned()),
        );
        names.extend(words("skills").map(str::to_owned));
        let map = body.get("skills").and_then(Value::as_object);
        names.extend(map.into_iter().flat_map(|map| map.keys().cloned()));
        found.extend(names.into_iter().map(|name| (record, name)));
    }
    found
}

/// A text for agents that is too long, at the first line behind the limit.
fn size_fault(path: &str, text: &str) -> Option<Fault> {
    let is_loaded = || INSTRUCTIONS.contains(&name_of(path).to_ascii_lowercase().as_str());
    let limit = match skill_of(path) {
        Some(skill) if path == format!("{skill}/SKILL.md") => LOADED_BYTES,
        Some(_) => PAGE_BYTES,
        None if is_loaded() => LOADED_BYTES,
        None => return None,
    };
    let kept = text.as_bytes().get(..limit)?;
    if text.len() == limit {
        return None;
    }
    let line = kept.split(|byte| *byte == b'\n').count();
    Some(Fault {
        document: path.to_owned(),
        line: u32::try_from(line).unwrap_or(u32::MAX),
        rule: SIZE,
        what: String::new(),
        absent: Vec::new(),
    })
}

/// What a host needs to load the skill: a YAML header with the name of the folder and a description.
/// Claude Code needs neither of the two.
fn skill_faults(path: &str, text: &str) -> Option<Fault> {
    let name = skill_of(path).filter(|folder| *path == format!("{folder}/SKILL.md"))?;
    let fault = |line: usize, what: &str| {
        Some(Fault {
            document: path.to_owned(),
            line: u32::try_from(line).unwrap_or(u32::MAX),
            rule: SKILL,
            what: what.to_owned(),
            absent: Vec::new(),
        })
    };
    let text = text.trim_start_matches('\u{feff}');
    let is_edge = |line: &str| line.trim_end() == "---";
    let mut lines = text.lines();
    let is_open = lines.next().is_some_and(is_edge);
    let head: Vec<&str> = lines.clone().take_while(|line| !is_edge(line)).collect();
    if !is_open || !lines.any(is_edge) {
        return fault(1, "header");
    }
    let is_claude = path.starts_with(".claude/");
    // Claude Code takes `argument-hint: [a] [b]`, which is no YAML.
    let read: Vec<&str> = head
        .iter()
        .map(|line| match line.strip_prefix("argument-hint:") {
            Some(value) if is_claude && value.trim_start().starts_with('[') => "argument-hint: ''",
            _ => line,
        })
        .collect();
    let body = yaml_serde::from_str::<Value>(&read.join("\n")).ok();
    let Some(body) = body.filter(Value::is_object) else {
        return fault(1, "header");
    };
    let line_of = |key: &str| {
        let is_key = |line: &&str| {
            line.strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(':'))
        };
        head.iter().position(is_key).map_or(1, |at| at + 2)
    };
    let given = body.get("name").and_then(Value::as_str);
    if !is_claude && given != Some(name_of(name)) {
        return fault(line_of("name"), "name");
    }
    if is_claude && body.get("description").is_none() {
        return None;
    }
    let description = body.get("description").and_then(Value::as_str);
    let length = description.map_or(0, |text| text.trim().chars().count());
    if !(1..=DESCRIPTION).contains(&length) {
        return fault(line_of("description"), "description");
    }
    None
}

pub(crate) type Groups = BTreeMap<Group, BTreeSet<u32>>;

/// The findings of the documents at the head and at the base.
#[derive(Default)]
pub(crate) struct Found {
    pub(crate) now: Groups,
    /// Under the path that the document has at the head.
    pub(crate) before: Groups,
    /// The added lines of each renamed document.
    pub(crate) fresh: BTreeMap<String, BTreeSet<u32>>,
    pub(crate) generated: Vec<String>,
    pub(crate) unread: Vec<String>,
    /// The first document whose names this clone cannot judge, because its history is cut off.
    pub(crate) unknown: Option<String>,
    pub(crate) scanned: usize,
}

fn grouped(faults: Vec<Fault>, kept_out: &BTreeSet<String>) -> Groups {
    let mut groups = Groups::new();
    for fault in faults {
        if fault.absent.iter().any(|path| kept_out.contains(path)) {
            continue;
        }
        let group = (fault.document, fault.rule.to_owned(), fault.what);
        groups.entry(group).or_default().insert(fault.line);
    }
    groups
}

/// A page that a tool wrote says so in its first comment.
fn is_generated(text: &str) -> bool {
    rules::is_generated("page.html", text)
}

pub(crate) fn findings(
    project: Project<'_>,
    base: &str,
    tree: &str,
    texts: &BTreeMap<String, Texts>,
    lost: &Lost,
) -> Result<Found, CheckError> {
    let changed: BTreeSet<&str> = project.changes.iter().map(|it| it.path.as_str()).collect();
    let world = |base, files| World {
        project,
        texts,
        changed: &changed,
        base,
        files,
        manifests: OnceCell::new(),
        pages: RefCell::default(),
    };
    let old = project.base_files.iter().map(String::as_str);
    let reader = Reader {
        now: world(None, project.listed.iter().map(String::as_str).collect()),
        before: world(Some(base), old.collect()),
        history: OnceCell::new(),
        unknown: OnceCell::new(),
        lost,
    };
    let mut found = Found::default();
    let is_cause = |change: &Change| {
        let path = change.path.as_str();
        change.deleted || is_page(path) || commands::is_manifest(path)
    };
    let has_cause = project.changes.iter().any(is_cause);
    let is_changed = |path: &str| changed.contains(path);
    let due = |path: &&String| {
        is_document(path) && (has_cause || is_changed(path) || lost.contains_key(*path))
    };
    let mut marked = BTreeSet::new();
    let mut installed = None;
    let mut read = BTreeMap::new();
    let mut faults = Vec::new();
    for path in project.listed.iter().filter(due) {
        if let Some(skill) = skill_of(path) {
            let installed = installed.get_or_insert_with(|| {
                let world = &reader.now;
                self::installed(|record| {
                    world.text(record).filter(|_| world.files.contains(record))
                })
            });
            let is_whole = project.listed.contains(&format!("{skill}/SKILL.md"));
            if !is_whole || is_installers(installed, project.changes, project.base_files, skill) {
                continue;
            }
        }
        if !git::is_project_file(project.root, path) {
            continue;
        }
        match reader.now.text(path) {
            None if is_changed(path) => found.unread.push(path.clone()),
            None => {}
            Some(text) => {
                if is_generated(&text) {
                    marked.insert(path.clone());
                }
                read.insert(path.as_str(), text);
            }
        }
    }
    // The base decides about an old page, so a header that the change adds switches nothing off.
    for path in ByTool::by(project.root, base, marked, |_, text| is_generated(text))?.written {
        read.remove(path.as_str());
        if is_changed(&path) {
            found.generated.push(path);
        }
    }
    for (path, text) in &read {
        reader.document(&reader.now, path, text, &mut faults);
        faults.extend(skill_faults(path, text));
        faults.extend(size_fault(path, text));
    }
    if project.changes.iter().any(|change| change.deleted) {
        reader.decisions(&mut faults);
    }
    found.scanned = read.len();
    faults.extend(reader.not_named(tree)?.into_iter().map(|document| Fault {
        document,
        line: 1,
        rule: NOT_NAMED,
        what: String::new(),
        absent: Vec::new(),
    }));
    let kept_out = reader.kept_out(&faults)?;
    found.now = grouped(faults, &kept_out);
    let documents: BTreeSet<String> = found.now.keys().map(|(path, ..)| path.clone()).collect();
    let wanted: BTreeSet<&str> = documents.iter().map(String::as_str).collect();
    let origins = if wanted.is_empty() || !project.changes.iter().any(|it| it.deleted) {
        BTreeMap::new()
    } else {
        git::renamed(project.root, base, tree, &wanted)?
    };
    found
        .now
        .retain(|(path, rule, _), _| rule != NOT_NAMED || !origins.contains_key(path));
    let mut faults = Vec::new();
    let mut too_long_before = BTreeSet::new();
    for path in &wanted {
        let mut old = Vec::new();
        let (from, text) = match origins.get(*path) {
            Some((from, before)) => (from.as_str(), before.clone()),
            None => (*path, reader.before.text(path)),
        };
        let Some(text) = text.filter(|_| read.contains_key(path)) else {
            continue;
        };
        reader.document(&reader.before, from, &text, &mut old);
        old.extend(skill_faults(from, &text));
        let is_no_longer = read.get(path).is_some_and(|now| now.len() <= text.len());
        if size_fault(from, &text).is_some() && is_no_longer {
            too_long_before.insert((*path).to_owned());
        }
        faults.extend(old.into_iter().map(|fault| Fault {
            document: (*path).to_owned(),
            ..fault
        }));
        if let Some(now) = read.get(path).filter(|_| origins.contains_key(*path)) {
            let lines = git::inserted_lines(&text, now);
            found.fresh.insert((*path).to_owned(), lines);
        }
    }
    found.unknown = reader.unknown.get().cloned();
    let kept_out = reader.kept_out(&faults)?;
    found.before = grouped(faults, &kept_out);
    // The place of the cut moves with each edit, so an old one is known by the page and not by its line.
    found
        .now
        .retain(|(path, rule, _), _| rule != SIZE || !too_long_before.contains(path));
    let count = |group: &Group| found.before.get(group).map_or(0, BTreeSet::len);
    found
        .now
        .retain(|group, lines| changed.contains(group.0.as_str()) || lines.len() > count(group));
    Ok(found)
}
