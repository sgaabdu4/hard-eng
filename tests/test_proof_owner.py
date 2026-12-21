"""CI proofs use the same test, gate and runner as the suite."""

import shutil
from collections.abc import Iterator
from pathlib import Path

import bun_reach
import gate_schedule
import pytest
import regression_commands
import test_regression_owed as owed
from conftest import commit
from plan_order import RegressionCandidate
from test_plan_order import write
from test_regression_owed import (
    PROVED,
    TEST,
    Owe,
    _bare,
    _ci_check,
    _configure,
    _expect,
    _one,
)
from test_regression_red import _python_group, _setup_calc_fix


@pytest.mark.parametrize(
    "node",
    ["test_tax", "test_tax[low]", "TestTax::test_tax[low]", "test_rate"],
)
def test_pytest_selector(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    node: str,
) -> None:
    base, _ = _setup_calc_fix(
        repository,
        "import pytest\nfrom src.calc import total\n"
        "class TestTax:\n"
        "    @pytest.mark.parametrize('x', [1, 2], ids=['low', 'high'])\n"
        "    def test_tax(self, x):\n"
        "        assert total(x) == 2 * x\n"
        + ("        assert x == 1\n" if "[low]" in node else "")
        + "def test_rate():\n    assert total(1) == 2\n",
        "def total(x: int) -> int:\n    return x * 2\n",
        f"- [ ] Regression: total skips tax; `src/calc.py` → `{TEST}::{node}`",
    )
    code, out = _ci_check(repository, base, [_python_group()], monkeypatch, capsys)
    assert (code, out[0]) == (0, PROVED)


fix = owed.fix


@pytest.fixture
def ci(owe: Owe) -> Iterator[Owe]:
    gate_schedule.CI_LEAVES.set()
    try:
        yield owe
    finally:
        gate_schedule.CI_LEAVES.clear()


owe = owed.owe


@pytest.mark.parametrize("folder", ["integration", "unit"])
def test_bun_gate_by_folder(
    repository: Path, ci: Owe, monkeypatch: pytest.MonkeyPatch, folder: str
) -> None:
    bun = shutil.which("bun")
    assert bun
    monkeypatch.setattr(bun_reach, "pinned_bun", lambda: ("pin", Path(bun).parent))
    group = _one("javascript", ["bun", "test"])[0]
    group["path"] = "web"
    group["checks"] = []
    for name in ["unit", "integration"]:
        preload = f"./{name}.ts"
        write(repository, f"web/{name}.ts", f'process.env.SUITE = "{name}";\n')
        command = ["bun", "test", "--preload", preload, f"tests/{name}"]
        gate = _one("javascript", command)[0]["checks"][0]
        gate["name"] = name
        group["checks"].append(gate)
    _configure(repository, [group])
    path = f"web/tests/{folder}/tax.test.ts"
    write(repository, "web/calc.ts", "export const tax = 1;\n")
    write(
        repository,
        path,
        'import { test, expect } from "bun:test";\n'
        'import { tax } from "../../calc";\n'
        f'if (process.env.SUITE !== "{folder}") throw Error("wrong suite");\n'
        'test("tax", () => expect(tax).toBe(2));\n',
    )
    commit(repository, "test tax")
    write(repository, "web/calc.ts", "export const tax = 2;\n")
    sha = commit(repository, "fix tax")
    cand = RegressionCandidate(path, "tax", "tax", frozenset({"web/calc.ts"}), sha)
    starts: list[list[str]] = []
    assert ci(_bare(), [cand], watch=starts) == [PROVED]
    runs = [cmd for cmd in starts if "--preload" in cmd]
    assert [cmd[cmd.index("--preload") + 1] for cmd in runs] == [f"./{folder}.ts"] * 2


@pytest.mark.parametrize("package", [".", "edge"])
def test_deno_package(repository: Path, ci: Owe, fix: str, package: str) -> None:
    groups = _one("deno", ["deno", "test"])
    groups[0]["path"] = package
    if package != ".":
        groups = [*_one("javascript", ["bun", "test"]), *groups]
        for group in groups:
            group["depends_on"] = []
    _configure(repository, groups)
    path = (Path(package) / "tests/tax_test.ts").as_posix()
    write(repository, path, 'Deno.test("tax", () => {});\n')
    cand = RegressionCandidate(path, "tax", "tax", frozenset({"calc.ts"}), fix)
    starts: list[list[str]] = []
    reason = f"Hard Eng has no run before the fix for deno tests of {package}/tests"
    assert ci(_bare(), [cand], watch=starts) == _expect(reason, f"{path}::tax")
    assert starts == []


@pytest.mark.parametrize("head,offline", [(True, False), (True, True), (False, False)])
def test_uv_rights(repository: Path, head: bool, offline: bool) -> None:
    tools = ["pytest", "pytest-cov", "pytest-xdist"]
    prefix = ["uv", "run", *(["--offline"] if offline else [])]
    for tool in tools:
        prefix.extend(["--with", tool, "--upgrade-package", tool])
    group = _python_group(cmd=[*prefix, "pytest", "-n", "auto"])
    tree = repository if head else repository.parent / "tree"
    tree.mkdir(exist_ok=True)
    built = regression_commands.build_run(
        repository,
        tree,
        group,
        group["checks"][0],
        TEST,
        "test_tax",
        "test_tax",
        scratch=repository.parent if head else None,
    )
    assert built is not None
    cmd = built[0]
    if head:
        assert cmd[: len(prefix)] == prefix
    else:
        assert "--offline" in cmd and "--no-sync" in cmd
        assert "--upgrade-package" not in cmd
    assert [cmd[i + 1] for i, word in enumerate(cmd) if word == "--with"] == tools
