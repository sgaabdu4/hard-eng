//! A self-hosted Appwrite stack of one checkout, from the compose file of the project.
use super::console::Setup;
use super::find::split;
use super::pin::{self, Pinned, Wanted};
use super::{Waiting, compose, local_client, redact, tool};
use crate::drift::{self, Difference, Kind};
use crate::git;
use crate::tools::{self, sha256_hex};
use crate::work::TempFolder;
use serde_json::Value;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const CLI: Wanted = Wanted {
    package: "appwrite-cli",
    program: "appwrite",
    mise: &["npm:appwrite-cli", "appwrite"],
};
/// A key that a person made in the Console, which is the way that Appwrite documents.
const GIVEN_KEY: &str = "HARD_ENG_APPWRITE_KEY";
const PROJECT: &str = "COMPOSE_PROJECT_NAME";
const HEALTH: &str = "/v1/health/version";
/// The lowest version of the CLI that was tried with `push all` and only a key.
const KEY_CLI: &str = "29.0.1";
const NAME_LENGTH: usize = 20;

pub(crate) struct Appwrite {
    folder: PathBuf,
    config_folder: PathBuf,
    root: PathBuf,
    config: String,
    project: String,
    project_name: String,
    name: String,
    /// The compose files that were read, by name. Compose takes these and no other.
    files: Vec<String>,
    /// Values that no message of Compose may repeat.
    hidden: Vec<String>,
    has_only_example: bool,
    cli: Pinned,
}

/// A name of a compose project that only this folder of this checkout gets.
fn compose_name(root: &Path, folder: &Path) -> String {
    let base: String = root
        .file_name()
        // Only a readable part of the name; the digest of the whole path tells checkouts apart.
        .and_then(|name| name.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(NAME_LENGTH)
        .collect();
    let digest = sha256_hex(folder.as_os_str().as_encoded_bytes());
    let digest: String = digest.chars().take(8).collect();
    format!("he-{base}-{digest}")
}

/// The password of the local account, made one time for each compose project.
fn password(name: &str) -> Result<String, String> {
    let data = tools::data_dir_from_env().map_err(|error| error.to_string())?;
    let folder = data.join("stack");
    let path = folder.join(name);
    if let Ok(held) = fs::read_to_string(&path) {
        return Ok(held);
    }
    let failed = |error: std::io::Error| format!("the password of the local account: {error}");
    let mut random = [0; 24];
    fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut random))
        .map_err(failed)?;
    let made: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    fs::create_dir_all(&folder).map_err(failed)?;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .and_then(|mut file| file.write_all(made.as_bytes()))
        .map_err(failed)?;
    Ok(made)
}

fn answer(address: &str) -> Result<Result<String, String>, String> {
    let agent = local_client(Duration::from_secs(5));
    let mut response = match agent.get(format!("{address}{HEALTH}")).call() {
        Ok(response) => response,
        Err(error) => return Ok(Err(tool::hidden(&error.to_string(), &[]))),
    };
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().unwrap_or_default();
    let body: Option<Value> = serde_json::from_str(&text).ok();
    let version = body.as_ref().and_then(|body| body.get("version")?.as_str());
    Ok(match version {
        Some(version) if status == 200 => Ok(version.to_owned()),
        _ => Err(format!("status {status}")),
    })
}

/// Each compose file as its path and its text.
fn texts(root: &Path, files: &[String]) -> Result<Vec<(String, String)>, String> {
    files
        .iter()
        .map(|path| {
            let text = fs::read_to_string(root.join(path));
            let text = text.map_err(|error| format!("{path}: {error}"))?;
            Ok((path.clone(), text))
        })
        .collect()
}

fn refuse_shared_names(read: &[(String, String)]) -> Result<(), String> {
    let found = compose::faults(read)?;
    for note in &found.not_judged {
        eprintln!("hard-eng stack: note: {note}");
    }
    if found.faults.is_empty() {
        return Ok(());
    }
    let lines: Vec<String> = found
        .faults
        .iter()
        .map(|fault| {
            format!(
                "\n  {}:{}: {}: {}",
                fault.file, fault.line, fault.found, fault.wanted
            )
        })
        .collect();
    Err(format!(
        "two checkouts would share these names, so no stack is started:{}",
        lines.concat()
    ))
}

