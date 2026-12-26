//! The test files that Playwright runs. Bun loads such a file too, and Playwright then refuses the call of `test`.

use super::impact::{literal, relative, script_grammar, visit};
use crate::work::has_modules_folder;
use fancy_regex::{Match, Regex};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use tree_sitter::Node;

const PLAYWRIGHT: &str = "@playwright/test";
const OTHERS: [&str; 4] = ["bun:test", "vitest", "@jest/globals", "node:test"];

/// Where a file takes a value named `test` from.
#[derive(Default)]
struct Sources {
    named: Vec<String>,
    has_other_runner: bool,
}

/// Every manifest counts, also one of a folder that is installed on its own and is no package of the project.
pub(crate) fn names_playwright<'a>(
    files: impl IntoIterator<Item = &'a String>,
    read: impl Fn(&str) -> Option<String>,
) -> bool {
    names(files, read, PLAYWRIGHT)
}

pub(crate) fn names<'a>(
    files: impl IntoIterator<Item = &'a String>,
    read: impl Fn(&str) -> Option<String>,
    package: &str,
) -> bool {
    files
        .into_iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json") && !has_modules_folder(file))
        .any(|file| read(file).is_some_and(|text| text.contains(package)))
}

/// The files of `tests` whose `test` comes from Playwright: from the package itself, or by relative paths through helper files.
pub(crate) fn played<'a>(
    files: &BTreeSet<String>,
    tests: impl Iterator<Item = &'a String>,
    read: impl Fn(&str) -> Option<String>,
) -> BTreeSet<String> {
    let tests: BTreeSet<&String> = tests.collect();
    let worth = worth_parsing(files, &tests, &read);
    let mut todo: Vec<String> = worth.keys().cloned().collect();
    let mut seen = BTreeSet::new();
    let mut takers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut reached = Vec::new();
    while let Some(file) = todo.pop() {
        if !seen.insert(file.clone()) {
            continue;
        }
        let Some(found) = worth.get(&file).and_then(|text| sources(&file, text)) else {
            continue;
        };
        if found.has_other_runner {
            continue;
        }
        for spec in &found.named {
            if spec == PLAYWRIGHT {
                reached.push(file.clone());
            }
            for helper in relative(files, &file, spec).into_iter().flatten() {
                takers.entry(helper.clone()).or_default().push(file.clone());
                todo.push(helper);
            }
        }
    }
    let mut played = BTreeSet::new();
    while let Some(file) = reached.pop() {
        if played.insert(file.clone()) {
            reached.extend(takers.remove(&file).into_iter().flatten());
        }
    }
    played.retain(|file| tests.contains(file));
    played
}

/// The files, with their texts, from which quoted relative paths lead to a file that holds the name of Playwright. A search of the text finds each path that a parser finds with a `test`, so no other file can take it from Playwright.
fn worth_parsing(
    files: &BTreeSet<String>,
    tests: &BTreeSet<&String>,
    read: impl Fn(&str) -> Option<String>,
) -> BTreeMap<String, String> {
    let mut todo: Vec<String> = tests.iter().map(|file| (*file).clone()).collect();
    let mut texts: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut takers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut reached = Vec::new();
    while let Some(file) = todo.pop() {
        if texts.contains_key(&file) {
            continue;
        }
        let text = read(&file);
        if let Some(text) = &text {
            if text.contains(PLAYWRIGHT) {
                reached.push(file.clone());
            }
            for spec in quoted_paths(text) {
                for helper in relative(files, &file, spec).into_iter().flatten() {
                    takers.entry(helper.clone()).or_default().push(file.clone());
                    todo.push(helper);
                }
            }
        }
        texts.insert(file, text);
    }
    let mut worth = BTreeMap::new();
    while let Some(file) = reached.pop() {
        if let Some(text) = texts.remove(&file).flatten() {
            worth.insert(file.clone(), text);
            reached.extend(takers.remove(&file).into_iter().flatten());
        }
    }
    worth
}

/// A whole import or export up to the quote of its path. No comment fits in, so its names are the ones that a parser reads.
static PLAIN: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let names = r"[\w$]+\s*,?\s*";
    let list = r"\{([\w$\s,]*)\}\s*";
    let whole =
        format!(r#"(?m)^[ \t]*(?:import|export)\s+(?:type\s+)?({names})?(?:{list})?from\s*['"]"#);
    Regex::new(&whole).ok()
});

