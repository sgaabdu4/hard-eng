//! Copies of the unsaved files, made before a Git command that can throw them away.
use crate::{booking, clean_store, git, tools};
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime};

pub(crate) const FOLDER: &str = "unsaved";
/// The end of the name of a copy of keys and data that Git does not ignore. It is kept a day.
pub(crate) const SECRET: &str = "-secret";
const FILES: usize = 2000;
const BYTES: u64 = 100_000_000;
const TIME: Duration = Duration::from_secs(1);

/// What is left of the bounds of one command.
struct Left {
    files: usize,
    bytes: u64,
    time: Duration,
    began: Instant,
}

/// Keeps the unsaved files of the repository of each folder, and says where.
pub(crate) fn keep(folders: &[PathBuf]) -> Option<String> {
    let mut left = Left {
        files: FILES,
        bytes: BYTES,
        time: TIME,
        began: Instant::now(),
    };
    let top = |folder: &PathBuf| git::repository(folder).ok();
    let tops: BTreeSet<PathBuf> = folders.iter().filter_map(top).collect();
    let lines: Vec<String> = tops.iter().filter_map(|top| copy(top, &mut left)).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Whether a file that Git does not know is named like a key, a password file or a database.
fn is_secret(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default();
    let name = name.as_encoded_bytes().to_ascii_lowercase();
    let end = path.extension().unwrap_or_default();
    let end = end.as_encoded_bytes().to_ascii_lowercase();
    // Samples, a sealed `.env.vault`, and code that reads the settings hold no value.
    let no_value = [
        "example", "sample", "template", "dist", "vault", "schema", "ts", "tsx", "js", "jsx",
        "mjs", "cjs", "py", "rb", "go", "rs", "dart", "swift", "kt",
    ];
    let is_env = (name.starts_with(b".env.") || name.ends_with(b".env"))
        && !no_value.iter().any(|one| end == one.as_bytes());
    let names = [
        b".envrc".as_slice(),
        b".netrc",
        b".npmrc",
        b".pypirc",
        b"credentials.json",
        b"id_dsa",
        b"id_ecdsa",
        b"id_ed25519",
        b"id_rsa",
    ];
    let ends = [
        b"db".as_slice(),
        b"dump",
        b"jks",
        b"key",
        b"keystore",
        b"p12",
        b"p8",
        b"pem",
        b"pfx",
        b"tfstate",
        b"tfvars",
    ];
    let packed = [
        b".sql.gz".as_slice(),
        b".sql.bz2",
        b".sql.xz",
        b".sql.zip",
        b".sql.zst",
    ];
    is_env
        || names.contains(&name.as_slice())
        || ends.contains(&end.as_slice())
        || end.starts_with(b"sqlite")
        || name.starts_with(b"service-account") && end == b"json"
        || packed.iter().any(|one| name.ends_with(one))
}

/// The files that Git lists: the changed ones before those that it does not know, the smallest
/// first. A file that Git does not know and that is named like a key is marked.
fn unsaved(top: &Path) -> Result<Vec<(bool, u64, PathBuf)>, String> {
    let mut status = git::plain_command(top).map_err(|why| why.0)?;
    status.args(["status", "--porcelain=v1", "-z", "--no-renames"]);
    status.arg("--untracked-files=all");
    let out = booking::hurried(2 * TIME, || booking::output(&mut status, Stdio::null()));
    let out = out.map_err(|why| booking::stopped_by_limit(&why).unwrap_or(why.to_string()))?;
    if !out.status.success() {
        return Err(git::escaped(&out.stderr));
    }
    let own = tools::data_dir_from_env().ok();
    let own = own.and_then(|data| fs::canonicalize(data).ok());
    let mut files = Vec::new();
    for record in out.stdout.split(|byte| *byte == 0) {
        let Some(name) = record.get(3..) else {
            continue;
        };
        let name = PathBuf::from(OsStr::from_bytes(name));
        let from = top.join(&name);
        // Behind a link in place of a folder is no file of this tree.
        let is_folder = |at: &Path| at.symlink_metadata().is_ok_and(|found| found.is_dir());
        let is_inside = |folder: &Path| {
            folder
                .ancestors()
                .take_while(|at| *at != top)
                .all(is_folder)
        };
        if let Ok(found) = fs::symlink_metadata(&from)
            && (!found.is_dir() || record.ends_with(b"/"))
            // Another working tree of the clone. Only `git clean -ffd` takes it.
            && !from.join(".git").is_file()
            && from.parent().is_some_and(is_inside)
            && !own.as_ref().is_some_and(|own| from.starts_with(own))
        {
            files.push((record.starts_with(b"??"), found.len(), name));
        }
    }
    files.sort();
    Ok(files
        .into_iter()
        .map(|(untracked, size, name)| (untracked && is_secret(&name), size, name))
        .collect())
}

/// The line on the copy of one repository, or none when there was nothing to keep.
fn copy(top: &Path, left: &mut Left) -> Option<String> {
    let failed = |why: String| {
        format!(
            "The unsaved files were not copied: {why}. The command was not stopped. Before the next one run git stash push -u -- <paths>."
        )
    };
    if left.began.elapsed() > 2 * TIME {
        return Some(failed("the time for it was over".into()));
    }
    let files = match unsaved(top) {
        Ok(files) => files,
        Err(why) => return Some(failed(why)),
    };
    if files.is_empty() {
        return None;
    }
    let data = match tools::data_dir_from_env() {
        Ok(data) => data,
        Err(why) => return Some(failed(why.to_string())),
    };
    // In a data folder below a repository no copy is added to a commit, and `git clean` keeps it.
    let hidden = own_folder(&data.join(FOLDER))
        .and_then(|()| fs::write(data.join(FOLDER).join(".gitignore"), "*\n"));
    if let Err(why) = hidden {
        return Some(failed(why.to_string()));
    }
    let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let time = time.map_or(0, |time| time.as_millis());
    let folder = data
        .join(FOLDER)
        .join(format!("{time}-{}", std::process::id()));
    let secret_folder = folder.with_file_name(format!("{time}-{}{SECRET}", std::process::id()));
    let (mut kept, mut fault, mut missed) = (0, None, Vec::new());
    let (mut plain, mut secrets) = (0, Vec::new());
    let until = Instant::now() + left.time;
    for (is_secret, size, file) in &files {
        if left.files == 0 || *size > left.bytes || Instant::now() >= until {
            missed.push(file);
            continue;
        }
        let into = if *is_secret { &secret_folder } else { &folder };
        match copy_file(&top.join(file), &into.join(file)) {
            Ok(()) => {
                if *is_secret {
                    secrets.push(file);
                } else {
                    plain += 1;
                }
                kept += 1;
                left.files -= 1;
                left.bytes -= size;
            }
            Err(why) => {
                fault = Some(why.to_string());
                missed.push(file);
            }
        }
    }
    left.time = until.saturating_duration_since(Instant::now());
    let first: Vec<String> = missed.iter().take(3).map(|file| git::shown(file)).collect();
    let mut names = first.join(", ");
    if missed.len() > 3 {
        names += &format!(" and {} more", missed.len() - 3);
    }
    if kept == 0 {
        let why = fault.unwrap_or("over the bounds".into());
        return Some(failed(format!("{names}: {why}")));
    }
    clean_store::old_copies(data, TIME);
    let all_secret = plain == 0;
    let at = if all_secret { &secret_folder } else { &folder };
    let (at, to) = (git::shell_word(at), git::shell_word(top));
    let told = if all_secret { kept } else { plain };
    let were = if told == 1 { "file was" } else { "files were" };
    let mut line = format!(
        "Before this command, {told} unsaved {were} copied to {at}. To take one back: cp -P {at}/<path> {to}/<path> (make its folder first when it is gone). cp -RP {at}/. {to} takes all back and writes over newer work in these files. Files that Git ignores are not kept, nor is a staged text that differs from its file."
    );
    if !missed.is_empty() {
        line += &format!(" Not kept: {names}.");
    }
    if !secrets.is_empty() {
        let first: Vec<String> = secrets
            .iter()
            .take(3)
            .map(|file| git::shown(file))
            .collect();
        let mut named = first.join(", ");
        if secrets.len() > 3 {
            named += &format!(" and {} more", secrets.len() - 3);
        }
        let place = if all_secret {
            String::new()
        } else {
            let apart = git::shell_word(&secret_folder);
            format!(" in {apart} (cp -RP {apart}/. {to} takes them back)")
        };
        line +=
            &format!(" Not ignored by Git, kept 1 day{place}: {named}. Add them to .gitignore.");
    }
    Some(line)
}

/// The folder of all copies: made closed to others, or closed again. A link or a folder of
/// another account holds no copy.
fn own_folder(folder: &Path) -> io::Result<()> {
    let account = nix::unistd::geteuid().as_raw();
    // In a folder that others may write, they could put a link in its place after this look. The
    // data folder itself may be a link to another disk: its target counts.
    if let Some(data) = folder.parent()
        && let Ok(found) = fs::metadata(data)
        && (found.uid() != account || found.mode() & 0o002 != 0)
    {
        let data = git::shown(data);
        return Err(io::Error::other(format!("others may write {data}")));
    }
    match fs::symlink_metadata(folder) {
        Ok(found) if !found.is_dir() || found.uid() != account => Err(io::Error::other(format!(
            "{} is not a folder of this account",
            git::shown(folder)
        ))),
        Ok(found) if found.mode() & 0o077 != 0 => {
            fs::set_permissions(folder, fs::Permissions::from_mode(0o700))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => private_folder(folder),
        Err(error) => Err(error),
    }
}

fn private_folder(folder: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(folder)
}

fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        private_folder(folder)?;
    }
    let kind = fs::symlink_metadata(from)?.file_type();
    if kind.is_symlink() {
        symlink(fs::read_link(from)?, to)
    } else if kind.is_file() {
        let copied = fs::copy(from, to).map(drop);
        copied.inspect_err(|_| drop(fs::remove_file(to)))
    } else {
        Err(io::Error::other("not a file or a link"))
    }
}
