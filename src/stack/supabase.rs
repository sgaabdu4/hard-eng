//! The local Supabase stack, started by the CLI that the project pins.
use super::find::split;
use super::owned::{self, Note};
use super::pin::{self, Pinned, Wanted};
use super::{Waiting, tool};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CLI: Wanted = Wanted {
    package: "supabase",
    program: "supabase",
    mise: &["aqua:supabase/cli", "supabase"],
};
/// The other runtime of the CLI, which another command reads and stops.
const OTHER_RUNTIME: [&str; 2] = [
    "SUPABASE_EXPERIMENTAL_STACK",
    "SUPABASE_EXPERIMENTAL_STACK_ENABLED",
];
const PROJECT_LABEL: &str = "com.supabase.cli.project";

pub(crate) struct Supabase {
    folder: PathBuf,
    project: String,
    cli: Pinned,
    /// The address that `status` gave before the start.
    address: Option<String>,
    started: Note,
}

fn settings(folder: &Path, config: &str) -> Result<serde_json::Value, String> {
    let name = split(config).1;
    let path = folder.join("supabase").join(name);
    let text = fs::read_to_string(path).map_err(|error| format!("{config}: {error}"))?;
    let unread = |_| format!("{config} cannot be read, so no stack is started");
    if name.ends_with(".toml") {
        let table: toml::Table = text.parse().map_err(|_: toml::de::Error| unread(()))?;
        serde_json::to_value(table).map_err(|_| unread(()))
    } else {
        jsonc_parser::parse_to_serde_value(&text, &Default::default()).map_err(|_| unread(()))
    }
}

fn refuse_other_runtime(settings: &serde_json::Value, config: &str) -> Result<(), String> {
    let stack = settings.pointer("/experimental/stack");
    let in_config = stack.is_some_and(|stack| {
        stack.as_bool() == Some(true)
            || stack.get("enabled").and_then(|it| it.as_bool()) == Some(true)
    });
    let in_environment = OTHER_RUNTIME
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|value| !["", "0", "false"].contains(&&*value)));
    if !in_config && !in_environment {
        return Ok(());
    }
    Err(format!(
        "{config} or the environment turns on the experimental stack of the Supabase CLI, which this command does not read. Next step: turn it off, or start the stack with supabase start."
    ))
}

impl Supabase {
    pub(crate) fn new(root: &Path, folder: &str, config: &str) -> Result<Supabase, String> {
        let at = root.join(folder);
        let settings = settings(&at, config)?;
        refuse_other_runtime(&settings, config)?;
        let fallback = at
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned);
        let project = settings
            .get("project_id")
            .and_then(|held| held.as_str())
            .map(str::to_owned)
            .or(fallback)
            .ok_or_else(|| format!("{config} has no project_id"))?;
        let at = at.canonicalize().map_err(|error| error.to_string())?;
        Ok(Supabase {
            cli: pin::pinned(root, folder, &CLI)?,
            started: Note::of(&at)?,
            folder: at,
            project,
            address: None,
        })
    }

    pub(crate) fn note(&self) -> Option<&str> {
        self.cli.note.as_deref()
    }

    fn cli(&self, args: &[&str]) -> Command {
        let mut command = self.cli.cli.command();
        command
            .current_dir(&self.folder)
            .env_remove("SUPABASE_WORKDIR")
            .args(args);
        command
    }

    /// Each container of this project ID, the stopped ones too.
    fn containers(&self) -> Result<String, String> {
        let mut command = Command::new("docker");
        command.args([
            "ps",
            "-a",
            "--filter",
            &format!("label={PROJECT_LABEL}={}", self.project),
            "--format",
            &owned::format(),
        ]);
        tool::passed(command, "docker ps", &[])
    }

    /// The address of the stack when `status` says that it runs.
    fn status(&self) -> Result<Result<String, String>, String> {
        let output = tool::output(self.cli(&["status", "-o", "env"]), "supabase status")?;
        let unread = |why| format!("supabase status: {why}");
        if !output.status.success() {
            let text = tool::text(&output.stderr).map_err(unread)?;
            let last = text.lines().rfind(|line| !line.trim().is_empty());
            return Ok(Err(tool::hidden(last.unwrap_or_default(), &[])));
        }
        let text = tool::text(&output.stdout).map_err(unread)?;
        let address = text
            .lines()
            .find_map(|line| line.strip_prefix("API_URL="))
            .map(|value| value.trim_matches('"').to_owned());
        Ok(Ok(address.unwrap_or_default()))
    }

    /// True when containers of this checkout run; one of another folder is refused.
    pub(crate) fn exists(&self) -> Result<bool, String> {
        let listed = self.containers()?;
        let containers = owned::listed(&listed);
        let running = owned::running(&containers, &self.folder, &self.project, &self.started)?;
        Ok(running > 0)
    }

    pub(crate) fn runs(&mut self) -> Result<bool, String> {
        let has_containers = self.exists()?;
        self.address = self.status()?.ok();
        Ok(has_containers || self.address.is_some())
    }

    pub(crate) fn up(&mut self, waiting: &Waiting<'_>) -> Result<String, String> {
        if let Some(address) = &self.address {
            return Ok(address.clone());
        }
        eprintln!(
            "hard-eng stack: starting the local Supabase stack; the first start downloads images and can take minutes"
        );
        tool::passed(self.cli(&["start"]), "supabase start", &[])?;
        self.started.write(&owned::listed(&self.containers()?))?;
        waiting.until("supabase status", || self.status())
    }

    pub(crate) fn stop(&self) -> Result<(), String> {
        tool::cleanup(self.cli(&["stop"]), "supabase stop", &[])?;
        self.started.remove()
    }
}
