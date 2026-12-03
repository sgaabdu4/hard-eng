"""A clean independent review carries to a rebased head when the base gained only Hard Eng files and nothing that the review read."""

import json
from collections.abc import Callable
from pathlib import Path
from unittest.mock import Mock

import challenge
import challenge_host
import pytest
import update
from conftest import commit, git
from test_challenge import big
from test_challenge_host import ASKER, session
from test_quick_dart_analysis import write_parts

LINKED = ".agents/skills/he/references/testing.md"
OTHER = ".agents/skills/he/references/other.md"
REVIEW = "UNIQUE-REVIEW-TEXT\nVERDICT: clean"
SOURCE = ".hooks/hard-eng-source.json"
PROJECT_SKILL = ".agents/skills/mine/SKILL.md"
ONLY_LINKED = ".agents/skills/he/references/only-override.md"


def release(revision: str) -> str:
    return json.dumps({"revision": revision * 40})


def installs_all_but_the_project_skill(
    root: Path, base: str, names: set[str], revision: str, previous: str
) -> bool:
    return PROJECT_SKILL not in names


def on_main(branch: Path, files: dict[str, str], message: str) -> None:
    git(branch, "checkout", "-q", "main")
    write_parts(branch, files)
    commit(branch, message)
    git(branch, "checkout", "-q", "feature")


def reviewed(branch: Path, outcome: str = "clean") -> str:
    """A rule file that links one file, a big change, and a finished review of it; the head that was reviewed."""
    on_main(
        branch,
        {
            "AGENTS.md": f"See [testing]({LINKED}).\n",
            LINKED: "a\n",
            SOURCE: release("a"),
        },
        "rules",
    )
    git(branch, "rebase", "-q", "main")
    big(branch)
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", (outcome, REVIEW))
    return head


def moved(branch: Path, files: dict[str, str]) -> None:
    on_main(branch, {SOURCE: release("b"), **files}, "base moves")
    git(branch, "rebase", "-q", "main")


