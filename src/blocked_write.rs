mod earlier;
pub(crate) mod shelf;

use crate::approval::{date, now as time_now};
use crate::blocked::{
    Blocked, Cause, Done, Facts, Handoff, Kind, Known, Left, Now, Refusal, Work, resume,
};
use crate::blocked_tell::{self, Told, cause_words, listed};
use crate::check::Keys;
use crate::git::{self, GitError, TreeHasher, shell_word};
use crate::jobs::{self, Expected};
use crate::owed::{self, State};
use crate::record::Record;
use crate::review_run::stored;
use crate::stage_run::Owners;
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::verify::{Reports, report_of};
use crate::work;
use earlier::Earlier;
use shelf::{Asked, Shelf};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The providers that a project may use for a model job. No setting of a project can name another one yet.
const APPROVED: [&str; 1] = ["claude"];
/// The only job that a model does. It has no check job, so the job list does not name it.
const REVIEW: &str = "review";
const SETTINGS: &str = "hard-eng.json";
const RUNNER: &str = "runner-stopped";
const KINDS: [(&str, Kind); 5] = [
    ("quota", Kind::Quota),
    ("sign-in", Kind::SignIn),
    ("connection", Kind::Connection),
    ("time-out", Kind::TimeOut),
    ("silence", Kind::Silence),
];

pub(crate) const USAGE: &str = "usage: hard-eng blocked <record file> | blocked [--base <commit>] [--root <dir>] | blocked --base <commit> --job <job> --cause <cause> [--provider <name>] [--root <dir>]";

struct Args<'a> {
    root: Option<&'a str>,
    base: Option<&'a str>,
    stop: Option<Stop<'a>>,
}

struct Stop<'a> {
    job: &'a str,
    cause: &'a str,
    provider: Option<&'a str>,
}

/// Exit 1: the run is blocked. Exit 2: nothing is known, or a wrong use. Exit 0: written, or no record of a stop.
pub(crate) fn command(words: &[&str], owners: Owners<'_>) -> ExitCode {
    if let [file] = words
        && !file.starts_with('-')
    {
        return blocked_tell::command(Path::new(file));
    }
    let Some(args) = parse(words) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let done = match &args.stop {
        Some(stop) => write(&args, stop, owners),
        None => tell(&args, owners),
    };
    match done {
        Ok((text, code)) => blocked_tell::said(&text, code),
        Err(why) => {
            eprintln!("hard-eng: {why}");
            ExitCode::from(2)
        }
    }
}

fn parse<'a>(words: &[&'a str]) -> Option<Args<'a>> {
    let (mut root, mut base) = (None, None);
    let (mut job, mut cause, mut provider) = (None, None, None);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--job" => &mut job,
            "--cause" => &mut cause,
            "--provider" => &mut provider,
            _ => return None,
        };
        if slot.replace(*rest.next()?).is_some() {
            return None;
        }
    }
    let stop = match (job, cause, provider) {
        (None, None, None) => None,
        (Some(job), Some(cause), provider) => {
            let needs_provider = KINDS.iter().any(|(word, _)| *word == cause);
            let is_whole = match cause {
                RUNNER => provider.is_none(),
                _ => !needs_provider || provider.is_some(),
            };
            (base.is_some() && is_whole).then_some(())?;
            Some(Stop {
                job,
                cause,
                provider,
            })
        }
        _ => return None,
    };
    Some(Args { root, base, stop })
}

fn refuse<T>(why: impl std::fmt::Display, next: &str) -> Result<T, String> {
    let why = why.to_string();
    Err(if why.contains("Next step: ") {
        why
    } else {
        format!("{}. Next step: {next}", why.trim_end_matches('.'))
    })
}

fn names(list: &[&str]) -> String {
    list.join(", ")
}

