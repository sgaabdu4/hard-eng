use crate::git::shown;
use crate::work::unique;
use std::fmt;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::Path;

pub const START: &str = "<!-- hard-eng:start -->";
pub const END: &str = "<!-- hard-eng:end -->";
const BODY: &str = include_str!("../text/block.md");
const OVERRIDE_BODY: &str =
    "Read and follow [shared instructions](AGENTS.md) before repository work.\n";
const CLAUDE_POINTERS: [(&str, &str); 3] = [
    ("CLAUDE.md", "@AGENTS.md"),
    (".claude/CLAUDE.md", "@../AGENTS.md"),
    ("CLAUDE.local.md", "@AGENTS.md"),
];

pub fn marked_block() -> String {
    format!("{START}\n{BODY}{END}\n")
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
    pub written: Vec<&'static str>,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.written.is_empty() {
            write!(f, "hard-eng install: unchanged")
        } else {
            write!(f, "hard-eng install: wrote {}", self.written.join(", "))
        }
    }
}

struct Change {
    name: &'static str,
    old: Option<Existing>,
    new: String,
}

pub fn install(root: &Path, command: &str) -> Result<Outcome, InstallError> {
    if !fs::metadata(root).is_ok_and(|found| found.is_dir()) {
        return Err(InstallError::new(
            format!("{} is not a folder.", shown(root)),
            "run `hard-eng install` in the project's root folder, or pass that folder with `hard-eng install --root <dir>`."
                .into(),
        ));
    }
    apply(root).map_err(|error| InstallError {
        next: format!("{}, then run `{command}` again.", error.next),
        ..error
    })
}

fn apply(root: &Path) -> Result<Outcome, InstallError> {
    for (name, pointer) in CLAUDE_POINTERS {
        claude_pointer(root, name, pointer)?;
    }
    let mut changes = Vec::new();
    let agents = read(root, "AGENTS.md")?;
    let new = place(
        "AGENTS.md",
        &marked_block(),
        agents.as_ref().map(|old| old.text.as_str()),
    )?;
    changes.push(Change {
        name: "AGENTS.md",
        old: agents,
        new,
    });
    if let Some(old) = read(root, "AGENTS.override.md")? {
        let block = format!("{START}\n{OVERRIDE_BODY}{END}\n");
        let new = place("AGENTS.override.md", &block, Some(&old.text))?;
        changes.push(Change {
            name: "AGENTS.override.md",
            old: Some(old),
            new,
        });
    }
    let mut written = Vec::new();
    for change in changes {
        if change.old.as_ref().map(|old| old.text.as_str()) != Some(change.new.as_str()) {
            let mode = change.old.map(|old| old.permissions);
            write_whole(root, change.name, &change.new, mode).map_err(|error| {
                InstallError::new(
                    format!("cannot write {}: {error}.", change.name),
                    "make the folder writable".into(),
                )
            })?;
            written.push(change.name);
        }
    }
    Ok(Outcome { written })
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

fn plain_file(root: &Path, name: &str) -> Result<Option<fs::Metadata>, InstallError> {
    let found = match fs::symlink_metadata(root.join(name)) {
        Ok(found) => found,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unreadable(name, &error)),
    };
    if found.file_type().is_symlink() {
        return Err(InstallError::new(
            format!("{name} is a symbolic link, and install never reads or writes through a link."),
            "replace the link with a plain file that holds the text".into(),
        ));
    }
    if !found.is_file() {
        return Err(InstallError::new(
            format!("{name} is not a plain file."),
            "move it away or replace it with a plain file".into(),
        ));
    }
    Ok(Some(found))
}

fn claude_pointer(root: &Path, name: &str, pointer: &str) -> Result<(), InstallError> {
    if plain_file(root, name)?.is_none() {
        return Ok(());
    }
    let bytes = fs::read(root.join(name)).map_err(|error| unreadable(name, &error))?;
    if bytes.trim_ascii() == pointer.as_bytes() {
        return Ok(());
    }
    Err(InstallError::new(
        format!(
            "{name} holds other text than the one line {pointer}, so Claude Code reads it in place of AGENTS.md."
        ),
        format!(
            "move its rules into AGENTS.md, leave only the line {pointer} in {name} or remove it"
        ),
    ))
}

fn read(root: &Path, name: &str) -> Result<Option<Existing>, InstallError> {
    let Some(found) = plain_file(root, name)? else {
        return Ok(None);
    };
    let bytes = fs::read(root.join(name)).map_err(|error| unreadable(name, &error))?;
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

fn place(name: &str, block: &str, existing: Option<&str>) -> Result<String, InstallError> {
    let Some(text) = existing.filter(|text| !text.is_empty()) else {
        return Ok(block.to_owned());
    };
    let refuse = |reason: String, next: String| Err(InstallError::new(reason, next));
    let starts = text.matches(START).count();
    let ends = text.matches(END).count();
    if starts == 0 && ends == 0 {
        return Ok(format!("{block}\n{text}"));
    }
    if starts > 1 || ends > 1 {
        return refuse(
            format!(
                "{name} has more than one start marker ({START}) or end marker ({END}), so install cannot tell which block is its own."
            ),
            "keep one marked block at line 1, remove the other marker lines".into(),
        );
    }
    if starts != ends {
        let (has, lacks) = if starts == 1 {
            (START, END)
        } else {
            (END, START)
        };
        return refuse(
            format!("{name} has the marker {has} and no marker {lacks}."),
            "put the block between one start and one end marker at line 1, or remove the lone marker".into(),
        );
    }
    let backwards = || {
        refuse(
            format!("{name} has the end marker ({END}) before the start marker ({START})."),
            "put the block between the start and the end marker at line 1".into(),
        )
    };
    if text.find(END) < text.find(START) {
        return backwards();
    }
    let Some(inside) = text.strip_prefix(START) else {
        return refuse(
            format!(
                "{name} has its marked block below line 1. Install does not move it, because the text in it can be your own work."
            ),
            "move the marked block to line 1, or remove it".into(),
        );
    };
    let Some(inside) = inside.strip_prefix('\n') else {
        return refuse(
            format!("{name} has other text on the line of the start marker ({START})."),
            "put the start marker on its own line".into(),
        );
    };
    let Some((body, rest)) = inside.split_once(END) else {
        return backwards();
    };
    let lone = body.is_empty() || body.ends_with('\n');
    let rest = match rest.strip_prefix('\n') {
        Some(rest) if lone => rest,
        None if lone && rest.is_empty() => rest,
        _ => {
            return refuse(
                format!("{name} has other text on the line of the end marker ({END})."),
                "put the end marker on its own line".into(),
            );
        }
    };
    Ok(format!("{block}{rest}"))
}

fn write_whole(
    root: &Path,
    name: &str,
    text: &str,
    mode: Option<fs::Permissions>,
) -> io::Result<()> {
    let temp = root.join(format!(
        ".{name}.hard-eng-{}-{}",
        std::process::id(),
        unique()
    ));
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            if let Some(mode) = mode {
                file.set_permissions(mode)?;
            }
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temp, root.join(name)));
    if written.is_err() {
        fs::remove_file(&temp).ok();
    }
    written
}
