use super::host::{API, BEFORE, segments};
use super::options::{Argument, Form, is_off, scan};
use super::own_names;
use super::shell::{self, Call, RUN_TIME, Word};
use super::{starts_elsewhere, unwrap, values, wait};
use crate::git;
use crate::versions::newest;
use std::path::{Component, Path, PathBuf};

const UNREADABLE: &str = "The guard cannot read the body of this request";
const UNREAD_PLAN: &str = "The guard cannot read what this branch adds to its plans";
const CHECK_STORE: &str =
    "Next step: repair the Git store, as `git fsck` shows it, then run the command again.";
const WRITE_IT: &str = "Next step: write the body to a file with its own command, then give that file by its path. `hard-eng request write --base <branch>` prints a body to start from.";
const HARD_ENG: &str = "sgaabdu4/hard-eng";
const DRAFT: &str = "This opens the request as a draft, and ship refuses a draft. Next step: Open it ready, without the draft option.";

/// What stands before one command of the line.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct Before {
    folder: Folder,
    written: Vec<Written>,
    repo: Option<String>,
    /// The line sets this variable, so its value is not the one of the shell.
    sets_pwd: bool,
    sets_cdpath: bool,
    /// The folder that the store of the answers sees for a text that starts in another one.
    pub stands: Option<String>,
}

/// Where the shell stands.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
enum Folder {
    #[default]
    Start,
    Literal(PathBuf),
    Unknown,
}

impl Folder {
    fn path<'p>(&'p self, cwd: &'p Path) -> Option<&'p Path> {
        match self {
            Folder::Start => Some(cwd),
            Folder::Literal(path) => Some(path),
            Folder::Unknown => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Written {
    path: String,
    /// A `cd` ran before the write, so a relative path may start anywhere.
    moved: bool,
}

/// What the commands of one text do to the commands after them.
pub(super) struct Effects<'r> {
    reading: &'r shell::Reading,
    moves: Vec<Move<'r>>,
    /// The targets of `tee` and of redirects, also of a shell that a command starts.
    written: Vec<Target>,
}

struct Move<'r> {
    at: usize,
    /// The words of a `cd`; none for a move that cannot be followed.
    words: Option<&'r [Word]>,
    /// Where the part ends that the shell reaches only when it has run.
    until: usize,
}

/// More folder changes in one text are not followed.
const MOST_MOVES: usize = 64;
/// The largest file that the guard reads.
const MOST_BYTES: u64 = 4 * 1024 * 1024;

struct Target {
    from: usize,
    path: String,
    moved: bool,
}

impl<'r> Effects<'r> {
    pub(super) fn of(reading: &'r shell::Reading) -> Self {
        let mut moves = Vec::new();
        let mut written = Vec::new();
        let mut left = values::MOST;
        for call in &reading.calls {
            let words = behind_front(&call.words);
            let (at, until) = (call.at, call.until);
            match words.split_first() {
                Some((first, rest)) if first.text == "cd" => {
                    let mut own = call.assignments.iter();
                    let is_searched = own.any(|one| one.text.starts_with("CDPATH="));
                    let words = (!is_searched && !reading.is_function("cd")).then_some(rest);
                    moves.push(Move { at, words, until });
                }
                Some((first, _)) if ["pushd", "popd"].contains(&&*first.text) => {
                    moves.push(Move {
                        at,
                        words: None,
                        until: 0,
                    });
                }
                Some((first, _)) if first.text == "tee" => {
                    written.extend(targets(reading, call, &mut left));
                }
                _ => {}
            }
            for text in carried_texts(call) {
                let inner = Inner::of(&text);
                if inner.moves && words.first().is_some_and(|first| first.text == "eval") {
                    moves.push(Move {
                        at,
                        words: None,
                        until: 0,
                    });
                }
                written.extend(inner.written.into_iter().map(|path| Target {
                    from: at,
                    path,
                    moved: inner.moves || starts_elsewhere(call),
                }));
            }
        }
        for write in &reading.writes {
            written.extend(targets(reading, write, &mut left));
        }
        Effects {
            reading,
            moves,
            written,
        }
    }

