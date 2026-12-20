use ast_grep_config::from_str;
use ast_grep_core::{AstGrep, Node, tree_sitter::StrDoc};
use ast_grep_language::SupportLang as Lang;
use hard_eng::rules::{Context, Engine};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    ops::Range,
    path::Path,
};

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

#[path = "rule_variants/matrix.rs"]
mod matrix;

#[test]
fn every_rule_has_sweep_dimensions() -> Result<(), String> {
    let table = include_str!("data/rule_matrix.tsv");
    let sites = include_str!("data/rule_sites.jsonl");
    let samples = matrix::cases(table, sites)?;
    assert!(matrix::cases(&table.lines().skip(2).collect::<Vec<_>>().join("\n"), sites).is_err());
    assert!(matrix::cases(&table.replacen("\twrapper\t", "\t\t", 1), sites).is_err());
    assert!(!samples.is_empty());
    println!("{} dimension cases", samples.len());
    if let Some(path) = std::env::var_os("RULE_MATRIX") {
        let engine = Engine::embedded()?;
        let mut out = std::io::BufWriter::new(fs::File::create(path).map_err(|e| e.to_string())?);
        for (id, path, dimension, site, text) in samples {
            let context = Context {
                ui: path.starts_with("ui/") || path.contains("/ui/"),
                library: path.starts_with("ui/lib/"),
                ..Context::default()
            };
            let scan = engine.scan_with_context([(path.as_str(), text.as_str(), context)])?;
            let mut lines: Vec<_> = scan
                .findings
                .iter()
                .filter(|h| h.rule.as_ref() == Some(&id))
                .filter_map(|h| h.line)
                .collect();
            lines.sort_unstable();
            writeln!(
                out,
                "{}",
                json!([
                    id,
                    path,
                    dimension,
                    site,
                    text,
                    lines,
                    !scan.partial_files.is_empty()
                ])
            )
            .map_err(|e| e.to_string())?;
        }
        out.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

type Example = (String, Lang, String, String);

fn examples() -> Result<Vec<Example>, String> {
    let mut examples = Vec::new();
    for entry in fs::read_dir("rules").map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_none_or(|ext| ext != "yml") {
            continue;
        }
        let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let (yaml, tests) = data.split_once("\n---\n").ok_or("missing samples")?;
        let config: Value = from_str(yaml).map_err(|e| e.to_string())?;
        let tests: Value = from_str(tests).map_err(|e| e.to_string())?;
        let id = config["id"].as_str().ok_or("missing ID")?;
        let scope = config["scope"].as_str().unwrap_or_default();
        let languages = match config["language"].as_str() {
            Some("JavaScript") => vec![Lang::JavaScript],
            Some("TypeScript") if matches!(scope, "jsx" | "loading") => vec![Lang::Tsx],
            Some("TypeScript") => vec![Lang::TypeScript, Lang::Tsx],
            Some("Python") => vec![Lang::Python],
            _ => continue,
        };
        for group in ["bad", "good"] {
            for sample in tests[group].as_array().ok_or("expected examples")? {
                let code = sample
                    .as_str()
                    .or_else(|| sample["source"].as_str())
                    .ok_or("missing source")?;
                for &lang in &languages {
                    let doc = StrDoc::try_new(code, lang).map_err(|e| e.to_string())?;
                    if doc.tree.root_node().has_error() {
                        continue;
                    }
                    let dir = if id.starts_with("ui-") {
                        "ui/screens"
                    } else if matches!(scope, "test" | "test-or-e2e" | "journey") {
                        "tests"
                    } else {
                        "src"
                    };
                    let mut file = Path::new(sample["path"].as_str().unwrap_or("")).to_path_buf();
                    if file.as_os_str().is_empty() {
                        file = Path::new(dir).join("View");
                    }
                    file.set_extension(match lang {
                        Lang::Tsx => "tsx",
                        Lang::TypeScript => "ts",
                        Lang::Python => "py",
                        _ if id.starts_with("ui-") => "jsx",
                        _ => "js",
                    });
                    examples.push((
                        id.to_owned(),
                        lang,
                        file.to_str().ok_or("non-UTF-8 path")?.to_owned(),
                        code.to_owned(),
                    ));
                }
            }
        }
    }
    examples.sort_by_cached_key(|(id, _, path, src)| (id.clone(), path.clone(), src.clone()));
    Ok(examples)
}

#[test]
fn grammar_variants() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut out = std::env::var_os("RULE_VARIANTS")
        .map(fs::File::create)
        .transpose()
        .map_err(|e| e.to_string())?;
    let mut total = 0;
    type Runs = Vec<(usize, Vec<u32>)>;
    let mut expected: BTreeMap<String, Runs> =
        serde_json::from_str(include_str!("data/rule_variants.json")).map_err(|e| e.to_string())?;
    let mut checked = 0;
    let mut forms = BTreeSet::new();
    for (id, lang, path, source) in examples()? {
        let context = Context {
            ui: path.starts_with("ui/"),
            library: path.starts_with("ui/lib/"),
            ..Context::default()
        };
        for (kind, text) in variants(&source, lang)? {
            total += 1;
            forms.insert(kind);
            let scan = engine.scan_with_context([(path.as_str(), text.as_str(), context)])?;
            assert!(scan.partial_files.is_empty(), "{id} {path} {kind} {text}");
            let mut lines: Vec<_> = scan
                .findings
                .into_iter()
                .filter(|h| h.rule.as_ref() == Some(&id))
                .filter_map(|h| h.line)
                .collect();
            lines.sort_unstable();
            if let Some(file) = out.as_mut() {
                writeln!(file, "{}", json!([id, path, kind, text, lines]))
                    .map_err(|e| e.to_string())?;
            } else {
                let group = format!("{id} {path}");
                let runs = expected
                    .get_mut(&group)
                    .ok_or_else(|| format!("no reference for {group}"))?;
                let (remaining, want) = runs
                    .last_mut()
                    .ok_or_else(|| format!("extra variant for {group}"))?;
                assert_eq!(&lines, want, "{group} {kind} {text}");
                checked += 1;
                *remaining -= 1;
                if *remaining == 0 {
                    runs.pop();
                }
            }
        }
    }
    if out.is_none() {
        assert!(expected.values().all(Vec::is_empty), "missing variants");
        assert_eq!(checked, total);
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
