//! The aliases in the settings of Git, read by the program itself so that a hook call that reads an alias starts no
//! Git; and where a command moves the folder of the person's settings, whether nothing in it can write them before
//! Git reads them.

use super::options::{Argument, scan};
use super::shell::{Call, Word};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub(super) struct Kept {
    /// Every value that a name has in the files, in the order that Git reads them.
    pub(super) aliases: BTreeMap<String, Vec<String>>,
    pub(super) files: Vec<String>,
}

type Aliases = Arc<Kept>;

/// Files of the machine's settings that Git can read, besides the one below the folder where it is installed.
const SYSTEM_FILES: [&str; 4] = [
    "/etc/gitconfig",
    "/Library/Developer/CommandLineTools/usr/share/git-core/gitconfig",
    "/Applications/Xcode.app/Contents/Developer/usr/share/git-core/gitconfig",
    "/opt/homebrew/etc/gitconfig",
];

/// The most files that one reading follows, included ones too.
const MOST_FILES: usize = 64;

/// A folder that holds no settings, for a folder of the person's settings whose name the guard cannot know.
pub(super) const NO_SETTINGS: &str = "/dev/null";

/// The aliases that Git can run in `folder`, or outside any clone, with the variables of `home` in place of the hook's.
pub(super) fn of(
    folder: Option<&Path>,
    git_dir: Option<&str>,
    home: &[(String, String)],
) -> Option<Aliases> {
    type Asked = (Option<PathBuf>, Option<String>, Vec<(String, String)>);
    static KNOWN: OnceLock<Mutex<HashMap<Asked, Option<Aliases>>>> = OnceLock::new();
    let asked = (
        folder.map(Path::to_owned),
        git_dir.map(str::to_owned),
        home.to_vec(),
    );
    let known = KNOWN.get_or_init(Mutex::default);
    if let Some(found) = known.lock().ok()?.get(&asked) {
        return found.clone();
    }
    // A folder that the command makes first has no settings of its own yet.
    let here = folder.map_or_else(std::env::current_dir, |folder| Ok(folder.to_owned()));
    let here = here.ok()?;
    let existing = here.ancestors().find(|above| above.is_dir())?;
    let program = crate::git::trusted_git(existing).ok()?;
    let found = read(&program, folder, git_dir, home)
        .or_else(|| asked_git(&program, folder.unwrap_or(Path::new("/")), git_dir, home))
        .map(Arc::new);
    known.lock().ok()?.insert(asked, found.clone());
    found
}

/// The files that gave the aliases of `folder`, or could.
pub(super) fn files_of(folder: &Path, home: &[(String, String)]) -> Vec<String> {
    of(Some(folder), None, home).map_or_else(Vec::new, |kept| kept.files.clone())
}

