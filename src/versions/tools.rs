//! The tools of a `tools.lock.json` in the form of this program, each by its address.
use super::rule::{Known, order};
use super::tree::{Found, From, Held, Kind, Tree};
use super::{actions, packages};
use crate::host::{Host, is_repo_name};
use crate::registry;
use crate::stack::find::split;
use crate::tools::parse_lock;
use crate::work::has_modules_folder;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FILE: &str = "tools.lock.json";
const REGISTRY: &str = "https://registry.npmjs.org/";
const RELEASES: &str = "https://github.com/";

/// Where the files of a tool come from. Each platform can have its own.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Source {
    Package(String),
    /// The repository, and what stands before the version in its tags.
    Releases {
        repo: String,
        prefix: String,
    },
}

impl Source {
    pub(super) fn package(&self) -> Option<&str> {
        match self {
            Source::Package(name) => Some(name),
            Source::Releases { .. } => None,
        }
    }

    fn read(address: &str, version: &str) -> Option<Source> {
        if let Some(rest) = address.strip_prefix(REGISTRY) {
            let (name, _) = rest.split_once("/-/")?;
            let is_name = |byte: u8| byte.is_ascii_alphanumeric() || b"@/-._".contains(&byte);
            return (!name.starts_with('-') && name.bytes().all(is_name))
                .then(|| Source::Package(name.to_owned()));
        }
        let (repo, rest) = address
            .strip_prefix(RELEASES)?
            .split_once("/releases/download/")?;
        let (tag, _) = rest.split_once('/')?;
        let prefix = tag.strip_suffix(version)?;
        is_repo_name(repo).then(|| Source::Releases {
            repo: repo.to_owned(),
            prefix: prefix.to_owned(),
        })
    }
}

pub(super) fn read(tree: &Tree<'_>, found: &mut Found) {
    let files = tree
        .files
        .iter()
        .filter(|file| split(file).1 == FILE && !has_modules_folder(file));
    for file in files {
        let lock = tree.text(file).and_then(|text| {
            parse_lock(&text).map_err(|_| "has not the form of this program".to_owned())
        });
        let lock = match lock {
            Ok(lock) => lock,
            Err(why) => {
                found.leave(format!("{file}: it {why}"));
                continue;
            }
        };
        for (name, tool) in lock.tools {
            let mut sources = Vec::new();
            for artifact in tool.platforms.values() {
                match Source::read(&artifact.url, &tool.version) {
                    Some(source) if sources.contains(&source) => {}
                    Some(source) => sources.push(source),
                    None => found.leave(format!(
                        "{file}: {name} comes from {}, and the program knows no list of its releases",
                        artifact.url
                    )),
                }
            }
            if sources.is_empty() {
                continue;
            }
            found.held.insert(Held {
                kind: Kind::Tool,
                name,
                file: file.clone(),
                line: None,
                version: tool.version,
                from: From::Tool(sources),
                needs: BTreeSet::new(),
            });
        }
    }
}

/// A release counts when each source has it, from the day of the last one.
pub(super) fn ask(
    root: &Path,
    held: &[&Held],
    bun: Result<&Path, String>,
    host: Result<&Host, String>,
    registry: impl Fn(&str) -> Result<String, String>,
) -> Result<Known, String> {
    let mut sources: Vec<&Source> = Vec::new();
    for one in held {
        if let From::Tool(own) = &one.from {
            sources.extend(own);
        }
    }
    sources.sort();
    sources.dedup();
    let mut all: Option<Known> = None;
    for source in sources {
        let known = match source {
            Source::Package(name) => {
                let at = registry(name)?;
                if at != registry::PUBLIC {
                    return Err(format!(
                        "it comes from {}, and the Bun settings here ask {at} for {name}",
                        registry::PUBLIC
                    ));
                }
                packages::ask(bun.clone()?, root, (name, None), &Ok(at))?
            }
            Source::Releases { repo, prefix } => actions::listed(host.clone()?, repo, prefix)?,
        };
        all = Some(match all {
            None => known,
            Some(others) => both(others, known),
        });
    }
    all.ok_or_else(|| "no source of it is known".to_owned())
}

fn both(one: Known, other: Known) -> Known {
    let latest = |known: &Known| known.latest.as_deref().and_then(order);
    let releases: BTreeMap<_, _> = one
        .releases
        .iter()
        .filter_map(|(version, at)| {
            let last = at.zip(*other.releases.get(version)?);
            Some((version.clone(), last.map(|(at, other)| at.max(other))))
        })
        .collect();
    let is_lower = latest(&one) < latest(&other);
    Known {
        latest: if is_lower { one.latest } else { other.latest },
        releases,
        ..Known::default()
    }
}