    fn sets(&self, variable: &str) -> bool {
        let reading = self.reading;
        reading.assigned.iter().any(|one| one.name == variable)
            || reading.unfollowed.contains(variable)
            || reading.unfollowed.contains("*")
    }
}

/// The files behind a `tee`, with the values of the variables that the text sets.
fn targets(reading: &shell::Reading, call: &Call, left: &mut usize) -> Vec<Target> {
    let mut found = Vec::new();
    for made in values::calls(reading, call, left) {
        let words = behind_front(&made.words).iter().skip(1);
        found.extend(words.map(|word| Target {
            from: call.at,
            path: spelled(word),
            moved: false,
        }));
    }
    found
}

fn behind_front(words: &[Word]) -> &[Word] {
    let is_front = |word: &&Word| ["builtin", "command"].contains(&&*word.text);
    let front = words.iter().take_while(is_front).count();
    words.get(front..).unwrap_or_default()
}

/// The texts that a command gives to a shell, as `bash -c` and `eval` do.
fn carried_texts(call: &Call) -> Vec<String> {
    let mut call = call.clone();
    let mut texts = Vec::new();
    unwrap(&mut call, &mut texts);
    texts.extend(wait::started(&call));
    texts
}

/// What a text for another shell writes, and whether it moves.
#[derive(Default)]
struct Inner {
    written: Vec<String>,
    moves: bool,
}

impl Inner {
    fn of(text: &str) -> Inner {
        let Ok(reading) = shell::read(text) else {
            return Inner::default();
        };
        let effects = Effects::of(&reading);
        Inner {
            moves: !effects.moves.is_empty(),
            written: effects.written.into_iter().map(|one| one.path).collect(),
        }
    }
}

impl Before {
    /// What stands before the place `at` of a text that starts after `self`.
    pub(super) fn at(&self, effects: &Effects<'_>, at: usize, cwd: Option<&Path>) -> Before {
        let reading = effects.reading;
        let in_shell = |from: usize, at: usize| {
            let mut own = reading.subshells.iter().chain(&reading.background);
            from < at && !own.any(|range| range.contains(&from) && !range.contains(&at))
        };
        let mut before = self.clone();
        before.sets_pwd |= effects.sets("PWD");
        before.sets_cdpath |= effects.sets("CDPATH");
        let mut moved = Vec::new();
        // Following very many moves for each command takes longer than the hook has.
        let is_crowded = effects.moves.len() > MOST_MOVES;
        let mut moves = effects.moves.as_slice();
        if is_crowded {
            moves = &[];
        }
        // A later call of a function with a `cd` cannot be seen.
        let mut is_lost = is_crowded;
        let is_repeated = |from: usize| {
            let mut again = reading.loops.iter().map(|one| &one.range);
            again.any(|range| range.contains(&from))
        };
        let is_in_function = |from: usize| {
            let mut later = reading.functions.iter().map(|(range, _)| range);
            later.any(|range| range.contains(&from))
        };
        for one in moves.iter().filter(|one| one.at < at) {
            let here = cwd.and_then(|cwd| before.folder.path(cwd));
            if !is_repeated(one.at)
                && !is_in_function(one.at)
                && one.words.is_some_and(|words| stays(words, here))
            {
                continue;
            }
            moved.push(one.at);
            if in_shell(one.at, at) {
                let in_function = is_in_function(one.at);
                is_lost |= in_function;
                let has_run = at < one.until && !in_function && !is_repeated(one.at);
                let to = one.words.filter(|_| has_run);
                let to = to.and_then(|words| entered(words, here, before.sets_cdpath));
                before.folder = to.map_or(Folder::Unknown, Folder::Literal);
            }
        }
        // The next turn of a loop starts where the last one ended.
        is_lost |= reading.loops.iter().any(|one| {
            let mut later = moves.iter().filter(|next| next.at > at);
            one.range.contains(&at) && later.any(|next| one.range.contains(&next.at))
        });
        if is_lost {
            before.folder = Folder::Unknown;
        }
        // A redirect in front of the command starts where the command starts.
        let targets = effects.written.iter().filter(|one| one.from <= at);
        before.written.extend(targets.map(|one| Written {
            path: one.path.clone(),
            moved: one.moved
                || is_crowded
                || self.folder != Folder::Start
                || moved.iter().any(|from| in_shell(*from, one.from)),
        }));
        for (from, word) in &reading.repositories {
            if in_shell(*from, at) {
                let value = word.text.strip_prefix("GH_REPO=").unwrap_or_default();
                before.repo = Some(value.to_owned()).filter(|value| !value.is_empty());
            }
        }
        before
    }

