use super::options::{Argument, Form, scan};
use super::shell::{RUN_TIME, Word};
use super::{Refusal, host};
use std::path::{Path, PathBuf};

const HOOKS_PATH: &str = "core.hookspath";

pub(super) const GLOBAL: Form = Form {
    values: "Cc",
    attached: "",
    long: &[
        "git-dir",
        "work-tree",
        "namespace",
        "shallow-file",
        "config-env",
        "attr-source",
    ],
    short_forms: false,
};

/// Subcommands that start no hook which checks a change.
const NO_CHECK_HOOK: [&str; 42] = [
    "add",
    "apply",
    "archive",
    "blame",
    "branch",
    "cat-file",
    "check-ignore",
    "checkout",
    "clean",
    "clone",
    "config",
    "describe",
    "diff",
    "diff-index",
    "diff-tree",
    "fetch",
    "for-each-ref",
    "grep",
    "init",
    "log",
    "ls-files",
    "ls-remote",
    "ls-tree",
    "merge-base",
    "mv",
    "name-rev",
    "reflog",
    "remote",
    "reset",
    "restore",
    "rev-list",
    "rev-parse",
    "rm",
    "shortlog",
    "show",
    "show-ref",
    "stash",
    "status",
    "switch",
    "symbolic-ref",
    "tag",
    "worktree",
];

pub(super) fn override_refusal(subcommand: &str) -> Refusal {
    let what = if subcommand.is_empty() {
        "This command".to_owned()
    } else {
        format!("This `git {subcommand}`")
    };
    Refusal::Named(format!(
        "{what} turns off the Git hooks through core.hooksPath. Run it without that setting, and fix what the hook reports."
    ))
}

pub(super) fn carries_hooks_path(assignment: &Word) -> bool {
    let Some((name, value)) = assignment.text.split_once('=') else {
        return false;
    };
    let value = value.to_ascii_lowercase();
    name == "GIT_CONFIG_PARAMETERS" && value.contains(HOOKS_PATH)
        || name.starts_with("GIT_CONFIG_KEY_") && value == HOOKS_PATH
}

/// Whether a variable makes Git read its settings, aliases too, from another place than the files of the clone and the
/// person. Only an alias can hide a command behind a name, so this counts only for a subcommand that Git does not have.
pub(super) fn moves_settings(assignment: &Word) -> bool {
    let Some((name, value)) = assignment.text.split_once('=') else {
        return false;
    };
    let is_settings = [
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_COUNT",
        "GIT_DIR",
        "GIT_COMMON_DIR",
        "HOME",
        "XDG_CONFIG_HOME",
    ]
    .contains(&name)
        || name.starts_with("GIT_CONFIG_KEY_")
        || name.starts_with("GIT_CONFIG_VALUE_");
    is_settings
        || ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM"].contains(&name) && value != "/dev/null"
}

/// The name after `git` that is no command of Git itself, so an alias or a tool of that name runs.
pub(super) fn alias_used(words: &[Word]) -> Option<&Word> {
    alias_used_in(words, false)
}

/// The same, where `path_moved` says that the command gives Git other folders to find its commands: only the
/// commands built into Git count as its own then.
pub(super) fn alias_used_in(words: &[Word], path_moved: bool) -> Option<&Word> {
    let (_, at) = scan(words, GLOBAL, true);
    words.get(at).filter(|name| {
        let own = if path_moved {
            super::git_names::BUILT_IN.contains(&name.text.as_str())
                || SENDS.contains(&name.text.as_str())
        } else {
            is_own_command(&name.text)
        };
        name.is_known() && !own
    })
}

/// A command of Git itself: an alias of the same name never runs.
fn is_own_command(name: &str) -> bool {
    super::installed::is_git_command(name)
}

