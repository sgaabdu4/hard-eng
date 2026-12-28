//! How old a release has to be: three days, or longer when the Bun settings of the lock ask for it.
use super::rule::{AGE, DAY};
use super::tree::{Found, From, Held};
use crate::packages::{Package, ReleaseAge, required, setting};
use std::collections::BTreeMap;
use std::path::Path;

/// In seconds. A setting that is longer than a hundred years has no date to tell.
const LONGEST: u64 = 36_500 * DAY;

type Setting = Result<Option<ReleaseAge>, String>;

/// The settings by the folder of the lock.
pub(super) struct Ages<'a>(BTreeMap<&'a str, Setting>);

fn folder(held: &Held) -> Option<&str> {
    match &held.from {
        From::Bun { folder, .. } => Some(folder),
        From::Host { .. } | From::Tool(_) | From::Pub(_) | From::Sdk => None,
    }
}

impl<'a> Ages<'a> {
    pub(super) fn read(root: &Path, here: &'a Found) -> Ages<'a> {
        let mut ages = BTreeMap::new();
        for folder in here.held.iter().filter_map(folder) {
            ages.entry(folder).or_insert_with(|| {
                setting(&root.join(folder)).map_err(|why| {
                    if folder.is_empty() {
                        why
                    } else {
                        format!("in {folder}: {why}")
                    }
                })
            });
        }
        Ages(ages)
    }

    /// The age for each release of this name.
    pub(super) fn of(&self, held: &Held) -> Result<impl Fn(&str) -> u64, String> {
        let setting = folder(held).and_then(|folder| self.0.get(folder));
        let setting = setting.map_or(Ok(None), |setting| setting.as_ref().map(Option::as_ref));
        let setting = setting.map_err(Clone::clone)?;
        Ok(move |version: &str| {
            let package = Package {
                name: held.name.clone(),
                version: version.to_owned(),
                integrity: String::new(),
            };
            required(setting, &package).min(LONGEST)
        })
    }

    /// The age that Bun is told for all packages of the lock of this name.
    pub(super) fn whole(&self, held: &Held) -> u64 {
        let setting = folder(held).and_then(|folder| self.0.get(folder));
        let own = setting.and_then(|setting| setting.as_ref().ok()?.as_ref());
        own.map_or(AGE, |own| own.seconds.clamp(AGE, LONGEST))
    }
}
