mod event;
pub(crate) mod handed;
mod long;
mod mockup;
mod open;
mod own_fault;
pub(crate) mod repeat;
mod state;

use crate::approval::{self, Heard};
use crate::blocked_write;
use crate::booking;
use crate::git::{self, GitError};
use crate::guard;
use crate::install::{self, PushHookGap, START};
use crate::live_data;
use crate::live_run;
use crate::look_back_store;
use crate::others;
use crate::plain::one_line;
use crate::project::Project;
use crate::push::{self, RemoteHead};
use crate::question_card;
use crate::service_call;
use crate::signed;
use crate::start;
use crate::tools::sha256_hex;
use crate::unsaved;
use crate::versions::newest;
use crate::work::{Branch, Found, Summary, Told};
use event::{Client, Event, Kind, Reply, Words};
pub(crate) use mockup::{said, typed};
use open::Open;
use state::{Last, Run, Slot, Subject};
use std::fs;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long a turn end waits for its check.
const LIMIT: Duration = Duration::from_secs(10);
/// The same when the change has Dart code: the analyzer alone needs about ten seconds in a big app.
pub(crate) const DART_LIMIT: Duration = Duration::from_secs(20);

type Check = fn(PathBuf, String, Found, Option<Branch>) -> Result<Summary, String>;

pub fn command(check: Check) -> ExitCode {
    let mut text = String::new();
    let read = std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| error.to_string());
    match read.and_then(|_| event::read(&text)) {
        Ok(event) => {
            let reply = event.and_then(|event| {
                let (client, cwd) = (event.client, event.cwd.clone());
                let reply = answer(event, check)?;
                reply.named(&start::program_near(&cwd)).json(client)
            });
            if let Some(reply) = reply {
                println!("{reply}");
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            if let Some(reply) = event::unread(&text, &why) {
                println!("{reply}");
                return ExitCode::SUCCESS;
            }
            eprintln!(
                "hard-eng hook: the input is not the hook JSON of Claude Code, Codex or Antigravity: {why}. An agent client starts this command. Next step: run `hard-eng check --base <commit>` to check by hand."
            );
            ExitCode::from(2)
        }
    }
}

/// Whether the hooks told of the start of this session.
pub(crate) fn has_begun(session: &str) -> bool {
    [Slot::start(session), Slot::turned(session)]
        .iter()
        .any(|slot| slot.read().is_some())
}

/// Whether this session hears for the first time that no hook runs in it.
pub(crate) fn first_unhooked(session: &str) -> bool {
    let slot = Slot::unhooked(session);
    let is_first = slot.read().is_none();
    if is_first {
        slot.keep("told");
    }
    is_first
}

