"""Tests for GitLab MR shipping, pr-text, update-pr, ci-usage, stale_updates, and UI uploads."""

from __future__ import annotations

import dataclasses
import json
import subprocess
from collections.abc import Callable
from pathlib import Path

import ci_usage
import forge
import gitlab_ship
import gitlab_tools
import merge_landing
import pr_text
import pytest
import ship_actions
import ship_evidence
import shipping
import update_pr
from conftest import plan_document

VALID_BODY = """## Summary
- Add GitLab shipping support.

## Before and after

**Before**
```mermaid
flowchart TD
  A["Old flow"] --> B["Stop"]
```

**After**
```mermaid
flowchart TD
  A["New flow"] --> B["Ship"]
```

Not checked: None — unit test fixture.
Undo: Revert the commit on main.
"""


def _git(cwd: Path, *args: str) -> str:
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def _make_gitlab_repo(tmp_path: Path, remote_url: str) -> tuple[Path, str, str]:
    bare = tmp_path / "origin.git"
    subprocess.run(
        ["git", "init", "--bare", "-b", "main", str(bare)],
        check=True,
        capture_output=True,
    )
    repo = tmp_path / "work"
    repo.mkdir()
    _git(repo, "init", "-b", "main")
    _git(repo, "config", "user.name", "Test")
    _git(repo, "config", "user.email", "test@example.com")
    gates: dict[str, object] = {
        "shared": list[object](),
        "packages": list[object](),
        "shipping": {
            "base": "main",
            "checks": ["hard-eng"],
            "ui_paths": list[str](),
            "ci_seconds": 180,
            "pre_push_seconds": 180,
            "delivery": list[object](),
        },
    }
    (repo / "hard-eng.gates.json").write_text(json.dumps(gates, indent=2) + "\n")
    (repo / "app.py").write_text("VALUE = 1\n")
    _git(repo, "add", ".")
    _git(repo, "commit", "-m", "base")
    _git(repo, "remote", "add", "origin", str(bare))
    _git(repo, "push", "-u", "origin", "main")
    base_sha = _git(repo, "rev-parse", "HEAD")

    _git(repo, "checkout", "-b", "feat/gitlab")
    (repo / "app.py").write_text("VALUE = 2\n")
    _git(repo, "add", "app.py")
    _git(repo, "commit", "-m", "feat")
    head_sha = _git(repo, "rev-parse", "HEAD")
    _git(repo, "remote", "set-url", "origin", remote_url)
    return repo, base_sha, head_sha


def _fake_mr(
    base_sha: str,
    head_sha: str,
    *,
    state: str = "opened",
    draft: bool = False,
    detailed_merge_status: str = "mergeable",
    has_conflicts: bool = False,
    body: str = VALID_BODY,
    merge_commit_sha: str | None = None,
    source_pid: int = 10,
    target_pid: int = 10,
) -> dict[str, object]:
    return {
        "iid": 19,
        "state": state,
        "draft": draft,
        "source_branch": "feat/gitlab",
        "target_branch": "main",
        "sha": head_sha,
        "source_project_id": source_pid,
        "target_project_id": target_pid,
        "description": body,
        "detailed_merge_status": detailed_merge_status,
        "has_conflicts": has_conflicts,
        "merged_at": "2026-11-28T12:00:00Z" if state == "merged" else None,
        "merge_commit_sha": merge_commit_sha,
        "squash_commit_sha": None,
        "diff_refs": {"base_sha": base_sha},
        "web_url": "https://git.corp.example/org/sub/repo/-/merge_requests/19",
        "title": "Add GitLab support",
    }


def _api_router(
    responses: dict[str, object],
    calls: list[tuple[str, ...]],
    *,
    on_merge: Callable[[], None] | None = None,
    dynamic_mr: Callable[[], dict[str, object]] | None = None,
    mr_key: str = "",
) -> Callable[..., str]:
    def fake_glab(
        _root: Path, *args: str, hostname: str | None = None, timeout: float = 30.0
    ) -> str:
        del timeout
        calls.append((hostname or "", *args))
        if args[:2] == ("mr", "merge"):
            if on_merge is not None:
                on_merge()
            return "Merged"
        endpoint = args[-1]
        if dynamic_mr is not None and endpoint == mr_key:
            return json.dumps(dynamic_mr())
        for key, value in responses.items():
            if endpoint == key or endpoint.startswith(key + "?"):
                return value if isinstance(value, str) else json.dumps(value)
        raise AssertionError(f"Unexpected glab call: {args!r}")

    return fake_glab


