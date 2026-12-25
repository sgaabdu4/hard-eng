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
        web("export * as d from \"./x\";", &[])?;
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

/// One real header line of each tool, as its generator writes it.
const HEADERS: [(&str, &str); 29] = [
    (
        "Cargo.py",
        "# This file is automatically @generated by Cargo.",
    ),
    (
        "poetry.py",
        "# This file is automatically @generated by Poetry 1.8.3 and should not be changed by hand.",
    ),
    (
        "syn.rs",
        "// This file is @generated by syn-internal-codegen.",
    ),
    ("relay.js", "/**\n * @generated SignedSource<<0>>\n */"),
    ("build.dart", "// GENERATED CODE - DO NOT MODIFY BY HAND"),
    ("protoc.dart", "//  Generated code. Do not modify."),
    (
        "protoc_new.dart",
        "// This is a generated file - do not edit.",
    ),
    (
        "proto.ts",
        "// Code generated by protoc-gen-ts_proto. DO NOT EDIT.\n// versions:\n//   protoc v5",
    ),
    ("gen.go.js", "// Code generated by gen-proto; DO NOT EDIT."),
    (
        "protoc.py",
        "# -*- coding: utf-8 -*-\n# Generated by the protocol buffer compiler.  DO NOT EDIT!",
    ),
    (
        "grpc.py",
        "# Generated by the gRPC Python protocol compiler plugin. DO NOT EDIT!",
    ),
    (
        "proto.swift",
        "// DO NOT EDIT.\n// swift-format-ignore-file\n//\n// Generated by the Swift generator plugin for the protocol buffer compiler.",
    ),
    (
        "thrift.py",
        "#\n# Autogenerated by Thrift Compiler (0.20.0)\n#\n# DO NOT EDIT UNLESS YOU ARE SURE THAT YOU KNOW WHAT YOU ARE DOING",
    ),
    (
        "pigeon.dart",
        "// Autogenerated from Pigeon (v22.7.0), do not edit directly.",
    ),
    (
        "bindgen.rs",
        "/* automatically generated by rust-bindgen 0.72.1 */",
    ),
    (
        "licensed.rs",
        "/* SPDX-License-Identifier: MIT */\n/* automatically generated by rust-bindgen 0.72.1 */",
    ),
    (
        "routes.ts",
        "/* eslint-disable */\n\n// @ts-nocheck\n\n// noinspection JSUnusedGlobalSymbols\n\n// This file was automatically generated by TanStack Router.",
    ),
    (
        "schema.ts",
        "/**\n * This file was auto-generated by openapi-typescript.\n * Do not make direct changes to the file.\n */",
    ),
    (
        "sdk.ts",
        "// This file is auto-generated by @hey-api/openapi-ts",
    ),
    (
        "swagger.ts",
        "/*\n * ---------------------------------------------------------------\n * ## THIS FILE WAS GENERATED VIA SWAGGER-TYPESCRIPT-API        ##\n * ##                                                           ##\n */",
    ),
    (
        "openapi.py",
        "\"\"\"\n    Pets\n\n    The version of the OpenAPI document: 1.0.0\n    Generated by OpenAPI Generator (https://openapi-generator.tech)\n\n    Do not edit the class manually.\n\"\"\"",
    ),
    (
        "openapi.ts",
        "/**\n * Pets\n *\n * NOTE: This class is auto generated by OpenAPI Generator (https://openapi-generator.tech).\n */",
    ),
    (
        "openapi.swift",
        "//\n// PetAPI.swift\n//\n// Generated by openapi-generator\n// https://openapi-generator.tech\n//",
    ),
    (
        "openapi.dart",
        "//\n// AUTO-GENERATED FILE, DO NOT MODIFY!\n//",
    ),
    (
        "openapi.rs",
        "/*\n * Pets\n *\n * Generated by: https://openapi-generator.tech\n */",
    ),
    (
        "models.py",
        "# generated by datamodel-codegen:\n#   filename:  api.yaml",
    ),
    (
        "firebase_options.dart",
        "// File generated by FlutterFire CLI.",
    ),
    (
        "mocks.dart",
        "// Mocks generated by Mockito 5.4.4 from annotations\n// in app/test/a_test.dart.",
    ),
    (
        "strings.swift",
        "// swiftlint:disable all\n// Generated using SwiftGen \u{2014} https://github.com/SwiftGen/SwiftGen",
    ),
];

