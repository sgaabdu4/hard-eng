"""GitLab reads wait out a rate limit inside one run; writes are sent once; a ready run reads each upload once."""

from __future__ import annotations

import json
import subprocess
import time
from pathlib import Path

import forge
import gitlab_ship
import gitlab_tools
import look
import pytest
import shipping
import ui_proof
from test_gitlab_ship import (
    VALID_BODY,
    _api_router,
    _base_gitlab_responses,
    _bytes_router,
    _fake_mr,
    _git,
    _make_gitlab_repo,
)

REFUSAL = "glab: rate limited by burst_traffic_per_user_free_plan, retry after {}"
PNG = b"\x89PNG\r\n\x1a\n"
UPLOAD_HEAD = "HTTP/2.0 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\n\r\n"


def _sleeps(monkeypatch: pytest.MonkeyPatch) -> list[float]:
    slept: list[float] = []
    monkeypatch.setattr(time, "sleep", slept.append)
    return slept


def _refusing_run(waits: list[str], reply: bytes, calls: list[list[str]]) -> object:
    def run(
        command: list[str], **options: object
    ) -> subprocess.CompletedProcess[bytes | str]:
        calls.append(command)
        refused = len(calls) <= len(waits)
        stdout = b"" if refused else reply
        stderr = REFUSAL.format(waits[len(calls) - 1]).encode() if refused else b""
        if options.get("text"):
            return subprocess.CompletedProcess(
                command, int(refused), stdout.decode(), stderr.decode()
            )
        return subprocess.CompletedProcess(command, int(refused), stdout, stderr)

    return run


@pytest.mark.parametrize(
    ("waits", "expected"),
    [(["17s", "59s"], [17.0, 59.0]), (["1m0s"], [60.0])],
)
def test_a_rate_limited_read_waits_the_time_glab_gives_and_tries_again(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    waits: list[str],
    expected: list[float],
) -> None:
    slept = _sleeps(monkeypatch)
    calls: list[list[str]] = []
    monkeypatch.setattr(
        shipping.subprocess, "run", _refusing_run(waits, b'{"id": 10}', calls)
    )
    project = forge.glab_api_json(tmp_path, "projects/10", "GitLab project")
    assert project == {"id": 10}
    assert slept == expected
    assert len(calls) == len(waits) + 1