/// Whether this git command makes later commands read settings from a file, or turns a section into aliases.
pub(super) fn adds_settings(words: &[Word]) -> bool {
    let (_, at) = scan(words, GLOBAL, true);
    if words.get(at).is_none_or(|word| word.text != "config") {
        return false;
    }
    let rest = words.get(at + 1..).unwrap_or_default();
    let (options, mut key) = scan(rest, CONFIG, true);
    // Only a renamed section can turn into aliases; a value that ends the same way is no action.
    let renames = |name: &str| name.trim_start_matches('-') == "rename-section";
    let names_section = options.iter().any(
        |option| matches!(option, Argument::Flag(name) | Argument::Value(name, _) if renames(name)),
    );
    let action = rest.get(key);
    let is_renamed = action.is_some_and(|word| renames(&word.text));
    // A rename counts only where its old or new name can be of aliases or of included files.
    let renamed_names = rest
        .iter()
        .filter(|word| !word.text.starts_with('-') && !renames(&word.text))
        .any(|word| {
            let name = format!("{}.", word.text);
            may_name(&name, "alias.") || may_name(&name, "include")
        });
    let reads = only_reads(&options, action);
    if action.is_some_and(|word| word.text == "set" || word.text.ends_with("-section")) {
        key += 1 + scan(rest.get(key + 1..).unwrap_or_default(), CONFIG, true).1;
    }
    // A key with no value after it is read, not set.
    let sets = !reads && rest.get(key + 1).is_some();
    let key = rest.get(key).filter(|_| sets);
    (names_section || is_renamed) && renamed_names
        || key.is_some_and(|key| {
            // A known alias that the command sets is judged where it runs.
            !key.is_known() && may_name(&key.text, "alias.") || may_name(&key.text, "include")
        })
}

/// Whether a key, whose unknown part the shell fills in, can be one that starts with `prefix`.
fn may_name(key: &str, prefix: &str) -> bool {
    let key = key.to_ascii_lowercase();
    match key.split_once(RUN_TIME) {
        None => key.starts_with(prefix),
        Some((start, _)) => start.starts_with(prefix) || prefix.starts_with(start),
    }
}

/// The texts that the aliases of this command run: one set with `-c`, one that an earlier `git config` of the same
/// command sets (in `set`), or one of the settings in `folder`. An alias that starts with `!` is a shell command.
pub(super) fn alias_texts(
    words: &[Word],
    folder: Option<&Path>,
    set: &[(String, Word)],
    (expanded, home): (&super::installed::Expanded, &super::aliases::Home),
) -> Result<Vec<String>, Refusal> {
    let (lookup, moved) = (&home.lookup[..], &home.moved);
    let (options, at) = scan(words, GLOBAL, true);
    let rest = words.get(at + 1..).unwrap_or_default();
    let used = alias_used_in(words, home.path_moved);
    let Some(used) = used.map(|used| used.text.to_ascii_lowercase()) else {
        return Ok(Vec::new());
    };
    let mut given = None;
    let mut carried = String::new();
    // Git runs the alias in the folder and repository that the command names.
    let (mut place, mut shell_place) = (String::new(), String::new());
    for option in &options {
        let Argument::Value(name, value) = option else {
            continue;
        };
        let (key, alias) = value.text.split_once('=').unwrap_or((&value.text, ""));
        if &**name == "--config-env" && (is_alias(key) || is_include(key))
            || &**name == "-c" && is_include(key)
        {
            return Err(alias_refusal());
        }
        let quoted = value.text.replace('\'', "'\\''");
        if &**name == "-C" {
            place.push_str(&format!(" -C '{quoted}'"));
            shell_place.push_str(&format!("cd '{quoted}' && "));
        } else if &**name == "--git-dir" {
            place.push_str(&format!(" --git-dir='{quoted}'"));
            shell_place.push_str(&format!("export GIT_DIR='{quoted}'; "));
        }
        if &**name == "-c" && is_alias(key) {
            // Git keeps these settings for the alias that it runs.
            carried.push_str(&format!(" -c '{quoted}'"));
            if key
                .get(6..)
                .is_some_and(|named| named.eq_ignore_ascii_case(&used))
            {
                given = Some(alias);
            }
        }
    }
    let aliases: Vec<String> = match given {
        Some(alias) => vec![alias.to_owned()],
        None => {
            // A value that the same command sets, or that `-c` gives to the commands of a shell alias, runs; the
            // one in the settings too, where the `-c` does not reach.
            let from_set = set.iter().rev().find(|(name, _)| *name == used);
            let mut found: Vec<String> = from_set
                .map(|(_, value)| value.text.clone())
                .into_iter()
                .collect();
            found.extend({
                let mut folder = folder.map(Path::to_owned);
                let mut unknown_folder = false;
                for option in &options {
                    if let (Argument::Value(name, value), Some(folder)) = (option, folder.as_mut())
                        && &**name == "-C"
                    {
                        unknown_folder |= !value.is_known();
                        folder.push(&value.text);
                    }
                }
                // The settings of another repository count where the command names it.
                let git_dir = options.iter().find_map(|option| match option {
                    Argument::Value(name, value) if &**name == "--git-dir" => Some(value),
                    _ => None,
                });
                if git_dir.is_some_and(|dir| !dir.is_known()) {
                    return Err(Refusal::Hidden("the repository of the Git alias"));
                }
                let git_dir = git_dir.map(|dir| dir.text.as_str());
                // In a clone that the guard cannot know its own settings win over those of the person and the
                // machine, and Git reads them for a name that it has given up too.
                let Some(folder) = folder.filter(|_| !unknown_folder) else {
                    return Err(folder_refusal());
                };
                let found: Vec<String> =
                    super::installed::alias(Some(&folder), (git_dir, lookup), &used);
                if found.is_empty() && from_set.is_none() && home.unknown {
                    return Err(Refusal::Hidden("the folder of the Git alias"));
                }
                found
            });
            found
        }
    };
    if aliases.iter().any(|alias| alias.contains(RUN_TIME)) {
        return Err(Refusal::Hidden("the command of the Git alias"));
    }
    // Git runs a shell alias from the top of the work tree where it runs.
    let is_shell = |alias: &String| alias.trim_start().starts_with('!');
    if aliases.iter().any(is_shell)
        && let Some(top) = work_top(&options, folder)
    {
        shell_place = format!("cd {} && ", crate::git::shell_word(&top));
    }
    // Settings moved in front of git count for each git that the alias starts too.
    place.push_str(&carried);
    let texts: Vec<String> = aliases
        .iter()
        .map(|alias| expansion(alias, (&place, &shell_place), rest, moved))
        .collect();
    expanded.ran(&texts)?;
    Ok(texts)
}

