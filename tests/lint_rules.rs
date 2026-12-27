mod command;
mod scratch;

use hard_eng::check::LINT_SETTINGS;
use scratch::scratch;
use serde_json::Value;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bun() -> Result<PathBuf, Box<dyn Error>> {
    let found = command::program()?
        .args(["tools", "path", "bun"])
        .output()?;
    if !found.status.success() {
        return Err("bun is not installed: run hard-eng tools install".into());
    }
    Ok(PathBuf::from(String::from_utf8(found.stdout)?.trim()))
}

fn run(dir: &Path, settings: &Value, extra: &[&str]) -> Result<Output, Box<dyn Error>> {
    let file = dir.join("settings.json");
    fs::write(&file, settings.to_string())?;
    fs::write(dir.join("a.ts"), "export const a = 1;\n")?;
    Ok(Command::new(bun()?)
        .current_dir(dir)
        .args(hard_eng::check::LINT_ARGS)
        .arg(&file)
        .args(extra)
        .arg("a.ts")
        .output()?)
}

fn list() -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(LINT_SETTINGS)?)
}

fn names(rules: &Value) -> BTreeSet<String> {
    rules
        .as_object()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default()
}

fn printed(dir: &Path, settings: &Value) -> Result<Value, Box<dyn Error>> {
    let out = run(dir, settings, &["--print-config"])?;
    assert!(
        out.status.success(),
        "{}{}",
        escaped(&out.stdout),
        escaped(&out.stderr)
    );
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn escaped(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
}

#[test]
fn every_rule_of_the_list_is_active_and_no_other_rule_is() -> Result<(), Box<dyn Error>> {
    let settings = list()?;
    let wanted = names(&settings["rules"]);
    assert!(wanted.len() > 100, "{}", wanted.len());
    let dir = scratch("lint-rules-active")?;
    let config = printed(&dir, &settings)?;
    let active: BTreeSet<String> = config["rules"]
        .as_object()
        .map(|map| {
            map.iter()
                .filter(|(_, level)| !matches!(level.as_str(), Some("allow" | "off")))
                .map(|(name, _)| name.clone())
                .collect()
        })
        .unwrap_or_default();
    let missing: Vec<&String> = wanted.difference(&active).collect();
    let extra: Vec<&String> = active.difference(&wanted).collect();
    assert!(missing.is_empty(), "listed but not active: {missing:?}");
    assert!(extra.is_empty(), "active but not listed: {extra:?}");
    let categories = config["categories"].as_object().ok_or("no categories")?;
    assert!(
        categories
            .values()
            .all(|level| matches!(level.as_str(), Some("allow" | "off"))),
        "{categories:?}"
    );
    Ok(())
}

#[test]
fn every_rule_of_the_list_runs_so_none_needs_type_data() -> Result<(), Box<dyn Error>> {
    let settings = list()?;
    let dir = scratch("lint-rules-run")?;
    let out = run(&dir, &settings, &["-f", "json"])?;
    assert!(out.status.success());
    let report: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(
        report["number_of_rules"].as_u64(),
        Some(u64::try_from(names(&settings["rules"]).len())?),
        "a listed rule that needs type data is named but never runs"
    );
    Ok(())
}

#[test]
fn a_wrong_rule_name_is_refused_by_the_tool_itself() -> Result<(), Box<dyn Error>> {
    let mut settings = list()?;
    settings["rules"]["no-such-rule-x"] = Value::String("error".into());
    let dir = scratch("lint-rules-wrong-name")?;
    let out = run(&dir, &settings, &[])?;
    assert_eq!(out.status.code(), Some(2));
    let said = format!("{}{}", escaped(&out.stdout), escaped(&out.stderr));
    assert!(said.contains("not supported: no-such-rule-x"), "{said}");
    Ok(())
}

#[test]
fn a_rule_whose_plugin_is_not_loaded_is_dropped_in_silence_and_the_comparison_sees_it()
-> Result<(), Box<dyn Error>> {
    let mut settings = list()?;
    let wanted = names(&settings["rules"]);
    let plugins = settings["plugins"].as_array_mut().ok_or("no plugins")?;
    plugins.retain(|plugin| plugin.as_str() != Some("unicorn"));
    let dir = scratch("lint-rules-dropped")?;
    let out = run(&dir, &settings, &["-f", "json"])?;
    assert!(out.status.success());
    let config = printed(&dir, &settings)?;
    let active = names(&config["rules"]);
    let dropped: Vec<&String> = wanted.difference(&active).collect();
    assert!(
        dropped.iter().any(|name| name.starts_with("unicorn/")),
        "{dropped:?}"
    );
    Ok(())
}

#[test]
fn the_settings_file_has_no_other_key_and_only_one_rule_is_off_in_test_files()
-> Result<(), Box<dyn Error>> {
    let settings = list()?;
    let keys: BTreeSet<&str> = settings
        .as_object()
        .ok_or("the settings are not an object")?
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        BTreeSet::from(["categories", "overrides", "plugins", "rules"])
    );
    let tests = serde_json::json!([{
        "files": ["**/*.test.*", "**/*_test.*", "**/*.spec.*", "**/*_spec.*"],
        "rules": { "react/globals": "off" }
    }]);
    assert_eq!(settings["overrides"], tests);
    Ok(())
}

