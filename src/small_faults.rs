//! Small faults that a line shows by itself: unfinished work, a browser test that does not wait, a database call that reaches every row, reads that wait for each other, a style that no browser knows, a colour that DESIGN.md gives otherwise, a script that stops the programs of others, and browser tests that take any server.

mod css;
mod design_colour;
mod keys;
pub(crate) mod python_lock;
mod test_server;
mod waits;

use crate::code::{self, ancestors, below, children, field};
use crate::recordings::{Finding, Found};
use crate::style::Design;
use ast_grep_language::{LanguageExt as _, SupportLang};
use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

const UNFINISHED: &str = "unfinished-work";
const PROMISE: &str = "comment-asks-for-a-match";
const NO_WAIT: &str = "test-does-not-wait";
const EVERY_ROW: &str = "query-changes-every-row";
const STOPS_OTHERS: &str = "script-stops-others";

const MARKS: [&str; 4] = ["TODO", "FIXME", "HACK", "XXX"];
const MATCHES: [&str; 2] = ["must match", "keep in sync"];
const COMMENTS: [&str; 7] = ["//", "/*", "*", "#", "--", "<!--", "{/*"];
/// What a page of Playwright does only when the test waits for it.
const ACTS: [&str; 22] = [
    "check",
    "clear",
    "click",
    "close",
    "dblclick",
    "dragTo",
    "fill",
    "focus",
    "goBack",
    "goto",
    "hover",
    "press",
    "pressSequentially",
    "reload",
    "screenshot",
    "selectOption",
    "setInputFiles",
    "tap",
    "type",
    "uncheck",
    "waitFor",
    "waitForURL",
];
/// Questions that Playwright asks again until the page answers, so each gives a promise.
const ASKS: [&str; 28] = [
    "toBeAttached",
    "toBeChecked",
    "toBeDisabled",
    "toBeEditable",
    "toBeEmpty",
    "toBeEnabled",
    "toBeFocused",
    "toBeHidden",
    "toBeInViewport",
    "toBeOK",
    "toBeVisible",
    "toContainClass",
    "toContainText",
    "toHaveAccessibleDescription",
    "toHaveAccessibleName",
    "toHaveAttribute",
    "toHaveCSS",
    "toHaveClass",
    "toHaveCount",
    "toHaveId",
    "toHaveJSProperty",
    "toHaveRole",
    "toHaveScreenshot",
    "toHaveText",
    "toHaveTitle",
    "toHaveURL",
    "toHaveValue",
    "toMatchAriaSnapshot",
];
const DATABASES: [&str; 5] = ["database", "db", "transaction", "trx", "tx"];

