"""GitLab reads wait out a rate limit inside one run; writes are sent once; a ready run reads each After image once."""

from __future__ import annotations

import json
import subprocess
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

REFUSAL = (
    "glab: 429 Too Many Requests (HTTP 429)\n"
    "glab: rate limited by burst_traffic_per_user_free_plan, retry after {}"
)
NO_TIME = "glab: 429 Too Many Requests (HTTP 429)"
PNG = b"\x89PNG\r\n\x1a\n"
UPLOAD_HEAD = "HTTP/2.0 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\n\r\n"


def _sleeps(monkeypatch: pytest.MonkeyPatch) -> list[float]:
    slept: list[float] = []
    monkeypatch.setattr(forge, "sleep", slept.append)
    monkeypatch.setattr(forge, "_GIVEN_UP", [])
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
    answers = iter([NO_TIME] * 4 + [""])

    def run(command: list[str], **_options: object) -> subprocess.CompletedProcess[str]:
        stderr = next(answers)
        return subprocess.CompletedProcess(command, 1 if stderr else 0, "[]", stderr)

    monkeypatch.setattr(shipping.subprocess, "run", run)
    assert forge.glab_api_json(tmp_path, "projects/10/pipelines", "pipelines") == []
    assert slept == [10.0, 20.0, 40.0, 80.0]


@pytest.mark.parametrize(
    ("wait", "expected"),
    [("59s", [59.0] * 4), ("2m0s", [120.0, 120.0])],
    ids=["five-tries", "300-seconds"],
)
def test_a_rate_limit_that_does_not_clear_fails_with_the_forge_error_and_the_wait(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, wait: str, expected: list[float]
) -> None:
    slept = _sleeps(monkeypatch)
    calls: list[list[str]] = []
    monkeypatch.setattr(
        shipping.subprocess, "run", _refusing_run([wait] * 99, b"{}", calls)
    )
    with pytest.raises(shipping.ShippingError) as raised:
        forge.glab_api_json(tmp_path, "projects/10", "GitLab project")
    assert "rate limited by burst_traffic_per_user_free_plan" in str(raised.value)
    assert f"waited {sum(expected):g} seconds" in str(raised.value)
    assert slept == expected
    assert calls[len(expected) + 1 :] == [["glab", "auth", "status"]]


