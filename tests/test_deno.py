"""Deno package discovery, JS coexistence, switch-off guards and real-tool parity."""

import json
import shutil
import subprocess
from datetime import UTC, datetime
from pathlib import Path
from types import ModuleType

import ci_jobs
import ci_setup
import comments
import coverage_sources
import deno_setup
import dependency_graph
import freshness
import gate_config
import gate_runner
import pytest
import reports
import suite_filters
import tool_setup
import whole_project
from conftest import commit, init


def _write(root: Path, files: dict[str, str]) -> None:
    for rel, body in files.items():
        target = root.joinpath(rel)
        target.parent.mkdir(exist_ok=True, parents=True)
        target.write_text(body, encoding="utf-8")


def _deno_workspace(root: Path, prefix: str = "supabase/functions") -> None:
    _write(
        root,
        {
            f"{prefix}/deno.json": json.dumps(
                {
                    "workspace": ["./fn-a"],
                    "imports": {"@std/assert": "jsr:@std/assert@1.0.19"},
                },
                indent=2,
            )
            + "\n",
            f"{prefix}/deno.lock": '{"version": "5"}\n',
            f"{prefix}/_shared/math.ts": (
                "export function add(a: number, b: number): number {\n"
                "  return a + b;\n"
                "}\n"
            ),
            f"{prefix}/fn-a/deno.json": json.dumps({"imports": {}}, indent=2) + "\n",
            f"{prefix}/fn-a/index.ts": (
                'import { add } from "../_shared/math.ts";\n'
                "export function handler(value: number): number {\n"
                "  return add(value, 1);\n"
                "}\n"
            ),
            f"{prefix}/fn-a/index_test.ts": (
                'import { assertEquals } from "@std/assert";\n'
                'import { handler } from "./index.ts";\n'
                'Deno.test("adds one", () => {\n'
                "  assertEquals(handler(2), 3);\n"
                "});\n"
            ),
        },
    )


def test_deno_discovery_workspaces_and_js_coexistence(
    installer: ModuleType, tmp_path: Path
) -> None:
    root = tmp_path / "app"
    init(root)
    _write(
        root,
        {
            "package.json": json.dumps(
                {
                    "name": "web",
                    "packageManager": "bun@1.3.0",
                    "scripts": {"test:coverage": "bun test"},
                },
                indent=2,
            )
            + "\n",
            "biome.json": json.dumps({"files": {"includes": ["**"]}}, indent=2) + "\n",
            "src/index.ts": "export const ok = true;\n",
            "tests/fixtures/deno.json": '{"imports": {}}\n',
        },
    )
    _deno_workspace(root)
    commit(root, "initial")

    manifests = gate_config.package_manifests(root, gate_config.repository_files(root))
    assert manifests == {(".", "javascript"), ("supabase/functions", "deno")}

    installer.install(root)
    config = json.loads((root / "hard-eng.gates.json").read_text())
    by_path = {group["path"]: group for group in config["packages"]}
    assert set(by_path) == {".", "supabase/functions"}
    deno_group = by_path["supabase/functions"]
    assert deno_group["language"] == "deno"
    assert deno_group["sources"] == ["_shared", "fn-a"]
    fresh = next(g for g in deno_group["checks"] if g.get("role") == "freshness")
    assert fresh["command"] == ["deno", "outdated", "--latest", "-r"]

    deno_json = json.loads((root / "supabase/functions/deno.json").read_text())
    assert "../../.hooks/untrusted-input.d.ts" in deno_json["compilerOptions"]["types"]
    fallow = json.loads((root / ".fallowrc.json").read_text())
    assert "supabase/functions/**" in fallow["ignorePatterns"]
    biome = json.loads((root / "biome.json").read_text())
    assert "!supabase/functions" in biome["files"]["includes"]

    assert (
        dependency_graph.readers_above(
            by_path, "supabase/functions/fn-a/index.ts", "supabase/functions"
        )
        == set()
    )
    js_group = by_path["."]
    fmt_gate = next(g for g in js_group["checks"] if g.get("role") == "format-lint")
    assert dependency_graph.biome_children(
        root, js_group, fmt_gate, [js_group], config["packages"]
    ) == (root / "supabase/functions",)
    assert dependency_graph.nested_package_patterns(
        js_group, config["packages"], "dead-code-duplicates"
    ) == frozenset({"supabase/functions/**"})

    (root / "supabase/functions/extra/mod.ts").parent.mkdir(parents=True)
    (root / "supabase/functions/extra/mod.ts").write_text("export const x = 1;\n")
    with pytest.raises(ValueError, match="Deno code is outside its sources: extra"):
        coverage_sources.require_listed_sources(
            root, config["packages"], gate_config.repository_files(root), False
        )