impl Appwrite {
    pub(crate) fn new(
        root: &Path,
        folder: &str,
        configs: &[String],
        compose: &[String],
    ) -> Result<Appwrite, String> {
        let [config] = configs else {
            return Err(format!(
                "the compose file {} needs one appwrite.config.json beside it, and {} are found: {}",
                compose.join(", "),
                configs.len(),
                configs.join(", ")
            ));
        };
        let Some(main) = compose.first() else {
            return Err(format!(
                "{config} has no compose file of self-hosted Appwrite, so no local stack can start. Next step: add that compose file, for example appwrite/docker-compose.yml."
            ));
        };
        let read = texts(root, compose)?;
        refuse_shared_names(&read)?;
        let text = fs::read_to_string(root.join(config)).map_err(|error| error.to_string())?;
        let settings: Value = jsonc_parser::parse_to_serde_value(&text, &Default::default())
            .map_err(|_| format!("{config} cannot be read"))?;
        let value = |key: &str| settings.get(key).and_then(Value::as_str);
        let project = value("projectId")
            .filter(|id| {
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
                    && !id.starts_with(['-', '.', '_'])
            })
            .ok_or_else(|| format!("{config} has no projectId of letters, digits, - _ and ."))?;
        let at = root.join(split(main).0);
        Ok(Appwrite {
            name: compose_name(root, &at),
            has_only_example: !at.join(".env").exists() && at.join(".env.example").is_file(),
            files: compose
                .iter()
                .map(|path| split(path).1.to_owned())
                .collect(),
            hidden: redact::values(&at, &read)?,
            folder: at,
            config_folder: root.join(split(config).0),
            root: root.to_path_buf(),
            config: config.clone(),
            project_name: value("projectName").unwrap_or(project).to_owned(),
            project: project.to_owned(),
            cli: pin::pinned(root, folder, &CLI)?,
        })
    }

    pub(crate) fn note(&self) -> Option<&str> {
        self.cli.note.as_deref()
    }

