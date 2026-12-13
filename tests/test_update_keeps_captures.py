"""A Hard Eng update changes no file under `ui_paths`, so no capture finding of a changed tool can block it, and the debt record needs no row for one."""

from pathlib import Path

import ui_proof
from test_capture_freshness import ui_repo

PATCH = "@@ -1 +1 @@\n-old\n+new\n"
UPDATE = [
    ".hooks/ui_measure.py",
    ".hooks/ui_rows.py",
    ".hooks/browser.py",
    ".agents/skills/he-ship/references/checks.md",
    "AGENTS.md",
    "hard-eng.debt.json",
]


def listing(names: list[str]) -> list[dict[str, object]]:
    return [{"filename": name, "patch": PATCH} for name in names]


def test_a_pure_update_changes_no_visible_file(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    assert ui_proof.visible_changes(root, listing(UPDATE), ["src/**"]) == ([], [])


def test_a_change_to_a_ui_file_in_the_same_commit_is_visible(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    changes, visible = ui_proof.visible_changes(
        root, listing([*UPDATE, "src/App.tsx"]), ["src/**"]
    )
    assert [change.path for change in changes] == ["src/App.tsx"]
    assert visible == ["src/App.tsx"]
