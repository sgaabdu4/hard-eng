//! What the other branches of this clone cleared, so that two requests do not clear the same. It
//! is advice: no number of what is owed comes from here.

use super::set::{Held, Key, Place, Set, Stored, stored_of};
use super::{must_go, some, why};
use crate::debt::Estimate;
use crate::git::{self, shell_word, short, shown};
use crate::own_git;
use crate::plain::one_line;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

const READ: usize = 20;
const LIST: &str = "the findings that count, those of a rule that owes first";

/// How many findings of one key the base commit has, and how many of them other branches cleared.
#[derive(Default)]
struct Cleared {
    of_base: u64,
    count: u64,
    /// The files that lost some of them, with the same two numbers.
    files: BTreeMap<String, (u64, u64)>,
}

#[derive(Default)]
pub(super) struct Taken(BTreeMap<Key, Cleared>);

/// The taken ones of the findings that one key has now.
#[derive(Default)]
pub(super) struct Marked {
    pub(super) places: BTreeMap<Place, u64>,
    pub(super) without_place: u64,
}

impl Marked {
    fn count(&self) -> u64 {
        self.places.values().sum::<u64>() + self.without_place
    }
}

fn in_files(held: &Held) -> BTreeMap<&str, u64> {
    let mut files = BTreeMap::new();
    for (place, count) in &held.places {
        *files.entry(place.file.as_str()).or_default() += count;
    }
    files
}

/// What a branch cleared of the base commit.
fn cleared(base: &Set, branch: &Set) -> Vec<(Key, Cleared)> {
    let of = |(key, held): (&Key, &Held)| {
        let kept = branch.0.get(key);
        let count = held.count.saturating_sub(kept.map_or(0, |held| held.count));
        if count == 0 {
            return None;
        }
        let kept = kept.map(in_files).unwrap_or_default();
        let mut left = count;
        let mut files = BTreeMap::new();
        for (file, had) in in_files(held) {
            let lost = had
                .saturating_sub(kept.get(file).copied().unwrap_or(0))
                .min(left);
            left -= lost;
            if lost > 0 {
                files.insert(file.to_owned(), (had, lost));
            }
        }
        let cleared = Cleared {
            of_base: held.count,
            count,
            files,
        };
        Some((key.clone(), cleared))
    };
    base.0.iter().filter_map(of).collect()
}

impl Taken {
    /// Gives the number. A finding that two branches cleared in the same file counts once here.
    fn add(&mut self, found: Vec<(Key, Cleared)>) -> u64 {
        let mut sum = 0;
        for (key, one) in found {
            sum += one.count;
            let all = self.0.entry(key).or_default();
            all.of_base = one.of_base;
            all.count = all.count.max(one.count);
            for (file, (had, lost)) in one.files {
                let known = all.files.entry(file).or_default();
                *known = (had, lost.max(known.1));
            }
        }
        sum
    }

    /// With equal lines the file tells which one is taken. What this branch cleared or moved itself
    /// can hide the file, and then as many are taken as must still be there.
    pub(super) fn of(&self, key: &Key, now: &Held) -> Marked {
        let mut marked = Marked::default();
        let Some(cleared) = self.0.get(key) else {
            return marked;
        };
        // What is gone here too is not among the ones that are left.
        let still = |(of_base, count): (u64, u64), now: u64| {
            count.saturating_sub(of_base.saturating_sub(now))
        };
        let here = in_files(now);
        let mut files: BTreeMap<&str, u64> = cleared
            .files
            .iter()
            .map(|(file, lost)| {
                (
                    file.as_str(),
                    here.get(file.as_str()).copied().unwrap_or(0),
                    lost,
                )
            })
            .map(|(file, now, lost)| (file, still(*lost, now)))
            .collect();
        for (place, count) in now.places.iter().rev() {
            if let Some(left) = files.get_mut(place.file.as_str()) {
                let taken = (*left).min(*count);
                *left -= taken;
                marked.places.insert(place.clone(), taken);
            }
        }
        let least = still((cleared.of_base, cleared.count), now.count);
        let mut more = least.saturating_sub(marked.count());
        for (place, count) in now.places.iter().rev() {
            let taken = marked.places.entry(place.clone()).or_default();
            let added = more.min(count - *taken);
            *taken += added;
            more -= added;
        }
        let placed: u64 = now.places.values().sum();
        marked.without_place = more.min(now.count - placed);
        marked
    }

    /// For each rule how many findings are taken.
    fn counts<'a>(&self, now: &'a Set) -> BTreeMap<&'a str, u64> {
        let mut counts = BTreeMap::new();
        for (key, held) in &now.0 {
            *counts.entry(key.rule.as_str()).or_default() += self.of(key, held).count();
        }
        counts
    }
}

#[derive(Default)]
pub(super) struct Others {
    lines: Vec<String>,
    pub(super) taken: Taken,
}

/// What a branch cleared, or why its findings are not known. The outer error ends the reading.
type Read = Result<Result<Vec<(Key, Cleared)>, String>, String>;

struct Branch {
    name: String,
    tree: String,
    /// The command for its folder, or for a checkout of it.
    step: String,
    has_base: bool,
}

