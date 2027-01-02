mod braces;
mod carried;
mod deploy;
mod discard;
mod fed;
mod git;
mod host;
mod kill;
mod live;
mod lost_cd;
mod options;
mod own_names;
mod plain_write;
mod record;
mod request;
mod settings;
mod shell;
mod stack;
mod staging;
mod started;
mod started_text;
mod values;
mod wait;

pub(crate) use git::{HOOKS_PATH_STEP, skip_step};
pub(crate) use host::{GH_MERGE_STEP, GLAB_MERGE_STEP};
pub(crate) use request::is_foreign;

pub(crate) use live::writes as writes_rows;
use live::{Ask, Live};
pub use live::{Packed, Script};
use options::{Argument, Form};
pub(crate) use record::FORGED;
pub(crate) use request::plain;
pub(crate) use settings::settings;
pub(crate) use shell::RUN_TIME;
pub(crate) use shell::is_pair;
use shell::{Call, Change, Word};
use staging::{Staging, Starter};
pub(crate) use started::{Started, started};
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// Why a command is refused, with the step to take.
enum Refusal {
    Named(String),
    /// A direct merge, which only a Hard Eng project has another way for.
    Merge(String),
    /// The text or the draft of a request, which only a Hard Eng project judges.
    Request(String),
    /// A word that decides is built at run time.
    Hidden(&'static str),
}

impl Refusal {
    fn text(self) -> String {
        match self {
            Refusal::Named(text) | Refusal::Merge(text) | Refusal::Request(text) => text,
            Refusal::Hidden(what) => format!(
                "The guard cannot read {what} in this command, because a variable or a substitution stands in its place. Write the word itself."
            ),
        }
    }
}

/// What the guard has to know of the place where a command starts.
pub struct Place<'p> {
    /// The base branches of the project, as far as they are known.
    pub base: &'p dyn Fn() -> Vec<String>,
    /// True for the full path of a folder that holds the whole project.
    pub is_whole: &'p dyn Fn(&str) -> bool,
    pub is_project: &'p dyn Fn() -> bool,
    /// The client does not wait for the command, or does not say.
    pub in_background: bool,
    /// The folder and the text of each script of a package that a name can mean.
    pub packaged: &'p dyn Fn(&Packed) -> Vec<(String, String)>,
    /// If a folder holds a file with values that the base branch does not hold.
    pub has: &'p dyn Fn(&str, &str) -> bool,
    /// Why a script is not the one of the base branch.
    pub unmerged: &'p dyn Fn(Option<&str>, &Script) -> Option<String>,
    /// Why a merged script has no trial, with the names of the base branches.
    pub untried: &'p dyn Fn(&[String], &Script) -> Option<String>,
    /// The data folder that holds the store of the answers, or nothing when it is not known.
    pub data: &'p dyn Fn() -> String,
}

/// The first refusal of a shell command.
pub fn refusal(command: &str, place: &Place) -> Option<String> {
    refusal_in(command, place, None, &mut Vec::new())
}

