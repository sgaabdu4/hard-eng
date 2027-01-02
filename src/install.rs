mod changed_by;
mod codex_rules;
pub(crate) mod gitlab;
mod hooks;
mod hosted_dart;
pub(crate) mod old_version;
pub(crate) mod pin;
mod push_hook;

use crate::git::{self, GitError, shown};
use crate::tools::sha256_hex;
use crate::work::unique;
use std::cell::Cell;
use std::fmt;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

pub const START: &str = "<!-- hard-eng:start -->";
const LOCAL: &str = ".claude/settings.local.json";
const START_MARK: &str = "<!-- hard-eng:start";
const END_MARK: &str = "<!-- hard-eng:end";
const MARKER_REPAIR: &str = "keep your own text. Remove each whole Hard Eng marker comment, from <!-- hard-eng:start or <!-- hard-eng:end to the next --> on the same line, and keep the rest of that line. Where a line still holds <!-- hard-eng: with no --> after it, change that line so that it does not hold <!-- hard-eng: (the rest of the line is yours). Remove the old block text too if it is not yours";
const BODY: &str = include_str!("../text/block.md");
const OVERRIDE_BODY: &str =
    "Read and follow [shared instructions](AGENTS.md) before repository work.\n";
const CLAUDE_POINTERS: [(&str, &[&str]); 3] = [
    ("CLAUDE.md", &["@AGENTS.md", "@./AGENTS.md"]),
    (".claude/CLAUDE.md", &["@../AGENTS.md"]),
    ("CLAUDE.local.md", &["@AGENTS.md", "@./AGENTS.md"]),
];

/// The files that are the project's once something stands at their place: install only adds one that is not there.
const STARTERS: [(&str, &str); 2] = [
    (
        ".claude/output-styles/plain-ste.md",
        include_str!("../text/plain-ste.md"),
    ),
    (".worktreeinclude", ".env\n.env.*\n"),
];

/// The files that install writes, from the project folder.
pub(crate) const FILES: [&str; 8] = [
    "AGENTS.md",
    "AGENTS.override.md",
    hooks::CLAUDE,
    hooks::CODEX,
    codex_rules::FILE,
    hooks::ANTIGRAVITY,
    STARTERS[0].0,
    STARTERS[1].0,
];

pub(crate) const CODEX_HOOKS: &str = hooks::CODEX;
pub(crate) const HOOK_FILES: [&str; 3] = [hooks::CLAUDE, hooks::CODEX, hooks::ANTIGRAVITY];

/// What install makes of the text of one of its files, or none for a file that it leaves out or refuses.
/// `root` is the project folder, and `is_pinned` whether the project holds a lock file.
pub(crate) fn text_of(
    name: &str,
    existing: Option<&str>,
    root: &Path,
    is_pinned: bool,
) -> Option<String> {
    let from_top = is_pinned.then(|| pin::from_top(root)).transpose().ok()?;
    let is_styled = !is_left_for_folder(root, STARTERS[0].0);
    made(name, existing, from_top.as_deref(), is_styled)
        .ok()
        .flatten()
}

/// Install never writes through a link, so a link at the folder of the style or of the Codex rules leaves that file
/// out. The style is an extra, so a file at its folder leaves it out too.
fn is_left_for_folder(root: &Path, name: &str) -> bool {
    name == STARTERS[0].0 && refuse_no_folder(root, ".claude/output-styles").is_err()
        || name == codex_rules::FILE && is_beyond_link(root, name)
}

/// Whether a folder above `name` in the project is a link. Git refuses a question about such a path.
fn is_beyond_link(root: &Path, name: &str) -> bool {
    let folders = Path::new(name).ancestors().skip(1);
    folders
        .filter(|folder| !folder.as_os_str().is_empty())
        .any(|folder| fs::symlink_metadata(root.join(folder)).is_ok_and(|found| found.is_symlink()))
}

