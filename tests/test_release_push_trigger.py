"""A release from the base branch into the default branch finishes through ship."""

import json
from pathlib import Path

import merge_guard
import pytest
from ci_setup import configure_ci
from conftest import git
from gate_config import GateConfig
from review_bypass import _ruleset_command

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
    config: GateConfig = {
        "packages": [],
        "shared": [],
        "shipping": {
            "base": "develop",
            "checks": ["hard-eng"],
            "ui_paths": [],
            "ci_seconds": 120,
            "pre_push_seconds": 120,
            "delivery": [],
        },
    }
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    changes: dict[str, str] = {}
    configure_ci(tmp_path, SOURCE, config, changes)
    fresh = changes[WORKFLOW]
    assert "  push:\n    branches:\n      - develop\n      - main\n" in fresh
    path = tmp_path / WORKFLOW
    path.parent.mkdir(parents=True)
    path.write_text(fresh.replace("      - main\n", "", 1))
    changes.clear()
    configure_ci(tmp_path, SOURCE, config, changes)
    assert changes[WORKFLOW] == fresh
