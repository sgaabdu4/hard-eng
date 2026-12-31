use super::Refusal;
use super::deploy::names_production;
use super::git::destination;
use super::options::{Argument, Form, is_off, is_on, scan};
use super::plain_write;
use super::shell::{RUN_TIME, Word};
use crate::deploy_start::is_deploy_name;

pub(super) const BEFORE: Form = Form {
    values: "R",
    attached: "",
    long: &["repo", "hostname", "group"],
    short_forms: false,
};

pub(super) const API: Form = Form {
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

/// `glab mr create`, `update` and `note`.
const REQUEST: Form = Form {
    values: "abdHilmRst",
    attached: "",
    long: &[
        "assignee",
        "description",
        "head",
        "label",
        "message",
        "milestone",
        "related-issue",
        "repo",
        "reviewer",
        "source-branch",
        "target-branch",
        "template",
        "title",
    ],
    short_forms: false,
};

const REVIEW: Form = Form {
    values: "bFRs",
    attached: "",
    long: &["body", "body-file", "repo", "sha"],
    short_forms: false,
};

const SYNC: Form = Form {
    values: "bs",
    attached: "",
    long: &["branch", "source"],
    short_forms: false,
};

const RUN: Form = Form {
    values: "fFrR",
    attached: "",
    long: &["field", "raw-field", "ref", "repo"],
    short_forms: false,
};

/// Words of a field that names the place of a deploy.
const PLACE_KEYS: [&str; 7] = [
    "deploy",
    "env",
    "environment",
    "place",
    "stage",
    "target",
    "to",
];

/// Words of a place that is not production.
const OTHER_PLACES: [&str; 10] = [
    "dev",
    "development",
    "preview",
    "qa",
    "sandbox",
    "stage",
    "staging",
    "stg",
    "test",
    "uat",
];

const MERGE_MUTATIONS: [&str; 5] = [
    "mergePullRequest",
    "enablePullRequestAutoMerge",
    "enqueuePullRequest",
    "mergeBranch",
    "mergeRequestAccept",
];

const REVIEW_MUTATIONS: [&str; 2] = ["addPullRequestReview", "submitPullRequestReview"];

const RULE_MUTATIONS: [&str; 9] = [
    "branchRuleCreate",
    "branchRuleUpdate",
    "branchRuleDelete",
    "createRepositoryRuleset",
    "updateRepositoryRuleset",
    "deleteRepositoryRuleset",
    "createBranchProtectionRule",
    "updateBranchProtectionRule",
    "deleteBranchProtectionRule",
];

pub(super) fn judge(
    program: &'static str,
    words: &[Word],
    input: &[Word],
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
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
        return api(program, rest, input, base);
    }
    if ["repo", "project"].contains(&&*first.text) && (program, &*first.text) != ("gh", "project") {
        return sync(rest, base).or_else(|| plain_write::repo(program, rest));
    }
    if first.text == "alias" {
        return plain_write::alias(program, rest);
    }
    if program == "glab" && ["ci", "pipe", "pipeline", "job"].contains(&&*first.text) {
        return plain_write::play(&first.text, rest);
    }
    if first.text != group && (program, &*first.text) != ("gh", "workflow") {
        return None;
    }
    let (_, at) = scan(rest, BEFORE, true);
    let second = rest.get(at)?;
    if first.text != group {
        return match &*second.text {
            "disable" => Some(disable_refusal()),
            "run" => run(rest.get(at + 1..).unwrap_or_default(), input, base),
            _ => None,
        };
    }
    if !second.is_known() {
        return Some(Refusal::Hidden(group_name(program)));
    }
    let words = rest.get(at + 1..).unwrap_or_default();
    if [("gh", "review"), ("glab", "approve")].contains(&(program, &second.text)) {
        let (arguments, _) = scan(words, REVIEW, false);
        let asks = |argument: &Argument| match argument {
            Argument::Flag(name) => matches!(&**name, "--approve" | "-a"),
            Argument::Value(name, value) => {
                matches!(&**name, "--approve" | "-a") && !is_off(&value.text)
            }
            _ => false,
        };
        let approves = program == "glab" || arguments.iter().any(asks);
        let option = if program == "gh" { " --approve" } else { "" };
        let what = format!("{program} {group} {}{option}", second.text);
        return (approves && !arguments.iter().any(is_help))
            .then(|| approve_refusal(program, &what));
    }
    if program == "glab" && matches!(&*second.text, "create" | "new" | "update" | "note") {
        return quick_merge(&second.text, words, input);
    }
    if !merges.contains(&&*second.text) {
        return None;
    }
    let (arguments, _) = scan(words, MERGE, false);
    let harmless = |argument: &Argument| {
        is_help(argument)
            || matches!(argument, Argument::Flag(name) if name == "--disable-auto" && program == "gh")
    };
    if arguments.iter().any(harmless) {
        return None;
    }
    Some(merge_refusal(
        program,
        &format!("{program} {group} {}", second.text),
    ))
}