/// The same, and with the folder where the command starts, so that the text of a request is judged.
/// `thrown` gets the folders whose unsaved files the command can throw away.
pub(crate) fn refusal_in(
    command: &str,
    place: &Place,
    cwd: Option<&Path>,
    thrown: &mut Vec<PathBuf>,
) -> Option<String> {
    let asked = OnceCell::new();
    let base = &|| asked.get_or_init(place.base).clone();
    let mut left = values::MOST;
    let mut staging = Staging::default();
    let mut live = Live::default();
    let start = request::Before::default();
    let mut texts = vec![(command.to_owned(), false, Starter::Shell, start)];
    let mut seen = HashSet::new();
    while let Some((text, is_temporary, starter, before)) = texts.pop() {
        if !seen.insert((text.clone(), is_temporary, starter, before.clone())) {
            continue;
        }
        let other = [shell::joined(&text), shell::whole(&text)];
        let other = other.into_iter().flatten();
        texts.extend(other.map(|text| (text, is_temporary, starter, before.clone())));
        staging.is_temporary = is_temporary;
        let reading = match shell::read(&text) {
            Ok(reading) => reading,
            Err(_) if starter == Starter::Text => continue,
            Err(why) => return Some(format!("The guard cannot read this command: {why}.")),
        };
        if reading.kept.iter().any(git::carries_hooks_path) {
            return Some(git::override_refusal("").text());
        }
        let effects = request::Effects::of(&reading);
        let whole = before.at(&effects, usize::MAX, cwd);
        let place_before = (starter == Starter::Text).then(|| live.place());
        live.keep(&reading);
        let start = before.stands.as_deref();
        let start = start.or_else(|| cwd.and_then(Path::to_str));
        let store = record::Store::of(&reading, start.unwrap_or_default(), (place.data)());
        let quoted = reading.quoted.iter();
        texts.extend(quoted.map(|text| {
            let mut whole = whole.clone();
            whole.stands = store.inner(store.end());
            (text.clone(), false, starter, whole)
        }));
        for call in &reading.calls {
            let carried = match carried::tails(&reading, call) {
                Ok(carried) => carried,
                Err(refusal) => return Some(refusal.text()),
            };
            let mut started = std::iter::once(call).chain(&carried);
            if let Some(refusal) = started.find_map(|call| kill::judge(&reading, call)) {
                return Some(refusal.text());
            }
            let piped = reading.piped(call.at);
            let poured = reading.poured(call.at);
            for mut made in values::calls(&reading, call, &mut left) {
                if let Some(refusal) = record::judge(&store, &reading, &made) {
                    return Some(refusal.text());
                }
                staging.see(&reading, (call, &made), starter, place.is_whole);
                made.piped.clone_from(&piped);
                made.poured.clone_from(&poured);
                let (mut inner, mut inner_carried) = (Vec::new(), Vec::new());
                let carried = match carried::tails(&reading, &made) {
                    Ok(carried) => carried,
                    Err(refusal) => return Some(refusal.text()),
                };
                for carried in &carried {
                    staging.see(&reading, (call, carried), Starter::Carried, place.is_whole);
                    live.see(carried);
                }
                live.see(&made);
                if let Some(cwd) = cwd {
                    let calls = std::iter::once(&made).chain(&carried);
                    let found = calls.filter_map(|one| discard::folder(&store, &reading, one, cwd));
                    thrown.extend(found);
                }
                // A value that the pipe itself does not show.
                if let Some((first, words)) = made.words.split_first()
                    && ["echo", "printf"].contains(&program(&first.text))
                {
                    let mut start = before.at(&effects, call.at, cwd);
                    start.stands = store.inner(store.here(call.at));
                    for shell in reading.shells_after(call.at, &SHELLS) {
                        let mut shell = shell.clone();
                        shell.piped = vec![words.to_vec()].into();
                        let given = shell_texts(shell.words.get(1..).unwrap_or_default(), &shell);
                        let given = given.into_iter();
                        texts
                            .extend(given.map(|text| (text, is_temporary, starter, start.clone())));
                    }
                }
                let mut here = before.at(&effects, call.at, cwd);
                if std::iter::once(&made).chain(&carried).any(starts_elsewhere) {
                    here = here.moved();
                }
                here.stands = store.inner(&store.folder_of(&reading, &made));
                let around = cwd.map(|cwd| request::Surroundings { cwd, before: &here });
                let of_text: Vec<_> = std::iter::once(&made)
                    .chain(&carried)
                    .flat_map(started_by)
                    .collect();
                let mut found = judge(made, base, around.as_ref(), &mut inner);
                let is_read = |refusal: &Refusal| !matches!(refusal, Refusal::Hidden(_));
                for carried in carried {
                    found = found.or_else(|| {
                        judge(carried, base, around.as_ref(), &mut inner_carried).filter(is_read)
                    });
                }
                if starter == Starter::Text {
                    found = found
                        .filter(is_read)
                        .filter(|refusal| !matches!(refusal, Refusal::Request(_)));
                }
                match found {
                    Some(Refusal::Merge(_) | Refusal::Request(_)) if !(place.is_project)() => {}
                    Some(refusal) => return Some(refusal.text()),
                    None => {}
                }
                let is_temporary = staging.is_temporary;
                let inner = inner.into_iter().map(|text| (text, starter));
                let carried = inner_carried.into_iter();
                let inner = inner.chain(carried.map(|text| (text, Starter::CarriedShell)));
                let inner = inner.chain(of_text.into_iter().map(|text| (text, Starter::Text)));
                texts.extend(inner.map(|(text, by)| (text, is_temporary, by, here.clone())));
            }
        }
        if let Some(before) = place_before {
            live.go_back(before);
        }
        if text == command
            && let Some(refusal) = lost_cd::refusal(&store, &reading)
        {
            return Some(refusal);
        }
        let mut most = values::MOST;
        for call in &reading.writes {
            let made = values::calls(&reading, call, &mut most);
            if let Some(refusal) = made
                .iter()
                .find_map(|made| record::judge(&store, &reading, made))
            {
                return Some(refusal.text());
            }
        }
        let mut unread = reading.unread.iter().map(|word| program(word));
        if starter != Starter::Text
            && let Some(name) = unread.find(|word| PROGRAMS.contains(word))
            && unread.any(|word| DECIDING.contains(&word) || word.contains(RUN_TIME))
        {
            return Some(format!(
                "The guard cannot read the part of this command that holds `{name}`. Give that command on its own, in plain form."
            ));
        }
    }
    let ask = Ask {
        packaged: place.packaged,
        has: place.has,
        unmerged: &|script| {
            let bases = base();
            if bases.is_empty() {
                return (place.unmerged)(None, script);
            }
            let mut each = bases.iter();
            each.find_map(|base| (place.unmerged)(Some(base), script))
        },
        untried: &|script| (place.untried)(&base(), script),
    };
    if let Some(refusal) = live.refusal(&ask)
        && (place.is_project)()
    {
        return Some(refusal.text());
    }
    let waits = || wait::refusal(command).filter(|_| !place.in_background);
    staging.refusal().or_else(waits).map(Refusal::text)
}

