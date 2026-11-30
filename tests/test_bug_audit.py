"""Tests for the read-only `bug-audit` CLI command."""

import json
import subprocess
import sys
from pathlib import Path

import bug_audit
import pytest
from conftest import SOURCE, commit, git, init


def _run_cli(cwd: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SOURCE / ".hooks/hard-eng.py"), *args],
        cwd=cwd,
        capture_output=True,
        text=True,
        check=False,
    )


def test_bug_audit_help_and_invalid_limit(tmp_path: Path) -> None:
    """Verify CLI --help exposes --since, --limit, and --json and rejects invalid --limit."""
    shown = _run_cli(SOURCE, "bug-audit", "--help")
    assert shown.returncode == 0, shown.stderr
    for flag in ("--since", "--limit", "--json"):
        assert flag in shown.stdout

    root = tmp_path / "repo"
    init(root)
    (root / "src/app.py").parent.mkdir(parents=True)
    (root / "src/app.py").write_text("x = 1\n")
    commit(root, "init")
    with pytest.raises(ValueError, match="--limit"):
        bug_audit.audit_bugs(root, limit=0)


def _seed_audit_repo(tmp_path: Path) -> tuple[Path, str]:
    root = tmp_path / "app"
    init(root)
    for rel, text in {
        "src/parser.py": "def parse(s: str) -> str:\n    return s\n",
        "src/billing.py": "def total(x: int) -> int:\n    return x\n",
        "src/pricing.ts": "export const price = (n: number) => n;\n",
        "src/engine.rs": "pub fn step(x: i32) -> i32 { x }\n",
        "src/styles.css": "body { color: black; }\n",
        "src/Button.tsx": "export const Button = () => <button />;\n",
        "src/deleted.py": "def gone() -> int:\n    return 0\n",
        "tests/test_billing.py": (
            "from hypothesis import given, strategies as st\n"
            "from billing import total\n"
            "@given(st.integers())\n"
            "def test_total(x: int) -> None:\n"
            "    assert total(x) == x\n"
        ),
        "src/pricing.test.ts": (
            'import fc from "fast-check";\n'
            'import { price } from "./pricing";\n'
            "fc.assert(fc.property(fc.integer(), (n) => price(n) === n));\n"
        ),
        "tests/engine_test.rs": (
            "use engine::step;\n"
            "proptest! {\n"
            "    #[test]\n"
            "    fn step_id(x in 0..10i32) { prop_assert_eq!(step(x), x); }\n"
            "}\n"
        ),
    }.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    base_sha = commit(root, "initial scaffold")

    for changes, msg in (
        (
            {"src/parser.py": "def parse(s: str) -> str:\n    return s.strip()\n"},
            "fix: handle whitespace in parser",
        ),
        (
            {
                "src/parser.py": "def parse(s: str) -> str:\n    return s.strip().lower()\n",
                "tests/test_parser.py": "def test_parse() -> None:\n    assert True\n",
            },
            "Fix regression in parser normalization",
        ),
        (
            {"src/billing.py": "def total(x: int) -> int:\n    return max(0, x)\n"},
            "fix(billing): clamp negative totals",
        ),
        (
            {"src/pricing.ts": "export const price = (n: number) => Math.max(0, n);\n"},
            "bug: prevent negative pricing",
        ),
        (
            {"src/engine.rs": "pub fn step(x: i32) -> i32 { x.saturating_add(1) }\n"},
            "hotfix: prevent overflow in engine",
        ),
        (
            {
                "src/styles.css": "body { color: navy; }\n",
                "src/Button.tsx": "export const Button = () => <button type='button' />;\n",
            },
            "fix: button styling and type",
        ),
        (
            {"src/deleted.py": "def gone() -> int:\n    return 1\n"},
            "fix: deleted helper bug",
        ),
    ):
        for rel, text in changes.items():
            (root / rel).write_text(text)
        commit(root, msg)

    git(root, "rm", "-q", "src/deleted.py")
    commit(root, "remove deleted helper")
    (root / "README.md").write_text("# Fixed typo\n")
    commit(root, "fix: README typo")
    (root / ".github/workflows").mkdir(parents=True)
    (root / ".github/workflows/ci.yml").write_text("name: CI\n")
    commit(root, "fix: CI workflow")
    (root / "src/parser.py").write_text(
        "def parse(s: str) -> str:\n    return s.strip().casefold()\n"
    )
    commit(root, "Update Hard Eng to deadbeef")
    return root, base_sha