/// What a session start runs beside the session. Nobody reads its answer.
pub(crate) fn fill() -> ExitCode {
    match crate::analyzer::fill(Path::new(".")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn answer(event: Event, check: Check) -> Option<Reply> {
    match &event.kind {
        Kind::Guard {
            command,
            in_background,
        } => {
            handed::starts(&event.session, event.helper.as_deref(), command);
            let bases = || {
                let Ok(root) = project(&event) else {
                    return Vec::new();
                };
                let named = base_branch(&root).ok().flatten();
                let other = named.as_ref().and_then(|named| other_base(&root, named));
                named
                    .into_iter()
                    .chain(other.map(|(_, name)| name))
                    .collect()
            };
            let place = guard::Place {
                base: &bases,
                is_whole: &|path| {
                    let holds = |root: PathBuf| {
                        fs::canonicalize(path).is_ok_and(|path| root.starts_with(path))
                    };
                    project(&event).is_ok_and(holds)
                },
                is_project: &|| {
                    let is_in = |found| !matches!(found, Err(NoProject::Outside(_)));
                    is_in(project(&event))
                        || is_in(
                            real(&event.cwd)
                                .map_err(Into::into)
                                .and_then(|cwd| nearest(&[cwd])),
                        )
                },
                in_background: *in_background,
                packaged: &|wanted| live_data::packaged(&event.cwd, wanted),
                has: &|folder, name| live_data::is_live(&event.cwd.join(folder), name, &bases),
                unmerged: &|base, script| live_data::unmerged(&event.cwd, base, script),
                untried: &|bases, script| live_run::untried(&event.cwd, bases, script),
                data: &|| approval::data().unwrap_or_default(),
            };
            let mut thrown = Vec::new();
            guard::refusal_in(command, &place, Some(&event.cwd), &mut thrown)
                .or_else(|| {
                    let folders = command
                        .contains("push")
                        .then(|| guard::pushed_from(command, &event.cwd));
                    let mut folders = folders.into_iter().flatten();
                    folders.find_map(|folder| unchecked_push(&event, &folder))
                })
                .map(Reply::Deny)
                .or_else(|| unsaved::keep(&thrown).map(|line| Reply::Context("PreToolUse", line)))
        }
        Kind::Start {
            is_new,
            is_resumed,
            is_helper,
        } => session_start(&event, *is_new, *is_resumed, *is_helper)
            .map(|line| Reply::Context("SessionStart", line)),
        Kind::Heard {
            words,
            host,
            transcript,
        } => {
            let heard = Heard {
                cwd: &event.cwd,
                host,
                session: &event.session,
                transcript: transcript.as_ref(),
            };
            let (name, line) = match words {
                Words::Message(words) => {
                    let long = long::told(&event.session, words);
                    let open = open::told(&event.session, words);
                    let lines = [
                        heard.message(words),
                        open,
                        long.filter(|_| project(&event).is_ok()),
                        newest_line(&event).map(|line| line.trim_start().to_owned()),
                    ];
                    let lines: Vec<String> = lines.into_iter().flatten().collect();
                    let line = (!lines.is_empty()).then(|| lines.join("\n"));
                    ("UserPromptSubmit", line)
                }
                Words::Chosen(answers) => ("PostToolUse", heard.chosen(answers)),
            };
            line.map(|line| Reply::Context(name, line))
        }
        Kind::Card(input) => {
            let root = project(&event).ok()?;
            let is_stored = |text: &str| approval::is_question(&root, text);
            let fault = question_card::card_fault(input, is_stored)?;
            Some(Reply::Deny(fault.into()))
        }
        Kind::HelperCard => {
            project(&event).ok()?;
            Some(Reply::Deny(question_card::HELPER.into()))
        }
        Kind::Edit(files) => {
            let files: Vec<PathBuf> = files.iter().map(|file| event.cwd.join(file)).collect();
            for file in &files {
                handed::edited(&event.session, event.helper.as_deref(), file);
            }
            let is_forged = files.iter().any(|file| approval::holds(file));
            is_forged.then(|| Reply::Deny(guard::FORGED.to_owned()))
        }
        Kind::Page { input, transcript } => mockup::reply(input, &event.cwd, transcript.as_deref()),
        Kind::Called {
            tool,
            input,
            answer,
        } => {
            let root = project(&event).ok()?;
            let base = || base_commit(&root).ok().map(|base| base.merge_base);
            let line = service_call::heard(&root, &base, tool, input, answer.as_ref())?;
            let name = match answer {
                Some(_) => "PostToolUse",
                None => "PostToolUseFailure",
            };
            Some(Reply::Context(name, line))
        }
        Kind::TurnEnd {
            has_helper,
            transcript,
            message,
        } => {
            long::keep(&event.session, message);
            let said = message.clone();
            let is_continued = event.is_continued;
            let (has_helper, transcript) = (*has_helper, transcript.clone());
            let progress = Progress::default();
            let blocks = Slot::block(&event.session);
            let session = event.session.clone();
            let (reply, open) = turn_end(event, has_helper, check, &progress);
            open::keep(&session, open);
            if let Some(root) = progress.root() {
                beside(&root, &session);
            }
            if let (Some(record), Some(root)) = (transcript, progress.root()) {
                // A turn end that is silent on what it told before keeps that open.
                let may_tell = reply.is_none() && !has_helper && blocks.read().is_none();
                if let Some(lines) = look_back_store::turn_end(&record, &root, may_tell) {
                    return Some(Reply::Block(came_back(&lines)));
                }
            }
            if reply.is_none()
                && !has_helper
                && let Some(ask) = own_fault::reminder(&session, &said, is_continued)
            {
                return Some(Reply::Block(format!("{ask}\n{WHOLE_ANSWER}")));
            }
            reply
        }
    }
}

/// Why a push from this folder is not checked, where the project pins its program and the hook cannot be written.
fn unchecked_push(event: &Event, folder: &Path) -> Option<String> {
    let root = if *folder == event.cwd {
        project(event).ok()?
    } else {
        nearest(&[real(folder).ok()?]).ok()?
    };
    root.join(install::pin::LOCK).is_file().then_some(())?;
    match install::push_hook_gap(&root, true)? {
        PushHookGap::Written(_) => None,
        PushHookGap::Open(why, next) => Some(format!("{why} {}", next_step(event, &root, next))),
    }
}

fn next_step(event: &Event, root: &Path, next: Option<String>) -> String {
    next.map_or_else(
        || install_step(event, root),
        |next| format!("Next step: {next}."),
    )
}

fn install_step(event: &Event, root: &Path) -> String {
    let is_here = real(&event.cwd).is_ok_and(|cwd| cwd == root);
    let named = (!is_here).then(|| format!(" --root {}", git::shell_word(root)));
    format!(
        "Next step: run `hard-eng install{}`.",
        named.unwrap_or_default()
    )
}

/// The place of the tree in the stored start of a session that went on: no tree is known to be from before it.
const RESUMED: &str = "resumed";

/// The process of the client. Some shells stay as the parent of the one command that `-c` gives them, and end with it.
fn client() -> u32 {
    let parent = std::os::unix::process::parent_id();
    let above = || {
        let words = std::fs::read(format!("/proc/{parent}/cmdline")).ok()?;
        let mut words = words.split(|byte| *byte == 0);
        let shell = words.next()?.rsplit(|byte| *byte == b'/').next()?;
        let is_shell = [&b"sh"[..], b"dash", b"bash", b"zsh"].contains(&shell);
        (is_shell && words.next()? == b"-c").then_some(())?;
        let stat = std::fs::read(format!("/proc/{parent}/stat")).ok()?;
        let after = stat.rsplit(|byte| *byte == b')').next()?;
        let mut fields = std::str::from_utf8(after).ok()?.split_whitespace();
        fields.nth(1)?.parse().ok()
    };
    above().unwrap_or(parent)
}

/// Keeps that this session works in the project. A line, when the one before it still runs in another client.
fn beside(root: &Path, session: &str) -> Option<String> {
    if session.is_empty() {
        return None;
    }
    let slot = Slot::at_work(root);
    let own = client();
    let now = format!("{session} {own}");
    let before = slot.read().unwrap_or_default();
    if before != now {
        slot.keep(&now);
    }
    let (other, client) = before.split_once(' ')?;
    let client: i32 = client.parse().ok()?;
    let is_other = other != session && u32::try_from(client).is_ok_and(|client| client != own);
    let runs = || nix::sys::signal::kill(nix::unistd::Pid::from_raw(client), None).is_ok();
    (is_other && client > 1 && runs()).then(|| {
        format!(
            " Another session is open in this folder (process {client}), and the changes of both count together. Work in a folder of your own: `git worktree add <folder> -b <branch>`."
        )
    })
}

/// What a start says of newer versions of Hard Eng, and what the session knows of the copy for its messages. A resumed
/// start says it again, as its start text did before.
fn start_news(root: &Path) -> (Option<String>, Option<String>) {
    let Some(pin) = newest::Pin::here(root) else {
        return (None, None);
    };
    // The time comes before the read, so that a copy written in between is a change at the next message.
    let mut seen = Seen::at(&pin.copy, root, None);
    let answer = newest::read(&pin.copy).and_then(|text| newest::Answer::of(&text));
    seen.version = answer.as_ref().map(|answer| answer.version().to_owned());
    let news = answer.and_then(|answer| pin.news(root, answer));
    seen.told = news.as_ref().map(|(version, _)| version.clone());
    let line = match news {
        Some((_, line)) => Some(line),
        None => pin.silent(),
    };
    (line, seen.text())
}

/// In seconds: how old a session's greeted slot may get before a message writes it again.
const REFRESHED: u64 = 86_400;

/// Parts the start line that the greeted slot keeps from what the session knows of the copy of the newest version.
const SEEN: &str = "\n\u{0}newest\n";

fn greeted_parts(text: &str) -> (&str, Option<&str>) {
    match text.split_once(SEEN) {
        Some((line, seen)) => (line, Some(seen)),
        None => (text, None),
    }
}

/// A newer version of Hard Eng, one time for each version in a session: a start on a new machine cannot know it yet,
/// so the next message of the person tells it once the run beside the start has the answer. Each message looks only at
/// the time of the copy, reads the copy when that time changed, and reads the project of the session's start only when
/// the copy names another version. A message asks the host nothing: that is the work of a start.
fn newest_line(event: &Event) -> Option<String> {
    let slot = Slot::greeted(&event.session);
    let kept = slot.read()?;
    // Any start clears slots that are a week old: a session that runs longer keeps its own in time, once a day at most.
    let now_secs = std::time::UNIX_EPOCH.elapsed().ok()?.as_secs();
    if slot
        .written()
        .is_some_and(|at| now_secs.saturating_sub(at) > REFRESHED)
    {
        slot.keep(&kept);
    }
    let (line, seen) = greeted_parts(&kept);
    let seen = Seen::read(seen?)?;
    // The time comes before the read, so that a copy written in between is a change at the next message.
    let mut now = Seen::at(&seen.copy, &seen.root, seen.told.as_deref());
    if now.written == seen.written {
        return None;
    }
    let answer = newest::read(&seen.copy).and_then(|text| newest::Answer::of(&text));
    now.version = answer.as_ref().map(|answer| answer.version().to_owned());
    // The same version keeps the slot as it is: a write costs a message more than a read of the copy.
    if now.version == seen.version {
        return None;
    }
    let pin = newest::Pin::here(&seen.root);
    let news = answer
        .zip(pin)
        .and_then(|(answer, pin)| pin.news(&seen.root, answer));
    if let Some((version, _)) = &news {
        now.told = Some(version.clone());
    }
    slot.keep(&format!("{line}{SEEN}{}", now.text()?));
    news.filter(|(version, _)| seen.told.as_ref() != Some(version))
        .map(|(_, line)| line)
}

/// What one session knows of the copy of the newest version: where it is, when it was written, which version it
/// named, which version the session was told of, and the project of the session's start.
struct Seen {
    copy: PathBuf,
    root: PathBuf,
    written: String,
    version: Option<String>,
    told: Option<String>,
}

impl Seen {
    fn at(copy: &Path, root: &Path, told: Option<&str>) -> Seen {
        let written = fs::metadata(copy).and_then(|found| found.modified()).ok();
        let written = written.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
        Seen {
            copy: copy.to_owned(),
            root: root.to_owned(),
            written: written
                .map(|at| at.as_nanos().to_string())
                .unwrap_or_default(),
            version: None,
            told: told.map(str::to_owned),
        }
    }

    /// None for a folder whose name is no text or holds a line break: its session then hears of newer versions at
    /// its start only.
    fn text(&self) -> Option<String> {
        let copy = self.copy.to_str()?;
        let root = self.root.to_str().filter(|root| !root.contains('\n'))?;
        Some(format!(
            "{}\n{}\n{}\n{root}\n{copy}",
            self.written,
            self.version.as_deref().unwrap_or(""),
            self.told.as_deref().unwrap_or("")
        ))
    }

    fn read(text: &str) -> Option<Seen> {
        let filled = |line: &str| {
            Some(line)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
        };
        let mut lines = text.splitn(5, '\n');
        let written = lines.next()?.to_owned();
        let version = filled(lines.next()?);
        let told = filled(lines.next()?);
        let root = PathBuf::from(lines.next()?);
        Some(Seen {
            written,
            version,
            told,
            root,
            copy: PathBuf::from(lines.next()?),
        })
    }
}

/// A resumed session still holds what its last start said, so the same line is not said again, unless findings are open.
fn session_start(event: &Event, is_new: bool, is_resumed: bool, is_helper: bool) -> Option<String> {
    let root = project(event).ok()?;
    let start = Slot::start(&event.session);
    let is_unknown = !is_new && start.read().is_none();
    let (tree, commit, branch, gap) = std::thread::scope(|scope| {
        let gap = scope.spawn(|| install::push_hook_gap(&root, true));
        scope.spawn(|| fill_analyzer(&root));
        scope.spawn(|| (!is_helper).then(|| newest::ask(&root)));
        let branch = scope.spawn(|| base_branch(&root).ok().flatten());
        let commit =
            (is_new || is_unknown).then(|| scope.spawn(|| git::resolve(&root, "HEAD").ok()));
        let tree = git::TreeHasher::new(&root).hash().ok();
        let commit = commit.and_then(|commit| commit.join().ok().flatten());
        let branch = branch.join().ok().flatten();
        (tree, commit, branch, gap.join().ok().flatten())
    });
    if is_new && let Some(tree) = &tree {
        let commit = commit.map(|commit| format!(" {commit}"));
        start.keep(&format!("{tree}{}", commit.unwrap_or_default()));
    } else if is_unknown && let Some(commit) = commit {
        start.keep(&format!("{RESUMED} {commit}"));
    }
    let drift = branch
        .as_deref()
        .and_then(|branch| newest::drift(&root, branch, is_helper));
    let base = match branch {
        Some(branch) => format!("is `{branch}`"),
        None => "is not known".into(),
    };
    let open = tree
        .and_then(|tree| Last::failure(&root, &tree))
        .map(|last| {
            let word = if last.findings == 1 { "finding" } else { "findings" };
            format!(
                " An earlier turn end with these files left {} {word} open: `hard-eng check --base {}` shows them.",
                last.findings, last.base
            )
        });
    let gap = gap.map(|gap| match gap {
        PushHookGap::Written(told) => format!(" {told}"),
        PushHookGap::Open(why, _) => format!(" {why} {}", install_step(event, &root)),
    });
    let has_open = open.is_some();
    let (news, seen) = if is_helper {
        (None, None)
    } else {
        start_news(&root)
    };
    let line = format!(
        "Hard Eng: the base branch {base}.{}{}{}{}{}{}{}",
        open.unwrap_or_default(),
        gap.unwrap_or_default(),
        crate::addon_skills::copy_line(&root).unwrap_or_default(),
        (!is_helper)
            .then(|| beside(&root, &event.session))
            .flatten()
            .unwrap_or_default(),
        blocked_write::start_line(&root).unwrap_or_default(),
        drift.unwrap_or_default(),
        news.unwrap_or_default()
    );
    if is_helper {
        return Some(line);
    }
    let greeted = Slot::greeted(&event.session);
    let before = greeted.read();
    if is_resumed && !has_open && before.as_deref().map(|kept| greeted_parts(kept).0) == Some(&line)
    {
        return None;
    }
    let seen = seen.map(|seen| format!("{SEEN}{seen}"));
    greeted.keep(&format!("{line}{}", seen.unwrap_or_default()));
    Some(line)
}

/// A look with no Git: a manifest at the top or in the visible folders below it.
fn has_dart(folder: &Path, levels: usize) -> bool {
    if folder.join("pubspec.yaml").is_file() {
        return true;
    }
    let is_visible = |name: &std::ffi::OsStr| {
        let name = name.as_encoded_bytes();
        !name.starts_with(b".") && name != b"node_modules"
    };
    let mut inside = fs::read_dir(folder).into_iter().flatten().flatten();
    levels > 0
        && inside.any(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_dir())
                && is_visible(&entry.file_name())
                && has_dart(&entry.path(), levels - 1)
        })
}

