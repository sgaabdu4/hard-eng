"""A dependency update whose lock gains or loses entries needs a plan; with that plan it still owes no old debt fix."""

from pathlib import Path
from unittest.mock import Mock

import debt_change
import dependency_versions
import plans
import pytest
from change_size import dependency_bump_needs_no_plan
from conftest import commit, init

LOCK = "package-lock.json"
ENTRIES = "app 1.0.0\nleft-pad 1.0.0\n  dep 1.0.0\nleaf 1.0.0\n"
GAINS = ENTRIES + "twig 1.0.0\n"
LOSES = ENTRIES.replace("leaf 1.0.0\n", "")
BOTH = ENTRIES.replace("leaf", "twig")
RANGE_FORM = ENTRIES.replace("  dep 1.0.0", "  dep ^1.0.0")
PLAN = "features/bump/PLAN.md"
SOURCE = "src/app.py"


def manifest(version: str, more: str = "") -> str:
    return f'{{{more}"dependencies": {{"left-pad": "{version}"}}}}\n'


def pyproject(version: str) -> str:
    return f'[project]\nname = "app"\ndependencies = ["httpx=={version}"]\n'


def mcp(version: str) -> str:
    return (
        '{"mcpServers": {"marionette": {"command": "dart", '
        f'"args": ["run", "marionette_mcp@{version}"]}}}}}}\n'
    )


BASE = {
    "package.json": manifest("1.0.0"),
    LOCK: ENTRIES,
    "pyproject.toml": pyproject("1.0.0"),
    "uv.lock": ENTRIES,
    ".mcp.json": mcp("1.0.0"),
    ".github/package-lock.json": ENTRIES,
    "AGENTS.md": "# Rules\n",
    SOURCE: "VALUE = 1\n",
}
BUMPED = {"package.json": manifest("1.0.1"), PLAN: "# Plan\n"}


def write(root: Path, files: dict[str, str | None]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if text is None:
            path.unlink()
        else:
            path.write_text(text)


def changed(tmp_path: Path, files: dict[str, str | None]) -> tuple[Path, str]:
    root = tmp_path / "repo"
    init(root)
    write(root, dict(BASE))
    base = commit(root, "base").strip()
    write(root, files)
    return root, base


@pytest.mark.parametrize("lock", [GAINS, LOSES, BOTH], ids=["gains", "loses", "both"])
@pytest.mark.parametrize("planned", [False, True], ids=["no plan", "plan"])
def test_a_lock_that_gains_or_loses_entries_still_needs_a_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, lock: str, planned: bool
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    files: dict[str, str | None] = {"package.json": manifest("1.0.1"), LOCK: lock}
    if planned:
        files[PLAN] = "# Plan\n"
    root, base = changed(tmp_path, files)
    assert not dependency_bump_needs_no_plan(root, base, set(files))
    if not planned:
        with pytest.raises(ValueError, match="applicable PLAN.md"):
            plans.validate_plans(root, base=base)


def test_a_change_with_another_path_starts_no_process(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Every path is judged before any content, so no lock or manifest is read."""
    root, base = changed(tmp_path, {**BUMPED, LOCK: GAINS, SOURCE: "VALUE = 2\n"})
    read = Mock(side_effect=AssertionError)
    monkeypatch.setattr(dependency_versions, "versions_only", read)
    assert not debt_change.dependency_bump(root, base)
    read.assert_not_called()
