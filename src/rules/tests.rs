use super::*;

#[test]
fn project_examples_check_the_record_path_and_line() -> Result<(), String> {
    let name = "settings.json.yml";
    let rule = r##"
id: settings
language: json
facts: shell-settings
rule:
  kind: pair
  regex: '^"option":"shell"$'
---
bad:
  - source: '{"shellcheckrc":"# note\nshell=bash"}'
    path: shellcheckrc
    lines: [2]
good:
  - source: '{"shellcheckrc":"enable=all"}'
    path: shellcheckrc
near:
  - source: '{"other":"shell=bash"}'
    path: other
"##;
    Engine::load(&[(name, rule)])?;
    for (from, to) in [
        ("shell-settings", "unknown"),
        ("shell-settings", "null"),
        ("facts:", "scope: json\nfacts:"),
        ("facts:", "oncePerLine: true\nfacts:"),
        ("path: shellcheckrc", "path: other"),
        ("lines: [2]", "lines: [1]"),
        ("enable=all", "shell=bash"),
    ] {
        let changed = rule.replacen(from, to, 1);
        assert!(Engine::load(&[(name, &changed)]).is_err(), "{changed}");
    }
    let python = rule.replace("language: json", "language: python");
    assert!(schema::documents("settings.python.yml", &python).is_err());
    Ok(())
}

#[test]
fn every_embedded_rule_file_passes_its_own_examples() -> Result<(), String> {
    let checked = Engine::load(FILES)?;
    assert_eq!(checked.rules.len(), Engine::embedded()?.rules.len());
    Ok(())
}

#[test]
fn later_calls_keep_their_lines_after_a_damaged_initializer() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for (id, path, text, want) in [
        (
            "hot-path-serial-helper",
            "src/example.ts",
            "const broken = ;\nawait mapLimit<T>(items,1,op)",
            vec![2],
        ),
        (
            "hot-path-next-frame",
            "src/example.js",
            "const broken = ;\nasync function load() { const { setTimeout } = require('node:timers/promises'); setTimeout() }",
            vec![2],
        ),
        (
            "pbt-guards",
            "src/example.py",
            "broken = )\nimport hypothesis\nmax_examples=1",
            vec![3],
        ),
    ] {
        let (hits, partial) = engine.scan([(path, text)])?.into_parts();
        let lines: Vec<_> = hits
            .into_iter()
            .filter(|hit| hit.rule.as_deref() == Some(id))
            .filter_map(|hit| hit.line)
            .collect();
        assert_eq!(lines, want, "{path} {partial:?}");
        assert_eq!(partial.len(), 1);
    }
    Ok(())
}

#[test]
fn partial_record_is_rendered_once_per_path() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let bad = ("ui/item.js", "const broken = ;");
    let scan = engine.scan([bad, bad])?;
    assert_eq!(scan.partial_files.len(), 1);
    assert_eq!(
        scan.partial_files[0].to_string(),
        "ui/item.js not fully read (line 1, columns 1 to 16)"
    );
    Ok(())
}

#[test]
fn hook_line_numbers_include_record_separators() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let result = engine.scan_with_context([(
        "ui/a.js",
        "const sep = '\u{1e}\u{85}'; const color = '#123456';",
        Context {
            ui: true,
            ..Context::default()
        },
    )])?;
    let lines: Vec<_> = result
        .findings
        .iter()
        .filter(|hit| hit.rule.as_deref() == Some("ui-typed-values"))
        .map(|hit| hit.line)
        .collect();
    assert_eq!(lines, [Some(3)]);
    Ok(())
}

#[test]
fn long_script_lines_keep_their_ui_findings() -> Result<(), String> {
    let source = format!(
        "const list = \"{}\"; const a = 'bg-red-500'; const b = '#a12';",
        "'aa-bb',".repeat(40_000)
    );
    let engine = Engine::embedded()?;
    let start = std::time::Instant::now();
    let result = engine.scan_with_context([(
        "ui/a.js",
        source.as_str(),
        Context {
            ui: true,
            ..Context::default()
        },
    )])?;
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
    assert_eq!(
        result
            .findings
            .iter()
            .filter(|hit| hit.rule.as_deref() == Some("ui-typed-values"))
            .count(),
        2
    );
    Ok(())
}

#[test]
fn unread_types_cover_the_declaration_and_preserve_later_calls() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for declaration in [
        "export interface Box<out T> {\n  tag: 'jsonb'\n}",
        "interface Box<in T> {\n  tag: 'jsonb'\n}",
        "type Box<T> = import('x').Item<\n  'jsonb', T\n>;",
    ] {
        let source = format!("{declaration}\njsonb('ok');");
        for path in ["ui/t.ts", "ui/t.mts", "ui/t.cts", "ui/t.tsx"] {
            let result = engine.scan([(path, source.as_str())])?;
            assert!(
                result
                    .partial_files
                    .iter()
                    .any(|p| p.ranges.iter().any(|r| r.lines == (1..=3))),
                "{path} {declaration} {:?}",
                result.partial_files
            );
            assert_eq!(
                result.findings.iter().map(|h| h.line).collect::<Vec<_>>(),
                [Some(4)]
            );
        }
    }
    Ok(())
}

#[test]
fn unread_ambient_and_export_types_cover_their_body() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for source in [
        "declare module 'm' {\n global { interface C { tag: 'jsonb' } }\n}",
        "export type *\n as Group\n from 'jsonb';",
        "export default function (): {\n tag: 'jsonb';\n};",
        "declare module '*' with { type: 'text' } {\n export default 'jsonb';\n}",
    ] {
        let result = engine.scan([("src/t.ts", source)])?;
        assert!(
            result
                .partial_files
                .iter()
                .any(|p| p.ranges.iter().any(|r| r.lines == (1..=3))),
            "{source} {:?}",
            result.partial_files
        );
        assert!(result.findings.is_empty(), "{source}");
    }
    Ok(())
}

