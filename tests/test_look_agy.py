"""Antigravity as a reviewer of `look`: the read-only command, the prompt on stdin, and the proof that it opened every image."""

import json
import stat
from pathlib import Path
from typing import cast

import look_reviewer
import pytest
from test_look import (
    FAKE_AGENT_START,
    good_answer,
    install_failing_agent,
    listed,
    look_project,
    make_images,
    run_look,
)
from test_look_dispute import STANDS, WARNING, dispute, found, stored

project = pytest.fixture(look_project)

ARGUMENT_LIMIT = 131_072
AGY_SCRIPT = (
    FAKE_AGENT_START
    + """chat = "c02ca2cb-d49c-4d50-bb77-adeec931f1e6"

def step(state, path, **more):
    info = {{"name": "read_file", "parameters": {{"Path": path}}, **more}}
    print(json.dumps({{"event": "step_update", "step_update": {{"conversation_id": chat, "state": state, "step_type": "tool", "tool_name": "read_file", "tool_info": info}}}}))

print(json.dumps({{"event": "init", "conversation_id": chat}}))
for image in sorted(here.glob("image-*.png"))[: {reads}]:
    step("ACTIVE", str(image))
    step("DONE", str(image))
for name in {as_text!r}:
    step("DONE", str(here / name), output="1 lines, 16 bytes")
for name in {failed!r}:
    step("ERROR", str(here / name), error={{"type": "TOOL_ERROR", "message": "file does not exist"}})
for name in {elsewhere!r}:
    step("DONE", "/somewhere/else/" + name)
print(json.dumps({{"event": "result", "result": {{"conversation_id": chat, "status": "SUCCESS", "response": Path({answer!r}).read_text()}}}}))
"""
)


def install_agy(tmp_path: Path, reads: int, answer: str, **other: list[str]) -> Path:
    log = tmp_path / "agy.log"
    answer_file = tmp_path / "agy.answer"
    answer_file.write_text(answer)
    path = tmp_path / "bin/agy"
    path.write_text(
        AGY_SCRIPT.format(
            log=str(log),
            answer=str(answer_file),
            reads=reads,
            as_text=other.get("as_text", []),
            failed=other.get("failed", []),
            elsewhere=other.get("elsewhere", []),
        )
    )
    path.chmod(path.stat().st_mode | stat.S_IEXEC)
    return log


def test_a_fresh_antigravity_session_reviews_read_only_when_no_other_agent_is_installed(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 2)
    log = install_agy(tmp_path, 2, good_answer(2))
    record = run_look(project, "agy", images)
    assert record["outcome"] == "clean"
    assert (record["reviewer"], record["fresh_same_agent"]) == ("agy", True)
    assert [item["read"] for item in listed(record, "images")] == [True, True]
    seen = json.loads(log.read_text())
    argv = cast(list[str], seen["argv"])
    assert "--sandbox" in argv and "--disable-slash-commands" in argv
    assert argv[argv.index("--input-format") + 1] == "stream-json"
    assert argv[argv.index("--output-format") + 1] == "stream-json"
    assert not [part for part in argv if part.startswith(("--print", "-p"))]
    settings = json.loads(argv[argv.index("--settings") + 1])
    assert settings["permissions"]["allow"] == [f"read_file({seen['cwd']}/)"]
    assert "write_file(*)" in settings["permissions"]["deny"]
    assert settings["agentMode"] == "plan"
    message = json.loads(seen["stdin"])
    assert message["event"] == "user"
    assert "image-2.png" in message["message"]["content"]


def test_antigravity_is_the_other_agent_of_a_claude_session_that_has_no_codex(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    install_agy(tmp_path, 1, good_answer(1))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "clean"
    assert (record["reviewer"], record["fresh_same_agent"]) == ("agy", False)


def test_a_session_on_antigravity_reviews_itself_when_claude_and_codex_cannot_run(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    install_failing_agent(tmp_path, "codex", "usage limit reached")
    install_failing_agent(tmp_path, "claude", "OAuth token has expired")
    install_agy(tmp_path, 1, good_answer(1))
    record = run_look(project, "agy", images)
    assert record["outcome"] == "clean"
    assert (record["reviewer"], record["fresh_same_agent"]) == ("agy", True)
    assert record["skipped"] == [
        "not done: codex exited 1: usage limit reached",
        "not done: claude exited 1: OAuth token has expired",
    ]


@pytest.mark.parametrize("kind", ["as_text", "failed", "elsewhere"])
def test_an_antigravity_read_counts_only_when_it_finished_on_the_image_itself(
    tmp_path: Path, project: Path, kind: str
) -> None:
    images = make_images(project, 2)
    install_agy(tmp_path, 1, good_answer(2), **{kind: ["image-2.png"]})
    record = run_look(project, "agy", images)
    assert str(record["outcome"]).startswith("not done")
    assert "image-2.png" in str(record["outcome"])
    assert [item["read"] for item in listed(record, "images")] == [True, False]


def test_a_prompt_over_the_argument_limit_reaches_antigravity_whole_through_stdin(
    tmp_path: Path, project: Path
) -> None:
    prompt = "A" * (ARGUMENT_LIMIT + 5_000) + "\nEND-OF-THE-PROMPT\n"
    log = install_agy(tmp_path, 0, "answer")
    folder = tmp_path / "work"
    folder.mkdir()
    result, problem, _ = look_reviewer.run_reviewer("agy", folder, prompt, project)
    assert problem == "" and result is not None
    seen = json.loads(log.read_text())
    assert json.loads(seen["stdin"])["message"]["content"] == prompt
    assert max(len(part) for part in seen["argv"]) < 1_000


def test_antigravity_decides_a_dispute_when_it_is_the_one_reviewer_left(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = found(tmp_path, project, monkeypatch, [WARNING])
    (tmp_path / "bin/claude").unlink()
    install_agy(tmp_path, 1, STANDS)
    assert dispute(project, images, WARNING, ["src/form.ts:1-3"]) == 1
    held = cast(list[dict[str, object]], stored(project, images)["disputes"])
    assert (held[0]["verdict"], held[0]["reviewer"]) == ("stands", "agy")


def test_a_dispute_refuses_an_antigravity_answer_that_opened_no_image(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = found(tmp_path, project, monkeypatch, [WARNING])
    (tmp_path / "bin/claude").unlink()
    install_agy(tmp_path, 0, STANDS)
    with pytest.raises(ValueError, match=r"did not open image-1\.png"):
        dispute(project, images, WARNING, ["src/form.ts:1-3"])
