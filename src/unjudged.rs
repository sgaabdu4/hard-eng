//! What no type job and no test job judges. A check that passes names it, so that no part of a change passes in silence.

use crate::dart_jobs::is_below;
use crate::design_parts::ending;
use crate::foreign::is_foreign;
use crate::git::{self, Change, GitError};
use crate::graph::{self, Pick};
use crate::languages;
use crate::own_rules;
use crate::plain;
use crate::verify::is_test_file;
use crate::work::{has_dot_folder, has_modules_folder, is_own_source};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub(crate) const START: &str = "not judged by ";
pub(crate) const UNREAD: &str = "not read: ";
const NO_TYPES_OR_TESTS: &str = "types or tests";
pub(crate) const NO_JOB: &str = "any job";
const NO_OWN_JOB: &str = "any job for its language";
const SHELL: &str = "Shell";
const TYPED: [&str; 4] = ["ts", "tsx", "mts", "cts"];

const LANGUAGES: [(&str, &[&str]); 29] = [
    ("Astro", &["astro"]),
    ("C and C++", &["c", "h", "cc", "cpp", "cxx", "hh", "hpp"]),
    ("C#", &["cs"]),
    ("Dart", &["dart"]),
    ("Elixir", &["ex", "exs"]),
    ("Go", &["go"]),
    ("GraphQL", &["gql", "graphql"]),
    ("Groovy", &["groovy"]),
    ("Java", &["java"]),
    ("Kotlin", &["kt", "kts"]),
    ("Lua", &["lua"]),
    ("MDX", &["mdx"]),
    ("Objective-C", &["m", "mm"]),
    ("Perl", &["pl", "pm"]),
    ("PHP", &["php"]),
    ("PowerShell", &["ps1", "psm1"]),
    ("Python", &["py", "pyi", "pyw"]),
    ("R", &["r"]),
    ("Ruby", &["rb"]),
    ("Rust", &["rs"]),
    ("Scala", &["scala", "sc"]),
    (
        "Script with an ending in capital letters",
        &["CJS", "CTS", "JS", "JSX", "MJS", "MTS", "TS", "TSX"],
    ),
    (SHELL, &["bash", "sh", "zsh"]),
    ("Solidity", &["sol"]),
    ("Svelte", &["svelte"]),
    ("Swift", &["swift"]),
    ("Terraform", &["tf"]),
    ("Vue", &["vue"]),
    ("Zig", &["zig"]),
];

/// Languages of programs that no job of Hard Eng builds or tests. A change in one is no pass until the project names what
/// judges it instead.
pub(crate) const PROGRAMS: [&str; 18] = [
    "C and C++",
    "C#",
    "Elixir",
    "Go",
    "Groovy",
    "Java",
    "Kotlin",
    "Lua",
    "Objective-C",
    "Perl",
    "PHP",
    "R",
    "Ruby",
    "Rust",
    "Scala",
    "Solidity",
    "Swift",
    "Zig",
];

/// The programs of a change that no job builds or tests: a line that stops the run for those that hard-eng.json does
/// not name, and a line for each name that this change adds there. A deleted, vendored or tool-written file counts for
/// none.
pub(crate) fn programs(loaded: &crate::work::Loaded) -> (Option<String>, Vec<String>) {
    let on_mac = || crate::apple::judged(loaded);
    let read = |path: &str| git::project_text(&loaded.root, path);
    programs_in(
        &loaded.root,
        &loaded.base,
        &loaded.changes,
        (&on_mac, &read),
    )
}

/// `programs` for a push: the changes from `judged` to `tree` in the project folder `full`, which may lie below the top
/// of its clone. Git names each path from the top.
pub(crate) fn in_push(
    full: &Path,
    judged: &str,
    tree: &str,
) -> Result<Option<String>, crate::work::CheckError> {
    let changed = git::changes_between(full, judged, tree)?;
    // The top is known from before, so this starts no Git.
    let top = git::repository(full)?;
    let below = full.strip_prefix(&top).unwrap_or(Path::new(""));
    let prefix = below
        .to_str()
        .filter(|below| !below.is_empty())
        .map_or_else(String::new, |below| format!("{below}/"));
    let changes: Vec<Change> = changed
        .into_iter()
        .filter_map(|change| {
            let path = change.path.strip_prefix(prefix.as_str())?.to_owned();
            Some(Change { path, ..change })
        })
        .collect();
    let on_mac = || {
        let loaded = crate::work::load(full, judged);
        loaded
            .map(|loaded| crate::apple::judged(&loaded))
            .unwrap_or_default()
    };
    // The pushed tree is judged, not the files of the checkout.
    // Each file is read once: the pubspec of an app counts for each file of its platform folders.
    let known = std::cell::RefCell::new(std::collections::HashMap::new());
    let read = |path: &str| {
        if let Some(text) = known.borrow().get(path) {
            return Option::clone(text);
        }
        let bytes = git::file_at(full, tree, path).ok().flatten();
        let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
        known.borrow_mut().insert(path.to_owned(), text.clone());
        text
    };
    Ok(programs_in(full, judged, &changes, (&on_mac, &read)).0)
}