/// Why an alias is refused in a folder that the guard cannot name: one that a variable, `cd -`, `pushd`, `env -C`,
/// submodule foreach or for-each-repo picks as the command runs.
fn folder_refusal() -> Refusal {
    Refusal::Named("The guard cannot read the folder where this Git alias runs, so it cannot see what the alias runs. Write the folder with `git -C <folder>`, or write the whole git command.".to_owned())
}

/// The folder that a git call with these words runs in, when plain words name each `-C`.
pub(super) fn moved_folder(words: &[Word], folder: Option<&Path>) -> Option<PathBuf> {
    let mut here = folder?.to_owned();
    for option in scan(words, GLOBAL, true).0 {
        if let Argument::Value(name, value) = option
            && &*name == "-C"
        {
            value.is_known().then_some(())?;
            here.push(&value.text);
        }
    }
    Some(here)
}

/// The top of the work tree of the folder that a git call with these options runs in, when plain words name it and
/// no other repository is named.
fn work_top(options: &[Argument], folder: Option<&Path>) -> Option<PathBuf> {
    let mut here = folder?.to_owned();
    for option in options {
        match option {
            Argument::Value(name, value) if &**name == "-C" && value.is_known() => {
                here.push(&value.text);
            }
            Argument::Value(name, _) if matches!(&**name, "-C" | "--git-dir" | "--work-tree") => {
                return None;
            }
            _ => {}
        }
    }
    // A bare repository or a Git folder found first has no work tree above it that Git uses.
    let is_git_folder =
        |above: &Path| above.join("HEAD").is_file() && above.join("objects").is_dir();
    let top = here
        .ancestors()
        .find(|above| above.join(".git").exists() || is_git_folder(above))?;
    (!is_git_folder(top)).then(|| top.to_owned())
}

/// The aliases that the `git config` calls among `calls` set, by their name in small letters.
pub(super) fn set_aliases<'c>(calls: impl Iterator<Item = &'c [Word]>) -> Vec<(String, Word)> {
    let mut set = Vec::new();
    for words in calls {
        let (options, at) = scan(words, GLOBAL, true);
        // Git hands the aliases of `-c` to the commands that a shell alias starts.
        for option in &options {
            if let Argument::Value(name, value) = option
                && &**name == "-c"
                && let Some((key, alias)) = value.text.split_once('=')
                && is_alias(key)
            {
                let mut alias_word = value.clone();
                alias_word.text = alias.to_owned();
                let named = key.get(6..).unwrap_or_default().to_ascii_lowercase();
                set.push((named, alias_word));
            }
        }
        if words.get(at).is_none_or(|word| word.text != "config") {
            continue;
        }
        let rest = words.get(at + 1..).unwrap_or_default();
        if let Some((name, value)) = set_alias(rest) {
            set.push((name, value.clone()));
        }
    }
    set
}

