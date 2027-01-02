use crate::check::{self, Options};
use crate::docs::Project;
use crate::git::{self, TreeHasher};
use crate::old::{self, Found, Place, Set};
use crate::own_rules;
use crate::project::Project as Settings;
use crate::reformatted::Reformatted;
use crate::report::{Location, Outcome};
use crate::supply::SecretScanner;
use crate::tools::Proof;
use crate::unread::Unread;
use crate::work::{self, CheckError, RunLedger, Summary, io};
use crate::{jobs, missing, origin};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const REPORT: &str = "whole.json";

/// What a job answered, or why there is no answer.
struct Seen {
    findings: Vec<String>,
    counts: BTreeMap<String, u64>,
    stopped: Vec<String>,
    /// The settings of a package are refused, so js-types did not judge all of it.
    has_refused_types: bool,
    places: Vec<(String, Option<Place>, u64)>,
}

/// Every file counts as new against the empty tree, so each finding is told and none is old.
pub(crate) fn run(options: &Options) -> Result<Summary, CheckError> {
    judge(options, false)
}

/// The command `whole` also searches the Git history, which the runs inside `check` do not.
pub(crate) fn command(options: &Options) -> Result<Summary, CheckError> {
    judge(options, true)
}

fn judge(options: &Options, has_history: bool) -> Result<Summary, CheckError> {
    let root = options.root.canonicalize().map_err(io)?;
    refuse_records(&root, options)?;
    // The findings would be fewer than those of the whole history, and be kept as all of them.
    if git::is_shallow(&root) {
        return Err(CheckError(
            "the history of this clone is cut off, so a document that names a file which an older commit removed would not be found. Next step: run `git fetch --unshallow`, then the same command again.".into(),
        ));
    }
    if !git::has_commit(&root)? {
        return Err(CheckError(
            "this repository has no commit yet. Next step: commit your files, then run the same command again.".into(),
        ));
    }
    let base = git::compared(&root, &options.base)?.from;
    let changes = git::changes(&root, &base)?;
    let tree = TreeHasher::new(&root).hash()?;
    let dir = work::absolute(&options.records)?.join(&tree);
    let mut ledger = RunLedger::default();
    // In CI no stored result is used.
    let ci = std::env::var_os("CI");
    let ran = check::run_checks(options, origin::current()?, ci, &mut ledger);
    let mut seen = Seen {
        findings: Vec::new(),
        counts: BTreeMap::new(),
        stopped: Vec::new(),
        has_refused_types: false,
        places: Vec::new(),
    };
    match ran {
        Err(error) => seen.stopped.push(error.to_string()),
        Ok(told) => {
            let is_owed = |line: &&String| {
                ledger
                    .not_run
                    .iter()
                    .any(|job| line.starts_with(&format!("{job}: not run, ")))
            };
            seen.stopped
                .extend(told.lines.iter().filter(is_owed).cloned());
            let is_clean = ledger
                .outcomes
                .iter()
                .all(|(_, told)| *told == Outcome::Pass);
            if !told.passed && is_clean && seen.stopped.is_empty() {
                seen.stopped.extend(told.lines.into_iter().take(1));
            } else if !told.passed {
                seen.stopped
                    .extend(told.lines.iter().find_map(|line| cut(line)));
            }
        }
    }
    fs::create_dir_all(&dir).map_err(io)?;
    let has_rules = ledger
        .outcomes
        .iter()
        .any(|(job, _)| *job == jobs::OWN_RULES);
    let listed: BTreeSet<String> = git::tree_paths(&root, ".")?.into_iter().collect();
    let removed: Vec<String> = git::removed_ever(&root)?.into_iter().collect();
    let project = Project {
        root: &root,
        changes: &changes,
        listed: &listed,
        // A document can still name a file that an older commit removed.
        base_files: &removed,
    };
    if own_rules::reads(&project) && !has_rules {
        let reformatted = Reformatted::new(&root, &base, &options.tools.bun);
        match rules_alone(project, &dir, &reformatted, &base, &tree) {
            Ok(outcome) => ledger.outcomes.push((jobs::OWN_RULES, outcome)),
            Err(error) => seen.stopped.push(format!("{}: {error}", jobs::OWN_RULES)),
        }
    }
    let lacks = missing::job(&root, &changes);
    ledger.outcomes.push((missing::JOB, lacks));
    let parts = parts(&dir)?;
    for (job, outcome) in &ledger.outcomes {
        seen.add(job, outcome, &dir, &parts);
    }
    let set = Set::of(&root, std::mem::take(&mut seen.places));
    // After the set, because a secret is never old.
    let mut unsearched = None;
    if has_history {
        match history(&root, &ledger).unwrap_or_else(|error| Err(error.to_string())) {
            Ok(Outcome::Findings { locations, .. }) => seen.in_history(&locations),
            Ok(Outcome::Pass) => {}
            Ok(Outcome::Invalid(why)) | Err(why) => unsearched = Some(why),
        }
    }
    if let Some(file) = git::first_change(&root, &tree, &TreeHasher::new(&root).hash()?) {
        let file = crate::plain::one_line(&file);
        seen.stopped
            .push(format!("a file changed during the run: {file}"));
    }
    let judged: Vec<&str> = ledger.outcomes.iter().map(|(job, _)| *job).collect();
    let files = u64::try_from(changes.len()).unwrap_or(u64::MAX);
    let unread = Unread::of(&root, &base, &changes, &ledger.outcomes)?;
    let found = match seen.stopped.len() {
        0 => Found::All(&set),
        1 if seen.has_refused_types => Found::AllButTypes(&set),
        _ => Found::Part,
    };
    // After `found`: the findings of the files are stored all the same, and the run still fails.
    let unsearched = unsearched.map(|why| format!("the Git history is not searched: {why}"));
    seen.stopped.extend(unsearched);
    let owed = old::after_whole(&root, &tree, &found);
    let mut summary = seen.summary(&dir, files, &judged, &unread)?;
    let last = summary.lines.len().saturating_sub(1);
    summary.lines.splice(last..last, owed);
    Ok(summary)
}

