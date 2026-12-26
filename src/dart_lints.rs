//! The findings of the pinned rules for Flutter code. They judge a package only when its analyzer settings name them.

use crate::fallow::{Mark, Marked, add};
use crate::git::{self, Change};
use crate::graph;
use crate::tools;
use crate::work::{CheckError, TempFolder, has_dot_folder, io};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::SystemTime;

pub const VERSION: &str = "0.17.1";
pub(crate) const TOOL: &str = "flutter_skill_lints";
/// The plugins of the analyzer whose rules the program holds.
pub(crate) const PLUGINS: [&str; 2] = [TOOL, "riverpod_lint"];
const OPTIONS: &str = "analysis_options.yaml";
/// An unknown name stops the program, so each new version needs this list again.
const RULES: &str = include_str!("dart_lints_rules.txt");
/// The program reads its request only from the standard input.
const READ_REQUEST: &str = r#"exec "$0" < "$1""#;

/// The folder of what the analyzer worked out in earlier runs, each entry named by the content that it comes from.
const STORE: &str = "dart-lints";
const STORE_LIMIT: u64 = 1 << 30;

/// The judged packages, each with the rules that its settings switch off.
pub(crate) type Judged = BTreeMap<String, BTreeSet<String>>;

#[derive(Deserialize)]
struct Report {
    format: u32,
    version: String,
    files: BTreeSet<PathBuf>,
    findings: Vec<Finding>,
    ignored: Vec<Finding>,
}

#[derive(Deserialize, PartialEq, Eq, PartialOrd, Ord)]
struct Finding {
    file: PathBuf,
    line: u32,
    column: u32,
    rule: String,
    message: String,
}

/// The plugin of a rule. Only those of another plugin have its name in front.
fn plugin(rule: &str) -> &str {
    rule.split_once('/').map_or(TOOL, |(plugin, _)| plugin)
}

fn full_name(rule: &str) -> String {
    if rule.contains('/') {
        rule.to_owned()
    } else {
        format!("{TOOL}/{rule}")
    }
}

type Named = BTreeMap<&'static str, BTreeSet<String>>;

/// Reads the settings files of one package, now or at a commit.
struct Settings<'a> {
    root: &'a Path,
    package: &'a str,
    /// None reads the files as they are now.
    commit: Option<&'a str>,
}

impl Settings<'_> {
    fn text(&self, file: &Path) -> Result<Option<Vec<u8>>, CheckError> {
        let Some(own) = file.strip_prefix(self.root).ok().and_then(Path::to_str) else {
            return Ok(fs::read(file).ok());
        };
        Ok(match self.commit {
            Some(commit) => git::file_at(self.root, commit, own)?,
            None => git::read_project_file(self.root, own),
        })
    }

    /// The plugins that the nearest settings above the package name, each with the rules that they switch off.
    fn named(&self) -> Result<Named, CheckError> {
        let mut found = Named::new();
        let mut folder = self.package;
        loop {
            let file = self.root.join(graph::join(folder, OPTIONS));
            if self.text(&file)?.is_some() {
                self.add(&file, &mut Vec::new(), &mut found)?;
                return Ok(found);
            }
            if folder.is_empty() {
                return Ok(found);
            }
            folder = folder.rsplit_once('/').map_or("", |(above, _)| above);
        }
    }

    /// As the analyzer does: a file takes the place of what the files that it includes say about the same plugin.
    fn add(
        &self,
        file: &Path,
        above: &mut Vec<PathBuf>,
        found: &mut Named,
    ) -> Result<(), CheckError> {
        if above.iter().any(|one| one == file) {
            return Ok(());
        }
        let Some(text) = self.text(file)? else {
            return Ok(());
        };
        let Ok(settings) = yaml_serde::from_slice::<yaml_serde::Value>(&text) else {
            return Ok(());
        };
        above.push(file.to_owned());
        let app = self.root.join(self.package);
        for included in crate::analyzer::included(&app, self.root, file, &settings) {
            self.add(&included, above, found)?;
        }
        above.pop();
        let Some(plugins) = settings.get("plugins") else {
            return Ok(());
        };
        if !plugins.is_mapping() {
            found.clear();
        }
        for name in PLUGINS {
            if let Some(plugin) = plugins.get(name) {
                found.insert(name, switched_off(name, plugin));
            }
        }
        Ok(())
    }
}

