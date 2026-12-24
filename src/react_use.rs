use crate::git;
use crate::test_calls::{NotParsed, parsed};
use serde_json::Value;
use std::path::Path;
use tree_sitter::Node;

/// The rules that say a fault only of code for React. In other code they call correct lines a fault.
const REACT_ONLY: [&str; 27] = [
    "checked-requires-onchange-or-readonly",
    "error-boundaries",
    "forward-ref-uses-ref",
    "globals",
    "jsx-key",
    "jsx-props-no-spread-multi",
    "no-children-prop",
    "no-danger-with-children",
    "no-deriving-state-in-effects",
    "no-did-mount-set-state",
    "no-did-update-set-state",
    "no-direct-mutation-state",
    "no-find-dom-node",
    "no-is-mounted",
    "no-redundant-should-component-update",
    "no-render-return-value",
    "no-string-refs",
    "no-this-in-sfc",
    "no-unsafe",
    "no-unstable-nested-components",
    "no-will-update-set-state",
    "require-render-return",
    "rules-of-hooks",
    "set-state-in-render",
    "static-components",
    "use-memo",
    "void-use-memo",
];
const RULE: &str = "react-hooks(rules-of-hooks)";
const NAMED: &str = "React Hook \"use\" ";

/// The lint report without its React findings in code that has no React, and without its hook
/// findings about a function `use` that is not the one of React, such as the last step of a test
/// fixture. `None`: the report stays as it is.
pub(crate) fn without_wrong_react(root: &Path, report: &[u8]) -> Option<Vec<u8>> {
    let mut report: Value = serde_json::from_slice(report).ok()?;
    let findings = report["diagnostics"].as_array_mut()?;
    let before = findings.len();
    findings.retain(|finding| {
        !is_without_react(root, finding).unwrap_or(false)
            && !is_other_use(root, finding).unwrap_or(false)
    });
    (findings.len() < before)
        .then(|| serde_json::to_vec(&report).ok())
        .flatten()
}

fn is_without_react(root: &Path, finding: &Value) -> Option<bool> {
    let (plugin, rule) = finding["code"].as_str()?.split_once('(')?;
    if !plugin.starts_with("react") || !REACT_ONLY.contains(&rule.trim_end_matches(')')) {
        return Some(false);
    }
    let file = finding["filename"].as_str()?;
    let source = String::from_utf8(git::read_project_file(root, file)?).ok()?;
    let names_react = source.contains("\"react\"") || source.contains("'react'");
    Some(!names_react && !has_react(root, file)?)
}

/// Whether the nearest `package.json` above the file names `react`.
fn has_react(root: &Path, file: &str) -> Option<bool> {
    let mut folders = Path::new(file).ancestors().skip(1);
    let bytes = folders.find_map(|folder| {
        let manifest = folder.join("package.json");
        git::read_project_file(root, manifest.to_str()?)
    })?;
    let manifest: Value = serde_json::from_slice(&bytes).ok()?;
    let tables = [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ];
    Some(
        tables
            .iter()
            .any(|table| manifest[*table].get("react").is_some()),
    )
}

fn is_other_use(root: &Path, finding: &Value) -> Option<bool> {
    if finding["code"] != RULE || !finding["message"].as_str()?.starts_with(NAMED) {
        return Some(false);
    }
    let file = finding["filename"].as_str()?;
    let source = String::from_utf8(git::read_project_file(root, file)?).ok()?;
    let start = usize::try_from(finding["labels"][0]["span"]["offset"].as_u64()?).ok()?;
    let callee = source.get(start..)?.split('(').next()?.trim();
    is_of_react(file, &source, callee).ok().map(|found| !found)
}

/// Whether `callee`, which is `use` or `<name>.use`, is a name that the file takes from React.
fn is_of_react(file: &str, source: &str, callee: &str) -> Result<bool, NotParsed> {
    let tree = parsed(file, source)?;
    let text = |node: Node<'_>| source.get(node.byte_range()).unwrap_or_default();
    let is_react = |part: &str| part.trim_matches(['"', '\'', '`']) == "react";
    let owner = callee.strip_suffix(".use").map_or("use", str::trim_end);
    let mut waiting = vec![tree.root_node()];
    while let Some(node) = waiting.pop() {
        let found = match node.kind() {
            "import_statement" => {
                node.child_by_field_name("source")
                    .is_some_and(|from| is_react(text(from)))
                    && holds(node, source, owner)
            }
            "variable_declarator" => {
                let value = node
                    .child_by_field_name("value")
                    .map(text)
                    .unwrap_or_default();
                let mut words = value.split(|one: char| !one.is_alphanumeric());
                words.any(|word| word.eq_ignore_ascii_case("react"))
                    && node
                        .child_by_field_name("name")
                        .is_some_and(|name| holds(name, source, owner))
            }
            _ => false,
        };
        if found {
            return Ok(true);
        }
        waiting.extend(node.named_children(&mut node.walk()));
    }
    Ok(false)
}

fn holds(node: Node<'_>, source: &str, name: &str) -> bool {
    let mut waiting = vec![node];
    while let Some(node) = waiting.pop() {
        if node.named_child_count() == 0 && source.get(node.byte_range()) == Some(name) {
            return true;
        }
        waiting.extend(node.named_children(&mut node.walk()));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{NotParsed, is_of_react};

    #[test]
    fn each_rule_that_is_only_for_react_has_its_two_examples() -> serde_json::Result<()> {
        let cases: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(include_str!("../tests/data/react_lint_cases.json"))?;
        let mut named: Vec<String> = super::REACT_ONLY
            .iter()
            .map(|rule| format!("react/{rule}"))
            .collect();
        named.sort_unstable();
        assert_eq!(named, cases.keys().cloned().collect::<Vec<_>>());
        Ok(())
    }

    #[test]
    fn only_a_use_that_the_file_takes_from_react_is_a_hook() -> Result<(), NotParsed> {
        for (source, callee) in [
            ("import { use } from \"react\";", "use"),
            ("import React, { useState, use } from 'react';", "use"),
            ("import * as React from \"react\";", "React.use"),
            ("import R from \"react\";", "R.use"),
            (
                "import * as React from \"react\";\nconst { use } = React;",
                "use",
            ),
            ("const { use } = require(\"react\");", "use"),
            ("const All = require(\"react\");", "All.use"),
        ] {
            assert!(is_of_react("a.tsx", source, callee)?, "{source}");
        }
        for (source, callee) in [
            ("import { test } from \"@playwright/test\";", "use"),
            (
                "import { useState } from \"react\";\nexport const a = async (use: () => void) => use();",
                "use",
            ),
            ("import * as React from \"react\";", "App.use"),
            ("import { use } from \"chai\";", "use"),
            ("const { use } = require(\"chai\");", "use"),
        ] {
            assert!(!is_of_react("a.tsx", source, callee)?, "{source}");
        }
        assert_eq!(
            is_of_react("a.tsx", "import { use from", "use"),
            Err(NotParsed)
        );
        Ok(())
    }
}