/// GitLab merges by an option of its request, and by a line of a text that is a command to it.
fn quick_merge(command: &str, words: &[Word], input: &[Word]) -> Option<Refusal> {
    let (arguments, _) = scan(words, REQUEST, false);
    if arguments.iter().any(is_help) {
        return None;
    }
    let is_auto = |argument: &Argument| match argument {
        Argument::Flag(name) => name == "--auto-merge",
        Argument::Value(name, value) => &**name == "--auto-merge" && !is_off(&value.text),
        _ => false,
    };
    if arguments.iter().any(is_auto) {
        let what = format!("glab mr {command} --auto-merge");
        return Some(merge_refusal("glab", &what));
    }
    let texts = arguments.iter().filter_map(|argument| match argument {
        Argument::Value(name, value) => {
            matches!(&**name, "-d" | "-m" | "--description" | "--message").then_some(value)
        }
        _ => None,
    });
    let mut texts = texts.chain(input).map(|word| &*word.text);
    texts.find_map(quick_action)
}

/// A line of a text for a request that GitLab takes as a command and that merges or approves.
pub(super) fn quick_action(text: &str) -> Option<Refusal> {
    let first = |line: &str| line.split_whitespace().next().map(str::to_ascii_lowercase);
    text.lines()
        .filter_map(first)
        .find_map(|word| match &*word {
            "/merge" => Some(merge_refusal("glab", "/merge")),
            "/approve" => Some(approve_refusal("glab", "/approve")),
            _ => None,
        })
}

fn is_help(argument: &Argument) -> bool {
    match argument {
        Argument::Flag(name) => matches!(&**name, "--help" | "-h"),
        Argument::Value(name, value) => matches!(&**name, "--help" | "-h") && is_on(&value.text),
        _ => false,
    }
}

fn run(words: &[Word], input: &[Word], base: &dyn Fn() -> Vec<String>) -> Option<Refusal> {
    let (arguments, _) = scan(words, RUN, false);
    let value = |names: &'static [&'static str]| {
        arguments.iter().filter_map(move |argument| match argument {
            Argument::Value(name, value) if names.contains(&&**name) => Some(value),
            _ => None,
        })
    };
    let workflow = arguments.iter().find_map(|argument| match argument {
        Argument::Operand(word) => Some(&*word.text),
        _ => None,
    });
    let branch = value(&["-r", "--ref"]).next_back()?;
    let is_read = arguments
        .iter()
        .any(|argument| matches!(argument, Argument::Flag(name) if name == "--json"));
    let given = value(&["-f", "-F", "--field", "--raw-field"]);
    let given = given.chain(input.iter().filter(|_| is_read));
    let given: Vec<&str> = given.map(|word| &*word.text).collect();
    start_refusal(workflow.unwrap_or_default(), &branch.text, &given, base)
}

