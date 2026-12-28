use crate::cli;
use crate::decide;
use crate::decision::Decision;
use crate::forms::is_object_id;
use crate::git;
use crate::gitlab;
use crate::host::{Host, Run};
use crate::host_write::{MergePull, Put, WriteHost};
use crate::merged_branch::{self, Judged, Stands, Step};
use crate::plain::one_line;
use crate::settled_review::Settled;
use crate::tidy::{self, By};
use crate::tidy_merged::{self, Turn};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const NOTHING: &str = "Nothing was merged.";
const RIGHTS: &str =
    "merge pull requests (contents: write) and read pull requests, actions, checks and statuses";
/// The host has this long to answer for the branches. What is left waits for a later merge.
const BRANCH_TIME: Duration = Duration::from_secs(5);
/// How many branches that something still needed are asked for again.
const ASKED_AGAIN: usize = 3;
const UNPROVED: &str = "The cause is not proved beyond what the host says.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Rebase,
    Merge,
    Squash,
}

impl Method {
    fn from_word(word: &str) -> Option<Method> {
        [Method::Rebase, Method::Merge, Method::Squash]
            .into_iter()
            .find(|method| method.word() == word)
    }

    pub fn word(self) -> &'static str {
        match self {
            Method::Rebase => "rebase",
            Method::Merge => "merge",
            Method::Squash => "squash",
        }
    }
}

struct Landing<'a> {
    config: &'a decide::Config,
    method: Method,
    host: &'a WriteHost,
    head: &'a str,
}

type Told = Result<String, Vec<String>>;

/// What was told about a merge, the head that was merged and the base commit before it.
pub(crate) type Landed = Result<(String, String, String), Vec<String>>;

pub fn run(config: &decide::Config, method: Method, reader: &Host, host: &WriteHost) -> Landed {
    let judged = decide::run(config, reader).map_err(|error| not_merged(error.to_string()))?;
    passed(&judged.decision)?;
    let landing = Landing {
        config,
        method,
        host,
        head: &judged.head,
    };
    let branch = landing.may_start(&judged.base).map_err(not_merged)?;
    let tree = git::tree_of(&config.root, &judged.head).map_err(|error| not_merged(error.0))?;
    let commit = landing.merged_commit()?;
    let told = landing.read_back(&commit, &tree)?;
    let told = format!("{told}. {}", still_to_come(config, &branch));
    let line = told + &stood_in(&judged.settled);
    Ok((line, judged.head, judged.base))
}

/// What stood in for a review or for an eval of this head.
pub(crate) fn stood_in(settled: &Settled) -> String {
    let review = (!settled.is_read).then_some(settled.review.as_str());
    let eval = settled.is_eval_waived.then_some(settled.eval.trim());
    let said: Vec<&str> = review.into_iter().chain(eval).collect();
    if said.is_empty() {
        return String::new();
    }
    format!(". {}", said.join(" "))
}

#[test]
fn a_yes_that_stood_in_for_a_review_or_an_eval_is_told() {
    let told = |is_read, is_eval_waived| {
        stood_in(&Settled {
            is_read,
            is_eval_waived,
            review: "Review: none.".into(),
            eval: " Eval: stale.".into(),
            ..Settled::default()
        })
    };
    assert_eq!(told(true, false), "");
    assert_eq!(told(false, false), ". Review: none.");
    assert_eq!(told(true, true), ". Eval: stale.");
    assert_eq!(told(false, true), ". Review: none. Eval: stale.");
}

pub(crate) fn passed(decision: &Decision) -> Result<(), Vec<String>> {
    match decision {
        Decision::Allow => Ok(()),
        Decision::NothingExpected => Err(not_merged(
            "no-check: no check job is expected for these paths, so no check judged this head. Next step: a person reads the change and merges it.".into(),
        )),
        Decision::Refuse(refusals) => {
            let mut lines: Vec<String> = refusals.iter().map(ToString::to_string).collect();
            lines.push(NOTHING.into());
            Err(lines)
        }
    }
}

fn still_to_come(config: &decide::Config, branch: &str) -> String {
    let decide::Config {
        repo, pull, root, ..
    } = config;
    let root = git::root_flag(root);
    format!(
        "The run of the base branch {} on it is still to come: `hard-eng delivered --repo {repo} --pr {pull}{root}`",
        branch.escape_default()
    )
}