/// The shell text that an alias runs with the words after its name.
fn expansion(alias: &str, (carried, at): (&str, &str), rest: &[Word], moved: &str) -> String {
    let quoted = rest
        .iter()
        .map(|word| format!(" '{}'", word.text.replace('\'', "'\\''")));
    let rest: String = quoted.collect();
    match alias.trim_start().strip_prefix('!') {
        Some(shell) if moved.is_empty() => format!("{at}{shell}{rest}"),
        Some(shell) => format!("export {moved}; {at}{shell}{rest}"),
        None => format!("{moved}git{carried} {alias}{rest}"),
    }
}

/// The name in small letters and the value of the alias that `git config` sets, when it sets one.
fn set_alias(words: &[Word]) -> Option<(String, &Word)> {
    let (options, mut at) = scan(words, CONFIG, true);
    if words.get(at).is_some_and(|word| word.text == "set") {
        at += 1 + scan(words.get(at + 1..).unwrap_or_default(), CONFIG, true).1;
    }
    let key = words.get(at)?;
    let named = key.text.get(6..).unwrap_or_default().to_ascii_lowercase();
    let value = words.get(at + 1)?;
    // Git runs an alias named like its own command when the command is written in other capitals, so each counts.
    (!only_reads(&options, None) && is_alias(&key.text)).then_some((named, value))
}

/// Whether a `git config` call only reads, lists, edits or removes, by its options or its action word.
fn only_reads(options: &[Argument], action: Option<&Word>) -> bool {
    let by_option = options.iter().any(|option| {
        matches!(option, Argument::Flag(name) if name.starts_with("--get") || name.starts_with("--unset")
            || matches!(&**name, "-l" | "--list" | "-e" | "--edit" | "--remove-section"))
    });
    let by_action = action.is_some_and(|word| {
        ["get", "list", "unset", "edit", "remove-section"].contains(&&*word.text)
    });
    by_option || by_action
}

/// The commands of Git that send commits.
pub(super) const SENDS: [&str; 3] = ["push", "send-pack", "http-push"];

/// The key of the setting that gives each push its options.
const PUSH_OPTION: &str = "push.pushOption";

/// What the variables of Git in front of a push give it as an option for the host.
pub(super) fn carried_option(words: &[Word], assignments: &[Word]) -> Option<Refusal> {
    let at = scan(words, GLOBAL, true).1;
    words
        .get(at)
        .filter(|word| word.text.eq_ignore_ascii_case("push"))?;
    let pairs = || {
        assignments
            .iter()
            .filter_map(|one| one.text.split_once('='))
    };
    let mut keys = pairs().filter_map(|(name, key)| {
        let number = name.strip_prefix("GIT_CONFIG_KEY_")?;
        key.eq_ignore_ascii_case(PUSH_OPTION).then_some(number)
    });
    keys.find_map(|number| {
        let wanted = format!("GIT_CONFIG_VALUE_{number}");
        let (_, value) = pairs().find(|(name, _)| *name == wanted)?;
        host_option(value)
    })
}

pub(super) fn judge(
    words: &[Word],
    overridden: bool,
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
    let (options, at) = scan(words, GLOBAL, true);
    let subcommand = words.get(at)?;
    if !subcommand.is_known() {
        return Some(Refusal::Hidden("the git subcommand"));
    }
    let lowered = subcommand.text.to_ascii_lowercase();
    // A disk that reads names in any capitals runs git-push for `git PUSH`.
    let subcommand = if SENDS.contains(&lowered.as_str()) {
        lowered.as_str()
    } else {
        subcommand.text.as_str()
    };
    let rest = words.get(at + 1..).unwrap_or_default();
    if subcommand == "for-each-repo"
        && for_each_repo(rest).is_none_or(|command| {
            command
                .iter()
                .any(|word| word.text == "push" || !word.is_known())
        })
    {
        return Some(Refusal::Named(
            "`git for-each-repo` hides a push from the guard. Push in each repository with `git -C <folder> push`.".to_owned(),
        ));
    }
    if ["send-pack", "http-push"].contains(&subcommand) {
        return Some(Refusal::Named(format!(
            "`git {subcommand}` sends commits past the pre-push hook. Push with `git push`."
        )));
    }
    if !NO_CHECK_HOOK.contains(&subcommand) {
        if overridden {
            return Some(override_refusal(subcommand));
        }
        for option in &options {
            let Argument::Value(name, value) = option else {
                continue;
            };
            if !matches!(&**name, "-c" | "--config-env") {
                continue;
            }
            let key = value.text.split('=').next().unwrap_or_default();
            if key.eq_ignore_ascii_case(HOOKS_PATH) {
                return Some(override_refusal(subcommand));
            }
            if key.contains(RUN_TIME) {
                return Some(Refusal::Hidden("the name of the setting after `-c`"));
            }
            if &**name == "--config-env" && key.eq_ignore_ascii_case(PUSH_OPTION) {
                return Some(Refusal::Hidden("the option for the host"));
            }
        }
    }
    match subcommand {
        "push" => {
            let mut given = options.iter().filter_map(|option| match option {
                Argument::Value(name, value) if &**name == "-c" => value.text.split_once('='),
                _ => None,
            });
            given
                .find_map(|(key, value)| {
                    let is_option = key.eq_ignore_ascii_case(PUSH_OPTION);
                    is_option.then(|| host_option(value)).flatten()
                })
                .or_else(|| push(rest, base))
        }
        "config" => config(rest),
        _ => hook_skip(subcommand, rest),
    }
}

