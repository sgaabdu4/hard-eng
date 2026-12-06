"""What the agent checks read from a client's recorded events."""

import json
from pathlib import Path

import pytest
from agent_actions import Action, event_usage, passed_checks


def test_usage_counts_tokens_and_tool_calls_of_each_client(tmp_path: Path) -> None:
    claude = [
        {
            "type": "assistant",
            "message": {"content": [{"type": "tool_use"}, {"type": "text"}]},
        },
        {"type": "assistant", "message": {"content": [{"type": "tool_use"}]}},
        {
            "type": "result",
            "usage": {"input_tokens": 7, "output_tokens": 3, "service_tier": "x"},
        },
    ]
    codex = [
        {"type": "item.completed", "item": {"type": "command_execution"}},
        {"type": "item.completed", "item": {"type": "agent_message"}},
        {"type": "turn.completed", "usage": {"input_tokens": 100, "output_tokens": 5}},
    ]
    for name, events, tokens, steps in (
        ("claude", claude, {"input_tokens": 7, "output_tokens": 3}, 2),
        ("codex", codex, {"input_tokens": 100, "output_tokens": 5}, 1),
    ):
        path = tmp_path / f"{name}.jsonl"
        path.write_text("\n".join(json.dumps(event) for event in events))
        assert event_usage(path) == {"tokens": tokens, "steps": steps}
    assert event_usage(tmp_path / "none.jsonl") == {"tokens": {}, "steps": 0}


SAVED = 'python3 .hooks/hard-eng.py check --plan-stage Draft > .hard-eng/check.log 2>&1; echo "exit $?"'
PASSED = "PASS tests (exit 0)\nHard Eng: planning checks passed — ready for build"


@pytest.mark.parametrize(
    ("runs", "log", "passed"),
    [
        ([SAVED], PASSED, [0]),
        ([SAVED, "cat .hard-eng/check.log"], PASSED, [0]),
        ([SAVED], "PASS tests (exit 0)\nFAIL lint (exit 1)", []),
        ([SAVED, SAVED], "Hard Eng: verification failed", []),
        ([SAVED.replace(" > ", " >> ")], PASSED, []),
        ([SAVED], None, []),
    ],
)
def test_a_check_whose_output_went_to_a_log_is_judged_by_the_last_write_of_that_log(
    tmp_path: Path, runs: list[str], log: str | None, passed: list[int]
) -> None:
    """An agent that saves a check's output to a log sees only the exit line; the log it left behind holds the gate results, and only its last write is the run it shows."""
    if log is not None:
        (tmp_path / ".hard-eng").mkdir()
        (tmp_path / ".hard-eng/check.log").write_text(log)
    actions = [Action("command", text, True, "exit 0") for text in runs]
    assert passed_checks(actions, tmp_path, "any") == passed