def test_deno_colocated_with_package_json_and_per_function_discovery(
    tmp_path: Path,
) -> None:
    root = tmp_path / "combo"
    init(root)
    _write(
        root,
        {
            "package.json": '{"name": "combo"}\n',
            "deno.json": '{"imports": {}}\n',
            "supabase/functions/hello/deno.json": '{"imports": {}}\n',
            "supabase/functions/hello/index.ts": "export const hi = 1;\n",
        },
    )
    manifests = gate_config.package_manifests(root, gate_config.repository_files(root))
    assert manifests == {(".", "javascript"), ("supabase/functions/hello", "deno")}


def test_deno_ci_tools_only_when_deno_present(
    installer: ModuleType, tmp_path: Path
) -> None:
    plain = tmp_path / "plain"
    init(plain)
    _write(plain, {"pyproject.toml": '[project]\nname = "a"\n', "uv.lock": ""})
    plain_config = installer.gate_config(plain)
    assert "deno@latest" not in ci_setup.workflow_tools(plain, plain_config)
    assert "deno@latest" not in ci_setup.impact_tools(plain, plain_config["packages"])

    deno_root = tmp_path / "deno"
    init(deno_root)
    _write(
        deno_root,
        {
            "deno.json": '{"imports": {}}\n',
            "src/index.ts": "export const value = 1;\n",
        },
    )
    assert deno_setup.deno_dependency(deno_root)[0] == "deno"
    deno_config = installer.gate_config(deno_root)
    assert "deno@latest" in ci_setup.workflow_tools(deno_root, deno_config)
    assert "deno@latest" in ci_setup.impact_tools(deno_root, deno_config["packages"])
    assert "deno" in ci_jobs.FILTER_LANGUAGES
    only = ci_jobs.language_groups(
        deno_config["packages"], ci_jobs.LanguageFilter(only=("deno",))
    )
    skipped = ci_jobs.language_groups(
        deno_config["packages"], ci_jobs.LanguageFilter(skip=("deno",))
    )
    assert len(only) == 1 and skipped == []

    needs_lock = tmp_path / "needs-lock"
    init(needs_lock)
    _write(needs_lock, {"deno.json": '{"imports": {"x": "jsr:@std/assert@1.0.19"}}\n'})
    commit(needs_lock, "base")
    with pytest.raises(ValueError, match="deno.lock is required"):
        deno_setup.deno_dependency(needs_lock)

    inline_dep = tmp_path / "inline-dep"
    init(inline_dep)
    _write(
        inline_dep,
        {
            "deno.json": "{}\n",
            "src/mod.ts": 'import { z } from "npm:zod@3.24.2";\nexport const s = z.string();\n',
        },
    )
    commit(inline_dep, "inline")
    assert deno_setup.has_deno_dependencies(inline_dep)
    with pytest.raises(ValueError, match="deno.lock is required"):
        deno_setup.deno_dependency(inline_dep)


def test_deno_segment_workspaces_fixtures_and_nested_js_source(
    installer: ModuleType, tmp_path: Path
) -> None:
    """Segment-aware Deno workspace discovery, malformed fixture isolation, and Deno nested under JS src."""
    bun_repo = tmp_path / "bun-with-fixture"
    init(bun_repo)
    _write(
        bun_repo,
        {
            "package.json": json.dumps({"name": "web"}) + "\n",
            "bun.lock": "{}\n",
            "src/index.ts": "export const ok = 1;\n",
            "tests/fixtures/deno.json": "{not valid json",
        },
    )
    commit(bun_repo, "base")
    manifests = gate_config.package_manifests(
        bun_repo, gate_config.repository_files(bun_repo)
    )
    assert manifests == {(".", "javascript")}

    seg_repo = tmp_path / "segment-ws"
    init(seg_repo)
    _write(
        seg_repo,
        {
            "deno.json": json.dumps({"workspace": ["./packages/*"]}) + "\n",
            "packages/top/deno.json": "{}\n",
            "packages/top/mod.ts": "export const top = 1;\n",
            "packages/top/nested/deno.json": "{}\n",
            "packages/top/nested/mod.ts": "export const nested = 2;\n",
        },
    )
    commit(seg_repo, "ws")
    seg_manifests = gate_config.package_manifests(
        seg_repo, gate_config.repository_files(seg_repo)
    )
    assert seg_manifests == {(".", "deno"), ("packages/top/nested", "deno")}

    nested_js = tmp_path / "nested-under-src"
    init(nested_js)
    _write(
        nested_js,
        {
            "package.json": json.dumps({"name": "web"}) + "\n",
            "bun.lock": "{}\n",
            "src/web.ts": "export const web = 1;\n",
            "src/functions/deno.json": "{}\n",
            "src/functions/fn.ts": "export const fn = 2;\n",
        },
    )
    commit(nested_js, "nested")
    installer.install(nested_js)
    tsconfig = json.loads((nested_js / "tsconfig.json").read_text())
    assert "src/functions" in tsconfig.get("exclude", [])
    gates = json.loads((nested_js / "hard-eng.gates.json").read_text())
    js_group = next(g for g in gates["packages"] if g["language"] == "javascript")
    old_root = gate_runner.ROOT
    try:
        gate_runner.ROOT = nested_js
        prod = gate_runner.production_files(
            nested_js, js_group, groups=gates["packages"]
        )
    finally:
        gate_runner.ROOT = old_root
    assert prod == {(nested_js / "src/web.ts").resolve()}


