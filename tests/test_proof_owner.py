"""CI proofs use the same test, gate and runner as the suite."""

import os
import shutil
import subprocess
import sys
import time
import venv
from collections.abc import Iterator
from pathlib import Path
from unittest.mock import Mock

import bun_reach
import gate_schedule
import pytest
import regression_commands
import regression_red
import regression_reports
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

import proof_owner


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


def test_python_package(repository: Path, ci: Owe) -> None:
    groups = [
        *_one("deno", ["deno", "test"]),
        _python_group("api", cmd=[sys.executable, "-m", "pytest", "tests/unit"]),
    ]
    for group in groups:
        group["depends_on"] = []
    _configure(repository, groups)
    path = "api/tests/integration/test_tax.py"
    write(repository, path, "from calc import tax\ndef test_tax(): assert tax == 2\n")
    write(repository, "api/calc.py", "tax = 1\n")
    commit(repository, "test tax")
    write(repository, "api/calc.py", "tax = 2\n")
    cand = RegressionCandidate(
        path,
        "test_tax",
        "test_tax",
        frozenset({"api/calc.py"}),
        commit(repository, "fix"),
    )
    assert ci(_bare(), [cand]) == [PROVED]


@pytest.mark.parametrize("path", ["api/tests/test_tax.py", "api/tests/tax.unknown"])
def test_no_ci_owner(repository: Path, ci: Owe, fix: str, path: str) -> None:
    groups = [*_one("deno", ["deno", "test"]), *_one("javascript", ["bun", "test"])]
    for group in groups:
        group["depends_on"] = []
    _configure(repository, groups)
    cand = RegressionCandidate(path, "tax", "tax", frozenset({"calc"}), fix)
    assert ci(_bare(), [cand], fails=True) == [
        f"FAIL `{path}::tax`: no tests gate of this check runs tests at its path in its language.",
        owed.FAILED,
    ]


@pytest.mark.parametrize(
    "mode", ["variable", "absent", "old", "other", "fresh", "both"]
)
def test_bun_gate_by_report(
    repository: Path, ci: Owe, monkeypatch: pytest.MonkeyPatch, mode: str
) -> None:
    folder = "integration"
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
        gate["report"] = {"type": "lcov-tests", "tests": f"{name}.xml"}
        group["checks"].append(gate)
    if mode == "variable":
        group["checks"] = group["checks"][1:]
        group["checks"][0]["command"] = [
            "sh",
            "-c",
            'export SUITE=tests/integration; bun test --preload ./integration.ts "$SUITE"',
        ]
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
    since = time.time()
    if mode not in {"variable", "absent"}:
        xml = '<testsuite file="tests/integration/tax.test.ts"><testcase name="another"/></testsuite>'
        if mode == "other":
            xml = xml.replace("integration", "unit")
        write(repository, "web/integration.xml", xml)
        if mode == "both":
            write(repository, "web/unit.xml", xml)
        if mode == "old":
            os.utime(repository / "web/integration.xml", (since - 60, since - 60))
    out = ci(_bare(), [cand], watch=starts, since=since)
    if mode not in {"fresh", "variable"}:
        assert out == _expect(
            "no single report from this check identifies its tests gate among web/unit, web/integration",
            f"{path}::tax",
        )
        assert starts == []
        return
    assert out == [PROVED]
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