/// Each file of settings that Git can read, read with the parser of gitoxide. Every definition of a name counts, and
/// each included file whatever its condition: the guard judges all that an alias can run. `None` when a file cannot
/// be read that way, so that Git itself is asked.
fn read(
    program: &Path,
    folder: Option<&Path>,
    git_dir: Option<&str>,
    home: &[(String, String)],
) -> Option<Kept> {
    let here = folder.unwrap_or(Path::new("/"));
    let variable = |name: &str| -> Option<PathBuf> {
        let given = home.iter().rev().find(|(own, _)| own == name);
        let value = given.map_or_else(|| std::env::var_os(name), |(_, value)| Some(value.into()));
        value
            .filter(|value| !value.is_empty())
            .map(|value| here.join(value))
    };
    // The folders where Git is installed, as named and with its links followed.
    let installed = [
        program.to_owned(),
        program.canonicalize().unwrap_or_default(),
    ];
    let prefixes: Vec<PathBuf> = installed
        .iter()
        .filter_map(|program| Some(program.parent()?.parent()?.to_owned()))
        .collect();
    let mut files = Vec::new();
    if std::env::var_os("GIT_CONFIG_NOSYSTEM").is_none() {
        match variable("GIT_CONFIG_SYSTEM") {
            Some(file) => files.push(file),
            None => {
                files.extend(SYSTEM_FILES.iter().map(PathBuf::from));
                files.extend(prefixes.iter().map(|prefix| prefix.join("etc/gitconfig")));
            }
        }
    }
    match variable("GIT_CONFIG_GLOBAL") {
        Some(file) => files.push(file),
        None => {
            let own = variable("HOME");
            let config =
                variable("XDG_CONFIG_HOME").or_else(|| own.as_ref().map(|own| own.join(".config")));
            files.extend(config.map(|config| config.join("git/config")));
            files.extend(own.map(|own| own.join(".gitconfig")));
        }
    }
    if let Some(folder) = folder {
        files.extend(clone_files(folder, git_dir));
    }
    let mut kept = Kept {
        aliases: BTreeMap::new(),
        files: Vec::new(),
    };
    let mut waiting: Vec<PathBuf> = files.into_iter().rev().collect();
    while let Some(file) = waiting.pop() {
        if kept.files.len() >= MOST_FILES {
            return None;
        }
        kept.files.push(file.to_str()?.to_owned());
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        let meta = gix_config::file::Metadata::from(gix_config::Source::Local);
        let parsed =
            gix_config::File::from_bytes_no_includes(&bytes, meta, Default::default()).ok()?;
        let text = |value: Vec<u8>| String::from_utf8(value).ok();
        for section in parsed.sections_by_name("alias").into_iter().flatten() {
            // Git runs `alias.<sub>.<name>` for `git <sub>.<name>`; capitals count as one, as the guard reads names.
            let sub = section
                .header()
                .subsection_name()
                .map(|sub| text(sub.to_vec()));
            let sub = match sub {
                Some(Some(sub)) => format!("{}.", sub.to_ascii_lowercase()),
                Some(None) => super::shell::RUN_TIME.to_string(),
                None => String::new(),
            };
            for name in section.value_names() {
                let values = section.values(&name);
                let name = format!("{sub}{}", name.to_ascii_lowercase());
                for value in values {
                    // A value that is no text is refused by name as one the guard cannot read.
                    let value =
                        text(value.into()).unwrap_or_else(|| super::shell::RUN_TIME.to_string());
                    kept.aliases.entry(name.clone()).or_default().push(value);
                }
            }
        }
        let below = file.parent().unwrap_or(Path::new("/")).to_owned();
        let mut included = Vec::new();
        for section in parsed.sections() {
            let name = section.header().name().to_ascii_lowercase();
            if name != b"include" && name != b"includeif" {
                continue;
            }
            for value in section.values("path") {
                let value = text(value.into())?;
                if let Some(rest) = value.strip_prefix("%(prefix)/") {
                    included.extend(prefixes.iter().map(|prefix| prefix.join(rest)));
                    continue;
                }
                included.push(match value.strip_prefix("~/") {
                    Some(rest) => variable("HOME")?.join(rest),
                    None if value.starts_with(['~', '%']) => return None,
                    None => below.join(value),
                });
            }
        }
        waiting.extend(included.into_iter().rev());
    }
    Some(kept)
}

/// The files of the clone's settings in `folder`: those of the clone found upward, and of each clone further up too.
fn clone_files(folder: &Path, git_dir: Option<&str>) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut add = |dir: &Path| {
        let common = std::fs::read_to_string(dir.join("commondir"));
        files.extend(
            common
                .ok()
                .map(|common| dir.join(common.trim()).join("config")),
        );
        files.push(dir.join("config"));
        files.push(dir.join("config.worktree"));
    };
    if let Some(dir) = git_dir {
        add(&folder.join(dir));
        return files;
    }
    // Git finds its clone from the real folder, past links.
    let real = real_folder(folder);
    let starts = std::iter::once(folder).chain(real.as_deref().filter(|real| *real != folder));
    for above in starts.flat_map(Path::ancestors) {
        let mark = above.join(".git");
        if mark.is_dir() {
            add(&mark);
        } else if above.join("HEAD").is_file() && above.join("objects").is_dir() {
            // A bare repository is its own Git folder.
            add(above);
        } else if let Ok(text) = std::fs::read_to_string(&mark)
            && let Some(dir) = text.trim().strip_prefix("gitdir:")
        {
            add(&above.join(dir.trim()));
        }
    }
    files
}

