"""A look run reads the plan rules before the review, so a plan commit made during the review does not void it."""

import hashlib
import json
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import commit, git
from test_look import full_plan, good_answer, install_agent, look_project, make_images

project = pytest.fixture(look_project)


def test_a_plan_commit_during_a_review_does_not_void_it(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look

    (project / ".gitignore").write_text(".hard-eng/\n")
    plan_file = project / "features/kpi-board/PLAN.md"
    plan_file.parent.mkdir(parents=True)
    plan_file.write_text(full_plan("A KPI board with one card."))
    commit(project, "inputs")
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    real: Callable[..., object] = look.run_first_reviewer

    def reviewed_while_the_plan_changes(*arguments: object) -> object:
        found = real(*arguments)
        plan_file.write_text(full_plan("A KPI board with two cards."))
        commit(project, "the plan changes during the review")
        return found

    monkeypatch.setattr(look, "run_first_reviewer", reviewed_while_the_plan_changes)
    head = git(project, "rev-parse", "HEAD").strip()
    code = look.look_command(
        project,
        ["--host", "claude", "--plan", "features/kpi-board/PLAN.md", str(images[0])],
    )
    digest = hashlib.sha256(images[0].read_bytes()).hexdigest()
    record = json.loads(look.record_path(project, head, [digest]).read_text())
    assert (code, record["outcome"]) == (0, "clean")