/// Whether a line of a script stops programs that others can have started.
pub(crate) fn stops_others(line: &str) -> bool {
    kill::picks_others(line)
}

/// The words of each program that a shell command starts, and of a program that only starts it.
pub(crate) fn programs(command: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    let mut texts = vec![command.to_owned()];
    while let Some(text) = texts.pop() {
        let calls = shell::read(&text).map(|reading| reading.calls);
        for mut call in calls.unwrap_or_default() {
            let words = |words: &[Word]| words.iter().map(|word| word.text.clone()).collect();
            found.extend((!call.assignments.is_empty()).then(|| words(&call.assignments)));
            found.push(words(&call.words));
            let all = call.words.len();
            unwrap(&mut call, &mut texts);
            if call.words.len() < all {
                found.push(words(&call.words));
            }
            if let Some((first, rest)) = call.words.split_first()
                && SHELLS.contains(&program(&first.text))
            {
                texts.extend(shell_text(rest, &call.input));
            }
        }
    }
    found
}

/// A command of a shell text, with what the text does before it to the environment that the command gets.
#[derive(Clone, Default)]
pub(crate) struct Ran {
    /// The words of the command, and without a program that only starts it.
    pub words: Vec<Vec<String>>,
    /// The folders that the text goes to before this command, each from the one before.
    pub moves: Vec<String>,
    /// The names that the text unsets or empties for this command.
    pub gone: BTreeSet<String>,
    /// Whether the command gets an empty environment, as after `env -i`.
    pub is_cleared: bool,
    /// The names that the text gives a value, which an empty environment then holds.
    pub given: BTreeSet<String>,
}

impl Ran {
    /// An assignment in front of the command, or one that `env` takes.
    fn assigns(&mut self, word: &Word) {
        if word.text == "-" {
            self.is_cleared = true;
            self.given.clear();
            return;
        }
        let Some((name, value)) = word.text.split_once('=') else {
            return;
        };
        if value.is_empty() {
            self.gone.insert(name.to_owned());
            return;
        }
        // `X="$X"` passes on what is there.
        if !shell::is_itself(&word.source) {
            self.gone.remove(name);
        }
        self.given.insert(name.to_owned());
    }

