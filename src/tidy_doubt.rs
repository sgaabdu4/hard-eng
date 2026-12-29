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
/// Exports of tables. A build can copy a tracked one.
const ROWS: [&str; 13] = [
    "avro", "bson", "csv", "dmp", "feather", "jsonl", "ndjson", "ods", "parquet", "rdb", "tsv",
    "xls", "xlsx",
];
const PACKED: [&str; 6] = ["bz2", "gz", "lz4", "xz", "zip", "zst"];
/// An archive right in one of these folders was put there. Tools keep theirs deeper.
const ARCHIVES: [&str; 4] = ["7z", "tar", "tgz", "zip"];
const OUTPUTS: [&str; 5] = [".cache", "build", "coverage", "dist", "target"];
const EXPORTS: [&str; 3] = ["backup", "dump", "export"];
/// `next build` writes these about its pages.
const OF_NEXT: [&str; 2] = [".next/export-detail.json", ".next/export-marker.json"];
/// A longer SQL file, or one that cannot be read, can hold rows.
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
        || NAMES.contains(&name.as_slice());
    let is_recording = [b"mp4".as_slice(), b"mov"].contains(&end.as_slice())
        && !parts(path).any(|one| one == b"test-results" || one == b"playwright-report");
    let is_symbols = parts(path).any(|one| one.ends_with(b".dsym"));
    is_env(&name) || is_data || is_recording || is_upload(path) || is_symbols
}

/// A database or settings with secrets. Installed packages hold keys and models of their own, but seldom these.
pub(crate) fn is_kept_data(path: &Path) -> bool {
    let name = path.file_name().map(lower).unwrap_or_default();
    let end = path.extension().map(lower).unwrap_or_default();
    let is_database = ["bak", "db", "dump", "mdb", "realm"]
        .iter()
        .chain(&BESIDE)
        .any(|one| end == one.as_bytes());
    is_env(&name) || name == b".envrc" || is_database || end.starts_with(b"sqlite")
}

fn is_packed_sql(path: &Path) -> bool {
    let name = path.file_name().map(lower).unwrap_or_default();
    PACKED_SQL.iter().any(|one| name.ends_with(one))
}

fn ends(file: &Path, endings: &[&str]) -> bool {
    let end = file.extension().map(lower).unwrap_or_default();
    endings.iter().any(|one| end == one.as_bytes())
}

/// An export of tables, also a packed one. JSON is one only when its name says so.
fn is_table(file: &Path) -> bool {
    let inner = if ends(file, &PACKED) {
        file.with_extension("")
    } else {
        file.to_owned()
    };
    let name = inner.file_name().map(lower).unwrap_or_default();
    let is_said = |word: &str| name.windows(word.len()).any(|part| part == word.as_bytes());
    if OF_NEXT.iter().any(|one| file.ends_with(one)) {
        return false;
    }
    ends(&inner, &ROWS) || ends(&inner, &["json"]) && EXPORTS.iter().any(|word| is_said(word))
}

fn is_put_archive(file: &Path) -> bool {
    let is_archive = ends(file, &ARCHIVES) || ends(&file.with_extension(""), &["tar"]);
    let folder = file.parent().and_then(Path::file_name);
    let is_output = folder.is_some_and(|name| OUTPUTS.iter().any(|one| name == *one));
    is_archive && is_output && !is_beside_its_wheel(file)
}

/// Whether the build of a Python package made the archive: `name-1.0.tar.gz` stands beside `name-1.0-py3-none-any.whl`.
fn is_beside_its_wheel(file: &Path) -> bool {
    let name = file.file_name().and_then(|name| name.to_str());
    let (Some(folder), Some(name)) = (
        file.parent(),
        name.and_then(|name| name.strip_suffix(".tar.gz")),
    ) else {
        return false;
    };
    let is_wheel = |other: &str| {
        let rest = other
            .strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('-'));
        rest.is_some_and(|rest| rest.ends_with(".whl"))
    };
    let mut others = fs::read_dir(folder).into_iter().flatten().flatten();
    others.any(|other| other.file_name().to_str().is_some_and(is_wheel))
}

/// Whether the file is an export of tables, or SQL that can hold rows of a database. Each doubt says yes.
pub(crate) fn can_hold_rows(file: &Path) -> bool {
    if is_packed_sql(file) {
        return true;
    }
    if is_table(file) || is_put_archive(file) {
        return true;
    }
    let end = file.extension().map(lower).unwrap_or_default();
    if end != b"sql" {
        return false;
    }
    let mut text = Vec::new();
    let read = fs::File::open(file).and_then(|open| open.take(READ).read_to_end(&mut text));
    // Text of two bytes a letter holds a zero.
    if !read.is_ok_and(|size| (size as u64) < READ) || text.contains(&0) {
        return true;
    }
    text.make_ascii_lowercase();
    [b"insert".as_slice(), b"replace", b"copy"]
        .iter()
        .any(|word| text.windows(word.len()).any(|part| part == *word))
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
        if !kind.is_file()
            || is_personal(&name)
            || is_packed_sql(&name)
            || entry.file_name() == ".DS_Store"
        {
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
