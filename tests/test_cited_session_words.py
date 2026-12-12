"""A plan skip line may cite the session where the person decided, and the Stop check reads the person's words there."""

import json
from pathlib import Path

import agent_hooks
import pytest
from conftest import commit
from gate_config import JsonObject
from test_turn_text import NOT_THE_PERSON, claude_log, codex_item, said

ID = "0c5e1d2a-7b3f-4e8a-9d61-2f4a8c7e9b10"
CODEX = ".codex/sessions/2026/11/30"
NOT_PERSON = json.loads(json.dumps(NOT_THE_PERSON).replace("waive", "yes, skip it"))
LINE = f'Real service: N/A — user, asked "skip the real mail run?", the user said "yes, skip it" (session {ID})'


@pytest.mark.parametrize(
    ("where", "entries", "line", "found"),
    [
        ("sibling", [said("Yes, skip it.")], LINE, None),
        (".claude-other/projects/elsewhere", [said("yes, skip it")], LINE, None),
        (CODEX, [codex_item("UserMessage", "yes, skip it")], LINE, None),
        (CODEX, [codex_item("AgentMessage", "yes, skip it")], LINE, "come from the"),
        ("sibling", [said("Run the real mail check.")], LINE, "come from the"),
        ("sibling", NOT_PERSON, LINE, "come from the"),
        (
            "sibling",
            [said("yes, skip it")],
            LINE.replace(ID, "f" * 36),
            "no transcript",
        ),
        (
            "sibling",
            [said("yes, skip it")],
            LINE.replace(ID, f"../{ID}"),
            "no transcript",
        ),
    ],
    ids=[
        "project",
        "config",
        "codex",
        "codex-agent",
        "not-said",
        "not-the-person",
        "missing",
        "path",
    ],
)
def test_a_skip_line_may_cite_the_session_where_the_person_decided(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    where: str,
    entries: list[JsonObject],
    line: str,
    found: str | None,
) -> None:
    home = repository.parent / "home"
    own = home / ".claude/projects/worker"
    own.mkdir(parents=True)
    folder = own.parent / "coordinator" if where == "sibling" else home / where
    folder.mkdir(parents=True)
    name = (
        f"rollout-2026-11-30T09-00-00-{ID}.jsonl" if "codex" in where else f"{ID}.jsonl"
    )
    claude_log(folder / name, *entries)
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    plan = repository / "features/demo/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text("# Demo\n")
    commit(repository, "plan")
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.delenv("CODEX_HOME", raising=False)
    log = claude_log(own / "worker.jsonl", said("Go on."))
    payload: JsonObject = {"session_id": "known", "transcript_path": str(log)}
    assert agent_hooks.record_session(repository, payload)
    plan.write_text(f"# Demo\n{line}\n")
    reason = str(agent_hooks.completion(repository, payload).get("reason", ""))
    if found:
        assert found in reason and "(session <" in reason
    else:
        assert "N/A — user" not in reason
