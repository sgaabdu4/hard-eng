"""An entry of `.codex/config.toml` with two transports, which stops Codex at its start (#1469)."""

import json
from pathlib import Path

import mcp_sync
import pytest
from conftest import git, init
from whole_project import validate_whole_project

CONFIG = ".codex/config.toml"
BOTH = {
    "two lines": (
        '[mcp_servers.docs]\ncommand = "node"\nurl = "https://docs.example.test/mcp"\n',
        3,
    ),
    "url first": (
        '# servers\n[mcp_servers.docs]\nurl = "https://docs.example.test/mcp"\n'
        'args = ["a.js"]\ncommand = "node"\n',
        3,
    ),
    "switched off": (
        '[mcp_servers.docs]\nenabled = false\ncommand = "node"\n'
        'url = "https://docs.example.test/mcp"\n',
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
