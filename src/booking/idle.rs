//! Whether no run works now, as far as the booking table tells.
use super::{Table, linux};
use crate::store;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::Path;

/// Reads and writes nothing of the table, and waits for no lock. What cannot be read counts as a run.
pub(crate) fn idle(dir: &Path) -> bool {
    is_idle(dir).unwrap_or(false)
}

fn is_idle(dir: &Path) -> io::Result<bool> {
    let lock = match File::open(dir.join(store::LOCK)) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(true),
        lock => lock?,
    };
    if lock.try_lock().is_err() {
        return Ok(false);
    }
    let data = match fs::read(dir.join(store::TABLE)) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(true),
        data => data?,
    };
    let table: Table = serde_json::from_slice(&data)?;
    for (id, lease) in &table.leases {
        if (!lease.finished && lease.owner.alive()?)
            || linux::group_alive(&lease.groups, &lease.starts)?
            || is_held(&store::child_guard(dir, id))?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a tool of an ended run still holds its guard file. It only reads.
pub(super) fn is_held(guard: &Path) -> io::Result<bool> {
    match File::open(guard) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        file => Ok(file?.try_lock().is_err()),
    }
}