    /// Notes that this command starts in another folder.
    pub(super) fn moved(&self) -> Before {
        Before {
            folder: Folder::Unknown,
            ..self.clone()
        }
    }
}

/// The one folder that the words of a `cd` name.
fn named(words: &[Word]) -> Option<String> {
    let [word] = words else {
        return None;
    };
    let is_plain = word.is_known()
        && !word.text.is_empty()
        && !word.text.starts_with('-')
        && !word.text.contains(['*', '?', '[', '{'])
        && (!word.source.starts_with('~') || word.source.starts_with("~/"));
    is_plain.then(|| spelled(word))
}

/// Whether a `cd` names the folder where the shell stands.
fn stays(words: &[Word], here: Option<&Path>) -> bool {
    let (Some(to), Some(here)) = (named(words), here) else {
        return false;
    };
    let to = here.join(to).canonicalize();
    to.is_ok_and(|to| here.canonicalize().is_ok_and(|own| own == to))
}

/// The folder where a `cd` from `here` leads, when the shell and the disk agree on it.
fn entered(words: &[Word], here: Option<&Path>, sets_cdpath: bool) -> Option<PathBuf> {
    let to = named(words)?;
    let is_searched = sets_cdpath || std::env::var_os("CDPATH").is_some_and(|one| !one.is_empty());
    if is_searched && !to.starts_with(['/', '.']) {
        return None;
    }
    let joined = if Path::new(&to).is_absolute() {
        PathBuf::from(to)
    } else {
        here?.join(to)
    };
    let logical = plain(&joined);
    let real = joined.canonicalize().ok()?;
    (real.is_dir() && logical.canonicalize().ok()? == real).then_some(logical)
}

/// The path without its `.` and `..` parts.
pub(crate) fn plain(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                plain.pop();
            }
            part => plain.push(part),
        }
    }
    plain
}

/// The path of a word as the shell gives it: a `~/` that stands first and unquoted is the home folder.
fn spelled(word: &Word) -> String {
    let below = word
        .text
        .strip_prefix("~/")
        .filter(|_| word.source.starts_with("~/"));
    match (below, std::env::var("HOME")) {
        (Some(below), Ok(home)) => format!("{home}/{below}"),
        _ => word.text.clone(),
    }
}

/// True when a write of this command can change the file `name`.
fn is_written(name: &str, around: &Surroundings<'_>) -> bool {
    let place = |path: PathBuf| {
        let plain = plain(&path);
        plain.canonicalize().unwrap_or(plain)
    };
    let here = around.before.folder.path(around.cwd);
    let target = place(here.unwrap_or(around.cwd).join(name));
    around.before.written.iter().any(|written| {
        let path = Path::new(&written.path);
        // Where such a path starts is not known, so only the name can be compared.
        let is_loose = written.path.contains(RUN_TIME) || written.moved && path.is_relative();
        if is_loose {
            let last = written.path.rsplit('/').next().unwrap_or_default();
            last.contains(RUN_TIME) || path.file_name() == Path::new(name).file_name()
        } else {
            place(around.cwd.join(path)) == target
        }
    })
}

/// What a command gives a new or a changed request.
#[derive(Default)]
struct Asked {
    bodies: Vec<Source>,
    title: Option<Source>,
    base: Option<Word>,
    /// The branch that the request brings, when the command names one.
    head: Option<Word>,
    repo: Option<String>,
    draft: bool,
    creates: bool,
    is_issue: bool,
    /// Whether the command attaches a file, such as a picture of a screen.
    attaches: bool,
}

enum Source {
    Text(Word),
    File(Word),
}

pub(super) struct Surroundings<'s> {
    pub cwd: &'s Path,
    pub before: &'s Before,
}

impl Surroundings<'_> {
    /// The word with the folder of the shell in the place of `$PWD`.
    fn filled(&self, word: &Word) -> Word {
        let here = self.before.folder.path(self.cwd).and_then(Path::to_str);
        match here.filter(|_| !self.before.sets_pwd) {
            Some(here) => word.filled("PWD", here),
            None => word.clone(),
        }
    }
}

/// The here-documents of a command, and the files that it reads through `<`.
type Given<'g> = (&'g [Word], &'g [Word]);