/// What stands after each quote that a dot follows, up to the next quote of the same kind. An import that plainly takes other names than `test` is left out.
fn quoted_paths(text: &str) -> BTreeSet<&str> {
    let brings_test =
        |part: Option<Match<'_>>| part.is_some_and(|part| part.as_str().contains("test"));
    let others: BTreeSet<usize> = PLAIN
        .iter()
        .flat_map(|plain| plain.captures_iter(text).flatten())
        .filter(|found| !brings_test(found.get(1)) && !brings_test(found.get(2)))
        .filter_map(|found| found.get(0).map(|whole| whole.end()))
        .collect();
    let others = &others;
    let after = |quote: char| {
        text.match_indices(quote).filter_map(move |(at, _)| {
            let start = at + quote.len_utf8();
            let rest = text.get(start..)?;
            (rest.starts_with('.') && !others.contains(&start)).then_some(())?;
            rest.split_once(quote).map(|(path, _)| path)
        })
    };
    after('\'').chain(after('"')).collect()
}

fn sources(file: &str, text: &str) -> Option<Sources> {
    let mut found = Sources::default();
    let mut spaces = Vec::new();
    let mut with_test = BTreeSet::new();
    let of = |node: Node<'_>| text.get(node.byte_range());
    visit(text, script_grammar(file), |node| {
        let (source, takes) = match node.kind() {
            "import_statement" | "export_statement" => {
                let Some(source) = node.child_by_field_name("source") else {
                    return Some(());
                };
                (source, takes_test(node, text))
            }
            "variable_declarator" => {
                let Some(source) = required(node, text) else {
                    return Some(());
                };
                (source, takes_test(node.child_by_field_name("name")?, text))
            }
            "member_expression" => {
                let of_child = |name| node.child_by_field_name(name).and_then(of);
                if of_child("property") == Some("test") {
                    with_test.extend(of_child("object"));
                }
                return Some(());
            }
            _ => return Some(()),
        };
        if let Some(spec) = of(source).and_then(literal) {
            found.has_other_runner |= OTHERS.contains(&spec);
            if takes {
                found.named.push(spec.to_owned());
            }
            if let Some(space) = namespace(node).and_then(of) {
                spaces.push((space, spec));
            }
        }
        Some(())
    })?;
    let used = spaces.iter().filter(|(space, _)| with_test.contains(space));
    found.named.extend(used.map(|(_, spec)| (*spec).to_owned()));
    Some(found)
}

/// The name in `import * as name from`. It brings `test` only where the file reads `name.test`.
fn namespace(import: Node<'_>) -> Option<Node<'_>> {
    let clause = import.named_child(0)?;
    let is_type = import.child(1)?.kind() == "type";
    let mut parts = clause.walk();
    let space = clause
        .named_children(&mut parts)
        .find(|part| !is_type && part.kind() == "namespace_import")?;
    space.named_child(0)
}

fn required<'a>(node: Node<'a>, text: &str) -> Option<Node<'a>> {
    let call = node.child_by_field_name("value")?;
    let name = call.child_by_field_name("function")?;
    let is_one = text.get(name.byte_range()) == Some("require");
    is_one.then_some(())?;
    call.child_by_field_name("arguments")?.named_child(0)
}

