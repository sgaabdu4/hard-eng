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
import dart_boundaries
import deno_setup
import dependency_graph
import freshness
import gate_config
import gate_runner
import pytest
import reports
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
    assert dart_boundaries.nested_package_patterns(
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
    needs_lock.mkdir()
    _write(needs_lock, {"deno.json": '{"imports": {"x": "jsr:@std/assert@1.0.19"}}\n'})
    with pytest.raises(ValueError, match="deno.lock is required"):
        deno_setup.deno_dependency(needs_lock)


def test_deno_switch_offs_and_untrusted_json(tmp_path: Path) -> None:
    """HE-NO-SWITCH-OFF and HE-UNTRUSTED-JSON: Deno suppressions, config escapes, CLI flags, audit and freshness."""
    root = tmp_path / "repo"
    init(root)
    _write(
        root,
        {
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "deno.json": json.dumps(
                {"compilerOptions": {"types": [".hooks/untrusted-input.d.ts"]}}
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
                "types": [".hooks/untrusted-input.d.ts"],
            }
        },
        {
            "compilerOptions": {
                "noCheck": True,
                "types": [".hooks/untrusted-input.d.ts"],
            }
        },
        {
            "compilerOptions": {"types": [".hooks/untrusted-input.d.ts"]},
            "lint": {"rules": {"exclude": ["no-explicit-any"]}},
        },
        {
            "compilerOptions": {"types": [".hooks/untrusted-input.d.ts"]},
            "lint": {"rules": {"tags": empty_tags}},
        },
        {
            "compilerOptions": {"types": [".hooks/untrusted-input.d.ts"]},
            "exclude": ["src"],
        },
        {
            "compilerOptions": {"types": [".hooks/untrusted-input.d.ts"]},
            "imports": {"a": "jsr:@std/assert@1.0.19"},
            "lock": False,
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
        (["deno", "fmt"], "format"),
        (["deno", "check", "--no-check"], "types"),
        (["deno", "audit", "--ignore=GHSA-1"], "vulnerabilities"),
        (["deno", "audit", "--level=high"], "vulnerabilities"),
        (["deno", "install"], "lockfiles"),
    ):
        with pytest.raises(ValueError):
            deno_setup.validate_deno_command(cmd, role)
    for flag in ("--filter=ok", "--ignore=src", "--changed", "--retry=2"):
        with pytest.raises(ValueError, match="Focused test selection"):
            gate_runner.reject_test_filters(["deno", "test", flag], root, "deno")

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
        ValueError, match=r"jsr:@std/assert 1\.0\.0 → 1\.0\.19.*deno update -r --latest"
    ):
        freshness.validate_freshness(outdated, gate, fetch=fake_fetch, now=now)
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
    tool_setup.provision_batch(["deno@latest"], 120)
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
            "supabase/functions/fn-a/deno.json": json.dumps({"imports": {}}, indent=2)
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
        [deno, "audit", "--ignore-unfixable"],
        check=False,
        cwd=fn_dir,
        capture_output=True,
        text=True,
    )
    assert audit.returncode == 0
    (fn_dir / "coverage/deno-audit.txt").write_text(audit.stdout)
    reports.validate_deno_audit(fn_dir / "coverage/deno-audit.txt")

    # Parity 1: untrusted-input.d.ts causes real `deno check` to reject unvalidated JSON.parse.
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