def test_deno_switch_offs_and_untrusted_json(tmp_path: Path) -> None:
    """HE-NO-SWITCH-OFF and HE-UNTRUSTED-JSON: Deno suppressions, config escapes, CLI flags, audit and freshness."""
    root = tmp_path / "repo"
    init(root)
    _write(
        root,
        {
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "deno.json": json.dumps(
                {"compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]}}
            )
            + "\n",
            "src/mod.ts": "export const ok = 1;\n",
            "src/mod_test.ts": 'Deno.test("ok", () => { assert(true); });\n',
        },
    )
    commit(root, "base")
    deno_setup.validate_deno_config(root, root)

    for bad_line, target in (
        ("// deno-lint-ignore no-explicit-any\nexport const x = 1;\n", "src/mod.ts"),
        ("// deno-fmt-ignore\nexport const x = 1;\n", "src/mod.ts"),
        ('Deno.test.ignore("skip", () => {});\n', "src/mod_test.ts"),
        ('Deno.test.only("focus", () => {});\n', "src/mod_test.ts"),
        ('Deno.test({ name: "skip", ignore: true, fn() {} });\n', "src/mod_test.ts"),
        ('{"tasks": {"test": "deno test --retry 2"}}\n', "deno.json"),
    ):
        old = (root / target).read_text()
        (root / target).write_text(bad_line)
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            comments.validate_suppressions(root, "HEAD", screens=False, full=True)
        (root / target).write_text(old)

    empty_tags: list[str] = []
    bad_configs = [
        {
            "compilerOptions": {
                "strict": False,
                "types": ["./.hooks/untrusted-input.d.ts"],
            }
        },
        {
            "compilerOptions": {
                "noCheck": True,
                "types": ["./.hooks/untrusted-input.d.ts"],
            }
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "lint": {"rules": {"exclude": ["no-explicit-any"]}},
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "lint": {"rules": {"tags": empty_tags}},
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "exclude": ["src"],
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "exclude": ["src/mod.ts"],
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "lint": {"include": ["src/mod_test.ts"]},
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "fmt": {"include": ["src/mod_test.ts"]},
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "test": {"include": ["other_test.ts"]},
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "lock": False,
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "lock": "empty.lock",
        },
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "lock": {"path": "empty.lock", "frozen": False},
        },
    ]
    for cfg in bad_configs:
        (root / "deno.json").write_text(json.dumps(cfg) + "\n")
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            deno_setup.validate_deno_config(root, root)
        assert whole_project.switch_offs(
            root, {"deno.json": (root / "deno.json").read_text()}
        )

    (root / "deno.json").write_text('{"imports": {}}\n')
    with pytest.raises(ValueError, match="HE-UNTRUSTED-JSON"):
        deno_setup.validate_deno_config(root, root)

    for cmd, role in (
        (["deno", "lint", "--rules-exclude=no-var"], "lint"),
        (["deno", "lint", "src/mod.ts"], "lint"),
        (["deno", "fmt"], "format"),
        (["deno", "fmt", "--check", "src/mod.ts"], "format"),
        (["deno", "check", "--no-check"], "types"),
        (["deno", "check", "-c", "profiles/custom.json"], "types"),
        (["deno", "check", "src/mod.ts"], "types"),
        (["deno", "audit", "--ignore=GHSA-1"], "vulnerabilities"),
        (["deno", "audit", "--level=high"], "vulnerabilities"),
        (["deno", "audit", "--lock=empty.lock"], "vulnerabilities"),
        (["deno", "install"], "lockfiles"),
        (["deno", "install", "--frozen", "--lock=empty.lock"], "lockfiles"),
        (["deno", "test", "src/mod_test.ts"], "tests"),
    ):
        with pytest.raises(ValueError):
            deno_setup.validate_deno_command(cmd, role)
    deno_setup.validate_deno_command(
        ["deno", "test", "--junit-path=coverage/performance.xml", "tests/performance"],
        "performance",
    )
    for flag in (
        "--filter=ok",
        "--ignore=src",
        "--changed",
        "--retry=2",
        "-c",
        "--lock=empty.lock",
        "src/mod_test.ts",
    ):
        with pytest.raises(ValueError, match="Focused test selection"):
            suite_filters.reject_test_filters(["deno", "test", flag], root, "deno")

    audit_ok = tmp_path / "audit-ok.txt"
    audit_ok.write_text("No known vulnerabilities found\n")
    reports.validate_deno_audit(audit_ok)
    assert reports.FINDING_READERS["deno-audit"](audit_ok) == []
    audit_bad = tmp_path / "audit-bad.txt"
    audit_bad.write_text("Found 1 vulnerabilities\nSeverity: high\n")
    with pytest.raises(ValueError, match="Deno audit reported vulnerabilities"):
        reports.validate_deno_audit(audit_bad)
    assert reports.FINDING_READERS["deno-audit"](audit_bad) == [
        "Found 1 vulnerabilities",
        "Severity: high",
    ]

    outdated = tmp_path / "fresh.txt"
    outdated.write_text(
        "┌─────────────────┬─────────┬────────┬────────┐\n"
        "│ Package         │ Current │ Update │ Latest │\n"
        "├─────────────────┼─────────┼────────┼────────┤\n"
        "│ jsr:@std/assert │ 1.0.0   │ 1.0.0  │ 1.0.19 │\n"
        "├─────────────────┼─────────┼────────┼────────┤\n"
        "│ npm:zod         │ 3.24.2  │ 3.24.2 │ 4.6.7  │\n"
        "└─────────────────┴─────────┴────────┴────────┘\n"
    )
    now = datetime(2026, 11, 28, tzinfo=UTC)

    def fake_fetch(url: str) -> object:
        if "jsr.io/@std/assert" in url:
            return {
                "versions": {
                    "1.0.19": {"createdAt": "2026-11-20T00:00:00Z"},
                    "1.0.20": {"createdAt": "2026-11-27T23:00:00Z"},
                }
            }
        empty_meta: dict[str, object] = {}
        return {
            "versions": {"3.24.2": empty_meta, "4.6.7": empty_meta},
            "time": {
                "3.24.2": "2025-01-01T00:00:00Z",
                "4.6.7": "2026-11-20T00:00:00Z",
            },
        }

    gate: gate_config.Gate = {
        "name": "freshness",
        "role": "freshness",
        "command": ["deno", "outdated", "--latest", "-r"],
    }
    with pytest.raises(
        ValueError,
        match=r"jsr:@std/assert 1\.0\.0 → 1\.0\.19.*deno update -r --latest --min-dep-age=P2D`",
    ):
        freshness.validate_freshness(
            outdated, gate, fetch=fake_fetch, now=now, directory=tmp_path
        )
    outdated.write_text("")
    freshness.validate_freshness(outdated, gate, fetch=fake_fetch, now=now)

    jscpd_report = tmp_path / "jscpd.json"
    jscpd_report.write_text(
        json.dumps(
            {
                "duplicates": [],
                "statistics": {
                    "formats": {
                        "typescript": {
                            "clones": 0,
                            "duplicatedLines": 0,
                            "duplicatedTokens": 0,
                            "newClones": 0,
                            "newDuplicatedLines": 0,
                            "percentage": 0,
                            "percentageTokens": 0,
                            "sources": 2,
                            "lines": 30,
                            "tokens": 200,
                        }
                    },
                    "total": {
                        "clones": 0,
                        "duplicatedLines": 0,
                        "duplicatedTokens": 0,
                        "newClones": 0,
                        "newDuplicatedLines": 0,
                        "percentage": 0,
                        "percentageTokens": 0,
                        "sources": 2,
                        "lines": 30,
                        "tokens": 200,
                    },
                },
            }
        )
    )
    reports.validate_jscpd(jscpd_report)