/// The text of a file of the judged tree, by its path from the project folder.
type Read<'r> = dyn Fn(&str) -> Option<String> + 'r;

/// `programs` for the changes from `base`, with the files that a Mac judges asked only for Swift.
pub(crate) fn programs_in(
    root: &Path,
    base: &str,
    changes: &[Change],
    (on_mac, read): (&dyn Fn() -> BTreeSet<String>, &Read<'_>),
) -> (Option<String>, Vec<String>) {
    let of = |path: &str| {
        let end = ending(path);
        let lower = end.to_ascii_lowercase();
        LANGUAGES.iter().find(|(name, endings)| {
            PROGRAMS.contains(name) && (endings.contains(&end) || endings.contains(&lower.as_str()))
        })
    };
    let candidates: Vec<(&str, &str)> = changes
        .iter()
        .filter(|change| !change.deleted)
        .filter_map(|change| Some((change.path.as_str(), of(&change.path)?.0)))
        .filter(|(path, _)| {
            !path.ends_with(".gradle.kts")
                && !has_modules_folder(path)
                && !path.split('/').any(|part| VENDORED.contains(&part))
        })
        .collect();
    if candidates.is_empty() {
        return (None, Vec::new());
    }
    let has_swift = candidates.iter().any(|(_, name)| *name == "Swift");
    let on_mac = if has_swift { on_mac() } else { BTreeSet::new() };
    let mut found: Vec<&str> = candidates
        .into_iter()
        .filter(|(path, _)| {
            !on_mac.contains(*path)
                && !is_foreign(root, path)
                && !is_flutter_shell(read, path)
                && !is_written(read, path)
        })
        .map(|(_, name)| name)
        .collect();
    found.sort_unstable();
    found.dedup();
    if found.is_empty() {
        return (None, Vec::new());
    }
    let named = read(crate::project::FILE)
        .and_then(|text| crate::project::Project::partial(&text).ok())
        .map(|project| project.not_judged)
        .unwrap_or_default();
    let before = git::blob_at(root, base, crate::project::FILE)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| crate::project::Project::partial(&text).ok())
        .map(|project| project.not_judged)
        .unwrap_or_default();
    let (told, left): (Vec<&str>, Vec<&str>) = found
        .into_iter()
        .partition(|name| named.contains_key(*name));
    let stop = (!left.is_empty()).then(|| {
        format!(
            "{} changed, and no job of Hard Eng builds or tests it. Next step: name in hard-eng.json what does, such as `\"not_judged\": {{\"{}\": \"<command and where it runs>\"}}`",
            left.join(", "),
            left[0]
        )
    });
    let told = told
        .into_iter()
        .filter(|name| before.get(*name) != named.get(*name))
        .map(|name| {
            format!(
                "{START}Hard Eng, newly named in hard-eng.json: {name}, judged by {}",
                named[name]
            )
        })
        .collect();
    (stop, told)
}

/// The folders of a Flutter app that hold the program of each platform around the app.
const PLATFORMS: [&str; 5] = ["android", "ios", "macos", "linux", "windows"];

/// A file of the platform folders of a Flutter app: `flutter create` writes them, and `flutter build` builds them with
/// the app. A Flutter plugin is no app: the code of its platform folders is its own work.
fn is_flutter_shell(read: &Read<'_>, path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    let at = parts.iter().position(|part| PLATFORMS.contains(part));
    let Some(app) = at.map(|at| parts[..at].join("/")) else {
        return false;
    };
    let pubspec = if app.is_empty() {
        "pubspec.yaml".to_owned()
    } else {
        format!("{app}/pubspec.yaml")
    };
    let Some((spec, _)) =
        read(&pubspec).and_then(|text| crate::version_only::yaml::read(&text).ok())
    else {
        return false;
    };
    let sdk = spec
        .get("dependencies")
        .and_then(|asked| asked.get("flutter")?.get("sdk"));
    let is_plugin = spec
        .get("flutter")
        .and_then(|flutter| flutter.get("plugin"))
        .is_some();
    sdk.and_then(serde_json::Value::as_str) == Some("flutter") && !is_plugin
}

