//! Old findings of js-types. The compiler judges a package whole, so the base commit is compiled too,
//! in a checkout of its own, and only when the change has a finding.
use crate::dead_code::link_modules;
use crate::git::{self, Change, DetachedCheckout};
use crate::jobs;
use crate::old_lines::{self, Before};
use crate::prepared::{Copies, Prepared};
use crate::report::{self, Location};
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::{CheckError, TempFolder, io};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// What parts the old findings from the report of the compiler.
const OLD: &str = "\nerrors of the base commit on the same lines:\n";
/// A change of one of them can bring other installed packages.
const INSTALLS: [&str; 3] = ["package.json", "bun.lock", "bun.lockb"];

/// A finding as the store keeps it: file, line, rule and words.
type Kept = (String, u32, String, String);

/// The text of each file by its path.
type Texts = BTreeMap<String, String>;

pub(crate) struct Run<'a> {
    pub root: &'a Path,
    pub base: &'a str,
    pub changes: &'a [Change],
    pub bun: &'a Path,
    /// The settings files that have a finding.
    pub settings: &'a [&'a str],
    /// The folders that can hold installed packages.
    pub packages: &'a BTreeSet<String>,
    /// The base text, as the format tool writes it, of a file that the change only brought into the format.
    pub tidied: &'a dyn Fn(&BTreeSet<&str>) -> Result<Texts, CheckError>,
    /// The store, with the digest of what Git does not hold.
    pub store: Option<(&'a Store, &'a str)>,
}

/// Takes the old findings out of the reports. What is given back names them and goes to the end of the
/// joined report. `compile` gives the report of one settings file in another folder, or nothing when
/// it cannot be trusted there. `install` starts the install of the packages.
pub(crate) fn leave_old(
    run: &Run<'_>,
    reports: &mut [&mut String],
    install: impl FnOnce(Command) -> std::io::Result<Output>,
    compile: impl Fn(&Path, &str) -> Result<Option<String>, CheckError>,
) -> Result<Option<String>, CheckError> {
    let mut found: BTreeMap<String, Location> = BTreeMap::new();
    for text in reports.iter() {
        let all = report::type_errors(text).into_iter();
        found.extend(all.map(|(line, at)| (line.to_owned(), at)));
    }
    let (lines, places): (Vec<String>, Vec<Location>) = found.into_iter().unzip();
    let tidied = (run.tidied)(&places.iter().map(|at| at.file.as_str()).collect())?;
    let Some(before) = Before::of(run.root, run.base, run.changes, &places, &tidied)? else {
        return Ok(None);
    };
    let Some(had) = at_base(run, &tidied, install, compile)? else {
        return Ok(None);
    };
    let old = before.old(&places, &had);
    if old.is_empty() {
        return Ok(None);
    }
    let gone: BTreeSet<&str> = old
        .iter()
        .filter_map(|number| lines.get(*number))
        .map(String::as_str)
        .collect();
    for text in reports {
        **text = report::without_type_errors(text, &gone);
    }
    let mut end = OLD.to_owned();
    for at in old.iter().filter_map(|number| places.get(*number)) {
        let (line, rule) = (at.line.unwrap_or_default(), at.rule.as_deref());
        end.push_str(&format!(
            "{}:{line} {}\n",
            at.file,
            rule.unwrap_or_default()
        ));
    }
    Ok(Some(end))
}

