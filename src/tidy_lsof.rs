//! The working folders of the processes of a Mac, as its own `lsof` shows them.
use crate::plain::one_line;
use crate::work::TempFolder;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A part of macOS. It is never taken from PATH, because a folder on PATH could choose it.
pub(crate) const ON_A_MAC: &str = "/usr/sbin/lsof";

/// A folder on a network disk that no longer answers can hold `lsof` for ever.
const LIMIT: Duration = Duration::from_secs(30);

struct Process {
    id: u32,
    command: String,
    folder: Vec<u8>,
}

/// Each field starts with its letter and ends with a NUL, and each set of them with a new line.
fn parse(out: &[u8]) -> Result<Vec<Process>, String> {
    let mut all: Vec<Process> = Vec::new();
    for field in out.split(|byte| *byte == 0) {
        let field = field.strip_prefix(b"\n").unwrap_or(field);
        let Some((letter, value)) = field.split_first() else {
            continue;
        };
        let text = std::str::from_utf8(value)
            .map_or_else(|_| value.escape_ascii().to_string(), str::to_owned);
        match (letter, all.last_mut()) {
            (b'p', _) => all.push(Process {
                id: text
                    .parse()
                    .map_err(|_| format!("lsof gave the process number {}", one_line(&text)))?,
                command: String::new(),
                folder: Vec::new(),
            }),
            (b'c', Some(process)) => process.command = one_line(&text),
            (b'n', Some(process)) => process.folder = value.to_vec(),
            (b'f', Some(_)) => {}
            _ => return Err(format!("lsof gave an unknown line: {}", one_line(&text))),
        }
    }
    Ok(all)
}

/// Whether the shown folder is `tree` or lies in it. `lsof` writes a sign that is no plain letter
/// with `\` or `^`. A name with one is compared up to it, so it can count as inside without need.
fn is_in(folder: &[u8], tree: &Path) -> bool {
    let is_plain = |byte: &u8| (b' '..=b'~').contains(byte) && !b"\\^".contains(byte);
    let plain = |bytes: &[u8]| bytes.iter().take_while(|byte| is_plain(byte)).count();
    let own = tree.as_os_str().as_bytes();
    let (shown, wanted) = (plain(folder), plain(own));
    if shown == folder.len() && wanted == own.len() {
        return Path::new(OsStr::from_bytes(folder)).starts_with(tree);
    }
    let same = shown.min(wanted);
    folder.get(..same) == own.get(..same)
}

/// What `lsof` prints. One that hangs in the system may not even end when it is killed, so nothing
/// waits for it after that.
fn output(program: &str, limit: Duration) -> Result<Vec<u8>, String> {
    let failed = |error: std::io::Error| format!("lsof cannot run: {error}");
    let place = TempFolder::create("hard-eng-lsof").map_err(|error| error.to_string())?;
    let file = place.path().join("out");
    let end = Instant::now() + limit;
    let mut run = Command::new(program)
        .args(["-n", "-P", "-w", "-a", "-d", "cwd", "-F", "pcn0"])
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(File::create(&file).map_err(failed)?)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("lsof cannot start: {error}"))?;
    while run.try_wait().map_err(failed)?.is_none() {
        if Instant::now() >= end {
            run.kill().map_err(failed)?;
            return Err(format!(
                "lsof did not end within {} seconds",
                limit.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    fs::read(&file).map_err(failed)
}

/// The first process of another one that works in `tree`. The answer counts only when it shows
/// this very process with its folder: `lsof` ends with code 1 also when it left some items out.
pub(crate) fn process_in(program: &str, tree: &Path) -> Result<Option<String>, String> {
    process_within(program, tree, LIMIT)
}

fn process_within(program: &str, tree: &Path, limit: Duration) -> Result<Option<String>, String> {
    let here = std::env::current_dir().and_then(std::fs::canonicalize);
    let here = here.map_err(|error| format!("the folder of the command is not known: {error}"))?;
    let tree = tree.canonicalize().map_err(|error| error.to_string())?;
    let all = parse(&output(program, limit)?)?;
    let own = std::process::id();
    let is_shown = all
        .iter()
        .any(|one| one.id == own && is_in(&one.folder, &here));
    if !is_shown {
        return Err("lsof did not show this process with its folder".into());
    }
    let found = all
        .iter()
        .find(|one| one.id != own && is_in(&one.folder, &tree));
    Ok(found.map(|one| format!("the process {} ({})", one.id, one.command)))
}

#[cfg(test)]
mod tests {
    use super::{process_in, process_within};
    use crate::work::TempFolder;
    use std::error::Error;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    type Fine = Result<(), Box<dyn Error>>;

    /// Another program writes the file, so no start of a test beside this one holds it open.
    fn stand_in(place: &Path, lines: &str) -> Result<String, Box<dyn Error>> {
        let (text, program) = (place.join("text"), place.join("lsof"));
        fs::write(&text, format!("#!/bin/sh\n{lines}\n"))?;
        fs::set_permissions(&text, fs::Permissions::from_mode(0o755))?;
        let copied = Command::new("cp").arg(&text).arg(&program).status()?;
        assert!(copied.success());
        Ok(program.to_str().ok_or("name")?.to_owned())
    }

    /// A stand-in that prints what the real program prints for these processes.
    fn asked(tree: &Path, others: &str) -> Result<Result<Option<String>, String>, Box<dyn Error>> {
        let place = TempFolder::create("tidy-lsof")?;
        let program = stand_in(place.path(), &format!("printf '{others}'\nexit 1"))?;
        Ok(process_in(&program, tree))
    }

    fn set(id: u32, folder: &str) -> String {
        format!("p{id}\\0cnode\\0\\nfcwd\\0n{folder}\\0\\n")
    }

    #[test]
    fn a_process_in_the_folder_is_named_and_an_answer_without_this_process_is_none() -> Fine {
        let tree = TempFolder::create("tidy-lsof")?;
        let path = tree.path().canonicalize()?;
        let shown = path.to_str().ok_or("name")?;
        let here = std::env::current_dir()?;
        let own = set(std::process::id(), here.to_str().ok_or("name")?);
        let beside = set(7, &format!("{shown}-beside"));

        assert_eq!(asked(&path, &format!("{own}{beside}"))?, Ok(None));
        for inside in [
            shown.to_owned(),
            format!("{shown}/deep"),
            format!("{shown}\\\\\\\\xc3"),
        ] {
            let said = asked(&path, &format!("{own}{beside}{}", set(8, &inside)))?;
            assert_eq!(said, Ok(Some("the process 8 (node)".into())), "{inside}");
        }
        assert!(asked(&path, &beside)?.is_err());
        assert!(asked(&path, "")?.is_err());
        assert!(asked(&path, &format!("{own}garbage"))?.is_err());
        assert!(process_in("/no/lsof", &path).is_err());
        Ok(())
    }

    #[test]
    fn an_lsof_that_hangs_is_stopped_and_gives_no_answer() -> Fine {
        let place = TempFolder::create("tidy-lsof")?;
        let program = stand_in(place.path(), "exec /bin/sleep 60")?;
        let start = Instant::now();
        let said = process_within(&program, place.path(), Duration::from_secs(1));
        assert_eq!(said, Err("lsof did not end within 1 seconds".to_owned()));
        assert!(start.elapsed() < Duration::from_secs(20));
        Ok(())
    }
}