/// The folder of this command, when it is a push that sends something, the texts that its aliases run, and the folder
/// where those texts start. An alias is judged by what it runs: a read alias is no push.
pub(super) fn pushed_from(
    words: &[Word],
    cwd: &Path,
    set: &[(String, Word)],
    (expanded, home): (&super::installed::Expanded, &super::aliases::Home),
) -> (Option<PathBuf>, Vec<String>, PathBuf) {
    let (options, at) = scan(words, GLOBAL, true);
    let mut folder = cwd.to_owned();
    for option in &options {
        if let Argument::Value(name, value) = option
            && &**name == "-C"
        {
            folder.push(&value.text);
        }
    }
    // An alias that the guard cannot read can push.
    let (texts, unread) = match alias_texts(words, Some(cwd), set, (expanded, home)) {
        Ok(texts) => (texts, false),
        Err(_) => (Vec::new(), true),
    };
    // The texts of the aliases carry the folder and repository of the command, so they run from where it starts.
    let Some((subcommand, rest)) = words.get(at..).and_then(<[Word]>::split_first) else {
        return (None, texts, cwd.to_owned());
    };
    let is_dry = |word: &Word| matches!(&*word.text, "-n" | "--dry-run");
    let lowered = subcommand.text.to_ascii_lowercase();
    let pushes = unread || !subcommand.is_known() || SENDS.contains(&lowered.as_str());
    let pushed = (pushes && !rest.iter().any(is_dry)).then_some(folder);
    (pushed, texts, cwd.to_owned())
}

/// The words after `git submodule foreach`.
fn for_each<'w>(subcommand: &Word, rest: &'w [Word]) -> Option<&'w [Word]> {
    let (_, at) = scan(rest, Form::default(), true);
    let is_each = subcommand.text == "submodule" && rest.get(at)?.text == "foreach";
    let words = rest.get(at + 1..).filter(|_| is_each)?;
    words.get(scan(words, Form::default(), true).1..)
}

/// The git command that `git for-each-repo` runs in each repository.
fn for_each_repo(words: &[Word]) -> Option<&[Word]> {
    let mut at = 0;
    while let Some(word) = words.get(at) {
        match &*word.text {
            "--" => return words.get(at + 1..),
            "--config" | "--keep-going" => at += 1 + usize::from(word.text == "--config"),
            text if text.starts_with("--config=") || text == "--keep-going" => at += 1,
            text if text.starts_with('-') => return None,
            _ => return words.get(at..),
        }
    }
    None
}

/// The command that `git bisect run` or `git submodule foreach` starts by its words.
pub(super) fn started(words: &[Word]) -> Option<&[Word]> {
    let (_, at) = scan(words, GLOBAL, true);
    let rest = words.get(at + 1..)?;
    match (&*words.get(at)?.text, rest) {
        ("bisect", [run, command @ ..]) if run.text == "run" => Some(command),
        _ => for_each(words.get(at)?, rest).filter(|command| command.len() > 1),
    }
}