fn history(root: &Path, ledger: &RunLedger) -> Result<Result<Outcome, String>, CheckError> {
    // Only a file in which the scan of the files named a key holds one. The scan leaves out keys of some paths, such
    // as test files, so a key that moved there is still told by its commit.
    let now: Vec<String> = ledger
        .outcomes
        .iter()
        .filter(|(job, _)| *job == jobs::SECRETS)
        .filter_map(|(_, outcome)| match outcome {
            Outcome::Findings { locations, .. } => Some(locations),
            _ => None,
        })
        .flatten()
        .map(|place| place.file.clone())
        .collect();
    let revoked = match Settings::optional(root) {
        Ok(project) => project.map(|project| project.revoked_keys),
        Err(error) => return Ok(Err(error.to_string())),
    };
    Ok(match SecretScanner::find(false, Proof::Content)? {
        Ok(scanner) => Ok(scanner.history(root, &now, &revoked.unwrap_or_default())?),
        Err(owed) => Err(format!("{}. Next step: {}", owed.said, owed.command)),
    })
}

/// Why the jobs ended before their end, or why their results do not count. A run with findings tells it in one of its lines.
fn cut(line: &str) -> Option<String> {
    if line.contains(crate::written::STOPPED) {
        return Some(line.to_owned());
    }
    ["Digest refused (", "Settings refused ("]
        .iter()
        .find_map(|words| {
            Some(format!(
                "{words}{}",
                line.split_once(&format!(". {words}"))?.1
            ))
        })
}

/// The types job names a package that it did not judge as a finding with no line.
fn refused(count: usize, locations: &[Location]) -> Option<String> {
    let first = locations.iter().find(|place| place.line.is_none());
    let named = first.map(|place| {
        let rule = place.rule.as_deref().unwrap_or_default();
        format!("{}: {rule}", place.file)
    });
    let unplaced = || (count > locations.len()).then(|| "a finding with no place".to_owned());
    let first = named.or_else(unplaced)?;
    Some(format!(
        "{}: a part of the project is not judged, the first is {first}",
        jobs::TYPES
    ))
}

