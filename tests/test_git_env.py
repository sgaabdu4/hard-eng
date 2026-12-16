"""A test run started with the caller's repository in GIT_DIR or another repo-locating variable never touches that repository (#930)."""

import importlib.util
import os
import subprocess
import sys
from pathlib import Path

import pytest
from conftest import SOURCE, git
from process_group import GIT_ENV_STRIP

CONFIG_ONLY = {"GIT_CONFIG", "GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT"}
BARE_INIT = """
import sys
sys.path.insert(0, sys.argv[1])
import conftest
from pathlib import Path
work = Path(sys.argv[2])
conftest.init(work / "repo")
(work / "remote.git").mkdir()
conftest.git(work / "remote.git", "init", "-q", "--bare")
"""


def test_a_test_with_an_inherited_git_dir_builds_its_own_repositories(
    tmp_path: Path,
) -> None:
    sentinel = tmp_path / "sentinel"
    git(tmp_path, "init", "-q", str(sentinel))
    work = tmp_path / "work"
    work.mkdir()
    subprocess.run(
        [sys.executable, "-c", BARE_INIT, str(SOURCE / "tests"), str(work)],
        env=os.environ | {"GIT_DIR": str(sentinel / ".git")},
        check=False,
    )
    assert git(sentinel, "config", "core.bare") == "false"
    assert (work / "repo/.git/config").is_file()
    assert (work / "remote.git/HEAD").is_file()


def test_the_cleared_names_cover_every_repo_locating_variable_git_lists() -> None:
    listed = subprocess.run(
        ["git", "rev-parse", "--local-env-vars"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.split()
    assert set(listed) - CONFIG_ONLY <= GIT_ENV_STRIP


@pytest.mark.parametrize("entry", ["pre-push", "check"])
def test_a_check_started_with_an_inherited_git_dir_gives_its_gates_none(
    entry: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_runner
    import ship_actions

    seen: dict[str, str | None] = {}

    def record(*_args: object, **_kwargs: object) -> int:
        seen.update((name, os.environ.get(name)) for name in ("GIT_DIR", "GIT_PREFIX"))
        return 0

    monkeypatch.setattr(os, "environ", os.environ.copy())
    monkeypatch.setenv("GIT_DIR", "/elsewhere/.git")
    monkeypatch.setenv("GIT_PREFIX", "sub/")
    monkeypatch.setattr(ship_actions, "pre_push", record)
    monkeypatch.setattr(gate_runner, "check", record)
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", entry])
    assert gate_runner.main() == 0
    assert seen == {"GIT_DIR": None, "GIT_PREFIX": None}


def capture_yaml_bootstrap(
    monkeypatch: pytest.MonkeyPatch, *, prefix_length: int | None = None
) -> list[list[str]]:
    events: list[list[str]] = []

    def no_yaml(_name: str) -> None:
        return None

    def restart(program: str, arguments: list[str]) -> None:
        assert program == "uv"
        events.append(arguments[:prefix_length])

    monkeypatch.setattr(importlib.util, "find_spec", no_yaml)
    monkeypatch.setattr(os, "execvp", restart)
    return events


def capture_codex_yaml_bootstrap(monkeypatch: pytest.MonkeyPatch) -> list[list[str]]:
    monkeypatch.setattr(os, "environ", os.environ.copy())
    monkeypatch.setenv("CODEX_SANDBOX_NETWORK_DISABLED", "1")
    monkeypatch.setenv("UV_CACHE_DIR", "chosen-cache")
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.setenv("HARD_ENG_RESTARTED", "")
    return capture_yaml_bootstrap(monkeypatch, prefix_length=3)


def test_commit_secrets_bootstraps_python_in_codex(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import gate_runner
    import push_text

    events = capture_codex_yaml_bootstrap(monkeypatch)

    def check(_root: Path, _base: str | None) -> int:
        events.append(["secrets"])
        return 27

    monkeypatch.setattr(push_text, "commit_secrets_check", check)
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check", "--commit-secrets"])

    assert gate_runner.main() == 27
    assert events == [["uv", "run", "--offline"], ["secrets"]]


def test_commit_secrets_with_yaml_skips_uv_cache_setup(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import gate_runner
    import push_text

    def check(_root: Path, _base: str | None) -> int:
        return 27

    monkeypatch.setenv("CODEX_SANDBOX_NETWORK_DISABLED", "1")
    monkeypatch.setattr("sandbox_uv_cache.prepare_sandbox_uv_cache", None)
    monkeypatch.setattr(push_text, "commit_secrets_check", check)
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check", "--commit-secrets"])

    assert gate_runner.main() == 27


def test_sandbox_gate_uses_the_uv_user_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_tool_environment import sandbox_gate_cache
    from tool_setup import command_uv_env

    config_dir = tmp_path / "config" / "uv"
    config_dir.mkdir(parents=True)
    (config_dir / "uv.toml").write_text(f'cache-dir = "{tmp_path / "warm"}"\n')
    monkeypatch.setenv("XDG_CONFIG_HOME", str(config_dir.parent))
    sandbox_gate_cache(tmp_path, monkeypatch)
    env = command_uv_env(["uv", "run"], directory=tmp_path)
    result = subprocess.check_output(
        ["uv", "cache", "dir"], cwd=tmp_path, env=env, text=True
    )
    assert Path(result.strip()) == tmp_path / "warm"
