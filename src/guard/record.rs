use super::shell::{Call, Word};
use super::{Refusal, program, unwrap};
use crate::approval;

const WRITERS: [&str; 11] = [
    "chmod", "dd", "mkdir", "mv", "rm", "rmdir", "shred", "tee", "touch", "truncate", "unlink",
];
/// Programs whose last word is where they write.
const COPIERS: [&str; 4] = ["cp", "install", "ln", "rsync"];

/// Refuses to make an answer of the person: by the hook, by a client that gets the words, or by a file.
pub(super) fn judge(made: &Call) -> Option<Refusal> {
    let mut call = made.clone();
    unwrap(&mut call, &mut Vec::new());
    let first = call.words.first().map_or("", |first| program(&first.text));
    let words = call.words.get(1..).unwrap_or_default();
    let is_forged = match first {
        "hard-eng" => words.first().is_some_and(|word| word.text == "hook"),
        "claude" => answers(&call, &["--resume", "-r", "--continue", "-c"]),
        "codex" => answers(&call, &["resume"]),
        "sed" => {
            let mut options = words.iter().map(|word| &*word.text);
            options.any(is_in_place) && sed_files(words).any(names_folder)
        }
        _ if WRITERS.contains(&first) => words.iter().any(names_folder),
        _ if COPIERS.contains(&first) => words.last().is_some_and(names_folder),
        _ => false,
    };
    is_forged.then(|| {
        Refusal::Named(
            "This writes an answer in the name of the person. Only the hook that the client starts stores one, from the person's own message. Ask with `hard-eng ask`, show the text to the person, and read the answer with `hard-eng answers`."
                .into(),
        )
    })
}

/// Whether a client gets an answer as its message. The value of a long option, such as `--max-turns 1`, is no message.
fn answers(call: &Call, resumes: &[&str]) -> bool {
    let mut words = call.words.iter().map(|word| &*word.text);
    let goes_on = words.any(|word| resumes.contains(&word));
    let pairs = call.words.iter().zip(call.words.iter().skip(1));
    let is_value = |option: &str| {
        option.starts_with("--") && !["--", "--print", "--continue", "--last"].contains(&option)
    };
    let messages = pairs.filter(|(before, _)| !is_value(&before.text));
    messages
        .map(|(_, word)| word)
        .chain(&call.input)
        .any(|word| approval::reads_as_answer(&word.text, goes_on))
}

/// Whether an option of `sed` changes the file, also in a group such as `-Ei`.
fn is_in_place(option: &str) -> bool {
    let group = option.strip_prefix('-').and_then(|own| own.split_once('i'));
    option.starts_with("--in-place")
        || group.is_some_and(|(before, _)| before.chars().all(|c| "nErsuz".contains(c)))
}

/// The words of `sed` without its script, which can hold any text.
fn sed_files(words: &[Word]) -> impl Iterator<Item = &Word> {
    let is_script = |word: &Word| ["-e", "-f", "--expression", "--file"].contains(&&*word.text);
    let is_named = words
        .iter()
        .any(|word| is_script(word) || word.text.starts_with("--expression="));
    let mut before = None;
    let files = words.iter().filter(move |word| {
        let is_value = before.replace(*word).is_some_and(is_script);
        !is_value && !word.text.is_empty() && !word.text.starts_with('-')
    });
    files.skip(usize::from(!is_named))
}

fn is_folder(text: &str) -> bool {
    let mut parts = text.split("hard-eng/answers").skip(1);
    parts.any(|rest| {
        !rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
    })
}

fn names_folder(word: &Word) -> bool {
    is_folder(&word.text)
}
