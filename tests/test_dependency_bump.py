"""A scheduled job bumps every dependency past the freshness cutoff in one PR, and opens none when nothing is due."""

import json
import os
import subprocess
from pathlib import Path

import gate_runner
import pytest
import yaml
from ci_cache import mise_token_hits
from ci_setup import configure_github_ci, workflow_tools
from dependency_bump import (
    BODY,
    BUMP_BRANCH,
    BUMP_WORKFLOW,
    apply_repairs,
    due_repairs,
    publish,
    repair_commands,
)
from gate_config import Gate, GateConfig, Group, JsonObject
from pr_text import body_problems

SOURCE = Path(__file__).resolve().parents[1]
FIXTURES = SOURCE / "tests/fixtures/freshness"
FRESHNESS: Gate = {
    "name": "freshness",
    "role": "freshness",
    "command": ["bun", "outdated", "--minimum-release-age=172800"],
    "report": {"type": "freshness", "path": "coverage/freshness.txt", "stdout": True},
}
SHIPPING: JsonObject = {
    "base": "main",
    "checks": ["hard-eng"],
    "ui_paths": [],
    "ci_seconds": 600,
    "pre_push_seconds": 600,
    "delivery": [],
}


def project(tmp_path: Path, gates: list[Gate]) -> GateConfig:
    config: GateConfig = {"packages": [], "shared": gates}
    config["shipping"] = dict(SHIPPING)
    (tmp_path / "package.json").write_text('{"packageManager":"bun@1.3.0"}')
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    return config


def test_ci_setup_writes_the_bump_workflow_only_beside_a_freshness_gate(
    tmp_path: Path,
) -> None:
    config = project(tmp_path, [FRESHNESS])
    changes: dict[str, str] = {}
    configure_github_ci(tmp_path, SOURCE, config, changes)
    workflow = yaml.safe_load(changes[BUMP_WORKFLOW])
    template = (SOURCE / ".github/hard-eng.yml").read_text()
    job = workflow["jobs"]["dependency-bump"]
    steps = job["steps"]
    assert workflow[True] == {
        "schedule": [{"cron": "7 * * * *"}],
        "workflow_dispatch": None,
    }
    assert workflow["permissions"] == {}
    assert job["permissions"] == {"contents": "write", "pull-requests": "write"}
    assert all(f"uses: {step['uses']}" in template for step in steps if "uses" in step)
    assert steps[0]["with"]["ref"] == "main"
    assert steps[3]["env"]["SDK_TOOLS"] == " ".join(workflow_tools(tmp_path, config))
    assert steps[3]["run"].endswith(
        'dependency_bump.py bump "$RUNNER_TEMP/hard-eng-bump.txt"\n'
    )
    assert mise_token_hits(BUMP_WORKFLOW, changes[BUMP_WORKFLOW]) == []
    assert steps[4]["run"] == (
        'python3 .hooks/dependency_bump.py publish main "$RUNNER_TEMP/hard-eng-bump.txt"'
    )

    (tmp_path / BUMP_WORKFLOW).parent.mkdir(parents=True)
    (tmp_path / BUMP_WORKFLOW).write_text(changes[BUMP_WORKFLOW])
    (tmp_path / ".github/workflows/hard-eng.yml").write_text(
        changes[".github/workflows/hard-eng.yml"]
    )
    again: dict[str, str] = {}
    configure_github_ci(tmp_path, SOURCE, config, again)
    assert BUMP_WORKFLOW not in again

    plain = tmp_path / "plain"
    plain.mkdir()
    none: dict[str, str] = {}
    configure_github_ci(plain, SOURCE, project(plain, []), none)
    assert ".github/workflows/hard-eng.yml" in none
    assert BUMP_WORKFLOW not in none


def stub_bun(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, report: str) -> Path:
    log = tmp_path / "bun-calls.txt"
    tool = tmp_path / "bin/bun"
    tool.parent.mkdir()
    tool.write_text(
        "#!/bin/sh\n"
        f'case "$1" in outdated) cat {FIXTURES / report};;\n'
        f'update) case "$*" in *--dry-run*) ;; *) echo "$*" >> {log};; esac;; esac\n'
    )
    tool.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tool.parent}:{os.environ['PATH']}")
    monkeypatch.setattr(gate_runner, "ROOT", tmp_path)
    return log


