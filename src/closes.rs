use crate::cli;
use crate::host::{Host, MergedPull, is_repo_name};
use crate::work::CheckError;
use fancy_regex::Regex;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;
use std::sync::LazyLock;

const USAGE: &str =
    "usage: hard-eng request closes https://github.com/<owner>/<name>/pull/<number>";
const RIGHTS: &str = "read pull requests and issues";

/// A whole line that names one issue with a closing word or with `Refs`.
static LINE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:(?P<refs>refs)|close[sd]?|fix(?:es|ed)?|resolve[sd]?)(?:\s*:\s*|\s+)(?:(?P<repo>[\w.-]+/[\w.-]+)?#|GH-|https://github\.com/(?P<at>[\w.-]+/[\w.-]+)/issues/)(?P<number>[0-9]{1,9})\.?$",
    )
    .ok()
});

/// The text that a reader sees as running text or list items, with its lines.
fn said(body: &str) -> String {
    let mut text = String::new();
    let mut unsaid = 0_usize;
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM;
    for event in Parser::new_ext(body, options) {
        match event {
            Event::Start(
                Tag::CodeBlock(_)
                | Tag::BlockQuote(_)
                | Tag::Heading { .. }
                | Tag::Table(_)
                | Tag::Strikethrough
                | Tag::Image { .. },
            ) => {
                text.push('\0');
                unsaid += 1;
            }
            Event::End(
                TagEnd::CodeBlock
                | TagEnd::BlockQuote(_)
                | TagEnd::Heading(_)
                | TagEnd::Table
                | TagEnd::Strikethrough
                | TagEnd::Image,
            ) => unsaid = unsaid.saturating_sub(1),
            Event::Start(Tag::Paragraph | Tag::List(_) | Tag::Item)
            | Event::End(TagEnd::Paragraph | TagEnd::List(_) | TagEnd::Item)
            | Event::SoftBreak
            | Event::HardBreak => text.push('\n'),
            Event::Text(part) if unsaid == 0 => text.push_str(&part),
            // An open box is work that is not done.
            Event::TaskListMarker(false) => text.push('\0'),
            Event::Code(_) | Event::Html(_) | Event::InlineHtml(_) => text.push('\0'),
            _ => {}
        }
    }
    text
}

/// The issues of `repo` that a line of its own in `body` closes, and with `refs` also names.
fn lines(body: &str, repo: &str, refs: bool) -> BTreeSet<u64> {
    let Some(line) = LINE.as_ref() else {
        return BTreeSet::new();
    };
    said(body)
        .lines()
        .filter_map(|one| line.captures(one.trim()).ok().flatten())
        .filter(|found| refs || found.name("refs").is_none())
        .filter(|found| {
            let named = found.name("repo").or_else(|| found.name("at"));
            named.is_none_or(|named| named.as_str().eq_ignore_ascii_case(repo))
        })
        .filter_map(|found| found.name("number")?.as_str().parse().ok())
        .collect()
}

/// The numbers that are issues and not pull requests, each with its state.
fn issues(
    host: &Host,
    repo: &str,
    numbers: BTreeSet<u64>,
) -> Result<Vec<(u64, String)>, CheckError> {
    let mut found = Vec::new();
    for number in numbers {
        let issue = host.issue(repo, number).map_err(|error| {
            CheckError(format!(
                "issue-not-read: {error} The token also needs issues: read."
            ))
        })?;
        if issue.pull_request.is_none() {
            found.push((number, issue.state));
        }
    }
    Ok(found)
}

/// The issues that a merged request into the default branch closes and that are still open.
pub(crate) fn still_open(
    host: &Host,
    repo: &str,
    base: &str,
    body: &str,
) -> Result<Vec<u64>, CheckError> {
    let closed = lines(body, repo, false);
    if closed.is_empty() || host.default_branch(repo)? != base {
        return Ok(Vec::new());
    }
    let open = issues(host, repo, closed)?.into_iter();
    Ok(open
        .filter(|(_, state)| state != "closed")
        .map(|(number, _)| number)
        .collect())
}

struct Release {
    numbers: Vec<u64>,
    commits: usize,
    /// The commits that no merged request brought.
    alone: usize,
}

fn release(host: &Host, repo: &str, pull: u64) -> Result<Release, CheckError> {
    let MergedPull { base, commits, .. } = host.merged_pull(repo, pull)?;
    let default = host.default_branch(repo)?;
    if base.git_ref != default {
        return Err(CheckError(format!(
            "not-default: pull request {pull} of {repo} goes into `{}`, and a closing word works only into the default branch `{}`. Next step: give the address of the release.",
            base.git_ref.escape_default(),
            default.escape_default()
        )));
    }
    let listed = host.pull_commits(repo, pull)?;
    if commits != Some(listed.len() as u64) {
        let counted = commits.map_or_else(|| "an unknown number of".into(), |n| n.to_string());
        return Err(CheckError(format!(
            "commits-not-read: the host counts {counted} commits and lists {}, so the request is not read whole. The host lists at most 250. Next step: a person writes the closing lines.",
            listed.len()
        )));
    }
    let own = base.repo.and_then(|named| named.id);
    let mut bodies = BTreeMap::new();
    let mut alone = 0;
    for commit in &listed {
        let mut brought = false;
        for found in host.commit_pulls(repo, &commit.sha)? {
            let into = found.base.repo.as_ref().and_then(|end| end.id);
            if found.number != pull && found.merged_at.is_some() && into == own {
                brought = true;
                bodies.insert(found.number, found.body.unwrap_or_default());
            }
        }
        alone += usize::from(!brought);
    }
    let named = bodies
        .values()
        .flat_map(|body| lines(body, repo, true))
        .collect();
    let numbers = issues(host, repo, named)?;
    Ok(Release {
        numbers: numbers.into_iter().map(|(number, _)| number).collect(),
        commits: listed.len(),
        alone,
    })
}

fn address(given: &str) -> Option<(String, u64)> {
    let path = given.strip_prefix("https://github.com/")?;
    let (repo, number) = path
        .strip_suffix('/')
        .unwrap_or(path)
        .split_once("/pull/")?;
    let number = number.parse().ok().filter(|number| *number > 0)?;
    is_repo_name(repo).then(|| (repo.to_owned(), number))
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let &[given] = words else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let Some((repo, pull)) = address(given) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let told = cli::access(RIGHTS).map_err(CheckError).and_then(|access| {
        let host = Host::new(access.api, access.loopback, access.token);
        release(&host, &repo, pull)
    });
    match told {
        Ok(found) => {
            if found.alone > 0 {
                eprintln!(
                    "hard-eng request closes: {} of {} commits have no merged request, so nothing is read for them",
                    found.alone, found.commits
                );
            }
            if found.numbers.is_empty() {
                eprintln!("hard-eng request closes: the merged requests name no issue");
            }
            for number in found.numbers {
                println!("Closes #{number}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("hard-eng request closes: {error}");
            ExitCode::FAILURE
        }
    }
}
