use crate::batch::{Answer, Aside, Branch, Cause, Checked, Fault, Refusal, Subject, With};
use crate::batch_git::{self, Batch, Commit, Ready};
use crate::booking;
use crate::check;
use crate::cli;
use crate::decide;
use crate::decision::Decision;
use crate::git;
use crate::host::{Host, is_repo_name};
use crate::host_write::WriteHost;
use crate::jobs;
use crate::prepared::{self, Prepared};
use crate::record::{Outcome, Record, Writer, decimal};
use crate::verify;
use crate::work::{CheckError, TempFolder, Tool};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const NOT_MERGED: &str = "No pull request was merged.";
const RIGHTS: &str = "read contents, pull requests and actions";
/// The jobs that depend on the whole tree only when every package is picked.
const WHOLE_TREE: [&str; 2] = [jobs::TEST, jobs::TYPES];

pub struct Config {
    pub repo: String,
    pub pulls: Vec<u64>,
    pub root: PathBuf,
    /// Only the join, before the pull requests are approved.
    pub is_early: bool,
}

/// The lines of an answer, or every reason why there is none.
type Told = Result<Vec<String>, Vec<String>>;

struct Approved {
    branch: String,
    heads: Vec<(String, String)>,
}

pub fn run(
    config: &Config,
    bun: impl FnOnce() -> Result<Tool, String>,
    reader: &Host,
    host: &WriteHost,
) -> Told {
    let approved = approved(config, reader, host)?;
    let tip = host.tip(&config.repo, &approved.branch).map_err(|_| {
        vec!["no-tip: the host does not tell the present commit of the shared base branch. Next step: check that GITHUB_TOKEN has the right contents: read, then run the command again.".to_owned()]
    })?;
    let ready: Vec<Ready> = approved
        .heads
        .iter()
        .map(|(name, head)| Ready {
            name,
            head,
            passed_alone: true,
        })
        .collect();
    let root = config.root.canonicalize().map_err(|_| {
        vec!["no-root: the folder of --root cannot be read. Next step: give the folder of the project, then run the command again.".to_owned()]
    })?;
    let batch = Batch::read(&root, &tip, &ready).map_err(|faults| {
        faults
            .iter()
            .map(|one| config.fault(*one))
            .collect::<Vec<_>>()
    })?;
    let checks = if config.is_early {
        None
    } else {
        Some(Checks::new(&root, bun).map_err(|why| vec![why])?)
    };
    Judging {
        config,
        batch,
        checks,
        without_tests: BTreeSet::new(),
    }
    .answer()
}

fn approved(config: &Config, reader: &Host, host: &WriteHost) -> Result<Approved, Vec<String>> {
    let repo = &config.repo;
    let mut told = Vec::new();
    let mut shared: Option<(u64, String)> = None;
    let mut heads = Vec::new();
    let at = match config.root.as_path() {
        root if root == Path::new(".") => String::new(),
        root => format!(" --root {}", git::shell_word(root)),
    };
    for number in &config.pulls {
        let name = format!("pull request {number}");
        let Ok(found) = host.pull(repo, *number) else {
            told.push(unread(&name));
            continue;
        };
        if found.draft && !config.is_early {
            told.push(format!(
                "{name}: draft: it is a draft. Next step: mark it as ready for review, or leave it out."
            ));
        }
        let (first, branch) = shared.get_or_insert_with(|| (*number, found.base.git_ref.clone()));
        if *branch != found.base.git_ref {
            told.push(format!(
                "{name}: other-base-branch: it does not have the base branch of pull request {first}. Next step: leave it out, and run one batch for each base branch."
            ));
        }
        if config.is_early {
            match reader.pull(repo, *number) {
                Ok(pull) if pull.state == "open" => heads.push((number.to_string(), pull.head.sha)),
                Ok(_) => told.push(format!(
                    "{name}: not-open: it is closed or merged. Next step: leave it out."
                )),
                Err(_) => told.push(unread(&name)),
            }
            continue;
        }
        let asked = decide::Config {
            repo: repo.clone(),
            pull: *number,
            root: config.root.clone(),
            wait: Duration::ZERO,
            step: Duration::ZERO,
        };
        let whole = format!(
            "Next step: hard-eng decide --repo {repo} --pr {number}{at} tells the whole reason; repair that, or leave the pull request out."
        );
        match decide::run(&asked, reader) {
            Ok(judged) => match judged.decision {
                Decision::Allow => heads.push((number.to_string(), judged.head)),
                Decision::NothingExpected => told.push(format!(
                    "{name}: no-check: no check job is expected for its paths, so no check judged it. Next step: leave it out; a person reads the change and merges it."
                )),
                Decision::Refuse(refusals) => {
                    let words: Vec<String> = refusals
                        .iter()
                        .map(|one| match &one.job {
                            Some(job) => format!("{} (job {job})", one.reason.word()),
                            None => one.reason.word().to_owned(),
                        })
                        .collect();
                    told.push(format!("{name}: refused: {}. {whole}", words.join(", ")));
                }
            },
            Err(_) => told.push(format!("{name}: undecided: the decision about it stopped. {whole}")),
        }
    }
    match shared {
        Some((_, branch)) if told.is_empty() => Ok(Approved { branch, heads }),
        _ => Err(told),
    }
}

