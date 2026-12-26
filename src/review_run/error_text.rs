//! A file that was handed in as a reply and is the error text of a reviewer that stopped.

use crate::blocked::{Cause, Kind};

/// What a line says about the stop, by words that providers write there.
const SAYS: [(&str, Kind); 17] = [
    ("quota", Kind::Quota),
    ("usage limit", Kind::Quota),
    ("weekly limit", Kind::Quota),
    ("session limit", Kind::Quota),
    ("hit your limit", Kind::Quota),
    ("rate limit", Kind::Quota),
    ("rate_limit", Kind::Quota),
    ("too many requests", Kind::Quota),
    ("credit balance", Kind::Quota),
    ("not logged in", Kind::SignIn),
    ("/login", Kind::SignIn),
    ("please sign in", Kind::SignIn),
    ("sign-in required", Kind::SignIn),
    ("invalid api key", Kind::SignIn),
    ("authentication", Kind::SignIn),
    ("unauthorized", Kind::SignIn),
    ("token has expired", Kind::SignIn),
];
const MOST_SHOWN: usize = 200;

pub(super) struct ErrorText {
    pub kind: Option<Kind>,
    /// The first line that tells why, cut.
    pub line: String,
}

/// None for a text that looks like a reply in a wrong form.
pub(super) fn read(text: &str) -> Option<ErrorText> {
    if text.contains("\"findings\"") {
        return None;
    }
    let lines = || text.lines().map(str::trim).filter(|line| !line.is_empty());
    let errors = || lines().filter(|line| !is_warning(line));
    let first = errors().next().or_else(|| lines().next())?;
    let is_plain = !text.contains('{');
    // With a brace, only a line that starts as an error does is one: a wrong reply can name anything.
    let told = errors()
        .filter(|line| is_plain || starts_as_error(line))
        .find_map(|line| Some((line, kind_of(line)?)));
    let (line, kind) = match told {
        Some((line, kind)) => (line, Some(kind)),
        None if is_plain || starts_as_error(first) => (first, None),
        None => return None,
    };
    Some(ErrorText {
        kind,
        line: line.chars().take(MOST_SHOWN).collect(),
    })
}

/// The flags of `hard-eng blocked` for this stop, with places for what the text does not say.
pub(super) fn flags(kind: Option<Kind>) -> String {
    let Some(kind) = kind else {
        return "--job review --cause <cause> --provider <name>".to_owned();
    };
    crate::blocked_write::cause_flags(&Cause::Model {
        job: "review".to_owned(),
        provider: "<name>".to_owned(),
        kind,
    })
}

fn kind_of(line: &str) -> Option<Kind> {
    let line = line.to_ascii_lowercase();
    let found = SAYS.iter().find(|(words, _)| line.contains(words));
    found.map(|(_, kind)| *kind)
}

fn is_warning(line: &str) -> bool {
    let line = line.to_ascii_lowercase();
    ["warning", "warn:", "[warn", "(node:"]
        .iter()
        .any(|start| line.starts_with(start))
}

fn starts_as_error(line: &str) -> bool {
    let line = line.to_ascii_lowercase();
    let starts = [
        "error",
        "api error",
        "{\"error\"",
        "{\"type\":\"error\"",
        "{\"type\":\"turn.failed\"",
    ];
    starts.iter().any(|start| line.starts_with(start))
        || line.starts_with('{') && line.contains("\"is_error\":true")
}