def _ensure_deno() -> str:
    if found := shutil.which("deno"):
        return found
    tool_setup.provision_batch([tool_setup.package_spec("deno")], 120)
    found = shutil.which("deno")
    assert found is not None
    return found


def test_real_deno_end_to_end_and_tool_parity(
    installer: ModuleType, tmp_path: Path
) -> None:
    """Real Deno end-to-end verification and parity across 5 tool behaviors."""
    deno = _ensure_deno()
    root = tmp_path / "supabase-app"
    init(root)
    _write(
        root,
        {
            ".gitignore": "coverage/\n",
            "supabase/config.toml": 'project_id = "demo"\n',
            "supabase/functions/deno.json": json.dumps(
                {
                    "workspace": ["./fn-a"],
                    "imports": {},
                },
                indent=2,
            )
            + "\n",
            "supabase/functions/_shared/types.ts": (
                "export interface Payload { n: number }\n"
            ),
            "supabase/functions/_shared/math.ts": (
                "export function add(a: number, b: number): number {\n"
                "  return a + b;\n"
                "}\n"
            ),
            "supabase/functions/fn-a/deno.json": json.dumps(
                {"imports": {}, "compilerOptions": {"strict": True}}, indent=2
            )
            + "\n",
            "supabase/functions/fn-a/index.ts": (
                'import { add } from "../_shared/math.ts";\n\n'
                "export function handle(raw: string): number {\n"
                "  const parsed = JSON.parse(raw);\n"
                '  if (typeof parsed !== "object" || parsed === null || !("n" in parsed)) {\n'
                '    throw new Error("invalid");\n'
                "  }\n"
                "  const value = (parsed as { n?: unknown }).n;\n"
                '  if (typeof value !== "number") {\n'
                '    throw new Error("invalid");\n'
                "  }\n"
                "  return add(value, 1);\n"
                "}\n"
            ),
            "supabase/functions/fn-a/index_test.ts": (
                'import { handle } from "./index.ts";\n\n'
                'Deno.test("handles valid payload", () => {\n'
                "  const result = handle('{\"n\": 41}');\n"
                "  if (result !== 42) {\n"
                '    throw new Error("expected 42");\n'
                "  }\n"
                "});\n"
            ),
        },
    )
    commit(root, "initial")
    installer.install(root)

    fn_dir = root / "supabase/functions"
    subprocess.run([deno, "fmt"], cwd=fn_dir, check=True, capture_output=True)
    for command in (
        [deno, "install", "--frozen"],
        [deno, "fmt", "--check"],
        [deno, "lint"],
        [deno, "check"],
        [
            deno,
            "test",
            "--clean",
            "--junit-path=coverage/junit.xml",
            "--coverage=coverage/deno",
        ],
    ):
        done = subprocess.run(
            command, check=False, cwd=fn_dir, capture_output=True, text=True
        )
        assert done.returncode == 0, f"{command}: {done.stdout}\n{done.stderr}"

    assert reports.completed_tests(fn_dir / "coverage/junit.xml", "lcov-tests") == 1
    expected = {
        (fn_dir / "_shared/types.ts").resolve(),
        (fn_dir / "_shared/math.ts").resolve(),
        (fn_dir / "fn-a/index.ts").resolve(),
    }
    reports.check_coverage(
        fn_dir / "coverage/deno/lcov.info", "lcov-tests", fn_dir, expected
    )
    audit = subprocess.run(
        [deno, "audit"],
        check=False,
        cwd=fn_dir,
        capture_output=True,
        text=True,
    )
    assert audit.returncode == 0
    (fn_dir / "coverage/deno-audit.txt").write_text(audit.stdout)
    reports.validate_deno_audit(fn_dir / "coverage/deno-audit.txt")
    _assert_deno_parity(deno, root, fn_dir)


