//! The patch format of Codex, as far as it names files.

const NAMES: [&str; 4] = [
    "*** Add File: ",
    "*** Update File: ",
    "*** Delete File: ",
    "*** Move to: ",
];

/// The files that a patch writes, moves or deletes, as it names them.
pub(crate) fn files(patch: &str) -> impl Iterator<Item = &str> {
    let named = |line| NAMES.iter().find_map(|name| str::strip_prefix(line, name));
    patch.lines().map(str::trim).filter_map(named)
}
