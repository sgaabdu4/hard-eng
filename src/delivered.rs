use crate::cli;
use crate::decide::Config;
use crate::forms::is_object_id;
use crate::git;
use crate::host::{Host, Job, MergedPull, Run};
use crate::jobs;
use crate::live_version;
use crate::work::CheckError;
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;
use std::time::Instant;

const RIGHTS: &str = "read pull requests and actions, and issues for closing lines";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Passed,
    Unseen,
    Waiting,
    Failed,
    Cancelled,
}

impl State {
    fn word(self) -> &'static str {
        match self {
            State::Passed => "passed",
            State::Unseen => "not-looked-at",
            State::Waiting => "waiting",
            State::Failed => "failed",
            State::Cancelled => "cancelled",
        }
    }
}

type Told = (State, String);

struct Merged {
    base: String,
    commit: String,
    commits: u64,
    files: u64,
    body: String,
}

struct Judge<'a> {
    config: &'a Config,
    host: &'a Host,
    merged: Merged,
    jobs: BTreeMap<(u64, u32), Told>,
    paths: Option<Vec<String>>,
    said: BTreeSet<String>,
}

fn merged(config: &Config, found: MergedPull) -> Result<Merged, CheckError> {
    let Config { repo, pull, .. } = config;
    let own = found.base.repo.as_ref();
    if !own.is_some_and(|named| named.full_name.eq_ignore_ascii_case(repo)) {
        return Err(CheckError(format!(
            "other-repository: pull request {pull} does not belong to {repo}. Next step: check --repo and --pr."
        )));
    }
    if !found.merged {
        return Err(CheckError(if found.state == "open" {
            format!(
                "not-merged: pull request {pull} of {repo} is open and not merged, so nothing is delivered. Next step: hard-eng merge --repo {repo} --pr {pull} --method <method>, then run this command again."
            )
        } else {
            format!(
                "not-merged: pull request {pull} of {repo} is closed and not merged, so nothing was delivered. Next step: check --pr, or open a new pull request for the change."
            )
        }));
    }
    match (found.merge_commit_sha, found.commits, found.changed_files) {
        (Some(commit), Some(commits), Some(files)) if is_object_id(&commit) => Ok(Merged {
            base: found.base.git_ref,
            commit,
            commits,
            files,
            body: found.body.unwrap_or_default(),
        }),
        _ => Err(CheckError(format!(
            "merged-not-read: the host says that pull request {pull} of {repo} is merged and does not name its merged commit and its size. Next step: run the command again."
        ))),
    }
}

/// Only a push of the trusted workflow on the base branch of this repository is proof or failure.
fn counts(run: &Run, repo: &str, base: &str) -> bool {
    run.path == jobs::WORKFLOW
        && run.event == "push"
        && run.head_branch.as_deref() == Some(base)
        && is_object_id(&run.head_sha)
        && run
            .head_repository
            .as_ref()
            .is_some_and(|named| named.full_name.eq_ignore_ascii_case(repo))
}

fn host_job(found: &[Job], name: &str, commit: &str, staged: bool) -> Result<String, String> {
    let mut named = found.iter().filter(|job| job.name == name);
    let job = match (named.next(), named.next()) {
        (Some(job), None) => job,
        (None, _) => return Err(format!("it has no job {name}")),
        _ => return Err(format!("it has two jobs named {name}")),
    };
    if job.head_sha != commit {
        return Err(format!("job {name} ran for another commit"));
    }
    if job.status != "completed" {
        return Err(format!("job {name} did not end"));
    }
    match job.conclusion.as_deref() {
        Some("success") => Ok(format!("job {name} succeeded")),
        Some("skipped") if staged => Ok(format!(
            "job {name} skipped, which the workflow does only when job {} said covered or nothing",
            jobs::STAGE_HOST
        )),
        Some("skipped") => Err(format!(
            "job {name} was skipped, and job {} did not succeed, so nothing says that it is covered",
            jobs::STAGE_HOST
        )),
        other => Err(format!(
            "job {name} ended in {}",
            other.unwrap_or("no result").escape_default()
        )),
    }
}