/// A type alone brings no `test`, and neither does another name.
fn takes_test(node: Node<'_>, text: &str) -> bool {
    let of = |node: Node<'_>| text.get(node.byte_range()).unwrap_or_default();
    match node.kind() {
        "import_specifier" | "export_specifier" => {
            let name = node.child_by_field_name("name");
            !of(node).starts_with("type ") && name.is_some_and(|name| of(name) == "test")
        }
        "identifier" | "shorthand_property_identifier_pattern" => of(node) == "test",
        "pair_pattern" => node
            .child_by_field_name("key")
            .is_some_and(|key| of(key) == "test"),
        "import_statement" | "export_statement" => {
            let mut parts = node.walk();
            let mut is_type = false;
            let mut takes = false;
            for part in node.children(&mut parts) {
                is_type |= part.kind() == "type";
                takes |= part.kind() == "*" || takes_test(part, text);
            }
            takes && !is_type
        }
        "import_clause" | "named_imports" | "export_clause" | "object_pattern" => {
            let mut parts = node.walk();
            node.named_children(&mut parts)
                .any(|part| takes_test(part, text))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{played, worth_parsing};
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn a_file_is_played_only_when_its_test_comes_from_playwright() {
        let all: BTreeMap<&str, (&str, bool)> = BTreeMap::from([
            (
                "e2e/fixtures.ts",
                (
                    "import { test as base } from \"@playwright/test\";\nexport const test = base.extend({});\n",
                    true,
                ),
            ),
            ("e2e/index.ts", ("export * from \"./fixtures\";\n", true)),
            (
                "e2e/again.ts",
                ("export { test, expect } from './index';\n", true),
            ),
            (
                "e2e/a.spec.ts",
                ("import { expect, test } from '@playwright/test';\n", true),
            ),
            (
                "e2e/b.spec.ts",
                (
                    "import { test } from \"./again\";\ntest(\"x\", () => {});\n",
                    true,
                ),
            ),
            (
                "e2e/c.spec.js",
                ("const { test } = require(\"@playwright/test\");\n", true),
            ),
            (
                "e2e/d.spec.ts",
                ("import test from \"@playwright/test\";\n", true),
            ),
            (
                "e2e/e.spec.ts",
                (
                    "import * as pw from \"@playwright/test\";\npw.test(\"x\", () => {});\n",
                    true,
                ),
            ),
            (
                "src/a.test.ts",
                (
                    "import type { Page } from \"@playwright/test\";\ntest(\"x\", () => {});\n",
                    false,
                ),
            ),
            (
                "src/b.test.ts",
                (
                    "import { test } from \"bun:test\";\nimport { test as other } from \"@playwright/test\";\n",
                    false,
                ),
            ),
            (
                "src/c.test.ts",
                (
                    "import { login } from \"../e2e/fixtures\";\ntest(\"x\", () => {});\n",
                    false,
                ),
            ),
            (
                "src/d.test.ts",
                ("// import { test } from \"@playwright/test\";\n", false),
            ),
            (
                "src/e.test.ts",
                (
                    "import { type test, expect } from \"@playwright/test\";\n",
                    false,
                ),
            ),
            (
                "src/g.test.ts",
                (
                    "import * as pw from \"@playwright/test\";\ntest(\"x\", () => pw);\n",
                    false,
                ),
            ),
            (
                "src/h.test.ts",
                (
                    "import * as pw from \"@playwright/test\";\n// no pw.test here\ntest(\"pw.test\", () => pw.testUser + mypw.test);\n",
                    false,
                ),
            ),
            (
                "loop/a.ts",
                (
                    "export * from \"./b\";\nexport { test } from \"@playwright/test\";\n",
                    true,
                ),
            ),
            (
                "e2e/f.spec.ts",
                (
                    "import { test, // don't stop; import c from\n  expect } from './again';\n",
                    true,
                ),
            ),
            (
                "e2e/g.spec.ts",
                (
                    "import { test } from /*\nimport c from\n*/ './again';\n",
                    true,
                ),
            ),
            (
                "e2e/h.spec.ts",
                (
                    "import { expect } from './again'; import { test } from './again';\n",
                    true,
                ),
            ),
            (
                "e2e/i.spec.ts",
                ("import {\n  test,\nimport as c } from './again';\n", true),
            ),
            (
                "e2e/j.spec.ts",
                (
                    "import * as pw from './again';\npw.test(\"x\", () => {});\n",
                    true,
                ),
            ),
            (
                "e2e/k.spec.ts",
                (
                    "import\n  { expect }\nfrom './again';\nexport { test } from './again';\n",
                    true,
                ),
            ),
            (
                "src/i.test.ts",
                (
                    "import { expect } from \"../e2e/again\";\ntest(\"x\", () => {});\n",
                    false,
                ),
            ),
            (
                "src/j.test.ts",
                (
                    "const name = './again'; // import { test } from '../e2e/again'\ntest(name, () => {});\n",
                    false,
                ),
            ),
            ("loop/b.ts", ("export * from \"./a\";\n", true)),
            ("loop/a.spec.ts", ("import { test } from \"./a\";\n", true)),
            ("loop/b.spec.ts", ("import { test } from \"./b\";\n", true)),
            (
                "src/f.test.ts",
                ("import { test } from \"./f.test\";\n", false),
            ),
        ]);
        let files: BTreeSet<String> = all.keys().map(|file| (*file).to_owned()).collect();
        let found = played(&files, files.iter(), |file| {
            all.get(file).map(|(text, _)| (*text).to_owned())
        });
        for (file, (_, wanted)) in &all {
            assert_eq!(found.contains(*file), *wanted, "{file}");
        }
    }

    #[test]
    fn a_test_that_cannot_lead_to_playwright_is_not_parsed() {
        let all: BTreeMap<&str, &str> = BTreeMap::from([
            (
                "src/a.ts",
                "import type { Page } from \"@playwright/test\";\nexport const a = 1;\n",
            ),
            (
                "src/a.test.ts",
                "import { a } from \"./a\";\ntest(\"x\", () => a);\n",
            ),
            (
                "src/b.test.ts",
                "import { b as test } from \"./a\";\ntest(\"x\", () => {});\n",
            ),
        ]);
        let files: BTreeSet<String> = all.keys().map(|file| (*file).to_owned()).collect();
        let read = |file: &str| all.get(file).map(|text| (*text).to_owned());
        let parsed = worth_parsing(&files, &files.iter().collect(), read);
        let parsed: Vec<&str> = parsed.keys().map(String::as_str).collect();
        assert_eq!(parsed, ["src/a.ts", "src/b.test.ts"]);
    }
}