/// Why `gh` or `glab` may not set this body or open this draft.
pub(super) fn judge(
    program: &str,
    words: &[Word],
    assignments: &[Word],
    given: Given<'_>,
    around: &Surroundings<'_>,
) -> Option<String> {
    let words: Vec<Word> = words.iter().map(|word| around.filled(word)).collect();
    let mut asked = asked(program, &words)?;
    if asked.bodies.is_empty() && !asked.draft && !asked.is_issue {
        return None;
    }
    let repo_variable = assignments
        .iter()
        .find_map(|word| word.text.strip_prefix("GH_REPO="))
        .map(str::to_owned);
    asked.repo = asked
        .repo
        .or(repo_variable)
        .or_else(|| around.before.repo.clone());
    if asked.is_issue {
        let is_hard_eng = |repo: &str| is_own(repo, &[format!("/{HARD_ENG}")]);
        return asked
            .repo
            .as_deref()
            .is_some_and(is_hard_eng)
            .then(|| of_hard_eng(&asked, given, around))
            .flatten();
    }
    // With no answer of Git the request is judged as one of this project.
    let remotes = git::remote_addresses(around.cwd).ok();
    if let Some(repo) = &asked.repo
        && !repo.contains(RUN_TIME)
        && remotes
            .as_ref()
            .is_some_and(|remotes| !is_own(repo, remotes))
    {
        return None;
    }
    if asked.draft {
        return Some(DRAFT.into());
    }
    // Without a remote there is no host that can take the request.
    if remotes.is_some_and(|remotes| remotes.is_empty()) {
        return None;
    }
    let root = git::repository(around.cwd).unwrap_or_else(|_| around.cwd.to_owned());
    let base = match asked.base {
        Some(word) => word.is_known().then(|| word.text.clone()),
        None if asked.creates => merge_base_setting(&root)
            .or_else(|| git::origin_default(&root).ok().flatten())
            // With no default branch the reason names that, not the missing option.
            .or_else(|| Some(String::new())),
        None => None,
    };
    if asked.creates
        && let Some(why) = base
            .as_deref()
            .and_then(|base| takes_more(&root, base, asked.head.as_ref()))
    {
        return Some(why);
    }
    if asked.creates
        && let Some(why) = base
            .as_deref()
            .and_then(|base| super::stack::off_its_stack(&root, base, asked.head.as_ref()))
    {
        return Some(why);
    }
    let not_default = crate::request::not_default(&root, base.as_deref());
    let head = match &asked.head {
        Some(word) => word.is_known().then(|| {
            let of = |name: String| git::resolve(&root, &name).ok();
            of(format!("refs/heads/{}", word.text))
                .or_else(|| of(format!("refs/remotes/origin/{}", word.text)))
        }),
        None => Some(git::resolve(&root, "HEAD").ok()),
    };
    let owed = base
        .as_deref()
        .filter(|_| asked.creates)
        .zip(head.flatten())
        .map(|(base, head)| crate::request::drawing_owed(&root, base, &head));
    let owed = match owed.transpose() {
        Ok(owed) => owed.flatten(),
        Err(why) => return Some(format!("{UNREAD_PLAN}: {why}. {CHECK_STORE}")),
    };
    for source in &asked.bodies {
        let body = match body(source, around) {
            Ok(body) => body,
            Err(why) => return Some(format!("{UNREADABLE}: {why}. {WRITE_IT}")),
        };
        // `request write` names the screens and prints their pictures as options: a body that shows none came without them.
        let has_screens = body.lines().any(|line| line.trim() == "## Screens");
        let shows = body.contains("![") || body.contains("<img");
        if has_screens && !shows && !asked.attaches {
            return Some(format!(
                "{NO_PICTURES}. Open the request with the `--attach` options that `hard-eng request write` printed, or take the part out."
            ));
        }
        let mut faults =
            crate::request::faults(&body, &root, not_default.as_deref(), program == "glab");
        let undrawn = owed
            .as_deref()
            .and_then(|file| crate::request::undrawn(&body, file));
        faults.extend(undrawn);
        if !faults.is_empty() {
            let lines: Vec<String> = faults.iter().map(ToString::to_string).collect();
            return Some(format!(
                "The text of this request is refused. `hard-eng request write --base <branch>` prints a body that passes.\n{}",
                lines.join("\n")
            ));
        }
    }
    None
}

