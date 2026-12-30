//! The changed screens of a request, each before and after: those that `look` took, and the pictures that tests keep in Git.
use crate::git::{self, shell_word};
use crate::look;
use std::fs;
use std::path::{Path, PathBuf};

/// More screens than this are counted and not shown.
const SHOWN: usize = 4;
/// Where the test tools keep the pictures that they compare.
const KEPT: [&str; 4] = [
    "golden",
    "goldens",
    "__screenshots__",
    "__image_snapshots__",
];

/// One screen that looks different. A new screen has no picture before.
pub(crate) struct Pair {
    pub name: String,
    pub before: Option<PathBuf>,
    pub after: PathBuf,
}

/// The part of the body, and the options that upload its pictures. Both are empty where no screen looks different, and on
/// GitLab, whose program uploads none.
pub(crate) fn part(root: &Path, from: &str) -> Result<(String, String), String> {
    let remotes = git::remote_addresses(root).map_err(|error| error.0)?;
    if remotes.iter().any(|address| address.contains("gitlab")) {
        return Ok(Default::default());
    }
    let mut pairs = look::pairs(root, from).map_err(|error| error.to_string())?;
    pairs.extend(kept(root, from)?);
    let (mut names, mut options) = (String::new(), String::new());
    for (at, pair) in pairs.iter().take(SHOWN).enumerate() {
        let note = match &pair.before {
            Some(_) => "",
            None => " (new, so one picture)",
        };
        names.push_str(&format!("{}. {}{note}\n", at + 1, pair.name));
        let sides = [
            ("before", pair.before.as_ref()),
            ("after", Some(&pair.after)),
        ];
        for (side, file) in sides {
            if let Some(file) = file {
                let told = format!("{}#{} {side}", git::shown(file), pair.name);
                options.push_str(&format!(" --attach {}", shell_word(Path::new(&told))));
            }
        }
    }
    if let Some(more @ 1..) = pairs.len().checked_sub(SHOWN) {
        names.push_str(&format!("\nMore screens that look different: {more}\n"));
    }
    if !names.is_empty() {
        names.insert_str(
            0,
            "\n## Screens\n\nThe pictures below show each screen before and then after:\n\n",
        );
    }
    Ok((names, options))
}

fn is_kept(file: &str) -> bool {
    let mut folders = file.split('/').rev().skip(1);
    file.ends_with(".png")
        && folders.any(|folder| KEPT.contains(&folder) || folder.ends_with("-snapshots"))
}

/// The pictures of tests that the branch changes or adds, written out of Git.
fn kept(root: &Path, from: &str) -> Result<Vec<Pair>, String> {
    let told = |error: git::GitError| error.0;
    let head = git::resolve(root, "HEAD").map_err(told)?;
    let changed =
        crate::regression_run::changed(root, from, &head).map_err(|error| error.to_string())?;
    let folder = look::folder(root)
        .map_err(|error| error.to_string())?
        .join("kept");
    let mut pairs = Vec::new();
    for file in changed.iter().filter(|file| is_kept(file)) {
        let name = git::name_of(file).unwrap_or_default();
        let write = |rev: &str| -> Result<Option<PathBuf>, String> {
            let Some(bytes) = git::file_at(root, rev, &name).map_err(told)? else {
                return Ok(None);
            };
            let path = folder.join(format!("{}.png", crate::tools::sha256_hex(&bytes)));
            fs::create_dir_all(&folder)
                .and_then(|()| fs::write(&path, bytes))
                .map_err(|error| format!("{}: {error}", git::shown(&path)))?;
            Ok(Some(path))
        };
        if let Some(after) = write(&head)? {
            pairs.push(Pair {
                name: file.clone(),
                before: write(from)?,
                after,
            });
        }
    }
    Ok(pairs)
}