/// The files for agents that install would write in another way: a hook or a rule is out, or a setting switches them off.
pub(crate) fn changed_by_install(root: &Path) -> Vec<&'static str> {
    let is_other = |name: &&str| {
        let held = fs::read_to_string(root.join(name)).ok();
        // A file below a linked folder is never owed, also when one is read through the link.
        // A starter file is the project's own, also where it removed it.
        let is_left_out = starter(name).is_some()
            || held.is_none() && *name == "AGENTS.override.md"
            || is_left_for_folder(root, name);
        // Install does not move a block below other text, and it holds there too.
        let is_below = |text: &String| {
            // A formatter wraps the words.
            let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
            words(text).contains(&words(&marked_block())) && text.matches(START_MARK).count() == 1
        };
        let holds = *name == "AGENTS.md" && held.as_ref().is_some_and(is_below);
        !is_left_out && !holds && text_of(name, held.as_deref(), root, true) != held
    };
    FILES.into_iter().filter(is_other).collect()
}

/// The files of install in a new project that hold another text than install writes there.
pub(crate) fn strange_in_new(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = FILES
        .into_iter()
        .filter(|name| {
            let held = fs::symlink_metadata(root.join(name)).is_ok();
            held && fs::read_to_string(root.join(name)).ok() != text_of(name, None, root, true)
        })
        .map(str::to_owned)
        .collect();
    let other = |name: &str, own: &str| {
        let path = root.join(name);
        fs::symlink_metadata(&path).is_ok() && fs::read_to_string(path).ok().as_deref() != Some(own)
    };
    if other(crate::project::FILE, &pin::settings("main")) {
        found.push(crate::project::FILE.to_owned());
    }
    // Install refuses each other text at the places of the pin, and a workflow in place of its own.
    if root.join(crate::jobs::WORKFLOW).exists() && !pin::has_workflow(root) {
        found.push(crate::jobs::WORKFLOW.to_owned());
    }
    found
}

fn made(
    name: &str,
    text: Option<&str>,
    from_top: Option<&str>,
    is_styled: bool,
) -> Result<Option<String>, InstallError> {
    Ok(Some(match name {
        "AGENTS.md" => place(name, &marked_block(), text)?,
        "AGENTS.override.md" if text.is_none() => return Ok(None),
        "AGENTS.override.md" => place(name, &wrap(OVERRIDE_BODY), text)?,
        codex_rules::FILE => codex_rules::text(),
        _ => match starter(name) {
            Some(start) => text.unwrap_or(start).to_owned(),
            None => hooks::place(name, text, from_top, is_styled)?,
        },
    }))
}

fn starter(name: &str) -> Option<&'static str> {
    let found = STARTERS.into_iter().find(|(file, _)| *file == name);
    found.map(|(_, text)| text)
}

pub fn marked_block() -> String {
    wrap(BODY)
}

/// Only the words count, because a formatter adds blank lines and wraps long ones.
fn end_marker(body: &str) -> String {
    let words: Vec<&str> = body.split_whitespace().collect();
    let digest = sha256_hex(words.join(" ").as_bytes());
    format!(
        "{END_MARK} sha256:{} -->",
        digest.get(..16).unwrap_or(&digest)
    )
}

fn failed(error: GitError) -> InstallError {
    InstallError::new(error.0, "repair that fault".into())
}

fn wrap(body: &str) -> String {
    format!("{START}\n\n{body}\n{}\n", end_marker(body))
}

#[derive(Debug)]
pub struct InstallError {
    pub reason: String,
    pub next: String,
}

impl InstallError {
    fn new(reason: String, next: String) -> InstallError {
        InstallError { reason, next }
    }
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Next step: {}", self.reason, self.next)
    }
}

impl std::error::Error for InstallError {}

pub struct Outcome {
    /// What install took out of the older version, and what is left of it.
    pub old: String,
    pub written: Vec<String>,
    /// What the person must know about a file that was written.
    pub note: String,
    /// What install left out, with the next step.
    pub open: Option<String>,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.old.is_empty() {
            writeln!(f, "{}", self.old)?;
        }
        if self.written.is_empty() {
            write!(f, "hard-eng install: unchanged")?;
        } else {
            write!(f, "hard-eng install: wrote {}", self.written.join(", "))?;
            if self.written.iter().any(|name| !name.starts_with(".git/")) {
                write!(
                    f,
                    "\nCommit the files that it wrote, so that each clone and each worktree has them."
                )?;
            }
            if !self.note.is_empty() {
                write!(f, "\n{}", self.note)?;
            }
            if self.written.iter().any(|name| name == hooks::CODEX) {
                write!(f, "\n{}", hooks::TRUST)?;
            }
        }
        match &self.open {
            Some(open) => write!(f, "\n{open}."),
            None => Ok(()),
        }
    }
}