fn cause_of(stop: &Stop<'_>) -> Result<Cause, String> {
    let job = stop.job.to_owned();
    if stop.cause == RUNNER {
        return Ok(Cause::RunnerStopped { job });
    }
    let Some((_, kind)) = KINDS.iter().find(|(word, _)| *word == stop.cause) else {
        let known: Vec<&str> = KINDS
            .iter()
            .map(|(word, _)| *word)
            .chain([RUNNER])
            .collect();
        return refuse(
            format!("--cause {:?} is not known", stop.cause),
            &format!("give one of these causes: {}.", names(&known)),
        );
    };
    let provider = stop.provider.unwrap_or_default();
    if !APPROVED.contains(&provider) {
        return refuse(
            format!("the provider {provider:?} is not approved, so nothing is recorded"),
            &format!(
                "give the approved provider that stopped: {}. A stop of another provider does not block this project.",
                names(&APPROVED)
            ),
        );
    }
    Ok(Cause::Model {
        job,
        provider: provider.to_owned(),
        kind: *kind,
    })
}

fn cause_job(cause: &Cause) -> &str {
    match cause {
        Cause::RunnerStopped { job } | Cause::Model { job, .. } => job,
    }
}

/// The words that record this cause again.
pub(crate) fn cause_flags(cause: &Cause) -> String {
    match cause {
        Cause::RunnerStopped { job } => format!("--job {job} --cause {RUNNER}"),
        Cause::Model {
            job,
            provider,
            kind,
        } => {
            let word = KINDS.iter().find(|(_, known)| known == kind);
            let word = word.map_or("", |(word, _)| *word);
            format!("--job {job} --cause {word} --provider {provider}")
        }
    }
}

fn branch(root: &Path) -> Result<String, String> {
    let again = "and then run the same command again.";
    match git::branch(root) {
        Ok(Some(branch)) => Ok(branch),
        Ok(None) if git::is_rebasing(root).unwrap_or(false) => refuse(
            "HEAD is detached in the middle of a rebase",
            &format!(
                "finish it with `git rebase --continue` or end it with `git rebase --abort`, {again}"
            ),
        ),
        Ok(None) => refuse(
            "HEAD is detached, and a stop belongs to a branch",
            &format!("run `git switch -c <name>`, {again}"),
        ),
        Err(error) => refuse(
            error,
            "run the command in the project folder, or name it with --root.",
        ),
    }
}

fn root_flag(root: Option<&Path>) -> String {
    root.map_or_else(String::new, |root| format!(" --root {}", shell_word(root)))
}

fn review_command(start: &str, root: Option<&Path>) -> String {
    format!("hard-eng review --base {start}{}", root_flag(root))
}

/// The project as it is now, over one base commit.
struct Present {
    root: PathBuf,
    /// The folder as the person named it, for the commands that are printed.
    named: Option<PathBuf>,
    /// The base as it was named.
    word: String,
    tree: String,
    /// The tree of `from`, when Git can tell it.
    before: Option<String>,
    base: String,
    /// The commit that the branch started from.
    from: String,
    expected: Vec<Expected>,
    jobs: Vec<String>,
    settings: String,
    records: PathBuf,
}

type Inputs = BTreeMap<String, String>;

impl Present {
    fn read(args: &Args<'_>, base: &str) -> Result<Present, String> {
        const REPAIR: &str = "repair what is named here, and then run the same command again.";
        let named = args.root.map(PathBuf::from);
        let root = named.as_deref().unwrap_or(Path::new("."));
        let root = root
            .canonicalize()
            .or_else(|error| refuse(error, "name the project folder with --root."))?;
        let tree = || TreeHasher::new(&root).hash().or_else(|e| refuse(e, REPAIR));
        let first = tree()?;
        let git::Compared { asked, from, .. } = git::compared(&root, base).or_else(|error| {
            let next = "give a commit of the base branch as --base.";
            let word = shell_word(Path::new(base));
            if base != git::EMPTY_TREE && git::resolve(&root, base).is_err() {
                refuse(format!("--base {word} names no commit here"), next)
            } else {
                refuse(error, next)
            }
        })?;
        let mut expected = jobs::at(&root, base).or_else(|error| refuse(error.0, REPAIR))?;
        expected.retain(|item| item.job != jobs::APPLE);
        let settings = git::file_at(&root, &asked, SETTINGS)
            .or_else(|error| refuse(error, REPAIR))?
            .map_or_else(|| sha256_hex(b"no settings file"), |file| sha256_hex(&file));
        if tree()? != first {
            return refuse(
                "a file changed during the run",
                "run the same command again.",
            );
        }
        let data = data_dir_from_env().or_else(|error| refuse(error, REPAIR))?;
        let jobs = expected.iter().map(|item| item.job.clone());
        Ok(Present {
            jobs: jobs.chain([REVIEW.to_owned()]).collect(),
            named,
            word: base.to_owned(),
            before: git::tree_of(&root, &from).ok(),
            tree: first,
            base: asked,
            from,
            expected,
            settings,
            records: work::own_records(&data, &root),
            root,
        })
    }

