"""Tests that run the generated Appwrite start script against a stand-in server."""

from __future__ import annotations

import json
import os
import subprocess
import threading
from collections.abc import Iterator
from pathlib import Path
from typing import TYPE_CHECKING
from wsgiref.simple_server import make_server

import pytest
from test_local_stack_setup import _appwrite_start_script, _write

if TYPE_CHECKING:
    from wsgiref.types import StartResponse, WSGIEnvironment

COOKIE = "zzcookievalue"
KEY = "zzkeyvalue"
PATHS = {
    "/v1/account": "account",
    "/v1/account/sessions/email": "session",
    "/v1/teams": "team",
    "/v1/projects": "project",
    "/v1/projects/zzlocal/keys": "key",
}
GOOD = {
    "account": (201, '{"email": "zzbody"}'),
    "session": (201, '{"userId": "zzbody"}'),
    "team": (201, '{"name": "zzbody"}'),
    "project": (201, '{"name": "zzbody"}'),
    "key": (201, json.dumps({"name": "zzbody", "secret": KEY})),
}


def _refusal(status: int, message: str) -> tuple[int, str]:
    return status, json.dumps({"message": message, "code": status})


LIMIT = 10


class Stand:
    """A stand-in Appwrite server: each call takes its next planned answer, and the last one stays. Like the real one, it refuses an account call after 10 calls and a session call after 10 failed ones, whatever the reason was."""

    def __init__(self) -> None:
        self.answers: dict[str, list[tuple[int, str]]] = {}
        self.calls: list[str] = []
        self.password = ""
        self.counted = {"account": 0, "session": 0}

    def answer(self, name: str, body: str) -> tuple[int, str]:
        self.calls.append(name)
        if name == "account":
            self.password = json.loads(body)["password"]
        if self.counted.get(name, 0) >= LIMIT:
            return _refusal(429, "Rate limit exceeded.")
        planned = self.answers.get(name, [GOOD[name]])
        status, text = planned.pop(0) if len(planned) > 1 else planned[0]
        if name == "account" or (name == "session" and status != 201):
            self.counted[name] += 1
        return status, text.replace("PASSWORD", self.password)


@pytest.fixture
def stand() -> Iterator[tuple[Stand, int]]:
    plan = Stand()

    def app(environ: WSGIEnvironment, start_response: StartResponse) -> list[bytes]:
        if environ["REQUEST_METHOD"] == "GET":
            start_response("200 OK", [])
            return [b""]
        sent = environ["wsgi.input"].read(int(environ["CONTENT_LENGTH"])).decode()
        name = PATHS[environ["PATH_INFO"]]
        status, text = plan.answer(name, sent)
        if name == "session" and "HTTP_COOKIE" in environ:
            status, text = _refusal(401, "A session is active.")
        cookie = ("set-cookie", f"a_session_console={COOKIE}; path=/")
        signed_in = name == "session" and status == 201
        start_response(f"{status} Planned", [cookie] if signed_in else [])
        return [text.encode()]

    server = make_server("127.0.0.1", 0, app)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    yield plan, server.server_port
    server.shutdown()
    server.server_close()


def _start(root: Path, port: int) -> subprocess.CompletedProcess[str]:
    if not (root / "scripts/local-stack.sh").exists():
        script = _appwrite_start_script(root, '{"projectId": "zzlocal"}\n')
        assert "localhost:58080" in script
        _write(
            root,
            "scripts/local-stack.sh",
            script.replace("localhost:58080", f"127.0.0.1:{port}"),
        )
        for name, text in {
            "docker": "exit 0",
            "bun": "exit 0",
            "flutter": "echo served",
            "sleep": 'echo "$1" >> waits',
        }.items():
            _write(root, f"bin/{name}", f"#!/bin/sh\n{text}\n")
            (root / "bin" / name).chmod(0o755)
    environment = {
        name: value
        for name, value in os.environ.items()
        if not name.lower().endswith("_proxy")
    }
    return subprocess.run(
        ["sh", "scripts/local-stack.sh"],
        cwd=root,
        env={**environment, "PATH": f"{root / 'bin'}:{os.environ['PATH']}"},
        capture_output=True,
        text=True,
        check=False,
        timeout=300,
    )


def _waits(root: Path) -> list[str]:
    path = root / "waits"
    return path.read_text().split() if path.exists() else []


@pytest.mark.parametrize("stopper", ["session", "key"])
def test_a_failed_start_names_each_failed_call_and_the_reason(
    tmp_path: Path, stand: tuple[Stand, int], stopper: str
) -> None:
    server, port = stand
    calls = ["account", *(["team", "project"] if stopper == "key" else []), stopper]
    server.answers = {name: [_refusal(503, f"No {name} yet.")] for name in calls}
    ended = _start(tmp_path, port)
    assert ended.returncode != 0
    assert ended.stdout == ""
    assert ended.stderr.splitlines() == [
        f"{name}: HTTP 503: No {name} yet." for name in calls
    ]


