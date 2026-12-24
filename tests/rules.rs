use hard_eng::rules::Engine;

#[test]
fn shell_settings_report_only_project_options_at_their_own_lines() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let id = "shellcheckrc-guard";
    let context = hard_eng::rules::Context::default();
    assert!(engine.reads("pbt-guards", "src/data.json", context));
    assert!(!engine.reads(id, "src/data.json", context));
    let source = r#"{"option":"disable"}"#;
    let (hits, _) = engine.scan([("src/data.json", source)])?.into_parts();
    assert!(!hits.iter().any(|hit| hit.rule.as_deref() == Some(id)));
    let files = std::collections::BTreeMap::from([
        ("src/data.json".into(), source.into()),
        (".shellcheckrc".into(), "shell=bash\n# disable=x".into()),
        (
            "lib/shellcheckrc".into(),
            "# note\ndisable=x disable=y".into(),
        ),
        ("sub/.shellcheckrc".into(), "disable=z".into()),
    ]);
    let (hits, partial) = engine.scan_project(&files)?.into_parts();
    assert!(partial.is_empty());
    let locations = hits
        .iter()
        .filter(|hit| hit.rule.as_deref() == Some(id))
        .map(|hit| (hit.file.as_str(), hit.line))
        .collect::<Vec<_>>();
    assert_eq!(
        locations,
        [
            ("lib/shellcheckrc", Some(2)),
            ("lib/shellcheckrc", Some(2)),
            ("sub/.shellcheckrc", Some(1)),
        ]
    );
    for (name, text, expected) in [
        ("x.shellcheckrc", "disable=x", &[][..]),
        (".shellcheckrc", "\u{a0}# disable=SC1", &[]),
        (".shellcheckrc", "shell=bash\u{b}disable=x", &[Some(2)]),
        (".shellcheckrc", "shell=bash\u{2029}disable=x", &[Some(2)]),
    ] {
        let files = std::collections::BTreeMap::from([(name.into(), text.into())]);
        let (hits, partial) = engine.scan_project(&files)?.into_parts();
        assert!(partial.is_empty());
        let lines = hits
            .iter()
            .filter(|hit| hit.rule.as_deref() == Some(id))
            .map(|hit| hit.line)
            .collect::<Vec<_>>();
        assert_eq!(lines, expected, "{name} {text:?}");
    }
    for name in [
        "../shellcheckrc",
        "a/../shellcheckrc",
        "/shellcheckrc",
        r"..\shellcheckrc",
        "C:/shellcheckrc",
        "a\0b/.shellcheckrc",
        "./.shellcheckrc",
        "a/./.shellcheckrc",
    ] {
        let outside = std::collections::BTreeMap::from([(name.into(), "disable=x".into())]);
        assert!(engine.scan_project(&outside).is_err(), "{name:?}");
    }
    Ok(())
}

