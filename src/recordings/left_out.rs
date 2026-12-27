//! Rule `test-left-out`: a change of the Playwright settings takes no browser test out of the run.

use super::config;
use super::module;
use super::value::{Field, Js, Map};
use super::{Finding, Project, joined};
use crate::graph::{self, folder_of};
use fancy_regex::Regex;
use globset::GlobBuilder;
use std::collections::BTreeSet;
use std::sync::LazyLock;

pub(super) const RULE: &str = "test-left-out";
/// Settings of Playwright make their value with its own words.
static OWN: LazyLock<Result<Regex, fancy_regex::Error>> = LazyLock::new(|| {
    Regex::new(r#"\b(?:defineConfig|PlaywrightTestConfig)\b[^;"']*["']@playwright/test["']"#)
});
/// The file that a command gives Playwright as its settings.
static GIVEN: LazyLock<Result<Regex, fancy_regex::Error>> = LazyLock::new(|| {
    Regex::new(
        r#"\bplaywright\s+test\b[^\n&|;]*?\s(?:-c|--config)(?:=|\s+)?(?:\\?["'])?(?<file>[^\s"'\\]+)"#,
    )
});
/// What Playwright takes when `testMatch` is not set.
const USUAL: &str = r"(?:^|.*[/\\]).*\.(?:spec|test)\.[cm]?[jt]sx?$";
/// How many files a finding names.
const NAMED: usize = 3;

/// The settings with which Playwright picks its files, of the whole file or of one project in it.
struct Part {
    folder: String,
    /// `None` for patterns that stand in no plain text, so they can mean any file.
    takes: Option<Vec<Regex>>,
    leaves: Option<Vec<Regex>>,
}

impl Part {
    /// `None` when the text of the settings does not tell.
    fn picks(&self, file: &str) -> Option<bool> {
        let below = file.strip_prefix(&*self.folder);
        if !self.folder.is_empty() && !below.is_some_and(|rest| rest.starts_with('/')) {
            return Some(false);
        }
        // Playwright compares the whole path.
        let path = format!("/{file}");
        let holds = |all: &Option<Vec<Regex>>| {
            let mut all = all.as_ref()?.iter();
            Some(all.any(|one| one.is_match(&path).unwrap_or(true)))
        };
        match (holds(&self.takes), holds(&self.leaves)) {
            (Some(false), _) | (_, Some(true)) => Some(false),
            (Some(true), Some(false)) => Some(true),
            _ => None,
        }
    }
}

/// `None` when a part of the value stands in no plain text.
fn patterns(value: &Js) -> Option<Vec<Regex>> {
    match value {
        Js::Empty => Some(Vec::new()),
        Js::Text(text) => {
            let text = match text.strip_prefix("**/") {
                Some(rest) => rest,
                None => text,
            };
            // The matcher of this program does not know these forms.
            if ["@(", "?(", "+(", "*(", "!("]
                .iter()
                .any(|form| text.contains(form))
            {
                return None;
            }
            let glob = GlobBuilder::new(&format!("**/{text}"))
                .literal_separator(true)
                // Playwright takes both so.
                .case_insensitive(true)
                .empty_alternates(true)
                .build()
                .ok()?;
            // `globset` writes a form for bytes, which this engine reads without its mark.
            let form = glob.regex().trim_start_matches("(?-u)");
            Some(vec![Regex::new(form).ok()?])
        }
        Js::Pattern(text) => {
            let (body, flags) = text.strip_prefix('/')?.rsplit_once('/')?;
            let start = if flags.contains('i') { "(?i)" } else { "" };
            Some(vec![Regex::new(&format!("{start}{body}")).ok()?])
        }
        // A variable of the run can give another value, and most runs do not set it.
        Js::Fallback(behind, _) => patterns(behind),
        Js::List(items) => {
            let each = items.iter().map(|item| patterns(&item.value));
            Some(each.collect::<Option<Vec<_>>>()?.concat())
        }
        _ => None,
    }
}

/// Every project of the file, or the file itself. `None` when a part that decides cannot be read.
fn parts(path: &str, settings: &Map) -> Option<Vec<Part>> {
    let part = |own: Option<&Map>| {
        if !settings.unread.is_empty() || own.is_some_and(|own| !own.unread.is_empty()) {
            return None;
        }
        let get = |key: &str| {
            own.and_then(|own| own.get(key))
                .or_else(|| settings.get(key))
        };
        let folder = match get("testDir") {
            None | Some(Js::Empty) => folder_of(path).to_owned(),
            Some(Js::Text(text)) => joined(folder_of(path), text)?,
            Some(_) => return None,
        };
        let takes = match get("testMatch") {
            None | Some(Js::Empty) => Some(vec![Regex::new(USUAL).ok()?]),
            Some(value) => patterns(value),
        };
        Some(Part {
            folder: folder.trim_matches('/').to_owned(),
            takes,
            leaves: get("testIgnore").map_or(Some(Vec::new()), patterns),
        })
    };
    match settings.get("projects") {
        None | Some(Js::Empty) => Some(vec![part(None)?]),
        Some(Js::List(items)) => {
            let project = |item: &Field| match &item.value {
                Js::Map(own) => part(Some(own)),
                // A project that the run makes itself can take any file.
                _ => part(None).map(|part| Part {
                    takes: None,
                    leaves: None,
                    ..part
                }),
            };
            items.iter().map(project).collect()
        }
        Some(_) => None,
    }
}

fn read(project: &Project<'_>, path: &str) -> Option<(Map, Vec<Part>)> {
    let module = module::open(project, path, 0).filter(|module| !module.has_error())?;
    let Some(Js::Map(settings)) = module.exported("default") else {
        return None;
    };
    let parts = parts(path, &settings)?;
    Some((settings, parts))
}

/// Playwright takes each file as its settings by an option too, such as `playwright.live.config.ts`.
fn is_any_settings(name: &str) -> bool {
    name.starts_with("playwright")
        && name.contains(".config.")
        && !crate::verify::is_test_file(name)
}

/// Every file of settings that a run can start with.
fn started<'f>(project: &'f Project<'_>) -> Vec<&'f str> {
    let is_command = |name: &str| {
        name == "package.json"
            || [".yml", ".yaml", ".sh"]
                .iter()
                .any(|end| name.ends_with(end))
    };
    let is = |text: &str| {
        text.contains("@playwright/test")
            && OWN
                .as_ref()
                .is_ok_and(|own| own.is_match(text).unwrap_or(true))
    };
    let commands: Vec<String> = project
        .named(is_command)
        .filter_map(|path| project.text(path))
        .filter(|text| text.contains("playwright"))
        .collect();
    let given: BTreeSet<String> = commands
        .iter()
        .flat_map(|text| GIVEN.iter().flat_map(|form| form.captures_iter(text)))
        .filter_map(|found| Some(found.ok()?.name("file")?.as_str()))
        .map(|file| crate::work::base_name(file).to_owned())
        .collect();
    let mut all: Vec<(&str, String)> = Vec::new();
    let also = given.clone();
    for path in project.named(move |name| name.contains(".config.") || also.contains(name)) {
        let text = project.text(path).unwrap_or_default();
        let name = path.rsplit('/').next().unwrap_or(path);
        // A command can give Playwright a file with any name. Settings of another tool only speak of it.
        let is_named = || !crate::verify::is_test_file(name) && is(&text);
        if is_any_settings(name) || given.contains(name) || is_named() {
            all.push((path, text));
        }
    }
    let is_only_a_part = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let ends = ["\"", "'", ".js", ".ts", ".mjs", ".mts"].map(|end| format!("/{stem}{end}"));
        let mut others = all.iter().filter(|(other, _)| *other != path);
        !config::is_settings(name)
            && others.any(|(_, text)| ends.iter().any(|end| text.contains(end)))
            && !commands.iter().any(|text| text.contains(name))
    };
    let paths: Vec<&str> = all.iter().map(|(path, _)| *path).collect();
    paths
        .into_iter()
        .filter(|path| !is_only_a_part(path))
        .collect()
}

