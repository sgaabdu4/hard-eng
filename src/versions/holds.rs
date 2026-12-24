//! The releases that the project does not take yet, each for some days and with its reason.
use super::age::Ages;
use super::rule::{Known, Verdict, judge_by};
use super::tell::date;
use super::tree::{Held, Kind};
use crate::git;
use crate::packages::unix_seconds;
use crate::plain;
use crate::work::tool_command;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FILE: &str = "hard-eng.holds.json";
/// In days, from the day of the commit that added the entry.
const LONGEST: u64 = 14;
const DAY: u64 = 86_400;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hold {
    kind: Kind,
    name: String,
    /// The release that waits.
    pub(super) version: String,
    pub(super) until: String,
    pub(super) reason: String,
}

#[derive(Debug, Default)]
pub(super) struct Holds {
    by_name: BTreeMap<String, Hold>,
    /// What does not count, one line each.
    pub(super) notes: Vec<String>,
}

/// What the releases mean for one version in use.
pub(super) struct Judged<'a> {
    /// Without the held release. A move follows this one.
    pub(super) verdict: Verdict,
    /// The hold, when it changes the verdict.
    pub(super) hold: Option<&'a Hold>,
    /// A known fault whose repair is held. It stays a fault for whoever reads the lines.
    pub(super) fault: Option<Verdict>,
}

impl Holds {
    pub(super) fn judge(
        &self,
        held: &Held,
        known: &Known,
        (ages, read): (&Ages<'_>, u64),
    ) -> Judged<'_> {
        let judge = |barred: &BTreeSet<&str>| match ages.of(held) {
            Ok(age) => judge_by(&age, &held.version, known, barred, read),
            Err(why) => Verdict::NotKnown(why),
        };
        let verdict = judge(&BTreeSet::new());
        let Some(hold) = self.by_name.get(&held.key()) else {
            return Judged {
                verdict,
                hold: None,
                fault: None,
            };
        };
        let barred = BTreeSet::from([hold.version.as_str()]);
        let rest = judge(&barred);
        let is_hidden = match (&verdict, &rest) {
            (Verdict::Fault { .. }, Verdict::Fault { .. }) => false,
            (Verdict::Fault { .. }, _) | (Verdict::Soon(_), Verdict::NoRepair(_)) => true,
            _ => false,
        };
        Judged {
            hold: (rest != verdict).then_some(hold),
            fault: is_hidden.then_some(verdict),
            verdict: rest,
        }
    }
}

type Entries = Vec<Result<Hold, String>>;

fn entries(bytes: Vec<u8>) -> Result<Entries, String> {
    let text = String::from_utf8(bytes).map_err(|_| "is no UTF-8 text".to_owned())?;
    let mut file = plain::object(&text).map_err(|why| format!("cannot be read: {why}"))?;
    let holds = file.remove("holds");
    let (Some(Value::Array(holds)), true) = (holds, file.is_empty()) else {
        return Err("holds something else than one list with the name holds".into());
    };
    let read = |(at, entry): (usize, Value)| {
        serde_json::from_value(entry).map_err(|why| format!("the entry {}: {why}", at + 1))
    };
    Ok(holds.into_iter().enumerate().map(read).collect())
}

fn day(text: &str) -> Option<u64> {
    let is_plain = text.len() == 10;
    let at = unix_seconds(&format!("{text}T00:00:00Z")).filter(|_| is_plain)?;
    Some(u64::try_from(at).ok()? / DAY)
}