/// `manifests` gives the text of each `package.json` of the project, `design` that of its DESIGN.md.
pub(crate) fn judge(
    texts: &BTreeMap<String, String>,
    is_fresh: impl Fn(&str, u32) -> bool,
    manifests: impl Fn() -> Vec<String>,
    design: impl Fn() -> Option<String>,
) -> Found {
    let mut found = Found::default();
    let mut has_drizzle = None;
    let design = LazyCell::new(|| design().and_then(|text| Design::of(&text)));
    for (path, text) in texts {
        let mut places: BTreeSet<(u32, &'static str, String)> = BTreeSet::new();
        let is_script = crate::tsc::is_source(path);
        let has_marks = MARKS.iter().any(|mark| text.contains(mark));
        let has_matches = MATCHES.iter().any(|words| text.contains(words));
        let is_browser = is_script && imports_playwright(text);
        let is_changed = |word: &str| text.contains(word);
        let is_data = is_script
            && !fills_or_empties(path)
            && (is_changed(".delete(") || is_changed(".update("));
        if path.ends_with(".json") {
            places.extend(keys::twice(text));
        }
        places.extend(waits::found(path, text));
        places.extend(stops_others(path, text));
        places.extend(test_server::found(path, text));
        if path.ends_with(".css")
            && let Some(tree) =
                crate::design_parts::parse(text, &SupportLang::Css.get_ts_language())
        {
            let of = |node: Node<'_>| text.get(node.byte_range()).unwrap_or_default();
            places.extend(css::unknown(tree.root_node(), &of));
            if text.contains("--")
                && !design_colour::is_of_another_theme(path)
                && let Some(design) = &*design
            {
                places.extend(design_colour::found(tree.root_node(), &of, design));
            }
        }
        let is_data = is_data
            && *has_drizzle.get_or_insert_with(|| {
                manifests()
                    .iter()
                    .any(|text| text.contains("\"drizzle-orm\""))
            });
        if has_marks || has_matches || is_browser || is_data {
            let tree = code::tree(path, text);
            if has_marks || has_matches {
                places.extend(comments(text, tree.as_ref().map(|tree| tree.root_node())));
            }
            let nodes = tree.as_ref().filter(|_| is_browser || is_data);
            for node in nodes
                .map(|tree| below(tree.root_node()))
                .unwrap_or_default()
            {
                let of = |node: Node<'_>| text.get(node.byte_range()).unwrap_or_default();
                if is_browser && let Some(what) = unwaited(node, &of) {
                    places.insert((line(node), NO_WAIT, format!("`{what}` starts and the test goes on without it, so it can fail with no word. Write `await` before it")));
                }
                if is_data && let Some(what) = every_row(node, &of) {
                    places.insert((line(node), EVERY_ROW, format!("`{what}` has no `where`, so it reaches every row of the table. Name the rows, or give it a `where` that is always true when all are meant")));
                }
            }
        }
        for (line, rule, message) in places {
            if is_fresh(path, line) {
                found.findings.push(Finding {
                    file: path.clone(),
                    line,
                    rule,
                    message,
                });
            } else {
                found.old += 1;
            }
        }
    }
    found
}

fn line(node: Node<'_>) -> u32 {
    u32::try_from(node.start_position().row + 1).unwrap_or(u32::MAX)
}

/// The lines of a shell file or of `package.json` that stop programs by their name or their port.
fn stops_others(path: &str, text: &str) -> Vec<(u32, &'static str, String)> {
    let is_manifest = crate::work::base_name(path) == "package.json";
    if !is_manifest && !path.ends_with(".sh") {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (at, line) in text.lines().enumerate() {
        if !["kill", "fuser"].iter().any(|word| line.contains(word)) {
            continue;
        }
        let command = if is_manifest {
            let pair = serde_json::from_str::<BTreeMap<String, String>>(&format!(
                "{{{}}}",
                line.trim().trim_end_matches(',')
            ));
            pair.ok().and_then(|pair| pair.into_values().next())
        } else {
            Some(line.to_owned())
        };
        if command.is_some_and(|command| crate::guard::stops_others(&command)) {
            found.push((u32::try_from(at + 1).unwrap_or(u32::MAX), STOPS_OTHERS, "this picks programs by their name or their port, so it can stop the server of another session or of a person. Keep the number of the program that the script starts (`$!`) and stop that one, or take a free port".to_owned()));
        }
    }
    found
}

/// Another tool can speak of Playwright, and its questions answer at once.
fn imports_playwright(text: &str) -> bool {
    let named = |line: &str| {
        let line = line.trim_start();
        let is_import = ["import ", "} from ", "const ", "let ", "export "]
            .iter()
            .any(|start| line.starts_with(start));
        is_import
            && line
                .split(['"', '\''])
                .skip(1)
                .step_by(2)
                .any(|from| from.contains("playwright"))
    };
    text.contains("playwright") && !text.contains("@testing-library") && text.lines().any(named)
}

/// A test, a seed or a reset empties its tables on purpose.
fn fills_or_empties(path: &str) -> bool {
    let is_such = |word: &str| {
        [
            "e2e", "fixture", "fixtures", "reset", "seed", "seeds", "test", "tests",
        ]
        .contains(&word)
    };
    let mut words = path.split(|sign: char| !sign.is_alphanumeric());
    crate::verify::is_test_file(path) || words.any(is_such)
}

/// Whether the mark opens its comment, or stands before a `:` or a name in brackets. Else it is a word of the text.
fn is_mark(line: &str, mark: &str) -> bool {
    line.match_indices(mark).any(|(at, _)| {
        let before = line.get(..at).unwrap_or_default().trim_end();
        let after = line.get(at + mark.len()..).unwrap_or_default();
        let is_first = before.is_empty() || before.ends_with(['/', '*', '#', '-']);
        let is_whole =
            !after.starts_with(|sign: char| sign.is_alphanumeric() || "_-".contains(sign));
        is_whole && has_word(line, mark) && (is_first || after.starts_with([':', '(']))
    })
}

/// Whether the comment points at a file, or at a name of code that this file does not hold.
fn points_away(line: &str, text: &str) -> bool {
    let is_part = |sign: char| sign.is_alphanumeric() || "_./-".contains(sign);
    line.split('`').enumerate().any(|(at, part)| {
        let words = part.split(|sign: char| !is_part(sign));
        words
            .map(|word| word.trim_matches(['.', '/', '-']))
            .any(|word| {
                // `e.g.` is no file.
                let is_file = word.rsplit_once('.').is_some_and(|(start, end)| {
                    start.len() + end.len() > 2
                        && (1..=5).contains(&end.len())
                        && end.starts_with(|sign: char| sign.is_ascii_lowercase())
                });
                let is_name = word.len() > 3
                    && !word.contains(['.', '/', '-'])
                    && (at % 2 == 1
                        || word.contains('_')
                        || word.starts_with(|sign: char| sign.is_lowercase())
                            && word.contains(|sign: char| sign.is_uppercase()));
                is_file || is_name && text.matches(word).count() == 1
            })
    })
}

fn has_word(text: &str, word: &str) -> bool {
    let is_part = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    text.match_indices(word).any(|(at, _)| {
        let before = text.get(..at).and_then(|text| text.chars().next_back());
        let after = text.get(at + word.len()..);
        let after = after.and_then(|text| text.chars().next());
        !before.is_some_and(is_part) && !after.is_some_and(is_part)
    })
}

/// The comments that put work off, or that ask the next person to keep two places equal.
fn comments(text: &str, root: Option<Node<'_>>) -> Vec<(u32, &'static str, String)> {
    let rows: Option<BTreeSet<usize>> = root.map(|root| {
        let all = below(root).into_iter();
        let comments = all.filter(|node| node.kind().contains("comment"));
        comments
            .flat_map(|node| node.start_position().row..=node.end_position().row)
            .collect()
    });
    let mut found = Vec::new();
    for (at, line) in text.lines().enumerate() {
        // Without a tree only a line that is a whole comment is sure to be one.
        let own = line.trim_start();
        let is_comment = match &rows {
            Some(rows) => rows.contains(&at),
            None => COMMENTS.iter().any(|start| own.starts_with(start)),
        };
        if !is_comment {
            continue;
        }
        let number = u32::try_from(at + 1).unwrap_or(u32::MAX);
        if let Some(mark) = MARKS.iter().find(|mark| is_mark(line, mark)) {
            found.push((number, UNFINISHED, format!("{mark} puts work off. Do the work now and take the comment out, or say in the request what is left")));
        } else if let Some(words) = MATCHES.iter().find(|words| {
            line.contains(**words) && (**words != MATCHES[0] || points_away(line, text))
        }) {
            found.push((number, PROMISE, format!("nothing holds what this comment asks for (`{words}`). Take both from one place, or let a test compare them, and take the comment out")));
        }
    }
    found
}

/// A step or a question of Playwright that stands as a statement of its own with no `await`.
fn unwaited<'t>(node: Node<'t>, of: &dyn Fn(Node<'t>) -> &'t str) -> Option<String> {
    if node.kind() != "expression_statement" {
        return None;
    }
    let call = children(node).first().copied();
    let call = call.filter(|call| call.kind() == "call_expression")?;
    let called = field(call, "function").filter(|one| one.kind() == "member_expression")?;
    let (object, act) = (field(called, "object")?, of(field(called, "property")?));
    let start = of(object).split_whitespace().collect::<String>();
    let is_page = |text: &str| {
        text == "page"
            || text.starts_with("page.")
            || [".locator(", ".getBy", ".frameLocator("]
                .iter()
                .any(|part| text.contains(part))
    };
    let is_step = is_page(&start) && !start.starts_with("expect") && ACTS.contains(&act);
    let is_question =
        (start.starts_with("expect(") || start.starts_with("expect.soft(")) && ASKS.contains(&act);
    (is_step || is_question).then(|| {
        let whole = of(called).split_whitespace().collect::<Vec<_>>().concat();
        let end = whole.floor_char_boundary(60);
        whole.get(..end).unwrap_or_default().to_owned()
    })
}

/// `db.delete(users)` or `db.update(users).set(…)` of Drizzle with no `where` in its chain.
fn every_row<'t>(node: Node<'t>, of: &dyn Fn(Node<'t>) -> &'t str) -> Option<String> {
    let called = field(node, "function").filter(|_| node.kind() == "call_expression")?;
    let object = field(called, "object")?;
    let act = of(field(called, "property")?);
    let name = of(object).rsplit('.').next().unwrap_or_default();
    let is_one = ["delete", "update"].contains(&act) && DATABASES.contains(&name);
    let [table] = code::arguments(node)[..] else {
        return None;
    };
    if !is_one || !matches!(table.kind(), "identifier" | "member_expression") {
        return None;
    }
    // `db.delete(id)` of another store takes a value of the code around it.
    let first = of(table).split('.').next().unwrap_or_default();
    let top = ancestors(node).last()?;
    let mut imports = children(top).into_iter();
    if !imports.any(|one| one.kind() == "import_statement" && has_word(of(one), first)) {
        return None;
    }
    let mut chain = Vec::new();
    for outer in ancestors(node) {
        match outer.kind() {
            "member_expression" => chain.push(of(field(outer, "property")?)),
            "call_expression" if !chain.is_empty() => {}
            _ => break,
        }
    }
    // A chain that is kept in a variable can get its `where` later.
    let is_kept = ancestors(node)
        .any(|outer| outer.kind() == "variable_declarator" && !of(outer).contains("await "));
    let is_whole = act == "delete" || chain.contains(&"set");
    (is_whole && !is_kept && !chain.contains(&"where")).then(|| of(node).to_owned())
}

#[cfg(test)]
mod tests {
    use super::judge;
    use std::collections::BTreeMap;

    /// The rules and the lines of what is found in one new file of a project with Drizzle.
    fn found(path: &str, text: &str) -> Vec<String> {
        let texts = BTreeMap::from([(path.to_owned(), text.to_owned())]);
        let manifests = || vec!["{\"dependencies\": {\"drizzle-orm\": \"1\"}}".to_owned()];
        let design = || Some(DESIGN.to_owned());
        let found = judge(&texts, |_, _| true, manifests, design).findings;
        let places = found.iter().map(|one| format!("{} {}", one.line, one.rule));
        places.collect()
    }

    const DESIGN: &str = "---\ncolors:\n  ink: \"#112233\"\n  ink-soft: \"#445566\"\n  scrim: \"rgb(0 0 0 / 0.5)\"\n---\n";
    const PLAY: &str = "import { expect, test } from \"@playwright/test\";\n";

    #[test]
    fn a_comment_that_puts_work_off_or_asks_for_a_match_is_named() {
        let rows = [
            (
                "a.ts",
                "// TODO: finish\nconst a = 1; // FIXME later\n",
                vec!["1 unfinished-work", "2 unfinished-work"],
            ),
            (
                "a.py",
                "# HACK around it\na = \"# TODO\"\n",
                vec!["1 unfinished-work"],
            ),
            (
                "a.dart",
                "/// Keys; must match `b.ts`.\nfinal a = 1;\n",
                vec!["1 comment-asks-for-a-match"],
            ),
            (
                "a.css",
                "/* keep in sync with b.css */\n",
                vec!["1 comment-asks-for-a-match"],
            ),
            ("a.sh", "echo \"TODO\"\n# XXX\n", vec!["2 unfinished-work"]),
            (
                "b.ts",
                "const TODO = \"// TODO\";\n// The TODO-list and the word mustmatch\n",
                vec![],
            ),
            (
                "c.ts",
                "// Shows a number as +91 XXX XXX.\n// Turns a TODO of the list into a row.\n// Form of a key: XXX.\n",
                vec![],
            ),
            (
                "d.ts",
                "/** The two passwords must match, else the form shows a fault. */\n// \"and\" = all terms must match.\n// The code must match six digits.\nconst newCode = 1; // It must match newCode.\n",
                vec![],
            ),
            (
                "e.ts",
                "// These widths must match SHEET_WIDTHS.\n// The list must match `rows` in the worker.\n",
                vec!["1 comment-asks-for-a-match", "2 comment-asks-for-a-match"],
            ),
            (
                "f.ts",
                "// The mark must match the form of the bank, e.g. two letters, i.e. no digits.\n",
                vec![],
            ),
            (
                "b.dart",
                "/// A query must stay under the limit.\nfinal a = 1;\n",
                vec![],
            ),
        ];
        for (path, text, wanted) in rows {
            assert_eq!(found(path, text), wanted, "{path} {text}");
        }
    }

    #[test]
    fn a_step_of_a_browser_test_that_nothing_waits_for_is_named() {
        let body = "test(\"a\", async ({ page }) => {\n  page.goto(\"/\");\n  expect(page.getByRole(\"button\")).toBeVisible();\n  page.locator(\"#a\").click();\n  expect(page).not.toHaveURL(\"/b\");\n});\n";
        let lines = ["3", "4", "5", "6"].map(|line| format!("{line} test-does-not-wait"));
        assert_eq!(found("e2e/a.spec.ts", &format!("{PLAY}{body}")), lines);
        let good = [
            "test(\"a\", async ({ page }) => {\n  await page.goto(\"/\");\n  const seen = page.waitForURL(\"/b\");\n  await Promise.all([page.waitForURL(\"/c\"), page.click(\"a\")]);\n  await seen;\n});\n",
            "const shows = (page, name) =>\n  expect(page.locator(\".a\")).toHaveText(name);\n",
            "function shows(page) {\n  return expect(page.locator(\".a\")).toHaveText(\"a\");\n}\n",
            "test(\"a\", async ({ page }) => {\n  page.on(\"dialog\", () => {});\n  expect(await page.title()).toBe(\"a\");\n  expect(names).toEqual([]);\n  expect(page.url()).toBe(\"/\");\n  expect(await page.getByText(\"a\").count(), \"a\").toBe(1);\n  page.setDefaultTimeout(5);\n});\n",
        ];
        for body in good {
            let none = Vec::<String>::new();
            assert_eq!(
                found("e2e/a.spec.ts", &format!("{PLAY}{body}")),
                none,
                "{body}"
            );
        }
        let spoken = "import { screen } from \"@testing-library/react\";\n// The click is proved with playwright.\nexpect(screen.getByRole(\"button\")).toBeVisible();\n";
        assert_eq!(found("src/b.test.tsx", spoken), Vec::<String>::new());
        // `page` of a test with another runner answers at once.
        let other = "import { page } from \"./page\";\nexpect(page.getByRole(\"button\")).toBeDisabled();\n";
        assert_eq!(found("src/a.test.tsx", other), Vec::<String>::new());
    }

    #[test]
    fn a_query_that_reaches_every_row_is_named() {
        let bad = "import { schema, users } from \"./schema\";\nawait db.delete(users);\nawait tx.update(users).set({ a: 1 });\nawait this.db.delete(schema.users).returning();\n";
        let lines = ["2", "3", "4"].map(|line| format!("{line} query-changes-every-row"));
        assert_eq!(found("src/a.ts", bad), lines);
        for path in ["src/db.test.ts", "scripts/seed.ts", "db/fixtures/a.ts"] {
            assert_eq!(found(path, bad), Vec::<String>::new());
        }
        let good = "import { users } from \"./schema\";\nconst drop = async (id) => db.delete(id);\nawait db.delete(users).where(eq(users.id, id));\nawait db.update(users).set({ a: 1 }).where(eq(users.id, id));\nseen.delete(user);\ndb.delete(\"key\");\nconst query = db.update(users).set({ a: 1 });\n";
        assert_eq!(found("src/a.ts", good), Vec::<String>::new());
    }

    #[test]
    fn a_script_that_stops_programs_by_name_or_port_is_named() {
        let bad = [
            "pkill -f vite",
            "killall node",
            "lsof -ti:3000 | xargs kill -9",
            "kill -9 $(lsof -t -i :3000)",
            "pids=$(lsof -ti tcp:3000); kill $pids",
            "fuser -k 3000/tcp",
            "npx kill-port 3000",
            "bunx kill-port 3000 && bun dev",
            "pnpm dlx kill-port 3000",
            "yarn kill-port 3000",
            "npm exec -- kill-port 3000",
            "bun run kill-port 3000",
        ];
        for command in bad {
            let wanted = vec!["1 script-stops-others".to_owned()];
            assert_eq!(found("scripts/a.sh", command), wanted, "{command}");
            let manifest = format!(
                "{{\n  \"scripts\": {{\n    \"stop\": \"{command}\",\n    \"a\": \"b\"\n  }}\n}}\n"
            );
            let wanted = vec!["3 script-stops-others".to_owned()];
            assert_eq!(found("package.json", &manifest), wanted, "{command}");
            assert_eq!(found("a.md", command), Vec::<String>::new());
        }
        let good = [
            "server & pid=$!; trap 'kill $pid' EXIT",
            "kill \"$(cat server.pid)\"",
            "pkill -P $$",
            "pkill -f \"$folder/server\"",
            "if ! lsof -p $pid >/dev/null; then echo gone; else kill $pid; fi",
            "lsof -p \"$pid\"; kill \"$pid\"",
            "[ -n \"$(lsof -i :3000)\" ] && kill \"$pid\"",
            "kill \"$pid\" # not by lsof -ti:3000",
            "kill -0 \"$pid\"",
            "lsof -i :3000",
            "fuser 3000/tcp",
            "fuser -km /cache",
            "echo \"kill-port is not used\"",
            "npm install kill-port",
            "bun run build kill-port",
            "# pkill -f vite",
        ];
        for command in good {
            let none = Vec::<String>::new();
            assert_eq!(found("scripts/a.sh", command), none, "{command}");
        }
    }

    #[test]
    fn browser_tests_that_take_any_server_on_a_written_port_are_named() {
        let settings = |server: &str| {
            format!("export default defineConfig({{\n  webServer: {server},\n}});\n")
        };
        let bad = [
            "{ url: \"http://localhost:4173\", reuseExistingServer: true }",
            "{ command: \"bun dev\", port: 3000, reuseExistingServer: !process.env.CI }",
            "[{ url: 'http://127.0.0.1:8787/ready', reuseExistingServer: !isCi }]",
        ];
        for server in bad {
            let wanted = vec!["2 test-uses-any-server".to_owned()];
            for path in ["playwright.config.ts", "test/playwright.worker.config.mjs"] {
                assert_eq!(found(path, &settings(server)), wanted, "{path} {server}");
            }
            assert_eq!(found("src/a.ts", &settings(server)), Vec::<String>::new());
        }
        let good = [
            "{ url: \"http://localhost:4173\" }",
            "{ port: 3000, reuseExistingServer: false }",
            "{ port, reuseExistingServer: true }",
            "{ url: `http://localhost:${port}`, reuseExistingServer: !process.env.CI }",
            "{ url: \"https://example.com/a\", reuseExistingServer: true }",
            "{ port: 3000, reuseExistingServer: process.env.REUSE === \"yes\" }",
        ];
        for server in good {
            let none = Vec::<String>::new();
            assert_eq!(
                found("playwright.config.ts", &settings(server)),
                none,
                "{server}"
            );
        }
    }

    #[test]
    fn a_colour_of_the_theme_that_the_design_gives_otherwise_is_named() {
        let bad = [
            "@theme {\n  --color-ink-soft: #5c7175;\n  --color-ink: #112233;\n}\n",
            "@import \"tailwindcss\";:root {\n  --ink: rgb(1 2 3);\n}\n@media (prefers-color-scheme: light) { :root { --ink: #112233; } }\n",
            "@layer base { :root {\n  --ink: #000;\n} }\n",
        ];
        for sheet in bad {
            let wanted = vec!["2 design-colour-differs".to_owned()];
            assert_eq!(found("src/a.css", sheet), wanted, "{sheet}");
            for path in [
                "src/dark.css",
                "src/themes/sea.css",
                "src/a-high-contrast.css",
            ] {
                assert_eq!(found(path, sheet), Vec::<String>::new(), "{path}");
            }
        }
        let good = [
            "@theme {\n  --color-ink: #123;\n  --color-other: #fff;\n  --color-ink-soft: var(--a);\n}\n",
            ".dark { --ink: #fff; }\n",
            "@media (prefers-color-scheme: dark) { :root { --ink: #fff; } }\n",
            ":root { --ink: #112233; }\n:root { --ink: #fff; }\n",
            ":root[data-theme=\"dark\"] { --ink: #fff; }\n",
            ":root { --scrim: rgb(0 0 0 / 0.4); }\n",
        ];
        for sheet in good {
            assert_eq!(found("src/a.css", sheet), Vec::<String>::new(), "{sheet}");
        }
    }

    #[test]
    fn a_style_name_that_no_browser_knows_is_named() {
        let bad = ".a {\n  colr: red;\n  width: 10pxx;\n  dispaly: block;\n  margin: 0 calc(1rem + 2rmm);\n}\n";
        let lines = ["2", "3", "4", "5"].map(|line| format!("{line} unknown-style-name"));
        assert_eq!(found("src/a.css", bad), lines);
        // The grammar does not know each of these lines, and the rest of the sheet is still judged.
        for line in [
            "@font-face {\n  src: url(./a.woff2);\n}",
            ".b {\n  background: url(../img/a.svg);\n}",
            "@media (width >= 80rem) {\n  .b { order: 1; }\n}",
            "@theme {\n  --color-*: initial;\n}",
            "@custom-variant dark (&:is(.dark *));",
        ] {
            let sheet = format!(".a {{\n  colr: red;\n}}\n{line}\n");
            let wanted = vec!["2 unknown-style-name".to_owned()];
            assert_eq!(found("src/a.css", &sheet), wanted, "{line}");
            let sheet = sheet.replace("colr", "color");
            assert_eq!(found("src/a.css", &sheet), Vec::<String>::new(), "{line}");
        }
        let fonts = "@font-feature-values Own {\n  @styleset {\n    dispaly: 2;\n  }\n}\n";
        assert_eq!(found("src/a.css", fonts), Vec::<String>::new());
        let shared = ":export {\n  colors: red;\n  dispaly: a;\n}\n";
        assert_eq!(found("src/a.module.css", shared), Vec::<String>::new());
        let good = "@theme {\n  --colr: 10pxx;\n}\n@font-face {\n  font-family: A;\n  src: url(a.woff2);\n  unicode-range: U+0000-00FF, U+20AC;\n}\n.a:nth-child(2n+1) {\n  color: #1e3a5f;\n  -webkit-line-clamp: 2;\n  brand-new-property: 1;\n  height: 100DVH;\n  width: 50%;\n  opacity: 1e-3;\n  transition: all .2s;\n  grid-template-columns: 1fr 2fr;\n  background: url(a2x.png);\n  @apply p-4 w-10xx;\n}\n@media (min-width: 40rem) and (min-resolution: 2x) {\n  .b { order: 1; }\n}\n";
        assert_eq!(found("src/a.css", good), Vec::<String>::new());
    }
}