/// Why install does not start in a folder inside a repository when nobody named that folder: its files would go there,
/// and its hook into the outer project. A folder that has the block of Hard Eng is a project of its own already.
pub(crate) fn unnamed_below(root: &Path) -> Option<InstallError> {
    let root = root.canonicalize().ok()?;
    let top = git::repository(&root).ok()?;
    let is_own = root == top
        || fs::read_to_string(root.join("AGENTS.md")).is_ok_and(|text| text.contains(START_MARK))
        || git::is_ignored(&top, &root).unwrap_or_default();
    (!is_own).then(|| {
        InstallError::new(
            format!(
                "{} is a folder inside the repository {}, so nothing was written.",
                shown(&root),
                shown(&top)
            ),
            "run install in the folder of the repository; or, when this folder is a project of its own in it, `hard-eng install --root .`".into(),
        )
    })
}

/// `replaces_old`: the older version of Hard Eng goes out first.
pub fn install(root: &Path, command: &str, replaces_old: bool) -> Result<Outcome, InstallError> {
    if root.as_os_str().is_empty() {
        return Err(InstallError::new(
            "The root is empty.".into(),
            "run `hard-eng install --root <project folder>` with the path of the project folder."
                .into(),
        ));
    }
    let again = |command: &str, error: InstallError| InstallError {
        next: format!("{}, then run `{command}` again.", error.next),
        ..error
    };
    let Some(mut old) = old_version::find(root).map_err(|error| again(command, error))? else {
        return apply(root).map_err(|error| again(command, error));
    };
    if old.is_in_tree() && !replaces_old {
        return Err(old.refusal(command));
    }
    let command = if old.is_in_tree() {
        format!("{command} {}", old_version::FLAG)
    } else {
        command.to_owned()
    };
    let weighed = old.weigh(root);
    let way_back = weighed.and_then(|()| old_version::WayBack::of(&old, root));
    let way_back = way_back.map_err(|error| again(&command, error))?;
    let done = old.take_out(root).and_then(|said| {
        let done = apply(root)?;
        Ok(Outcome { old: said, ..done })
    });
    done.map_err(|error| again(&command, way_back.go(root, error)))
}

fn apply(root: &Path) -> Result<Outcome, InstallError> {
    if !fs::metadata(root).is_ok_and(|found| found.is_dir()) {
        return Err(InstallError::new(
            format!("{} is not a folder.", shown(root)),
            format!(
                "make {} the project's folder: create it, or first move away what is there",
                shown(root)
            ),
        ));
    }
    for folder in [".claude", ".codex", ".agents"] {
        refuse_no_folder(root, folder)?;
    }
    if !is_beyond_link(root, codex_rules::FILE) {
        refuse_no_folder(root, ".codex/rules")?;
    }
    for (name, pointer) in CLAUDE_POINTERS {
        claude_pointer(root, name, pointer)?;
    }
    let (pinned, open) = match pin::plan(root)? {
        Some(pin) => (Some(pin.files), pin.open),
        None => (None, None),
    };
    let shared = FILES
        .into_iter()
        .filter(|name| *name != "AGENTS.override.md");
    let hidden = pin::never_committed(root, &shared.collect::<Vec<_>>())?;
    let lines: Vec<String> = open
        .into_iter()
        .chain(hidden)
        .chain(turned_off(root)?)
        .collect();
    let open = (!lines.is_empty()).then(|| lines.join(".\n"));
    let from_top = pinned.is_some().then(|| pin::from_top(root)).transpose()?;
    let is_styled = !is_left_for_folder(root, STARTERS[0].0);
    let mut files = Vec::new();
    for name in FILES {
        let path = root.join(name);
        // Not even read, so a link or another form there stops nothing.
        if starter(name).is_some() && fs::symlink_metadata(&path).is_ok() {
            continue;
        }
        if is_left_for_folder(root, name) {
            continue;
        }
        let old = read(&path, name)?;
        let text = old.as_ref().map(|old| old.text.as_str());
        let made = |text: Option<&str>| made(name, text, from_top.as_deref(), is_styled);
        let new = made(text).map_err(|error| {
            let is_refused = |text: &str| made(Some(text)).is_err();
            match text {
                Some(text) if ["AGENTS.md", "AGENTS.override.md"].contains(&name) => {
                    changed_by::told(root, name, text, &is_refused, error)
                }
                _ => error,
            }
        })?;
        let mode = old.as_ref().map(|old| old.permissions.clone());
        let new = new
            .filter(|new| text != Some(new.as_str()))
            .map(|new| (new, mode));
        files.push(Target {
            name: name.to_owned(),
            path,
            old,
            new,
        });
    }
    files.extend(pinned.into_iter().flatten());
    let mut notes = Vec::new();
    for hook in push_hook::plan(root, &git::hooks_path)? {
        if hook.file.new.is_some() {
            notes.push(hook.note()?);
        }
        files.push(hook.file);
    }
    if files
        .iter()
        .any(|file| file.name == crate::jobs::WORKFLOW && file.new.is_some())
    {
        notes.extend(gitlab::told_of_other_host(root)?);
    }
    Ok(Outcome {
        old: String::new(),
        written: put(&files)?,
        note: notes.join("\n"),
        open,
    })
}