#[test]
fn the_header_line_of_each_known_tool_marks_its_file_as_generated() {
    use hard_eng::rules::is_generated;
    for (path, header) in HEADERS {
        assert!(is_generated(path, &format!("{header}\n")), "{header}");
        let lines: Vec<&str> = header.lines().collect();
        let warned = format!(
            "# DO NOT EDIT: {}\n",
            lines[0].trim_start_matches(['#', ' '])
        );
        if path.ends_with(".py") && lines.len() == 1 {
            assert!(is_generated(path, &warned), "{warned}");
        }
    }
}

#[test]
fn a_sentence_of_a_person_that_names_a_tool_does_not_mark_the_file_as_generated() {
    use hard_eng::rules::is_generated;
    for (path, header) in [
        (
            "a.py",
            "# This module reads files that are generated by OpenAPI Generator and cleans them.",
        ),
        (
            "b.py",
            "\"\"\"Models.\n\nTypes come from a schema generated by datamodel-codegen.\n\"\"\"",
        ),
        (
            "c.py",
            "# Tests for client code. The models were generated using SwiftGen templates.",
        ),
        (
            "d.dart",
            "/// Client for the API. Its models are generated by OpenAPI Generator.",
        ),
        (
            "e.py",
            "# This module cleans the files that were\n# generated by OpenAPI Generator.",
        ),
        (
            "f.ts",
            "/**\n * Reads the types that are\n * auto-generated by openapi-typescript.\n */",
        ),
        (
            "g.py",
            "# Generated by OpenAPI Generator and then changed by hand.",
        ),
        (
            "h.py",
            "\"\"\"Checks that code generated by protoc has a DO NOT EDIT header; do not edit.\"\"\"",
        ),
        (
            "i.py",
            "# Code generated by protoc starts with DO NOT EDIT and is skipped.",
        ),
        ("j.py", "# Automatically finds each @generated file."),
        (
            "k.py",
            "# This file is about generated code. Do not modify.",
        ),
    ] {
        assert!(!is_generated(path, &format!("{header}\n")), "{header}");
    }
}

fn reported(rule: &str, file: &str, source: &str) -> Result<Vec<u32>, String> {
    let engine = Engine::embedded()?;
    let (findings, _) = engine.scan([(file, source)])?.into_parts();
    Ok(findings
        .iter()
        .filter(|hit| hit.rule.as_deref() == Some(rule))
        .filter_map(|hit| hit.line)
        .collect())
}

#[test]
fn a_python_test_that_asserts_an_equal_clock_read_is_reported() -> Result<(), String> {
    let bad = "from datetime import date, datetime\nimport datetime as dt\n\ndef test_a(row):\n    assert row.day == date.today()\n    assert str(datetime.now().year) == row.year\n    assert row.text == f\"{date.today()}\"\n    self.assertEqual(row.day, dt.date.today().isoformat())\n    assert row.ok and row.at == datetime.utcnow().date()\n";
    let lines = reported("real-clock-tests", "tests/test_row.py", bad)?;
    assert_eq!(lines, [5, 6, 7, 8, 9]);
    let measured = "def test_a(start):\n    assert (datetime.now() - start).days == 0\n    assert (datetime.now() - start).total_seconds() == 0\n    assert datetime.now().astimezone().tzinfo == zone\n";
    assert_eq!(
        reported("real-clock-tests", "tests/test_row.py", measured)?,
        [0u32; 0]
    );
    for good in [
        "def test_a():\n    start = datetime.now()\n    assert datetime.now() >= start\n    assert run(at=datetime.now()) == 1\n    assert row.day != date.today()\n    value = date.today() == row.day\n    self.assertEqual(run(date.today()), 1)\n    assert row.day == date(2026, 1, 2)\n",
        "@freeze_time(\"2026-01-02\")\ndef test_a():\n    assert row.day == date.today()\n",
        "import time_machine\ndef test_a():\n    assert row.day == date.today()\n",
        "def test_a(freezer):\n    assert row.day == date.today()\n",
        "def test_a():\n    with patch(\"app.rows.date\") as clock:\n        assert row.day == date.today()\n",
        "def test_a(monkeypatch):\n    monkeypatch.setattr(rows, \"datetime\", Fixed)\n    assert row.at == datetime.now()\n",
    ] {
        let lines = reported("real-clock-tests", "tests/test_row.py", good)?;
        assert_eq!(lines, [0u32; 0], "{good}");
    }
    let product = reported("real-clock-tests", "app/row.py", bad)?;
    assert_eq!(product, [0u32; 0]);
    Ok(())
}