def _assert_deno_parity(deno: str, root: Path, fn_dir: Path) -> None:
    # Parity 1: real `deno check` rejects unvalidated JSON.parse in root and member.
    probe = fn_dir / "_shared/probe.ts"
    probe.write_text(
        "export function bad(raw: string): number { return JSON.parse(raw).x; }\n"
    )
    unchecked = subprocess.run(
        [deno, "check", str(probe)],
        check=False,
        cwd=fn_dir,
        capture_output=True,
        text=True,
    )
    assert unchecked.returncode != 0 and "is of type 'unknown'" in unchecked.stderr
    member_probe = fn_dir / "fn-a/probe.ts"
    member_probe.write_text(
        "export function badMember(raw: string): number { return JSON.parse(raw).x; }\n"
    )
    member_unchecked = subprocess.run(
        [deno, "check", str(member_probe)],
        check=False,
        cwd=fn_dir,
        capture_output=True,
        text=True,
    )
    assert (
        member_unchecked.returncode != 0
        and "is of type 'unknown'" in member_unchecked.stderr
    )
    member_probe.unlink()
    member_cfg_path = fn_dir / "fn-a/deno.json"
    saved_member_cfg = member_cfg_path.read_text()
    member_cfg_path.write_text('{"compilerOptions": {"strict": true}}\n')
    deno_setup.validate_deno_config(fn_dir, root)
    member_cfg_path.write_text('{"compilerOptions": {"types": []}}\n')
    with pytest.raises(ValueError, match="HE-UNTRUSTED-JSON"):
        deno_setup.validate_deno_config(fn_dir, root)
    member_cfg_path.write_text(saved_member_cfg)

    # Parity 2: `// deno-lint-ignore` silences real `deno lint`, and Hard Eng catches it.
    probe.write_text("// deno-lint-ignore no-explicit-any\nexport const x: any = 1;\n")
    assert (
        subprocess.run(
            [deno, "lint", str(probe)], check=False, cwd=fn_dir, capture_output=True
        ).returncode
        == 0
    )
    assert whole_project.switch_offs(
        root, {"supabase/functions/_shared/probe.ts": probe.read_text()}
    )

    # Parity 3: `lint.rules.exclude` silences real `deno lint`, and Hard Eng catches it.
    probe.write_text("export const x: any = 1;\n")
    assert (
        subprocess.run(
            [deno, "lint", str(probe)], check=False, cwd=fn_dir, capture_output=True
        ).returncode
        != 0
    )
    original_deno_json = (fn_dir / "deno.json").read_text()
    mutated = json.loads(original_deno_json)
    mutated["lint"] = {"rules": {"exclude": ["no-explicit-any"]}}
    (fn_dir / "deno.json").write_text(json.dumps(mutated, indent=2) + "\n")
    assert (
        subprocess.run(
            [deno, "lint", str(probe)], check=False, cwd=fn_dir, capture_output=True
        ).returncode
        == 0
    )
    assert deno_setup.deno_settings_switch_offs(
        root, "supabase/functions/deno.json", (fn_dir / "deno.json").read_text()
    )

    # Parity 4: `compilerOptions.strict: false` silences implicit any in real `deno check`, and Hard Eng catches it.
    probe.write_text("export function f(x) { return x; }\n")
    (fn_dir / "deno.json").write_text(original_deno_json)
    assert (
        subprocess.run(
            [deno, "check", str(probe)], check=False, cwd=fn_dir, capture_output=True
        ).returncode
        != 0
    )
    mutated_strict = json.loads(original_deno_json)
    mutated_strict["compilerOptions"]["strict"] = False
    (fn_dir / "deno.json").write_text(json.dumps(mutated_strict, indent=2) + "\n")
    assert (
        subprocess.run(
            [deno, "check", str(probe)], check=False, cwd=fn_dir, capture_output=True
        ).returncode
        == 0
    )
    assert deno_setup.deno_settings_switch_offs(
        root, "supabase/functions/deno.json", (fn_dir / "deno.json").read_text()
    )

    # Parity 5: `exclude` drops `_shared` from real `deno lint`, and Hard Eng catches it.
    probe.write_text("export const x: any = 1;\n")
    commit(root, "track probe")
    mutated_exc = json.loads(original_deno_json)
    mutated_exc["exclude"] = ["_shared"]
    (fn_dir / "deno.json").write_text(json.dumps(mutated_exc, indent=2) + "\n")
    assert (
        subprocess.run(
            [deno, "lint"], check=False, cwd=fn_dir, capture_output=True
        ).returncode
        == 0
    )
    assert deno_setup.deno_settings_switch_offs(
        root, "supabase/functions/deno.json", (fn_dir / "deno.json").read_text()
    )