    /// What the earlier commands of the shell do to its environment, in their order.
    fn follow<'c>(&mut self, changes: impl Iterator<Item = &'c (usize, String, Change)>) {
        let mut unexported = self.gone.clone();
        let mut empty = std::mem::take(&mut self.gone);
        for (_, name, change) in changes {
            match change {
                Change::Unset => {
                    unexported.insert(name.clone());
                    empty.insert(name.clone());
                }
                Change::Unexport => {
                    unexported.insert(name.clone());
                }
                Change::Empty => {
                    empty.insert(name.clone());
                }
                Change::Set => {
                    empty.remove(name);
                    if !unexported.contains(name) {
                        self.given.insert(name.clone());
                    }
                }
                Change::Export => {
                    unexported.remove(name);
                }
            }
        }
        self.gone = &unexported | &empty;
    }
}

/// Each program that a shell text starts, also inside a text that it gives to a shell.
pub(crate) fn commands_run(command: &str) -> Vec<Ran> {
    let mut found = Vec::new();
    let mut texts = vec![(command.to_owned(), Ran::default())];
    while let Some((text, before)) = texts.pop() {
        let Ok(mut reading) = shell::read(&text) else {
            continue;
        };
        let calls = std::mem::take(&mut reading.calls);
        let is_cd = |call: &&Call| call.words.first().is_some_and(|word| word.text == "cd");
        let moved: Vec<(usize, String)> = calls
            .iter()
            .filter(is_cd)
            .filter_map(|call| Some((call.at, call.words.get(1..)?.last()?.text.clone())))
            .collect();
        for mut call in calls {
            // What one part does holds for a later command of the same shell, not outside a shell of its own.
            let reaches = |from: usize| {
                let mut own = reading.subshells.iter().filter(|part| part.contains(&from));
                from < call.at && own.all(|part| part.contains(&call.at))
            };
            let mut here = before.clone();
            here.follow(reading.changed.iter().filter(|(at, ..)| reaches(*at)));
            let folders = moved.iter().filter(|(at, _)| reaches(*at));
            here.moves.extend(folders.map(|(_, folder)| folder.clone()));
            let words = |words: &[Word]| -> Vec<String> {
                words.iter().map(|word| word.text.clone()).collect()
            };
            let mut all = vec![words(&call.words)];
            let length = call.words.len();
            let mut inner = Vec::new();
            let in_front = call.assignments.len();
            let options = unwrap(&mut call, &mut inner);
            // Those in front of the command come before `env` clears or drops, and those of `env` after.
            let (front, of_env) = call.assignments.split_at(in_front);
            front.iter().for_each(|word| here.assigns(word));
            for option in options {
                match option {
                    Argument::Flag(flag) if flag == "-i" || flag == "--ignore-environment" => {
                        here.is_cleared = true;
                        here.given.clear();
                    }
                    Argument::Value(flag, value) if flag == "-u" || flag == "--unset" => {
                        here.given.remove(&value.text);
                        here.gone.insert(value.text);
                    }
                    Argument::Value(flag, value) if flag == "-C" || flag == "--chdir" => {
                        here.moves.push(value.text);
                    }
                    _ => {}
                }
            }
            of_env.iter().for_each(|word| here.assigns(word));
            if call.words.len() < length {
                all.push(words(&call.words));
            }
            if let Some((first, rest)) = call.words.split_first()
                && SHELLS.contains(&program(&first.text))
            {
                inner.extend(shell_text(rest, &call.input));
            }
            texts.extend(inner.into_iter().map(|text| (text, here.clone())));
            here.words = all;
            found.push(here);
        }
    }
    found
}

