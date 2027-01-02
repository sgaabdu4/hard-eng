use super::shell::{Call, RUN_TIME, Reading, Word};
use super::{Refusal, SHELLS, git, program, unwrap};

/// Programs that only read or print the words after them.
const READERS: [&str; 25] = [
    "[", "[[", "ack", "ag", "awk", "echo", "egrep", "fgrep", "gawk", "grep", "hash", "info",
    "logger", "man", "printf", "read", "rg", "say", "sed", "set", "test", "tldr", "type",
    "whereis", "which",
];
/// Programs that start the command in another place.
const ELSEWHERE: [&str; 16] = [
    "adb",
    "devcontainer",
    "docker",
    "docker-compose",
    "heroku",
    "kubectl",
    "limactl",
    "lxc",
    "mosh",
    "multipass",
    "nerdctl",
    "oc",
    "podman",
    "simctl",
    "ssh",
    "vagrant",
];
/// `env` can carry settings of Git for the program after it.
const GUARDED: [&str; 7] = ["env", "git", "gh", "glab", "kill", "pkill", "killall"];
/// Each place where a command can start gives a call with the rest of the words, so their number has an end.
const MOST: usize = 50;

/// The commands that a program which the guard does not know gets as its last words.
/// A word such as `git` can also be a user or a file name there, so each one is judged.
pub(super) fn tails(reading: &Reading, call: &Call) -> Result<Vec<Call>, Refusal> {
    let mut call = call.clone();
    unwrap(&mut call, &mut Vec::new());
    let Some((first, words)) = call.words.split_first() else {
        return Ok(Vec::new());
    };
    let name = program(&first.text);
    let given = |words: &[Word]| Call {
        words: words.to_vec(),
        ..call.clone()
    };
    if name == "git" {
        return Ok(git::started(words).map(given).into_iter().collect());
    }
    let is_guarded = |name: &str| GUARDED.contains(&name) || SHELLS.contains(&name);
    let is_reader = READERS.contains(&name) || ELSEWHERE.contains(&name);
    if is_reader || is_guarded(name) || name.contains(RUN_TIME) || reading.is_function(name) {
        return Ok(Vec::new());
    }
    // `find -exec <command> ;` ends its command with a word.
    let parts = words.split(|word| word.text == ";");
    let tails = parts.flat_map(|part| {
        let is_place = |word: &Word| ELSEWHERE.contains(&program(&word.text));
        let here = part.iter().position(is_place).unwrap_or(part.len());
        let starts = |at: &usize| {
            let is_marked = at.checked_sub(1).is_some_and(|at| part[at].text == "--");
            is_marked || is_guarded(program(&part[*at].text))
        };
        (0..part.len().min(here + 1))
            .filter(starts)
            .map(|at| &part[at..])
    });
    let tails: Vec<_> = tails.take(MOST + 1).collect();
    if tails.len() > MOST {
        return Err(Refusal::Named(format!(
            "The guard cannot read this command: more than {MOST} commands can start in the words of `{name}`. Give it fewer words."
        )));
    }
    Ok(tails.into_iter().map(given).collect())
}

/// Whether the calls that a program's words start are one git call and shorter guesses from its own last words.
pub(super) fn one_tail(carried: &[Call]) -> bool {
    let texts =
        |call: &Call| -> Vec<String> { call.words.iter().map(|word| word.text.clone()).collect() };
    let all: Vec<Vec<String>> = carried.iter().map(texts).collect();
    let longest = all.iter().max_by_key(|words| words.len());
    longest.is_some_and(|longest| {
        longest.first().is_some_and(|first| program(first) == "git")
            && all.iter().all(|words| longest.ends_with(words))
    })
}
