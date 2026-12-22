"""A quick run proves each committed fix of a `Regression:` row, once for each state (#1634)."""

import json
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from typing import cast
from unittest.mock import Mock

import agent_hooks
import change_size
import failed_gates
import gate_cache
import plan_order
import plan_tests
import process_group
import project_files
import proof_packages
import pytest
from conftest import add_origin, commit, default_policy, git, secrets_gates
from gate_config import JsonObject
from test_plan_order import PLAN, write
from test_plans import install_native_hooks
from test_proof_kept import KEPT, PY_FIXED, PY_RED, _bun_fix
from test_regression_owed import (
    FAILED,
    PROVED,
    _configure,
    _expect,
    _one,
)
from test_regression_red import _fix_plan, _python_group, _stub_finish_check

import proof_owner

TAX = "tests/test_calc.py::test_tax"
ROW = f"- [ ] Regression: total skips tax; `src/calc.py` → `{TAX}`"
WORKFLOW = (
    "on: pull_request\njobs:\n  hard-eng:\n    runs-on: ubuntu-latest\n    steps:\n"
    "      - run: python3 .hooks/hard-eng.py check\n"
)
LEAN = """
def validate_required_checks(*_: object) -> None:
    pass


def validate_group(*_: object) -> int:
    return 1
"""
NEW_NAME = (
    "from src.calc import net\n\n\ndef test_tax() -> None:\n    assert net(2) == 4\n"
)
WITH_NET = (
    "def total(x: int) -> int:\n    return x\n\n\n"
    "def net(x: int) -> int:\n    return x * 2\n"
)


def _open_plan(row: str) -> str:
    """A Ready plan whose build is not finished."""
    text, heading, checked = _fix_plan(row).rpartition("\n## Verification\n")
    return text + heading + checked.replace("Result: Passed", "Result: Pending", 1)


def _installed(repo: Path, ci: bool) -> None:
    """A project with the real hooks whose full check runs here or, for `ci`, in CI."""
    install_native_hooks(repo, "pass")
    config = json.loads((repo / "hard-eng.gates.json").read_text())
    config["packages"] = [_python_group()]
    if ci:
        config["shipping"] = {**default_policy(), "pre_push_checks": "ci"}
        write(repo, ".github/workflows/ci.yml", WORKFLOW)
        config["shared"] += [g for g in secrets_gates() if "history" in str(g["role"])]
    (repo / "hard-eng.gates.json").write_text(json.dumps(config))
    with (repo / ".hooks/gate_config.py").open("a") as code:
        code.write(LEAN)
    write(repo, ".gitignore", "__pycache__/\n.hard-eng/\n")
    write(repo, "src/calc.py", "def total(x: int) -> int:\n    return x\n")
    commit(repo, "base")
    add_origin(repo)
    git(repo, "push", "-q", "origin", "main")
    git(repo, "checkout", "-qb", "task")


@pytest.mark.parametrize("ci", [True, False])
def test_the_first_quick_run_after_the_fix_shows_a_test_that_cannot_start_before_it(
    repository: Path, ci: bool
) -> None:
    _installed(repository, ci)
    write(repository, PLAN, _open_plan(ROW))
    commit(repository, "plan")
    write(repository, "tests/test_calc.py", NEW_NAME)
    before = commit(repository, "test")
    payload: JsonObject = {"session_id": "fix"}
    assert agent_hooks.record_session(repository, payload)
    write(repository, "src/calc.py", WITH_NET)
    commit(repository, "fix")
    stopped = agent_hooks.completion(repository, payload, "claude")
    assert stopped.get("decision") == "block", str(stopped.get("systemMessage"))
    line = f"`{TAX}` did not run and fail on the pre-fix tree at `{before[:12]}`"
    assert line in str(stopped["reason"])


Quick = Callable[..., tuple[bool, list[str]]]
BUN_RED = (
    'import { expect, test } from "bun:test";\n'
    'import { total } from "../src/calc";\n'
    'test("tax", () => { expect(total(2)).toBe(4); });\n'
)
PASSES = "def test_tax() -> None:\n    assert 2 > 1\n"
NARROW: dict[str, dict[str, object]] = {
    "static": {"static": True},
    "one gate": {"quick": False, "gate": "tests"},
    "push": {"push": "refs/heads/task"},
    "related tests": {"words": ["--related-tests"]},
    "one language": {"words": ["--only-language", "python"]},
}