/// The rules that the settings of a plugin switch off.
fn switched_off(name: &str, plugin: &yaml_serde::Value) -> BTreeSet<String> {
    let rules = plugin.get("diagnostics").and_then(|one| one.as_mapping());
    let off = rules
        .into_iter()
        .flatten()
        .filter(|(_, value)| value.as_bool() == Some(false) || value.as_str() == Some("disable"));
    off.filter_map(|(rule, _)| rule.as_str())
        .map(|rule| {
            if name == TOOL {
                rule.to_owned()
            } else {
                format!("{name}/{rule}")
            }
        })
        .collect()
}

/// The settings file that the analyzer takes for a folder: the nearest one above its files.
fn nearest(folder: &str, is_there: impl Fn(&str) -> bool) -> Option<String> {
    let mut folder = folder;
    loop {
        let file = graph::join(folder, OPTIONS);
        if is_there(&file) {
            return Some(file);
        }
        if folder.is_empty() {
            return None;
        }
        folder = folder.rsplit_once('/').map_or("", |(above, _)| above);
    }
}

/// A change that takes the plugin out of the settings of a package is still judged by it. A new package may leave it out.
pub(crate) fn judged(
    root: &Path,
    base: &str,
    packages: &BTreeSet<String>,
    changes: &[Change],
) -> Result<Judged, CheckError> {
    let is_changed = changes.iter().any(|change| {
        let end = Path::new(&change.path).extension();
        end.is_some_and(|end| end == "yaml" || end == "yml")
    });
    let mut found = Judged::new();
    for package in packages {
        let now = Settings {
            root,
            package,
            commit: None,
        };
        let mut plugins = now.named()?;
        if is_changed
            && plugins.len() < PLUGINS.len()
            && git::file_at(root, base, &graph::join(package, "pubspec.yaml"))?.is_some()
        {
            let before = Settings {
                commit: Some(base),
                ..now
            };
            for (name, off) in before.named()? {
                plugins.entry(name).or_insert(off);
            }
        }
        if plugins.is_empty() {
            continue;
        }
        let is_off = |rule: &&str| {
            let own = plugins.get(plugin(rule));
            own.is_none_or(|off| off.contains(*rule))
        };
        let off = RULES.lines().filter(is_off).map(str::to_owned);
        found.insert(package.clone(), off.collect());
    }
    Ok(found)
}

/// The settings files that the judged packages take, each with the plugins whose rules run.
pub(crate) fn settings(root: &Path, judged: &Judged) -> BTreeMap<PathBuf, BTreeSet<&'static str>> {
    let mut files: BTreeMap<PathBuf, BTreeSet<&'static str>> = BTreeMap::new();
    for (package, off) in judged {
        let file = nearest(package, |file| git::is_project_file(root, file));
        let Some(file) = file.and_then(|file| root.join(file).canonicalize().ok()) else {
            continue;
        };
        let on: BTreeSet<_> = RULES.lines().filter(|rule| !off.contains(*rule)).collect();
        let on = on.into_iter().map(plugin);
        files.entry(file).or_default().extend(on);
    }
    files
}

/// Each file that a code generator wrote and Git does not hold, for a checkout of the base, where the program needs it too.
pub(crate) fn copy_unlisted(from: &Path, to: &Path, judged: &Judged) -> Result<(), CheckError> {
    for file in git::ignored_paths(from, "*.dart")? {
        let owner = graph::owner(judged.keys(), &file);
        let target = to.join(&file);
        if owner.is_none_or(|dir| has_dot_folder(dir, &file))
            || !from.join(&file).is_file()
            || target.exists()
            || !target.parent().is_some_and(Path::is_dir)
        {
            continue;
        }
        fs::copy(from.join(&file), &target).map_err(io)?;
    }
    Ok(())
}