/// The folder with each link resolved, as far as it exists, and the rest of its name after that.
fn real_folder(folder: &Path) -> Option<PathBuf> {
    folder.ancestors().find_map(|above| {
        let rest = folder.strip_prefix(above).ok()?;
        std::fs::canonicalize(above)
            .ok()
            .map(|real| real.join(rest))
    })
}

/// The aliases as Git itself lists them, with the files that they come from.
fn asked_git(
    program: &Path,
    folder: &Path,
    git_dir: Option<&str>,
    home: &[(String, String)],
) -> Option<Kept> {
    let dir = git_dir.map(|dir| format!("--git-dir={dir}"));
    let mut args: Vec<&str> = dir.iter().map(String::as_str).collect();
    args.extend(["config", "-z", "--list", "--show-origin"]);
    let bytes = super::installed::output_in(program, folder, &args, home)?;
    let text = String::from_utf8(bytes).ok()?;
    let mut kept = Kept {
        aliases: BTreeMap::new(),
        files: Vec::new(),
    };
    let mut parts = text.split('\0');
    while let (Some(origin), Some(entry)) = (parts.next(), parts.next()) {
        let (key, value) = entry.split_once('\n').unwrap_or((entry, ""));
        kept.files
            .extend(origin.strip_prefix("file:").map(str::to_owned));
        if let Some(name) = key.strip_prefix("alias.") {
            kept.aliases
                .entry(name.to_ascii_lowercase())
                .or_default()
                .push(value.to_owned());
        }
    }
    Some(kept)
}

/// Where Git reads the person's settings for one git call that moves them.
#[derive(Default)]
pub(super) struct Home {
    /// The settings that Git is given to read its aliases as that call does, by name.
    pub(super) lookup: Vec<(String, String)>,
    /// The assignments again, for each git that an alias of that call starts.
    pub(super) moved: String,
    /// Whether a moved folder has a name that the guard cannot know: only the settings of the clone count then.
    pub(super) unknown: bool,
    /// Whether the command gives Git other folders to find its commands.
    pub(super) path_moved: bool,
}

/// The folders of the person's settings that the assignments in front of a git command name, when they move no other
/// settings. `None` when they move settings that the guard cannot read.
/// `here` is the folder where Git starts, when it is known: a relative folder is read from there.
pub(super) fn settings_home(assignments: &[Word], here: Option<&Path>) -> Option<Home> {
    let mut home = Home::default();
    for assignment in assignments
        .iter()
        .filter(|one| super::git::moves_settings(one))
    {
        let (name, value) = assignment.text.split_once('=')?;
        if !["HOME", "XDG_CONFIG_HOME"].contains(&name) {
            return None;
        }
        home.moved.push_str(&assignment.source);
        home.moved.push(' ');
        let source = assignment
            .source
            .split_once('=')
            .map_or("", |(_, source)| source);
        let is_empty_folder = ["$(mktemp -d)", "\"$(mktemp -d)\""].contains(&source);
        let folder = (assignment.is_known() && !value.is_empty() && !value.starts_with('~'))
            .then_some(Path::new(value))
            .and_then(|folder| {
                if folder.is_absolute() {
                    Some(folder.to_owned())
                } else {
                    here.map(|here| here.join(folder))
                }
            });
        if let Some(folder) = folder.as_deref().and_then(Path::to_str) {
            home.lookup.push((name.to_owned(), folder.to_owned()));
        } else {
            home.lookup.push((name.to_owned(), NO_SETTINGS.to_owned()));
            home.unknown |= !is_empty_folder;
        }
    }
    if home.unknown {
        // A folder of an unknown name can hold any settings of the person, and those come before the machine's.
        let empty = NO_SETTINGS.to_owned();
        home.lookup
            .retain(|(name, _)| !["HOME", "XDG_CONFIG_HOME"].contains(&name.as_str()));
        home.lookup.push(("HOME".to_owned(), empty.clone()));
        home.lookup.push(("XDG_CONFIG_HOME".to_owned(), empty));
        home.lookup
            .push(("GIT_CONFIG_SYSTEM".to_owned(), "/dev/null".to_owned()));
        home.lookup
            .push(("GIT_CONFIG_GLOBAL".to_owned(), "/dev/null".to_owned()));
    }
    Some(home)
}