def test_due_releases_are_bumped_in_one_run_and_listed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    log = stub_bun(tmp_path, monkeypatch, "bun-outdated.txt")
    groups: list[Group] = [{"path": ".", "checks": [FRESHNESS]}]
    repairs, manual = due_repairs(tmp_path, groups)
    command = "bun update --latest --minimum-release-age=172800 is-odd left-pad"
    assert (repairs, manual) == ([(tmp_path, command)], [])
    steps = tmp_path / "steps.txt"
    assert apply_repairs(tmp_path, repairs, manual, steps) == 0
    assert log.read_text() == command.removeprefix("bun ") + "\n"
    assert steps.read_text() == f".: {command}\n"


def test_nothing_due_bumps_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    log = stub_bun(tmp_path, monkeypatch, "bun-up-to-date.txt")
    repairs, manual = due_repairs(tmp_path, [{"path": ".", "checks": [FRESHNESS]}])
    steps = tmp_path / "steps.txt"
    assert apply_repairs(tmp_path, repairs, manual, steps) == 0
    assert not log.exists()
    assert steps.read_text() == ""
    assert "Nothing is due" in capsys.readouterr().out


def test_a_step_that_needs_a_person_fails_the_job() -> None:
    automatic = (
        "Outdated direct dependencies: a 1.0 → 2.0; b 1.0 → 1.1. "
        "Run `uv add 'a>=2.0'`, then `uv add --group dev 'b>=1.1'` "
        "in a separate PR first (baseline repair)."
    )
    assert repair_commands(automatic) == [
        "uv add 'a>=2.0'",
        "uv add --group dev 'b>=1.1'",
    ]
    by_hand = (
        automatic
        + " Raise c to 3.0 by hand where app declares its dynamic dependencies, then run `uv lock`."
    )
    assert repair_commands(by_hand) is None
    assert repair_commands("bun output is unreadable: KeyError('x')") is None


def git(root: Path, *arguments: str) -> str:
    return subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@example.com", *arguments],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    ).stdout


def checkout_with_origin(tmp_path: Path) -> tuple[Path, Path]:
    origin = tmp_path / "origin.git"
    git(tmp_path, "init", "--quiet", "--bare", "--initial-branch=main", str(origin))
    root = tmp_path / "work"
    git(tmp_path, "clone", "--quiet", str(origin), str(root))
    (root / "package.json").write_text("{}\n")
    git(root, "add", "--all")
    git(root, "commit", "--quiet", "--message", "start")
    git(root, "push", "--quiet", "origin", "HEAD:refs/heads/main")
    return root, origin


def stub_gh(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, open_pull: str) -> Path:
    log = tmp_path / "gh-calls.txt"
    tool = tmp_path / "gh-bin/gh"
    tool.parent.mkdir()
    tool.write_text(
        f'#!/bin/sh\necho "$1 $2" >> {log}\n'
        f'case "$1 $2" in "pr list") printf "{open_pull}";; esac\n'
    )
    tool.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tool.parent}:{os.environ['PATH']}")
    return log


@pytest.mark.parametrize(
    ("changed", "open_pull", "calls"),
    [
        (False, "", ""),
        (True, "", "auth setup-git\npr list\npr create\n"),
        (True, "12", "auth setup-git\npr list\n"),
    ],
    ids=["nothing-due", "first-bump", "open-pr-updated"],
)
def test_publish_opens_one_pr_only_when_a_bump_changed_files(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    changed: bool,
    open_pull: str,
    calls: str,
) -> None:
    root, origin = checkout_with_origin(tmp_path)
    log = stub_gh(tmp_path, monkeypatch, open_pull)
    if changed:
        (root / "package.json").write_text('{"dependencies": {"is-odd": "3.0.1"}}\n')
    assert publish(root, "main", ".: bun update --latest is-odd\n") == 0
    assert (log.read_text() if log.exists() else "") == calls
    pushed = git(origin, "branch", "--list", BUMP_BRANCH)
    assert bool(pushed.strip()) is changed
    if changed:
        shown = git(origin, "show", f"{BUMP_BRANCH}:package.json")
        assert "3.0.1" in shown


def test_the_bump_pr_text_passes_the_pr_text_check() -> None:
    assert body_problems(BODY.format(steps="- `.: bun update --latest is-odd`")) == []