/// The texts that `git rebase --exec` and `git submodule foreach` give to a shell.
pub(super) fn texts(words: &[Word]) -> Vec<String> {
    let (_, at) = scan(words, GLOBAL, true);
    let rest = words.get(at + 1..).unwrap_or_default();
    let Some(subcommand) = words.get(at) else {
        return Vec::new();
    };
    // Git runs these in clones that the guard does not read.
    if let Some([text]) = for_each(subcommand, rest) {
        return vec![format!("cd '{RUN_TIME}' && {}", text.text)];
    }
    if subcommand.text == "for-each-repo"
        && let Some(command) = for_each_repo(rest)
    {
        let first = command.first().map(|word| word.text.clone());
        let text = expansion(
            &first.unwrap_or_default(),
            ("", ""),
            command.get(1..).unwrap_or_default(),
            "",
        );
        return vec![format!("cd '{RUN_TIME}' && {text}")];
    }
    let Some(form) = form("rebase").filter(|_| subcommand.text == "rebase") else {
        return Vec::new();
    };
    let arguments = scan(rest, form, false).0.into_iter();
    let texts = arguments.filter_map(|argument| match argument {
        Argument::Value(name, text)
            if name == "-x" || name.starts_with("--ex") && "--exec".starts_with(&*name) =>
        {
            Some(text.text)
        }
        _ => None,
    });
    texts.collect()
}

pub(super) fn form(subcommand: &str) -> Option<Form> {
    let (values, attached, long): (_, _, &'static [&'static str]) = match subcommand {
        "add" => ("", "", &["chmod", "pathspec-from-file"]),
        "stash" => ("m", "", &["message", "pathspec-from-file"]),
        "commit" => (
            "mFcCtU",
            "uS",
            &[
                "message",
                "file",
                "author",
                "date",
                "template",
                "reuse-message",
                "reedit-message",
                "fixup",
                "squash",
                "cleanup",
                "trailer",
                "pathspec-from-file",
                "unified",
                "inter-hunk-context",
            ],
        ),
        "merge" | "pull" => (
            if subcommand == "merge" { "msXF" } else { "sXo" },
            "Srj",
            &[
                "message",
                "file",
                "strategy",
                "strategy-option",
                "into-name",
                "cleanup",
                "upload-pack",
                "depth",
                "deepen",
                "shallow-since",
                "shallow-exclude",
                "refmap",
                "server-option",
                "negotiation-tip",
            ],
        ),
        "am" => (
            "Cp",
            "S",
            &[
                "directory",
                "exclude",
                "include",
                "whitespace",
                "patch-format",
                "resolvemsg",
                "quoted-cr",
                "empty",
            ],
        ),
        "rebase" => (
            "sXxC",
            "Sr",
            &[
                "onto",
                "exec",
                "strategy",
                "strategy-option",
                "empty",
                "whitespace",
            ],
        ),
        "push" => (
            "o",
            "",
            &[
                "repo",
                "receive-pack",
                "exec",
                "push-option",
                "recurse-submodules",
            ],
        ),
        _ => return None,
    };
    Some(Form {
        values,
        attached,
        long,
        short_forms: true,
    })
}

/// The option that skips the hooks, in the spelling of the command.
fn skip<'a>(subcommand: &str, arguments: &'a [Argument]) -> Option<&'a str> {
    arguments.iter().find_map(|argument| match argument {
        Argument::Flag(name)
            if name.starts_with("--no-v") && "--no-verify".starts_with(&**name)
                || name == "-n" && matches!(subcommand, "commit" | "am") =>
        {
            Some(name.as_str())
        }
        _ => None,
    })
}

fn skip_refusal(subcommand: &str, arguments: &[Argument]) -> Option<Refusal> {
    if let Some(name) = skip(subcommand, arguments) {
        return Some(Refusal::Named(format!(
            "`git {subcommand} {name}` skips the Git hooks of this project. Run it without {name}, and fix what the hook reports."
        )));
    }
    arguments
        .iter()
        .any(|argument| matches!(argument, Argument::Unreadable))
        .then_some(Refusal::Hidden("an option"))
}

fn hook_skip(subcommand: &str, words: &[Word]) -> Option<Refusal> {
    let (arguments, _) = scan(words, form(subcommand)?, false);
    skip_refusal(subcommand, &arguments)
}

/// What GitLab does with the request of this push: it can merge it by itself.
fn host_option(option: &str) -> Option<Refusal> {
    let (key, value) = option.split_once('=').unwrap_or((option, ""));
    let key = key.to_ascii_lowercase();
    let name = key.strip_prefix("merge_request.")?;
    if name.contains(RUN_TIME) {
        return Some(Refusal::Hidden("the option after `-o`"));
    }
    if name.contains("merge") {
        let what = format!("git push -o {}", host::shown(option));
        return Some(host::merge_refusal("glab", &what));
    }
    // Git sends the text in one line, with `\\n` for a new one.
    let text = value.replace("\\n", "\n");
    (name == "description")
        .then(|| host::quick_action(&text))
        .flatten()
}

