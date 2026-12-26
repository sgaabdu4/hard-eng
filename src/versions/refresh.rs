//! The only step of this command that sends a request.
use super::rule::{Known, order};
use super::store::{self, Copy};
use super::tell::Said;
use super::tools::{self, Source};
use super::tree::{From, Held, Tree};
use super::words::safe;
use super::{actions, bun, dart, packages};
use crate::cli;
use crate::git;
use crate::host::Host;
use crate::packages::{Advisory, List, Scanner, lock, usable};
use crate::plain;
use crate::registry;
use crate::supply;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, UNIX_EPOCH};

const ASKERS: usize = 8;
/// The newest releases of a package that the list of known faults is asked for.
const SCANNED: usize = 10;

type Names = BTreeMap<String, Result<Known, String>>;

/// The version files of the present tree, and those of the default branch as it was fetched.
fn held(root: &Path) -> Result<BTreeSet<Held>, String> {
    let mut held = Tree::present(root)?.read().held;
    let failed = |error: git::GitError| error.0;
    if let Some(branch) = git::origin_default(root).map_err(failed)?
        && let Ok(commit) = git::resolve(root, &format!("refs/remotes/origin/{branch}"))
    {
        held.extend(Tree::at(root, commit)?.read().held);
    }
    Ok(held)
}

/// One name, with all places that hold it.
type Asked<'a> = BTreeMap<String, Vec<&'a Held>>;

pub(super) fn run(root: &Path) -> Result<Said, String> {
    let read = super::now()?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("the project folder cannot be read: {error}"))?;
    let file = store::file(&root)?;
    let held = held(&root)?;
    let mut asked = Asked::new();
    for one in &held {
        asked.entry(one.key()).or_default().push(one);
    }
    let mut names = ask_all(&root, &asked, read)?;
    let known = names.values().filter(|answer| answer.is_ok()).count();
    if known == 0
        && let Some((name, Err(why))) = names.first_key_value()
    {
        return Err(format!(
            "nothing is stored, because no name is known. The first is {name}: {why}"
        ));
    }
    let no_faults = add_faults(&root, &asked, &mut names, read).err();
    let mut lines: Vec<String> = names
        .iter()
        .filter_map(|(name, answer)| {
            let why = answer.as_ref().err()?;
            Some(format!("not known: {name}: {why}"))
        })
        .collect();
    lines.extend(
        no_faults
            .iter()
            .map(|why| format!("the known faults are not read: {why}")),
    );
    lines.push(format!(
        "hard-eng versions refresh: {known} of {} names are known",
        names.len()
    ));
    let copy = Copy {
        read,
        no_faults,
        names,
    };
    store::save(&file, &copy)?;
    Ok(Said {
        lines,
        is_late: false,
    })
}

fn ask_all(root: &Path, asked: &Asked<'_>, read: u64) -> Result<Names, String> {
    let host = cli::access("read the releases of public repositories")
        .map(|access| Host::new(access.api, access.loopback, access.token));
    let bun = supply::program("bun")
        .map_err(|why| format!("{why}. Next step: run hard-eng tools install bun."));
    let registries = match &bun {
        Ok(bun) => registries(bun, root, asked),
        Err(_) => BTreeMap::new(),
    };
    let one = |all: &[&Held]| -> Result<Known, String> {
        let first = all.first().ok_or("no file holds it")?;
        match &first.from {
            From::Bun { folder, .. } => {
                let elsewhere = all.iter().find_map(|one| match &one.from {
                    From::Bun { elsewhere, .. } => elsewhere.as_deref(),
                    From::Host { .. } | From::Tool(_) | From::Pub(_) => None,
                });
                let registry = registries
                    .get(&(folder.as_str(), registry::scope(&first.name)))
                    .ok_or("its registry is not known")?;
                packages::ask(
                    bun.as_ref().map_err(Clone::clone)?,
                    &at(root, folder),
                    (&first.name, elsewhere),
                    registry,
                )
            }
            From::Pub(_) => dart::ask(root, &first.name, all),
            From::Host { .. } => {
                let host = host.as_ref().map_err(Clone::clone)?;
                actions::ask(host, &first.name, all, read)
            }
            From::Tool(_) => tools::ask(
                root,
                all,
                bun.as_deref().map_err(Clone::clone),
                host.as_ref().map_err(Clone::clone),
                |name| {
                    let at = registries.get(&("", registry::scope(name)));
                    at.ok_or("its registry is not known")?.clone()
                },
            ),
        }
    };
    let all: Vec<(&String, &Vec<&Held>)> = asked.iter().collect();
    let next = AtomicUsize::new(0);
    let work = || {
        let mut answers = Names::new();
        while let Some((key, held)) = all.get(next.fetch_add(1, Ordering::Relaxed))
            && !bun::is_interrupted()
        {
            answers.insert((*key).clone(), one(held).map_err(|why| cut(&why)));
        }
        answers
    };
    std::thread::scope(|scope| {
        let askers: Vec<_> = (0..all.len().min(ASKERS))
            .map(|_| scope.spawn(work))
            .collect();
        let mut names = Names::new();
        for asker in askers {
            names.extend(asker.join().map_err(|_| "a request stopped")?);
        }
        if bun::is_interrupted() {
            return Err("interrupted, so nothing is stored".to_owned());
        }
        Ok(names)
    })
}