/// Starts a run of its own that outlives this hook.
fn fill_analyzer(root: &Path) {
    if has_dart(root, 3) {
        outlive(root, "fill-analyzer");
    }
}

pub(crate) fn outlive(root: &Path, job: &str) {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let _ = Command::new("nice")
        .arg(program)
        .args(["hook", job])
        .current_dir(root)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn stepped(why: &str) -> String {
    if why.contains("Next step: ") {
        return why.to_owned();
    }
    format!("{why}\nNext step: repair what Git reports.")
}

fn is_outside(error: &GitError) -> bool {
    ["not a git repository (or any", "must be run in a work tree"]
        .iter()
        .any(|words| error.0.contains(words))
}

/// Why the project is not known.
enum NoProject {
    /// The folder is in no project of Hard Eng.
    Outside(String),
    Unread(String),
}

impl From<String> for NoProject {
    fn from(why: String) -> NoProject {
        NoProject::Unread(why)
    }
}

fn real(folder: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(folder).map_err(|error| {
        format!(
            "The folder {} cannot be read: {error}. Next step: start the client in the project folder.",
            git::shown(folder)
        )
    })
}

/// The top of the work tree with `folder`, with links resolved.
fn top(folder: &Path) -> Result<PathBuf, NoProject> {
    let top = git::repository(folder).map_err(|error| {
        if is_outside(&error) {
            NoProject::Outside(format!("The folder {} is in no work tree of a Git repository. Next step: start the client in the project folder. If it is the project folder, run `git init` there.", git::shown(folder)))
        } else {
            NoProject::Unread(stepped(&error.0))
        }
    })?;
    Ok(real(&top)?)
}

/// The folders to search from. `CLAUDE_PROJECT_DIR` stays at the first checkout when the agent enters a worktree, and `cwd` follows.
fn starts(event: &Event) -> Result<Vec<PathBuf>, NoProject> {
    let Some(named) = std::env::var_os("CLAUDE_PROJECT_DIR")
        .filter(|value| event.client == Client::ClaudeOrCodex && !value.is_empty())
    else {
        return Ok(vec![real(&event.cwd)?]);
    };
    let Ok(named) = real(Path::new(&named)) else {
        return Ok(vec![real(&event.cwd)?]);
    };
    let named_top = match top(&named) {
        Err(NoProject::Outside(_)) => return Ok(vec![real(&event.cwd)?]),
        found => found?,
    };
    let Ok(cwd) = real(&event.cwd) else {
        return Ok(vec![named]);
    };
    let cwd_top = match git::repository(&cwd) {
        Ok(top) => real(&top)?,
        Err(error) if is_outside(&error) => return Ok(vec![named]),
        Err(error) => return Err(stepped(&error.0).into()),
    };
    let common = |folder: &Path| git::common_dir(folder).map_err(|error| stepped(&error.0));
    if cwd_top == named_top || common(&cwd)? != common(&named)? {
        return Ok(vec![named]);
    }
    let below = named.strip_prefix(&named_top).unwrap_or(Path::new(""));
    let same = fs::canonicalize(cwd_top.join(below));
    Ok(same.into_iter().chain([cwd]).collect())
}

/// The project that the hooks would take for a folder: none when no folder up to the top of its
/// Git repository holds the block.
pub(crate) fn project_of(folder: &Path) -> Result<Option<PathBuf>, String> {
    let found = real(folder)
        .map_err(NoProject::from)
        .and_then(|folder| nearest(&[folder]));
    match found {
        Ok(root) => Ok(Some(root)),
        Err(NoProject::Outside(_)) => Ok(None),
        Err(NoProject::Unread(why)) => Err(why),
    }
}

fn project(event: &Event) -> Result<PathBuf, NoProject> {
    nearest(&starts(event)?)
}

fn nearest(starts: &[PathBuf]) -> Result<PathBuf, NoProject> {
    for start in starts {
        let top = top(start)?;
        let found = start
            .ancestors()
            .take_while(|folder| folder.starts_with(&top))
            .find(|folder| {
                fs::read(folder.join("AGENTS.md"))
                    .is_ok_and(|text| text.starts_with(START.as_bytes()))
            });
        if let Some(found) = found {
            return Ok(found.to_owned());
        }
    }
    let at = starts.first().map(|start| git::shown(start));
    Err(NoProject::Outside(format!(
        "No folder from {} up to the top of its Git repository holds an AGENTS.md with the Hard Eng block. Next step: run `hard-eng install --root <project folder>`.",
        at.unwrap_or_default()
    )))
}

pub(crate) fn base_branch(root: &Path) -> Result<Option<String>, String> {
    match Project::base_branch(root).map_err(|error| error.to_string())? {
        Some(branch) => Ok(Some(branch)),
        None => git::origin_default(root).map_err(|error| stepped(&error.0)),
    }
}

/// The default branch of the host with the base branch that it names, when hard-eng.json here names
/// another one: a change can name its own branch, and then nothing is left to judge.
fn other_base(root: &Path, named: &str) -> Option<(String, String)> {
    if Project::base_branch(root) != Ok(Some(named.to_owned())) {
        return None;
    }
    let default = git::origin_default(root).ok()??;
    let rev = format!("refs/remotes/origin/{default}");
    let file = git::file_at(root, &rev, crate::project::FILE).ok()?;
    let text = file.and_then(|file| String::from_utf8(file).ok());
    let there = text.and_then(|text| crate::project::named_base(&text));
    let there = there.unwrap_or_else(|| default.clone());
    (there != named).then_some((default, there))
}

/// Why the base commit is not known.
enum NoBase {
    NoOrigin,
    Because(String),
}

impl From<String> for NoBase {
    fn from(why: String) -> NoBase {
        NoBase::Because(why)
    }
}

const NO_ORIGIN: &str = "This project has no remote with the name `origin`, so its base commit is not known. Next step: run `git remote add origin <url>` and `git fetch origin`. When you do not know the address, ask the person for it.";
const NO_BRANCH: &str = "The base branch of this project is not known. Next step: run `git ls-remote --symref origin HEAD`, which names it, then `git fetch origin +refs/heads/<branch>:refs/remotes/origin/<branch>` and `git remote set-head origin <branch>`. Or name the branch in hard-eng.json: {\"schema_version\": 1, \"base_branch\": \"<branch>\"}.";

pub(crate) fn fetch_step(branch: &str) -> String {
    let refspec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    if git::shell_word(Path::new(branch)) == branch {
        format!("git fetch origin {refspec}")
    } else {
        format!("git fetch origin {}", git::shell_word(Path::new(&refspec)))
    }
}

struct Base {
    /// None before the first push.
    branch: Option<String>,
    /// The empty tree before the first push.
    merge_base: String,
    head: String,
}

fn head_of(root: &Path) -> Result<String, String> {
    git::resolve(root, "HEAD")
        .map_err(|error| format!("HEAD names no commit: {error}. Next step: make a commit."))
}

fn base_commit(root: &Path) -> Result<Base, NoBase> {
    let fault = |error: GitError| stepped(&error.0);
    let branch = base_branch(root)?;
    let remote = branch
        .as_ref()
        .and_then(|branch| git::resolve(root, &format!("refs/remotes/origin/{branch}")).ok());
    let (Some(branch), Some(remote)) = (branch.clone(), remote) else {
        if !git::has_remote(root, "origin").map_err(fault)? {
            return Err(NoBase::NoOrigin);
        }
        if push::remote_head(root, "origin").map_err(fault)? == RemoteHead::NoBranch {
            let empty = git::compared(root, git::EMPTY_TREE).map_err(fault)?;
            return Ok(Base {
                branch: None,
                merge_base: empty.from,
                head: head_of(root)?,
            });
        }
        let Some(branch) = branch else {
            return Err(NO_BRANCH.to_owned().into());
        };
        let named = Project::base_branch(root).is_ok_and(|named| named.is_some());
        let repair = if named {
            "correct `base_branch` in hard-eng.json"
        } else {
            "run `git remote set-head origin --delete`"
        };
        return Err(format!(
            "This clone has no commit of `origin/{branch}`. Next step: run `{}`. If the remote has no branch `{branch}`, {repair}.",
            fetch_step(&branch)
        )
        .into());
    };
    let head = head_of(root)?;
    let base = git::shell_word(Path::new(&format!("origin/{branch}")));
    let merge_base = git::merge_base(root, &head, &remote).map_err(|error| match error {
        git::MergeBaseError::Several => format!("HEAD and `origin/{branch}` have more than one merge base. Next step: commit your changes, then run `git rebase {base}`."),
        git::MergeBaseError::Git(error) => stepped(&error.0),
        _ if git::is_shallow(root) => format!("HEAD and `origin/{branch}` share no commit in this shallow clone. Next step: run `git fetch --unshallow origin`."),
        _ => format!("HEAD and `origin/{branch}` share no commit. Next step: start your branch from the base with `git switch -c <your branch> {base}`, and bring your changes to it."),
    })?;
    Ok(Base {
        branch: Some(branch),
        merge_base,
        head,
    })
}

/// The commit at which the session started, when the branch held commits of its own then and HEAD still has it.
fn started_at(root: &Path, start: &str, found: &Base) -> Option<String> {
    let Base {
        branch,
        merge_base,
        head,
    } = found;
    let follows = |a: &str, b: &str| git::merge_base(root, a, b).is_ok_and(|found| found == a);
    let is_after = || branch.is_none() || follows(merge_base, start);
    let is_held = start != merge_base && (start == head || follows(start, head) && is_after());
    is_held.then(|| start.to_owned())
}

/// The merge base before the session pushed to the base branch, which moved it onto the own commits.
fn before_push(root: &Path, start: &str, since: Option<u64>, base: &Base) -> Option<String> {
    // Then no push moved the base, and Git is not asked.
    if start == base.merge_base {
        return None;
    }
    git::before_push(root, base.branch.as_deref()?, since?, start)
}

/// A digest of what failed, without the parts that vary from run to run.
fn digest(lines: &[String], is_report: bool) -> String {
    let temp = git::shown(&git::temp_dir());
    let mut kept: Vec<String> = lines
        .iter()
        .take_while(|line| !line.starts_with("Next step: "))
        .map(|line| {
            let words = line.split_whitespace().map(|word| {
                if word.contains(&temp) || is_time(word) || !is_report && varies(word) {
                    word.replace(|c: char| c.is_ascii_digit(), "")
                } else {
                    word.to_owned()
                }
            });
            words.collect::<Vec<_>>().join(" ")
        })
        .collect();
    kept.sort();
    sha256_hex(kept.join("\n").as_bytes())
}

pub(crate) fn is_time(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let number = word.strip_suffix("ms").or_else(|| word.strip_suffix('s'));
    number.is_some_and(|number| number.parse::<f64>().is_ok())
}

/// A plain number, such as a size, or a word with the number of a process or a time in it.
fn varies(word: &str) -> bool {
    const LONG: usize = 6;
    let plain = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    plain
        .chars()
        .all(|c| c.is_ascii_digit() || !c.is_alphanumeric())
        || word
            .split(|c: char| !c.is_ascii_digit())
            .any(|digits| digits.len() >= LONG)
}

/// A turn end that does not pass, and the state that a repeated one is compared by.
struct Failure {
    lines: Vec<String>,
    state: String,
    /// The state names the files.
    same_files: bool,
    answer: Answer,
}

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Block,
    TellOnce,
    /// The same, and no file was judged.
    TellUnjudged,
    /// A check that is not a pass and was not run, so silence would read as one.
    TellEachTime,
}

