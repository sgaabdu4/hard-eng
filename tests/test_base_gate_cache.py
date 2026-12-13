"""Tests for carrying merged PR/MR gate caches onto the base branch (#1250)."""

from __future__ import annotations

import io
import json
import urllib.request
import zipfile
from http.client import HTTPMessage
from pathlib import Path

import ci_jobs
import ci_usage
import forge
import gitlab_ci
import gitlab_ship
import gitlab_tools
import https_open
import pytest
import shards
import shipping
import yaml
from ci_setup import configure_ci
from conftest import SOURCE, WORKFLOW_TEMPLATE
from test_gitlab_ci import _git, _init_repo, _shipping_gates
from test_shard_workflow import (
    OLD_PATH,
    RUNS,
    _assert_migrates_once,
    generated,
    installed,
    rewritten,
    step_text,
    suite_config,
)


def test_workflow_shares_pr_gate_cache_and_saves_carried_base_cache(
    tmp_path: Path,
) -> None:
    pinned = shards.UPLOAD.partition(" #")[0]
    save_if = (
        "((always() && steps.impact.outputs.proven != 'true'"
        " && steps.impact.outputs.docs_only != 'true')"
        " || steps.impact.outputs.base_cache == 'true')"
        " && steps.impact.outputs.gate_store != 'kept'"
    )
    share_if = (
        "((steps.impact.outputs.proven != 'true'"
        " && steps.impact.outputs.docs_only != 'true')"
        " || steps.impact.outputs.base_cache == 'true')"
        " && steps.impact.outputs.gate_store != 'kept'"
    )
    own = yaml.safe_load((SOURCE / OLD_PATH).read_text())
    template = yaml.safe_load(WORKFLOW_TEMPLATE.read_text())
    one = yaml.safe_load(generated(tmp_path, SOURCE, suite_config(None)))
    split = yaml.safe_load(generated(tmp_path, SOURCE, suite_config(3)))
    for workflow in (template, own, one, split):
        assert workflow["permissions"]["actions"] == "read"
    for job in (
        template["jobs"]["hard-eng"],
        own["jobs"]["checks"],
        one["jobs"]["hard-eng"],
        split["jobs"]["checks"],
    ):
        steps = job["steps"]
        names = [step.get("name") for step in steps]
        save = steps[names.index("Save the record of passed gates")]
        assert save["if"] == save_if
        share = steps[names.index("Save the record of passed gates") + 1]
        assert share["name"] == "Share the record of passed gates with the base branch"
        assert share["if"] == share_if
        assert share["uses"] == pinned
        assert share["with"] == {
            "name": "hard-eng-gates-${{ runner.os }}",
            "path": ".git/hard-eng/gate-cache",
            "include-hidden-files": True,
            "retention-days": 3,
            "overwrite": True,
            "if-no-files-found": "ignore",
        }
    assert not any(
        step.get("name") == "Share the record of passed gates with the base branch"
        for step in split["jobs"]["tests"]["steps"]
    )