def test_once_one_read_gives_up_no_other_read_of_the_run_waits(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    slept = _sleeps(monkeypatch)
    calls: list[list[str]] = []
    monkeypatch.setattr(
        shipping.subprocess, "run", _refusing_run(["59s"] * 99, b"{}", calls)
    )
    errors = []
    for endpoint in ("projects/10", "projects/10/merge_requests/19", "projects/11"):
        with pytest.raises(shipping.ShippingError) as raised:
            forge.glab_api_json(tmp_path, endpoint, "GitLab read")
        errors.append(str(raised.value))
    assert sum(slept) == 236.0
    assert len(calls) == 8
    assert calls.count(["glab", "auth", "status"]) == 1
    assert errors == [errors[0]] * 3
    assert "waited 236 seconds over 5 tries" in errors[0]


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
    assert calls[1:] == [["glab", "auth", "status"]]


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
def test_an_upload_read_still_refuses_a_missing_wrong_or_empty_upload(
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


def _ui_ready_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, *, draft: bool = False
) -> tuple[Path, str, list[tuple[str, ...]], list[tuple[str, ...]], list[object]]:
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
    names = [f"{kind}-{n}.png" for n in range(3) for kind in ("before", "after")]
    secret = {name: f"{name[0]}{name[-5]}".ljust(32, "0") for name in names}
    body = VALID_BODY + "".join(
        f"{name[0].upper()}{name[1:-6]}: ![x](/uploads/{secret[name]}/{name})\n"
        for name in names
    )
    mr = _fake_mr(base_sha, head_sha, body=body) | {"draft": draft}
    enc = "acme%2Fapp"
    responses = {
        **_base_gitlab_responses(enc, "acme/app", base_sha, head_sha),
        f"projects/{enc}/merge_requests/19": mr,
        f"projects/{enc}/merge_requests/19/diffs": [
            {
                "new_path": "app.py",
                "old_path": "app.py",
                "diff": "-VALUE = 1\n+VALUE = 2\n",
            }
        ],
    }
    byte_responses: dict[tuple[str | None, str], bytes] = {
        ("gitlab.com", f"projects/{enc}/uploads/{secret[name]}/{name}"): (
            UPLOAD_HEAD.format(len(PNG + name.encode())).encode() + PNG + name.encode()
        )
        for name in names
    }
    calls: list[tuple[str, ...]] = []
    byte_calls: list[tuple[str, ...]] = []
    judged: list[object] = []

    def judge(*arguments: object) -> None:
        judged.append(arguments[3])

    monkeypatch.setattr(forge, "glab", _api_router(responses, calls))
    monkeypatch.setattr(
        gitlab_ship, "glab_api_bytes", _bytes_router(byte_responses, byte_calls)
    )
    monkeypatch.setattr(look, "block_problem", _no_problem)
    monkeypatch.setattr(ui_proof, "evidence_problem", judge)
    return repo, head_sha, calls, byte_calls, judged


MR_URL = "https://gitlab.com/acme/app/-/merge_requests/19"


def test_a_ready_run_reads_each_after_image_once_and_judges_those_bytes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, head_sha, calls, byte_calls, judged = _ui_ready_run(tmp_path, monkeypatch)
    assert shipping.verify(repo, None, MR_URL, "ready").head_sha == head_sha
    ranged = {
        call[-1].rsplit("/", 1)[1]: "Range: bytes=0-63" in call for call in byte_calls
    }
    assert ranged == {
        f"{kind}-{n}.png": kind == "before"
        for n in range(3)
        for kind in ("before", "after")
    }
    assert len(byte_calls) == 6
    assert judged == [[PNG + f"after-{n}.png".encode() for n in range(3)]]
    assert len(calls) == 12


def test_a_draft_is_refused_before_the_changed_files_are_read(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, _, calls, byte_calls, _ = _ui_ready_run(tmp_path, monkeypatch, draft=True)
    with pytest.raises(shipping.ShippingError, match="open and ready for review"):
        shipping.verify(repo, None, MR_URL, "ready")
    assert not any(call[-1].endswith("/diffs") for call in calls)
    assert byte_calls == []


NO_TOKEN = (
    "gitlab.example.com\n"
    "  ! No token found (checked config file, keyring, and environment variables).\n"
)
NOT_FOUND = "glab: 404 Project Not Found (HTTP 404)"


def _glab_run(
    calls: list[list[str]], replies: list[str], status: str = NO_TOKEN
) -> object:
    def run(
        command: list[str], **options: object
    ) -> subprocess.CompletedProcess[bytes | str]:
        calls.append(command)
        if command[1:3] == ["auth", "status"]:
            return subprocess.CompletedProcess(command, 1, "", status)
        stderr = replies[min(len(calls), len(replies)) - 1]
        stdout = "" if stderr else "{}"
        if options.get("text"):
            return subprocess.CompletedProcess(
                command, int(bool(stderr)), stdout, stderr
            )
        return subprocess.CompletedProcess(
            command, int(bool(stderr)), stdout.encode(), stderr.encode()
        )

    return run


@pytest.mark.parametrize("path", ["json", "bytes", "rate-limit"])
def test_a_failed_glab_call_with_no_token_names_the_token_variable(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, path: str
) -> None:
    _sleeps(monkeypatch)
    calls: list[list[str]] = []
    refusal = REFUSAL.format("1h0m0s") if path == "rate-limit" else NOT_FOUND
    monkeypatch.setattr(shipping.subprocess, "run", _glab_run(calls, [refusal]))
    host = "gitlab.example.com"
    with pytest.raises(shipping.ShippingError) as raised:
        if path != "bytes":
            forge.glab_api_json(
                tmp_path, "projects/10", "GitLab project", hostname=host
            )
        else:
            gitlab_tools.glab_api_bytes(tmp_path, "projects/10/uploads", hostname=host)
    message = str(raised.value)
    assert message.startswith(f"glab query failed: {refusal.splitlines()[-1]}")
    assert f"glab is signed out of {host}" in message
    assert "set GITLAB_TOKEN" in message
    assert ["glab", "auth", "status", "--hostname", host] in calls


def test_auth_status_runs_once_and_only_after_a_failure(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    slept = _sleeps(monkeypatch)
    calls: list[list[str]] = []
    monkeypatch.setattr(shipping.subprocess, "run", _glab_run(calls, [""]))
    assert forge.glab_api_json(tmp_path, "projects/10", "GitLab project") == {}
    assert calls == [["glab", "api", "projects/10"]]
    limited = REFUSAL.format("17s")
    calls.clear()
    replies = [limited, NOT_FOUND, NOT_FOUND, NOT_FOUND]
    monkeypatch.setattr(shipping.subprocess, "run", _glab_run(calls, replies))
    for _ in range(2):
        with pytest.raises(shipping.ShippingError, match="set GITLAB_TOKEN"):
            forge.glab_api_json(tmp_path, "projects/10", "GitLab project")
    assert slept == [17.0]
    assert [call[1:3] for call in calls].count(["auth", "status"]) == 1
    signed_in = tmp_path / "signed-in"
    signed_in.mkdir()
    calls.clear()
    status = "gitlab.com\n  x gitlab.com: API call failed: context deadline exceeded\n"
    monkeypatch.setattr(
        shipping.subprocess, "run", _glab_run(calls, [NOT_FOUND], status)
    )
    with pytest.raises(shipping.ShippingError) as raised:
        forge.glab(signed_in, "mr", "merge", "19", "--yes")
    assert str(raised.value) == f"glab query failed: {NOT_FOUND}"
    assert [call[1:3] for call in calls] == [["mr", "merge"], ["auth", "status"]]
