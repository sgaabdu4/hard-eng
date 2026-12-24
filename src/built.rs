//! Packages of a workspace that others use through a build that no commit holds.

use crate::git;
use crate::graph::{self, ONE_PACKAGE};
use crate::work::{self, CheckError};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Output};

/// The packages that `files` can load whose own entry file is not there and that have a script `build`.
pub(crate) fn missing(root: &Path, files: &BTreeSet<&str>) -> BTreeSet<String> {
    let all = graph::packages(root);
    let owners = files
        .iter()
        .filter_map(|file| graph::owner(all.iter(), file));
    let mut found = graph::with_dependencies(root, &owners.cloned().collect()).unwrap_or_default();
    found.retain(|package| {
        let manifest = git::read_project_file(root, &inside(package, "package.json"));
        let manifest: Option<Value> = manifest.and_then(|text| serde_json::from_slice(&text).ok());
        manifest.is_some_and(|manifest| {
            manifest["scripts"]["build"].is_string()
                && entries(&manifest)
                    .iter()
                    .any(|entry| !is_there(root, &inside(package, entry)))
        })
    });
    found
}

/// Runs the script `build` of each package, a package after those that it depends on. `false`: one did not end well.
pub(crate) fn build(
    root: &Path,
    bun: &Path,
    packages: &BTreeSet<String>,
    start: impl FnOnce(Command) -> std::io::Result<Output>,
) -> Result<bool, CheckError> {
    let mut command = work::tool_command(bun, root);
    command.arg("run");
    for package in packages.iter().filter(|package| *package != ONE_PACKAGE) {
        command.arg(format!("--filter=./{package}"));
    }
    command.arg("build");
    let output = start(command).map_err(work::bun_error)?;
    Ok(output.status.success())
}

pub(crate) fn fault(packages: &BTreeSet<String>, commit: &str) -> String {
    format!(
        "the script build of {} did not end well at the commit {commit}. Next step: check out that commit in another folder with git worktree add, install its packages, and run the script there to see the reason.",
        shown(packages)
    )
}

pub(crate) fn shown(packages: &BTreeSet<String>) -> String {
    let names: Vec<&str> = packages.iter().map(|one| graph::shown(one)).collect();
    names.join(", ")
}

fn inside(package: &str, file: &str) -> String {
    if package == ONE_PACKAGE {
        file.to_owned()
    } else {
        format!("{package}/{file}")
    }
}

/// The files that other packages get from this one, without the types and without what stands after a `*`.
fn entries(manifest: &Value) -> Vec<String> {
    let mut waiting = vec![&manifest["main"], &manifest["module"], &manifest["exports"]];
    let mut found = Vec::new();
    while let Some(value) = waiting.pop() {
        match value {
            Value::String(path) if !path.ends_with(".d.ts") => {
                let path = path.split('*').next().unwrap_or_default();
                found.push(
                    path.trim_start_matches("./")
                        .trim_end_matches('/')
                        .to_owned(),
                );
            }
            Value::Array(more) => waiting.extend(more),
            Value::Object(more) => waiting.extend(more.values()),
            _ => {}
        }
    }
    found.retain(|path| !path.is_empty());
    found
}

fn is_there(root: &Path, entry: &str) -> bool {
    let ends = ["", ".js", ".ts", ".tsx", ".mjs", ".cjs", ".json"];
    ends.iter()
        .any(|end| root.join(format!("{entry}{end}")).exists())
}

#[cfg(test)]
mod tests {
    use super::entries;
    use serde_json::json;

    #[test]
    fn the_entry_files_of_a_package_are_read_in_each_form() {
        let manifest = json!({
            "main": "./dist/index.js", "module": "dist/index.mjs", "types": "dist/index.d.ts",
            "exports": {
                ".": {"types": "./dist/index.d.ts", "import": ["./dist/a.js"], "default": null},
                "./parts/*": "./out/*.js", "./all/*": "./*"
            }
        });
        let mut found = entries(&manifest);
        found.sort();
        assert_eq!(
            found,
            ["dist/a.js", "dist/index.js", "dist/index.mjs", "out"]
        );
        assert!(entries(&json!({"name": "a"})).is_empty());
    }
}
