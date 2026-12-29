use super::options::{Argument, scan};
use super::shell::{Call, Part, RUN_TIME, Reading, Word};
use super::{Refusal, git, program, unwrap};

const TEMPORARY: [&str; 7] = [
    "/tmp",
    "/private/tmp",
    "/var/tmp",
    "/var/folders",
    "/private/var/folders",
    "$TMPDIR",
    "${TMPDIR",
];

/// What starts a call.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Starter {
    Shell,
    /// A shell that another program carries: it can run elsewhere, so it never shows that the text makes the repository.
    CarriedShell,
    Carried,
    /// The text of a program in another language: what it does not show is no fault.
    Text,
}

/// What one command text stages without naming it.
#[derive(Default)]
pub(super) struct Staging {
    /// The text makes the repository itself.
    is_own: bool,
    /// A text of another language makes one, which counts for such texts alone.
    is_own_of_text: bool,
    pub(super) is_temporary: bool,
    found: Option<Refusal>,
}

impl Staging {
    pub(super) fn refusal(self) -> Option<Refusal> {
        self.found.filter(|_| !self.is_own)
    }

    /// Takes the calls in the order of the text, each with the call that it was made from.
    pub(super) fn see(
        &mut self,
        reading: &Reading,
        (from, made): (&Call, &Call),
        by: Starter,
        is_whole: &dyn Fn(&str) -> bool,
    ) {
        let mut call = made.clone();
        unwrap(&mut call, &mut Vec::new());
        // The shell moves only by a `cd` of its own, not by one that a program starts.
        let is_alone = call.words.len() == made.words.len()
            || made
                .words
                .first()
                .is_some_and(|word| ["command", "time"].contains(&&*word.text));
        let Some((first, words)) = call.words.split_first() else {
            return;
        };
        let mut words_from = from.words.iter();
        let is_made = words_from.any(|word| holds_temporary(reading, word, from.at, 0));
        match program(&first.text) {
            "cd" | "pushd" if by != Starter::Carried && is_alone => {
                let folder = words.iter().find(|word| !word.text.starts_with('-'));
                let is_below = folder.is_some_and(|word| {
                    !word.text.starts_with(['/', '~', RUN_TIME]) && !word.text.is_empty()
                });
                self.is_temporary =
                    self.is_temporary && is_below || is_made || folder.is_some_and(is_temporary);
            }
            "git" => {
                let (options, at) = scan(words, git::GLOBAL, true);
                let is_elsewhere = options.iter().any(|option| {
                    matches!(option, Argument::Value(name, folder)
                        if ["-C", "--git-dir", "--work-tree"].contains(&&**name)
                            && (is_made || is_temporary(folder)))
                });
                let own_index = |word: &Word| word.text.starts_with("GIT_INDEX_FILE=");
                let is_apart = call.assignments.iter().chain(&reading.kept).any(own_index);
                let subcommand = words.get(at).map_or("", |word| &*word.text);
                let subcommand = if subcommand == "stage" {
                    "add"
                } else {
                    subcommand
                };
                let rest = words.get(at + 1..).unwrap_or_default();
                let makes = matches!(subcommand, "init" | "clone")
                    || subcommand == "worktree"
                        && rest.first().is_some_and(|word| word.text == "add");
                self.is_own |= makes && by == Starter::Shell;
                self.is_own_of_text |= makes && by == Starter::Text;
                let is_apart = is_apart || self.is_own_of_text && by == Starter::Text;
                if !(self.is_temporary || is_elsewhere || is_apart) && self.found.is_none() {
                    self.found = everything(subcommand, rest, is_whole);
                }
            }
            _ => {}
        }
    }
}

/// True when a variable of the word gets its value from a temporary folder.
fn holds_temporary(reading: &Reading, word: &Word, at: usize, depth: usize) -> bool {
    word.parts.iter().any(|part| match part {
        Part::Variable { name, .. } => reading.sources(name, at).into_iter().any(|source| {
            is_temporary(source) || depth < 3 && holds_temporary(reading, source, at, depth + 1)
        }),
        Part::Text(_) => false,
    })
}

fn is_temporary(folder: &Word) -> bool {
    let source = folder.source.trim_start_matches('"');
    source.contains("mktemp")
        || TEMPORARY
            .iter()
            .any(|start| folder.text.starts_with(start) || source.starts_with(start))
}

