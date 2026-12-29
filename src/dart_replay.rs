//! One Dart test file in a checkout of its own commit.

use crate::analyzer::Sdk;
use crate::analyzer::generated::names;
use crate::booking::Booking;
use crate::covered::project_path;
use crate::dart_jobs::resolved::{PUB_VARIABLES, first_lines};
use crate::dart_test::{self, Runner, Start};
use crate::git;
use crate::graph;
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

/// The files of the project that this Dart file imports or exports.
fn imports(packages: &Packages, file: &str, text: &[u8]) -> BTreeSet<String> {
    named_by(packages, file, text, &["import ", "export "])
}

/// The folder of each package of the project by its name.
pub(crate) type Packages = BTreeMap<String, String>;

pub(crate) fn packages(root: &Path) -> Result<Packages, CheckError> {
    let mut found = Packages::new();
    for file in git::tree_files(root, ".")? {
        let folder = file
            .strip_suffix(PUBSPEC)
            .filter(|folder| folder.is_empty() || folder.ends_with('/'));
        let Some(folder) = folder else {
            continue;
        };
        let text = git::read_project_file(root, &file).unwrap_or_default();
        let text = String::from_utf8(text).unwrap_or_default();
        let name = text.lines().find_map(|line| line.strip_prefix("name:"));
        let name = name
            .and_then(|name| name.split('#').next())
            .unwrap_or_default();
        found.insert(
            name.trim().trim_matches(['"', '\'']).to_owned(),
            folder.to_owned(),
        );
    }
    Ok(found)
}

/// The files of the project that this Dart file names on lines that start with one of these words.
pub(crate) fn named_by(
    packages: &Packages,
    file: &str,
    text: &[u8],
    words: &[&str],
) -> BTreeSet<String> {
    let Ok(text) = std::str::from_utf8(text) else {
        return BTreeSet::new();
    };
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let lines = text
        .lines()
        .filter(|line| words.iter().any(|word| line.starts_with(word)));
    let named = lines.filter_map(|line| graph::quoted(line).next());
    let path = |(_, name): (usize, &str)| match name.split_once(':') {
        None => project_path(folder, name),
        Some(("package", inside)) => {
            let (package, rest) = inside.split_once('/')?;
            Some(format!("{}lib/{rest}", packages.get(package)?))
        }
        Some(_) => None,
    };
    named.filter_map(path).collect()
}

/// The made files with an input that has other bytes in `text` than at the head, each with that input: the file beside
/// it, or one that either of the two imports.
pub(crate) fn stale(
    root: &Path,
    head: &str,
    copies: &Copies,
    text: impl Fn(&str) -> Result<Option<Vec<u8>>, CheckError>,
) -> Result<Vec<(String, String)>, CheckError> {
    let mut is_same: BTreeMap<String, bool> = BTreeMap::new();
    let packages = packages(root)?;
    let mut found = Vec::new();
    for (file, bytes, source) in copies.made_dart() {
        let Some(old) = text(&source)? else {
            continue;
        };
        let mut inputs = vec![source.clone()];
        inputs.extend(imports(&packages, &source, &old));
        inputs.extend(imports(&packages, file, bytes));
        for input in inputs {
            let is_same = match is_same.get(&input) {
                Some(is_same) => *is_same,
                None => {
                    let is_equal = text(&input)? == git::file_at(root, head, &input)?;
                    *is_same.entry(input.clone()).or_insert(is_equal)
                }
            };
            if !is_same {
                found.push((file.clone(), input));
                break;
            }
        }
    }
    Ok(found)
}

/// Makes the stale files again from the sources of this checkout. Gives what stays in the way, and the files made again.
pub(crate) fn make_again(
    (root, prepared, head): (&Path, &Prepared, &str),
    sdk: &Sdk,
    lease: &Booking<'_>,
    copies: &Copies,
) -> Result<(Vec<String>, Vec<String>), CheckError> {
    let place = prepared.root();
    let found = stale(root, head, copies, |source| {
        Ok(git::read_project_file(place, source))
    })?;
    let mut packages: BTreeMap<PathBuf, Vec<(String, String)>> = BTreeMap::new();
    for one in found {
        if let Some((package, _)) = package_of(place, &one.0) {
            packages.entry(package).or_default().push(one);
        }
    }
    let (mut told, mut made) = (Vec::new(), Vec::new());
    for (package, files) in packages {
        let Some((file, source)) = files.first() else {
            continue;
        };
        let begin = format!(
            "{file} is a copy that was made with another {source} than the one of this side, so the code there may not compile with it"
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
            continue;
        }
        made.extend(files.into_iter().map(|(file, _)| file));
    }
    Ok((told, made))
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

#[cfg(test)]
mod tests {
    use super::{Packages, named_by};

    #[test]
    fn an_import_of_a_package_names_the_file_of_that_package() {
        let packages = Packages::from(
            [("app", "packages/app/"), ("models", "packages/models/")]
                .map(|(name, folder)| (name.to_owned(), folder.to_owned())),
        );
        let text = b"import 'package:models/user.dart';\nimport 'package:app/a.dart';\nimport 'package:http/http.dart';\nimport 'b.dart';\n";
        let found = named_by(
            &packages,
            "packages/app/test/a_test.dart",
            text,
            &["import "],
        );
        let found: Vec<&str> = found.iter().map(String::as_str).collect();
        assert_eq!(
            found,
            [
                "packages/app/lib/a.dart",
                "packages/app/test/b.dart",
                "packages/models/lib/user.dart"
            ]
        );
    }
}