/// The findings of the base commit, from the store when they were asked for before.
fn at_base(
    run: &Run<'_>,
    tidied: &Texts,
    install: impl FnOnce(Command) -> std::io::Result<Output>,
    compile: impl Fn(&Path, &str) -> Result<Option<String>, CheckError>,
) -> Result<Option<Vec<Location>>, CheckError> {
    let place = git::prefix(run.root)?;
    let is_other_install = run.changes.iter().any(|change| {
        let name = change.path.rsplit('/').next().unwrap_or_default();
        INSTALLS.contains(&name) || name.ends_with(".patch")
    });
    let kept = run.store.map(|(store, disk)| {
        let build = env!("PROGRAM_BUILD");
        let (base, settings) = (run.base, run.settings);
        let key = format!(
            "{} of a base 1 {build} {base} {place:?} {:?} {disk} {settings:?} {is_other_install} {tidied:?}",
            jobs::TYPES,
            run.root,
        );
        (store, sha256_hex(key.as_bytes()))
    });
    if let Some((store, key)) = &kept
        && let Lookup::Report(bytes) = store.lookup(key)
        && let Ok(had) = serde_json::from_slice::<Vec<Kept>>(&bytes)
    {
        let one = |(file, line, rule, said)| Location {
            file,
            line: Some(line),
            rule: Some(rule),
            message: Some(said),
        };
        return Ok(Some(had.into_iter().map(one).collect()));
    }
    let copies = Copies::read(run.root, &BTreeSet::from([run.base]))?;
    if copies.none_because.is_some() {
        return Ok(None);
    }
    let judge = |root: &Path| findings(run, root, &copies, tidied, &compile);
    let had = if is_other_install {
        let Ok(prepared) = Prepared::new(run.root, run.base, run.bun, install) else {
            return Ok(None);
        };
        judge(prepared.root())?
    } else {
        let folder = TempFolder::create("hard-eng-base")?;
        let checkout = DetachedCheckout::new(run.root, &folder.path().join("tree"), run.base)?;
        let top = git::repository(run.root)?;
        let root = checkout.path().join(&place);
        let inside = run.packages.iter().map(|package| run.root.join(package));
        let above = run.root.ancestors().map(Path::to_path_buf);
        for from in inside.chain(above) {
            let Ok(package) = from.strip_prefix(&top) else {
                continue;
            };
            let to = checkout.path().join(package);
            if to.is_dir() {
                link_modules(&from.join("node_modules"), &to.join("node_modules"))?;
            }
        }
        judge(&root)?
    };
    if let Some((store, key)) = kept {
        let one = |at: &Location| -> Option<Kept> {
            Some((
                at.file.clone(),
                at.line?,
                at.rule.clone()?,
                at.message.clone()?,
            ))
        };
        let all: Vec<Kept> = had.iter().filter_map(one).collect();
        if let Ok(bytes) = serde_json::to_vec(&all) {
            let _ = store.save_report(&key, &bytes);
        }
    }
    Ok(Some(had))
}

fn findings(
    run: &Run<'_>,
    root: &Path,
    copies: &Copies,
    tidied: &Texts,
    compile: &impl Fn(&Path, &str) -> Result<Option<String>, CheckError>,
) -> Result<Vec<Location>, CheckError> {
    copies.write(root)?;
    for (file, text) in tidied {
        // Nothing is written through a link.
        if git::is_project_file(root, file) {
            fs::write(root.join(file), text).map_err(io)?;
        }
    }
    let root = root.canonicalize().map_err(io)?;
    let (there, here) = (git::path_text(&root)?, git::path_text(run.root)?);
    let mut had: BTreeMap<String, Location> = BTreeMap::new();
    for file in run.settings {
        if !git::is_project_file(&root, file) {
            continue;
        }
        let Some(text) = compile(&root, file)? else {
            continue;
        };
        let text = text.replace(there, here);
        let all = report::type_errors(&text).into_iter();
        had.extend(all.map(|(line, at)| (line.to_owned(), at)));
    }
    Ok(had.into_values().collect())
}

/// What the compiler said, without the old findings.
pub(crate) fn of_tool(report: &str) -> &str {
    report.split_once(OLD).map_or(report, |(said, _)| said)
}

/// The line about the old findings. They are in the report, so a stored report tells them again.
pub(crate) fn note(report: &Path) -> Option<String> {
    let text = fs::read_to_string(report).ok()?;
    let old: Vec<&str> = text.split_once(OLD)?.1.lines().collect();
    let named: Vec<&str> = old.iter().copied().take(old_lines::NAMED).collect();
    Some(old_lines::told(jobs::TYPES, old.len(), &named))
}
