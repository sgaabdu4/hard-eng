//! The program that a lock file of Hard Eng names, by the release in its addresses.
use super::rule::{DAY, Known, order};
use super::tell::date;
use super::tools::Source;
use super::tree::{Forced, Found, From, Held, Kind, Tree};
use crate::install::pin::LOCK;
use crate::pin;
use crate::work::has_modules_folder;

const NAME: &str = "hard-eng";

fn is_lock(file: &str) -> bool {
    let above = file.strip_suffix(LOCK);
    above.is_some_and(|above| above.is_empty() || above.ends_with('/'))
}

pub(super) fn read(tree: &Tree<'_>, found: &mut Found) {
    let files = tree
        .files
        .iter()
        .filter(|file| is_lock(file) && !has_modules_folder(file));
    for file in files {
        match held(tree, file) {
            Ok(held) => {
                found.held.insert(held);
            }
            Err(why) => found.leave(format!("{file}: {why}")),
        }
    }
}

fn held(tree: &Tree<'_>, file: &str) -> Result<Held, String> {
    let builds = pin::builds(&tree.text(file).map_err(|why| format!("it {why}"))?)?;
    let (repo, version) = pin::release(&builds)?;
    Ok(Held {
        kind: Kind::Tool,
        name: NAME.to_owned(),
        file: file.to_owned(),
        line: None,
        version,
        from: From::Tool(vec![Source::Releases {
            repo,
            prefix: pin::TAG.to_owned(),
        }]),
        forced: Forced::default(),
    })
}

/// If it is the program itself, whose age is only told.
pub(super) fn is_own(held: &Held) -> bool {
    held.kind == Kind::Tool && held.name == NAME && is_lock(&held.file)
}

/// The dates of the version in use and of the newest release. A host can name another release as
/// its latest, so one that is older or that cannot be read is not called the newest.
pub(super) fn age(held: &Held, known: &Known) -> Option<String> {
    if !is_own(held) {
        return None;
    }
    let latest = known.latest.as_deref()?;
    if order(latest)? < order(&held.version)? {
        return None;
    }
    let named = |version: &str| {
        let day = known.releases.get(version).copied().flatten();
        match day {
            Some(at) => format!("{version} of {}", date(at / DAY)),
            None => format!("{version}, whose date is not known"),
        }
    };
    Some(format!(
        "{} names {NAME} {}, and the newest release is {}",
        held.file,
        named(&held.version),
        named(latest)
    ))
}