#[test]
fn a_journey_with_its_own_test_fixture_is_read_when_it_takes_a_page() -> Result<(), String> {
    let write = "await page.goto(\"/\"); await request.post(\"/\");";
    let rule = "e2e-writes-through-ui";
    for from in ["./fixtures", "../support/test"] {
        let source = format!(
            "import {{ test, expect }} from \"{from}\";\ntest(\"a\", async ({{ page, request }}) => {{ {write} }});\n"
        );
        assert_eq!(reported(rule, "e2e/a.spec.ts", &source)?, [2], "{source}");
    }
    for source in [
        format!(
            "import {{ test }} from \"./fixtures\";\ntest(\"a\", async ({{ request }}) => {{ {write} }});\n"
        ),
        format!(
            "import {{ test }} from \"bun:test\";\ntest(\"a\", async ({{ page, request }}) => {{ {write} }});\n"
        ),
        format!(
            "import {{ other }} from \"./fixtures\";\ntest(\"a\", async ({{ page, request }}) => {{ {write} }});\n"
        ),
        format!(
            "import type {{ test }} from \"./fixtures\";\ntest(\"a\", async ({{ page, request }}) => {{ {write} }});\n"
        ),
    ] {
        assert_eq!(
            reported(rule, "e2e/a.spec.ts", &source)?,
            [0u32; 0],
            "{source}"
        );
    }
    Ok(())
}

#[test]
fn a_loading_text_on_a_screen_is_reported_and_a_spoken_or_other_text_is_not() -> Result<(), String>
{
    let rule = "ui-loading-text";
    for file in ["src/a.tsx", "src/a.jsx"] {
        let bad = "export const A = () => <>\n<p>Loading...</p>\n<p>Loading</p>\n<p>Loading users…</p>\n<p>Still loading&hellip;</p>\n<p>\n  Loading\n</p>\n</>;\n";
        assert_eq!(reported(rule, file, bad)?, [2, 3, 4, 5, 7], "{file}");
        let good = "export const A = () => <>\n<h2>Loading bay</h2>\n<p>Downloading</p>\n<span className=\"sr-only\">Loading</span>\n<VisuallyHidden>Loading...</VisuallyHidden>\n<Skeleton aria-label=\"Loading\" />\n<p>{t(\"Loading...\")}</p>\n</>;\nconst note = \"Loading...\";\n";
        assert_eq!(reported(rule, file, good)?, [0u32; 0], "{file}");
        let only_text = "export const A = () => <>\n<option>Loading cities…</option>\n<title>Loading…</title>\n<textarea>Loading...</textarea>\n<SelectOption>Loading</SelectOption>\n<Select.Option>Loading…</Select.Option>\n<a className=\"btn primary\">Loading…</a>\n<Link to=\"/a\" className=\"button\">Loading…</Link>\n</>;\n";
        assert_eq!(reported(rule, file, only_text)?, [0u32; 0], "{file}");
        let near = "export const A = () => <>\n<Options>Loading…</Options>\n<a className=\"link\">Loading…</a>\n</>;\n";
        assert_eq!(reported(rule, file, near)?, [2, 3], "{file}");
    }
    let story = "export const A = () => <p>Loading...</p>;\n";
    assert_eq!(reported(rule, "src/a.stories.tsx", story)?, [0u32; 0]);
    Ok(())
}

#[test]
fn a_full_sentry_address_in_source_is_reported() -> Result<(), String> {
    let rule = "sentry-dsn-in-source";
    let dsn = "https://0123456789abcdef0123456789abcdef@o1.ingest.sentry.io/2";
    for (file, head, tail) in [
        ("src/a.ts", "export const dsn = \"", "\";\n"),
        ("src/a.js", "export const dsn = `", "`;\n"),
        ("app/a.py", "DSN = \"", "\"\n"),
        ("lib/a.dart", "const dsn = '", "';\n"),
    ] {
        let source = format!("{head}{dsn}{tail}");
        assert_eq!(reported(rule, file, &source)?, [1], "{source}");
        for good in [
            "https://o1.ingest.sentry.io/2",
            "https://user@example.com/2",
        ] {
            let source = format!("{head}{good}{tail}");
            assert_eq!(reported(rule, file, &source)?, [0u32; 0], "{source}");
        }
    }
    let test = format!("export const dsn = \"{dsn}\";\n");
    assert_eq!(reported(rule, "tests/a.test.ts", &test)?, [0u32; 0]);
    Ok(())
}

