//! Git calls that throw away unsaved work, and the folder of each.
use super::options::{Argument, Form, scan};
use super::record::Store;
use super::shell::{Call, RUN_TIME, Reading, Word};
use super::{git, program, unwrap};
use std::path::{Path, PathBuf};

/// The folder whose unsaved files the call can throw away. `cwd` stands for one that is not known.
pub(super) fn folder(store: &Store, reading: &Reading, made: &Call, cwd: &Path) -> Option<PathBuf> {
    let mut call = made.clone();
    unwrap(&mut call, &mut Vec::new());
    let (first, words) = call.words.split_first()?;
    let (options, at) = scan(words, git::GLOBAL, true);
    let (subcommand, rest) = words.get(at..)?.split_first()?;
    let target = target(&subcommand.text, rest).filter(|_| program(&first.text) == "git")?;
    let join = |folder: PathBuf, to: &Word| {
        let text = store.given(reading, to, made.at);
        if text.contains(RUN_TIME) {
            cwd.to_owned()
        } else if text.starts_with('~') {
            store.path(&text, made.at).into()
        } else {
            folder.join(&*text)
        }
    };
    let here = store.folder_of(reading, made);
    let is_open = here.is_empty() || here.contains(RUN_TIME);
    let mut folder = if is_open { cwd.to_owned() } else { here.into() };
    for option in &options {
        if let Argument::Value(name, to) = option
            && &**name == "-C"
        {
            folder = join(folder, to);
        }
    }
    let mut named = None;
    match target {
        Some(word) if subcommand.text == "checkout" => named = Some(word),
        Some(tree) => folder = join(folder, &tree),
        None => {}
    }
    let folder = Some(folder).filter(|folder| folder.is_dir());
    let folder = folder.unwrap_or_else(|| cwd.to_owned());
    // Without such a path the word is a branch, and Git then keeps the unsaved files.
    let is_branch =
        named.is_some_and(|word| join(folder.clone(), &word).symlink_metadata().is_err());
    (!is_branch).then_some(folder)
}

/// Whether the subcommand can throw work away, with the tree of `worktree remove` or the one word of `checkout`.
fn target(subcommand: &str, words: &[Word]) -> Option<Option<Word>> {
    let values = match subcommand {
        "checkout" => "bB",
        "restore" => "s",
        "switch" => "cC",
        "clean" => "e",
        _ => "",
    };
    let form = Form {
        values,
        short_forms: true,
        ..Form::default()
    };
    let (arguments, _) = scan(words, form, false);
    let has = |wanted: &[&str]| {
        arguments.iter().any(|argument| {
            let (Argument::Flag(name) | Argument::Value(name, _)) = argument else {
                return false;
            };
            wanted.iter().any(|full| {
                name == full || name.len() > 3 && name.starts_with("--") && full.starts_with(name)
            })
        })
    };
    let operands = arguments.iter().filter_map(|argument| match argument {
        Argument::Operand(word) => Some(word),
        _ => None,
    });
    let mut operands = operands.cloned();
    let throws = match subcommand {
        "checkout" if has(&["-f", "--force", "-p", "--patch"]) => true,
        "checkout" if has(&["-b", "-B", "--orphan"]) => false,
        "checkout" => {
            let one = operands.next().filter(|_| operands.next().is_none());
            let ends = words.iter().any(|word| word.text == "--");
            let magic =
                |word: &Word| word.text.starts_with(':') || word.text.contains(['*', '?', '[']);
            return Some(one.filter(|word| !ends && !magic(word)));
        }
        "rm" => has(&["-f", "--force"]),
        "restore" => !has(&["-S", "--staged"]) || has(&["-W", "--worktree"]),
        "reset" => has(&["--hard", "--merge", "--keep"]),
        "clean" => !has(&["-n", "--dry-run"]),
        "switch" => has(&["-f", "--force", "--discard-changes"]),
        "merge" | "rebase" | "cherry-pick" | "revert" | "am" => has(&["--abort", "--skip"]),
        "worktree" => {
            operands.next().filter(|word| word.text == "remove")?;
            return operands.next().map(Some);
        }
        _ => false,
    };
    throws.then_some(None)
}
