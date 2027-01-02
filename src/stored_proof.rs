use crate::blocked_write::shelf;
use crate::criteria::Moment;
use crate::forms;
use crate::git::{self, DetachedCheckout, TreeHasher, shell_word};
use crate::named_commits;
use crate::plan_owed;
use crate::plan_run::{self, Here};
use crate::prepared::Copied;
use crate::read_already;
use crate::regression_run;
use crate::service;
use crate::store::Store;
use crate::test_calls::is_test_file;
use crate::test_calls::{self, Calls};
use crate::work::{CheckError, Summary, TempFolder, Tool};
use nix::unistd::{AccessFlags, access};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const NO_RUN: &str = "a regression row needs a run";
const STOPPED: &str = "hard-eng plan: stopped, so nothing is verified.";

pub(crate) enum Fault {
    /// A run that proves a row is not stored.
    NotRun,
    Fails(String),
    /// The change takes away a test that a landed row still names.
    TestGone(String),
    /// A service row has no run that counts.
    Service(service::Owed),
}

/// The record that every row of one criteria file holds, for the files of one commit and the commit that it is
/// compared with. The history between them is in the lines: a branch that is squashed keeps its proof.
#[derive(PartialEq)]
struct Proof {
    place: PathBuf,
    key: Value,
}

impl Proof {
    fn of(root: &Path, base: &str, head: &str, file: &str) -> Result<Proof, CheckError> {
        let (base, head) = (git::resolve(root, base)?, git::resolve(root, head)?);
        let text = git::file_at(root, &head, &git::name_of(file).unwrap_or_default())?;
        let text = text.and_then(|text| String::from_utf8(text).ok());
        let at = (git::prefix(root)?, git::tree_of(root, &head)?);
        Proof::of_commits(root, (base, head), at, file, &text.unwrap_or_default())
    }

    /// `text`: the criteria file at `head`. `project` and `tree`: the folder of the project and the tree of `head`.
    fn of_commits(
        root: &Path,
        (base, head): (String, String),
        (project, tree): (String, String),
        file: &str,
        text: &str,
    ) -> Result<Proof, CheckError> {
        let named = named_commits::read(root, &base, &head, file, text);
        let key = serde_json::json!({
            "format": 6,
            "program": env!("PROGRAM_BUILD"),
            "project": project,
            "file": file,
            "base": base,
            "tree": tree,
            // The files stay the same when a commit that the file names goes or lands.
            "commits": [named.lost, named.own],
        });
        let place = shelf::place(root, "proofs", &key.to_string()).map_err(CheckError)?;
        Ok(Proof { place, key })
    }

    /// The lines of the run that proved it, while a run would get the same copies of ignored files.
    /// A pass that a failed run cannot take away counts for nothing.
    fn stored(&self, root: &Path) -> Option<Vec<String>> {
        if !self.can_be_taken_away() {
            return None;
        }
        let mut record: Value = serde_json::from_slice(&fs::read(&self.place).ok()?).ok()?;
        if record["key"] != self.key {
            return None;
        }
        let copied: Copied = serde_json::from_value(record["copied"].take()).ok()?;
        if !copied.is_current(root) {
            return None;
        }
        serde_json::from_value(record["lines"].take()).ok()
    }

    fn can_be_taken_away(&self) -> bool {
        let folder = self.place.parent().unwrap_or(&self.place);
        [folder, &self.place]
            .iter()
            .any(|place| access(*place, AccessFlags::W_OK).is_ok())
    }