#[test]
fn a_part_that_calls_its_change_callback_in_a_timer_is_reported() -> Result<(), String> {
    let rule = "ui-delayed-choice";
    let bad = "export function Picker({ onPick, onChange = noop, onSelect }) {\n  setTimeout(() => onPick(day), 380);\n  setTimeout(onChange, pause);\n  window.setTimeout(() => {\n    mark();\n    onSelect?.(day);\n  }, 200);\n  return null;\n}\nexport function Row(props) {\n  setTimeout(() => props.onPick(props.day), 380);\n  return null;\n}\n";
    for file in ["src/picker.tsx", "src/picker.jsx"] {
        assert_eq!(reported(rule, file, bad)?, [2, 3, 6, 11], "{file}");
    }
    for good in [
        "export function Picker({ onPick }) {\n  onPick(day);\n  setTimeout(close, 380);\n  return null;\n}\n",
        "export function Picker({ onPick }) {\n  setTimeout(() => onPick(day), 0);\n  return null;\n}\n",
        "export function Page() {\n  const onSelect = () => save();\n  setTimeout(() => onSelect(), 380);\n  return null;\n}\n",
        "export function Toast({ onClose }) {\n  setTimeout(onClose, 3000);\n  return null;\n}\n",
        "export function DebouncedInput({ value, onChange }) {\n  useEffect(() => {\n    const timer = setTimeout(() => onChange(value), 500);\n    return () => clearTimeout(timer);\n  }, [value]);\n  return null;\n}\n",
        "export function Search({ onChange }) {\n  const timer = useRef();\n  const change = (value) => {\n    clearTimeout(timer.current);\n    timer.current = window.setTimeout(onChange, 300);\n  };\n  return null;\n}\n",
    ] {
        assert_eq!(reported(rule, "src/picker.tsx", good)?, [0u32; 0], "{good}");
    }
    let elsewhere = "export function Picker({ onPick }) {\n  const stop = () => clearTimeout(other);\n  const pick = () => {\n    setTimeout(() => onPick(day), 380);\n  };\n  return null;\n}\n";
    assert_eq!(reported(rule, "src/picker.tsx", elsewhere)?, [4]);
    Ok(())
}

#[test]
fn a_one_time_read_of_the_page_in_an_assert_is_reported() -> Result<(), String> {
    let rule = "one-time-page-read";
    let bad = "const name = page.getByRole(\"heading\");\nexpect(await name.textContent()).toBe(\"Ada\");\nexpect(await name.innerText()).toContain(\"Ada\");\nexpect(await page.getByLabel(\"Name\").inputValue()).toBe(\"Ada\");\nexpect.soft(await page.textContent(\"h1\")).toBe(\"Ada\");\nawait expect(other).toBeVisible();\nexpect(await name.textContent()).toBe(\"Ada\");\n";
    for file in ["e2e/a.spec.ts", "e2e/a.spec.js"] {
        assert_eq!(reported(rule, file, bad)?, [2, 3, 4, 5, 7], "{file}");
    }
    for good in [
        "await expect(name).toHaveText(\"Ada\");\nexpect(await name.textContent()).toBe(\"Ada\");\n",
        "await name.waitFor();\nexpect(await name.innerText()).toBe(\"Ada\");\n",
        "await expect(name).not.toBeEmpty();\nexpect(await name.textContent()).toBe(\"Ada\");\n",
        "await expect(async () => {\n  expect(await name.textContent()).toBe(\"Ada\");\n}).toPass();\n",
        "await expect.poll(async () => name.textContent()).toBe(\"Ada\");\nconst before = await name.textContent();\n",
        "expect(node.textContent).toBe(\"Ada\");\n",
        "await expect(name).toBeVisible();\n// The name is there now.\nexpect(await name.textContent()).toBe(\"Ada\");\n",
        "await expect(name).toBeVisible();\nexpect(await name.textContent()).toBe(\"Ada\");\nexpect(await name.innerText()).toBe(\"Ada\");\n",
    ] {
        assert_eq!(reported(rule, "e2e/a.spec.ts", good)?, [0u32; 0], "{good}");
    }
    let moved = "await expect(name).toBeVisible();\nawait page.click(\"button\");\n// Read it.\nexpect(await name.textContent()).toBe(\"Ada\");\n";
    assert_eq!(reported(rule, "e2e/a.spec.ts", moved)?, [4]);
    let unit = reported(rule, "tests/a.test.ts", bad)?;
    assert_eq!(unit, [0u32; 0]);
    Ok(())
}

