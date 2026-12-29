use super::number::{Version, locked};
use super::tables::Moved;
use std::collections::BTreeSet;

/// Name and version of each package of a lock.
pub(super) type Set = BTreeSet<(String, String)>;

fn ordered<'a>(set: &'a Set, name: &str) -> Result<Vec<(Version, &'a str)>, String> {
    let of_name = set.iter().filter(|(of, _)| of == name);
    let mut found = of_name
        .map(|(_, version)| {
            let read = locked(version).ok_or_else(|| {
                format!("has the version {name}@{version}, which the program cannot order")
            });
            Ok((read?, version.as_str()))
        })
        .collect::<Result<Vec<_>, String>>()?;
    found.sort();
    Ok(found)
}

/// The packages that moved, came or went. An empty version stands for none. `is_lower` gets the name of each and
/// whether its highest version is lower than before, and says if somebody gets an older one.
pub(super) fn moves(
    old: &Set,
    new: &Set,
    is_lower: impl Fn(&str, bool) -> bool,
) -> Result<Vec<Moved>, String> {
    let names: BTreeSet<&String> = old
        .symmetric_difference(new)
        .map(|(name, _)| name)
        .collect();
    let mut moved = Vec::new();
    for name in names {
        let (was, is) = (ordered(old, name)?, ordered(new, name)?);
        if let (Some((was, _)), Some((is, _))) = (was.last(), is.last())
            && is_lower(name, is < was)
        {
            return Err(format!("moves {name} to a lower version"));
        }
        let only = |one: &[(Version, &str)], other: &[(Version, &str)]| -> Vec<String> {
            let is_there = |text: &str| other.iter().any(|(_, held)| *held == text);
            let own = one.iter().filter(|(_, text)| !is_there(text));
            own.map(|(_, text)| (*text).to_owned()).collect()
        };
        let (gone, come) = (only(&was, &is), only(&is, &was));
        if gone.len() == come.len() {
            let pairs = gone.into_iter().zip(come);
            moved.extend(pairs.map(|(from, to)| (name.clone(), from, to)));
            continue;
        }
        moved.extend(
            gone.into_iter()
                .map(|from| (name.clone(), from, String::new())),
        );
        moved.extend(come.into_iter().map(|to| (name.clone(), String::new(), to)));
    }
    Ok(moved)
}