/// A job that a clock starts fails where nobody looks, so a merge names each one that is red.
fn red_schedules(repo: &str, reader: &Host) -> Vec<String> {
    let runs = match reader.scheduled(repo) {
        Ok(runs) => runs,
        Err(error) => return vec![format!("not checked: the scheduled workflows: {error}")],
    };
    let mut by_file: BTreeMap<&str, Vec<&Run>> = BTreeMap::new();
    for run in runs.iter().filter(|run| run.event == "schedule") {
        by_file.entry(&run.path).or_default().push(run);
    }
    let is_red = |run: &&&Run| {
        matches!(
            run.conclusion.as_deref(),
            Some("failure" | "timed_out" | "startup_failure")
        )
    };
    let red = by_file.into_iter().filter_map(|(file, mut runs)| {
        runs.sort_by_key(|run| Reverse(run.id));
        let count = runs.iter().take_while(is_red).count();
        let newest = runs.first().filter(|_| count > 0)?;
        let times = if count == 1 { "run" } else { "runs in a row" };
        Some(format!(
            "The scheduled workflow {} is red: its last {count} {times} failed, the newest is run {}. Next step: `gh run view {} --repo {repo} --log-failed`",
            file.escape_default(),
            newest.id,
            newest.id
        ))
    });
    red.collect()
}

pub(crate) fn not_merged(why: String) -> Vec<String> {
    vec![why, NOTHING.into()]
}