#[test]
fn a_wait_of_zero_or_inside_a_poll_is_not_reported() -> Result<(), String> {
    let rule = "fixed-waits-tests";
    let good = "import { test } from \"@playwright/test\";\nconst NOW = 0;\nconst POLL = 50;\nawait Bun.sleep(NOW);\nawait sleep(NOW);\nawait waitUntil(async () => {\n  await sleep(POLL);\n  await Bun.sleep(50);\n  return ready();\n});\nawait expect.poll(async () => {\n  await sleep(POLL);\n  return ready();\n}).toBe(true);\n";
    let bad = "import { test } from \"@playwright/test\";\nconst POLL = 50;\nawait run(async () => {\n  await sleep(POLL);\n});\n";
    for file in ["e2e/a.spec.ts", "e2e/a.spec.js"] {
        assert_eq!(reported(rule, file, good)?, [0u32; 0], "{file}");
        assert_eq!(reported(rule, file, bad)?, [4], "{file}");
    }
    Ok(())
}

#[test]
fn a_bun_sleep_or_a_named_constant_wait_in_a_browser_test_is_reported() -> Result<(), String> {
    let rule = "fixed-waits-tests";
    let bad = "import { test } from \"@playwright/test\";\nconst PAUSE = 500;\nawait Bun.sleep(500);\nBun.sleepSync(500);\nawait sleep(PAUSE);\nawait Bun.sleep(PAUSE);\n";
    for file in ["e2e/a.spec.ts", "e2e/a.spec.js"] {
        assert_eq!(reported(rule, file, bad)?, [3, 4, 5, 6], "{file}");
    }
    for good in [
        "import { test } from \"@playwright/test\";\nawait Bun.sleep(0);\n",
        "import { test } from \"@playwright/test\";\nimport { PAUSE } from \"./waits\";\nawait sleep(PAUSE);\n",
        "import { test } from \"@playwright/test\";\nlet pause = 1;\npause = next();\nawait sleep(pause);\n",
        "import { test } from \"@playwright/test\";\nawait sleep(backoff(2));\n",
        "import { test } from \"@playwright/test\";\nconst POLL = 50;\nwhile (!ready()) { await sleep(POLL); }\n",
        "import { test } from \"@playwright/test\";\nwhile (!ready()) { await Bun.sleep(50); }\n",
    ] {
        assert_eq!(reported(rule, "e2e/a.spec.ts", good)?, [0u32; 0], "{good}");
    }
    let unit = reported(rule, "tests/a.test.ts", "await Bun.sleep(500);\n")?;
    assert_eq!(unit, [0u32; 0]);
    Ok(())
}

#[test]
fn a_position_in_a_webdriverio_or_cypress_selector_and_in_xpath_is_reported() -> Result<(), String>
{
    let rule = "positional-selectors";
    for head in [
        "import { $, $$ } from \"@wdio/globals\";",
        "import { remote } from \"webdriverio\";",
        "const root: WebdriverIO.Element = start;",
        "await browser.url(\"/\");",
    ] {
        let source =
            format!("{head}\nawait $(\"li:nth-child(2)\").click();\nawait $$(\"//ul/li[2]\");\n");
        for file in ["e2e/a.spec.ts", "e2e/a.spec.js"] {
            assert_eq!(reported(rule, file, &source)?, [2, 3], "{source}");
        }
    }
    let bad = "cy.contains(\"li:nth-child(2)\", \"Save\");\ncy.get(\"ul\").contains(\"tr:nth-of-type(3)\");\ncy.xpath(\"//ul/li[2]\");\ncy.xpath(\"//li[position()=2]\");\ncy.xpath(\"//li[last()-1]\");\ncy.xpath(\"/html/body/div[2]\");\n";
    assert_eq!(
        reported(rule, "cypress/e2e/a.cy.ts", bad)?,
        [1, 2, 3, 4, 5, 6]
    );
    for good in [
        "import $ from \"jquery\";\n$(\"li:nth-child(2)\").hide();\n",
        "$(\"li:nth-child(2)\").hide();\n",
        "import { $ } from \"@wdio/globals\";\nawait $(\"aria/Save\").click();\nawait $(\"//li[@role]\");\n",
        "cy.contains(\"button\", \"Step 2\");\ncy.xpath(\"//li[@data-position='2']\");\n",
    ] {
        assert_eq!(reported(rule, "e2e/a.spec.ts", good)?, [0u32; 0], "{good}");
    }
    Ok(())
}

