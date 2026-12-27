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

/// How processes are picked that can belong to another agent.
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Name,
    /// The children of process 1 and of the kernel: whatever lost its own parent.
    Orphans,
    /// Each process that the words do not name.
    Others,
    Everything,
}

/// Refuses to stop processes that are picked by their name, or as those that have no parent of their own.
pub(super) fn judge(reading: &Reading, call: &Call) -> Option<Refusal> {
    let mut started = call.clone();
    unwrap(&mut started, &mut Vec::new());
    let (first, words) = started.words.split_first()?;
    let name = program(&first.text);
    if !["kill", "pkill", "killall"].contains(&name) || is_harmless(words) {
        return None;
    }
    let pick = match name {
        "pkill" => picked(words).or_else(|| {
            let numbers = pick_arguments(words).into_iter().filter_map(by_number);
            let mut found = numbers.filter_map(|value| found_by(reading, &value, call.at));
            found.next().or_else(|| fed_by(reading, words, call.at))
        }),
        "killall" => Some(Pick::Name),
        _ if names_everything(words) => Some(Pick::Everything),
        _ => {
            let mut found = words.iter();
            let found = found.find_map(|word| found_by(reading, word, call.at));
            found.or_else(|| fed_by(reading, words, call.at))
        }
    }?;
    let why = match pick {
        Pick::Name => "picks processes by their name",
        Pick::Orphans => "picks the processes of every agent whose parent has ended",
        Pick::Others => "picks every process but the ones that it names",
        Pick::Everything => "picks every process of this user",
    };
    Some(Refusal::Named(format!(
        "This `{name}` {why}, so it can stop a program of another agent. Stop the program that you started by its PID: `<command> & echo $!`, then `kill <that number>`."
    )))
}

/// Whether a command of a script stops programs that it picks by their name or by their port.
pub(super) fn picks_others(source: &str) -> bool {
    let Ok(reading) = shell::read(source) else {
        return false;
    };
    let starts = |call: &Call| {
        let mut call = call.clone();
        unwrap(&mut call, &mut Vec::new());
        let words = call.words.iter().map(|word| word.text.clone());
        words.collect::<Vec<_>>()
    };
    let by_port = |call: &Call| {
        let words = starts(call);
        let Some((first, rest)) = words.split_first() else {
            return false;
        };
        let is_named = |word: &String| program(word) == "kill-port";
        match program(first) {
            "kill-port" => true,
            "npx" | "bunx" | "pnpx" | "npm" | "pnpm" | "yarn" | "bun" => {
                let starts = ["dlx", "exec", "run", "x"];
                let mut words = rest.iter().filter(|word| !word.starts_with('-'));
                let first = words.next();
                first.is_some_and(is_named)
                    || first.is_some_and(|word| starts.contains(&word.as_str()))
                        && words.next().is_some_and(is_named)
            }
            "fuser" => {
                let has = |long: &str, short: char| {
                    rest.iter().any(|word| {
                        word == long
                            || word.starts_with('-')
                                && !word.starts_with("--")
                                && word.contains(short)
                    })
                };
                // With `-m` it picks by a mounted folder.
                has("--kill", 'k') && !has("--mount", 'm')
            }
            "kill" => is_fed_by_port(&reading, call),
            _ => false,
        }
    };
    let mut calls = reading.calls.iter();
    calls.any(|call| judge(&reading, call).is_some() && !names_own_path(call) || by_port(call))
}

/// Whether `kill` gets its numbers from an `lsof` that lists the programs of a port.
fn is_fed_by_port(reading: &Reading, call: &Call) -> bool {
    let lists = |call: &Call| {
        let mut words = call.words.iter().map(|word| &*word.text);
        words.next().is_some_and(|first| program(first) == "lsof")
            && words.any(|word| word.contains(':'))
    };
    let gives = |word: &Word| {
        let is_made = word.source.contains(['(', '`']);
        let inner = is_made.then(|| shell::read(&word.source).ok()).flatten();
        inner.is_some_and(|inner| inner.calls.iter().any(lists))
    };
    let is_given = |part: &Part| match part {
        Part::Variable { name, .. } => reading.sources(name, call.at).into_iter().any(gives),
        Part::Text(_) => false,
    };
    let mut words = call.words.iter();
    let mut pipes = reading.pipes.iter();
    words.any(|word| gives(word) || word.parts.iter().any(is_given))
        || pipes.any(|(before, part)| {
            let mut calls = reading.calls.iter();
            part.contains(&call.at) && calls.any(|call| before.contains(&call.at) && lists(call))
        })
}