fn unread(name: &str) -> String {
    format!(
        "{name}: unread: the host does not give it in a form that the program knows. Next step: check the number and that GITHUB_TOKEN has the right pull-requests: read, then run the command again."
    )
}

impl Config {
    fn number(&self, place: usize) -> String {
        let number = place.checked_sub(1).and_then(|at| self.pulls.get(at));
        number.map_or_else(|| "?".to_owned(), u64::to_string)
    }

    fn fault(&self, fault: batch_git::Fault) -> String {
        use batch_git::Fault as Read;
        let of = match fault {
            Read::BadCommit(commit)
            | Read::NotLocal(commit)
            | Read::NoMergeBase(commit)
            | Read::SeveralMergeBases(commit)
            | Read::Unread(commit)
            | Read::NotJoined(commit) => match commit {
                Commit::Base => "the base branch: ".to_owned(),
                Commit::Member(place) => {
                    let place = usize::try_from(place).unwrap_or_default();
                    format!("pull request {}: ", self.number(place))
                }
            },
            _ => String::new(),
        };
        let step = match fault {
            Read::NotLocal(_) => {
                "fetch that commit with git fetch in this repository, then run the command again"
            }
            Read::NoMergeBase(_) | Read::SeveralMergeBases(_) => {
                "rebase the pull request on its base branch, or leave it out"
            }
            _ => "repair what this line names, then run the command again",
        };
        format!("not-read: {of}{fault}. Next step: {step}.")
    }

    fn refusal(&self, batch: &Batch, refusal: &Refusal) -> String {
        let Subject::Member { place } = refusal.subject else {
            return unknown(refusal);
        };
        let name = format!("pull request {}", self.number(place));
        match refusal.fault {
            Fault::SameHead => format!(
                "{name}: same-head: another pull request of the batch has the same head commit. Next step: leave one of them out."
            ),
            Fault::FailedAlone => {
                let tree = place.checked_sub(1).and_then(|at| batch.members().get(at));
                let failed = match tree.and_then(|one| batch.facts().checks.get(&one.tree)) {
                    Some(Checked::Failed { jobs }) => jobs.join(" and "),
                    _ => "a job".to_owned(),
                };
                format!(
                    "{name}: fails-alone: {failed} over every package fails in its own tree, also with no other pull request. Its own checks ran only the packages that it reaches. Next step: leave it out, and repair it."
                )
            }
            _ => unknown(refusal),
        }
    }
}

fn unknown(refusal: &Refusal) -> String {
    format!(
        "no-decision: the decision refuses its facts ({:?}, {:?}). Next step: report this as a fault of hard-eng.",
        refusal.subject, refusal.fault
    )
}

struct Judging<'a> {
    config: &'a Config,
    batch: Batch,
    /// `None` for an early join, which the host judges.
    checks: Option<Checks<'a>>,
    without_tests: BTreeSet<String>,
}

