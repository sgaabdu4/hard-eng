//! `hard-eng stack` starts the local backend of the project, runs one program and stops what it started.
mod appwrite;
pub(crate) mod compose;
mod console;
pub(crate) mod find;
mod owned;
mod pin;
mod redact;
mod supabase;
mod tool;

use crate::booking::{Hashing, Program};
use crate::git;
use crate::plain;
use crate::record::decimal;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

const USAGE: &str = "usage: hard-eng stack [--root <dir>] [--app <dir>] [--wait <seconds>] [-- <program> [<word>]...]\n       hard-eng stack [--root <dir>] [--app <dir>] --stop";
const STEP: Duration = Duration::from_millis(100);
const WAIT: u64 = 300;

enum Action {
    Run(Vec<String>),
    Keep,
    Stop,
}

struct Config {
    root: PathBuf,
    app: String,
    wait: Duration,
    action: Action,
}

/// The time that a start has to get healthy, and the signal that ends it sooner.
pub(crate) struct Waiting<'a> {
    signals: &'a Hashing,
    wait: Duration,
}

impl Waiting<'_> {
    fn refuse_interrupted(&self) -> Result<(), String> {
        if self.signals.is_interrupted() {
            return Err("the run was interrupted".into());
        }
        Ok(())
    }

    /// Asks until the answer is good. The inner error says why it is not good yet.
    fn until(
        &self,
        what: &str,
        mut ask: impl FnMut() -> Result<Result<String, String>, String>,
    ) -> Result<String, String> {
        let end = Instant::now() + self.wait;
        loop {
            self.refuse_interrupted()?;
            let last = match ask()? {
                Ok(good) => return Ok(good),
                Err(last) => last,
            };
            if Instant::now() >= end {
                let seconds = self.wait.as_secs();
                let unit = if seconds == 1 { "second" } else { "seconds" };
                return Err(format!(
                    "{what} was not healthy in {seconds} {unit} (last: {last}). Next step: read the logs of the containers, or give a longer --wait."
                ));
            }
            std::thread::sleep(STEP);
        }
    }
}

enum Stack {
    Supabase(supabase::Supabase),
    Appwrite(appwrite::Appwrite),
}

impl Stack {
    fn name(&self) -> &'static str {
        match self {
            Stack::Supabase(_) => "Supabase",
            Stack::Appwrite(_) => "Appwrite",
        }
    }

    fn note(&self) -> Option<&str> {
        match self {
            Stack::Supabase(stack) => stack.note(),
            Stack::Appwrite(stack) => stack.note(),
        }
    }

    /// True when containers of this checkout run already, so they stay when the run ends.
    fn runs(&mut self) -> Result<bool, String> {
        match self {
            Stack::Supabase(stack) => stack.runs(),
            Stack::Appwrite(stack) => stack.exists(),
        }
    }

    fn exists(&self) -> Result<bool, String> {
        match self {
            Stack::Supabase(stack) => stack.exists(),
            Stack::Appwrite(stack) => stack.exists(),
        }
    }

    fn up(&mut self, waiting: &Waiting<'_>) -> Result<String, String> {
        match self {
            Stack::Supabase(stack) => stack.up(waiting),
            Stack::Appwrite(stack) => stack.up(waiting),
        }
    }

    fn stop(&self) -> Result<(), String> {
        match self {
            Stack::Supabase(stack) => stack.stop(),
            Stack::Appwrite(stack) => stack.stop(),
        }
    }

    fn environment(&self) -> Vec<(&'static str, &str)> {
        match self {
            Stack::Supabase(_) => Vec::new(),
            Stack::Appwrite(stack) => stack.environment().to_vec(),
        }
    }
}