/// Folders of code that another project writes.
const VENDORED: [&str; 3] = ["vendor", "third_party", "Pods"];

/// A file that a tool wrote: the plugin list of a Flutter app, or a file with a tool's name or header.
fn is_written(read: &Read<'_>, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.split('.').next().unwrap_or(name);
    if ["GeneratedPluginRegistrant", "generated_plugin_registrant"].contains(&stem) {
        return true;
    }
    // Go's own form of the first line marks a file that a tool wrote, in any language.
    let is_marked = |text: &str| {
        let line = text.lines().next().unwrap_or("");
        line.starts_with("// Code generated ") && line.ends_with("DO NOT EDIT.")
    };
    read(path).is_some_and(|text| is_marked(&text) || crate::rules::is_generated(path, &text))
}

#[cfg(test)]
/// The names of `programs` that no entry of the languages gives file endings.
fn unknown<'a>(programs: &[&'a str]) -> Vec<&'a str> {
    let known: Vec<&str> = LANGUAGES.iter().map(|(name, _)| *name).collect();
    programs
        .iter()
        .filter(|name| !known.contains(name))
        .copied()
        .collect()
}

pub(crate) fn language(ending: &str) -> Option<&'static str> {
    let holds = |(_, endings): &&(&str, &[&str])| endings.contains(&ending);
    LANGUAGES.iter().find(holds).map(|(name, _)| *name)
}

/// A picked package that holds only JavaScript and no compiler settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Untyped {
    pub(crate) package: String,
    files: Vec<String>,
}

/// A line that tells something and is no finding.
pub(crate) fn is_line(line: &str) -> bool {
    line.starts_with(START) || line.starts_with(UNREAD)
}

fn is_missing(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

/// Settings of an editor that ask for types in JavaScript, or that cannot tell.
fn asks_for_types(root: &Path, file: &str) -> bool {
    if is_missing(&root.join(file)) {
        return false;
    }
    let bytes = git::read_project_file(root, file);
    bytes.is_none_or(asks)
}

fn asks(bytes: Vec<u8>) -> bool {
    let Ok(text) = String::from_utf8(bytes) else {
        return true;
    };
    match plain::object(&text) {
        Ok(fields) => {
            let own = fields.get("compilerOptions");
            fields.contains_key("extends")
                || own.and_then(|own| own.get("checkJs")) == Some(&Value::Bool(true))
        }
        Err(_) => text.contains("checkJs") || text.contains("extends"),
    }
}

fn is_settings(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name == "jsconfig.json"
        || name.starts_with("tsconfig") && name.ends_with(".json") && !has_modules_folder(file)
}

/// The settings that a tool or an editor finds for a file of the package.
fn has_settings_for_types(root: &Path, package: &str, listed: &BTreeSet<String>) -> bool {
    let above = Path::new(package).ancestors().filter_map(Path::to_str);
    listed
        .iter()
        .filter(|file| is_settings(file) && is_below(package, file) && !is_foreign(root, file))
        .cloned()
        .chain(
            above.flat_map(|dir| {
                ["jsconfig.json", "tsconfig.json"].map(|name| graph::join(dir, name))
            }),
        )
        .any(|file| asks_for_types(root, &file))
}

pub(crate) struct Project<'a> {
    pub(crate) root: &'a Path,
    pub(crate) pick: &'a Pick,
    pub(crate) packages: &'a BTreeSet<String>,
    pub(crate) listed: &'a BTreeSet<String>,
    pub(crate) base_files: &'a [String],
    pub(crate) changes: &'a [Change],
    pub(crate) base: &'a str,
}

