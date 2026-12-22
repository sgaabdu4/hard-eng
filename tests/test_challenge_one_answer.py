"""One commit and one stored review give one answer: a plain `challenge` only reads the record, the push gate and the ship stage agree with it, and only `challenge --local` uses a same-model result up (#1772)."""

import itertools
from pathlib import Path

import challenge
import challenge_host
import push_text
import pytest
import ship_status
from conftest import commit, default_policy, fake_cli, git
from test_challenge import big, record_of, small
from test_challenge_host import ASKER, session
from test_quick_dart_analysis import write_parts

PLAIN = (False, "", "")
LOCAL = (True, "", "")
QUOTA = "codex exited 1: usage limit"
SENTENCE = (
    "This same-model result counts for this commit, and for a later commit when the only "
    "files that differ between the two are plan files or plain Markdown docs (no rule, "
    "design or requirements file). Any other difference, and a rebase onto a changed "
    "base, needs a new review.\n"
)
REVIEWED = {"this": True, "plan": True, "code": False, "none": False}
EARLIER = ((), ("plain",), ("push", "ship"), ("plain", "push", "ship", "plain"))


def saved(
    branch: Path,
    *,
    once: bool,
    via: str = challenge_host.VIA,
    closing: bool = False,
    text: str = "VERDICT: clean",
) -> None:
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    fresh = challenge_host.SAME_AGENT if via else QUOTA
    challenge.save(
        branch,
        (head, point),
        "claude" if once else "codex",
        (text.rpartition(" ")[2], text),
        fresh if once else "",
        via if once else "",
        closing=["extra.py:1"] if closing else [],
    )
    assert (record_of(branch).get("once") == "yes") is once


def moved_to(branch: Path, place: str, plan: str) -> None:
    if place == "plan":
        write_parts(branch, {"features/x/PLAN.md": f"{plan}\nMore evidence.\n"})
        commit(branch, "Plan: evidence")
    elif place == "code":
        (branch / "extra.py").write_text("value = 9\n")
        commit(branch, "fix")


def records(branch: Path) -> dict[Path, bytes]:
    folder = challenge.store(branch, "x").parent
    return {
        path: path.read_bytes()
        for path in (folder.iterdir() if folder.is_dir() else ())
        if ".ask" not in path.suffixes
    }


def restored(branch: Path, files: dict[Path, bytes]) -> None:
    folder = challenge.store(branch, "x").parent
    for path in folder.iterdir() if folder.is_dir() else ():
        path.unlink()
    for path, content in files.items():
        path.write_bytes(content)


def answers(branch: Path, reader: str) -> bool:
    head = git(branch, "rev-parse", "HEAD")
    if reader == "plain":
        return challenge_host.host_review(branch, None, None, PLAIN) == 0
    if reader == "ship":
        return ship_status.reviewed(branch, head)
    base = git(branch, "rev-parse", "main")
    try:
        push_text.enforce_push_challenge(
            branch, head, "refs/heads/feature", default_policy(), base
        )
    except ValueError:
        return False
    return True


@pytest.mark.parametrize("closing", [False, True])
@pytest.mark.parametrize("once", [True, False])
@pytest.mark.parametrize("place", ["this", "plan", "code", "none"])
def test_each_reader_gives_the_answer_of_the_table(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    completed_plan: str,
    place: str,
    once: bool,
    closing: bool,
) -> None:
    session(monkeypatch, ASKER)
    write_parts(branch, {"features/x/PLAN.md": completed_plan})
    big(branch)
    if place != "none":
        saved(branch, once=once, closing=closing)
        moved_to(branch, place, completed_plan)
    start = records(branch)
    shown = set()
    for earlier, reader in itertools.product(EARLIER, ("plain", "push", "ship")):
        restored(branch, start)
        for name in earlier:
            answers(branch, name)
        before = records(branch)
        capsys.readouterr()
        answer = answers(branch, reader)
        assert (earlier, reader, answer) == (earlier, reader, REVIEWED[place])
        after = records(branch)
        assert {path: after.get(path) for path in before} == before
        if reader == "plain" and answer:
            shown.add(capsys.readouterr().out)
    assert len(shown) == REVIEWED[place]


@pytest.mark.parametrize("other_agent", [True, False])
@pytest.mark.parametrize(
    ("once", "via", "place", "runs"),
    [
        (True, challenge_host.VIA, "this", (False, True)),
        (True, challenge_host.VIA, "plan", (False, True)),
        (True, "", "this", (True,)),
        (True, "", "plan", (False, True)),
        (False, "", "this", (False, False)),
        (False, "", "plan", (False, False)),
        (True, "", "code", (True,)),
        (False, "", "code", (True,)),
    ],
)
@pytest.mark.parametrize("plain_between", [False, True])
def test_a_local_run_shows_a_same_model_result_one_time(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    once: bool,
    via: str,
    place: str,
    runs: tuple[bool, ...],
    other_agent: bool,
    plain_between: bool,
) -> None:
    session(monkeypatch, ASKER)
    big(branch)
    saved(branch, once=once, via=via)
    moved_to(branch, place, "# Plan\n")
    bins = tmp_path / "bin"
    fake_cli(bins, "claude", "VERDICT: clean")
    if other_agent:
        fake_cli(bins, "codex", "VERDICT: clean")
    reviewer = "codex" if other_agent else "claude"
    for number, expected in enumerate(runs):
        if plain_between:
            challenge_host.host_review(branch, None, None, PLAIN)
        for log in bins.glob("*.json"):
            log.unlink()
        assert challenge_host.host_review(branch, None, None, LOCAL) == 0
        ran = (bins / f"{reviewer}.json").exists()
        assert (number, ran) == (number, expected)
    if runs[-1]:
        assert record_of(branch)["reviewer"] == reviewer


