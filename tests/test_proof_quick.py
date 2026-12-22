"""A quick run proves each committed fix of a `Regression:` row, once for each state (#1634)."""

import json
import sys
from collections.abc import Callable
from pathlib import Path

import agent_hooks
import change_size
import process_group
import project_files
import pytest
from conftest import add_origin, commit, default_policy, git, secrets_gates
from gate_config import JsonObject
from test_plan_order import PLAN, write
from test_plans import install_native_hooks
from test_proof_kept import PY_FIXED, PY_RED
from test_regression_owed import FAILED, PROVED, _configure
from test_regression_red import _fix_plan, _python_group, _stub_finish_check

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


def test_a_quick_run_proves_a_right_row(repository: Path, quick: Quick) -> None:
    _fixed(repository)
    assert quick("Ready") == (False, [PROVED])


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