/// Refuses to start a deploy to production of a branch that is not the base branch.
fn start_refusal(
    workflow: &str,
    branch: &str,
    given: &[&str],
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
    let name = branch.strip_prefix("refs/heads/").unwrap_or(branch);
    let is_version = |name: &str| {
        let name = name.strip_prefix('v').unwrap_or(name);
        let end = name.find(|c: char| !c.is_ascii_digit() && c != '.');
        let end = end.unwrap_or(name.len());
        let number = name.get(..end).unwrap_or_default();
        let rest = name.get(end..).unwrap_or_default();
        !number.is_empty()
            && (rest.is_empty() || number.contains('.') && rest.starts_with(['-', '+']))
    };
    if name.starts_with("refs/tags/")
        || is_version(name)
        || matches!(name, "main" | "master")
        || base().iter().any(|one| one == name)
    {
        return None;
    }
    let words = |text: &str| -> Vec<String> {
        let words = text.split(|c: char| !c.is_ascii_alphabetic());
        let words = words.filter(|word| !word.is_empty());
        words.map(str::to_ascii_lowercase).collect()
    };
    let has = |words: &[String], names: &[&str]| words.iter().any(|w| names.contains(&&**w));
    let is_other = |words: &[String]| has(words, &OTHER_PLACES);
    // `environment=production`, `inputs[environment]=production`, and the same in JSON.
    let fields: Vec<(Vec<String>, Vec<String>)> = given
        .iter()
        .filter(|text| !text.starts_with("ref="))
        .flat_map(|text| text.split([',', '{', '}']))
        .filter_map(|text| text.split_once(['=', ':']))
        .map(|(key, value)| (words(key), words(value)))
        .collect();
    let is_on = |value: &[String]| matches!(value, [only] if ["true", "yes"].contains(&&**only));
    let is_production = fields.iter().any(|(key, value)| {
        has(key, &PLACE_KEYS) && names_production(&value.join(" "))
            || is_on(value) && names_production(&key.join(" "))
    });
    // The place stands in a file that is not read.
    let is_unread = given.iter().any(|text| {
        text.split_once("=@")
            .is_some_and(|(key, _)| has(&words(key), &PLACE_KEYS))
    });
    let is_production = is_production || is_unread;
    let is_elsewhere = is_other(&words(workflow))
        || fields.iter().any(|(key, value)| {
            is_other(value) || is_on(value) && key.iter().any(|word| word == "dry")
        });
    let is_production = is_production || is_deploy_name(workflow) && !is_elsewhere;
    is_production.then(|| {
        Refusal::Named(
            "This starts a deploy of work that is not merged. Merge the change first, and start the deploy on the base branch or a tag. When the person asked for this very run, they start it themselves."
                .to_owned(),
        )
    })
}

fn sync(words: &[Word], base: &dyn Fn() -> Vec<String>) -> Option<Refusal> {
    let (_, at) = scan(words, BEFORE, true);
    let subcommand = words.get(at)?;
    let (arguments, _) = scan(words.get(at + 1..).unwrap_or_default(), SYNC, false);
    let forces =
        |argument: &Argument| matches!(argument, Argument::Flag(name) if name == "--force");
    if !arguments.iter().any(forces) {
        return None;
    }
    if !subcommand.is_known() {
        return Some(Refusal::Hidden("the gh subcommand"));
    }
    let branch = arguments.iter().find_map(|argument| match argument {
        Argument::Value(name, value) if matches!(&**name, "-b" | "--branch") => Some(&*value.text),
        _ => None,
    });
    if subcommand.text == "sync" {
        return destination(branch.unwrap_or_default(), false, base);
    }
    None
}

pub(super) fn group_name(program: &str) -> &'static str {
    match program {
        "gh" => "the gh subcommand",
        _ => "the glab subcommand",
    }
}

pub(super) fn merge_refusal(program: &str, what: &str) -> Refusal {
    let step = if program == "gh" {
        "Run `hard-eng merge --repo <owner>/<name> --pr <number> --method <method>`, which merges only what the checks judged."
    } else {
        "Leave the merge to the person."
    };
    Refusal::Merge(format!("`{what}` merges directly. {step}"))
}

fn approve_refusal(program: &str, what: &str) -> Refusal {
    let step = if program == "gh" {
        "gh pr review <number> --comment --body-file <file>"
    } else {
        "glab mr note <number> --message <text>"
    };
    Refusal::Named(format!(
        "`{what}` approves in the name of the person, and only they can give that. Leave a comment: `{step}`."
    ))
}

/// The text of a comment, in a field or in JSON.
fn body(text: &str) -> Option<String> {
    if let Some(text) = text.strip_prefix("body=") {
        return Some(text.to_owned());
    }
    let whole: serde_json::Value = serde_json::from_str(text).ok()?;
    Some(whole.get("body")?.as_str()?.to_owned())
}

