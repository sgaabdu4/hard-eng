//! The commands that Codex refuses by itself. It reads them in a trusted project, before the person trusts any hook.

use crate::guard;
use serde_json::{Value, json};

pub(super) const FILE: &str = ".codex/rules/hard-eng.rules";

/// The programs that start the command after them.
const WRAPPERS: [&str; 4] = ["env", "command", "exec", "xargs"];

pub(super) fn text() -> String {
    [
        (
            json!(["gh", "pr", "merge"]),
            guard::GH_MERGE_STEP.to_owned(),
        ),
        (
            json!(["glab", "mr", ["merge", "accept"]]),
            guard::GLAB_MERGE_STEP.to_owned(),
        ),
        (
            json!(["git", "push", "--no-verify"]),
            guard::skip_step("--no-verify"),
        ),
        (
            json!([
                "git",
                "push",
                ["origin", "--force-with-lease", "--force", "-f"],
                "--no-verify"
            ]),
            guard::skip_step("--no-verify"),
        ),
        (
            json!(["git", "push", "-u", "origin", "--no-verify"]),
            guard::skip_step("--no-verify"),
        ),
        (
            json!([
                "git",
                "commit",
                ["--no-verify", "-n", "-nm", "-anm", "-an", "-na", "-nam"]
            ]),
            guard::skip_step("that option"),
        ),
        (
            json!([
                "git",
                "commit",
                ["--amend", "-a", "--all"],
                ["--no-verify", "-n"]
            ]),
            guard::skip_step("that option"),
        ),
        (
            json!(["git", "-c", ["core.hooksPath=/dev/null", "core.hooksPath="]]),
            guard::HOOKS_PATH_STEP.to_owned(),
        ),
    ]
    .map(|(pattern, why)| {
        let mut wrapped = vec![json!(WRAPPERS)];
        wrapped.extend(pattern.as_array().into_iter().flatten().cloned());
        rule(&pattern, &why) + &rule(&json!(wrapped), &why)
    })
    .concat()
}

fn rule(pattern: &Value, why: &str) -> String {
    format!(
        "prefix_rule(\n    pattern = {pattern},\n    decision = \"forbidden\",\n    justification = {},\n)\n",
        json!(why)
    )
}