fn push(words: &[Word], base: &dyn Fn() -> Vec<String>) -> Option<Refusal> {
    let (arguments, _) = scan(words, form("push")?, false);
    if let Some(refusal) = skip_refusal("push", &arguments) {
        return Some(refusal);
    }
    let mut force = None;
    let mut delete = false;
    let mut every = None;
    let mut operands = Vec::new();
    for argument in &arguments {
        let name = match argument {
            Argument::Operand(word) => {
                operands.push(word);
                continue;
            }
            Argument::Flag(name) | Argument::Value(name, _) => name.as_str(),
            Argument::Unreadable => continue,
        };
        if let Argument::Value(_, value) = argument
            && (name == "-o" || name.starts_with("--pu") && "--push-option".starts_with(name))
            && let Some(refusal) = host_option(&value.text)
        {
            return Some(refusal);
        }
        let is = |full: &str, shortest: &str| name.starts_with(shortest) && full.starts_with(name);
        if name == "-n" || is("--dry-run", "--dr") {
            return None;
        } else if name == "-f"
            || is("--force", "--fo")
            || is("--force-with-lease", "--force-")
            || is("--force-if-includes", "--force-")
        {
            force = Some(name);
        } else if name == "-d" || is("--delete", "--de") {
            delete = true;
        } else if is("--mirror", "--m") {
            force = Some(name);
            every = Some(name);
        } else if is("--prune", "--pru") {
            delete = true;
            every = Some(name);
        }
    }
    let refs = operands.get(1..).unwrap_or_default();
    if let Some(name) = every {
        return Some(unnamed(&format!("`git push {name}`"), delete));
    }
    if refs.is_empty() {
        return match force {
            _ if delete => Some(unnamed("This command", true)),
            Some(name) => Some(unnamed(&format!("`git push {name}`"), false)),
            None => None,
        };
    }
    let mut tag = false;
    for word in refs {
        if tag || word.text == "tag" {
            tag = !tag;
            continue;
        }
        let (plus, text) = match word.text.strip_prefix('+') {
            Some(rest) => (true, rest),
            None => (false, word.text.as_str()),
        };
        let (from, to) = match text.split_once(':') {
            Some((from, to)) => (Some(from), to),
            None => (None, text),
        };
        let removes = delete || from == Some("") && !to.is_empty();
        if !(removes || plus || force.is_some()) {
            continue;
        }
        if let Some(refusal) = destination(to, removes, base) {
            return Some(refusal);
        }
    }
    None
}

fn unnamed(what: &str, delete: bool) -> Refusal {
    Refusal::Named(if delete {
        format!(
            "{what} deletes branches, and the command does not name each one. Name the remote and one branch: `git push <remote> --delete <branch>`."
        )
    } else {
        format!(
            "{what} forces a push, and the command does not name your branch, so it can rewrite the base branch. Name both: `git push --force-with-lease <remote> <your branch>`."
        )
    })
}

/// Branches that hold the work of more than one person in most projects.
const SHARED: [&str; 6] = [
    "develop",
    "development",
    "staging",
    "stage",
    "production",
    "prod",
];

/// Refuses a forced write to, or a deletion of, the base branch or a branch that is not named.
pub(super) fn destination(
    to: &str,
    removes: bool,
    base: &dyn Fn() -> Vec<String>,
) -> Option<Refusal> {
    if to.starts_with("refs/tags/") || to.starts_with("tags/") {
        return None;
    }
    let branch = to
        .strip_prefix("refs/heads/")
        .or_else(|| to.strip_prefix("heads/"))
        .unwrap_or(to);
    let unclear = matches!(branch, "" | "HEAD" | "@")
        || branch.contains([RUN_TIME, '*', '?', '[', '{', '^', '~', ' ']);
    if unclear {
        return Some(unnamed("This command", removes));
    }
    let is_shared = removes && SHARED.contains(&branch);
    if !is_shared && !matches!(branch, "main" | "master") && !base().iter().any(|one| one == branch)
    {
        return None;
    }
    Some(Refusal::Named(if removes {
        let what = if is_shared { "shared" } else { "base" };
        format!("This deletes the {what} branch `{branch}`. Leave that branch in place.")
    } else {
        format!(
            "This force push rewrites the base branch `{branch}`. Push your own branch, and open a pull request."
        )
    }))
}

/// The options of `git config`.
const CONFIG: Form = Form {
    values: "ft",
    attached: "",
    long: &["file", "blob", "type", "default", "comment", "value", "url"],
    short_forms: true,
};

