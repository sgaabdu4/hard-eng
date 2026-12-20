use hard_eng::rules::Engine;

fn annotated(id: &str) -> Option<&'static str> {
    match id {
        "regex-built-in-function-javascript" => Some("hot-path-regex-in-function"),
        "bool-array-javascript" => Some("hot-path-bool-array"),
        "in-process-cache-javascript" => Some("hot-path-in-process-cache"),
        "whole-row-query-javascript" | "whole-row-sql" => Some("hot-path-whole-rows"),
        "set-built-in-loop-javascript" => Some("hot-path-set-in-loop"),
        "sequential-awaits-javascript" => Some("hot-path-sequential-awaits"),
        "json-column-javascript" => Some("hot-path-json-column"),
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
        for hit in engine.scan([(file, source.as_str())])? {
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
