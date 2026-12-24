"""HE-REAL-APP-PREVIEW: the Claude Artifact hook notes real-app previews without blocking."""

import json
import os
import subprocess
from pathlib import Path

import agent_hooks
import pytest
from conftest import SOURCE
from test_polling import run

HOOK = SOURCE / ".hooks/previews.py"


def artifact(**tool_input: object) -> dict[str, object]:
    return {"tool_name": "Artifact", "tool_input": tool_input}


@pytest.mark.parametrize(
    "payload",
    [
        artifact(file_path="mock.html", icon="layout"),
        artifact(
            action="publish", file_path="mock.html", url="https://claude.ai/artifact/x"
        ),
        artifact(action="quickstart", intent="other", design_systems=False),
        {**artifact(file_path="mock.html"), "agent_id": "worker"},
    ],
)
def test_notes_artifact_page_calls(payload: object) -> None:
    """HE-REAL-APP-PREVIEW: a page call proceeds with a note to capture the real app."""
    output = json.loads(run(payload, HOOK))["hookSpecificOutput"]
    assert "permissionDecision" not in output
    note = output["additionalContext"]
    assert note.startswith("HE-REAL-APP-PREVIEW")
    assert "do not publish a hand-made mock" in note
    assert '<!-- redesign: "their words" -->' in note


@pytest.mark.parametrize(
    "payload",
    [
        artifact(action="read", url="https://claude.ai/artifact/x"),
        {"tool_name": "Bash", "tool_input": {"command": "ls"}},
        {"tool_name": "Artifact", "tool_input": "mock.html"},
        ["Artifact"],
    ],
)
def test_ignores_artifact_reads_and_other_tools(payload: object) -> None:
    """Reads, other tools and malformed input get no note."""
    assert run(payload, HOOK) == ""


def test_installed_command_adds_the_note(tmp_path: Path) -> None:
    """The registered command finds the hook from the host's project folder and never fails outside one."""
    environment = {"PATH": os.environ["PATH"]}
    inside = subprocess.run(
        ["sh", "-c", agent_hooks.PREVIEW_COMMAND],
        cwd=SOURCE,
        input=json.dumps(artifact(file_path="mock.html")),
        capture_output=True,
        text=True,
        env={**environment, "CLAUDE_PROJECT_DIR": str(SOURCE)},
        check=True,
    )
    assert (
        "HE-REAL-APP-PREVIEW"
        in json.loads(inside.stdout)["hookSpecificOutput"]["additionalContext"]
    )
    outside = subprocess.run(
        ["sh", "-c", agent_hooks.PREVIEW_COMMAND],
        cwd=tmp_path,
        input=json.dumps(artifact(file_path="mock.html")),
        capture_output=True,
        text=True,
        env={**environment, "CLAUDE_PROJECT_DIR": str(tmp_path)},
        check=False,
    )
    assert (outside.returncode, outside.stdout, outside.stderr) == (0, "", "")


ASKED = "The orders page is ugly.\nShow me something  totally different."


def typed(text: str) -> dict[str, object]:
    return {"type": "user", "message": {"role": "user", "content": text}}


def command(words: str) -> str:
    return (
        "<command-message>he-plan</command-message>\n<command-name>/he-plan</command-name>\n"
        f"<command-args>{words}</command-args>"
    )


def dialog(question: str, answer: str) -> list[dict[str, object]]:
    call = {
        "type": "tool_use",
        "id": "t1",
        "name": "AskUserQuestion",
        "input": {"questions": [{"question": question}]},
    }
    result = {"type": "tool_result", "tool_use_id": "t1", "content": "answered"}
    return [
        {"type": "assistant", "message": {"content": [call]}},
        {
            "type": "user",
            "message": {"content": [result]},
            "toolUseResult": {"answers": {question: answer}},
        },
    ]


def published(tmp_path: Path, quote: str, log: list[dict[str, object]] | None) -> str:
    """What the hook prints for a page that quotes `quote`, in a session with this log."""
    page = tmp_path / "mock.html"
    page.write_text(f'<title>Mockup</title>\n<!-- redesign: "{quote}" -->\n<p>Orders')
    payload = artifact(action="publish", file_path=str(page))
    if log is not None:
        session = tmp_path / "session.jsonl"
        session.write_text("".join(json.dumps(row) + "\n" for row in log))
        payload["transcript_path"] = str(session)
    return run(payload, HOOK)