impl Judge<'_> {
    fn say(&mut self, note: String) {
        if !self.said.contains(&note) {
            eprintln!("hard-eng delivered: {note}");
            self.said.insert(note);
        }
    }

    fn verdict(&mut self, run: &Run) -> Result<Told, CheckError> {
        let name = format!("run {} attempt {}", run.id, run.run_attempt);
        if run.status != "completed" {
            let status = run.status.escape_default();
            return Ok((State::Waiting, format!("{name} is {status}")));
        }
        match run.conclusion.as_deref() {
            Some("success") => {}
            Some("cancelled") => return Ok((State::Cancelled, format!("{name} was cancelled"))),
            other => {
                let word = other.unwrap_or("no result").escape_default();
                return Ok((State::Failed, format!("{name} ended in {word}")));
            }
        }
        if let Some(told) = self.jobs.get(&(run.id, run.run_attempt)) {
            return Ok(told.clone());
        }
        let found = self.host.jobs(&self.config.repo, run.id, run.run_attempt)?;
        let staged = host_job(&found, jobs::STAGE_HOST, &run.head_sha, false).is_ok();
        let hosts = [jobs::CHECK_HOST, jobs::VERIFY_HOST];
        let judged: Result<Vec<String>, String> = hosts
            .iter()
            .map(|host| host_job(&found, host, &run.head_sha, staged))
            .collect();
        let told = match judged {
            Ok(rests) => (
                State::Passed,
                format!("{name} succeeded: {}", rests.join("; ")),
            ),
            Err(why) => (State::Failed, format!("{name} is no pass, because {why}")),
        };
        self.jobs.insert((run.id, run.run_attempt), told.clone());
        Ok(told)
    }

    fn look(&mut self) -> Result<Told, CheckError> {
        let (base, commit) = (self.merged.base.clone(), self.merged.commit.clone());
        let repo = &self.config.repo;
        let newest = self
            .host
            .runs(repo, &commit, "push")?
            .into_iter()
            .filter(|run| counts(run, repo, &base) && run.head_sha == commit)
            .max_by_key(|run| run.id);
        let Some(run) = newest else {
            return Ok((
                State::Waiting,
                format!(
                    "on {base} there is no push run of {} for the merge commit {commit} yet. If none comes, check that the push trigger of the workflow names {base}, which hard-eng install writes when origin/HEAD names it",
                    jobs::WORKFLOW
                ),
            ));
        };
        let (state, why) = self.verdict(&run)?;
        let why = format!("on {base}, the push for the merge commit {commit}: {why}");
        if matches!(state, State::Passed | State::Waiting) {
            return Ok((state, why));
        }
        self.say(format!(
            "{}: {why}; judging the later commits of {base} that hold it",
            state.word()
        ));
        self.later(run.id, state, why)
    }

    fn here(&self, commit: &str) -> Result<(), CheckError> {
        git::resolve(&self.config.root, commit).map(drop).map_err(|error| {
            CheckError(format!(
                "not-in-checkout: the commit {commit} is not in this checkout ({error}), so it is not known if it stands for the merge commit. Next step: git fetch origin {}, then run the command again.",
                self.merged.base
            ))
        })
    }

    fn later(&mut self, since: u64, first: State, why: String) -> Result<Told, CheckError> {
        let (base, merge) = (self.merged.base.clone(), self.merged.commit.clone());
        let repo = &self.config.repo;
        let mut newest: BTreeMap<String, Run> = BTreeMap::new();
        for run in self.host.branch_pushes(repo, &base, since)? {
            if !counts(&run, repo, &base) || run.id <= since || run.head_sha == merge {
                continue;
            }
            if newest
                .get(&run.head_sha)
                .is_none_or(|kept| kept.id < run.id)
            {
                newest.insert(run.head_sha.clone(), run);
            }
        }
        if newest.is_empty() {
            return Ok((
                first,
                format!("{why}, and there is no newer push run on {base}"),
            ));
        }
        let mut later: Vec<Run> = newest.into_values().collect();
        later.sort_by_key(|run| run.id);
        let mut pending = None;
        let mut failed = first == State::Failed;
        let mut last = String::new();
        // By path, the content that a passing run judged.
        let mut judged = BTreeMap::new();
        for run in &later {
            let sha = &run.head_sha;
            self.here(&merge)?;
            self.here(sha)?;
            if git::merge_base(&self.config.root, &merge, sha)
                .ok()
                .as_ref()
                != Some(&merge)
            {
                last = format!(
                    "run {} of {sha} does not hold the merge commit, so it does not count",
                    run.id
                );
                self.say(format!("not-holding: {last}"));
                continue;
            }
            let (state, told) = self.verdict(run)?;
            let told = format!("on {base}, the later commit {sha}: {told}");
            match state {
                State::Waiting | State::Unseen => {
                    pending.get_or_insert(told);
                }
                State::Passed => {
                    judged.extend(self.touched(sha)?);
                    let Landed {
                        changed, back, now, ..
                    } = self.landed(sha)?;
                    if !back.is_empty() && back.len() == changed.len() {
                        last = format!(
                            "at commit {sha} every path that the pull request changed is back to its content before the merge, so its run does not count"
                        );
                        self.say(format!("reverted: {last}"));
                        continue;
                    }
                    if !back.is_empty() {
                        self.say(format!(
                            "partly-back: at commit {sha} these paths are back to their content before the merge: {}",
                            back.join(", ").escape_default()
                        ));
                    }
                    let open: Vec<&str> = changed
                        .iter()
                        .filter(|path| {
                            !back.contains(path)
                                && judged.get(*path) != Some(&now.get(*path).cloned())
                        })
                        .map(String::as_str)
                        .collect();
                    if open.is_empty() {
                        return Ok((
                            State::Passed,
                            format!("{told}; the commit holds the merge commit {merge}"),
                        ));
                    }
                    last = format!(
                        "{told}, but a push run judges the change of its own push only, and these paths of the pull request were not judged again: {}",
                        open.join(", ").escape_default()
                    );
                    self.say(format!("narrow: {last}"));
                }
                State::Failed | State::Cancelled => {
                    failed |= state == State::Failed;
                    self.say(format!("{}: {told}", state.word()));
                    last = told;
                }
            }
        }
        if let Some(told) = pending {
            return Ok((State::Waiting, told));
        }
        let state = if failed {
            State::Failed
        } else {
            State::Cancelled
        };
        let before = self.landed(&merge)?.before;
        Ok((
            state,
            format!(
                "{why}, and no later push run on {base} stands for it. The last: {last}. Next step: if the merged change is sound, start its run again on the host. Else repair it, and judge the whole change on {base} with `hard-eng check --base {before}` and `hard-eng verify --base {before}`."
            ),
        ))
    }

    /// If each command of `delivery` sees the merge commit live, or a later commit that holds it.
    fn live(&mut self, why: String) -> Result<Told, CheckError> {
        let base = self.merged.base.clone();
        let steps = live_version::steps(self.config, &base)?;
        if steps.is_empty() {
            return Ok((
                State::Unseen,
                format!(
                    "{why}. hard-eng.json names no command in `delivery` for {base}, so it is not known what runs live"
                ),
            ));
        }
        let mut seen = Vec::new();
        for step in steps {
            let name = step.name.escape_default();
            let live = live_version::seen(self.config, &step, &self.merged.commit)?;
            let fault = match &live {
                Ok(live) => self.not_live(live)?,
                Err(fault) => Some(fault.clone()),
            };
            if let Some(fault) = fault {
                return Ok((
                    State::Failed,
                    format!(
                        "{why}, but the live version is not proved by {name}: {fault}. Next step: look at the run of the deploy. When it still runs, run this command again after its end"
                    ),
                ));
            }
            seen.push(format!("{name} sees {} live", live.unwrap_or_default()));
        }
        Ok((State::Passed, [vec![why], seen].concat().join("; ")))
    }

    fn not_live(&mut self, live: &str) -> Result<Option<String>, CheckError> {
        let merge = self.merged.commit.clone();
        if live == merge {
            return Ok(None);
        }
        self.here(&merge)?;
        self.here(live)?;
        let root = &self.config.root;
        let holds = |commit: &str, older: &str| {
            git::merge_base(root, older, commit).is_ok_and(|found| found == older)
        };
        if !holds(live, &merge) {
            return Ok(Some(format!(
                "the commit {live} is live, and it does not hold the merge commit {merge}"
            )));
        }
        let base = &self.merged.base;
        let tip = git::resolve(root, &format!("refs/remotes/origin/{base}"));
        if !tip.is_ok_and(|tip| holds(&tip, live)) {
            return Ok(Some(format!(
                "the commit {live} is live, and `origin/{base}` of this checkout does not hold it. When it is new there: git fetch origin {base}"
            )));
        }
        let Landed { changed, back, .. } = self.landed(live)?;
        Ok((!back.is_empty() && back.len() == changed.len()).then(|| {
            format!("the commit {live} is live, and it holds the paths of the pull request as they were before the merge")
        }))
    }

    fn paths(&mut self) -> Result<Vec<String>, CheckError> {
        if let Some(paths) = &self.paths {
            return Ok(paths.clone());
        }
        let Config { repo, pull, .. } = self.config;
        let files = self.host.changed_files(repo, *pull)?;
        if files.len() as u64 != self.merged.files {
            return Err(CheckError(format!(
                "files-not-read: the host counts {} changed files and lists {}, so a revert cannot be ruled out. Next step: a person compares the base branch with the pull request.",
                self.merged.files,
                files.len()
            )));
        }
        let paths: BTreeSet<String> = files
            .into_iter()
            .flat_map(|file| [Some(file.filename), file.previous_filename])
            .flatten()
            .collect();
        let paths: Vec<String> = paths.into_iter().collect();
        self.paths = Some(paths.clone());
        Ok(paths)
    }

    /// The paths of the pull request that a commit changes against its first parent, with their content in it.
    fn touched(&mut self, commit: &str) -> Result<BTreeMap<String, Option<String>>, CheckError> {
        let paths = self.paths()?;
        let root = &self.config.root;
        let parents = git::first_parents(root, commit, 1)?;
        let old = match parents.first() {
            Some(parent) => git::entries_at(root, parent, &paths)?,
            None => BTreeMap::new(),
        };
        let new = git::entries_at(root, commit, &paths)?;
        let changed = paths
            .into_iter()
            .filter(|path| old.get(path) != new.get(path));
        Ok(changed
            .map(|path| {
                let content = new.get(&path).cloned();
                (path, content)
            })
            .collect())
    }

    /// The paths that the pull request changed, and those that `later` holds as before the merge.
    /// Before the merge is any first parent within the size of the pull request, because a rebase
    /// merge makes one commit for each of its commits.
    fn landed(&mut self, later: &str) -> Result<Landed, CheckError> {
        let paths = self.paths()?;
        let root = &self.config.root;
        let merge = &self.merged.commit;
        let now = git::entries_at(root, later, &paths)?;
        let landed = git::entries_at(root, merge, &paths)?;
        let parents = git::first_parents(root, merge, self.merged.commits)?;
        let before = parents
            .iter()
            .map(|commit| git::entries_at(root, commit, &paths))
            .collect::<Result<Vec<_>, _>>()?;
        let changed: Vec<String> = paths
            .into_iter()
            .filter(|path| before.iter().any(|old| old.get(path) != landed.get(path)))
            .collect();
        let back: Vec<String> = changed
            .iter()
            .filter(|path| {
                now.get(*path) != landed.get(*path)
                    && before.iter().any(|old| old.get(*path) == now.get(*path))
            })
            .cloned()
            .collect();
        let before = parents.last().unwrap_or(merge).clone();
        Ok(Landed {
            changed,
            back,
            now,
            before,
        })
    }
}