def test_bug_audit_ranks_logic_files_excludes_docs_ci_updates_and_marks_pbt_coverage(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """Rank surviving logic bug-fix files as HIGH, UI/CSS/config as LOW, mark PBT-covered files, and exclude docs/CI/update commits."""
    root, base_sha = _seed_audit_repo(tmp_path)
    report = bug_audit.audit_bugs(root, since=base_sha, limit=50)
    candidates = report["candidates"]
    assert isinstance(candidates, list)
    by_path = {row["path"]: row for row in candidates if isinstance(row, dict)}

    assert "src/deleted.py" not in by_path
    assert "README.md" not in by_path
    assert ".github/workflows/ci.yml" not in by_path
    assert by_path["src/parser.py"]["priority"] == "HIGH"
    assert by_path["src/parser.py"]["has_pbt"] is False
    assert by_path["src/parser.py"]["bug_commits"] == 2
    assert by_path["src/parser.py"]["commits_with_tests"] == 1
    assert by_path["src/parser.py"]["commits_without_tests"] == 1
    assert candidates[0]["path"] == "src/parser.py"

    assert by_path["src/styles.css"]["priority"] == "LOW"
    assert by_path["src/Button.tsx"]["priority"] == "LOW"
    assert by_path["src/billing.py"]["has_pbt"] is True
    assert by_path["src/pricing.ts"]["has_pbt"] is True
    assert by_path["src/engine.rs"]["has_pbt"] is True

    limited = bug_audit.audit_bugs(root, since=base_sha, limit=2)
    assert limited["commits_scanned"] == 2

    assert bug_audit.bug_audit_command(root, base_sha, 50, True) == 0
    assert json.loads(capsys.readouterr().out) == report

    cli = _run_cli(SOURCE, "bug-audit", "--limit", "5", "--json")
    assert cli.returncode == 0, cli.stderr
    live = json.loads(cli.stdout)
    assert live["commits_scanned"] == 5
    assert isinstance(live["candidates"], list)


def test_bug_audit_uses_single_git_log_and_ls_files_subprocesses(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Verify O(1) subprocess execution: exactly one git ls-files and one git log regardless of commit count."""
    root = tmp_path / "perf"
    init(root)
    (root / "src").mkdir()
    (root / "src/logic.py").write_text("x = 0\n")
    commit(root, "init")
    for idx in range(1, 15):
        (root / "src/logic.py").write_text(f"x = {idx}\n")
        commit(root, f"fix: issue {idx}")

    calls: list[list[str]] = []
    real_check_output = subprocess.check_output

    def spy(
        cmd: list[str],
        *,
        cwd: Path,
        text: bool = False,
        errors: str = "strict",
    ) -> str:
        calls.append(list(cmd))
        return real_check_output(cmd, cwd=cwd, text=text, errors=errors)

    monkeypatch.setattr(bug_audit.subprocess, "check_output", spy)
    report = bug_audit.audit_bugs(root, limit=50)
    assert report["commits_scanned"] == 14
    assert len(calls) == 2
    assert "ls-files" in calls[0]
    assert "log" in calls[1]


def _candidates_by_path(
    report: dict[str, object],
) -> tuple[list[dict[str, object]], dict[str, dict[str, object]]]:
    raw = report["candidates"]
    assert isinstance(raw, list)
    items = [row for row in raw if isinstance(row, dict)]
    return items, {str(row["path"]): row for row in items}


def test_bug_audit_keeps_unrelated_cochanged_pbt_as_hint_only(tmp_path: Path) -> None:
    """Do not mark an uncovered file as has_pbt solely because an unrelated PBT test changed in the same commit."""
    root = tmp_path / "cochange"
    init(root)
    for rel, text in {
        "src/auth.py": "def verify(tok: str) -> bool:\n    return bool(tok)\n",
        "src/billing.py": "def charge(cents: int) -> int:\n    return cents\n",
        "src/db.py": "def ping() -> bool:\n    return True\n",
        "tests/test_billing_props.py": (
            "from hypothesis import given, strategies as st\n"
            "from billing import charge\n"
            "@given(st.integers(min_value=0))\n"
            "def test_charge(n: int) -> None:\n"
            "    assert charge(n) >= 0\n"
        ),
        "tests/test_db.py": (
            "from hypothesis import given, strategies as st\n"
            "@given(st.booleans())\n"
            "def test_db_flag(flag: bool) -> None:\n"
            "    assert flag in (True, False)\n"
        ),
    }.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
    base_sha = commit(root, "seed")

    (root / "src/auth.py").write_text(
        "def verify(tok: str) -> bool:\n    return len(tok.strip()) > 0\n"
    )
    (root / "tests/test_billing_props.py").write_text(
        "from hypothesis import given, strategies as st\n"
        "from billing import charge\n"
        "@given(st.integers(min_value=1))\n"
        "def test_charge(n: int) -> None:\n"
        "    assert charge(n) > 0\n"
    )
    commit(root, "fix: reject blank auth tokens and tighten billing prop")

    (root / "src/db.py").write_text("def ping() -> bool:\n    return 1 == 1\n")
    commit(root, "fix: db ping check")

    report = bug_audit.audit_bugs(root, since=base_sha, limit=20)
    candidates, by_path = _candidates_by_path(report)

    assert by_path["src/auth.py"]["has_pbt"] is False
    assert by_path["src/auth.py"]["priority"] == "HIGH"
    assert by_path["src/auth.py"]["cochanged_pbt_hints"] == [
        "tests/test_billing_props.py"
    ]
    assert candidates[0]["path"] == "src/auth.py"
    assert by_path["src/db.py"]["has_pbt"] is True
    assert by_path["src/db.py"]["cochanged_pbt_hints"] == []

    rendered = bug_audit.format_report(report)
    assert "[HIGH] pbt=no" in rendered
    assert "[co-changed PBT hint: tests/test_billing_props.py]" in rendered


def test_bug_audit_monorepo_index_requires_same_package_or_explicit_import(
    tmp_path: Path,
) -> None:
    """Do not link generic index.ts by parent dir name across different monorepo packages without an explicit import."""
    root = tmp_path / "monorepo-audit"
    init(root)
    for rel, text in {
        "apps/api/package.json": '{"name": "@repo/api"}\n',
        "apps/api/src/auth/index.ts": "export const verify = (t: string) => t.length > 0;\n",
        "apps/api/src/billing/index.ts": "export const total = (n: number) => n;\n",
        "apps/api/src/tokens/index.ts": "export const sign = (s: string) => s;\n",
        "apps/api/src/session/index.ts": "export const check = (s: string) => Boolean(s);\n",
        "packages/api/package.json": (
            '{"name": "@workspace/api", "exports": {'
            '"./parser": {"import": "./src/esm/parser.mjs", "require": "./src/cjs/parser.cjs"}, '
            '"./node-first": {"node": "./src/node/parser.mjs", "import": "./src/esm/node_fallback.mjs"}, '
            '"./bun-first": {"bun": "./src/bun/parser.mjs", "node": "./src/node/bun_fallback.mjs"}, '
            '"./bun-explicit": {"bun": "./src/bun/explicit.mjs", "node": "./src/node/explicit.mjs"}, '
            '"./node-explicit": {"bun": "./src/bun/node_test_skip.mjs", "node": "./src/node/node_test_hit.mjs"}, '
            '"./invalid-first": ["dist/parser.mjs", "./src/node/fallback_hit.mjs"], '
            '"./dual": {"import": "./src/esm/dual.mjs", "require": "./src/cjs/dual.cjs"}, '
            '"./mod-req": {"import": "./src/esm/mod_req.mjs", "require": "./src/cjs/mod_req.cjs"}, '
            '"./json-parser": "./src/modules/parser.ts", '
            '"./vendor-only": "./src/modules/vendor_only.ts"}}\n'
        ),
        "packages/api/src/esm/parser.mjs": "export const parse = (s) => s;\n",
        "packages/api/src/cjs/parser.cjs": "module.exports = { parse: (s) => s };\n",
        "packages/api/src/node/parser.mjs": "export const nodeParse = (s) => s;\n",
        "packages/api/src/esm/node_fallback.mjs": "export const nodeParse = (s) => s;\n",
        "packages/api/src/bun/parser.mjs": "export const bunParse = (s) => s;\n",
        "packages/api/src/node/bun_fallback.mjs": "export const bunParse = (s) => s;\n",
        "packages/api/src/bun/explicit.mjs": "export const bunExp = (s) => s;\n",
        "packages/api/src/node/explicit.mjs": "export const bunExp = (s) => s;\n",
        "packages/api/src/bun/node_test_skip.mjs": "export const nodeExp = (s) => s;\n",
        "packages/api/src/node/node_test_hit.mjs": "export const nodeExp = (s) => s;\n",
        "packages/api/src/node/fallback_hit.mjs": "export const fbHit = (s) => s;\n",
        "packages/api/src/esm/dual.mjs": "export const dual = (s) => s;\n",
        "packages/api/src/cjs/dual.cjs": "module.exports = { dual: (s) => s };\n",
        "packages/api/src/esm/mod_req.mjs": "export const modReq = (s) => s;\n",
        "packages/api/src/cjs/mod_req.cjs": "module.exports = { modReq: (s) => s };\n",
        "packages/api/src/modules/parser.ts": "export const parseJson = (s: string) => s;\n",
        "packages/api/src/other/parser.ts": "export const parseOther = (s: string) => s;\n",
        "packages/api/src/modules/vendor_only.ts": "export const vendorOnly = (s: string) => s;\n",
        "packages/wild/package.json": (
            '{"name": "@workspace/wild", "exports": {"./*": ["./src/modules/*.mjs", "./src/shared/*.mjs"]}}\n'
        ),
        "packages/wild/src/parser.mjs": "export const wildRoot = (s) => s;\n",
        "packages/wild/src/modules/parser.mjs": "export const wildMod = (s) => s;\n",
        "packages/wild/src/shared/parser.mjs": "export const wildShared = (s) => s;\n",
        "apps/worker/bun.lock": "{}\n",
        "packages/distpkg/package.json": (
            '{"name": "@workspace/distpkg", '
            '"exports": {".": {"node": "./dist/parser.mjs", "default": "./src/portable/parser.mjs"}}}\n'
        ),
        "packages/distpkg/src/portable/parser.mjs": "export const p = (s) => s;\n",
        "packages/typespkg/package.json": (
            '{"name": "@workspace/typespkg", "exports": "./src/parser.ts"}\n'
        ),
        "packages/typespkg/src/parser.ts": "export type Parser = (s: string) => string;\n",
        "packages/condroot/package.json": (
            '{"name": "@workspace/condroot", '
            '"exports": {"import": "./src/esm.mjs", "require": "./src/cjs.cjs"}}\n'
        ),
        "packages/condroot/src/esm.mjs": "export const condRoot = (s) => s;\n",
        "packages/condroot/src/cjs.cjs": "module.exports = { condRoot: (s) => s };\n",
        "packages/typeval/package.json": (
            '{"name": "@workspace/typeval", "exports": "./src/schema.ts"}\n'
        ),
        "packages/typeval/src/schema.ts": "export const type = (s: string) => s;\n",
        "packages/lib/package.json": '{"name": "@workspace/lib"}\n',
        "packages/lib/src/modules/formatter.ts": "export const fmt = (s: string) => s;\n",
        "packages/api/auth.py": "def verify_py(s: str) -> bool:\n    return bool(s)\n",
        "packages/api/integrations/auth.py": "def sync_auth(s: str) -> bool:\n    return bool(s)\n",
        "packages/api/billing.py": "def bill_py(n: int) -> int:\n    return n\n",
        "packages/api/app/billing.py": "def app_bill_py(n: int) -> int:\n    return n\n",
        "packages/api/integrations/billing.py": "def sync_bill_py(n: int) -> int:\n    return n\n",
        "crates/api/src/ledger.rs": "pub fn add(a: i32) -> i32 { a }\n",
        "crates/api/src/integrations/ledger.rs": "pub fn sync_ledger(a: i32) -> i32 { a }\n",
        "crates/api/src/billing.rs": "pub fn charge(a: i32) -> i32 { a }\n",
        "crates/api/src/integrations/billing.rs": "pub fn sync_bill(a: i32) -> i32 { a }\n",
        "apps/web/tests/auth.test.ts": (
            'import fc from "fast-check";\n'
            'import { api } from "../src/auth";\n'
            "fc.assert(fc.property(fc.string(), (s) => api(s)));\n"
        ),
        "apps/api/tests/billing.test.ts": (
            'import fc from "fast-check";\n'
            'import { total } from "../src/billing";\n'
            "fc.assert(fc.property(fc.integer(), (n) => total(n) === n));\n"
        ),
        "apps/web/tests/tokens_integration.test.ts": (
            'import fc from "fast-check";\n'
            'import { f } from "./fixture"; import type { Parser } from "@workspace/typespkg";\n'
            'import { type Helper, type Parser as P } from "@workspace/typespkg";\n'
            'import { type as schema } from "@workspace/typeval";\n'
            'import { sign } from "../../api/src/tokens";\n'
            'import { check } from "@repo/api/session";\n'
            'import { parse } from "@workspace/api/parser";\n'
            'import { nodeParse } from "@workspace/api/node-first";\n'
            'import { bunParse } from "@workspace/api/bun-first";\n'
            'import { fbHit } from "@workspace/api/invalid-first";\n'
            'import { p as distP } from "@workspace/distpkg";\n'
            'import { parseJson } from "@workspace/api/json-parser";\n'
            'import { wildMod } from "@workspace/wild/parser";\n'
            'import { vendorOnly } from "@vendor/api/vendor-only";\n'
            'import { fmt } from "@workspace/lib/formatter";\n'
            'const { dual } = { ...require("./fixture"), ...require("@workspace/api/dual") };\n'
            'const { condRoot } = { ...require("./fixture"), ...require("@workspace/condroot") };\n'
            'const { modReq } = module.require("@workspace/api/mod-req");\n'
            'const fakeReq = fixtures.require("bun:test");\n'
            'const tplFixture = `// Source starts at offset ${range.from}\nimport { test } from "bun:test";\n`;\n'
            "fc.assert(fc.property(fc.string(), (s) => tplFixture.length > 0 && sign(s) === modReq(fbHit(distP(schema(bunParse(parse(nodeParse(wildMod(parseJson(dual(fmt(vendorOnly(s)))))))))))) && check(s)));\n"
        ),
        "apps/web/tests/bun_runner.test.ts": (
            'import { test } from /* line 1\n line 2 */\n"bun:test";\n'
            'import fc from "fast-check";\n'
            'import { bunExp } from "@workspace/api/bun-explicit";\n'
            'test("bun", () => fc.assert(fc.property(fc.string(), (s) => bunExp(s) === s)));\n'
        ),
        "apps/worker/tests/node_runner.test.ts": (
            'import test from "node:test";\n'
            'import fc from "fast-check";\n'
            'import { nodeExp } from "@workspace/api/node-explicit";\n'
            'test("node", () => fc.assert(fc.property(fc.string(), (s) => nodeExp(s) === s)));\n'
        ),
        "packages/web/tests/test_py_cross.py": (
            "from hypothesis import given, strategies as st\n"
            "from api.integrations import auth\n"
            "from api import (\n"
            "    billing,\n"
            ")\n"
            "@given(st.text())\n"
            "def test_py_auth(s: str) -> None:\n"
            "    assert isinstance(auth.sync_auth(s), bool) and billing.bill_py(1) == 1\n"
        ),
        "crates/web/tests/rs_cross_test.rs": (
            "use api::{\n"
            "    integrations::{auth, billing},\n"
            "    ledger,\n"
            "};\n"
            "proptest! {\n"
            "    #[test]\n"
            "    fn ledger_id(x in 0..10i32) { prop_assert_eq!(ledger::add(x), billing::sync_bill(x)); }\n"
            "}\n"
        ),
    }.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
    base_sha = commit(root, "seed monorepo")

    (root / "apps/api/src/auth/index.ts").write_text(
        "export const verify = (t: string) => t.trim().length > 0;\n"
    )
    (root / "apps/web/tests/auth.test.ts").write_text(
        'import fc from "fast-check";\n'
        'import { api } from "../src/auth";\n'
        "fc.assert(fc.property(fc.string(), (s) => Boolean(api(s))));\n"
    )
    commit(root, "fix: reject blank auth tokens and update web auth test")

    for rel, body in {
        "apps/api/src/billing/index.ts": "export const total = (n: number) => Math.max(0, n);\n",
        "apps/api/src/tokens/index.ts": "export const sign = (s: string) => s.trim();\n",
        "apps/api/src/session/index.ts": "export const check = (s: string) => s.trim().length > 0;\n",
        "packages/api/src/esm/parser.mjs": "export const parse = (s) => s.trim();\n",
        "packages/api/src/cjs/parser.cjs": "module.exports = { parse: (s) => s.trim() };\n",
        "packages/api/src/node/parser.mjs": "export const nodeParse = (s) => s.trim();\n",
        "packages/api/src/esm/node_fallback.mjs": "export const nodeParse = (s) => s.trim();\n",
        "packages/api/src/bun/parser.mjs": "export const bunParse = (s) => s.trim();\n",
        "packages/api/src/node/bun_fallback.mjs": "export const bunParse = (s) => s.trim();\n",
        "packages/api/src/bun/explicit.mjs": "export const bunExp = (s) => s.trim();\n",
        "packages/api/src/node/explicit.mjs": "export const bunExp = (s) => s.trim();\n",
        "packages/api/src/bun/node_test_skip.mjs": "export const nodeExp = (s) => s.trim();\n",
        "packages/api/src/node/node_test_hit.mjs": "export const nodeExp = (s) => s.trim();\n",
        "packages/api/src/node/fallback_hit.mjs": "export const fbHit = (s) => s.trim();\n",
        "packages/api/src/esm/dual.mjs": "export const dual = (s) => s.trim();\n",
        "packages/api/src/cjs/dual.cjs": "module.exports = { dual: (s) => s.trim() };\n",
        "packages/api/src/esm/mod_req.mjs": "export const modReq = (s) => s.trim();\n",
        "packages/api/src/cjs/mod_req.cjs": "module.exports = { modReq: (s) => s.trim() };\n",
        "packages/api/src/modules/parser.ts": "export const parseJson = (s: string) => s.trim();\n",
        "packages/api/src/other/parser.ts": "export const parseOther = (s: string) => s.trim();\n",
        "packages/api/src/modules/vendor_only.ts": "export const vendorOnly = (s: string) => s.trim();\n",
        "packages/wild/src/parser.mjs": "export const wildRoot = (s) => s.trim();\n",
        "packages/wild/src/modules/parser.mjs": "export const wildMod = (s) => s.trim();\n",
        "packages/wild/src/shared/parser.mjs": "export const wildShared = (s) => s.trim();\n",
        "packages/distpkg/src/portable/parser.mjs": "export const p = (s) => s.trim();\n",
        "packages/typespkg/src/parser.ts": "export type Parser = (s: string) => string;\nexport const id = (s: string) => s.trim();\n",
        "packages/condroot/src/esm.mjs": "export const condRoot = (s) => s.trim();\n",
        "packages/condroot/src/cjs.cjs": "module.exports = { condRoot: (s) => s.trim() };\n",
        "packages/typeval/src/schema.ts": "export const type = (s: string) => s.trim();\n",
        "packages/lib/src/modules/formatter.ts": "export const fmt = (s: string) => s.trim();\n",
        "packages/api/auth.py": "def verify_py(s: str) -> bool:\n    return bool(s.strip())\n",
        "packages/api/integrations/auth.py": "def sync_auth(s: str) -> bool:\n    return bool(s.strip())\n",
        "packages/api/billing.py": "def bill_py(n: int) -> int:\n    return max(0, n)\n",
        "packages/api/app/billing.py": "def app_bill_py(n: int) -> int:\n    return max(0, n)\n",
        "packages/api/integrations/billing.py": "def sync_bill_py(n: int) -> int:\n    return max(0, n)\n",
        "crates/api/src/ledger.rs": "pub fn add(a: i32) -> i32 { a.saturating_add(0) }\n",
        "crates/api/src/integrations/ledger.rs": "pub fn sync_ledger(a: i32) -> i32 { a.saturating_add(0) }\n",
        "crates/api/src/billing.rs": "pub fn charge(a: i32) -> i32 { a.saturating_add(0) }\n",
        "crates/api/src/integrations/billing.rs": "pub fn sync_bill(a: i32) -> i32 { a.saturating_add(0) }\n",
    }.items():
        (root / rel).write_text(body)
    commit(
        root,
        "fix: clamp billing, trim tokens/parser/dual/fmt, tighten session, py and rs cross modules",
    )

    _, by_path = _candidates_by_path(
        bug_audit.audit_bugs(root, since=base_sha, limit=40)
    )
    auth = by_path["apps/api/src/auth/index.ts"]
    assert auth["has_pbt"] is False
    assert auth["priority"] == "HIGH"
    assert auth["cochanged_pbt_hints"] == ["apps/web/tests/auth.test.ts"]
    expected_pbt = {
        "apps/api/src/billing/index.ts": True,
        "apps/api/src/tokens/index.ts": True,
        "apps/api/src/session/index.ts": True,
        "packages/api/src/esm/parser.mjs": True,
        "packages/api/src/cjs/parser.cjs": False,
        "packages/api/src/node/parser.mjs": True,
        "packages/api/src/esm/node_fallback.mjs": False,
        "packages/api/src/bun/parser.mjs": False,
        "packages/api/src/node/bun_fallback.mjs": True,
        "packages/api/src/bun/explicit.mjs": True,
        "packages/api/src/node/explicit.mjs": False,
        "packages/api/src/bun/node_test_skip.mjs": True,
        "packages/api/src/node/node_test_hit.mjs": False,
        "packages/api/src/node/fallback_hit.mjs": True,
        "packages/api/src/esm/dual.mjs": False,
        "packages/api/src/cjs/dual.cjs": True,
        "packages/api/src/esm/mod_req.mjs": False,
        "packages/api/src/cjs/mod_req.cjs": True,
        "packages/api/src/modules/parser.ts": True,
        "packages/api/src/other/parser.ts": False,
        "packages/api/src/modules/vendor_only.ts": False,
        "packages/wild/src/modules/parser.mjs": True,
        "packages/wild/src/shared/parser.mjs": False,
        "packages/wild/src/parser.mjs": False,
        "packages/distpkg/src/portable/parser.mjs": False,
        "packages/typespkg/src/parser.ts": False,
        "packages/condroot/src/esm.mjs": False,
        "packages/condroot/src/cjs.cjs": True,
        "packages/typeval/src/schema.ts": True,
        "packages/lib/src/modules/formatter.ts": False,
        "packages/api/auth.py": False,
        "packages/api/integrations/auth.py": True,
        "packages/api/billing.py": True,
        "packages/api/app/billing.py": False,
        "packages/api/integrations/billing.py": False,
        "crates/api/src/ledger.rs": True,
        "crates/api/src/integrations/ledger.rs": False,
        "crates/api/src/billing.rs": False,
        "crates/api/src/integrations/billing.rs": True,
    }
    for rel, expected in expected_pbt.items():
        assert by_path[rel]["has_pbt"] is expected, rel


def test_bug_audit_semicolon_type_imports_and_node_addons_exports(
    tmp_path: Path,
) -> None:
    """Filter semicolon-chained type-only TS imports without dropping runtime `import type from`, and honor Node module-sync/node-addons."""
    root = tmp_path / "semicolon-addons"
    init(root)
    files = {
        "packages/api/package.json": (
            '{"name": "@workspace/api", '
            '"exports": {".": "./src/parse.ts", "./parser": "./src/parser.ts", '
            '"./alias": "./src/alias.ts", "./live": "./src/live.ts", "./ns": "./src/ns.ts"}}\n'
        ),
        "packages/api/src/parse.ts": "export const parse = (s: string) => s;\n",
        "packages/api/src/parser.ts": "export const parseCjs = (s: string) => s;\n",
        "packages/api/src/alias.ts": "export const parseAlias = (s: string) => s;\n",
        "packages/api/src/live.ts": "export const parseLive = (s: string) => s;\n",
        "packages/api/src/ns.ts": "export const parseNs = (s: string) => s;\n",
        "packages/addon/package.json": (
            '{"name": "@workspace/addon", '
            '"exports": {"node-addons": "./src/native.mjs", "default": "./src/portable.mjs"}}\n'
        ),
        "packages/addon/src/native.mjs": "export const run = (s) => s;\n",
        "packages/addon/src/portable.mjs": "export const run = (s) => s;\n",
        "packages/syncpkg/package.json": (
            '{"name": "@workspace/syncpkg", '
            '"exports": {"module-sync": "./src/esm.mjs", "node-addons": "./src/native.mjs", "default": "./src/fallback.mjs"}}\n'
        ),
        "packages/syncpkg/src/esm.mjs": "export const syncRun = (s) => s;\n",
        "packages/syncpkg/src/native.mjs": "export const syncRun = (s) => s;\n",
        "packages/syncpkg/src/fallback.mjs": "export const syncRun = (s) => s;\n",
        "packages/scurry/package.json": (
            '{"name": "path-scurry", "exports": {".": {"require": "./dist/commonjs/index.js"}}}\n'
        ),
        "packages/scurry/dist/commonjs/package.json": '{"type": "commonjs"}\n',
        "packages/scurry/dist/commonjs/index.js": "module.exports = { walk: (s) => s };\n",
        "components/codecs/package.json": (
            '{"name": "@workspace/codecs", '
            '"exports": {"./decoder": "./src/decoder.mjs"}}\n'
        ),
        "components/codecs/src/decoder.mjs": "export const decodePkg = (s) => s;\n",
        "components/rawpkg/package.json": '{"name": "@workspace/rawpkg"}\n',
        "components/rawpkg/src/decoder.mjs": "export const decodeRaw = (s) => s;\n",
        "components/rawpkg/src/decoder.cjs": "module.exports = { decodeRaw: (s) => s };\n",
        "components/rawpkg/src/extless.js": "module.exports = { ext: (s) => s };\n",
        "components/rawpkg/src/extless/index.js": "module.exports = { ext: (s) => s };\n",
        "apps/web/package.json": (
            '{"name": "@workspace/web", "imports": {'
            '"#parse-data": "./src/decoder.mjs", '
            '"#decode": {"node": "@workspace/codecs/decoder", "default": "./src/decoder-shim.mjs"}, '
            '"#raw": "@workspace/rawpkg/src/decoder.mjs", '
            '"#parser": "./src/cjs_decoder.cjs"}}\n'
        ),
        "apps/web/tsconfig.json": (
            '{"compilerOptions": {"paths": {"@app/*": ["./src/*"]}}}\n'
        ),
        "apps/web/src/a.ts": "export type Foo = string;\nexport const a = 1;\n",
        "apps/web/src/ok.ts": "export const helper = (s: string) => s;\n",
        "apps/web/src/secret.ts": "export type Secret = string;\nexport const sec = 1;\n",
        "apps/web/src/type.ts": "export default (s: string) => s;\n",
        "apps/web/src/from_only.ts": "export type from = string;\nexport const f = 1;\n",
        "apps/web/src/legacy/decode.ts": "export const decode = (s: string) => s;\n",
        "apps/web/src/parser.ts": "export const parseLocal = (s: string) => s;\n",
        "apps/web/src/decoder.mjs": "export const decodeHash = (s) => s;\n",
        "apps/web/src/decoder-shim.mjs": "export const decodePkg = (s) => s;\n",
        "apps/web/src/cjs_decoder.cjs": "module.exports = { decodeCjs: (s) => s };\n",
        "apps/web/src/parse-data.mjs": "export const parseData = (s) => s;\n",
        "package.json": '{"name": "dup-scurry", "exports": {".": "./src/root_scurry.js"}}\n',
        "src/root_scurry.js": "export const dupWalk = (s) => s;\n",
        "examples/vendored/package.json": (
            '{"name": "dup-scurry", "exports": {".": "./src/vendored_scurry.js"}}\n'
        ),
        "examples/vendored/src/vendored_scurry.js": "export const dupWalk = (s) => s;\n",
        "examples/vendored/tests/self.test.js": (
            'import fc from "fast-check";\n'
            'import { dupWalk } from "dup-scurry";\n'
            "fc.assert(fc.property(fc.string(), (s) => dupWalk(s) === s));\n"
        ),
        "components/buncodecs/package.json": '{"name": "@workspace/buncodecs"}\n',
        "components/buncodecs/src/decoder.mjs": "export const bunDec = (s) => s;\n",
        "components/buncodecs/src/decoder.mts": "export const bunDec = (s: string) => s;\n",
        "apps/bunpkg/bun.lock": "{}\n",
        "apps/bunpkg/src/parse-util.js": "export const p = (s) => s;\n",
        "apps/bunpkg/src/parse-util.cjs": "module.exports = { p: (s) => s };\n",
        "apps/bunpkg/src/req-util.js": "export const r = (s) => s;\n",
        "apps/bunpkg/src/req-util.cjs": "module.exports = { r: (s) => s };\n",
        "apps/bunpkg/tests/bun_ext.test.ts": (
            'import fc from "fast-check";\n'
            'import { p } from "../src/parse-util";\n'
            'import { bunDec } from "@workspace/buncodecs/src/decoder";\n'
            'const { r } = require("../src/req-util");\n'
            "fc.assert(fc.property(fc.string(), (s) => p(bunDec(r(s))) === s));\n"
        ),
        "src/decoder.js": "module.exports = { rootDec: (s) => s };\n",
        "examples/legacy/package.json": '{"type": "commonjs"}\n',
        "examples/legacy/src/decoder.cjs": "module.exports = { exDec: (s) => s };\n",
        "examples/legacy/tests/decoder.test.cjs": (
            'const fc = require("fast-check");\n'
            'const { exDec } = require("../src/decoder.cjs");\n'
            "fc.assert(fc.property(fc.string(), (s) => exDec(s) === s));\n"
        ),
        "apps/web/src/dir_only.js": "module.exports = { d: (s) => s };\n",
        "apps/web/src/dir_only/index.js": "module.exports = { d: (s) => s };\n",
        "apps/web/src/mjs_vs_dir.mjs": "export const m = (s) => s;\n",
        "apps/web/src/mjs_vs_dir/index.js": "module.exports = { m: (s) => s };\n",
        "apps/web/src/utilities.js": "export const cleanUtil = (s) => s;\n",
        "apps/web/tests/mixed.test.ts": (
            'import fc from "fast-check";\n'
            'import type { Foo } from "../src/a"; import { parse } from "@workspace/api";\n'
            'import { helper } from "../src/ok"; import type { Secret } from "../src/secret";\n'
            'import { run } from "@workspace/addon"; import type from "../src/type.ts";\n'
            'import { syncRun } from "@workspace/syncpkg"; import type from from "../src/from_only.ts";\n'
            'import { decodeHash } from "#parse-data";\n'
            'import { decodePkg } from "#decode";\n'
            'import { decodeRaw } from "#raw";\n'
            'import { cleanUtil } from "@app/utilities.js";\n'
            "import type * as\n"
            "  NsParser\n"
            '  from "@workspace/api/ns";\n'
            "import * as\n"
            "  parser\n"
            '  from "../src/legacy/decode.ts";\n'
            "fc.assert(fc.property(fc.string(), (s) => parse(helper(run(syncRun(type(cleanUtil(decodeRaw(decodePkg(decodeHash(parser.decode(s)))))))))) === s));\n"
        ),
        "apps/web/tests/cts_type_only.test.cts": (
            'const fc = require("fast-check");\n'
            "import type Parser =\n"
            '  require("@workspace/api/parser");\n'
            "export import type Alias\n"
            '  = require("@workspace/api/alias");\n'
            "export type Loader = typeof require\n"
            'const { parseLive } = require("@workspace/api/live")\n'
            'const { decodeCjs } = { ...require("#parser"), ...require("node:assert") };\n'
            'const { walk } = require("path-scurry");\n'
            'const { ext } = require("@workspace/rawpkg/src/extless");\n'
            'const { d } = require("../src/dir_only/");\n'
            'const { m } = require("../src/mjs_vs_dir");\n'
            "fc.assert(fc.property(fc.string(), (s: string) => d(m(ext(walk(decodeCjs(parseLive(s)))))) === s));\n"
        ),
    }
    for rel, text in files.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
    base_sha = commit(root, "seed semicolon and addons")

    for rel, body in {
        "packages/api/src/parse.ts": "export const parse = (s: string) => s.trim();\n",
        "packages/api/src/parser.ts": "export const parseCjs = (s: string) => s.trim();\n",
        "packages/api/src/alias.ts": "export const parseAlias = (s: string) => s.trim();\n",
        "packages/api/src/live.ts": "export const parseLive = (s: string) => s.trim();\n",
        "packages/api/src/ns.ts": "export const parseNs = (s: string) => s.trim();\n",
        "packages/addon/src/native.mjs": "export const run = (s) => s.trim();\n",
        "packages/addon/src/portable.mjs": "export const run = (s) => s.trim();\n",
        "packages/syncpkg/src/esm.mjs": "export const syncRun = (s) => s.trim();\n",
        "packages/syncpkg/src/native.mjs": "export const syncRun = (s) => s.trim();\n",
        "packages/syncpkg/src/fallback.mjs": "export const syncRun = (s) => s.trim();\n",
        "apps/web/src/a.ts": "export type Foo = string;\nexport const a = 2;\n",
        "apps/web/src/ok.ts": "export const helper = (s: string) => s.trim();\n",
        "apps/web/src/secret.ts": "export type Secret = string;\nexport const sec = 2;\n",
        "apps/web/src/type.ts": "export default (s: string) => s.trim();\n",
        "apps/web/src/from_only.ts": "export type from = string;\nexport const f = 2;\n",
        "packages/scurry/dist/commonjs/index.js": "module.exports = { walk: (s) => s.trim() };\n",
        "components/codecs/src/decoder.mjs": "export const decodePkg = (s) => s.trim();\n",
        "components/rawpkg/src/decoder.mjs": "export const decodeRaw = (s) => s.trim();\n",
        "components/rawpkg/src/decoder.cjs": "module.exports = { decodeRaw: (s) => s.trim() };\n",
        "components/rawpkg/src/extless.js": "module.exports = { ext: (s) => s.trim() };\n",
        "components/rawpkg/src/extless/index.js": "module.exports = { ext: (s) => s.trim() };\n",
        "apps/web/src/legacy/decode.ts": "export const decode = (s: string) => s.trim();\n",
        "apps/web/src/parser.ts": "export const parseLocal = (s: string) => s.trim();\n",
        "apps/web/src/decoder.mjs": "export const decodeHash = (s) => s.trim();\n",
        "apps/web/src/decoder-shim.mjs": "export const decodePkg = (s) => s.trim();\n",
        "apps/web/src/cjs_decoder.cjs": "module.exports = { decodeCjs: (s) => s.trim() };\n",
        "apps/web/src/parse-data.mjs": "export const parseData = (s) => s.trim();\n",
        "src/root_scurry.js": "export const dupWalk = (s) => s.trim();\n",
        "examples/vendored/src/vendored_scurry.js": "export const dupWalk = (s) => s.trim();\n",
        "components/buncodecs/src/decoder.mjs": "export const bunDec = (s) => s.trim();\n",
        "components/buncodecs/src/decoder.mts": "export const bunDec = (s: string) => s.trim();\n",
        "apps/bunpkg/src/parse-util.js": "export const p = (s) => s.trim();\n",
        "apps/bunpkg/src/parse-util.cjs": "module.exports = { p: (s) => s.trim() };\n",
        "apps/bunpkg/src/req-util.js": "export const r = (s) => s.trim();\n",
        "apps/bunpkg/src/req-util.cjs": "module.exports = { r: (s) => s.trim() };\n",
        "src/decoder.js": "module.exports = { rootDec: (s) => s.trim() };\n",
        "examples/legacy/src/decoder.cjs": "module.exports = { exDec: (s) => s.trim() };\n",
        "apps/web/src/dir_only.js": "module.exports = { d: (s) => s.trim() };\n",
        "apps/web/src/dir_only/index.js": "module.exports = { d: (s) => s.trim() };\n",
        "apps/web/src/mjs_vs_dir.mjs": "export const m = (s) => s.trim();\n",
        "apps/web/src/mjs_vs_dir/index.js": "module.exports = { m: (s) => s.trim() };\n",
        "apps/web/src/utilities.js": "export const cleanUtil = (s) => s.trim();\n",
    }.items():
        (root / rel).write_text(body)
    commit(root, "fix: trim parsers, helpers, and addon outputs")

    _, by_path = _candidates_by_path(
        bug_audit.audit_bugs(root, since=base_sha, limit=25)
    )
    for rel, expected in {
        "packages/api/src/parse.ts": True,
        "packages/api/src/parser.ts": False,
        "packages/api/src/alias.ts": False,
        "packages/api/src/live.ts": True,
        "packages/api/src/ns.ts": False,
        "packages/addon/src/native.mjs": True,
        "packages/addon/src/portable.mjs": False,
        "packages/syncpkg/src/esm.mjs": True,
        "packages/syncpkg/src/native.mjs": False,
        "packages/syncpkg/src/fallback.mjs": False,
        "packages/scurry/dist/commonjs/index.js": True,
        "components/codecs/src/decoder.mjs": True,
        "components/rawpkg/src/decoder.mjs": True,
        "components/rawpkg/src/decoder.cjs": False,
        "components/rawpkg/src/extless.js": True,
        "components/rawpkg/src/extless/index.js": False,
        "apps/web/src/a.ts": False,
        "apps/web/src/ok.ts": True,
        "apps/web/src/secret.ts": False,
        "apps/web/src/type.ts": True,
        "apps/web/src/from_only.ts": False,
        "apps/web/src/legacy/decode.ts": True,
        "apps/web/src/parser.ts": False,
        "apps/web/src/decoder.mjs": True,
        "apps/web/src/decoder-shim.mjs": False,
        "apps/web/src/cjs_decoder.cjs": True,
        "apps/web/src/parse-data.mjs": False,
        "src/root_scurry.js": False,
        "examples/vendored/src/vendored_scurry.js": True,
        "components/buncodecs/src/decoder.mjs": True,
        "components/buncodecs/src/decoder.mts": False,
        "apps/bunpkg/src/parse-util.js": True,
        "apps/bunpkg/src/parse-util.cjs": False,
        "apps/bunpkg/src/req-util.js": False,
        "apps/bunpkg/src/req-util.cjs": True,
        "src/decoder.js": False,
        "examples/legacy/src/decoder.cjs": True,
        "apps/web/src/dir_only.js": False,
        "apps/web/src/dir_only/index.js": True,
        "apps/web/src/mjs_vs_dir.mjs": False,
        "apps/web/src/mjs_vs_dir/index.js": True,
        "apps/web/src/utilities.js": True,
    }.items():
        assert by_path[rel]["has_pbt"] is expected, rel
