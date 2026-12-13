"""#1135: two agent sessions in one checkout: the later one is warned at start, and the earlier one's Stop names the later one's new files without checking them."""

import os
from pathlib import Path
from unittest.mock import Mock

import agent_hooks
import pytest
from conftest import git
from gate_config import JsonObject

WARNING = "Another agent session used this checkout"
EARLIER: JsonObject = {"session_id": "coordinator"}
LATER: JsonObject = {"session_id": "builder"}
OLD = 1_000_000_000


@pytest.fixture
def checkout(repository: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    monkeypatch.setattr(
        agent_hooks, "run_check", Mock(return_value=(1, "Hard Eng: lint failed"))
    )
    return repository


def test_a_session_that_starts_beside_a_live_session_is_warned(checkout: Path) -> None:
    assert WARNING not in agent_hooks.session_context(checkout, EARLIER)
    assert WARNING in agent_hooks.session_context(checkout, LATER)


def test_a_session_file_left_from_an_old_session_does_not_warn(checkout: Path) -> None:
    agent_hooks.session_context(checkout, EARLIER)
    os.utime(checkout / ".hard-eng/sessions/coordinator.json", (OLD, OLD))
    assert WARNING not in agent_hooks.session_context(checkout, LATER)


def test_the_earlier_session_names_a_later_sessions_new_file_without_blocking(
    checkout: Path,
) -> None:
    agent_hooks.session_context(checkout, EARLIER)
    agent_hooks.session_context(checkout, LATER)
    (checkout / "stray.py").write_text("print('builder')\n")
    output = agent_hooks.completion(checkout, EARLIER)
    assert output.get("decision") != "block"
    assert "stray.py" in str(output.get("systemMessage"))


@pytest.mark.parametrize(
    "case", ["alone", "later-session", "tracked-change", "made-before-later"]
)
def test_a_new_file_is_still_checked_outside_that_case(
    checkout: Path, case: str
) -> None:
    (checkout / "tracked.py").write_text("value = 1\n")
    git(checkout, "add", "tracked.py")
    git(checkout, "commit", "-qm", "tracked")
    agent_hooks.session_context(checkout, EARLIER)
    if case == "made-before-later":
        (checkout / "own.py").write_text("print('own')\n")
    if case != "alone":
        agent_hooks.session_context(checkout, LATER)
    if case == "tracked-change":
        (checkout / "tracked.py").write_text("value = 2\n")
    (checkout / "stray.py").write_text("print('new')\n")
    stopping = LATER if case == "later-session" else EARLIER
    assert agent_hooks.completion(checkout, stopping)["decision"] == "block"