/// The folder of each `git push` in the command that sends something, as far as plain words name it.
pub(crate) fn pushed_from(command: &str, cwd: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut texts = vec![(command.to_owned(), cwd.to_owned())];
    while let Some((text, mut here)) = texts.pop() {
        let calls = shell::read(&text).map(|reading| reading.calls);
        for mut call in calls.unwrap_or_default() {
            let mut inner = Vec::new();
            let mut start = here.clone();
            for option in unwrap(&mut call, &mut inner) {
                if let Argument::Value(flag, folder) = option
                    && matches!(&*flag, "-C" | "--chdir")
                {
                    start.push(&folder.text);
                }
            }
            let Some((first, rest)) = call.words.split_first() else {
                continue;
            };
            match program(&first.text) {
                "cd" | "pushd" => here.extend(rest.last().map(|word| &word.text)),
                "git" => found.extend(git::pushed_from(rest, &start)),
                name if SHELLS.contains(&name) => inner.extend(shell_text(rest, &call.input)),
                _ => {}
            }
            texts.extend(inner.into_iter().map(|text| (text, here.clone())));
        }
    }
    // Words that the shell fills in can lead back to the folder where the command starts.
    if !found.is_empty() && !found.iter().any(|one| one == cwd) {
        found.push(cwd.to_owned());
    }
    found
}

const SHELLS: [&str; 6] = ["sh", "bash", "zsh", "dash", "ash", "ksh"];
const PROGRAMS: [&str; 3] = ["git", "gh", "glab"];

/// The words after those programs that a refusal can follow from.
const DECIDING: [&str; 10] = [
    "push", "commit", "merge", "pull", "rebase", "am", "config", "pr", "mr", "api",
];

fn program(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// Whether `env -C` starts the program in another folder.
fn starts_elsewhere(call: &Call) -> bool {
    let of_env = unwrap(&mut call.clone(), &mut Vec::new());
    of_env.iter().any(
        |option| matches!(option, Argument::Value(flag, _) if matches!(&**flag, "-C" | "--chdir")),
    )
}

/// The commands that the text on the input of a program in another language starts.
fn started_by(call: &Call) -> Vec<String> {
    let mut call = call.clone();
    unwrap(&mut call, &mut Vec::new());
    let name = call.words.first().map(|first| program(&first.text));
    name.and_then(code_flags)
        .and_then(|_| fed::text(&call))
        .map(|(language, text)| started_text::commands(language, &text))
        .unwrap_or_default()
}

fn judge(
    mut call: Call,
    base: &dyn Fn() -> Vec<String>,
    around: Option<&request::Surroundings<'_>>,
    texts: &mut Vec<String>,
) -> Option<Refusal> {
    unwrap(&mut call, texts);
    let overridden = call.assignments.iter().any(git::carries_hooks_path);
    let first = call.words.first().cloned().unwrap_or_default();
    let words = call.words.get(1..).unwrap_or_default();
    let name = program(&first.text);
    let is_fed = call.input.is_empty();
    let takes_text = ["gh", "glab"].contains(&name) || name.contains(RUN_TIME);
    let piped = (is_fed && takes_text).then(|| call.piped.concat());
    let input = piped.as_ref().unwrap_or(&call.input);
    let found = match name {
        "git" => {
            texts.extend(git::texts(words));
            return git::carried_option(words, &call.assignments)
                .or_else(|| git::judge(words, overridden, base));
        }
        "gh" | "glab" => {
            let sends = words.iter().any(|word| word.text == "api");
            let filled = around.filter(|_| sends);
            let fed: Vec<&Word> = call.files.iter().chain(call.poured.iter()).collect();
            let filled = filled.map(|around| request::with_files(words, &fed, around));
            let program = if name == "gh" { "gh" } else { "glab" };
            host::judge(program, filled.as_deref().unwrap_or(words), input, base).or_else(|| {
                around
                    .and_then(|around| {
                        request::judge(
                            name,
                            words,
                            &call.assignments,
                            (&call.input, &call.files),
                            around,
                        )
                    })
                    .map(Refusal::Request)
            })
        }
        _ if SHELLS.contains(&name) => {
            texts.extend(shell_texts(words, &call));
            texts.extend(words.iter().flat_map(printed_texts));
            None
        }
        _ if let Some(flags) = code_flags(name) => {
            texts.extend(code_texts(words, flags));
            None
        }
        "source" | "."
            if words
                .first()
                .is_some_and(|word| word.source.starts_with("<(")) =>
        {
            texts.extend(words.iter().flat_map(printed_texts));
            None
        }
        "source" | "." if words.first().is_some_and(is_input) => {
            let piped = call.piped.iter().flat_map(|words| piped_texts(words));
            texts.extend(call.input.last().map(|word| word.text.clone()));
            texts.extend(piped);
            None
        }
        "eval" => {
            let words: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
            texts.push(words.join(" "));
            None
        }
        _ if name.contains(RUN_TIME) => {
            let judged = [
                git::judge(words, false, base),
                host::judge("gh", words, input, base),
                host::judge("glab", words, input, base),
            ];
            let named = |found: &Option<Refusal>| {
                matches!(found, Some(Refusal::Named(_) | Refusal::Merge(_)))
            };
            judged
                .iter()
                .any(named)
                .then_some(Refusal::Hidden("the program name"))
        }
        _ => None,
    };
    let found = found.or_else(|| deploy::judge(name, words));
    found.or_else(|| overridden.then(|| git::override_refusal("")))
}

/// What `echo` or `printf` in `<(...)` or `$(...)` gives a shell.
fn printed_texts(word: &Word) -> Vec<String> {
    let source = word.source.trim_matches('"');
    let inner = source.strip_prefix("<(").or(source.strip_prefix("$("));
    let inner = inner.and_then(|inner| inner.strip_suffix(')'));
    let reading = inner.and_then(|inner| shell::read(inner).ok());
    let calls = reading.map(|reading| reading.calls).unwrap_or_default();
    let words = calls.iter().filter_map(|call| call.words.split_first());
    let printed = words.filter(|(first, _)| ["echo", "printf"].contains(&program(&first.text)));
    printed.flat_map(|(_, words)| piped_texts(words)).collect()
}

/// The options that hold a program text of another language.
fn code_flags(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "node" | "bun" => Some(&["-e", "-p", "--eval", "--print"]),
        "perl" | "ruby" => Some(&["-e"]),
        _ if name.starts_with("python") => Some(&["-c"]),
        _ => None,
    }
}

