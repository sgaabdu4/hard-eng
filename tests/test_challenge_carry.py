"""A clean independent review carries to a rebased head when the base gained only Hard Eng files and nothing that the review read."""

import json
import subprocess
from collections.abc import Callable
from pathlib import Path
from unittest.mock import Mock

import challenge
import challenge_carry
import challenge_host
import push_text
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


def reviewed(branch: Path, outcome: str = "clean", output: str = REVIEW) -> str:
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
    challenge.save(branch, (head, point), "codex", (outcome, output), closing=[])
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
    assert (code == 0) is ("--task" not in shown and "not started:" not in shown)
    return code == 0


def carries_as_a_same_change_rebase(branch: Path) -> None:
    """After `carries` gave the clean result: no reviewer request was made, and the head carries only because its delta round has nothing to read."""
    head = git(branch, "rev-parse", "HEAD")
    assert challenge_host.requests(branch) == []
    record = challenge_host.finished(branch, head)
    assert record["outcome"] == "clean"
    assert record["carried_reason"] == "same-change-rebase"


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
    assert push_text._has_clean_challenge(branch, head, point)
    record = challenge_host.finished(branch, head)
    assert (record["covers"], record["carried_from"]) == (point, old)


def test_a_clean_review_carries_across_a_disjoint_base_rebase(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    old = reviewed(branch)
    on_main(
        branch,
        {"src/unrelated.py": "x = 1\n", "docs/other.md": "# Other\n"},
        "disjoint",
    )
    git(branch, "rebase", "-q", "main")
    head = git(branch, "rev-parse", "HEAD")
    code, shown = asked(branch, monkeypatch, capsys)
    assert code == 0
    assert f"Independent review by codex at {head}: clean" in shown
    assert f"Carried from the clean review at {old}" in shown
    assert "base changes are disjoint" in shown
    point = git(branch, "merge-base", "HEAD", "main")
    assert push_text._has_clean_challenge(branch, head, point)
    assert challenge.shipping_note(branch, head, verdict=(False, "big")) == (
        f"Independent review by codex, carried from {old[:12]} across a disjoint rebase: clean"
    )


def test_a_clean_review_carries_across_disjoint_rebase_with_hard_eng_update_or_plan_commit(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    moved(branch, {OTHER: "b\n", "src/unrelated.py": "x = 1\n"})
    write_parts(branch, {"features/task/PLAN.md": "# Task\n\nRecorded CI.\n"})
    commit(branch, "record ci")
    assert carries(branch, monkeypatch, capsys)


def rebase_after_clean(
    branch: Path,
    base_seed: dict[str, str],
    branch_files: dict[str, str],
    base_move: dict[str, str],
) -> str:
    if base_seed:
        on_main(branch, base_seed, "seed")
        git(branch, "rebase", "-q", "main")
    write_parts(branch, branch_files)
    head = commit(branch, "branch change")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", ("clean", REVIEW), closing=[])
    on_main(branch, base_move, "base change")
    git(branch, "rebase", "-q", "main")
    return git(branch, "rev-parse", "HEAD")


CONNECTED_SHAPES: list[tuple[dict[str, str], dict[str, str], dict[str, str]]] = [
    # Direct dependency changed on base.
    (
        {"dep.py": "X = 1\n"},
        {"extra.py": "import dep\nV = dep.X\n"},
        {"dep.py": "X = 2\n"},
    ),
    # Transitive dependency changed on base.
    (
        {"leaf.py": "L = 1\n", "mid.py": "import leaf\nM = leaf.L\n"},
        {"extra.py": "import mid\nV = mid.M\n"},
        {"leaf.py": "L = 2\n"},
    ),
    # Base adds a caller importing the branch file.
    ({}, {"extra.py": "V = 1\n"}, {"caller.py": "import extra\nR = extra.V\n"}),
    # Base touches a JS file imported by the branch.
    (
        {"src/dep.ts": "export const x = 1;\n"},
        {"src/feat.ts": "import { x } from './dep';\nexport const y = x;\n"},
        {"src/dep.ts": "export const x = 2;\n"},
    ),
    # Branch uses a dynamic import (fail closed).
    (
        {},
        {"extra.py": "import importlib\nm = importlib.import_module('other')\n"},
        {"other.py": "X = 1\n"},
    ),
    # Base changes config / harness / non-analyzable / ancestor barrel files.
    ({}, {"extra.py": "V = 1\n"}, {"pyproject.toml": "[project]\nname = 'a'\n"}),
    ({}, {"extra.py": "V = 1\n"}, {"conftest.py": "X = 1\n"}),
    ({}, {"extra.py": "V = 1\n"}, {"db/schema.sql": "CREATE TABLE t (id INT);\n"}),
    ({}, {"extra.py": "V = 1\n"}, {"Sources/App.swift": "let x = 1\n"}),
    ({}, {"pkg/mod.py": "V = 1\n"}, {"pkg/__init__.py": "from .mod import V\n"}),
]


@pytest.mark.parametrize(("base_seed", "branch_files", "base_move"), CONNECTED_SHAPES)
def test_a_rebase_onto_connected_code_or_config_carries_as_a_same_change_rebase(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    base_seed: dict[str, str],
    branch_files: dict[str, str],
    base_move: dict[str, str],
) -> None:
    rebase_after_clean(branch, base_seed, branch_files, base_move)
    assert carries(branch, monkeypatch, capsys)
    carries_as_a_same_change_rebase(branch)


REVIEW_INPUT_NAMES = [
    "AGENTS.md",
    ".agents/skills/code-review/references/challenge.md",
    ".hooks/challenge.py",
    ".hooks/challenge_bundle.py",
    ".hooks/challenge_tree.py",
    ".hooks/challenge_label.py",
    ".hooks/challenge_quiet.py",
    ".agents/models.json",
    LINKED,
]
CI_HOOK_NAMES = [
    ".github/workflows/hard-eng.yml",
    ".gitlab-ci.yml",
    ".husky/pre-push",
    ".codex/hooks.json",
    ".hooks/hard-eng.py",
]


@pytest.mark.parametrize("name", REVIEW_INPUT_NAMES)
def test_a_base_change_of_a_review_input_carries_as_a_same_change_rebase(
    branch: Path, carries_after: Callable[[dict[str, str]], bool], name: str
) -> None:
    assert carries_after({name: "changed\n"})
    carries_as_a_same_change_rebase(branch)


@pytest.mark.parametrize("name", CI_HOOK_NAMES)
def test_a_base_change_of_a_ci_or_hook_file_carries_as_a_same_change_rebase(
    branch: Path, carries_after: Callable[[dict[str, str]], bool], name: str
) -> None:
    assert carries_after({name: "changed\n"})
    carries_as_a_same_change_rebase(branch)


def test_a_review_does_not_carry_when_the_rebase_changed_one_line_of_the_change(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    moved(branch, {OTHER: "b\n"})
    (branch / "extra.py").write_text("value = 3\n")
    git(branch, "add", ".")
    git(branch, "commit", "-q", "--amend", "--no-edit")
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
    assert push_text._has_clean_challenge(branch, head, point) is False
    assert carries(branch, monkeypatch, capsys)
    assert push_text._has_clean_challenge(branch, head, point)
    note = challenge.shipping_note(branch, head, verdict=(False, "big"))
    assert (
        note
        == f"Independent review by codex, carried from {old[:12]} across a Hard Eng update: clean"
    )


def test_a_plan_only_commit_after_a_clean_review_ships_with_no_new_round(
    branch: Path,
) -> None:
    old = reviewed(branch)
    (branch / "PLAN.md").write_text("# Plan\n\nEvidence: the last round was clean.\n")
    head = commit(branch, "Plan: evidence")
    note = challenge.shipping_note(branch, head, verdict=(False, "big"))
    assert (
        note
        == f"Independent review by codex, carried from {old[:12]} across plan/docs-only commits: clean"
    )


@pytest.mark.parametrize(("name", "carries"), [("PLAN.md", True), ("extra.py", False)])
def test_a_plan_edit_folded_into_the_reviewed_commit_carries_its_clean_review(
    branch: Path, name: str, carries: bool
) -> None:
    old = reviewed(branch)
    (branch / name).write_text("# Plan\n\nEvidence: the last round was clean.\n")
    git(branch, "add", name)
    git(branch, "commit", "-q", "--amend", "--no-edit")
    head = git(branch, "rev-parse", "HEAD")
    assert (challenge_carry.carried(branch, head).get("carried_from") == old) is carries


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


def project_skill_moved(branch: Path) -> None:
    reviewed(branch)
    moved(branch, {OTHER: "b\n", PROJECT_SKILL: "mine\n"})


def test_a_base_that_gained_a_project_skill_carries_as_a_same_change_rebase(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    project_skill_moved(branch)
    assert carries(branch, monkeypatch, capsys)
    carries_as_a_same_change_rebase(branch)


def pin_moved(branch: Path) -> None:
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


def test_a_base_that_moved_a_hidden_submodule_pin_carries_as_a_same_change_rebase(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    pin_moved(branch)
    assert carries(branch, monkeypatch, capsys)
    carries_as_a_same_change_rebase(branch)


def override_link_moved(branch: Path) -> None:
    on_main(
        branch,
        {"AGENTS.override.md": f"See [more]({ONLY_LINKED}).\n", ONLY_LINKED: "a\n"},
        "override",
    )
    reviewed(branch)
    moved(branch, {ONLY_LINKED: "changed\n"})


def test_a_base_change_of_a_file_only_the_override_links_carries_as_a_same_change_rebase(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    override_link_moved(branch)
    assert carries(branch, monkeypatch, capsys)
    carries_as_a_same_change_rebase(branch)


def test_a_review_does_not_carry_after_a_newer_review_with_findings(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    moved(branch, {OTHER: "b\n"})
    assert carries(branch, monkeypatch, capsys)
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(
        branch, (head, point), "codex", ("findings", "x.py:1 wrong"), closing=[]
    )
    moved(branch, {".hooks/other.py": "x = 1\n"})
    assert not carries(branch, monkeypatch, capsys)


def test_a_review_does_not_carry_when_the_base_did_not_move(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2030-01-01T00:00:00")
    (branch / "extra.py").write_text("value = 9\n")
    git(branch, "add", "extra.py")
    git(branch, "commit", "-q", "--amend", "--no-edit")
    assert not carries(branch, monkeypatch, capsys)


def assert_local_carries(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    revision: str,
    point: str,
) -> None:
    capsys.readouterr()
    session(monkeypatch, ASKER)
    assert challenge_host.host_review(branch, None, None, (True, "", "")) == 0
    assert push_text._has_clean_challenge(branch, revision, point)


@pytest.mark.parametrize(
    "files",
    [
        {"features/task/PLAN.md": "# Task\n\nStatus: Complete\n"},
        {"PLAN.md": "# Root plan\n"},
        {"README.md": "# Project\n\nUpdated docs.\n"},
        {"docs/guide.md": "# Guide\n"},
    ],
)
def test_plan_or_doc_only_commits_after_a_clean_review_carry_without_a_model_call(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    files: dict[str, str],
) -> None:
    old = reviewed(branch)
    write_parts(branch, files)
    head = commit(branch, "plan or docs edit")
    code, shown = asked(branch, monkeypatch, capsys)
    assert code == 0
    assert f"Independent review by codex at {head}: clean" in shown
    assert (
        f"Carried from the clean review at {old}: only plan or docs files changed."
        in shown
    )
    assert challenge_host.requests(branch) == []
    point = git(branch, "merge-base", "HEAD", "main")
    assert push_text._has_clean_challenge(branch, head, point)
    assert challenge.shipping_note(branch, head, verdict=(False, "big")) == (
        f"Independent review by codex, carried from {old[:12]} across plan/docs-only commits: clean"
    )
    # A second plan-only commit carries through `--local` too with zero reviewer calls.
    write_parts(branch, {"features/task/PLAN.md": "# Task\n\nSecond edit.\n"})
    second = commit(branch, "second plan edit")
    assert_local_carries(branch, monkeypatch, capsys, second, point)


@pytest.mark.parametrize(
    "files",
    [
        {"extra.py": "value = 3\n"},
        {"tests/test_extra.py": "def test_ok() -> None:\n    assert True\n"},
        {"pyproject.toml": '[project]\nname = "x"\n'},
        {"hard-eng.gates.json": '{"packages": [], "shared": []}\n'},
        {"AGENTS.md": "# Changed rules\n"},
        {"sub/AGENTS.md": "# Nested rules\n"},
        {"CLAUDE.md": "# Claude rules\n"},
        {".github/copilot-instructions.md": "# Copilot rules\n"},
        {".agents/skills/he/SKILL.md": "# Skill change\n"},
        {".claude/rules/local.md": "# Rule\n"},
        {"docs/requirements.md": "# Requirements\n"},
        {LINKED: "# Linked doc changed\n"},
        {"DESIGN.md": "# Design\n"},
        {"UI-LIBRARY.md": "# UI library\n"},
        {"features/task/PLAN.md": "# Plan\n", "extra.py": "value = 3\n"},
    ],
)
def test_code_test_config_or_rule_text_after_a_clean_review_still_needs_a_review(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    files: dict[str, str],
) -> None:
    reviewed(branch)
    write_parts(branch, files)
    commit(branch, "needs review")
    assert not carries(branch, monkeypatch, capsys)


def test_nested_markdown_in_javascript_package_and_plan_symlink_do_not_carry(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    on_main(
        branch,
        {
            "hard-eng.gates.json": json.dumps(
                {"packages": [{"path": ".", "language": "javascript"}], "shared": []}
            )
        },
        "js pkg",
    )
    reviewed(branch)
    write_parts(branch, {"site/page.md": "# Blog post\n"})
    commit(branch, "site markdown")
    assert not carries(branch, monkeypatch, capsys)

    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", ("clean", REVIEW), closing=[])
    (branch / "docs").mkdir(exist_ok=True)
    (branch / "docs/link.md").symlink_to("../extra.py")
    commit(branch, "symlink doc")
    assert not carries(branch, monkeypatch, capsys)


def test_all_findings_answered_by_plan_lines_settle_clean_in_code(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    # Case 1: code findings answered by Review declined lines + plan finding answered by Decision line.
    big(branch)
    write_parts(
        branch,
        {
            "features/x/PLAN.md": (
                "# Plan\n\n## ux_reference\n\n"
                "Decision: keep one primary action — owner: keep it (2026-12-01)\n"
            )
        },
    )
    first = commit(branch, "add plan")
    point = git(branch, "merge-base", "HEAD", "main")
    findings = (
        "src/a.py:3 `must fix` empty read\n"
        "features/x/PLAN.md:5 `worth fixing` second action hidden\n"
        "VERDICT: findings"
    )
    challenge.save(branch, (first, point), "codex", ("findings", findings), closing=[])
    write_parts(
        branch,
        {
            "features/x/PLAN.md": (
                "# Plan\n\n## ux_reference\n\n"
                "Decision: keep one primary action — owner: keep it (2026-12-01)\n\n"
                "- Review declined: src/a.py:3 empty read :: caller validates first\n"
            )
        },
    )
    head = commit(branch, "decline findings")
    code, shown = asked(branch, monkeypatch, capsys)
    assert code == 0
    assert f"Independent review by codex at {head}: clean" in shown
    assert f"Settled in code from the review at {first}" in shown
    assert challenge_host.requests(branch) == []
    assert push_text._has_clean_challenge(branch, head, point)
    assert challenge.shipping_note(branch, head, verdict=(False, "big")) == (
        f"Independent review by codex, settled in code from {first[:12]}: clean, closing round"
    )
    record = challenge_host.finished(branch, head)
    assert record["outcome"] == "clean"
    assert record["closing"] == "yes"
    assert Path(record["output"]).read_text().endswith("VERDICT: clean\n")
    # Also settles through --local without calling a reviewer CLI.
    write_parts(
        branch,
        {
            "features/x/PLAN.md": (
                "# Plan\n\n## ux_reference\n\n"
                "Decision: keep one primary action — owner: keep it (2026-12-01)\n\n"
                "- Review declined: src/a.py:3 empty read :: caller validates first\n"
                "- Extra plan note\n"
            )
        },
    )
    second = commit(branch, "extra plan note after settle")
    assert_local_carries(branch, monkeypatch, capsys, second, point)


@pytest.mark.parametrize(
    ("findings", "edits"),
    [
        # Only one of two findings is declined.
        (
            "src/a.py:3 empty\nsrc/b.py:9 leak\nVERDICT: findings",
            {
                "features/x/PLAN.md": "# Plan\n\n- Review declined: src/a.py:3 empty :: fine\n"
            },
        ),
        # All findings declined, but a code file also changed.
        (
            "src/a.py:3 empty\nVERDICT: findings",
            {
                "features/x/PLAN.md": "# Plan\n\n- Review declined: src/a.py:3 empty :: fine\n",
                "extra.py": "value = 9\n",
            },
        ),
        # All findings declined, but a non-plan doc also changed.
        (
            "src/a.py:3 empty\nVERDICT: findings",
            {
                "features/x/PLAN.md": "# Plan\n\n- Review declined: src/a.py:3 empty :: fine\n",
                "README.md": "# Updated\n",
            },
        ),
        # Decision line cites a code place (never answers code findings).
        (
            "src/a.py:3 empty\nVERDICT: findings",
            {
                "features/x/PLAN.md": (
                    "# Plan\n\n## ux_reference\n\n"
                    "Decision: keep src/a.py:3 — owner: keep it (2026-12-01)\n"
                )
            },
        ),
        # Pending Decision line does not answer plan finding.
        (
            "features/x/PLAN.md:5 choice\nVERDICT: findings",
            {
                "features/x/PLAN.md": (
                    "# Plan\n\n## ux_reference\n\n"
                    "Decision: keep it — pending approval (2026-12-01)\n"
                )
            },
        ),
        # Malformed Review declined line (no :: separator).
        (
            "src/a.py:3 empty\nVERDICT: findings",
            {
                "features/x/PLAN.md": "# Plan\n\n- Review declined: src/a.py:3 empty - fine\n"
            },
        ),
        # Findings without file:line do not auto-settle in code.
        (
            "The change is wrong.\nVERDICT: findings",
            {"features/x/PLAN.md": "# Plan\n\n- Review declined: wrong :: fine\n"},
        ),
    ],
)
def test_unanswered_finding_or_code_change_does_not_settle_in_code(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    findings: str,
    edits: dict[str, str],
) -> None:
    big(branch)
    first = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (first, point), "codex", ("findings", findings), closing=[])
    write_parts(branch, edits)
    commit(branch, "answer attempt")
    assert not carries(branch, monkeypatch, capsys)


@pytest.mark.parametrize(
    ("base_seed", "branch_files", "base_move", "follow_up"),
    [
        (
            {},
            {"extra.py": "V = 1\n"},
            {"AGENTS.md": "# Updated rules\n"},
            {"features/task/PLAN.md": "# Plan\n"},
        ),
        (
            {},
            {"extra.py": "V = 1\n"},
            {".github/workflows/ci.yml": "name: ci\n"},
            {"later.py": "L = 1\n"},
        ),
        (
            {"dep.py": "X = 1\n"},
            {"extra.py": "import dep\nV = dep.X\n"},
            {"dep.py": "X = 2\n"},
            {"features/task/PLAN.md": "# Plan\n"},
        ),
        (
            {"dep.py": "X = 1\n"},
            {"extra.py": "import dep\nV = dep.X\n"},
            {"dep.py": "X = 2\n"},
            {"extra.py": "V = 99\n"},
        ),
    ],
    ids=["rules", "workflow", "connected-plan", "connected-removed-in-followup"],
)
def test_clean_start_refuses_carry_when_base_changed_rules_workflow_or_connected_code(
    branch: Path,
    base_seed: dict[str, str],
    branch_files: dict[str, str],
    base_move: dict[str, str],
    follow_up: dict[str, str],
) -> None:
    rebased = rebase_after_clean(branch, base_seed, branch_files, base_move)
    write_parts(branch, follow_up)
    head = commit(branch, "follow up")
    point = git(branch, "merge-base", "HEAD", "main")
    assert challenge_carry.clean_start(branch, point, head) == (None, point)
    assert not challenge.store(branch, rebased).with_suffix(".json").exists()


def test_clean_start_records_disjoint_rebase_reason_for_safe_rebased_start(
    branch: Path,
) -> None:
    reviewed(branch)
    on_main(branch, {"src/unrelated.py": "X = 1\n"}, "disjoint base")
    git(branch, "rebase", "-q", "main")
    rebased = git(branch, "rev-parse", "HEAD")
    write_parts(branch, {"later.py": "L = 1\n"})
    head = commit(branch, "later")
    point = git(branch, "merge-base", "HEAD", "main")
    assert challenge_carry.clean_start(branch, point, head) == (rebased, point)
    stored = json.loads(
        challenge.store(branch, rebased).with_suffix(".json").read_text()
    )
    assert stored["carried_reason"] == "disjoint-rebase"


@pytest.mark.parametrize(
    ("linker", "doc"),
    [
        ("AGENTS.md", "docs/branch-rule.md"),
        (".agents/skills/code-review/references/extra.md", "docs/ref-rule.md"),
    ],
    ids=["agents-link", "review-reference-link"],
)
def test_plan_or_doc_only_does_not_carry_when_branch_linked_a_doc_after_branch_point(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    linker: str,
    doc: str,
) -> None:
    rel_link = doc if linker == "AGENTS.md" else f"../../../../{doc}"
    write_parts(branch, {linker: f"See [rule]({rel_link}).\n", doc: "v1\n"})
    first = commit(branch, "add linked doc")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (first, point), "codex", ("clean", REVIEW), closing=[])
    write_parts(branch, {doc: "v2\n"})
    commit(branch, "edit linked doc")
    assert not carries(branch, monkeypatch, capsys)


JS_RUST_FORMS = pytest.mark.parametrize(
    "case",
    [
        (
            {"src/dep.mts": "export const x = 1;\n"},
            {"src/feat.ts": "import { x } from './dep';\nexport const y = x;\n"},
            {"src/dep.mts": "export const x = 2;\n"},
        ),
        (
            {"src/dep.mts": "export const x = 1;\n"},
            {"src/feat.mts": "import { x } from './dep.mjs';\nexport const y = x;\n"},
            {"src/dep.mts": "export const x = 2;\n"},
        ),
        (
            {"src/dep.cts": "export const x = 1;\n"},
            {"src/feat.cts": "import { x } from './dep.cjs';\nexport const y = x;\n"},
            {"src/dep.cts": "export const x = 2;\n"},
        ),
        (
            {"src/dir/index.mts": "export const x = 1;\n"},
            {"src/feat.ts": "import { x } from './dir';\nexport const y = x;\n"},
            {"src/dir/index.mts": "export const x = 2;\n"},
        ),
        (
            {"apps/web/src/lib/auth.ts": "export const a = 1;\n"},
            {
                "apps/web/src/page.tsx": "import { a } from '@/lib/auth';\nexport const p = a;\n"
            },
            {"apps/web/src/lib/auth.ts": "export const a = 2;\n"},
        ),
        (
            {
                "src/lib/auth.ts": "export const r = 0;\n",
                "apps/web/src/lib/auth.ts": "export const a = 1;\n",
            },
            {
                "apps/web/src/page.tsx": "import { a } from '@/lib/auth';\nexport const p = a;\n"
            },
            {"apps/web/src/lib/auth.ts": "export const a = 2;\n"},
        ),
        (
            {"apps/web/src/lib/auth.ts": "export const a = 1;\n"},
            {
                "apps/web/src/page.tsx": "import { a } from '~/lib/auth';\nexport const p = a;\n"
            },
            {"apps/web/src/lib/auth.ts": "export const a = 2;\n"},
        ),
        (
            {"apps/web/src/lib/auth.ts": "export const a = 1;\n"},
            {
                "apps/web/src/page.tsx": "import { a } from '#lib/auth';\nexport const p = a;\n"
            },
            {"apps/web/src/lib/auth.ts": "export const a = 2;\n"},
        ),
        (
            {"packages/shared/src/index.ts": "export const x = 1;\n"},
            {
                "apps/web/src/page.tsx": "import { x } from '@acme/shared';\nexport const p = x;\n"
            },
            {"packages/shared/src/index.ts": "export const x = 2;\n"},
        ),
        (
            {
                "packages/shared/package.json": '{"name": "@acme/shared"}\n',
                "packages/shared/src/index.ts": "export const x = 1;\n",
                "apps/web/package.json": '{"name": "@acme/web", "dependencies": {"@acme/shared": "workspace:*"}}\n',
            },
            {
                "apps/web/src/page.tsx": "import { x } from '@acme/shared';\nexport const p = x;\n"
            },
            {"packages/shared/src/index.ts": "export const x = 2;\n"},
        ),
        (
            {"crates/core/src/b.rs": "pub fn f() -> i32 { 1 }\n"},
            {"crates/core/src/a.rs": "use crate::b;\npub fn g() -> i32 { b::f() }\n"},
            {"crates/core/src/b.rs": "pub fn f() -> i32 { 2 }\n"},
        ),
        (
            {
                "apps/web/src/lib/auth.ts": "export const a = 1;\n",
                "apps/web/src/mid.ts": "import { a } from '@/lib/auth';\nexport const m = a;\n",
            },
            {
                "apps/web/src/page.tsx": "import { m } from './mid';\nexport const p = m;\n"
            },
            {"apps/web/src/lib/auth.ts": "export const a = 2;\n"},
        ),
    ],
    ids=[
        "mts-extensionless",
        "mjs-to-mts",
        "cjs-to-cts",
        "mts-index",
        "monorepo-at-alias",
        "monorepo-at-alias-shadowed-root",
        "tilde-alias",
        "hash-subpath-alias",
        "workspace-pkg-no-manifest",
        "workspace-pkg-with-manifest",
        "non-root-rust-crate",
        "transitive-alias-via-mid",
    ],
)


@JS_RUST_FORMS
def test_a_rebase_on_unresolved_js_or_rust_import_forms_carries_as_a_same_change_rebase(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: tuple[dict[str, str], dict[str, str], dict[str, str]],
) -> None:
    base_seed, branch_files, base_move = case
    rebase_after_clean(branch, base_seed, branch_files, base_move)
    assert carries(branch, monkeypatch, capsys)
    carries_as_a_same_change_rebase(branch)


def test_disjoint_js_with_declared_external_dep_and_root_rust_still_carry(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    rebase_after_clean(
        branch,
        {
            "package.json": '{"name": "app", "dependencies": {"react": "^19.0.0"}}\n',
            "src/b.rs": "pub fn f() -> i32 { 1 }\n",
        },
        {
            "src/feat.ts": "import React from 'react';\nimport fs from 'node:fs';\nexport const x = [React, fs];\n",
            "src/a.rs": "use crate::b;\npub fn g() -> i32 { b::f() }\n",
        },
        {
            "src/unrelated.ts": "export const u = 1;\n",
            "src/unrelated.rs": "pub fn u() -> i32 { 1 }\n",
        },
    )
    assert carries(branch, monkeypatch, capsys)


def test_a_clean_review_of_a_long_branch_carries_across_many_unrelated_base_commits(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    for number in range(3):
        write_parts(branch, {f"src/part{number}.py": f"value = {number}\n"})
        commit(branch, f"part {number}")
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", ("clean", REVIEW), closing=[])
    for number in range(10):
        on_main(
            branch,
            {f"src/other{number}.py": f"x = {number}\n", f"docs/n{number}.md": "n\n"},
            f"base {number}",
        )
    git(branch, "rebase", "-q", "main")
    new = git(branch, "rev-parse", "HEAD")
    assert new != head
    code, shown = asked(branch, monkeypatch, capsys)
    assert code == 0
    assert f"Carried from the clean review at {head}" in shown
    assert challenge_host.finished(branch, new)["carried_from"] == head


def test_a_review_does_not_carry_when_the_base_changed_another_part_of_a_file_of_the_change(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    lines = "".join(f"line{number} = {number}\n" for number in range(30))
    on_main(branch, {"shared.py": lines}, "seed")
    git(branch, "rebase", "-q", "main")
    write_parts(branch, {"shared.py": lines.replace("line0 = 0", "line0 = 100")})
    head = commit(branch, "edit the top")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", ("clean", REVIEW), closing=[])
    on_main(branch, {"shared.py": lines.replace("line29 = 29", "line29 = 290")}, "end")
    git(branch, "rebase", "-q", "main")
    assert not carries(branch, monkeypatch, capsys)


def test_a_review_does_not_carry_when_a_rebase_resolved_a_conflict_in_a_file_of_the_change(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    on_main(branch, {"shared.py": "value = 1\nother = 1\n"}, "seed")
    git(branch, "rebase", "-q", "main")
    write_parts(branch, {"shared.py": "value = 2\nother = 1\n"})
    head = commit(branch, "edit value")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", ("clean", REVIEW), closing=[])
    on_main(branch, {"shared.py": "value = 3\nother = 1\n"}, "base edit")
    stopped = subprocess.run(
        ["git", "rebase", "main"],
        cwd=branch,
        capture_output=True,
        text=True,
        check=False,
    )
    assert stopped.returncode != 0
    write_parts(branch, {"shared.py": "value = 4\nother = 1\n"})
    git(branch, "add", ".")
    subprocess.run(
        ["git", "-c", "core.editor=true", "rebase", "--continue"],
        cwd=branch,
        capture_output=True,
        check=True,
    )
    assert not carries(branch, monkeypatch, capsys)


def test_a_repository_with_no_review_record_refuses_with_no_carry_search(
    branch: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    big(branch)
    head = git(branch, "rev-parse", "HEAD")
    search = Mock(return_value={})
    monkeypatch.setattr(challenge_carry, "carried", search)
    with pytest.raises(ValueError, match="has no independent review"):
        challenge.checked_review(branch, head, verdict=(False, "big"))
    search.assert_not_called()