impl Judging<'_> {
    fn answer(mut self) -> Told {
        let told = self.decided();
        let Some(runs) = &self.checks else {
            return told;
        };
        let checks = &self.batch.facts().checks;
        let has_failed = |one: &Checked| matches!(one, Checked::Failed { .. });
        let note = checks
            .values()
            .any(has_failed)
            .then(|| ignored_files(runs.root))
            .flatten();
        let with_note = |mut lines: Vec<String>| {
            lines.extend(note.clone());
            lines
        };
        told.map(with_note).map_err(with_note)
    }

    fn decided(&mut self) -> Told {
        loop {
            let answer = self
                .batch
                .answer()
                .map_err(|fault| vec![self.config.fault(fault)])?;
            if let Some(tree) = self.unproved(&answer) {
                if let Some(jobs) = self.check(&tree)? {
                    return Err(vec![base_fails(&jobs)]);
                }
                continue;
            }
            return match answer {
                Answer::Review {
                    tree, kept, aside, ..
                } => Ok(self.stays(&tree, &kept, &aside)),
                Answer::Nothing { aside } => {
                    let mut lines: Vec<String> = aside.iter().map(set_aside).collect();
                    lines.push("nothing-stays: every pull request is set aside.".to_owned());
                    Err(lines)
                }
                Answer::BaseFails { jobs } => Err(vec![base_fails(&jobs)]),
                Answer::Refused(refusals) => Err(refusals
                    .iter()
                    .map(|one| self.config.refusal(&self.batch, one))
                    .collect()),
                Answer::Join(_) | Answer::Check { .. } => {
                    Err(vec!["no-decision: the decision asks for a step that is done. Next step: report this as a fault of hard-eng.".to_owned()])
                }
            };
        }
    }

    /// A tree that this answer rests on and that no run of every package has judged yet.
    fn unproved(&self, answer: &Answer) -> Option<String> {
        let (whole, aside) = match answer {
            Answer::Check { tree, .. } => return Some(tree.clone()),
            Answer::Review { tree, aside, .. } => (Some(tree), aside),
            Answer::Nothing { aside } => (None, aside),
            _ => return None,
        };
        let facts = self.batch.facts();
        let blamed: BTreeSet<&str> = aside
            .iter()
            .filter(|one| matches!(one.cause, Cause::Jobs(_)))
            .map(|one| one.member.head.as_str())
            .collect();
        let was_joined = |tree: &String| {
            let made = crate::batch::Joined::Tree(tree.clone());
            facts.joins.iter().any(|(join, joined)| {
                *joined == made
                    && !aside.iter().any(|one| {
                        one.member == join.member && matches!(one.cause, Cause::Paths(_))
                    })
            })
        };
        self.batch
            .members()
            .iter()
            .filter(|member| !facts.checks.contains_key(&member.tree))
            .find(|member| {
                Some(&member.tree) == whole
                    || blamed.contains(member.branch.head.as_str())
                    || !blamed.is_empty() && was_joined(&member.tree)
            })
            .map(|member| member.tree.clone())
    }

    /// Gives the jobs that fail on the base, which a first failure of another tree has checked too.
    fn check(&mut self, tree: &str) -> Result<Option<Vec<String>>, Vec<String>> {
        let result = self.judged(tree)?;
        let base = self.batch.base().tree.clone();
        let failed = matches!(result, Checked::Failed { .. });
        if failed && tree != base && !self.batch.facts().checks.contains_key(&base) {
            self.judged(&base)?;
        }
        Ok(match self.batch.facts().checks.get(&base) {
            Some(Checked::Failed { jobs }) => Some(jobs.clone()),
            _ => None,
        })
    }

    fn judged(&mut self, tree: &str) -> Result<Checked, Vec<String>> {
        let Some(checks) = &mut self.checks else {
            self.batch.checked(tree, Checked::Passed);
            return Ok(Checked::Passed);
        };
        let seen = checks.run(tree).map_err(|why| vec![why])?;
        if seen.without_tests {
            self.without_tests.insert(tree.to_owned());
        }
        self.batch.checked(tree, seen.checked.clone());
        Ok(seen.checked)
    }

    fn stays(&self, tree: &str, kept: &[Branch], aside: &[Aside]) -> Vec<String> {
        let base = &self.batch.base().commit;
        let names: Vec<&str> = kept.iter().map(|one| one.name.as_str()).collect();
        let names = names.join(", ");
        let parents: String = kept
            .iter()
            .filter(|one| one.head != *base)
            .map(|one| format!(" -p {}", one.head))
            .collect();
        let mut lines: Vec<String> = aside.iter().map(set_aside).collect();
        let make = format!(
            "Next step: run git commit-tree {tree} -p {base}{parents} -m 'Join pull requests {names}' in this repository. It prints a commit. Push it with git push <remote> <commit>:refs/heads/<new branch>, open one pull request for that branch, and let its checks run"
        );
        if self.checks.is_none() {
            lines.push(format!(
                "joined: pull requests {names}. Git joins them with no conflict in the tree {tree} on the base commit {base}. Nothing in it is checked or approved yet."
            ));
            lines.push(format!(
                "{make} while each of them is still reviewed. After a push to one of them, or when one is taken out, run this command again. When a check of the joined one fails, hard-eng batch without --early names the pull request that breaks it, once all of them are approved."
            ));
            return lines;
        }
        lines.push(format!(
            "stays: pull requests {names}. js-test and js-types over every package pass in their joined tree {tree} on the base commit {base}."
        ));
        if self.without_tests.contains(tree) {
            lines.push("no-test: no package of the joined tree has a test file, so js-test ran no test and only js-types judged the tree.".to_owned());
        }
        lines.push(format!("{make}."));
        lines
    }
}