    fn take_away(&self) -> std::io::Result<()> {
        match fs::remove_file(&self.place) {
            // A read-only disk refuses also to remove a file that is not there.
            Err(_) if fs::symlink_metadata(&self.place).is_ok() => {
                fs::OpenOptions::new()
                    .write(true)
                    .truncate(true)
                    .open(&self.place)?;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn keep(&self, lines: &[String], copied: &Copied) -> std::io::Result<()> {
        let record = serde_json::json!({ "key": self.key, "lines": lines, "copied": copied });
        Store::save_stats(&self.place, record.to_string().as_bytes())
    }
}

/// Whether a passed run of `hard-eng plan` is stored for these commits and this text of the file.
pub(crate) fn is_stored(
    root: &Path,
    (base, head, tree): (&str, &str, &str),
    file: &str,
    text: &str,
) -> Result<bool, CheckError> {
    let commits = (base.to_owned(), head.to_owned());
    let at = (read_already::folder(root)?, tree.to_owned());
    Ok(Proof::of_commits(root, commits, at, file, text)?
        .stored(root)
        .is_some())
}

/// The files of the project are the ones of HEAD, so what is stored for HEAD speaks of them.
fn is_at_head(root: &Path) -> bool {
    let tree = git::tree_of(root, "HEAD");
    git::refuse_hidden(root).is_ok()
        && tree.is_ok_and(|tree| TreeHasher::new(root).hash().is_ok_and(|now| now == tree))
}

/// `hard-eng plan`, which keeps the result of `--moment verify` for the next run and for the merge decision.
pub(crate) fn command(words: &[&str], bun: impl FnOnce() -> Result<Tool, String>) -> ExitCode {
    let config = match plan_run::parse(words) {
        Ok(config) => config,
        Err(problem) => return plan_run::wrong_words("plan", &problem),
    };
    if config.moment == Moment::Plan {
        return plan_run::tell(&plan_run::run(&config, bun), STOPPED);
    }
    let proof = || Proof::of(&config.root, &config.base, "HEAD", &config.file).ok();
    let before = proof();
    if let Some(mut lines) = before.as_ref().and_then(|proof| proof.stored(&config.root))
        && is_at_head(&config.root)
        && service::all_held(&config.root, &config.base, &config.file)
    {
        lines.push("This is the stored result; no test ran.".into());
        let stored = Summary {
            passed: true,
            lines,
        };
        return plan_run::tell(&Ok(stored), STOPPED);
    }
    let told = plan_run::run_and_name_copies(&config, bun);
    if let Some(proof) = proof() {
        match &told {
            Ok((summary, copied)) if summary.passed => {
                if before.as_ref() == Some(&proof)
                    && let Err(error) = proof.keep(&summary.lines, copied)
                {
                    eprintln!(
                        "hard-eng plan: the result is not stored, so hard-eng decide does not see it: {error}. Next step: make the data folder writable, then run the same command again."
                    );
                }
            }
            _ => {
                if let Err(error) = proof.take_away() {
                    eprintln!(
                        "hard-eng plan: the earlier pass of these files cannot be removed: {error}. It counts for nothing while the data folder is read-only. Next step: make the data folder writable, then run the same command again."
                    );
                }
            }
        }
    }
    plan_run::tell(&told.map(|(summary, _)| summary), STOPPED)
}

pub(crate) fn is_criteria(file: &str, body: &[u8]) -> bool {
    let has = |value: Value| value["criteria"].is_array() && !value["schema_version"].is_null();
    file.rsplit('/').next() == Some("criteria.json") || serde_json::from_slice(body).is_ok_and(has)
}

/// The rows that a passed plan run tells as not run.
fn unrun(file: &str, lines: &[String]) -> impl Iterator<Item = String> {
    lines
        .iter()
        .filter_map(|line| line.split_once(": not "))
        .filter(|(_, why)| why.starts_with("run: ") || why.starts_with("read and not run"))
        .map(move |(row, _)| format!("{row} of {file}"))
}

/// Each criteria file that the change from `start` to `head` adds or edits, with the reason why it is not proved.
/// No test starts here.
pub(crate) fn judge(
    root: &Path,
    base: &str,
    start: &str,
    head: &str,
    not_run: &mut Vec<String>,
) -> Result<Vec<(String, Option<Fault>)>, CheckError> {
    judge_in(root, None, None, (base, start, head), not_run)
}

/// Runs the regression rows of a request on the host, whose merge button asks only its own runs. The runs of a
/// service row are kept on the machine of the person, so only `decide` asks for them.
pub(crate) fn judge_on_host(
    root: &Path,
    base: &str,
    bun: &Tool,
) -> Result<(bool, Vec<String>), CheckError> {
    let head = git::resolve(root, "HEAD")?;
    let Ok(start) = git::merge_base(root, base, &head) else {
        return Ok((true, Vec::new()));
    };
    let judged = judge_in(
        root,
        None,
        Some(bun),
        (base, &start, &head),
        &mut Vec::new(),
    )?;
    let holds = judged.iter().all(|(_, fault)| fault.is_none());
    let has_service = |file: &str| -> Result<bool, CheckError> {
        let body = git::file_at(root, &head, &git::name_of(file).unwrap_or_default())?;
        Ok(body.is_some_and(|body| std::str::from_utf8(&body).is_ok_and(service::has_rows)))
    };
    let mut lines = Vec::new();
    for (file, fault) in judged {
        let why = match fault {
            None => {
                let but = if has_service(&file)? {
                    ", but its service rows are not judged here: hard-eng decide asks for their runs"
                } else {
                    ""
                };
                lines.push(format!("proof: the criteria file {file} holds{but}"));
                continue;
            }
            Some(Fault::Fails(why) | Fault::TestGone(why)) => why,
            Some(Fault::Service(service::Owed { what, .. })) => what,
            Some(Fault::NotRun) => NO_RUN.into(),
        };
        lines.push(refused(base, &file, &why));
    }
    Ok((holds, lines))
}

fn refused(base: &str, file: &str, why: &str) -> String {
    let why = why.split(". Next step: ").next().unwrap_or_default();
    format!(
        "proof-failed: the criteria file {file} does not hold at the head commit: {why}. Next step: run `{}`, and repair what it prints.",
        words(base, file)
    )
}

/// Each landed criteria file that names a test which the work takes away, also before a commit. The host refuses it
/// too, and no test is needed to know it.
/// Also each changed criteria file whose refusal needs no test run, as the run of the host prints it, once every change is committed.
pub(crate) fn gone_tests(root: &Path, base: &str) -> Result<Vec<String>, CheckError> {
    let Ok(id) = git::resolve(root, base) else {
        return Ok(Vec::new());
    };
    let Some((start, head, is_head, tree)) = plan_owed::before_commit(root, &id)? else {
        return Ok(Vec::new());
    };
    let changed = regression_run::changed(root, &start, &head)?;
    let gone = plans_with_a_gone_test(root, &start, &head, &changed)?;
    let line = |(file, why): (String, String)| {
        format!(
            "proof-failed: the criteria file {file} does not hold: {why}. Next step: name the test that proves the row now in that file, or bring the test back."
        )
    };
    let mut lines: Vec<String> = gone.into_iter().map(line).collect();
    let is_plan = |file: &&String| {
        let name = git::name_of(file).unwrap_or_default();
        file.ends_with(".json") && is_criteria(file, &fs::read(root.join(name)).unwrap_or_default())
    };
    let plans: Vec<&String> = changed.iter().filter(is_plan).collect();
    if is_head && !plans.is_empty() {
        let here = Here::new(root, (&id, &start, &head, &tree), &changed)?;
        for file in plans {
            if let Some(why) = here.fault(file)? {
                lines.push(refused(base, file, &why));
            }
        }
    }
    Ok(lines)
}

/// `place`: a folder of the project whose files are the ones of `head`. Without one a checkout is made.
/// `bun`: runs the rows whose run is not stored. Without it no test starts.
fn judge_in(
    root: &Path,
    place: Option<&Path>,
    bun: Option<&Tool>,
    (base, start, head): (&str, &str, &str),
    not_run: &mut Vec<String>,
) -> Result<Vec<(String, Option<Fault>)>, CheckError> {
    let changed = regression_run::changed(root, start, head)?;
    let mut judged = Vec::new();
    for (file, body) in plans_with_a_gone_test(root, start, head, &changed)? {
        judged.push((file, Some(Fault::TestGone(body))));
    }
    let mut folder = None;
    let inner = |checkout: &DetachedCheckout| -> Result<PathBuf, CheckError> {
        Ok(checkout.path().join(git::prefix(root)?))
    };
    let mut checkout = None;
    for file in changed {
        if !file.ends_with(".json") {
            continue;
        }
        let name = git::name_of(&file).unwrap_or_default();
        let Some(body) = git::file_at(root, head, &name)?.filter(|body| is_criteria(&file, body))
        else {
            continue;
        };
        if let Some(before) = git::file_at(root, start, &name)?
            && says_the_same(&before, &body)
        {
            continue;
        }
        let stored = Proof::of(root, base, head, &file)?.stored(root);
        let is_stored = stored.is_some();
        not_run.extend(unrun(&file, &stored.unwrap_or_default()));
        let has_service = std::str::from_utf8(&body).is_ok_and(service::has_rows);
        if is_stored && !has_service {
            judged.push((file, None));
            continue;
        }
        let folder = match (place, &mut checkout) {
            (Some(place), _) => place.to_owned(),
            (None, Some(checkout)) => inner(checkout)?,
            (None, none) => {
                let made = folder.insert(TempFolder::create("hard-eng-proof")?);
                let tree = made.path().join("tree");
                inner(none.insert(DetachedCheckout::new(root, &tree, head)?))?
            }
        };
        let config = plan_run::Config {
            root: folder,
            disk: root.to_path_buf(),
            base: base.to_owned(),
            file: file.clone(),
            moment: Moment::Verify,
            leaves_service: bun.is_some(),
        };
        if bun.is_none()
            && has_service
            && let Some(owed) = service::owed(&config.root, root, base, &file)?
        {
            judged.push((file, Some(Fault::Service(owed))));
            continue;
        }
        if is_stored {
            judged.push((file, None));
            continue;
        }
        let fault = match plan_run::run(&config, || match bun {
            Some(bun) => bun.path().map(Tool::from).map_err(|CheckError(why)| why),
            None => Err(NO_RUN.into()),
        }) {
            Ok(summary) if summary.passed => {
                not_run.extend(unrun(&file, &summary.lines));
                None
            }
            Ok(summary) => Some(Fault::Fails(
                summary.lines.into_iter().next().unwrap_or_default(),
            )),
            Err(CheckError(why)) if why == NO_RUN => Some(Fault::NotRun),
            Err(CheckError(why)) => Some(Fault::Fails(why)),
        };
        judged.push((file, fault));
    }
    Ok(judged)
}

pub(crate) fn says_the_same(before: &[u8], after: &[u8]) -> bool {
    let read = |bytes| serde_json::from_slice::<Value>(bytes).ok();
    read(before).is_some_and(|before| Some(before) == read(after))
}

/// Each criteria file whose content the change leaves as it is, with its first row whose test was there at `start` and is
/// gone at `head`. A file with other content is judged as a whole.
fn plans_with_a_gone_test(
    root: &Path,
    start: &str,
    head: &str,
    changed: &BTreeSet<String>,
) -> Result<Vec<(String, String)>, CheckError> {
    let tests: BTreeSet<&str> = changed
        .iter()
        .filter(|file| is_test_file(file))
        .map(String::as_str)
        .collect();
    let mut found = Vec::new();
    if tests.is_empty() {
        return Ok(found);
    }
    let source = |rev: &str, file: &str| -> Result<Option<String>, CheckError> {
        let bytes = git::file_at(root, rev, &git::name_of(file).unwrap_or_default())?;
        Ok(bytes.and_then(|bytes| String::from_utf8(bytes).ok()))
    };
    let holds = |text: &Option<String>, file: &str, name: &str| {
        // A file that the parser cannot read shows no test as gone. A real fault in it stops the tests.
        text.as_ref()
            .is_some_and(|text| test_calls::named(file, text, name) != Ok(Calls::None))
    };
    let mut sources = BTreeMap::new();
    // JSON can spell a path or a key in another way only with a backslash.
    let words = tests.iter().copied().chain(["\\"]);
    for name in git::files_holding(root, head, words, "*.json")? {
        let plan = git::plain_path(name.as_bytes());
        let Some(text) = source(head, &plan)?.filter(|text| is_criteria(&plan, text.as_bytes()))
        else {
            continue;
        };
        if changed.contains(&plan)
            && !source(start, &plan)?
                .is_some_and(|before| says_the_same(before.as_bytes(), text.as_bytes()))
        {
            continue;
        }
        for (at, row) in plan_run::rows_of(&text).iter().enumerate() {
            let (Some(file), Some(test)) =
                (row["proof"]["file"].as_str(), row["proof"]["test"].as_str())
            else {
                continue;
            };
            if !tests.contains(file) {
                continue;
            }
            if !sources.contains_key(file) {
                sources.insert(file.to_owned(), (source(start, file)?, source(head, file)?));
            }
            let is_gone = sources
                .get(file)
                .is_some_and(|(old, new)| holds(old, file, test) && !holds(new, file, test));
            if is_gone {
                let id = row["id"].as_str().filter(|id| forms::is_name(id));
                let id = id.map(|id| format!(" ({id})")).unwrap_or_default();
                let row = format!("row {}{id}: {file} holds its test no more", at + 1);
                found.push((plan, row));
                break;
            }
        }
    }
    Ok(found)
}

/// What the push hook tells of the changed criteria files that a merge would refuse. `bases` are the commits that a
/// pull request can be compared with: the first one judges, and a stored proof for any of them is enough. No test and
/// no checkout starts here, so nothing is told while the files on the disk are not the ones of `head`.
pub(crate) fn owed_at_push(
    root: &Path,
    bases: &[String],
    head: &str,
) -> Result<Vec<String>, CheckError> {
    let Some((base, others)) = bases.split_first() else {
        return Ok(Vec::new());
    };
    let start = git::merge_base(root, base, head)
        .map_err(|_| CheckError(format!("{base} and {head} have not one shared commit")))?;
    let changed = regression_run::changed(root, &start, head)?;
    let is_asked = |file: &String| file.ends_with(".json") || is_test_file(file);
    if !changed.iter().any(is_asked) || git::resolve(root, "HEAD")? != head || !is_at_head(root) {
        return Ok(Vec::new());
    }
    let mut lines = Vec::new();
    for (file, fault) in judge_in(
        root,
        Some(root),
        None,
        (base, &start, head),
        &mut Vec::new(),
    )? {
        let next = format!("Next step: run `{}`.", words(base, &file));
        let line = match fault {
            None => continue,
            Some(Fault::TestGone(why)) => format!("{file} does not hold: {why}. {next}"),
            Some(Fault::Service(service::Owed { what, step })) => {
                let step = match step {
                    service::Step::Run(words) => format!("run `{words}`."),
                    service::Step::Say(step) => step,
                };
                format!("{file} does not hold: {what}. Next step: {step}")
            }
            Some(_) if is_stored_for_one(root, others, head, &file) => continue,
            Some(Fault::NotRun) => format!(
                "no stored run proves the regression rows of {file}. A merge needs it. {next}"
            ),
            Some(Fault::Fails(why)) => {
                let why = why.split(". Next step: ").next().unwrap_or_default();
                format!("{file} does not hold: {why}. {next}")
            }
        };
        lines.push(format!("not proved yet: {line}"));
    }
    Ok(lines)
}

fn is_stored_for_one(root: &Path, bases: &[String], head: &str, file: &str) -> bool {
    bases.iter().any(|base| {
        Proof::of(root, base, head, file).is_ok_and(|proof| proof.stored(root).is_some())
    })
}

/// The words of `hard-eng plan` for one file, without the root.
pub(crate) fn words(base: &str, file: &str) -> String {
    let file = shell_word(Path::new(file));
    format!("hard-eng plan --base {base} --file {file} --moment verify")
}
