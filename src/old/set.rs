use super::others::Taken;
use crate::git;
use crate::jobs;
use crate::pin_lent;
use crate::store::{Lookup, Store};
use crate::tools::{self, sha256_hex};
use crate::work::CheckError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FORMAT: &str = "old findings 1";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Place {
    pub(crate) file: String,
    pub(crate) line: Option<u32>,
}

/// What stays the same when a file moves: the rule, and a digest of the trimmed line or of the file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Key {
    pub(super) rule: String,
    line: Option<String>,
    file: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    pub(super) count: u64,
    pub(super) places: BTreeMap<Place, u64>,
}

/// The findings of one finished run over a whole project.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Set(pub(super) BTreeMap<Key, Held>);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    key: Key,
    count: u64,
    places: Vec<(Place, u64)>,
}

/// What a run found whose generated files were made from other sources than its own.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lent {
    generated: BTreeSet<String>,
    findings: Vec<Row>,
}

struct Text {
    whole: String,
    lines: Vec<String>,
}

impl Text {
    fn read(root: &Path, file: &str) -> Option<Self> {
        let bytes = git::read_project_file(root, file)?;
        let digest = |line: &[u8]| sha256_hex(line.trim_ascii());
        Some(Text {
            whole: sha256_hex(&bytes),
            lines: bytes.split(|byte| *byte == b'\n').map(digest).collect(),
        })
    }

    fn line(&self, number: u32) -> Option<&String> {
        self.lines
            .get(usize::try_from(number).ok()?.checked_sub(1)?)
    }
}

impl Set {
    /// A line that the file does not have counts as none, and so does a file that is not there.
    pub(crate) fn of(root: &Path, found: Vec<(String, Option<Place>, u64)>) -> Self {
        let mut texts: BTreeMap<String, Option<Text>> = BTreeMap::new();
        let mut set = Set::default();
        for (rule, place, count) in found {
            let mut key = Key {
                rule,
                line: None,
                file: None,
            };
            if let Some(at) = &place {
                let text = texts
                    .entry(at.file.clone())
                    .or_insert_with(|| Text::read(root, &at.file));
                if let Some(text) = text {
                    key.line = at.line.and_then(|number| text.line(number)).cloned();
                    key.file = key.line.is_none().then(|| text.whole.clone());
                }
            }
            let held = set.0.entry(key).or_default();
            held.count += count;
            if let Some(at) = place {
                *held.places.entry(at).or_default() += count;
            }
        }
        set
    }

    pub(crate) fn counts(&self) -> BTreeMap<String, u64> {
        let mut counts = BTreeMap::new();
        for (key, held) in &self.0 {
            *counts.entry(key.rule.clone()).or_default() += held.count;
        }
        counts
    }

    /// Takes the findings of this job out that `is_out` names by their file and rule, and tells each.
    pub(crate) fn leave_out(
        &mut self,
        job: &str,
        is_out: impl Fn(&str, &str) -> bool,
    ) -> Vec<String> {
        let mut left = Set::default();
        for (key, held) in &mut self.0 {
            if key.rule.split(' ').next() != Some(job) {
                continue;
            }
            let places = held
                .places
                .extract_if(.., |place, _| is_out(&place.file, &key.rule));
            let places: BTreeMap<Place, u64> = places.collect();
            let count = places.values().sum();
            if count > 0 {
                held.count -= count;
                left.0.insert(key.clone(), Held { count, places });
            }
        }
        self.0.retain(|_, held| held.count > 0);
        left.told(|_| true)
    }

    pub(crate) fn total(&self) -> u64 {
        self.0.values().map(|held| held.count).sum()
    }

    /// How many findings this set has more than the other one.
    pub(crate) fn beyond(&self, other: &Set) -> u64 {
        self.0
            .iter()
            .map(|(key, held)| {
                let there = other.0.get(key).map_or(0, |held| held.count);
                held.count.saturating_sub(there)
            })
            .sum()
    }

    /// One text for each finding, in the order of the files.
    pub(crate) fn told(&self, is_wanted: impl Fn(&str) -> bool) -> Vec<String> {
        self.told_beside(&Taken::default(), is_wanted)
    }

    /// The same with the findings that another branch cleared behind the free ones.
    pub(super) fn told_beside(
        &self,
        taken: &Taken,
        is_wanted: impl Fn(&str) -> bool,
    ) -> Vec<String> {
        let mut placed: BTreeSet<(bool, &str, Option<u32>, &str, u64)> = BTreeSet::new();
        let mut lines: [Vec<String>; 2] = Default::default();
        for (key, held) in self.0.iter().filter(|(key, _)| is_wanted(&key.rule)) {
            let taken = taken.of(key, held);
            let mut left = held.count;
            for (place, count) in &held.places {
                left = left.saturating_sub(*count);
                let gone = taken.places.get(place).copied().unwrap_or(0);
                for one in 0..*count {
                    let is_taken = one >= count.saturating_sub(gone);
                    placed.insert((is_taken, &place.file, place.line, &key.rule, one));
                }
            }
            let free = left.saturating_sub(taken.without_place);
            let [frees, takens] = &mut lines;
            for (list, count) in [(frees, free), (takens, left - free)] {
                list.extend((0..count).map(|_| format!("{} with no place", key.rule)));
            }
        }
        let [frees, takens] = lines;
        let told = |is_taken: bool, lines: Vec<String>| {
            let placed = placed
                .iter()
                .filter(move |(taken, ..)| *taken == is_taken)
                .map(|(_, file, line, rule, _)| match line {
                    Some(line) => format!("{file}:{line} {rule}"),
                    None => format!("{file} {rule}"),
                });
            // A file name can hold a line feed and an escape character.
            let end = if is_taken { " (taken)" } else { "" };
            placed
                .chain(lines)
                .map(move |line| crate::plain::one_line(&line) + end)
                .collect::<Vec<_>>()
        };
        let mut all = told(false, frees);
        all.extend(told(true, takens));
        all
    }

