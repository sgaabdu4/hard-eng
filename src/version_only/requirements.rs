use super::hash::is_of_python;
use super::number::{Version, rises};
use super::tables::Moved;
use std::collections::BTreeSet;

/// One requirement of the form `name==x.y.z` with all that stands beside the version.
struct Pin<'a> {
    name: &'a str,
    version: &'a str,
    marker: Vec<&'a str>,
    comment: Option<&'a str>,
    hashes: BTreeSet<&'a str>,
}

/// The lines as pip joins them: one with a backslash at its end goes on in the next one.
fn joined(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut open: Option<String> = None;
    for line in text.lines() {
        let mut whole = open.take().unwrap_or_default();
        match line.strip_suffix('\\') {
            Some(part) => {
                whole.push_str(part);
                open = Some(whole);
            }
            None => {
                whole.push_str(line);
                found.push(whole.trim().to_owned());
            }
        }
    }
    found.extend(open);
    found.retain(|line| !line.is_empty());
    found
}

fn is_name(text: &str) -> bool {
    let is_sign = |byte: u8| byte.is_ascii_alphanumeric() || b"._-".contains(&byte);
    !text.is_empty() && !text.starts_with('-') && text.bytes().all(is_sign)
}

pub(super) fn is_package(text: &str) -> bool {
    match text.split_once('[') {
        None => is_name(text),
        Some((name, extras)) => {
            let extras = extras.strip_suffix(']');
            is_name(name.trim_end())
                && extras.is_some_and(|all| all.split(',').all(|one| is_name(one.trim())))
        }
    }
}

fn hash(word: &str) -> Option<&str> {
    let hash = word.strip_prefix("--hash=")?;
    is_of_python(hash).then_some(hash)
}

fn pin(line: &str) -> Option<Pin<'_>> {
    // pip takes a sign of a comment only at the start or after space.
    let is_note = |(at, _): &(usize, &str)| {
        let before = line.get(..*at).unwrap_or_default();
        before.is_empty() || before.ends_with(char::is_whitespace)
    };
    let note = line.match_indices('#').find(is_note).map(|(at, _)| at);
    let text = line.get(..note.unwrap_or(line.len()))?;
    let (requirement, rest) = match text.split_once(';') {
        Some((requirement, rest)) => (requirement, rest),
        None => match text.find("--hash=") {
            Some(at) => (text.get(..at)?, text.get(at..)?),
            None => (text, ""),
        },
    };
    let (name, version) = requirement.split_once("==")?;
    let (name, version) = (name.trim(), version.trim());
    if !is_package(name) || Version::read(version).is_none() {
        return None;
    }
    let words: Vec<&str> = rest.split_whitespace().collect();
    let count = words
        .iter()
        .take_while(|word| !word.starts_with("--"))
        .count();
    let (marker, options) = words.split_at_checked(count)?;
    let options = options.iter().map(|word| hash(word));
    Some(Pin {
        name,
        version,
        marker: marker.to_vec(),
        comment: note.and_then(|at| line.get(at..)),
        hashes: options.collect::<Option<_>>()?,
    })
}

fn moved(was: &Pin<'_>, is: &Pin<'_>) -> Result<Option<Moved>, String> {
    let name = was.name;
    if (name, &was.marker, was.comment) != (is.name, &is.marker, is.comment) {
        return Err(format!("changes more than the version of {name}"));
    }
    if was.version == is.version {
        return if was.hashes == is.hashes {
            Ok(None)
        } else {
            Err(format!("changes a hash of {name}, and its version stays"))
        };
    }
    rises(was.version, is.version, &[]).map_err(|why| format!("{name} {why}"))?;
    if was.hashes.is_empty() != is.hashes.is_empty() {
        return Err(format!("adds or removes the hashes of {name}"));
    }
    if !was.hashes.is_disjoint(&is.hashes) {
        return Err(format!(
            "moves the version of {name}, and a hash of it stays"
        ));
    }
    Ok(Some((name.into(), was.version.into(), is.version.into())))
}

/// pip starts a new line at some of them, and this program does not.
fn has_control(text: &str) -> bool {
    let is_stray = |sign: char| {
        sign.is_control() && !matches!(sign, '\n' | '\t') || matches!(sign, '\u{2028}' | '\u{2029}')
    };
    text.replace("\r\n", "\n").contains(is_stray)
}

pub(super) fn moves(before: &str, after: &str) -> Result<Vec<Moved>, String> {
    if has_control(before) || has_control(after) {
        return Err("holds a control character".into());
    }
    let (old, new) = (joined(before), joined(after));
    if old.len() != new.len() {
        return Err("adds or removes a line".into());
    }
    let mut all = Vec::new();
    for (was, is) in old.iter().zip(&new) {
        if was == is {
            continue;
        }
        let (Some(was), Some(is)) = (pin(was), pin(is)) else {
            return Err(format!(
                "changes a line that is no pin of the form name==x.y.z: {is}"
            ));
        };
        all.extend(moved(&was, &is)?);
    }
    Ok(all)
}
