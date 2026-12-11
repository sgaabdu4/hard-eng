"""A release from the base branch into the default branch finishes through ship."""

import json
from pathlib import Path

import merge_guard
import pytest
from ci_setup import configure_ci
from conftest import git
from review_bypass import _ruleset_command
from test_ci_setup import generated_ci

SOURCE = Path(__file__).resolve().parents[1]
WORKFLOW = ".github/workflows/hard-eng.yml"


def test_the_printed_ruleset_command_passes_the_command_guard(tmp_path: Path) -> None:
    command = _ruleset_command("o", "r", "main", ["hard-eng", "canary"])
    assert merge_guard.merge_problem(command, str(tmp_path)) is None


@pytest.mark.parametrize(
    "command",
    [
        "printf '%s' '{}' | gh api graphql --input -",
        "gh api --input q.json graphql",
        "gh api https://api.github.com/graphql --input q.json",
        "gh api -X PUT repos/o/r/pulls/12/merge --input body.json",
        "gh api graphql -F query=@m.graphql",
    ],
)
def test_a_hidden_body_for_graphql_or_a_merge_endpoint_is_refused(
    tmp_path: Path, command: str
) -> None:
    assert merge_guard.merge_problem(command, str(tmp_path)) is not None


def test_setup_and_update_add_the_default_branch_to_the_push_trigger(
    tmp_path: Path,
) -> None:
    git(tmp_path, "init", "-q")
    git(
        tmp_path, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"
    )
    config, changes = generated_ci(tmp_path, "develop")
    fresh = changes[WORKFLOW]
    assert "  push:\n    branches:\n      - develop\n      - main\n" in fresh
    path = tmp_path / WORKFLOW
    path.parent.mkdir(parents=True)
    path.write_text(fresh.replace("      - main\n", "", 1))
    changes.clear()
    configure_ci(tmp_path, SOURCE, config, changes)
    assert changes[WORKFLOW] == fresh


@pytest.mark.parametrize("ci", ["github", "gitlab"])
def test_a_ci_checkout_with_no_origin_head_writes_the_same_push_trigger(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, ci: str
) -> None:
    git(tmp_path, "init", "-q")
    if ci == "github":
        event = tmp_path.parent / "event.json"
        event.write_text(json.dumps({"repository": {"default_branch": "main"}}))
        monkeypatch.setenv("GITHUB_EVENT_PATH", str(event))
    else:
        monkeypatch.setenv("CI_DEFAULT_BRANCH", "main")
    _, changes = generated_ci(tmp_path, "develop")
    assert (
        "  push:\n    branches:\n      - develop\n      - main\n" in changes[WORKFLOW]
    )