/// Why an issue of Hard Eng, which everybody can read, waits: it names this project, or this project is not on the
/// newest version.
fn of_hard_eng(asked: &Asked, given: Given<'_>, around: &Surroundings<'_>) -> Option<String> {
    let names = own_names::of(around.cwd, HARD_ENG);
    let project = crate::hook::project_of(around.cwd).ok().flatten();
    let behind = project.and_then(|root| newest::behind(&root));
    if names.is_empty() && behind.is_none() {
        return None;
    }
    let (mut text, mut unread) = (String::new(), None);
    for source in asked.bodies.iter().chain(&asked.title) {
        let read = match (source, given) {
            (Source::File(word), ([text], [])) if is_input(word) => {
                body(&Source::Text(text.clone()), around)
            }
            (Source::File(word), ([], [file])) if is_input(word) => {
                body(&Source::File(around.filled(file)), around)
            }
            _ => body(source, around),
        };
        match read {
            // With a title of its own the whole file is the text of the issue, also when it is JSON.
            Ok(read) if asked.title.is_some() => text = format!("{text}{read}\n"),
            Ok(read) => text = format!("{text}{}\n", spoken(read)),
            Err(why) => unread = Some(why),
        }
    }
    let public = "Everybody can read the issues of Hard Eng";
    let named = match (own_names::found(&names, &text), &unread) {
        (Some(name), _) => Some(format!(
            "{public}, and this one holds the word `{name}`, which is also a name of this project or its owner. Next step: say it with another word, as `the project` or `a web app`, and look for names of clients and people too."
        )),
        (None, Some(why)) if !names.is_empty() => Some(format!(
            "{public}, and the guard cannot see whether this one names your project: {why}. Next step: write the title out, write the text to a file with its own command, and give that file."
        )),
        _ => None,
    };
    let untried = behind
        .filter(|_| unread.is_none())
        .and_then(|behind| behind.untried(&text));
    let why: Vec<String> = [named, untried].into_iter().flatten().collect();
    (!why.is_empty()).then(|| why.join("\n"))
}

/// The text, or the title and the body of an issue in JSON.
fn spoken(read: String) -> String {
    let Ok(serde_json::Value::Object(fields)) = serde_json::from_str(&read) else {
        return read;
    };
    let text = |name: &str| fields.get(name).and_then(|text| text.as_str());
    match (text("title"), text("body")) {
        (None, None) => read,
        (title, body) => format!(
            "{}\n{}",
            title.unwrap_or_default(),
            body.unwrap_or_default()
        ),
    }
}

fn is_input(word: &Word) -> bool {
    ["-", "/dev/stdin"].contains(&&*word.text)
}

/// Why a request into the default branch would bring work that waits on `develop` along.
fn takes_more(root: &Path, base: &str, head: Option<&Word>) -> Option<String> {
    const WORK: &str = "develop";
    let default = git::origin_default(root).ok()??;
    let branch = match head {
        // `owner:branch` stands for the fork of another person.
        Some(word) => word.is_known().then(|| word.text.clone())?,
        None => git::branch(root).ok()??,
    };
    if base != default || base == WORK || branch == WORK || branch.starts_with("release") {
        return None;
    }
    let of = |name: &str| git::resolve(root, name).ok();
    let head = match head {
        Some(_) => of(&format!("refs/heads/{branch}"))
            .or_else(|| of(&format!("refs/remotes/origin/{branch}")))?,
        None => of("HEAD")?,
    };
    let waiting = of(&format!("refs/remotes/origin/{WORK}"))?;
    let released = of(&format!("refs/remotes/origin/{default}"))?;
    let shared = git::merge_base(root, &head, &waiting).ok()?;
    let is_released = git::merge_base(root, &shared, &released).is_ok_and(|old| old == shared);
    // A branch with nothing but the work of `develop` is a release, whatever its name is.
    (!is_released && shared != head).then(|| {
        format!(
            "This branch starts from `{WORK}`, and the request goes into `{default}`, so it brings each change along that still waits on `{WORK}`. Next step: name the base `{WORK}`. For a fix that `{default}` needs at once, start a branch from `{default}`."
        )
    })
}