/// A JavaScript file leaves a folder whose settings at the base, there or above, asked for types.
fn typed_source_left(project: &Project<'_>, before: &BTreeSet<&String>) -> Result<bool, GitError> {
    let gone = |change: &&Change| {
        let path = &change.path;
        change.deleted && is_own_source(project.root, path) && !TYPED.contains(&ending(path))
    };
    let folders: BTreeSet<&Path> = project
        .changes
        .iter()
        .filter(gone)
        .flat_map(|change| Path::new(&change.path).ancestors().skip(1))
        .collect();
    for folder in folders.into_iter().filter_map(Path::to_str) {
        for name in ["jsconfig.json", "tsconfig.json"] {
            let file = graph::join(folder, name);
            if before.contains(&file)
                && git::file_at(project.root, project.base, &file)?.is_none_or(asks)
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// A package that lost settings in this change, or got files while another one did, stays out. So a delete or a move frees nothing.
pub(crate) fn untyped(project: &Project<'_>) -> Result<Vec<Untyped>, GitError> {
    let root = project.root;
    let on_disk = project
        .base_files
        .iter()
        .filter(|file| is_own_source(root, file) && !is_missing(&root.join(file)));
    let all: BTreeSet<&String> = project
        .listed
        .iter()
        .filter(|file| is_own_source(root, file))
        .chain(on_disk)
        .collect();
    let before: BTreeSet<&String> = project.base_files.iter().collect();
    let lost: Vec<&str> = project
        .changes
        .iter()
        .filter(|change| {
            change.deleted && is_settings(&change.path) && !is_foreign(root, &change.path)
        })
        .map(|change| change.path.as_str())
        .collect();
    let has_left = !lost.is_empty() || typed_source_left(project, &before)?;
    let mut found = Vec::new();
    for package in project.pick.packages() {
        if !is_missing(&root.join(graph::join(package, "tsconfig.json"))) {
            continue;
        }
        let owns = |file: &str| {
            graph::owner(project.packages.iter(), file).is_some_and(|owner| owner == package)
        };
        let files: Vec<String> = all
            .iter()
            .filter(|file| owns(file))
            .map(|file| (*file).clone())
            .collect();
        let is_typed = files.iter().any(|file| TYPED.contains(&ending(file)));
        let is_new = files.iter().any(|file| !before.contains(file));
        if is_typed
            || has_left && is_new
            || lost.iter().any(|file| owns(file))
            || has_settings_for_types(root, package, project.listed)
        {
            continue;
        }
        found.push(Untyped {
            package: package.to_owned(),
            files,
        });
    }
    Ok(found)
}

pub(crate) fn places(
    kind: &str,
    files: impl IntoIterator<Item = impl std::fmt::Display, IntoIter: ExactSizeIterator>,
) -> Option<String> {
    let mut files = files.into_iter();
    let count = files.len();
    let first = files.next()?;
    let word = if count == 1 { "file" } else { "files" };
    Some(format!("{count} {kind} {word}, first {first}"))
}

/// The browser tests that nothing starts, and the changed ones that only a hosted run starts.
pub(crate) fn played(
    unstarted: &BTreeSet<String>,
    hosted: &BTreeSet<String>,
    changes: &[Change],
) -> Vec<String> {
    let why = "Playwright runs these files and no job starts it";
    let advice = "Give their package a script `test:ui`: the hosted run starts it";
    let never = left(why, unstarted, changes).map(|line| format!("{line}. {advice}"));
    let is_changed = |file: &&String| changes.iter().any(|change| change.path == **file);
    let changed: BTreeSet<String> = hosted.iter().filter(is_changed).cloned().collect();
    let later = left(
        "only the hosted run starts these files of Playwright",
        &changed,
        &[],
    );
    never.into_iter().chain(later).collect()
}

/// The tests that no job starts, and those of them that changed.
pub(crate) fn left(why: &str, files: &BTreeSet<String>, changes: &[Change]) -> Option<String> {
    let shown = places("test", files)?;
    let paths = changes.iter().map(|change| &change.path);
    let changed: Vec<&str> = paths
        .filter(|path| files.contains(*path))
        .map(String::as_str)
        .collect();
    let changed = match changed.as_slice() {
        [] => String::new(),
        names => format!(", changed: {}", names.join(", ")),
    };
    Some(format!("{START}tests: {why}, {shown}{changed}"))
}

/// The changed Dart sources that no test on the Dart virtual machine can load.
pub(crate) fn browser_only(files: &BTreeSet<String>) -> Option<String> {
    let shown = places("changed", files)?;
    Some(format!(
        "{START}tests: only a browser loads these Dart files, so no line of them needs a test, {shown}"
    ))
}

/// The changed Dart files that an `exclude` of the settings keeps from the analyzer.
pub(crate) fn left_out(files: &BTreeSet<String>) -> Option<String> {
    let shown = places("changed", files)?;
    Some(format!(
        "{START}{}: exclude in analysis_options.yaml leaves these Dart files out, {shown}",
        crate::jobs::ANALYZE
    ))
}

/// The settings files after which the analyzer asks for less than at the base.
pub(crate) fn lost_lints(lost: &str, files: &BTreeSet<&str>) -> Option<String> {
    let shown = places("settings", files)?;
    Some(format!(
        "{START}{}: the change takes lints away: {lost}, {shown}",
        crate::jobs::ANALYZE
    ))
}

/// The manifests that no Dart job can read, in folders that the change does not touch.
pub(crate) fn broken(files: &[String]) -> Option<String> {
    let shown = places("package", files)?;
    Some(format!(
        "{START}{NO_JOB}: a folder with a pubspec.yaml that cannot be read counts as no Dart package, {shown}"
    ))
}

fn judged(root: &Path, files: &[&str]) -> &'static str {
    let is_ruled = files
        .iter()
        .any(|path| own_rules::is_ruled(root, path) || languages::is_shell(root, path));
    if is_ruled { NO_TYPES_OR_TESTS } else { NO_JOB }
}

/// The changed scripts that lie in no package.
pub(crate) fn unowned(
    root: &Path,
    changes: &[Change],
    packages: &BTreeSet<String>,
) -> Option<String> {
    let files: Vec<&str> = changes
        .iter()
        .map(|change| change.path.as_str())
        .filter(|path| is_own_source(root, path) && !is_foreign(root, path))
        .filter(|path| !languages::is_of_deno(root, path))
        .filter(|path| graph::owner(packages.iter(), path).is_none())
        .collect();
    let shown = places("changed", &files)?;
    let what = judged(root, &files);
    Some(format!(
        "{START}{what}: JavaScript and TypeScript in no package, {shown}"
    ))
}

/// One line for each language and each package. The text before the first comma stays the same while the cause does.
pub(crate) fn lines(
    root: &Path,
    changes: &[Change],
    packages: &BTreeSet<String>,
    untyped: &[Untyped],
    dart: &crate::dart_jobs::Scope,
    untested: &BTreeSet<String>,
    on_mac: &BTreeSet<String>,
) -> Vec<String> {
    let changed = |is_one: &dyn Fn(&str) -> bool| -> Vec<&str> {
        changes
            .iter()
            .map(|change| change.path.as_str())
            .filter(|path| !has_modules_folder(path) && is_one(path) && !is_foreign(root, path))
            .collect()
    };
    let mut lines = Vec::new();
    for (name, endings) in LANGUAGES {
        let is_one = |path: &str| {
            let end = ending(path);
            let has_one = endings.contains(&end) || endings.contains(&&*end.to_ascii_lowercase());
            has_one && !dart.owns(path) && !on_mac.contains(path)
                || name == SHELL && languages::is_shell(root, path)
        };
        let (own, files): (Vec<_>, Vec<_>) = changed(&is_one)
            .into_iter()
            .partition(|path| languages::is_passed_over(root, path));
        let shown = places("changed", &own);
        lines.extend(shown.map(|shown| format!("{START}{NO_OWN_JOB}: {name}, {shown}")));
        let (typed, files): (Vec<_>, Vec<_>) = files
            .into_iter()
            .partition(|path| languages::is_typed(path));
        let left: Vec<&str> = typed
            .into_iter()
            .filter(|path| untested.contains(*path))
            .collect();
        let shown = places("changed", &left);
        lines.extend(shown.map(|shown| format!("{START}tests: {name}, {shown}")));
        let what = judged(root, &files);
        let shown = places("changed", &files);
        lines.extend(shown.map(|shown| format!("{START}{what}: {name}, {shown}")));
    }
    lines.extend(unowned(root, changes, packages));
    let is_not_run = |path: &str| {
        is_test_file(path)
            && graph::owner(packages.iter(), path)
                .is_some_and(|package| has_dot_folder(package, path))
    };
    let gone = |path: &&str| changes.iter().any(|one| one.deleted && one.path == **path);
    let mut files = changed(&is_not_run);
    files.retain(|path| !gone(path));
    let shown = places("changed", &files);
    lines.extend(shown.map(|shown| {
        format!("{START}tests: Bun looks for tests in no folder that starts with a dot, {shown}")
    }));
    for one in untyped {
        let package = graph::shown(&one.package);
        lines.extend(places("JavaScript", &one.files).map(|shown| {
            format!("{START}types: {package} has no tsconfig.json and no TypeScript file, {shown}")
        }));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::{PROGRAMS, Project, unknown, untyped};

    #[test]
    fn each_program_language_has_its_file_endings() {
        assert!(unknown(&PROGRAMS).is_empty(), "{:?}", unknown(&PROGRAMS));
        assert_eq!(unknown(&["Rust", "Rusty"]), ["Rusty"]);
    }
    use crate::git::Change;
    use crate::graph::Pick;
    use std::collections::BTreeSet;
    use std::fs;

    const ASKS: &str = r#"{"compilerOptions":{"checkJs":true}}"#;

    struct Case<'a> {
        why: &'a str,
        files: &'a [(&'a str, &'a [u8])],
        unlisted: &'a [(&'a str, &'a [u8])],
        gone: &'a [&'a str],
        base: &'a [&'a str],
        is_named: bool,
    }

    const PLAIN: Case<'_> = Case {
        why: "only JavaScript",
        files: &[("a/one.js", b"")],
        unlisted: &[],
        gone: &[],
        base: &["a/one.js"],
        is_named: true,
    };

    fn is_named(case: &Case<'_>) -> Result<bool, Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("unjudged")?;
        let root = folder.path();
        for (file, text) in case.files.iter().chain(case.unlisted) {
            let path = root.join(file);
            fs::create_dir_all(path.parent().ok_or("parent")?)?;
            fs::write(path, text)?;
        }
        let changes: Vec<Change> = case
            .gone
            .iter()
            .map(|path| Change {
                path: (*path).to_owned(),
                deleted: true,
            })
            .collect();
        let base: Vec<String> = case
            .base
            .iter()
            .chain(case.gone)
            .map(|file| (*file).to_owned())
            .collect();
        let listed = case.files.iter().map(|(file, _)| (*file).to_owned());
        let found = untyped(&Project {
            root,
            pick: &Pick::Some {
                entries: BTreeSet::from(["a".to_owned()]),
                removed: BTreeSet::new(),
            },
            packages: &BTreeSet::from(["a".to_owned(), "ab".to_owned()]),
            listed: &listed.collect(),
            base_files: &base,
            changes: &changes,
            base: "HEAD",
        })?;
        Ok(!found.is_empty())
    }

    #[test]
    fn a_package_leaves_the_type_job_only_when_nothing_asks_for_types()
    -> Result<(), Box<dyn std::error::Error>> {
        let one: (&str, &[u8]) = ("a/one.js", b"");
        let asks = ASKS.as_bytes();
        let cases = [
            PLAIN,
            Case {
                why: "settings go elsewhere and no file comes",
                gone: &["old/tsconfig.json"],
                ..PLAIN
            },
            Case {
                why: "settings go elsewhere and a file comes",
                gone: &["old/tsconfig.json"],
                base: &[],
                is_named: false,
                ..PLAIN
            },
            Case {
                why: "a broken settings file with extends",
                files: &[one, ("a/jsconfig.json", b"{,\"extends\": \"./b.json\"}")],
                is_named: false,
                ..PLAIN
            },
            Case {
                why: "a settings file that is no text",
                files: &[one, ("a/jsconfig.json", b"\xff")],
                is_named: false,
                ..PLAIN
            },
            Case {
                why: "a TypeScript file that Git ignores now",
                unlisted: &[("a/two.ts", b"")],
                base: &["a/one.js", "a/two.ts"],
                is_named: false,
                ..PLAIN
            },
            Case {
                why: "settings with another name",
                files: &[one, ("a/tsconfig.build.json", asks)],
                is_named: false,
                ..PLAIN
            },
            Case {
                why: "the settings of an editor above",
                files: &[one, ("jsconfig.json", asks)],
                is_named: false,
                ..PLAIN
            },
            Case {
                why: "installed settings",
                files: &[one, ("a/node_modules/b/tsconfig.json", asks)],
                ..PLAIN
            },
            Case {
                why: "settings of a package with a longer name",
                files: &[one, ("ab/tsconfig.json", asks)],
                ..PLAIN
            },
        ];
        for case in cases {
            assert_eq!(is_named(&case)?, case.is_named, "{}", case.why);
        }
        Ok(())
    }
}