@pytest.mark.parametrize(
    ("quote", "log"),
    [
        ("show me something totally different", [typed(ASKED)]),
        ("Show me something\ntotally different.", [typed("Hello"), typed(ASKED)]),
        ("a free new look", dialog("Small change?", "No, a free new look")),
        ("yes", dialog("Do you want a free redesign mockup?", "Yes, please")),
        ("Yes.", dialog("Do you want a free redesign mockup?", "Yes.")),
        ("请重新设计这个页面", [typed("请重新设计这个页面，谢谢")]),
        ("ออกแบบหน้านี้ใหม่", [typed("ช่วยออกแบบหน้านี้ใหม่หน่อย")]),
        ("I don't like this look", [typed("I don\u2019t like this look, redo it")]),
        ("a new look &amp; feel", [typed("Try a new look & feel here")]),
        ("show me something totally different", [typed(command(ASKED))]),
        ("yes", dialog("Do you want a free redesign mockup?", "Sure")),
        ("yes", dialog("Do you want a free redesign mockup?", "ok, go ahead")),
        ("yes", dialog("Do you want a free redesign mockup?", "Yes (Recommended)")),
        ("yes", dialog("Do you want a free redesign mockup?", "Yeah, why not!")),
        ("mach es scho\u0308ner bitte", [typed("Mach es sch\u00f6ner bitte")]),
    ],
    ids=[
        "typed",
        "other-line-break",
        "dialog-answer",
        "dialog-yes",
        "yes-with-a-stop",
        "chinese",
        "thai",
        "curly-apostrophe",
        "html-ampersand",
        "typed-after-a-slash-command",
        "sure",
        "ok",
        "yes-as-the-recommended-choice",
        "why-not",
        "accent-in-two-parts",
    ],
)
def test_words_that_the_person_typed_allow_a_free_mockup(
    tmp_path: Path, quote: str, log: list[dict[str, object]]
) -> None:
    output = json.loads(published(tmp_path, quote, log))["hookSpecificOutput"]
    assert "permissionDecision" not in output
    note = output["additionalContext"]
    assert "do not publish a hand-made mock" not in note
    assert "real components" in note and "before and after" in note


@pytest.mark.parametrize(
    ("quote", "log"),
    [
        ("show me a full redesign", [typed(ASKED)]),
        ("ugly", [typed(ASKED)]),
        ("", [typed(ASKED)]),
        ("设计", [typed("请重新设计这个页面，谢谢")]),
        ("show me something", [{**typed(ASKED), "isSidechain": True}]),
        ("yes", dialog("Shall I move the button?", "Yes")),
        ("yes", dialog("Do you want a free redesign mockup?", "No, yes to the button")),
        ("yes", dialog("Do you want a free redesign mockup?", "Sure, but no redesign")),
        ("yes", dialog("Do you want a free redesign mockup?", "ok, skip it")),
        ("yes", dialog("Do you want a free redesign mockup?", "Sure, later")),
        (
            "yes",
            dialog("Do you want a free redesign mockup?", "Yes to the button only"),
        ),
        (
            "yes",
            dialog("Do you want a free redesign mockup?", "Sure, I don\u2019t mind"),
        ),
        (
            "show me something",
            [{**typed(command(ASKED)), "isSidechain": True}],
        ),
        (
            "show me something",
            [
                {
                    "type": "user",
                    "message": {
                        "content": [{"type": "tool_result", "content": command(ASKED)}]
                    },
                }
            ],
        ),
        (
            "show me something totally different",
            [
                {
                    "type": "assistant",
                    "message": {"content": [{"type": "text", "text": ASKED}]},
                },
                typed("Move the save button to the left."),
            ],
        ),
    ],
    ids=[
        "never-typed",
        "one-word",
        "empty",
        "two-chinese-signs",
        "prompt-of-a-subagent",
        "other-yes",
        "a-no",
        "sure-with-a-no",
        "ok-but-skip",
        "sure-but-later",
        "yes-to-something-else",
        "curly-dont",
        "command-of-a-subagent",
        "command-in-a-tool-result",
        "words-of-the-agent",
    ],
)
def test_a_redesign_that_the_person_did_not_ask_for_is_refused(
    tmp_path: Path, quote: str, log: list[dict[str, object]]
) -> None:
    output = json.loads(published(tmp_path, quote, log))["hookSpecificOutput"]
    assert output["permissionDecision"] == "deny"
    assert "HE-REAL-APP-PREVIEW" in output["permissionDecisionReason"]


def test_a_quote_with_no_session_log_gets_the_rule(tmp_path: Path) -> None:
    quote = "show me something totally different"
    output = json.loads(published(tmp_path, quote, None))["hookSpecificOutput"]
    assert "do not publish a hand-made mock" in output["additionalContext"]