def test_root_deno_install_passes_fmt_and_small_jscpd(
    installer: ModuleType, tmp_path: Path
) -> None:
    """Clean root Deno install passes `deno fmt --check` without editing AGENTS.md and small jscpd."""
    deno = _ensure_deno()
    root_deno = tmp_path / "root-deno"
    init(root_deno)
    _write(
        root_deno,
        {
            "deno.json": "{}\n",
            "src/tiny.ts": (
                "export function add(a: number, b: number): number {\n"
                "  return a + b;\n"
                "}\n"
            ),
        },
    )
    commit(root_deno, "root")
    installer.install(root_deno)
    root_cfg = json.loads((root_deno / "deno.json").read_text())
    assert "./.hooks/untrusted-input.d.ts" in root_cfg["compilerOptions"]["types"]
    root_fmt = subprocess.run(
        [deno, "fmt", "--check"],
        check=False,
        cwd=root_deno,
        capture_output=True,
        text=True,
    )
    assert root_fmt.returncode == 0, root_fmt.stdout + root_fmt.stderr
    if jscpd := shutil.which("jscpd"):
        jscpd_cmd = [
            jscpd,
            "src",
            "--format",
            "typescript,javascript,tsx,jsx",
            "--threshold",
            "0",
            "--reporters",
            "json",
            "--output",
            "coverage/jscpd",
        ]
        subprocess.run(
            jscpd_cmd, check=True, cwd=root_deno, capture_output=True, text=True
        )
        reports.validate_jscpd(
            root_deno / "coverage/jscpd/jscpd-report.json",
            lambda: reports.jscpd_below_minimum(jscpd_cmd, root_deno, 30),
        )
        block = "".join(
            f"export function step{i}(v: number): number {{ return v + {i}; }}\n"
            for i in range(12)
        )
        (root_deno / "src/a.ts").write_text(block)
        (root_deno / "src/b.ts").write_text(block)
        subprocess.run(
            jscpd_cmd, check=False, cwd=root_deno, capture_output=True, text=True
        )
        with pytest.raises(ValueError, match="jscpd"):
            reports.validate_jscpd(
                root_deno / "coverage/jscpd/jscpd-report.json",
                lambda: reports.jscpd_below_minimum(jscpd_cmd, root_deno, 30),
            )