/// A job can fail only because the checkout lacks a generated file. No copy is made: an old output of a compiler
/// would hide a real failure of the source beside it.
fn ignored_files(root: &Path) -> Option<String> {
    let found = prepared::ignored_sources(root).ok()?;
    let first = git::plain_path(found.first()?.as_bytes());
    let (files, one) = match found.len() {
        1 => ("1 source file".to_owned(), first),
        many => (format!("{many} source files"), format!("first {first}")),
    };
    Some(format!(
        "ignored-files: this working tree holds {files} that Git ignores, {one}, and the judged trees had none. When a failed job needs such a file, the failure says nothing about a pull request. Next step: look at the job in a checkout with no ignored file, and let the test make the file or commit it."
    ))
}

fn base_fails(jobs: &[String]) -> String {
    format!(
        "base-fails: {} over every package fails on the base branch itself, so no pull request is set aside. Next step: repair the base branch first, then run the command again.",
        jobs.join(" and ")
    )
}

fn set_aside(aside: &Aside) -> String {
    let name = &aside.member.name;
    let with = match &aside.with {
        With::Base => "the base branch".to_owned(),
        With::Member(other) => format!("pull request {other}"),
        With::Each(proved) => listed(proved.members(), proved.base()).join(" and "),
        With::OneOf(possible) => format!(
            "one or more of these, which is possible and not proved: {}",
            listed(possible.members(), possible.base()).join(", ")
        ),
    };
    match &aside.cause {
        Cause::Paths(paths) => format!(
            "set-aside: pull request {name} conflicts in {} with {with}. Next step: merge the others first, then rebase pull request {name} on the base branch and let its checks run.",
            paths.join(", ")
        ),
        Cause::Jobs(jobs) => format!(
            "set-aside: pull request {name} makes {} fail when it is joined with {with}. Next step: merge the others first, then rebase pull request {name} on the base branch, repair what hard-eng verify and hard-eng check find there, and let its checks run.",
            jobs.join(" and ")
        ),
    }
}

fn listed(members: &[String], base: bool) -> Vec<String> {
    let members = members.iter().map(|one| format!("pull request {one}"));
    members
        .chain(base.then(|| "the base branch".to_owned()))
        .collect()
}

struct Seen {
    checked: Checked,
    without_tests: bool,
}

/// Whole-tree checks. Their base is a commit with no file and the parent of the judged commit, so
/// every package is changed and runs.
struct Checks<'a> {
    root: &'a Path,
    options: verify::Options,
}