def _base(repo: Path) -> None:
    """A branch whose plan has one open Regression row."""
    _configure(repo, [_python_group()])
    write(repo, ".gitignore", "__pycache__/\n.venv/\n")
    write(repo, "src/calc.py", "def total(x: int) -> int:\n    return x\n")
    write(repo, ".hooks/hard-eng.py", "")
    commit(repo, "base")
    git(repo, "branch", "-f", "main")
    git(repo, "checkout", "-qb", "task")
    write(repo, PLAN, _fix_plan(ROW))
    commit(repo, "plan")


def _fixed(repo: Path, test: str = PY_RED, code: str = PY_FIXED) -> str:
    """Commit the test, then the fix; give the commit before the fix."""
    _base(repo)
    write(repo, "tests/test_calc.py", test)
    before = commit(repo, "test")
    write(repo, "src/calc.py", code)
    commit(repo, "fix")
    return before


@pytest.fixture
def quick(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> Quick:
    """The plan checks and the end of a quick run: whether it failed, and its lines on proofs."""

    def run(
        stage: str | None = None,
        *,
        quick: bool = True,
        static: bool = False,
        gate: str | None = None,
        push: str = "",
        words: list[str] | None = None,
    ) -> tuple[bool, list[str]]:
        _stub_finish_check(monkeypatch)
        monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
        monkeypatch.delenv("CI", raising=False)
        monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check", *(words or [])])
        capsys.readouterr()
        with project_files.keeping("references", "listings", "records"):
            change_size.judged_stage(repository, "HEAD", "Ready")
            project_files.stop_keeping("listings", "records")
            with (repository / ".git/lock").open("w+") as lock:
                failed = process_group.finish_check(
                    lock,
                    repository,
                    "HEAD",
                    (None, frozenset(), 0.0, True),
                    (False, stage, [], [], []),
                    (quick, static, None, gate, [_python_group()]),
                )
        return failed, capsys.readouterr().out.splitlines()

    return run


def test_a_quick_run_fails_a_test_that_passes_before_the_fix(
    repository: Path, quick: Quick
) -> None:
    before = _fixed(repository, PASSES)
    line = (
        f"FAIL `{TAX}` passes on the code before the fix at `{before[:12]}`; it does "
        "not reproduce the bug."
    )
    assert quick("Ready") == (True, [line, FAILED])
    assert quick() == (True, [line, FAILED])


def test_a_bun_test_that_cannot_start_before_its_fix_fails(
    repository: Path, quick: Quick
) -> None:
    write(repository, ".hooks/hard-eng.py", "")
    base, _ = _bun_fix(repository, BUN_RED.replace("total", "net"))
    git(repository, "branch", "-f", "main", base)
    git(repository, "checkout", "-qb", "task")
    write(repository, "src/calc.ts", "export const net = (x: number) => x * 2;\n")
    git(repository, "commit", "-qam", "fix", "--amend")
    failed, lines = quick("Ready")
    before = git(repository, "rev-parse", "HEAD~1")[:12]
    row = "`tests/calc.test.ts::tax`"
    assert failed
    assert lines[0].startswith(
        f"FAIL {row} did not run and fail on the pre-fix tree at `{before}`"
    )
    assert lines[1:] == [FAILED]


def test_a_quick_run_proves_a_right_row(repository: Path, quick: Quick) -> None:
    _fixed(repository)
    assert quick("Ready") == (False, [PROVED])


FIXTURE = "import pytest\n@pytest.fixture\ndef four() -> int:\n    return 4\n"
READS = "from pathlib import Path\nfrom src.calc import total\ndef test_tax() -> None:\n    assert total(2) >= int(Path('tests/n.txt').read_text())\n"
ASKS = "from src.calc import total\ndef test_tax(four: int) -> None:\n    assert total(2) == four\n"


@pytest.mark.parametrize("fix_committed", [True, False])
def test_an_untracked_test_input_shows_a_wrong_row(
    repository: Path, quick: Quick, *, fix_committed: bool
) -> None:
    before = _fixed(repository, READS, PY_FIXED)
    if not fix_committed:
        git(repository, "reset", "-q", "--soft", "HEAD~1")
        git(repository, "reset", "-q")
    write(repository, "tests/n.txt", "2")
    line = (
        f"FAIL `{TAX}` passes on the code before the fix at `{before[:12]}`; it does "
        "not reproduce the bug."
    )
    assert quick() == (True, [line, FAILED])
    commit(repository, "the data")
    assert quick()[0]


def test_an_untracked_test_input_leaves_a_right_row_proved(
    repository: Path, quick: Quick
) -> None:
    _fixed(repository, ASKS)
    write(repository, "tests/conftest.py", FIXTURE)
    assert quick() == (False, [PROVED])
    commit(repository, "the fixture")
    assert quick() == (False, [KEPT])


def test_the_count_holds_a_kept_row_beside_a_new_one(
    repository: Path, quick: Quick
) -> None:
    write(repository, "src/rate.py", "def rate() -> int:\n    return 1\n")
    _base(repository)
    second = "- [ ] Regression: rate; `src/rate.py` → `tests/test_rate.py::test_rate`"
    write(repository, PLAN, _fix_plan(f"{ROW}\n{second}"))
    commit(repository, "two rows")
    write(repository, "tests/test_calc.py", PY_RED)
    write(
        repository,
        "tests/test_rate.py",
        "from src.rate import rate\ndef test_rate() -> None:\n    assert rate() == 2\n",
    )
    commit(repository, "tests")
    write(repository, "src/calc.py", PY_FIXED)
    commit(repository, "first fix")
    assert quick() == (False, [PROVED])
    write(repository, "src/rate.py", "def rate() -> int:\n    return 2\n")
    commit(repository, "second fix")
    two = PROVED.replace("1 proved", "2 proved (1 from an earlier check)")
    assert quick() == (False, [two])


def test_a_failure_at_the_head_fails_only_outside_a_build(
    repository: Path, quick: Quick
) -> None:
    _fixed(repository, code="def total(x: int) -> int:\n    return x * 3\n")
    line = (
        f"FAIL `{TAX}` fails at the head, so it cannot prove the fix; make it pass "
        "at the head first."
    )
    owed = [
        (
            "Hard Eng: regression proof owed: the test fails at the head, so it cannot "
            f"prove the fix; make it pass at the head first: `{TAX}`."
        ),
        "Hard Eng: regression proofs: 0 proved, 0 failed, 1 owed.",
    ]
    assert quick() == (True, [line, FAILED])
    assert quick("Ready") == (False, owed)
    assert quick() == (True, [line, FAILED])


def test_an_order_fault_fails_the_quick_run(repository: Path, quick: Quick) -> None:
    _base(repository)
    write(repository, "tests/test_calc.py", PY_RED)
    write(repository, "src/calc.py", PY_FIXED)
    late = commit(repository, "fix with its test")
    failed, lines = quick("Ready")
    assert failed
    assert len(lines) == 1
    assert lines[0].startswith(
        f"FAIL {PLAN}: regression first — `{TAX}` was added in commit {late[:12]}"
    )


@pytest.mark.parametrize("cause", ["path", "install"])
def test_a_row_that_cannot_be_proved_here_is_owed(
    repository: Path, quick: Quick, monkeypatch: pytest.MonkeyPatch, cause: str
) -> None:
    _fixed(repository)
    if cause == "path":
        _configure(repository, [_python_group("other")])
        reason = "no tests gate of this check runs tests at its path in its language"
    else:
        monkeypatch.setitem(process_group.INSTALLS, "python:.", False)
        reason = (
            "the install or code generation of . failed in this check; a check after "
            "it passes proves it"
        )
    assert quick("Ready") == (
        False,
        [
            f"Hard Eng: regression proof owed: {reason}: `{TAX}`.",
            "Hard Eng: regression proofs: 0 proved, 0 failed, 1 owed.",
        ],
    )


@pytest.mark.parametrize("run", sorted(NARROW))
def test_no_other_narrow_run_starts_a_proof(
    repository: Path, quick: Quick, run: str
) -> None:
    _fixed(repository, PASSES)
    assert quick("Ready")[0]
    assert quick("Ready", **NARROW[run]) == (False, [])


def test_a_test_that_is_not_committed_is_not_judged(
    repository: Path, quick: Quick
) -> None:
    _base(repository)
    write(repository, "src/calc.py", PY_FIXED)
    assert quick("Ready") == (False, [])
    write(repository, "tests/test_calc.py", PASSES)
    assert quick("Ready") == (False, [])


MANY = (
    "import pytest\n\nCASES = [str(n) for n in range(2)]\n\n\n"
    '@pytest.mark.parametrize("x", CASES)\ndef test_discount(x: str) -> None:\n    assert x\n'
)
OPEN_NODES = {
    "not written": ("tests/test_calc.py::test_discount", ""),
    "in another file": ("tests/test_sale.py::test_discount", "def test_a(): ...\n"),
    "a dynamic case": ("tests/test_sale.py::test_discount[0]", MANY),
}


@pytest.mark.parametrize("label", ["Regression", "Pin"])
@pytest.mark.parametrize("state", OPEN_NODES)
def test_an_open_row_beside_a_committed_fix_is_not_judged(
    repository: Path, quick: Quick, state: str, label: str
) -> None:
    node, held = OPEN_NODES[state]
    if held:
        write(repository, "tests/test_sale.py", held)
    _base(repository)
    second = f"- [ ] {label}: a sale skips tax; `src/calc.py` → `{node}`"
    write(repository, PLAN, _fix_plan(f"{ROW}\n{second}"))
    commit(repository, "a second row")
    write(repository, "tests/test_calc.py", PY_RED)
    commit(repository, "test")
    write(repository, "src/calc.py", PY_FIXED)
    commit(repository, "fix")
    failed, lines = quick("Ready")
    assert not failed, lines
    assert not [line for line in lines if "test_discount" in line]
    with pytest.raises(ValueError, match="test_discount"):
        plan_order.order_problem(repository, "main")


@pytest.fixture
def starts(monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """What the proofs of a quick run start: a search, a tree before a fix, a test, or another process."""
    seen: list[str] = []
    on: list[bool] = []
    real_popen: Callable[..., object] = subprocess.Popen
    real_proofs, real_order = proof_owner._quick_proofs, proof_owner.order_problem
    real_hold = proof_packages.rows_hold

    def popen(args: object, *rest: object, **keywords: object) -> object:
        words = [str(word) for word in cast(list[object], args)]
        if on:
            test = "pytest" in words or ("test" in words and "bun" in words[0])
            tree = words[1:2] == ["-c"] and words[3:5] == ["worktree", "add"]
            seen.append("test" if test else "tree" if tree else "process")
        return real_popen(args, *rest, **keywords)

    def proofs(root: Path, stage: str, since: float | None) -> list[str]:
        on.append(True)
        try:
            return real_proofs(root, stage, since)
        finally:
            on.clear()

    def hold(root: Path) -> bool:
        on.append(True)
        try:
            return real_hold(root)
        finally:
            on.clear()

    def order(root: Path, point: str | None) -> None:
        seen.append("search")
        real_order(root, point)

    monkeypatch.setattr(subprocess, "Popen", popen)
    monkeypatch.setattr(proof_owner, "_quick_proofs", proofs)
    monkeypatch.setattr(proof_packages, "rows_hold", hold)
    monkeypatch.setattr(proof_owner, "order_problem", order)
    return seen


def _ran(starts: list[str]) -> list[str]:
    """The searches, trees and tests since the last call."""
    found = [start for start in starts if start != "process"]
    starts.clear()
    return found


PROOF = ["test", "tree", "test"]


@pytest.mark.parametrize("language", ["python", "javascript"])
def test_a_repeat_quick_run_starts_no_process(
    repository: Path, quick: Quick, starts: list[str], language: str
) -> None:
    if language == "python":
        _fixed(repository)
    else:
        git(repository, "checkout", "-qb", "task")
        write(repository, ".hooks/hard-eng.py", "")
        base, _ = _bun_fix(repository, BUN_RED)
        git(repository, "branch", "-f", "main", base)
    assert quick("Ready") == (False, [PROVED])
    assert _ran(starts) == ["search", *PROOF]
    for _ in range(2):
        assert quick("Ready") == (False, [KEPT])
        assert starts == []


@pytest.mark.parametrize("stage", [None, "Ready"])
def test_a_dart_row_is_owed_and_starts_no_proof(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    quick: Quick,
    starts: list[str],
    stage: str | None,
) -> None:
    run = Mock(side_effect=OSError("a test run started"))
    monkeypatch.setattr(proof_owner, "run_proof", run)
    row, source = "app/test/calc_test.dart::tax", "app/lib/calc.dart"
    reason = "Hard Eng proves a Dart row in the full check, not at the fix"
    owed = (False, _expect(reason, row))
    groups = _one("dart", ["dart", "test"])
    groups[0]["path"] = "app"
    _configure(repository, groups)
    write(repository, ".hooks/hard-eng.py", "")
    write(repository, source, "int total(int x) => x;\n")
    commit(repository, "base")
    git(repository, "branch", "-f", "main")
    git(repository, "checkout", "-qb", "task")
    text = f"- [ ] Regression: total skips tax; `{source}` → `{row}`"
    write(repository, PLAN, _fix_plan(text))
    commit(repository, "plan")
    test = "void main() { test('tax', () { expect(total(2), 4); }); }\n"
    write(repository, "app/test/calc_test.dart", test)
    commit(repository, "test")
    write(repository, source, "int total(int x) => x * 2;\n")
    assert (quick(stage), _ran(starts)) == (owed, ["search"])
    commit(repository, "fix")
    assert (quick(stage), _ran(starts)) == (owed, ["search"])
    for name in (source, "app/lib/other.dart", "app/pubspec.lock"):
        write(repository, name, "// an edit\n")
        assert (quick(stage), _ran(starts)) == (owed, [])
    assert not run.called


def test_two_dart_rows_of_one_test_are_one_owed_proof(
    repository: Path, quick: Quick
) -> None:
    row, sources = "app/test/calc_test.dart::tax", ("app/lib/a.dart", "app/lib/b.dart")
    groups = _one("dart", ["dart", "test"])
    groups[0]["path"] = "app"
    _configure(repository, groups)
    write(repository, ".hooks/hard-eng.py", "")
    commit(repository, "base")
    git(repository, "branch", "-f", "main")
    git(repository, "checkout", "-qb", "task")
    rows = [f"- [ ] Regression: tax; `{name}` → `{row}`" for name in sources]
    write(repository, PLAN, _fix_plan("\n".join(rows)))
    commit(repository, "plan")
    write(
        repository, "app/test/calc_test.dart", "void main() { test('tax', () {}); }\n"
    )
    commit(repository, "test")
    for name in sources:
        write(repository, name, "int total(int x) => x * 2;\n")
    reason = "Hard Eng proves a Dart row in the full check, not at the fix"
    assert quick("Ready") == (False, _expect(reason, row))


QUICK_CHECK_MODULES = """
import sys
from pathlib import Path
root = sys.argv[1]
sys.argv[1:] = ["check", "--quick"]
sys.path.insert(0, root + "/.hooks")
import gate_runner
gate_runner.ROOT = Path(root)
gate_runner.provision_tools = lambda *_: None
gate_runner.run_gates = lambda *_: False
assert gate_runner.check(base="main", quick=True, plan_stage="Ready") == 0
print(*sys.modules)
"""
PROOF_MODULES = {
    *("proof_owner", "regression_red", "regression_commands", "regression_js_dart"),
    *("regression_reports", "regression_shell", "regression_swift", "plan_order"),
    *("plan_order_full", "test_boundaries", "retry_forms", "shards", "py_test_splice"),
}
FILES = {
    "python": ("src/calc.py", TAX, "def total(x: int) -> int:\n    return x\n"),
    "javascript": (
        "src/calc.ts",
        "tests/calc.test.ts::tax",
        "export const total = (x: number): number => x;\n",
    ),
}


def _installed_fix(repo: Path, language: str) -> None:
    """A project with the real hooks and one fixed row, all of it committed."""
    _installed(repo, ci=False)
    source, test, code = FILES[language]
    if language == "javascript":
        config = json.loads((repo / "hard-eng.gates.json").read_text())
        config["packages"] = _one(language, ["bun", "test"])
        report = {"type": "lcov-tests", "tests": "suite.xml"}
        config["packages"][0]["checks"][0]["report"] = report
        write(repo, "hard-eng.gates.json", json.dumps(config))
        spaces = '"lockfileVersion": 1, "workspaces": {"": {"name": "app"}}'
        write(repo, "bun.lock", f'{{{spaces}, "packages": {{}}}}')
        write(repo, "package.json", '{"name": "app"}\n')
        write(repo, source, code)
        commit(repo, "bun project")
        git(repo, "push", "-q", "origin", "task:main")
        git(repo, "branch", "-f", "main")
    write(
        repo,
        PLAN,
        _open_plan(ROW.replace(TAX, test).replace(FILES["python"][0], source)),
    )
    commit(repo, "plan")
    write(repo, test.split("::")[0], PY_RED if language == "python" else BUN_RED)
    commit(repo, "test")
    write(
        repo,
        source,
        code.replace("return x", "return x * 2").replace("=> x", "=> x * 2"),
    )
    commit(repo, "fix")


def _quick_modules(repo: Path) -> tuple[list[str], set[str]]:
    """The lines on the proofs of a real quick check in its own process, and the proof modules that it loaded."""
    done = subprocess.run(
        [sys.executable, "-c", QUICK_CHECK_MODULES, str(repo)],
        cwd=repo,
        capture_output=True,
        text=True,
        check=True,
    )
    lines = done.stdout.splitlines()
    proofs = [line for line in lines if "regression proof" in line]
    return proofs, PROOF_MODULES.intersection(lines[-1].split())


@pytest.mark.parametrize("language", sorted(FILES))
def test_a_repeat_quick_run_loads_no_proof_module(
    repository: Path, monkeypatch: pytest.MonkeyPatch, language: str
) -> None:
    monkeypatch.delenv("CI", raising=False)
    _installed_fix(repository, language)
    lines, loaded = _quick_modules(repository)
    assert (lines, "proof_owner" in loaded) == ([PROVED], True)
    assert _quick_modules(repository) == ([KEPT], set())


def test_an_edit_on_the_same_commit_starts_no_search(
    repository: Path, quick: Quick, starts: list[str]
) -> None:
    _fixed(repository)
    quick("Ready")
    _ran(starts)
    write(repository, "tests/test_calc.py", PY_RED + "\n\nVALUE = 1\n")
    assert quick("Ready") == (False, [PROVED])
    assert _ran(starts) == PROOF


def _edit(name: str, text: str, message: str = "") -> Callable[[Path], None]:
    def change(repo: Path) -> None:
        write(repo, name, text)
        if message:
            commit(repo, message)

    return change


def _rebase(repo: Path, name: str, text: str, *options: str) -> None:
    git(repo, "checkout", "-q", "main")
    write(repo, name, text)
    commit(repo, "other work")
    git(repo, "checkout", "-q", "task")
    git(repo, "rebase", "-q", *options, "main")


def _fold(repo: Path, name: str, text: str, message: str) -> None:
    write(repo, name, text)
    commit(repo, f"fixup! {message}")


def _autosquash(repo: Path) -> None:
    point = git(repo, "merge-base", "HEAD", "main")
    git(
        repo,
        *("-c", "sequence.editor=true", "rebase", "-q", "-i", "--autosquash", point),
    )


def _one_commit(repo: Path) -> None:
    git(repo, "reset", "-q", "--soft", "HEAD~2")
    git(repo, "commit", "-qm", "test and fix")


MORE = PY_FIXED + "\n\ndef other() -> int:\n    return 1\n"
CONTENT: dict[str, tuple[Callable[[Path], None], Callable[[Path], None], bool]] = {
    "plan commit": (
        lambda _: None,
        _edit(PLAN, _fix_plan(ROW).replace("skips tax", "skips the tax"), "plan 2"),
        True,
    ),
    "moved base": (
        lambda _: None,
        lambda repo: _rebase(repo, "src/far.py", "FAR = 1\n"),
        True,
    ),
    "fixup in the fix": (
        lambda repo: _fold(repo, "src/calc.py", MORE, "fix"),
        _autosquash,
        True,
    ),
    "fixup in the test": (
        lambda repo: _fold(repo, "tests/test_calc.py", PY_RED + "\n", "test"),
        _autosquash,
        True,
    ),
    "open change then its commit": (
        _edit("src/other.py", "OTHER = 1\n"),
        _edit("src/other.py", "OTHER = 1\n", "other"),
        True,
    ),
    "the test": (lambda _: None, _edit("tests/test_calc.py", PY_RED + "\n"), False),
    "a test helper": (lambda _: None, _edit("tests/helper.py", "ONE = 1\n"), False),
    "code before the fix, from the base": (
        lambda _: None,
        lambda repo: _rebase(
            repo,
            "src/calc.py",
            "def total(x: int) -> int:\n    return x + 0\n",
            *("-X", "theirs"),
        ),
        False,
    ),
}


@pytest.mark.parametrize("case", sorted(CONTENT))
def test_a_row_is_found_by_its_content(
    repository: Path, quick: Quick, starts: list[str], case: str
) -> None:
    before, after, found = CONTENT[case]
    _fixed(repository)
    before(repository)
    assert quick("Ready") == (False, [PROVED])
    _ran(starts)
    after(repository)
    assert quick("Ready") == (False, [KEPT if found else PROVED])
    assert ("test" in _ran(starts)) is not found


def test_a_test_joined_with_its_fix_is_an_order_fault(
    repository: Path, quick: Quick
) -> None:
    _fixed(repository)
    assert quick("Ready") == (False, [PROVED])
    _one_commit(repository)
    failed, lines = quick("Ready")
    assert failed
    assert "regression first" in lines[0]


def test_an_open_fix_is_proved_one_time(
    repository: Path, quick: Quick, starts: list[str]
) -> None:
    _base(repository)
    write(repository, "tests/test_calc.py", PY_RED)
    commit(repository, "test")
    ran: list[str] = []
    for number in range(3):
        write(repository, "src/calc.py", f"{PY_FIXED}\n\nEDIT = {number}\n")
        assert quick("Ready") == (False, [KEPT if number else PROVED])
        ran += _ran(starts)
    assert ran == ["search", *PROOF]
    write(repository, "src/calc.py", f"{PY_FIXED}\n\nEDIT = 0\n")
    commit(repository, "fix")
    assert quick("Ready") == (False, [KEPT])
    assert _ran(starts) == ["search"]


def test_a_committed_edit_that_breaks_the_test_fails_the_quick_run(
    repository: Path, quick: Quick, starts: list[str]
) -> None:
    _fixed(repository)
    assert quick("Ready") == (False, [PROVED])
    _ran(starts)
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x * 300\n")
    commit(repository, "more")
    failed, lines = quick()
    assert failed
    assert lines[0].startswith(f"FAIL `{TAX}` fails at the head")
    assert _ran(starts) == ["search", "test"]
    failed, lines = quick("Ready")
    assert not failed
    assert "the test fails at the head" in lines[0]
    write(repository, "src/calc.py", PY_FIXED)
    commit(repository, "back")
    _ran(starts)
    assert quick() == (False, [KEPT])
    assert _ran(starts) == ["search"]


def _converted(repo: Path) -> None:
    """Git writes the fix file again, with the line ends that its attribute asks for."""
    (repo / "src/calc.py").unlink()
    git(repo, "checkout", "-q", "--", "src/calc.py")
    assert b"\r\n" in (repo / "src/calc.py").read_bytes()
    assert not git(repo, "status", "--porcelain")


@pytest.mark.parametrize("converted_first", [True, False])
@pytest.mark.parametrize("setting", ["attribute", "autocrlf"])
def test_a_committed_edit_of_a_file_that_git_converts_is_judged(
    repository: Path, quick: Quick, setting: str, *, converted_first: bool
) -> None:
    """The second form has a record from before the conversion, when an editor wrote the file with other line ends."""
    if setting == "attribute":
        write(repository, ".gitattributes", "*.py text eol=crlf\n")
    else:
        git(repository, "config", "core.autocrlf", "true")
    _fixed(repository)
    if converted_first:
        _converted(repository)
    assert quick() == (False, [PROVED])
    if not converted_first:
        _converted(repository)
        assert not quick()[0]
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x * 300\n")
    commit(repository, "more")
    _converted(repository)
    for _ in range(2):
        failed, lines = quick()
        assert failed
        assert lines[0].startswith(f"FAIL `{TAX}` fails at the head")


def test_a_file_that_git_stores_as_it_is_keeps_its_record(
    repository: Path, quick: Quick
) -> None:
    """Git leaves a file alone whose commit already holds the other line ends."""
    _base(repository)
    write(repository, "tests/test_calc.py", PY_RED)
    commit(repository, "test")
    fixed = PY_FIXED.replace("\n", "\r\n").encode()
    (repository / "src/calc.py").write_bytes(fixed)
    commit(repository, "fix")
    git(repository, "config", "core.autocrlf", "true")
    assert quick() == (False, [PROVED])
    assert quick() == (False, [KEPT])


@pytest.mark.parametrize("name", ["src/calc.py", "src/more.py"])
def test_a_later_edit_of_the_fix_is_judged_at_its_commit(
    repository: Path, quick: Quick, starts: list[str], name: str
) -> None:
    """The second file has no commit of the branch before the proof."""
    _fixed(repository)
    row = ROW.replace("`src/calc.py`", "`src/calc.py` and `src/more.py`")
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "plan 2")
    assert quick("Ready") == (False, [PROVED])
    _ran(starts)
    write(repository, name, MORE)
    for _ in range(2):
        assert quick("Ready") == (False, [KEPT])
        assert _ran(starts) == []
    commit(repository, "more")
    assert quick("Ready") == (False, [KEPT])
    assert _ran(starts) == ["search", "test"]
    assert quick("Ready") == (False, [KEPT])
    assert _ran(starts) == []


def test_a_proved_open_edit_that_is_discarded_is_judged_again(
    repository: Path, quick: Quick, starts: list[str]
) -> None:
    _fixed(repository)
    write(repository, "src/calc.py", MORE)
    assert quick("Ready") == (False, [PROVED])
    _ran(starts)
    write(repository, "src/calc.py", PY_FIXED)
    assert quick("Ready") == (False, [KEPT])
    assert _ran(starts) == ["test"]


def test_an_open_fix_waits_for_its_test_at_the_head(
    repository: Path, quick: Quick, starts: list[str]
) -> None:
    _base(repository)
    write(repository, "tests/test_calc.py", PY_RED)
    commit(repository, "test")
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x * 300\n")
    failed, lines = quick("Ready")
    assert not failed
    assert "the test fails at the head" in lines[0]
    assert quick()[0]
    write(repository, "src/calc.py", PY_FIXED)
    _ran(starts)
    assert quick("Ready") == (False, [PROVED])
    assert _ran(starts) == PROOF


def test_an_open_fix_of_a_test_that_passes_before_it_fails(
    repository: Path, quick: Quick
) -> None:
    _base(repository)
    write(repository, "tests/test_calc.py", PASSES)
    before = commit(repository, "test")
    write(repository, "src/calc.py", PY_FIXED)
    failed, lines = quick("Ready")
    assert failed
    assert f"passes on the code before the fix at `{before[:12]}`" in lines[0]


def test_a_ticked_row_waits_for_the_commit_of_its_open_fix(
    repository: Path, quick: Quick
) -> None:
    _base(repository)
    write(repository, "tests/test_calc.py", PY_RED)
    commit(repository, "test")
    write(repository, "src/calc.py", PY_FIXED)
    write(repository, PLAN, _fix_plan(ROW.replace("[ ]", "[x]")))
    assert quick("Ready") == (False, [PROVED])


def _package(repo: Path, version: str) -> None:
    site = repo / ".venv/lib/python3.12/site-packages"
    (site / f"tool-{version}.dist-info").mkdir(parents=True)


INPUTS: dict[str, Callable[[Path, pytest.MonkeyPatch], None]] = {
    "settings file": lambda repo, _: write(repo, "pytest.ini", "[pytest]\n"),
    "package": lambda repo, _: _package(repo, "2"),
    "variable": lambda _, patch: patch.setenv("PYTEST_ADDOPTS", "-q"),
    "environment folder": lambda repo, patch: patch.setenv(
        "VIRTUAL_ENV", str(repo / "other")
    ),
    "hook code": lambda _, patch: patch.setitem(
        gate_cache.VERDICTS, gate_cache.HOOKS, "other"
    ),
}


@pytest.mark.parametrize("change", sorted(INPUTS))
def test_each_changed_input_judges_the_row_again(
    repository: Path,
    quick: Quick,
    starts: list[str],
    monkeypatch: pytest.MonkeyPatch,
    change: str,
) -> None:
    _fixed(repository)
    _package(repository, "1")
    assert quick("Ready") == (False, [PROVED])
    assert quick("Ready") == (False, [KEPT])
    _ran(starts)
    INPUTS[change](repository, monkeypatch)
    assert quick("Ready") == (False, [PROVED])
    assert _ran(starts)[-3:] == PROOF


def test_a_wrong_row_is_judged_again_in_each_quick_run(
    repository: Path, quick: Quick, starts: list[str]
) -> None:
    _fixed(repository, PASSES)
    first = quick("Ready")
    assert first[0]
    _ran(starts)
    assert quick("Ready") == first
    assert _ran(starts) == PROOF


def _no_note(*_: object) -> None:
    pass


@pytest.mark.parametrize("plan", ["no row", "no fix"])
def test_a_quick_run_with_no_row_does_no_added_work(
    repository: Path, quick: Quick, monkeypatch: pytest.MonkeyPatch, plan: str
) -> None:
    """The note reads the plan text that the plan checks read next, and nothing loads the proofs."""
    _base(repository)
    if plan == "no row":
        write(repository, PLAN, _fix_plan("- [ ] Logic: a rule → N/A — no test"))
        monkeypatch.setitem(sys.modules, "proof_owner", None)
    counts: list[tuple[int, int]] = []
    real = plan_tests.note_regression_rows
    seen: list[str] = []
    active = [True]

    def watch(event: str, _: tuple[object, ...]) -> None:
        if active and event in {"open", "subprocess.Popen"}:
            seen.append(event)

    sys.addaudithook(watch)
    try:
        for note in (_no_note, real, _no_note, real):
            monkeypatch.setattr(plan_tests, "note_regression_rows", note)
            seen.clear()
            assert quick("Ready") == (False, [])
            counts.append((seen.count("open"), seen.count("subprocess.Popen")))
    finally:
        active.clear()
    assert counts[2][1] == counts[3][1]
    if plan == "no row":
        assert counts[2] == counts[3]


def test_the_stop_summary_keeps_a_failed_proof_beside_a_failed_gate() -> None:
    proof = f"`{TAX}` passes on the code before the fix at `0123456789ab`."
    log = (
        "OUTPUT ./lint\nlint bad\n"
        "FAIL lint (exit 1; elapsed 1.0s; limit 600s per command) @ .\n"
        f"FAIL {proof}\n{FAILED}\n"
        "Hard Eng: every failure of this run (2):\n"
        f"  gate failed: ./lint\n  regression proof failed: {proof}\n"
        "Hard Eng: verification failed in ./lint; the next stage is blocked.\n"
    )
    assert failed_gates.failure_summary(log) == (
        f"Failed gates: lint\nlint bad\n  regression proof failed: {proof}\n"
    )
