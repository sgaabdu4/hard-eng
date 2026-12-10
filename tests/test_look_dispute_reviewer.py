"""A dispute goes to a reviewer other than the one that wrote the Fail, when another can run."""

from pathlib import Path
from typing import cast

import pytest
from test_look import install_agent, listed, look_project
from test_look_dispute import STANDS, WARNING, dispute, found, stored

project = pytest.fixture(look_project)


def test_a_dispute_goes_to_a_reviewer_other_than_the_one_that_wrote_the_fail(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = found(tmp_path, project, monkeypatch, [WARNING])
    assert stored(project, images)["reviewer"] == "claude"
    (tmp_path / "claude.log").unlink()
    codex_log = install_agent(tmp_path, "codex", 1, STANDS)
    install_agent(tmp_path, "claude", 1, STANDS)
    assert dispute(project, images, WARNING, ["src/form.ts:1-3"]) == 1
    assert codex_log.exists()
    assert not (tmp_path / "claude.log").exists()
    [held] = listed(stored(project, images), "disputes")
    assert cast(str, held["reviewer"]) == "codex"