def test_a_second_start_passes_when_the_account_team_and_project_exist(
    tmp_path: Path, stand: tuple[Stand, int]
) -> None:
    server, port = stand
    first = _start(tmp_path, port)
    assert (first.returncode, first.stdout, first.stderr) == (0, "served\n", "")
    assert server.calls == list(GOOD)
    server.answers = {
        name: [_refusal(409, "Exists.")] for name in ("account", "team", "project")
    }
    second = _start(tmp_path, port)
    assert (second.returncode, second.stdout, second.stderr) == (0, "served\n", "")
    assert server.calls == [*GOOD, *GOOD]
    assert _waits(tmp_path) == []
    assert (tmp_path / ".local-stack/appwrite-key").read_text() == f"{KEY}\n"


def test_the_start_waits_until_the_server_accepts_the_first_account(
    tmp_path: Path, stand: tuple[Stand, int]
) -> None:
    server, port = stand
    early = [_refusal(500, "Server Error")] * 3
    server.answers = {
        "account": [*early, GOOD["account"]],
        "session": [*early, GOOD["session"]],
    }
    started = _start(tmp_path, port)
    assert (started.returncode, started.stderr) == (0, "")
    pairs = ["account", "session"] * 4
    assert server.calls == [*pairs, "team", "project", "key"]
    assert _waits(tmp_path) == ["2", "4", "8"]


def test_a_start_that_gives_up_leaves_sign_ins_for_the_next_start(
    tmp_path: Path, stand: tuple[Stand, int]
) -> None:
    server, port = stand
    early = _refusal(500, "Server Error")
    server.answers = {"account": [early], "session": [early]}
    ended = _start(tmp_path, port)
    assert ended.returncode != 0
    assert ended.stderr.splitlines() == [
        "account: HTTP 500: Server Error",
        "session: HTTP 500: Server Error",
    ]
    assert server.calls == ["account", "session"] * 8
    assert sum(map(int, _waits(tmp_path))) == 120
    server.answers = {}
    second = _start(tmp_path, port)
    assert (second.returncode, second.stdout, second.stderr) == (0, "served\n", "")


def test_a_blocked_sign_in_ends_the_wait_and_keeps_the_first_reason(
    tmp_path: Path, stand: tuple[Stand, int]
) -> None:
    server, port = stand
    blocked = _refusal(429, "Rate limit exceeded.")
    server.answers = {
        "account": [_refusal(401, "Not on the list."), blocked],
        "session": [_refusal(401, "Invalid credentials."), blocked],
    }
    ended = _start(tmp_path, port)
    assert ended.returncode != 0
    assert server.calls == ["account", "session"] * 2
    assert ended.stderr.splitlines() == [
        "account: HTTP 401: Not on the list.",
        "session: HTTP 401: Invalid credentials.",
        "account: HTTP 429: Rate limit exceeded.",
        "session: HTTP 429: Rate limit exceeded.",
    ]


@pytest.mark.parametrize(
    ("answer", "line"),
    [
        ((502, "<h1>Bad\n gateway</h1>\n"), "502: <h1>Bad gateway</h1>"),
        ((502, "x" * 300), "502: " + "x" * 200),
        ((502, ""), "502: no message"),
        ((500, '["zz"]'), '500: ["zz"]'),
        (_refusal(500, "A \"quoted\"\nmessage 'here' %s $HOME"), None),
        (_refusal(500, "\ud800 half"), "500: ? half"),
    ],
)
def test_an_unusual_answer_stays_on_one_line(
    tmp_path: Path,
    stand: tuple[Stand, int],
    answer: tuple[int, str],
    line: str | None,
) -> None:
    server, port = stand
    server.answers = {"key": [answer]}
    ended = _start(tmp_path, port)
    assert ended.returncode != 0
    wanted = line or "500: A \"quoted\" message 'here' %s $HOME"
    assert ended.stderr == f"key: HTTP {wanted}\n"


def test_no_secret_reaches_the_output(tmp_path: Path, stand: tuple[Stand, int]) -> None:
    server, port = stand
    server.answers = {
        "account": [_refusal(400, "Refused PASSWORD here.")],
        "team": [(500, f"Bad cookie {COOKIE} here.")],
        "key": [_refusal(500, f"PASSWORD and {COOKIE}")],
    }
    ended = _start(tmp_path, port)
    assert ended.returncode != 0
    assert ended.stderr.splitlines() == [
        "account: HTTP 400: Refused *** here.",
        "team: HTTP 500: Bad cookie *** here.",
        "key: HTTP 500: *** and ***",
    ]
    server.answers = {}
    good = _start(tmp_path, port)
    assert (good.returncode, good.stdout, good.stderr) == (0, "served\n", "")


@pytest.mark.parametrize(
    ("body", "said"),
    [
        (
            '{"name": "zzbody", "secret": ""}',
            "with no secret; its fields: name, secret",
        ),
        ('{"$id": "zzbody"}', "with no secret; its fields: $id"),
        ("zzbody", "with no secret; its fields: none"),
        ('["zzbody"]', "with no secret; its fields: none"),
    ],
)
def test_a_key_answer_with_no_secret_names_its_fields_only(
    tmp_path: Path, stand: tuple[Stand, int], body: str, said: str
) -> None:
    server, port = stand
    server.answers = {"team": [_refusal(409, "Exists.")], "key": [(201, body)]}
    ended = _start(tmp_path, port)
    assert ended.returncode != 0
    assert ended.stderr.splitlines() == [
        f"key: a good answer {said}",
        "team: HTTP 409: Exists.",
    ]
    assert not (tmp_path / ".local-stack/appwrite-key").exists()