/// The own settings of this machine, which no commit holds, can turn the hooks off.
fn turned_off(root: &Path) -> Result<Option<String>, InstallError> {
    let local = read(&root.join(LOCAL), LOCAL)?;
    let settings = local.and_then(|local| crate::plain::object(&local.text).ok());
    let is_off =
        settings.is_some_and(|settings| settings.get("disableAllHooks") == Some(&true.into()));
    Ok(is_off.then(|| {
        format!(
            "{LOCAL} turns every hook of Claude Code off on this machine. Next step: remove disableAllHooks from it"
        )
    }))
}

/// Writes the new texts, each beside its place first. Gives the names of the written files.
fn put(files: &[Target]) -> Result<Vec<String>, InstallError> {
    let mut prepared = Prepared::default();
    for file in files {
        if let Some((new, mode)) = &file.new {
            prepared
                .add(file, new, mode.clone())
                .map_err(|error| write_failed(&file.name, &error, &[]))?;
        }
    }
    let mut written = Vec::new();
    if prepared.temps.is_empty() {
        return Ok(written);
    }
    for file in files {
        let now = read(&file.path, &file.name)?.map(|now| now.text);
        if now != file.old.as_ref().map(|old| old.text.clone()) {
            return Err(changed(&file.name, &written));
        }
        let Some((_, temp)) = prepared.temps.iter().find(|(path, _)| *path == file.path) else {
            continue;
        };
        fs::rename(temp, &file.path).map_err(|error| write_failed(&file.name, &error, &written))?;
        written.push(file.name.clone());
    }
    Ok(written)
}

/// What became of a pre-push hook that this clone did not have.
pub(crate) enum PushHookGap {
    /// The hook is there now, with what the person must know about the file.
    Written(String),
    /// Why a push from this clone is still not checked, with the step where install cannot help.
    Open(String, Option<String>),
}

