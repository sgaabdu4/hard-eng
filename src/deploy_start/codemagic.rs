//! Store releases in the file of Codemagic. A run that a person starts, a clock and a tag are on purpose.
use super::expr::{Can, Pattern};
use super::names::Names;
use super::{Branch, Deploy, Deploys, OTHERS, Project, STORE_FILE, Start};
use std::collections::BTreeSet;
use yaml_serde::Value as Yaml;

const REQUESTS: [&str; 2] = ["pull_request", "pull_request_labeled"];
const PRODUCTION: &str = "production";
/// The host lets this variable win over the track of the file.
const TRACK: &str = "GOOGLE_PLAY_TRACK";

/// The end of a group and, for one in braces, that a comma parts it.
struct Group {
    end: &'static str,
    is_brace: bool,
}

/// The wildcards of the host as a pattern, `None` when one of them has no such form.
fn wildcard(text: &str) -> Option<Pattern> {
    let mut body = String::from("^");
    let mut open: Vec<Group> = Vec::new();
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        let is_group = "*?+@!".contains(c) && rest.next_if_eq(&'(').is_some();
        match c {
            '!' if is_group || body == "^" => return None,
            _ if is_group => {
                body.push_str("(?:");
                let end = match c {
                    '*' => ")*",
                    '?' => ")?",
                    '+' => ")+",
                    _ => ")",
                };
                open.push(Group {
                    end,
                    is_brace: false,
                });
            }
            '*' => body.push_str(".*"),
            '?' => body.push('.'),
            '[' => {
                let is_out = rest.next_if(|c| "!^".contains(*c)).is_some();
                body.push_str(if is_out { "[^" } else { "[" });
                loop {
                    match rest.next()? {
                        ']' => break,
                        // A class of characters by its name.
                        '[' if rest.peek().is_some_and(|c| ":=.".contains(*c)) => return None,
                        c @ ('[' | '\\' | '&' | '~') => body.extend(['\\', c]),
                        c => body.push(c),
                    }
                }
                body.push(']');
            }
            '{' => {
                body.push_str("(?:");
                open.push(Group {
                    end: ")",
                    is_brace: true,
                });
            }
            ')' | '}' if open.last().is_some_and(|it| it.is_brace == (c == '}')) => {
                body.push_str(open.pop()?.end);
            }
            '|' | ',' if open.last().is_some_and(|it| it.is_brace == (c == ',')) => body.push('|'),
            '.' if open.last().is_some_and(|it| it.is_brace) && rest.peek() == Some(&'.') => {
                return None;
            }
            '\\' => body.push_str(&fancy_regex::escape(&rest.next()?.to_string())),
            _ => body.push_str(&fancy_regex::escape(&c.to_string())),
        }
    }
    body.push('$');
    open.is_empty().then(|| Pattern::of(body))
}

struct Filter {
    is_in: bool,
    /// If it reads the branch that a request comes from. Else the one that it goes to.
    is_source: Option<bool>,
    pattern: Option<Pattern>,
}

impl Filter {
    fn all(triggering: &Yaml) -> Vec<Filter> {
        let given = triggering.get("branch_patterns");
        let items = given.and_then(Yaml::as_sequence).into_iter().flatten();
        items
            .map(|item| Filter {
                is_in: item.get("include").and_then(Yaml::as_bool) != Some(false),
                is_source: item.get("source").and_then(Yaml::as_bool),
                pattern: item
                    .get("pattern")
                    .and_then(Yaml::as_str)
                    .and_then(wildcard),
            })
            .collect()
    }

    fn matches(&self, branch: &str) -> Can {
        let pattern = self.pattern.as_ref();
        pattern.map_or(Can::HIDDEN, |pattern| pattern.matches(branch))
    }
}

/// The last pattern that matches decides. The host does not say what a list with only exclusions lets in.
fn admits(filters: &[Filter], matches: impl Fn(&Filter) -> Can) -> Can {
    let start = if filters.is_empty() {
        Can::YES
    } else if filters.iter().any(|filter| filter.is_in) {
        Can::NO
    } else {
        Can::HIDDEN
    };
    filters
        .iter()
        .fold(start, |before, filter| match matches(filter) {
            Can::YES if filter.is_in => Can::YES,
            Can::YES => Can::NO,
            Can::NO => before,
            _ => Can::HIDDEN,
        })
}

/// A flag of the file. A variable stands for a value that the file does not tell.
fn flag(value: Option<&Yaml>) -> Can {
    match value {
        Some(Yaml::Bool(true)) => Can::YES,
        Some(Yaml::String(text)) if text == "true" => Can::YES,
        Some(Yaml::String(text)) if text.contains('$') => Can::HIDDEN,
        _ => Can::NO,
    }
}

