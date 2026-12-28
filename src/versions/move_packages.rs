//! Sets the versions in the package files and lets the pinned Bun write the lock. `bun update`
//! is not used: it lays the package files out anew, and it leaves overrides and catalogs as they are.
use super::above;
use super::bun::{self, INSTALL};
use super::manifest::{Form, Wanted, moved};
use super::moves::{Before, Step, Why};
use super::refresh::cut;
use super::rule::{AGE, order};
use super::tree::{From, Tree};
use crate::booking::Hold;
use crate::packages::tool;
use crate::plain;
use crate::stack::find::split;
use crate::supply;
use crate::version_only::{Answer, joined, of_work};
use crate::work::os;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const LOCK: &str = "bun.lock";
const SETTINGS: &str = "bunfig.toml";
/// The last lines of Bun that are shown.
const SHOWN: usize = 20;
const INTERRUPTED: &str = "interrupted between two steps, and git status shows what moved";

pub(super) fn lock(folder: &str) -> String {
    joined(folder, LOCK)
}

pub(super) fn folder_of_lock(file: &str) -> Option<&str> {
    let (folder, name) = split(file);
    (name == LOCK).then_some(folder)
}

/// For each step nothing, or why it cannot be made. All go together first. When that fails, each
/// one goes alone.
pub(super) fn run(root: &Path, steps: &[Step<'_>]) -> Result<Vec<Option<Why>>, String> {
    if steps.is_empty() {
        return Ok(Vec::new());
    }
    let bun = supply::program("bun")
        .map_err(|why| format!("{why}. Next step: run hard-eng tools install bun"))?;
    let mut stops = BTreeMap::new();
    for step in steps {
        stops
            .entry(step.folder)
            .or_insert_with(|| above::stops(&bun, root, step.folder));
    }
    if bun::is_interrupted() {
        return Err("interrupted, and nothing was changed".into());
    }
    // One hold over all steps, so a signal between two of them also ends with its words.
    let hold = Hold::begin().map_err(|error| format!("signal setup: {}", error.kind()))?;
    let stop = |step: &Step| stops.get(step.folder).cloned().flatten();
    let free: Vec<&Step> = steps.iter().filter(|step| stop(step).is_none()).collect();
    let mut failed = match free.as_slice() {
        [] => None,
        free => attempt(root, &bun, free)?,
    };
    let (is_done, is_alone) = (failed.is_none(), free.len() == 1);
    // When the common try ran out of time, its own words say so.
    let untried = match bun::is_out_of_time() {
        true => failed.clone(),
        false => Some(vec![
            "not tried alone, because the install of another package was stopped at its time limit"
                .to_owned(),
        ]),
    };
    let one = |step: &Step<'_>| match stop(step) {
        Some(why) => Ok(Some(vec![why])),
        None if is_done => Ok(None),
        None if is_alone => Ok(failed.take()),
        // Each one alone would wait as long again.
        None if bun::is_out_of_time() => Ok(untried.clone()),
        None if hold.has_signal() => Err(INTERRUPTED.into()),
        None => attempt(root, &bun, &[step]),
    };
    let done = steps.iter().map(one).collect::<Result<_, _>>()?;
    match hold.end() {
        true => Err(INTERRUPTED.into()),
        false => Ok(done),
    }
}