/// The base that `gh` takes for the branch when the command names none.
fn merge_base_setting(root: &Path) -> Option<String> {
    let branch = git::branch(root).ok().flatten()?;
    git::setting(root, &format!("branch.{branch}.gh-merge-base"))
        .ok()
        .flatten()
}

/// Whether the repository is surely none of this project.
pub(crate) fn is_foreign(cwd: &Path, repo: &str) -> bool {
    git::remote_addresses(cwd).is_ok_and(|remotes| !is_own(repo, &remotes))
}

/// Whether `[host/]owner/name` is a repository that a remote of this project holds.
fn is_own(repo: &str, remotes: &[String]) -> bool {
    let repo = repo.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = repo.rsplit('/');
    let (Some(name), Some(owner)) = (parts.next(), parts.next()) else {
        return false;
    };
    let pair = format!("{owner}/{name}").to_ascii_lowercase();
    remotes.iter().any(|address| {
        let address = address.trim_end_matches('/').to_ascii_lowercase();
        let address = address.strip_suffix(".git").unwrap_or(&address);
        address
            .strip_suffix(&pair)
            .is_some_and(|before| before.ends_with(['/', ':']))
    })
}

fn asked(program: &str, words: &[Word]) -> Option<Asked> {
    let mut asked = Asked::default();
    let (first, at) = scan(words, BEFORE, true);
    note_repo(&mut asked, &first);
    let group = words.get(at)?;
    let rest = words.get(at + 1..).unwrap_or_default();
    if program == "gh" && group.text == "api" {
        return api(rest);
    }
    let is_issue = program == "gh" && group.text == "issue";
    if !is_issue && group.text != if program == "gh" { "pr" } else { "mr" } {
        return None;
    }
    let (second, at) = scan(rest, BEFORE, true);
    note_repo(&mut asked, &second);
    let action = rest.get(at)?;
    asked.creates = matches!(&*action.text, "create" | "new");
    let changes = if program == "gh" { "edit" } else { "update" };
    if !asked.creates && (is_issue || action.text != changes) {
        return None;
    }
    asked.is_issue = is_issue;
    let flags = rest.get(at + 1..).unwrap_or_default();
    let is_gh = program == "gh";
    let form = Form {
        values: match (is_gh, asked.creates) {
            (true, true) => "abBFHlmprRtT",
            (true, false) => "bBFmRt",
            (false, true) => "abdHlmRst",
            (false, false) => "admRltu",
        },
        attached: "",
        long: &[
            "add-assignee",
            "add-label",
            "add-project",
            "add-reviewer",
            "assignee",
            "attach",
            "base",
            "body",
            "body-file",
            "description",
            "description-file",
            "head",
            "label",
            "milestone",
            "project",
            "recover",
            "remove-assignee",
            "remove-label",
            "remove-project",
            "remove-reviewer",
            "repo",
            "reviewer",
            "source-branch",
            "target-branch",
            "template",
            "title",
            "unlabel",
        ],
        short_forms: false,
    };
    let (arguments, _) = scan(flags, form, false);
    note_repo(&mut asked, &arguments);
    let creates = asked.creates;
    for argument in arguments {
        match argument {
            // The address of a request names its repository, whatever `-R` says.
            Argument::Operand(word) if !creates => {
                if let Some(repo) = addressed(&word.text) {
                    asked.repo = Some(repo);
                }
            }
            Argument::Flag(name) => {
                asked.draft |= creates
                    && matches!(
                        (is_gh, &*name),
                        (_, "--draft") | (true, "-d") | (false, "--wip")
                    );
            }
            Argument::Value(name, value) => match (is_gh, &*name) {
                (_, "--draft" | "--wip") => {
                    asked.draft |= creates && !is_off(&value.text);
                }
                (true, "-b" | "--body") | (false, "-d" | "--description") => {
                    asked.bodies.push(Source::Text(value));
                }
                (_, "-t" | "--title") => asked.title = Some(Source::Text(value)),
                (true, "-F" | "--body-file") | (false, "--description-file") => {
                    asked.bodies.push(Source::File(value));
                }
                (true, "--attach") => asked.attaches = true,
                (true, "-B" | "--base") | (false, "-b" | "--target-branch") => {
                    asked.base = Some(value);
                }
                (true, "-H" | "--head") | (false, "-s" | "--source-branch") => {
                    asked.head = Some(value);
                }
                _ => {}
            },
            _ => {}
        }
    }
    Some(asked)
}

