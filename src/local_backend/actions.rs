//! A step of an action of another repository, and a step whose shell is another language.
use super::commands::{STARTS, Shell, names};
use super::paths::{self, join};
use yaml_serde::Value;

/// Actions that run `docker compose up`.
const COMPOSE_ACTIONS: [&str; 2] = ["hoverkraft-tech/compose-action", "isbang/compose-action"];
/// Runs Cypress, after the commands of these inputs.
const CYPRESS_ACTION: &str = "cypress-io/github-action";
const CYPRESS_COMMANDS: [&str; 3] = ["build", "start", "command"];

pub(super) fn is_posix(shell: &str) -> bool {
    let program = shell.split_whitespace().next().unwrap_or_default();
    ["bash", "sh"].contains(&program)
}

pub(super) fn other_language(shell: &mut Shell<'_>, run: &str, file: &str) {
    shell.started.runs = true;
    let anywhere = |(tool, verb): &(&str, &str)| names(run, tool) && names(run, verb);
    if STARTS.iter().any(anywhere) {
        shell.named(file);
    }
}

pub(super) fn external(
    shell: &mut Shell<'_>,
    uses: &str,
    with: Option<&Value>,
    inherited: &Option<String>,
    file: &str,
) {
    let action = uses.split('@').next().unwrap_or(uses);
    if COMPOSE_ACTIONS.contains(&action) {
        shell.started.appwrite = true;
        return;
    }
    let input = |name: &str| with?.get(name)?.as_str();
    if action == CYPRESS_ACTION {
        let mut dir = match input("working-directory") {
            Some(folder) => join("", &paths::expanded(folder)),
            None => inherited.clone().map(|_| String::new()),
        };
        for name in CYPRESS_COMMANDS {
            if let Some(command) = input(name) {
                shell.run(command, dir.clone(), file, 0);
            }
        }
        shell.program(&["cypress".to_owned()], &mut dir, file, 0);
        return;
    }
    if action.contains("compose") {
        shell.unknown(file);
    }
    let inputs = with.and_then(Value::as_mapping).into_iter().flatten();
    for text in inputs.filter_map(|(_, value)| value.as_str()) {
        shell.probe(text, inherited, file, 0);
    }
}
