//! Which ignored files a tool or the main checkout can give again.
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tidy_cache;
use crate::tidy_doubt::{self, INSTALLED};
use crate::tidy_git;

/// Folders that a tool makes again. A name that a person can give to own work is not here.
const FOLDERS: [&str; 28] = [
    ".angular",
    ".astro",
    ".cache",
    ".dart_tool",
    ".gradle",
    ".mypy_cache",
    ".next",
    ".nuxt",
    ".nyc_output",
    ".parcel-cache",
    ".pytest_cache",
    ".ruff_cache",
    ".svelte-kit",
    ".swc",
    ".turbo",
    ".venv",
    ".vite",
    ".vite-temp",
    "DerivedData",
    "Pods",
    "__pycache__",
    "blob-report",
    "build",
    "coverage",
    "dist",
    "node_modules",
    "playwright-report",
    "target",
];
const OTHER_FOLDERS: [&str; 1] = ["test-results"];
const FILES: [&str; 5] = [
    ".DS_Store",
    ".eslintcache",
    ".flutter-plugins",
    ".flutter-plugins-dependencies",
    "next-env.d.ts",
];
const ENDINGS: [&str; 2] = [".pyc", ".tsbuildinfo"];

/// Files that only hold a folder in Git.
const PLACEHOLDERS: [&str; 3] = [".gitignore", ".gitkeep", ".keep"];

/// How many names a line holds.
pub(crate) const NAMED: usize = 3;

/// The scripts by hand of each tool folder that was looked at.
type Scripts = HashMap<PathBuf, Vec<PathBuf>>;

pub(crate) struct Places<'a> {
    pub(crate) tree: &'a Path,
    pub(crate) main: Option<&'a Path>,
    /// The linked worktrees. A file of one of them is no copy that stays.
    pub(crate) linked: &'a [PathBuf],
    /// The objects of the files in its commit, read when one is asked for.
    pub(crate) held: OnceCell<HashSet<Vec<u8>>>,
}

