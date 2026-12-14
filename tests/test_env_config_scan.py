"""Tests for HE-ENV-CONFIG env-read scanning, owner validation, and hard-coded value matching."""

from __future__ import annotations

import time
from pathlib import Path

import env_config_reads as reads
import env_config_scan as scan
import env_config_values as values


def test_js_ts_env_reads_and_bundler_dce_allowlist() -> None:
    code = (
        'import { env as procEnv } from "node:process";\n'
        'import proc from "process";\n'
        "const ok1 = process.env.NODE_ENV === 'production';\n"
        "const ok2 = import.meta.env.DEV ? 1 : 0;\n"
        "const ok3 = import.meta.env.BASE_URL;\n"
        "// process.env.COMMENTED_OUT\n"
        'const ok4 = "process.env.IN_STRING";\n'
        "const bad1 = process.env.API_URL;\n"
        "const bad2 = process?.env.TOKEN;\n"
        'const bad3 = process["env"].KEY;\n'
        "const bad4 = import.meta.env.VITE_API;\n"
        'const bad5 = Deno.env.get("API");\n'
        "const bad6 = Bun.env.API;\n"
        "const bad7 = procEnv.API;\n"
        "const bad8 = proc.env.API;\n"
        'process.env.NODE_ENV = "test";\n'
        "delete process.env.NODE_ENV;\n"
        "const bad11 = import.meta.env.BASE_URL.trim();\n"
    )
    assert reads.env_read_lines("src/app.ts", code) == [
        8,
        9,
        10,
        11,
        12,
        13,
        14,
        15,
        16,
        17,
        18,
    ]


def test_python_go_rust_dart_swift_env_reads() -> None:
    py_code = (
        "import os as sys_os\n"
        "from os import getenv as get_env\n"
        'ok = "os.environ"\n'
        "# os.getenv('X')\n"
        'a = sys_os.environ["API"]\n'
        'b = get_env("API")\n'
    )
    assert reads.env_read_lines("app.py", py_code) == [5, 6]
    assert reads.env_read_lines("broken.py", 'def (\nx = os.getenv("A")\n') == [2]

    go_code = (
        "package main\n"
        'import myos "os"\n'
        '// os.Getenv("X")\n'
        'var ok = "myos.Getenv"\n'
        'func f() string { return myos.Getenv("API") }\n'
    )
    assert reads.env_read_lines("main.go", go_code) == [5]

    rs_code = (
        "use std::env as myenv;\n"
        "use std::env::{var as get_var};\n"
        'const OK: &str = "std::env::var";\n'
        'fn a() { let _ = myenv::var("A"); }\n'
        'fn b() { let _ = get_var("B"); }\n'
        'fn c() { let _ = option_env!("C"); }\n'
    )
    assert reads.env_read_lines("src/lib.rs", rs_code) == [4, 5, 6]

    dart_code = (
        "import 'dart:io';\n"
        "// Platform.environment\n"
        "final a = Platform.environment['API'];\n"
        "final b = const String.fromEnvironment('API');\n"
    )
    assert reads.env_read_lines("lib/app.dart", dart_code) == [3, 4]
    dart_alias = "import 'dart:io' as io;\nfinal a = io.Platform.environment['API'];\n"
    assert reads.env_read_lines("lib/app.dart", dart_alias) == [2]

    swift_code = (
        "import Foundation\n"
        'let ok = "ProcessInfo.processInfo.environment"\n'
        'let a = ProcessInfo.processInfo.environment["API"]\n'
        'let b = getenv("API")\n'
    )
    assert reads.env_read_lines("Sources/App.swift", swift_code) == [3, 4]


def test_exempt_source_rules_skip_tests_scripts_and_build_configs() -> None:
    for exempt in (
        "tests/test_app.py",
        "src/app.test.ts",
        "pkg/api_test.go",
        "scripts/deploy.ts",
        "tools/gen.dart",
        "fixtures/sample.ts",
        "__mocks__/client.ts",
        "next.config.ts",
        "vite.config.mts",
        "src/types.d.ts",
        "Package.swift",
        "README.md",
    ):
        assert scan.is_exempt_source(exempt), exempt

    for prod in ("src/app.ts", "lib/client.dart", "cmd/server/main.go", "src/main.rs"):
        assert not scan.is_exempt_source(prod), prod