/// The texts in quotes of a program that can start a command, each alone and all as one command.
fn code_texts(words: &[Word], flags: &[&str]) -> Vec<String> {
    const STARTS: [&str; 9] = [
        "system(",
        "exec(",
        "execSync(",
        "execFile",
        "spawn",
        "popen(",
        "Popen(",
        "run(",
        "call(",
    ];
    let at = words.iter().position(|word| flags.contains(&&*word.text));
    let Some(code) = at.and_then(|at| words.get(at + 1)) else {
        return Vec::new();
    };
    if !STARTS.iter().any(|start| code.text.contains(start)) {
        return Vec::new();
    }
    let mut texts = Vec::new();
    let mut open: Option<(char, String)> = None;
    let mut signs = code.text.chars();
    while let Some(sign) = signs.next() {
        match &mut open {
            Some((quote, text)) if sign == *quote => {
                texts.push(std::mem::take(text));
                open = None;
            }
            Some((_, text)) if sign == '\\' => text.extend(signs.next()),
            Some((_, text)) => text.push(sign),
            None => {
                open = ['"', '\'', '`']
                    .contains(&sign)
                    .then(|| (sign, String::new()))
            }
        }
    }
    texts.push(texts.join(" "));
    texts
}

/// The texts that a shell can run: its own, or each that a pipe can give it.
fn shell_texts(words: &[Word], call: &Call) -> Vec<String> {
    let own = shell_text(words, &call.input);
    // With `-n` a shell only reads the text, and a later `+n` starts it again.
    let is_check = words.iter().any(|word| word.text == "-n")
        && !words.iter().any(|word| word.text.starts_with('+'));
    if own.is_some() || is_check {
        return own.into_iter().collect();
    }
    let takes = shell_text(words, &[Word::default()]).is_some();
    let piped = call.piped.iter().filter(|_| takes);
    piped.flat_map(|words| piped_texts(words)).collect()
}

