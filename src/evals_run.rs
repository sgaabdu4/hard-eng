use crate::evals::{self, Eval, Fault, Marks, Measured, Record, Side, Verdict, Word};
use crate::git::{self, GitError, shell_word};
use crate::work::{CheckError, io};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const EVAL: &str = "hard-eng-eval.json";
const RECORD: &str = "hard-eng-eval-record.json";

/// If this program wrote the file, with the marks of a run.
pub(crate) fn is_record(path: &str) -> bool {
    path.rsplit('/').next() == Some(RECORD)
}
const SHORT: usize = 32;
const AGAIN: &str = "Next step: repair it and run the same command again.";

fn record_of(place: &str) -> String {
    let folder = place.strip_suffix(EVAL).unwrap_or_default();
    format!("{folder}{RECORD}")
}

fn is_eval(path: &str) -> bool {
    path.rsplit('/').next() == Some(EVAL)
}

/// An eval, and its record when that can be read.
struct Found {
    place: String,
    eval: Eval,
    record: Result<Option<Record>, String>,
}

impl Found {
    fn side(&self) -> Side<'_> {
        Side {
            place: &self.place,
            eval: &self.eval,
            record: self.record.as_ref().ok().and_then(Option::as_ref),
        }
    }

    fn is_touched(&self, changed: &BTreeSet<String>) -> bool {
        changed.contains(&self.place)
            || changed.contains(&record_of(&self.place))
            || self.eval.files.iter().any(|file| changed.contains(file))
    }
}

/// The evals that `read` gives, by feature. `None` as the text means that no such file is there.
fn find(
    places: impl Iterator<Item = String>,
    read: impl Fn(&str) -> Result<Option<Vec<u8>>, CheckError>,
    faults: &mut Vec<Fault>,
) -> Result<BTreeMap<String, Found>, CheckError> {
    let mut found: BTreeMap<String, Found> = BTreeMap::new();
    let mut unread = |why: String| {
        faults.push(Fault {
            word: Word::Unreadable,
            why: format!("{why}. {AGAIN}"),
        });
    };
    for place in places {
        let Some(text) = read(&place)? else { continue };
        let eval = match Eval::read(&text) {
            Ok(eval) => eval,
            Err(why) => {
                unread(format!("{place} cannot be used: {why}"));
                continue;
            }
        };
        if eval.files.contains(&record_of(&place)) {
            unread(format!(
                "{place} cannot be used: its files hold its own record, which each run writes again"
            ));
            continue;
        }
        if let Some(other) = found.get(&eval.feature) {
            unread(format!(
                "the feature {} has two evals, {} and {place}",
                eval.feature, other.place
            ));
            continue;
        }
        let record = read(&record_of(&place))?;
        let record = record.map(|text| Record::read(&text)).transpose();
        let feature = eval.feature.clone();
        let own = Found {
            place,
            eval,
            record,
        };
        found.insert(feature, own);
    }
    Ok(found)
}

pub(crate) struct Judged {
    pub(crate) faults: Vec<Fault>,
    pub(crate) lines: Vec<String>,
}

