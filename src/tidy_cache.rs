//! A database that a tool keeps in its own cache, with the proof that the tool made it.
use std::fs;
use std::path::Path;

const GATSBY: [&str; 4] = [
    "gatsby-config.js",
    "gatsby-config.ts",
    "gatsby-config.mjs",
    "gatsby-config.cjs",
];
const ANGULAR: [&str; 4] = [
    "angular-compiler.db",
    "angular-compiler-sqlite.db",
    "angular-i18n.db",
    "angular-i18n-sqlite.db",
];
const LMDB: [&str; 2] = ["data.mdb", "lock.mdb"];
const MYPY_TAG: &str = "automatically created by mypy";

/// Whether `path`, from the top of the worktree, is such a database. Its name and its place in the
/// cache are the ones that the tool gives it, and the tool's mark or project file is there.
pub(crate) fn is_proved(tree: &Path, path: &Path) -> bool {
    let parts: Vec<&str> = path
        .components()
        .map(|one| one.as_os_str().to_str().unwrap_or_default())
        .collect();
    let mut outer = tree.to_owned();
    for (at, part) in parts.iter().enumerate() {
        let below: Vec<&str> = parts[at + 1..].iter().map(|one| store(one)).collect();
        let is_its = match (*part, below.as_slice()) {
            (".mypy_cache", [version, name]) => {
                is_version(version) && is_mypy_store(name) && has_tag(&outer.join(part))
            }
            (".angular", ["cache", _, .., name]) => {
                ANGULAR.contains(name) && outer.join("angular.json").is_file()
            }
            (".parcel-cache", [name]) => LMDB.contains(name) && uses_parcel(&outer),
            (".cache", ["data", "datastore", name] | ["caches-lmdb", name]) => {
                LMDB.contains(name) && GATSBY.iter().any(|one| outer.join(one).is_file())
            }
            _ => false,
        };
        if is_its {
            return true;
        }
        outer.push(part);
    }
    false
}

/// The database that a file belongs to: a database writes some files beside itself.
fn store(name: &str) -> &str {
    ["-journal", "-shm", "-wal"]
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(name)
}

/// `3.13`, as mypy names the folder of one Python version.
fn is_version(name: &str) -> bool {
    let digits = |one: &str| !one.is_empty() && one.bytes().all(|byte| byte.is_ascii_digit());
    name.split_once('.')
        .is_some_and(|(major, minor)| digits(major) && digits(minor))
}

/// `cache.db`, or one of its parts `cache.1.db`.
fn is_mypy_store(name: &str) -> bool {
    let part = name
        .strip_prefix("cache.")
        .and_then(|one| one.strip_suffix(".db"));
    name == "cache.db" || part.is_some_and(|one| one.bytes().all(|byte| byte.is_ascii_digit()))
}

fn has_tag(cache: &Path) -> bool {
    fs::read_to_string(cache.join("CACHEDIR.TAG")).is_ok_and(|text| text.contains(MYPY_TAG))
}

fn uses_parcel(folder: &Path) -> bool {
    let Ok(text) = fs::read(folder.join("package.json")) else {
        return false;
    };
    let Ok(file) = serde_json::from_slice::<serde_json::Value>(&text) else {
        return false;
    };
    ["dependencies", "devDependencies"]
        .iter()
        .filter_map(|list| file.get(list)?.as_object())
        .flat_map(|list| list.keys())
        .any(|name| name == "parcel" || name.starts_with("@parcel/"))
}
