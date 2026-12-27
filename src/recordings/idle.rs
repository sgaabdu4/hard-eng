//! Rule `script-does-nothing`: a change leaves a script that proves something with a program that can fail.

use super::Finding;
use crate::git::{self, Change};
use crate::work::has_modules_folder;
use serde_json::Value;
use std::path::Path;

const RULE: &str = "script-does-nothing";
const MANIFEST: &str = "package.json";
/// These end well whatever they are given.
const IDLE: [&str; 5] = ["true", ":", "echo", "printf", "sleep"];

/// Hard Eng and the workflows start these to prove something.
fn is_proof(name: &str) -> bool {
    let first = name.split([':', '-', '_']).next().unwrap_or(name);
    [
        "test",
        "tests",
        "e2e",
        "build",
        "check",
        "lint",
        "typecheck",
        "verify",
    ]
    .contains(&first)
}

pub(super) fn findings(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<Finding>, git::GitError> {
    let mut found = Vec::new();
    let is_manifest = |change: &&Change| {
        let name = change.path.rsplit('/').next().unwrap_or(&change.path);
        name == MANIFEST && !change.deleted && !has_modules_folder(&change.path)
    };
    for change in changes.iter().filter(is_manifest) {
        let path = &change.path;
        let Some(text) = git::project_text(root, path) else {
            continue;
        };
        let Some(old) = git::file_at(root, base, path)? else {
            continue;
        };
        let read = |text: &[u8]| serde_json::from_slice::<Value>(text).unwrap_or_default();
        let (now, old) = (read(text.as_bytes()), read(&old));
        for (name, script) in now["scripts"].as_object().into_iter().flatten() {
            let (Some(script), Some(before)) = (script.as_str(), old["scripts"][name].as_str())
            else {
                continue;
            };
            if script == before || !is_proof(name) {
                continue;
            }
            let Some(why) = lost(before, script) else {
                continue;
            };
            found.push(Finding {
                file: path.clone(),
                line: line_of(&text, name),
                rule: RULE,
                message: format!("the script `{name}` {why}"),
            });
        }
    }
    Ok(found)
}

fn line_of(text: &str, name: &str) -> u32 {
    let key = format!("\"{name}\"");
    let mut lines = (1..).zip(text.lines());
    lines.find(|(_, line)| line.contains("\"scripts\""));
    let line = lines.find(|(_, line)| line.trim_start().starts_with(&key));
    line.map_or(1, |(at, _)| at)
}

/// What the script proved at the base and does not prove any more.
fn lost(before: &str, now: &str) -> Option<&'static str> {
    if is_idle(now) && !is_idle(before) {
        return Some(
            "started a program at the base and starts none now, so it passes and proves nothing. Give it its program again, or remove the script and what it tested",
        );
    }
    if is_forgiven(now) && !is_forgiven(before) {
        return Some(
            "now ends well when its program fails. Take out what follows the program, and repair what fails",
        );
    }
    None
}

/// Whether no program of the text can fail.
fn is_idle(text: &str) -> bool {
    let text = text.trim();
    let programs = crate::guard::programs(text);
    // Nothing behind an `exit` at the start runs.
    let is_left = programs
        .first()
        .is_some_and(|words| words == &["exit", "0"]);
    if is_left && text.starts_with("exit") {
        return true;
    }
    programs.iter().all(|words| {
        let mut words = words.iter().map(String::as_str);
        match words.next() {
            None => true,
            Some("exit") => words.next() == Some("0"),
            // Its text is among the programs too.
            Some("sh" | "bash") if words.next() == Some("-c") => {
                !words.next().is_some_and(|text| text.contains('$'))
            }
            Some(first) => IDLE.contains(&first),
        }
    })
}

/// Whether the last part of the text ends well and runs also after a failure, as in `a || true` and `a; exit 0`.
fn is_forgiven(text: &str) -> bool {
    let text = text.trim();
    let inside = text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'));
    let text = inside
        .filter(|text| !text.contains(['(', ')']))
        .unwrap_or(text);
    let mut quote = None;
    let mut last = None;
    let mut before = ' ';
    for (at, sign) in text.char_indices() {
        match quote {
            Some(open) if sign == open && before != '\\' => quote = None,
            Some(_) => {}
            None if matches!(sign, '\'' | '"') && before != '\\' => quote = Some(sign),
            None if sign == ';' || sign == '|' && before == '|' => last = Some((at, sign)),
            None => {}
        }
        before = sign;
    }
    let Some((at, sign)) = last else {
        return false;
    };
    let head = text.get(..at).unwrap_or_default();
    let rest = text.get(at + 1..).unwrap_or_default().trim();
    let ends_well = !rest.is_empty() && !rest.contains(')') && is_idle(rest);
    ends_well && (sign == '|' || !stops_by_itself(head))
}

/// Whether the text ends at a failure before its last part, as with `set -e` or `a || exit 1`.
fn stops_by_itself(text: &str) -> bool {
    crate::guard::programs(text).iter().any(|words| {
        let mut words = words.iter().map(String::as_str);
        match words.next() {
            Some("exit") => words.next() != Some("0"),
            Some("set") => words.any(|word| {
                word == "errexit"
                    || word.starts_with('-') && !word.starts_with("--") && word.contains('e')
            }),
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::lost;

    #[test]
    fn a_script_that_proves_less_is_told_from_one_that_only_changes() {
        let build = "next build";
        let rows = [
            (build, "true", true),
            (build, ":", true),
            (build, "", true),
            (build, "exit 0", true),
            (build, "echo built", true),
            (build, "echo a && true", true),
            (build, "next build || true", true),
            (build, "next build || echo failed", true),
            (build, "next build; exit 0", true),
            (build, "exit 0; next build", true),
            (build, "exit 0 && next build", true),
            (build, "bash -c 'true'", true),
            (build, "(next build || true)", true),
            (build, "set -x; next build; echo built", true),
            (build, "set -e; next build || true", true),
            (build, "vite build", false),
            (build, "next build && echo done", false),
            (build, "next build || (echo failed && exit 1)", false),
            (build, "next build || exit 1", false),
            (build, "next build --name 'a; true'", false),
            ("true", "true ", false),
            ("next build || true", "vite build || true", false),
            (build, "set -e; next build; echo built", false),
            (build, "set -euo pipefail; next build; echo built", false),
            (build, "set -o errexit; next build; echo built", false),
            (build, "next build || exit 1; echo built", false),
            (build, "bash -c 'next build'", false),
            (build, "bash -c \"$BUILD\"", false),
            (build, "(next build) && (echo built)", false),
            (build, "next build; code=$?; echo done; exit $code", false),
            // A filter can leave tests to a script or a job of their own.
            (
                "playwright test",
                "playwright test --grep-invert @slow",
                false,
            ),
        ];
        for (before, now, wanted) in rows {
            assert_eq!(lost(before, now).is_some(), wanted, "{now}");
        }
    }
}