fn named_option_forms() -> Value {
    serde_json::json!({
        "eqeqeq": ["error", "always", { "null": "ignore" }],
        "no-unused-vars": ["error", {
            "ignoreRestSiblings": true,
            "argsIgnorePattern": "^_",
            "varsIgnorePattern": "^_",
            "caughtErrorsIgnorePattern": "^_"
        }],
        "no-use-before-define": ["error", {
            "functions": false,
            "classes": false,
            "variables": false,
            "allowNamedExports": true
        }],
        "jsx_a11y/label-has-associated-control": ["error", {
            "depth": 25,
            "controlComponents": [
                "*Checkbox", "*Combobox", "*Control", "*Field", "*Input", "*Picker", "*Radio",
                "*Select", "*Slider", "*Switch", "*TextArea", "*Textarea", "*Toggle"
            ]
        }],
        "jsx_a11y/no-noninteractive-tabindex": ["error", { "roles": ["region", "tabpanel"] }],
        "no-restricted-globals": ["error", "isFinite", "isNaN"],
        "react/jsx-no-target-blank": ["error", { "allowReferrer": true }],
        "react/no-unstable-nested-components": ["error", { "allowAsProps": true }],
        "typescript/consistent-type-assertions": ["error", { "assertionStyle": "never" }],
        "typescript/consistent-type-imports": ["error", { "disallowTypeAnnotations": false }],
        "typescript/no-empty-object-type": ["error", { "allowInterfaces": "with-single-extends" }]
    })
}

#[test]
fn a_rule_entry_is_error_or_one_of_the_option_forms_that_this_test_names()
-> Result<(), Box<dyn Error>> {
    let settings = list()?;
    let named = named_option_forms();
    let rules = settings["rules"].as_object().ok_or("no rules")?;
    let mut with_options = BTreeSet::new();
    for (name, entry) in rules {
        if entry.as_str() == Some("error") {
            continue;
        }
        assert_eq!(
            Some(entry),
            named.get(name),
            "{name} has a form that is not named here"
        );
        with_options.insert(name.clone());
    }
    assert_eq!(with_options, names(&named));
    Ok(())
}

fn flagged(dir: &Path, rule: &str, file: &str, source: &str) -> Result<bool, Box<dyn Error>> {
    let settings = list()?;
    let mut only = serde_json::Map::new();
    only.insert(rule.to_owned(), settings["rules"][rule].clone());
    let narrowed = serde_json::json!({
        "plugins": settings["plugins"],
        "categories": settings["categories"],
        "rules": only,
    });
    fs::write(dir.join(file), source)?;
    let settings_file = dir.join("one.json");
    fs::write(&settings_file, narrowed.to_string())?;
    let out = Command::new(bun()?)
        .current_dir(dir)
        .args(hard_eng::check::LINT_ARGS)
        .arg(&settings_file)
        .args(["--format", "json"])
        .arg(file)
        .output()?;
    let report: Value = serde_json::from_slice(&out.stdout)?;
    let short = rule.rsplit('/').next().unwrap_or(rule);
    Ok(report["diagnostics"].as_array().is_some_and(|found| {
        found.iter().any(|item| {
            item["code"]
                .as_str()
                .is_some_and(|code| code.ends_with(&format!("({short})")))
        })
    }))
}

