use super::Refusal;
use super::options::{Argument, Form, scan};
use super::shell::{RUN_TIME, Word};

const BEFORE: Form = Form {
    values: "R",
    attached: "",
    long: &["repo", "hostname", "group"],
    short_forms: false,
};

const API: Form = Form {
    values: "XfFHqtp",
    attached: "",
    long: &[
        "method",
        "raw-field",
        "field",
        "form",
        "header",
        "hostname",
        "input",
        "jq",
        "template",
        "preview",
        "cache",
        "output",
    ],
    short_forms: false,
};

const MERGE: Form = Form {
    values: "ARbFtm",
    attached: "",
    long: &[
        "author-email",
        "repo",
        "body",
        "body-file",
        "subject",
        "match-head-commit",
        "message",
        "squash-message",
        "sha",
    ],
    short_forms: false,
};

const MERGE_MUTATIONS: [&str; 5] = [
    "mergePullRequest",
    "enablePullRequestAutoMerge",
    "enqueuePullRequest",
    "mergeBranch",
    "mergeRequestAccept",
];

const RULE_MUTATIONS: [&str; 6] = [
    "createRepositoryRuleset",
    "updateRepositoryRuleset",
    "deleteRepositoryRuleset",
    "createBranchProtectionRule",
    "updateBranchProtectionRule",
    "deleteBranchProtectionRule",
];

pub(super) fn judge(program: &'static str, words: &[Word], input: &[Word]) -> Option<Refusal> {
    let (_, at) = scan(words, BEFORE, true);
    let first = words.get(at)?;
    if !first.is_known() {
        return Some(Refusal::Hidden(group_name(program)));
    }
    let rest = words.get(at + 1..).unwrap_or_default();
    let (group, merges): (_, &[&str]) = match program {
        "gh" => ("pr", &["merge"]),
        _ => ("mr", &["merge", "accept"]),
    };
    if first.text == "api" {
        return api(program, rest, input);
    }
    if first.text != group {
        return None;
    }
    let (_, at) = scan(rest, BEFORE, true);
    let second = rest.get(at)?;
    if !second.is_known() {
        return Some(Refusal::Hidden(group_name(program)));
    }
    if !merges.contains(&&*second.text) {
        return None;
    }
    let (arguments, _) = scan(rest.get(at + 1..).unwrap_or_default(), MERGE, false);
    let harmless = |argument: &Argument| {
        matches!(argument, Argument::Flag(name)
            if matches!(&**name, "--help" | "-h") || name == "--disable-auto" && program == "gh")
    };
    if arguments.iter().any(harmless) {
        return None;
    }
    Some(merge_refusal(
        program,
        &format!("{program} {group} {}", second.text),
    ))
}

fn group_name(program: &str) -> &'static str {
    match program {
        "gh" => "the gh subcommand",
        _ => "the glab subcommand",
    }
}

fn merge_refusal(program: &str, what: &str) -> Refusal {
    let step = if program == "gh" {
        "Check the pull request with `hard-eng decide --repo <owner>/<name> --pr <number>`, and leave the merge to the person."
    } else {
        "Leave the merge to the person."
    };
    Refusal::Named(format!("`{what}` merges directly. {step}"))
}

fn rule_refusal() -> Refusal {
    Refusal::Named(
        "This changes the branch rules of the host. Leave that change to the person: say which rule and why."
            .to_owned(),
    )
}

fn api(program: &str, words: &[Word], input: &[Word]) -> Option<Refusal> {
    let (arguments, _) = scan(words, API, false);
    let mut method: Option<&str> = None;
    let mut fields = Vec::new();
    let mut from_input = false;
    let mut path = None;
    for argument in &arguments {
        match argument {
            Argument::Operand(word) => {
                path.get_or_insert(word);
            }
            Argument::Value(name, value) => match &**name {
                "-X" | "--method" => method = Some(&value.text),
                "-f" | "-F" | "--field" | "--raw-field" | "--form" => {
                    from_input |= value.text.ends_with("=@-");
                    fields.push(value);
                }
                "--input" => {
                    from_input |= value.text == "-";
                    fields.push(value);
                }
                _ => {}
            },
            _ => {}
        }
    }
    let path = path?;
    let segments = segments(&path.text);
    let parts: Vec<&str> = segments.iter().map(String::as_str).collect();
    if parts == ["graphql"] {
        let given = input.iter().filter(|_| from_input);
        return graphql(program, fields.into_iter().chain(given));
    }
    let writes = match method {
        Some(method) => !["GET", "HEAD"].contains(&&*method.to_ascii_uppercase()),
        None => !fields.is_empty(),
    };
    if !writes {
        return None;
    }
    if path.is_all_run_time() {
        return Some(Refusal::Hidden("the path of this write to the host"));
    }
    let names_a_file = |at: usize| {
        matches!(
            parts.get(at..).unwrap_or_default(),
            ["contents" | "repository", ..]
                | [
                    "git",
                    "refs" | "ref" | "tags" | "trees" | "blobs" | "commits",
                    ..
                ]
        )
    };
    let end = (0..parts.len()).find(|at| names_a_file(*at));
    let parts = parts.get(..end.unwrap_or(parts.len())).unwrap_or_default();
    let pair = |first: &str, last: &str| {
        parts
            .windows(3)
            .any(|three| matches!(three, [a, _, b] if *a == first && *b == last))
    };
    if pair("pulls", "merge")
        || pair("merge_requests", "merge")
        || parts.last() == Some(&"merges")
        || parts.contains(&"merge-queue")
    {
        return Some(merge_refusal(
            program,
            &format!("{program} api {}", shown(&path.text)),
        ));
    }
    let rules = parts.contains(&"rulesets")
        || parts.contains(&"protected_branches")
        || pair("branches", "protection");
    rules.then(rule_refusal)
}

fn shown(path: &str) -> String {
    path.replace(RUN_TIME, "<…>")
}

fn segments(path: &str) -> Vec<String> {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let path = match path.split_once("://") {
        Some((_, rest)) => rest.split_once('/').map_or("", |(_, path)| path),
        None => path,
    };
    path.split('/')
        .filter(|part| !part.is_empty())
        .map(|part| decoded(part).to_ascii_lowercase())
        .collect()
}

fn decoded(part: &str) -> String {
    let form = format!("a={}", part.replace('+', "%2B"));
    url::form_urlencoded::parse(form.as_bytes())
        .next()
        .map_or_else(|| part.to_owned(), |(_, value)| value.into_owned())
}

/// Reads the text as it stands in the command, with the here-documents inside it.
fn graphql<'w>(program: &str, texts: impl Iterator<Item = &'w Word>) -> Option<Refusal> {
    for word in texts {
        let names: Vec<&str> = word
            .source
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .collect();
        if !names.contains(&"mutation") {
            continue;
        }
        let calls = |name: &&&str| {
            word.source
                .split(**name)
                .skip(1)
                .any(|rest| rest.trim_start().starts_with('('))
        };
        if let Some(name) = MERGE_MUTATIONS
            .iter()
            .filter(|name| names.contains(name))
            .find(calls)
        {
            return Some(merge_refusal(program, name));
        }
        if RULE_MUTATIONS
            .iter()
            .filter(|name| names.contains(name))
            .any(|name| calls(&name))
        {
            return Some(rule_refusal());
        }
    }
    None
}