/// What a running check has told so far, for the words on a stopped one.
#[derive(Clone, Default)]
struct Progress {
    seen: Arc<Mutex<(Option<PathBuf>, Option<String>)>>,
    run: Arc<Mutex<Option<Run>>>,
    found: Found,
    tree: Arc<Mutex<Option<String>>>,
    /// The state and the line of the tests that are still owed after a pass.
    owed: Arc<Mutex<Option<(String, String)>>>,
}

impl Progress {
    fn note(&self, root: &Path, base: Option<&str>) {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        *seen = (Some(root.to_owned()), base.map(str::to_owned));
    }

    fn root(&self) -> Option<PathBuf> {
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.0.clone()
    }

    fn told(&self) -> MutexGuard<'_, Told> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn owed(&self) -> Open {
        let owed = self.owed.lock().unwrap_or_else(PoisonError::into_inner);
        match owed.clone() {
            Some((state, text)) => Open::Owed(open::Words { state, text }),
            None => Open::Nothing,
        }
    }

    /// The same for the turn end that ran out of time and the later ones that start no check again. The files that
    /// a helper goes on to change make no new one.
    fn out_of_time(&self, has_helper: bool) -> String {
        let tree = self.tree.lock().unwrap_or_else(PoisonError::into_inner);
        let tree = tree.as_deref().filter(|_| !has_helper);
        format!(
            "{OUT_OF_TIME}{} {}",
            self.command(),
            tree.unwrap_or_default()
        )
    }

    fn command(&self) -> String {
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let base = seen.1.as_deref().unwrap_or("<commit>");
        let program = crate::start::program(seen.0.as_deref().unwrap_or(Path::new(".")));
        let root = seen.0.as_ref().map(|root| git::shell_word(root));
        let root = root.map(|root| format!(" --root {root}"));
        format!("{program} check --base {base}{}", root.unwrap_or_default())
    }
}