def _launch_case(
    repository: Path, monkeypatch: pytest.MonkeyPatch, case: str, before: bool
) -> RegressionCandidate:
    if case in {"shell", "setup", "exit"}:
        store = repository.parent / "store"
        store.mkdir()
        monkeypatch.setattr(bun_reach, "pinned_bun", lambda: ("pin", store))
        if case == "exit":
            runner = store / "bun"
            runner.write_text("#!/bin/sh\nexit 127\n")
            runner.chmod(0o755)
        prefix = "missing-setup" if case == "setup" else "mkdir -p coverage"
        groups = _one("javascript", ["sh", "-c", f"{prefix} && bun test"])
        path, name = "tests/tax.test.ts", "tax"
        write(repository, path, 'test("tax", () => {});\n')
    else:
        if case in {"guard", "assignment"}:
            binaries = repository.parent / "env/bin"
            venv.EnvBuilder().create(binaries.parent)
            for tool in ("mkdir", "git", "sh"):
                resolved = shutil.which(tool)
                assert resolved
                (binaries / tool).symlink_to(resolved)
            monkeypatch.setenv("PATH", str(binaries))
        if case == "uv":
            write(
                repository,
                "pyproject.toml",
                '[project]\nname="tax"\nversion="1"\nrequires-python=">=3.11"\n',
            )
            monkeypatch.setenv("UV_OFFLINE", "1")
            monkeypatch.delenv("VIRTUAL_ENV", raising=False)
        commands = {
            "guard": ["sh", "-c", "mkdir -p coverage && pytest tests"],
            "assignment": ["sh", "-c", 'PYTHONPATH="$PWD/src" python -m pytest'],
            "uv": ["uv", "run", "python", "-m", "pytest"],
            "outer": ["absent-python", "-m", "pytest"],
            "module": [sys.executable, "-I", "-S", "-m", "pytest"],
            "other": [sys.executable, "-m", "missing_module", "pytest"],
            "unknown": [sys.executable, "-m", "unittest"],
        }
        groups = [_python_group(cmd=commands[case])]
        path, name = TEST, "test_tax"
        write(repository, path, "def test_tax():\n    assert False\n")

    def passing_head(*_args: object) -> str:
        return name

    if before:
        monkeypatch.setattr(proof_owner, "_head_node", passing_head)
    _configure(repository, groups)
    commit(repository, "test tax")
    write(repository, "calc", "fixed\n")
    return RegressionCandidate(
        path, name, name, frozenset({"calc"}), commit(repository, "fix")
    )


@pytest.mark.parametrize(
    "case",
    ["outer", "module", "shell", "guard", "assignment", "uv", "setup", "other", "exit"],
)
@pytest.mark.parametrize("before", [False, True])
def test_missing_runner(
    repository: Path, ci: Owe, monkeypatch: pytest.MonkeyPatch, case: str, before: bool
) -> None:
    cand = _launch_case(repository, monkeypatch, case, before)
    out = ci(_bare(), [cand])
    stage = "on the pre-fix tree" if before else "at the head"
    status = {
        "outer": "no exit code",
        "module": "exit 1",
        "shell": "exit 127",
        "guard": "exit 127",
        "assignment": "exit 1",
        "uv": "exit 1",
        "setup": "exit 127",
        "other": "exit 1",
        "exit": "exit 127",
    }[case]
    prefix = f"its tests gate ./tests gave no result {stage} ({status}): "
    name = f"{cand.path}::{cand.node}"
    detail = (
        out[0]
        .removeprefix(f"Hard Eng: regression proof owed: {prefix}")
        .removesuffix(f": `{name}`.")
    )
    assert out == _expect(prefix + detail, name)
    if case in {"module", "assignment", "uv"}:
        assert detail.endswith("No module named pytest")
    elif case == "exit":
        assert detail == "no output"
    elif case == "outer":
        assert detail == "[Errno 2] No such file or directory: 'absent-python'"
    else:
        assert {
            "shell": "bun",
            "guard": "pytest",
            "setup": "missing-setup",
            "other": "missing_module",
        }[case] in detail


def test_pre_fix_without_report(repository: Path, ci: Owe) -> None:
    groups = [_python_group()]
    _configure(repository, groups)
    write(repository, "calc.py", "import os\nos._exit(9)\n")
    write(repository, TEST, "from calc import tax\ndef test_tax(): assert tax == 2\n")
    commit(repository, "test")
    write(repository, "calc.py", "tax = 2\n")
    cand = owed._cand(commit(repository, "fix"), files="calc.py")
    assert ci(_bare(), [cand]) == _expect(
        "its tests gate ./tests gave no result on the pre-fix tree (exit 9): no output",
        owed.TAX,
    )