/// A field, or a body in JSON, with the event that approves.
fn approves(word: &Word) -> bool {
    let is_event = |text: &str| text == "event=APPROVE";
    is_event(&word.text)
        || serde_json::from_str::<serde_json::Value>(&word.text).map_or_else(
            |_| word.text.starts_with('{') && word.text.contains("\"APPROVE\""),
            |body| body.get("event") == Some(&"APPROVE".into()),
        )
}

fn rule_refusal() -> Refusal {
    Refusal::Named(
        "This changes the branch rules of the host. Leave that change to the person: say which rule and why."
            .to_owned(),
    )
}

fn disable_refusal() -> Refusal {
    Refusal::Named(
        "This turns a workflow of the host off, and its checks with it. Leave that to the person: say which workflow and why."
            .to_owned(),
    )
}

/// The reference or branch that the path of a write names.
fn reference(path: &str) -> Option<String> {
    let names = segments(path);
    let parts: Vec<String> = names.iter().map(|part| part.to_ascii_lowercase()).collect();
    let at = parts.windows(2).position(|two| {
        matches!(two, [a, b] if a == "git" && b == "refs" || a == "repository" && b == "branches")
    })?;
    let in_a_file = parts.iter().take(at).any(|part| part == "contents");
    let name = names.get(at + 2..).unwrap_or_default().join("/");
    let current = name == ":branch" || name == "heads/:branch";
    (!in_a_file && !name.is_empty()).then(|| if current { RUN_TIME.into() } else { name })
}

fn sets_force(text: &str) -> bool {
    if let Some(value) = text.strip_prefix("force=") {
        return value == "true" || value.contains(RUN_TIME);
    }
    serde_json::from_str::<serde_json::Value>(text).map_or_else(
        |_| text.contains("\"force\""),
        |fields| fields.get("force") == Some(&true.into()),
    )
}

/// The method that a header asks for in place of the one of the call.
fn asked_by(header: &str) -> Option<&str> {
    let (name, value) = header.split_once(':')?;
    let name = name.trim().to_ascii_lowercase();
    let names = [
        "x-http-method-override",
        "x-http-method",
        "x-method-override",
    ];
    let methods = ["DELETE", "PUT", "PATCH", "POST"];
    let value = value.trim();
    let is_open = name.contains(RUN_TIME) && methods.contains(&&*value.to_ascii_uppercase());
    (names.contains(&&*name) || is_open).then_some(value)
}

/// Short options of curl that take a value.
const CURL_VALUES: &str = "AbcCdDeEFhHKmoPQrtTuUwxXyYz";

/// Short options of wget that take a value; none of them sets the method or the body.
const WGET_VALUES: &str = "aABDeiIlOoPQRtTUwXY";

/// Long options of curl that it also takes cut short, as curl does.
const LONG_NAMES: [&str; 9] = [
    "request",
    "upload-file",
    "header",
    "url",
    "config",
    "json",
    "form",
    "get",
    "next",
];

/// Paths of the API of a host that merge, move a branch or change its rules.
const DELICATE_PATHS: [&str; 6] = [
    "github",
    "/api/v",
    "/pulls/",
    "/merge",
    "/git/refs",
    "/branches/",
];

/// A call to the API of the host through curl or wget, judged as `gh api` and `glab api` judge it.
/// Each part of a curl call after `--next` has options of its own.
pub(super) fn web(
    program: &str,
    words: &[Word],
    input: &[Word],
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
    let is_next = |word: &Word| {
        program == "curl" && matches!(&*word.text, "--next" | "-:" | "--nex" | "--ne")
    };
    words
        .split(is_next)
        .find_map(|part| web_part(program, part, input, base))
}