/// Looks for the pre-push hook of a clone that has a remote. Where the project pins its program,
/// a hook that is not there is written: with `in_tree` also in a folder that Git tracks.
pub(crate) fn push_hook_gap(root: &Path, in_tree: bool) -> Option<PushHookGap> {
    let remote = Cell::new(None);
    let planned = push_hook::plan(root, &|top| {
        let (has_remote, set) = git::remote_and_hooks_path(top)?;
        remote.set(Some(has_remote));
        Ok(set)
    });
    let has_remote = || match remote.get() {
        Some(known) => Some(known),
        None => git::remote_and_hooks_path(root).ok().map(|told| told.0),
    };
    let open =
        |error: InstallError| PushHookGap::Open(error.reason.replace('\n', " "), Some(error.next));
    let hooks = match planned {
        Ok(hooks) => hooks,
        Err(error) => return has_remote()?.then(|| open(error)),
    };
    let absent = hooks.into_iter().filter(|hook| hook.file.new.is_some());
    let mut absent: Vec<_> = absent.collect();
    if absent.is_empty() || !has_remote()? {
        return None;
    }
    let is_pinned = [pin::LOCK, pin::PROGRAM]
        .iter()
        .all(|name| root.join(name).is_file());
    absent.retain(|hook| is_pinned && (in_tree || hook.is_in_git_folder()));
    if absent.is_empty() {
        return Some(PushHookGap::Open(
            "The pre-push hook of this clone does not run hard-eng, so a push is not checked."
                .to_owned(),
            None,
        ));
    }
    let to_commit = absent.iter().filter(|hook| !hook.is_in_git_folder());
    let notes: Result<Vec<String>, _> = to_commit.map(push_hook::PushHook::note).collect();
    let files: Vec<Target> = absent.into_iter().map(|hook| hook.file).collect();
    let done = notes.and_then(|notes| Ok((put(&files)?, notes)));
    Some(match done {
        Ok((written, notes)) => {
            let names = written.join(", ");
            let notes = notes
                .iter()
                .map(|note| format!(" {}", note.replace('\n', " ")));
            PushHookGap::Written(format!(
                "This clone had no pre-push hook, so Hard Eng wrote {names}.{}",
                notes.collect::<String>()
            ))
        }
        Err(error) => open(error),
    })
}

/// Before a command of a person: the hook in the folder of Git, which changes no file of the project.
pub(crate) fn keep_push_hook(root: &Path) {
    if std::env::var_os("CI").is_some() || !root.join(pin::LOCK).is_file() {
        return;
    }
    match push_hook_gap(root, false) {
        Some(PushHookGap::Written(told)) => eprintln!("hard-eng: {told}"),
        Some(PushHookGap::Open(why, next)) => {
            let install = || format!("run `{} install`", crate::start::program(root));
            eprintln!(
                "hard-eng: {why} Next step: {}.",
                next.unwrap_or_else(install)
            );
        }
        None => {}
    }
}

/// One file that install looks after.
struct Target {
    /// The name that a message gives it.
    name: String,
    path: PathBuf,
    old: Option<Existing>,
    /// The new text and the mode, when the file must be written.
    new: Option<(String, Option<fs::Permissions>)>,
}

/// The new files beside their places. What was not moved into place goes away with it.
#[derive(Default)]
struct Prepared {
    created: Vec<PathBuf>,
    temps: Vec<(PathBuf, PathBuf)>,
}

impl Prepared {
    fn add(&mut self, file: &Target, text: &str, mode: Option<fs::Permissions>) -> io::Result<()> {
        let folder = file.path.parent().unwrap_or(&file.path);
        self.create(folder)?;
        let temp = prepare(folder, &file.name, text, mode)?;
        self.temps.push((file.path.clone(), temp));
        Ok(())
    }

    /// Makes the folders that are not there yet.
    fn create(&mut self, folder: &Path) -> io::Result<()> {
        let absent: Vec<&Path> = folder
            .ancestors()
            .take_while(|way| !way.as_os_str().is_empty() && !way.exists())
            .collect();
        for way in absent.into_iter().rev() {
            fs::create_dir(way)?;
            self.created.push(way.to_owned());
        }
        Ok(())
    }
}

impl Drop for Prepared {
    fn drop(&mut self) {
        for (_, temp) in &self.temps {
            fs::remove_file(temp).ok();
        }
        for folder in self.created.iter().rev() {
            fs::remove_dir(folder).ok();
        }
    }
}

fn refuse_no_folder(root: &Path, name: &str) -> Result<(), InstallError> {
    let kind = match fs::symlink_metadata(root.join(name)) {
        Ok(found) if found.is_dir() => return Ok(()),
        Ok(found) if found.file_type().is_symlink() => {
            "a symbolic link. Install never writes through a link"
        }
        Ok(_) => "not a folder",
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(unreadable(name, &error)),
    };
    Err(InstallError::new(
        format!("{name} is {kind}."),
        "move it away or remove it, or put a plain folder in its place".into(),
    ))
}

