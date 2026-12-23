"""`browser_engine.install_shell`: a refused or lost download is tried again inside the caller's time limit, against a stand-in server on this machine, and a shell that lacks libraries names them with the install step."""

import socket
import subprocess
import sys
import threading
import time
from collections.abc import Iterator
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from types import SimpleNamespace

import browser_engine
import pytest
from test_browser_engine import shell_release


def stand_in_clock(monkeypatch: pytest.MonkeyPatch) -> list[float]:
    """A clock that moves only by the waits, so no test sleeps; returns each wait."""
    waits: list[float] = []
    clock = SimpleNamespace(
        monotonic=lambda: float(sum(waits)), sleep=waits.append, time=time.time
    )
    monkeypatch.setattr(browser_engine, "time", clock)
    return waits


@contextmanager
def release_server(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, replies: list[str]
) -> Iterator[list[str]]:
    """Serve the local release over HTTP, one reply of `replies` per request and then the archive; `drop` closes with no reply and `cut` closes half way. Yields each request."""
    (archive,) = (tmp_path / "release").glob("*.zip")
    data = archive.read_bytes()
    asked: list[str] = []

    class Reply(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            kind = replies[len(asked)] if len(asked) < len(replies) else "200"
            asked.append(self.path)
            if kind == "drop":
                return
            status = 200 if kind == "cut" else int(kind)
            body = data if status == 200 else b""
            self.send_response(status)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body[: len(body) // 2] if kind == "cut" else body)

        def log_message(self, format: str, *args: object) -> None:
            del format, args

    for name in ("no_proxy", "NO_PROXY"):
        monkeypatch.setenv(name, "127.0.0.1")
    server = ThreadingHTTPServer(("127.0.0.1", 0), Reply)
    serving = threading.Thread(target=server.serve_forever)
    serving.start()
    url = f"http://127.0.0.1:{server.server_address[1]}/shell.zip"
    monkeypatch.setattr(browser_engine, "SHELL_URL", url)
    try:
        yield asked
    finally:
        server.shutdown()
        server.server_close()
        serving.join()


@pytest.mark.parametrize("first", ["429", "500", "503", "drop", "cut"])
def test_a_refused_or_lost_download_is_tried_again(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, first: str
) -> None:
    shell_release(tmp_path, monkeypatch)
    waits = stand_in_clock(monkeypatch)
    with release_server(tmp_path, monkeypatch, [first]) as asked:
        assert browser_engine.install_shell(60) is True
    assert browser_engine.shell_path().is_file()
    assert len(asked) == 2
    assert waits == [2]


def nothing_listens(monkeypatch: pytest.MonkeyPatch) -> None:
    with socket.socket() as free:
        free.bind(("127.0.0.1", 0))
        port = free.getsockname()[1]
    for name in ("no_proxy", "NO_PROXY"):
        monkeypatch.setenv(name, "127.0.0.1")
    url = f"http://127.0.0.1:{port}/shell.zip"
    monkeypatch.setattr(browser_engine, "SHELL_URL", url)


@pytest.mark.parametrize(
    ("refusal", "reason"), [("429", "429"), ("drop", "closed"), (None, "refused")]
)
def test_every_refused_try_ends_with_one_true_line(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    refusal: str | None,
    reason: str,
) -> None:
    fetched = shell_release(tmp_path, monkeypatch)
    waits = stand_in_clock(monkeypatch)
    with release_server(tmp_path, monkeypatch, [refusal or "200"] * 9):
        if refusal is None:
            nothing_listens(monkeypatch)
        with pytest.raises(ValueError, match="did not download") as failed:
            browser_engine.install_shell(60)
    assert reason in str(failed.value)
    assert str(failed.value).endswith(" (5 tries)")
    assert "\n" not in str(failed.value)
    assert len(fetched) == 5
    assert waits == [2, 4, 8, 16]
    assert list(browser_engine.browsers_folder().iterdir()) == []


@pytest.mark.parametrize("status", ["403", "404"])
def test_another_refusal_is_not_tried_again(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, status: str
) -> None:
    shell_release(tmp_path, monkeypatch)
    waits = stand_in_clock(monkeypatch)
    with (
        release_server(tmp_path, monkeypatch, [status]) as asked,
        pytest.raises(ValueError, match=f"did not download: .*{status}"),
    ):
        browser_engine.install_shell(60)
    assert len(asked) == 1
    assert waits == []


def test_no_wait_passes_the_time_limit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shell_release(tmp_path, monkeypatch)
    waits = stand_in_clock(monkeypatch)
    limits: list[object] = []
    run = subprocess.run

    def limited(
        command: list[str], **options: object
    ) -> subprocess.CompletedProcess[str]:
        limits.append(options["timeout"])
        return run(command, **options)

    monkeypatch.setattr(subprocess, "run", limited)
    with (
        release_server(tmp_path, monkeypatch, ["429"] * 9) as asked,
        pytest.raises(ValueError, match="429"),
    ):
        browser_engine.install_shell(21)
    assert waits == [2, 4, 8]
    assert limits == [21, 19, 15, 7]
    assert len(asked) == 4


def stand_in(folder: Path, name: str, body: str) -> None:
    folder.mkdir(exist_ok=True)
    (folder / name).write_text(f"#!/bin/sh\n{body}\n")
    (folder / name).chmod(0o755)


def test_missing_libraries_give_one_line_with_a_step_that_works(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(sys, "platform", "linux")
    fetched = shell_release(tmp_path, monkeypatch)
    tools, installed, checks, broken = (
        tmp_path / name for name in ("bin", "apt", "ldd", "broken")
    )
    missing = "".join(
        f"\\t{name} => not found\\n" for name in ("libnspr4.so", "libnss3.so") * 2
    )
    stand_in(
        tools,
        "ldd",
        f'echo "$1" >> {checks}\n[ ! -f {broken} ] || exit 1\nif [ -f {installed} ]; then\n'
        "  printf '\\tlibc.so.6 => /lib/libc.so.6 (0x1)\\n'\nelse\n"
        f"  printf '\\tlinux-vdso.so.1 (0x2)\\n{missing}'\nfi",
    )
    stand_in(tools, "sudo", 'exec "$@"')
    stand_in(
        tools,
        "apt-get",
        f'if [ "$1" = satisfy ]; then printf %s "$2" > {installed}; fi',
    )
    monkeypatch.setenv("PATH", f"{tools}:/usr/bin:/bin")

    with pytest.raises(ValueError, match="libnspr4.so, libnss3.so") as refused:
        browser_engine.install_shell(60)
    message = str(refused.value)
    assert "\n" not in message
    deps = browser_engine.shell_path().parent / "deb.deps"
    deps.rename(tmp_path / "deps")
    with pytest.raises(ValueError, match="libnss3.so") as unlisted:
        browser_engine.install_shell(60)
    assert "apt-get" not in str(unlisted.value)
    (tmp_path / "deps").rename(deps)

    subprocess.run(["sh", "-c", message.split("run once: ")[1]], check=True)

    assert installed.read_text() == "libnspr4 (>= 2:4.9-2~),libnss3 (>= 2:3.35)"
    broken.touch()
    assert browser_engine.install_shell(60) is False
    broken.unlink()
    failed = checks.read_text()
    assert browser_engine.install_shell(60) is False
    assert checks.read_text() != failed
    passed = checks.read_text()
    assert browser_engine.install_shell(60) is False
    assert checks.read_text() == passed
    assert len(fetched) == 1
