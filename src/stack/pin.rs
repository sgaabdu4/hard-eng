//! The version of a backend CLI that the project itself pins.
use super::find::upward;
use crate::graph::join;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MISE_FILES: [&str; 2] = ["mise.toml", ".mise.toml"];
const LOCKS: [&str; 5] = [
    "bun.lock",
    "package-lock.json",
    "bun.lockb",
    "pnpm-lock.yaml",
    "yarn.lock",
];

pub(crate) struct Wanted {
    /// The name in `package.json`.
    pub package: &'static str,
    /// The program that the package installs.
    pub program: &'static str,
    /// The names in the `[tools]` table of mise.
    pub mise: &'static [&'static str],
}

pub(crate) enum Cli {
    Installed(PathBuf),
    Mise { tool: String, program: &'static str },
}

impl Cli {
    pub(crate) fn command(&self) -> Command {
        let mut command = match self {
            Cli::Installed(path) => Command::new(path),
            Cli::Mise { tool, program } => {
                let mut command = Command::new("mise");
                command.args(["exec", tool, "--", program]);
                command
            }
        };
        // An installed CLI can run on a `node` that is a shim of mise.
        keep_mise_folders(&mut command);
        command
    }
}

/// The variables of mise, with the variable and the folder under the home folder that give the default.
const MISE_FOLDERS: [(&str, &str, &str); 3] = [
    ("MISE_DATA_DIR", "XDG_DATA_HOME", ".local/share"),
    ("MISE_CONFIG_DIR", "XDG_CONFIG_HOME", ".config"),
    ("MISE_STATE_DIR", "XDG_STATE_HOME", ".local/state"),
];

/// Names the folders of the person, so that a call with another home finds the tools installed.
fn keep_mise_folders(command: &mut Command) {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    for (mise, xdg, under_home) in MISE_FOLDERS {
        if set(mise).is_some() {
            continue;
        }
        let base = set(xdg).map(PathBuf::from);
        let base = base.or_else(|| set("HOME").map(|home| PathBuf::from(home).join(under_home)));
        if let Some(base) = base {
            command.env(mise, base.join("mise"));
        }
    }
}

pub(crate) struct Pinned {
    pub cli: Cli,
    pub note: Option<String>,
}

fn text(root: &Path, path: &str) -> Option<String> {
    fs::read_to_string(root.join(path)).ok()
}

fn json(root: &Path, path: &str) -> Result<Option<serde_json::Value>, String> {
    let Some(text) = text(root, path) else {
        return Ok(None);
    };
    jsonc_parser::parse_to_serde_value(&text, &Default::default())
        .map_err(|error| format!("{path} cannot be read: {error}"))
}

/// The tool and the version that a mise file in the folder or above pins.
fn mise(root: &Path, folder: &str, wanted: &Wanted) -> Result<Option<(String, String)>, String> {
    for at in upward(folder) {
        for name in MISE_FILES {
            let path = join(at, name);
            let Some(text) = text(root, &path) else {
                continue;
            };
            let table: toml::Table = text
                .parse()
                .map_err(|_| format!("{path} cannot be read as TOML"))?;
            let tools = table.get("tools").and_then(toml::Value::as_table);
            for key in wanted.mise {
                let Some(held) = tools.and_then(|tools| tools.get(*key)) else {
                    continue;
                };
                let version = match held {
                    toml::Value::Array(all) if all.len() == 1 => all.first(),
                    toml::Value::Table(table) => table.get("version"),
                    other => Some(other),
                };
                let version = version.and_then(toml::Value::as_str);
                return match version {
                    Some(version) if !["", "latest", "lts"].contains(&version) => {
                        Ok(Some(((*key).to_owned(), version.to_owned())))
                    }
                    _ => Err(format!(
                        "{path} gives {key} no one version, for example latest or a list. Next step: write one version number."
                    )),
                };
            }
        }
    }
    Ok(None)
}

fn exact(spec: &str) -> Option<&str> {
    let spec = spec.strip_prefix('=').unwrap_or(spec);
    let spec = spec.strip_prefix('v').unwrap_or(spec);
    let number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let mut parts = spec.splitn(3, '.');
    let (major, minor, rest) = (parts.next()?, parts.next()?, parts.next()?);
    let patch = rest.split(['-', '+']).next()?;
    (number(major) && number(minor) && number(patch) && !spec.contains([' ', '|'])).then_some(spec)
}

/// The version that `bun.lock` or `package-lock.json` holds for a range of the package.
fn locked(root: &Path, folder: &str, spec: &str, package: &str) -> Result<Option<String>, String> {
    for at in upward(folder) {
        for name in LOCKS {
            let path = join(at, name);
            if !root.join(&path).is_file() {
                continue;
            }
            return Ok(match name {
                "bun.lock" => json(root, &path)?.and_then(|lock| {
                    let entry = lock.get("packages")?.get(package)?.get(0)?.as_str()?;
                    Some(entry.rsplit_once('@')?.1.to_owned())
                }),
                "package-lock.json" => json(root, &path)?.and_then(|lock| {
                    let entry = lock
                        .get("packages")?
                        .get(format!("node_modules/{package}"))?;
                    Some(entry.get("version")?.as_str()?.to_owned())
                }),
                _ => None,
            });
        }
    }
    Err(format!(
        "package.json pins {package} as {spec}, which is a range, and no lock file holds its version. Next step: commit the lock file, or write one version in place of {spec}."
    ))
}

/// The version that `package.json` and its lock pin, when one in the folder or above names it.
fn package(
    root: &Path,
    folder: &str,
    wanted: &Wanted,
) -> Result<Option<(String, Option<String>)>, String> {
    for at in upward(folder) {
        let Some(manifest) = json(root, &join(at, "package.json"))? else {
            continue;
        };
        let spec = ["devDependencies", "dependencies", "optionalDependencies"]
            .iter()
            .find_map(|list| manifest.get(list)?.get(wanted.package)?.as_str());
        let Some(spec) = spec else { continue };
        let version = match exact(spec) {
            Some(version) => Some(version.to_owned()),
            None => locked(root, at, spec, wanted.package)?,
        };
        return Ok(Some((spec.to_owned(), version)));
    }
    Ok(None)
}

fn installed(
    root: &Path,
    folder: &str,
    wanted: &Wanted,
    version: Option<&str>,
) -> Result<Cli, String> {
    let Wanted {
        package, program, ..
    } = wanted;
    for at in upward(folder) {
        let manifest = join(at, &format!("node_modules/{package}/package.json"));
        let Some(manifest) = json(root, &manifest)? else {
            continue;
        };
        let held = manifest.get("version").and_then(|held| held.as_str());
        if let (Some(held), Some(version)) = (held, version)
            && held != version
        {
            return Err(format!(
                "the installed {package} is {held}, and the project pins {version}. Next step: install the packages again, for example with bun install."
            ));
        }
        let path = root.join(join(at, &format!("node_modules/.bin/{program}")));
        if path.is_file() {
            return Ok(Cli::Installed(path));
        }
    }
    Err(format!(
        "{package} is pinned and not installed. Next step: install the packages first, for example with bun install."
    ))
}

/// The CLI of the pin. A pin of mise wins over one of `package.json`.
pub(crate) fn pinned(root: &Path, folder: &str, wanted: &Wanted) -> Result<Pinned, String> {
    let in_package = package(root, folder, wanted)?;
    if let Some((key, version)) = mise(root, folder, wanted)? {
        let other = in_package.and_then(|(_, held)| held);
        let note = other.filter(|held| *held != version).map(|held| {
            format!(
                "mise.toml pins {key} {version} and package.json pins {held}; {version} of mise.toml runs"
            )
        });
        let cli = Cli::Mise {
            tool: format!("{key}@{version}"),
            program: wanted.program,
        };
        return Ok(Pinned { cli, note });
    }
    let Some((_, version)) = in_package else {
        return Err(format!(
            "the project pins no version of its {} CLI. Next step: add \"{}\": \"<version>\" to devDependencies of package.json, or \"{}\" = \"<version>\" under [tools] in mise.toml.",
            wanted.program,
            wanted.package,
            wanted.mise.first().copied().unwrap_or_default()
        ));
    };
    let cli = installed(root, folder, wanted, version.as_deref())?;
    Ok(Pinned { cli, note: None })
}