const NO_PICTURES: &str = "The part Screens shows no picture";

/// The repository of `https://<host>/<owner>/<name>/pull/5` and of a merge request address.
fn addressed(word: &str) -> Option<String> {
    let (_, path) = word.split_once("://")?;
    let (repo, _) = path
        .split_once("/-/merge_requests/")
        .or_else(|| path.split_once("/pull/"))?;
    Some(repo.to_owned())
}

fn note_repo(asked: &mut Asked, arguments: &[Argument]) {
    for argument in arguments {
        if let Argument::Value(name, value) = argument
            && matches!(&**name, "-R" | "--repo")
        {
            asked.repo = Some(value.text.clone());
        }
    }
}

/// The words of `gh api` or `glab api` with the text of a file in the place of its name, where the command sends it.
pub(super) fn with_files(words: &[Word], fed: &[&Word], around: &Surroundings<'_>) -> Vec<Word> {
    // Standard input is the file that `<` or `cat` gives, and more than one stays unread.
    let fed = match fed {
        [] => None,
        [file] => Some(around.filled(file)),
        [first, ..] => Some(first.with(RUN_TIME.to_string())),
    };
    let mut filled: Vec<Word> = Vec::with_capacity(words.len());
    for word in words {
        let before = filled.last().map_or("", |last| &*last.text);
        let word = match &fed {
            Some(file) if ["-", "/dev/stdin"].contains(&&*word.text) && before == "--input" => {
                file.clone()
            }
            Some(file)
                if [
                    "query=@-",
                    "query=@/dev/stdin",
                    "--input=-",
                    "--input=/dev/stdin",
                ]
                .contains(&&*word.text) =>
            {
                let name = word
                    .text
                    .trim_end_matches("/dev/stdin")
                    .trim_end_matches('-');
                word.with(format!("{name}{}", file.text))
            }
            _ => around.filled(word),
        };
        let named = |name: &str| {
            file(
                &spelled(&Word {
                    source: name.to_owned(),
                    ..Word::plain(name)
                }),
                around,
            )
            .ok()
        };
        let text = if before == "--input" && word.is_known() {
            named(&word.text)
        } else if let Some(name) = word
            .text
            .strip_prefix("--input=")
            .filter(|_| word.is_known())
        {
            named(name).map(|text| format!("--input={text}"))
        } else if let Some(name) = word
            .text
            .strip_prefix("query=@")
            .filter(|_| word.is_known())
        {
            named(name).map(|text| format!("query={text}"))
        } else if word.text.starts_with("query=") && !word.is_known() {
            word.source
                .split_once('=')
                .and_then(|(before, source)| {
                    let source = if before.starts_with('"') {
                        format!("\"{source}")
                    } else {
                        source.to_owned()
                    };
                    substituted(&source, around).ok()
                })
                .map(|text| format!("query={text}"))
        } else {
            None
        };
        filled.push(match text {
            Some(text) => Word {
                source: text.clone(),
                ..Word::plain(&text)
            },
            None => word,
        });
    }
    filled
}