/// Why the push refuses the commits after this one, or that Git cannot say it.
fn refused_commits(root: &Path, base: &str) -> Option<String> {
    signed::line(root, base).unwrap_or_else(|error| {
        let why = stepped(&error.0);
        Some(format!("hard-eng check: the commits are not judged: {why}"))
    })
}

fn follows(root: &Path, commit: &str) -> bool {
    git::resolve(root, "HEAD")
        .is_ok_and(|head| git::merge_base(root, commit, &head).is_ok_and(|found| found == commit))
}

/// A turn end whose files pass and whose commits do not.
fn refusal(line: String, base: &str, tree: &str) -> Failure {
    Failure {
        state: format!("refused {base} {tree} {}", sha256_hex(line.as_bytes())),
        lines: vec![line],
        same_files: true,
        answer: Answer::Block,
    }
}

fn failure(event: &Event, check: Check, progress: &Progress) -> Option<Failure> {
    let root = match project(event) {
        Ok(root) => root,
        Err(NoProject::Outside(why) | NoProject::Unread(why)) => {
            return Some(Failure {
                state: format!("no project {why}"),
                lines: vec![format!("Nothing was checked. {why}")],
                same_files: false,
                answer: Answer::Block,
            });
        }
    };
    progress.note(&root, None);
    if let Some(branch) = git::branch_on_disk(&root).filter(|branch| push::is_proto(branch)) {
        return Some(Failure {
            state: "proto".into(),
            lines: vec![format!(
                "Hard Eng checked nothing at this turn end: `{}` is a prototype branch, and no request from it is merged. Next step: build what you keep again on a task branch, where each turn end is checked.",
                one_line(&branch)
            )],
            same_files: false,
            answer: Answer::TellUnjudged,
        });
    }
    let tree = git::TreeHasher::new(&root).hash().ok();
    progress
        .tree
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone_from(&tree);
    Slot::turned(&event.session).keep("");
    let start = Slot::start(&event.session);
    let began = start.read().unwrap_or_default();
    let (began_tree, began_commit) = match began.split_once(' ') {
        Some((tree, commit)) => (tree, Some(commit)),
        None => (began.as_str(), None),
    };
    let mut only_commits = None;
    if tree.as_deref() == Some(began_tree) {
        // Commits of edits from before the session change no file.
        only_commits = began_commit
            .and_then(|commit| refused_commits(&root, commit).filter(|_| follows(&root, commit)));
        if only_commits.is_none() && !git::is_rebasing_on_disk(&root) {
            return unchanged(&event.session, &root);
        }
    }
    if let Some(work) = git::half_done(&root) {
        return Some(Failure {
            state: format!("half done {work}"),
            lines: vec![format!(
                "Hard Eng checked nothing at this turn end: the project is in the middle of {work}. The first turn end after it is checked."
            )],
            same_files: false,
            answer: Answer::TellUnjudged,
        });
    }
    let tree = tree.unwrap_or_else(|| "no tree".into());
    if let Some(line) = only_commits {
        return Some(refusal(line, began_commit.unwrap_or_default(), &tree));
    }
    let mut found = match base_commit(&root) {
        Ok(found) => found,
        Err(NoBase::NoOrigin) => {
            return Some(Failure {
                state: "no origin".into(),
                lines: vec![format!("Nothing was checked. {NO_ORIGIN}")],
                same_files: false,
                answer: Answer::Block,
            });
        }
        Err(NoBase::Because(why)) => {
            return Some(Failure {
                state: format!("no base {tree} {why}"),
                lines: vec![format!("Nothing was checked. {why}")],
                same_files: true,
                answer: Answer::Block,
            });
        }
    };
    let held = |found: &Base| {
        // The commits from before a session that went on can be its own.
        let start = began_commit.filter(|_| began_tree != RESUMED)?;
        started_at(&root, start, found)
    };
    let mut began = held(&found);
    if began.is_none()
        && let Some(commit) = began_commit
        && let Some(before) = before_push(&root, commit, start.written(), &found)
    {
        found.merge_base = before;
        began = held(&found);
    }
    let merge_base = found.merge_base;
    let mut whole = began
        .is_some()
        .then(|| narrowed_line(OF_THE_START, &merge_base));
    let mut base = began.unwrap_or_else(|| merge_base.clone());
    // A branch that the session switched to, or commits that it pulled.
    let since = start
        .written()
        .filter(|_| began_commit.is_some() && began_tree != RESUMED);
    if let Some(since) = since
        && let Some(newest) = others::newest(&root, &base, &found.head, since)
    {
        whole = Some(narrowed_line(OF_OTHERS, &merge_base));
        base = newest;
    }
    progress.note(&root, Some(&base));
    let subject = Subject {
        root: &root,
        base: &base,
        whole: &merge_base,
        tree: &tree,
    };
    let is_later_part = base != merge_base;
    let branch = is_later_part.then(|| subject.branch(&merge_base)).flatten();
    let mut earlier = None;
    let judged = subject.judged(|run| {
        earlier = run.as_ref().and_then(Run::stopped);
        if earlier.is_some() {
            return Err(String::new());
        }
        *progress.run.lock().unwrap_or_else(PoisonError::into_inner) = run;
        let found = progress.found.clone();
        check(root.clone(), base.clone(), found, branch.clone())
    });
    if let Some(found) = earlier {
        let what = "did not finish in time at an earlier turn end with these files, so it was not started again";
        return Some(Failure {
            lines: vec![unfinished(what, "", &found, &progress.command())],
            state: "out of time".into(),
            same_files: false,
            answer: Answer::TellEachTime,
        });
    }
    // Without a commit after the base no Git program starts.
    let refused = (found.head != base)
        .then(|| refused_commits(&root, &base))
        .flatten();
    let (lines, kind) = match judged {
        Ok(summary) if summary.passed => {
            repeat::passed(&root);
            if let Some(line) = refused {
                return Some(refusal(line, &base, &tree));
            }
            let unproved = [summary.lines.clone(), subject.unproved()].concat();
            let mut lines = state::unheard(&event.session, &unproved);
            lines.extend(whole.and_then(|whole| narrowed(&event.session, whole)));
            let branch = found.branch.as_deref();
            lines.extend(branch.and_then(|branch| based(&event.session, &root, branch)));
            let told = Slot::owed(&event.session);
            match subject.owed(&summary.lines) {
                None => told.forget(),
                Some((jobs, line)) => {
                    let state = format!("owed {base} {jobs}");
                    *progress.owed.lock().unwrap_or_else(PoisonError::into_inner) =
                        Some((state.clone(), line.clone()));
                    if told.read().as_ref() != Some(&state) {
                        told.keep(&state);
                        lines.push(line);
                    }
                }
            }
            return (!lines.is_empty()).then(|| Failure {
                state: format!("told {}", lines.join("\n")),
                lines,
                same_files: false,
                answer: Answer::TellOnce,
            });
        }
        Ok(summary) => {
            let first = summary.lines.first();
            let stopped = first.is_some_and(|line| line.starts_with("hard-eng: "));
            (summary.lines, if stopped { "stopped" } else { "findings" })
        }
        Err(why) => (vec![format!("Nothing was checked: {why}")], "not run"),
    };
    let mut state = format!(
        "{kind} {base} {tree} {}",
        digest(&lines, kind == "findings")
    );
    let mut lines = lines;
    if let Some(line) = refused {
        state.push_str(&format!(" {}", sha256_hex(line.as_bytes())));
        // The causes of a failure are read up to the first line that is no finding.
        lines.push(line);
    }
    Some(Failure {
        lines,
        state,
        same_files: true,
        answer: Answer::Block,
    })
}