fn web_part(
    program: &str,
    words: &[Word],
    input: &[Word],
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
    let is_curl = program == "curl";
    let mut method: Option<Word> = None;
    let mut asked = Vec::new();
    let mut places = Vec::new();
    let mut is_get = false;
    let mut iter = words.iter();
    while let Some(word) = iter.next() {
        let text = word.text.as_str();
        let mut take = |name: &str, value: Word| match name {
            "X" if is_curl => method = Some(value),
            "request" | "method" => method = Some(value),
            "T" if is_curl => method = Some(Word::plain("PUT")),
            "upload-file" => method = Some(Word::plain("PUT")),
            "H" if is_curl => asked.extend([Word::plain("-H"), value]),
            "header" => asked.extend([Word::plain("-H"), value]),
            "url" => places.push(value),
            "K" if is_curl => places.push(Word::plain(CONFIG_FILE)),
            "config" if is_curl => places.push(Word::plain(CONFIG_FILE)),
            "d" | "F" if is_curl => asked.extend([Word::plain("-f"), value]),
            name if name == "json"
                || name.starts_with("data")
                || name.starts_with("form")
                || name.starts_with("post-")
                || name.starts_with("body-") =>
            {
                asked.extend([Word::plain("-f"), value]);
            }
            _ => {}
        };
        if let Some(long) = text.strip_prefix("--") {
            let (name, value) = long
                .split_once('=')
                .map_or((long, None), |(n, v)| (n, Some(v)));
            let cut = |one: &&str| name.len() >= 3 && one.starts_with(name);
            let name = LONG_NAMES
                .iter()
                .find(|one| is_curl && cut(one))
                .map_or(name, |one| *one);
            let wants = name != "get" && name != "next" && LONG_NAMES.contains(&name)
                || ["method", "data", "form", "post-", "body-"]
                    .iter()
                    .any(|start| name.starts_with(start));
            is_get |= is_curl && name == "get";
            if wants {
                let value = value.map(Word::plain).or_else(|| iter.next().cloned());
                take(name, value.unwrap_or_default());
            }
            continue;
        }
        if let Some(short) = text.strip_prefix('-').filter(|short| !short.is_empty()) {
            let values = if is_curl { CURL_VALUES } else { WGET_VALUES };
            for (at, flag) in short.char_indices() {
                is_get |= is_curl && flag == 'G';
                if values.contains(flag) {
                    let rest = short.get(at + flag.len_utf8()..).unwrap_or_default();
                    let value = if rest.is_empty() {
                        iter.next().cloned()
                    } else {
                        Some(Word::plain(rest))
                    };
                    take(&flag.to_string(), value.unwrap_or_default());
                    break;
                }
            }
            continue;
        }
        places.push(word.clone());
    }
    // `-G` sends the body in the address, but a method that is named wins.
    if is_get && method.is_none() {
        method = Some(Word::plain("GET"));
        asked.retain(|word| word.text != "-f");
    }
    let mut found = None;
    for place in &places {
        if place.text == CONFIG_FILE {
            return Some(Refusal::Named(
                "curl reads its options from a file here, so the guard cannot see what it sends. Give the options in the command."
                    .to_owned(),
            ));
        }
        if !place.is_known() {
            let known = place.text.to_ascii_lowercase();
            if DELICATE_PATHS.iter().any(|mark| known.contains(mark)) {
                return Some(Refusal::Hidden("the address of this call to the host"));
            }
            continue;
        }
        let Some((program, path)) = host_path(&place.text) else {
            continue;
        };
        let mut one = vec![Word::plain(&path)];
        if let Some(method) = &method {
            one.extend([Word::plain("-X"), method.clone()]);
        }
        one.extend(asked.iter().cloned());
        found = found.or_else(|| api(program, &one, input, base));
    }
    found
}

/// Stands for a file of curl options, whose address and method the guard cannot read.
const CONFIG_FILE: &str = "\u{0}config";

/// The program whose API an address reaches, and the path under it: only the hosts of GitHub and GitLab.
fn host_path(address: &str) -> Option<(&'static str, String)> {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let host = host
        .split(':')
        .next()
        .unwrap_or_default()
        .trim_end_matches('.');
    let lower = path.to_ascii_lowercase();
    let under = |mark: &str| {
        lower
            .strip_prefix(mark)
            .map(|_| path.get(mark.len()..).unwrap_or_default().to_owned())
    };
    let is_own = host == "localhost"
        || host.starts_with("127.")
        || host.starts_with('[')
        || host == "0.0.0.0"
        || host.ends_with(".localhost");
    if is_own {
        return None;
    }
    if host == "api.github.com" || host.starts_with("api.") && host.ends_with(".ghe.com") {
        return Some(("gh", path.to_owned()));
    }
    if let Some(path) =
        under("api/v3/").filter(|path| path.to_ascii_lowercase().starts_with("repos/"))
    {
        return Some(("gh", path));
    }
    if host == "gitlab.com" || under("api/v4/projects/").is_some() {
        return under("api/v4/").map(|path| ("glab", path));
    }
    None
}

