"""Tests for writing the local stack CI job and for the job's change filter."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path

import pytest
import yaml
from conftest import SOURCE, WORKFLOW_TEMPLATE
from gate_config import GateConfig


def _write(root: Path, rel: str, content: str) -> None:
    target = root / rel
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content, encoding="utf-8")


def _git(root: Path, *args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=root, check=True, capture_output=True, text=True
    ).stdout.strip()


def _project(root: Path, backend: str | None) -> GateConfig:
    _git(root, "init", "-q")
    _git(root, "config", "user.email", "test@example.com")
    _git(root, "config", "user.name", "Test")
    config: GateConfig = {
        "packages": [],
        "shared": [],
        "shipping": {
            "base": "main",
            "checks": ["hard-eng"],
            "ui_paths": [],
            "ci_seconds": 600,
            "pre_push_seconds": 600,
            "delivery": [],
            "environments": ["local"],
        },
    }
    _write(root, "hard-eng.gates.json", json.dumps(config))
    _write(
        root, "environments/local.json", json.dumps({"apiUrl": "http://127.0.0.1:1"})
    )
    if backend:
        _write(root, backend, "{}\n")
    _write(root, ".github/workflows/hard-eng.yml", WORKFLOW_TEMPLATE.read_text())
    _git(root, "add", "-A")
    _git(root, "commit", "-q", "-m", "init")
    return config


def _checks(config: GateConfig) -> object:
    return config.get("shipping", {}).get("checks")


def _adapt(root: Path, config: GateConfig) -> dict[str, str]:
    import ci_setup

    changes: dict[str, str] = {}
    ci_setup.adapt_ci(root, SOURCE, config, changes)
    return changes


def test_setup_adds_the_local_stack_job_once_and_requires_it(tmp_path: Path) -> None:
    import ci_jobs
    import local_stack
    import workflow_blocking

    config = _project(tmp_path, "supabase/config.toml")
    workflow = _adapt(tmp_path, config)[".github/workflows/hard-eng.yml"]
    jobs = yaml.safe_load(workflow)["jobs"]
    steps = jobs["local-stack"]["steps"]
    assert [step.get("id") for step in steps] == [None, "impact", None, "changed", None]
    assert steps[-1]["run"].endswith(" -- sh scripts/local-stack.sh e2e\n")
    assert steps[-1]["if"] == (
        "steps.impact.outputs.proven != 'true' && steps.changed.outputs.run == 'true'"
    )
    assert jobs["local-stack"]["timeout-minutes"] == 20
    assert jobs["local-stack"]["env"] == jobs["hard-eng"]["env"]
    assert ci_jobs.runs_whole_check(yaml.safe_load(workflow))
    assert (
        workflow_blocking.workflow_hits(".github/workflows/hard-eng.yml", workflow)
        == []
    )
    assert _checks(config) == ["hard-eng", "local-stack"]
    texts = {".github/workflows/hard-eng.yml": workflow}
    assert local_stack.runs_local_e2e(list(texts), texts)
    (tmp_path / ".github/workflows/hard-eng.yml").write_text(workflow)
    assert ".github/workflows/hard-eng.yml" not in _adapt(tmp_path, config)


def test_no_second_job_beside_one_that_runs_the_stack_or_the_suite(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    config = _project(tmp_path, "supabase/config.toml")
    _write(
        tmp_path,
        ".github/workflows/e2e.yml",
        "jobs:\n  e2e:\n    steps:\n      - run: sh scripts/local-stack.sh e2e\n",
    )
    assert "local-stack" not in _adapt(tmp_path, config).get(
        ".github/workflows/hard-eng.yml", ""
    )
    assert _checks(config) == ["hard-eng"]
    _write(
        tmp_path,
        ".github/workflows/e2e.yml",
        "jobs:\n  e2e:\n    steps:\n      - run: bun run test:e2e\n",
    )
    _write(tmp_path, "package.json", '{"scripts": {"test:e2e": "playwright test"}}\n')
    assert "local-stack" not in _adapt(tmp_path, config).get(
        ".github/workflows/hard-eng.yml", ""
    )
    assert "make it run `sh scripts/local-stack.sh e2e`" in capsys.readouterr().err
    assert _checks(config) == ["hard-eng"]


def test_a_new_workflow_gets_the_job_too(tmp_path: Path) -> None:
    config = _project(tmp_path, "appwrite.config.json")
    (tmp_path / ".github/workflows/hard-eng.yml").unlink()
    workflow = _adapt(tmp_path, config)[".github/workflows/hard-eng.yml"]
    assert "sh scripts/local-stack.sh e2e" in workflow
    assert yaml.safe_load(workflow)["jobs"]["local-stack"]["timeout-minutes"] == 20


def test_setup_leaves_the_workflow_alone_without_a_backend(tmp_path: Path) -> None:
    config = _project(tmp_path, None)
    workflow = _adapt(tmp_path, config).get(
        ".github/workflows/hard-eng.yml", WORKFLOW_TEMPLATE.read_text()
    )
    assert "local-stack" not in workflow
    assert _checks(config) == ["hard-eng"]


def test_the_job_runs_only_when_backend_environment_or_app_files_change(
    tmp_path: Path,
) -> None:
    import local_stack_setup

    _project(tmp_path, "supabase/config.toml")
    base = _git(tmp_path, "rev-parse", "HEAD")
    _write(tmp_path, "docs/guide.md", "# Guide\n")
    _write(tmp_path, ".hooks/note.txt", "x\n")
    _git(tmp_path, "add", "-A")
    _git(tmp_path, "commit", "-q", "-m", "docs")
    assert local_stack_setup.needs_stack(tmp_path, base) is False
    for changed in ("environments/local.json", "supabase/config.toml", "src/app.ts"):
        _write(tmp_path, changed, '{"apiUrl": "http://127.0.0.1:2"}\n')
        _git(tmp_path, "add", "-A")
        _git(tmp_path, "commit", "-q", "-m", changed)
        assert local_stack_setup.needs_stack(tmp_path, base) is True
        base = _git(tmp_path, "rev-parse", "HEAD")
    assert local_stack_setup.needs_stack(tmp_path, "0" * 40) is True