#[test]
fn each_rule_with_options_flags_its_bad_example_and_passes_its_good_one()
-> Result<(), Box<dyn Error>> {
    let cases: [(&str, &str, &str, &str); 11] = [
        (
            "no-restricted-globals",
            "a.ts",
            "export const wrong = isNaN(1);\n",
            "export const right = Number.isNaN(1);\n",
        ),
        (
            "eqeqeq",
            "a.ts",
            "export const same = 1 == 2;\n",
            "export const nul = 1 == null;\nexport const strict = 1 === 2;\n",
        ),
        (
            "no-unused-vars",
            "a.ts",
            "export function f(a: number): number {\n  return 2;\n}\n",
            "export function f(_a: number): number {\n  return 2;\n}\nconst { used, ...rest } = { used: 1, other: 2 };\nexport { rest };\nexport const again = used;\n",
        ),
        (
            "no-use-before-define",
            "a.ts",
            "export const early = late + 1;\nconst late = 1;\n",
            "export const later = (): number => value;\nconst value = 1;\nexport function f(): number {\n  return g();\n}\nfunction g(): number {\n  return 1;\n}\n",
        ),
        (
            "react/jsx-no-target-blank",
            "a.tsx",
            "export const a = <a href=\"https://example.com\" target=\"_blank\">x</a>;\n",
            "export const a = <a href=\"https://example.com\" target=\"_blank\" rel=\"noopener\">x</a>;\n",
        ),
        (
            "react/no-unstable-nested-components",
            "a.tsx",
            "export function View() {\n  const Inner = () => <p>x</p>;\n  return <Inner />;\n}\n",
            "import { List } from \"list\";\nexport function View() {\n  return <List row={() => <p>x</p>} parts={{ p: () => <p>y</p> }} />;\n}\n",
        ),
        (
            "typescript/consistent-type-assertions",
            "a.ts",
            "export const cast = {} as Record<string, number>;\n",
            "export const literal = [1] as const;\nexport const angle = <const>[\"x\"];\n",
        ),
        (
            "jsx_a11y/label-has-associated-control",
            "a.tsx",
            "export const a = <label>Mail <MailIcon /></label>;\n",
            "export const a = <label><Form.Input /><b><b><b><b>Mail</b></b></b></b></label>;\n",
        ),
        (
            "jsx_a11y/no-noninteractive-tabindex",
            "a.tsx",
            "export const a = <div tabIndex={0}>x</div>;\n",
            "export const a = <div role=\"region\" aria-label=\"Sums\" tabIndex={0}>x</div>;\n",
        ),
        (
            "typescript/consistent-type-imports",
            "a.ts",
            "import { User } from \"./user\";\nexport type Users = User[];\n",
            "export type Users = import(\"./user\").User[];\n",
        ),
        (
            "typescript/no-empty-object-type",
            "a.ts",
            "export interface Nothing {}\n",
            "export interface Admin extends User {}\n",
        ),
    ];
    let named = names(&named_option_forms());
    assert_eq!(
        named,
        cases
            .iter()
            .map(|case| case.0.to_owned())
            .collect::<BTreeSet<_>>()
    );
    for (number, (rule, file, bad, good)) in cases.iter().enumerate() {
        let dir = scratch(&format!("lint-rules-example-{number}"))?;
        assert!(
            flagged(&dir, rule, file, bad)?,
            "{rule}: the bad example is not flagged"
        );
        assert!(
            !flagged(&dir, rule, file, good)?,
            "{rule}: the good example is flagged"
        );
    }
    Ok(())
}

/// Each of these rules is on because its bad example is a fault, and no rule of the list calls its
/// clean example one.
#[test]
fn each_react_rule_flags_its_bad_example_and_the_whole_list_passes_its_clean_one()
-> Result<(), Box<dyn Error>> {
    let cases: Value = serde_json::from_str(include_str!("data/react_lint_cases.json"))?;
    let cases = cases.as_object().ok_or("no cases")?;
    let dir = scratch("lint-rules-react")?;
    fs::write(dir.join("list.json"), LINT_SETTINGS)?;
    for (number, (rule, case)) in cases.iter().enumerate() {
        let [bad, clean] = ["bad", "clean"].map(|name| case[name].as_str().unwrap_or_default());
        assert!(
            flagged(&dir, rule, "bad.tsx", bad)?,
            "{rule} flags no fault in\n{bad}"
        );
        fs::write(dir.join(format!("clean{number}.tsx")), clean)?;
    }
    let out = Command::new(bun()?)
        .current_dir(&dir)
        .args(hard_eng::check::LINT_ARGS)
        .args(["list.json", "--format", "json"])
        .args((0..cases.len()).map(|number| format!("clean{number}.tsx")))
        .output()?;
    let report: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(
        report["number_of_files"].as_u64(),
        Some(u64::try_from(cases.len())?)
    );
    assert_eq!(report["diagnostics"], Value::Array(Vec::new()));
    Ok(())
}