impl Places<'_> {
    /// The first files below the entries that would be lost with the worktree.
    pub(crate) fn lost(&self, entries: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
        let sources = source_folders(&tidy_git::tracked(self.tree)?);
        let mut found = Vec::new();
        let mut scripts = Scripts::new();
        for entry in entries {
            let name: PathBuf = entry.components().collect();
            self.look(&name, &sources, &mut scripts, &mut found);
        }
        Ok(found)
    }

    fn look(
        &self,
        name: &Path,
        sources: &HashSet<PathBuf>,
        scripts: &mut Scripts,
        found: &mut Vec<PathBuf>,
    ) {
        if found.len() >= NAMED {
            return;
        }
        let path = self.tree.join(name);
        let Ok(kind) = fs::symlink_metadata(&path).map(|one| one.file_type()) else {
            found.push(name.to_owned());
            return;
        };
        let has_tool = |folder: &Path| tidy_doubt::has_its_tool(self.tree, folder);
        match is_made(name, kind.is_dir(), sources, &has_tool) {
            Some(Made::File) => return,
            Some(Made::Below(folder)) => {
                let hand = scripts
                    .entry(folder.clone())
                    .or_insert_with(|| tidy_doubt::hand_scripts(self.tree, &folder));
                return self.look_for_own(&folder, hand, name, found);
            }
            None => {}
        }
        if kind.is_dir() {
            let Some(names) = inside(&path, name) else {
                found.push(name.to_owned());
                return;
            };
            for inner in names {
                self.look(&inner, sources, scripts, found);
            }
            return;
        }
        let is_kept = if kind.is_symlink() {
            self.in_main(&path).is_some()
        } else {
            kind.is_file() && self.is_in_main(name)
        };
        if !is_kept {
            found.push(name.to_owned());
        }
    }

    /// What of `name`, in the tool folder `folder`, can be a file of a person.
    fn look_for_own(&self, folder: &Path, hand: &[PathBuf], name: &Path, found: &mut Vec<PathBuf>) {
        for script in hand.iter().filter(|script| script.starts_with(name)) {
            self.keep(script, found);
        }
        let installed = name
            .ancestors()
            .find(|one| is_installed(one) && one.starts_with(folder));
        match installed {
            // Git lists each name of a folder that ignores itself, the folders in it too.
            Some(top) if name.starts_with(top.join(".cache")) => self.exports(name, found),
            Some(top)
                if top != name
                    && !is_repository(name)
                    && (name.parent() != Some(top) || self.tree.join(name).is_dir()) =>
            {
                self.repositories(name, found);
            }
            _ => self.walk(name, found),
        }
    }

    fn keep(&self, name: &Path, found: &mut Vec<PathBuf>) {
        let is_new = found.len() < NAMED && !found.iter().any(|one| one == name);
        if is_new && !self.is_in_main(name) {
            found.push(name.to_owned());
        }
    }

    /// No link is followed, and what is not read is kept.
    fn walk(&self, name: &Path, found: &mut Vec<PathBuf>) {
        if found.len() >= NAMED {
            return;
        }
        let path = self.tree.join(name);
        let Ok(kind) = fs::symlink_metadata(&path).map(|one| one.file_type()) else {
            found.push(name.to_owned());
            return;
        };
        // A repository of its own can hold commits that are nowhere else.
        if is_repository(name) || is_bare(&path) {
            found.push(name.to_owned());
            return;
        }
        let is_symbols = name
            .extension()
            .is_some_and(|end| end.eq_ignore_ascii_case("dsym"));
        if kind.is_dir() && !is_symbols {
            let Some(mut names) = inside(&path, name) else {
                found.push(name.to_owned());
                return;
            };
            if is_installed(name) {
                let is_file = |one: &PathBuf| is_repository(one) || !self.tree.join(one).is_dir();
                let packages: Vec<PathBuf>;
                (names, packages) = names.into_iter().partition(is_file);
                for package in packages.iter().filter(|one| !one.ends_with(".cache")) {
                    self.repositories(package, found);
                }
            }
            for inner in names {
                self.walk(&inner, found);
            }
            if is_installed(name) {
                self.exports(&name.join(".cache"), found);
            }
        } else if !kind.is_symlink()
            && (tidy_doubt::is_personal(name) || self.is_export(&path))
            && !tidy_cache::is_proved(self.tree, name)
        {
            self.keep(name, found);
        }
    }

    /// The repositories between installed packages. A person can work in one, and no tool makes its commits again.
    /// Only names are read, so that many packages cost little.
    fn repositories(&self, name: &Path, found: &mut Vec<PathBuf>) {
        let entries = fs::read_dir(self.tree.join(name)).into_iter().flatten();
        let mut folders = Vec::new();
        let mut bare = 0;
        for entry in entries.flatten() {
            let inner = name.join(entry.file_name());
            if is_repository(&inner) {
                return self.keep(&inner, found);
            }
            bare += u8::from(
                ["HEAD", "objects", "refs"]
                    .iter()
                    .any(|one| inner.ends_with(one)),
            );
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(inner);
            }
        }
        if bare == 3 {
            return self.keep(name, found);
        }
        for folder in folders {
            if found.len() >= NAMED {
                return;
            }
            self.repositories(&folder, found);
        }
    }

    /// The exports in the cache that tools keep between the installed packages. Its other files are
    /// not asked: tools have keys, databases and repositories of their own there.
    fn exports(&self, name: &Path, found: &mut Vec<PathBuf>) {
        let path = self.tree.join(name);
        let kind = fs::symlink_metadata(&path).map(|one| one.file_type());
        if found.len() >= NAMED || !kind.as_ref().is_ok_and(fs::FileType::is_dir) {
            if kind.is_ok_and(|kind| kind.is_file()) && self.is_export(&path) {
                self.keep(name, found);
            }
            return;
        }
        for inner in inside(&path, name).unwrap_or_default() {
            self.exports(&inner, found);
        }
    }

    /// Whether the file can be an export and Git does not hold its bytes. A build can copy a tracked file.
    fn is_export(&self, path: &Path) -> bool {
        if !tidy_doubt::can_hold_rows(path) {
            return false;
        }
        let held = self.held.get_or_init(|| tidy_git::blobs(self.tree));
        !tidy_git::blob_of(self.tree, path).is_some_and(|id| held.contains(&id))
    }

    /// The path with each link followed, when it is in the main checkout and in no linked worktree.
    fn in_main(&self, path: &Path) -> Option<PathBuf> {
        let main = self.main?;
        let found = path.canonicalize().ok()?;
        let is_linked = self.linked.iter().any(|tree| found.starts_with(tree));
        (found.starts_with(main) && !is_linked).then_some(found)
    }

    fn is_in_main(&self, name: &Path) -> bool {
        let Some(other) = self.main.and_then(|main| self.in_main(&main.join(name))) else {
            return false;
        };
        let own = self.tree.join(name);
        let length = |path: &Path| {
            fs::metadata(path)
                .ok()
                .filter(fs::Metadata::is_file)
                .map(|one| one.len())
        };
        length(&own).is_some_and(|size| length(&other) == Some(size))
            && fs::read(own)
                .ok()
                .is_some_and(|bytes| fs::read(other).ok() == Some(bytes))
    }
}