    fn has_change(&self) -> bool {
        self.before
            .as_ref()
            .is_some_and(|before| *before != self.tree)
    }

    /// Files that change nothing have no job.
    fn has_job(&self, job: &str) -> bool {
        self.before.as_ref() != Some(&self.tree) && self.jobs.iter().any(|known| known == job)
    }

    /// The coverage reports of the first tree that has some. The key names their content.
    fn reports(&self, trees: &[&str]) -> Reports {
        let of = |tree: &&str| {
            let folders = fs::read_dir(self.records.join(tree));
            let folders = folders.into_iter().flatten().flatten();
            let reports = folders.filter_map(|folder| {
                let entry = format!("{tree}/{}/lcov.info", folder.file_name().to_str()?);
                let (_, start) = report_of(&entry)?;
                Some((start, fs::read(self.records.join(&entry)).ok()?))
            });
            reports.collect::<Reports>()
        };
        let mut found = trees.iter().map(of);
        found
            .find(|reports| !reports.is_empty())
            .unwrap_or_default()
    }

    /// The key of each job for the files of now, from the command that owns it.
    fn keys(&self, owners: Owners<'_>, trees: &[&str]) -> Inputs {
        let is_kept = |job: &str| {
            let file = format!("{job}.json");
            trees
                .iter()
                .any(|tree| self.records.join(tree).join(&file).is_file())
        };
        let mut keys = Inputs::new();
        let mut add = |found: Result<Keys, String>| {
            let found = found.ok().filter(|keys| keys.tree == self.tree);
            let jobs = found.map(|keys| keys.jobs).unwrap_or_default();
            keys.extend(
                jobs.into_iter()
                    .filter_map(|(job, key)| Some((job, key.ok()?))),
            );
        };
        let has_kept = |host: &str| {
            let mut jobs = self.expected.iter().map(|item| item.job.as_str());
            jobs.any(|job| jobs::host_job(job) == Some(host) && is_kept(job))
        };
        if has_kept(jobs::CHECK_HOST) {
            add((owners.check)(&self.root, &self.base));
        }
        if has_kept(jobs::VERIFY_HOST) {
            add((owners.verify)(
                &self.root,
                &self.base,
                &self.reports(trees),
            ));
        }
        keys
    }

    /// The jobs whose record of this tree and base passes for the inputs of now.
    fn passed(&self, keys: &Inputs, tree: &str, base: &str) -> Inputs {
        let records = self.expected.iter().filter_map(|Expected { job, .. }| {
            let file = self.records.join(tree).join(format!("{job}.json"));
            let text = fs::read_to_string(file).ok()?;
            let record = Record::from_json(&text).map_err(|error| error.to_string());
            Some((job.clone(), record))
        });
        let wanted = keys
            .iter()
            .map(|(job, key)| (job.clone(), Some(key.clone())));
        let (records, wanted) = (records.collect(), wanted.collect());
        let lines = owed::ledger(&self.expected, &records, &wanted, tree, base, None, None);
        lines
            .into_iter()
            .filter(|line| line.state == State::Passed)
            .filter_map(|line| Some((line.job.clone(), keys.get(&line.job)?.clone())))
            .chain(
                self.reviewed()
                    .filter(|_| tree == self.tree && base == self.base),
            )
            .collect()
    }