fn everything(
    subcommand: &str,
    words: &[Word],
    is_whole: &dyn Fn(&str) -> bool,
) -> Option<Refusal> {
    let first = words.first().map_or("", |word| &*word.text);
    let words = match (subcommand, first) {
        ("add" | "commit", _) => words,
        ("stash", "push" | "save") => words.get(1..).unwrap_or_default(),
        ("stash", _) if first.starts_with('-') => words,
        _ => return None,
    };
    let (arguments, _) = scan(words, git::form(subcommand)?, false);
    let mut takes = None;
    let mut paths = Vec::new();
    let mut left_out = None;
    for argument in &arguments {
        let name = match argument {
            Argument::Operand(path) => {
                if is_left_out(&path.text) {
                    left_out = Some(path);
                } else {
                    paths.push(path);
                }
                continue;
            }
            Argument::Flag(name) | Argument::Value(name, _) => &**name,
            Argument::Unreadable => continue,
        };
        let is = |full: &str, shortest: &str| name.starts_with(shortest) && full.starts_with(name);
        let is_choice = is("--patch", "--patc")
            || is("--interactive", "--int")
            || is("--pathspec-from-file", "--pathspec-fr")
            || is("--dry-run", "--dr")
            || match subcommand {
                "add" => {
                    ["-n", "-p", "-i", "-e", "-N", "--edit", "--refresh"].contains(&name)
                        || is("--intent-to-add", "--inte")
                }
                _ => name == "-p",
            };
        if is_choice {
            return None;
        }
        let is_all = match subcommand {
            "add" => {
                matches!(name, "-A" | "-u" | "--no-ignore-removal")
                    || is("--all", "--al")
                    || is("--update", "--u")
            }
            "commit" => name == "-a" || is("--all", "--al"),
            _ => {
                matches!(name, "-u" | "-a")
                    || is("--all", "--al")
                    || is("--include-untracked", "--inc")
            }
        };
        if is_all {
            takes = Some(name);
        }
    }
    // Git takes the whole folder when each path is one to leave out.
    let every = paths.iter().find(|path| is_everything(path, is_whole));
    let every = every.or(left_out.as_ref().filter(|_| paths.is_empty()));
    let every = every.map(|path| {
        if path.is_known() {
            &*path.text
        } else {
            &*path.source
        }
    });
    let named = !paths.is_empty() && first != "save";
    let what = match (takes, every) {
        (Some(name), None) if !named => name,
        (Some(_), Some(path)) => path,
        (None, Some(path)) if subcommand != "stash" => path,
        _ => return None,
    };
    let step = match subcommand {
        "add" => "Name your own paths: `git add <paths>`.",
        "commit" => "Name your own paths: `git add <paths>`, then `git commit` without that word.",
        _ => "Name your own paths: `git stash push -u -- <paths>`.",
    };
    Some(Refusal::Named(format!(
        "`git {subcommand} {what}` takes every change in the folder, also the files of another agent. {step}"
    )))
}

/// Git reads the signs after the colon up to the first other one, and the words in brackets.
fn is_left_out(path: &str) -> bool {
    let Some(rest) = path.strip_prefix(':') else {
        return false;
    };
    if let Some(words) = rest.strip_prefix('(') {
        let words = words.split_once(')').map_or("", |(words, _)| words);
        return words.split(',').any(|word| word.trim() == "exclude");
    }
    rest.chars()
        .take_while(|sign| ['!', '^', '/'].contains(sign))
        .any(|sign| sign != '/')
}

/// A path that names the whole folder or the whole repository.
fn is_everything(path: &Word, is_whole: &dyn Fn(&str) -> bool) -> bool {
    let source = path.source.replace('"', "");
    let source = source.trim_end_matches(['/', '.']);
    if [
        "$PWD",
        "${PWD}",
        "$(pwd)",
        "`pwd`",
        "$(git rev-parse --show-toplevel)",
    ]
    .contains(&source)
    {
        return true;
    }
    let path = &*path.text;
    let after_words = path
        .strip_prefix(":(")
        .and_then(|rest| rest.split_once(')'));
    let path = after_words
        .map(|(_, rest)| rest)
        .or_else(|| path.strip_prefix(':'))
        .map_or(path, |rest| rest.trim_start_matches('/'));
    if path.starts_with('/') {
        return is_whole(path);
    }
    path.split('/')
        .all(|part| ["", ".", "..", "*", "**"].contains(&part))
}
