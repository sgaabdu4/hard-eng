//! What in a folder of a tool can be a person's own file.
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Folders of installed packages. They hold keys and databases of their own.
pub(crate) const INSTALLED: [&str; 5] = [".dart_tool", ".gradle", ".venv", "Pods", "node_modules"];
const DATA: [&str; 17] = [
    "bak",
    "db",
    "dump",
    "gguf",
    "ipynb",
    "jks",
    "key",
    "keystore",
    "mdb",
    "mobileprovision",
    "onnx",
    "p12",
    "p8",
    "pem",
    "pfx",
    "pt",
    "pth",
];
const MORE_DATA: [&str; 3] = ["realm", "safetensors", "symbols"];
/// Private keys that have no ending, and settings of a shell that can hold them.
const NAMES: [&[u8]; 5] = [b".envrc", b"id_dsa", b"id_ecdsa", b"id_ed25519", b"id_rsa"];
/// What a database writes beside itself holds data too.
const BESIDE: [&str; 3] = ["db-journal", "db-shm", "db-wal"];
const PACKED_SQL: [&[u8]; 5] = [
    b".sql.bz2",
    b".sql.gz",
    b".sql.xz",
    b".sql.zip",
    b".sql.zst",
];
/// A longer SQL file, or one that cannot be read, counts as an export.
const READ: u64 = 1 << 20;
const SCRIPTS: [&str; 6] = ["cjs", "js", "mjs", "py", "sh", "ts"];
/// The files of one build are written close together.
const ONE_BUILD: Duration = Duration::from_secs(10);

/// An ordinary word names a tool folder only with a file of the tool beside it.
fn tools_of(folder: &str) -> Option<&'static [&'static str]> {
    Some(match folder {
        "build" => &[
            "package.json",
            "pubspec.yaml",
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
            "pyproject.toml",
            "setup.py",
            ".xcodeproj",
        ],
        "dist" => &["package.json", "pyproject.toml", "setup.py"],
        "target" => &["Cargo.toml", "pom.xml", "build.sbt"],
        "coverage" | "test-results" => &[
            "package.json",
            "pubspec.yaml",
            "Cargo.toml",
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
            "pyproject.toml",
            "setup.py",
            "pom.xml",
        ],
        ".cache" => &["package.json", "pyproject.toml", "setup.py"],
        "Pods" => &["Podfile"],
        "DerivedData" => &[".xcodeproj", ".xcworkspace", "Package.swift", "Podfile"],
        _ => return None,
    })
}

/// Whether the folder has the file that its name needs beside it.
pub(crate) fn has_its_tool(tree: &Path, folder: &Path) -> bool {
    let Some(tools) = folder.file_name().and_then(|name| tools_of(name.to_str()?)) else {
        return true;
    };
    let outer = tree.join(folder.parent().unwrap_or(Path::new("")));
    let Ok(entries) = fs::read_dir(outer) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name();
        name.to_str().is_some_and(|name| {
            tools
                .iter()
                .any(|tool| name == *tool || tool.starts_with(".xc") && name.ends_with(tool))
        })
    })
}

fn lower(name: &std::ffi::OsStr) -> Vec<u8> {
    name.as_encoded_bytes().to_ascii_lowercase()
}

fn parts(path: &Path) -> impl Iterator<Item = Vec<u8>> + '_ {
    path.components().map(|one| lower(one.as_os_str()))
}

fn is_env(name: &[u8]) -> bool {
    let is_one = name == b".env" || name.starts_with(b".env.") || name.ends_with(b".env");
    is_one && name != b".env.example"
}

/// Whether the path, from the top of the worktree, looks like data or a file of a person.
pub(crate) fn is_personal(path: &Path) -> bool {
    let name = path.file_name().map(lower).unwrap_or_default();
    let end = path.extension().map(lower).unwrap_or_default();
    let is_data = DATA
        .iter()
        .chain(&MORE_DATA)
        .chain(&BESIDE)
        .any(|one| end == one.as_bytes())
        || end.starts_with(b"sqlite")
        || is_packed_sql(&name)
        || NAMES.contains(&name.as_slice());
    let is_recording = [b"mp4".as_slice(), b"mov"].contains(&end.as_slice())
        && !parts(path).any(|one| one == b"test-results" || one == b"playwright-report");
    let is_symbols = parts(path).any(|one| one.ends_with(b".dsym"));
    is_env(&name) || is_data || is_recording || is_upload(path) || is_symbols
}

fn is_packed_sql(name: &[u8]) -> bool {
    PACKED_SQL.iter().any(|one| name.ends_with(one))
}

pub(crate) fn is_sql(path: &Path) -> bool {
    let name = path.file_name().map(lower).unwrap_or_default();
    name.ends_with(b".sql") || is_packed_sql(&name)
}

