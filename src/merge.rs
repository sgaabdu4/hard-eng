use crate::cli;
use crate::decide;
use crate::decision::Decision;
use crate::forms::is_object_id;
use crate::git;
use crate::host::Host;
use crate::host_write::{Put, WriteHost};
use std::process::ExitCode;

const NOTHING: &str = "Nothing was merged.";
const RIGHTS: &str = "merge pull requests (contents: write) and read pull requests and actions";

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

pub fn run(config: &decide::Config, method: Method, reader: &Host, host: &WriteHost) -> Told {
    let judged = decide::run(config, reader).map_err(|error| not_merged(error.to_string()))?;
    match &judged.decision {
        Decision::Allow => {}
        Decision::NothingExpected => {
            return Err(not_merged(
                "no-check: no check job is expected for these paths, so no check judged this head. Next step: a person reads the change and merges it.".into(),
            ));
        }
        Decision::Refuse(refusals) => {
            let mut lines: Vec<String> = refusals.iter().map(ToString::to_string).collect();
            lines.push(NOTHING.into());
            return Err(lines);
        }
    }
    let landing = Landing {
        config,
        method,
        host,
        head: &judged.head,
    };
    landing.may_start(&judged.base).map_err(not_merged)?;
    let tree = git::tree_of(&config.root, &judged.head).map_err(|error| not_merged(error.0))?;
    let commit = landing.merged_commit()?;
    let told = landing.read_back(&commit, &tree)?;
    Ok(if judged.settled.is_read {
        told
    } else {
        format!("{told}. {}", judged.settled.review)
    })
}

fn not_merged(why: String) -> Vec<String> {
    vec![why, NOTHING.into()]
}

impl Landing<'_> {
    fn may_start(&self, base: &str) -> Result<(), String> {
        const UPDATE: &str = "Next step: bring the branch up to date with its base branch, push, let the checks run, then run the command again.";
        let decide::Config {
            repo, pull, root, ..
        } = self.config;
        let found = self.host.pull(repo, *pull).map_err(|error| error.0)?;
        if found.draft {
            return Err("draft: the pull request is a draft. Next step: mark it as ready for review, then run the command again.".into());
        }
        let branch = &found.base.git_ref;
        let tip = self.host.tip(repo, branch).map_err(|error| error.0)?;
        if tip != base {
            return Err(format!(
                "base-moved: the base branch {branch:?} is at {tip:?}, and the checks ran against {base}. {UPDATE}"
            ));
        }
        match git::merge_base(root, base, self.head) {
            Ok(shared) if shared == base => Ok(()),
            _ => Err(format!(
                "behind: this checkout does not show that the head {} holds the base commit {base}, so the merge could give a tree that no check judged. If the checkout does not hold the whole history, fetch it with git fetch --unshallow. {UPDATE}",
                self.head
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
            Ok(found) if !found.merged => Err(vec![refused.map_or_else(|| format!(
                "merge-not-seen: {unclear}, and the pull request says that it is not merged. The host can still finish a request that it took. Next step: open the pull request's page; if it is still open there, run the command again."
            ), |status| format!(
                "merge-refused: {unclear}, and the pull request then said that it is not merged. Next step: {}",
                step(status)
            ))]),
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

fn parse(words: &[&str]) -> Result<(decide::Config, Method), String> {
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
    let config = cli::parse_decide(&rest, "merge")?;
    let word = method.ok_or("--method is required: rebase, merge or squash")?;
    let method = Method::from_word(word).ok_or_else(|| {
        format!("--method is {word:?}, and only rebase, merge or squash is known")
    })?;
    Ok((config, method))
}

pub fn command(words: &[&str]) -> ExitCode {
    let (config, method) = match parse(words) {
        Ok(parsed) => parsed,
        Err(problem) => {
            eprintln!("hard-eng: {problem}\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };
    let told = cli::access(RIGHTS).map_err(not_merged).and_then(|access| {
        let reader = Host::new(access.api.clone(), access.loopback, access.token.clone());
        let host = WriteHost::new(access.api, access.loopback, access.token);
        run(&config, method, &reader, &host)
    });
    match told {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(lines) => {
            for line in lines {
                eprintln!("{line}");
            }
            eprintln!(
                "hard-eng merge: stopped at pull request {} of {}",
                config.pull, config.repo
            );
            ExitCode::FAILURE
        }
    }
}