fn api(
    program: &str,
    words: &[Word],
    input: &[Word],
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
    let (arguments, _) = scan(words, API, false);
    let mut method: Option<&str> = None;
    let mut overriding = Vec::new();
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
                "-H" | "--header" => overriding.extend(asked_by(&value.text)),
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
    let segments: Vec<String> = segments(&path.text)
        .iter()
        .map(|part| part.to_ascii_lowercase())
        .collect();
    let parts: Vec<&str> = segments.iter().map(String::as_str).collect();
    let is_graphql = matches!(
        parts[..],
        ["graphql"] | ["api", "graphql"] | ["api", _, "graphql"]
    );
    let is_review = matches!(
        parts[..],
        [.., "pulls", _, "reviews"] | [.., "pulls", _, "reviews", _, "events"]
    );
    let unread = |word: &&&Word| {
        let text = word.text.trim_start();
        let is_file = text.starts_with("query=@") && text != "query=@-";
        is_file || text != "-" && !text.starts_with(['{', '[']) && !text.contains('=')
    };
    if (is_graphql || is_review)
        && let Some(file) = fields.iter().find(unread)
    {
        return Some(Refusal::Named(format!(
            "The guard cannot read what `{}` sends to the host. Write that file with a command of its own, then give it by its path.",
            shown(&file.text)
        )));
    }
    let is_open = |word: &&Word| {
        let value = word.text.strip_prefix("event=");
        value.is_some_and(|value| value.contains(RUN_TIME) || value.starts_with('@'))
    };
    if is_review && fields.iter().copied().any(|word| is_open(&word)) {
        return Some(Refusal::Hidden("the event of this review"));
    }
    if is_graphql {
        let given = input.iter().filter(|_| from_input);
        let texts: Vec<&Word> = fields.into_iter().chain(given).collect();
        return graphql(program, &texts);
    }
    let given: Vec<&Word> = input.iter().filter(|_| from_input).collect();
    // The host can follow the header or the method, so each of them is judged.
    let mut methods = std::iter::once(method).chain(overriding.into_iter().map(Some));
    methods.find_map(|method| write(program, path, &parts, method, (&fields, &given), base))
}