@pytest.mark.parametrize("shard_count", [None, 3])
def test_installed_workflow_gains_base_gate_cache_sharing_and_actions_read(
    tmp_path: Path, shard_count: int | None
) -> None:
    current = generated(tmp_path, SOURCE, suite_config(shard_count))
    old_save = f"        if: always() && {RUNS}\n"
    new_save = (
        "        if: ((always() && steps.impact.outputs.proven != 'true'"
        " && steps.impact.outputs.docs_only != 'true')"
        " || steps.impact.outputs.base_cache == 'true')"
        " && steps.impact.outputs.gate_store != 'kept'\n"
    )
    actions_line = (
        "  actions: read # Carry the merged PR's gate cache onto the base branch.\n"
    )
    older = (
        current.replace(actions_line, "", 1)
        .replace(new_save, old_save)
        .replace(
            step_text(current, "Share the record of passed gates with the base branch"),
            "",
        )
    )
    _assert_migrates_once(tmp_path, older, current, shard_count)
    custom = current.replace("hard-eng-gates-${{ runner.os }}-", "app-gates-")
    custom_old = (
        custom.replace(actions_line, "", 1)
        .replace(new_save, old_save)
        .replace(
            step_text(custom, "Share the record of passed gates with the base branch"),
            "",
        )
    )
    project = installed(tmp_path, custom_old)
    assert rewritten(project, suite_config(shard_count)) == custom

    wrapped_old = older.replace(
        old_save,
        f"        if: ${{{{ always() && {RUNS} }}}}\n",
    )
    wrapped_migrated = rewritten(
        installed(tmp_path, wrapped_old), suite_config(shard_count)
    )
    assert (
        "        if: ${{ ((always() && steps.impact.outputs.proven != 'true'"
        " && steps.impact.outputs.docs_only != 'true')"
        " || steps.impact.outputs.base_cache == 'true')"
        " && steps.impact.outputs.gate_store != 'kept' }}\n" in wrapped_migrated
    )
    custom_owned = (
        "name: Own\non:\n  pull_request:\npermissions:\n  contents: read\n"
        "jobs:\n  ci:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ok\n"
    )
    custom_changes: dict[str, str] = {}
    configure_ci(
        installed(tmp_path, custom_owned),
        SOURCE,
        suite_config(shard_count),
        custom_changes,
    )
    assert OLD_PATH not in custom_changes


def test_gitlab_job_uploads_gate_cache_artifact_for_base_carry(
    tmp_path: Path,
) -> None:
    repo = _init_repo(tmp_path / "gl-art", "https://gitlab.com/acme/app.git")
    one = yaml.safe_load(
        gitlab_ci.render_gitlab_ci(repo, _shipping_gates(), "main", 180)
    )
    split = yaml.safe_load(
        gitlab_ci.render_gitlab_ci(repo, _shipping_gates(shards=4), "main", 180)
    )
    expected = {
        "when": "always",
        "expire_in": "3 days",
        "paths": ["**/fallow.json", ".git/hard-eng/gate-cache"],
    }
    assert one["hard-eng"]["artifacts"] == expected
    assert split["hard-eng-checks"]["artifacts"] == expected
    assert (
        ".git/hard-eng/gate-cache" not in split["hard-eng-tests"]["artifacts"]["paths"]
    )


def _gitlab_artifact_zip() -> bytes:
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        archive.writestr(".git/hard-eng/gate-cache/entry.json", '{"format": 1}')
        archive.writestr(
            ".git/hard-eng/gate-cache/hard-eng-gate-times.json",
            '{"./s": {"passes": [1.0]}}',
        )
        archive.writestr("coverage/fallow.json", "{}")
        archive.writestr(".git/hard-eng/gate-cache/../../evil.txt", "bad")
        link = zipfile.ZipInfo(".git/hard-eng/gate-cache/link")
        link.external_attr = 0o120777 << 16
        archive.writestr(link, "/etc/passwd")
    return buffer.getvalue()


def _gitlab_fail_bytes(_endpoint: str, _desc: str) -> bytes | None:
    pytest.fail("shard must not download MR gate cache")


def _gitlab_expired_bytes(_endpoint: str, _desc: str) -> bytes | None:
    raise shipping.ShippingError("artifact expired")