pub(crate) fn reads(changes: &[Change], judged: &Judged) -> bool {
    !judged.is_empty()
        && changes.iter().any(|change| {
            let name = change.path.rsplit('/').next();
            change.path.ends_with(".dart") || matches!(name, Some("pubspec.yaml" | OPTIONS))
        })
}

/// None when the folder cannot be written.
fn store() -> Option<PathBuf> {
    let all = tools::data_dir_from_env().ok()?.join(STORE);
    let path = all.join(VERSION);
    fs::create_dir_all(&path).ok()?;
    keep_newest(&all, STORE_LIMIT);
    path.canonicalize().ok()
}

/// Removes the files that no run used for the longest time, until the folder holds at most `limit` bytes.
fn keep_newest(all: &Path, limit: u64) {
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    let mut folders = vec![all.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else {
                continue;
            };
            if about.is_dir() {
                folders.push(entry.path());
            } else {
                let used = [about.accessed(), about.modified()];
                let used = used.into_iter().flatten().max();
                let used = used.unwrap_or(SystemTime::UNIX_EPOCH);
                files.push((used, about.len(), entry.path()));
            }
        }
    }
    let mut size: u64 = files.iter().map(|(_, size, _)| size).sum();
    if size <= limit {
        return;
    }
    files.sort();
    for (_, own, path) in files {
        if size <= limit {
            break;
        }
        // Another run can have removed it.
        let _ = fs::remove_file(path);
        size -= own;
    }
}

/// The files of one run and what is asked of them.
pub(crate) struct Sources<'a> {
    pub(crate) files: &'a BTreeSet<String>,
    pub(crate) generated: &'a BTreeSet<String>,
    /// The files to judge, or none for all.
    pub(crate) asked: Option<&'a BTreeSet<String>>,
}

/// The findings in the judged packages. A finding that a comment hides is left out, because `switch-offs-added` names each new comment.
pub(crate) fn marked(
    program: &Path,
    root: &Path,
    sdk: &Path,
    judged: &Judged,
    sources: &Sources<'_>,
    mut output: impl FnMut(Command) -> std::io::Result<Output>,
) -> Result<Result<Marked, String>, CheckError> {
    let root = fs::canonicalize(root).map_err(io)?;
    let mut owned: BTreeMap<&String, BTreeSet<&String>> = BTreeMap::new();
    let all = crate::dart_jobs::packages(&root)?;
    let is_asked = |file: &&String| sources.asked.is_none_or(|asked| asked.contains(*file));
    let files = sources.files.iter().filter(is_asked);
    for file in files.filter(|file| file.ends_with(".dart")) {
        let owner = graph::owner(all.iter(), file);
        let owner = owner.filter(|dir| !has_dot_folder(dir, file));
        if let Some((package, _)) = owner.and_then(|dir| judged.get_key_value(dir)) {
            owned.entry(package).or_default().insert(file);
        }
    }
    let mut groups: BTreeMap<&BTreeSet<String>, Vec<&String>> = BTreeMap::new();
    for package in owned.keys() {
        groups.entry(&judged[*package]).or_default().push(package);
    }
    let mut marked = Marked::new();
    let store = store();
    for (off, packages) in groups {
        let own = TempFolder::create("hard-eng-dart-lints")?;
        let request = own.path().join("request.json");
        let roots: Vec<PathBuf> = packages.iter().map(|dir| root.join(dir)).collect();
        let rules: Vec<&str> = RULES.lines().filter(|rule| !off.contains(*rule)).collect();
        if rules.is_empty() {
            continue;
        }
        let wanted = packages.iter().flat_map(|dir| &owned[*dir]).copied();
        let wanted: BTreeSet<&String> = wanted.collect();
        let mut body = json!({ "roots": roots, "sdk": sdk, "rules": rules });
        if sources.asked.is_some() {
            let files: Vec<PathBuf> = wanted.iter().map(|file| root.join(file)).collect();
            body["files"] = json!(files);
        }
        if let Some(store) = &store {
            body["store"] = json!(store);
        }
        fs::write(&request, body.to_string()).map_err(io)?;
        let mut command = crate::work::tool_command(Path::new("/bin/sh"), &root);
        command
            .args(["-c", READ_REQUEST])
            .arg(program)
            .arg(&request);
        let done = output(command).map_err(io)?;
        match read(&root, &done, &wanted) {
            Ok(findings) => {
                let is_own = |(file, _): &(String, Finding)| {
                    let is_judged = if file.ends_with(".dart") {
                        wanted.contains(file)
                    } else {
                        graph::owner(all.iter(), file).is_some_and(|dir| packages.contains(&dir))
                    };
                    is_judged && !sources.generated.contains(file)
                };
                let own = findings.into_iter().filter(is_own);
                for (file, one) in own {
                    let place = (file, Some(one.line), full_name(&one.rule));
                    add(
                        &mut marked,
                        place,
                        Mark::Said(one.message.clone()),
                        one.message,
                    );
                }
            }
            Err(why) => return Ok(Err(why)),
        }
    }
    Ok(Ok(marked))
}

