"""Antigravity as a reviewer of `look`: the read-only command, the prompt on stdin, and the proof that it opened every image."""

import json
import stat
from collections.abc import Callable
from pathlib import Path
from typing import cast

import look_reviewer
import models
import pytest
from test_look import (
    FAKE_AGENT_START,
    good_answer,
    install_agent,
    install_failing_agent,
    listed,
    look_project,
    make_images,
    run_look,
)
from test_look_dispute import STANDS, WARNING, dispute, found, stored

project = pytest.fixture(look_project)

ARGUMENT_LIMIT = 131_072
AGY_KEEPS = 191_586
AGY_SCRIPT = (
    FAKE_AGENT_START
    + """sent = json.loads(json.loads(Path({log!r}).read_text())["stdin"])["message"]["content"]
Path({log!r} + ".kept").write_bytes(sent.encode()[:{keeps}])
chat = "c02ca2cb-d49c-4d50-bb77-adeec931f1e6"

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
            keeps=AGY_KEEPS,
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


def kept(log: Path) -> str:
    """What the fake agy kept of its message: like agy 1.5.25, the first 191,586 bytes."""
    return Path(f"{log}.kept").read_bytes().decode()


def test_antigravity_gets_a_prompt_over_the_argument_limit_whole_and_never_one_it_would_cut(
    tmp_path: Path, project: Path
) -> None:
    log = install_agy(tmp_path, 0, "answer")
    folder = tmp_path / "work"
    folder.mkdir()
    prompt = "A" * (ARGUMENT_LIMIT + 5_000) + "\nEND-OF-THE-PROMPT\n"
    result, problem, _ = look_reviewer.run_reviewer("agy", folder, prompt, project)
    assert problem == "" and result is not None
    assert kept(log) == prompt
    assert max(len(part) for part in json.loads(log.read_text())["argv"]) < 1_000
    log.unlink()
    cut = "A" * AGY_KEEPS + "\nEND-OF-THE-PROMPT\n"
    result, problem, failed = look_reviewer.run_reviewer("agy", folder, cut, project)
    assert not log.exists() and result is None and failed
    assert problem.startswith("not done: agy reads at most ")
    assert f"this one is {len(cut):,} bytes" in problem


def heavy_images(project: Path, count: int) -> list[Path]:
    """Images whose measured values make a prompt that agy would cut, even after the shrink."""
    import ui_measure

    images = make_images(project, count)
    for number, image in enumerate(images):
        names = [
            f"Settings row {row} for account {number} in the northern sales region"
            for row in range(600)
        ]
        texts = [
            {"at": name, "px": 14, "weight": 400, "under": False} for name in names
        ]
        ui_measure.write_record(
            project, image, 1280, [], "/kpi", measured={"texts": texts}
        )
    return images


def sent_with_file(project: Path, images: list[Path], log: Path) -> str:
    """The message that agy kept for a look that agy accepts whole, with `measured.txt` in the image folder."""
    record = run_look(project, "agy", images)
    assert (record["reviewer"], record["outcome"]) == ("agy", "clean")
    message = kept(log)
    assert len(message.encode()) < models.INPUT_BYTES["agy"]
    assert (
        message
        == json.loads(json.loads(log.read_text())["stdin"])["message"]["content"]
    )
    assert "measured.txt" in message
    assert "measured.txt" in json.loads(log.read_text())["files"]
    return message


def test_a_large_look_whose_keys_alone_are_over_the_limit_keeps_every_key_in_the_file_only(
    tmp_path: Path, project: Path
) -> None:
    images = heavy_images(project, 6)
    log = install_agy(tmp_path, 6, good_answer(6))
    message = sent_with_file(project, images, log)
    assert "Settings row 599 for account 5" not in message


def test_the_file_only_fallback_still_refuses_an_item_that_names_no_key_of_its_image(
    tmp_path: Path, project: Path
) -> None:
    from test_look import judged_rule_names

    images = heavy_images(project, 6)
    rules = [
        "- Design system: Fail — image-1.png: Missing row [size] Fix: bigger"
        if name == "Design system"
        else f"- {name}: Pass — looked at it"
        for name in judged_rule_names()
    ]
    pictures = [f"Image image-{number}.png: a card" for number in range(1, 7)]
    answer = "\n".join([*rules, *pictures, "VERDICT: findings"])
    log = install_agy(tmp_path, 6, answer)
    record = run_look(project, "agy", images)
    message = kept(log)
    assert "measured.txt" in message
    assert "Settings row 599 for account 5" not in message
    assert str(record["outcome"]).startswith(
        "not done: `image-1.png: Missing row [size]` names no key of that image"
    )


def text_rows(project: Path, count: int, rows: int) -> list[Path]:
    """`count` images that each have `rows` measured text elements with their own names."""
    import ui_measure

    images = make_images(project, count)
    for number, image in enumerate(images):
        texts = [
            {
                "at": f"Settings row {row} for account {number}",
                "px": 14,
                "weight": 400,
                "under": False,
            }
            for row in range(rows)
        ]
        ui_measure.write_record(
            project, image, 1280, [], "/kpi", measured={"texts": texts}
        )
    return images


def file_seen(monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """The text of `measured.txt` at each reviewer start, or an empty text when the folder has none."""
    import look

    seen: list[str] = []
    real: Callable[..., object] = look.run_first_reviewer

    def spy(host: str, folder: Path, *rest: object, **keywords: object) -> object:
        file = folder / "measured.txt"
        seen.append(file.read_text() if file.exists() else "")
        return real(host, folder, *rest, **keywords)

    monkeypatch.setattr(look, "run_first_reviewer", spy)
    return seen


def test_a_63_image_look_keeps_the_key_list_in_the_prompt_and_the_values_in_the_file(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = text_rows(project, 63, 40)
    seen = file_seen(monkeypatch)
    log = install_agy(tmp_path, 63, good_answer(63))
    message = sent_with_file(project, images, log)
    for number in range(63):
        for row in range(40):
            key = f"Settings row {row} for account {number}"
            assert key in message
            assert key in seen[0]
    assert "14 px" not in message
    assert "14 px" in seen[0]


def test_a_look_prompt_that_fits_writes_no_measured_file(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = text_rows(project, 2, 5)
    seen = file_seen(monkeypatch)
    log = install_agy(tmp_path, 2, good_answer(2))
    record = run_look(project, "agy", images)
    assert record["outcome"] == "clean"
    assert seen == [""]
    assert "measured.txt" not in json.loads(log.read_text())["files"]
    message = kept(log)
    assert "measured.txt" not in message
    assert "Settings row 4 for account 1: 14 px" in message


@pytest.mark.parametrize("other", [False, True])
def test_a_look_prompt_that_agy_would_cut_goes_to_the_next_reviewer_or_none(
    tmp_path: Path, project: Path, other: bool, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ship_status

    monkeypatch.setattr(models, "INPUT_BYTES", {"agy": 5_000})
    ship_status.record_step(project, ship_status.NOT_DONE, 412.0)
    images = heavy_images(project, 6)
    log = install_agy(tmp_path, 6, good_answer(6))
    if other:
        install_agent(tmp_path, "claude", 6, good_answer(6))
    record = run_look(project, "claude" if other else "agy", images)
    assert ship_status.recorded(project)[ship_status.NOT_DONE] == 412.0
    assert (
        not log.exists()
        or kept(log)
        == json.loads(json.loads(log.read_text())["stdin"])["message"]["content"]
    )
    refusal = (
        cast(list[str], record.get("skipped") or [""])[0]
        if other
        else str(record["outcome"])
    )
    assert refusal.startswith("not done: agy reads at most ")
    assert (record["reviewer"], record["outcome"] == "clean") == (
        ("claude", True) if other else ("agy", False)
    )


def test_antigravity_decides_a_dispute_when_it_is_the_one_reviewer_left(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = found(tmp_path, project, monkeypatch, [WARNING])
    (tmp_path / "bin/claude").unlink()
    install_agy(tmp_path, 1, STANDS)
    assert dispute(project, images, WARNING, ["src/form.ts:1-3"]) == 1
    held = cast(list[dict[str, object]], stored(project, images)["disputes"])
    assert (held[0]["verdict"], held[0]["reviewer"]) == ("stands", "agy")


def test_a_dispute_never_sends_antigravity_a_prompt_that_it_would_cut(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import models

    images = found(tmp_path, project, monkeypatch, [WARNING])
    (tmp_path / "bin/claude").unlink()
    log = install_agy(tmp_path, 1, STANDS)
    monkeypatch.setattr(models, "INPUT_BYTES", {"agy": 100})
    with pytest.raises(ValueError, match=r"agy reads at most 100 bytes of a prompt"):
        dispute(project, images, WARNING, ["src/form.ts:1-3"])
    assert not log.exists()


def test_a_dispute_refuses_an_antigravity_answer_that_opened_no_image(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = found(tmp_path, project, monkeypatch, [WARNING])
    (tmp_path / "bin/claude").unlink()
    install_agy(tmp_path, 0, STANDS)
    with pytest.raises(ValueError, match="agy opened no pictures"):
        dispute(project, images, WARNING, ["src/form.ts:1-3"])