def test_a_rate_limited_upload_read_waits_and_tries_again(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    slept = _sleeps(monkeypatch)
    calls: list[list[str]] = []
    reply = UPLOAD_HEAD.format(len(PNG)).encode() + PNG
    monkeypatch.setattr(
        gitlab_tools.subprocess, "run", _refusing_run(["17s"], reply, calls)
    )
    url = f"https://gitlab.com/-/project/42/uploads/{'a' * 32}/shot.png"
    assert gitlab_ship.check_gitlab_attachment(tmp_path, url, host="gitlab.com") == (
        "image/png",
        PNG,
    )
    assert slept == [17.0]
    assert len(calls) == 2


def test_a_rate_limit_without_a_time_backs_off(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    slept = _sleeps(monkeypatch)
    answers = iter(["glab: 429 Too Many Requests (HTTP 429)", ""])

    def run(command: list[str], **_options: object) -> subprocess.CompletedProcess[str]:
        stderr = next(answers)
        return subprocess.CompletedProcess(command, 1 if stderr else 0, "[]", stderr)

    monkeypatch.setattr(shipping.subprocess, "run", run)
    assert forge.glab_api_json(tmp_path, "projects/10/pipelines", "pipelines") == []
    assert len(slept) == 1
    assert slept[0] > 0


def test_a_rate_limit_that_does_not_clear_fails_with_the_forge_error_and_the_wait(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    slept = _sleeps(monkeypatch)
    calls: list[list[str]] = []
    monkeypatch.setattr(
        shipping.subprocess, "run", _refusing_run(["59s"] * 99, b"{}", calls)
    )
    with pytest.raises(shipping.ShippingError) as raised:
        forge.glab_api_json(tmp_path, "projects/10", "GitLab project")
    assert "rate limited by burst_traffic_per_user_free_plan" in str(raised.value)
    assert f"waited {sum(slept):g} seconds" in str(raised.value)
    assert slept == [59.0] * (forge.READ_TRIES - 1)
    assert sum(slept) <= forge.READ_WAIT_SECONDS
    assert len(calls) == forge.READ_TRIES


def test_a_read_refused_for_another_reason_is_not_tried_again(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    slept = _sleeps(monkeypatch)
    calls: list[list[str]] = []

    def run(command: list[str], **_options: object) -> subprocess.CompletedProcess[str]:
        calls.append(command)
        return subprocess.CompletedProcess(
            command, 1, "", "glab: 404 Not found (HTTP 404)"
        )

    monkeypatch.setattr(shipping.subprocess, "run", run)
    with pytest.raises(shipping.ShippingError, match=r"404 Not found \(HTTP 404\)$"):
        forge.glab_api_json(tmp_path, "projects/10/merge_requests/429", "MR query")
    assert slept == []
    assert len(calls) == 1


def test_a_rate_limited_write_is_sent_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    slept = _sleeps(monkeypatch)
    calls: list[list[str]] = []
    monkeypatch.setattr(
        shipping.subprocess, "run", _refusing_run(["17s"], b"Merged", calls)
    )
    with pytest.raises(shipping.ShippingError, match="rate limited"):
        forge.glab(tmp_path, "mr", "merge", "19", "--yes", hostname="gitlab.com")
    assert slept == []
    assert len(calls) == 1


@pytest.mark.parametrize(
    ("reply", "message"),
    [
        (
            b"HTTP/2 404 Not Found\r\nContent-Type: image/png\r\n\r\n" + PNG,
            "unavailable",
        ),
        (b"HTTP/2 200 OK\r\nContent-Type: text/html\r\n\r\n<html></html>", "not image"),
        (
            b"HTTP/2 200 OK\r\nContent-Type: image/png\r\nContent-Length: 0\r\n\r\n",
            "length",
        ),
        (b"HTTP/2 200 OK\r\nContent-Type: image/png\r\n\r\n", "length"),
    ],
    ids=["missing", "not-media", "zero-length", "empty-body"],
)
def test_the_one_upload_read_still_refuses_a_missing_wrong_or_empty_upload(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, reply: bytes, message: str
) -> None:
    endpoint = f"projects/42/uploads/{'a' * 32}/shot.png"
    monkeypatch.setattr(
        gitlab_ship, "glab_api_bytes", _bytes_router({("gitlab.com", endpoint): reply})
    )
    url = f"https://gitlab.com/-/project/42/uploads/{'a' * 32}/shot.png"
    with pytest.raises(shipping.ShippingError, match=message):
        gitlab_ship.check_gitlab_attachment(tmp_path, url, host="gitlab.com")


def _no_problem(*_arguments: object) -> None:
    return None


def test_a_ready_run_reads_each_upload_once_and_the_merge_request_no_more_than_it_needs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, _, _ = _make_gitlab_repo(tmp_path, "https://gitlab.com/acme/app.git")
    _git(repo, "checkout", "-q", "main")
    gates = json.loads((repo / "hard-eng.gates.json").read_text())
    gates["shipping"]["ui_paths"] = ["app.py"]
    (repo / "hard-eng.gates.json").write_text(json.dumps(gates))
    _git(repo, "commit", "-qam", "ui paths")
    base_sha = _git(repo, "rev-parse", "HEAD")
    _git(repo, "update-ref", "refs/remotes/origin/main", base_sha)
    _git(repo, "checkout", "-q", "feat/gitlab")
    _git(repo, "rebase", "-q", "main")
    head_sha = _git(repo, "rev-parse", "HEAD")
    pairs = 3
    uploads = {
        f"{kind}-{n}.png": f"{n}{'a' if kind == 'before' else 'b'}".ljust(32, "0")
        for n in range(pairs)
        for kind in ("before", "after")
    }
    body = VALID_BODY + "".join(
        f"Before: ![b](/uploads/{uploads[f'before-{n}.png']}/before-{n}.png)\n"
        f"After: ![a](/uploads/{uploads[f'after-{n}.png']}/after-{n}.png)\n"
        for n in range(pairs)
    )
    enc = "acme%2Fapp"
    responses = {
        **_base_gitlab_responses(enc, "acme/app", base_sha, head_sha),
        f"projects/{enc}/merge_requests/19": _fake_mr(base_sha, head_sha, body=body),
        f"projects/{enc}/merge_requests/19/diffs": [
            {
                "new_path": "app.py",
                "old_path": "app.py",
                "diff": "-VALUE = 1\n+VALUE = 2\n",
            }
        ],
    }
    byte_responses: dict[tuple[str | None, str], bytes] = {
        ("gitlab.com", f"projects/{enc}/uploads/{secret}/{name}"): (
            UPLOAD_HEAD.format(12).encode() + PNG + name.encode()[:4]
        )
        for name, secret in uploads.items()
    }
    calls: list[tuple[str, ...]] = []
    byte_calls: list[tuple[str, ...]] = []
    monkeypatch.setattr(forge, "glab", _api_router(responses, calls))
    monkeypatch.setattr(
        gitlab_ship, "glab_api_bytes", _bytes_router(byte_responses, byte_calls)
    )
    monkeypatch.setattr(look, "block_problem", _no_problem)
    monkeypatch.setattr(ui_proof, "evidence_problem", _no_problem)
    url = "https://gitlab.com/acme/app/-/merge_requests/19"

    assert shipping.verify(repo, None, url, "ready").head_sha == head_sha
    assert sorted(call[-1] for call in byte_calls) == sorted(
        endpoint for _, endpoint in byte_responses
    )
    assert not any("Range: bytes=0-63" in call for call in byte_calls)
    assert len(calls) == 12
