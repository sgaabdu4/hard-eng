import subprocess
from pathlib import Path
from types import ModuleType

import browser_engine
import pytest
from browser_engine import LINUX_SHELLS
from test_browser import keep_hosted_sandbox


def limited_host(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> tuple[Path, Path]:
    """A host that limits user namespaces; returns the profile file and the folder that stands for the kernel's loaded profiles."""
    limit, profile = tmp_path / "limit", tmp_path / "apparmor/agent-browser-chrome"
    limit.write_text("1\n")
    loaded = tmp_path / "kernel/profiles"
    monkeypatch.setattr(browser, "USERNS_LIMIT", limit)
    monkeypatch.setattr(browser_engine, "CHROME_PROFILE", profile)
    monkeypatch.setattr(browser_engine, "LOADED_PROFILES", loaded, raising=False)
    return profile, loaded


def test_a_profile_that_the_kernel_did_not_load_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    profile, loaded = limited_host(tmp_path, monkeypatch, browser)
    profile.parent.mkdir()
    profile.write_text(f"profile agent-browser-chrome {LINUX_SHELLS} {{}}\n")
    assert browser.sandbox_refusal([]) is None
    (loaded / "chrome.3").mkdir(parents=True)
    refused = browser.sandbox_refusal([])
    assert refused is not None
    assert f"sudo apparmor_parser -r {profile}" in refused
    (loaded / "agent-browser-chrome.7").mkdir()
    assert browser.sandbox_refusal([]) is None


def stand_in(folder: Path, name: str, body: str) -> None:
    folder.mkdir(exist_ok=True)
    (folder / name).write_text(f"#!/bin/sh\n{body}\n")
    (folder / name).chmod(0o755)


def test_the_printed_root_step_installs_an_absent_loader(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    profile, loaded = limited_host(tmp_path, monkeypatch, browser)
    loaded.mkdir(parents=True)
    tools, log = tmp_path / "bin", tmp_path / "apt"
    load = f"mkdir {loaded}/agent-browser-chrome.1"
    parser = f'#!/bin/sh\\n[ "$1" = -r ] && grep -q userns "$2" && {load}\\n'
    stand_in(tools, "sudo", 'exec "$@"')
    stand_in(
        tools,
        "apt-get",
        f'echo "$*" >> {log}\nif [ "$1" = install ]; then\n'
        f"  mkdir -p {profile.parent}\n"
        f"  printf '{parser}' > {tools}/apparmor_parser\n"
        f"  chmod 755 {tools}/apparmor_parser\nfi",
    )
    monkeypatch.setenv("PATH", f"{tools}:/usr/bin:/bin")
    monkeypatch.setattr(browser_engine, "LOADER_FOLDERS", (), raising=False)

    refused = browser.sandbox_refusal([])
    assert refused is not None
    step = refused.split("once, as root:\n")[1]
    subprocess.run(["sh", "-c", step], check=True)

    assert log.read_text().splitlines() == ["update", "install -y apparmor"]
    assert browser.sandbox_refusal([]) is None
    assert "apt-get" not in browser_engine.root_step()


def test_refuses_switching_off_the_sandbox(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    switch = ["--session", "a", "--args", "--disable-gpu,--no-sandbox", "open", "x"]
    assert browser.browser_command(tmp_path, switch) == 2
    assert "--no-sandbox" in capsys.readouterr().err
    monkeypatch.setenv("AGENT_BROWSER_ARGS", "--no-sandbox")
    assert browser.browser_command(tmp_path, ["--session", "a", "open", "x"]) == 2
    assert "--no-sandbox" in capsys.readouterr().err
    monkeypatch.delenv("AGENT_BROWSER_ARGS")

    limit, profile = tmp_path / "limit", tmp_path / "apparmor/agent-browser-chrome"
    limit.write_text("1\n")
    monkeypatch.setattr(browser, "USERNS_LIMIT", limit)
    monkeypatch.setattr(browser_engine, "CHROME_PROFILE", profile)
    monkeypatch.setattr(browser_engine, "LOADED_PROFILES", tmp_path / "unread")
    assert browser.browser_command(tmp_path, ["--session", "a", "open", "x"]) == 2
    message = capsys.readouterr().err
    assert f"sudo apparmor_parser -r {profile}" in message
    step = message[message.index("printf") :].split(" | ")[0]
    text = subprocess.run(
        ["sh", "-c", step], capture_output=True, text=True, check=True
    ).stdout
    assert LINUX_SHELLS in text
    assert "  userns,\n" in text
    profile.parent.mkdir()
    profile.write_text(
        text.replace(LINUX_SHELLS, "@{HOME}/.agent-browser/browsers/chrome-*/chrome")
    )
    assert browser.sandbox_refusal(["--session", "a", "open", "x"]) is not None
    profile.write_text(text)
    assert browser.sandbox_refusal(["--session", "a", "open", "x"]) is None


@pytest.mark.parametrize(
    ("runner", "needed", "runs"),
    [
        ("github-hosted", True, 1),
        ("github-hosted", False, 0),
        ("self-hosted", True, 0),
        (None, True, 0),
    ],
)
def test_only_a_hosted_runner_adds_the_sandbox_profile(
    tmp_path: Path, runner: str | None, needed: bool, runs: int
) -> None:
    steps: list[str] = []
    environ = {} if runner is None else {"RUNNER_ENVIRONMENT": runner}
    added = keep_hosted_sandbox(
        environ, lambda: needed, steps.append, tmp_path / "lock"
    )
    assert steps == [browser_engine.root_step()] * runs
    assert added == bool(runs)


def test_a_failed_profile_step_stops_the_tests(tmp_path: Path) -> None:
    def fail(step: str) -> None:
        raise subprocess.CalledProcessError(1, step)

    with pytest.raises(subprocess.CalledProcessError):
        keep_hosted_sandbox(
            {"RUNNER_ENVIRONMENT": "github-hosted"},
            lambda: True,
            fail,
            tmp_path / "lock",
        )