fn changed(name: &str, written: &[String]) -> InstallError {
    let reason = if written.is_empty() {
        format!("{name} changed while install ran, so install wrote nothing.")
    } else {
        format!(
            "{name} changed while install ran, so install did not write it. {} is already written, and the next run writes the rest.",
            written.join(", ")
        )
    };
    InstallError::new(reason, "let the other edit finish".into())
}

fn write_failed(name: &str, error: &io::Error, written: &[String]) -> InstallError {
    let done = if written.is_empty() {
        String::new()
    } else {
        format!(" {} is already written.", written.join(", "))
    };
    InstallError::new(
        format!("cannot write {name}: {error}.{done}"),
        "repair that fault".into(),
    )
}

struct Existing {
    text: String,
    permissions: fs::Permissions,
}

fn unreadable(name: &str, error: &io::Error) -> InstallError {
    InstallError::new(
        format!("cannot read {name}: {error}."),
        format!("make {name} a readable file"),
    )
}

fn plain_file(path: &Path, name: &str) -> Result<Option<fs::Metadata>, InstallError> {
    let found = match fs::symlink_metadata(path) {
        Ok(found) => found,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unreadable(name, &error)),
    };
    if found.file_type().is_symlink() {
        return Err(InstallError::new(
            format!(
                "{name} is a symbolic link. Install never writes through a link and never reads a rule file through one."
            ),
            "move it away or remove it, or put a plain file in its place".into(),
        ));
    }
    if !found.is_file() {
        return Err(InstallError::new(
            format!("{name} is not a plain file."),
            "move it away or remove it, or put a plain file in its place".into(),
        ));
    }
    Ok(Some(found))
}

fn claude_pointer(root: &Path, name: &str, pointers: &[&str]) -> Result<(), InstallError> {
    let pointer = pointers.first().copied().unwrap_or_default();
    let first_line = name == "CLAUDE.local.md";
    let end_state = if first_line {
        format!("a plain file whose first line is {pointer}")
    } else {
        format!("a plain file that holds only the line {pointer}")
    };
    let found = match fs::symlink_metadata(root.join(name)) {
        Ok(found) => found,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(unreadable(name, &error)),
    };
    if !found.is_file() {
        let kind = if found.file_type().is_symlink() {
            "a symbolic link, and install does not follow it"
        } else {
            "not a plain file"
        };
        return Err(InstallError::new(
            format!("{name} is {kind}."),
            format!("move it away or remove it, or put {end_state} in its place"),
        ));
    }
    let bytes = fs::read(root.join(name)).map_err(|error| unreadable(name, &error))?;
    let passes = pointers.iter().any(|p| {
        bytes.strip_prefix(p.as_bytes()).is_some_and(|rest| {
            let ends = rest.strip_prefix(b"\r").unwrap_or(rest);
            rest.is_empty() || (first_line && ends.starts_with(b"\n")) || ends == b"\n"
        })
    });
    if passes {
        return Ok(());
    }
    let spellings = pointers.join(" or ");
    let (what, keep) = match name {
        "CLAUDE.local.md" => (
            format!("The first line of {name} is not a pointer line to AGENTS.md ({spellings})"),
            "your private lines may follow that line".to_owned(),
        ),
        ".claude/CLAUDE.md" => (
            format!("{name} is not one pointer line to AGENTS.md ({spellings}, with at most one line end after it)"),
            "move any shared rules you keep into AGENTS.md first, and check each relative @ import path, because a path resolves from the folder of the file that holds it".to_owned(),
        ),
        _ => (
            format!("{name} is not one pointer line to AGENTS.md ({spellings}, with at most one line end after it)"),
            "move any shared rules you keep into AGENTS.md first".to_owned(),
        ),
    };
    Err(InstallError::new(
        format!("{what}."),
        format!("make {name} {end_state} ({keep}), or remove it"),
    ))
}