/// Whether a path can name a file of Git's settings, or one that they include.
pub(super) fn names_settings(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    name.ends_with("gitconfig")
        || ["config", "config.worktree"].contains(&name)
            && (path.contains(".git") || path.contains("git/"))
}

/// Gives each git call of the reading the folders of Git's commands that the command exports, and the folders of
/// settings too where `alone` holds and the command exports each of them once at its start. Whether it did so.
pub(super) fn carry(reading: &mut super::shell::Reading, text: &str, alone: bool) -> bool {
    let is_path = |word: &&Word| {
        ["PATH=", "GIT_EXEC_PATH="]
            .iter()
            .any(|name| word.text.starts_with(name))
    };
    let mut given: Vec<Word> = reading.kept.iter().filter(is_path).cloned().collect();
    let exported: Vec<&Word> = reading
        .kept
        .iter()
        .filter(|kept| super::git::moves_settings(kept))
        .collect();
    let named: usize = exported
        .iter()
        .map(|word| word.text.matches("HOME").count())
        .sum();
    let owned: Vec<Word> = exported.iter().map(|word| (*word).clone()).collect();
    let names: std::collections::BTreeSet<&str> = exported
        .iter()
        .filter_map(|word| word.text.split_once('=').map(|(name, _)| name))
        .collect();
    let carried = alone
        && !exported.is_empty()
        && names.len() == exported.len()
        && text.trim_start().starts_with("export ")
        && text.matches("HOME").count() == named
        && settings_home(&owned, None).is_some_and(|home| !home.unknown);
    if carried {
        given.extend(owned);
    }
    let is_git = |call: &&mut Call| {
        call.words
            .first()
            .is_some_and(|first| super::program(&first.text) == "git")
    };
    for call in reading.calls.iter_mut().filter(is_git) {
        call.assignments.splice(0..0, given.iter().cloned());
    }
    carried
}

/// What the rest of a command can do to the settings that a git call in it reads.
pub(super) struct Beside {
    /// Nothing else in the command can write a file before or while Git reads its settings.
    pub(super) alone: bool,
    /// A program or a redirect in the command writes a file that names Git's settings.
    pub(super) written: bool,
    /// The files that the redirects of the command write.
    pub(super) targets: Vec<Word>,
    /// Each program beside the git calls only reads, and no shell text of its own runs. Found only for a command whose
    /// git call uses an alias.
    pub(super) others_read: std::cell::OnceCell<bool>,
    pub(super) command: std::rc::Rc<str>,
}

impl Beside {
    pub(super) fn of(command: &str) -> Self {
        let targets = super::shell::read(command).map_or_else(
            |_| vec![Word::plain(&super::shell::RUN_TIME.to_string())],
            |reading| {
                reading
                    .writes
                    .iter()
                    .filter_map(|write| write.words.get(1).cloned())
                    .collect()
            },
        );
        Self {
            alone: command.contains("HOME=") && reads_only(command),
            written: writes_settings(command),
            targets,
            others_read: std::cell::OnceCell::new(),
            command: command.into(),
        }
    }

    /// Whether the git call of the alias is the only git call of the command, beside nothing but `cd` and plain
    /// readers.
    pub(super) fn others_read(&self) -> bool {
        *self.others_read.get_or_init(|| {
            super::shell::read(&self.command).is_ok_and(|reading| alone(&self.command, &reading))
        })
    }