/// The words of a registry are data: one line, and not without an end.
pub(super) fn cut(why: &str) -> String {
    const WIDTH: usize = 400;
    let line = safe(&plain::one_line(why));
    match line.char_indices().nth(WIDTH) {
        Some((at, _)) => format!("{}...", line.get(..at).unwrap_or_default()),
        None => line,
    }
}

/// A folder that only the default branch has is not there.
fn at(root: &Path, folder: &str) -> PathBuf {
    let folder = root.join(folder);
    if folder.is_dir() {
        folder
    } else {
        root.to_owned()
    }
}

/// By folder and scope.
type Registries<'a> = BTreeMap<(&'a str, &'a str), Result<String, String>>;

fn registries<'a>(bun: &Path, root: &Path, asked: &Asked<'a>) -> Registries<'a> {
    let mut found = Registries::new();
    for held in asked.values().flatten() {
        let own: Vec<(&str, &str)> = match &held.from {
            From::Bun { folder, .. } => vec![(folder, &held.name)],
            From::Host { .. } | From::Pub(_) => Vec::new(),
            From::Tool(sources) => {
                let names = sources.iter().filter_map(Source::package);
                names.map(|name| ("", name)).collect()
            }
        };
        for (folder, name) in own {
            found
                .entry((folder, registry::scope(name)))
                .or_insert_with_key(|(folder, scope)| {
                    registry::asked(bun, &at(root, folder), scope)
                });
        }
    }
    found
}

/// Asks the stored list of known faults for the versions in use and for the newest releases.
fn add_faults(root: &Path, asked: &Asked<'_>, names: &mut Names, read: u64) -> Result<(), String> {
    const REPAIR: &str =
        "Next step: hard-eng packages refresh, then hard-eng versions refresh again";
    let mut wanted: BTreeMap<&str, (&str, BTreeSet<String>)> = BTreeMap::new();
    for (key, held) in asked {
        let (Some(first), Some(Ok(known))) = (held.first(), names.get(key)) else {
            continue;
        };
        if !matches!(first.from, From::Bun { .. }) {
            continue;
        }
        wanted.insert(key, (&first.name, scanned(known, held)));
    }
    if wanted.is_empty() {
        return Ok(());
    }
    let list = supply::list_folder()?;
    let now = UNIX_EPOCH + Duration::from_secs(read);
    let stop = |why: String| format!("{}. {REPAIR}", why.trim_end_matches('.'));
    usable(&list, List::Npm, now).map_err(stop)?;
    let program = supply::program("osv-scanner")
        .map_err(|why| format!("{why}. Next step: run hard-eng tools install osv-scanner"))?;
    let entries = wanted.values().flat_map(|(name, versions)| {
        versions
            .iter()
            .map(move |version| format!("{name}@{version}"))
    });
    let entries: serde_json::Map<String, serde_json::Value> = entries
        .enumerate()
        .map(|(number, id)| {
            let entry = serde_json::json!([id, "", {}, "sha512-"]);
            (format!("p{number}"), entry)
        })
        .collect();
    let text = serde_json::json!({
        "lockfileVersion": 2,
        "workspaces": { "": {} },
        "packages": entries,
    });
    let text = text.to_string();
    let scanner = Scanner {
        program: &program,
        list: &list,
    };
    let found = scanner.faults(&text, &lock(root, &text)?, |mut command| {
        crate::booking::output(&mut command, std::process::Stdio::null())
            .map_err(|error| crate::packages::cannot_run("the vulnerability scanner", &error))
    })?;
    let wanted: Vec<(String, String, BTreeSet<String>)> = wanted
        .into_iter()
        .map(|(key, (name, versions))| (key.to_owned(), name.to_owned(), versions))
        .collect();
    for (key, name, versions) in wanted {
        if let Some(Ok(known)) = names.get_mut(&key) {
            keep(
                known,
                versions,
                found.iter().filter(|one| one.package == name),
            );
        }
    }
    Ok(())
}

fn scanned(known: &Known, held: &[&Held]) -> BTreeSet<String> {
    let mut all: BTreeSet<String> = held.iter().map(|one| one.version.clone()).collect();
    let lowest = held.iter().filter_map(|one| order(&one.version)).min();
    let latest = known.latest.as_deref().and_then(order);
    let mut newer: Vec<_> = known
        .releases
        .keys()
        .filter_map(|text| Some((order(text)?, text)))
        .filter(|(version, _)| Some(version) > lowest.as_ref() && Some(version) <= latest.as_ref())
        .collect();
    newer.sort();
    all.extend(
        newer
            .iter()
            .rev()
            .take(SCANNED)
            .map(|(_, text)| (*text).clone()),
    );
    all
}

fn keep<'a>(
    known: &mut Known,
    versions: BTreeSet<String>,
    found: impl Iterator<Item = &'a Advisory>,
) {
    known.judged = versions;
    for one in found {
        let faults = known.faults.entry(one.version.clone()).or_default();
        faults.insert(one.id.clone());
        if one.malware {
            known.malware.insert(one.version.clone());
        }
    }
}
