//! The copy of the index that the reads of one run start from.
//!
//! Git reads a file again when the time of its last status change is not the one in the index. A
//! copied folder, a restored machine or a hard link gives each file a new one, and settings such as
//! `core.checkStat=minimal` keep the Git of the person from ever writing it down. So each start of
//! Git here read the whole project. Now the first one does, and the others get its answer.
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// How many files a look at an index compares.
const LOOKED_AT: usize = 32;

struct Known {
    real: Vec<u8>,
    fresh: Arc<Vec<u8>>,
}

static KNOWN: Mutex<BTreeMap<PathBuf, Known>> = Mutex::new(BTreeMap::new());

/// The bytes to copy for the index at `real`: its own, or the ones that `refresh` made of them when
/// the files of `top` have other times. An index with other bytes is a new question.
pub(crate) fn bytes(
    top: &Path,
    real: &Path,
    refresh: impl FnOnce() -> Option<Vec<u8>>,
) -> std::io::Result<Arc<Vec<u8>>> {
    let now = fs::read(real)?;
    // The others wait here, because the same files would be read again for each of them.
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = known.get(real).filter(|found| found.real == now) {
        return Ok(found.fresh.clone());
    }
    if !is_stale(top, &now) {
        return Ok(Arc::new(now));
    }
    let fresh = Arc::new(refresh().unwrap_or_else(|| now.clone()));
    let entry = Known {
        real: now,
        fresh: fresh.clone(),
    };
    known.insert(real.to_owned(), entry);
    Ok(fresh)
}

/// Whether files with the size and the time of the index have another time of status change or are
/// another file on the disk, in whole seconds as Git compares them. It only decides about speed: Git
/// compares each file in any case.
fn is_stale(top: &Path, index: &[u8]) -> bool {
    let entries = entries(index);
    let step = entries.len().div_ceil(LOOKED_AT).max(1);
    entries.iter().step_by(step).any(|entry| {
        fs::symlink_metadata(top.join(OsStr::from_bytes(entry.name))).is_ok_and(|file| {
            let same = |of_file: i64, at: usize| entry.number(at) == of_file as u32;
            same(file.mtime(), 8)
                && same(file.size() as i64, 36)
                && !(same(file.ctime(), 0) && same(file.ino() as i64, 20))
        })
    })
}

struct Entry<'a> {
    facts: &'a [u8],
    name: &'a [u8],
}

impl Entry<'_> {
    fn number(&self, at: usize) -> u32 {
        number(self.facts, at).unwrap_or_default()
    }
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(four.try_into().ok()?))
}

/// The entries of an index of version 2 or 3 with SHA-1 names. Any other index gives no usable entry.
fn entries(index: &[u8]) -> Vec<Entry<'_>> {
    const FACTS: usize = 62;
    const EXTENDED: u8 = 0x40;
    let mut found = Vec::new();
    if !index.starts_with(b"DIRC") || !matches!(number(index, 4), Some(2 | 3)) {
        return found;
    }
    let mut at = 12;
    for _ in 0..number(index, 8).unwrap_or_default() {
        let Some(facts) = index.get(at..at + FACTS) else {
            break;
        };
        let start = FACTS + if facts[60] & EXTENDED == 0 { 0 } else { 2 };
        let Some(rest) = index.get(at + start..) else {
            break;
        };
        let Some(length) = rest.iter().position(|byte| *byte == 0) else {
            break;
        };
        found.push(Entry {
            facts,
            name: &rest[..length],
        });
        at += (start + length + 8) & !7;
    }
    found
}