    /// Whether a redirect of the command can write a file that the aliases of `folder` come from, or one in a folder
    /// of settings that the git call moves.
    /// `git_folder` is where the git call runs, after its `-C`.
    pub(super) fn writes_read(
        &self,
        (folder, git_folder): (Option<&Path>, Option<&Path>),
        home: &Home,
    ) -> bool {
        let (Some(folder), Some(git_folder)) = (folder, git_folder) else {
            return !self.targets.is_empty();
        };
        let read: Vec<PathBuf> = files_of(git_folder, &home.lookup)
            .iter()
            .map(|file| real(Path::new(file)))
            .collect();
        let moved: Vec<PathBuf> = home
            .lookup
            .iter()
            .filter(|_| !home.moved.is_empty())
            .map(|(_, moved)| real(&folder.join(moved)))
            .collect();
        self.targets.iter().any(|target| {
            // Only the known end of the name is compared, with a file of the same name that was read.
            let end = target.text.rsplit('/').next().unwrap_or_default();
            let same_end = read.iter().any(|file| {
                file.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| could_be(end, name))
            });
            // A relative name can be written from another folder than the one git runs in.
            if !target.is_known() || same_end && !target.text.starts_with('/') {
                return same_end;
            }
            let path = real(&folder.join(&target.text));
            read.contains(&path) || moved.iter().any(|moved| path.starts_with(moved))
        })
    }
}

/// Whether a name with parts that the shell fills in can be `name`.
fn could_be(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split(super::shell::RUN_TIME);
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        return rest.is_empty();
    };
    for part in middle {
        match rest.find(part) {
            Some(_) => rest = rest.split_once(part).map_or("", |(_, after)| after),
            None => return false,
        }
    }
    rest.ends_with(last)
}

/// The path as the disk finds it: `..` taken back, and each link of the part that exists followed.
fn real(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                plain.pop();
            }
            std::path::Component::CurDir => {}
            part => plain.push(part),
        }
    }
    let mut rest = Vec::new();
    let mut found = plain.as_path();
    loop {
        if let Ok(real) = found.canonicalize() {
            return rest.iter().rev().fold(real, |path, part| path.join(part));
        }
        let (Some(above), Some(name)) = (found.parent(), found.file_name()) else {
            return plain;
        };
        rest.push(name.to_owned());
        found = above;
    }
}

/// Whether a program or a redirect in the command can write a file of Git's settings.
fn writes_settings(command: &str) -> bool {
    let Ok(reading) = super::shell::read(command) else {
        return false;
    };
    let names = |word: &Word| {
        word.text.contains('/') && names_settings(&word.text) || word.text.ends_with("gitconfig")
    };
    let written = reading
        .writes
        .iter()
        .any(|write| write.words.get(1).is_some_and(names));
    written
        || reading.calls.iter().any(|call| {
            call.words.split_first().is_some_and(|(first, words)| {
                let program = super::program(&first.text);
                let reads = || {
                    super::READERS.contains(&program) || program == "git" && only_reads_files(words)
                };
                words.iter().any(names) && !reads()
            })
        })
}

/// Whether no part of the command can write a file before or while Git reads its settings: each other call only reads,
/// and a redirect writes only to /dev/null.
fn reads_only(command: &str) -> bool {
    if command.contains("<>") {
        return false;
    }
    let Ok(reading) = super::shell::read(command) else {
        return false;
    };
    let calls: Vec<Call> = reading
        .calls
        .iter()
        .map(|call| {
            let mut call = call.clone();
            super::unwrap(&mut call, &mut Vec::new());
            call
        })
        .collect();
    let reads = |call: &&Call| {
        let Some((first, words)) = call.words.split_first() else {
            return true;
        };
        let writes_with = |flags: &[&str]| {
            words
                .iter()
                .any(|word| flags.iter().any(|flag| word.text.starts_with(flag)))
        };
        match super::program(&first.text) {
            "git" => only_reads_files(words),
            "less" => !writes_with(&["-o", "-O", "--log"]),
            "sort" => !writes_with(&["-o", "--output"]),
            name => super::READERS.contains(&name),
        }
    };
    // A file of settings that the command writes could hold an alias before Git reads it.
    let to_other_file = |write: &Call| {
        write
            .words
            .get(1)
            .is_some_and(|target| target.is_known() && !names_settings(&target.text))
    };
    let mut others = calls.iter().filter(|call| !reads(call));
    let writes_none = others.next().is_none_or(|call| {
        call.words
            .first()
            .is_some_and(|first| super::program(&first.text) == "git")
            && others.next().is_none()
    });
    writes_none && reading.writes.iter().all(to_other_file)
}