    /// The review, when its stored round of these files has no open point.
    fn reviewed(&self) -> impl Iterator<Item = (String, String)> {
        let clean = || {
            let head = git::resolve(&self.root, "HEAD").ok()?;
            let is_same = git::tree_of(&self.root, &head).ok()? == self.tree;
            let found = stored(&self.root, &self.from, &head).ok()?;
            (is_same && found.is_settled()).then(|| {
                let inputs = format!("{REVIEW} {} {}", self.from, self.tree);
                (REVIEW.to_owned(), sha256_hex(inputs.as_bytes()))
            })
        };
        clean().into_iter()
    }

    /// The facts of now, with these open causes. A later cause takes the place of an equal one.
    fn facts(&self, open: Vec<Cause>, passed: &Inputs) -> Facts {
        let causes = open.into_iter().map(|cause| {
            let place = match &cause {
                Cause::RunnerStopped { job } => (None, Some(job.clone())),
                Cause::Model { provider, .. } => (Some(provider.clone()), None),
            };
            (place, cause)
        });
        // One for each job whose runner stopped, and then one for each provider, by their names.
        let causes: Vec<Cause> = causes.collect::<BTreeMap<_, _>>().into_values().collect();
        let needs = |job: &str, cause: &Cause| {
            let stopped = cause_job(cause);
            job == stopped || jobs::needs(job) == Some(stopped)
        };
        let done = self.jobs.iter().filter_map(|job| {
            Some(Done {
                job: job.clone(),
                inputs: passed.get(job)?.clone(),
            })
        });
        let left = self.jobs.iter().filter(|job| !passed.contains_key(*job));
        let left = left.map(|job| Left {
            job: job.clone(),
            needs_blocked: causes.iter().any(|cause| needs(job, cause)),
        });
        Facts {
            tree: self.tree.clone(),
            base: self.base.clone(),
            settings: self.settings.clone(),
            done: done.collect(),
            left: left.collect(),
            causes,
        }
    }

    fn json(&self, facts: Facts) -> Result<String, String> {
        let known = Known {
            approved: &APPROVED.map(str::to_owned),
            jobs: &self.jobs,
        };
        json(facts, &known)
    }

    /// The commands that run these jobs, each one time.
    fn commands(&self, jobs: &[&str]) -> String {
        let mut found: Vec<String> = Vec::new();
        for job in jobs {
            let root = self.named.as_deref();
            let command = owed::command(job, &self.base, root, None)
                .unwrap_or_else(|| review_command(&self.from, root));
            let command = format!("`{command}`");
            if !found.contains(&command) {
                found.push(command);
            }
        }
        found.join(", ")
    }

    /// The record against the files of now. Only a job of `inputs` can be kept.
    fn resumed(&self, stop: &str, inputs: &Inputs) -> Result<Work, String> {
        let approved = APPROVED.map(str::to_owned);
        let handoff = resume(
            stop,
            &Now {
                tree: &self.tree,
                base: &self.base,
                // Both are of the base commit: the file in the working tree approves nothing.
                settings: &self.settings,
                base_settings: &self.settings,
                inputs,
                known: Known {
                    approved: &approved,
                    jobs: &self.jobs,
                },
                provider: approved.first().map(String::as_str),
            },
        );
        match handoff {
            Handoff::Resume(work) => Ok(work),
            Handoff::Refused(refused) => {
                let why: Vec<&str> = refused.why.iter().map(Refusal::word).collect();
                refuse(
                    format!("the stored stop cannot be used: {}", why.join(", ")),
                    "record the stop again when it is still there.",
                )
            }
        }
    }

    /// The lines of a stop that holds for the files of now.
    fn told(&self, causes: &[Cause], work: &Work) -> String {
        let free = work.free();
        blocked_tell::lines(&Told {
            causes,
            done: work.kept.iter().map(|done| done.job.as_str()).collect(),
            waits: work.left_blocked.iter().map(String::as_str).collect(),
            next: &work.next,
            commands: Some(&self.commands(&free)),
            free,
        })
    }

