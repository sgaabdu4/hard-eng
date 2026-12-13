"""`hard-eng.py mistakes` groups Stop hook failure records and plan Retro lines seen 2+ times with no check."""

import subprocess
import sys
from pathlib import Path

import failures
from conftest import SOURCE, commit, init

SCRIPT = str(SOURCE / ".hooks/hard-eng.py")
REGISTRY = ".agents/skills/he/references/requirements.md"
HE = "HE"
CHECKED_ID = f"{HE}-SAMPLE-CHECK"


def _setup_repo(tmp_path: Path) -> Path:
    root = tmp_path / "repo"
    init(root)
    (root / REGISTRY).parent.mkdir(parents=True, exist_ok=True)
    (root / REGISTRY).write_text(
        f"## {CHECKED_ID}\n\nChecked rule.\n\nProof: check\n"
    )
    (root / ".hooks").mkdir()
    for path in (SOURCE / ".hooks").glob("*.py"):
        (root / ".hooks" / path.name).write_bytes(path.read_bytes())
    (root / "app.py").write_text("x = 1\n")
    commit(root, "baseline")
    return root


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
        "Retro: (1) Untyped lambda: failed in pyrefly → step: run pyrefly first. "
        "(2) Missing fixture: broke tests → tests/test_a.py::test_fixture. "
        "(3) One-off typo: fixed → None — rare.\n"
    )
    (root / "features/b/PLAN.md").write_text(
        "# B\n\n## Verification\n\n"
        "Retro: (1) Untyped lambda: happened again → None — manual check. "
        "(2) Missing fixture: happened again → None — manual.\n"
    )
    result = subprocess.run(
        [sys.executable, ".hooks/hard-eng.py", "mistakes"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    lines = [line.strip() for line in result.stdout.splitlines() if line.strip()]
    assert any("2" in line and "stale mock" in line for line in lines), lines
    assert any("2" in line and "untyped lambda" in line for line in lines), lines
    assert not any("missing fixture" in line for line in lines), lines
    assert not any("one-off typo" in line for line in lines), lines
    assert not any(CHECKED_ID.lower() in line.lower() for line in lines), lines


def test_mistakes_help_succeeds() -> None:
    result = subprocess.run(
        [sys.executable, SCRIPT, "mistakes", "--help"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    assert "mistakes" in result.stdout
