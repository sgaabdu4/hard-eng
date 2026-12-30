//! A Git call that writes behind a `cd` that fails, so it runs in another folder.
use super::options::{Argument, scan};
use super::record::Store;
use super::shell::Reading;
use super::{git, program, unwrap};
use std::path::Path;

const WRITES: &str =
    " add checkout cherry-pick clean commit merge pull rebase reset restore revert stash switch ";

/// The options that name another folder.
const FOLDERS: [&str; 3] = ["-C", "--git-dir", "--work-tree"];

/// Only a line that begins with the `cd` is judged, and that has no other one: else something can have made the folder.
pub(super) fn refusal(store: &Store, reading: &Reading) -> Option<String> {
    let cd = reading.calls.iter().min_by_key(|call| call.at)?;
    let word = cd.words.last().filter(|word| word.is_known())?;
    let (path, here) = (&word.text, store.here(cd.at));
    if cd.goes_on == 0
        || reading.function(cd.at).is_some()
        || reading.tests.iter().any(|at| *at < cd.at)
        || !path.starts_with('/')
        || path.contains(['*', '?', '['])
        || Path::new(path).is_dir()
        || !Path::new(here).is_dir()
    {
        return None;
    }
    let mut lost = None;
    for call in reading.calls.iter().filter(|call| call.at > cd.at) {
        let mut call = call.clone();
        unwrap(&mut call, &mut Vec::new());
        let name = call.words.first().map_or("", |word| program(&word.text));
        let words = call.words.get(1..).unwrap_or_default();
        if ["cd", "exit", "return", "set"].contains(&name)
            || words.iter().any(|word| word.text == "cd")
        {
            return None;
        }
        let (options, from) = scan(words, git::GLOBAL, true);
        let mut words = words.iter().skip(from).map(|word| &*word.text);
        let sub = words.next().unwrap_or_default();
        let rest: Vec<&str> = words.collect();
        let is_dry = |word: &str| {
            let short = word.strip_prefix('-').filter(|rest| !rest.starts_with('-'));
            short.is_some_and(|flags| flags.contains('n'))
        };
        let reads = rest
            .iter()
            .any(|word| ["--dry-run", "--help", "-h"].contains(word))
            || ["add", "clean"].contains(&sub) && rest.iter().any(|word| is_dry(word))
            || sub == "stash" && matches!(rest.first(), Some(&("list" | "show")));
        let is_named = options
            .iter()
            .any(|option| matches!(option, Argument::Value(name, _) if FOLDERS.contains(&&**name)))
            || call.assignments.iter().any(|one| {
                ["GIT_DIR=", "GIT_WORK_TREE="]
                    .iter()
                    .any(|name| one.text.starts_with(name))
            });
        if name == "git"
            && WRITES.contains(&format!(" {sub} "))
            && !reads
            && !is_named
            && call.at >= cd.goes_on
            && store.here(call.at) == store.path(path, cd.at)
        {
            lost = lost.or(Some(sub.to_owned()));
        }
    }
    let sub = lost?;
    Some(format!(
        "`cd {}` fails, because {path} is not there, and `git {sub}` then runs in {here}. Next step: name a folder that is there, and join with `&&`.",
        word.source
    ))
}