/// The value of a variable that the workflow itself sets.
fn variable<'a>(workflow: &'a Yaml, name: &str) -> Option<&'a str> {
    let all = workflow.get("environment")?.get("vars")?;
    all.get(name)?.as_str()
}

/// If the workflow sends the app to the review of the store or to all people who use it.
fn releases(workflow: &Yaml) -> Can {
    let publishing = workflow.get("publishing");
    let place = |name: &str| publishing.and_then(|it| it.get(name));
    let track = |place: Option<&Yaml>, winner: Option<&str>, draft: &str| {
        let given = || place.and_then(|it| it.get("track")?.as_str());
        let Some(name) = winner.or_else(given) else {
            return Can::NO;
        };
        let inside = name.strip_prefix('$').map(|own| {
            let braced = own.strip_prefix('{').and_then(|own| own.strip_suffix('}'));
            braced.unwrap_or(own)
        });
        let name = inside
            .and_then(|own| variable(workflow, own))
            .unwrap_or(name);
        let is_production = match name.rsplit(':').next() {
            Some(PRODUCTION) => Can::YES,
            _ if name.contains('$') => Can::HIDDEN,
            _ => Can::NO,
        };
        let is_draft = flag(place.and_then(|it| it.get(draft)));
        is_production.and(is_draft.not())
    };
    let play = place("google_play");
    let promoted = play.and_then(|it| it.get("release_promotion"));
    let apple = place("app_store_connect").and_then(|it| it.get("submit_to_app_store"));
    let winner = play.and_then(|_| variable(workflow, TRACK));
    flag(apple)
        .or(track(play, winner, "submit_as_draft"))
        .or(track(promoted, None, "promote_as_draft"))
}

fn names(project: &Project<'_>, filters: &[Filter]) -> BTreeSet<String> {
    let mut names = Names::default();
    let patterns = filters.iter().filter_map(|filter| filter.pattern.clone());
    patterns.for_each(|pattern| names.pattern(pattern));
    let usual = ["main", "develop"].into_iter().chain(OTHERS);
    let mut all: BTreeSet<String> = usual.map(str::to_owned).collect();
    all.extend(project.base_branch.map(str::to_owned));
    all.extend(names.made().0);
    all
}

/// The ways in which the host starts a workflow by itself.
fn starts(project: &Project<'_>, triggering: &Yaml) -> Vec<(Start, Can)> {
    let given = triggering.get("events").and_then(Yaml::as_sequence);
    let events: BTreeSet<&str> = given
        .into_iter()
        .flatten()
        .filter_map(Yaml::as_str)
        .collect();
    let filters = Filter::all(triggering);
    let names = names(project, &filters);
    let mut found = Vec::new();
    for event in events {
        if event == "push" {
            found.extend(names.iter().map(|name| {
                let can = admits(&filters, |filter| filter.matches(name));
                (Start::Push(name.clone()), can)
            }));
        } else if REQUESTS.contains(&event) {
            found.push((
                Start::Request(String::new()),
                request(project, &filters, &names),
            ));
        } else if event != "tag" {
            found.push((Start::Event(event.to_owned()), Can::HIDDEN));
        }
    }
    found
}

/// If a request can start the workflow. One that comes from a release branch holds released work.
fn request(project: &Project<'_>, filters: &[Filter], names: &BTreeSet<String>) -> Can {
    let is_work = |name: &&String| project.branch(name) != Branch::Release;
    let mut all = Can::NO;
    for from in names.iter().filter(is_work) {
        for to in names {
            let can = admits(filters, |filter| {
                let (source, target) = (filter.matches(from), filter.matches(to));
                match filter.is_source {
                    Some(true) => source,
                    Some(false) => target,
                    None if source == target => source,
                    None => Can::HIDDEN,
                }
            });
            if can == Can::YES {
                return can;
            }
            all = all.or(can);
        }
    }
    all
}

pub(super) fn deploys(project: &Project<'_>, file: &Yaml) -> Deploys {
    let mut deploys = Deploys {
        defaults: 1,
        ..Deploys::default()
    };
    let workflows = file.get("workflows").and_then(Yaml::as_mapping);
    for (name, workflow) in workflows.into_iter().flatten() {
        let releases = releases(workflow);
        let (Some(job), Some(triggering)) = (name.as_str(), workflow.get("triggering")) else {
            continue;
        };
        if releases == Can::NO {
            continue;
        }
        let is_guarded = workflow
            .get("when")
            .is_some_and(|it| it.get("condition").is_some());
        let guard = if is_guarded { Can::HIDDEN } else { Can::YES };
        for (start, can) in starts(project, triggering) {
            deploys.found.push(Deploy {
                file: STORE_FILE.to_owned(),
                job: job.to_owned(),
                start,
                default: String::new(),
                can: can.and(releases).and(guard),
            });
        }
    }
    deploys
}
