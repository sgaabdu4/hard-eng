"""`hard-eng.py mistakes` groups Stop hook failure records and plan Retro lines seen 2+ times with no check."""

import subprocess
import sys
from itertools import product
from pathlib import Path

import failures
import pytest
from conftest import SOURCE, commit, init

SCRIPT = str(SOURCE / ".hooks/hard-eng.py")
REGISTRY = ".agents/skills/he/references/requirements.md"
HE = "HE"
CHECKED_ID = f"{HE}-SAMPLE-CHECK"


def _setup_repo(tmp_path: Path) -> Path:
    root = tmp_path / "repo"
    init(root)
    (root / REGISTRY).parent.mkdir(parents=True, exist_ok=True)
    (root / REGISTRY).write_text(f"## {CHECKED_ID}\n\nChecked rule.\n\nProof: check\n")
    (root / ".hooks").mkdir()
    for path in (SOURCE / ".hooks").glob("*.py"):
        (root / ".hooks" / path.name).write_bytes(path.read_bytes())
    (root / "app.py").write_text("x = 1\n")
    commit(root, "baseline")
    return root


def _run_mistakes(root: Path) -> list[str]:
    result = subprocess.run(
        [sys.executable, ".hooks/hard-eng.py", "mistakes"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    return [line.strip() for line in result.stdout.splitlines() if line.strip()]


def test_mistakes_groups_stop_failures_and_retro_lines_without_a_check(
    tmp_path: Path,
) -> None:
    root = _setup_repo(tmp_path)
    failures.repeat_note(root, "FAIL stale mock: fixture drifted\n")
    (root / "app.py").write_text("x = 2\n")
    failures.repeat_note(root, "FAIL stale mock: fixture drifted\n")
    failures.repeat_note(root, f"FAIL {CHECKED_ID}: already enforced\n")
    (root / "app.py").write_text("x = 3\n")
    failures.repeat_note(root, f"FAIL {CHECKED_ID}: already enforced\n")
    (root / "features/a").mkdir(parents=True)
    (root / "features/b").mkdir(parents=True)
    (root / "features/a/PLAN.md").write_text(
        "# A\n\n## Verification\n\n"
        "Retro: (1) Untyped lambda in pyrefly → step: run pyrefly first. "
        "(2) Missing fixture in tests → tests/test_a.py::test_fixture. "
        "(3) One-off typo → None — rare.\n"
    )
    (root / "features/b/PLAN.md").write_text(
        "# B\n\n## Verification\n\n"
        "Retro: (1) Untyped lambda in pyrefly → None — manual check. "
        "(2) Missing fixture in tests → None — manual.\n"
    )
    lines = _run_mistakes(root)
    assert any("2" in line and "stale mock" in line for line in lines), lines
    assert any("2" in line and "untyped lambda" in line for line in lines), lines
    assert not any("missing fixture" in line for line in lines), lines
    assert not any("one-off typo" in line for line in lines), lines
    assert not any(CHECKED_ID.lower() in line.lower() for line in lines), lines


def test_mistakes_keeps_real_diagnostics_distinct_and_uses_plan_files(
    tmp_path: Path,
) -> None:
    root = _setup_repo(tmp_path)
    (root / ".gitignore").write_text("features/scratch/\n")
    failures.repeat_note(
        root,
        f"Failed gates: lint, types\n{CHECKED_ID}: low coverage\n"
        "F401 [*] `os` imported but unused\n --> a.py:1:8\nFound 1 error.\n"
        "First lines of the other failing gates; run the check again for all:\n"
        "a.py:1: error: bad return value\nb.py:2: error: undefined name foo\n",
    )
    (root / "app.py").write_text("x = 2\n")
    failures.repeat_note(
        root,
        "Failed gates: lint, format\n"
        "F841 [*] Local variable `x` is assigned to but never used\n --> b.py:4:5\nFound 1 error.\n"
        "First lines of the other failing gates; run the check again for all:\n"
        "c.py:2: error: wrong argument type\nd.py:5: error: undefined name foo\n",
    )
    (root / "app.py").write_text("x = 3\n")
    failures.repeat_note(root, "Failed gates: lint\ne.py:9: error: bad return value\n")
    for folder in ("features/c", "features/d", "features/billing", "features/scratch"):
        (root / folder).mkdir(parents=True)
    (root / "features/c/PLAN.md").write_text(
        "# C\n\n## Verification\n\n"
        "Retro: Escaped bug: hotfix join missed landed branch.\n"
        "Retro: fixed bar; second detail before arrow → tests/test_bar.py::test_bar; trailing note\n"
        "Retro: lowercase plan cause → None — manual.\n"
    )
    (root / "features/d/PLAN.md").write_text(
        "# D\n\n## Verification\n\n"
        "Retro: Escaped bug: owner approval parser looped.\n"
        "Retro: fixed bar → None — manual.\n"
        "Retro: trailing note → None — manual.\n"
    )
    (root / "features/billing/plan.md").write_text(
        "# Billing\n\n## Verification\n\nRetro: lowercase plan cause → None — manual.\n"
    )
    (root / "features/scratch/PLAN.md").write_text(
        "# Scratch\n\n## Verification\n\n"
        "Retro: ignored scratch cause → None — manual.\n"
        "Retro: ignored scratch cause → None — manual.\n"
    )
    lines = _run_mistakes(root)
    assert any("2" in line and "bad return value" in line for line in lines), lines
    assert any("2" in line and "undefined name foo" in line for line in lines), lines
    assert any("2" in line and "lowercase plan cause" in line for line in lines), lines
    assert not any("gates" in line for line in lines), lines
    assert not any("first lines" in line for line in lines), lines
    assert not any("found" in line for line in lines), lines
    assert not any("escaped bug" in line for line in lines), lines
    assert not any("fixed bar" in line for line in lines), lines
    assert not any("trailing note" in line for line in lines), lines
    assert not any("ignored scratch cause" in line for line in lines), lines


def _formatted(name: str) -> str:
    return (
        "Failed gates: format\n"
        f"Would reformat: {name}\n"
        "1 file would be reformatted, 1 file already formatted\n"
    )


MANY_UNUSED = (
    "Failed gates: lint\n"
    + "".join(
        f"F401 [*] `os` imported but unused\n --> pkg/mod_{''.join(letters)}.py:1:8\n"
        for letters in product("abcde", repeat=3)
    )
    + "Found 125 errors.\n"
)


@pytest.mark.parametrize(
    ("first", "second", "kind"),
    [
        (_formatted("app.py"), _formatted("app.py"), "gate format"),
        (_formatted("errors.py"), _formatted("worker.py"), "gate format"),
        (
            _formatted("app.py"),
            (
                "Failed gates: format @ ., lint @ pkg\n"
                "Would reformat: app.py\n"
                "pkg/mod.py:1: error: unused import\n"
            ),
            "gate format",
        ),
        (
            _formatted("app.py"),
            (
                "Failed gates: format, lint\n"
                "Would reformat: app.py\n"
                "app.py:1: error: unused import\n"
            ),
            "gate format",
        ),
        (
            (
                "Failed gates: format\n"
                "--- diff_target.py\n"
                "+++ diff_target.py\n"
                "@@ -1 +1 @@\n"
                "-x=1\n"
                "+x = 1\n"
            ),
            _formatted("other.py"),
            "gate format",
        ),
        (
            (
                "Failed gates: lint\n"
                "F401 [*] `os` imported but unused\n"
                " --> a.py:1:8\n"
                "Found 1 error.\n"
            ),
            MANY_UNUSED,
            "imported but unused",
        ),
    ],
)
def test_mistakes_counts_a_gate_failure_seen_on_two_checkout_states(
    tmp_path: Path, first: str, second: str, kind: str
) -> None:
    root = _setup_repo(tmp_path)
    failures.repeat_note(root, first)
    (root / "app.py").write_text("x = 2\n")
    failures.repeat_note(root, second)
    lines = _run_mistakes(root)
    assert any(line.startswith("2 ") and line.endswith(kind) for line in lines), lines
    assert not any("reformat" in line or ".py" in line for line in lines), lines


def test_mistakes_help_succeeds() -> None:
    result = subprocess.run(
        [sys.executable, SCRIPT, "mistakes", "--help"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    assert "mistakes" in result.stdout


def test_mistakes_leaves_out_the_recap_block_of_a_failed_check(tmp_path: Path) -> None:
    root = _setup_repo(tmp_path)
    for fault in ("the Status line is missing", "the Sources line is missing"):
        failures.repeat_note(
            root,
            f"FAIL plan: {fault}\n"
            "Hard Eng: every failure of this run (3):\n"
            f"  plan fault: plan: {fault}\n"
            "  regression proof failed: `tests/test_a.py::test_x` fails here\n"
            "  the update judgement of this Hard Eng update failed; its findings are above\n"
            "Hard Eng: verification failed; 3 failures that are not gates are listed "
            "above; the next stage is blocked.\n",
        )
        (root / "app.py").write_text(f"x = {len(fault)}\n")
    lines = _run_mistakes(root)
    assert not [line for line in lines if "every failure" in line or ": plan:" in line]
    assert not [line for line in lines if "proof failed" in line or "judgement" in line]