/// `gh api` that writes to the pulls or the issues of a repository opens one.
fn api(words: &[Word]) -> Option<Asked> {
    let (arguments, _) = scan(words, API, false);
    let mut asked = Asked {
        creates: true,
        ..Asked::default()
    };
    let (mut method, mut path, mut writes) = (None, None, false);
    let mut input = None;
    for argument in arguments {
        match argument {
            Argument::Operand(word) => {
                path.get_or_insert(word);
            }
            Argument::Value(name, value) => match &*name {
                "--input" => input = Some(value),
                "-X" | "--method" => method = Some(value.text.to_ascii_uppercase()),
                "-f" | "--raw-field" | "-F" | "--field" => {
                    writes = true;
                    let reads_files = matches!(&*name, "-F" | "--field");
                    let Some((key, text)) = value.text.split_once('=') else {
                        continue;
                    };
                    let text = value.with(text.to_owned());
                    match key {
                        "body" | "title" if reads_files && text.text.starts_with('@') => {
                            let file = text.text.get(1..).unwrap_or_default().to_owned();
                            let file = Source::File(value.with(file));
                            if key == "body" {
                                asked.bodies.push(file);
                            } else {
                                asked.title = Some(file);
                            }
                        }
                        "body" => asked.bodies.push(Source::Text(text)),
                        "title" => asked.title = Some(Source::Text(text)),
                        "base" => asked.base = Some(text),
                        "draft" => asked.draft = text.text != "false",
                        _ => {}
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    let parts = segments(&path?.text);
    asked.is_issue = parts.last().is_some_and(|last| last == "issues");
    if let Some(input) = input.filter(|_| asked.is_issue) {
        writes = true;
        asked.bodies.push(Source::File(input));
    }
    if !method.map_or(writes, |method| method == "POST") {
        return None;
    }
    let [repos, owner, name, pulls] = &parts[..] else {
        return None;
    };
    if repos != "repos" || !asked.is_issue && pulls != "pulls" {
        return None;
    }
    let is_here = |part: &str| part.starts_with('{') || part.starts_with(':');
    if !is_here(owner) && !is_here(name) {
        asked.repo = Some(format!("{owner}/{name}"));
    }
    Some(asked)
}

/// The text of a body, when it stands in the command or in a file that is there now.
fn body(source: &Source, around: &Surroundings<'_>) -> Result<String, String> {
    match source {
        Source::File(word) if word.text == "-" => Err("it comes from stdin".into()),
        Source::File(word) if !word.is_known() => {
            Err("the name of its file is built at run time".into())
        }
        Source::File(word) => file(&spelled(word), around),
        Source::Text(word) if word.is_known() => Ok(word.text.clone()),
        Source::Text(word) => substituted(&word.source, around),
    }
}

fn file(name: &str, around: &Surroundings<'_>) -> Result<String, String> {
    let path = PathBuf::from(name);
    if is_written(name, around) {
        return Err("the same command writes its file".into());
    }
    let here = around.before.folder.path(around.cwd);
    if path.is_relative() && here.is_none() {
        return Err("its file has a relative path after `cd`".into());
    }
    let path = here.unwrap_or(around.cwd).join(&path);
    // A pipe or a device can keep the reader for ever.
    let is_plain = std::fs::metadata(&path)
        .is_ok_and(|found| found.is_file() && found.len() <= MOST_BYTES)
        && !path
            .canonicalize()
            .is_ok_and(|path| path.starts_with("/proc"));
    if !is_plain && path.exists() {
        return Err("its file is no plain file, or is larger than 4 MiB".into());
    }
    std::fs::read_to_string(&path).map_err(|_| {
        let after = if around.before.folder == Folder::Start {
            ""
        } else {
            " after `cd`"
        };
        format!("its file is not there or is not text{after}")
    })
}

/// `$(cat <file>)`, `$(< <file>)` and `$(cat <<'EOF' …)` hold a text that can be read before the run.
fn substituted(source: &str, around: &Surroundings<'_>) -> Result<String, String> {
    let unread = || "a variable or a substitution stands in its place".to_owned();
    let old = source.split_once('`').and_then(|(before, inner)| {
        let (inner, after) = inner.split_once('`')?;
        (!inner.contains('\\')).then(|| format!("{before}$({inner}){after}"))
    });
    let source = old.as_deref().unwrap_or(source);
    let (before, inner) = source.split_once("$(").ok_or_else(unread)?;
    let quoted = before.ends_with('"');
    let inner = inner
        .strip_suffix(if quoted { ")\"" } else { ")" })
        .ok_or_else(unread)?;
    if let Some(path) = inner
        .trim()
        .strip_prefix('<')
        .filter(|path| !path.starts_with('<'))
    {
        let path = path.trim();
        let bare = Word {
            source: path.to_owned(),
            ..Word::plain(path)
        };
        return file(&spelled(&bare), around);
    }
    let reading = shell::read(inner).map_err(|_| unread())?;
    let [call] = &reading.calls[..] else {
        return Err(unread());
    };
    let filled =
        |words: &[Word]| -> Vec<Word> { words.iter().map(|word| around.filled(word)).collect() };
    let (words, files) = (filled(&call.words), filled(&call.files));
    match (&words[..], &call.input[..], &files[..]) {
        ([cat], [text], _) if cat.text == "cat" && text.is_known() => Ok(text.text.clone()),
        ([cat, path], [], _) | ([cat], [], [path]) if cat.text == "cat" && path.is_known() => {
            file(&spelled(path), around)
        }
        _ => Err(unread()),
    }
}