def test_proven_gitlab_base_push_carries_mr_gate_cache_artifact(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    repo = _init_repo(tmp_path / "gl-carry", "https://gitlab.com/acme/app.git")
    base = _git(repo, "rev-parse", "HEAD")
    (repo / "hard-eng.gates.json").write_text(json.dumps(_shipping_gates()))
    _git(repo, "add", "hard-eng.gates.json")
    _git(repo, "commit", "-m", "gates")
    head = _git(repo, "rev-parse", "HEAD")
    for name, value in (
        ("GITLAB_CI", "true"),
        ("GITHUB_ACTIONS", ""),
        ("CI_PIPELINE_SOURCE", "push"),
        ("CI_COMMIT_BRANCH", "main"),
        ("CI_PROJECT_PATH", "acme/app"),
        ("CI_SERVER_HOST", "gitlab.com"),
    ):
        monkeypatch.setenv(name, value)
    jobs: list[dict[str, object]] = [
        {"id": 77, "name": "hard-eng-checks", "status": "success"},
        {"id": 99, "name": "hard-eng", "status": "success"},
    ]

    def api_items(
        _root: Path, endpoint: str, *_args: object, **_kw: object
    ) -> list[dict[str, object]]:
        if endpoint.endswith("/merge_requests"):
            return [{"iid": 5, "state": "merged", "target_branch": "main", "sha": head}]
        if endpoint.endswith("/pipelines"):
            return [{"id": 42, "sha": head, "status": "success"}]
        if "/pipelines/42/jobs" in endpoint:
            return jobs
        raise AssertionError(endpoint)

    def ok_checks(*_args: object, **_kw: object) -> None:
        return None

    archive_bytes = _gitlab_artifact_zip()

    def ok_bytes(endpoint: str, _desc: str) -> bytes | None:
        return archive_bytes if endpoint.endswith("/jobs/77/artifacts") else None

    monkeypatch.setattr(gitlab_tools, "glab_api_items", api_items)
    monkeypatch.setattr(gitlab_ship, "glab_api_items", api_items)
    monkeypatch.setattr(gitlab_ship, "gitlab_checks", ok_checks)
    monkeypatch.setattr(forge, "gitlab_ci_api_bytes", ok_bytes, raising=False)

    def prove(ref: str, **_kwargs: object) -> bool:
        return ci_usage.reused_check(repo, ref)

    assert ci_jobs.impact_outputs(repo, base, prove, ci_jobs.NO_LANGUAGES) == 0
    assert "proven=true" in capsys.readouterr().out.splitlines()
    cache = repo / ".git/hard-eng/gate-cache"
    assert (cache / "entry.json").read_text() == '{"format": 1}'
    assert (cache / "hard-eng-gate-times.json").is_file()
    assert not (cache / "link").exists()
    assert not (repo / ".git/evil.txt").exists()
    assert not (repo / "coverage/fallow.json").exists()

    monkeypatch.setattr(
        forge, "gitlab_ci_api_bytes", _gitlab_expired_bytes, raising=False
    )
    assert ci_jobs.impact_outputs(repo, base, prove, ci_jobs.NO_LANGUAGES) == 0
    assert "proven=true" in capsys.readouterr().out.splitlines()

    monkeypatch.setenv("CI_NODE_INDEX", "1")
    monkeypatch.setattr(forge, "gitlab_ci_api_bytes", _gitlab_fail_bytes, raising=False)
    assert ci_jobs.impact_outputs(repo, base, prove, ci_jobs.NO_LANGUAGES) == 0


def test_https_redirect_strips_ci_credentials_across_origins() -> None:
    handler = https_open._SameOriginAuthRedirectHandler()
    req = urllib.request.Request(
        "https://gitlab.example.com/api/v4/projects/1/jobs/77/artifacts",
        headers={
            "PRIVATE-TOKEN": "secret-private",
            "JOB-TOKEN": "secret-job",
            "Authorization": "Bearer secret-auth",
            "Accept": "application/octet-stream",
        },
    )
    empty = io.BytesIO()
    headers = HTTPMessage()

    same = handler.redirect_request(
        req,
        empty,
        302,
        "Found",
        headers,
        "https://gitlab.example.com/api/v4/projects/1/jobs/77/artifacts/download",
    )
    assert same is not None
    assert same.get_header("Private-token") == "secret-private"
    assert same.get_header("Job-token") == "secret-job"

    cross = handler.redirect_request(
        req,
        empty,
        302,
        "Found",
        headers,
        "https://storage.googleapis.com/bucket/artifact.zip",
    )
    assert cross is not None
    assert cross.get_header("Private-token") is None
    assert cross.get_header("Job-token") is None
    assert cross.get_header("Authorization") is None
    assert cross.get_header("Accept") == "application/octet-stream"

    with pytest.raises(ValueError, match="Only https URLs"):
        handler.redirect_request(
            req, empty, 302, "Found", headers, "http://cdn.example.com/artifact.zip"
        )