/// An error means that the tree could not be put back.
fn attempt(root: &Path, bun: &Path, steps: &[&Step<'_>]) -> Result<Option<Why>, String> {
    let mut files: BTreeSet<String> = steps.iter().map(|step| lock(step.folder)).collect();
    files.extend(
        steps
            .iter()
            .flat_map(|step| step.held.iter().map(|one| one.file.clone())),
    );
    let before = Before::read(root, files)?;
    let changed = before.or_restore(|| change(root, bun, steps, &before))?;
    Ok(changed.err())
}

fn change(root: &Path, bun: &Path, steps: &[&Step<'_>], before: &Before<'_>) -> Result<(), Why> {
    let line = |why: String| vec![why];
    let mut folders: BTreeMap<&str, Vec<&Step>> = BTreeMap::new();
    for step in steps {
        folders.entry(step.folder).or_default().push(step);
    }
    for (folder, steps) in folders {
        no_scanner(root, folder).map_err(line)?;
        let mut to = BTreeMap::new();
        for step in &steps {
            let wanted = Wanted {
                to: &step.to,
                from: step.held.iter().map(|one| one.version.as_str()).collect(),
            };
            if to.insert(step.name, wanted).is_some() {
                return Err(line(format!(
                    "the versions of {} in use go to different releases",
                    step.name
                )));
            }
        }
        let files: BTreeSet<&str> = steps
            .iter()
            .flat_map(|step| step.held.iter().map(|one| one.file.as_str()))
            .collect();
        let age = steps.iter().map(|step| step.age).max().unwrap_or(AGE);
        let young: Vec<&str> = steps
            .iter()
            .filter(|step| step.is_young)
            .map(|step| step.name)
            .collect();
        // With the sign at once Bun could take a higher release that the range allows and that
        // is held or has a known fault. An entry that the lock has and that fits stays.
        for form in [Form::Exact, Form::Signed] {
            for file in &files {
                let text = moved(before.text(file), &to, form).map_err(line)?;
                before.write(file, &text).map_err(line)?;
            }
            install(bun, &root.join(folder), (age, &young))?;
        }
    }
    stays_behind(root, steps).map_err(line)?;
    match of_work(root, "HEAD") {
        Ok(Answer::Yes(_)) => Ok(()),
        Ok(Answer::No { file, why }) => {
            let mut lines = vec![format!("{file} {why}")];
            lines.extend(steps.iter().filter_map(|step| patched(before, step)));
            Err(lines)
        }
        Err(error) => Err(line(error.0)),
    }
}

/// What a person does with a package that a patch of the project changes: Bun ties the patch to one version.
fn patched(before: &Before<'_>, step: &Step<'_>) -> Option<String> {
    let lock = plain::object(before.text(&lock(step.folder))).ok()?;
    let patches = lock.get("patchedDependencies")?.as_object()?;
    let is_own = |key: &&String| {
        step.held
            .iter()
            .any(|one| **key == format!("{}@{}", one.name, one.version))
    };
    let key = patches.keys().find(is_own)?;
    let file = patches
        .get(key)
        .and_then(serde_json::Value::as_str)
        .unwrap_or("its file");
    Some(format!(
        "{key} has a patch of this project, {file}. Next step: set {} to {} by hand in package.json and in the key of patchedDependencies, run bun install --ignore-scripts, and test that the patch still does its work",
        step.name, step.to
    ))
}

/// Bun starts the scanner of its settings at each install, also with `--ignore-scripts`.
fn no_scanner(root: &Path, folder: &str) -> Result<(), String> {
    let file = joined(folder, SETTINGS);
    let text = match std::fs::read_to_string(root.join(&file)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("{file} cannot be read: {}", error.kind())),
    };
    let table: toml::Table = text
        .parse()
        .map_err(|_| format!("{file} cannot be read as TOML"))?;
    let security = table.get("install").and_then(|own| own.get("security"));
    if security.is_some_and(|own| own.get("scanner").is_some()) {
        return Err(format!(
            "{file} names a security scanner, and Bun would run it. This command runs no code of the project"
        ));
    }
    Ok(())
}

fn install(program: &Path, folder: &Path, (age, young): (u64, &[&str])) -> Result<(), Why> {
    let age = format!("--minimum-release-age={age}");
    let mut words = os(&["install", "--lockfile-only", "--ignore-scripts", &age]);
    words.extend(
        young
            .iter()
            .map(|name| format!("--minimum-release-age-excludes={name}").into()),
    );
    let run = bun::run(tool(program, folder, &words), INSTALL).map_err(|why| vec![why])?;
    if run.status.success() {
        return Ok(());
    }
    let said = String::from_utf8(run.stderr)
        .unwrap_or_else(|bad| bad.into_bytes().escape_ascii().to_string());
    let lines: Vec<&str> = said
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let from = lines.len().saturating_sub(SHOWN);
    Err(lines.iter().skip(from).map(|line| cut(line)).collect())
}

fn stays_behind(root: &Path, steps: &[&Step<'_>]) -> Result<(), String> {
    let here = Tree::present(root)?.read().held;
    for step in steps {
        for one in &here {
            let is_own = one.name == step.name
                && matches!(&one.from, From::Bun { folder, .. } if folder == step.folder);
            let is_behind = order(&one.version) < order(&step.to);
            if is_own && is_behind && one.barred_by(&step.to).is_none() {
                return Err(format!(
                    "{} still holds {} {} after the install",
                    lock(step.folder),
                    one.name,
                    one.version
                ));
            }
        }
    }
    Ok(())
}
