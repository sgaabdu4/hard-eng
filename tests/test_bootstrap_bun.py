"""The generated workflow asks setup-bun for an exact version a runner can reuse."""

from pathlib import Path
from types import ModuleType

import pytest
import yaml
from ci_jobs import bootstrap_bun
from conftest import WORKFLOW_TEMPLATE
from test_apple_jobs import generated, migrate
from test_swift import app_config, impact_module
from tool_setup import TOOL_VERSIONS

BUN = TOOL_VERSIONS["bun"]
EXPRESSION = "${{ steps.impact.outputs.bun || '" + BUN + "' }}"
WORKFLOW = ".github/workflows/hard-eng.yml"


@pytest.fixture
def actions(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_EVENT_NAME", "workflow_dispatch")


def test_a_project_pinned_bun_is_kept() -> None:
    assert bootstrap_bun(["uv@x", "bun@1.3.1"]) == "1.3.1"


def test_a_floating_bun_takes_the_table_pin_in_actions(actions: None) -> None:
    assert bootstrap_bun(["uv@x", "bun@latest"]) == BUN
    assert bootstrap_bun([]) == BUN


def test_outside_actions_the_version_is_left_to_setup_bun(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    assert bootstrap_bun([]) is None


def proven(_base: str, **_: object) -> bool:
    return True


def unproven(_base: str, **_: object) -> bool:
    return False


def test_impact_prints_the_version_only_when_the_gates_run(
    installer: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    actions: None,
) -> None:
    module = impact_module(installer, tmp_path, "ios/Runner/Box.swift")
    monkeypatch.setattr(module, "proven_elsewhere", unproven)
    assert module.impact("HEAD") == 0
    assert f"bun={BUN}" in capsys.readouterr().out.splitlines()
    monkeypatch.setattr(module, "proven_elsewhere", proven)
    assert module.impact("HEAD") == 0
    assert "proven=true" in capsys.readouterr().out.splitlines()


def bun_versions(workflow: str) -> list[str]:
    jobs = yaml.safe_load(workflow)["jobs"]
    return [
        step["with"]["bun-version"]
        for job in jobs.values()
        for step in job["steps"]
        if str(step.get("uses", "")).startswith("oven-sh/setup-bun@")
    ]


def test_generated_workflows_ask_for_the_resolved_version(
    installer: ModuleType, tmp_path: Path
) -> None:
    _, plain, swift = generated(installer, tmp_path)
    template = WORKFLOW_TEMPLATE.read_text()
    assert bun_versions(template) == [EXPRESSION]
    assert bun_versions(plain) == [EXPRESSION]
    assert bun_versions(swift) == [EXPRESSION, EXPRESSION]


def test_older_workflows_move_to_the_resolved_version_once(
    installer: ModuleType, tmp_path: Path
) -> None:
    root, _, swift = generated(installer, tmp_path)
    older = swift.replace(EXPRESSION, "latest")
    config = app_config(installer, root)
    assert migrate(root, older, config) == {WORKFLOW: swift}
    assert migrate(root, swift, config) == {}


def test_a_chosen_version_stays(installer: ModuleType, tmp_path: Path) -> None:
    root, plain, _ = generated(installer, tmp_path)
    chosen = plain.replace(EXPRESSION, "1.2.3")
    assert migrate(root, chosen, installer.gate_config(root)) == {}