/// `unknown` ends the first sentence when no finding came in.
fn unfinished(what: &str, unknown: &str, found: &[String], command: &str) -> String {
    let had = match found {
        [] => format!("{unknown}. This is not a pass."),
        found => format!(
            ". This is not a pass. It had these findings by then:\n{}\n",
            found.join("\n")
        ),
    };
    let gap = if found.is_empty() { " " } else { "" };
    format!("hard-eng check {what}{had}{gap}Next step: run `{command}`.")
}

const OF_THE_START: &str =
    "what changed since the start of this session, not the commits that the branch held then";
const OF_OTHERS: &str =
    "the work of this session, not the commits of the branch that came from the remote";

fn narrowed_line(what: &str, whole: &str) -> String {
    format!(
        "Hard Eng judged only {what}. Next step: `hard-eng check --base {whole}` judges the whole branch."
    )
}

/// Said once, so that a pass is not read as one of the whole branch.
fn narrowed(session: &str, line: String) -> Option<String> {
    let told = Slot::narrowed(session);
    (told.read().is_none() && told.keep("told")).then_some(line)
}

/// Said once, so that a change that names its own base is not read as judged whole.
fn based(session: &str, root: &Path, named: &str) -> Option<String> {
    let told = Slot::other_base(session);
    if told.read().is_some() {
        return None;
    }
    let (default, there) = other_base(root, named)?;
    told.keep("told").then(|| {
        format!("`base_branch` in hard-eng.json is `{named}`, and at `origin/{default}` it is `{there}`. This turn end judged only what differs from `{named}`. Next step: `hard-eng check --base origin/{there}` judges the rest too.")
    })
}

