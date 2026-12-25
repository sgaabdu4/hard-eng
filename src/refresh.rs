use crate::git;
use crate::packages::{self, List, Lock, Package, Scanner, Stored};
use crate::registry;
use crate::supply;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

const ASKERS: usize = 8;
const NAMED: usize = 10;

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let (mut root, mut base) = (None, None);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            _ => return usage(),
        };
        let Some(value) = rest.next() else {
            return usage();
        };
        if slot.replace(*value).is_some() {
            return usage();
        }
    }
    let root = PathBuf::from(root.unwrap_or("."));
    let done = match base {
        Some(base) => for_change(&root, base),
        None => new_lists(List::ALL),
    };
    match done {
        Ok(lines) => {
            for line in lines {
                println!("hard-eng packages refresh: {line}");
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("hard-eng packages refresh: {why}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("usage: hard-eng {}", crate::cli::usage_of("packages"));
    ExitCode::from(2)
}

fn new_lists(wanted: impl IntoIterator<Item = List>) -> Result<Vec<String>, String> {
    let program = supply::program("osv-scanner")
        .map_err(|why| format!("{why}. Next step: run hard-eng tools install osv-scanner."))?;
    let scanner = Scanner {
        program: &program,
        list: &supply::list_folder()?,
    };
    for list in wanted {
        packages::refresh(&scanner, list, SystemTime::now())?;
    }
    Ok(vec!["the list of known faults is stored".to_owned()])
}

/// What `check` of this change needs and does not have.
fn for_change(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let failed = |error: git::GitError| error.0;
    let root = root
        .canonicalize()
        .map_err(|error| format!("the project folder cannot be read: {error}"))?;
    let base = git::resolve(&root, base).map_err(failed)?;
    let changes = git::changes(&root, &base).map_err(failed)?;
    let has_change = supply::has_package_file(&changes);
    let files = git::tree_files(&root, ".").map_err(failed)?;
    let mut lists = supply::lists(&root, &changes, &files);
    // The question about old findings can judge the base commit too.
    if crate::old::runs_whole(&root, &base).map_err(|error| error.to_string())? {
        let was = git::files_at(&root, &base, ".").map_err(failed)?;
        lists.extend(supply::lists(&root, &[], &was));
    }
    if lists.is_empty() {
        return Ok(vec![
            "the project has no lock file, so its check needs no fault list".to_owned(),
        ]);
    }
    let list = supply::list_folder()?;
    let now = SystemTime::now();
    lists.retain(|one| {
        !matches!(packages::stored(&list, *one, now), Stored::Fresh(_))
            || packages::usable(&list, *one, now).is_err()
    });
    let mut lines = if lists.is_empty() {
        vec!["the stored list of known faults is less than 24 hours old".to_owned()]
    } else {
        new_lists(lists)?
    };
    if !has_change {
        return Ok(lines);
    }
    let (mut asked, mut faults) = (None, Vec::new());
    for folder in supply::lock_folders(&root, &changes) {
        let told = |why: String| supply::in_folder(&folder, &why);
        let (count, found) =
            ask_for_lock(&supply::folder_at(&root, &folder), &base, &list).map_err(told)?;
        asked = count.map(|count| asked.unwrap_or(0) + count).or(asked);
        faults.extend(found);
    }
    if let Some(first) = faults.first() {
        let shown: Vec<&str> = faults.iter().take(NAMED).map(String::as_str).collect();
        let more = faults.len().saturating_sub(NAMED);
        let end = match more {
            0 => String::new(),
            more => format!("; and {more} more"),
        };
        return Err(match faults.len() {
            1 => format!("no release time is stored for a new package: {first}"),
            count => format!(
                "no release time is stored for {count} new packages: {}{end}",
                shown.join("; ")
            ),
        });
    }
    if let Some(count) = asked {
        let word = if count == 1 { "time" } else { "times" };
        lines.push(format!("{count} release {word} stored"));
    }
    Ok(lines)
}

/// The number of new packages with no stored release time, and why one got none. `None`: there is
/// no lock.
fn ask_for_lock(
    root: &Path,
    base: &str,
    list: &Path,
) -> Result<(Option<usize>, Vec<String>), String> {
    let Some(text) = packages::head_lock(root)? else {
        return Ok((None, Vec::new()));
    };
    let head = packages::lock(root, &text)?;
    let old = packages::base_lock(root, base)?
        .and_then(|text| packages::lock(root, &text).ok())
        .unwrap_or_else(Lock::default);
    let added = head.published.difference(&old.published);
    let open: Vec<&Package> = added
        .filter(|package| supply::release_time(list, root, package).is_none())
        .collect();
    Ok((Some(open.len()), ask_all(root, list, &head, &open)?))
}

fn ask_all(
    root: &Path,
    list: &Path,
    head: &Lock,
    open: &[&Package],
) -> Result<Vec<String>, String> {
    if open.is_empty() {
        return Ok(Vec::new());
    }
    let bun = supply::program("bun")
        .map_err(|why| format!("{why}. Next step: run hard-eng tools install bun."))?;
    let mut registries = BTreeMap::new();
    for package in open {
        registries
            .entry(registry::scope(&package.name))
            .or_insert_with_key(|scope| registry::asked(&bun, root, scope));
    }
    let time_of = |package: &Package| {
        let registry = match registries.get(registry::scope(&package.name)) {
            Some(Ok(registry)) => registry,
            Some(Err(why)) => return Err(format!("{}@{}: {why}", package.name, package.version)),
            None => return Err("a package has no registry".to_owned()),
        };
        let time = packages::ask(&bun, root, (head, package), registry)?;
        supply::keep_release_time(list, root, package, registry, &time)
    };
    let next = AtomicUsize::new(0);
    let work = || {
        let mut faults = Vec::new();
        while let Some(package) = open.get(next.fetch_add(1, Ordering::Relaxed)) {
            faults.extend(time_of(package).err());
        }
        faults
    };
    std::thread::scope(|scope| {
        let askers: Vec<_> = (0..open.len().min(ASKERS))
            .map(|_| scope.spawn(work))
            .collect();
        let mut faults = Vec::new();
        for asker in askers {
            faults.extend(asker.join().map_err(|_| "a request stopped")?);
        }
        faults.sort();
        Ok(faults)
    })
}