#[test]
fn a_secret_is_seen_in_an_expression_whose_text_holds_braces() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let is_found = |value: &str| -> Result<bool, String> {
        let source = format!(
            "jobs:\n  suite:\n    env:\n      SAMPLE: {value}\n    steps:\n      - uses: actions/upload-artifact@v4\n        if: failure()\n        with:\n          path: test-results\n"
        );
        let (hits, partial) = engine
            .scan([(".github/workflows/ci.yml", source.as_str())])?
            .into_parts();
        assert!(partial.is_empty(), "{value}");
        let rule = Some("workflow-secret-upload");
        Ok(hits.iter().any(|hit| hit.rule.as_deref() == rule))
    };
    for (secret, is_secret) in [
        ("secrets.SAMPLE", true),
        ("secrets['SAMPLE']", true),
        ("toJSON(secrets)", true),
        ("github.sha", false),
    ] {
        for wrapper in [
            "${{ @ }}",
            "${{ format('{0}', @) }}",
            r#"${{ format('{{"key":"{0}"}}', @) }}"#,
            "${{ @ || 'it''s }} or {' }}",
            "${{ format('${{ {0} }}', @) }}",
            "${{ format('}} {0}', @) }} and ${{ github.ref }}",
        ] {
            let value = wrapper.replace('@', secret);
            assert_eq!(is_found(&value)?, is_secret, "{value}");
        }
    }
    assert!(!is_found(
        "${{ format('{0}', github.sha) }} secrets.SAMPLE"
    )?);
    Ok(())
}

#[test]
fn the_translations_that_flutter_writes_count_as_generated_without_a_header() {
    use hard_eng::tool_output::is_generated;
    let top = "import 'dart:async';\n\n// ignore_for_file: type=lint\n\n";
    let all = "/// Callers can lookup localized strings with an instance of Texts\n";
    let by = "/// returned by `Texts.of(context)`.\n";
    let one = "/// The translations for English (`en`).\n";
    let class = "class TextsEn extends Texts {\n";
    for (path, text, want) in [
        ("l10n/texts.dart", [top, all, by], true),
        ("l10n/texts_en.dart", [top, one, class], true),
        ("l10n/texts.ts", [top, one, class], false),
        ("a.dart", [top, all, "class Texts {\n"], false),
        ("b.dart", [top, one, "const a = 1;\n"], false),
    ] {
        assert_eq!(is_generated(path, &text.concat()), want, "{path}");
    }
    let split = "class TextsEn\n    extends Texts {\n";
    let imports = "import 'texts_en.dart';\n".repeat(120);
    assert!(is_generated("split.dart", &[top, one, split].concat()));
    assert!(is_generated("many.dart", &[&imports, all, by].concat()));
    let alone = "class TextsEn\n    implements Texts {\n";
    assert!(!is_generated("c.dart", &[top, one, alone].concat()));
}

#[test]
fn the_headers_of_the_dart_generators_mark_a_written_file_and_a_like_sentence_does_not() {
    use hard_eng::rules::is_generated;
    for header in [
        "// AUTO GENERATED FILE, DO NOT EDIT.\n//\n// Generated by `package:ffigen`.",
        "// AUTO GENERATED BY JNIGEN 1.1.1. DO NOT EDIT!",
        "/* AUTOMATICALLY GENERATED CODE DO NOT MODIFY */\n/*   To generate run: \"serverpod generate\"    */",
        "/// AUTOGENERATED BY SERVERPOD generate - do not remove.",
        "/// AUTOGENERATED BY SERVERPOD create-migration - DO NOT EDIT BY HAND",
        "// DO NOT EDIT. This is code generated via package:intl/generate_localized.dart",
    ] {
        assert!(
            is_generated("lib/a.dart", &format!("{header}\n\nint a = 1;\n")),
            "{header}"
        );
    }
    for sentence in [
        "// The list is auto generated by serverpod, so keep its order.",
        "// Do not edit. This is code that the team wrote.",
        "// Auto generated by jnigen once, then changed by hand.",
    ] {
        assert!(
            !is_generated("lib/a.dart", &format!("{sentence}\n\nint a = 1;\n")),
            "{sentence}"
        );
    }
}