/// Whether the file is an export of a database as SQL: rows with their tables, or rows that a dump
/// program wrote. A build copies the steps of a schema beside its output, and those can be made again.
pub(crate) fn is_export(file: &Path) -> bool {
    if !is_sql(file) {
        return false;
    }
    if file.extension().map(lower).unwrap_or_default() != b"sql" {
        return true;
    }
    let mut text = Vec::new();
    let read = fs::File::open(file).and_then(|open| open.take(READ).read_to_end(&mut text));
    if !read.is_ok_and(|size| (size as u64) < READ) {
        return true;
    }
    // Text of two bytes a letter is not read, so it stays.
    if text.contains(&0) {
        return true;
    }
    let text = String::from_utf8_lossy(&text).to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let has = |wanted: [&str; 2]| words.windows(2).any(|two| two == wanted);
    let is_dump = ["postgresql database dump", "mysql dump", "mariadb dump"]
        .iter()
        .any(|head| text.contains(head));
    let is_copy = has(["from", "stdin"]) || has(["from", "stdin;"]);
    is_copy && words.contains(&"copy")
        || (is_dump || text.contains("create table")) && has_rows(&words)
}

/// `INSERT INTO`, `INSERT IGNORE INTO`, `REPLACE INTO` and `INSERT [table]`, and no trigger or policy
/// that only names an insert.
fn has_rows(words: &[&str]) -> bool {
    words.iter().enumerate().any(|(at, word)| {
        let next = words.get(at + 1..).unwrap_or_default();
        let is_into = |most: usize| next.iter().take(most).any(|word| *word == "into");
        match *word {
            "insert" => {
                is_into(4)
                    || next.first().is_some_and(|table| table.starts_with('['))
                    || next.get(1).is_some_and(|word| word.starts_with("values"))
            }
            "replace" => is_into(3),
            _ => false,
        }
    })
}

/// What a build of Next.js writes for one route.
const ROUTE_ENDINGS: [&str; 6] = [".js", ".nft.json", ".ts", ".html", ".rsc", ".meta"];

/// A file in an `uploads` folder of `.next`. A route with that name is output of the build, which
/// lies below `server`, `static` or `types` and is known by its ending: a server can save the file
/// of a person beside its own route.
fn is_upload(path: &Path) -> bool {
    let all: Vec<Vec<u8>> = parts(path).collect();
    let is_next = |one: &Vec<u8>| one == b".next";
    let (Some(first), Some(last)) = (all.iter().position(is_next), all.iter().rposition(is_next))
    else {
        return false;
    };
    let built = all[last + 1..].iter().find(|one| *one != b"dev");
    let is_below = built
        .is_some_and(|one| [b"server".as_slice(), b"static", b"types"].contains(&one.as_slice()));
    let is_route = is_below
        && all.last().is_some_and(|name| {
            ROUTE_ENDINGS
                .iter()
                .any(|end| name.ends_with(end.as_bytes()))
        });
    !is_route && all[first + 1..].iter().any(|one| one == b"uploads")
}

fn is_script(path: &Path) -> bool {
    let end = path.extension().map(lower).unwrap_or_default();
    SCRIPTS.iter().any(|one| end == one.as_bytes())
}

/// A type file, and a script with one beside it, are written by a tool.
fn is_built(path: &Path) -> bool {
    let name = path.file_name().map(lower).unwrap_or_default();
    let types = ["d.ts", "d.mts", "d.cts"];
    let is_types = types
        .iter()
        .any(|end| name.ends_with(format!(".{end}").as_bytes()));
    is_types || types.iter().any(|end| path.with_extension(end).is_file())
}

#[derive(Default)]
struct Ages {
    /// The oldest file that a build wrote.
    first: Option<SystemTime>,
    scripts: Vec<(PathBuf, Option<SystemTime>)>,
}

fn ages(tree: &Path, folder: &Path, found: &mut Ages) {
    let Ok(entries) = fs::read_dir(tree.join(folder)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = folder.join(entry.file_name());
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let is_installed = entry
                .file_name()
                .to_str()
                .is_some_and(|one| INSTALLED.contains(&one));
            if !is_installed {
                ages(tree, &name, found);
            }
            continue;
        }
        if !kind.is_file() || is_personal(&name) || entry.file_name() == ".DS_Store" {
            continue;
        }
        let changed = entry.metadata().and_then(|one| one.modified()).ok();
        if is_script(&name) && !is_built(&tree.join(&name)) {
            found.scripts.push((name, changed));
        } else if let Some(changed) = changed {
            found.first = Some(found.first.map_or(changed, |first| first.min(changed)));
        }
    }
}

/// The scripts of a `build` or `dist` folder that no build wrote, as far as can be told: each one
/// is older than every file of the build, or there is no such file.
pub(crate) fn hand_scripts(tree: &Path, folder: &Path) -> Vec<PathBuf> {
    let is_one = folder
        .file_name()
        .is_some_and(|name| name == "build" || name == "dist");
    if !is_one {
        return Vec::new();
    }
    let mut found = Ages::default();
    ages(tree, folder, &mut found);
    let is_before = |changed: Option<SystemTime>| match (changed, found.first) {
        (Some(changed), Some(first)) => first
            .duration_since(changed)
            .is_ok_and(|gap| gap > ONE_BUILD),
        _ => true,
    };
    let mut hand: Vec<PathBuf> = found
        .scripts
        .into_iter()
        .filter(|(_, changed)| is_before(*changed))
        .map(|(name, _)| name)
        .collect();
    hand.sort();
    hand
}