fn shell_text(words: &[Word], input: &[Word]) -> Option<String> {
    let form = Form {
        values: "oO",
        long: &["rcfile", "init-file"],
        ..Form::default()
    };
    let (mut options, mut at) = options::scan(words, form, true);
    // `+x` and `+o posix` switch an option of the shell off, and more options can follow.
    while let Some(word) = words.get(at)
        && word.text.starts_with('+')
    {
        options.extend(word.text.contains('c').then(|| Argument::Flag("-c".into())));
        at += 1 + usize::from(word.text.ends_with(['o', 'O']));
        let (more, next) = options::scan(words.get(at..).unwrap_or_default(), form, true);
        options.extend(more);
        at += next;
    }
    let has = |letter: &str| {
        options
            .iter()
            .any(|option| matches!(option, Argument::Flag(name) if name == letter))
    };
    let operand = words.get(at);
    if has("-c") {
        return operand.map(|word| word.text.clone());
    }
    if operand.is_none_or(|word| word.text == "-" || is_input(word)) || has("-s") {
        return input.last().map(|word| word.text.clone());
    }
    None
}

/// Whether a file name stands for the input of the command.
fn is_input(word: &Word) -> bool {
    ["/dev/stdin", "/dev/fd/0", "/proc/self/fd/0"].contains(&&*word.text)
}

/// What `echo` or `printf` can give a shell: its words as one line, and each word alone.
fn piped_texts(words: &[Word]) -> Vec<String> {
    let texts = words.iter().map(|word| word.text.replace("\\n", "\n"));
    let texts: Vec<String> = texts.collect();
    let line = (texts.len() > 1).then(|| texts.join(" "));
    texts.into_iter().chain(line).collect()
}

struct Wrapper {
    form: Form,
    operands: usize,
    assignments: bool,
}

fn wrapper(name: &str) -> Option<Wrapper> {
    let (values, long): (_, &'static [&'static str]) = match name {
        "env" => ("uCS", &["unset", "chdir", "split-string"]),
        "command" | "nohup" | "busybox" | "coproc" | "cross-env" | "cross-env-shell" => ("", &[]),
        "exec" => ("a", &[]),
        "time" => ("fo", &["format", "output"]),
        "timeout" => ("ks", &["kill-after", "signal"]),
        "nice" => ("n", &["adjustment"]),
        "setsid" => ("", &[]),
        "stdbuf" => ("ioe", &["input", "output", "error"]),
        "ionice" => ("cnpPu", &["class", "classdata", "pid", "pgid", "uid"]),
        "flock" => ("wEc", &["wait", "timeout", "conflict-exit-code", "command"]),
        "xvfb-run" => (
            "efnpsw",
            &[
                "error-file",
                "auth-file",
                "server-num",
                "auth-protocol",
                "server-args",
                "wait",
            ],
        ),
        "caffeinate" => ("tw", &[]),
        "sudo" => (
            "ughpCDRTUrt",
            &[
                "user",
                "group",
                "host",
                "prompt",
                "close-from",
                "chdir",
                "chroot",
                "command-timeout",
                "other-user",
                "role",
                "type",
            ],
        ),
        "xargs" => (
            "nPILdasE",
            &[
                "max-args",
                "max-procs",
                "delimiter",
                "arg-file",
                "max-chars",
            ],
        ),
        _ => return None,
    };
    Some(Wrapper {
        form: Form {
            values,
            attached: if name == "xargs" { "iel" } else { "" },
            long,
            short_forms: false,
        },
        operands: usize::from(matches!(name, "timeout" | "flock")),
        assignments: matches!(
            name,
            "env" | "sudo" | "time" | "coproc" | "cross-env" | "cross-env-shell"
        ),
    })
}

