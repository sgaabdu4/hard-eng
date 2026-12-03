"""A push names the missing review and the missing look records in one refusal."""

import shutil
from pathlib import Path

import pytest
import ship_actions
from conftest import commit, git
from test_local_ui_proof import clear_ci, web_change_repo, write_clean_browser
from test_push_check import no_snapshot, push_input, update_line


def _web_push(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> tuple[Path, str, str]:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy primary.\n")
    (root / "features/task").mkdir(parents=True)
    shutil.copy(root / "PLAN.md", root / "features/task/PLAN.md")
    (root / "src/Panel.tsx").write_text(
        "".join(f"export const Panel{n} = () => <p>{n}</p>;\n" for n in range(30))
    )
    revision = commit(root, "add the task plan").strip()
    base = git(root, "rev-parse", "main").strip()
    write_clean_browser(root, route="/account")
    no_snapshot(monkeypatch)
    push_input(monkeypatch, update_line("feature/shipping", revision, base))
    return root, base, revision


def test_pre_push_lists_missing_review_and_look_records_in_one_refusal(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, _ = _web_push(tmp_path, monkeypatch)
    with pytest.raises(ValueError) as refusal:
        ship_actions.pre_push(root)
    assert "has no independent review" in str(refusal.value)
    assert "UI evidence: Look review" in str(refusal.value)
    assert "browser capture" not in str(refusal.value)


def test_pre_push_names_only_the_review_when_the_tree_is_dirty(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, _ = _web_push(tmp_path, monkeypatch)
    (root / "scratch.txt").write_text("uncommitted\n")
    with pytest.raises(ValueError) as refusal:
        ship_actions.pre_push(root)
    assert "has no independent review" in str(refusal.value)
    assert "UI evidence" not in str(refusal.value)