def test_syntax_error(repository: Path, ci: Owe, fix: str) -> None:
    _configure(repository, [_python_group()])
    write(repository, TEST, "def test_tax(:\n")
    assert ci(_bare(), [owed._cand(fix)], fails=True) == [
        f"FAIL `{owed.TAX}` fails at the head, so it cannot prove the fix; make it pass at the head first.",
        owed.FAILED,
    ]


@pytest.mark.parametrize("before", [False, True])
@pytest.mark.parametrize(
    "body",
    [
        "<testcase name='other'><failure/></testcase>",
        "<testcase name='other'/>",
        "<testcase name='test_tax'><error/></testcase>",
    ],
)
def test_wrong_result(
    repository: Path, ci: Owe, monkeypatch: pytest.MonkeyPatch, before: bool, body: str
) -> None:
    cand = _launch_case(repository, monkeypatch, "module", before)
    program = repository.parent / "runner"
    program.write_text(
        "#!/bin/sh\n"
        'for word in "$@"; do case $word in --junitxml=*) '
        f'echo "<testsuite>{body}</testsuite>" > "${{word#*=}}";; esac; done\n'
        "exit 1\n"
    )
    program.chmod(0o755)
    _configure(repository, [_python_group(cmd=[str(program), "-m", "pytest"])])
    out = ci(_bare(), [cand], fails=True)
    if before:
        assert out[0].startswith(
            f"FAIL `{owed.TAX}` did not run and fail on the pre-fix tree"
        )
    else:
        assert (
            out[0]
            == f"FAIL `{owed.TAX}` fails at the head, so it cannot prove the fix; make it pass at the head first."
        )
    assert out[-1] == owed.FAILED


@pytest.mark.parametrize("runner", ["dart", "xcode", "swift"])
@pytest.mark.parametrize("name", ["tax", "other"])
def test_pre_fix_test_identity(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, runner: str, name: str
) -> None:
    tree = tmp_path / "tree"
    tree.mkdir()
    lang = "dart" if runner == "dart" else "swift"
    path = "test/calc_test.dart" if lang == "dart" else "Tests/Calc.swift"
    cmd = ["xcodebuild" if runner == "xcode" else runner, "test"]
    group = _one(lang, cmd)[0]
    gate = group["checks"][0]
    missing: list[str] = []
    item = regression_red.Target(
        path,
        "tax",
        "tax",
        frozenset(),
        "before",
        group,
        gate,
        on_missing=missing.append,
    )
    monkeypatch.setattr(regression_red, "build_run", Mock(return_value=(cmd, {}, tree)))
    nodes = [
        {
            "nodeType": "Test Case",
            "nodeIdentifier": f"Tests/Calc/{name}()",
            "result": "Failed",
        }
    ]
    monkeypatch.setattr(
        regression_reports, "_xcode_test_nodes", Mock(return_value=(nodes, tree))
    )

    def run(args: list[str], **_kwargs: object) -> subprocess.CompletedProcess[str]:
        if args[0] == "xcrun":
            return subprocess.CompletedProcess(
                args, 0, '{"failedTests":1,"passedTests":0}'
            )
        if runner == "xcode":
            (tmp_path / regression_red.XCODE_RESULT_BUNDLE).mkdir()
        if runner == "swift":
            Path(args[args.index("--xunit-output") + 1]).write_text(
                f'<testsuite><testcase name="{name}"><failure/></testcase></testsuite>'
            )
        events = (
            '{"type":"suite","suite":{"id":1,"path":"test/calc_test.dart"}}\n'
            '{"type":"testStart","test":{"id":2,"suiteID":1,"name":"' + name + '"}}\n'
            '{"type":"testDone","testID":2,"result":"failure","hidden":false,"skipped":false}\n'
            '{"type":"done","success":false}\n'
        )
        return subprocess.CompletedProcess(args, 1, events)

    monkeypatch.setattr(regression_red, "run_in_group", run)
    problem = regression_red._run_one_target(tree, tree, item, 60)
    assert missing == []
    assert (problem is None) == (name == "tax")
