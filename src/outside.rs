//! The changed calls to outside services that the plan check lists. It is a list and blocks nothing.

mod address;
mod find;
mod scope;
mod skipped;
mod text;
mod tree;

use crate::criteria::ServiceCall;
use crate::git::{self, shell_word};
use crate::graph::is_script;
use crate::plain;
use crate::rules;
use crate::service::ServiceRow;
use crate::work::{CheckError, has_modules_folder};
use find::{Call, MOST_BYTES, Table};
use skipped::Skipped;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const AT_MOST: usize = 20;
const MAY_MISS: &str = "The list can miss calls and does not prove that there are none.";

/// Tests, stand-ins and their data call no real service.
fn is_left_out(path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    has_modules_folder(path)
        || !rules::production(path)
        || folders.split('/').any(|folder| {
            matches!(
                folder,
                "__mocks__" | "__fixtures__" | "mocks" | "fixtures" | "e2e" | "testing"
            )
        })
        || [
            ".mock",
            ".mocks",
            ".fixture",
            ".fixtures",
            ".stories",
            "_test",
        ]
        .iter()
        .any(|end| stem.ends_with(end))
}

#[derive(Default)]
struct Found {
    /// The file and the call.
    listed: Vec<(String, Call)>,
    unread_addresses: Vec<(String, u32)>,
    too_deep: BTreeSet<(String, u32)>,
    unparsed: Vec<String>,
    too_long: Vec<String>,
    generated: Vec<String>,
    /// Files of no known language that hold an address.
    addressed: Vec<String>,
    other: Vec<String>,
    languages: BTreeSet<&'static str>,
}

/// `runs` are the scripts of the service rows: the real runs themselves.
fn find(root: &Path, base: &str, runs: &BTreeSet<String>) -> Result<Found, CheckError> {
    let mut found = Found::default();
    let changes = git::changes(root, base)?;
    for change in changes.iter().filter(|change| !change.deleted) {
        let path = change.path.as_str();
        if is_script(path) || is_left_out(path) || runs.contains(path) {
            continue;
        }
        match skipped::of(root, path) {
            Some(Skipped::Language(language)) => {
                found.languages.insert(language);
                found.other.push(path.to_owned());
            }
            Some(Skipped::Address) => found.addressed.push(path.to_owned()),
            None => {}
        }
    }
    let is_read = |path: &str| is_script(path) && !is_left_out(path) && !runs.contains(path);
    if !changes.iter().any(|change| is_read(&change.path)) {
        return Ok(found);
    }
    let table = Table::embedded().map_err(CheckError)?;
    let files: BTreeSet<String> = git::tree_files(root, ".")?.into_iter().collect();
    let reader = find::Reader::new(root, &table, &files);
    let (added, texts) = git::added_lines_keeping(root, base, &changes, is_read, is_read)?;
    let mut added_at: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
    for line in &added.lines {
        added_at.entry(&line.path).or_default().insert(line.line);
    }
    found.unparsed.extend(added.unknown.iter().cloned());

    // How often the base held each call, in whichever changed file.
    let mut before: BTreeMap<(Option<String>, String), usize> = BTreeMap::new();
    let mut held = |path: &str, text: &str| {
        let read = (text.len() <= MOST_BYTES).then(|| reader.calls(path, text));
        for call in read.flatten().into_iter().flat_map(|read| read.calls) {
            *before.entry((call.target, call.words)).or_default() += 1;
        }
    };
    for (path, text) in &texts {
        if let Some(old) = &text.before {
            held(path, old);
        }
    }
    for change in &changes {
        if change.deleted && is_read(&change.path) {
            let name = git::name_of(&change.path).unwrap_or_default();
            let bytes = git::file_at(root, base, &name)?;
            if let Some(old) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) {
                held(&change.path, &old);
            }
        }
    }

    let mut now = Vec::new();
    for (path, text) in &texts {
        if rules::is_generated(path, &text.now) {
            found.generated.push(path.clone());
            continue;
        }
        if text.now.len() > MOST_BYTES {
            found.too_long.push(path.clone());
            continue;
        }
        let Some(read) = reader.calls(path, &text.now) else {
            found.unparsed.push(path.clone());
            continue;
        };
        let lines = added_at.get(path.as_str());
        let is_touched =
            |from: u32, to: u32| lines.is_some_and(|lines| lines.range(from..=to).next().is_some());
        for (line, end) in read.deep {
            if is_touched(line, end) {
                found.too_deep.insert((path.clone(), line));
            }
        }
        for call in read.calls {
            now.push((is_touched(call.line, call.end), path.clone(), call));
        }
    }
    // A call on lines that the change left takes its place at the base first, so a copy is the new one.
    now.sort_by_key(|(is_touched, ..)| *is_touched);
    for (_, path, call) in now {
        let key = (call.target.clone(), call.words.clone());
        match before.get_mut(&key).filter(|left| **left > 0) {
            Some(left) => *left -= 1,
            None if call.target.is_some() => found.listed.push((path, call)),
            None => found.unread_addresses.push((path, call.line)),
        }
    }
    found
        .listed
        .sort_by(|(one, a), (other, b)| (one, a.line).cmp(&(other, b.line)));
    found.unread_addresses.sort();
    Ok(found)
}

