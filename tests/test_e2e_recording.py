"""Tests for #1536: a failed local-stack E2E job keeps its recording, and the check that asks for it."""

from __future__ import annotations

import json
import re
from pathlib import Path

import env_config
import pytest
from ci_secret_upload import secret_upload_hits
from test_local_stack import (
    BARE_WORKFLOW,
    KEPT,
    README,
    SUPABASE_SCRIPT,
    UPLOAD_STEP,
    _complete,
    _hosted_app,
    _write,
)
from test_local_stack_setup import (
    _adapt,
    _git,
    _gitlab_project,
    _gitlab_setup,
    _project,
)

GITLAB = (
    "local-stack:\n  script:\n    - sh scripts/local-stack.sh e2e\n"
    "  after_script:\n    - sh scripts/local-stack.sh stop\n"
)


def _recording(root: Path) -> list[str]:
    return [
        hit
        for hit in env_config.env_config_findings(root)
        if " job local-stack " in hit or "cannot read it as" in hit
    ]


def _github(tmp_path: Path, workflow: str) -> Path:
    tmp_path.mkdir(parents=True, exist_ok=True)
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    _complete(root, SUPABASE_SCRIPT, {".github/workflows/hard-eng.yml": workflow})
    return root


def _gitlab(tmp_path: Path, pipeline: str) -> Path:
    tmp_path.mkdir(parents=True, exist_ok=True)
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    _write(root, "package.json", '{"scripts": {"test:e2e": "playwright test"}}\n')
    _write(root, "scripts/local-stack.sh", SUPABASE_SCRIPT)
    _write(root, "README.md", README)
    _write(root, ".gitlab-ci.yml", pipeline)
    return root


@pytest.mark.parametrize(
    ("kind", "text"),
    [
        ("github", BARE_WORKFLOW),
        (
            "github",
            BARE_WORKFLOW
            + UPLOAD_STEP.format(path="test-results").replace("failure()", "success()"),
        ),
        ("gitlab", GITLAB),
        ("gitlab", GITLAB + "  artifacts:\n    paths:\n      - test-results\n"),
    ],
)
def test_a_job_without_the_upload_gets_the_finding(
    tmp_path: Path, kind: str, text: str
) -> None:
    root = (_github if kind == "github" else _gitlab)(tmp_path, text)
    found = _recording(root)
    assert len(found) == 1, found
    assert "job local-stack runs `sh scripts/local-stack.sh e2e`" in found[0]
    assert "keeps no recording when it fails" in found[0]
    assert "python3 .hooks/hard-eng.py local-stack write" in found[0]
    assert "test-results" in found[0]