impl Landing<'_> {
    fn only_owner(&self, found: &MergePull) -> Option<String> {
        let repo = &self.config.repo;
        let branch = &found.base.git_ref;
        let author = &found.user.as_ref()?.login;
        let proved = self.host.only_the_author_could_review(repo, branch, author);
        matches!(proved, Ok(true)).then(|| format!(
            "review-only-owner: the base branch {branch:?} asks for an approving review, and {author:?}, who wrote the pull request, is the only account that can write to {repo}. Nobody can approve their own pull request, and hard-eng never uses an administrator's bypass. Next step for a person: give a second account write access and let it approve, then run the command again."
        ))
    }

    fn may_start(&self, base: &str) -> Result<String, String> {
        const UPDATE: &str = "Next step: bring the branch up to date with its base branch, push, let the checks run, then run the command again.";
        let decide::Config {
            repo, pull, root, ..
        } = self.config;
        let found = self.host.pull(repo, *pull).map_err(|error| error.0)?;
        if found.draft {
            return Err("draft: the pull request is a draft. Next step: mark it as ready for review, then run the command again.".into());
        }
        let branch = &found.base.git_ref;
        if let Some(stack) = found
            .stack
            .as_ref()
            .filter(|stack| stack.base.git_ref != *branch)
        {
            let leave = stack.number.map_or_else(
                || "take it out of the stack on the pull request's page".to_owned(),
                |number| format!("take it out of the stack with gh api --method POST repos/{repo}/stacks/{number}/unstack"),
            );
            return Err(format!(
                "stack: the pull request is in a stack with base {:?}, and its own base is {branch:?}, so the rules and checks of the base of the stack apply to it, and no check here judged for them. Next step: {leave}, push a new commit, let the checks run, then run the command again.",
                stack.base.git_ref
            ));
        }
        let tip = self.host.tip(repo, branch).map_err(|error| error.0)?;
        if tip != base {
            return Err(format!(
                "base-moved: the base branch {branch:?} is at {tip:?}, and the checks ran against {base}. {UPDATE}"
            ));
        }
        if !git::merge_base(root, base, self.head).is_ok_and(|shared| shared == base) {
            return Err(format!(
                "behind: this checkout does not show that the head {} holds the base commit {base}, so the merge could give a tree that no check judged. If the checkout does not hold the whole history, fetch it with git fetch --unshallow. {UPDATE}",
                self.head
            ));
        }
        match found.mergeable_state.as_deref() {
            Some("blocked") => Err(self.only_owner(&found).unwrap_or_else(|| format!(
                "blocked: the host says that a rule of the base branch {branch:?} is not met. {UNPROVED} The merge was not asked for, because a token with a right to bypass would pass the rule. Next step: open the pull request's page, meet the rule that it names, then run the command again."
            ))),
            Some("unknown") | None => Err("not-computed: the host has not yet worked out if the pull request can be merged. Next step: run the command again.".into()),
            Some("clean" | "unstable" | "has_hooks" | "behind" | "dirty" | "draft") => Ok(branch.clone()),
            Some(other) => Err(format!(
                "state-unknown: the host gives the state {other:?} of the pull request, which hard-eng does not know, so the merge was not asked for. Next step: open the pull request's page."
            )),
        }
    }

    fn merged_commit(&self) -> Result<String, Vec<String>> {
        let decide::Config { repo, pull, .. } = self.config;
        let (unclear, refused) = match self.host.merge(repo, *pull, self.head, self.method.word()) {
            Put::Merged(commit) => return Ok(commit),
            Put::Refused { status, message } => (
                format!("the host answered {status} with {message}"),
                Some(status),
            ),
            Put::Unclear(what) => (what, None),
        };
        match self.host.pull(repo, *pull) {
            Ok(found) if !found.merged => {
                if let Some(why) = refused.filter(|status| *status == 405).and_then(|_| self.only_owner(&found)) {
                    return Err(vec![why, format!("{unclear}.")]);
                }
                Err(vec![refused.map_or_else(|| format!(
                "merge-not-seen: {unclear}, and the pull request says that it is not merged. The host can still finish a request that it took. Next step: open the pull request's page; if it is still open there, run the command again."
            ), |status| format!(
                "merge-refused: {unclear}, and the pull request then said that it is not merged. {UNPROVED} Next step: {}",
                step(status)
            ))])
            }
            Ok(found) => found.merge_commit_sha.filter(|id| is_object_id(id)).ok_or_else(|| {
                vec![format!(
                    "merged-not-read: The merge happened ({unclear}), and the host names no merged commit, so it is not known if the base branch holds the tree that the checks judged. {}",
                    look(self.head)
                )]
            }),
            Err(error) => Err(vec![format!(
                "merge-unknown: {unclear}, and the pull request cannot be read ({error}), so it is not known if the merge happened. Next step: open the pull request's page. If it is open there, run the command again. If it is merged there, compare the tree of the merged commit with the tree of {}.",
                self.head
            )]),
        }
    }

    fn read_back(&self, commit: &str, tree: &str) -> Told {
        let decide::Config { repo, pull, .. } = self.config;
        let landed = self.host.tree(repo, commit).map_err(|error| {
            vec![format!(
                "merged-not-read: The merge happened as {commit}, and its tree cannot be read ({error}), so it is not known if the base branch holds the tree that the checks judged. {}",
                look(self.head)
            )]
        })?;
        if landed != tree {
            return Err(vec![format!(
                "merged-other-tree: The merge happened as {commit}, and the base branch now holds the tree {landed:?} that no check judged; the checks judged the tree {tree}. Next step: run the checks on the base branch now, and revert the merge if they fail."
            )]);
        }
        Ok(format!(
            "hard-eng merge: pull request {pull} of {repo} is merged as {commit}; its tree {tree} is the tree that the checks judged"
        ))
    }
}

fn look(head: &str) -> String {
    format!(
        "Next step: fetch the base branch and compare the tree of the merged commit with the tree of {head}: git rev-parse '<commit>^{{tree}}' prints a tree."
    )
}

fn step(status: u16) -> &'static str {
    match status {
        403 => {
            "give the token the right contents: write, or wait when the message names a rate limit; then run the command again."
        }
        404 => {
            "check --repo and --pr, and that the token may write to the repository (contents: write)."
        }
        405 => {
            "read the message. If a merge is already in progress, wait, then open the pull request's page to see its result. Else use a --method that the repository allows, or meet the rule of the base branch that the message names, and run the command again."
        }
        409 => {
            "the head commit or the base branch changed after the checks; let the checks run on the newest head, then run the command again."
        }
        _ => "read the message, and open the pull request's page to see what blocks the merge.",
    }
}