/// Judges each feature that the change from `start` to `head` touches. It reads Git only.
pub(crate) fn judge(root: &Path, start: &str, head: &str) -> Result<Judged, CheckError> {
    let prefix = git::plain_path(git::prefix(root)?.as_bytes());
    let changed: BTreeSet<String> = git::paths_between(root, start, head)?
        .iter()
        .filter_map(|path| path.strip_prefix(&prefix).map(str::to_owned))
        .collect();
    let blobs = git::blobs_at(root, head)?;
    let mut faults = Vec::new();
    let at_head = |path: &str| match blobs.get(path) {
        Some(blob) => Ok(Some(git::blob(root, blob)?)),
        None => Ok(None),
    };
    let places = blobs.keys().filter(|path| is_eval(path)).cloned();
    let now = find(places, at_head, &mut faults)?;
    let at_start = |path: &str| {
        if !changed.contains(path) {
            return at_head(path);
        }
        let name = git::name_of(path).unwrap_or_default();
        Ok(git::file_at(root, start, &name)?)
    };
    let gone = changed.iter().filter(|path| is_eval(path));
    let places: BTreeSet<String> = blobs
        .keys()
        .filter(|path| is_eval(path))
        .chain(gone)
        .cloned()
        .collect();
    // What the base holds was judged when it landed.
    let before = find(places.into_iter(), at_start, &mut Vec::new())?;

    let mut lines = Vec::new();
    for (feature, own) in &now {
        let base = before.get(feature);
        if !own.is_touched(&changed) && !base.is_some_and(|base| base.is_touched(&changed)) {
            continue;
        }
        let unread = |why: String| Fault {
            word: Word::Unreadable,
            why: format!("{why}. {AGAIN}"),
        };
        if let Err(why) = &own.record {
            let place = record_of(&own.place);
            faults.push(unread(format!(
                "{place} cannot be used: {why}. The program writes this file"
            )));
            continue;
        }
        let on = match own.eval.on(|file| blobs.get(file)) {
            Ok(on) => on,
            Err(why) => {
                faults.push(unread(format!("{} cannot be used: {why}", own.place)));
                continue;
            }
        };
        let base = base.map(Found::side);
        let Verdict {
            faults: own_faults,
            notes,
        } = evals::judge(&own.side(), &on, base.as_ref());
        faults.extend(own_faults);
        if !notes.is_empty() {
            lines.push(format!("{feature}: {}", notes.join("; ")));
        }
    }
    let mut was = None;
    for (feature, old) in &before {
        // An unread eval at the same place may be this one, and it is refused already.
        let is_unread =
            blobs.contains_key(&old.place) && !now.values().any(|own| own.place == old.place);
        if now.contains_key(feature) || is_unread {
            continue;
        }
        let is_shared = |file: &String| {
            let lists = |found: &Found| found.eval.files.contains(file);
            let mut others = now.iter().filter(|(_, own)| lists(own));
            others.any(|(name, _)| before.get(name).is_some_and(lists))
        };
        lines.push(format!(
            "{feature}: its eval {} is gone, with the floors {}",
            old.place,
            old.eval.floors_told()
        ));
        let mut left = Vec::new();
        for file in old.eval.files.iter().filter(|file| !is_shared(file)) {
            if blobs.contains_key(file) {
                left.push(file.as_str());
                continue;
            }
            let was = match &was {
                Some(was) => was,
                None => was.insert(git::blobs_at(root, start)?),
            };
            let Some(blob) = was.get(file) else { continue };
            // Many files hold nothing or only `[]`, so that text shows no move.
            if git::blob(root, blob)?.len() < SHORT {
                continue;
            }
            let mut moved = blobs.iter().filter(|(path, own)| {
                *own == blob && changed.contains(*path) && was.get(*path) != Some(blob)
            });
            left.extend(moved.next().map(|(path, _)| path.as_str()));
        }
        if !left.is_empty() {
            faults.push(Fault {
                word: Word::Missing,
                why: format!(
                    "the eval of the feature {feature} is gone, and its files are still there: {}. Next step: put the eval back with this feature name, or remove the feature with it.",
                    left.join(", ")
                ),
            });
        }
    }
    Ok(Judged { faults, lines })
}

/// Each file that an eval at `head` lists, from the top of the repository, with the name of the feature.
pub(crate) fn listed(root: &Path, head: &str) -> Result<BTreeMap<String, String>, GitError> {
    let prefix = git::plain_path(git::prefix(root)?.as_bytes());
    let blobs = git::blobs_at(root, head)?;
    let mut files = BTreeMap::new();
    for (_, blob) in blobs.iter().filter(|(path, _)| is_eval(path)) {
        if let Ok(eval) = Eval::read(&git::blob(root, blob)?) {
            for file in eval.files {
                files.insert(format!("{prefix}{file}"), eval.feature.clone());
            }
        }
    }
    Ok(files)
}