/// Such records are files of the project, so each run would judge its own and stop.
fn refuse_records(root: &Path, options: &Options) -> Result<(), CheckError> {
    let folder = work::absolute(&options.records)?;
    let inside = work::absolute(&options.root)?;
    let within = folder
        .strip_prefix(root)
        .or_else(|_| folder.strip_prefix(&inside));
    if let Ok(within) = within
        && !git::is_ignored(root, within)?
    {
        return Err(CheckError(format!(
            "the records folder {} is in the project, and Git does not ignore it. Next step: name a folder outside the project with --records, or add this one to .gitignore.",
            git::shown(within)
        )));
    }
    Ok(())
}

/// The rules need no package and no tool, so they also judge a project that the other jobs refuse.
fn rules_alone(
    project: Project<'_>,
    dir: &Path,
    reformatted: &Reformatted<'_>,
    base: &str,
    tree: &str,
) -> Result<Outcome, CheckError> {
    let (added, texts) = git::added_lines_keeping(
        project.root,
        base,
        project.changes,
        |path| own_rules::keeps(project.root, path),
        |path| own_rules::keeps(project.root, path),
    )?;
    let (job, _) = own_rules::job(own_rules::Run {
        root: project.root,
        dir,
        base,
        tree,
        changes: project.changes,
        listed: project.listed,
        base_files: project.base_files,
        added: &added,
        reformatted,
        texts,
    })?;
    Ok(job.outcome)
}

type Parts = BTreeMap<(String, Option<u32>, Option<String>), u64>;

fn key(place: &Location) -> (String, Option<u32>, Option<String>) {
    (place.file.clone(), place.line, place.rule.clone())
}

/// The findings of the job own-rules that stand for more than one part of their line.
fn parts(dir: &Path) -> Result<Parts, CheckError> {
    let body = rules_said(dir)?;
    let all = body.get("findings").and_then(Value::as_array);
    let counted = all.into_iter().flatten().filter_map(|found| {
        let word = |name: &str| Some(found.get(name)?.as_str()?.to_owned());
        let line = u32::try_from(found.get("line")?.as_u64()?).ok()?;
        let count = found.get(own_rules::PARTS)?.as_u64()?;
        Some(((word("file")?, Some(line), Some(word("rule")?)), count))
    });
    Ok(counted.collect())
}

fn rules_said(dir: &Path) -> Result<Value, CheckError> {
    let Ok(bytes) = fs::read(dir.join(own_rules::EVIDENCE)) else {
        return Ok(Value::Null);
    };
    serde_json::from_slice(&bytes)
        .map_err(|error| CheckError(format!("{}: {error}", own_rules::EVIDENCE)))
}

impl Seen {
    fn add(&mut self, job: &str, outcome: &Outcome, dir: &Path, parts: &Parts) {
        match outcome {
            Outcome::Pass => {}
            Outcome::Invalid(why) => self
                .stopped
                .push(format!("{job}: the result cannot be trusted: {why}")),
            Outcome::Findings { count, locations } => {
                if job == jobs::TYPES {
                    let refused = refused(*count, locations);
                    self.has_refused_types |= refused.is_some();
                    self.stopped.extend(refused);
                }
                for place in locations {
                    let of_rules = (job == jobs::OWN_RULES).then_some(parts);
                    let count = of_rules.and_then(|parts| parts.get(&key(place)).copied());
                    self.found(job, place, count.unwrap_or(1));
                }
                let more = u64::try_from(count.saturating_sub(locations.len())).unwrap_or(u64::MAX);
                if more > 0 {
                    *self.counts.entry(job.to_owned()).or_default() += more;
                    self.places.push((job.to_owned(), None, more));
                    self.findings.push(format!(
                        "{job}: {} with no place, see {}",
                        some(more, "finding"),
                        git::shown(dir)
                    ));
                }
            }
        }
    }

    /// Each rule here names its commit, so they are counted together.
    fn in_history(&mut self, locations: &[Location]) {
        for place in locations {
            let rule = place.rule.as_deref().unwrap_or_default();
            let line = place.line.unwrap_or(1);
            let job = jobs::SECRETS;
            self.findings
                .push(format!("{}:{line} {job} {rule}", place.file));
            *self
                .counts
                .entry(format!("{job} in the Git history"))
                .or_default() += 1;
        }
    }

