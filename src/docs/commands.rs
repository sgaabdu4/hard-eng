//! The package scripts and make targets that a document names, and the manifests that hold them.

use super::{World, folder_of, name_of};
use crate::work::has_modules_folder;
use jsonc_parser::{ParseOptions, parse_to_serde_value};
use serde_json::Value;
use std::collections::BTreeSet;

const MAKEFILES: [&str; 3] = ["GNUmakefile", "Makefile", "makefile"];
const PACKAGE: &str = "package.json";
const LOCK: &str = "bun.lock";
/// With one of these the command reads a manifest that the words before it do not tell.
const ELSEWHERE: [&str; 11] = [
    "-w",
    "--workspace",
    "--prefix",
    "--filter",
    "-F",
    "-C",
    "--cwd",
    "--dir",
    "--directory",
    "-f",
    "--file",
];
const SOURCES: [&str; 10] = [
    "c", "cc", "cjs", "cpp", "js", "jsx", "mjs", "sh", "ts", "tsx",
];

pub(super) fn is_manifest(path: &str) -> bool {
    let name = name_of(path);
    !has_modules_folder(path) && (name == PACKAGE || is_makefile(path))
}

pub(super) fn is_makefile(path: &str) -> bool {
    !has_modules_folder(path) && MAKEFILES.contains(&name_of(path))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Runner {
    /// Runs a script and nothing else.
    Script,
    /// Runs a script, a program of a package or a source file.
    Any,
    Make,
}

pub(super) struct Command {
    runner: Runner,
    pub(super) name: String,
}

/// The commands of one code span. A span with a quote, a change of the folder or a flag that names another package gives none.
pub(super) fn named(span: &str) -> Vec<Command> {
    let is_unsure = |word: &str| {
        matches!(word, "cd" | "pushd")
            || ELSEWHERE.iter().any(|flag| {
                word.strip_prefix(flag)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
            })
    };
    if !["run", "make"].iter().any(|word| span.contains(word))
        || span.contains(['"', '\'', '\\', '`'])
        || span.split_whitespace().any(is_unsure)
    {
        return Vec::new();
    }
    span.split(['&', ';', '|']).filter_map(command).collect()
}

fn command(part: &str) -> Option<Command> {
    let mut words = part
        .split_whitespace()
        .take_while(|word| !word.starts_with('#'))
        .skip_while(|word| *word == "$" || word.contains('='));
    let runner = match words.next()? {
        "npm" | "pnpm" => Runner::Script,
        "bun" | "yarn" => Runner::Any,
        "make" => Runner::Make,
        _ => return None,
    };
    if runner != Runner::Make && words.next()? != "run" {
        return None;
    }
    let name = words.next()?;
    let is_plain =
        |sign: char| sign.is_ascii_alphanumeric() || matches!(sign, ':' | '_' | '-' | '.');
    let is_end = |sign: char| sign.is_ascii_alphanumeric();
    let is_file = runner == Runner::Any && name.contains('.');
    (name.chars().all(is_plain) && name.starts_with(is_end) && name.ends_with(is_end) && !is_file)
        .then(|| Command {
            runner,
            name: name.to_owned(),
        })
}

struct Manifest {
    folder: String,
    /// `None` for a file that is not read in full, so it can hold each name.
    held: Option<Held>,
}

enum Held {
    Scripts {
        scripts: BTreeSet<String>,
        packages: BTreeSet<String>,
    },
    Makefile(String),
}

#[derive(Default)]
pub(super) struct Manifests {
    packages: Vec<Manifest>,
    makefiles: Vec<Manifest>,
    /// The programs of all installed packages, or `None` when no lock file tells them.
    programs: Option<BTreeSet<String>>,
}

fn keys(value: Option<&Value>) -> impl Iterator<Item = String> {
    let map = value.and_then(Value::as_object);
    map.into_iter().flat_map(|map| map.keys().cloned())
}

fn scripts(text: &str) -> Option<Held> {
    let body: Value = serde_json::from_str(text).ok()?;
    body.as_object()?;
    let packages = [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
        "bin",
    ];
    Some(Held::Scripts {
        scripts: keys(body.get("scripts")).collect(),
        packages: packages
            .iter()
            .flat_map(|part| keys(body.get(*part)))
            .collect(),
    })
}

/// No grammar for Make is at hand, so a text that can make targets by a rule or from another file counts as not read.
fn makefile(text: &str) -> Option<Held> {
    let can_hold_more = |line: &str| {
        let first = line.split_whitespace().next().unwrap_or_default();
        let head = line.split(':').next().unwrap_or_default();
        matches!(first, "include" | "-include" | "sinclude")
            || line.contains(['%'])
            || line.contains("eval")
            || line.contains(".DEFAULT")
            || line.contains(':') && head.contains('$') && !head.contains('=')
    };
    let mut lines = text.lines().filter(|line| !line.starts_with('\t'));
    (!lines.any(can_hold_more)).then(|| Held::Makefile(text.to_owned()))
}

fn programs(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (name, value) in map {
                if name == "bin" {
                    found.extend(keys(Some(value)));
                }
                programs(value, found);
            }
        }
        Value::Array(values) => {
            let name = values.first().and_then(Value::as_str).unwrap_or_default();
            let has_one = |value: &Value| {
                value.get("bin").is_some_and(|bin| !bin.is_object())
                    || value.get("binDir").is_some()
            };
            if values.iter().any(has_one) {
                let name = name.trim_start_matches('@');
                let name = name.split('@').next().unwrap_or_default();
                found.insert(name_of(name).to_owned());
            }
            values.iter().for_each(|value| programs(value, found));
        }
        _ => {}
    }
}