#[test]
fn theme_scope_requires_a_listed_word() {
    let context = Context {
        ui: true,
        ..Context::default()
    };
    assert!(Scope::Typed.reads("ui/colorss/a.ts", context));
    assert!(!Scope::Typed.reads("ui/colors/a.ts", context));
}

#[test]
fn source_suffixes_limit_json_rules() -> Result<(), String> {
    for (scope, included, excluded) in [
        ("json", "src/config.json", "src/labels.arb"),
        ("localization", "src/labels.arb", "src/config.json"),
    ] {
        let text = format!(
            r#"id: sample
language: json
scope: {scope}
rule: {{kind: document, regex: 'bad'}}
---
bad:
  - source: '"bad"'
    lines: [1]
good: ['"good"']
near: ['"ok"']
"#
        );
        let engine = Engine::load(&[("sample.json.yml", &text)])?;
        let input = r#""bad""#;
        let result = engine.scan([(included, input), (excluded, input)])?;
        assert!(result.partial_files.is_empty());
        assert_eq!(result.findings.len(), 1);
        assert_eq!(result.findings[0].file, included);
    }
    Ok(())
}

#[test]
fn intact_matches_survive_a_file_wide_error() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for (file, rule, line, source) in [
        (
            "tests/sample.test.ts",
            "real-clock-tests",
            5,
            r#"import { expect, test } from "vitest";
function broken( {
  return 1;
}
test("a", () => { expect(Date.now()).toBeGreaterThan(0); });"#,
        ),
        (
            "e2e/sample.spec.ts",
            "fixed-waits-tests",
            5,
            r#"import { test } from "@playwright/test";
function broken( {
}
test("t", async ({ page }) => {
  await page.waitForTimeout(500);
});"#,
        ),
        (
            "src/sample.ts",
            "silent-drops",
            5,
            r#"function broken( {
}
export async function load(url: string) {
  const res = await fetch(url);
  if (!res.ok) return null;
  return res.json();
}"#,
        ),
        (
            "lib/sample.dart",
            "hot-path-whole-rows",
            0,
            r#"void broken( {
}
Future<void> f(Db db) async {
  await db.rawQuery('select * from t');
}"#,
        ),
    ] {
        let report = engine.scan([(file, source)])?;
        assert_eq!(report.partial_files.len(), 1);
        let partial = &report.partial_files[0];
        assert_eq!(partial.file, file);
        assert!(!partial.ranges.is_empty());
        if line != 0 {
            let mark = match rule {
                "real-clock-tests" => "Date.now()",
                "fixed-waits-tests" => "page.waitForTimeout",
                _ => "if (!res.ok)",
            };
            let pos = source.find(mark).ok_or("missing call")?;
            assert!(
                !partial.ranges.iter().any(|span| span.bytes.contains(&pos)),
                "{partial:?}"
            );
        }
        let got: Vec<_> = report
            .findings
            .iter()
            .filter(|h| h.rule.as_deref() == Some(rule))
            .filter_map(|h| h.line)
            .collect();
        assert_eq!(got, if line == 0 { vec![] } else { vec![line] }, "{file}");
    }
    Ok(())
}

#[test]
fn ui_property_values_have_distinct_scopes() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let context = Context {
        ui: true,
        ..Context::default()
    };
    for ext in ["js", "jsx", "ts", "tsx"] {
        let path = format!("ui/screens/Card.{ext}");
        let mut code = r##"const card = {color: "red"};
const other = {width: "12px"};
const plain = {width: 10};
const style = {width: 10};
const s = "#1024";"##
            .to_string();
        let mut expected = vec![1, 2, 4, 5];
        if ext.ends_with('x') {
            code.push_str(
                "\nexport const View = () => <Chart options={{ backgroundColor: \"white\" }} />;",
            );
            expected.push(6);
        }
        let scan = engine.scan_with_context([(path.as_str(), code.as_str(), context)])?;
        let lines: Vec<_> = scan
            .findings
            .into_iter()
            .filter(|f| f.rule.as_deref() == Some("ui-typed-values"))
            .filter_map(|f| f.line)
            .collect();
        assert_eq!(lines, expected, "{ext}");
    }
    Ok(())
}

#[test]
fn source_suffixes_limit_yaml_rules() -> Result<(), String> {
    for (scope, included, excluded) in [
        (
            "workflow",
            ".github/workflows/build.yml",
            ".github/workflows/sub/build.yaml",
        ),
        ("pipeline", ".gitlab-ci.yml", "src/.gitlab-ci.yml"),
        ("pipeline", ".github/workflows/build.yaml", "config.yaml"),
    ] {
        let text = format!(
            r#"id: sample
language: yaml
scope: {scope}
rule: {{kind: stream, regex: 'bad'}}
---
bad:
  - source: '"bad"'
    lines: [1]
good: ['"good"']
near: ['"ok"']
"#
        );
        let engine = Engine::load(&[("sample.yaml.yml", &text)])?;
        let input = r#""bad""#;
        let result = engine.scan([(included, input), (excluded, input)])?;
        assert!(result.partial_files.is_empty());
        assert_eq!(result.findings.len(), 1);
        assert_eq!(result.findings[0].file, included);
    }
    Ok(())
}