    fn found(&mut self, job: &str, place: &Location, count: u64) {
        let rule = place
            .rule
            .as_ref()
            .map_or_else(|| job.to_owned(), |rule| format!("{job} {rule}"));
        let at = place.line.map_or_else(
            || place.file.clone(),
            |line| format!("{}:{line}", place.file),
        );
        let times = if count > 1 {
            format!(" ({count} parts of the line)")
        } else {
            String::new()
        };
        self.findings.push(format!("{at} {rule}{times}"));
        let at = Place {
            file: place.file.clone(),
            line: place.line,
        };
        self.places.push((rule.clone(), Some(at), count));
        *self.counts.entry(rule).or_default() += count;
    }

    fn summary(
        self,
        dir: &Path,
        files: u64,
        judged: &[&str],
        unread: &Unread,
    ) -> Result<Summary, CheckError> {
        let NotJudged {
            mut notes,
            files: mut in_part,
            rules,
        } = not_judged(dir)?;
        notes.extend(unread.notes());
        in_part.extend(unread.in_part.values().flatten().cloned());
        let count = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
        let (parts, none) = (count(in_part.len()), count(unread.by_no_job.len()));
        let secret = count(unread.by_secrets_only.len());
        let full = files.saturating_sub(parts + secret + none);
        let report = dir.join(REPORT);
        let body = json!({
            "files": files,
            "jobs": judged,
            "counts": self.counts,
            "findings": self.findings,
            "stopped": self.stopped,
            "not_judged": notes,
            "files_judged_in_full": full,
            "files_not_judged_in_full": parts,
            "files_in_part": in_part,
            "files_read_only_by_the_secret_scan": unread.by_secrets_only,
            "files_read_by_no_job": unread.by_no_job,
            "rules_not_judged": rules,
        });
        fs::write(&report, body.to_string()).map_err(io)?;
        let total: u64 = self.counts.values().sum();
        let mut lines = self.findings;
        lines.extend(
            self.counts
                .iter()
                .map(|(rule, count)| format!("count: {count} {rule}")),
        );
        lines.extend(notes.iter().map(|note| format!("not judged: {note}")));
        lines.extend(self.stopped.iter().map(|why| format!("stopped: {why}")));
        let names = if judged.is_empty() {
            "none".to_owned()
        } else {
            judged.join(", ")
        };
        let cut = if self.stopped.is_empty() {
            ""
        } else {
            " The check is not complete, see each line with \"stopped\"."
        };
        lines.push(format!(
            "hard-eng whole: {}. {}: {full} judged in full, {parts} in part, {secret} read only by the secret scan, {none} read by no job. {} not judged. Jobs that ran: {names}.{cut} Tests and coverage are not part of this command. Report: {}",
            some(total, "finding"),
            some(files, "file"),
            some(rules, "rule"),
            git::shown(&report)
        ));
        Ok(Summary {
            passed: total == 0 && self.stopped.is_empty(),
            lines,
        })
    }
}

pub(crate) fn some(count: impl TryInto<u64>, one: &str) -> String {
    let count = count.try_into().unwrap_or(u64::MAX);
    let end = if count == 1 { "" } else { "s" };
    format!("{count} {one}{end}")
}

/// The files and the rules that the job own-rules names as not judged in full.
#[derive(Default)]
struct NotJudged {
    notes: Vec<String>,
    files: BTreeSet<String>,
    rules: u64,
}

fn not_judged(dir: &Path) -> Result<NotJudged, CheckError> {
    let body = rules_said(dir)?;
    let each = |name: &str| {
        body.get(name)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    };
    let word = |of: &Value, name: &str| Some(of.get(name)?.as_str()?.to_owned());
    let rules: Vec<String> = each("rules_not_read")
        .filter_map(|rule| {
            Some(format!(
                "rule {}: {}",
                word(rule, "rule")?,
                word(rule, "why")?
            ))
        })
        .collect();
    let files: BTreeSet<String> = each("not_judged")
        .chain(each("unread"))
        .filter_map(|place| word(place, "file"))
        .collect();
    let count = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
    let noted = each("notes").filter_map(Value::as_str).map(str::to_owned);
    Ok(NotJudged {
        files,
        rules: count(rules.len()),
        notes: noted.chain(rules).collect(),
    })
}