fn read(path: &Path, name: &str) -> Result<Option<Existing>, InstallError> {
    let Some(found) = plain_file(path, name)? else {
        return Ok(None);
    };
    let bytes = fs::read(path).map_err(|error| unreadable(name, &error))?;
    let text = String::from_utf8(bytes).map_err(|_| {
        InstallError::new(
            format!("{name} is not valid UTF-8 text."),
            format!("save {name} as UTF-8"),
        )
    })?;
    Ok(Some(Existing {
        text,
        permissions: found.permissions(),
    }))
}

fn line_text(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

fn is_end(line: &str) -> bool {
    let text = line_text(line);
    text.starts_with(END_MARK) && text.ends_with("-->")
}

fn place(name: &str, block: &str, existing: Option<&str>) -> Result<String, InstallError> {
    let Some(text) = existing.filter(|text| !text.is_empty()) else {
        return Ok(block.to_owned());
    };
    let refuse = |reason: String, next: &str| Err(InstallError::new(reason, next.into()));
    if text.starts_with('\u{feff}') {
        return refuse(
            format!(
                "{name} starts with a byte order mark, and the block at line 1 would push it into the text."
            ),
            &format!("save {name} as UTF-8 without a byte order mark"),
        );
    }
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let found = |is: fn(&str) -> bool| -> Vec<usize> {
        let marked = lines.iter().enumerate().filter(|(_, line)| is(line));
        marked.map(|(index, _)| index).collect()
    };
    let starts = found(|line| line_text(line) == START);
    let ends = found(is_end);
    let (start, end) = match (starts.as_slice(), ends.as_slice()) {
        ([], []) if lines.first().is_some_and(|line| line.contains(START_MARK)) => {
            return refuse(
                format!("{name} has other text on line 1 beside the start marker ({START})."),
                MARKER_REPAIR,
            );
        }
        ([], []) => return Ok(format!("{block}\n{text}")),
        ([start], [end]) => (*start, *end),
        ([_], []) | ([], [_]) => {
            return refuse(
                format!(
                    "{name} has a lone marker line: a start marker line ({START}) or an end marker line ({END_MARK} ... -->) without the other."
                ),
                MARKER_REPAIR,
            );
        }
        _ => {
            return refuse(
                format!(
                    "{name} has more than one start marker line ({START}) or end marker line ({END_MARK} ... -->), so install cannot tell which block is its own."
                ),
                MARKER_REPAIR,
            );
        }
    };
    if end < start {
        return refuse(
            format!("{name} has its end marker line before its start marker line."),
            MARKER_REPAIR,
        );
    }
    if start != 0 {
        return refuse(
            format!(
                "{name} has a marked block below line 1. Install does not move it, because the text in it can be your own work."
            ),
            MARKER_REPAIR,
        );
    }
    let body = lines.get(1..end).unwrap_or_default().concat();
    let marker = lines.get(end).map_or("", |line| line_text(line));
    if marker != end_marker(&body) {
        return refuse(
            format!(
                "{name} has a marked block at line 1, but the text between its markers does not match the digest in its end marker, so it can be your own work or it changed after the marker was written."
            ),
            MARKER_REPAIR,
        );
    }
    // A formatter wrapped or spaced the same words.
    if block.contains(marker) {
        return Ok(text.to_owned());
    }
    let rest = lines.get(end + 1..).unwrap_or_default().concat();
    if rest.is_empty() || rest.starts_with('\n') || rest.starts_with("\r\n") {
        Ok(format!("{block}{rest}"))
    } else {
        Ok(format!("{block}\n{rest}"))
    }
}

fn prepare(
    folder: &Path,
    name: &str,
    text: &str,
    mode: Option<fs::Permissions>,
) -> io::Result<PathBuf> {
    let name = name.rsplit('/').next().unwrap_or(name);
    let temp = folder.join(format!(
        ".{name}.hard-eng-{}-{}",
        std::process::id(),
        unique()
    ));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    if mode.is_some() {
        options.mode(0o600);
    }
    let written = options.open(&temp).and_then(|mut file| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        if let Some(mode) = mode {
            file.set_permissions(mode)?;
        }
        Ok(())
    });
    match written {
        Ok(()) => Ok(temp),
        Err(error) => {
            fs::remove_file(&temp).ok();
            Err(error)
        }
    }
}