/// Said once, so that work in another folder is not taken as checked.
fn unchanged(session: &str, root: &Path) -> Option<Failure> {
    let told = Slot::unchanged(session);
    if told.read().is_some() || !told.keep("told") {
        return None;
    }
    Some(Failure {
        state: "unchanged".into(),
        lines: vec![format!(
            "Hard Eng saw no change in {} since the start of this session, so it checked nothing. Next step: for work in another folder or clone, run `hard-eng check --base <commit> --root <that folder>`.",
            git::shown(root)
        )],
        same_files: false,
        answer: Answer::TellOnce,
    })
}

/// Without it the last message tells of the repair only, and the answer with its questions is lost.
const WHOLE_ANSWER: &str = "The person reads only your last message. After the repair, give your whole answer again, with each open question; the check then runs again by itself.";

fn came_back(lines: &[String]) -> String {
    format!(
        "Hard Eng: the work is handed over, and this came back in the threads of this project:\n{}\nNext step: run `hard-eng read learn`, and make each of them impossible with a check. Where code cannot decide it, write a line for a guide. Leave out what was right work.\n{WHOLE_ANSWER}",
        lines.join("\n")
    )
}

/// The answer to the client, and what of it the agent has not heard: the client shows words that stop nothing to the person only.
fn turn_end(
    event: Event,
    has_helper: bool,
    check: Check,
    progress: &Progress,
) -> (Option<Reply>, Open) {
    let blocks = Slot::block(&event.session);
    let session = event.session.clone();
    let is_continued = event.is_continued;
    let (done, result) = mpsc::channel();
    let seen = progress.clone();
    let worker = std::thread::spawn(move || done.send(failure(&event, check, &seen)));
    let mut limit = LIMIT;
    let mut answer = result.recv_timeout(LIMIT);
    if matches!(answer, Err(RecvTimeoutError::Timeout)) && progress.told().has_dart {
        limit = DART_LIMIT;
        answer = result.recv_timeout(DART_LIMIT - LIMIT);
    }
    let failure = match answer {
        Ok(Some(failure)) => failure,
        Ok(None) => {
            blocks.forget();
            Slot::held_out_of_time(&session).forget();
            return (None, progress.owed());
        }
        Err(fault) => {
            // Read before the stop, so that a stopped job adds no line.
            let found = progress.told().findings.clone();
            let is_out_of_time = fault == RecvTimeoutError::Timeout && !booking::has_waited();
            booking::stop_tools(|| worker.is_finished());
            let run = progress.run.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(run) = run.as_ref().filter(|_| is_out_of_time) {
                run.keep_stopped(&found);
            }
            let what = match fault {
                RecvTimeoutError::Timeout => {
                    let why = if is_out_of_time {
                        ""
                    } else {
                        ", and a job of it had to wait for memory"
                    };
                    format!("did not finish in {} seconds{why}", limit.as_secs())
                }
                RecvTimeoutError::Disconnected => "ended with a fault of its own".into(),
            };
            let unknown = ", so nothing is known about this turn end";
            let line = unfinished(&what, unknown, &found, &progress.command());
            let state = progress.out_of_time(has_helper);
            if fault == RecvTimeoutError::Disconnected {
                return unheard(state, line);
            }
            return out_of_time(&session, state, line, has_helper);
        }
    };
    let first = failure.lines.first().map_or("", String::as_str);
    if failure.answer == Answer::TellEachTime {
        let state = progress.out_of_time(has_helper);
        return out_of_time(&session, state, failure.lines.join("\n"), has_helper);
    }
    if has_helper && failure.answer == Answer::Block {
        let line = format!(
            "hard-eng check fails while a helper of this session still works, so the turn end is not blocked: {first}"
        );
        // The files of the helper change the state of the failure all the time.
        return unheard(digest(&[first.to_owned()], true), line);
    }
    let repeated = blocks.read().as_ref() == Some(&failure.state);
    let kept = repeated || blocks.keep(&failure.state);
    if [Answer::TellOnce, Answer::TellUnjudged].contains(&failure.answer) {
        // A check that finished with no fault ends the hold for running out of time: a later one may hold again.
        Slot::held_out_of_time(&session).forget();
        let open = match failure.answer {
            Answer::TellUnjudged => Open::Unjudged,
            _ => progress.owed(),
        };
        let reply = (!repeated).then(|| Reply::Tell(failure.lines.join("\n")));
        return (reply, open);
    }
    if repeated || !kept && is_continued {
        let same = if repeated && failure.same_files {
            ", and no file changed since the last report"
        } else {
            ""
        };
        let line = format!("hard-eng check still fails{same}: {first}");
        return unheard(failure.state, line);
    }
    let reason = repeat::reason(progress, &failure);
    let reply = Reply::Block(format!("{reason}\n{WHOLE_ANSWER}"));
    (Some(reply), Open::Heard)
}

