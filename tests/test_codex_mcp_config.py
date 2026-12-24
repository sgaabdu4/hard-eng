"""An entry of `.codex/config.toml` with two transports, which stops Codex at its start (#1469)."""

import json
from pathlib import Path
from unittest.mock import Mock

import mcp_sync
import pytest
from conftest import git, init
from debt_rules import never_recorded, rule_key
from whole_project import validate_whole_project

CONFIG = ".codex/config.toml"
BOTH = {
    "two lines": (
        '[mcp_servers.docs]\ncommand = "node"\nurl = "https://docs.example.test/mcp"\n',
        3,
    ),
    "url first": (
        '# servers\n[mcp_servers.docs]\nurl = "x"\nargs = ["a.js"]\ncommand = "node"\n',
        3,
    ),
    "switched off": (
        '[mcp_servers.docs]\nenabled = false\ncommand = "node"\nurl = "x"\n',
        4,
    ),
    "empty url": ('[mcp_servers.docs]\ncommand = "node"\nurl = ""\n', 3),
    "empty command": (
        '[mcp_servers.docs]\ncommand = ""\nurl = "https://docs.example.test/mcp"\n',
        3,
    ),
    "inline table": (
        '[mcp_servers]\ndocs = { command = "node", url = "https://docs.example.test/mcp" }\n',
        2,
    ),
}
ONE = {
    "command": '[mcp_servers.docs]\ncommand = "node"\nargs = ["--url", "x"]\n',
    "url": '[mcp_servers.docs]\nurl = "https://docs.example.test/mcp"\n',
    "two servers": (
        '[mcp_servers.docs]\nurl = "https://docs.example.test/mcp"\n'
        '[mcp_servers.tools]\ncommand = "node"\n'
    ),
    "url of the environment": (
        '[mcp_servers.docs]\ncommand = "node"\n'
        '[mcp_servers.docs.env]\nurl = "https://docs.example.test/mcp"\n'
    ),
    "no server": 'model = "x"\n',
}


@pytest.mark.parametrize("case", BOTH)
def test_an_entry_with_both_transports_is_a_finding(case: str) -> None:
    config, line = BOTH[case]
    finding = (
        f"{CONFIG}:{line} server `docs` has both `command` and `url`, and Codex "
        "cannot load such an entry; keep only one of them"
    )
    assert mcp_sync.mcp_drift_hits({CONFIG: config}) == [finding]
    peer = json.dumps({"mcpServers": {"docs": {"command": "node"}}})
    assert finding in mcp_sync.mcp_drift_hits({CONFIG: config, ".mcp.json": peer})


@pytest.mark.parametrize("case", ONE)
def test_an_entry_with_one_transport_is_no_finding(case: str) -> None:
    assert mcp_sync.mcp_drift_hits({CONFIG: ONE[case]}) == []


SECRET = "https://docs.example.test/mcp?key=do-not-print"
USER_URL = f'[mcp_servers.docs]\nurl = "{SECRET}"\n'
USER_COMMAND = '[mcp_servers.docs]\ncommand = "do-not-print"\n'
PROJECT_URL = f'[mcp_servers.docs]\nurl = "{SECRET}"\n'


def trust(folder: Path, level: str = "trusted") -> str:
    return f'[projects."{folder}"]\ntrust_level = "{level}"\n'


def project(tmp_path: Path, config: str, monkeypatch: pytest.MonkeyPatch) -> Path:
    root = tmp_path.resolve() / "project"
    (root / ".codex").mkdir(parents=True)
    (root / ".git").mkdir()
    (root / CONFIG).write_text(config)
    (tmp_path / "home").mkdir()
    monkeypatch.setenv("CODEX_HOME", str(tmp_path / "home"))
    return root


def joined(root: Path) -> list[str]:
    return mcp_sync.mcp_drift_hits({CONFIG: (root / CONFIG).read_text()}, root)


def clash(own: str, other: str, file: str = "$CODEX_HOME/config.toml") -> str:
    line = 2 if own == "url" else 1
    return (
        f"{CONFIG}:{line} server `docs` has `{own}` and {file} gives the same server "
        f"`{other}`; Codex joins the two in a project that it trusts, and then cannot "
        "load its config: use one transport in both files, or another name in one"
    )


@pytest.mark.parametrize(
    ("config", "user", "own", "other"),
    [
        (ONE["command"], USER_URL, "command", "url"),
        (PROJECT_URL, USER_COMMAND, "url", "command"),
        (ONE["command"], USER_URL + "enabled = false\n", "command", "url"),
        (ONE["command"], '[mcp_servers.docs]\nurl = ""\n', "command", "url"),
        (ONE["command"], '[mcp_servers]\ndocs = { url = "x" }\n', "command", "url"),
    ],
)
def test_a_transport_from_each_config_is_a_finding(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    config: str,
    user: str,
    own: str,
    other: str,
) -> None:
    root = project(tmp_path, config, monkeypatch)
    (tmp_path / "home/config.toml").write_text(trust(root) + user)
    assert joined(root) == [clash(own, other)]


def test_a_worktree_takes_the_trust_of_its_main_checkout_unless_it_has_its_own(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path, ONE["command"], monkeypatch)
    main = tmp_path.resolve() / "main"
    (root / ".git").rmdir()
    (root / ".git").write_text(f"gitdir: {main}/.git/worktrees/project\n")
    user = tmp_path / "home/config.toml"
    for trusted in (main, root):
        user.write_text(trust(trusted) + USER_URL)
        assert joined(root) == [clash("command", "url")]
    user.write_text(trust(main) + trust(root, "untrusted") + USER_URL)
    assert joined(root) == []