/// The folders that hold a tracked file of their own. The name of one makes it no tool folder.
fn source_folders(tracked: &[PathBuf]) -> HashSet<PathBuf> {
    let is_source = |name: &&PathBuf| {
        let last = name.file_name().and_then(OsStr::to_str);
        !last.is_some_and(|one| PLACEHOLDERS.contains(&one))
    };
    tracked
        .iter()
        .filter(is_source)
        .flat_map(|name| name.ancestors().skip(1))
        .map(Path::to_owned)
        .collect()
}

/// The names of the folder, in order. None when it is not read.
fn inside(path: &Path, name: &Path) -> Option<Vec<PathBuf>> {
    let entries = fs::read_dir(path)
        .and_then(Iterator::collect::<Result<Vec<_>, _>>)
        .ok()?;
    let mut names: Vec<PathBuf> = entries
        .iter()
        .map(|one| name.join(one.file_name()))
        .collect();
    names.sort();
    Some(names)
}

fn is_repository(name: &Path) -> bool {
    name.file_name()
        .is_some_and(|last| last.eq_ignore_ascii_case(".git"))
}

/// A repository with no working tree, whose folder can have any name.
fn is_bare(path: &Path) -> bool {
    path.join("HEAD").is_file() && path.join("objects").is_dir() && path.join("refs").is_dir()
}

fn is_installed(folder: &Path) -> bool {
    let last = folder.file_name().and_then(OsStr::to_str);
    last.is_some_and(|one| INSTALLED.contains(&one))
}

#[derive(Debug, PartialEq)]
enum Made {
    /// A file that its name alone gives away.
    File,
    /// In or at this folder of a tool, the outermost one.
    Below(PathBuf),
}

fn is_made(
    name: &Path,
    is_folder: bool,
    sources: &HashSet<PathBuf>,
    has_tool: &dyn Fn(&Path) -> bool,
) -> Option<Made> {
    let is_tool_folder = |folder: &&Path| {
        let last = folder.file_name().and_then(OsStr::to_str);
        last.is_some_and(|one| FOLDERS.contains(&one) || OTHER_FOLDERS.contains(&one))
            && !sources.contains(*folder)
            && has_tool(folder)
    };
    let outer = name
        .ancestors()
        .skip(usize::from(!is_folder))
        .filter(is_tool_folder)
        .last();
    if let Some(folder) = outer {
        return Some(Made::Below(folder.to_owned()));
    }
    let last = name.file_name().and_then(OsStr::to_str);
    let is_file = !is_folder
        && last.is_some_and(|last| {
            FILES.contains(&last) || ENDINGS.iter().any(|ending| last.ends_with(ending))
        });
    is_file.then_some(Made::File)
}

#[test]
fn a_tool_folder_name_counts_for_folders_without_own_files_only() {
    let sources = source_folders(&[
        PathBuf::from("scripts/build/run.sh"),
        PathBuf::from("dist/.gitkeep"),
    ]);
    for (name, is_folder, wanted) in [
        ("build", true, true),
        ("build", false, false),
        ("a/b/node_modules", true, true),
        ("a/node_modules/c/.env", false, true),
        ("a/builder/out", false, false),
        ("test-results", true, true),
        ("x.pyc", false, true),
        (".env.local", false, false),
        ("notes/x.log", false, false),
        ("scripts/build/.env", false, false),
        ("scripts/build/notes", true, false),
        ("scripts/build/x.pyc", false, true),
        ("scripts/build/node_modules/a", false, true),
        ("dist/app.js", false, true),
    ] {
        let found = is_made(Path::new(name), is_folder, &sources, &|_| true).is_some();
        assert_eq!(found, wanted, "{name}");
    }
}
