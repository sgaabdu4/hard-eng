from pathlib import Path

import pytest


def released_root(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A project folder where no CI event or GitLab default branch names the release branch."""
    monkeypatch.delenv("GITHUB_EVENT_PATH", raising=False)
    monkeypatch.delenv("CI_DEFAULT_BRANCH", raising=False)
    monkeypatch.delenv("GITLAB_CI", raising=False)
    return tmp_path