/// Takes away each program that only starts the program after it, and gives the options of `env`.
fn unwrap(call: &mut Call, texts: &mut Vec<String>) -> Vec<Argument> {
    let mut of_env = Vec::new();
    while let Some((name, found)) = call.words.first().and_then(|first| {
        let name = program(&first.text).to_owned();
        wrapper(&name).map(|found| (name, found))
    }) {
        let words = call.words.split_off(1);
        let (options, mut at) = options::scan(&words, found.form, true);
        let mut replaced = None;
        if name == "env" {
            of_env.extend(options.iter().cloned());
        }
        for option in &options {
            match option {
                Argument::Flag(flag) if name == "command" && matches!(&**flag, "-v" | "-V") => {
                    call.words.clear();
                    return of_env;
                }
                Argument::Value(flag, value) if name == "env" => {
                    if matches!(&**flag, "-S" | "--split-string") {
                        texts.push(value.text.clone());
                    }
                }
                Argument::Flag(flag) if name == "xargs" && flag == "-i" => {
                    replaced = Some("{}".to_owned());
                }
                Argument::Value(flag, value)
                    if name == "flock" && matches!(&**flag, "-c" | "--command") =>
                {
                    texts.push(value.text.clone());
                }
                Argument::Flag(flag) if name == "setsid" && matches!(&**flag, "-f" | "--fork") => {
                    // No time is spent here, and a limit of 0 means none.
                    call.limit = Some(Word::plain("0.001"));
                }
                Argument::Value(flag, value)
                    if name == "xargs" && matches!(&**flag, "-I" | "--replace") =>
                {
                    replaced = Some(value.text.clone());
                }
                _ => {}
            }
        }
        if name == "timeout" {
            call.limit = words.get(at).cloned();
        }
        at += found.operands;
        if name == "coproc" {
            at += named_coproc(call, &words);
        }
        while found.assignments
            && let Some(word) = words.get(at)
            && (word.is_all_run_time() && name == "env"
                || is_assignment(&word.text)
                || word.text == "-")
        {
            call.assignments.push(word.clone());
            at += 1;
        }
        call.words = words.get(at..).unwrap_or_default().to_vec();
        if name == "flock"
            && let Some(text) = flock_text(&call.words)
        {
            texts.push(text);
            call.words.clear();
        }
        if name == "cross-env-shell" {
            let words = std::mem::take(&mut call.words);
            let words: Vec<String> = words.into_iter().map(|word| word.text).collect();
            texts.push(words.join(" "));
        } else if name == "xargs" {
            given_at_run_time(&mut call.words, replaced.as_deref());
        }
    }
    of_env
}

/// The words that `coproc` takes before a compound command: its name, which it sets, and a `{`.
fn named_coproc(call: &mut Call, words: &[Word]) -> usize {
    const OPENS: [&str; 7] = ["{", "while", "until", "for", "if", "case", "select"];
    match words {
        [open, ..] if open.text == "{" => 1,
        [name, open, ..] if OPENS.contains(&&*open.text) => {
            call.assignments.push(name.clone());
            1 + usize::from(open.text == "{")
        }
        _ => 0,
    }
}

/// The text that `flock <file>` gives to a shell.
fn flock_text(words: &[Word]) -> Option<String> {
    let (option, rest) = words.split_first()?;
    if let Some(text) = option.text.strip_prefix("--command=") {
        return Some(text.to_owned());
    }
    let is_command = matches!(&*option.text, "-c" | "--command");
    rest.first()
        .filter(|_| is_command)
        .map(|word| word.text.clone())
}

fn is_assignment(text: &str) -> bool {
    text.split_once('=').is_some_and(|(name, _)| {
        name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && name.starts_with(|c: char| !c.is_ascii_digit())
    })
}

fn given_at_run_time(words: &mut Vec<Word>, replaced: Option<&str>) {
    match replaced.filter(|mark| !mark.is_empty()) {
        Some(mark) => {
            for word in words {
                word.text = word.text.replace(mark, &RUN_TIME.to_string());
            }
        }
        None if !words.is_empty() => words.push(Word::plain(&RUN_TIME.to_string())),
        None => {}
    }
}