enum Asked<'a> {
    Digest(&'a str),
    Take(&'a str, &'a str),
    Judge(&'a str),
}

fn parse<'a>(words: &[&'a str]) -> Option<(PathBuf, Asked<'a>)> {
    let (mut root, mut base, mut feature, mut marks) = (None, None, None, None);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--feature" => &mut feature,
            "--marks" => &mut marks,
            _ => return None,
        };
        if slot.replace(*rest.next()?).is_some() {
            return None;
        }
    }
    let asked = match (base, feature, marks) {
        (Some(base), None, None) => Asked::Judge(base),
        (None, Some(feature), None) => Asked::Digest(feature),
        (None, Some(feature), Some(marks)) => Asked::Take(feature, marks),
        _ => return None,
    };
    Some((PathBuf::from(root.unwrap_or(".")), asked))
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let Some((root, asked)) = parse(words) else {
        eprintln!("usage: hard-eng {}", crate::cli::usage_of("eval"));
        return ExitCode::from(2);
    };
    let done = root
        .canonicalize()
        .map_err(io)
        .and_then(|root| match asked {
            Asked::Judge(base) => against(&root, base),
            Asked::Digest(feature) => digest(&root, feature),
            Asked::Take(feature, marks) => take(&root, feature, Path::new(marks)),
        });
    match done {
        Ok(lines) => {
            println!("{}", lines.join("\n"));
            ExitCode::SUCCESS
        }
        Err(CheckError(why)) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn against(root: &Path, base: &str) -> Result<Vec<String>, CheckError> {
    let head = git::resolve(root, "HEAD")?;
    let base = git::resolve(root, base)?;
    let start = git::merge_base(root, &base, &head).map_err(|_| {
        CheckError(
            "hard-eng eval: HEAD and the base have no single common commit. Next step: rebase on the base branch, then run the same command again.".into(),
        )
    })?;
    let judged = judge(root, &start, &head)?;
    let mut lines: Vec<String> = judged
        .lines
        .iter()
        .map(|line| format!("hard-eng eval: {line}"))
        .collect();
    if !judged.faults.is_empty() {
        lines.extend(judged.faults.iter().map(ToString::to_string));
        return Err(CheckError(lines.join("\n")));
    }
    if lines.is_empty() {
        lines.push(format!(
            "hard-eng eval: the change from {start} to {head} touches no feature with an eval"
        ));
    }
    Ok(lines)
}

/// The feature in the working tree, with what a run would measure now.
fn here(root: &Path, feature: &str) -> Result<(Found, Measured), CheckError> {
    let places = git::tree_files(root, "")?;
    let places = places.into_iter().filter(|path| is_eval(path));
    let read = |name: &str| Ok(git::read_project_file(root, name));
    let mut faults = Vec::new();
    let mut found = find(places, read, &mut faults)?;
    let Some(own) = found.remove(feature) else {
        let mut lines: Vec<String> = faults.iter().map(ToString::to_string).collect();
        lines.push(format!(
            "hard-eng eval: no {EVAL} of this project has the feature {feature:?}. Next step: write one, or use one of these: {}.",
            found.into_keys().collect::<Vec<_>>().join(", ")
        ));
        return Err(CheckError(lines.join("\n")));
    };
    let is_there =
        |file: &&String| git::name_of(file).is_some_and(|name| git::is_project_file(root, &name));
    let files = own.eval.files.iter().filter(is_there);
    let names: Vec<String> = files.filter_map(|file| git::name_of(file)).collect();
    let blobs = git::blobs_here(root, &names)?;
    let on = own
        .eval
        .on(|file| git::name_of(file).and_then(|name| blobs.get(&name)));
    let on = on.map_err(|why| {
        CheckError(format!(
            "hard-eng eval: {} cannot be used: {why}. {AGAIN}",
            own.place
        ))
    })?;
    Ok((own, on))
}

fn failed(why: String) -> CheckError {
    CheckError(format!("hard-eng eval: {why}. {AGAIN}"))
}

fn digest(root: &Path, feature: &str) -> Result<Vec<String>, CheckError> {
    let (own, on) = here(root, feature)?;
    Ok(vec![
        format!(
            "hard-eng eval: {feature} has the digest {}",
            on.digest().map_err(failed)?
        ),
        format!(
            "Next step: run the scorer of the project (`{}`), at least 3 runs of all cases. It writes {{\"digest\": <this digest>, \"cases\": {{<name>: {{\"of\": <checks>, \"runs\": [<checks passed in each run>]}}}}, \"measured\": {{<floor>: <whole number>}}}} to a file. Then run `{} {feature} --marks <that file> --root {}` and commit {}.",
            own.eval.score,
            evals::MEASURE,
            shell_word(root),
            record_of(&own.place)
        ),
    ])
}

fn take(root: &Path, feature: &str, marks: &Path) -> Result<Vec<String>, CheckError> {
    let (own, on) = here(root, feature)?;
    let text =
        fs::read(marks).map_err(|error| failed(format!("the marks cannot be read: {error}")))?;
    let digest = on.digest().map_err(failed)?;
    let marks = Marks::read(&text, &digest).map_err(failed)?;
    if let Some(name) = marks.lacks(&own.eval) {
        return Err(failed(format!(
            "the marks do not say what {name} was, and it has a floor"
        )));
    }
    let record = Record::of(marks, on).map_err(|why| failed(format!("the marks: {why}")))?;
    let place = record_of(&own.place);
    fs::write(root.join(&place), record.text().map_err(failed)?)
        .map_err(|error| failed(format!("{place} cannot be written: {error}")))?;
    Ok(vec![format!(
        "hard-eng eval: {feature}: {}. Next step: commit {place}, then run `hard-eng eval --base <commit>`.",
        record.told()
    )])
}
