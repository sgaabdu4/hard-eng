//! Which ignored files a tool or the main checkout can give again.
use std::fs;
use std::path::{Component, Path, PathBuf};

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

/// How many names a line holds.
pub(crate) const NAMED: usize = 3;

pub(crate) struct Places<'a> {
    pub(crate) tree: &'a Path,
    pub(crate) main: Option<&'a Path>,
    /// The linked worktrees. A file of one of them is no copy that stays.
    pub(crate) linked: &'a [PathBuf],
}

impl Places<'_> {
    /// The first files below the entries that would be lost with the worktree.
    pub(crate) fn lost(&self, entries: &[PathBuf]) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for entry in entries {
            let name: PathBuf = entry.components().collect();
            self.look(&name, &mut found);
        }
        found
    }

    fn look(&self, name: &Path, found: &mut Vec<PathBuf>) {
        if found.len() >= NAMED {
            return;
        }
        let path = self.tree.join(name);
        let Ok(kind) = fs::symlink_metadata(&path).map(|one| one.file_type()) else {
            found.push(name.to_owned());
            return;
        };
        if is_made(name, kind.is_dir()) {
            return;
        }
        if kind.is_dir() {
            let Ok(entries) = fs::read_dir(&path).and_then(Iterator::collect::<Result<Vec<_>, _>>)
            else {
                found.push(name.to_owned());
                return;
            };
            let mut names: Vec<PathBuf> = entries
                .iter()
                .map(|one| name.join(one.file_name()))
                .collect();
            names.sort();
            for inner in names {
                self.look(&inner, found);
            }
            return;
        }
        let is_kept = if kind.is_symlink() {
            self.points_to_main(&path)
        } else {
            kind.is_file() && self.is_in_main(name)
        };
        if !is_kept {
            found.push(name.to_owned());
        }
    }

    /// The path with each link followed, when it is in the main checkout and in no linked worktree.
    fn in_main(&self, path: &Path) -> Option<PathBuf> {
        let main = self.main?;
        let found = path.canonicalize().ok()?;
        let is_linked = self.linked.iter().any(|tree| found.starts_with(tree));
        (found.starts_with(main) && !is_linked).then_some(found)
    }

    fn points_to_main(&self, link: &Path) -> bool {
        self.in_main(link).is_some()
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

fn is_made(name: &Path, is_folder: bool) -> bool {
    let parts: Vec<&str> = name
        .components()
        .map(|part| match part {
            Component::Normal(one) => one.to_str().unwrap_or_default(),
            _ => "",
        })
        .collect();
    let Some((last, parents)) = parts.split_last() else {
        return false;
    };
    let is_folder_name = |part: &&str| FOLDERS.contains(part) || OTHER_FOLDERS.contains(part);
    if parents.iter().any(is_folder_name) {
        return true;
    }
    if is_folder {
        is_folder_name(last)
    } else {
        FILES.contains(last) || ENDINGS.iter().any(|ending| last.ends_with(ending))
    }
}

#[test]
fn a_tool_folder_name_counts_for_folders_only() {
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
    ] {
        assert_eq!(is_made(Path::new(name), is_folder), wanted, "{name}");
    }
}