fn read(
    root: &Path,
    done: &Output,
    wanted: &BTreeSet<&String>,
) -> Result<Vec<(String, Finding)>, String> {
    if done.status.code() != Some(0) {
        let said = str::from_utf8(&done.stderr).unwrap_or_default();
        let why = said.lines().find(|line| !line.trim().is_empty());
        return Err(format!(
            "{TOOL} judged nothing: {}",
            why.unwrap_or("it names no reason")
        ));
    }
    let mut report: Report = serde_json::from_slice(&done.stdout)
        .map_err(|error| format!("the report of {TOOL} has not the expected form: {error}"))?;
    if report.format != 1 || report.version != VERSION {
        return Err(format!("the report is not of {TOOL} {VERSION}"));
    }
    if let Some(file) = wanted
        .iter()
        .find(|file| !report.files.contains(&root.join(file)))
    {
        return Err(format!("{TOOL} did not judge {file}"));
    }
    for hidden in &report.ignored {
        if let Some(at) = report.findings.iter().position(|one| one == hidden) {
            report.findings.swap_remove(at);
        }
    }
    let inside = |mut one: Finding| {
        let file = one.file.strip_prefix(root).ok()?.to_str()?.to_owned();
        // The checkout of the base stands in another folder.
        one.message = one.message.replace(&format!("{}/", git::shown(root)), "");
        Some((file, one))
    };
    Ok(report.findings.into_iter().filter_map(inside).collect())
}

#[cfg(test)]
mod tests {
    use super::keep_newest;
    use crate::work::TempFolder;
    use std::fs::{self, File, FileTimes};
    use std::time::{Duration, SystemTime};

    #[test]
    fn a_full_store_loses_what_was_not_used_for_the_longest_time() -> Result<(), String> {
        let folder = TempFolder::create("hard-eng-store").map_err(|error| error.0)?;
        let failed = |error: std::io::Error| error.to_string();
        fs::create_dir(folder.path().join("old")).map_err(failed)?;
        for (name, age) in [("old/a", 3), ("b", 2), ("c", 1)] {
            let path = folder.path().join(name);
            fs::write(&path, "1234").map_err(failed)?;
            let then = SystemTime::now() - Duration::from_secs(age * 60);
            let times = FileTimes::new().set_accessed(then).set_modified(then);
            let file = File::options().write(true).open(&path);
            let set = file.and_then(|file| file.set_times(times));
            set.map_err(failed)?;
        }
        let left = || {
            let is_there = |name: &&str| folder.path().join(name).exists();
            ["old/a", "b", "c"].into_iter().filter(is_there).collect()
        };
        keep_newest(folder.path(), 12);
        let all: Vec<&str> = left();
        assert_eq!(all, ["old/a", "b", "c"]);
        keep_newest(folder.path(), 9);
        let newest: Vec<&str> = left();
        assert_eq!(newest, ["b", "c"]);
        Ok(())
    }
}
