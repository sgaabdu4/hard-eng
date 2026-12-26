use super::deploy::names_production;
use super::host::{segments, shown};
use super::options::{Argument, Form, is_off, scan};
use super::shell::{RUN_TIME, Word};
use super::{Refusal, host};

/// Writes below one repository that change no more than their own piece of work. `*` is one name, `**` any number of them. With `true` a deletion passes too.
const GITHUB: [(&str, bool); 61] = [
    ("issues", false),
    ("issues/*/**", true),
    ("pulls", false),
    ("pulls/*", false),
    ("pulls/*/comments/**", false),
    ("pulls/comments/**", true),
    ("pulls/*/reviews", false),
    ("pulls/*/reviews/*", true),
    ("pulls/*/reviews/*/events", false),
    ("pulls/*/requested_reviewers", true),
    ("pulls/*/update-branch", false),
    ("pulls/*/ccr/**", false),
    ("labels", false),
    ("labels/*", true),
    ("milestones", false),
    ("milestones/*", true),
    ("comments/*/**", true),
    ("commits/*/comments", false),
    ("releases", false),
    ("releases/generate-notes", false),
    ("releases/*", false),
    ("releases/*/assets", false),
    ("releases/*/reactions/**", true),
    ("releases/assets/*", true),
    ("contents/**", true),
    ("git/refs/**", true),
    ("git/tags", false),
    ("git/trees", false),
    ("git/blobs", false),
    ("git/commits", false),
    ("merge-upstream", false),
    ("actions/runs/*/rerun", false),
    ("actions/runs/*/rerun-failed-jobs", false),
    ("actions/runs/*/cancel", false),
    ("actions/runs/*/force-cancel", false),
    ("actions/jobs/*/rerun", false),
    ("actions/workflows/*/dispatches", false),
    ("actions/workflows/*/enable", false),
    ("actions/variables", false),
    ("actions/variables/*", false),
    ("actions/runs/*", true),
    ("actions/runs/*/logs", true),
    ("actions/artifacts/*", true),
    ("code-scanning/sarifs", false),
    ("import/issues", false),
    ("actions/caches", true),
    ("actions/caches/*", true),
    ("check-runs/*/rerequest", false),
    ("check-suites", false),
    ("check-suites/*/rerequest", false),
    ("dispatches", false),
    ("deployments", false),
    ("deployments/*/statuses", false),
    ("stacks", false),
    ("stacks/**", false),
    ("topics", false),
    ("subscription", true),
    ("forks", false),
    ("pages/builds", false),
    ("vulnerability-alerts", false),
    ("automated-security-fixes", false),
];

const GITHUB_ALONE: [(&str, bool); 15] = [
    ("graphql", false),
    ("markdown", false),
    ("markdown/raw", false),
    ("gists", false),
    ("gists/*", false),
    ("gists/*/comments/**", true),
    ("gists/*/star", true),
    ("notifications", false),
    ("notifications/threads/**", true),
    ("user/starred/**", true),
    ("user/subscriptions/**", true),
    ("projects/**", false),
    ("orgs/*/projectsv2/*/items/**", true),
    ("orgs/*/projectsv2/*/drafts", false),
    ("users/*/projectsv2/*/items/**", true),
];

const GITLAB: [(&str, bool); 53] = [
    ("issues", false),
    ("issues/*/**", true),
    ("merge_requests", false),
    ("merge_requests/*", false),
    ("merge_requests/*/notes/**", true),
    ("merge_requests/*/discussions/**", true),
    ("merge_requests/*/draft_notes/**", true),
    ("merge_requests/*/award_emoji/**", true),
    ("merge_requests/*/context_commits", true),
    ("merge_requests/*/pipelines", false),
    ("merge_requests/*/blocks/**", true),
    ("merge_requests/*/unapprove", false),
    ("merge_requests/*/rebase", false),
    (
        "merge_requests/*/cancel_merge_when_pipeline_succeeds",
        false,
    ),
    ("merge_requests/*/todo", false),
    ("merge_requests/*/subscribe", false),
    ("merge_requests/*/unsubscribe", false),
    ("merge_requests/*/time_estimate", false),
    ("merge_requests/*/reset_time_estimate", false),
    ("merge_requests/*/add_spent_time", false),
    ("merge_requests/*/reset_spent_time", false),
    ("epics", false),
    ("epics/*", false),
    ("epics/*/*/**", true),
    ("labels", false),
    ("labels/*/**", true),
    ("milestones", false),
    ("milestones/*", true),
    ("snippets", false),
    ("snippets/*/**", false),
    ("wikis", false),
    ("wikis/*", false),
    ("uploads", false),
    ("releases", false),
    ("releases/*", false),
    ("releases/*/assets/links/**", true),
    ("repository/files/**", true),
    ("repository/branches", false),
    ("repository/branches/**", true),
    ("repository/commits", false),
    ("repository/commits/*/**", true),
    ("repository/tags", false),
    ("repository/tags/**", true),
    ("pipeline", false),
    ("pipelines/*/retry", false),
    ("pipelines/*/cancel", false),
    ("pipelines/*/metadata", false),
    ("jobs/*/retry", false),
    ("jobs/*/cancel", false),
    ("trigger/pipeline", false),
    ("pipeline_schedules/*/play", false),
    ("ci/lint", false),
    ("fork", false),
];