    /// The lines of a stop that was recorded for other files or another base.
    fn told_old(&self, facts: &Facts, causes: &[Cause], held: &Inputs) -> String {
        let mut lines: Vec<String> = causes
            .iter()
            .map(|cause| format!("old: {}", cause_words(cause)))
            .collect();
        lines.push(format!(
            "The record is for the tree {} and the base {}. They are not those of now, so it does not say that a run is blocked.",
            facts.tree, facts.base
        ));
        let (holds, again): (Vec<&str>, Vec<&str>) = self
            .jobs
            .iter()
            .map(String::as_str)
            .partition(|job| held.contains_key(*job));
        lines.extend(listed("still holds", holds.into_iter()));
        lines.extend(listed("run again", again.iter().copied()));
        if !again.is_empty() {
            lines.push(format!("next: run {}", self.commands(&again)));
        }
        let root = self.root_words();
        let causes = causes.iter();
        let open = causes.filter(|cause| {
            let job = cause_job(cause);
            self.has_job(job) && !held.contains_key(job)
        });
        lines.extend(open.map(|cause| {
            let flags = cause_flags(cause);
            let base = shell_word(Path::new(&self.word));
            format!("next: when the stop is still there, run `hard-eng blocked --base {base} {flags}{root}`")
        }));
        lines.into_iter().map(|line| line + "\n").collect()
    }

    fn root_words(&self) -> String {
        root_flag(self.named.as_deref())
    }
}

fn json(facts: Facts, known: &Known<'_>) -> Result<String, String> {
    const REPORT: &str = "report this as a fault of Hard Eng.";
    let blocked = Blocked::new(facts, known).or_else(|problems| refuse(problems, REPORT))?;
    blocked.to_json().or_else(|error| refuse(error, REPORT))
}

/// The top folder holds `.git`, so its empty prefix needs no start of Git.
pub(crate) fn prefix(root: &Path) -> Result<String, String> {
    if root.join(".git").symlink_metadata().is_ok() {
        return Ok(String::new());
    }
    git::prefix(root).map_err(|GitError(why)| why)
}

fn write(args: &Args<'_>, stop: &Stop<'_>, owners: Owners<'_>) -> Result<(String, u8), String> {
    let cause = cause_of(stop)?;
    let asked = Path::new(args.root.unwrap_or("."));
    let branch = branch(asked)?;
    let word = args.base.unwrap_or_default();
    let now = Present::read(args, word)?;
    if !now.has_change() {
        return refuse(
            format!(
                "no file changed over the base commit {}, so no job can be blocked",
                now.base
            ),
            "give the branch that this one started from as --base.",
        );
    }
    let job = stop.job;
    if !now.jobs.iter().any(|known| known == job) {
        return refuse(
            format!("--job {job:?} is no job of these files"),
            &format!("give one of these jobs: {}.", now.jobs.join(", ")),
        );
    }
    if job != REVIEW && matches!(cause, Cause::Model { .. }) {
        return refuse(
            format!("the job {job} starts no model, so no provider can stop it"),
            &format!("give --job {REVIEW}, or give --cause {RUNNER} without --provider."),
        );
    }
    let passed = now.passed(&now.keys(owners, &[&now.tree]), &now.tree, &now.base);
    if passed.contains_key(job) {
        return refuse(
            format!("the job {job} has passed for these files, so its stop blocks nothing"),
            "run `hard-eng blocked` to see what is recorded.",
        );
    }
    let shelf = Shelf::of(&now.root, &branch)?;
    let mut held = shelf.hold()?;
    let place = prefix(&now.root)?;
    let earlier = Earlier::of(&held.kept, &place).filter(|earlier| earlier.joins(&now));
    let mut open = earlier.as_ref().map_or_else(Vec::new, |earlier| {
        let bases = earlier.bases(&now.root);
        earlier.open(&bases, args, owners, &now, &passed)
    });
    open.push(cause);
    let word = earlier.map_or_else(|| word.to_owned(), |earlier| earlier.word_with(&now));
    let facts = now.facts(open, &passed);
    let causes = facts.causes.clone();
    let text = now.json(facts)?;
    let told = now.told(&causes, &now.resumed(&text, &passed)?);
    held.kept.words.insert(place.clone(), word);
    held.kept.stops.insert(place, text);
    if job == REVIEW {
        held.kept.asked = None;
    }
    held.save()?;
    let first = format!("hard-eng blocked: written for the branch `{branch}`\n");
    Ok((first + &told, 0))
}

