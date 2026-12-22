use ast_grep_core::{AstGrep, Node, tree_sitter::StrDoc};
use ast_grep_language::SupportLang as Lang;
use hard_eng::rules::{Context, Engine};
use serde_json::json;
use std::{collections::BTreeSet, fs, io::Write, ops::Range};

fn variants(source: &str, lang: Lang) -> Result<BTreeSet<(&'static str, String)>, String> {
    let doc = StrDoc::try_new(source, lang).map_err(|e| e.to_string())?;
    let tree = AstGrep::doc(doc);
    let mut output = BTreeSet::new();
    let python = lang == Lang::Python;
    let typed = matches!(lang, Lang::TypeScript | Lang::Tsx);
    let prefixes = if python {
        &["page.", "self."][..]
    } else {
        &["page.", "this.", "globalThis.", "window."][..]
    };
    let mut change = |kind: &'static str, span: Range<usize>, replacement: String| {
        let mut copy = source.to_owned();
        copy.replace_range(span, &replacement);
        if copy != source {
            output.insert((kind, copy));
        }
    };
    for n in tree.root().dfs().filter(Node::is_named) {
        let raw = n.text();
        let range = n.range();
        let kind = n.kind();
        let parent = n.parent();
        let in_field = |field: &str| {
            parent
                .as_ref()
                .and_then(|p| p.field(field))
                .is_some_and(|p| p.range() == range)
        };
        let parent_kind = parent
            .as_ref()
            .map(|p| p.kind().into_owned())
            .unwrap_or_default();
        if matches!(kind.as_ref(), "new_expression" | "call_expression" | "call") {
            if let Some(args) = n.field("arguments") {
                let i = args.range().start;
                if typed && n.field("type_arguments").is_none() {
                    change("type argument", i..i, "<unknown>".into());
                }
                if kind == "call_expression" && n.field("optional_chain").is_none() {
                    let start = n.field("type_arguments").map_or(i, |v| v.range().start);
                    change("optional call", start..start, "?.".into());
                }
            }
            if let Some(f) = n
                .field("function")
                .or_else(|| n.field("constructor"))
                .filter(|c| {
                    matches!(
                        c.kind().as_ref(),
                        "identifier" | "attribute" | "member_expression"
                    )
                })
            {
                let i = f.range().start;
                for prefix in prefixes {
                    change(prefix, i..i, (*prefix).into());
                }
            }
        }
        if matches!(kind.as_ref(), "attribute" | "member_expression")
            && !in_field("function")
            && !in_field("constructor")
        {
            let i = range.start;
            for prefix in prefixes {
                change(prefix, i..i, (*prefix).into());
            }
        }
        if kind == "member_expression"
            && let Some(dot) = n.children().find(|c| c.kind() == ".")
        {
            change("optional member", dot.range(), "?.".into());
        }
        if (typed && kind == "variable_declarator" || python && kind == "assignment")
            && n.field("type").is_none()
            && let Some(id) = n.field("name").or_else(|| n.field("left")).filter(|v| {
                matches!(
                    v.kind().as_ref(),
                    "identifier" | "object_pattern" | "array_pattern"
                )
            })
        {
            let i = id.range().end;
            change(
                "declaration type",
                i..i,
                if python {
                    ": object".into()
                } else {
                    ": unknown".into()
                },
            );
        }
        if (matches!(
            parent_kind.as_str(),
            "arguments"
                | "argument_list"
                | "return_statement"
                | "jsx_expression"
                | "array"
                | "list"
        ) || (in_field("value")
            && matches!(
                parent_kind.as_str(),
                "pair" | "variable_declarator" | "keyword_argument"
            ))
            || (python && parent_kind == "assignment" && in_field("right"))
            || (parent_kind == "assignment_expression" && in_field("right"))
            || (parent_kind == "ternary_expression" && !in_field("condition"))
            || (parent_kind == "binary_expression"
                && !matches!(
                    kind.as_ref(),
                    "binary_expression" | "jsx_element" | "jsx_self_closing_element"
                ))
            || (parent_kind == "expression_statement"
                && matches!(kind.as_ref(), "string" | "call_expression" | "call"))
            || (parent_kind == "arrow_function" && in_field("body") && kind != "statement_block"))
            && !matches!(
                kind.as_ref(),
                "comment"
                    | "spread_element"
                    | "keyword_argument"
                    | "list_splat"
                    | "dictionary_splat"
            )
        {
            change("parentheses", range.clone(), format!("({raw})"));
            if typed {
                let value = if matches!(
                    kind.as_ref(),
                    "arrow_function"
                        | "binary_expression"
                        | "ternary_expression"
                        | "assignment_expression"
                ) {
                    format!("({raw})")
                } else {
                    raw.to_string()
                };
                change("cast", range.clone(), format!("{value} as unknown"));
                change(
                    "satisfies",
                    range.clone(),
                    format!("{value} satisfies unknown"),
                );
            }
        }
        if !python
            && kind == "string"
            && !matches!(
                parent_kind.as_str(),
                "import_statement" | "export_statement"
            )
            && !raw.contains('`')
            && !raw.contains("${")
            && let Some(content) = raw.get(1..raw.len().saturating_sub(1))
        {
            let template = format!("`{content}`");
            change(
                "template",
                range.clone(),
                if parent_kind == "jsx_attribute" {
                    format!("{{{template}}}")
                } else {
                    template
                },
            );
        }
        if kind == "lexical_declaration"
            && let Some(rest) = raw.strip_prefix("const ")
        {
            change("let", range.clone(), format!("let {rest}"));
            change(
                "declaration list",
                range.clone(),
                format!("const before = 0, {rest}"),
            );
            if let Some(next) = n.next().filter(|s| s.kind() == "lexical_declaration") {
                let other = next.text();
                if let Some(rhs) = other.strip_prefix("const ") {
                    change(
                        "merge declarations",
                        range.start..next.range().end,
                        format!("{}, {rhs}", raw.trim_end_matches(';')),
                    );
                }
            }
        }
        if in_field("condition")
            || (python
                && parent_kind == "conditional_expression"
                && parent
                    .as_ref()
                    .and_then(|p| p.child(2))
                    .is_some_and(|c| c.range() == range))
        {
            let value = if python {
                format!("not ({raw})")
            } else {
                format!("(!({raw}))")
            };
            change("negation", range.clone(), value);
        }
        if kind == "arrow_function"
            && let Some(body) = n.field("body")
        {
            if body.kind() == "statement_block" {
                let mut stmts = body.children().filter(Node::is_named);
                if let Some(ret) = stmts
                    .next()
                    .filter(|s| s.kind() == "return_statement" && stmts.next().is_none())
                    && let Some(value) = ret.children().find(Node::is_named)
                {
                    change(
                        "expression arrow",
                        body.range(),
                        format!("({})", value.text()),
                    );
                }
            } else {
                change(
                    "block arrow",
                    body.range(),
                    format!("{{ return {}; }}", body.text()),
                );
            }
        }
        if matches!(
            parent_kind.as_str(),
            "program"
                | "statement_block"
                | "module"
                | "block"
                | "switch_case"
                | "switch_default"
                | "if_statement"
                | "else_clause"
        ) && matches!(
            kind.as_ref(),
            "expression_statement"
                | "lexical_declaration"
                | "variable_declaration"
                | "return_statement"
                | "if_statement"
                | "for_statement"
                | "for_in_statement"
                | "while_statement"
                | "try_statement"
                | "function_declaration"
                | "function_definition"
                | "decorated_definition"
                | "import_from_statement"
                | "import_statement"
        ) {
            // The JS grammar can split an await from its operand at a newline.
            let mut range = range;
            if !python && raw == "await" {
                continue;
            }
            if !python && let Some(prev) = n.prev().filter(|s| s.text() == "await") {
                range.start = prev.range().start;
            }
            let raw = source.get(range.clone()).ok_or("invalid statement range")?;
            if python {
                let indent = " ".repeat(n.start_pos().column(&n));
                let body = raw
                    .lines()
                    .enumerate()
                    .map(|(i, l)| {
                        if i == 0 {
                            format!("{indent}    {l}")
                        } else {
                            format!("    {l}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                change(
                    "try",
                    range.clone(),
                    format!("try:\n{body}\n{indent}except Exception:\n{indent}    raise"),
                );
                change("if", range.clone(), format!("if ready:\n{body}"));
                change(
                    "switch",
                    range.clone(),
                    format!(
                        "match mode:\n{indent}    case 1:\n{}",
                        body.lines()
                            .map(|l| format!("    {l}"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    ),
                );
                change(
                    "function",
                    range.clone(),
                    format!("async def nested():\n{body}"),
                );
            } else {
                change(
                    "try",
                    range.clone(),
                    format!("try {{ {raw} }} catch (e) {{ throw e }}"),
                );
                change("if", range.clone(), format!("if (ready) {{ {raw} }}"));
                change(
                    "switch",
                    range.clone(),
                    format!("switch (mode) {{ case 1: {raw} }}"),
                );
                change(
                    "function",
                    range.clone(),
                    format!("async function nested() {{ {raw} }}"),
                );
            }
        }
    }
    output.retain(|(_, s)| {
        StrDoc::try_new(s, lang).is_ok_and(|doc| !doc.tree.root_node().has_error())
    });
    Ok(output)
}

const SCAN_THREADS: usize = 4;

#[path = "rule_variants/matrix.rs"]
mod matrix;

#[path = "rule_variants/forms.rs"]
mod forms;

#[test]
fn every_rule_has_sweep_dimensions() -> Result<(), String> {
    let table = include_str!("data/rule_matrix.tsv");
    let sites = include_str!("data/rule_sites.jsonl");
    matrix::cases(table, sites)?;
    assert!(matrix::cases(&table.lines().skip(2).collect::<Vec<_>>().join("\n"), sites).is_err());
    assert!(matrix::cases(&table.replacen("\tbad,near\t", "\t\t", 1), sites).is_err());
    Ok(())
}

#[test]
fn comparison_rejects_changed_inputs_outputs_and_unruled_rows() -> Result<(), String> {
    let status = std::process::Command::new("python3")
        .args(["-B", "tests/test_rule_proof.py"])
        .status()
        .map_err(|e| e.to_string())?;
    assert!(status.success());
    Ok(())
}

fn record(
    engine: &Engine,
    (id, path, dimension, site, text): &matrix::Case,
) -> Result<String, String> {
    let context = Context {
        ui: path.starts_with("ui/") || path.contains("/ui/"),
        library: path.starts_with("ui/lib/"),
        ..Context::default()
    };
    let project = path.ends_with(".project");
    let (findings, partial) = if project {
        let files = serde_json::from_str(text).map_err(|e| e.to_string())?;
        engine.scan_project(&files)?
    } else {
        engine.scan_with_context([(path.as_str(), text.as_str(), context)])?
    }
    .into_parts();
    let mut lines = findings
        .iter()
        .filter(|h| h.rule.as_ref() == Some(id))
        .filter_map(|h| h.line)
        .collect::<Vec<_>>();
    lines.sort_unstable();
    let ranges = partial
        .iter()
        .flat_map(|p| &p.ranges)
        .map(|r| [r.bytes.start, r.bytes.end])
        .collect::<Vec<_>>();
    let selected = project || engine.reads(id, path, context);
    Ok(json!([id, path, dimension, site, text, lines, ranges, selected]).to_string())
}

fn records(
    engine: &Engine,
    samples: &[matrix::Case],
    threads: usize,
) -> Result<Vec<String>, String> {
    std::thread::scope(|scope| {
        let scans: Vec<_> = (0..threads)
            .map(|first| {
                let mine = samples.iter().skip(first).step_by(threads);
                scope.spawn(move || {
                    mine.map(|sample| record(engine, sample))
                        .collect::<Result<Vec<_>, _>>()
                })
            })
            .collect();
        let mut parts = Vec::new();
        for scan in scans {
            let part = scan.join().map_err(|_| "a scan stopped, printed above")??;
            parts.push(part.into_iter());
        }
        (0..samples.len())
            .map(|at| {
                parts[at % threads]
                    .next()
                    .ok_or_else(|| format!("no record for sample {at}"))
            })
            .collect()
    })
}

#[test]
fn records_keep_the_order_of_the_samples_for_each_number_of_threads() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let samples = (0..11)
        .map(|at| {
            let text = format!(
                "{}function f(){{ let d=0; setTimeout(run,d); }}",
                "\n".repeat(at)
            );
            let id = "hot-path-next-frame".to_owned();
            (id, "src/a.ts".into(), "syntax".into(), at.to_string(), text)
        })
        .collect::<Vec<_>>();
    for count in 0..=samples.len() {
        let samples = &samples[..count];
        let wanted = samples
            .iter()
            .enumerate()
            .map(|(at, (id, path, dimension, site, text))| {
                json!([id, path, dimension, site, text, [at + 1], [], true]).to_string()
            })
            .collect::<Vec<_>>();
        for threads in [1, 2, 3, 4, 16] {
            let found = records(&engine, samples, threads)?;
            assert_eq!(found, wanted, "{count} samples, {threads} threads");
        }
    }
    Ok(())
}

#[test]
fn grammar_variants() -> Result<(), String> {
    let table = include_str!("data/rule_matrix.tsv");
    let sites = include_str!("data/rule_sites.jsonl");
    let samples = matrix::cases(table, sites)?;
    let engine = Engine::embedded()?;
    let total = samples.len();
    let forms = samples
        .iter()
        .filter(|(_, _, dimension, _, _)| dimension == "edit")
        .map(|(_, _, _, site, _)| site.as_str())
        .collect::<BTreeSet<_>>();
    let mut out = Vec::new();
    for record in records(&engine, &samples, SCAN_THREADS)? {
        writeln!(&mut out, "{record}").map_err(|e| e.to_string())?;
    }
    if let Some(path) = std::env::var_os("RULE_VARIANTS") {
        fs::write(path, out).map_err(|e| e.to_string())?;
    } else {
        let mut proof = std::process::Command::new("python3")
            .args(["-B", "tests/rule_proof.py"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let written = proof.stdin.take().ok_or("missing input")?.write_all(&out);
        let status = proof.wait().map_err(|e| e.to_string())?;
        written.map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("rule comparison failed".into());
        }
    }
    println!("{total} variants across {forms:?}");
    assert_eq!(
        forms,
        BTreeSet::from([
            "type argument",
            "optional call",
            "optional member",
            "declaration type",
            "parentheses",
            "cast",
            "satisfies",
            "template",
            "let",
            "declaration list",
            "merge declarations",
            "negation",
            "expression arrow",
            "block arrow",
            "try",
            "if",
            "switch",
            "function",
            "page.",
            "globalThis.",
            "this.",
            "window.",
            "self."
        ])
    );
    Ok(())
}

#[test]
fn unknown_positions_and_uncertain_imports_cannot_supply_a_value() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut failures = Vec::new();
    for (path, id, source) in [
        (
            "src/a.ts",
            "hot-path-next-frame",
            "function f(){ let d=0; d!++; setTimeout(run,d); }",
        ),
        (
            "src/a.ts",
            "hot-path-next-frame",
            "function f(){ let d=0; d! = 500; setTimeout(run,d); }",
        ),
        (
            "src/a.js",
            "hot-path-next-frame",
            "function f(bag){ let d=0; with (bag) { use(d) } setTimeout(run,d) }",
        ),
        (
            "src/a.py",
            "hot-path-regex-in-function",
            "def f(s):\n    try: pass\n    finally: import re\n    return re.compile('abc')",
        ),
        (
            "src/a.py",
            "hot-path-regex-in-function",
            "def f(xs):\n    for x in xs: pass\n    else: import re\n    return re.compile('abc')",
        ),
        (
            "src/a.py",
            "hot-path-regex-in-function",
            "import re\ndef f(xs):\n    while xs:\n        re = other\n    else: pass\n    return re.compile('abc')",
        ),
        (
            "src/a.js",
            "pbt-guards",
            "import {assert as check} from 'fast-check'; switch(k){ case 1: check=other; } check(prop,{numRuns: 1})",
        ),
    ] {
        let (hits, partial) = engine.scan([(path, source)])?.into_parts();
        assert!(partial.is_empty());
        if hits.iter().any(|h| h.rule.as_deref() == Some(id)) {
            failures.push(source);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}

#[test]
fn reads_keys_and_nested_bindings_leave_the_only_write_intact() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for (path, id, source) in [
        (
            "src/a.js",
            "hot-path-next-frame",
            "function f(){const d=0; use(d, {d: obj.d}); setTimeout(run,d)}",
        ),
        (
            "src/a.py",
            "hot-path-regex-in-function",
            "import re\ndef f(s):\n    p='a'\n    sink(p=obj.p)\n    return re.match(p,s)",
        ),
        (
            "lib/a.dart",
            "hot-path-regex-in-function",
            "bool f(String s){final p='a'; sink(p: obj.p); return RegExp(p).hasMatch(s);}",
        ),
        (
            "lib/a.dart",
            "hot-path-regex-in-function",
            "bool f(String s){final p='a'; for(final (p,n) in rs) use(p); return RegExp(p).hasMatch(s);}",
        ),
    ] {
        let (hits, partial) = engine.scan([(path, source)])?.into_parts();
        assert!(partial.is_empty());
        assert_eq!(
            hits.iter()
                .filter(|h| h.rule.as_deref() == Some(id))
                .count(),
            1,
            "{source}"
        );
    }
    Ok(())
}

#[test]
fn python_comprehensions_slices_and_adjacent_strings_read_names() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut failures = Vec::new();
    for body in [
        "return re.compile(f'{p}' 'x')",
        "return next(re.search(p, s) for s in items)",
        "return [s for s in items if re.match(p, s)]",
        "return (items[:len(p)], re.compile(p))",
    ] {
        let source = format!("import re\np='x'\ndef f(items):\n    {body}");
        let (hits, partial) = engine.scan([("src/a.py", source.as_str())])?.into_parts();
        assert!(partial.is_empty());
        if !hits
            .iter()
            .any(|h| h.rule.as_deref() == Some("hot-path-regex-in-function"))
        {
            failures.push(body);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}

#[test]
fn reviewed_sites_keep_their_reported_lines() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut failures = Vec::new();
    let mut checked = 0;
    for line in include_str!("data/rule_sites.jsonl").lines() {
        let (id, _, path, dimension, site, text, expected): matrix::Site =
            serde_json::from_str(line).map_err(|e| e.to_string())?;
        if !site.starts_with("review ") {
            continue;
        }
        checked += 1;
        let context = Context {
            ui: path.starts_with("ui/"),
            library: path.starts_with("ui/lib/"),
            ..Context::default()
        };
        let (hits, partial) = engine
            .scan_with_context([(path.as_str(), text.as_str(), context)])?
            .into_parts();
        let mut actual = hits
            .iter()
            .filter(|hit| hit.rule.as_ref() == Some(&id))
            .filter_map(|hit| hit.line)
            .collect::<Vec<_>>();
        actual.sort_unstable();
        if actual != expected || (dimension == "damage") == partial.is_empty() {
            failures.push(format!(
                "{id} {site} {path} expected {expected:?}, got {actual:?} {partial:?}"
            ));
        }
    }
    assert!(checked > 0);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[test]
fn intact_matches_at_unread_byte_boundaries_report() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let command = "check --no-overflow-checks";
    let mut failures = Vec::new();
    for (path, source, expected) in [
        (
            "src/b1_before.sh",
            format!("{command}\nif then fi )\n"),
            vec![1],
        ),
        (
            "src/n1_joined.json",
            format!(r#"{{"command": "{command}", "a": }}"#),
            vec![1],
        ),
        (
            "tests/sel_damaged.py",
            "(\npage.locator(\n  \"li:nth-child(2)\")\n]".into(),
            vec![3],
        ),
        (
            "src/b1_between.sh",
            format!("{command}\nif then fi )\n{command}\n"),
            vec![1, 3],
        ),
        (
            "src/b2_joined.sh",
            format!("{command}; if then fi ); {command}\n"),
            vec![1],
        ),
        ("src/be1_before.sh", format!("if (\n{command}\n"), vec![2]),
        (
            "src/je2_inside.json",
            format!(r#"{{"a": , "command": "{command}"}}"#),
            vec![1],
        ),
    ] {
        let (hits, partial) = engine.scan([(path, source.as_str())])?.into_parts();
        let rule = if path.ends_with(".py") {
            "positional-selectors"
        } else {
            "pbt-guards"
        };
        let actual: Vec<_> = hits
            .iter()
            .filter(|h| h.rule.as_deref() == Some(rule))
            .filter_map(|h| h.line)
            .collect();
        if actual != expected || partial.is_empty() {
            failures.push(format!("{path} {actual:?} {partial:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    let source = "function broken( {\n}\nconst options = {numRuns: 3};\nfc.assert(prop, options)";
    for path in [
        "src/pbt_damaged.js",
        "src/pbt_damaged.ts",
        "src/pbt_damaged.tsx",
    ] {
        let (hits, partial) = engine.scan([(path, source)])?.into_parts();
        assert!(!hits.iter().any(|h| h.rule.as_deref() == Some("pbt-guards")));
        let name = source.find("options").ok_or("missing declaration")?;
        assert!(partial[0].ranges.iter().any(|r| r.bytes.contains(&name)));
        assert!(
            partial[0]
                .ranges
                .iter()
                .all(|r| r.bytes.end <= 37 || r.bytes.start >= 49)
        );
    }
    Ok(())
}

#[test]
fn a_recovered_child_cannot_erase_its_own_error_range() -> Result<(), String> {
    let text = "struct Marker\nwhere\n    Value: Send + Sync;";
    let (_, partial) = Engine::embedded()?
        .scan([("src/lib.rs", text)])?
        .into_parts();
    assert_eq!(partial.len(), 1);
    assert_eq!(partial[0].ranges.len(), 1);
    assert_eq!(
        text.get(partial[0].ranges[0].bytes.clone()),
        Some("where\n    Value: Send + Sync")
    );
    Ok(())
}

#[test]
fn missing_calls_in_a_broken_construct_need_a_range() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for (path, text, id, line) in [
        (
            "test/a.dart",
            "(\nFuture<void> f() async {\n  DateTime.now();\n  DateTime.timestamp();\n}\n]",
            "real-clock-tests",
            4,
        ),
        (
            "ui/a.dart",
            "(\nFuture<void> f() async {\n  Padding();\n  TextStyle();\n}\n]",
            "ui-screen-styling",
            4,
        ),
        (
            "src/a.sh",
            "if (\nPROPTEST_CASES=1\nHYPOTHESIS_MAX_EXAMPLES=4",
            "pbt-guards",
            3,
        ),
    ] {
        let (hits, partial) = engine
            .scan_with_context([(
                path,
                text,
                Context {
                    ui: true,
                    ..Context::default()
                },
            )])?
            .into_parts();
        assert_eq!(partial.len(), 1);
        let reported = hits
            .iter()
            .any(|h| h.rule.as_deref() == Some(id) && h.line == Some(line));
        let unread = partial[0]
            .ranges
            .iter()
            .any(|r| r.lines.contains(&(line as usize)));
        assert_ne!(reported, unread, "{path} {partial:?}");
    }
    Ok(())
}

#[test]
fn loop_writes_only_ignore_unreferenced_function_declarations() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for (body, expected) in [
        ("async function nested() { y = x.url; }", 1),
        ("const set = () => { y = x.url; };", 0),
        ("const set = function(){ y = x.url; };", 0),
        ("const obj = {set(){ y = x.url; }};", 0),
        ("items.map(() => { y = x.url; });", 0),
        ("(() => { y = x.url; })();", 0),
        ("function set(){ y=x.url; } consume(set);", 0),
        ("function set(){ y=x.url; } const ref = set;", 0),
        ("function set(){ y=x.url; } typeof set;", 0),
        ("function set(){ y=x.url; } if (ok) return set;", 0),
        ("function set() { y = x.url; } set();", 0),
        ("const set = () => { y = x.url; }; set();", 0),
        ("{ let y; y = x.url; }", 1),
    ] {
        let source = format!("function f() {{ for (const x in xs) {{ {body} URL.parse(y) }} }}");
        for path in ["src/a.js", "src/a.ts", "src/a.tsx"] {
            let (hits, partial) = engine.scan([(path, source.as_str())])?.into_parts();
            assert!(partial.is_empty());
            assert_eq!(
                hits.iter()
                    .filter(|h| h.rule.as_deref() == Some("hot-path-url-parse-in-loop"))
                    .count(),
                expected,
                "{source}"
            );
        }
    }
    for source in [
        "for (const x of xs) { function set() { y=x.url; } new URL(y); set(); }",
        "for (const x of xs) { function set() { y=x.url; } new URL(y); } export {set};",
    ] {
        let (hits, partial) = engine.scan([("src/a.js", source)])?.into_parts();
        assert!(partial.is_empty(), "{source}");
        assert!(
            !hits
                .iter()
                .any(|h| h.rule.as_deref() == Some("hot-path-url-parse-in-loop")),
            "{source}"
        );
    }
    Ok(())
}

#[test]
fn a_missing_import_explains_the_lost_call_outside_the_range() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for (rule, path, prefix, source, suffix, expected) in [
        (
            "ai-sdk-retries",
            "src/View.js",
            "(\n",
            "import * as sdk from \"openai\";\nimport retry from \"p-retry\";\nconst c = new sdk.Anthropic(); retry(() => c.run());",
            "\n]",
            &[3][..],
        ),
        (
            "e2e-writes-through-ui",
            "tests/View.js",
            "(\n",
            "import {test} from \"@playwright/test\";\ntest(\"save\", async ({page,request})=>{\n  await page.goto(\"/\");\n  await request.post(\"/\");\n  await request.delete(\"/\");\n})",
            "\n]",
            &[4, 5][..],
        ),
        (
            "fixed-waits-tests",
            "tests/sample.js",
            "function broken( {\n}\n",
            "import \"react\";\nawait new Promise(resolve => setTimeout(resolve, 100))",
            "",
            &[2][..],
        ),
        (
            "pbt-guards",
            "src/View.js",
            "function broken( {\n}\n",
            "import {assert as check} from \"fast-check\";\ncheck(prop, {numRuns: 1})",
            "",
            &[2][..],
        ),
    ] {
        let damaged = format!("{prefix}{source}{suffix}");
        let (hits, partial) = engine.scan([(path, damaged.as_str())])?.into_parts();
        assert_eq!(partial.len(), 1);
        let keyword = damaged.find("import ").ok_or("missing import")?;
        assert!(partial[0].ranges.iter().any(|r| r.bytes.contains(&keyword)));
        assert!(!hits.iter().any(|h| h.rule.as_deref() == Some(rule)));
        let (hits, partial) = engine.scan([(path, source)])?.into_parts();
        assert!(partial.is_empty());
        let lines = hits
            .iter()
            .filter(|h| h.rule.as_deref() == Some(rule))
            .filter_map(|h| h.line)
            .collect::<Vec<_>>();
        assert_eq!(lines, expected, "{rule}");
    }
    Ok(())
}

#[test]
fn recovered_string_between_two_errors_is_still_read() -> Result<(), String> {
    let text = r#"<div class="px-2 foo p-4 bar" />;"#;
    let (hits, partial) = Engine::embedded()?
        .scan_with_context([(
            "ui/card.jsx",
            text,
            Context {
                ui: true,
                ..Context::default()
            },
        )])?
        .into_parts();
    assert_eq!(partial.len(), 1);
    assert!(
        hits.iter()
            .any(|h| h.rule.as_deref() == Some("ui-screen-styling"))
    );
    assert!(partial[0].ranges.iter().all(|r| !r.bytes.contains(&11)));
    Ok(())
}

#[test]
fn intact_properties_after_a_broken_opener_still_report() -> Result<(), String> {
    let source = "(\nconst style = {padding: 12, color: \"red\"}\n]";
    let (hits, partial) = Engine::embedded()?
        .scan_with_context([(
            "ui/view.js",
            source,
            Context {
                ui: true,
                ..Context::default()
            },
        )])?
        .into_parts();
    assert_eq!(partial.len(), 1);
    assert_eq!(
        hits.iter()
            .filter(|h| h.rule.as_deref() == Some("ui-typed-values") && h.line == Some(2))
            .count(),
        2
    );
    Ok(())
}

#[test]
fn broken_argument_marks_the_call_only() -> Result<(), String> {
    let source =
        "import re\ndef a(s): return re.compile(\"a\" $)\ndef b(s): return re.compile(\"b\")";
    let (hits, partial) = Engine::embedded()?
        .scan([("src/check.py", source)])?
        .into_parts();
    assert_eq!(partial[0].ranges[0].bytes, 27..44);
    assert_eq!(hits[0].line, Some(3));
    Ok(())
}

#[test]
fn yaml_recovery_accounts_for_each_later_line() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let lines = [
        "run: check --no-overflow-checks",
        "next: check --no-memory-safety-checks",
    ];
    for error in [
        "missing: ]",
        "missing: [",
        "(",
        "not: {",
        "bad: *",
        "bad: \t]",
    ] {
        let clean = lines.join("\n");
        let damaged = format!("{error}\n{clean}");
        let (expected, _) = engine
            .scan([("ci/test.yaml", clean.as_str())])?
            .into_parts();
        let (actual, partial) = engine
            .scan([("ci/test.yaml", damaged.as_str())])?
            .into_parts();
        assert_eq!(expected.len(), 2);
        for hit in expected {
            let number = hit.line.ok_or("missing line")? + 1;
            let n = usize::try_from(number).map_err(|e| e.to_string())?;
            assert!(
                actual
                    .iter()
                    .any(|h| h.rule == hit.rule && h.line == Some(number))
                    || partial
                        .iter()
                        .flat_map(|p| &p.ranges)
                        .any(|range| range.lines.contains(&n)),
                "{error} lost line {number} {partial:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn literals_and_distant_errors_do_not_change_the_code_around_them() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut failed = Vec::new();
    for (rule, file, source, expected) in [
        (
            "ui-typed-values",
            "ui/view.ts",
            "/* const a = { color: 'red' }; */\nconst b = { color: 'blue' };",
            vec![2],
        ),
        (
            "pbt-guards",
            "src/view.rs",
            r#"proptest! { #[test] fn t(){ log("ProptestConfig::with_cases(1)"); } }"#,
            vec![],
        ),
        (
            "hot-path-next-frame",
            "src/view.ts",
            "setTimeout(17);\nconst note = 'timers/promises';\nconst broken = ;",
            vec![1],
        ),
        (
            "hot-path-regex-in-function",
            "lib/view.dart",
            "void f(){ const pattern='a'; RegExp('^$pattern'); }",
            vec![1],
        ),
    ] {
        let context = Context {
            ui: true,
            ..Context::default()
        };
        let (hits, _) = engine
            .scan_with_context([(file, source, context)])?
            .into_parts();
        let actual = hits
            .iter()
            .filter(|h| h.rule.as_deref() == Some(rule))
            .filter_map(|h| h.line)
            .collect::<Vec<_>>();
        if actual != expected {
            failed.push((file, expected, actual));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
    Ok(())
}

#[test]
fn recovered_syntax_preserves_exemptions() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut failures = Vec::new();
    for (rule, file, text) in [
        (
            "fixed-waits-tests",
            "integration_test/a.dart",
            "(\nFuture<void> f() async {\n  while (!ready()) { await tester.pump(Duration(seconds: 1)); }\n}\n]",
        ),
        (
            "fixed-waits-tests",
            "tests/sample.tsx",
            "function broken( {\n}\nimport \"react\"; while (!ready()) { await sleep(10) }",
        ),
        (
            "hot-path-json-column",
            "src/View.rs",
            "(\n#[cfg(test)]\nmod tests { fn sample() { let s = \"jsonb\"; } }\n]",
        ),
        (
            "hot-path-next-frame",
            "src/View.js",
            "(\nimport { setTimeout } from \"node:timers/promises\"; setTimeout(17)\n]",
        ),
        (
            "hot-path-next-frame",
            "src/View.ts",
            "(\nconst { setTimeout } = require(\"node:timers/promises\"); setTimeout(17)\n]",
        ),
        (
            "hot-path-next-frame",
            "src/View.tsx",
            "(\nconst { setTimeout } = require(\"node:timers/promises\"); setTimeout(17)\n]",
        ),
        (
            "hot-path-serial-helper",
            "src/View.ts",
            "(\nawait\n  mapLimit<T>(items,1,op)\n]",
        ),
        (
            "hot-path-whole-rows",
            "src/View.rs",
            "(\n#[cfg(test)]\nmod tests { fn sample() { let s = \"SELECT * FROM t\"; } }\n]",
        ),
    ] {
        let (hits, partial) = engine.scan([(file, text)])?.into_parts();
        assert!(!partial.is_empty());
        if hits.iter().any(|h| h.rule.as_deref() == Some(rule)) {
            failures.push((rule, file));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}