impl Manifests {
    pub(super) fn of(world: &World<'_>) -> Manifests {
        let mut all = Manifests::default();
        for path in &world.files {
            if is_manifest(path) {
                let read = if is_makefile(path) { makefile } else { scripts };
                let manifest = Manifest {
                    folder: folder_of(path).to_owned(),
                    held: world.text(path).and_then(|text| read(&text)),
                };
                if is_makefile(path) {
                    all.makefiles.push(manifest);
                } else {
                    all.packages.push(manifest);
                }
            } else if name_of(path) == LOCK && !has_modules_folder(path) {
                let options = ParseOptions::default();
                let lock = world
                    .text(path)
                    .and_then(|text| parse_to_serde_value::<Value>(&text, &options).ok());
                if let Some(lock) = lock {
                    programs(&lock, all.programs.get_or_insert_default());
                }
            }
        }
        all
    }

    /// The manifests above the document, beside it and below the nearest folder that holds one.
    fn near(&self, runner: Runner, document: &str) -> Vec<&Manifest> {
        let all = match runner {
            Runner::Make => &self.makefiles,
            Runner::Script | Runner::Any => &self.packages,
        };
        let holds = |outer: &str, inner: &str| {
            outer.is_empty()
                || inner
                    .strip_prefix(outer)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        let folder = folder_of(document);
        let above = all.iter().map(|one| one.folder.as_str());
        let home = above
            .filter(|outer| holds(outer, folder))
            .max_by_key(|outer| outer.len())
            .unwrap_or_default();
        all.iter()
            .filter(|one| holds(&one.folder, home) || holds(home, &one.folder))
            .collect()
    }

    /// Whether every manifest near the document is read and none holds the name. `had` tells that the base held it.
    pub(super) fn lack(
        &self,
        world: &World<'_>,
        document: &str,
        command: &Command,
        had: impl Fn() -> bool,
    ) -> bool {
        let Command { runner, name } = command;
        let near = self.near(*runner, document);
        let is_source = || {
            near.iter().any(|one| {
                let beside = super::beside(&one.folder, name);
                world.has(&beside)
                    || SOURCES
                        .iter()
                        .any(|end| world.files.contains(format!("{beside}.{end}").as_str()))
            })
        };
        let is_program = || {
            let is_package = near.iter().any(|one| {
                matches!(&one.held, Some(Held::Scripts { packages, .. }) if packages.contains(name))
            });
            let is_known = self.programs.as_ref().map(|all| all.contains(name));
            is_package || is_known.unwrap_or_else(|| !name.contains(':') && !had())
        };
        !near.is_empty()
            && near
                .iter()
                .all(|one| one.held.as_ref().is_some_and(|held| !held.has(name)))
            && match runner {
                Runner::Script => name != "env" && name != "start",
                Runner::Any => !is_source() && !is_program(),
                Runner::Make => !is_source(),
            }
    }

    pub(super) fn hold(&self, document: &str, command: &Command) -> bool {
        self.near(command.runner, document).iter().any(|one| {
            one.held
                .as_ref()
                .is_some_and(|held| held.has(&command.name))
        })
    }
}

impl Held {
    fn has(&self, name: &str) -> bool {
        match self {
            Held::Scripts { scripts, .. } => scripts.contains(name),
            // The word anywhere in the file, so a target is never missed and a removed one can be.
            Held::Makefile(text) => text
                .split(|sign: char| !sign.is_alphanumeric() && !matches!(sign, '_' | '-' | '.'))
                .any(|word| word.trim_end_matches('.') == name),
        }
    }
}