def _bytes_router(
    responses: dict[tuple[str | None, str], bytes],
    calls: list[tuple[str, ...]] | None = None,
) -> Callable[..., bytes]:
    def fake_glab_bytes(
        _root: Path,
        endpoint: str,
        *,
        hostname: str | None = None,
        extra: tuple[str, ...] = (),
        timeout: float = 120.0,
    ) -> bytes:
        del timeout
        if calls is not None:
            calls.append((hostname or "", *extra, endpoint))
        assert "--include" in extra
        return responses[(hostname, endpoint)]

    return fake_glab_bytes


def _base_gitlab_responses(
    enc: str, namespace: str, base_sha: str, head_sha: str, pid: int = 100
) -> dict[str, object]:
    return {
        f"projects/{enc}": {
            "id": 10,
            "path_with_namespace": namespace,
            "default_branch": "main",
            "merge_method": "ff",
            "squash_option": "default_off",
            "only_allow_merge_if_pipeline_succeeds": True,
        },
        f"projects/{enc}/merge_requests/19": _fake_mr(base_sha, head_sha),
        f"projects/{enc}/merge_requests/19/commits": [{"id": head_sha}],
        f"projects/{enc}/merge_requests/19/discussions": [
            {"notes": [{"resolvable": True, "resolved": True}]}
        ],
        f"projects/{enc}/repository/compare": {"commits": [], "compare_timeout": False},
        f"projects/{enc}/protected_branches/main": {
            "name": "main",
            "allow_force_push": False,
        },
        f"projects/{enc}/merge_requests/19/pipelines": [
            {
                "id": pid,
                "sha": head_sha,
                "status": "success",
                "source": "merge_request_event",
            }
        ],
        f"projects/{enc}/pipelines/{pid}/jobs": [
            {
                "id": 9001,
                "name": "hard-eng",
                "status": "success",
                "allow_failure": False,
                "duration": 42.0,
                "commit": {"id": head_sha},
            }
        ],
    }


def gitlab_merge_world(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    on_merge: Callable[[dict[str, str]], None] | None = None,
) -> tuple[Path, str, dict[str, str], list[tuple[str, ...]]]:
    """A task repository and a stand-in glab that serves the MR from `state`; the default merge lands."""
    url = "https://git.corp.example/org/sub/repo/-/merge_requests/19"
    repo, base_sha, head_sha = _make_gitlab_repo(
        tmp_path, "https://git.corp.example/org/sub/repo.git"
    )
    enc = "org%2Fsub%2Frepo"
    calls: list[tuple[str, ...]] = []
    state = {"state": "opened", "head": head_sha}
    responses = {
        **_base_gitlab_responses(enc, "org/sub/repo", base_sha, head_sha, pid=501),
        f"projects/{enc}/pipelines": [
            {
                "id": 502,
                "sha": head_sha,
                "status": "success",
                "source": "push",
                "ref": "main",
            }
        ],
        f"projects/{enc}/pipelines/502/jobs": [
            {
                "id": 9002,
                "name": "hard-eng",
                "status": "success",
                "allow_failure": False,
                "duration": 39.0,
                "commit": {"id": head_sha},
            }
        ],
        f"projects/{enc}/merge_requests/19/diffs": [
            {"new_path": "app.py", "old_path": "app.py", "diff": "+VALUE = 2\n"}
        ],
    }
    router = _api_router(
        responses,
        calls,
        on_merge=lambda: (on_merge or (lambda now: now.update(state="merged")))(state),
        dynamic_mr=lambda: _fake_mr(
            base_sha,
            state["head"],
            state=state["state"],
            draft=state.get("draft") == "yes",
            merge_commit_sha=None,
        ),
        mr_key=f"projects/{enc}/merge_requests/19",
    )

    def fake_delivered(
        _root: Path, pull: shipping._PullRequest, _base: str, _url: str
    ) -> str:
        return pull.merge_commit_sha or ""

    monkeypatch.setattr(forge, "glab", router)
    monkeypatch.setattr(merge_landing, "glab", router)
    monkeypatch.setattr(gitlab_ship, "_delivered", fake_delivered)
    return repo, url, state, calls


