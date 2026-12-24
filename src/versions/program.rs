//! The program that a `hard-eng.lock` names, by the release in its addresses.
use super::rule::Known;
use super::tell::date;
use super::tools::Source;
use super::tree::{Found, From, Held, Kind, Tree};
use crate::host::is_repo_name;
use crate::pin::{self, Build};
use crate::version_only::split;
use crate::work::has_modules_folder;
use std::collections::BTreeSet;

const NAME: &str = "hard-eng";
const TAG: &str = "hard-eng-";
const HOST: &str = "https://github.com/";
const DAY: u64 = 86_400;

/// The repository and the version of an address that `release/join.sh` writes.
fn release<'a>(platform: &str, address: &'a str) -> Option<(&'a str, &'a str)> {
    let (repo, rest) = address
        .strip_prefix(HOST)?
        .split_once("/releases/download/")?;
    let (tag, archive) = rest.split_once('/')?;
    let version = tag.strip_prefix(TAG)?;
    let is_ours = archive == format!("{tag}-{platform}.gz") && is_repo_name(repo);
    is_ours.then_some((repo, version))
}

pub(super) fn read(tree: &Tree<'_>, found: &mut Found) {
    let files = tree
        .files
        .iter()
        .filter(|file| split(file).1 == pin::LOCK && !has_modules_folder(file));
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
    let mut releases = BTreeSet::new();
    for (platform, Build { address, .. }) in &builds {
        releases.insert(release(platform, address).ok_or_else(|| {
            format!("the program comes from {address}, and no list of its releases is known")
        })?);
    }
    let mut releases = releases.into_iter();
    let (Some((repo, version)), None) = (releases.next(), releases.next()) else {
        return Err("its lines name more than one release".into());
    };
    Ok(Held {
        kind: Kind::Tool,
        name: NAME.to_owned(),
        file: file.to_owned(),
        line: None,
        version: version.to_owned(),
        from: From::Tool(vec![Source::Releases {
            repo: repo.to_owned(),
            prefix: TAG.to_owned(),
        }]),
    })
}

/// The dates of the version in use and of the newest release.
pub(super) fn age(held: &Held, known: &Known) -> Option<String> {
    if split(&held.file).1 != pin::LOCK {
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
        named(known.latest.as_deref()?)
    ))
}
