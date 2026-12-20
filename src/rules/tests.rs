use super::*;

#[test]
fn constants_fold_only_literal_expressions_and_same_file_const_literals() -> Result<(), String> {
    let numbers = r#"id: first
language: TypeScript
rule:
  pattern: check($VALUE)
constants:
  VALUE: {below: 17}
---
bad:
  - source: 'check(8 + 8); check(2 ** 4); check(-1); check((32 / 2)); check(19 % 4)'
    lines: [1, 1, 1, 1, 1]
  - source: 'const n = 0x10; function f() { check(n); check(3 * 6 - 2) }'
    lines: [1, 1]
good: ['check(8 + 9)', 'check(1 / 0)', 'check("1")']
near:
  - 'let n = 1; check(n)'
  - 'const n = 1; function f(n: number) { check(n) }'
  - 'const n = 1; { const n = 40; check(n) }'
  - 'const n = 1; { check(n); let n = 1 }'
  - 'const n = 8 + 8; check(n)'
  - 'const n = read(); check(n)'
  - 'const n = 1; check(n + 1)'
  - 'const n = 1; { const {n} = obj; check(n) }'
  - 'const n = 1; for (let n of xs) check(n)'
  - 'const n = 1; try {} catch (n) { check(n) }'
"#;
    let engine = Engine::load(&[(NAME, numbers)])?;
    let hits = engine.scan([
        ("a.ts", "const wait = 1; check(wait)"),
        ("b.ts", "check(wait)"),
    ])?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].file, "a.ts");
    assert_eq!(engine.parses.get(), 2);
    refused(&numbers.replace("below:", "belwo:"), "belwo");
    refused(&numbers.replace("VALUE:", "TYPO:"), "TYPO");
    Ok(())
}

#[test]
fn text_constants_count_characters_and_words_after_joining() -> Result<(), String> {
    let text = r#"id: first
language: TypeScript
rule:
  pattern: check($VALUE)
constants:
  VALUE: {unlessText: {characters: 20, words: 2}}
---
bad:
  - source: 'check("123456789 " + "123456789"); check("12345678901234567890")'
    lines: [1, 1]
  - source: 'check("é23456789 123456789"); check(read())'
    lines: [1, 1]
good:
  - 'check("123456789 " + "1234567890")'
  - 'function f() { check(why) } const why = "Each step uses the previous result";'
near: ['check("123456789 " + ("12345" + "67890"))']
"#;
    Engine::load(&[(NAME, text)])?;
    refused(&text.replace("words:", "wrods:"), "wrods");
    Ok(())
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
    let hits = engine.scan([("a.ts", "bad()")])?;
    assert_eq!(engine.parses.get(), 1);
    assert_eq!(
        hits.iter().map(|h| h.rule.as_deref()).collect::<Vec<_>>(),
        [Some("first"), Some("second")]
    );
    let hits = Engine::load(&[(NAME, SAMPLE)])?.scan([("a.ts", "bad()"), ("b.ts", "\nbad()")])?;
    assert_eq!(
        hits.iter()
            .map(|h| (h.file.as_str(), h.line))
            .collect::<Vec<_>>(),
        [("a.ts", Some(1)), ("b.ts", Some(2))]
    );
    Ok(())
}

#[test]
fn syntax_errors_refuse_the_file_even_after_a_match() -> Result<(), String> {
    let engine = Engine::load(&[(NAME, SAMPLE)])?;
    for text in ["bad();\nconst = ;", "bad();\nif (a) {"] {
        let error = engine.scan([("broken.ts", text)]).err().unwrap_or_default();
        assert!(
            error.contains("broken.ts") && error.contains("parse"),
            "{error}"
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
        let hits = engine.scan([(name.as_str(), source)])?;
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
        assert!(engine.scan([(name, "bad()")])?.is_empty(), "{name}");
    }
    assert_eq!(engine.scan([("src/a.ts", "bad()")])?.len(), 1);
    Ok(())
}

#[test]
fn every_rule_in_the_folder_runs_its_examples() -> Result<(), String> {
    let mut names = std::fs::read_dir("rules")
        .map_err(|e| e.to_string())?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    names.retain(|name| name != "README.md" && name != "CANDIDATES.md");
    names.sort();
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
    let js = SAMPLE.replace("TypeScript", "JavaScript");
    let engine = Engine::load(&[(NAME, SAMPLE), ("first.javascript.yml", &js)])?;
    assert_eq!(
        engine.scan([("a.ts", "bad()"), ("b.js", "bad()")])?.len(),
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