def test_owner_validation_segment_matching_and_anti_bypass() -> None:
    production = [
        "apps/web/src/config.ts",
        "apps/web/src/app.ts",
        "apps/api/src/config.ts",
        "apps/api/src/server.ts",
    ]
    roots = {".", "apps/web", "apps/api"}
    assert scan.segment_match("apps/web/src/config.ts", "apps/*/src/config.ts")
    assert not scan.segment_match("apps/a/b/src/config.ts", "apps/*/src/config.ts")

    matched, errors = scan.validate_owner_patterns(
        ["apps/*/src/config.ts"], production, roots
    )
    assert matched == {"apps/web/src/config.ts", "apps/api/src/config.ts"}
    assert errors == []

    _, bad_glob = scan.validate_owner_patterns(["apps/**/config.ts"], production, roots)
    assert any("cannot use '**'" in e for e in bad_glob)

    _, bad_file = scan.validate_owner_patterns(["apps/web/src/*.ts"], production, roots)
    assert any("filename wildcard" in e for e in bad_file)

    _, unmatched = scan.validate_owner_patterns(["src/missing.ts"], production, roots)
    assert any("matches no production source file" in e for e in unmatched)

    _, all_covered = scan.validate_owner_patterns(
        ["apps/web/src/config.ts", "apps/web/src/app.ts"], production, roots
    )
    assert any("covers every production source file" in e for e in all_covered)


def test_implicit_canonical_owner_allows_one_and_flags_two(tmp_path: Path) -> None:
    parsed = {
        "local": values.flatten_json({"apiUrl": "http://localhost:8787"}),
        "production": values.flatten_json({"apiUrl": "https://api.example.com"}),
    }
    texts = {
        "src/config.ts": "export const api = process.env.API_URL;\n",
        "src/app.ts": "export const ok = 1;\n",
    }
    facts = scan.collect_source_facts(tmp_path, list(texts), texts, [])
    targets = scan.extract_hardcoded_targets(parsed)
    assert scan.evaluate_source_facts(facts, texts, targets)[0] == []

    texts["src/env.ts"] = "export const other = process.env.OTHER;\n"
    facts2 = scan.collect_source_facts(tmp_path, list(texts), texts, [])
    findings = scan.evaluate_source_facts(facts2, texts, targets)[0]
    assert any(
        "multiple config files read or hold environment values" in f for f in findings
    )


def test_hardcoded_value_hits_detect_urls_domains_and_keys_without_leaking_values() -> (
    None
):
    pub_key = "pk_" + "live_" + "51PublicKey123456"
    parsed = {
        "local": values.flatten_json(
            {
                "apiUrl": "http://localhost:8787",
                "supabaseUrl": "https://localref.supabase.co",
                "stripePublishableKey": "pk_" + "test_" + "51TestKey123456",
                "projectId": "proj-local-01",
            }
        ),
        "production": values.flatten_json(
            {
                "apiUrl": "https://api.example.com",
                "supabaseUrl": "https://prodref.supabase.co",
                "stripePublishableKey": pub_key,
                "projectId": "proj-prod-99",
            }
        ),
    }
    targets = scan.extract_hardcoded_targets(parsed)
    source = (
        'const a = "https://api.example.com/v1/users";\n'
        'const b = "https://api.example.com.other.test";\n'
        'const c = "prodref.supabase.co";\n'
        f'const d = "{pub_key}";\n'
        'const e = "proj-prod-99";\n'
        'const f = "not-proj-prod-99x";\n'
    )
    hits = scan.hardcoded_value_hits("src/client.ts", source, targets)
    hit_lines = [line for line, _ in hits]
    assert hit_lines == [1, 3, 4, 5]
    for _, msg in hits:
        assert pub_key not in msg
        assert "prodref.supabase.co" not in msg
        assert "read it from the config owner" in msg

    py_hits = scan.hardcoded_value_hits(
        "app.py", 'URL = "https://api.example.com/v1"\n', targets
    )
    go_hits = scan.hardcoded_value_hits(
        "main.go", "package main\nvar u = `https://api.example.com`\n", targets
    )
    rs_hits = scan.hardcoded_value_hits(
        "lib.rs", 'const U: &str = r#"https://api.example.com"#;\n', targets
    )
    assert [line for line, _ in py_hits] == [1]
    assert [line for line, _ in go_hits] == [2]
    assert [line for line, _ in rs_hits] == [1]

    dotted = 'const u = "https://\u0130stanbul.example.com";\n'
    istanbul = {
        "production": values.flatten_json({"webUrl": "https://istanbul.example.com"})
    }
    ist_targets = scan.extract_hardcoded_targets(istanbul)
    assert scan.hardcoded_value_hits("src/a.ts", dotted, ist_targets) == []
    overlap = {
        "production": values.flatten_json(
            {
                "apiUrl": "https://api.example.com",
                "regionalUrl": "https://api.example.com/istanbul",
            }
        )
    }
    assert (
        scan.hardcoded_value_hits(
            "src/a.ts",
            'const u = "https://api.example.com/\u0130stanbul";\n',
            scan.extract_hardcoded_targets(overlap),
        )
        == []
    )


