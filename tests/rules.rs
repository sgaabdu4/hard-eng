use hard_eng::rules::Engine;

#[test]
fn long_loop_bodies_still_report_the_parse_line() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for n in [100, 101] {
        let source = format!(
            "for (const [x,y] of pairs) {{{}URL.parse(base); }}",
            "\n".repeat(n)
        );
        for path in ["long.ts", "long.js"] {
            let (hits, partial) = engine.scan([(path, source.as_str())])?.into_parts();
            assert!(partial.is_empty());
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].rule.as_deref(), Some("hot-path-url-parse-in-loop"));
            assert_eq!(
                hits[0].line,
                Some(u32::try_from(n + 1).map_err(|e| e.to_string())?)
            );
        }
    }
    Ok(())
}

fn annotated(id: &str) -> Option<&'static str> {
    match id {
        "regex-built-in-function-javascript" => Some("hot-path-regex-in-function"),
        "bool-array-javascript" => Some("hot-path-bool-array"),
        "in-process-cache-javascript" => Some("hot-path-in-process-cache"),
        "whole-row-query-javascript" | "whole-row-sql" => Some("hot-path-whole-rows"),
        "set-built-in-loop-javascript" => Some("hot-path-set-in-loop"),
        "sequential-awaits-javascript" => Some("hot-path-sequential-awaits"),
        "json-column-javascript" => Some("hot-path-json-column"),
        "serial-bounded-helper-javascript" | "serial-bounded-helper-javascript-options" => {
            Some("hot-path-serial-helper")
        }
        "next-frame-call-javascript" => Some("hot-path-next-frame"),
        "url-parse-in-loop-javascript" | "url-parse-in-loop-javascript-destructuring" => {
            Some("hot-path-url-parse-in-loop")
        }
        _ => None,
    }
}

#[test]
fn exact_annotated_lines_from_17f491410() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for (file, fixture) in [
        ("app.ts", include_str!("fixtures/rules/hot-path/app.ts.txt")),
        (
            "url_loops.ts",
            include_str!("fixtures/rules/hot-path/url_loops.ts.txt"),
        ),
        (
            "o1_loops.ts",
            include_str!("fixtures/rules/hot-path/o1_loops.ts.txt"),
        ),
        (
            "variant_javascript_ordered_nested_pairs.js",
            include_str!("fixtures/rules/hot-path/variant_javascript_ordered_nested_pairs.js.txt"),
        ),
        (
            "r10_c1_javascript.js",
            include_str!("fixtures/rules/hot-path/r10_c1_javascript.js.txt"),
        ),
        (
            "r10_c1_typescript.ts",
            include_str!("fixtures/rules/hot-path/r10_c1_typescript.ts.txt"),
        ),
        (
            "r11_c1_javascript.js",
            include_str!("fixtures/rules/hot-path/r11_c1_javascript.js.txt"),
        ),
        (
            "r11_c1_typescript.ts",
            include_str!("fixtures/rules/hot-path/r11_c1_typescript.ts.txt"),
        ),
        (
            "r12_generic_controls.ts",
            include_str!("fixtures/rules/hot-path/r12_generic_controls.ts.txt"),
        ),
        (
            "r13_visible_javascript.js",
            include_str!("fixtures/rules/hot-path/r13_visible_javascript.js.txt"),
        ),
        (
            "r13_visible_typescript.ts",
            include_str!("fixtures/rules/hot-path/r13_visible_typescript.ts.txt"),
        ),
        (
            "r14_immutable_typescript.ts",
            include_str!("fixtures/rules/hot-path/r14_immutable_typescript.ts.txt"),
        ),
        (
            "timers.js",
            include_str!("fixtures/rules/hot-path/timers.js.txt"),
        ),
        (
            "timers.ts",
            include_str!("fixtures/rules/hot-path/timers.ts.txt"),
        ),
        (
            "timers_promises.js",
            include_str!("fixtures/rules/hot-path/timers_promises.js.txt"),
        ),
        (
            "timers_promises.ts",
            include_str!("fixtures/rules/hot-path/timers_promises.ts.txt"),
        ),
        (
            "timers_promises_alias.ts",
            include_str!("fixtures/rules/hot-path/timers_promises_alias.ts.txt"),
        ),
    ] {
        let mut expected = Vec::new();
        let mut source = String::new();
        for (index, line) in fixture.lines().enumerate() {
            if let Some(id) = line
                .split_once("ruleid: ")
                .and_then(|(_, text)| text.split_whitespace().next())
            {
                if let Some(rule) = annotated(id) {
                    expected.push((
                        rule.to_owned(),
                        u32::try_from(index + 2).map_err(|e| e.to_string())?,
                    ));
                }
            } else {
                source.push_str(line);
            }
            source.push('\n');
        }
        let mut actual = Vec::new();
        let (hits, partial) = engine.scan([(file, source.as_str())])?.into_parts();
        assert!(partial.is_empty(), "{partial:?}");
        for hit in hits {
            assert_eq!(hit.file, file);
            actual.push((
                hit.rule.ok_or("missing rule")?,
                hit.line.ok_or("missing line")?,
            ));
        }
        expected.sort();
        actual.sort();
        assert_eq!(actual, expected, "{file}");
    }
    Ok(())
}
