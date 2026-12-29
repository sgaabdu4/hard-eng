//! One Dart test file in a checkout of its own commit.

use crate::analyzer::Sdk;
use crate::analyzer::generated::names;
use crate::booking::Booking;
use crate::dart_jobs::resolved::{PUB_VARIABLES, first_lines};
use crate::dart_test::{self, Runner, Start};
use crate::git;
use crate::prepared::{Copies, Prepared};
use crate::regression_run::{Seen, Stop};
use crate::short_folder::ShortFolder;
use crate::work::{self, CheckError, io};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use yaml_serde::Value;

const PUBSPEC: &str = "pubspec.yaml";
const LOCK: &str = "pubspec.lock";
const GENERATOR: &str = "build_runner";
const NO_PACKAGE: &str = "no pubspec.yaml stands above it";

/// The folder of the package that holds the file, and the name of the file in it.
fn package_of(root: &Path, file: &str) -> Option<(PathBuf, String)> {
    let path = root.join(git::name_of(file)?);
    let mut above = path.ancestors().skip(1);
    let package = above
        .by_ref()
        .take_while(|folder| folder.starts_with(root))
        .find(|folder| folder.join(PUBSPEC).is_file())?;
    let inside = path.strip_prefix(package).ok()?.to_str()?;
    Some((package.to_owned(), inside.to_owned()))
}

/// The folder of the package from the root, with a slash at its end, or nothing for the root itself.
pub(crate) fn folder_of(root: &Path, file: &str) -> Option<String> {
    let (package, _) = package_of(root, file)?;
    let folder = package.strip_prefix(root).ok()?.to_str()?;
    Some(match folder {
        "" => String::new(),
        folder => format!("{folder}/"),
    })
}

/// A member of a workspace has its lock at the top of the workspace.
fn lock_folder(top: &Path, package: &Path) -> PathBuf {
    let is_member = |folder: &Path| {
        let manifest = fs::read(folder.join(PUBSPEC)).unwrap_or_default();
        let manifest: Value = yaml_serde::from_slice(&manifest).unwrap_or_default();
        manifest.get("resolution").and_then(Value::as_str) == Some("workspace")
    };
    if !is_member(package) {
        return package.to_owned();
    }
    package
        .ancestors()
        .skip(1)
        .take_while(|folder| folder.starts_with(top))
        .find(|folder| folder.join(PUBSPEC).is_file() && !is_member(folder))
        .unwrap_or(package)
        .to_owned()
}

/// Gets the packages of each file from the lock of the commit. A project that ignores its lock has the present one on both
/// sides. Gives the files that have no packages, each with the reason.
pub(crate) fn resolve<'a>(
    root: &Path,
    prepared: &Prepared,
    sdk: &Sdk,
    lease: &Booking<'_>,
    files: &BTreeSet<&'a str>,
) -> Result<BTreeMap<&'a str, String>, CheckError> {
    let mut known: BTreeMap<PathBuf, Option<String>> = BTreeMap::new();
    let mut refused = BTreeMap::new();
    for file in files {
        let Some((package, _)) = package_of(prepared.root(), file) else {
            refused.insert(*file, format!("{file}: {NO_PACKAGE}"));
            continue;
        };
        let why = match known.get(&package) {
            Some(why) => why.clone(),
            None => {
                let why = refusal(root, prepared, sdk, lease, &package)?;
                known.insert(package, why.clone());
                why
            }
        };
        if let Some(why) = why {
            refused.insert(*file, format!("the packages of {file} cannot be resolved: {why} Next step: check out that commit in another folder with git worktree add, and run dart pub get or flutter pub get there."));
        }
    }
    Ok(refused)
}

