use super::support::write;
use hard_eng::git::shown;
use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// About a third of a second of processor time, by the shell itself.
pub(crate) const BUSY: &str = "at=0; while [ $at -lt 300000 ]; do at=$((at+1)); done;";

/// Counts the Git starts of a program through a `git` that stands first on its PATH.
pub(crate) struct Counted {
    folder: PathBuf,
}

/// What one run of a program cost.
pub(crate) struct Cost {
    pub(crate) git: Vec<String>,
    /// The processor time of the program itself in ticks of 10 ms.
    pub(crate) ticks: u64,
    pub(crate) code: Option<i32>,
    pub(crate) out: String,
}

fn real_git() -> Result<PathBuf, Box<dyn Error>> {
    let path = std::env::var_os("PATH").ok_or("PATH")?;
    std::env::split_paths(&path)
        .map(|folder| folder.join("git"))
        .find(|file| file.is_file())
        .ok_or_else(|| "no git on PATH".into())
}

impl Counted {
    pub(crate) fn new(folder: PathBuf) -> Result<Counted, Box<dyn Error>> {
        let counted = Counted { folder };
        counted.count_git("")?;
        Ok(counted)
    }

    fn script(&self, name: &str, body: &str) -> Result<Command, Box<dyn Error>> {
        write(&self.folder, name, &format!("#!/bin/sh\n{body}\n"))?;
        let path = self.folder.join(name);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        Ok(Command::new(path))
    }

    /// The program, started by a script that does `first` in the same process.
    pub(crate) fn after(&self, real: &Command, first: &str) -> Result<Command, Box<dyn Error>> {
        let body = format!(
            "{first}\nexec '{}' \"$@\"",
            shown(real.get_program().as_ref())
        );
        let mut started = self.script("started", &body)?;
        for (name, value) in real.get_envs() {
            match value {
                Some(value) => started.env(name, value),
                None => started.env_remove(name),
            };
        }
        Ok(started)
    }

    /// `first` runs in each Git start, before Git itself.
    pub(crate) fn count_git(&self, first: &str) -> Result<(), Box<dyn Error>> {
        let log = self.folder.join("log");
        let body = format!(
            "echo \"$*\" >> '{}' || exit 1\n{first}\nexec '{}' \"$@\"",
            shown(&log),
            shown(&real_git()?)
        );
        self.script("bin/git", &body)?;
        Ok(())
    }

    pub(crate) fn run(&self, mut command: Command, input: &str) -> Result<Cost, Box<dyn Error>> {
        let log = self.folder.join("log");
        write(&self.folder, "log", "")?;
        let path = std::env::var_os("PATH").ok_or("PATH")?;
        let folders = [self.folder.join("bin")]
            .into_iter()
            .chain(std::env::split_paths(&path));
        command
            .env("PATH", std::env::join_paths(folders)?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut child = started(&mut command)?;
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        stdin.write_all(input.as_bytes())?;
        drop(stdin);
        let mut out = String::new();
        child
            .stdout
            .take()
            .ok_or("stdout")?
            .read_to_string(&mut out)?;
        let ticks = own_ticks(child.id())?;
        Ok(Cost {
            code: child.wait()?.code(),
            git: fs::read_to_string(log)?.lines().map(Into::into).collect(),
            ticks,
            out,
        })
    }
}

/// A script that was just written can be busy for a moment: a test in another thread may have forked while its
/// file was open, and that child holds the file until it runs its own program.
fn started(command: &mut Command) -> Result<std::process::Child, Box<dyn Error>> {
    let start = Instant::now();
    loop {
        match command.spawn() {
            Err(fault)
                if fault.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && start.elapsed() < Duration::from_secs(5) =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            done => return Ok(done?),
        }
    }
}

/// The processor time of a process that ended and was not collected, without its children.
fn own_ticks(process: u32) -> Result<u64, Box<dyn Error>> {
    let start = Instant::now();
    loop {
        let stat = fs::read_to_string(format!("/proc/{process}/stat"))?;
        let (_, fields) = stat.rsplit_once(')').ok_or("stat")?;
        let fields: Vec<&str> = fields.split_whitespace().collect();
        if fields.first() == Some(&"Z") {
            let ticks = |at: usize| fields.get(at).ok_or("stat")?.parse().map_err(Box::from);
            let (user, system): (Result<u64, Box<dyn Error>>, _) = (ticks(11), ticks(12));
            return Ok(user? + system?);
        }
        if start.elapsed() > Duration::from_secs(60) {
            return Err("the hook closed its output and did not end".into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Says what a run did more than its numbers, or less often than its exact count of Git starts.
pub(crate) fn slower(name: &str, git: &[String], ticks: u64, most: (usize, u64)) -> Option<String> {
    if git.len() < most.0 {
        return Some(format!(
            "{name} starts Git only {} times now. Write this number in MOST instead of {}, so that it stays",
            git.len(),
            most.0
        ));
    }
    if git.len() > most.0 {
        return Some(format!(
            "{name} starts Git {} times, and {} is the most:\n{}",
            git.len(),
            most.0,
            git.join("\n")
        ));
    }
    (ticks > most.1).then(|| {
        format!(
            "{name} uses {} ms of processor time in the program itself, and {} is the most",
            ticks * 10,
            most.1 * 10
        )
    })
}