/// `pkill -f "$folder/server"`: a folder that the script holds in a variable is its own.
fn names_own_path(call: &Call) -> bool {
    let last = call
        .words
        .last()
        .map(|word| word.source.trim_start_matches('"'));
    last.is_some_and(|last| last.starts_with('$') && last.contains('/'))
}

/// Whether `kill` gets the number -1 as a process, and not as its signal.
fn names_everything(words: &[Word]) -> bool {
    let has_signal = words.first().is_some_and(|word| word.text.starts_with('-'));
    let mut targets = words.iter().skip(usize::from(has_signal));
    targets.any(|word| word.text == "-1")
}

/// How `pkill` and `pgrep` pick, or none when the words give a number that only the agent has.
fn picked(words: &[Word]) -> Option<Pick> {
    let arguments = pick_arguments(words);
    let is_orphans = |argument: &Argument| {
        matches!(argument, Argument::Value(name, value)
            if ["-P", "--parent"].contains(&&**name) && names_no_parent(value))
    };
    let is_turned = |argument: &Argument| {
        matches!(argument, Argument::Flag(name)
            if name == "-v" || name.len() > 3 && "--inverse".starts_with(&**name))
    };
    if arguments.iter().any(is_turned) {
        Some(Pick::Others)
    } else if arguments.iter().any(is_orphans) {
        Some(Pick::Orphans)
    } else if arguments.into_iter().any(|one| by_number(one).is_some()) {
        None
    } else {
        Some(Pick::Name)
    }
}

/// The number of an option that picks by one.
fn by_number(argument: Argument) -> Option<Word> {
    match argument {
        Argument::Value(name, value) if BY_NUMBER.contains(&&*name) => Some(value),
        _ => None,
    }
}

/// Whether a list of parents holds process 1 or the kernel.
fn names_no_parent(value: &Word) -> bool {
    let mut numbers = value.text.split([',', ' ']);
    numbers.any(|number| number.parse::<u32>().is_ok_and(|number| number < 2))
}

fn is_harmless(words: &[Word]) -> bool {
    let zero = words.windows(2).any(|two| {
        matches!(two, [option, signal]
            if ["-s", "-n", "--signal"].contains(&&*option.text) && signal.text == "0")
    });
    zero || words.iter().any(|word| HARMLESS.contains(&&*word.text))
}

fn pick_arguments(words: &[Word]) -> Vec<Argument> {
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
    scan(&words, PICK, false).0
}

/// How the search picks whose output is this word, or is in a variable of it.
fn found_by(reading: &Reading, word: &Word, at: usize) -> Option<Pick> {
    let searches = |word: &Word| {
        let is_made = word.source.contains(['(', '`']);
        let inner = is_made.then(|| shell::read(&word.source).ok()).flatten()?;
        search(inner.calls.iter())
    };
    let given = |part: &Part| match part {
        Part::Variable { name, .. } => reading.sources(name, at).into_iter().find_map(searches),
        Part::Text(_) => None,
    };
    searches(word).or_else(|| word.parts.iter().find_map(given))
}

/// How the search picks that gives the PIDs through a pipe.
fn fed_by(reading: &Reading, words: &[Word], at: usize) -> Option<Pick> {
    let from = |before: &Range<usize>| {
        let calls = reading.calls.iter();
        search(calls.filter(|call| before.contains(&call.at)))
    };
    let is_open = words.iter().any(|word| word.text.contains(RUN_TIME));
    let pipes = reading.pipes.iter().filter(|_| is_open);
    let mut pipes = pipes.filter(|(_, part)| part.contains(&at));
    pipes.find_map(|(before, _)| from(before))
}

fn search<'c>(calls: impl Iterator<Item = &'c Call>) -> Option<Pick> {
    let mut lists = false;
    let mut picks = false;
    for call in calls {
        let mut call = call.clone();
        unwrap(&mut call, &mut Vec::new());
        let Some((first, words)) = call.words.split_first() else {
            continue;
        };
        match program(&first.text) {
            "pidof" => return Some(Pick::Name),
            "pgrep" if picked(words).is_some() => return picked(words),
            "ps" => {
                let (arguments, _) = scan(words, LIST, false);
                let has = |options: &[&str]| {
                    let mut arguments = arguments.iter();
                    arguments.any(|argument| {
                        matches!(argument, Argument::Value(name, _) if options.contains(&&**name))
                    })
                };
                if has(&["-C"]) {
                    return Some(Pick::Name);
                }
                let is_orphans = |argument: &Argument| {
                    matches!(argument, Argument::Value(name, value)
                        if name == "--ppid" && names_no_parent(value))
                };
                if arguments.iter().any(is_orphans) {
                    return Some(Pick::Orphans);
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
    (lists && picks).then_some(Pick::Name)
}
