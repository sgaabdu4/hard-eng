//! How a printed command starts this program. A project with a pinned program has it in `.he/hard-eng` and mostly
//! no `hard-eng` on the PATH. So the messages of the source say `hard-eng <command>`, and each text that leaves the
//! program goes through `told`, which puts the words that work here in its place.
use crate::git::shell_word;
use crate::install::pin::PROGRAM;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const NAME: &str = "hard-eng";

/// The word that started this run.
static TYPED: OnceLock<String> = OnceLock::new();
/// The project folder of this run, when it is not the folder that the run started in.
static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// `typed` is the word that started the program: a name that the PATH gives, or a path.
pub(crate) fn began(typed: Option<&str>, words: &[&str]) {
    if let Some(typed) = typed.filter(|typed| typed.contains('/')) {
        let _ = TYPED.set(shell_word(Path::new(typed)));
    }
    let mut flags = words.iter().take_while(|word| **word != "--");
    if flags.any(|word| *word == "--root")
        && let Some(root) = flags.next()
    {
        let _ = ROOT.set(PathBuf::from(root));
    }
}

/// The words that start the program for the project in `root`.
pub(crate) fn program(root: &Path) -> String {
    if is_here(root) {
        return shell_word(&root.strip_prefix(".").unwrap_or(root).join(PROGRAM));
    }
    let above = || {
        let here = std::env::current_dir().ok()?;
        let depth = here.ancestors().skip(1).position(is_here)?;
        let up: PathBuf = std::iter::repeat_n("..", depth + 1).collect();
        Some(shell_word(&up.join(PROGRAM)))
    };
    (root == Path::new("."))
        .then(above)
        .flatten()
        .or_else(|| TYPED.get().cloned())
        .unwrap_or_else(|| NAME.to_owned())
}

/// The words for an agent whose session works in `folder`. The folder of the project comes second, because the agent
/// can be in another worktree of it. This reads folders only, because each call of a hook comes here.
pub(crate) fn program_near(folder: &Path) -> String {
    let named = std::env::var_os("CLAUDE_PROJECT_DIR").map(PathBuf::from);
    let found = folder
        .ancestors()
        .chain(named.as_deref())
        .find(|folder| folder.is_absolute() && is_here(folder));
    match found {
        Some(root) if root == folder => PROGRAM.to_owned(),
        Some(root) => program(root),
        None => program(Path::new(".")),
    }
}

fn is_here(folder: &Path) -> bool {
    folder.join(PROGRAM).symlink_metadata().is_ok()
}

/// A text for a person or an agent, with commands that can be typed. Data for another program stays as it is.
pub(crate) fn told(text: String) -> String {
    if text.starts_with(['{', '[']) || !text.contains(NAME) {
        return text;
    }
    let root = ROOT.get().map_or(Path::new("."), PathBuf::as_path);
    named(&text, &program(root))
}

/// Prints a text that is no message of the program, such as a diff or a file, with each byte as it is.
pub(crate) fn as_it_is(text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut out = std::io::stdout().lock();
    out.write_all(text.as_bytes())?;
    out.flush()
}

/// Shows a file that the person takes over, below a refusal.
pub(crate) fn file_shown(text: &str) {
    std::eprint!("{text}");
}

/// Puts `program` for the name in each command of the text. At the start of a line the name is the heading of what
/// the program tells (`hard-eng check: pass`), and a name in a path or a longer word is another thing.
pub(crate) fn named(text: &str, program: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(NAME) {
        out.push_str(before);
        let is_start = out
            .chars()
            .next_back()
            .is_some_and(|last| !last.is_alphanumeric() && !"\n/._-".contains(last));
        let word = after.strip_prefix(' ').and_then(|words| {
            words
                .split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '-')
                .next()
        });
        let is_command = is_start
            && (word.is_some_and(|word| word == "help" || crate::help::is_command(word))
                || after.starts_with(" <command>"));
        out.push_str(if is_command { program } else { NAME });
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn a_command_gets_the_words_that_start_the_program() {
        for (text, wanted) in [
            (
                "Next step: run `hard-eng check --base a`.",
                "Next step: run `P check --base a`.",
            ),
            (
                "hard-eng: run hard-eng tools install, then hard-eng old start",
                "hard-eng: run P tools install, then P old start",
            ),
            (
                "usage: hard-eng fold --base <a>",
                "usage: P fold --base <a>",
            ),
            (
                "1. a\n2. hard-eng whole\n  hard-eng whole",
                "1. a\n2. P whole\n  P whole",
            ),
            (
                "cd a && \"$(hard-eng tools path bun)\" test",
                "cd a && \"$(P tools path bun)\" test",
            ),
            ("- `hard-eng check`: the check", "- `P check`: the check"),
        ] {
            assert_eq!(named(text, "P"), wanted);
        }
    }

    #[test]
    fn a_heading_a_path_and_other_words_stay() {
        for text in [
            "hard-eng check: pass, no file changed",
            "one\nhard-eng check passes. Still owed: b",
            "run `.he/hard-eng check --base a`",
            "run '/a b/.he/hard-eng' check",
            "/x/hard-eng tools",
            "my-hard-eng check",
            "the hard-eng program, hard-eng checks, hard-eng.lock and hard-eng",
        ] {
            assert_eq!(named(text, "P"), text);
        }
    }
}
