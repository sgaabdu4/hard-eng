"""Where a look run refuses or ends, its text gives the exact next step: the Fail items in the form a dispute takes, the items a missing dispute item could mean, where a Decision line must stand, and which files made a capture stale."""

from pathlib import Path

import look
import pytest
from conftest import commit
from test_look import look_project, next_head
from test_look_dispute import STANDS, WARNING, dispute, found, install_agent
from test_look_proof_kinds import captures

project = pytest.fixture(look_project)


def test_each_counted_fail_item_prints_in_the_form_dispute_takes(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    found(tmp_path, project, monkeypatch, [WARNING])
    assert f"  {WARNING}" in capsys.readouterr().out.splitlines()


def test_a_dispute_item_that_is_not_found_lists_the_nearest_items(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = found(tmp_path, project, monkeypatch, [WARNING])
    install_agent(tmp_path, "claude", 1, STANDS)
    with pytest.raises(
        ValueError, match="no Fail item of this head's record"
    ) as refused:
        dispute(
            project, images, "image-1.png: a warning [judgement]", ["src/form.ts:1-3"]
        )
    assert WARNING in str(refused.value)


PLAN = (
    "# Plan\n\n## Decisions + authorization\n\n"
    'Decision: keep the grey button — the owner said "keep it" 2026-12-01\n\n'
    "## ux_reference\n\nSurface: Existing — /kpi, rendered by app\n"
)


def test_a_cited_decision_line_outside_the_ux_reference_is_refused_with_that_reason(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = found(
        tmp_path,
        project,
        monkeypatch,
        [WARNING],
        {"features/x/PLAN.md": PLAN, "src/form.ts": "export const rules = {};\n"},
    )
    install_agent(tmp_path, "claude", 1, STANDS)
    with pytest.raises(ValueError, match="outside the ux_reference"):
        dispute(project, images, WARNING, ["features/x/PLAN.md:5-5"])


def test_the_stale_refusal_names_the_files(tmp_path: Path, project: Path) -> None:
    stale = captures(project)
    next_head(project)
    (project / "src").mkdir()
    (project / "src/app.tsx").write_text("export const App = () => null;\n")
    commit(project, "a screen file changes")
    with pytest.raises(ValueError, match="stale") as refused:
        look.look_command(project, ["--host", "codex", *map(str, stale)])
    assert "files that can change the screen changed since (" in str(refused.value)
