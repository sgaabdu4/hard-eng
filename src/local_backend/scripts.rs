//! The scripts of `package.json` that a command of a package manager runs.
use super::commands::{Shell, from_operand};
use super::paths::{self, join};
use crate::graph;
use crate::stack::find::{split, upward};
use serde_json::Value;

const PACKAGE: &str = "package.json";
const FOLDER_FLAGS: [&str; 4] = ["--cwd", "--dir", "--prefix", "-C"];
const WORKSPACE_FLAGS: [&str; 4] = ["--filter", "--workspace", "-F", "-w"];
const EVERY_WORKSPACE: [&str; 3] = ["--recursive", "--workspaces", "-r"];

impl Shell<'_> {
    /// The `package.json` files that a script call can mean, with their folders.
    fn manifests(&self, folder: Option<&str>) -> Vec<(String, Value)> {
        let found: Vec<String> = match folder {
            Some(folder) => upward(folder)
                .map(|at| graph::join(at, PACKAGE))
                .find(|path| self.files.contains(path))
                .into_iter()
                .collect(),
            None => self
                .files
                .iter()
                .filter(|path| split(path).1 == PACKAGE)
                .cloned()
                .collect(),
        };
        found
            .iter()
            .filter_map(|path| {
                let manifest = serde_json::from_str(&self.read(path)?).ok()?;
                Some((split(path).0.to_owned(), manifest))
            })
            .collect()
    }

    pub(super) fn package(
        &mut self,
        tool: &str,
        words: &[String],
        dir: &mut Option<String>,
        file: &str,
        depth: u32,
    ) {
        let mut folder = dir.clone();
        let mut is_every = false;
        let mut operands = Vec::new();
        let mut at = 0;
        while let Some(word) = words.get(at) {
            if word == "--" {
                break;
            }
            let (flag, value) = match word.split_once('=') {
                Some((flag, value)) => (flag, Some(value)),
                None => (word.as_str(), None),
            };
            let takes_value = FOLDER_FLAGS.contains(&flag) || WORKSPACE_FLAGS.contains(&flag);
            if FOLDER_FLAGS.contains(&flag) {
                let to = value.or_else(|| words.get(at + 1).map(String::as_str));
                folder = folder.and_then(|folder| join(&folder, to?));
            }
            is_every |= WORKSPACE_FLAGS.contains(&flag) || EVERY_WORKSPACE.contains(&flag);
            if !word.starts_with('-') {
                operands.push(at);
            }
            at += if takes_value && value.is_none() { 2 } else { 1 };
        }
        let mut operands = operands.into_iter();
        let Some(mut at) = operands.next() else {
            return;
        };
        let mut name = words.get(at).map_or("", String::as_str);
        if matches!(name, "x" | "dlx" | "exec") {
            let after = words.get(at + 1..).unwrap_or_default();
            let after = after.iter().skip_while(|word| *word == "--");
            let after: Vec<String> = after.cloned().collect();
            return self.program(from_operand(&after, &[]), &mut folder, file, depth);
        }
        // `yarn workspaces foreach` picks its packages with words of its own.
        if name == "workspaces" {
            return self.unknown(file);
        }
        if name == "workspace" {
            is_every = true;
            operands.next();
        }
        if matches!(name, "run" | "run-script" | "workspace") {
            let Some(next) = operands.next() else { return };
            at = next;
            name = words.get(at).map_or("", String::as_str);
        } else if tool == "npm" && !matches!(name, "restart" | "start" | "stop" | "t" | "test")
            || tool == "bun" && name == "test"
        {
            return;
        }
        if name == "t" {
            name = "test";
        }
        if paths::is_built_at_run_time(name) {
            return self.unknown(file);
        }
        if folder.is_none() && !is_every {
            return self.unknown(file);
        }
        let folder = folder.filter(|_| !is_every);
        let mut is_script = false;
        for (at, manifest) in self.manifests(folder.as_deref()) {
            let script = |name: &str| manifest.get("scripts")?.get(name)?.as_str();
            let Some(body) = script(name) else { continue };
            is_script = true;
            self.started.runs = true;
            let path = graph::join(&at, PACKAGE);
            if let Some(before) = script(&format!("pre{name}")) {
                self.run(before, Some(at.clone()), &path, depth + 1);
            }
            self.run(body, Some(at.clone()), &path, depth + 1);
        }
        // With no script of that name these tools run a program of the packages.
        if !is_script {
            self.program(words.get(at..).unwrap_or_default(), dir, file, depth);
        }
    }
}
