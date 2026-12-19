"""Tests for #1536: a failed local-stack E2E job keeps its recording, and the check that asks for it."""

from __future__ import annotations

from pathlib import Path

import env_config
import pytest
from ci_secret_upload import secret_upload_hits
from test_local_stack import (
    README,
    SUPABASE_SCRIPT,
    WORKFLOW,
    _complete,
    _hosted_app,
    _write,
)

UPLOAD = (
    "      - if: failure()\n"
    "        uses: actions/upload-artifact@043fb46d1a93c77aae656e7c1c64a875d1fc6a0a # v7.0.1\n"
    "        with:\n"
    "          name: e2e-recording\n"
    "          path: {path}\n"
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
        ("github", WORKFLOW),
        ("github", WORKFLOW + UPLOAD.format(path="test-results").replace("failure()", "success()")),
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
        ("github", WORKFLOW + UPLOAD.format(path="test-results")),
        ("github", WORKFLOW + UPLOAD.format(path="web/test-results")),
        ("gitlab", GITLAB + "  artifacts:\n    when: on_failure\n    paths:\n      - test-results\n"),
        ("gitlab", GITLAB + "  artifacts:\n    when: always\n    paths: [playwright-report]\n"),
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
        ("github", WORKFLOW + UPLOAD.format(path="${{ env.OUT }}"), "cannot read"),
        ("gitlab", GITLAB + "  artifacts:\n    when: on_failure\n    paths: [$OUT]\n", "cannot read"),
        ("github", WORKFLOW + UPLOAD.format(path="dist"), "holds no E2E output folder"),
        ("github", "jobs: [\n  run: sh scripts/local-stack.sh e2e\n  sh scripts/local-stack.sh stop\n", "cannot read"),
        ("gitlab", "local-stack: [\n  - sh scripts/local-stack.sh e2e\n  - sh scripts/local-stack.sh stop\n", "cannot read"),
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
    workflow = WORKFLOW.replace(
        "      - run: sh scripts/local-stack.sh e2e\n",
        "      - run: sh scripts/local-stack.sh e2e\n"
        "        env:\n          API_KEY: ${{ secrets.API_KEY }}\n",
    ) + UPLOAD.format(path="test-results")
    assert secret_upload_hits(".github/workflows/hard-eng.yml", workflow)
    found = _recording(_github(tmp_path / "github", workflow))
    assert len(found) == 1, found
    assert "reads API_KEY" in found[0]
    assert "move the steps that read it to a job that uploads nothing" in found[0]
    pipeline = GITLAB.replace(
        "    - sh scripts/local-stack.sh e2e\n",
        '    - curl --user "app:$API_KEY" https://example.com\n'
        "    - sh scripts/local-stack.sh e2e\n",
    ) + "  artifacts:\n    when: on_failure\n    paths: [test-results]\n"
    assert secret_upload_hits(".gitlab-ci.yml", pipeline)
    found = _recording(_gitlab(tmp_path / "gitlab", pipeline))
    assert len(found) == 1, found
    assert "reads $API_KEY" in found[0]
    assert "move the steps that read it to a job that uploads nothing" in found[0]
