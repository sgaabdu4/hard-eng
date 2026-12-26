//! The package scripts that a command of a package manager or a task runner starts.

use super::{At, NOT_SCRIPTS, Walk, base, option};
use crate::graph::folder_of;
use crate::recordings::{joined, upload};
use crate::work::has_modules_folder;
use serde_json::Value;

impl Walk<'_> {
    pub(super) fn manifest(&self, folder: &str) -> Option<Value> {
        let path = joined(folder, "package.json")?;
        serde_json::from_str(&self.project.text(&path)?).ok()
    }

    /// The folders of all packages, out of installed folders.
    pub(super) fn packages(&self) -> Vec<String> {
        let found = self.project.named(|name| name == "package.json");
        found.map(|path| folder_of(path).to_owned()).collect()
    }

    /// The package of the folder where the command runs.
    pub(super) fn nearest(&self, at: &At) -> Vec<String> {
        let Some(mut folder) = at.folder.as_deref() else {
            return self.packages();
        };
        loop {
            if joined(folder, "package.json").is_some_and(|path| self.project.has(&path)) {
                return vec![folder.to_owned()];
            }
            if folder.is_empty() {
                return Vec::new();
            }
            folder = folder_of(folder);
        }
    }

    /// The packages that a filter picks. A filter that is not a name or a folder picks all.
    pub(super) fn filtered(&self, filters: &[&str], at: &At) -> Vec<String> {
        let all = self.packages();
        let picked: Vec<String> = all
            .iter()
            .filter(|folder| {
                let name = self.manifest(folder);
                let name = name.as_ref().and_then(|found| found["name"].as_str());
                filters.iter().any(|filter| {
                    let path = at.folder.as_deref().and_then(|from| joined(from, filter));
                    name == Some(*filter) || path.as_deref() == Some(folder.as_str())
                })
            })
            .cloned()
            .collect();
        if picked.is_empty() { all } else { picked }
    }

    /// The name, or with a `*` the scripts of the nearest package that it matches.
    pub(super) fn matched(&self, name: &str, at: &At) -> Vec<String> {
        if !name.contains('*') {
            return vec![name.to_owned()];
        }
        let manifests = self.nearest(at).into_iter();
        let manifests = manifests.filter_map(|folder| self.manifest(&folder));
        manifests
            .filter_map(|found| found["scripts"].as_object().cloned())
            .flat_map(|scripts| scripts.into_iter().map(|(script, _)| script))
            .filter(|script| upload::like(name, script))
            .collect()
    }

    pub(super) fn script(&mut self, name: &str, folders: Vec<String>, at: &At, depth: usize) {
        for folder in folders {
            if has_modules_folder(&folder) {
                continue;
            }
            let manifest = self.manifest(&folder);
            let Some(text) = manifest
                .as_ref()
                .and_then(|found| found["scripts"][name].as_str())
            else {
                continue;
            };
            if !self.seen.insert((folder.clone(), name.to_owned())) {
                continue;
            }
            let inner = At {
                folder: Some(folder.clone()),
                outputs: at.outputs.clone(),
            };
            self.run(text, &inner, depth + 1);
            self.seen.remove(&(folder, name.to_owned()));
        }
    }

    pub(super) fn package(&mut self, manager: &str, words: &[String], at: &At, depth: usize) {
        let mut at = at.clone();
        let mut filters = Vec::new();
        let mut is_each = false;
        let mut is_run = false;
        let mut rest = words.iter().enumerate();
        while let Some((place, word)) = rest.next() {
            let after = words.get(place + 1..).unwrap_or_default();
            let (flag, joined_value) = match word.split_once('=') {
                Some((flag, value)) if flag.starts_with('-') => (flag, Some(value)),
                _ => (word.as_str(), None),
            };
            let mut value = || joined_value.or_else(|| rest.next().map(|(_, it)| it.as_str()));
            match flag {
                "-C" | "--dir" | "--prefix" | "--cwd" => {
                    let to = value();
                    at.folder = at.folder.zip(to).and_then(|(from, to)| joined(&from, to));
                }
                "-F" | "--filter" | "-w" | "--workspace" => filters.extend(value()),
                "-r" | "--recursive" | "--workspaces" | "-ws" => is_each = true,
                // The options of `foreach` and their values stand before its command.
                "foreach" => {
                    is_each = true;
                    let is_command = |it: &String| it == "run" || it == "exec";
                    while rest.clone().next().is_some_and(|(_, it)| !is_command(it)) {
                        rest.next();
                    }
                }
                "--workspace-concurrency" | "--resume-from" | "--reporter" | "--loglevel" => {
                    value();
                }
                _ if flag.starts_with('-') => {}
                "run" | "run-script" => is_run = true,
                "workspaces" => {}
                "workspace" if manager == "yarn" => filters.extend(value()),
                "playwright" if after.first().is_some_and(|next| next == "test") => {
                    self.playwright(after, &at);
                    return;
                }
                name => {
                    let is_script = is_run
                        || match manager {
                            "npm" => matches!(name, "test" | "t" | "start"),
                            "bun" => name != "test" && !NOT_SCRIPTS.contains(&name),
                            _ => !NOT_SCRIPTS.contains(&name),
                        };
                    if !is_script {
                        // `npm exec -- playwright test` and the like.
                        if let Some(place) = after.iter().position(|it| base(it) == "playwright")
                            && let Some(run) = after.get(place + 1..)
                            && run.first().is_some_and(|next| next == "test")
                        {
                            self.playwright(run, &at);
                        }
                        return;
                    }
                    let name = if name == "t" { "test" } else { name };
                    // npm takes its own options also after the name of the script.
                    if manager == "npm" {
                        let own = after.split(|word| word == "--").next().unwrap_or_default();
                        filters.extend(option(own, &["-w", "--workspace"]));
                        is_each |= own
                            .iter()
                            .any(|word| word == "--workspaces" || word == "-ws");
                    }
                    let folders = if is_each || filters.contains(&"*") {
                        self.packages()
                    } else if filters.is_empty() {
                        self.nearest(&at)
                    } else {
                        self.filtered(&filters, &at)
                    };
                    self.script(name, folders, &at, depth);
                    return;
                }
            }
        }
    }

    pub(super) fn turbo(&mut self, words: &[String], at: &At, depth: usize) {
        let filter = option(words, &["--filter", "-F"]);
        let folders = match filter {
            Some(filter) => self.filtered(&[filter], at),
            None => self.packages(),
        };
        let tasks = words.iter().take_while(|word| *word != "--");
        for task in tasks.filter(|word| !word.starts_with('-') && *word != "run") {
            self.script(task, folders.clone(), at, depth);
        }
    }
}