/// Whether one git call with an alias is the only program of the command that can change a file before Git reads its
/// settings: beside it stand only `git config`, moves of the folder, `export`, `echo`, `mktemp` and readers that start
/// no program, with no text that runs.
pub(super) fn alone(command: &str, reading: &super::shell::Reading) -> bool {
    // A read and write redirect writes a file too, a work tree moves where Git reads, and xargs adds words at run time.
    if ["<>", "GIT_WORK_TREE", "xargs"]
        .iter()
        .any(|part| command.contains(part))
    {
        return false;
    }
    // The shell picks the file of a name with a pattern as it runs.
    let patterned = |write: &Call| {
        write
            .words
            .get(1)
            .is_some_and(|target| target.source.contains(['*', '?', '[', '{']))
    };
    if reading.writes.iter().any(patterned) {
        return false;
    }
    let moved = command.contains("PATH") || command.contains("env");
    let mut gits = 0;
    let all = reading.calls.iter().all(|call| {
        let mut call = call.clone();
        let mut texts = Vec::new();
        super::unwrap(&mut call, &mut texts);
        let quiet =
            texts.is_empty() && call.words.iter().chain(&call.assignments).all(runs_nothing);
        let Some((first, words)) = call.words.split_first() else {
            return quiet;
        };
        let plain = call.assignments.is_empty();
        quiet
            && match super::program(&first.text) {
                "git" if super::git::alias_used_in(words, moved).is_some() => {
                    gits += 1;
                    true
                }
                // A setting that names a program runs only in a later git, after the alias is read.
                "git" => {
                    let at = scan(words, super::git::GLOBAL, true).1;
                    // Git takes a shortened long option, and short options run together.
                    let edits = |word: &Word| {
                        let text = &*word.text;
                        text == "edit"
                            || text.len() > 3 && "--edit".starts_with(text)
                            || !text.starts_with("--")
                                && text.starts_with('-')
                                && text.contains('e')
                    };
                    words.get(at).is_some_and(|name| name.text == "config")
                        && !words.get(at..).unwrap_or_default().iter().any(edits)
                }
                "export" => words.iter().all(|word| {
                    super::is_assignment(&format!("{}=", word.text.trim_end_matches('=')))
                        || super::is_assignment(&word.text)
                }),
                "printf" => {
                    plain
                        && words
                            .first()
                            .is_none_or(|word| !word.text.starts_with("-v"))
                }
                "cd" | "pushd" | "popd" | "echo" | "mktemp" | "head" | "tail" | "grep" | "wc"
                | "cat" | "cut" | "tr" => plain,
                _ => false,
            }
    });
    all && gits == 1
}

/// Whether a name that is no alias yet, which the words of `carrier` start, stays none: nothing in the command writes a
/// file or gives Git settings, and the carrier starts that git call once, in this folder, and nothing else.
pub(super) fn launched_alone(
    command: &str,
    reading: &super::shell::Reading,
    carrier: &Call,
) -> bool {
    let to_null = |write: &Call| {
        write
            .words
            .get(1)
            .is_some_and(|target| target.text == "/dev/null")
    };
    let starts = |word: &&Word| matches!(&*word.text, "-exec" | "-execdir" | "-ok" | "-okdir");
    let writes = |word: &Word| {
        matches!(&*word.text, "-execdir" | "-okdir" | "-delete")
            || ["-fprint", "-fls"]
                .iter()
                .any(|flag| word.text.starts_with(flag))
    };
    if ["GIT_", "HOME", "XDG_", "<>"]
        .iter()
        .any(|name| command.contains(name))
        || !reading.writes.iter().all(to_null)
        || carrier.words.iter().filter(starts).count() > 1
        || carrier.words.iter().any(writes)
    {
        return false;
    }
    reading.calls.iter().all(|call| {
        let carries = std::ptr::eq(carrier, call);
        let mut call = call.clone();
        let mut texts = Vec::new();
        super::unwrap(&mut call, &mut texts);
        let Some((first, words)) = call.words.split_first() else {
            return texts.is_empty();
        };
        let with = |flags: &[&str]| {
            words
                .iter()
                .any(|word| flags.iter().any(|flag| word.text.starts_with(flag)))
        };
        texts.is_empty()
            && match super::program(&first.text) {
                _ if carries => true,
                "git" => only_reads_files(words),
                "sort" => !with(&["-o", "--output", "--compress"]),
                "less" => !with(&["-o", "-O", "--log"]),
                "uniq" => {
                    words
                        .iter()
                        .filter(|word| !word.text.starts_with('-'))
                        .count()
                        < 2
                }
                "mkdir" | "ls" | "find" => true,
                name => super::record::only_reads(name),
            }
    })
}