const GITLAB_ALONE: [(&str, bool); 7] = [
    ("graphql", false),
    ("markdown", false),
    ("todos/**", false),
    ("suggestions/**", false),
    ("snippets", false),
    ("snippets/*", false),
    ("ci/lint", false),
];

/// Writes that let a run or a deploy go on which the host holds for a person.
const HELD: [&str; 5] = [
    "actions/runs/*/approve",
    "actions/runs/*/pending_deployments",
    "actions/runs/*/deployment_protection_rule",
    "deployments/*/approval",
    "jobs/*/play",
];

/// Settings of a repository that a person can set back, and that show it to nobody else.
const SETTINGS: [&str; 45] = [
    "description",
    "homepage",
    "default_branch",
    "topics",
    "tag_list",
    "has_issues",
    "has_projects",
    "has_wiki",
    "has_downloads",
    "has_discussions",
    "allow_squash_merge",
    "allow_merge_commit",
    "allow_rebase_merge",
    "allow_auto_merge",
    "allow_update_branch",
    "delete_branch_on_merge",
    "squash_merge_commit_title",
    "squash_merge_commit_message",
    "merge_commit_title",
    "merge_commit_message",
    "use_squash_pr_title_as_default",
    "web_commit_signoff_required",
    "merge_method",
    "squash_option",
    "squash_commit_template",
    "merge_commit_template",
    "remove_source_branch_after_merge",
    "only_allow_merge_if_pipeline_succeeds",
    "only_allow_merge_if_all_discussions_are_resolved",
    "allow_merge_on_skipped_pipeline",
    "resolve_outdated_diff_discussions",
    "suggestion_commit_message",
    "issue_branch_template",
    "issues_template",
    "merge_requests_template",
    "auto_cancel_pending_pipelines",
    "builds_access_level",
    "jobs_enabled",
    "issues_enabled",
    "merge_requests_enabled",
    "wiki_enabled",
    "snippets_enabled",
    "ci_default_git_depth",
    "build_timeout",
    "build_git_strategy",
];

const HELD_MUTATIONS: [&str; 3] = ["approveDeployments", "approveDeployment", "jobPlay"];

const NEW_MUTATIONS: [&str; 2] = ["createRepository", "cloneTemplateRepository"];

const PLACE_MUTATIONS: [&str; 5] = [
    "createDeployment",
    "updateEnvironment",
    "deleteEnvironment",
    "environmentDelete",
    "environmentStop",
];

/// The mutations that no agent sends, and what they do.
pub(super) fn mutation(
    program: &str,
    calls: impl Fn(&str) -> bool,
    texts: &[&Word],
) -> Option<Refusal> {
    if let Some(name) = HELD_MUTATIONS.iter().find(|name| calls(name)) {
        return Some(held_refusal(program, name));
    }
    let says = |word: &str| {
        let mut texts = texts.iter();
        texts.any(|text| {
            let mut words = text.text.split(|c: char| !c.is_ascii_alphanumeric());
            words.any(|one| one == word)
        })
    };
    if calls("archiveRepository") {
        return Some(whole_refusal("archiveRepository"));
    }
    if let Some(name) = PLACE_MUTATIONS.iter().find(|name| calls(name)) {
        return Some(other_refusal(name));
    }
    if let Some(name) = NEW_MUTATIONS.iter().find(|name| calls(name)) {
        let is_private = (says("PRIVATE") || says("INTERNAL")) && !says("PUBLIC");
        return (!is_private).then(|| public_refusal(name));
    }
    None
}