impl Checks<'_> {
    fn new(root: &Path, bun: impl FnOnce() -> Result<Tool, String>) -> Result<Checks<'_>, String> {
        let ready = bun().and_then(|bun| match bun.fresh_path() {
            Ok(_) => Ok(bun),
            Err(error) => Err(error.0),
        });
        let bun = ready.map_err(|_| "no-bun: the pinned Bun is not ready. Next step: run hard-eng tools install, then run the command again.".to_owned())?;
        let base = git::empty_tree(root)
            .and_then(|tree| git::unnamed_commit(root, &tree, None))
            .map_err(|_| not_written())?;
        Ok(Checks {
            root,
            options: verify::Options {
                root: PathBuf::new(),
                base,
                records: PathBuf::new(),
                tools: verify::Tools {
                    bun,
                    store: None,
                    is_turn_end: false,
                },
            },
        })
    }

    fn run(&mut self, tree: &str) -> Result<Seen, String> {
        let base = self.options.base.clone();
        let commit =
            git::unnamed_commit(self.root, tree, Some(&base)).map_err(|_| not_written())?;
        let no_answer = |why: &str| {
            format!(
                "no-answer: {why} for the tree {tree}, so there is no answer and no pull request is set aside. Next step: run git worktree add --detach <new folder> {commit}, and in the project there run bun install --frozen-lockfile --ignore-scripts, hard-eng verify --base {base} and hard-eng check --base {base} to see the reason."
            )
        };
        let prepared = self
            .prepared(&commit)
            .map_err(|_| no_answer("the checkout or the install of its packages failed"))?;
        let records = TempFolder::create("hard-eng-batch")
            .map_err(|_| no_answer("the program cannot make its temporary folder"))?;
        self.options.root = prepared.root().to_owned();
        self.options.records = records.path().to_owned();
        let writer = || Writer::DeveloperMachine {};
        verify::run_as(&self.options, writer(), None)
            .and_then(|_| check::run_as(&self.options, writer(), None))
            .map_err(|_| no_answer("the run of its checks stopped"))?;
        let due = jobs::at(prepared.root(), &base)
            .map_err(|_| no_answer("the jobs of the tree are not known"))?;
        let has_types = due.iter().any(|item| item.job == jobs::TYPES);
        let (mut failed, mut without_tests) = (Vec::new(), false);
        for job in WHOLE_TREE {
            if job == jobs::TYPES && !has_types && !without_tests {
                continue;
            }
            match result_of(&records.path().join(tree), job) {
                Some(Outcome::Success) => {}
                Some(Outcome::Failure) => failed.push(job.to_owned()),
                Some(Outcome::Skipped) if job == jobs::TEST => without_tests = true,
                _ => return Err(no_answer(&format!("the run gave no record of {job}"))),
            }
        }
        let checked = if failed.is_empty() {
            Checked::Passed
        } else {
            Checked::Failed { jobs: failed }
        };
        Ok(Seen {
            checked,
            without_tests,
        })
    }

    fn prepared(&self, commit: &str) -> Result<Prepared, CheckError> {
        let bun = self.options.tools.bun.fresh_path()?;
        let no_unit: [&str; 0] = [];
        booking::run(self.root, jobs::TEST, no_unit, |lease| {
            lease.partial();
            Prepared::new(self.root, commit, &bun, |install| lease.output(install))
        })
    }
}

fn not_written() -> String {
    "not-written: git cannot write a commit into this repository. Next step: give git the rights and the space to write there, then run the command again.".to_owned()
}

fn result_of(folder: &Path, job: &str) -> Option<Outcome> {
    let text = fs::read_to_string(folder.join(format!("{job}.json"))).ok()?;
    Record::from_json(&text).ok().map(|record| record.result)
}

fn parse(words: &[&str]) -> Result<Config, String> {
    let (mut repo, mut root, mut pulls, mut is_early) = (None, None, Vec::new(), false);
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        if *flag == "--early" {
            if is_early {
                return Err("--early is given twice".into());
            }
            is_early = true;
            continue;
        }
        let value = cli::value_of(&mut rest).ok_or_else(|| format!("{flag} has no value"))?;
        let slot = match *flag {
            "--repo" => &mut repo,
            "--root" => &mut root,
            "--pr" => {
                let number = decimal(value).filter(|number| *number > 0).ok_or_else(|| {
                    format!("--pr is {value:?}, and it must be a whole number of 1 or more in plain decimal spelling")
                })?;
                if pulls.contains(&number) {
                    return Err(format!("--pr {number} is given twice"));
                }
                pulls.push(number);
                continue;
            }
            other => return Err(format!("{other} is not a flag of batch")),
        };
        if slot.replace(value).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    let repo = repo
        .filter(|name| is_repo_name(name))
        .ok_or("--repo must be <owner>/<name>")?;
    if pulls.len() < 2 {
        return Err("a batch needs two or more --pr".into());
    }
    Ok(Config {
        repo: repo.to_owned(),
        pulls,
        root: PathBuf::from(root.unwrap_or(".")),
        is_early,
    })
}

pub fn command(words: &[&str], bun: impl FnOnce() -> Result<Tool, String>) -> ExitCode {
    let config = match parse(words) {
        Ok(config) => config,
        Err(problem) => {
            eprintln!(
                "hard-eng: {problem}\nusage: hard-eng {}",
                cli::usage_of("batch")
            );
            return ExitCode::from(2);
        }
    };
    let told = cli::access(RIGHTS)
        .map_err(|why| vec![why])
        .and_then(|access| {
            let reader = Host::new(access.api.clone(), access.loopback, access.token.clone());
            let host = WriteHost::new(access.api, access.loopback, access.token);
            run(&config, bun, &reader, &host)
        });
    match told {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            println!("hard-eng batch: done. {NOT_MERGED}");
            ExitCode::SUCCESS
        }
        Err(lines) => {
            for line in lines {
                eprintln!("{line}");
            }
            eprintln!("hard-eng batch: stopped with no joined tree to merge. {NOT_MERGED}");
            ExitCode::FAILURE
        }
    }
}
