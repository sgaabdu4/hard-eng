//! The changed screens of a request, each before and after with a red box around the change: those that `look` took,
//! and the pictures that tests keep in Git. A screen whose change is too small to see at a glance is only counted.
use crate::git::{self, shell_word};
use crate::look;
use crate::picture_marks;
use std::cell::OnceCell;
use std::collections::BTreeSet;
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
#[derive(Clone)]
pub(crate) struct Pair {
    pub name: String,
    pub before: Option<PathBuf>,
    pub after: PathBuf,
}

/// The part of the body, and the options that upload its pictures. Both are empty where no screen looks different, and on
/// GitLab, whose program uploads none. Where every change is small, the part is only their count.
pub(crate) fn part(root: &Path, from: &str) -> Result<(String, String), String> {
    let remotes = git::remote_addresses(root).map_err(|error| error.0)?;
    if remotes.iter().any(|address| address.contains("gitlab")) {
        return Ok(Default::default());
    }
    // Held while the pictures are read and written, so that no `look` of another worktree removes one.
    let (looks, _lock) = look::locked(root).map_err(|error| error.to_string())?;
    let mut pairs = look::pairs(root, from).map_err(|error| error.to_string())?;
    pairs.extend(kept(root, from, &looks.join(look::KEPT))?);
    let marks = looks.join(look::MARKED);
    let mut shown = Vec::new();
    let mut small = 0;
    for pair in pairs {
        match marked(&pair, &marks)? {
            Some(one) => shown.push(one),
            None => small += 1,
        }
    }
    // The largest change first; a new screen, or one that cannot be read, keeps its place in front.
    shown.sort_by_key(|(share, _)| std::cmp::Reverse(*share));
    let (mut names, mut options) = (String::new(), String::new());
    for (at, (_, pair)) in shown.iter().take(SHOWN).enumerate() {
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
    if let Some(more @ 1..) = shown.len().checked_sub(SHOWN) {
        names.push_str(&format!("\nMore screens that look different: {more}\n"));
    }
    if !names.is_empty() {
        names.insert_str(
            0,
            "\n## Screens\n\nThe pictures below show each screen before and then after. A red box marks what changed:\n\n",
        );
    }
    // Told also with no picture shown; with no Screens heading, the guard asks for no picture.
    if small > 0 {
        names.push_str(&format!(
            "\nScreens with only a small change, not shown: {small}\n"
        ));
    }
    Ok((names, options))
}

/// The pair with a red box around each change in both pictures, and the part of the picture that changed. None when the
/// change is too small to show. A new picture, or one that is no PNG, stays as it is.
fn marked(pair: &Pair, folder: &Path) -> Result<Option<(usize, Pair)>, String> {
    let unmarked = || Some((usize::MAX, pair.clone()));
    let Some(before) = &pair.before else {
        return Ok(unmarked());
    };
    let read = |file: &Path| {
        fs::read(file)
            .ok()
            .and_then(|bytes| picture_marks::read(&bytes))
    };
    let (Some(old), Some(new)) = (read(before), read(&pair.after)) else {
        return Ok(unmarked());
    };
    let changed = picture_marks::changed(&old, &new);
    if !changed.is_shown() {
        return Ok(None);
    }
    let write = |picture: &picture_marks::Picture, side: &str| -> Result<PathBuf, String> {
        let bytes = picture_marks::written(&picture_marks::marked(picture, &changed.boxes))
            .ok_or_else(|| format!("{}: the marked picture cannot be written", pair.name))?;
        stored(folder, &format!("{} {side}", pair.name), &bytes)
    };
    let (before, after) = (write(&old, "before")?, write(&new, "after")?);
    Ok(Some((
        changed.share,
        Pair {
            name: pair.name.clone(),
            before: Some(before),
            after,
        },
    )))
}

/// A picture that a test compares: in a folder of the test tools, or beside a Flutter test, where `matchesGoldenFile` keeps
/// it when the test names no folder.
fn is_kept(file: &str, tested: &dyn Fn(&str) -> bool) -> bool {
    let mut folders = file.split('/').rev().skip(1);
    let in_folder = folders.any(|folder| KEPT.contains(&folder) || folder.ends_with("-snapshots"));
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    file.ends_with(".png") && (in_folder || tested(folder))
}

/// The folders of `head` that hold a Flutter test.
fn test_folders(root: &Path, head: &str) -> BTreeSet<String> {
    git::files_at(root, head, ".")
        .unwrap_or_default()
        .iter()
        .filter(|file| file.ends_with("_test.dart"))
        .map(|file| {
            let file = git::plain_path(file.as_bytes());
            file.rsplit_once('/')
                .map_or_else(String::new, |(folder, _)| folder.to_owned())
        })
        .collect()
}

/// The pictures of tests that the branch changes or adds, written out of Git.
fn kept(root: &Path, from: &str, folder: &Path) -> Result<Vec<Pair>, String> {
    let told = |error: git::GitError| error.0;
    let head = git::resolve(root, "HEAD").map_err(told)?;
    let changed =
        crate::regression_run::changed(root, from, &head).map_err(|error| error.to_string())?;
    let mut pairs = Vec::new();
    // The test folders are listed once, and only when a picture outside the folders of the test tools asks.
    let folders = OnceCell::new();
    let tested = |folder: &str| {
        folders
            .get_or_init(|| test_folders(root, &head))
            .contains(folder)
    };
    for file in changed.iter().filter(|file| is_kept(file, &tested)) {
        let name = git::name_of(file).unwrap_or_default();
        let write = |rev: &str| -> Result<Option<PathBuf>, String> {
            let Some(bytes) = git::file_at(root, rev, &name).map_err(told)? else {
                return Ok(None);
            };
            stored(folder, &format!("{file} {rev}"), &bytes).map(Some)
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

/// Writes a picture under a name of its own: `gh` attaches no file twice, and two screens can look alike.
fn stored(folder: &Path, told: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let mut named = told.as_bytes().to_vec();
    named.push(0);
    named.extend_from_slice(bytes);
    let path = folder.join(format!("{}.png", crate::tools::sha256_hex(&named)));
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&path, bytes))
        .map_err(|error| format!("{}: {error}", git::shown(&path)))?;
    Ok(path)
}