fn files(count: usize) -> &'static str {
    if count == 1 { "file" } else { "files" }
}

fn first(paths: &[String]) -> String {
    let shown: Vec<String> = paths
        .iter()
        .take(AT_MOST)
        .map(|path| plain::one_line(path))
        .collect();
    let more = paths.len().saturating_sub(AT_MOST);
    let more = (more > 0).then(|| format!(" and {more} more"));
    format!("{}{}", shown.join(", "), more.unwrap_or_default())
}

fn places<'a>(found: impl Iterator<Item = &'a (String, u32)>) -> String {
    let places: Vec<String> = found.map(|(path, line)| format!("{path}:{line}")).collect();
    first(&places)
}

fn not_judged(found: &Found) -> Vec<String> {
    let mut lines = Vec::new();
    let calls = |count: usize| if count == 1 { "call" } else { "calls" };
    let count = found.unread_addresses.len();
    if count > 0 {
        lines.push(format!(
            "outside calls not judged: the address of {count} changed {} cannot be read: {}. Next step: when one reaches an outside service, record its run too.",
            calls(count),
            places(found.unread_addresses.iter())
        ));
    }
    let count = found.too_deep.len();
    if count > 0 {
        let is = if count == 1 { "is" } else { "are" };
        lines.push(format!(
            "outside calls not judged: {count} changed {} {is} built too deep to read: {}. Next step: when one reaches an outside service, record its run too.",
            calls(count),
            places(found.too_deep.iter())
        ));
    }
    let mut named = |paths: &[String], what: &dyn Fn(&str) -> String| {
        if !paths.is_empty() {
            let count = paths.len();
            let what = what(files(count));
            lines.push(format!(
                "outside calls not judged in {count} {what}: {}",
                first(paths)
            ));
        }
    };
    named(&found.unparsed, &|files| {
        format!("{files} that cannot be parsed")
    });
    let too_long = format!("over {MOST_BYTES} bytes");
    named(&found.too_long, &|files| format!("{files} {too_long}"));
    named(&found.generated, &|files| format!("generated {files}"));
    let languages: Vec<&str> = found.languages.iter().copied().collect();
    named(&found.other, &|files| {
        format!(
            "changed {files} of another language ({})",
            languages.join(", ")
        )
    });
    named(&found.addressed, &|files| {
        format!("changed {files} with an address, of a kind that is not read")
    });
    lines
}

fn next_step(base: &str, file: &str, root: &Path, rows: &[ServiceRow<'_>]) -> String {
    let command = |id: &str| {
        format!(
            "`hard-eng service --base {base} --file {} --row {id} --root {}`",
            shell_word(Path::new(file)),
            shell_word(root)
        )
    };
    let runs: Vec<String> = rows
        .iter()
        .filter(|row| matches!(row.call, ServiceCall::Script(_)))
        .map(|row| command(&shell_word(Path::new(row.id))))
        .collect();
    let how = if runs.is_empty() {
        format!(
            "give {file} a row with the proof kind service for each service, commit, then run {}",
            command("<id>")
        )
    } else {
        format!(
            "commit, then run {}. A service with no row needs one first",
            runs.join(" and ")
        )
    };
    format!(
        "Next step: record one real run of each before the push; {how}. This list blocks nothing. `merge` refuses a service row with no record, and nothing asks for a call that has no row."
    )
}

/// The lines for the plan check. `rows` are the service rows of the criteria file.
pub(crate) fn lines(root: &Path, base: &str, file: &str, rows: &[ServiceRow<'_>]) -> Vec<String> {
    let runs = rows
        .iter()
        .filter_map(|row| match row.call {
            ServiceCall::Script(script) => git::name_of(script),
            ServiceCall::Tool(_) => None,
        })
        .collect();
    let found = match find(root, base, &runs) {
        Ok(found) => found,
        Err(error) => {
            return vec![format!(
                "outside calls not judged: {error}. Next step: repair that, then run the same command again."
            )];
        }
    };
    let mut lines = Vec::new();
    if !found.listed.is_empty() {
        lines.push(
            "outside calls that this change adds or changes (each needs one recorded real run):"
                .into(),
        );
        lines.extend(found.listed.iter().take(AT_MOST).map(|(path, call)| {
            let target = call.target.as_deref().unwrap_or_default();
            let text = format!("{path}:{}: {target}, {}", call.line, call.callee);
            format!("  {}", plain::one_line(&text))
        }));
        let more = found.listed.len().saturating_sub(AT_MOST);
        if more > 0 {
            let calls = if more == 1 { "call" } else { "calls" };
            lines.push(format!("and {more} more {calls}"));
        }
        lines.push(next_step(base, file, root, rows));
    }
    lines.extend(not_judged(&found));
    if !lines.is_empty() {
        lines.push(MAY_MISS.into());
    }
    lines
}
