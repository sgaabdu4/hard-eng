use super::shell::{Call, RUN_TIME, Reading};
use super::{SHELLS, program, unwrap};

/// Programs that only read or print the words after them.
const READERS: [&str; 25] = [
    "[", "[[", "ack", "ag", "awk", "echo", "egrep", "fgrep", "gawk", "grep", "hash", "info",
    "logger", "man", "printf", "read", "rg", "say", "sed", "set", "test", "tldr", "type",
    "whereis", "which",
];
/// Programs that start the command in another place.
const ELSEWHERE: [&str; 6] = ["docker", "kubectl", "nerdctl", "podman", "ssh", "vagrant"];
const GUARDED: [&str; 6] = ["git", "gh", "glab", "kill", "pkill", "killall"];

/// The commands that a program which the guard does not know gets as its last words.
/// A word such as `git` can also be a user or a file name there, so each one is judged.
pub(super) fn tails(reading: &Reading, call: &Call) -> Vec<Call> {
    let mut call = call.clone();
    unwrap(&mut call, &mut Vec::new());
    let Some((first, words)) = call.words.split_first() else {
        return Vec::new();
    };
    let name = program(&first.text);
    let is_guarded = |name: &str| GUARDED.contains(&name) || SHELLS.contains(&name);
    let is_reader = READERS.contains(&name) || ELSEWHERE.contains(&name);
    if is_reader || is_guarded(name) || name.contains(RUN_TIME) || reading.is_function(name) {
        return Vec::new();
    }
    // `find -exec <command> ;` ends its command with a word.
    let parts = words.split(|word| word.text == ";");
    let tails = parts.flat_map(|part| {
        let starts = |at: &usize| {
            let is_marked = at.checked_sub(1).is_some_and(|at| part[at].text == "--");
            is_marked || is_guarded(program(&part[*at].text))
        };
        (0..part.len()).filter(starts).map(|at| &part[at..])
    });
    tails
        .map(|words| Call {
            words: words.to_vec(),
            ..call.clone()
        })
        .collect()
}
