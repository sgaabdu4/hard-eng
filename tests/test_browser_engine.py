"""`browser_engine.py`: the pinned headless shell installs once from a checked archive, and old browser copies go unless a process runs them."""

import hashlib
import json
import os
import platform
import socket
import stat
import subprocess
import sys
import tempfile
import zipfile
from collections.abc import Callable
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import browser_engine
import browser_notes
import pytest
import tool_setup
from conftest import OLD
from tool_setup import SHELL_SHA256, SHELL_VERSION, TOOL_VERSIONS


def shell_release(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """A home folder in tmp_path and a local release of the shell for this platform; returns each URL that was fetched."""
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    name = browser_engine.shell_platform()
    archive = tmp_path / "release" / f"{name}.zip"
    archive.parent.mkdir()
    with zipfile.ZipFile(archive, "w") as bundle:
        item = zipfile.ZipInfo(f"{browser_engine.SHELL}-{name}/{browser_engine.SHELL}")
        item.external_attr = (stat.S_IFREG | 0o755) << 16
        bundle.writestr(item, "#!/bin/sh\necho shell\n")
    monkeypatch.setattr(browser_engine, "SHELL_URL", archive.as_uri())
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    monkeypatch.setitem(SHELL_SHA256, name, digest)
    fetched: list[str] = []
    real: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run

    def run(command: list[str], **options: object) -> subprocess.CompletedProcess[str]:
        if browser_engine.FETCH in command:
            fetched.append(command[command.index(browser_engine.FETCH) + 1])
        return real(command, **options)

    monkeypatch.setattr(subprocess, "run", run)
    return fetched


def test_the_shell_installs_once_from_an_archive_with_the_pinned_checksum(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fetched = shell_release(tmp_path, monkeypatch)
    assert browser_engine.install_shell(60) is True
    assert browser_engine.install_shell(60) is False
    path = browser_engine.shell_path()
    assert path.parent.parent.name == f"chrome-headless-shell-{SHELL_VERSION}"
    assert (
        subprocess.run([path], capture_output=True, text=True, check=True).stdout
        == "shell\n"
    )
    assert len(fetched) == 1
    assert sorted(p.name for p in path.parent.parent.parent.iterdir()) == [
        path.parent.parent.name
    ]


def test_an_archive_with_another_checksum_is_refused_and_leaves_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shell_release(tmp_path, monkeypatch)
    monkeypatch.setitem(SHELL_SHA256, browser_engine.shell_platform(), "0" * 64)
    with pytest.raises(ValueError, match="not the pinned"):
        browser_engine.install_shell(60)
    assert list(browser_engine.browsers_folder().iterdir()) == []


def test_a_failed_download_is_refused_with_its_reason_and_leaves_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fetched = shell_release(tmp_path, monkeypatch)
    monkeypatch.setattr(
        browser_engine, "SHELL_URL", (tmp_path / "release/missing.zip").as_uri()
    )
    with pytest.raises(ValueError, match="did not download: .*No such file"):
        browser_engine.install_shell(60)
    assert len(fetched) == 1
    assert list(browser_engine.browsers_folder().iterdir()) == []


def test_old_browser_copies_go_unless_pinned_or_in_use(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for key in ("HARD_ENG_NATIVE_DATA_DIR", "MISE_DATA_DIR", "RUNNER_TEMP"):
        monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    browsers = browser_engine.browsers_folder()
    pinned = browsers / f"chrome-headless-shell-{SHELL_VERSION}"
    old = [
        browsers / "chrome-158.0.8127.91",
        browsers / "chrome-157.0.8000.1",
        browsers / "chrome-headless-shell-157.0.8000.1",
        browsers / "chrome-headless-shell-158.0.8127.91",
    ]
    used = browsers / "chrome-158.0.8127.107"
    markers = tmp_path / "shared"
    markers.mkdir()
    versions = markers / "shared/mise/data/installs/npm-agent-browser"
    kept_tool = versions / TOOL_VERSIONS["agent-browser"] / "bin/agent-browser"
    old_tool, used_tool = versions / "0.44.0", versions / "0.43.0"
    for folder in [pinned, *old, used, kept_tool.parent, old_tool, used_tool]:
        folder.mkdir(parents=True)
    (versions / "latest").symlink_to(versions / TOOL_VERSIONS["agent-browser"])
    (versions / "0.44").symlink_to(old_tool)
    (markers / "browser-chrome-0123456789ab").touch()
    (markers / "browser-refreshed").touch()
    commands = [
        f"{used}/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing --headless=new",
        f"node {used_tool}/node_modules/agent-browser/bin/daemon.js",
        f"{browsers}/chrome-158.0.8127.910/chrome --headless=new",
    ]

    gone = browser_engine.remove_old_browsers(str(kept_tool), markers, commands)

    assert sorted(gone) == sorted([*old, old_tool])
    assert sorted(p.name for p in browsers.iterdir()) == sorted(
        [pinned.name, used.name]
    )
    assert sorted(p.name for p in versions.iterdir()) == sorted(
        [TOOL_VERSIONS["agent-browser"], "0.43.0", "latest"]
    )
    assert (markers / "browser-refreshed").is_file()
    assert not list(markers.glob("browser-chrome-*"))


@pytest.mark.parametrize(
    ("listing", "removed"),
    [
        (subprocess.CompletedProcess([], 1, "", "ps: not permitted"), False),
        (FileNotFoundError("ps"), False),
        (subprocess.CompletedProcess([], 0, "", ""), True),
    ],
    ids=["ps-fails", "no-ps", "nothing-running"],
)
def test_nothing_goes_when_the_running_processes_cannot_be_listed(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    listing: subprocess.CompletedProcess[str] | OSError,
    removed: bool,
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    old = browser_engine.browsers_folder() / "chrome-157.0.8000.1"
    old.mkdir(parents=True)

    def ps(*_: object, **__: object) -> subprocess.CompletedProcess[str]:
        if isinstance(listing, OSError):
            raise listing
        return listing

    monkeypatch.setattr(browser_engine.subprocess, "run", ps)
    gone = browser_engine.remove_old_browsers("agent-browser", tmp_path)
    assert (gone == [old], old.is_dir()) == (removed, not removed)


def test_a_copy_in_use_under_its_resolved_path_stays(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    real = tmp_path / "real-home"
    (real / ".agent-browser/browsers/chrome-1.0.0.0").mkdir(parents=True)
    (tmp_path / "home").symlink_to(real)
    used = browser_engine.browsers_folder() / "chrome-1.0.0.0"
    command = f"{real}/.agent-browser/browsers/chrome-1.0.0.0/chrome --headless"
    assert (
        browser_engine.remove_old_browsers("agent-browser", tmp_path, [command]) == []
    )
    assert used.is_dir()


def namespace_folder(browser: ModuleType, tool: str, folder: Path) -> Path:
    done = subprocess.run(
        [tool, "session", "info", "--json"],
        env=browser.checkout_space(folder),
        capture_output=True,
        text=True,
        check=True,
    )
    return Path(json.loads(done.stdout)["data"]["socketDir"]).parent


def test_closing_the_last_session_of_a_checkout_removes_its_namespace_and_keeps_another_checkout_working(
    tmp_path: Path, browser: ModuleType
) -> None:
    from test_browser import plain_step, session

    tool = browser.ensure_tool()
    mine, other = (browser.output_folder(tmp_path / name) for name in ("a", "b"))
    opened = [(mine, session()), (mine, session()), (other, session())]
    try:
        for folder, name in opened:
            browser.require(browser.run_tool(tool, folder, name, "open", "about:blank"))
        space = namespace_folder(browser, tool, mine)
        shot = mine / "kept.png"
        plain_step(tmp_path / "a", opened[1][1], "screenshot", str(shot))
        plain_step(tmp_path / "a", opened[1][1], "click", "body")
        browser.run_tool(tool, mine, opened[0][1], "close")
        assert space.is_dir()
        plain_step(tmp_path / "a", opened[1][1], "close")
        assert not space.exists()
        assert shot.is_file()
        assert browser_notes.actions_file(mine, opened[1][1]).is_file()
        answer = browser.run_tool(tool, other, opened[2][1], "eval", "1 + 1")
        assert browser.require(answer).strip() == "2"
    finally:
        for folder, name in opened:
            browser.run_tool(tool, folder, name, "close")
    assert not namespace_folder(browser, tool, other).exists()


def test_a_test_run_keeps_every_browser_namespace_in_its_seal_folder(
    tmp_path: Path, browser: ModuleType
) -> None:
    import conftest

    space = namespace_folder(browser, browser.ensure_tool(), tmp_path / "checkout")
    assert not space.is_relative_to(Path.home() / ".agent-browser")
    assert space.resolve().is_relative_to(conftest.BROWSER_SEAL.resolve())


@pytest.mark.parametrize(
    ("sessions", "socket", "kept"),
    [(["open"], "run", True), ([], "elsewhere", True), ([], "run", False)],
    ids=["open-session", "other-folder", "last-closed"],
)
def test_the_namespace_goes_only_when_no_session_is_open_and_the_tool_names_its_own_folder(
    tmp_path: Path, sessions: list[str], socket: str, kept: bool
) -> None:
    space = tmp_path / "namespaces/he-mine"
    (space / "run").mkdir(parents=True)
    listing = json.dumps({"data": {"sessions": sessions}})
    info = json.dumps({"data": {"socketDir": str(space / socket)}})
    tool = tmp_path / "agent-browser"
    tool.write_text(
        f"#!/bin/sh\ncase $2 in list) echo '{listing}';; info) echo '{info}';; esac\n"
    )
    tool.chmod(0o755)
    env = {**os.environ, "AGENT_BROWSER_NAMESPACE": "he-mine"}
    browser_engine.drop_namespace(str(tool), tmp_path, env)
    assert space.is_dir() is kept


def quiet_tool(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    script: str = "exit 0",
) -> Mock:
    tool = tmp_path / "agent-browser"
    tool.write_text(f"#!/bin/sh\n{script}\n")
    tool.chmod(0o755)
    monkeypatch.setattr(browser, "ensure_tool", lambda: str(tool))
    monkeypatch.chdir(tmp_path)
    started = Mock()
    monkeypatch.setattr(os, "execve", started)
    return started


@pytest.mark.parametrize(
    "flags", [["--json"], ["--state", "state.json"], ["--ignore-https-errors"]]
)
def test_a_close_after_a_global_flag_still_removes_the_namespace(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    flags: list[str],
) -> None:
    started = quiet_tool(tmp_path, monkeypatch, browser)
    dropped: list[str] = []

    def drop(_tool: str, _folder: Path, env: dict[str, str]) -> list[str]:
        dropped.append(env["AGENT_BROWSER_NAMESPACE"])
        return []

    monkeypatch.setattr(browser_engine, "drop_namespace", drop)
    assert browser.browser_command(tmp_path, ["--session", "s", *flags, "close"]) == 0
    space = browser.checkout_space(browser.output_folder(tmp_path))
    assert dropped == [space["AGENT_BROWSER_NAMESPACE"]]
    started.assert_not_called()


def test_a_step_that_types_the_word_close_keeps_the_session_records(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    calls = tmp_path / "calls.txt"
    listed = '{"success":true,"data":{"sessions":["s"]}}'
    quiet_tool(
        tmp_path, monkeypatch, browser, f"echo \"$*\" >> '{calls}'\necho '{listed}'"
    )
    records = browser_notes.route_file(browser.output_folder(tmp_path), "s")
    records.write_text("route.js\n")
    step = ["--session", "s", "fill", "#status", "close"]
    assert browser.browser_command(tmp_path, step) == 0
    assert " ".join(step) in calls.read_text().splitlines()
    assert records.read_text() == "route.js\n"


def test_a_close_whose_session_listing_fails_keeps_the_session_records(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    calls = tmp_path / "calls.txt"
    quiet_tool(tmp_path, monkeypatch, browser, f"echo \"$*\" >> '{calls}'\necho no")
    records = browser_notes.route_file(browser.output_folder(tmp_path), "s")
    records.write_text("route.js\n")
    assert browser.browser_command(tmp_path, ["--session", "s", "close"]) == 0
    assert calls.read_text().splitlines()[-2:] == [
        "--session s close",
        "session list --json",
    ]
    assert records.read_text() == "route.js\n"


def test_a_session_file_that_is_not_text_names_the_read_that_failed(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    quiet_tool(tmp_path, monkeypatch, browser)
    folder = browser.output_folder(tmp_path)
    browser_notes.route_file(folder, "s").write_bytes(
        b"\xcf\xfa\xed\xfe\x07\x00\x00\x01"
    )
    assert browser.browser_command(tmp_path, ["--session", "s", "close"]) == 1
    shown = capsys.readouterr().err
    assert "can't decode byte 0xcf" in shown
    assert "browser_notes.py:" in shown
    assert "route_file(folder, session).read_text()" in shown


def _fake_agent_browser_install(
    root: Path,
    *,
    os_name: str = "darwin",
    bin_candidates: dict[str, bytes] | None = None,
    pkg_binary: tuple[str, str, bytes] | None = None,
) -> tuple[Path, Path]:
    """Create a realistic npm/mise agent-browser install layout and return (bin_entry, pkg_root)."""
    pkg_root = root / "node_modules/agent-browser"
    (pkg_root / "bin").mkdir(parents=True)
    (pkg_root / "package.json").write_text('{"name":"agent-browser"}\n')
    launcher = pkg_root / "bin/agent-browser.js"
    launcher.write_text("#!/usr/bin/env node\n")
    launcher.chmod(0o755)
    for name, data in (bin_candidates or {}).items():
        path = pkg_root / "bin" / name
        path.write_bytes(data)
        path.chmod(0o755)
    if pkg_binary is not None:
        pkg_name, file_name, data = pkg_binary
        packaged = root / "node_modules" / pkg_name / "bin" / file_name
        packaged.parent.mkdir(parents=True)
        packaged.write_bytes(data)
        packaged.chmod(0o755)
    if os_name == "win32":
        bin_entry = root / "agent-browser.cmd"
        bin_entry.write_text(
            "@ECHO off\r\n"
            '"%_prog%"  "%dp0%\\node_modules\\agent-browser\\bin\\agent-browser.js" %*\r\n'
        )
        return bin_entry, pkg_root
    bin_entry = root / "bin/agent-browser"
    bin_entry.parent.mkdir(parents=True, exist_ok=True)
    bin_entry.symlink_to("../node_modules/agent-browser/bin/agent-browser.js")
    return bin_entry, pkg_root


def _set_host(
    monkeypatch: pytest.MonkeyPatch,
    os_name: str,
    machine: str,
    libc: str | None = None,
) -> None:
    monkeypatch.setattr(sys, "platform", os_name)
    monkeypatch.setattr(platform, "machine", lambda: machine)
    if libc is not None:
        chosen = libc

        def fake_libc(_arch: str) -> str:
            return chosen

        monkeypatch.setattr(browser_engine, "host_libc", fake_libc)


@pytest.mark.parametrize(
    ("os_name", "machine", "libc", "expected"),
    [
        (
            "darwin",
            "arm64",
            None,
            (
                "@agent-browser/cli-darwin-arm64",
                "agent-browser",
                ("agent-browser-darwin-arm64",),
            ),
        ),
        (
            "darwin",
            "x86_64",
            None,
            (
                "@agent-browser/cli-darwin-x64",
                "agent-browser",
                ("agent-browser-darwin-x64",),
            ),
        ),
        (
            "linux",
            "x86_64",
            "glibc",
            (
                "@agent-browser/cli-linux-x64-gnu",
                "agent-browser",
                ("agent-browser-linux-x64",),
            ),
        ),
        (
            "linux",
            "aarch64",
            "glibc",
            (
                "@agent-browser/cli-linux-arm64-gnu",
                "agent-browser",
                ("agent-browser-linux-arm64",),
            ),
        ),
        (
            "linux",
            "x86_64",
            "musl",
            (
                "@agent-browser/cli-linux-x64-musl",
                "agent-browser",
                ("agent-browser-linux-musl-x64",),
            ),
        ),
        (
            "linux",
            "arm64",
            "musl",
            (
                "@agent-browser/cli-linux-arm64-musl",
                "agent-browser",
                ("agent-browser-linux-musl-arm64",),
            ),
        ),
        (
            "win32",
            "AMD64",
            None,
            (
                "@agent-browser/cli-win32-x64-msvc",
                "agent-browser.exe",
                ("agent-browser-win32-x64.exe",),
            ),
        ),
        (
            "win32",
            "ARM64",
            None,
            (
                "@agent-browser/cli-win32-x64-msvc",
                "agent-browser.exe",
                ("agent-browser-win32-arm64.exe", "agent-browser-win32-x64.exe"),
            ),
        ),
    ],
)
def test_resolve_native_browser_matches_launcher_lookup_and_falls_back(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    os_name: str,
    machine: str,
    libc: str | None,
    expected: tuple[str, str, tuple[str, ...]],
) -> None:
    _set_host(monkeypatch, "freebsd", "x86_64")
    assert browser_engine.native_target() is None
    _set_host(monkeypatch, "linux", "riscv64", "glibc")
    assert browser_engine.native_target() is None

    _set_host(monkeypatch, os_name, machine, libc)
    assert browser_engine.native_target() == browser_engine.NativeTarget(*expected)

    pkg_name, file_name, candidates = expected
    fresh_entry, _ = _fake_agent_browser_install(
        tmp_path / "fresh",
        os_name=os_name,
        pkg_binary=(pkg_name, file_name, b"native-bin"),
    )
    packaged = tmp_path / "fresh/node_modules" / pkg_name / "bin" / file_name
    if os_name != "win32":
        packaged.chmod(0o644)
    assert browser_engine.resolve_native_browser(str(fresh_entry)) == str(packaged)
    if os_name != "win32":
        assert os.access(packaged, os.X_OK)

    mat_entry, mat_pkg = _fake_agent_browser_install(
        tmp_path / "mat",
        os_name=os_name,
        bin_candidates={candidates[0]: b"materialized"},
        pkg_binary=(pkg_name, file_name, b"packaged"),
    )
    assert browser_engine.resolve_native_browser(str(mat_entry)) == str(
        mat_pkg / "bin" / candidates[0]
    )

    empty_entry, _ = _fake_agent_browser_install(
        tmp_path / "empty",
        os_name=os_name,
        bin_candidates={candidates[0]: b""},
        pkg_binary=(pkg_name, file_name, b"packaged"),
    )
    assert browser_engine.resolve_native_browser(str(empty_entry)) == str(
        tmp_path / "empty/node_modules" / pkg_name / "bin" / file_name
    )

    both_empty, _ = _fake_agent_browser_install(
        tmp_path / "both-empty",
        os_name=os_name,
        bin_candidates={candidates[0]: b""},
        pkg_binary=(pkg_name, file_name, b""),
    )
    assert browser_engine.resolve_native_browser(str(both_empty)) == str(both_empty)

    fake = tmp_path / "standalone/agent-browser"
    fake.parent.mkdir()
    fake.write_text("#!/bin/sh\nexit 0\n")
    fake.chmod(0o755)
    if os_name == "win32":
        assert browser_engine.resolve_native_browser(str(fake)) == str(fake)
    else:
        monkeypatch.setenv("PATH", str(fake.parent))
        assert browser_engine.agent_browser() == str(fake)


def test_browser_engine_imports_without_fcntl_and_resolves_windows_shim(
    tmp_path: Path,
) -> None:
    version = TOOL_VERSIONS["agent-browser"]
    data_dir = tmp_path / "mise-win"
    root = data_dir / "installs/npm-agent-browser" / version
    cmd_shim, _ = _fake_agent_browser_install(
        root,
        os_name="win32",
        pkg_binary=("@agent-browser/cli-win32-x64-msvc", "agent-browser.exe", b"MZ"),
    )
    ps1_shim = root / "agent-browser.ps1"
    ps1_shim.write_text(
        '& "$basedir/node_modules/agent-browser/bin/agent-browser.js" $args\n'
    )
    local_shim = root / "node_modules/.bin/agent-browser.cmd"
    local_shim.parent.mkdir(parents=True)
    local_shim.write_text(
        '@ECHO off\r\n"%_prog%"  "%dp0%\\..\\agent-browser\\bin\\agent-browser.js" %*\r\n'
    )
    expected = str(
        (
            root
            / "node_modules/@agent-browser/cli-win32-x64-msvc/bin/agent-browser.exe"
        ).resolve()
    )
    hooks_dir = str(Path(browser_engine.__file__).parent)
    code = (
        "import json, platform, shutil, subprocess, sys\n"
        "from pathlib import Path\n"
        "sys.modules['fcntl'] = None\n"
        "sys.platform = 'win32'\n"
        "platform.machine = lambda: 'AMD64'\n"
        f"sys.path.insert(0, {hooks_dir!r})\n"
        "import browser_engine, tool_setup\n"
        "out = [browser_engine.resolve_native_browser(p) for p in sys.argv[1:4]]\n"
        "probed = []\n"
        "class FakeProbe:\n"
        "    returncode = 0\n"
        "    stderr = ''\n"
        "    def __init__(self, cmd, **_kw): probed.append(cmd)\n"
        "    def communicate(self, timeout=None): return ('', self.stderr)\n"
        "shutil.which = lambda _name: sys.argv[1]\n"
        "subprocess.Popen = FakeProbe\n"
        f"broken = tool_setup.broken_tools(['npm:agent-browser@{version}'], Path(sys.argv[4]), 5, all_tools=True)\n"
        "FakeProbe.returncode = 1\n"
        "FakeProbe.stderr = 'probe failed\\n'\n"
        f"failed = tool_setup.broken_tools(['npm:agent-browser@{version}'], Path(sys.argv[4]), 5, all_tools=True)\n"
        "print(json.dumps({'out': out, 'probed': probed, 'broken': broken, 'failed': failed}))\n"
    )
    done = subprocess.run(
        [
            sys.executable,
            "-c",
            code,
            str(cmd_shim),
            str(ps1_shim),
            str(local_shim),
            str(data_dir),
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    assert json.loads(done.stdout) == {
        "out": [expected, expected, expected],
        "probed": [[expected, "--version"], [expected, "--version"]],
        "broken": {},
        "failed": {
            f"npm:agent-browser@{version}": [
                version,
                f"tool install broken: agent-browser {version} probe failed",
            ]
        },
    }


def test_broken_tools_probes_agent_browser_native_binary_directly(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    target = browser_engine.native_target()
    assert target is not None
    version = TOOL_VERSIONS["agent-browser"]
    data_dir = tmp_path / "mise-data"
    install = data_dir / "installs/npm-agent-browser" / version
    bin_entry, pkg_root = _fake_agent_browser_install(
        install,
        pkg_binary=(target.package_name, target.file, b"#!/bin/sh\necho 0.45.0\n"),
    )
    (pkg_root / "bin/agent-browser.js").write_text(
        "#!/bin/sh\necho js-launcher-invoked >&2\nexit 1\n"
    )
    (pkg_root / "bin/agent-browser.js").chmod(0o755)
    monkeypatch.setenv("PATH", str(bin_entry.parent))
    assert (
        tool_setup.broken_tools(
            [f"npm:agent-browser@{version}"], data_dir, 10, all_tools=True
        )
        == {}
    )

    outer = tmp_path / "workspace"
    outer_bin = outer / "node_modules" / target.package_name / "bin" / target.file
    outer_bin.parent.mkdir(parents=True)
    outer_bin.write_bytes(b"#!/bin/sh\necho 0.45.0\n")
    outer_bin.chmod(0o644)
    broken_data = outer / "mise-data"
    broken_install = broken_data / "installs/npm-agent-browser" / version
    broken_entry, broken_pkg = _fake_agent_browser_install(broken_install)
    (broken_pkg / "bin/agent-browser.js").write_text("#!/bin/sh\necho 0.45.0\n")
    (broken_pkg / "bin/agent-browser.js").chmod(0o755)
    monkeypatch.setenv("PATH", str(broken_entry.parent))
    assert f"npm:agent-browser@{version}" in tool_setup.broken_tools(
        [f"npm:agent-browser@{version}"], broken_data, 10, all_tools=True
    )
    assert stat.S_IMODE(outer_bin.stat().st_mode) == 0o644
    assert not os.access(outer_bin, os.X_OK)


def test_agent_browser_uses_native_binary_for_real_installed_tool(
    browser: ModuleType,
) -> None:
    tool = browser.ensure_tool()
    path = Path(tool)
    assert path.suffix != ".js"
    assert not path.is_symlink()
    assert path.stat().st_size > 0
    done = subprocess.run(
        [tool, "--version"], capture_output=True, text=True, check=True
    )
    assert "agent-browser" in done.stdout.lower() or done.stdout.strip()


@pytest.mark.parametrize(
    "relative",
    [
        "node_modules/agent-browser/bin/agent-browser-darwin-arm64",
        "node_modules/@agent-browser/cli-darwin-arm64/bin/agent-browser",
    ],
    ids=["materialized-bin", "platform-package-bin"],
)
def test_remove_old_browsers_finds_version_folder_from_native_binary_path(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, relative: str
) -> None:
    for key in ("HARD_ENG_NATIVE_DATA_DIR", "MISE_DATA_DIR", "RUNNER_TEMP"):
        monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    markers = tmp_path / "shared"
    versions = markers / "shared/mise/data/installs/npm-agent-browser"
    kept_tool = versions / TOOL_VERSIONS["agent-browser"] / relative
    old_tool, used_tool, newer_tool = (
        versions / "0.44.0",
        versions / "0.43.0",
        versions / "99.0.0",
    )
    for folder in (kept_tool.parent, old_tool, used_tool, newer_tool):
        folder.mkdir(parents=True)
    kept_tool.write_bytes(b"native")
    (versions / "latest").symlink_to(versions / TOOL_VERSIONS["agent-browser"])
    (versions / "0.44").symlink_to(old_tool)
    commands = [
        f"{used_tool}/node_modules/@agent-browser/cli-darwin-arm64/bin/agent-browser"
    ]

    gone = browser_engine.remove_old_browsers(str(kept_tool), markers, commands)
    assert gone == [old_tool]
    assert sorted(p.name for p in versions.iterdir()) == sorted(
        [TOOL_VERSIONS["agent-browser"], "0.43.0", "99.0.0", "latest"]
    )

    outside_versions = tmp_path / "outside/installs/npm-agent-browser"
    outside_tool = outside_versions / TOOL_VERSIONS["agent-browser"] / relative
    outside_sibling = outside_versions / "0.44.0"
    outside_tool.parent.mkdir(parents=True)
    outside_sibling.mkdir()
    outside_tool.write_bytes(b"native")
    assert browser_engine.remove_old_browsers(str(outside_tool), markers, []) == []
    assert outside_sibling.is_dir()

    linked_versions = tmp_path / "ext/installs/npm-agent-browser"
    linked_sibling = linked_versions / "0.44.0"
    linked_sibling.mkdir(parents=True)
    (linked_versions / TOOL_VERSIONS["agent-browser"]).symlink_to(
        versions / TOOL_VERSIONS["agent-browser"]
    )
    linked_tool = linked_versions / TOOL_VERSIONS["agent-browser"] / relative
    assert browser_engine.remove_old_browsers(str(linked_tool), markers, commands) == []
    assert linked_sibling.is_dir()

    dev_store, native_store = tmp_path / "dev-mise", tmp_path / "native-mise"
    dev_tool = (
        dev_store
        / "installs/npm-agent-browser"
        / TOOL_VERSIONS["agent-browser"]
        / relative
    )
    dev_old = dev_store / "installs/npm-agent-browser/0.44.0"
    native_tool = (
        native_store
        / "installs/npm-agent-browser"
        / TOOL_VERSIONS["agent-browser"]
        / relative
    )
    native_old = native_store / "installs/npm-agent-browser/0.44.0"
    for folder in (dev_tool.parent, dev_old, native_tool.parent, native_old):
        folder.mkdir(parents=True)
    dev_tool.write_bytes(b"native")
    native_tool.write_bytes(b"native")
    monkeypatch.setenv("MISE_DATA_DIR", str(dev_store))
    monkeypatch.setenv("HARD_ENG_NATIVE_DATA_DIR", str(native_store))
    assert browser_engine.remove_old_browsers(str(dev_tool), markers, []) == []
    assert dev_old.is_dir()
    assert browser_engine.remove_old_browsers(str(native_tool), markers, []) == [
        native_old
    ]
    monkeypatch.delenv("HARD_ENG_NATIVE_DATA_DIR")
    markers_old = versions / "0.42.0"
    markers_old.mkdir()
    assert browser_engine.remove_old_browsers(str(kept_tool), markers, []) == []
    assert markers_old.is_dir()
    assert browser_engine.remove_old_browsers(str(dev_tool), markers, []) == [dev_old]


def _age_dir(folder: Path, stamp: float) -> None:
    for item in (*folder.rglob("*"), folder):
        os.utime(item, (stamp, stamp))


def _make_ns(root: Path, name: str, *, stamp: float | None = None) -> Path:
    space = root / name
    (space / "run").mkdir(parents=True, exist_ok=True)
    (space / "run/s1.target").write_text("{}")
    if stamp is not None:
        _age_dir(space, stamp)
    return space


def test_namespace_roots_and_live_unix_socket_guard(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    home, xdg, seal = tmp_path / "home", tmp_path / "xdg", tmp_path / "seal"
    default_ns = home / ".agent-browser/namespaces"
    xdg_ns = xdg / "agent-browser/namespaces"
    seal_ns = seal / "namespaces"
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("AGENT_BROWSER_SOCKET_DIR", str(seal))
    assert browser_engine.namespace_roots() == [seal_ns]
    monkeypatch.delenv("AGENT_BROWSER_SOCKET_DIR", raising=False)
    monkeypatch.setenv("XDG_RUNTIME_DIR", str(xdg))
    assert browser_engine.namespace_roots() == [xdg_ns, default_ns]
    monkeypatch.delenv("XDG_RUNTIME_DIR", raising=False)
    assert browser_engine.namespace_roots() == [default_ns]

    stale_in_home = _make_ns(default_ns, "he-00000000ab", stamp=OLD)
    xdg_ns.parent.mkdir(parents=True)
    xdg_ns.symlink_to(default_ns)
    monkeypatch.setenv("XDG_RUNTIME_DIR", str(xdg))
    assert browser_engine.remove_stale_namespaces([], commands=[]) == [stale_in_home]
    assert not stale_in_home.exists()

    dead_wt = tmp_path / "removed-sock-wt"
    # Socket paths on macOS must stay <= 104 bytes; create live socket in /tmp.
    with tempfile.TemporaryDirectory(dir="/tmp", prefix="he-sock-") as short_root:
        monkeypatch.setenv("AGENT_BROWSER_SOCKET_DIR", short_root)
        short_ns = Path(short_root) / "namespaces"
        live_sock = _make_ns(
            short_ns, browser_engine.checkout_namespace(dead_wt / ".hard-eng/browser")
        )
        server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        server.bind(str(live_sock / "run/s1.sock"))
        server.listen(1)
        try:
            assert (
                browser_engine.remove_stale_namespaces(
                    [], dead_checkouts=[dead_wt], commands=[]
                )
                == []
            )
            assert live_sock.is_dir()
        finally:
            server.close()
        assert browser_engine.remove_stale_namespaces(
            [], dead_checkouts=[dead_wt], commands=[]
        ) == [live_sock]
        assert not live_sock.exists()


def test_remove_stale_namespaces_sweeps_dead_and_stale_and_keeps_live_or_existing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import fcntl

    home, xdg = tmp_path / "home", tmp_path / "xdg"
    default_ns = home / ".agent-browser/namespaces"
    xdg_ns = xdg / "agent-browser/namespaces"
    monkeypatch.delenv("AGENT_BROWSER_SOCKET_DIR", raising=False)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("XDG_RUNTIME_DIR", str(xdg))
    existing_wt = tmp_path / "existing-wt"
    existing_wt.mkdir()
    dead_wt = tmp_path / "removed-wt"
    live_pid_wt, live_cmd_wt, live_lock_wt = (
        tmp_path / name for name in ("live-pid-wt", "live-cmd-wt", "live-lock-wt")
    )

    kept_wt = _make_ns(
        default_ns,
        browser_engine.checkout_namespace(existing_wt / ".hard-eng/browser"),
        stamp=OLD,
    )
    fresh_legacy = _make_ns(default_ns, "he-0000000008")
    ps_calls: list[int] = []
    monkeypatch.setattr(
        browser_engine, "running_commands", lambda: ps_calls.append(1) or []
    )
    assert browser_engine.remove_stale_namespaces([existing_wt]) == []
    assert ps_calls == []

    dead_by_arg = _make_ns(
        default_ns, browser_engine.checkout_namespace(dead_wt / ".hard-eng/browser")
    )
    dead_test = _make_ns(xdg_ns, "he-test-999999")
    stale_legacy = _make_ns(default_ns, "he-0000000002", stamp=OLD)
    (stale_legacy / "run/dead.pid").write_text("999999\n")
    _age_dir(stale_legacy, OLD)
    bare_he_test = _make_ns(xdg_ns, "he-test", stamp=OLD)
    bare_hash = _make_ns(default_ns, browser_engine.checkout_namespace(dead_wt))
    live_pid = _make_ns(
        default_ns, browser_engine.checkout_namespace(live_pid_wt / ".hard-eng/browser")
    )
    (live_pid / "run/s1.pid").write_text(f"{os.getpid()}\n")
    live_cmd = _make_ns(
        default_ns, browser_engine.checkout_namespace(live_cmd_wt / ".hard-eng/browser")
    )
    live_lock = _make_ns(
        default_ns,
        browser_engine.checkout_namespace(live_lock_wt / ".hard-eng/browser"),
    )
    live_test = _make_ns(default_ns, f"he-test-{os.getpid()}")
    user_ns = _make_ns(default_ns, "custom-user", stamp=OLD)
    link_target = tmp_path / "outside-target"
    link_target.mkdir()
    symlink_ns = default_ns / "he-0000000009"
    symlink_ns.symlink_to(link_target)

    dead_list = [dead_wt, live_pid_wt, live_cmd_wt, live_lock_wt]
    monkeypatch.setattr(browser_engine, "running_commands", lambda: None)
    assert (
        browser_engine.remove_stale_namespaces([existing_wt], dead_checkouts=dead_list)
        == []
    )
    with (live_lock / "run/s1.lock").open("w") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        gone = browser_engine.remove_stale_namespaces(
            [existing_wt],
            dead_checkouts=dead_list,
            commands=[f"agent-browser {live_cmd}/run/s1.sock"],
        )

    assert sorted(gone) == sorted([dead_by_arg, dead_test, stale_legacy])
    kept = (
        bare_he_test,
        bare_hash,
        kept_wt,
        live_pid,
        live_cmd,
        live_lock,
        live_test,
        fresh_legacy,
        user_ns,
        link_target,
    )
    assert all(folder.is_dir() for folder in kept)
    assert symlink_ns.is_symlink()


def test_sweep_keeps_a_real_live_agent_browser_session_and_removes_dead_sibling(
    tmp_path: Path, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_browser import session

    tool = browser.ensure_tool()
    live_root = browser.output_folder(tmp_path / "live")
    dead_root = tmp_path / "gone"
    sess = session()
    with tempfile.TemporaryDirectory(dir="/tmp", prefix="he-sweep-") as sock_dir:
        monkeypatch.setenv("AGENT_BROWSER_SOCKET_DIR", sock_dir)
        live_env = {
            **browser.checkout_space(live_root, sess),
            "AGENT_BROWSER_SOCKET_DIR": sock_dir,
        }
        dead_ns = (
            Path(sock_dir)
            / "namespaces"
            / browser_engine.checkout_namespace(dead_root / ".hard-eng/browser")
        )
        (dead_ns / "run").mkdir(parents=True)
        live_ns = Path(sock_dir) / "namespaces" / live_env["AGENT_BROWSER_NAMESPACE"]
        try:
            subprocess.run(
                [tool, "--session", sess, "open", "about:blank"],
                cwd=live_root,
                env=live_env,
                capture_output=True,
                text=True,
                check=True,
            )
            gone = browser_engine.remove_stale_namespaces(
                [], dead_checkouts=[dead_root, tmp_path / "live"]
            )
            assert gone == [dead_ns]
            assert live_ns.is_dir()
            reply = subprocess.run(
                [tool, "--session", sess, "eval", "1 + 1"],
                cwd=live_root,
                env=live_env,
                capture_output=True,
                text=True,
                check=True,
            )
            assert reply.stdout.strip() == "2"
        finally:
            subprocess.run(
                [tool, "--session", sess, "close"],
                cwd=live_root,
                env=live_env,
                capture_output=True,
                text=True,
                check=False,
            )