fn refusal(
    root: &Path,
    prepared: &Prepared,
    sdk: &Sdk,
    lease: &Booking<'_>,
    package: &Path,
) -> Result<Option<String>, CheckError> {
    let place = lock_folder(prepared.checkout().path(), package);
    let is_held = place.join(LOCK).is_file();
    if !is_held && let Ok(inside) = place.strip_prefix(prepared.root()) {
        let own = root.join(inside).join(LOCK);
        if own.is_file() {
            fs::copy(own, place.join(LOCK)).map_err(io)?;
        }
    }
    // Flutter has steps of its own after pub, such as the texts of the app.
    let flutter = match dart_test::uses_flutter(package)? {
        true => sdk.flutter(),
        false => None,
    };
    let mut why = None;
    // The network is asked only for a package that the cache does not hold.
    for offline in [Some("--offline"), None] {
        let mut command = work::tool_command(flutter.as_ref().unwrap_or(&sdk.dart()), &place);
        command
            .args(["--suppress-analytics", "pub", "get", "--no-example"])
            .args(offline)
            .args(is_held.then_some("--enforce-lockfile"));
        for name in PUB_VARIABLES {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        let done = lease.output(command).map_err(io)?;
        if done.status.success() {
            return Ok(None);
        }
        why = Some(first_lines(&done.stderr));
    }
    Ok(why)
}

/// The made files whose source `text` gives with other bytes than the head, each with that source.
pub(crate) fn stale(
    root: &Path,
    head: &str,
    copies: &Copies,
    text: impl Fn(&str) -> Result<Option<Vec<u8>>, CheckError>,
) -> Result<Vec<(String, String)>, CheckError> {
    let mut found = Vec::new();
    for (file, source) in copies.made_dart() {
        let old = text(&source)?;
        if old.is_some() && old != git::file_at(root, head, &source)? {
            found.push((file.clone(), source));
        }
    }
    Ok(found)
}

/// Makes the stale files again from the sources of this checkout. Gives what stays in the way.
pub(crate) fn make_again(
    (root, prepared, head): (&Path, &Prepared, &str),
    sdk: &Sdk,
    lease: &Booking<'_>,
    copies: &Copies,
) -> Result<Vec<String>, CheckError> {
    let place = prepared.root();
    let found = stale(root, head, copies, |source| {
        Ok(git::read_project_file(place, source))
    })?;
    let mut packages: BTreeMap<PathBuf, (String, String)> = BTreeMap::new();
    for one in found {
        if let Some((package, _)) = package_of(place, &one.0) {
            packages.entry(package).or_insert(one);
        }
    }
    let mut told = Vec::new();
    for (package, (file, source)) in packages {
        let begin = format!(
            "{file} is a copy that was made from another {source} than the one of this side, so the code there may not compile with it"
        );
        if !names(&package.join(PUBSPEC), GENERATOR) {
            told.push(format!(
                "{begin}, and pubspec.yaml names no {GENERATOR} that could make it again. Next step: commit the made file, or put the fix in a file that no made file is a part of."
            ));
            continue;
        }
        let mut command = work::tool_command(&sdk.dart(), &package);
        command.args(["--suppress-analytics", "run", GENERATOR, "build"]);
        command.arg("--delete-conflicting-outputs");
        let done = lease.output(command).map_err(io)?;
        if !done.status.success() {
            let why = first_lines(&[done.stdout, done.stderr].concat());
            told.push(format!(
                "{begin}, and {GENERATOR} could not make it again: {why} Next step: check out the commit before the fix in another folder with git worktree add, and run dart run {GENERATOR} build there to see the reason."
            ));
        }
    }
    Ok(told)
}

pub(crate) fn run_file(
    root: &Path,
    file: &str,
    sdk: &Sdk,
    lease: &Booking<'_>,
) -> Result<Seen, CheckError> {
    let Some((package, inside)) = package_of(root, file) else {
        return Ok(Err(Stop::NotRun(format!("{file}: {NO_PACKAGE}"))));
    };
    let (dart, flutter) = (sdk.dart(), sdk.flutter());
    let runner = match (dart_test::uses_flutter(&package)?, &flutter) {
        (false, _) => Runner::Dart(&dart),
        (true, Some(flutter)) => Runner::Flutter(flutter),
        (true, None) => {
            let why = format!(
                "{file} needs Flutter, and the Dart SDK of PATH is not in one. Next step: put the bin folder of Flutter first in PATH."
            );
            return Ok(Err(Stop::NotRun(why)));
        }
    };
    let out = work::TempFolder::create("hard-eng-replay")?;
    // What a test leaves in the temporary folder does not reach the next run.
    let own = ShortFolder::create(out.path()).map_err(io)?;
    let start = Start {
        runner,
        package: &package,
        out: out.path(),
        files: &[inside],
        workers: 1,
        coverage: false,
        together: false,
    };
    let ran = dart_test::run(&start, |mut command| {
        command.env("TMPDIR", own.path());
        lease.output(command)
    })?;
    Ok(dart_test::ended(&ran.report, ran.lines).map_err(|_| Stop::NoReport))
}