fn tell(args: &Args<'_>, owners: Owners<'_>) -> Result<(String, u8), String> {
    let named = args.root.map(Path::new);
    let root = named.unwrap_or(Path::new("."));
    let branch = branch(root)?;
    let shelf = Shelf::of(root, &branch)?;
    let kept = shelf.read()?;
    let place = prefix(root)?;
    let stop = kept.stops.get(&place);
    if stop.is_none()
        && let Some(other) = kept.stops.keys().next()
    {
        let top = git::repository(root).map_err(|GitError(why)| why)?;
        return refuse(
            "the stop that is recorded for this branch is of another project folder",
            &format!(
                "run `hard-eng blocked --root {}`.",
                shell_word(&top.join(other))
            ),
        );
    }
    let mut code = 0;
    let mut out = String::new();
    if let Some(stop) = stop {
        let Some(earlier) = Earlier::of(&kept, &place) else {
            return refuse("the stored stop cannot be read", "record the stop again.");
        };
        match told_stop(args, owners, stop, &earlier)? {
            Some((text, found)) => {
                out.push_str(&text);
                code = found;
            }
            None => {
                let mut held = shelf.hold()?;
                if held.kept.stops.get(&place) == Some(stop) {
                    held.kept.stops.remove(&place);
                    held.save()?;
                }
            }
        }
    }
    if let Some(Asked { head, start, at }) = &kept.asked
        && has_no_answer(root, head, start)
    {
        let command = review_command(start, named);
        out.push_str(&format!(
            "no answer yet: the review of {head} was asked at {}. The program cannot know if the reviewer still works.\n",
            date(*at)
        ));
        let now = git::resolve(root, "HEAD").map_err(|GitError(why)| why)?;
        out.push_str(&if now == *head {
            format!("next: record the reply with `{command} --reply <file>`, or give the brief of `{command}` to a separate reviewer session\n")
        } else {
            format!("The branch is at {now} now, so a reply for {head} counts no more.\nnext: give the new brief of `{command}` to a separate reviewer session\n")
        });
        if code == 0 {
            code = 2;
        }
    }
    if out.is_empty() {
        out = format!(
            "hard-eng blocked: no record of a stop on the branch `{branch}`. This is no pass of any check.\n"
        );
    }
    Ok((out, code))
}

/// The lines and the exit code of a stored stop, or none when each cause of it is over.
fn told_stop(
    args: &Args<'_>,
    owners: Owners<'_>,
    stop: &str,
    earlier: &Earlier,
) -> Result<Option<(String, u8)>, String> {
    let before = &earlier.facts;
    let bases = earlier.bases(Path::new(args.root.unwrap_or(".")));
    let own = bases.first().map(|base| base.word.as_str());
    let now = match args.base.or(own) {
        Some(word) => Present::read(args, word)?,
        None => return earlier.is_gone(args),
    };
    let keys = now.keys(owners, &[&now.tree, &before.tree]);
    let passed = now.passed(&keys, &now.tree, &now.base);
    let open = earlier.open(&bases, args, owners, &now, &passed);
    if open.is_empty() {
        return Ok(None);
    }
    let is_own = bases.iter().any(|base| base.commit == now.base);
    if before.tree == now.tree && is_own {
        let facts = now.facts(open, &passed);
        let causes = facts.causes.clone();
        let work = now.resumed(&now.json(facts)?, &passed)?;
        return Ok(Some((now.told(&causes, &work), 1)));
    }
    let mut inputs = now.passed(&keys, &before.tree, &before.base);
    inputs.extend(passed.clone());
    let kept = now.resumed(stop, &inputs)?.kept;
    let mut held = passed;
    held.extend(kept.into_iter().map(|done| (done.job, done.inputs)));
    Ok(Some((now.told_old(before, &open, &held), 2)))
}