def asked(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> tuple[int, str]:
    """Ask for the review with a verified Hard Eng release that installs every path except the project's own skill."""
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setattr(update, "release_installed", installs_all_but_the_project_skill)
    capsys.readouterr()
    session(monkeypatch, ASKER)
    code = challenge_host.ask(branch, None, None)
    return code, capsys.readouterr().out


def carries(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> bool:
    code, shown = asked(branch, monkeypatch, capsys)
    assert (code == 0) is ("--task" not in shown)
    return code == 0


@pytest.fixture
def carries_after(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> Callable[[dict[str, str]], bool]:
    """Whether a clean review carries after the base gains these files."""

    def after(files: dict[str, str]) -> bool:
        reviewed(branch)
        moved(branch, files)
        return carries(branch, monkeypatch, capsys)

    return after


def test_a_clean_review_carries_across_a_rebase_onto_a_base_that_gained_only_hard_eng_files(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    old = reviewed(branch)
    moved(branch, {OTHER: "b\n", ".hooks/tool.py": "x = 1\n"})
    head = git(branch, "rev-parse", "HEAD")
    assert head != old
    code, shown = asked(branch, monkeypatch, capsys)
    assert code == 0
    assert f"Independent review by codex at {head}: clean" in shown
    assert f"Carried from the clean review at {old}" in shown
    assert challenge_host.requests(branch) == []
    point = git(branch, "merge-base", "HEAD", "main")
    assert challenge._has_clean_challenge(branch, head, point)
    record = challenge_host.finished(branch, head)
    assert (record["covers"], record["carried_from"]) == (point, old)


def test_a_review_does_not_carry_when_the_base_gained_a_project_file(
    carries_after: Callable[[dict[str, str]], bool],
) -> None:
    assert not carries_after({OTHER: "b\n", "src/app.py": "x = 1\n"})


@pytest.mark.parametrize(
    "name",
    [
        "AGENTS.md",
        ".agents/skills/code-review/references/challenge.md",
        ".hooks/challenge.py",
        ".agents/models.json",
        LINKED,
    ],
)
def test_a_review_does_not_carry_when_the_base_changed_a_review_input(
    carries_after: Callable[[dict[str, str]], bool], name: str
) -> None:
    assert not carries_after({name: "changed\n"})


@pytest.mark.parametrize(
    "name",
    [
        ".github/workflows/hard-eng.yml",
        ".gitlab-ci.yml",
        ".husky/pre-push",
        ".codex/hooks.json",
        ".hooks/hard-eng.py",
    ],
)
def test_a_review_does_not_carry_when_the_base_changed_a_ci_or_hook_file(
    carries_after: Callable[[dict[str, str]], bool], name: str
) -> None:
    assert not carries_after({name: "changed\n"})


def changed_after_move(branch: Path) -> None:
    reviewed(branch)
    moved(branch, {OTHER: "b\n"})
    (branch / "extra.py").write_text("value = 3\n")
    git(branch, "add", ".")
    git(branch, "commit", "-q", "--amend", "--no-edit")


def test_a_review_does_not_carry_when_the_rebase_changed_one_line_of_the_change(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    changed_after_move(branch)
    assert not carries(branch, monkeypatch, capsys)


def test_a_changed_change_never_reaches_the_release_proof(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    changed_after_move(branch)
    proof = Mock(return_value=set())
    monkeypatch.setattr(update, "proven_installed", proof)
    assert not carries(branch, monkeypatch, capsys)
    proof.assert_not_called()


def test_a_review_does_not_carry_when_a_commit_message_changed(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    moved(branch, {OTHER: "b\n"})
    git(branch, "commit", "-q", "--amend", "-m", "a new message")
    assert not carries(branch, monkeypatch, capsys)


@pytest.mark.parametrize("outcome", ["findings", "not done: codex gave no verdict"])
def test_a_findings_or_not_done_review_never_carries(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    outcome: str,
) -> None:
    reviewed(branch, outcome)
    moved(branch, {OTHER: "b\n"})
    assert not carries(branch, monkeypatch, capsys)


def test_a_carried_review_counts_for_the_push_and_ship_names_where_it_came_from(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    old = reviewed(branch)
    moved(branch, {OTHER: "b\n"})
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    assert challenge._has_clean_challenge(branch, head, point) is False
    assert carries(branch, monkeypatch, capsys)
    assert challenge._has_clean_challenge(branch, head, point)
    note = challenge.shipping_note(branch, head, verdict=(False, "big"))
    assert (
        note
        == f"Independent review by codex, carried from {old[:12]} across a Hard Eng update: clean"
    )


def test_the_round_after_a_carry_passes_the_earlier_review_text_once(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    moved(branch, {OTHER: "b\n"})
    assert carries(branch, monkeypatch, capsys)
    (branch / "extra.py").write_text("value = 4\n")
    head = commit(branch, "repair")
    point = git(branch, "merge-base", "HEAD", "main")
    prompt = challenge.prompt_for(branch, point, head)
    assert prompt.count("UNIQUE-REVIEW-TEXT") == 1


def test_a_review_does_not_carry_when_the_base_gained_a_project_skill(
    carries_after: Callable[[dict[str, str]], bool],
) -> None:
    assert not carries_after({OTHER: "b\n", PROJECT_SKILL: "mine\n"})


def test_a_review_does_not_carry_when_the_base_moved_a_hidden_submodule_pin(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    def pin(sha: str) -> None:
        git(branch, "checkout", "-q", "main")
        write_parts(
            branch,
            {
                ".gitmodules": '[submodule "lib"]\n\tpath = vendor/lib\n\turl = ./lib\n\tignore = all\n'
            },
        )
        git(branch, "add", ".gitmodules")
        git(branch, "update-index", "--add", "--cacheinfo", f"160000,{sha},vendor/lib")
        git(branch, "commit", "-qm", "pin")
        git(branch, "checkout", "-q", "feature")

    pin("1" * 40)
    reviewed(branch)
    pin("2" * 40)
    moved(branch, {OTHER: "b\n"})
    assert not carries(branch, monkeypatch, capsys)


def test_a_review_does_not_carry_when_the_base_changed_a_file_that_only_the_override_links(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    on_main(
        branch,
        {"AGENTS.override.md": f"See [more]({ONLY_LINKED}).\n", ONLY_LINKED: "a\n"},
        "override",
    )
    reviewed(branch)
    moved(branch, {ONLY_LINKED: "changed\n"})
    assert not carries(branch, monkeypatch, capsys)


def test_a_review_does_not_carry_after_a_newer_review_with_findings(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    moved(branch, {OTHER: "b\n"})
    assert carries(branch, monkeypatch, capsys)
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", ("findings", "x.py:1 wrong"))
    moved(branch, {".hooks/other.py": "x = 1\n"})
    assert not carries(branch, monkeypatch, capsys)


def test_a_review_does_not_carry_when_the_base_did_not_move(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2030-01-01T00:00:00")
    git(branch, "commit", "-q", "--amend", "--no-edit")
    assert not carries(branch, monkeypatch, capsys)