fn parse(words: &[&str]) -> Result<Config, String> {
    let (mut root, mut app, mut wait, mut stop) = (None, None, None, false);
    let mut program = None;
    let mut rest = words.iter();
    while let Some(&flag) = rest.next() {
        if flag == "--" {
            program = Some(
                rest.by_ref()
                    .map(|word| (*word).to_owned())
                    .collect::<Vec<_>>(),
            );
            break;
        }
        if flag == "--stop" {
            stop = true;
            continue;
        }
        let slot = match flag {
            "--root" => &mut root,
            "--app" => &mut app,
            "--wait" => &mut wait,
            _ => {
                let word = plain::one_line(flag);
                return Err(format!(
                    "{word} is not a flag of stack; a program to run goes after --"
                ));
            }
        };
        let value = rest.next().ok_or_else(|| format!("{flag} has no value"))?;
        if slot.replace(*value).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    let action = match program {
        Some(_) if stop => return Err("--stop runs no program".into()),
        Some(program) if program.is_empty() => {
            return Err("the program to run is missing after --".into());
        }
        Some(program) => Action::Run(program),
        None if stop => Action::Stop,
        None => Action::Keep,
    };
    let app = app.unwrap_or_default().trim_end_matches('/');
    let is_inside = app.is_empty()
        || plain::is_inside(Path::new(app))
            && app.split('/').all(|part| !matches!(part, "" | "." | ".."));
    if !is_inside {
        return Err("--app must be a plain folder path from the project root".into());
    }
    let wait = wait.map_or(Ok(WAIT), |text| {
        decimal(text)
            .filter(|seconds| (1..=3600).contains(seconds))
            .ok_or("--wait must be a whole number of seconds from 1 to 3600")
    })?;
    Ok(Config {
        root: PathBuf::from(root.unwrap_or(".")),
        app: app.to_owned(),
        wait: Duration::from_secs(wait),
        action,
    })
}

/// The one backend of the project, or of the app folder.
fn chosen(config: &Config) -> Result<Stack, String> {
    let root = config
        .root
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let files = git::tree_files(&root, ".").map_err(|error| error.0)?;
    let read = |path: &str| {
        let bytes = git::read_project_file(&root, path)?;
        String::from_utf8(bytes).ok()
    };
    let found = find::find(&files, &read);
    let inside = |path: &str| {
        config.app.is_empty()
            || path
                .strip_prefix(&config.app)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let mut backends: Vec<&find::Backend> = found
        .backends
        .iter()
        .filter(|one| inside(&one.folder) || one.files().iter().any(|file| inside(file)))
        .collect();
    // An Appwrite config with no compose file can be a project of the hosted service.
    let has_local = |one: &&find::Backend| !matches!(&one.kind, find::Kind::Appwrite { compose, .. } if compose.is_empty());
    if backends.iter().any(has_local) {
        backends.retain(has_local);
    }
    let unread: Vec<&String> = found.unread.iter().filter(|path| inside(path)).collect();
    if !unread.is_empty() {
        return Err(format!(
            "these compose files name an Appwrite image and cannot be read: {unread:?}"
        ));
    }
    let [backend] = backends[..] else {
        if backends.is_empty() {
            return Err(
                "no backend is found: no supabase/config.toml, and no compose file of self-hosted Appwrite with an appwrite.config.json."
                    .into(),
            );
        }
        let names: Vec<&str> = backends.iter().map(|one| one.file()).collect();
        return Err(format!(
            "the project has more than one backend: {}. Next step: name the folder of one with --app.",
            names.join(", ")
        ));
    };
    match &backend.kind {
        find::Kind::Supabase { config } => {
            supabase::Supabase::new(&root, &backend.folder, config).map(Stack::Supabase)
        }
        find::Kind::Appwrite { configs, compose } => {
            appwrite::Appwrite::new(&root, &backend.folder, configs, compose).map(Stack::Appwrite)
        }
    }
}

/// Runs the program of the caller while the stack is up, and gives its exit code.
fn judged(program: &[String], stack: &Stack) -> Result<u8, String> {
    let (name, words) = program.split_first().ok_or("no program")?;
    let mut command = Command::new(name);
    command
        .args(words)
        .envs(stack.environment())
        .stdin(Stdio::null())
        .process_group(0);
    let interrupted = |error: std::io::Error| {
        if error.kind() == std::io::ErrorKind::Interrupted {
            "the run was interrupted".to_owned()
        } else {
            format!("{name} cannot start: {error}")
        }
    };
    let mut running = Program::spawn(command).map_err(interrupted)?;
    loop {
        if let Some(status) = running.poll().map_err(interrupted)? {
            return status
                .code()
                .and_then(|code| u8::try_from(code).ok())
                .ok_or_else(|| {
                    format!(
                        "{name} was stopped by the signal {}",
                        status.signal().unwrap_or_default()
                    )
                });
        }
        std::thread::sleep(STEP);
    }
}

fn run(config: &Config, signals: &Hashing) -> Result<u8, String> {
    let mut stack = chosen(config)?;
    if let Some(note) = stack.note() {
        eprintln!("hard-eng stack: note: {note}");
    }
    let name = stack.name();
    if matches!(config.action, Action::Stop) {
        let existed = stack.exists()?;
        // Compose also removes stopped containers, which no list of running ones shows.
        if existed || matches!(stack, Stack::Appwrite(_)) {
            stack.stop()?;
        }
        if existed {
            println!(
                "hard-eng stack: the local {name} stack of this checkout is stopped; its data stays"
            );
        } else {
            println!("hard-eng stack: no local stack of this checkout runs");
        }
        return Ok(0);
    }
    let ran_before = stack.runs()?;
    let waiting = Waiting {
        signals,
        wait: config.wait,
    };
    let done = stack.up(&waiting).and_then(|address| match &config.action {
        Action::Run(program) => judged(program, &stack),
        _ => {
            println!(
                "hard-eng stack: the local {name} stack runs at {address}. It stays until `hard-eng stack --stop`."
            );
            Ok(0)
        }
    });
    let keeps = ran_before || matches!(config.action, Action::Keep) && done.is_ok();
    if !keeps && let Err(problem) = stack.stop() {
        if done.is_ok() {
            return Err(problem);
        }
        eprintln!("hard-eng stack: {problem}");
    }
    done
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let config = match parse(words) {
        Ok(config) => config,
        Err(problem) => {
            eprintln!("hard-eng: {problem}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let signals = match Hashing::begin() {
        Ok(signals) => signals,
        Err(error) => {
            eprintln!("hard-eng stack: signals cannot be read: {error}");
            return ExitCode::FAILURE;
        }
    };
    match run(&config, &signals) {
        Ok(code) => ExitCode::from(code),
        Err(problem) => {
            eprintln!("hard-eng stack: {problem}");
            ExitCode::FAILURE
        }
    }
}
