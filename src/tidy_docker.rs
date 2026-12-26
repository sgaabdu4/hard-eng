//! The containers that a compose project started from a worktree, with their volumes and networks.
use crate::plain::one_line;
use crate::tidy_compose;
use crate::tidy_git::Tree;
use crate::tidy_name::Names;
use crate::tidy_work::{Why, why};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const PROJECT: &str = "com.docker.compose.project";
const FOLDER: &str = "com.docker.compose.project.working_dir";
const FILES: &str = "com.docker.compose.project.config_files";
const ENV_FILES: &str = "com.docker.compose.project.environment_file";
/// A question is answered in this time, or the worktree stays.
const ASK: Duration = Duration::from_secs(10);
/// Docker gives each container ten seconds to end before it ends it.
const ACT: Duration = Duration::from_secs(60);

pub(crate) struct Docker {
    program: PathBuf,
    /// The main checkout, so that no child of the command stands in a worktree.
    folder: PathBuf,
    names: Names,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Settings {
    labels: Option<BTreeMap<String, String>>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Host {
    #[serde(default)]
    auto_remove: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Mount {
    r#type: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Container {
    id: String,
    image: String,
    config: Settings,
    #[serde(default)]
    host_config: Host,
    #[serde(default)]
    mounts: Vec<Mount>,
}

impl Container {
    fn label(&self, name: &str) -> Option<&str> {
        self.config.labels.as_ref()?.get(name).map(String::as_str)
    }

    fn started_at(&self, tree: &Path) -> bool {
        self.label(FOLDER).is_some_and(|folder| {
            let folder = Path::new(folder);
            folder == tree || folder.canonicalize().is_ok_and(|real| real == tree)
        })
    }

    /// Volumes with no name of their own, which Docker made for this container.
    fn unnamed(&self) -> impl Iterator<Item = &str> {
        self.mounts
            .iter()
            .filter(|mount| {
                mount.r#type == "volume"
                    && mount.name.len() == 64
                    && mount.name.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            .map(|mount| mount.name.as_str())
    }

    fn no_file_names_it(&self, tree: &Path) -> Result<(), String> {
        let (folder, files) = (self.label(FOLDER), self.label(FILES));
        tidy_compose::no_file_names_it(tree, folder, files, self.label(ENV_FILES))
    }

    fn is_in(&self, tree: &Path) -> bool {
        self.label(FOLDER).is_some_and(|folder| {
            let folder = Path::new(folder);
            let real = folder.canonicalize();
            folder.starts_with(tree) || real.is_ok_and(|real| real.starts_with(tree))
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Volume {
    name: String,
    created_at: String,
}

/// What stays of a compose project whose name is not sure to be of one worktree alone.
struct Left {
    project: String,
    why: String,
    volumes: Vec<String>,
    networks: Vec<String>,
}

/// What goes with one worktree, and what of it stays.
#[derive(Default)]
pub(crate) struct Stacks {
    projects: Vec<String>,
    containers: Vec<String>,
    /// Those of them that Docker removes by itself when they stop.
    once: Vec<String>,
    /// No volume is deleted. These are of this worktree alone, as far as names tell.
    volumes: Vec<String>,
    networks: Vec<String>,
    older: Vec<String>,
    shared: Vec<String>,
    left: Vec<Left>,
    /// Why the worktree stays, when stopping a container would delete data.
    pub(crate) refused: Option<Why>,
    /// Each container that Docker has, with its image.
    pub(crate) images: BTreeMap<String, String>,
}

impl Stacks {
    pub(crate) fn is_empty(&self) -> bool {
        self.containers.is_empty()
    }

    pub(crate) fn removed(&self) -> &[String] {
        &self.containers
    }

    /// Each volume of the removed containers, with the command that removes it.
    pub(crate) fn volumes_that_stay(&self) -> Vec<String> {
        let mine = [
            ("tidy deletes no volume", &self.volumes),
            ("they are older than the worktree", &self.older),
        ];
        let others = self
            .left
            .iter()
            .map(|left| (left.why.as_str(), &left.volumes));
        mine.into_iter()
            .chain(others)
            .filter(|(_, names)| !names.is_empty())
            .map(|(why, names)| stay("volume", why, names, "nothing needs their data"))
            .collect()
    }

    pub(crate) fn told(&self) -> Vec<String> {
        let mut told = Vec::new();
        let count = |all: &[String], one: &str| {
            let s = if all.len() == 1 { "" } else { "s" };
            format!("{} {one}{s}", all.len())
        };
        if !self.projects.is_empty() {
            told.push(format!(
                "of the compose project {}, {} and {} are removed",
                self.projects.join(", "),
                count(&self.containers, "container"),
                count(&self.networks, "network"),
            ));
        }
        told.extend(self.volumes_that_stay());
        for left in &self.left {
            if !left.networks.is_empty() {
                told.push(stay(
                    "network",
                    &left.why,
                    &left.networks,
                    "no checkout needs them",
                ));
            }
        }
        for project in &self.shared {
            told.push(format!(
                "the compose project {project} stays whole, because a container of it works elsewhere"
            ));
        }
        told
    }
}

fn stay(kind: &str, why: &str, names: &[String], when: &str) -> String {
    format!(
        "these {kind}s stay, because {why}: {}. Next step: `docker {kind} rm {}` removes them when {when}",
        names.join(", "),
        names.join(" "),
    )
}

impl Docker {
    /// The `docker` on PATH, but none that lies in a checkout, because its files could choose it.
    pub(crate) fn on_path(folder: &Path, trees: &[Tree]) -> Option<Docker> {
        let checkouts: Vec<PathBuf> = trees
            .iter()
            .filter_map(|tree| tree.path.canonicalize().ok())
            .collect();
        let path = std::env::var_os("PATH")?;
        let program = std::env::split_paths(&path)
            .filter_map(|dir| dir.canonicalize().ok())
            .map(|dir| dir.join("docker"))
            .find(|found| {
                let is_program = found
                    .metadata()
                    .is_ok_and(|one| one.is_file() && one.permissions().mode() & 0o111 != 0);
                let real = found.canonicalize().unwrap_or_else(|_| found.clone());
                is_program
                    && !checkouts
                        .iter()
                        .any(|tree| found.starts_with(tree) || real.starts_with(tree))
            })?;
        Some(Docker {
            program,
            folder: folder.to_owned(),
            names: Names::of(trees),
        })
    }

    fn run(&self, args: &[&str], limit: Duration) -> Result<Vec<u8>, String> {
        let words = args.iter().take_while(|word| !word.starts_with('-'));
        let is_grouped = matches!(args.first(), Some(&("volume" | "network")));
        let verb: Vec<&str> = words
            .take(if is_grouped { 2 } else { 1 })
            .copied()
            .collect();
        let verb = verb.join(" ");
        let late = || {
            format!(
                "docker {verb} did not answer in {} seconds",
                limit.as_secs()
            )
        };
        let mut child = Command::new(&self.program)
            .args(args)
            .current_dir(&self.folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("docker cannot start: {error}"))?;
        let end = Instant::now() + limit;
        let out = drained(child.stdout.take());
        let err = drained(child.stderr.take());
        let left = || end.saturating_duration_since(Instant::now());
        let read = out
            .recv_timeout(left())
            .and_then(|out| Ok((out, err.recv_timeout(left())?)));
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) if read.is_ok() => break Ok(status),
                Ok(_) if read.is_ok() && Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                _ => break Err(late()),
            }
        };
        match (read, status) {
            (Ok((out, _)), Ok(status)) if status.success() => Ok(out),
            (Ok((_, err)), Ok(_)) => Err(format!(
                "docker {verb} failed: {}",
                one_line(
                    std::str::from_utf8(&err)
                        .map_or_else(|_| err.escape_ascii().to_string(), str::to_owned)
                        .trim()
                )
            )),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                Err(late())
            }
        }
    }

    fn lines(&self, args: &[&str]) -> Result<Vec<String>, String> {
        let told = self.run(args, ASK)?;
        let told = std::str::from_utf8(&told).map_err(|_| "docker printed no text".to_owned())?;
        Ok(told
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn inspect<T: for<'a> Deserialize<'a>>(
        &self,
        what: &[&str],
        names: &[String],
    ) -> Result<Vec<T>, String> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let mut args = what.to_vec();
        args.extend(names.iter().map(String::as_str));
        serde_json::from_slice(&self.run(&args, ASK)?)
            .map_err(|error| format!("what docker {} printed cannot be read: {error}", what[0]))
    }

    /// Refuses a server of another machine. Equal folders there are not this worktree, and the
    /// question reads only the settings of this machine.
    pub(crate) fn refuse_elsewhere(&self) -> Result<(), Why> {
        const HOST: [&str; 4] = [
            "context",
            "inspect",
            "--format",
            "{{.Endpoints.docker.Host}}",
        ];
        let told = self.lines(&HOST).map_err(|problem| {
            why(
                format!("it is not known which server docker asks: {problem}"),
                "repair that, then run `hard-eng tidy` again",
            )
        })?;
        if matches!(told.as_slice(), [one] if one.starts_with("unix://")) {
            return Ok(());
        }
        Err(why(
            format!(
                "the Docker server {} is not on this machine, so it is not asked",
                one_line(&told.join(" "))
            ),
            "set DOCKER_HOST or `docker context use` to the server of this machine and run `hard-eng tidy` again, or run `git worktree remove` when no container works in it",
        ))
    }

    /// Asks only. `made` is when the worktree was made, in seconds since 1970.
    pub(crate) fn stacks(&self, tree: &Path, made: i64) -> Result<Stacks, String> {
        let ids = self.lines(&["ps", "--all", "--quiet", "--no-trunc"])?;
        let all: Vec<Container> = self.inspect(&["inspect", "--type", "container"], &ids)?;
        let mut stacks = Stacks {
            images: all
                .iter()
                .map(|one| (one.id.clone(), one.image.clone()))
                .collect(),
            ..Stacks::default()
        };
        let mut projects: BTreeMap<&str, Vec<&Container>> = BTreeMap::new();
        for one in &all {
            if let Some(project) = one.label(PROJECT) {
                projects.entry(project).or_default().push(one);
            }
        }
        let own = self.names.sole(tree);
        // Each volume, with the project that keeps it when its name is not sure.
        let mut volumes: BTreeMap<String, Option<&str>> = BTreeMap::new();
        for (project, containers) in projects {
            if !containers.iter().any(|one| one.is_in(tree)) {
                continue;
            }
            if !containers.iter().all(|one| one.is_in(tree)) {
                stacks.shared.push(project.to_owned());
                continue;
            }
            stacks.projects.push(project.to_owned());
            let is_own = own.as_deref() == Some(project)
                && containers.iter().all(|one| one.started_at(tree));
            let doubt = if is_own {
                let found = containers
                    .iter()
                    .find_map(|one| one.no_file_names_it(tree).err());
                found.map(|reason| {
                    format!(
                        "it is not sure that the compose project name {project} is of this worktree alone, as {reason}"
                    )
                })
            } else {
                Some(format!(
                    "another checkout can use the compose project name {project} too"
                ))
            };
            let keeper = doubt.as_ref().map(|_| project);
            let label = format!("label={PROJECT}={project}");
            for name in self.lines(&["volume", "ls", "--quiet", "--filter", &label])? {
                volumes.entry(name).or_insert(keeper);
            }
            let networks = self.lines(&["network", "ls", "--quiet", "--filter", &label])?;
            match doubt {
                None => stacks.networks.extend(networks),
                Some(why) => stacks.left.push(Left {
                    project: project.to_owned(),
                    why,
                    volumes: Vec::new(),
                    networks,
                }),
            }
            for one in containers {
                stacks.containers.push(one.id.clone());
                if one.host_config.auto_remove {
                    stacks.once.push(one.id.clone());
                }
                // Docker deletes the unnamed volumes of a container that removes itself.
                if one.host_config.auto_remove && one.unnamed().next().is_some() {
                    stacks.refused = Some(why(
                        format!(
                            "a container of the compose project {project} removes itself with its volumes when it stops"
                        ),
                        format!(
                            "copy what you need from it, stop it with `docker stop {}`, then run `hard-eng tidy` again",
                            one.id
                        ),
                    ));
                }
                // No other checkout can name an unnamed volume of its own container.
                for name in one.unnamed() {
                    volumes.insert(name.to_owned(), None);
                }
            }
        }
        let names: Vec<String> = volumes.keys().cloned().collect();
        let found: Vec<Volume> = self.inspect(&["volume", "inspect"], &names)?;
        for (name, keeper) in volumes {
            let created = found
                .iter()
                .find(|volume| volume.name == name)
                .and_then(|volume| seconds(&volume.created_at))
                .ok_or_else(|| format!("docker does not say when the volume {name} was made"))?;
            let left = stacks
                .left
                .iter_mut()
                .find(|left| Some(left.project.as_str()) == keeper);
            if created < made {
                stacks.older.push(name);
            } else if let Some(left) = left {
                left.volumes.push(name);
            } else {
                stacks.volumes.push(name);
            }
        }
        Ok(stacks)
    }

    /// The compose projects whose folder is gone, each with that folder. No worktree leads to them any more.
    pub(crate) fn lost(
        &self,
        removed: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, String>, String> {
        let ids = self.lines(&["ps", "--all", "--quiet", "--no-trunc"])?;
        let all: Vec<Container> = self.inspect(&["inspect", "--type", "container"], &ids)?;
        let is_gone = |folder: &str| {
            let found = std::fs::symlink_metadata(folder);
            found.is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        };
        let mut lost = BTreeMap::new();
        let mut held = BTreeSet::new();
        for one in all.iter().filter(|one| !removed.contains(&one.id)) {
            let (Some(project), Some(folder)) = (one.label(PROJECT), one.label(FOLDER)) else {
                continue;
            };
            if is_gone(folder) {
                lost.insert(project.to_owned(), folder.to_owned());
            } else {
                held.insert(project);
            }
        }
        lost.retain(|project, _| !held.contains(project.as_str()));
        Ok(lost)
    }

    fn act(&self, verbs: &[&str], names: &[String]) -> Result<(), String> {
        if names.is_empty() {
            return Ok(());
        }
        let mut args = verbs.to_vec();
        args.extend(names.iter().map(String::as_str));
        self.run(&args, ACT).map(drop)
    }

    /// Those of the containers that are still there after Docker had time to remove them.
    fn still_there(&self, once: &[String]) -> Result<Vec<String>, String> {
        let end = Instant::now() + ASK;
        loop {
            if once.is_empty() {
                return Ok(Vec::new());
            }
            let ids = self.lines(&["ps", "--all", "--quiet", "--no-trunc"])?;
            let left: Vec<String> = once.iter().filter(|id| ids.contains(id)).cloned().collect();
            if left.is_empty() || Instant::now() >= end {
                return Ok(left);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    pub(crate) fn remove(&self, stacks: &Stacks) -> Result<(), String> {
        self.act(&["stop"], &stacks.containers)?;
        let stays = |id: &&String| !stacks.once.contains(*id);
        let ordinary: Vec<String> = stacks.containers.iter().filter(stays).cloned().collect();
        self.act(&["rm"], &ordinary)?;
        self.act(&["rm"], &self.still_there(&stacks.once)?)?;
        self.act(&["network", "rm"], &stacks.networks)
    }
}

fn drained(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        let _ = send.send(bytes);
    });
    receive
}

/// The seconds since 1970 of an RFC 3339 time.
fn seconds(text: &str) -> Option<i64> {
    let at: toml::value::Datetime = text.parse().ok()?;
    let (date, time) = (at.date?, at.time?);
    let shift = match at.offset? {
        toml::value::Offset::Z => 0,
        toml::value::Offset::Custom { minutes } => i64::from(minutes) * 60,
    };
    let month = i64::from(date.month);
    let year = i64::from(date.year) - i64::from(month <= 2);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + i64::from(date.day) - 1;
    let day = year.div_euclid(400) * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year
        - 719_468;
    let clock = i64::from(time.hour) * 3600
        + i64::from(time.minute) * 60
        + i64::from(time.second.unwrap_or_default());
    Some(day * 86_400 + clock - shift)
}

#[test]
fn a_time_of_docker_is_read_with_its_offset() {
    for (text, wanted) in [
        ("1970-01-02T00:00:00Z", Some(86_400)),
        ("2000-03-01T00:00:00Z", Some(951_868_800)),
        ("2024-01-01T01:00:00+01:00", Some(1_704_067_200)),
        ("2024-02-29T23:59:59.5-02:00", Some(1_709_258_399)),
        ("2024-01-01T00:00:00", None),
        ("yesterday", None),
    ] {
        assert_eq!(seconds(text), wanted, "{text}");
    }
}