/// A check that ran out of time holds the turn end once for these files, so that the agent runs it in full before it ends; then
/// it only tells, so that a slow machine makes no loop. A helper of the session changes the files all the time, so it only tells.
/// The start of the state of a turn end whose check ran out of time.
const OUT_OF_TIME: &str = "out of time ";

fn out_of_time(
    session: &str,
    state: String,
    text: String,
    has_helper: bool,
) -> (Option<Reply>, Open) {
    // The holds for running out of time have a slot of their own, so that they never make a held failure new again. A slow
    // machine may not even read the base or the files before the limit: such a state does not say which files, so after a
    // hold for running out of time it only tells.
    let held = Slot::held_out_of_time(session);
    let kept = held.read().unwrap_or_default();
    let is_unknown = state.ends_with(' ') || state.contains("<commit>");
    let is_same = kept.lines().any(|one| one == state) || is_unknown && !kept.is_empty();
    let all = if kept.is_empty() {
        state.clone()
    } else {
        format!("{kept}\n{state}")
    };
    if has_helper || is_same || state.contains('\n') || !held.keep(&all) {
        return unheard(state, text);
    }
    let reply = Reply::Block(format!(
        "{text} It has no time limit. Repair what it finds before you end the turn.\n{WHOLE_ANSWER}"
    ));
    (Some(reply), Open::Heard)
}

fn unheard(state: String, text: String) -> (Option<Reply>, Open) {
    let reply = Reply::Tell(text.clone());
    (Some(reply), Open::Failed(open::Words { state, text }))
}

#[cfg(test)]
mod tests {
    use super::{Progress, digest};
    use crate::git;
    use std::path::Path;
    use std::sync::PoisonError;

    #[test]
    fn a_later_stop_is_a_new_state_only_when_the_session_itself_changed_a_file() {
        let of = |tree: &str, has_helper| {
            let progress = Progress::default();
            progress.note(Path::new("/project"), Some("base"));
            let mut kept = progress.tree.lock().unwrap_or_else(PoisonError::into_inner);
            *kept = Some(tree.to_owned());
            drop(kept);
            progress.out_of_time(has_helper)
        };
        assert_eq!(of("one", false), of("one", false));
        assert_ne!(of("one", false), of("two", false));
        assert_eq!(of("one", true), of("two", true));
    }

    fn of(line: &str, is_report: bool) -> String {
        digest(&[line.to_owned(), "Next step: anything".into()], is_report)
    }

    #[test]
    fn a_digest_leaves_out_what_varies_from_run_to_run_and_keeps_the_rest() {
        let temp = git::shown(&git::temp_dir());
        let place = |at: &str| format!("{temp}/base-{at}/a.json cannot be read");
        assert_eq!(of(&place("12-34"), true), of(&place("56-7"), true));
        assert_eq!(of("failed [1.20ms]", true), of("failed [13.4ms]", true));
        assert_eq!(of("failed after 2s", true), of("failed after 3s", true));
        assert_eq!(of("used 5 KiB", false), of("used 71 KiB", false));
        assert_eq!(of("x-1234567.txt", false), of("x-7654321.txt", false));
        assert_ne!(of("no file a1", false), of("no file a2", false));
        assert_eq!(
            digest(&["a".into(), "b".into()], true),
            digest(&["b".into(), "a".into()], true)
        );
        assert_ne!(
            of("a.ts:4 TS1 (js-types)", true),
            of("a.ts:5 TS1 (js-types)", true)
        );
        assert_eq!(
            digest(&["a".into(), "Next step: one".into()], true),
            digest(&["a".into(), "Next step: two".into()], true)
        );
        assert_ne!(
            of("a tool is missing", false),
            of("a file is missing", false)
        );
        assert_ne!(of("a.ts tests", true), of("b.ts tests", true));
    }
}