    fn rows(&self) -> Vec<Row> {
        self.0
            .iter()
            .map(|(key, held)| Row {
                key: key.clone(),
                count: held.count,
                places: held.places.clone().into_iter().collect(),
            })
            .collect()
    }

    fn bytes(&self) -> Result<Vec<u8>, CheckError> {
        written(&self.rows())
    }

    fn read(bytes: &[u8]) -> Result<Self, String> {
        let rows: Vec<Row> =
            serde_json::from_slice(bytes).map_err(|_| "the findings are not valid".to_owned())?;
        Set::of_rows(rows)
    }

    fn of_rows(rows: Vec<Row>) -> Result<Self, String> {
        let mut set = Set::default();
        for Row { key, count, places } in rows {
            let held = Held {
                count,
                places: places.into_iter().collect(),
            };
            let placed: u64 = held.places.values().sum();
            if count == 0 || placed > count || set.0.insert(key, held).is_some() {
                return Err("the findings are not valid".into());
            }
        }
        Ok(set)
    }

    /// Keeps what a run found that stopped only at the type settings. No other question may read it as
    /// complete, so it has a key of its own.
    pub(crate) fn save_but_types(&self, root: &Path, tree: &str) -> Result<(), CheckError> {
        let key = but_types(&git::prefix(root)?, tree)?;
        store()?.replace_report(&key, &self.bytes()?)
    }

    /// The newest finished run of a tree counts, because a tool or an install can change with no file.
    pub(crate) fn save(&self, root: &Path, tree: &str) -> Result<(), CheckError> {
        store()?.replace_report(&key(&git::prefix(root)?, tree)?, &self.bytes()?)
    }
}

/// Keeps a run with these generated files, which were made from sources that changed since this tree.
pub(crate) fn save_lent(
    set: &Set,
    root: &Path,
    tree: &str,
    generated: BTreeSet<String>,
) -> Result<(), CheckError> {
    let lent = Lent {
        generated,
        findings: set.rows(),
    };
    store()?.replace_report(&key(&git::prefix(root)?, tree)?, &written(&lent)?)
}

fn written(value: &impl Serialize) -> Result<Vec<u8>, CheckError> {
    serde_json::to_vec(value)
        .map_err(|error| CheckError(format!("the findings cannot be written: {error}")))
}

/// Without the findings that the generated files can have brought. None when the source of one of them is that of the
/// tree again: then the run says nothing about it, and a new one does.
fn without_lent(root: &Path, tree: &str, lent: Lent) -> Result<Stored, CheckError> {
    let since = pin_lent::since(root, tree, &lent.generated)?;
    if since.made != lent.generated {
        return Ok(Stored::None);
    }
    let set = Set::of_rows(lent.findings).map(|mut set| {
        set.leave_out(jobs::ANALYZE, |file, rule| since.can_bring(file, rule));
        set
    });
    Ok(set.map_or_else(Stored::Damaged, Stored::Set))
}

pub(crate) enum Stored {
    Set(Set),
    None,
    Damaged(String),
}

/// The findings of the last finished run over this tree.
pub(crate) fn stored(root: &Path, tree: &str) -> Result<Stored, CheckError> {
    stored_of(root, &git::prefix(root)?, tree)
}

/// The same for the project in this folder of the repository, such as `apps/shop/`.
pub(crate) fn stored_of(root: &Path, place: &str, tree: &str) -> Result<Stored, CheckError> {
    let read = match store()?.lookup(&key(place, tree)?) {
        Lookup::Miss => return Ok(Stored::None),
        Lookup::Report(bytes) => match serde_json::from_slice(&bytes) {
            Ok(lent) => return without_lent(root, tree, lent),
            Err(_) => Set::read(&bytes),
        },
        Lookup::Damaged(why) => Err(why),
        Lookup::Hit(_) | Lookup::Coverage(_) => Err("it holds another result".into()),
    };
    Ok(read.map_or_else(Stored::Damaged, Stored::Set))
}

/// The findings of the last run over this tree that stopped only at the type settings.
pub(crate) fn stored_but_types(place: &str, tree: &str) -> Result<Option<Set>, CheckError> {
    Ok(match store()?.lookup(&but_types(place, tree)?) {
        Lookup::Report(bytes) => Set::read(&bytes).ok(),
        _ => None,
    })
}

fn but_types(place: &str, tree: &str) -> Result<String, CheckError> {
    let whole = key(place, tree)?;
    Ok(sha256_hex(format!("{whole} but types").as_bytes()))
}

fn store() -> Result<Store, CheckError> {
    let data = tools::data_dir_from_env().map_err(|error| CheckError(error.to_string()))?;
    Ok(Store::new(crate::store::results(&data)))
}

fn key(place: &str, tree: &str) -> Result<String, CheckError> {
    let lock = tools::embedded_lock().map_err(|error| CheckError(error.to_string()))?;
    let platform = tools::platform()
        .ok_or_else(|| CheckError("this platform has no pinned tools".to_owned()))?;
    let mut inputs = vec![
        FORMAT.to_owned(),
        env!("CARGO_PKG_VERSION").to_owned(),
        env!("PROGRAM_BUILD").to_owned(),
        platform.to_owned(),
        tree.to_owned(),
        place.to_owned(),
    ];
    for name in lock.tools.keys() {
        let pin = tools::pin(&lock, name, platform).map(|pin| pin.content_sha256);
        inputs.push(format!("{name} {}", pin.unwrap_or_default()));
    }
    Ok(sha256_hex(format!("{inputs:?}").as_bytes()))
}