def test_gitlab_ship_ready_merge_and_delivered_lifecycle(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch)
    head_sha = state["head"]
    shipment = shipping.verify(repo, None, url, "ready")
    assert shipment.method == "rebase"
    assert shipment.head_sha == head_sha
    assert shipment.repository == "org/sub/repo"
    assert shipment.rule_note is None

    delivered = ship_actions.merge(repo, None, shipment, shipment.method)
    assert delivered.merged_sha == head_sha
    merge_calls = [c for c in calls if c[1:3] == ("mr", "merge")]
    assert len(merge_calls) == 1
    assert "--auto-merge=false" in merge_calls[0]
    assert "--yes" in merge_calls[0]
    assert "--sha" in merge_calls[0]
    assert "--skip-ci" not in merge_calls[0]
    assert merge_calls[0][0] == "git.corp.example"


def test_gitlab_ship_from_a_detached_head_names_the_branch_to_check_out(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, url, _, _ = gitlab_merge_world(tmp_path, monkeypatch)
    shipping.git(repo, "switch", "-q", "--detach")
    with pytest.raises(shipping.ShippingError, match="ship from the MR branch: git"):
        shipping.verify(repo, None, url, "ready")


def test_gitlab_ship_rejects_unresolved_discussions_behind_base_budget_and_allow_failure(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    url = "https://gitlab.com/acme/app/-/merge_requests/19"
    repo, base_sha, head_sha = _make_gitlab_repo(
        tmp_path, "https://gitlab.com/acme/app.git"
    )
    enc = "acme%2Fapp"
    base_responses = _base_gitlab_responses(enc, "acme/app", base_sha, head_sha)

    def run_with(overrides: dict[str, object]) -> None:
        merged = {**base_responses, **overrides}
        router = _api_router(merged, [])
        monkeypatch.setattr(forge, "glab", router)
        shipping.verify(repo, None, url, "ready")

    with pytest.raises(shipping.ShippingError, match="unresolved"):
        run_with(
            {
                f"projects/{enc}/merge_requests/19/discussions": [
                    {"notes": [{"resolvable": True, "resolved": False}]}
                ]
            }
        )
    with pytest.raises(shipping.ShippingError, match="behind main"):
        run_with(
            {f"projects/{enc}/repository/compare": {"commits": [{"id": "a" * 40}]}}
        )
    with pytest.raises(shipping.ShippingError, match="allow_failure"):
        run_with(
            {
                f"projects/{enc}/pipelines/100/jobs": [
                    {
                        "id": 1,
                        "name": "hard-eng",
                        "status": "success",
                        "allow_failure": True,
                        "duration": 20.0,
                        "commit": {"id": head_sha},
                    }
                ]
            }
        )
    with pytest.raises(shipping.ShippingError, match="outside the CI budget"):
        run_with(
            {
                f"projects/{enc}/pipelines/100/jobs": [
                    {
                        "id": 1,
                        "name": "hard-eng",
                        "status": "success",
                        "allow_failure": False,
                        "duration": 999.0,
                        "commit": {"id": head_sha},
                    }
                ]
            }
        )
    with pytest.raises(shipping.ShippingError, match="pipelines to succeed"):
        run_with(
            {
                f"projects/{enc}": {
                    "id": 10,
                    "default_branch": "main",
                    "merge_method": "ff",
                    "only_allow_merge_if_pipeline_succeeds": False,
                }
            }
        )
    with pytest.raises(shipping.ShippingError, match="source project does not match"):
        run_with(
            {
                f"projects/{enc}/merge_requests/19": _fake_mr(
                    base_sha, head_sha, source_pid=99, target_pid=10
                )
            }
        )


def test_gitlab_pr_text_update_pr_ci_usage_and_ui_attachments(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    repo, base_sha, head_sha = _make_gitlab_repo(
        tmp_path, "https://gitlab.com/acme/sub/app.git"
    )
    enc = "acme%2Fsub%2Fapp"
    mr_url = "https://gitlab.com/acme/sub/app/-/merge_requests/19"
    responses: dict[str, object] = {
        f"projects/{enc}": {"id": 10, "default_branch": "main"},
        f"projects/{enc}/merge_requests/19": _fake_mr(base_sha, head_sha),
        f"projects/{enc}/merge_requests/19/commits": [{"id": head_sha}],
        f"projects/{enc}/pipelines": [
            {"id": 11, "source": "push"},
            {"id": 12, "source": "merge_request_event"},
        ],
        f"projects/{enc}/pipelines/11/jobs": [
            {"id": 1, "name": "hard-eng", "status": "success", "duration": 60.0}
        ],
        f"projects/{enc}/pipelines/12/jobs": [
            {"id": 2, "name": "hard-eng", "status": "success", "duration": 90.0}
        ],
        f"projects/{enc}/merge_requests": [
            {
                "iid": 20,
                "sha": head_sha,
                "source_project_id": 10,
                "target_project_id": 10,
                "web_url": "https://gitlab.com/acme/sub/app/-/merge_requests/20",
                "title": "Update Hard Eng",
            }
        ],
        f"projects/{enc}/merge_requests/20/pipelines": [{"id": 12, "sha": head_sha}],
    }
    calls: list[tuple[str, ...]] = []
    router = _api_router(responses, calls)
    monkeypatch.setattr(forge, "glab", router)
    monkeypatch.setattr(gitlab_tools, "glab", router)

    assert pr_text.pr_text_command(repo, mr_url) == 0
    assert "PASS pr-text: acme/sub/app!19" in capsys.readouterr().out

    # GitLab CI event check reads CI_MERGE_REQUEST_DESCRIPTION offline.
    monkeypatch.setenv("CI_MERGE_REQUEST_SOURCE_BRANCH_NAME", "feat/gitlab")
    monkeypatch.setenv("CI_MERGE_REQUEST_TARGET_BRANCH_NAME", "main")
    monkeypatch.setenv("CI_MERGE_REQUEST_DESCRIPTION", VALID_BODY)
    assert gitlab_ship.gitlab_event_problem(repo) == 0
    monkeypatch.setenv("CI_MERGE_REQUEST_DESCRIPTION", "too short without mermaid")
    assert gitlab_ship.gitlab_event_problem(repo) == 1

    # ci-usage reports GitLab pipelines and duplicate push/MR jobs.
    assert ci_usage.ci_usage(repo, None, 14, None) == 0
    usage_out = capsys.readouterr().out
    assert "Runs on push and merge_request_event: hard-eng" in usage_out

    # update-pr GitLab check state and --no-merge settle message.
    open_mr = gitlab_tools.gitlab_open_mr(repo, "hard-eng/update")
    assert open_mr is not None
    assert gitlab_tools.gitlab_mr_check_state(repo, open_mr, ["hard-eng"]) == "passing"
    # Failed non-required allow_failure job does not mark update MR failing.
    responses[f"projects/{enc}/pipelines/12/jobs"] = [
        {"id": 2, "name": "hard-eng", "status": "success", "duration": 90.0},
        {"id": 3, "name": "opt-lint", "status": "failed", "allow_failure": True},
    ]
    assert gitlab_tools.gitlab_mr_check_state(repo, open_mr, ["hard-eng"]) == "passing"
    assert (
        gitlab_tools.gitlab_settle_mr(
            repo,
            "https://gitlab.com/acme/sub/app/-/merge_requests/20",
            head_sha,
            "passing",
            False,
            "fix it",
            update_pr.UPDATE_COMMAND,
        )
        == 0
    )
    settle_out = capsys.readouterr().out
    assert "--auto-merge=false" in settle_out
    assert f"--sha {head_sha}" in settle_out

    # GitLab upload attachment URLs pass for matching host and fail for mismatched host.
    h1, h2 = "a" * 32, "b" * 32
    ui_body = (
        f"Before: ![Before](https://gitlab.com/acme/sub/app/uploads/{h1}/before.png)\n"
        f"After: ![After](https://gitlab.com/acme/sub/app/uploads/{h2}/after.png)\n"
    )
    urls = ship_evidence.attachment_urls(
        ui_body, ["web/page.tsx"], ["web/**"], gitlab_host="gitlab.com"
    )
    assert len(urls) == 2
    with pytest.raises(ValueError, match="Before and After"):
        ship_evidence.attachment_urls(
            ui_body, ["web/page.tsx"], ["web/**"], gitlab_host="git.other.example"
        )
    # Custom HTTPS port upload check uses the REST uploads API endpoint and sniffs octet-stream media.
    port_url = f"https://gitlab.corp:8443/acme/sub/app/uploads/{h1}/before.png"
    id_url = f"https://gitlab.com/-/project/42/uploads/{h1}/shot.png"
    bad_url = f"https://gitlab.com/-/project/42/uploads/{h2}/fake.png"
    byte_responses: dict[tuple[str | None, str], bytes] = {
        (
            "gitlab.corp:8443",
            f"projects/acme%2Fsub%2Fapp/uploads/{h1}/before.png",
        ): b"HTTP/2.0 200 OK\r\nContent-Type: image/png\r\nContent-Length: 8\r\n\r\n"
        + b"\x89PNG\r\n\x1a\n",
        (
            "gitlab.com",
            f"projects/42/uploads/{h1}/shot.png",
        ): b"HTTP/2.0 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 40\r\n\r\n\x89PNG\r\n\x1a\n"
        + b"\x00" * 32,
        (
            "gitlab.com",
            f"projects/42/uploads/{h2}/fake.png",
        ): b"HTTP/2.0 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 22\r\n\r\n<html>not a png</html>",
    }
    monkeypatch.setattr(gitlab_ship, "glab_api_bytes", _bytes_router(byte_responses))
    assert gitlab_ship.check_gitlab_attachment(
        repo, port_url, host="gitlab.corp:8443"
    ) == ("image/png", b"\x89PNG\r\n\x1a\n")
    kind, data = gitlab_ship.check_gitlab_attachment(repo, id_url, host="gitlab.com")
    assert kind == "image/png"
    assert data.startswith(b"\x89PNG\r\n\x1a\n")
    with pytest.raises(shipping.ShippingError, match="not image or video"):
        gitlab_ship.check_gitlab_attachment(repo, bad_url, host="gitlab.com")
    body_443 = (
        f"Before: ![Before](https://gitlab.com:443/acme/sub/app/uploads/{h1}/before.png)\n"
        f"After: ![After](https://gitlab.com:443/acme/sub/app/uploads/{h2}/after.png)\n"
    )
    assert (
        len(
            ship_evidence.attachment_urls(
                body_443, ["web/page.tsx"], ["web/**"], gitlab_host="gitlab.com"
            )
        )
        == 2
    )


def test_gitlab_review_fixes_pagination_long_body_uploads_and_merged_results(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, head_sha = _make_gitlab_repo(
        tmp_path, "https://gitlab.com/acme/sub/app.git"
    )
    enc = "acme%2Fsub%2Fapp"
    # B1: paginated NDJSON and concatenated JSON arrays parse cleanly.
    assert forge.parse_paginated_json('{"id": 1}\n{"id": 2}\n', "ndjson") == [
        {"id": 1},
        {"id": 2},
    ]
    assert forge.parse_paginated_json('[{"id": 1}][{"id": 2}]', "concat") == [
        {"id": 1},
        {"id": 2},
    ]
    # M5: gitlab_event_problem reads full >2700-char body and real author via CI API.
    long_body = (
        "## Summary\n"
        + ("- " + ("detail " * 12) + "\n") * 35
        + "\n"
        + VALID_BODY.removeprefix("## Summary\n")
    )
    monkeypatch.setenv("CI_PROJECT_ID", "10")
    monkeypatch.setenv("CI_MERGE_REQUEST_IID", "19")
    monkeypatch.setenv("CI_MERGE_REQUEST_DESCRIPTION", long_body[:2700])

    def fake_long_mr(_ep: str, _desc: str) -> dict[str, object]:
        return {
            "description": long_body,
            "source_branch": "feat/gitlab",
            "target_branch": "main",
            "author": {"username": "real-author"},
        }

    def fake_bot_mr(_ep: str, _desc: str) -> dict[str, object]:
        return {
            "description": "short bot body",
            "source_branch": "renovate/deps",
            "target_branch": "main",
            "author": {"username": "renovate-bot"},
        }

    monkeypatch.setattr(gitlab_tools, "gitlab_ci_api_json", fake_long_mr)
    assert gitlab_ship.gitlab_event_problem(repo) == 0
    monkeypatch.setattr(gitlab_tools, "gitlab_ci_api_json", fake_bot_mr)
    assert gitlab_ship.gitlab_event_problem(repo) == 0
    # Offline truncated description (>=2700 chars) fails closed even if prefix passes.
    monkeypatch.delenv("CI_PROJECT_ID", raising=False)
    monkeypatch.setenv(
        "CI_MERGE_REQUEST_DESCRIPTION",
        VALID_BODY + "\n" + ("- " + ("pad " * 14) + "\n") * 50,
    )
    assert gitlab_ship.gitlab_event_problem(repo) == 1
    # push_only=True rejects non-push (manual/scheduled) pipelines.
    responses_push: dict[str, object] = {
        f"projects/{enc}/pipelines": [
            {"id": 600, "sha": head_sha, "source": "schedule"}
        ]
    }
    monkeypatch.setattr(forge, "glab", _api_router(responses_push, []))
    assert (
        gitlab_ship._pipelines_for_revision(
            repo, "gitlab.com", "acme/sub/app", head_sha, push_only=True, branch="main"
        )[0]
        == []
    )
    # gitlab_open_mr filters by target_branch when base is specified.
    responses_mr: dict[str, object] = {
        f"projects/{enc}/merge_requests": [
            {
                "iid": 21,
                "source_project_id": 10,
                "target_project_id": 10,
                "target_branch": "old-base",
            }
        ]
    }
    monkeypatch.setattr(forge, "glab", _api_router(responses_mr, []))
    assert gitlab_tools.gitlab_open_mr(repo, "hard-eng/update", "main") is None
    assert gitlab_tools.gitlab_open_mr(repo, "hard-eng/update", "old-base") is not None

    # M6: relative GitLab /uploads/ links resolve to full project URLs.
    rel_body = (
        f"Before: ![b](/uploads/{'a' * 32}/before.png)\n"
        f"After: ![a](/uploads/{'b' * 32}/after.png)\n"
    )
    assert ship_evidence.attachment_urls(
        rel_body,
        ["src/App.tsx"],
        ["src/*.tsx"],
        gitlab_host="gitlab.com",
        gitlab_project="acme/sub/app",
    ) == [
        f"https://gitlab.com/acme/sub/app/uploads/{'a' * 32}/before.png",
        f"https://gitlab.com/acme/sub/app/uploads/{'b' * 32}/after.png",
    ]

    # M7 + Minors: merged results pipeline, scheduled pending status, and transient checking flip.
    merged_sha = "d" * 40
    responses: dict[str, object] = {
        f"projects/{enc}": {"id": 10, "default_branch": "main"},
        f"projects/{enc}/merge_requests/19": _fake_mr(base_sha, head_sha),
        f"projects/{enc}/merge_requests/19/commits": [{"id": head_sha}],
        f"projects/{enc}/merge_requests/19/pipelines": [
            {"id": 500, "sha": merged_sha, "ref": "refs/merge-requests/19/merge"}
        ],
        f"projects/{enc}/repository/commits/{merged_sha}": {
            "id": merged_sha,
            "parent_ids": [base_sha, head_sha],
        },
        f"projects/{enc}/pipelines/500/jobs": [
            {
                "id": 9,
                "name": "hard-eng",
                "status": "success",
                "allow_failure": False,
                "duration": 30.0,
                "commit": {"id": merged_sha},
            }
        ],
    }
    monkeypatch.setattr(forge, "glab", _api_router(responses, []))
    policy = shipping.load_policy(repo, required=True)
    assert policy is not None
    gitlab_ship.gitlab_checks(
        repo, "gitlab.com", "acme/sub/app", head_sha, policy, mr_iid=19
    )
    responses[f"projects/{enc}/pipelines/500/jobs"] = [
        {
            "id": 10,
            "name": "hard-eng",
            "status": "scheduled",
            "commit": {"id": merged_sha},
        }
    ]
    with pytest.raises(shipping.PendingCheck):
        gitlab_ship.gitlab_checks(
            repo, "gitlab.com", "acme/sub/app", head_sha, policy, mr_iid=19
        )
    mr_clean, _ = gitlab_ship.fetch_gitlab_pull(repo, "gitlab.com", "acme/sub/app", 19)
    mr_checking = dataclasses.replace(
        mr_clean, mergeable=None, mergeable_state="checking"
    )
    assert gitlab_ship._pull_changed(mr_clean, mr_checking) is False
    mr_conflict = dataclasses.replace(
        mr_clean, mergeable=False, mergeable_state="dirty"
    )
    assert gitlab_ship._pull_changed(mr_clean, mr_conflict) is True


def test_collect_gitlab_usage_fetches_pipeline_jobs_in_parallel(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import threading

    import gitlab_tools

    barrier = threading.Barrier(2, timeout=2)

    def fake_items(
        _root: Path, endpoint: str, _label: str, *, hostname: str | None = None
    ) -> list[dict[str, object]]:
        barrier.wait()
        pid = int(endpoint.split("/pipelines/")[1].split("/")[0])
        return [{"name": f"job-{pid}", "status": "success", "duration": 60.0}]

    monkeypatch.setattr(gitlab_tools, "glab_api_items", fake_items)
    grouped, minutes, counts = gitlab_tools._collect_gitlab_usage(
        tmp_path,
        "gitlab.com",
        "acme%2Fapp",
        [{"id": 1, "source": "push"}, {"id": 2, "source": "merge_request_event"}],
    )
    assert counts["jobs"] == 2
    assert minutes["total"] == 2.0
    assert ("push", "job-1") in grouped and ("merge_request_event", "job-2") in grouped


def test_gitlab_local_body_file_and_mr_multi_error_reporting(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import look
    from test_shipping import _DIAGRAM
    from test_ui_quality import sample_record

    repo, _, _ = _make_gitlab_repo(
        tmp_path / "gl", "https://gitlab.com/acme/sub/app.git"
    )
    gates = json.loads((repo / "hard-eng.gates.json").read_text())
    gates["shipping"]["ui_paths"] = ["src/**"]
    (repo / "hard-eng.gates.json").write_text(json.dumps(gates))
    (repo / "src").mkdir()
    (repo / "src/App.tsx").write_text("export const A = () => <p>old</p>;\n")
    _git(repo, "add", ".")
    _git(repo, "commit", "-m", "init ui")
    (repo / "src/App.tsx").write_text("export const A = () => <p>new</p>;\n")
    body_text = (
        "## Summary\n\n- A change.\n\n"
        + "Undo: revert.\n"
        + _DIAGRAM * 2
        + "Not checked: live runner.\n"
        + "Before: ![b](/uploads/11111111111111111111111111111111/before.png)\n"
        + "After: ![a](/uploads/22222222222222222222222222222222/after.png)\n"
        + look.block_text(sample_record(images=1))
        + "\n"
    )
    body = tmp_path / "body.md"
    body.write_text(body_text)
    assert pr_text.pr_text_command(repo, body_file=str(body), base="HEAD") == 0
    assert "PASS pr-text:" in capsys.readouterr().out

    pull = shipping._PullRequest(
        state="open",
        draft=False,
        head_ref="feat/ui",
        head_sha="b" * 40,
        head_repository="acme/sub/app",
        base_ref="main",
        base_repository="acme/sub/app",
        body="Undo: revert.\n" + _DIAGRAM * 2,
        mergeable=True,
        mergeable_state="clean",
        merged=False,
        merged_at=None,
        merge_commit_sha=None,
        commits=1,
        rebaseable=True,
        base_sha="a" * 40,
    )

    def _changed(
        _root: Path, _host: str, _project: str, _iid: int
    ) -> list[dict[str, object]]:
        return [{"filename": "src/App.tsx", "patch": "+<p>hi</p>"}]

    monkeypatch.setattr(gitlab_ship, "gitlab_changed_files", _changed)
    problem = gitlab_ship.gitlab_mr_text_problem(
        pull, repo, "gitlab.com", "acme/sub/app", 5
    )
    assert problem is not None
    assert "Not checked:" in problem
    assert "UI changes require distinct Before and After" in problem

    def _diff_error(
        _root: Path, _host: str, _project: str, _iid: int
    ) -> list[dict[str, object]]:
        raise shipping.ShippingError("gitlab 502")

    monkeypatch.setattr(gitlab_ship, "gitlab_changed_files", _diff_error)
    empty_pull = dataclasses.replace(pull, body="")
    combined = gitlab_ship.gitlab_mr_text_problem(
        empty_pull, repo, "gitlab.com", "acme/sub/app", 5
    )
    assert combined is not None
    assert "Undo:" in combined
    assert "gitlab 502" in combined

    import http.client

    import https_open

    monkeypatch.undo()
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setenv("CI_API_V4_URL", "https://gitlab.com/api/v4")
    monkeypatch.setenv("GITLAB_TOKEN", "tok")

    def _no_glab(_name: str) -> None:
        return None

    def _truncated(_req: object, timeout: int = 30) -> object:
        raise http.client.IncompleteRead(b"partial")

    monkeypatch.setattr(forge.shutil, "which", _no_glab)
    monkeypatch.setattr(https_open, "open_https", _truncated)
    truncated_err = gitlab_ship.gitlab_mr_text_problem(
        empty_pull, repo, "gitlab.com", "acme/sub/app", 5
    )
    assert truncated_err is not None
    assert "Undo:" in truncated_err
    assert "GitLab CI API" in truncated_err

    dup_after = (
        "After: ![a](/uploads/22222222222222222222222222222222/after.png)\n"
        "After: ![b](https://gitlab.com/acme/sub/app/uploads/22222222222222222222222222222222/after.png)\n"
    )
    assert (
        ship_evidence.after_attachment_count(dup_after, ("gitlab.com", "acme/sub/app"))
        == 1
    )


_GITLAB_DEFERRED = "N/A — user, review note 15: the calls are checked after the deploy."


@pytest.mark.parametrize(
    ("line", "stage", "whole", "refused"),
    [
        (_GITLAB_DEFERRED, "delivered", True, True),
        (
            "Passed — records service: one test row was read back.",
            "delivered",
            True,
            False,
        ),
        (_GITLAB_DEFERRED, "ready", True, False),
        (_GITLAB_DEFERRED, "delivered", False, False),
    ],
    ids=[
        "deferred-run",
        "passed-on-the-base-branch",
        "ready-stage",
        "base-plan-with-missing-sections",
    ],
)
def test_gitlab_delivered_refuses_while_the_base_branch_plan_puts_the_real_run_off(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    line: str,
    stage: str,
    whole: bool,
    refused: bool,
) -> None:
    """HE-REAL-SERVICE-RUN: the GitLab delivered stage reads the plan on the fetched base branch."""
    repo, _, _, _ = gitlab_merge_world(tmp_path, monkeypatch)
    plan = repo / "features" / "task" / "PLAN.md"
    plan.parent.mkdir(parents=True)
    old = "Real service: N/A — the fixture command calls no outside service."
    text = plan_document() if whole else f"# Task\n## Verification\n{old}\n"
    plan.write_text(text.replace(old, f"Real service: {line}"))
    _git(repo, "add", ".")
    _git(repo, "commit", "-qm", "plan")
    _git(repo, "update-ref", "refs/remotes/origin/main", "HEAD")
    pull, _ = gitlab_ship.fetch_gitlab_pull(
        repo, "git.corp.example", "org/sub/repo", 19
    )
    policy = shipping.load_policy(repo, required=True)
    assert policy is not None

    def verify() -> None:
        gitlab_ship._verify_gitlab_files(
            repo,
            pull,
            policy,
            plan,
            stage,
            "git.corp.example",
            "org/sub/repo",
            19,
            [],
            None,
        )

    if refused:
        with pytest.raises(shipping.ShippingError, match="puts the real run off"):
            verify()
    else:
        verify()


def test_gitlab_delivered_without_a_plan_names_the_rewritten_plan_when_the_mr_head_is_absent_locally(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, _, _, _ = gitlab_merge_world(tmp_path, monkeypatch)
    old_plan = plan_document()
    archive = "features/archive/PLAN.md"
    rewritten = old_plan.replace("Verify fixture", "Verify the next task")
    (repo / "PLAN.md").write_text(old_plan)
    _git(repo, "add", "PLAN.md")
    _git(repo, "commit", "-qm", "base plan")
    base_sha = _git(repo, "rev-parse", "HEAD")
    pull, _ = gitlab_ship.fetch_gitlab_pull(
        repo, "git.corp.example", "org/sub/repo", 19
    )
    missing_head = "d" * 40
    pull = dataclasses.replace(
        pull,
        state="closed",
        merged=True,
        merged_at="2026-11-28T12:00:00Z",
        head_sha=missing_head,
        base_sha=base_sha,
        merge_commit_sha=base_sha,
    )
    enc = "org%2Fsub%2Frepo"
    calls: list[tuple[str, ...]] = []
    router = _api_router(
        {
            f"projects/{enc}/repository/files/features%2Farchive%2FPLAN.md/raw?ref={missing_head}": old_plan,
            f"projects/{enc}/repository/files/PLAN.md/raw?ref={missing_head}": rewritten,
        },
        calls,
    )
    monkeypatch.setattr(forge, "glab", router)
    policy = shipping.load_policy(repo, required=True)
    assert policy is not None
    with pytest.raises(shipping.ShippingError) as refused:
        gitlab_ship._verify_gitlab_files(
            repo,
            pull,
            policy,
            None,
            "delivered",
            "git.corp.example",
            "org/sub/repo",
            19,
            [
                {"filename": archive, "status": "added"},
                {"filename": "PLAN.md", "status": "modified"},
            ],
            base_sha,
        )
    assert "--plan is missing" in str(refused.value)
    assert "pass --plan PLAN.md" in str(refused.value)
    assert archive not in str(refused.value)
    assert len(calls) == 2