@pytest.mark.parametrize("once", [True, False])
def test_a_rebase_onto_a_changed_base_ends_a_same_model_result_for_each_reader(
    branch: Path, monkeypatch: pytest.MonkeyPatch, completed_plan: str, once: bool
) -> None:
    session(monkeypatch, ASKER)
    write_parts(branch, {"features/x/PLAN.md": completed_plan})
    big(branch)
    saved(branch, once=once)
    git(branch, "checkout", "-q", "main")
    write_parts(branch, {"src/unrelated.py": "x = 1\n"})
    commit(branch, "unrelated")
    git(branch, "checkout", "-q", "feature")
    git(branch, "rebase", "-q", "main")
    start = records(branch)
    for reader in ("plain", "push", "ship"):
        restored(branch, start)
        assert (reader, answers(branch, reader)) == (reader, not once)


def each_reader(branch: Path, start: dict[Path, bytes]) -> set[bool]:
    found = set()
    for reader in ("plain", "push", "ship"):
        restored(branch, start)
        found.add(answers(branch, reader))
    return found


@pytest.mark.parametrize(
    ("once", "after"),
    [(True, (False, False, True)), (False, (False, True, True))],
)
def test_a_code_change_that_is_reverted_counts_again_with_a_later_plan_edit(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
    once: bool,
    after: tuple[bool, bool, bool],
) -> None:
    session(monkeypatch, ASKER)
    write_parts(branch, {"features/x/PLAN.md": completed_plan})
    big(branch)
    code = (branch / "extra.py").read_text()
    saved(branch, once=once)
    start = records(branch)
    edits = (
        {"extra.py": "value = 9\n"},
        {"extra.py": code},
        {"features/x/PLAN.md": f"{completed_plan}\nMore evidence.\n"},
    )
    for number, (files, expected) in enumerate(zip(edits, after, strict=True)):
        write_parts(branch, files)
        commit(branch, "later")
        assert (number, each_reader(branch, start)) == (number, {expected})


@pytest.mark.parametrize("once", [True, False])
@pytest.mark.parametrize(
    ("name", "counts"),
    [
        ("README.md", True),
        ("AGENTS.md", False),
        ("DESIGN.md", False),
        ("docs/requirements.md", False),
        ("docs/guide.txt", False),
    ],
)
def test_a_later_commit_counts_only_with_plain_markdown_docs(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
    name: str,
    counts: bool,
    once: bool,
) -> None:
    session(monkeypatch, ASKER)
    write_parts(branch, {"features/x/PLAN.md": completed_plan})
    big(branch)
    saved(branch, once=once)
    start = records(branch)
    write_parts(branch, {name: "# Text\n"})
    commit(branch, "later")
    assert each_reader(branch, start) == {counts}


def test_a_plain_command_outside_an_agent_session_reviews_only_without_a_record(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    session(monkeypatch, {"CLAUDECODE": "1"})
    big(branch)
    log = fake_cli(tmp_path / "bin", "codex", "VERDICT: clean")
    saved(branch, once=True, via="")
    before = records(branch)
    capsys.readouterr()
    shown = []
    for _ in range(2):
        assert challenge_host.host_review(branch, None, None, PLAIN) == 0
        assert not log.exists()
        assert records(branch) == before
        shown.append(capsys.readouterr().out)
    assert shown[0] == shown[1] != ""
    moved_to(branch, "code", "")
    assert challenge_host.host_review(branch, None, None, PLAIN) == 0
    assert log.exists()


@pytest.mark.parametrize("place", ["this", "plan"])
def test_a_clean_same_model_result_of_a_big_change_says_what_it_counts_for(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    place: str,
) -> None:
    session(monkeypatch, ASKER)
    big(branch)
    for via in (challenge_host.VIA, ""):
        saved(branch, once=True, via=via)
        assert f"\n{SENTENCE}" in capsys.readouterr().out
    moved_to(branch, place, "# Plan\n")
    for step in (PLAIN, PLAIN):
        assert challenge_host.host_review(branch, None, None, step) == 0
        assert capsys.readouterr().out.count(SENTENCE) == 1


@pytest.mark.parametrize("case", ["findings", "small change", "other agent"])
def test_a_result_that_does_not_carry_that_way_prints_no_such_sentence(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    session(monkeypatch, ASKER)
    if case == "small change":
        small(branch)
        head = git(branch, "rev-parse", "HEAD")
        point = git(branch, "merge-base", "HEAD", "main")
        clean = ("clean", "VERDICT: clean")
        challenge.save(branch, (head, point), "claude", clean, QUOTA, closing=[])
    else:
        big(branch)
        found = case == "findings"
        text = "extra.py:1 must fix: wrong value\nVERDICT: findings"
        saved(branch, once=found, text=text if found else "VERDICT: clean")
    challenge_host.host_review(branch, None, None, PLAIN)
    printed = capsys.readouterr().out
    assert "at " + git(branch, "rev-parse", "HEAD") in printed
    assert SENTENCE not in printed and "counts for this commit" not in printed