@pytest.mark.parametrize(
    ("kind", "text"),
    [
        ("github", BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results")),
        ("github", BARE_WORKFLOW + UPLOAD_STEP.format(path="web/test-results")),
        (
            "gitlab",
            GITLAB
            + "  artifacts:\n    when: on_failure\n    paths:\n      - test-results\n",
        ),
        (
            "gitlab",
            GITLAB + "  artifacts:\n    when: always\n    paths: [playwright-report]\n",
        ),
    ],
)
def test_a_job_with_the_upload_on_failure_passes(
    tmp_path: Path, kind: str, text: str
) -> None:
    root = (_github if kind == "github" else _gitlab)(tmp_path, text)
    assert env_config.env_config_findings(root) == []


@pytest.mark.parametrize(
    ("kind", "text", "why"),
    [
        (
            "github",
            BARE_WORKFLOW + UPLOAD_STEP.format(path="${{ env.OUT }}"),
            "cannot read",
        ),
        (
            "gitlab",
            GITLAB + "  artifacts:\n    when: on_failure\n    paths: [$OUT]\n",
            "cannot read",
        ),
        (
            "github",
            BARE_WORKFLOW + UPLOAD_STEP.format(path="dist"),
            "holds no E2E output folder",
        ),
        (
            "github",
            "jobs: [\n  run: sh scripts/local-stack.sh e2e\n  sh scripts/local-stack.sh stop\n",
            "cannot read",
        ),
        (
            "gitlab",
            "local-stack: [\n  - sh scripts/local-stack.sh e2e\n  - sh scripts/local-stack.sh stop\n",
            "cannot read",
        ),
    ],
)
def test_a_job_whose_upload_path_cannot_be_read_gets_the_finding(
    tmp_path: Path, kind: str, text: str, why: str
) -> None:
    root = (_github if kind == "github" else _gitlab)(tmp_path, text)
    found = _recording(root)
    assert len(found) == 1, found
    assert why in found[0], found


def test_a_job_that_reads_a_project_secret_is_still_refused(tmp_path: Path) -> None:
    workflow = BARE_WORKFLOW.replace(
        "      - run: sh scripts/local-stack.sh e2e\n",
        "      - run: sh scripts/local-stack.sh e2e\n"
        "        env:\n          API_KEY: ${{ secrets.API_KEY }}\n",
    ) + UPLOAD_STEP.format(path="test-results")
    assert secret_upload_hits(".github/workflows/hard-eng.yml", workflow)
    found = _recording(_github(tmp_path / "github", workflow))
    assert len(found) == 1, found
    assert "reads API_KEY" in found[0]
    assert "move the steps that read it to a job that uploads nothing" in found[0]
    pipeline = (
        GITLAB.replace(
            "    - sh scripts/local-stack.sh e2e\n",
            '    - curl --user "app:$API_KEY" https://example.com\n'
            "    - sh scripts/local-stack.sh e2e\n",
        )
        + KEPT
    )
    assert secret_upload_hits(".gitlab-ci.yml", pipeline)
    found = _recording(_gitlab(tmp_path / "gitlab", pipeline))
    assert len(found) == 1, found
    assert "reads $API_KEY" in found[0]
    assert "move the steps that read it to a job that uploads nothing" in found[0]


PLAYWRIGHT = (
    '{{"scripts": {{"dev": "vite", "test:e2e": "{script}"}}, '
    '"devDependencies": {{"@playwright/test": "1.57.0"}}}}\n'
)


@pytest.mark.parametrize(
    ("script", "flags"),
    [
        ("playwright test", True),
        ("bunx playwright test --project=chromium", True),
        ("playwright test && echo done", False),
        ("vitest run e2e", False),
    ],
)
def test_the_generated_playwright_command_keeps_a_trace_of_a_failed_first_run(
    tmp_path: Path, script: str, flags: bool
) -> None:
    import local_stack_setup

    _git(tmp_path, "init", "-q")
    _write(tmp_path, "package.json", PLAYWRIGHT.format(script=script))
    _git(tmp_path, "add", "-A")
    line = local_stack_setup.e2e_line(tmp_path)[0]
    assert line is not None
    keep = " --trace=retain-on-failure --output=test-results"
    assert line.endswith("exec bun run test:e2e" + (keep if flags else "")), line


def test_the_generated_github_job_uploads_its_recording_and_passes_both_checks(
    tmp_path: Path,
) -> None:
    import local_stack
    import workflow_blocking
    import yaml
    from shards import UPLOAD as PIN

    config = _project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "web/package.json", PLAYWRIGHT.format(script="playwright test"))
    _git(tmp_path, "add", "-A")
    name = ".github/workflows/hard-eng.yml"
    workflow = _adapt(tmp_path, config)[name]
    steps = yaml.safe_load(workflow)["jobs"]["local-stack"]["steps"]
    run = next(
        i for i, s in enumerate(steps) if local_stack.CI_RUN in str(s.get("run"))
    )
    keep = steps[run + 1]
    assert keep["name"] == "Keep the E2E recording of a failed run"
    assert keep["if"] == "failure()"
    assert keep["uses"] == PIN.split(" #")[0]
    assert keep["with"]["path"] == "web/test-results"
    assert steps[run + 2]["run"] == local_stack.CI_STOP
    texts = {name: workflow}
    assert local_stack.recording_findings(list(texts), texts) == []
    assert secret_upload_hits(name, workflow) == []
    assert workflow_blocking.workflow_hits(name, workflow) == []


def test_the_generated_gitlab_job_keeps_its_recording_and_passes_both_checks(
    tmp_path: Path,
) -> None:
    import gitlab_ci
    import local_stack
    import yaml
    from ci_secret_upload import gitlab_default, gitlab_job_reads

    config = _gitlab_project(tmp_path, "supabase/config.toml")
    _write(tmp_path, "package.json", PLAYWRIGHT.format(script="playwright test"))
    _git(tmp_path, "add", "-A")
    pipeline = _gitlab_setup(tmp_path, config)[".gitlab-ci.yml"]
    data = yaml.safe_load(pipeline)
    job = data["local-stack"]
    assert job.get("artifacts") == {"when": "on_failure", "paths": ["test-results"]}
    assert gitlab_job_reads(data, job, gitlab_default(data)) == []
    (script,) = job["script"]
    assert not re.search(r"\$\{?(?:GH|GITHUB)_TOKEN", script)
    lines = script.splitlines()
    unset = next(i for i, line in enumerate(lines) if line.startswith("unset "))
    run = next(i for i, line in enumerate(lines) if local_stack.CI_RUN in line)
    install = next(
        i for i, line in enumerate(lines) if "mise --no-config install" in line
    )
    assert install < unset < run
    assert set(lines[unset].split()[1:]) >= {
        "GITHUB_TOKEN",
        "GH_TOKEN",
        "MISE_GITHUB_TOKEN",
        "GITHUB_API_TOKEN",
    }
    texts = {".gitlab-ci.yml": pipeline}
    assert local_stack.recording_findings(list(texts), texts) == []
    assert secret_upload_hits(".gitlab-ci.yml", pipeline) == []
    assert gitlab_ci.gitlab_workflow_hits(".gitlab-ci.yml", pipeline) == []