/// The branches whose last commit the base lacks, the newest first, without the own one.
fn branches(root: &Path, (from, tip): (&str, &str), place: &str) -> Result<Vec<Branch>, String> {
    let ask = |words: &[&str]| own_git::told(root, &[&["for-each-ref"], words].concat());
    let not_in = format!("--no-merged={tip}");
    let form = "--format=%(refname)%00%(tree)%00%(worktreepath)%00%(objectname)%00";
    let own = own_git::told(root, &["rev-parse", "HEAD"])?;
    let out = ask(&["--sort=-committerdate", &not_in, form, "refs/heads"])?;
    if out.is_empty() {
        return Ok(Vec::new());
    }
    let with = ask(&[
        &format!("--contains={from}"),
        "--format=%(refname)",
        "refs/heads",
    ])?;
    let with: BTreeSet<&[u8]> = with.split(|byte| *byte == b'\n').collect();
    let words: Vec<&[u8]> = out.split(|byte| *byte == 0).collect();
    let (records, _) = words.as_chunks::<4>();
    let mut found = Vec::new();
    for [name, tree, folder, commit] in records {
        let name = name.strip_prefix(b"\n").unwrap_or(name);
        let tree = std::str::from_utf8(tree).unwrap_or_default();
        let shorter = name.strip_prefix(b"refs/heads/");
        let (Some(shorter), true) = (shorter, crate::forms::is_object_id(tree)) else {
            return Err("git for-each-ref printed a record that cannot be read".into());
        };
        // Also with no branch checked out, as in a run of the host.
        if *commit == own.trim_ascii() {
            continue;
        }
        let step = if folder.is_empty() {
            "hard-eng whole in a checkout of it".to_owned()
        } else {
            let folder = Path::new(OsStr::from_bytes(folder)).join(place);
            let folder: std::path::PathBuf = folder.components().collect();
            format!(
                "hard-eng whole --root {}, when each change there is committed",
                shell_word(&folder)
            )
        };
        found.push(Branch {
            name: one_line(&shown(Path::new(OsStr::from_bytes(shorter)))),
            tree: tree.to_owned(),
            step,
            has_base: with.contains(name),
        });
    }
    Ok(found)
}

impl Others {
    /// `commits` are the one that this branch started from and the one that the caller named.
    pub(super) fn read(root: &Path, commits: (&str, &str), of_base: Option<&Set>) -> Others {
        let mut others = Others::default();
        if let Err(why) = others.fill(root, commits, of_base) {
            others.taken = Taken::default();
            others.lines = vec![one_line(&format!(
                "what other branches cleared is not known: {why}"
            ))];
        }
        others
    }

    fn fill(
        &mut self,
        root: &Path,
        commits: (&str, &str),
        of_base: Option<&Set>,
    ) -> Result<(), String> {
        let place = git::prefix(root).map_err(|error| error.0)?;
        let mut all = branches(root, commits, &place)?;
        if all.is_empty() {
            return Ok(());
        }
        let Some(base) = of_base else {
            self.lines.push("what other branches cleared is not known, because the findings of the base commit are not known".into());
            return Ok(());
        };
        let more = all.len().saturating_sub(READ);
        all.truncate(READ);
        let read = |branch: &Branch| -> Read {
            Ok(match stored_of(root, &place, &branch.tree) {
                Ok(Stored::Set(set)) => Ok(cleared(base, &set)),
                Ok(none) => Err(why(none, "its last commit")),
                Err(error) => return Err(error.0),
            })
        };
        // More threads than cores cost more memory and no less time.
        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        let part = all.len().div_ceil(workers);
        let sets: Vec<Read> = std::thread::scope(|scope| {
            let started: Vec<_> = all
                .chunks(part)
                .map(|part| scope.spawn(|| part.iter().map(read).collect::<Vec<Read>>()))
                .collect();
            let ended = started.into_iter().map(|one| {
                one.join().unwrap_or_else(|_| {
                    vec![Err("a thread that reads a stored run stopped".into())]
                })
            });
            ended.flatten().collect()
        });
        for (branch, found) in all.into_iter().zip(sets) {
            let Branch {
                name,
                step,
                has_base,
                ..
            } = branch;
            self.lines.push(match found? {
                Ok(found) => {
                    let count = some(self.taken.add(found), "finding");
                    if has_base || count.starts_with("0 ") {
                        format!("cleared on {name}: {count}")
                    } else {
                        format!(
                            "not there on {name}: {count}. That branch started before {}, so it can also be newer than the branch",
                            short(commits.0)
                        )
                    }
                }
                Err(why) => format!("not known on {name}: {why}. Next step: {step}"),
            });
        }
        if more > 0 {
            let (branches, are) = if more == 1 {
                ("branch", "is")
            } else {
                ("branches", "are")
            };
            self.lines.push(format!(
                "{more} older {branches} {are} not read, because {READ} is the limit"
            ));
        }
        Ok(())
    }

    /// The lines of the branches, and each rule that has fewer free findings than must go.
    pub(super) fn told(&self, now: &Set, estimate: &Estimate) -> Vec<String> {
        let mut lines = self.lines.clone();
        let held = now.counts();
        for (rule, taken) in self.taken.counts(now) {
            let must = estimate.rows.get(rule).map_or(0, must_go);
            let free = held.get(rule).copied().unwrap_or(0).saturating_sub(taken);
            if taken > 0 && free < must {
                let are = if free == 1 { "is" } else { "are" };
                lines.push(format!(
                    "{}: {} {are} free, and {must} must go. Clear a taken one only after its branch is in the base or given up",
                    one_line(rule),
                    some(free, "finding")
                ));
            }
        }
        lines
    }

    pub(super) fn head(&self, now: &Set) -> String {
        match self.taken.counts(now).values().sum::<u64>() {
            0 => format!("{LIST}:"),
            taken => format!(
                "{LIST} and the taken ones after the free ones. {taken} of {} {} taken:",
                now.total(),
                if taken == 1 { "is" } else { "are" }
            ),
        }
    }
}