/// What a pull request changed on its base branch, seen from a later commit.
struct Landed {
    changed: Vec<String>,
    back: Vec<String>,
    /// By path, the content in the later commit.
    now: BTreeMap<String, String>,
    /// The commit of the base branch before the pull request.
    before: String,
}

fn run(config: &Config, host: &Host) -> Result<Told, CheckError> {
    let found = host.merged_pull(&config.repo, config.pull)?;
    let mut judge = Judge {
        config,
        host,
        merged: merged(config, found)?,
        jobs: BTreeMap::new(),
        paths: None,
        said: BTreeSet::new(),
    };
    let (state, why) = awaited(&mut judge)?;
    if state == State::Passed {
        let Config { repo, pull, .. } = config;
        let Merged { base, body, .. } = &judge.merged;
        let open = crate::closes::still_open(host, repo, base, body)?;
        if !open.is_empty() {
            let named: Vec<String> = open.iter().map(|number| format!("#{number}")).collect();
            return Err(CheckError(format!(
                "issues-open: pull request {pull} of {repo} is not delivered, because these issues of its closing lines are still open: {}. Next step: check that the change solves each one and close it, then run this command again.",
                named.join(", ")
            )));
        }
        return judge.live(why);
    }
    Ok((state, why))
}

fn awaited(judge: &mut Judge<'_>) -> Result<Told, CheckError> {
    let config = judge.config;
    let started = Instant::now();
    let mut told = String::new();
    loop {
        let (state, why) = judge.look()?;
        if state != State::Waiting || config.wait.is_zero() {
            return Ok((state, why));
        }
        let left = config.wait.saturating_sub(started.elapsed());
        if left.is_zero() {
            let seconds = config.wait.as_secs();
            return Ok((
                state,
                format!("{why} (the wait of {seconds} seconds ended)"),
            ));
        }
        if told != why {
            eprintln!("hard-eng delivered: {}: {why}", state.word());
            told = why;
        }
        std::thread::sleep(config.step.min(left));
    }
}

pub fn command(words: &[&str]) -> ExitCode {
    let config = match cli::parse_decide(words, "delivered") {
        Ok(config) => config,
        Err(problem) => {
            eprintln!(
                "hard-eng: {problem}\nusage: hard-eng {}",
                cli::usage_of("delivered")
            );
            return ExitCode::from(2);
        }
    };
    let told = cli::access(RIGHTS).map_err(CheckError).and_then(|access| {
        run(
            &config,
            &Host::new(access.api, access.loopback, access.token),
        )
    });
    let Config { repo, pull, .. } = &config;
    match told {
        Ok((State::Passed, why)) => {
            println!(
                "hard-eng delivered: passed: pull request {pull} of {repo} is delivered; {why}"
            );
            ExitCode::SUCCESS
        }
        Ok((State::Unseen, why)) => {
            println!(
                "hard-eng delivered: {}: pull request {pull} of {repo} is merged and its checks passed; {why}",
                State::Unseen.word()
            );
            ExitCode::SUCCESS
        }
        Ok((state, why)) => {
            eprintln!(
                "hard-eng delivered: {}: pull request {pull} of {repo}: {why}",
                state.word()
            );
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("hard-eng delivered: {error}");
            ExitCode::FAILURE
        }
    }
}