fn config(words: &[Word]) -> Option<Refusal> {
    let (mut options, mut at) = scan(words, CONFIG, true);
    let mut action = "";
    if let Some(word) = words.get(at)
        && [
            "set",
            "unset",
            "get",
            "list",
            "edit",
            "rename-section",
            "remove-section",
        ]
        .contains(&&*word.text)
    {
        action = &word.text;
        let (more, further) = scan(words.get(at + 1..).unwrap_or_default(), CONFIG, true);
        options.extend(more);
        at += 1 + further;
    }
    let has = |full: &str| {
        options.iter().any(|option| {
            matches!(option, Argument::Flag(name) | Argument::Value(name, _)
                if name == full || name.len() > 5 && full.starts_with(&**name) && full != "--get")
        })
    };
    let reads = ["list", "edit"].contains(&action)
        || [
            "--get",
            "--get-all",
            "--get-regexp",
            "--get-urlmatch",
            "--list",
            "-l",
        ]
        .into_iter()
        .chain(["--edit", "-e", "--get-color", "--get-colorbool"])
        .any(has);
    let mut key = words.get(at)?;
    if reads {
        return None;
    }
    if let Some(next) = words.get(at + 1)
        && key.is_all_run_time()
        && !key.source.contains('"')
        && next.is_known()
        && next.text.contains('.')
    {
        (key, at) = (next, at + 1);
    }
    let refused = || {
        Some(Refusal::Named(
            "This changes core.hooksPath, so the Git hooks of this project can stop. Leave the setting, or set it to a hooks folder of this repository: `git config core.hooksPath .githooks`."
                .to_owned(),
        ))
    };
    if action.ends_with("-section") || has("--remove-section") || has("--rename-section") {
        let renames = action == "rename-section" || has("--rename-section");
        let new = words.get(at + 1).filter(|_| renames);
        let is = |word: &Word, name: &str| {
            let text = word.text.to_ascii_lowercase();
            text == name || text.starts_with(&format!("{name}.")) || !word.is_known()
        };
        if new.is_some_and(|new| is(new, "alias")) {
            return Some(alias_refusal());
        }
        let is_core =
            key.text.eq_ignore_ascii_case("core") || new.is_some_and(|new| is(new, "core"));
        return is_core.then(refused).flatten();
    }
    let removes = action == "unset" || has("--unset-all");
    let value = words.get(at + 1);
    if !removes && value.is_none() && action != "set" {
        return None;
    }
    if !key.is_known() {
        let name = key.text.to_ascii_lowercase();
        let start = name.split(RUN_TIME).next().unwrap_or_default();
        let end = name.rsplit(RUN_TIME).next().unwrap_or_default();
        // An alias with a hidden name is judged where a command of the same text runs it.
        let hidden = HOOKS_PATH.starts_with(start) && HOOKS_PATH.ends_with(end);
        return hidden.then_some(Refusal::Hidden("the name of the Git setting"));
    }
    if key.text.eq_ignore_ascii_case(PUSH_OPTION) {
        return value
            .filter(|_| !removes)
            .and_then(|value| host_option(&value.text));
    }
    if !key.text.eq_ignore_ascii_case(HOOKS_PATH) {
        return None;
    }
    let elsewhere = ["--global", "--system", "--file", "-f", "--blob"]
        .into_iter()
        .any(has);
    let own = !removes && !elsewhere && value.is_some_and(|value| is_own_folder(&value.text));
    if own { None } else { refused() }
}

/// A Git alias can hide a command that the guard refuses, as the alias of the shell can.
fn is_alias(key: &str) -> bool {
    key.get(..6)
        .is_some_and(|start| start.eq_ignore_ascii_case("alias."))
}

/// A setting that reads more settings from a file, aliases too.
fn is_include(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    (key.starts_with("include.") || key.starts_with("includeif.")) && key.ends_with(".path")
}

pub(super) fn alias_refusal() -> Refusal {
    Refusal::Named(
        "Git reads its aliases from a place that this command sets, so the guard cannot see what the alias runs. Write the whole git command."
            .to_owned(),
    )
}

fn is_own_folder(value: &str) -> bool {
    let mut parts = value.split('/').filter(|part| !matches!(*part, "" | "."));
    let first = parts.clone().next();
    first.is_some_and(|first| !first.eq_ignore_ascii_case(".git") && !first.starts_with('~'))
        && !value.starts_with('/')
        && !value.contains([RUN_TIME, '$', '\\'])
        && parts.all(|part| part != "..")
}