def test_without_codex_home_the_user_config_of_the_home_folder_is_read(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path, ONE["command"], monkeypatch)
    monkeypatch.delenv("CODEX_HOME")
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    (tmp_path / "home/.codex").mkdir()
    (tmp_path / "home/.codex/config.toml").write_text(trust(root) + USER_URL)
    assert joined(root) == [clash("command", "url", "~/.codex/config.toml")]


LOADED = {
    "no user file": (ONE["command"], None),
    "no user entry": (ONE["command"], "@"),
    "a user file that does not parse": (ONE["command"], "@x = ["),
    "an untrusted project": (ONE["command"], USER_URL),
    "a trusted parent folder only": (ONE["command"], "^" + USER_URL),
    "both command": (ONE["command"], "@" + USER_COMMAND),
    "both url": (PROJECT_URL, "@" + USER_URL),
    "a user entry with both": (
        ONE["command"],
        "@" + USER_URL + USER_COMMAND.partition("\n")[2],
    ),
    "another name": (ONE["command"], "@" + USER_URL.replace("docs]", "tools]")),
    "a switched-off user entry with no transport": (
        ONE["command"],
        "@[mcp_servers.docs]\nenabled = false\n",
    ),
}


@pytest.mark.parametrize("case", LOADED)
def test_configs_that_codex_can_load_give_no_finding(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    config, user = LOADED[case]
    root = project(tmp_path, config, monkeypatch)
    if user is not None:
        user = user.replace("@", trust(root)).replace("^", trust(root.parent))
        (tmp_path / "home/config.toml").write_text(user)
    assert joined(root) == []


@pytest.mark.parametrize(
    ("config", "reads"),
    [(ONE["command"], 1), (BOTH["two lines"][0], 0), (ONE["no server"], 0)],
)
def test_the_user_config_is_read_only_for_a_project_entry_with_one_transport(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, config: str, reads: int
) -> None:
    root = project(tmp_path, config, monkeypatch)
    user = tmp_path / "home/config.toml"
    user.write_text(trust(root) + USER_URL)
    read: list[Path] = []
    plain = Path.read_text

    def spy(path: Path) -> str:
        read.append(path)
        return plain(path)

    monkeypatch.setattr(Path, "read_text", spy)
    mcp_sync.mcp_drift_hits({CONFIG: config}, root)
    assert read.count(user) == reads


@pytest.mark.parametrize("own", ["command", "url"])
def test_a_clash_with_the_user_config_is_never_old_debt(own: str) -> None:
    """The user's config belongs to one machine, so the project's debt record cannot hold it."""
    key = rule_key(mcp_sync.MCP_DRIFT_HEADER)
    assert never_recorded(key, clash(own, "url" if own == "command" else "command"))
    [drift] = mcp_sync.mcp_drift_hits({CONFIG: BOTH["two lines"][0]})
    assert not never_recorded(key, drift)


ODD_USER = {
    "a user file that is no text": b"\xff\xfe",
    "a user file with deep nesting": b"x = " + b"[" * 5000,
}
ODD_GIT = {
    "a git file that is no text": b"\xff\xfe",
    "a git file that names nothing": b"",
    "a git file with a null character": b"gitdir: a\0b",
    "a git file with a short path": b"gitdir: /worktrees/x",
}


@pytest.mark.parametrize("case", [*ODD_USER, *ODD_GIT])
def test_an_odd_file_gives_no_finding(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    root = project(tmp_path, ONE["command"], monkeypatch)
    user = tmp_path / "home/config.toml"
    if case in ODD_USER:
        user.write_bytes(ODD_USER[case])
    else:
        user.write_text(trust(tmp_path / "main") + USER_URL)
        (root / ".git").rename(root / "git-folder")
        (root / ".git").write_bytes(ODD_GIT[case])
    assert joined(root) == []


def test_a_machine_with_no_home_folder_gives_no_finding(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path, ONE["command"], monkeypatch)
    monkeypatch.delenv("CODEX_HOME")
    monkeypatch.setattr(Path, "home", Mock(side_effect=RuntimeError("no home")))
    assert joined(root) == []


def test_the_whole_project_check_fails_for_a_clash_with_the_user_config(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path.resolve() / "project"
    init(root)
    (root / ".codex").mkdir()
    (root / CONFIG).write_text(ONE["command"])
    git(root, "add", ".")
    git(root, "commit", "-qm", "first")
    (tmp_path / "home").mkdir()
    (tmp_path / "home/config.toml").write_text(trust(root) + USER_URL)
    monkeypatch.setenv("CODEX_HOME", str(tmp_path / "home"))
    with pytest.raises(ValueError, match="gives the same server `url`"):
        validate_whole_project(root)


def test_the_whole_project_check_fails_for_such_an_entry(tmp_path: Path) -> None:
    root = tmp_path / "project"
    init(root)
    (root / ".codex").mkdir()
    (root / CONFIG).write_text(BOTH["two lines"][0])
    git(root, "add", ".")
    git(root, "commit", "-qm", "first")
    with pytest.raises(ValueError, match="has both `command` and `url`"):
        validate_whole_project(root)
    (root / CONFIG).write_text(ONE["command"])
    validate_whole_project(root)