/// Asks the host for the branch of one merged request.
type Settle = Box<dyn Fn(&Path, u64, &str, &dyn Fn(Step)) -> Result<Judged, String> + Send + Sync>;

/// What is known of one branch when the time is over.
#[derive(Default)]
struct Heard {
    branch: String,
    is_deleting: bool,
    answer: Option<Result<Judged, String>>,
}

/// The branch of this request and of earlier ones that were still needed go when nobody needs them. Nothing here can undo a merge.
fn clean_up(config: &decide::Config, head: &str, base: &str, settle: Settle) -> Vec<String> {
    let decide::Config {
        root, repo, pull, ..
    } = config;
    let waiting = git::common_dir(root).map(|common| tidy_merged::notes(&common));
    let waiting = waiting.unwrap_or_default().into_iter().rev();
    let again = waiting.filter(|note| !note.may_go() && note.repo == *repo && note.pull != *pull);
    let asked: Vec<(u64, String)> = std::iter::once((*pull, head.to_owned()))
        .chain(again.take(ASKED_AGAIN).map(|note| (note.pull, note.head)))
        .collect();
    let mut lines = Vec::new();
    let mut by = By::Hand;
    let mut own = None;
    let heard = heard(root, &asked, settle);
    for (at, (one, (pull, head))) in heard.into_iter().zip(&asked).enumerate() {
        let is_own = at == 0;
        let turn = if is_own { Turn::Own } else { Turn::Again };
        let silent = || "the host did not say in time who needs it".to_owned();
        let is_unknown = one.is_deleting && !matches!(one.answer, Some(Ok(_)));
        let (branch, stands) = match one.answer {
            Some(Ok(judged)) => judged,
            // An earlier one stays as its note has it.
            _ if !is_own && !is_unknown => continue,
            Some(Err(why)) => (one.branch, Stands::Needed(why)),
            None => (one.branch, Stands::Needed(silent())),
        };
        let line = if is_unknown {
            Some(format!(
                "hard-eng merge: it is not known if the branch {} is deleted on the host. {}",
                branch.escape_default(),
                back(&branch, head)
            ))
        } else {
            told(&branch, head, &stands).filter(|_| is_own || stands == Stands::Deleted)
        };
        lines.extend(line);
        match tidy_merged::merged(root, turn, (repo, *pull, head), &branch, &stands) {
            Ok(true) if is_own && !matches!(stands, Stands::Needed(_)) => {
                by = By::Itself;
                own = tidy_merged::waits(root, &branch);
            }
            Ok(_) => {}
            Err(problem) => lines.push(format!(
                "hard-eng merge: this machine was not cleaned up: {problem}"
            )),
        }
    }
    let here = std::env::current_dir().ok();
    let done = here.and_then(|here| tidy::after_merge(&here, head, base, by));
    lines.extend(done.or(own));
    lines.extend(tidy_merged::left(root));
    lines
}

/// Asks for all branches at the same time, and gives what was heard when the time is over.
fn heard(root: &Path, asked: &[(u64, String)], settle: Settle) -> Vec<Heard> {
    enum Word {
        Step(Step),
        Answer(Result<Judged, String>),
    }
    let (done, words) = mpsc::channel();
    let (folder, questions) = (root.to_owned(), asked.to_vec());
    std::thread::spawn(move || {
        std::thread::scope(|scope| {
            for (at, (pull, head)) in questions.iter().enumerate() {
                let (done, settle, folder) = (done.clone(), &settle, &folder);
                scope.spawn(move || {
                    let says = |step| done.send((at, Word::Step(step))).unwrap_or_default();
                    let answer = settle(folder, *pull, head, &says);
                    done.send((at, Word::Answer(answer))).ok()
                });
            }
        });
    });
    let until = Instant::now() + BRANCH_TIME;
    let mut all: Vec<Heard> = asked.iter().map(|_| Heard::default()).collect();
    while all.iter().any(|one| one.answer.is_none()) {
        let left = until.saturating_duration_since(Instant::now());
        let Ok((at, word)) = words.recv_timeout(left) else {
            break;
        };
        let Some(one) = all.get_mut(at) else {
            break;
        };
        match word {
            Word::Step(Step::Named(branch)) => one.branch = branch,
            Word::Step(Step::Deleting) => one.is_deleting = true,
            Word::Answer(answer) => one.answer = Some(answer),
        }
    }
    all
}