/// The entries that count on this day.
pub(super) fn read(root: &Path, today: u64) -> Holds {
    let mut holds = Holds::default();
    if std::fs::symlink_metadata(root.join(FILE)).is_err() {
        return holds;
    }
    let all = git::read_project_file(root, FILE)
        .ok_or_else(|| "is no regular file".to_owned())
        .and_then(entries);
    let all = match all {
        Ok(all) => all,
        Err(why) => {
            holds.notes.push(format!("no hold is used: {FILE} {why}"));
            return holds;
        }
    };
    let mut refuse = |why: String| {
        holds.notes.push(format!("hold not used in {FILE}: {why}"));
    };
    let mut named: BTreeMap<String, Vec<Hold>> = BTreeMap::new();
    for entry in all {
        match entry {
            Ok(hold) => {
                let key = format!("{} {}", hold.kind.word(), hold.name);
                named.entry(key).or_default().push(hold);
            }
            Err(why) => refuse(why),
        }
    }
    let mut past = None;
    for (key, mut same) in named {
        let (Some(hold), true) = (same.pop(), same.is_empty()) else {
            refuse(format!("two entries hold {key}, and one name has one hold"));
            continue;
        };
        if hold.reason.trim().is_empty() {
            refuse(format!("{key} has no reason"));
            continue;
        }
        let Some(until) = day(&hold.until) else {
            refuse(format!("{key}: until is no day of the form 2026-12-31"));
            continue;
        };
        if until < today {
            refuse(format!(
                "{key} ended on {}. Next step: remove it",
                hold.until
            ));
            continue;
        }
        let past = past.get_or_insert_with(|| Past::read(root));
        let added = match past {
            Ok(past) => past.added(&hold).unwrap_or(today),
            Err(why) => {
                refuse(format!(
                    "{key}: the day on which it was added is not known: {why}"
                ));
                continue;
            }
        };
        if until > added + LONGEST {
            refuse(format!(
                "{key} is held until {}, and that is more than {LONGEST} days after {}, when it was added",
                hold.until,
                date(added)
            ));
            continue;
        }
        holds.by_name.insert(key, hold);
    }
    holds
}

/// The entries of the file at each commit that changed it, with their day.
struct Past(Vec<(u64, Entries)>);

impl Past {
    fn read(root: &Path) -> Result<Past, String> {
        let commits = commits(root)?;
        let read = |(commit, day): (String, u64)| {
            // A commit that removed the file, or that broke it, has no entry.
            let bytes = git::blob_at(root, &commit, FILE).unwrap_or_default();
            (day, entries(bytes).unwrap_or_default())
        };
        Ok(Past(commits.into_iter().map(read).collect()))
    }

    /// The day of the first commit that had a hold of this release, with any date and reason, `None` when no commit has it yet.
    fn added(&self, hold: &Hold) -> Option<u64> {
        let what = |hold: &Hold| (hold.kind, hold.name.clone(), hold.version.clone());
        let is_same = |entry: &Hold| what(entry) == what(hold);
        let has = |entries: &Entries| entries.iter().flatten().any(is_same);
        let days = self.0.iter().filter(|(_, entries)| has(entries));
        days.map(|(day, _)| *day).min()
    }
}

/// The commits of all branches in the history that changed the file, each with its day.
fn commits(root: &Path) -> Result<Vec<(String, u64)>, String> {
    // It refuses a Git that stands in the project folder, so the name alone is safe below.
    let top = git::repository(root).map_err(|error| error.0)?;
    let mut safe = std::ffi::OsString::from("safe.directory=");
    safe.push(&top);
    let out = tool_command(Path::new("git"), root)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("-c")
        .arg(safe)
        .args([
            "log",
            "--full-history",
            "--no-show-signature",
            "--format=%H %ct",
            "--",
            FILE,
        ])
        .output()
        .map_err(|error| format!("git cannot start: {}", error.kind()))?;
    if !out.status.success() {
        return Err("git log failed".into());
    }
    let text = String::from_utf8(out.stdout).unwrap_or_default();
    let read = |line: &str| {
        let (commit, at) = line.split_once(' ')?;
        Some((commit.to_owned(), at.parse::<u64>().ok()? / DAY))
    };
    text.lines()
        .map(read)
        .collect::<Option<_>>()
        .ok_or_else(|| "git log printed a line that cannot be read".to_owned())
}