    pub(crate) fn environment(&self) -> [(&'static str, &str); 1] {
        [(PROJECT, &self.name)]
    }

    fn compose(&self, args: &[&str]) -> Command {
        let mut command = Command::new("docker");
        command
            .current_dir(&self.folder)
            .env(PROJECT, &self.name)
            .arg("compose");
        for file in &self.files {
            command.args(["-f", file]);
        }
        if self.has_only_example {
            command.args(["--env-file", ".env.example"]);
        }
        command.args(args);
        command
    }

    fn hidden(&self) -> Vec<&str> {
        self.hidden.iter().map(String::as_str).collect()
    }

    pub(crate) fn exists(&self) -> Result<bool, String> {
        let command = self.compose(&["ps", "-q"]);
        let listed = tool::passed(command, "docker compose ps", &self.hidden())?;
        Ok(!listed.trim().is_empty())
    }

    /// The address of the published web port, as Compose itself reads the file.
    fn address(&self) -> Result<String, String> {
        let command = self.compose(&["config", "--format", "json"]);
        let text = tool::passed(command, "docker compose config", &self.hidden())?;
        let config: Value = serde_json::from_str(&text)
            .map_err(|_| "docker compose config printed no JSON".to_owned())?;
        let services = config.get("services").and_then(Value::as_object);
        let port = |image: &str| {
            services?
                .values()
                .filter(|service| {
                    let held = service.get("image").and_then(Value::as_str);
                    held.is_some_and(|held| held.contains(image))
                })
                .filter_map(|service| service.get("ports")?.as_array())
                .flatten()
                .find(|port| port.get("target").and_then(Value::as_u64) == Some(80))
                .and_then(|port| match port.get("published")? {
                    Value::String(text) => text.parse::<u16>().ok(),
                    number => u16::try_from(number.as_u64()?).ok(),
                })
        };
        let port = port("traefik")
            .or_else(|| port("appwrite/appwrite"))
            .ok_or("no service of traefik or appwrite publishes its port 80, so the stack has no address")?;
        Ok(format!("http://localhost:{port}"))
    }

    fn push(&self, address: &str, key: &str) -> Result<(), String> {
        let home = TempFolder::create("hard-eng-stack").map_err(|error| error.to_string())?;
        let endpoint = format!("{address}/v1");
        let run = |args: &[&str], name: &str| {
            let mut command = self.cli.cli.command();
            command
                .current_dir(&self.config_folder)
                // The CLI keeps its login in the home folder, and the person has one of their own.
                .env("HOME", home.path())
                .env("APPWRITE_ENDPOINT", &endpoint)
                .env("APPWRITE_PROJECT_ID", &self.project)
                .args(args);
            tool::passed(command, name, &[key]).map(drop)
        };
        run(
            &[
                "client",
                "--endpoint",
                &endpoint,
                "--project-id",
                &self.project,
                "--key",
                key,
            ],
            "appwrite client",
        )?;
        run(&["push", "all", "--all", "--force"], "appwrite push all").map_err(|problem| {
            format!(
                "{problem}. Next step: read that reason. appwrite-cli {KEY_CLI} is the lowest version known to push with only a key; for an older pin that asks for a session, pin {KEY_CLI} or later."
            )
        })
    }

    pub(crate) fn up(&mut self, waiting: &Waiting) -> Result<String, String> {
        if self.has_only_example {
            eprintln!("hard-eng stack: note: there is no .env file, so .env.example is used");
        }
        eprintln!(
            "hard-eng stack: starting the local Appwrite stack as {}; the first start downloads images and can take minutes",
            self.name
        );
        let command = self.compose(&["up", "-d"]);
        tool::passed(command, "docker compose up", &self.hidden())?;
        let address = self.address()?;
        let version = waiting.until(&format!("{address}{HEALTH}"), || answer(&address))?;
        let key = match std::env::var(GIVEN_KEY) {
            Ok(key) if !key.is_empty() => key,
            _ => Setup {
                address: &address,
                version: &version,
                password: &password(&self.name)?,
                project: &self.project,
                project_name: &self.project_name,
            }
            .key()?,
        };
        waiting.refuse_interrupted()?;
        self.push(&address, &key)?;
        self.compare(&address, &key)?;
        Ok(address)
    }

    /// A push leaves a removed or changed column of an older start as it was and ends well, so tests would run on old tables.
    fn compare(&self, address: &str, key: &str) -> Result<(), String> {
        let found = match drift::local(&self.root, &self.config, &self.project, (address, key)) {
            Ok(found) => found,
            Err(why) => {
                eprintln!("hard-eng stack: note: the tables were not compared: {why}");
                return Ok(());
            }
        };
        let (shape, other): (Vec<&Difference>, Vec<&Difference>) =
            found.iter().partition(|one| one.kind == Kind::Shape);
        if !other.is_empty() {
            eprint!(
                "hard-eng stack: note: the local tables of an earlier start hold more than {} or other settings:\n{}",
                self.config,
                drift::told(&other)
            );
        }
        if shape.is_empty() {
            return Ok(());
        }
        let example = if self.has_only_example {
            "--env-file .env.example "
        } else {
            ""
        };
        let files: Vec<String> = self
            .files
            .iter()
            .map(|file| format!("-f {file} "))
            .collect();
        Err(format!(
            "the local tables are not the ones of {}, because the push keeps the data of an earlier start:\n{}Next step: `docker compose -p {} {}{example}down --volumes` in {} deletes this local test data, and the next start makes the tables anew",
            self.config,
            drift::told(&shape),
            self.name,
            files.concat(),
            git::shown(&self.folder)
        ))
    }

    pub(crate) fn stop(&self) -> Result<(), String> {
        let command = self.compose(&["down"]);
        tool::cleanup(command, "docker compose down", &self.hidden())
    }
}