def test_challenge_round_fixes_mcp_conflict_freshness_rls_audit_shared_and_biome(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Fix code findings from Codex challenge reviews on PR #759."""
    import supabase_rls
    import supabase_setup

    # 1. Existing Claude local MCP URL conflicts with Cloud env target.
    sb = tmp_path / "sb-conflict"
    _write(
        sb,
        {
            "supabase/config.toml": 'project_id = "demo"\n',
            ".mcp.json": json.dumps(
                {"mcpServers": {"supabase": {"url": "http://localhost:54321/mcp"}}}
            )
            + "\n",
        },
    )
    monkeypatch.setenv("SUPABASE_PROJECT_REF", "abcdefghijklmnopqrst")
    with pytest.raises(ValueError, match="local MCP conflicts with Cloud OAuth"):
        supabase_setup.supabase_server(sb)
    monkeypatch.delenv("SUPABASE_PROJECT_REF", raising=False)

    # 2. Empty `deno outdated` stdout with declared or import-mapped deps fails offline.
    def offline_fetch(_url: str) -> object:
        raise OSError("network unreachable")

    outdated_gate: gate_config.Gate = {
        "name": "freshness",
        "role": "freshness",
        "command": ["deno", "outdated", "--latest"],
    }
    dn = tmp_path / "dn-offline"
    _write(
        dn,
        {
            "deno.json": json.dumps(
                {"imports": {"@std/assert": "jsr:@std/assert@1.0.0"}}
            )
            + "\n",
            "coverage/freshness-deno.txt": "",
        },
    )
    dn_map = tmp_path / "dn-offline-import-map"
    _write(
        dn_map,
        {
            "deno.json": json.dumps({"importMap": "./import_map.json"}) + "\n",
            "import_map.json": json.dumps(
                {"imports": {"@std/assert": "jsr:@std/assert@1.0.0"}}
            )
            + "\n",
            "coverage/freshness-deno.txt": "",
        },
    )
    for target_dir in (dn, dn_map):
        with pytest.raises(ValueError, match="Registry unreachable"):
            freshness.validate_freshness(
                target_dir / "coverage/freshness-deno.txt",
                outdated_gate,
                fetch=offline_fetch,
                now=datetime(2026, 11, 28, tzinfo=UTC),
                directory=target_dir,
            )

    # 3. Sibling Supabase projects stay isolated while per-migration folders share one DB scope.
    rls_hits = supabase_rls.rls_hits_for_files(
        [
            (
                "apps/a/supabase/migrations/01.sql",
                (
                    "CREATE TABLE public.notes (user_id uuid);\n"
                    "CREATE POLICY p ON public.notes FOR SELECT USING (user_id = auth.uid());\n"
                ),
            ),
            (
                "apps/b/supabase/migrations/01.sql",
                (
                    "CREATE TABLE public.notes (user_id uuid);\n"
                    "CREATE POLICY p ON public.notes FOR SELECT USING (user_id = (SELECT auth.uid()));\n"
                ),
            ),
        ]
    )
    assert any(path == "apps/a/supabase/migrations/01.sql" for path, _, _ in rls_hits)
    prisma_hits = supabase_rls.rls_hits_for_files(
        [
            (
                "prisma/migrations/01_init/migration.sql",
                (
                    "CREATE TABLE public.notes (user_id uuid);\n"
                    "CREATE POLICY p ON public.notes FOR SELECT USING (user_id = auth.uid());\n"
                ),
            ),
            (
                "prisma/migrations/02_fix/migration.sql",
                "ALTER POLICY p ON public.notes USING (user_id = (SELECT auth.uid()));\n",
            ),
        ]
    )
    assert prisma_hits == []
    drizzle_hits = supabase_rls.rls_hits_for_files(
        [
            (
                "apps/alpha/drizzle/0000_init.sql",
                "CREATE TABLE public.notes (user_id uuid);\nCREATE POLICY p ON public.notes FOR SELECT USING (user_id = auth.uid());\n",
            ),
            (
                "apps/beta/drizzle/0000_init.sql",
                "CREATE TABLE public.notes (user_id uuid);\nCREATE POLICY p ON public.notes FOR SELECT USING (user_id = (SELECT auth.uid()));\n",
            ),
        ]
    )
    assert any(
        path == "apps/alpha/drizzle/0000_init.sql" for path, _, _ in drizzle_hits
    )
    v1 = "CREATE TABLE public.notes (user_id uuid);\nCREATE POLICY p ON public.notes FOR SELECT USING (user_id = auth.uid());\n"
    v2 = "ALTER POLICY p ON public.notes USING (user_id = (SELECT auth.uid()));\n"
    assert (
        supabase_rls.rls_hits_for_files(
            [("db/migration/v1/V1.sql", v1), ("db/migration/v2/V2.sql", v2)]
        )
        == []
    )
    step = deno_setup.deno_freshness_step(
        dn_map,
        ["deno", "outdated", "--latest"],
        [("jsr:@std/assert", "1.0.0", "1.0.19"), ("npm:zod", "3.20.0", "3.24.0")],
        True,
    )
    assert "external import map" in step and "jsr:@std/assert" in step

    # 4. Shared `deno audit` gate selects `deno-audit` scanner.
    assert (
        tool_setup.gate_scanner(
            {"path": ".", "checks": []},
            {
                "name": "vulnerabilities",
                "role": "vulnerabilities",
                "command": ["deno", "audit"],
            },
            None,
        )
        == "deno-audit"
    )

    # 5. Nested `apps/api/supabase/functions/_shared` without workspace manifest is refused even under a parent manifest.
    nested = tmp_path / "nested-sb"
    _write(
        nested,
        {
            "pyproject.toml": '[project]\nname = "root"\nversion = "0.1.0"\n',
            "package.json": '{"name": "root"}\n',
            "deno.json": "{}\n",
            "apps/api/supabase/functions/package.json": '{"name": "fn-pkg"}\n',
            "apps/api/supabase/functions/deno.json": '{"workspace": ["./fn1"]}\n',
            "apps/api/supabase/functions/fn1/deno.json": "{}\n",
            "apps/api/supabase/functions/fn1/index.ts": "export const ok = 1;\n",
            "apps/api/supabase/functions/_shared/util.ts": "export const u = 1;\n",
        },
    )
    with pytest.raises(ValueError, match="apps/api/supabase/functions/deno.json"):
        deno_setup.filter_deno_manifests(
            [
                nested / "pyproject.toml",
                nested / "package.json",
                nested / "deno.json",
                nested / "apps/api/supabase/functions/package.json",
                nested / "apps/api/supabase/functions/deno.json",
                nested / "apps/api/supabase/functions/fn1/deno.json",
            ],
            nested,
        )

    # 6. Non-root JS group (`apps/web`) excludes nested child Deno group from Biome.
    biome_gate: gate_config.Gate = {
        "name": "biome",
        "role": "format-lint",
        "command": ["biome", "ci", "."],
    }
    web_group: gate_config.Group = {
        "name": "web",
        "path": "apps/web",
        "language": "javascript",
        "checks": [biome_gate],
    }
    deno_child: gate_config.Group = {
        "name": "fn",
        "path": "apps/web/supabase/functions",
        "language": "deno",
        "checks": [],
    }
    excluded = dependency_graph.biome_children(
        nested,
        web_group,
        biome_gate,
        [web_group, deno_child],
        [web_group, deno_child],
    )
    assert excluded == (nested / "apps/web/supabase/functions",)
