use super::*;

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
    names.retain(|name| name != "README.md");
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
