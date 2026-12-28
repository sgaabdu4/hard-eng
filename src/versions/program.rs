//! The program that a lock file of Hard Eng names, by the release in its addresses.
use super::rule::{DAY, Known, LATE, order};
use super::store::{self, Copy, Stored};
use super::tell::date;
use super::tools::Source;
use super::tree::{Found, From, Held, Kind, Tree};
use crate::git;
use crate::install::pin::LOCK;
use crate::pin;
use crate::plain::one_line;
use crate::work::has_modules_folder;
use std::collections::BTreeSet;
use std::path::Path;

const NAME: &str = "hard-eng";
/// In seconds. A copy that is older says too little about what is out.
const ASKED: u64 = 30 * DAY;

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
        needs: BTreeSet::new(),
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

/// One sentence for the start of a session, when a newer release is out for 7 days. It asks no
/// host: a release that an old copy names is still newer.
pub(super) fn start_line(root: &Path) -> Option<String> {
    let text = git::project_text(root, LOCK)?;
    let (_, version) = pin::release(&pin::builds(&text).ok()?).ok()?;
    let now = super::now().ok()?;
    let ask = |when: &str| {
        format!(
            " {when}, so nothing tells here that a newer Hard Eng is out. Next step: run `hard-eng versions refresh`."
        )
    };
    let copy = match store::read(&store::file(root).ok()?) {
        Stored::Copy(copy) => copy,
        Stored::None | Stored::Damaged(_) => {
            return Some(ask("No one asked for newer versions yet"));
        }
    };
    let late = late(&copy, &version, now);
    late.or_else(|| {
        let is_old = copy.read.saturating_add(ASKED) <= now;
        is_old.then(|| {
            ask(&format!(
                "Newer versions were last asked for on {}",
                date(copy.read / DAY)
            ))
        })
    })
}

fn late(copy: &Copy, version: &str, now: u64) -> Option<String> {
    let key = format!("{} {NAME}", Kind::Tool.word());
    let known = copy.names.get(&key)?.as_ref().ok()?;
    let (own, latest) = (order(version)?, order(known.latest.as_deref()?)?);
    // Releases can come more often than each week, so the newest one alone can always be too young.
    let late = known.releases.iter().filter_map(|(name, since)| {
        let (order, since) = (order(name)?, (*since)?);
        let is_late = since.saturating_add(LATE) <= now;
        let is_offered = order.is_release() && order > own && order <= latest;
        (is_late && is_offered).then_some((order, name, since))
    });
    let (_, newest, since) = late.max_by(|one, other| one.0.cmp(&other.0))?;
    Some(format!(
        " This project is on Hard Eng {}, and {} is out since {}. Moving it is a request of its own, which the person or the main session decides: a helper, or a session that did not start the work, only reports this. Next step: tell the person. When the move is decided, get `hard-eng.lock` of that release, and run `hard-eng pin move <that file> --into <new folder>`, which makes a commit for that request.",
        one_line(version),
        one_line(newest),
        date(since / DAY)
    ))
}
