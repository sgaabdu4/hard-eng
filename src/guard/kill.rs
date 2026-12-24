use super::options::{Argument, Form, scan};
use super::shell::{self, Call, Part, RUN_TIME, Reading, Word};
use super::{Refusal, program, unwrap};
use std::ops::Range;

const PICK: Form = Form {
    values: "dFgGOPpqrstuU",
    attached: "",
    long: &[
        "delimiter",
        "pidfile",
        "pgroup",
        "group",
        "older",
        "pid",
        "parent",
        "queue",
        "runstates",
        "session",
        "terminal",
        "euid",
        "uid",
        "cgroup",
        "env",
        "ns",
        "nslist",
        "signal",
    ],
    short_forms: true,
};

const LIST: Form = Form {
    values: "CGgkOopqstUu",
    attached: "",
    long: &[
        "format", "group", "pid", "ppid", "sid", "sort", "tty", "user",
    ],
    short_forms: false,
};

/// The options that pick by a number the agent has.
const BY_NUMBER: [&str; 10] = [
    "-P",
    "--parent",
    "-g",
    "--pgroup",
    "-s",
    "--session",
    "-F",
    "--pidfile",
    "-p",
    "--pid",
];

/// Words with which these programs stop nothing.
const HARMLESS: [&str; 12] = [
    "-0",
    "-l",
    "-L",
    "-V",
    "-h",
    "--list",
    "--table",
    "--version",
    "--help",
    "--signal=0",
    "-s0",
    "-n0",
];

/// Refuses to stop processes that are picked by their name.
pub(super) fn judge(reading: &Reading, call: &Call) -> Option<Refusal> {
    let mut started = call.clone();
    unwrap(&mut started, &mut Vec::new());
    let (first, words) = started.words.split_first()?;
    let name = program(&first.text);
    if !["kill", "pkill", "killall"].contains(&name) || is_harmless(words) {
        return None;
    }
    let is_refused = match name {
        "pkill" => !is_by_number(words),
        "killall" => true,
        _ => {
            words.iter().any(|word| is_found(reading, word, call.at))
                || is_fed(reading, words, call.at)
        }
    };
    is_refused.then(|| {
        Refusal::Named(format!(
            "This `{name}` picks processes by their name, so it can stop a program of another agent. Stop the program that you started by its PID: `<command> & echo $!`, then `kill <that number>`."
        ))
    })
}

fn is_harmless(words: &[Word]) -> bool {
    let zero = words.windows(2).any(|two| {
        matches!(two, [option, signal]
            if ["-s", "-n", "--signal"].contains(&&*option.text) && signal.text == "0")
    });
    zero || words.iter().any(|word| HARMLESS.contains(&&*word.text))
}

fn is_by_number(words: &[Word]) -> bool {
    let is_signal = |word: &&Word| {
        let name = word.text.strip_prefix('-').unwrap_or_default();
        let is_number = name.chars().all(|c| c.is_ascii_digit());
        let is_name = name.len() > 2 && name.chars().all(|c| c.is_ascii_uppercase());
        !name.is_empty() && (is_number || is_name) || ["-USR1", "-USR2"].contains(&&*word.text)
    };
    let words: Vec<Word> = words
        .iter()
        .filter(|word| !is_signal(word))
        .cloned()
        .collect();
    scan(&words, PICK, false).0.iter().any(
        |argument| matches!(argument, Argument::Value(name, _) if BY_NUMBER.contains(&&**name)),
    )
}

/// A word that is the output of a search by name, or a variable that holds it.
fn is_found(reading: &Reading, word: &Word, at: usize) -> bool {
    let searches = |word: &Word| {
        word.source.contains(['(', '`'])
            && shell::read(&word.source).is_ok_and(|inner| is_search(inner.calls.iter()))
    };
    let given = |part: &Part| match part {
        Part::Variable { name, .. } => reading.sources(name, at).into_iter().any(searches),
        Part::Text(_) => false,
    };
    searches(word) || word.parts.iter().any(given)
}

/// True when the PIDs come through a pipe from a search by name.
fn is_fed(reading: &Reading, words: &[Word], at: usize) -> bool {
    let from = |before: &Range<usize>| {
        let calls = reading.calls.iter();
        is_search(calls.filter(|call| before.contains(&call.at)))
    };
    words.iter().any(|word| word.text.contains(RUN_TIME))
        && reading
            .pipes
            .iter()
            .any(|(before, part)| part.contains(&at) && from(before))
}

fn is_search<'c>(calls: impl Iterator<Item = &'c Call>) -> bool {
    let mut lists = false;
    let mut picks = false;
    for call in calls {
        let mut call = call.clone();
        unwrap(&mut call, &mut Vec::new());
        let Some((first, words)) = call.words.split_first() else {
            continue;
        };
        match program(&first.text) {
            "pidof" => return true,
            "pgrep" if !is_by_number(words) => return true,
            "ps" => {
                let (arguments, _) = scan(words, LIST, false);
                let has = |options: &[&str]| {
                    let mut arguments = arguments.iter();
                    arguments.any(|argument| {
                        matches!(argument, Argument::Value(name, _) if options.contains(&&**name))
                    })
                };
                if has(&["-C"]) {
                    return true;
                }
                let is_number = |argument: &Argument| {
                    matches!(argument, Argument::Operand(word)
                        if word.text.chars().all(|c| c.is_ascii_digit() || c == RUN_TIME))
                };
                lists |= !has(&["-p", "--pid", "--ppid", "-g", "-s"])
                    && !arguments.iter().any(is_number);
            }
            "grep" | "egrep" | "fgrep" | "rg" => picks = true,
            "awk" | "gawk" => picks |= words.iter().any(|word| word.text.contains('/')),
            _ => {}
        }
    }
    lists && picks
}
