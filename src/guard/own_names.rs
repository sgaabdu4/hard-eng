//! The names of this project in a text that everybody can read.
use crate::git;
use std::collections::BTreeSet;
use std::path::Path;

/// Words that say nothing about whose project it is. Those of the commands of Hard Eng count too.
const EVERYDAY: &str = "account admin analytics android api app apps assets auth backend billing blog board bot build \
    calendar capture cart chat cli client cloud code common company config console core css dashboard data database \
    demo deploy desktop dev docs editor email engine events example examples extension files flutter forms frontend \
    functions game git github gitlab home hook hooks html infra ios javascript lab landing lib library local mail main \
    map media messages mobile monitor monorepo music next notes office online orders package packages payments photos \
    platform play plugin portal portfolio print product production profile project projects prototype python react \
    release repo repos rust sample sandbox schedule scm script scripts search server service services shared shop site \
    source space srv staging status store studio system tasks team template templates terminal test tests theme \
    timer todo tool tools training travel typescript user users video weather web webapp website widget wiki work \
    workspace world";

/// The owner and the name in the address of each remote, and the name of the project's folder. None for the project
/// `public` itself.
pub(super) fn of(cwd: &Path, public: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for address in git::remote_addresses(cwd).unwrap_or_default() {
        let address = address.trim_end_matches('/').to_lowercase();
        let address = address.strip_suffix(".git").unwrap_or(&address);
        // A folder on this machine has no owner.
        let path = match address.split_once("://") {
            Some(("file", _)) => None,
            Some((_, rest)) => rest.split_once('/').map(|(_, path)| path),
            None if address.starts_with(['/', '.', '~']) => None,
            None => address.split_once(':').map(|(_, path)| path),
        };
        let path = path.unwrap_or_default().trim_start_matches('/');
        // Bitbucket Server and Azure write a word of their own before the owner.
        let own = ["scm/", "v3/"]
            .iter()
            .find_map(|word| path.strip_prefix(word));
        let path = own.unwrap_or(path);
        // Below another path that word can also be a group of the owner before it, so both count.
        let below = path.split_once("/scm/").map(|(_, rest)| rest);
        for path in [Some(path), below].into_iter().flatten() {
            if path == public {
                return BTreeSet::new();
            }
            let mut parts = path.split('/').map(str::to_owned);
            names.extend(parts.next().into_iter().chain(parts.next_back()));
        }
    }
    // A worktree has a folder of its own, so the one of the shared store counts.
    if let Ok(store) = git::common_dir(cwd)
        && store.ends_with(".git")
        && let Some(folder) = store.parent().and_then(Path::file_name)
        && let Some(folder) = folder.to_str()
    {
        names.insert(folder.to_lowercase());
    }
    let usages = crate::cli::usages();
    let commands = usages
        .iter()
        .flat_map(|text| text.split(|c: char| !c.is_alphanumeric() && c != '-'));
    let usual = EVERYDAY
        .split_whitespace()
        .chain(public.split('/'))
        .chain(commands);
    names.retain(|name| {
        name.chars().count() > 2 && !usual.clone().any(|word| word.eq_ignore_ascii_case(name))
    });
    names
}

/// The first of the names that stands in the text as a word of its own.
pub(super) fn found<'n>(names: &'n BTreeSet<String>, text: &str) -> Option<&'n str> {
    let text = text.to_lowercase();
    // Nearly each issue names the program, which is no name of a project `eng`.
    let without = text.replace("hard-eng", " ");
    let is_word = |text: &str, at: usize, name: &str| {
        let before = text.get(..at).unwrap_or_default().chars().next_back();
        let after = text
            .get(at + name.len()..)
            .unwrap_or_default()
            .chars()
            .next();
        ![before, after]
            .into_iter()
            .flatten()
            .any(char::is_alphanumeric)
    };
    let mut names = names.iter().map(String::as_str);
    names.find(|name| {
        let text = if name.contains("hard-eng") {
            &text
        } else {
            &without
        };
        text.match_indices(name)
            .any(|(at, _)| is_word(text, at, name))
    })
}