/// The command that makes the branch again. A name can hold words of a shell.
fn back(branch: &str, head: &str) -> String {
    let place = git::shell_word(Path::new(&format!("{head}:refs/heads/{branch}")));
    format!("`git push origin {place}` brings it back.")
}

fn told(branch: &str, head: &str, stands: &Stands) -> Option<String> {
    let name = if branch.is_empty() {
        "of the pull request".to_owned()
    } else {
        branch.escape_default().to_string()
    };
    let stays = |why: &str| {
        Some(format!(
            "hard-eng merge: the branch {name} stays: {}.",
            one_line(why)
        ))
    };
    match stands {
        Stands::Gone | Stands::Lasting(None) => None,
        Stands::Deleted => Some(format!(
            "hard-eng merge: the branch {name} is deleted on the host. {}",
            back(branch, head)
        )),
        Stands::NotOurs(why) if why.is_empty() => None,
        Stands::NotOurs(why) | Stands::Needed(why) | Stands::Lasting(Some(why)) => stays(why),
    }
}

type Parsed = (decide::Config, Method, Option<gitlab::Address>);

fn parse(words: &[&str]) -> Result<Parsed, String> {
    let mut method = None;
    let mut rest = Vec::new();
    for pair in words.chunks(2) {
        match *pair {
            ["--method", word] => {
                if method.replace(word).is_some() {
                    return Err("--method is given twice".into());
                }
            }
            _ => rest.extend_from_slice(pair),
        }
    }
    let (config, address) = cli::parse_witnessed(&rest, "merge")?;
    let word = method.ok_or("--method is required: rebase, merge or squash")?;
    let method = Method::from_word(word).ok_or_else(|| {
        format!("--method is {word:?}, and only rebase, merge or squash is known")
    })?;
    Ok((config, method, address))
}

pub fn command(words: &[&str]) -> ExitCode {
    let (config, method, address) = match parse(words) {
        Ok(parsed) => parsed,
        Err(problem) => {
            eprintln!(
                "hard-eng: {problem}\nusage: hard-eng {}",
                cli::usage_of("merge")
            );
            return ExitCode::from(2);
        }
    };
    let request = if address.is_some() {
        "merge request"
    } else {
        "pull request"
    };
    let mut red = Vec::new();
    let mut settle: Option<Settle> = None;
    let told = match address {
        Some(address) => cli::gitlab_host(address, "api")
            .map_err(not_merged)
            .and_then(|host| {
                let landed = gitlab::merge::run(&config, method, &host);
                let repo = config.repo.clone();
                settle = Some(Box::new(move |root, pull, head, says| {
                    gitlab::merge::settle(&host, root, (&repo, pull, head), says)
                }));
                landed
            }),
        None => cli::access(RIGHTS).map_err(not_merged).and_then(|access| {
            let reader = Host::new(access.api.clone(), access.loopback, access.token.clone());
            let host = WriteHost::new(access.api, access.loopback, access.token);
            let landed = run(&config, method, &reader, &host);
            if landed.is_ok() {
                red = red_schedules(&config.repo, &reader);
            }
            let repo = config.repo.clone();
            settle = Some(Box::new(move |root, pull, head, says| {
                merged_branch::settle(&host, root, (&repo, pull, head), says)
            }));
            landed
        }),
    };
    match told {
        Ok((line, head, base)) => {
            println!("{line}");
            for line in red {
                println!("{line}");
            }
            // The answer is out before the clean-up, so nothing that comes now can hide it.
            let mut out = std::io::stdout();
            out.flush().ok();
            for line in settle.map_or_else(Vec::new, |ask| clean_up(&config, &head, &base, ask)) {
                // A reader that left after the answer takes nothing from the merge.
                writeln!(out, "{line}").ok();
            }
            ExitCode::SUCCESS
        }
        Err(lines) => {
            for line in lines {
                eprintln!("{line}");
            }
            eprintln!(
                "hard-eng merge: stopped at {request} {} of {}",
                config.pull, config.repo
            );
            ExitCode::FAILURE
        }
    }
}