/// Refuses a write through `gh api` or `glab api` that is on no list above.
pub(super) fn judge(
    program: &str,
    path: &str,
    method: Option<&str>,
    fields: Option<&[(String, String)]>,
) -> Option<Refusal> {
    // The grammar tears `$a/$b/c` at a bare sign, and the whole word is judged as a text of its own.
    if path.contains(&format!("${RUN_TIME}")) {
        return None;
    }
    let parts: Vec<String> = segments(path)
        .iter()
        .map(|part| part.to_ascii_lowercase())
        .collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let parts = match parts.as_slice() {
        ["api", version, rest @ ..] if version.starts_with('v') => rest,
        all => all,
    };
    let method = method.map_or_else(|| "POST".to_owned(), str::to_ascii_uppercase);
    let removes = !["POST", "PUT", "PATCH"].contains(&&*method);
    let (below, alone): (&[_], &[_]) = match program {
        "gh" => (&GITHUB, &GITHUB_ALONE),
        _ => (&GITLAB, &GITLAB_ALONE),
    };
    let passes = |list: &[(&str, bool)], tail: &[&str]| {
        let mut list = list.iter();
        list.any(|(shape, deletes)| (*deletes || !removes) && fits(shape, tail))
    };
    let tails = tails(program, parts);
    let what = format!("{program} api -X {} {}", shown(&method), shown(path));
    if tails
        .iter()
        .any(|tail| HELD.iter().any(|shape| fits(shape, tail)))
    {
        return Some(held_refusal(program, &what));
    }
    let creates = matches!(
        parts,
        ["user", "repos"] | ["orgs", _, "repos"] | ["projects"]
    ) || program == "gh" && tails.iter().any(|tail| **tail == ["generate"]);
    if creates && !removes {
        return (!is_private(program, fields)).then(|| public_refusal(&what));
    }
    let sets_a_variable = |tail: &&[&str]| match tail {
        ["environments", place, "variables"] | ["environments", place, "variables", _] => {
            let mut parts = place.split(|c: char| !c.is_ascii_alphanumeric());
            !names_production(place)
                && !place.contains(RUN_TIME)
                && !parts.any(|part| ["live", "prd"].contains(&part))
        }
        _ => false,
    };
    if program == "gh" && !removes && tails.iter().any(sets_a_variable) {
        return None;
    }
    if tails.iter().any(|tail| passes(below, tail)) || passes(alone, parts) {
        return None;
    }
    if !tails.iter().any(|tail| tail.is_empty()) {
        return Some(other_refusal(&what));
    }
    let is_known = |(name, value): &(String, String)| {
        let name = name.to_ascii_lowercase();
        SETTINGS.contains(&&*name) || name == "archived" && value == "false"
    };
    let changes = if program == "gh" { "PATCH" } else { "PUT" };
    let is_plain = method == changes && fields.is_some_and(|fields| fields.iter().all(is_known));
    (!is_plain).then(|| whole_refusal(&what))
}

/// GitHub makes a repository public when the call does not say more, GitLab private.
fn is_private(program: &str, fields: Option<&[(String, String)]>) -> bool {
    let Some(fields) = fields else {
        return false;
    };
    let mut said = program != "gh";
    for (name, value) in fields {
        match (name.to_ascii_lowercase().as_str(), &**value) {
            ("private", "true") | ("visibility", "private" | "internal") => said = true,
            ("private" | "visibility", _) => return false,
            _ => {}
        }
    }
    said
}

/// Whether the path is the list of the deployments of a repository on GitHub.
pub(super) fn is_new_deployment(program: &str, parts: &[&str]) -> bool {
    program == "gh"
        && tails(program, parts)
            .iter()
            .any(|tail| **tail == ["deployments"])
}

/// The branch of a new deployment and its place, which is production when the call names none that can be read.
pub(super) fn deployment(fields: Option<Vec<(String, String)>>) -> (String, String) {
    let fields = fields.unwrap_or_default();
    let value = |asked: &str| {
        let mut fields = fields.iter().rev();
        fields
            .find(|(name, _)| name == asked)
            .map(|(_, value)| value.clone())
    };
    let is_plain = |place: &String| !place.is_empty() && !place.contains(RUN_TIME);
    let place = value("environment").filter(is_plain);
    let place = place.filter(|_| value("production_environment").is_none_or(|set| is_off(&set)));
    (
        value("ref").unwrap_or_default(),
        place.unwrap_or_else(|| "production".to_owned()),
    )
}