def test_source_symlink_flagged_and_large_input_scales_linearly(tmp_path: Path) -> None:
    (tmp_path / "real.ts").write_text("export const x = 1;\n", encoding="utf-8")
    (tmp_path / "src").mkdir()
    (tmp_path / "src/link.ts").symlink_to(tmp_path / "real.ts")
    facts = scan.collect_source_facts(tmp_path, ["src/link.ts"], {}, [])
    findings = scan.evaluate_source_facts(
        facts,
        {},
        scan.extract_hardcoded_targets(
            {"production": values.flatten_json({"apiUrl": "https://api.example.com"})}
        ),
    )[0]
    assert any("src/link.ts:1 is a symlink" in f for f in findings)

    texts = {"src/a.ts": 'const u = "https://api.example.com/\u0130stanbul";\n'}
    dotted_facts = scan.collect_source_facts(tmp_path, ["src/a.ts"], texts, [])
    base_overlap = scan.extract_hardcoded_targets(
        {
            "production": values.flatten_json(
                {
                    "apiUrl": "https://api.example.com",
                    "regionalUrl": "https://api.example.com/istanbul",
                }
            )
        }
    )
    live_overlap = scan.extract_hardcoded_targets(
        {
            "production": values.flatten_json(
                {
                    "apiUrl": "https://api.example.com",
                    "regionalUrl": "https://api.example.com/ankara",
                }
            )
        }
    )
    assert any(
        "hard-codes apiUrl" in h
        for h in scan.evaluate_source_facts(dotted_facts, texts, live_overlap)[0]
    )
    assert scan.evaluate_source_facts(dotted_facts, texts, base_overlap) == ([], [])

    base_alias = scan.extract_hardcoded_targets(
        {
            "production": values.flatten_json(
                {"regionalUrl": "https://api.example.com/\u0130stanbul"}
            )
        }
    )
    live_alias = scan.extract_hardcoded_targets(
        {
            "production": values.flatten_json(
                {
                    "regionalUrl": "https://api.example.com/\u0130stanbul",
                    "aliasUrl": "https://api.example.com/istanbul",
                }
            )
        }
    )
    assert scan.evaluate_source_facts(dotted_facts, texts, base_alias) == ([], [])
    assert any(
        "hard-codes regionalUrl" in h
        for h in scan.evaluate_source_facts(dotted_facts, texts, live_alias)[0]
    )

    parsed = {
        "production": values.flatten_json(
            {f"api{i}Url": f"https://svc-{i}.example.com" for i in range(60)}
        )
    }
    targets = scan.extract_hardcoded_targets(parsed)
    matcher = scan.compile_target_matcher(targets)
    big_code = "\n".join(f'const s{i} = "neutral-value-{i}";' for i in range(2000))
    started = time.monotonic()
    assert (
        scan.hardcoded_value_hits("src/big.ts", big_code, targets, matcher=matcher)
        == []
    )
    assert reads.env_read_lines("src/big.ts", big_code) == []
    assert time.monotonic() - started < 2.0
