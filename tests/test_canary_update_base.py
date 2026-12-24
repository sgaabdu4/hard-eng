"""`release_canary.py`: an installed project's update is judged against the base that the updater built on (#1819)."""

import json
from pathlib import Path

import pytest
from conftest import commit, git, init

import release_canary

REVISION = "a" * 40
UPDATER = """import json, subprocess
from pathlib import Path


def git(*arguments):
    subprocess.run(["git", "-c", "user.name=Fixture", "-c", "user.email=f@example.invalid", *arguments], check=True)


def locked_update(root):
    base = Path("starts-from").read_text().strip()
    if base:
        git("checkout", "-qb", "hard-eng/update", f"origin/{base}")
        Path(".hooks/hard-eng-source.json").write_text(json.dumps({"revision": "REVISION"}))
        git("commit", "-qam", "update")
        git("checkout", "-q", "main")
    return "done"
""".replace("REVISION", REVISION)


def installed_project(
    tmp_path: Path, shipping_base: str, starts_from: str
) -> tuple[Path, str]:
    """A project whose `develop` holds work that its default branch `main` lacks."""
    project = tmp_path / "project"
    init(project)
    git(project, "checkout", "-qb", "main")
    (project / ".hooks").mkdir()
    (project / ".hooks/update.py").write_text("")
    (project / ".hooks/update_runner.py").write_text(UPDATER)
    marker = "" if starts_from else REVISION
    (project / ".hooks/hard-eng-source.json").write_text(
        json.dumps({"revision": marker})
    )
    (project / "starts-from").write_text(starts_from)
    policy = {
        "base": shipping_base,
        "checks": ["build"],
        "ui_paths": [],
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "delivery": [],
    }
    gates: dict[str, object] = {
        "version": 1,
        "packages": [],
        "shared": [],
        "shipping": policy,
    }
    (project / "hard-eng.gates.json").write_text(json.dumps(gates))
    main = commit(project, "installed")
    git(project, "checkout", "-qb", "develop")
    (project / "work.txt").write_text("not released\n")
    develop = commit(project, "develop work")
    git(project, "checkout", "-q", "main")
    return project, develop if shipping_base == "develop" and starts_from else main


@pytest.mark.parametrize(
    ("shipping_base", "starts_from"),
    [("develop", "develop"), ("main", "main"), ("develop", "")],
    ids=["updates from develop", "updates from the default branch", "no update"],
)
def test_the_update_pr_check_judges_from_the_base_of_the_updater(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    shipping_base: str,
    starts_from: str,
) -> None:
    project, wanted = installed_project(tmp_path, shipping_base, starts_from)
    monkeypatch.setenv("GIT_CONFIG_COUNT", "1")
    monkeypatch.setenv("GIT_CONFIG_KEY_0", f"url.{project.as_uri()}.insteadOf")
    monkeypatch.setenv("GIT_CONFIG_VALUE_0", "https://github.com/o/a.git")
    work = tmp_path / "work"
    with (tmp_path / "log").open("w") as log:
        base = release_canary.update_installed("o/a", REVISION, work, log)
    assert base == wanted
    assert git(work, "rev-list", "--count", f"{base}..HEAD") == str(
        int(bool(starts_from))
    )