fn write(
    program: &str,
    path: &Word,
    parts: &[&str],
    method: Option<&str>,
    (fields, given): (&[&Word], &[&Word]),
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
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
    if plain_write::is_new_deployment(program, parts) {
        let all = fields.iter().chain(given).copied();
        let all: Vec<&Word> = all.filter(|word| word.text != "-").collect();
        let (branch, place) = plain_write::deployment(plain_write::fields(&all, ""));
        let place = format!("environment={place}");
        let refusal = start_refusal("", &branch, &[&place], base);
        if refusal.is_some() {
            return refusal;
        }
    }
    if let [.., "actions", "workflows", _, "dispatches"] = parts {
        let all = fields.iter().chain(given).map(|word| &*word.text);
        let all: Vec<&str> = all.collect();
        let body = given
            .iter()
            .find_map(|word| serde_json::from_str::<serde_json::Value>(&word.text).ok());
        let branch = all
            .iter()
            .find_map(|text| text.strip_prefix("ref=").map(str::to_owned))
            .or_else(|| Some(body?.get("ref")?.as_str()?.to_owned()))?;
        let workflow = parts.get(parts.len() - 2).copied().unwrap_or_default();
        return start_refusal(workflow, &branch, &all, base);
    }
    if let [.., "rename"] = parts
        && let Some(at) = parts.iter().position(|part| *part == "branches")
    {
        let names = segments(&path.text);
        let name = names.get(at + 1..names.len() - 1).unwrap_or_default();
        return destination(&name.join("/"), true, base);
    }
    if let Some(name) = reference(&path.text) {
        let removes = method.is_some_and(|method| {
            method.eq_ignore_ascii_case("DELETE") || method.contains(RUN_TIME)
        });
        let mut texts = fields.iter().chain(given);
        if removes || texts.any(|word| sets_force(&word.text)) {
            return destination(&name, removes, base);
        }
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
    let is_note = parts.contains(&"merge_requests")
        && (parts.contains(&"notes") || parts.contains(&"discussions"));
    if program == "glab" && is_note {
        let bodies = fields
            .iter()
            .chain(given)
            .filter_map(|word| body(&word.text));
        let refusal = bodies.into_iter().find_map(|text| quick_action(&text));
        if refusal.is_some() {
            return refusal;
        }
    }
    let is_approval = pair("merge_requests", "approve")
        || pair("pulls", "reviews") && fields.iter().chain(given).any(|word| approves(word));
    if is_approval {
        let what = format!("{program} api {}", shown(&path.text));
        return Some(approve_refusal(program, &what));
    }
    let is_result = matches!(parts, [.., "statuses", _])
        || matches!(parts, [.., "check-runs"] | [.., "check-runs", _]);
    if is_result {
        return Some(Refusal::Named(
            "This writes the result of a check on the host by hand. Let the workflow run write it: `gh run rerun <run id>` starts it again."
                .to_owned(),
        ));
    }
    let is_for_all = parts
        .windows(2)
        .any(|two| two == ["actions", "permissions"]);
    let texts: Vec<&Word> = fields
        .iter()
        .copied()
        .chain(given.iter().copied())
        .collect();
    if is_for_all {
        let is_put = method.is_some_and(|method| method.eq_ignore_ascii_case("PUT"));
        let is_plain = program == "gh" && is_put && !path.text.contains('?');
        return (!is_plain || !is_safe(parts, &texts)).then(|| permission_refusal(parts));
    }
    if matches!(parts, [.., "workflows", _, "disable"]) {
        return Some(disable_refusal());
    }
    if matches!(parts, [.., "projects", _])
        && let Some(refusal) = project_refusal(&path.text, &texts)
    {
        return Some(refusal);
    }
    let rules = parts.contains(&"rulesets")
        || parts.contains(&"protected_branches")
        || pair("branches", "protection");
    if rules {
        return Some(rule_refusal());
    }
    let given: Vec<&Word> = texts.into_iter().filter(|word| word.text != "-").collect();
    let query = path.text.split_once('?').map_or("", |(_, query)| query);
    let is_fed = fields
        .iter()
        .any(|word| word.text == "-" || word.text.ends_with("=@-"));
    let fields = plain_write::fields(&given, query);
    let fields = fields.filter(|fields| !is_fed || !fields.is_empty());
    plain_write::judge(program, &path.text, method, fields.as_deref())
}

/// Fields that switch the workflows on for each action, or give their token fewer rights. A name or a value that is not here is refused.
fn is_safe(parts: &[&str], texts: &[&Word]) -> bool {
    let (needed, others): (&str, &[&str]) = match parts {
        [.., "actions", "permissions"] => (
            "enabled=true",
            &["allowed_actions=all", "enabled_repositories=all"],
        ),
        [.., "actions", "permissions", "workflow"] => (
            "default_workflow_permissions=read",
            &["can_approve_pull_request_reviews=false"],
        ),
        _ => return false,
    };
    let is_known = |word: &&Word| word.text == needed || others.contains(&&*word.text);
    texts.iter().any(|word| word.text == needed) && texts.iter().all(is_known)
}

fn permission_refusal(parts: &[&str]) -> Refusal {
    if parts.last() == Some(&"workflow") {
        return Refusal::Named(
            "This changes the rights that the workflows of the host get. Leave that to the person: say which right and why."
                .to_owned(),
        );
    }
    disable_refusal()
}

/// The settings of a GitLab project that switch its pipelines off, or let a merge go past them.
fn project_refusal(path: &str, texts: &[&Word]) -> Option<Refusal> {
    let mut given: Vec<(String, String)> = Vec::new();
    for word in texts {
        if let Ok(serde_json::Value::Object(body)) = serde_json::from_str(&word.text) {
            let plain = |value: serde_json::Value| match value {
                serde_json::Value::String(text) => text,
                other => other.to_string(),
            };
            given.extend(body.into_iter().map(|(name, value)| (name, plain(value))));
        } else if let Some((name, value)) = word.text.split_once('=') {
            given.push((name.to_owned(), value.to_owned()));
        }
    }
    let query = path.split_once('?').map_or("", |(_, query)| query);
    given.extend(url::form_urlencoded::parse(query.as_bytes()).into_owned());
    let sets = |names: &[&str], fine: &[&str]| {
        given
            .iter()
            .any(|(name, value)| names.contains(&&**name) && !fine.contains(&&**value))
    };
    let on = ["true", "1"];
    if sets(&["builds_access_level"], &["enabled", "private"]) || sets(&["jobs_enabled"], &on) {
        return Some(disable_refusal());
    }
    let merge_rules = [
        "only_allow_merge_if_pipeline_succeeds",
        "only_allow_merge_if_all_discussions_are_resolved",
    ];
    let skipped = ["allow_merge_on_skipped_pipeline"];
    (sets(&merge_rules, &on) || sets(&skipped, &["false", "0"])).then(rule_refusal)
}

pub(super) fn shown(path: &str) -> String {
    path.replace(RUN_TIME, "<…>")
}

/// The names in the path of an address, without its `.` and `..` parts.
pub(super) fn segments(path: &str) -> Vec<String> {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let path = match path.split_once("://") {
        Some((_, rest)) => rest.split_once('/').map_or("", |(_, path)| path),
        None => path,
    };
    let mut parts = Vec::new();
    for part in path.split('/').map(decoded) {
        match part.as_str() {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts
}

fn decoded(part: &str) -> String {
    let form = format!("a={}", part.replace('+', "%2B"));
    url::form_urlencoded::parse(form.as_bytes())
        .next()
        .map_or_else(|| part.to_owned(), |(_, value)| value.into_owned())
}

/// The query without its strings and comments, where the command holds it as text.
fn query(word: &Word) -> String {
    if let Ok(serde_json::Value::Object(body)) = serde_json::from_str(&word.text) {
        let query = body.get("query").and_then(serde_json::Value::as_str);
        return without_strings(query.unwrap_or_default());
    }
    if word.text.starts_with('{') {
        return word.source.clone();
    }
    let text = word.text.split_once('=').map_or("", |(_, text)| text);
    if text.contains("mutation") {
        return without_strings(text);
    }
    let start = word.source.split_once("mutation");
    start.map_or_else(String::new, |(_, rest)| {
        format!("mutation{}", without_strings(rest))
    })
}

fn without_strings(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text.chars();
    while let Some(c) = rest.next() {
        if c == '#' {
            rest.find(|c| *c == '\n');
            out.push('\n');
            continue;
        }
        out.push(c);
        if c != '"' {
            continue;
        }
        if let Some(mut block) = rest.as_str().strip_prefix("\"\"") {
            while let Some((inside, after)) = block.split_once("\"\"\"") {
                block = after;
                if !inside.ends_with('\\') {
                    break;
                }
            }
            rest = block.chars();
            continue;
        }
        while let Some(c) = rest.next() {
            match c {
                '\\' => drop(rest.next()),
                '"' => break,
                _ => {}
            }
        }
    }
    out
}

/// What GraphQL ignores between two words, beside a comment.
fn is_ignored(c: char) -> bool {
    c.is_whitespace() || matches!(c, ',' | '\u{feff}')
}

/// Reads the text as it stands in the command, with the here-documents inside it.
fn graphql(program: &str, texts: &[&Word]) -> Option<Refusal> {
    let event = texts.iter().any(|word| approves(word));
    for word in texts {
        let query = query(word);
        let names: Vec<&str> = query
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .collect();
        if !names.contains(&"mutation") {
            continue;
        }
        let calls = |name: &&&str| {
            query
                .split(**name)
                .skip(1)
                .any(|rest| rest.trim_start_matches(is_ignored).starts_with('('))
        };
        if let Some(name) = MERGE_MUTATIONS
            .iter()
            .filter(|name| names.contains(name))
            .find(calls)
        {
            return Some(merge_refusal(program, name));
        }
        let mut reviews = REVIEW_MUTATIONS.iter().filter(|name| names.contains(name));
        if (event || names.contains(&"APPROVE"))
            && let Some(name) = reviews.find(calls)
        {
            return Some(approve_refusal(program, name));
        }
        if RULE_MUTATIONS
            .iter()
            .filter(|name| names.contains(name))
            .any(|name| calls(&name))
        {
            return Some(rule_refusal());
        }
        let refusal = plain_write::mutation(
            program,
            |name| names.contains(&name) && calls(&&name),
            texts,
        );
        if refusal.is_some() {
            return refusal;
        }
    }
    None
}