/// Whether the shell runs no program to fill in a word: plain variables and `$(mktemp -d)` alone.
fn runs_nothing(word: &Word) -> bool {
    let source = &word.source;
    let runs = ["`", "${", "$[", "$((", "<(", ">("]
        .iter()
        .any(|part| source.contains(part));
    !runs
        && source.match_indices("$(").all(|(at, _)| {
            let rest = source.get(at..).unwrap_or_default();
            rest.starts_with("$(mktemp -d)") || rest.starts_with("$(mktemp)")
        })
}

/// Whether a git command can write no settings file: a command of Git itself that writes none, with no setting given.
pub(super) fn only_reads_files(words: &[Word]) -> bool {
    let (options, at) = scan(words, super::git::GLOBAL, true);
    let given = options
        .iter()
        .any(|option| matches!(option, Argument::Value(name, _) if matches!(&**name, "-c" | "--config-env")));
    let rest = words.get(at + 1..).unwrap_or_default();
    // These write a file, or start a program, only through an option.
    let writes = rest.iter().any(|word| {
        [
            "-o",
            "-O",
            "--output",
            "--open-files-in-pager",
            "--ext-diff",
            "--textconv",
        ]
        .iter()
        .any(|flag| word.text.starts_with(flag))
    });
    !given
        && !writes
        && words
            .get(at)
            .is_some_and(|name| name.is_known() && READ_ONLY.contains(&name.text.as_str()))
}

/// Commands of Git that write no file of the work tree or of the settings.
const READ_ONLY: [&str; 22] = [
    "log",
    "show",
    "status",
    "diff",
    "rev-parse",
    "ls-files",
    "ls-tree",
    "blame",
    "describe",
    "shortlog",
    "cat-file",
    "rev-list",
    "grep",
    "show-ref",
    "for-each-ref",
    "reflog",
    "merge-base",
    "name-rev",
    "diff-tree",
    "count-objects",
    "version",
    "var",
];

/// The folder that a git call with these options runs in and reads its settings from, when plain words name each `-C`
/// and no other repository or work tree is named.
pub(super) fn call_folder(options: &[Argument], folder: Option<&Path>) -> Option<PathBuf> {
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
    Some(here)
}

/// The folder where Git starts a shell alias: the top of the work tree around its folder. Nothing when the command's
/// own folder stays: a folder that a variable names, or another repository.
pub(super) fn shell_start(options: &[Argument], folder: Option<&Path>) -> Option<PathBuf> {
    let mut here = folder?.to_owned();
    for option in options {
        match option {
            Argument::Value(name, value) if &**name == "-C" && value.is_known() => {
                here.push(&value.text);
            }
            Argument::Value(name, _) if matches!(&**name, "-C" | "--git-dir") => return None,
            _ => {}
        }
    }
    let here = real_folder(&here).unwrap_or(here);
    // A bare repository or a Git folder found first has no work tree above it that Git uses.
    let is_git_folder =
        |above: &Path| above.join("HEAD").is_file() && above.join("objects").is_dir();
    let top = here
        .ancestors()
        .find(|above| above.join(".git").exists() || is_git_folder(above));
    top.filter(|top| !is_git_folder(top)).map(Path::to_owned)
}