def test_the_printed_step_of_each_finding_works(tmp_path: Path) -> None:
    import gitlab_ci
    import local_stack
    import local_stack_setup
    import workflow_blocking

    name = ".github/workflows/hard-eng.yml"
    installed = tmp_path / "installed"
    installed.mkdir()
    config = _project(installed, "supabase/config.toml")
    _write(installed, "package.json", PLAYWRIGHT.format(script="playwright test"))
    _write(installed, "scripts/local-stack.sh", "#!/bin/sh\n")
    _git(installed, "add", "-A")
    current = _adapt(installed, config)[name]
    step = current.index(local_stack_setup.KEEP_NAME)
    old = current[:step] + current[current.index(local_stack_setup.STOP_NAME) :]
    _write(installed, name, old)
    _write(installed, "hard-eng.gates.json", json.dumps(config))
    (hit,) = local_stack.recording_findings([name], {name: old})
    assert "keeps no recording when it fails" in hit
    assert f"run `{local_stack.WRITE_RUN}`" in hit
    local_stack_setup.write_command(installed)
    fixed = (installed / name).read_text()
    assert fixed == current
    assert local_stack.recording_findings([name], {name: fixed}) == []
    assert secret_upload_hits(name, fixed) == []
    assert workflow_blocking.workflow_hits(name, fixed) == []
    gitlab = tmp_path / "gitlab"
    gitlab.mkdir()
    config = _gitlab_project(gitlab, "supabase/config.toml")
    _write(gitlab, "package.json", PLAYWRIGHT.format(script="playwright test"))
    _write(gitlab, "scripts/local-stack.sh", "#!/bin/sh\n")
    _write(gitlab, "hard-eng.gates.json", json.dumps(config))
    _git(gitlab, "add", "-A")
    pipeline = _gitlab_setup(gitlab, config)[".gitlab-ci.yml"]
    kept = "  artifacts:\n    when: on_failure\n    paths:\n      - test-results\n"
    _write(gitlab, ".gitlab-ci.yml", pipeline.replace(kept, ""))
    texts = {".gitlab-ci.yml": (gitlab / ".gitlab-ci.yml").read_text()}
    (hit,) = local_stack.recording_findings(list(texts), texts)
    assert f"run `{local_stack.WRITE_RUN}`" in hit
    local_stack_setup.write_command(gitlab)
    texts = {".gitlab-ci.yml": (gitlab / ".gitlab-ci.yml").read_text()}
    assert local_stack.recording_findings(list(texts), texts) == []
    assert secret_upload_hits(".gitlab-ci.yml", texts[".gitlab-ci.yml"]) == []
    assert (
        gitlab_ci.gitlab_workflow_hits(".gitlab-ci.yml", texts[".gitlab-ci.yml"]) == []
    )
    own = BARE_WORKFLOW.replace("name: Hard Eng", "name: E2E")
    (hit,) = local_stack.recording_findings([name], {name: own})
    assert (
        "`if: failure()`, `uses: actions/upload-artifact` and `with: path: test-results`"
        in hit
    )
    added = own + UPLOAD_STEP.format(path="test-results")
    assert local_stack.recording_findings([name], {name: added}) == []
    assert secret_upload_hits(name, added) == []


def test_no_ci_file_changed_means_no_recording_work(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_stack
    import whole_project

    calls: list[list[str]] = []

    def spy(names: list[str], texts: dict[str, str]) -> list[str]:
        calls.append(names)
        return []

    monkeypatch.setattr(local_stack, "recording_findings", spy)

    def local(changed: set[str] | None) -> bool:
        return changed is None

    monkeypatch.setattr(whole_project, "whole_scan", local)
    root = _github(tmp_path, BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results"))
    whole_project.whole_kinds(root, {"src/app.ts", "package.json", "README.md"})
    assert calls == []
    whole_project.whole_kinds(root, {".github/workflows/hard-eng.yml"})
    assert len(calls) == 1
    whole_project.whole_kinds(root)
    assert len(calls) == 2