#[test]
fn documented_reads_preserve_the_only_write() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut failures = Vec::new();
    let mut check = |path: &str, source: String, expected: &[u32]| -> Result<(), String> {
        let rule = if path.ends_with(".py") || path.ends_with(".dart") {
            "hot-path-regex-in-function"
        } else {
            "hot-path-next-frame"
        };
        let (hits, partial) = engine.scan([(path, source.as_str())])?.into_parts();
        let lines = hits
            .iter()
            .filter(|h| h.rule.as_deref() == Some(rule))
            .map(|h| h.line)
            .collect::<Option<Vec<_>>>();
        if lines.as_deref() != Some(expected) || !partial.is_empty() {
            failures.push(format!(
                "{path} expected {expected:?}, got {lines:?} {partial:?} {source:?}"
            ));
        }
        Ok(())
    };
    for ext in ["js", "jsx", "ts", "tsx"] {
        let mut web = |read: &str, expected: &[u32]| {
            check(
                &format!("src/a.{ext}"),
                format!("let d = 0;\n{read}\nsetTimeout(run, d);"),
                expected,
            )
        };
        for read in [
            "const v = d;",
            "v = d;",
            "d + 1;",
            "if (d) {}",
            "while (d) {}",
            "d();",
            "h(d);",
            "d.toFixed();",
            "a[d];",
            "(d);",
            "[d];",
            "h({a: d});",
            "d;",
            "function g() { return d; }",
            "h(`${d}`);",
            "async function g() { await d; }",
            "for (d; ; ) {}",
            "for (; ; d) {}",
            "for (let i = 0; i < d; i++) {}",
            "for (const x of d) {}",
            "new H(d);",
            "new d();",
            "const g = () => d;",
            "h((x, d));",
            "h(x ? d : 1);",
            "h(...d);",
            "h(a[d]);",
            "h({d});",
            "export { d };",
            "export default d;",
            "export { d as e };",
            "export { d } from \"./x\";",
            "export { d as e } from \"./x\";",
            "export { e as d };",
        ] {
            web(read, &[3])?;
        }
        if matches!(ext, "jsx" | "tsx") {
            web("h(<A v={d} />);", &[3])?;
        }
        if matches!(ext, "ts" | "tsx") {
            for read in ["h(d as number);", "h(d satisfies number);", "h(d!);"] {
                web(read, &[3])?;
            }
            web("export = d;", &[3])?;
            web("export as namespace d;", &[3])?;
            web("export = (d = 1);", &[])?;
        }
        if ext == "ts" {
            web("h(<number>d);", &[3])?;
        }
    }
    for read in [
        "v: str = p",
        "v = p",
        "p + q",
        "if p: pass",
        "while p: pass",
        "p()",
        "h(p)",
        "p.upper()",
        "a[p]",
        "(p)",
        "[p]",
        "(p, 1)",
        "p",
        "def g(): return p",
        "f'{p}'",
        "async def g(): await p",
        "for x in p: pass",
        "[p for x in xs]",
        "[x for x in xs if p]",
        "[x for x in p]",
        "{p for x in xs}",
        "{x: p for x in xs}",
        "(p for x in xs)",
        "(x for x in xs if p)",
        "xs[p:]",
        "xs[:p]",
        "def g(a=p): pass",
        "h(k=p)",
        "p if c else q",
        "{p: 1}",
        "{1: p}",
        "f'{p}' 'x'",
        "raise p",
    ] {
        check(
            "src/a.py",
            format!("import re\np = 'a'\n{read}\ndef f(): return re.compile(p)"),
            &[4],
        )?;
    }
    for read in [
        "final x = p;",
        "x = p;",
        "p + q;",
        "if (p) {}",
        "p();",
        "h(p);",
        "p.length;",
        "l[p];",
        "final y = (p);",
        "final l = [p];",
        "p;",
        "return p;",
        "print('$p');",
        "print('${p}');",
        "await p;",
        "for (final x in p) {}",
        "final g = () => p;",
        "h(k: p);",
        "final c = b ? p : q;",
        "final m = {1: p};",
        "throw p;",
    ] {
        check(
            "lib/a.dart",
            format!("var p = 'a';\ng() async {{ {read} }}\nf() => RegExp(p);"),
            &[3],
        )?;
    }
    for scope in [
        "void g() { void p() {} RegExp(p); }",
        "class C { void p() {} f() => RegExp(p); }",
    ] {
        check(
            "lib/a.dart",
            format!("var p = 'a';\n{scope}\nf() => RegExp(p);"),
            &[3],
        )?;
    }
    for body in [
        "switch (x) { case 1: void p() {} }",
        "switch (x) { default: void p() {} }",
        "for (; x > 0; x--) void p() {}",
        "while (x > 0) void p() {}",
        "do void p() {} while (x > 0);",
        "if (x > 0) void p() {}",
        "try { void p() {} } finally {}",
        "final y = switch (x) { _ => () { void p() {} } };",
        "final l = [for (var i = 0; i < x; i++) () { void p() {} }];",
        "if (x case int _) void p() {}",
        "switch (x) { case int _: void p() {} }",
    ] {
        check(
            "lib/a.dart",
            format!("const p = 'a';\nvoid g(int x) {{ {body} RegExp(p); }}"),
            &[2],
        )?;
    }
    check(
        "lib/a.dart",
        "const p = 'a';\nvoid g(int x) { switch (x) { case 1: void p() {} RegExp(p);\ncase 2: RegExp(p); } }".into(),
        &[3],
    )?;
    for member in [
        "class C { String q = 'b'; String get p => q; void f() { RegExp(p); } }",
        "extension E on int { void p() {} }",
        "enum E { a; void p() {} }",
    ] {
        check(
            "lib/a.dart",
            format!("const p = 'a';\n{member}\nvoid f() {{ RegExp(p); }}"),
            &[3],
        )?;
    }
    for (body, expected) in [
        (
            "void g(int x, String s) { switch (x) {\ncase 1 when RegExp(p).hasMatch(s):\nvoid p() {} p(); } }",
            &[3][..],
        ),
        (
            "class C { void g(int x, String s) { switch (x) {\ncase 1 when RegExp(p).hasMatch(s):\nvoid p() {} RegExp('$p'); } } }",
            &[3],
        ),
        (
            "void g(String s) { switch (s) {\ncase p when RegExp(p).hasMatch(s):\nvoid p() {} RegExp('$p'); } }",
            &[3],
        ),
        (
            "void g(String s) { if (RegExp(p).hasMatch(s)) void p() { RegExp('$p'); } }",
            &[2],
        ),
        (
            "void g(String s) { for (; RegExp(p).hasMatch(s);) void p() { RegExp('$p'); } }",
            &[2],
        ),
        (
            "void g(String s) { while (RegExp(p).hasMatch(s)) void p() { RegExp('$p'); } }",
            &[2],
        ),
        (
            "void g(String s) { do void p() { RegExp('$p'); } while (RegExp(p).hasMatch(s)); }",
            &[2],
        ),
        (
            "void g(int x, String s) { switch (x) {\ncase 1 when RegExp(p).hasMatch(s): break;\ncase 2: void p() {} RegExp('$p'); } }",
            &[3],
        ),
        (
            "void g(String s) { if (RegExp(p).hasMatch(s)) void p() {} else RegExp(p); }",
            &[2, 2],
        ),
        (
            "class C { void m(int x) { if (x > 0) void p() {} RegExp(p); } void n() { RegExp(p); } }",
            &[2, 2],
        ),
        (
            "void g(int x) { switch (x) { default: void p() {} RegExp('$p'); } }",
            &[],
        ),
        (
            "void g(int x) { switch (x) { default: print(p); } }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        ("void g(int x) { switch (x) { default: RegExp(p); } }", &[2]),
        (
            "void g(int x, String s) { switch (x) {\np: case 1 when RegExp(p).hasMatch(s):\nvoid p() {} RegExp('$p'); } }",
            &[3],
        ),
        ("void g() { mark: void p() {} RegExp('$p'); }", &[]),
        (
            "void g(Object x, String s) { switch (x) {\ncase String p when RegExp(p).hasMatch(s): break; } }",
            &[],
        ),
        (
            "void g() { mark: print(p); }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        (
            "void g(List<String> l) { outer: for (var s in l) { RegExp(p).hasMatch(s); } }",
            &[2],
        ),
        (
            "void g(Object x) { switch (x) {\ncase String p when RegExp(p).hasMatch(p):\nvoid p() {} p(); } }",
            &[],
        ),
        (
            "void g(Object x) { if (x case String p when RegExp(p).hasMatch(p)) {} }",
            &[],
        ),
        (
            "void g(Object x) { if (x case String p when RegExp(p).hasMatch(p)) {\nRegExp(p);\n} else { RegExp(p); } }",
            &[4],
        ),
        (
            "bool g(Object x) => switch (x) {\nString p when RegExp(p).hasMatch(p) => RegExp(p).hasMatch(p),\n_ => false };",
            &[],
        ),
        (
            "void g(Object x) { switch (x) {\ncase int _ when RegExp(p).hasMatch('a'): break;\ncase String p: RegExp(p); } }",
            &[3],
        ),
        (
            "class C { set p(String v) {} }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        ("class C { C.p(); }\nvoid f() { RegExp(p); }", &[3]),
        (
            "class B { String get p => 'b'; }\nclass C extends B { set p(String v) {} void g() { RegExp(p); } }\nvoid f() { RegExp(p); }",
            &[4],
        ),
        (
            "bool g(Object x) => switch (x) {\nString p when RegExp(p).hasMatch(p) => RegExp(p).hasMatch(p),\n_ => RegExp(p).hasMatch('a') };",
            &[4],
        ),
        (
            "abstract class C { set q(String p); }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        ("class C { C.p(); void g() { RegExp(p); } }", &[2]),
        (
            "class C { set q(String p) { RegExp(p); } }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        (
            "class C { C.q(String p) { RegExp(p); } }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        ("class C { const C.p(); }\nvoid f() { RegExp(p); }", &[3]),
        (
            "class C { C(); factory C.p() => C(); }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        (
            "class C { C(); factory C.p() = C; }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        ("class C { C.p(String p); }\nvoid f() { RegExp(p); }", &[3]),
        (
            "enum E { a; const E(); const E.p(); }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        (
            "enum E { a.p(); const E.p(); }\nvoid f() { RegExp(p); }",
            &[3],
        ),
        ("set q(String p) {}\nvoid f() { RegExp(p); }", &[3]),
        ("external set q(String p);\nvoid f() { RegExp(p); }", &[3]),
        (
            "class C { set q(String p) {} void g() { RegExp(p); } }",
            &[2],
        ),
        (
            "void g(Object x) {\nif (x case [String p]) {}\nRegExp(p); }",
            &[4],
        ),
        (
            "void g(Object x) {\nif (x case {'k': String p}) {}\nRegExp(p); }",
            &[4],
        ),
        (
            "void g(Object x) {\nif (x case String(length: var p)) {}\nRegExp(p); }",
            &[4],
        ),
    ] {
        check("lib/a.dart", format!("const p = 'a';\n{body}"), expected)?;
    }
    for owner in [
        "if (y case String p when GUARD) { print(BODY); } else { print(SIBLING); }",
        "print([if (y case String p when GUARD) BODY, SIBLING]);",
        "print([{if (y case String p when GUARD) BODY}, SIBLING]);",
        "print({if (y case String p when GUARD) BODY: 0, 1: SIBLING});",
        "print({if (y case String p when GUARD) 0: BODY, 1: SIBLING});",
        "print([for (final (_, p) in [(1, 'b')]) if (GUARD) BODY, SIBLING]);",
        "print([for (var z in [y]) if (z case String p when GUARD) BODY, SIBLING]);",
        "print(switch (y) { String p when GUARD => BODY, _ => SIBLING });",
    ] {
        let body = owner
            .replace("GUARD", "\nRegExp(p).hasMatch('a')")
            .replace("BODY", "\nRegExp(p)")
            .replace("SIBLING", "\nRegExp(p)");
        check(
            "lib/a.dart",
            format!(
                "const p = 'a';\nvoid g(Object x, Object y) {{\nif (x case String q when RegExp(p).hasMatch(q)) {{\n{body}\nRegExp(p);\n}} }}"
            ),
            &[3, 7, 8],
        )?;
    }
    for body in [
        "void g(Object x, Object y) {\nif (x case String q when RegExp(p).hasMatch(q)) { final l = [if (y case String p) 1]; print(l); } }",
        "void g(Object x, Object y) {\nif (x is String) { [if (y case String p) 1]; RegExp(p); } }",
        "void g(Object x, Object y) {\nif (x case String q when RegExp(p).hasMatch(q)) print([if (y case String p) 1]); }",
        "void g(Object x) {\nif (x case String q when RegExp(p).hasMatch(q)) { print([for (final (a, p) in [(1, 2)]) a + p]); } }",
        "void g(Object x, Object y) {\nif (x is String) { print([if (y case String p) p]); RegExp(p); } }",
        "void g(Object x) {\nif (x is String) { print([for (final (_, p) in [(1, 'b')]) p]); RegExp(p); } }",
    ] {
        check("lib/a.dart", format!("const p = 'a';\n{body}"), &[3])?;
    }
    for collection in [
        "[if (c) p]",
        "[if (p.isEmpty) 1]",
        "[if (c) 1 else p]",
        "[for (var i in [1]) p]",
        "[for (var c in p.split('')) c]",
        "[?p]",
        "{...p}",
        "{...[p]}",
        "{...{1: p}}",
    ] {
        check(
            "lib/a.dart",
            format!(
                "const p = 'a';\nvoid g(bool c) {{ final l = {collection}; }}\nvoid f() {{ RegExp(p); }}"
            ),
            &[],
        )?;
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[test]
fn dart_map_keys_and_set_entries_still_default_to_unknown() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for value in ["{p: 1}", "{h(p): 1}", "{p}", "{h(p)}"] {
        let source = format!("var p = 'a'; void g() {{ final m = {value}; }} f() => RegExp(p);");
        let (hits, partial) = engine.scan([("lib/a.dart", source.as_str())])?.into_parts();
        assert!(partial.is_empty());
        assert!(
            !hits
                .iter()
                .any(|h| h.rule.as_deref() == Some("hot-path-regex-in-function")),
            "{source}"
        );
    }
    let shared = include_str!("../rules/LIMITS.md")
        .lines()
        .find(|line| line.starts_with("| Shared |"))
        .ok_or("missing shared read positions")?;
    assert!(
        shared.contains("collection values") && shared.contains("Dart exceptions"),
        "{shared}"
    );
    let dart = include_str!("../rules/LIMITS.md")
        .lines()
        .find(|line| line.starts_with("| Dart |"))
        .ok_or("missing Dart read positions")?;
    assert_eq!(
        dart,
        concat!(
            "| Dart | Iteration sources, expression bodies, named argument values, conditional ",
            "expressions, thrown expressions and string substitutions. Plain list and map values ",
            "are reads. A set entry, a map key, a null-aware element, a spread in a set or map ",
            "literal and every part of an `if` or `for` element (including the condition, `else` ",
            "branch and iteration source) count as writes. | Named argument labels and signature names |"
        )
    );
    Ok(())
}

#[test]
fn annotated_patterns_still_require_one_write() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for (initial, branch, expected) in [
        (" = 'ab'", "pass", true),
        (" = 'ab'", "pattern = b'ab'", false),
        (" = 'ab'", "pattern = get_pattern()", false),
        ("", "pattern = b'ab'", false),
    ] {
        let source = format!(
            "import re\ndef f(s):\n    pattern: str | bytes{initial}\n    if binary:\n        {branch}\n    return re.search(pattern,s)"
        );
        let (hits, partial) = engine
            .scan([("src/view.py", source.as_str())])?
            .into_parts();
        assert!(partial.is_empty());
        let actual = hits
            .iter()
            .filter(|h| h.rule.as_deref() == Some("hot-path-regex-in-function"))
            .filter_map(|h| h.line)
            .collect::<Vec<_>>();
        assert_eq!(actual, if expected { vec![6] } else { vec![] }, "{source}");
    }
    Ok(())
}

#[test]
fn a_second_write_in_a_handler_prevents_following_the_name() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut errors = Vec::new();
    for (handler, expected) in [
        ("pass", true),
        ("head = b'other'", false),
        ("head = other", false),
        ("return", true),
        ("raise", true),
    ] {
        let source = format!(
            "import re\ndef f(s):\n    try:\n        head = b'abc'\n    except Exception:\n        {handler}\n    tail = b'def'\n    re.match(head + tail, s)\n    re.compile(head)"
        );
        let (hits, partial) = engine
            .scan([("src/view.py", source.as_str())])?
            .into_parts();
        assert!(partial.is_empty());
        let actual = hits
            .iter()
            .filter(|h| h.rule.as_deref() == Some("hot-path-regex-in-function"))
            .filter_map(|h| h.line)
            .collect::<Vec<_>>();
        if actual != if expected { vec![8, 9] } else { vec![] } {
            errors.push((handler, actual));
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
    Ok(())
}

#[test]
fn promise_timer_alias_requires_a_literal_in_scope() -> Result<(), String> {
    let engine = Engine::embedded()?;
    for path in ["src/testcase.js", "src/testcase.ts", "src/testcase.tsx"] {
        for (text, count) in [
            (
                r#"const {setTimeout: sleep} = require("node:timers/promises"); sleep(0)"#,
                1,
            ),
            (
                "const {setTimeout: sleep} = require(`node:timers/promises`); sleep(0); sleep(0)",
                1,
            ),
            (
                "const {setTimeout: sleep} = require(`node:${path}`); sleep(0)",
                0,
            ),
            (
                "if (ready) {const {setTimeout: sleep} = require(`node:timers/promises`)} sleep(0)",
                0,
            ),
        ] {
            let (hits, partial) = engine.scan([(path, text)])?.into_parts();
            assert!(partial.is_empty());
            assert_eq!(
                hits.iter()
                    .filter(|h| h.rule.as_deref() == Some("hot-path-next-frame"))
                    .count(),
                count,
                "{path} {text}"
            );
        }
    }
    Ok(())
}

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

#[test]
fn a_name_is_read_by_its_ending_and_a_text_file_is_read_by_no_rule() {
    use hard_eng::rules::{Reading, reading};
    for ending in [
        "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "py", "css", "yml",
    ] {
        for name in [format!("src/a.{ending}"), format!("src/.{ending}")] {
            assert_eq!(reading(&name), Some(Reading::Syntax), "{name}");
        }
    }
    for name in [".shellcheckrc", "lib/shellcheckrc"] {
        assert_eq!(reading(name), Some(Reading::Settings), "{name}");
    }
    for name in [
        "README.md",
        "notes.txt",
        "ts",
        "src.ts/Makefile",
        "shellcheckrc/a",
    ] {
        assert_eq!(reading(name), None, "{name}");
    }
}