/// What stands behind the name of the repository, once for each place where that name can end.
fn tails<'p>(program: &str, parts: &'p [&'p str]) -> Vec<&'p [&'p str]> {
    let from = |ats: &[usize]| ats.iter().filter_map(|at| parts.get(*at..)).collect();
    let is_open = |at: usize| parts.get(at).is_some_and(|part| part.contains(RUN_TIME));
    match parts.first() {
        Some(first) if first.contains(RUN_TIME) => {
            (1..=parts.len()).filter_map(|at| parts.get(at..)).collect()
        }
        Some(&"repos") if is_open(1) => from(&[2, 3]),
        Some(&"repos") => from(&[3]),
        Some(&"repositories") => from(&[2]),
        Some(&("projects" | "groups")) if program == "glab" && is_open(1) => from(&[2, 3]),
        Some(&("projects" | "groups")) if program == "glab" => from(&[2]),
        _ => Vec::new(),
    }
}

fn fits(shape: &str, tail: &[&str]) -> bool {
    let shape: Vec<&str> = shape.split('/').collect();
    let (shape, is_open) = match shape.as_slice() {
        [first @ .., "**"] => (first, true),
        all => (all, false),
    };
    let is_long = if is_open {
        tail.len() >= shape.len()
    } else {
        tail.len() == shape.len()
    };
    is_long
        && shape
            .iter()
            .zip(tail)
            .all(|(asked, given)| *asked == "*" || asked == given)
}

const EDIT: Form = Form {
    values: "dh",
    attached: "",
    long: &[
        "description",
        "homepage",
        "add-topic",
        "remove-topic",
        "default-branch",
        "visibility",
        "squash-merge-commit-message",
        "defaultBranch",
        "repo",
    ],
    short_forms: false,
};

const EDIT_OPTIONS: [&str; 28] = [
    "-d",
    "-h",
    "--help",
    "--description",
    "--homepage",
    "--add-topic",
    "--remove-topic",
    "--default-branch",
    "--defaultBranch",
    "--squash-merge-commit-message",
    "--delete-branch-on-merge",
    "--allow-forking",
    "--allow-update-branch",
    "--enable-auto-merge",
    "--enable-discussions",
    "--enable-issues",
    "--enable-merge-commit",
    "--enable-projects",
    "--enable-rebase-merge",
    "--enable-squash-merge",
    "--enable-wiki",
    "--enable-advanced-security",
    "--enable-secret-scanning",
    "--enable-secret-scanning-push-protection",
    "--template",
    "--repo",
    "-R",
    "--",
];

/// Refuses each `gh repo` and `glab repo` command that changes a whole repository.
pub(super) fn repo(program: &str, words: &[Word]) -> Option<Refusal> {
    let (_, at) = scan(words, host::BEFORE, true);
    let subcommand = words.get(at)?;
    if !subcommand.is_known() {
        return Some(Refusal::Hidden(host::group_name(program)));
    }
    let (arguments, _) = scan(words.get(at + 1..).unwrap_or_default(), EDIT, false);
    let name = &*subcommand.text;
    let is_edit = ["edit", "update"].contains(&name);
    // There `-h` is the web address of the repository.
    let takes_an_address = is_edit || program == "gh" && ["create", "new"].contains(&name);
    let is_help = |argument: &Argument| match argument {
        Argument::Flag(name) | Argument::Value(name, _) => {
            name == "--help" || name == "-h" && !takes_an_address
        }
        _ => false,
    };
    if name.starts_with('-') || arguments.iter().any(is_help) {
        return None;
    }
    let plain: &[&str] = match program {
        "gh" => &[
            "view",
            "list",
            "ls",
            "clone",
            "create",
            "new",
            "fork",
            "sync",
            "set-default",
            "unarchive",
            "gitignore",
            "license",
            "autolink",
            "read-file",
            "read-dir",
        ],
        _ => &[
            "view",
            "list",
            "ls",
            "clone",
            "create",
            "new",
            "fork",
            "search",
            "find",
            "lookup",
            "archive",
            "contributors",
            "users",
        ],
    };
    let operands: Vec<&Word> = arguments
        .iter()
        .filter_map(|argument| match argument {
            Argument::Operand(word) => Some(word),
            _ => None,
        })
        .collect();
    // An open word can hold options, unless it stands where the name of the repository does beside options that are named.
    let is_named = operands
        .iter()
        .enumerate()
        .all(|(at, word)| word.is_known() || at == 0 && operands.len() < arguments.len());
    if ["create", "new"].contains(&name) {
        let is_private = arguments.iter().any(|argument| {
            matches!(argument, Argument::Flag(name) if ["--private", "--internal", "-p"].contains(&&**name))
        });
        let opens = |argument: &Argument| match argument {
            Argument::Flag(name) => matches!(&**name, "--public" | "-P"),
            Argument::Value(name, value) => {
                matches!(&**name, "--public" | "-P") && !is_off(&value.text)
            }
            Argument::Unreadable => true,
            Argument::Operand(_) => false,
        };
        let is_open = arguments.iter().any(opens) || !is_named && !is_private;
        return is_open.then(|| public_refusal(&format!("{program} repo {name}")));
    }
    if plain.contains(&name) {
        return None;
    }
    let lists = arguments.iter().find_map(|argument| match argument {
        Argument::Operand(word) => Some(word.text == "list"),
        _ => None,
    });
    if ["deploy-key", "members"].contains(&name) && lists == Some(true) {
        return None;
    }
    let is_plain = |argument: &Argument| match argument {
        Argument::Flag(name) | Argument::Value(name, _) => EDIT_OPTIONS.contains(&&**name),
        Argument::Operand(_) => true,
        Argument::Unreadable => false,
    };
    let edits = is_edit && is_named && arguments.iter().all(is_plain);
    (!edits).then(|| whole_refusal(&format!("{program} repo {name}")))
}

fn other_refusal(what: &str) -> Refusal {
    Refusal::Named(format!(
        "`{what}` is not one of the plain writes to the host, such as a change of an issue, a request, a comment or a label. Leave it to the person: say what it changes and why."
    ))
}

fn public_refusal(what: &str) -> Refusal {
    Refusal::Named(format!(
        "`{what}` can make a repository that everyone can read. Make it private, with `--private` or `-F private=true`, and leave the step to a public one to the person."
    ))
}

/// Refuses a new alias, because the guard cannot see later what it stands for.
pub(super) fn alias(program: &str, words: &[Word]) -> Option<Refusal> {
    let (_, at) = scan(words, host::BEFORE, true);
    let subcommand = &*words.get(at)?.text;
    (!["list", "ls", "delete"].contains(&subcommand)).then(|| {
        Refusal::Named(format!(
            "`{program} alias {}` can hide a command that the guard refuses. Write the whole command each time.",
            shown(subcommand)
        ))
    })
}

/// Refuses `glab ci play`, `glab ci trigger` and `glab job play`, which start a job that waits for a person.
pub(super) fn play(group: &str, words: &[Word]) -> Option<Refusal> {
    let (_, at) = scan(words, host::BEFORE, true);
    let subcommand = &*words.get(at)?.text;
    let is_help = |word: &Word| ["--help", "-h"].contains(&&*word.text);
    let plays = ["play", "trigger"].contains(&subcommand) && !words.iter().any(is_help);
    plays.then(|| held_refusal("glab", &format!("glab {group} {subcommand}")))
}

fn whole_refusal(what: &str) -> Refusal {
    Refusal::Named(format!(
        "`{what}` can delete, archive, move or publish a whole repository. Leave that to the person: say which repository and why."
    ))
}

fn held_refusal(program: &str, what: &str) -> Refusal {
    let step = if program == "gh" {
        "gh run view <run id>"
    } else {
        "glab ci view"
    };
    Refusal::Named(format!(
        "`{what}` lets a run or a deploy go on that waits for a person, and only they can give that. Tell them which one waits: `{step}` shows it."
    ))
}

/// The fields that a call gives; none when one cannot be read.
pub(super) fn fields(texts: &[&Word], query: &str) -> Option<Vec<(String, String)>> {
    let mut names = Vec::new();
    for word in texts {
        if let Ok(serde_json::Value::Object(body)) = serde_json::from_str(&word.text) {
            names.extend(body.into_iter().map(|(name, value)| match value {
                serde_json::Value::String(text) => (name, text),
                other => (name, other.to_string()),
            }));
            continue;
        }
        let (name, value) = word.text.split_once('=')?;
        let name = name.split('[').next().unwrap_or_default();
        if name.contains(RUN_TIME) || name.contains('{') {
            return None;
        }
        names.push((name.to_owned(), value.to_owned()));
    }
    names.extend(url::form_urlencoded::parse(query.as_bytes()).into_owned());
    Some(names)
}