pub(super) fn findings(
    before: &Project<'_>,
    now: &Project<'_>,
    settings: &[&&str],
) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut parts = Vec::new();
    for path in started(now) {
        match read(now, path) {
            Some((_, own)) => parts.extend(own),
            // It can pick any file.
            None => return found,
        }
    }
    let is_test =
        |file: &&String| crate::tsc::is_source(file) && !crate::work::has_modules_folder(file);
    let tests: Vec<&String> = now.files.iter().filter(is_test).collect();
    let mut played = None;
    for path in settings {
        let Some((_, old)) = read(before, path) else {
            continue;
        };
        let line = read(now, path).and_then(|(settings, _)| {
            let keys = ["testIgnore", "testMatch", "testDir", "projects"];
            keys.iter().find_map(|key| settings.line(key))
        });
        let lost = |file: &&&String| {
            old.iter().any(|part| part.picks(file) == Some(true))
                && parts.iter().all(|part| part.picks(file) == Some(false))
        };
        let lost: Vec<&&String> = tests.iter().filter(lost).collect();
        if !lost.is_empty() {
            let played: &BTreeSet<String> = played.get_or_insert_with(|| {
                graph::played(&now.files, tests.iter().copied(), |file| now.text(file))
            });
            let lost: Vec<&str> = lost
                .into_iter()
                .filter(|file| played.contains(**file))
                .map(|file| file.as_str())
                .collect();
            if !lost.is_empty() {
                found.push(Finding {
                    file: (**path).to_owned(),
                    line: line.unwrap_or(1),
                    rule: RULE,
                    message: told(&lost),
                });
            }
        }
    }
    found
}

fn told(lost: &[&str]) -> String {
    let named: Vec<&str> = lost.iter().take(NAMED).copied().collect();
    let more = match lost.len().saturating_sub(NAMED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!(
        "with this change Playwright no longer runs {}{more}. Let a project take each of them, or remove the file with the feature that it tests",
        named.join(", ")
    )
}