/// Whether the branch still holds the commit.
fn is_held(root: &Path, commit: &str) -> bool {
    git::commits_outside(root, "HEAD", &[commit]).is_ok_and(|outside| !outside.contains(commit))
}

/// A clean reply for the same commit on another branch is an answer too, and so is a change that owes no review.
fn has_no_answer(root: &Path, head: &str, start: &str) -> bool {
    is_held(root, head) && !stored(root, start, head).is_ok_and(|found| found.is_settled())
}

/// One sentence for the start of a session, or none when nothing is stored for the branch.
pub(crate) fn start_line(root: &Path) -> Option<String> {
    let kept = match Shelf::known(root)?.read() {
        Ok(kept) => kept,
        Err(why) => return Some(format!(" Hard Eng: {why}")),
    };
    if !kept.stops.is_empty()
        && let Some(stop) = kept.stops.get(&prefix(root).ok()?)
    {
        let causes: Vec<String> = shelf::facts(stop)?.causes.iter().map(cause_words).collect();
        return Some(format!(
            " A stop of a run on this branch is recorded ({}). `hard-eng blocked{}` tells if it still holds.",
            causes.join("; "),
            root_flag(Some(root))
        ));
    }
    let Asked { head, start, at } = kept
        .asked
        .filter(|asked| has_no_answer(root, &asked.head, &asked.start))?;
    Some(format!(
        " The review of {head} was asked at {} and has no answer yet. `{}` prints the brief for the commit of now.",
        date(at),
        review_command(&start, Some(root))
    ))
}

/// Keeps that the brief for this head was printed.
pub(crate) fn asked(root: &Path, branch: &str, head: &str, start: &str) -> Result<(), String> {
    let shelf = Shelf::of(root, branch)?;
    let mut held = shelf.hold()?;
    held.kept.asked = Some(Asked {
        head: head.to_owned(),
        start: start.to_owned(),
        at: time_now(),
    });
    held.save()
}

/// Whether a brief was printed for this diff start and has no reply yet.
pub(crate) fn is_asked(root: &Path, branch: &str, start: &str) -> Result<bool, String> {
    let kept = Shelf::of(root, branch)?.read()?;
    Ok(kept.asked.is_some_and(|asked| asked.start == start))
}

/// A recorded reply ends each stop of the review on this branch.
pub(crate) fn answered(root: &Path, branch: &str) -> Result<(), String> {
    let shelf = Shelf::of(root, branch)?;
    if !shelf.is_used() {
        return Ok(());
    }
    let mut held = shelf.hold()?;
    held.kept.asked = None;
    let stops = std::mem::take(&mut held.kept.stops);
    for (place, stop) in stops {
        if let Some(stop) = without_review(&stop)? {
            held.kept.stops.insert(place, stop);
        }
    }
    held.save()
}

fn without_review(stop: &str) -> Result<Option<String>, String> {
    let Some(mut facts) = shelf::facts(stop) else {
        return Ok(None);
    };
    facts.causes.retain(|cause| cause_job(cause) != REVIEW);
    if facts.causes.is_empty() {
        return Ok(None);
    }
    for left in &mut facts.left {
        left.needs_blocked &= left.job != REVIEW;
    }
    let providers = facts.causes.iter().filter_map(|cause| match cause {
        Cause::RunnerStopped { .. } => None,
        Cause::Model { provider, .. } => Some(provider.clone()),
    });
    let done = facts.done.iter().map(|done| done.job.clone());
    let left = facts.left.iter().map(|left| left.job.clone());
    let (approved, jobs): (Vec<_>, Vec<_>) = (providers.collect(), done.chain(left).collect());
    let known = Known {
        approved: &approved,
        jobs: &jobs,
    };
    json(facts, &known).map(Some)
}