#[test]
fn source_suffixes_select_their_own_grammar() -> Result<(), String> {
    for (language, extension, root, bad, good) in [
        ("bash", "sh", "program", r#"echo bad"#, r#"echo good"#),
        ("bash", "bash", "program", r#"echo bad"#, r#"echo good"#),
        ("json", "json", "document", r#""bad""#, r#""good""#),
        ("json", "arb", "document", r#""bad""#, r#""good""#),
        (
            "html",
            "html",
            "document",
            r#"<b>bad</b>"#,
            r#"<b>good</b>"#,
        ),
        ("css", "css", "stylesheet", r#".bad {}"#, r#".good {}"#),
        ("css", "scss", "stylesheet", r#".bad {}"#, r#".good {}"#),
        ("css", "less", "stylesheet", r#".bad {}"#, r#".good {}"#),
        ("yaml", "yaml", "stream", r#"x: bad"#, r#"x: good"#),
        ("yaml", "yml", "stream", r#"x: bad"#, r#"x: good"#),
        (
            "rust",
            "rs",
            "source_file",
            r#"fn bad() {}"#,
            r#"fn good() {}"#,
        ),
        (
            "swift",
            "swift",
            "source_file",
            "func bad() {}",
            "func good() {}",
        ),
        (
            "dart",
            "dart",
            "source_file",
            "void bad() {}",
            "void good() {}",
        ),
    ] {
        let rule = format!(
            "id: sample\nlanguage: {language}\nrule: {{kind: {root}, regex: '\\bbad\\b'}}\n---\nbad: [{{source: {bad:?}, lines: [1]}}]\ngood: [{good:?}]\nnear: [{:?}]",
            bad.replace("bad", "badger")
        );
        let file = format!("sample.{language}.yml");
        let engine = Engine::load(&[(&file, &rule)])?;
        let path = format!("src/file.{extension}");
        let scan = engine.scan([
            (path.as_str(), bad),
            ("src/file.skip", bad),
            (path.as_str(), good),
        ])?;
        assert!(scan.partial_files.is_empty());
        assert_eq!(scan.findings.len(), 1);
        assert_eq!(scan.findings[0].file, path);
    }
    Ok(())
}

#[test]
fn dart_rules_share_a_tree_and_read_their_own_scopes() -> Result<(), String> {
    let yaml = r#"id: first
language: Dart
rule: {kind: identifier, regex: '^bad$'}
---
bad:
  - source: 'void run() { bad(); }'
    lines: [1]
good: ['void run() { ok(); }']
near: ['void run() { badger(); }']
"#;
    let second = yaml
        .replace("first", "second")
        .replace("rule:", "scope: owned-source\nrule:");
    let engine = Engine::load(&[("first.dart.yml", yaml), ("second.dart.yml", &second)])?;
    let code = "void run() { bad(); }";
    let scan = engine.scan([
        ("lib/x.dart", code),
        ("test/x_test.dart", code),
        ("lib/x.dart.txt", code),
    ])?;
    assert!(scan.partial_files.is_empty());
    assert_eq!(scan.findings.len(), 2);
    assert_eq!(engine.parses.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!(
        engine
            .scan([("lib/x.dart", "void run( {")])?
            .partial_files
            .iter()
            .map(|p| p.file.as_str())
            .collect::<Vec<_>>(),
        ["lib/x.dart"]
    );
    let ui = Context {
        ui: true,
        ..Context::default()
    };
    let library = Context {
        library: true,
        ..ui
    };
    for (scope, path, context, want) in [
        ("colour", "lib/View.dart", ui, true),
        ("colour", "lib/Theme.dart", ui, false),
        ("typed", "lib/Palette.dart", ui, false),
        ("typed", "lib/View.dart", ui, true),
        ("screen", "lib/View.dart", ui, true),
        ("screen", "lib/View.dart", library, false),
        ("screen", "lib/View.dart", Context::default(), false),
        (
            "test-or-e2e",
            "integration_test/a.dart",
            Context::default(),
            true,
        ),
        ("test", "lib/a_test.dart", Context::default(), true),
    ] {
        let file = yaml.replace("rule:", &format!("scope: {scope}\nrule:"));
        let reader = Engine::load(&[("first.dart.yml", &file)])?;
        let scan = reader.scan_with_context([(path, code, context)])?;
        assert_eq!(!scan.findings.is_empty(), want, "{scope} {path}");
    }
    Ok(())
}

#[test]
fn expression_wrappers_keep_the_inner_value_and_location() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for (file, source, rule) in [
        ("a.py", "flags = [(False)] * n", "hot-path-bool-array"),
        ("a.js", "require?.(('mem'))", "hot-path-in-process-cache"),
        (
            "a.ts",
            "new Array(n).fill<number>((false) as boolean)",
            "hot-path-bool-array",
        ),
        (
            "a.tsx",
            "function f() { return RegExp?.<string>('x') }",
            "hot-path-regex-in-function",
        ),
        ("a.ts", "db.select().from?.(t)", "hot-path-whole-rows"),
    ] {
        let scan = engine.scan([(file, source)])?;
        assert!(
            scan.findings
                .iter()
                .any(|h| h.rule.as_deref() == Some(rule) && h.line == Some(1)),
            "{source}"
        );
    }
    Ok(())
}

#[test]
fn pattern_errors_identify_the_rule_and_bad_pattern() {
    let yaml = SAMPLE.replace("pattern: bad()", "pattern: 'foo(('");
    let error = Engine::load(&[(NAME, &yaml)]).err().unwrap_or_default();
    assert!(
        error.contains(NAME) && error.contains("first") && error.contains("foo(("),
        "{error}"
    );
}

#[test]
fn every_path_term_needs_a_hit_and_a_near_miss() {
    let mut accepted = Vec::new();
    for (name, text, old, typo) in [
        (
            "ui-atomic-layers.typescript.yml",
            include_str!("../../rules/ui-atomic-layers.typescript.yml"),
            "molecules]",
            "moleculez]",
        ),
        (
            "fixed-waits-tests.dart.yml",
            include_str!("../../rules/fixed-waits-tests.dart.yml"),
            "e2e]",
            "e2ee]",
        ),
    ] {
        let changed = text.replacen(old, typo, 1);
        assert_ne!(text, changed);
        if Engine::load(&[(name, &changed)]).is_ok() {
            accepted.push(typo);
        }
    }
    assert!(accepted.is_empty(), "{accepted:?}");
}

#[test]
fn example_paths_test_the_declared_folder_and_cannot_be_omitted() -> Result<(), String> {
    let name = "ui-atomic-layers.typescript.yml";
    let text = include_str!("../../rules/ui-atomic-layers.typescript.yml");
    Engine::load(&[(name, text)])?;
    let wrong = text.replace("folders: [atom, atoms]", "folders: [typo]");
    let message = Engine::load(&[(name, &wrong)]).err().unwrap_or_default();
    assert!(message.contains("expected lines"), "{message}");
    let missing = text.replacen("    path: ui/lib/atoms/View.tsx\n", "", 1);
    let message = Engine::load(&[(name, &missing)]).err().unwrap_or_default();
    assert!(message.contains("path"), "{message}");
    Ok(())
}

#[test]
fn partial_parse_does_not_drop_later_statements_or_files() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let report = engine.scan([
        (
            "a.ts",
            "export interface Box<in T> { value: T }\nnew Array(n).fill(false)",
        ),
        (
            "b.ts",
            "export interface Box<in out T> { value: T }\nnew Array(n).fill(false)",
        ),
        (
            "c.js",
            "import source x from './a.wasm';\nnew Array(n).fill(false)",
        ),
        ("d.ts", "This is entirely unrelated prose !@# ???"),
        ("e.ts", "new Array(n).fill(false)"),
    ])?;
    assert_eq!(
        report
            .partial_files
            .iter()
            .map(|p| p.file.as_str())
            .collect::<Vec<_>>(),
        ["a.ts", "b.ts", "c.js", "d.ts"]
    );
    assert_eq!(
        report
            .findings
            .iter()
            .map(|h| (h.file.as_str(), h.line))
            .collect::<Vec<_>>(),
        [
            ("a.ts", Some(2)),
            ("b.ts", Some(2)),
            ("c.js", Some(2)),
            ("e.ts", Some(1))
        ]
    );
    Ok(())
}

#[test]
fn generated_sources_are_skipped_before_parsing() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let generated = Context {
        generated: true,
        ..Context::default()
    };
    for (file, source) in [
        ("src/a.ts", "new Array(n).fill(false)"),
        ("src/a.js", "new Array(n).fill(false)"),
        ("src/a.py", "[False] * n"),
    ] {
        assert_eq!(engine.scan([(file, source)])?.findings.len(), 1);
        assert!(
            engine
                .scan_with_context([(file, source, generated)])?
                .findings
                .is_empty()
        );
    }
    assert_eq!(engine.parses.load(std::sync::atomic::Ordering::Relaxed), 3);
    Ok(())
}

#[test]
fn python_paths_and_imports_limit_hook_rules() -> Result<(), String> {
    for (scope, file, prefix, expected) in [
        ("owned-source", "src/a.py", "", true),
        ("owned-source", "tests/a.py", "", false),
        ("owned-source", "src/a.pyi", "", false),
        ("owned-source", ".hooks/a.py", "", false),
        ("module", "src/__init__.py", "", false),
        ("module", "tests/fixtures/a.py", "", false),
        ("module", "src/fixtures/a.py", "", true),
        ("module", "tests/a.py", "", true),
        ("module", "src/a.pyi", "", false),
        ("test-or-e2e", "tests/a.py", "import selenium", true),
        ("test-or-e2e", "test_a.py", "from appium import x", true),
        (
            "test-or-e2e",
            "tests/a.py",
            "import playwright.sync_api as p",
            true,
        ),
        ("test-or-e2e", "tests/a.py", "# import playwright", false),
        ("test-or-e2e", "tests/a.py", "import selenium_extra", false),
        ("test-or-e2e", "tests/a.py", "", false),
        ("test-or-e2e", "e2e/a.py", "", true),
    ] {
        let mut yaml = SAMPLE
            .replace("TypeScript", "Python")
            .replace("rule:", &format!("scope: {scope}\nrule:"));
        if scope == "test-or-e2e" {
            yaml = yaml
                .replace(
                    "pattern: bad()",
                    "all: [{pattern: bad()}, {pattern: '$WAIT'}]\nwhen:\n  WAIT: uiTest",
                )
                .replace("source: bad()", "source: import playwright; bad()");
        }
        let yaml = if scope == "test-or-e2e" {
            example_paths(&yaml, "tests/sample.py")
        } else {
            yaml
        };
        let engine = Engine::load(&[("first.python.yml", &yaml)])?;
        let source = format!("{prefix}\nbad()");
        assert_eq!(
            !engine.scan([(file, source.as_str())])?.findings.is_empty(),
            expected,
            "{scope} {file} {prefix}"
        );
    }
    Ok(())
}

#[test]
fn python_uses_the_same_reader_and_scope_checks() -> Result<(), String> {
    let py = SAMPLE.replace("TypeScript", "Python");
    let name = "first.python.yml";
    refused(&py, name);
    let engine = Engine::load(&[(name, &py), (NAME, SAMPLE)])?;
    for (file, count) in [
        ("src/a.py", 1),
        ("src/a.pyi", 1),
        ("src/test_a.py", 0),
        ("tests/a.py", 0),
        ("conftest.py", 0),
        ("src/a.ts", 1),
        ("src/a.py.txt", 0),
    ] {
        assert_eq!(
            engine.scan([(file, "bad()")])?.findings.len(),
            count,
            "{file}"
        );
    }
    assert_eq!(
        engine
            .scan([("src/a.py", "def :")])?
            .partial_files
            .iter()
            .map(|p| p.file.as_str())
            .collect::<Vec<_>>(),
        ["src/a.py"]
    );
    let broken = py.replace("lines: [1]", "lines: [2]");
    assert!(Engine::load(&[(name, &broken)]).is_err());
    Ok(())
}

#[test]
fn test_scope_uses_test_names_e2e_folders_and_imports() -> Result<(), String> {
    for (scope, file, prefix, expected) in [
        ("test", "src/a.ts", "", false),
        ("test", "tests/a.ts", "", true),
        ("test", "src/__tests__/x.mts", "", true),
        ("test", "test_a.cts", "", true),
        ("test", "x_test.ts", "", true),
        ("test", "a.test.tsx", "", true),
        ("test", "test_driver/a.ts", "", true),
        ("test", "integration_test/a.ts", "", true),
        ("test", "src/e2e/a.ts", "", false),
        ("test-or-e2e", "src/e2e/a.ts", "", true),
        ("test-or-e2e", "src/a.ts", "import 'react';", false),
        ("test-or-e2e", ".hooks/test/x.ts", "", false),
        ("owned", "src/a.ts", "", true),
        ("owned", "x.spec.ts", "", true),
        (
            "journey",
            "x.ts",
            "import {test} from '@playwright/test';",
            true,
        ),
        (
            "journey",
            "x.ts",
            "const p=require('@playwright/test');",
            true,
        ),
        ("journey", "x.ts", "import('@playwright/test');", true),
        ("journey", "x.ts", "const p='@playwright/test';", false),
        ("journey", "x.ts", "// import '@playwright/test';\n", false),
    ] {
        let yaml = SAMPLE
            .replace("rule:", &format!("scope: {scope}\nrule:"))
            .replace("source: bad()", "source: import '@playwright/test'; bad()");
        let engine = Engine::load(&[(NAME, &yaml)])?;
        let source = format!("{prefix}bad()");
        assert_eq!(
            !engine.scan([(file, source.as_str())])?.findings.is_empty(),
            expected,
            "{file} {prefix}"
        );
        let generated = Context {
            generated: true,
            ..Context::default()
        };
        assert!(
            engine
                .scan_with_context([(file, source.as_str(), generated)])?
                .findings
                .is_empty()
        );
    }
    Ok(())
}

#[test]
fn ui_operations_in_tests_share_import_and_path_checks() -> Result<(), String> {
    let yaml = SAMPLE.replace("  pattern: bad()", "  all: [{pattern: 'bad()'}, {pattern: '$MATCH'}]\nscope: test-or-e2e\nwhen: {MATCH: uiTest}")
        .replace("source: bad()", "source: import 'react'; bad()");
    let yaml = example_paths(&yaml, "tests/sample.ts");
    let engine = Engine::load(&[(NAME, &yaml)])?;
    for (file, source, hit) in [
        ("tests/x.ts", "bad()", false),
        ("tests/x.tsx", "bad()", true),
        ("e2e/x.ts", "bad()", true),
        ("tests/x.ts", "import '@testing-library/dom';bad()", true),
        ("tests/x.ts", "require('react');bad()", true),
        ("tests/x.ts", "const s='react';bad()", false),
        ("tests/x.ts", "import 'reactive';bad()", false),
    ] {
        assert_eq!(
            !engine.scan([(file, source)])?.findings.is_empty(),
            hit,
            "{file} {source}"
        );
    }
    Ok(())
}

#[test]
fn path_conditions_apply_only_to_the_branch_that_captured_a_node() -> Result<(), String> {
    let yaml = SAMPLE.replace(
        "  pattern: bad()",
        "  any:\n    - all: [{pattern: 'bad()'}, {pattern: '$HIT'}]\n    - pattern: 'other()'\nwhen:\n  HIT: {folders: [lower, leaf]}",
    );
    let yaml = example_paths(&yaml, "lower/leaf/ButtonGroup.ts");
    let engine = Engine::load(&[(NAME, &yaml)])?;
    for (file, count) in [
        ("a/leaf/x.ts", 2),
        ("lower/sub/y.ts", 2),
        ("lowercase/z.ts", 1),
    ] {
        assert_eq!(
            engine.scan([(file, "bad();other()")])?.findings.len(),
            count
        );
    }
    refused(&yaml.replace("HIT:", "UNKNOWN:"), "UNKNOWN");
    let suffix = yaml.replace("folders: [lower, leaf]", "exceptStemSuffix: button");
    let suffix = suffix.replace(
        "bad(1)', path: lower/leaf/ButtonGroup.ts",
        "bad()', path: lower/leaf/SaveButton.ts",
    );
    let scoped = Engine::load(&[(NAME, &suffix)])?;
    for (file, count) in [("SaveButton.tsx", 1), ("ButtonGroup.tsx", 2)] {
        assert_eq!(
            scoped.scan([(file, "bad();other()")])?.findings.len(),
            count
        );
    }
    refused(&yaml.replace("folders:", "folder:"), "folder");
    Ok(())
}

#[test]
fn scope_uses_membership_theme_and_rendering_context() -> Result<(), String> {
    let ui = Context {
        ui: true,
        ..Context::default()
    };
    let library = Context {
        library: true,
        ..ui
    };
    let generated = Context {
        generated: true,
        ..ui
    };
    let code = "bad()";
    for (scope, path, context, source, expected) in [
        ("screen", "src/x.tsx", ui, code, true),
        ("screen", "src/x.tsx", Context::default(), code, false),
        ("screen", "src/x.tsx", library, code, false),
        ("screen", "src/x.tsx", generated, code, false),
        ("screen", "app/a/route.ts", ui, code, false),
        ("screen", "pages/api/a.ts", ui, code, false),
        (
            "screen",
            "a.ts",
            ui,
            "const s = '<!doctype html>'; bad()",
            false,
        ),
        (
            "screen",
            "a.tsx",
            ui,
            "import {ImageResponse} from 'next/og'; new ImageResponse(); bad()",
            false,
        ),
        (
            "base",
            "a.tsx",
            ui,
            "import {Document} from '@react-pdf/renderer'; use(Document); bad()",
            false,
        ),
        (
            "base",
            "a.tsx",
            ui,
            "import {Html} from '@react-email/components'; use(Html); bad()",
            false,
        ),
        (
            "base",
            "a.tsx",
            ui,
            "import {Html} from '@react-email/components'; bad()",
            true,
        ),
        ("base", "a.tsx", library, code, false),
        ("base", "app/a/route.ts", ui, code, true),
        ("typed", "ui/Theme.ts", library, code, false),
        ("typed", "ui/Theme.tsx", library, code, true),
        ("colour", "ui/MyTokens.tsx", ui, code, false),
        ("colour", "src/palettes/x.ts", ui, code, false),
        ("colour", "src/tailwind.config.ts", ui, code, false),
        ("colour", "src/Colourful.ts", ui, code, true),
        ("jsx", "src/x.ts", ui, code, false),
        ("jsx", "src/x.tsx", ui, code, true),
        ("loading", "src/x.ts", ui, code, false),
        ("loading", "src/x.tsx", library, code, true),
        (
            "library",
            "ui/atoms/X.tsx",
            library,
            "export const X=bad()",
            true,
        ),
        (
            "library",
            "ui/atoms/X.stories.tsx",
            library,
            "export const X=bad()",
            false,
        ),
        ("library", "ui/atoms/X.tsx", library, code, false),
    ] {
        let yaml = SAMPLE.replace("rule:", &format!("scope: {scope}\nrule:"));
        let engine = Engine::load(&[(NAME, &yaml)])?;
        let hits = engine
            .scan_with_context([(path, source, context)])?
            .findings;
        assert_eq!(!hits.is_empty(), expected, "{scope} {path} {source}");
    }
    Ok(())
}

#[test]
fn ui_scope_selects_owned_web_files_without_changing_production_rules() -> Result<(), String> {
    let web = SAMPLE.replace("rule:", "scope: web\nrule:");
    let engine = Engine::load(&[(NAME, &web)])?;
    for path in [
        "src/a.mts",
        "tests/a.ts",
        ".hooks/a.ts",
        ".agents/a.ts",
        ".claude/a.ts",
        "src/test_a.ts",
        "src/a_test.ts",
        "src/a.spec.tsx",
    ] {
        assert!(
            engine.scan([(path, "bad()")])?.findings.is_empty(),
            "{path}"
        );
    }
    assert_eq!(engine.scan([("src/a.ts", "bad()")])?.findings.len(), 1);
    refused(&web.replace("scope: web", "scope: wrong"), "wrong");
    Ok(())
}

#[test]
fn constants_fold_literal_expressions_and_names_with_one_write() -> Result<(), String> {
    let numbers = r#"id: first
language: TypeScript
rule:
  pattern: check($VALUE)
constants:
  VALUE: {below: 17}
---
bad:
  - source: 'let n = 1; check(n)'
    lines: [1]
  - source: 'const n = 1; { check(n); let n = 1 }'
    lines: [1]
  - source: 'check(8 + 8); check(2 ** 4); check(-1); check((32 / 2)); check(19 % 4)'
    lines: [1, 1, 1, 1, 1]
  - source: 'const n = 0x10; function f() { check(n); check(3 * 6 - 2) }'
    lines: [1, 1]
good: ['check(8 + 9)', 'check(1 / 0)', 'check("1")']
near:
  - 'let n = 1; n = 20; check(n)'
  - 'let n = 1; n++; check(n)'
  - 'const n = 1; function f(n: number) { check(n) }'
  - 'const n = 1; { const n = 40; check(n) }'
  - 'const n = 1; { check(n); let n = 40 }'
  - 'const n = 8 + 8; check(n)'
  - 'const n = read(); check(n)'
  - 'const n = 1; check(n + 1)'
  - 'const n = 1; { const {n} = obj; check(n) }'
  - 'const n = 1; for (let n of xs) check(n)'
  - 'const n = 1; try {} catch (n) { check(n) }'
"#;
    let engine = Engine::load(&[(NAME, numbers)])?;
    let hits = engine
        .scan([
            ("a.ts", "const wait = 1; check(wait)"),
            ("b.ts", "check(wait)"),
        ])?
        .findings;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].file, "a.ts");
    assert_eq!(engine.parses.load(std::sync::atomic::Ordering::Relaxed), 2);
    refused(&numbers.replace("below:", "belwo:"), "belwo");
    refused(&numbers.replace("VALUE:", "TYPO:"), "TYPO");
    let moves = Engine::read(
        &[(NAME, &numbers.replace("{below: 17}", "moveEvent"))],
        false,
    )?;
    let joined = moves.scan([("a.ts", "check('mouse' + 'move')")])?;
    assert_eq!(joined.findings.len(), 1);
    Ok(())
}

fn example_paths(yaml: &str, file: &str) -> String {
    yaml.replace(
        "    lines: [1]",
        &format!("    path: {file}\n    lines: [1]"),
    )
    .replace("['ok()']", &format!("[{{source: 'ok()', path: {file}}}]"))
    .replace(
        "['bad(1)']",
        &format!("[{{source: 'bad(1)', path: {file}}}]"),
    )
}

const NAME: &str = "first.typescript.yml";
const SAMPLE: &str = "id: first
language: TypeScript
rule:
  pattern: bad()
---
bad:
  - source: bad()
    lines: [1]
good: ['ok()']
near: ['bad(1)']
";

fn refused(text: &str, cause: &str) {
    let error = Engine::load(&[(NAME, text)]).err().unwrap_or_default();
    assert!(
        error.contains(NAME) && error.contains(cause),
        "{cause}: {error}"
    );
}

#[test]
fn bad_rule_files_name_the_file_and_cause() {
    for (old, new, cause) in [
        (
            "pattern: bad()",
            "regex: '@{ui_library.UNKNOWN}'",
            "unknown hook table",
        ),
        ("id: first", "id: wrong", "wrong"),
        ("rule:", "typo: yes\nrule:", "typo"),
        ("pattern:", "patern:", "patern"),
        ("near:", "typo: []\nnear:", "typo"),
        ("bad:\n  - source: bad()\n    lines: [1]", "bad: []", "bad"),
        ("bad:\n  - source: bad()\n    lines: [1]", "", "bad"),
        ("lines: [1]", "lines: []", "bad"),
        ("good: ['ok()']", "", "good"),
        ("good: ['ok()']", "good: []", "good"),
        ("near: ['bad(1)']", "near: []", "near"),
        ("source: bad()", "source: ok()", "bad"),
        ("lines: [1]", "lines: [2]", "bad"),
        ("good: ['ok()']", "good: ['bad()']", "good"),
        ("near: ['bad(1)']", "near: ['bad()']", "near"),
    ] {
        refused(&SAMPLE.replace(old, new), cause);
    }
}

#[test]
fn two_rules_share_one_parse_and_both_files_are_read() -> Result<(), String> {
    let second = SAMPLE.replace("first", "second");
    let engine = Engine::load(&[(NAME, SAMPLE), ("second.typescript.yml", &second)])?;
    let hits = engine.scan([("a.ts", "bad()")])?.findings;
    assert_eq!(engine.parses.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!(
        hits.iter().map(|h| h.rule.as_deref()).collect::<Vec<_>>(),
        [Some("first"), Some("second")]
    );
    let hits = Engine::load(&[(NAME, SAMPLE)])?
        .scan([("a.ts", "bad()"), ("b.ts", "\nbad()")])?
        .findings;
    assert_eq!(
        hits.iter()
            .map(|h| (h.file.as_str(), h.line))
            .collect::<Vec<_>>(),
        [("a.ts", Some(1)), ("b.ts", Some(2))]
    );
    Ok(())
}

#[test]
fn syntax_errors_mark_the_file_and_preserve_intact_matches() -> Result<(), String> {
    let engine = Engine::load(&[(NAME, SAMPLE)])?;
    for text in ["bad();\nconst = ;", "bad();\nif (a) {"] {
        let report = engine.scan([("broken.ts", text), ("valid.ts", "bad()")])?;
        assert_eq!(
            report
                .partial_files
                .iter()
                .map(|p| p.file.as_str())
                .collect::<Vec<_>>(),
            ["broken.ts"]
        );
        assert_eq!(
            report
                .findings
                .iter()
                .map(|h| h.file.as_str())
                .collect::<Vec<_>>(),
            ["broken.ts", "valid.ts"]
        );
    }
    Ok(())
}

#[test]
fn eight_endings_use_their_grammar() -> Result<(), String> {
    let js = SAMPLE
        .replace("TypeScript", "JavaScript")
        .replace("first", "other");
    let engine = Engine::load(&[(NAME, SAMPLE), ("other.javascript.yml", &js)])?;
    for ext in ["ts", "tsx", "cts", "mts", "js", "jsx", "mjs", "cjs"] {
        let source = match ext {
            "tsx" | "jsx" => "const view = <b>{bad()}</b>",
            "ts" | "cts" | "mts" => "const value = <number>bad()",
            _ => "bad()",
        };
        let name = format!("a.{ext}");
        let hits = engine.scan([(name.as_str(), source)])?.findings;
        let id = if ext.contains('t') { "first" } else { "other" };
        assert_eq!(hits.len(), 1, "{ext}");
        assert_eq!(hits[0].rule.as_deref(), Some(id));
    }
    Ok(())
}

#[test]
fn only_production_paths_are_scanned() -> Result<(), String> {
    let engine = Engine::load(&[(NAME, SAMPLE)])?;
    for name in [
        "tests/a.ts",
        "p/.agents/a.ts",
        "test/a.ts",
        "integration_test/a.ts",
        "test_driver/a.ts",
        "__tests__/a.ts",
        "x/UnitTests/a.ts",
        "a.test.ts",
        "a.spec.ts",
        "a.spec.b/c.ts",
        "test_x.py/a.ts",
        "x_test.py/a.ts",
        "conftest.py/a.ts",
        "x_test.dart/a.ts",
        "xTests.swift/a.ts",
        "a.txt",
    ] {
        assert!(
            engine.scan([(name, "bad()")])?.findings.is_empty(),
            "{name}"
        );
    }
    assert_eq!(engine.scan([("src/a.ts", "bad()")])?.findings.len(), 1);
    Ok(())
}

#[test]
fn every_rule_in_the_folder_runs_its_examples() -> Result<(), String> {
    let mut names = std::fs::read_dir("rules")
        .map_err(|e| e.to_string())?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    for name in names.clone() {
        if let Some(base) = name
            .to_str()
            .and_then(|name| name.strip_suffix(".typescript.yml"))
        {
            names.push(format!("{base}.javascript.yml").into());
        }
    }
    names.sort();
    names.dedup();
    assert_eq!(
        names,
        FILES
            .iter()
            .map(|(name, _)| std::ffi::OsString::from(name))
            .collect::<Vec<_>>()
    );
    Engine::embedded()?;
    Ok(())
}

/// Whether a part of a rule reads every place of a file.
fn reads_the_file(part: &serde_json::Value) -> bool {
    use serde_json::Value::{Array, Object};
    match part {
        Object(keys) => {
            let whole = keys.get("kind").is_some_and(|kind| {
                ["module", "program", "source_file"].contains(&kind.as_str().unwrap_or(""))
            });
            whole && keys.get("has").is_some_and(|has| has["stopBy"] == "end")
                || keys.values().any(reads_the_file)
        }
        Array(parts) => parts.iter().any(reads_the_file),
        _ => false,
    }
}

/// `all`, `any` and `not` run before `inside` and `has` of the same level, wherever they are written.
fn reads_the_file_too_early(part: &serde_json::Value) -> bool {
    use serde_json::Value::{Array, Object};
    match part {
        Object(keys) => {
            let early = ["all", "any", "not"]
                .iter()
                .any(|key| keys.get(*key).is_some_and(reads_the_file));
            let cheap = ["inside", "has", "precedes", "follows"]
                .iter()
                .any(|key| keys.contains_key(*key));
            early && cheap || keys.values().any(reads_the_file_too_early)
        }
        Array(parts) => parts.iter().any(reads_the_file_too_early),
        _ => false,
    }
}

#[test]
fn a_rule_reads_the_whole_file_only_for_what_its_cheap_parts_leave() -> Result<(), String> {
    let mut early = Vec::new();
    for (name, text) in FILES {
        let (rule, _, _) = schema::documents(name, text)?;
        if reads_the_file_too_early(&rule["rule"]) {
            early.push(*name);
        }
    }
    assert!(
        early.is_empty(),
        "put the parts under `all`, the one that reads the file last: {early:?}"
    );
    Ok(())
}

#[test]
fn ignored_options_and_unknown_nested_keys_are_refused() {
    for (key, value) in [
        ("files", "['nothing/**']"),
        ("ignores", "['**']"),
        ("severity", "off"),
        ("fix", "good()"),
        ("message", "hello"),
        ("transform", "{}"),
        ("utils", "{unused: {kind: number}}"),
        ("metadata", "{}"),
        ("url", "x"),
    ] {
        refused(&format!("{key}: {value}\n{SAMPLE}"), key);
    }
    for (key, body) in [
        (
            "stopby",
            "inside: {kind: expression_statement, stopby: end}",
        ),
        ("stobBy", "has: {kind: arguments, stobBy: end}"),
        (
            "unknown",
            "not: {any: [{inside: {kind: function_expression, unknown: x}}]}",
        ),
        (
            "typo",
            "has: {kind: arguments, stopBy: {kind: program, typo: end}}",
        ),
        (
            "extra",
            "inside: {kind: expression_statement, pattern: {context: 'bad()', selector: call_expression, extra: 1}}",
        ),
    ] {
        refused(
            &SAMPLE.replace("  pattern: bad()", &format!("  pattern: bad()\n  {body}")),
            key,
        );
    }
    refused(
        &SAMPLE.replace(
            "rule:",
            "constraints: {A: {has: {kind: number, stobBy: end}}}\nrule:",
        ),
        "stobBy",
    );
}

#[test]
fn missing_ids_and_malformed_names_are_refused() {
    for (name, text) in [
        (".typescript.yml", SAMPLE.replace("id: first\n", "")),
        (".typescript.yml", SAMPLE.replace("first", "''")),
        (".hidden.typescript.yml", SAMPLE.replace("first", ".hidden")),
        (
            "two.parts.typescript.yml",
            SAMPLE.replace("first", "two.parts"),
        ),
        ("first.ts.yml", SAMPLE.to_string()),
        ("first.javascript.yml", SAMPLE.to_string()),
    ] {
        let error = Engine::load(&[(name, &text)]).err().unwrap_or_default();
        assert!(
            error.contains(name) && (error.contains("id") || error.contains("filename")),
            "{name} {error}"
        );
    }
}

#[test]
fn duplicate_rule_id_and_language_never_double_the_findings() -> Result<(), String> {
    let scoped = SAMPLE.replace("rule:", "scope: jsx\nrule:");
    let duplicate = Engine::load(&[(NAME, &scoped), (NAME, &scoped)]);
    assert!(duplicate.err().is_some_and(|e| e.contains("duplicate")));
    let js = SAMPLE.replace("TypeScript", "JavaScript");
    let engine = Engine::load(&[(NAME, SAMPLE), ("first.javascript.yml", &js)])?;
    assert_eq!(
        engine
            .scan([("a.ts", "bad()"), ("b.js", "bad()")])?
            .findings
            .len(),
        2
    );
    let error = Engine::load(&[(NAME, SAMPLE), (NAME, SAMPLE)])
        .err()
        .unwrap_or_default();
    assert!(
        error.contains(NAME) && error.contains("duplicate"),
        "{error}"
    );
    Ok(())
}