/// For a step that is hard to undo, the W3C pattern of a dialog advises the focus on the least destructive button.
/// React does that with `autoFocus`.
#[test]
fn a_dialog_and_a_sign_in_page_can_name_the_control_that_starts_with_the_focus()
-> Result<(), Box<dyn Error>> {
    let dir = scratch("lint-rules-start-focus")?;
    fs::write(dir.join("list.json"), LINT_SETTINGS)?;
    fs::write(
        dir.join("a.tsx"),
        "export function Confirm({ onCancel }: { onCancel: () => void }) {
  return (
    <div role=\"alertdialog\" aria-modal=\"true\" aria-label=\"Delete the list\">
      <button type=\"button\" autoFocus onClick={onCancel}>
        Cancel
      </button>
    </div>
  );
}
export const signIn = <input autoFocus aria-label=\"Mail\" autoComplete=\"username\" />;
",
    )?;
    let out = Command::new(bun()?)
        .current_dir(&dir)
        .args(hard_eng::check::LINT_ARGS)
        .args(["list.json", "--format", "json", "a.tsx"])
        .output()?;
    let report: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(report["number_of_files"], 1);
    assert_eq!(report["diagnostics"], Value::Array(Vec::new()));
    Ok(())
}

#[test]
fn a_page_of_next_that_the_browser_or_the_server_cannot_run_is_named() -> Result<(), Box<dyn Error>>
{
    let dir = scratch("lint-next")?;
    for folder in ["app", "pages"] {
        fs::create_dir_all(dir.join(folder))?;
    }
    let rows = [
        (
            "nextjs/no-async-client-component",
            "app/a.tsx",
            "\"use client\";\nexport default async function A() {\n  return <p />;\n}\n",
            "export default async function A() {\n  return <p />;\n}\n",
        ),
        (
            "nextjs/inline-script-id",
            "app/b.tsx",
            "import Script from \"next/script\";\nexport const b = <Script>{`go()`}</Script>;\n",
            "import Script from \"next/script\";\nexport const b = <Script id=\"go\">{`go()`}</Script>;\n",
        ),
        (
            "nextjs/no-typos",
            "pages/c.tsx",
            "export async function getStaticPropss() {\n  return { props: {} };\n}\n",
            "export async function getStaticProps() {\n  return { props: {} };\n}\n",
        ),
    ];
    for (rule, file, bad, good) in rows {
        assert!(flagged(&dir, rule, file, bad)?, "{rule}");
        assert!(!flagged(&dir, rule, file, good)?, "{rule}");
    }
    Ok(())
}

#[test]
fn code_that_does_nothing_or_says_it_the_long_way_is_named() -> Result<(), Box<dyn Error>> {
    let dir = scratch("lint-plain")?;
    let rows = [
        ("no-array-constructor", "new Array(1, 2)", "[1, 2]"),
        ("no-extra-boolean-cast", "!!!a", "!a"),
        ("no-unneeded-ternary", "a === 1 ? true : false", "a === 1"),
        ("no-useless-computed-key", "({ [\"b\"]: a })", "({ b: a })"),
        (
            "no-useless-constructor",
            "class { constructor() {} }",
            "class { constructor() { go(); } }",
        ),
        ("prefer-exponentiation-operator", "Math.pow(a, 2)", "a ** 2"),
        ("radix", "parseInt(a)", "parseInt(a, 10)"),
        (
            "unicorn/prefer-array-flat",
            "a.flatMap((x) => x)",
            "a.flat()",
        ),
        (
            "unicorn/prefer-array-flat-map",
            "a.map((x) => [x]).flat()",
            "a.flatMap((x) => [x])",
        ),
        (
            "unicorn/prefer-array-index-of",
            "a.findIndex((x) => x === 1)",
            "a.indexOf(1)",
        ),
        (
            "typescript/no-unnecessary-type-constraint",
            "<T extends unknown>(x: T) => x",
            "<T,>(x: T) => x",
        ),
    ];
    for (rule, bad, good) in rows {
        for (value, is_found) in [(bad, true), (good, false)] {
            let text = format!("export const b = {value};\n");
            assert_eq!(flagged(&dir, rule, "a.ts", &text)?, is_found, "{value}");
        }
    }
    let texts = [
        ("no-useless-catch", "try { go(); } catch (e) { throw e; }\n"),
        ("no-lone-blocks", "{ go(); }\n"),
        ("no-extra-label", "a: while (b) { break a; }\n"),
        ("no-useless-rename", "export const { a: a } = b;\n"),
        (
            "typescript/no-useless-empty-export",
            "export const a = 1;\nexport {};\n",
        ),
        (
            "typescript/prefer-function-type",
            "export type A = { (): void };\n",
        ),
        (
            "unicorn/no-useless-switch-case",
            "switch (a) { case 1: default: go(); }\n",
        ),
    ];
    for (rule, bad) in texts {
        assert!(flagged(&dir, rule, "a.ts", bad)?, "{rule}");
    }
    Ok(())
}
