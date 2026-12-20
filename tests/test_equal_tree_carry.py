"""A history rewrite that keeps the tree keeps the review, look and capture records of the commit that held it."""

import json
import subprocess
from collections.abc import Callable
from pathlib import Path

import challenge
import challenge_carry
import challenge_host
import look
import look_branch
import look_passes
import look_records
import push_text
import pytest
from challenge_bundle import DELTA_ROUND, review_closing
from conftest import commit, git
from project_files import keeping
from test_challenge_carry import (
    CI_HOOK_NAMES,
    CONNECTED_SHAPES,
    JS_RUST_FORMS,
    REVIEW,
    REVIEW_INPUT_NAMES,
    asked,
    carries,
    carries_as_a_same_change_rebase,
    moved,
    on_main,
    override_link_moved,
    pin_moved,
    project_skill_moved,
    rebase_after_clean,
    reviewed,
)
from test_challenge_delta_round import rebased_onto_base_files
from test_look import (
    PNG,
    good_answer,
    install_agent,
    look_project,
    make_images,
    next_head,
    run_look,
)
from test_look_ends import branch_off
from test_look_full_read import look_problem_at, passes_of, unsent_log
from test_quick_dart_analysis import write_parts

project = pytest.fixture(look_project)


def squash(branch: Path, name: str = "joined", edit: str = "") -> str:
    """The branch joined into one commit on a new branch name, so that no reflog of that name holds the old head; `edit` changes one file first."""
    git(branch, "switch", "-q", "-c", name)
    git(branch, "reset", "-q", "--soft", "main")
    if edit:
        (branch / "extra.py").write_text(edit)
        git(branch, "add", "extra.py")
    return commit(branch, "joined")


def test_a_saved_review_keeps_the_tree_of_its_commit(branch: Path) -> None:
    head = reviewed(branch)
    record = json.loads(challenge.store(branch, head).with_suffix(".json").read_text())
    assert record["tree"] == git(branch, "rev-parse", f"{head}^{{tree}}")


def test_a_clean_review_carries_to_a_squash_with_an_equal_tree(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    old = reviewed(branch)
    head = squash(branch)
    assert git(branch, "rev-parse", f"{head}^{{tree}}") == git(
        branch, "rev-parse", f"{old}^{{tree}}"
    )
    code, shown = asked(branch, monkeypatch, capsys)
    assert code == 0
    assert f"Carried across an equal tree from {old}" in shown
    assert challenge_host.requests(branch) == []
    point = git(branch, "merge-base", "HEAD", "main")
    assert push_text._has_clean_challenge(branch, head, point)


def test_a_review_carried_across_a_plan_commit_still_carries_to_a_squash(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    write_parts(branch, {"features/task/PLAN.md": "# Task\n\nRecorded CI.\n"})
    planned = commit(branch, "record ci")
    assert carries(branch, monkeypatch, capsys)
    saved = json.loads(
        challenge.store(branch, planned).with_suffix(".json").read_text()
    )
    assert saved["carried_reason"] == "plan-only"
    head = squash(branch)
    _, shown = asked(branch, monkeypatch, capsys)
    point = git(branch, "merge-base", "HEAD", "main")
    assert f"Carried across an equal tree from {planned}" in shown
    assert push_text._has_clean_challenge(branch, head, point)


def test_a_squash_that_changes_one_byte_does_not_carry_a_review(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    head = squash(branch, edit="value = 3\n")
    code, shown = asked(branch, monkeypatch, capsys)
    point = git(branch, "merge-base", "HEAD", "main")
    assert not push_text._has_clean_challenge(branch, head, point)
    assert "Carried across an equal tree" not in shown
    assert code == 0 or "--task" in shown or "not started:" in shown


def test_a_findings_review_does_not_carry_across_an_equal_tree(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch, "findings")
    head = squash(branch)
    _, shown = asked(branch, monkeypatch, capsys)
    point = git(branch, "merge-base", "HEAD", "main")
    assert not push_text._has_clean_challenge(branch, head, point)
    assert "Carried across an equal tree" not in shown


@pytest.mark.parametrize("stored", [True, False])
def test_a_review_of_a_commit_that_git_lost_carries_only_with_its_stored_tree(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    stored: bool,
) -> None:
    old = reviewed(branch)
    path = challenge.store(branch, old).with_suffix(".json")
    record = json.loads(path.read_text())
    gone = "ab" * 20
    saved = {**record, "revision": gone}
    if not stored:
        saved.pop("tree")
    path.unlink()
    challenge.store(branch, gone).with_suffix(".json").write_text(json.dumps(saved))
    head = squash(branch)
    _, shown = asked(branch, monkeypatch, capsys)
    point = git(branch, "merge-base", "HEAD", "main")
    assert push_text._has_clean_challenge(branch, head, point) is stored
    assert (f"Carried across an equal tree from {gone}" in shown) is stored


def joined(project: Path, edit: bool = False) -> str:
    """The branch `feature` joined into one commit on a fresh branch made from the base, so that no reflog of that branch holds the old head."""
    git(project, "switch", "-q", "-c", "joined", "origin/main")
    git(project, "merge", "--squash", "-q", "feature")
    if edit:
        (project / "edit.txt").write_text("one byte more\n")
        git(project, "add", "edit.txt")
    return commit(project, "joined")


def read_on_feature(tmp_path: Path, project: Path) -> tuple[list[Path], str]:
    """Two images read clean at the head of a branch `feature` that has one commit beyond the base."""
    branch_off(project)
    git(project, "switch", "-q", "-c", "feature")
    images = make_images(project, 2)
    next_head(project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    return images, git(project, "rev-parse", "HEAD")


def test_a_clean_look_carries_to_a_squash_with_an_equal_tree(
    tmp_path: Path, project: Path
) -> None:
    images, old = read_on_feature(tmp_path, project)
    new = joined(project)
    log = unsent_log(tmp_path, 2, good_answer(2))
    record = run_look(project, "claude", images)
    assert not log.exists()
    assert record["outcome"] == "clean"
    assert [item["read"] for item in look.listed_images(record)] == [True, True]
    assert look_problem_at(project, images, new) is None
    assert old != new


def test_a_read_carried_across_an_amend_carries_to_a_squash_of_the_amended_tree(
    tmp_path: Path, project: Path
) -> None:
    images, old = read_on_feature(tmp_path, project)
    (project / "notes.txt").write_text("a note after the read\n")
    git(project, "add", "notes.txt")
    git(project, "commit", "-q", "--amend", "--no-edit")
    amended = git(project, "rev-parse", "HEAD")
    log = unsent_log(tmp_path, 2, good_answer(2))
    run_look(project, "claude", images)
    assert not log.exists()
    new = joined(project)
    run_look(project, "claude", images)
    assert not log.exists()
    assert look_problem_at(project, images, new) is None
    assert old != amended


def test_a_carry_adds_no_head_when_the_head_holds_a_later_read(
    tmp_path: Path, project: Path
) -> None:
    images, old = read_on_feature(tmp_path, project)
    git(project, "commit", "-q", "--amend", "-m", "amended")
    amended = git(project, "rev-parse", "HEAD")
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images, extra=["--all"])
    images[1].write_bytes(PNG + b"changed" * 4)
    (project / "notes.txt").write_text("the second screen changes\n")
    commit(project, "the second screen changes")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images)
    assert passes_of(record)[0] == [old, amended]


def test_an_older_ancestor_read_does_not_hide_a_newer_read_that_an_amend_left_out(
    tmp_path: Path, project: Path
) -> None:
    images, _ = read_on_feature(tmp_path, project)
    next_head(project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images, extra=["--all"])
    (project / "notes.txt").write_text("a note after the second read\n")
    git(project, "add", "notes.txt")
    git(project, "commit", "-q", "--amend", "-m", "amended")
    log = unsent_log(tmp_path, 2, good_answer(2))
    run_look(project, "claude", images)
    joined(project)
    run_look(project, "claude", images)
    assert not log.exists()


def test_a_squash_that_changes_one_byte_reads_the_pictures_again(
    tmp_path: Path, project: Path
) -> None:
    images, _ = read_on_feature(tmp_path, project)
    new = joined(project, edit=True)
    log = unsent_log(tmp_path, 2, good_answer(2))
    run_look(project, "claude", images)
    assert log.exists()
    assert look_problem_at(project, images, new) is None


@pytest.mark.parametrize("stored", [True, False])
def test_a_look_record_of_a_commit_that_git_lost_carries_only_with_its_stored_tree(
    tmp_path: Path, project: Path, stored: bool
) -> None:
    images, old = read_on_feature(tmp_path, project)
    gone = "cd" * 20
    folder = look_records.store(project, "records", look_records.STORE).parent
    for path in folder.glob(f"{old}-*.json"):
        saved = json.loads(path.read_text().replace(old, gone))
        if not stored:
            saved.pop("tree")
        path.unlink()
        (folder / path.name.replace(old, gone)).write_text(json.dumps(saved))
    joined(project)
    log = unsent_log(tmp_path, 2, good_answer(2))
    run_look(project, "claude", images)
    assert log.exists() is not stored


def captured_on_feature(tmp_path: Path) -> tuple[Path, str]:
    """A capture taken at the head of `feature`, which holds one UI change beyond the base; the base commit."""
    from test_capture_freshness import change, ui_repo, write_capture

    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    git(root, "switch", "-q", "-c", "feature")
    change(root, {"src/App.tsx": "export const App = () => <p>New</p>;\n"})
    write_capture(root)
    return root, base


def squashed_capture_problem(root: Path, base: str, edit: bool) -> str | None:
    import ui_proof

    git(root, "switch", "-q", "-c", "joined", base)
    git(root, "merge", "--squash", "-q", "feature")
    if edit:
        (root / "src/App.tsx").write_text("export const App = () => <p>Newer</p>;\n")
        git(root, "add", "src/App.tsx")
    head = commit(root, "joined")
    return ui_proof.measured_problem(root, head, [b"after-390"], ["/account"])


def test_a_capture_carries_to_a_squash_with_an_equal_tree(tmp_path: Path) -> None:
    root, base = captured_on_feature(tmp_path)
    assert squashed_capture_problem(root, base, edit=False) is None


def test_a_capture_does_not_carry_to_a_squash_that_changes_one_byte(
    tmp_path: Path,
) -> None:
    root, base = captured_on_feature(tmp_path)
    problem = squashed_capture_problem(root, base, edit=True)
    assert problem is not None and "src/App.tsx" in problem


def test_a_newer_findings_review_of_the_same_tree_stops_the_carry(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    git(branch, "commit", "-q", "--amend", "-m", "the same tree, new words")
    amended = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(
        branch, (amended, point), "codex", ("findings", "VERDICT: findings"), closing=[]
    )
    head = squash(branch)
    _, shown = asked(branch, monkeypatch, capsys)
    assert not push_text._has_clean_challenge(branch, head, point)
    assert "Carried across an equal tree" not in shown


def test_the_common_directory_of_a_plain_checkout_starts_no_git_process(
    branch: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def refused(root: Path, *arguments: str) -> str:
        raise AssertionError("git was started")

    monkeypatch.setattr(challenge, "git_text", refused)
    assert challenge.common_dir(branch) == (branch / ".git").resolve()
    monkeypatch.setenv("GIT_DIR", str(branch / ".git"))
    with pytest.raises(AssertionError, match="git was started"):
        challenge.common_dir(branch)


def test_the_equal_tree_lookup_asks_git_once_for_the_head_and_the_commits(
    branch: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    older = git(branch, "rev-parse", "HEAD")
    (branch / "extra.py").write_text("value = 2\n")
    head = commit(branch, "next")
    started: list[str] = []
    standard_input: list[object] = []
    real: Callable[..., object] = subprocess.Popen

    def counting(args: object, *rest: object, **keywords: object) -> object:
        started.append(str(args[0]) if isinstance(args, list) else "")
        standard_input.append(keywords.get("stdin"))
        return real(args, *rest, **keywords)

    monkeypatch.setattr(subprocess, "Popen", counting)
    with keeping("run"):
        assert look_branch.equal_tree(branch, [older, head], head) == {head}
    monkeypatch.setattr(subprocess, "Popen", real)
    assert started == ["git"]
    assert standard_input == [None]


@pytest.mark.parametrize("edit", [False, True])
def test_look_names_the_equal_tree_that_it_carries_a_verdict_from(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str], edit: bool
) -> None:
    images, old = read_on_feature(tmp_path, project)
    joined(project, edit=edit)
    unsent_log(tmp_path, 2, good_answer(2))
    capsys.readouterr()
    run_look(project, "claude", images)
    label = f"carried across an equal tree from {old}"
    assert (label in capsys.readouterr().out) is not edit


def landed(project: Path, case: str) -> None:
    """The head of `feature` replayed on the base with a new ID, as a rebase merge does, then one more commit on the base; "edited" changes the copy by one byte, and "new branch" keeps the last commit off the base."""
    git(project, "switch", "-q", "-c", "landed", "origin/main")
    git(project, "cherry-pick", "-x", "feature")
    if case == "edited":
        (project / "edit.txt").write_text("one byte more\n")
        git(project, "add", "edit.txt")
        git(project, "commit", "-q", "--amend", "--no-edit")
    git(project, "update-ref", "refs/remotes/origin/main", "HEAD")
    next_head(project)
    if case != "new branch":
        git(project, "update-ref", "refs/remotes/origin/main", "HEAD")


@pytest.mark.parametrize(
    ("case", "read"), [("release", False), ("edited", True), ("new branch", True)]
)
def test_a_look_read_carries_to_its_rebase_merged_copy_on_the_base(
    tmp_path: Path, project: Path, case: str, read: bool
) -> None:
    images, _ = read_on_feature(tmp_path, project)
    landed(project, case)
    log = unsent_log(tmp_path, 2, good_answer(2))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "clean"
    assert log.exists() is read


def test_a_read_whose_copy_is_at_the_given_branch_point_does_not_count(
    tmp_path: Path, project: Path
) -> None:
    _, old = read_on_feature(tmp_path, project)
    landed(project, "new branch")
    point = git(project, "rev-parse", "origin/main")
    git(project, "update-ref", "refs/remotes/origin/main", f"{point}~1")
    head = git(project, "rev-parse", "HEAD")
    assert look_passes.counted(project, head, point, [old]) == 0


def test_a_release_head_reads_its_history_trees_once(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images, _ = read_on_feature(tmp_path, project)
    landed(project, "release")
    unsent_log(tmp_path, 2, good_answer(2))
    walks: list[object] = []
    real: Callable[..., object] = subprocess.run

    def counting(args: object, *rest: object, **keywords: object) -> object:
        if isinstance(args, list) and args[1:3] == ["log", "--format=%T"]:
            walks.append(args)
        return real(args, *rest, **keywords)

    monkeypatch.setattr(subprocess, "run", counting)
    run_look(project, "claude", images)
    assert len(walks) == 1


SIGNIN = ".hooks/signin_tool.py"
SAME_BRANCH = {
    ".hooks/release_tool.py": "def run():\n    from signin_tool import signin\n\n    return signin()\n",
    "tests/test_release_tool.py": "from release_tool import run\n\n\ndef test_run():\n    assert run() == 1\n",
    "features/release/PLAN.md": "# Release\n",
}
SAME_BASE = {
    SIGNIN: "def signin():\n    return 1\n\n\ndef refuse():\n    return 0\n",
    "features/signin/PLAN.md": "# Sign-in\n",
    "tests/test_signin_a.py": "from signin_tool import refuse\n\n\ndef test_a():\n    assert refuse() == 0\n",
    "tests/test_signin_b.py": "def test_b():\n    assert True\n",
    "tests/test_signin_c.py": "def test_c():\n    assert True\n",
}


def reviewed_release_tool(branch: Path, closing: list[str]) -> tuple[str, str]:
    """A clean review of a hook, its test and its plan; the reviewed head and the base it covered."""
    on_main(branch, {SIGNIN: "def signin():\n    return 1\n"}, "seed")
    git(branch, "rebase", "-q", "main")
    write_parts(branch, SAME_BRANCH)
    head = commit(branch, "release tool")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", ("clean", REVIEW), closing=closing)
    return head, point


def rebased_same_change(branch: Path, closing: list[str]) -> tuple[str, str]:
    """The clean review of `reviewed_release_tool`; then the base changes a hook that the branch imports, a plan and three tests, and the branch is rebased; the reviewed head and the base it covered."""
    head, point = reviewed_release_tool(branch, closing)
    on_main(branch, SAME_BASE, "sign-in")
    git(branch, "rebase", "-q", "main")
    return head, point


def test_the_delta_round_after_a_same_change_rebase_onto_a_reached_hook_has_nothing_to_read(
    branch: Path,
) -> None:
    _, old = rebased_same_change(branch, [])
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    assert challenge_carry._base_carry_reason(branch, old, point, head) is None
    assert review_closing(branch, (head, point), "clean") == [DELTA_ROUND]


@pytest.mark.parametrize(
    "closing", [[], [".hooks/release_tool.py:2"]], ids=["open-round", "closing-round"]
)
def test_a_same_change_rebase_with_nothing_to_read_gives_the_clean_result_with_no_reviewer(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    closing: list[str],
) -> None:
    old, _ = rebased_same_change(branch, closing)
    head = git(branch, "rev-parse", "HEAD")
    code, shown = asked(branch, monkeypatch, capsys)
    assert code == 0
    assert f"Independent review by codex at {head}: clean" in shown
    assert challenge_host.requests(branch) == []
    assert (
        f"Carried from the clean review at {old}: the branch change is unchanged "
        "and the delta round has nothing to read."
    ) in shown
    record = challenge_host.finished(branch, head)
    assert (record["carried_from"], record["carried_reason"]) == (
        old,
        "same-change-rebase",
    )
    point = git(branch, "merge-base", "HEAD", "main")
    assert push_text._has_clean_challenge(branch, head, point)
    assert challenge.shipping_note(branch, head, verdict=(False, "big")) == (
        f"Independent review by codex, carried from {old[:12]} across a rebase "
        f"with nothing new to read: clean{', closing round' if closing else ''}"
    )


def test_a_same_change_rebase_followed_by_a_docs_revert_still_gets_a_round(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    on_main(branch, {"docs/guide.md": "# Guide\n\nOld text.\n"}, "docs")
    git(branch, "rebase", "-q", "main")
    write_parts(
        branch, {"extra.py": "value = 2\n", "docs/guide.md": "# Guide\n\nNew text.\n"}
    )
    head = commit(branch, "code and docs")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (head, point), "codex", ("clean", REVIEW), closing=[])
    on_main(branch, {".hooks/other_tool.py": "X = 1\n"}, "base hook")
    git(branch, "rebase", "-q", "main")
    write_parts(branch, {"docs/guide.md": "# Guide\n\nOld text.\n"})
    reverted = commit(branch, "revert the docs edit")
    assert not carries(branch, monkeypatch, capsys)
    assert challenge_host.requests(branch) != []
    record = challenge_host.finished(branch, reverted)
    assert record.get("carried_reason") != "same-change-rebase"


def test_a_plan_commit_after_a_same_change_carry_still_carries(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    rebased_same_change(branch, [])
    assert carries(branch, monkeypatch, capsys)
    write_parts(branch, {"features/release/PLAN.md": "# Release\n\nRecorded CI.\n"})
    planned = commit(branch, "record ci")
    assert carries(branch, monkeypatch, capsys)
    assert challenge_host.finished(branch, planned)["carried_reason"] == "plan-only"


Shape = Callable[[Path, Path, pytest.MonkeyPatch], object]


def rebased_shape(
    seed: dict[str, str], files: dict[str, str], move: dict[str, str]
) -> Shape:
    return lambda branch, _tmp, _patch: rebase_after_clean(branch, seed, files, move)


def moved_shape(name: str) -> Shape:
    return lambda branch, _tmp, _patch: (
        reviewed(branch),
        moved(branch, {name: "changed\n"}),
    )


BASE_ONLY_SHAPES: dict[str, Shape] = {
    **{
        f"connected-{n}": rebased_shape(*shape)
        for n, shape in enumerate(CONNECTED_SHAPES)
    },
    **{f"review-input-{name}": moved_shape(name) for name in REVIEW_INPUT_NAMES},
    **{f"ci-or-hook-{name}": moved_shape(name) for name in CI_HOOK_NAMES},
    "project-skill": lambda branch, _tmp, _patch: project_skill_moved(branch),
    "submodule-pin": lambda branch, _tmp, _patch: pin_moved(branch),
    "override-link": lambda branch, _tmp, _patch: override_link_moved(branch),
    **{
        f"js-rust-{name}": rebased_shape(*case)
        for name, case in zip(
            JS_RUST_FORMS.kwargs["ids"], JS_RUST_FORMS.args[1], strict=True
        )
    },
    "base-files-clean": lambda branch, tmp, patch: rebased_onto_base_files(
        branch, tmp, patch, "VERDICT: clean"
    ),
}


@pytest.mark.parametrize("shape", list(BASE_ONLY_SHAPES))
def test_the_delta_round_after_each_base_only_rebase_shape_has_nothing_to_read(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, shape: str
) -> None:
    """If a later change puts base lines into the delta round, this fails and the same-change carry of #1406 must be read again."""
    BASE_ONLY_SHAPES[shape](branch, tmp_path, monkeypatch)
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    assert len(BASE_ONLY_SHAPES) == 40
    assert review_closing(branch, (head, point), "clean") == [DELTA_ROUND]


def test_a_same_change_rebase_with_an_open_point_left_still_gets_a_round(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    write_parts(branch, {"extra.py": "value = 2\n"})
    first = commit(branch, "first")
    point = git(branch, "merge-base", "HEAD", "main")
    found = "extra.py:1 `must fix` the value is wrong\nVERDICT: findings"
    challenge.save(branch, (first, point), "codex", ("findings", found), closing=[])
    write_parts(branch, {"extra.py": "value = 3\n"})
    fixed = commit(branch, "fix")
    challenge.save(branch, (fixed, point), "codex", ("clean", REVIEW), closing=[])
    challenge.store(branch, fixed).with_suffix(".txt").unlink()
    on_main(branch, {".hooks/other_tool.py": "X = 1\n"}, "base hook")
    git(branch, "rebase", "-q", "main")
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    assert review_closing(branch, (head, point), "clean")[0] == "extra.py:1"
    assert not carries(branch, monkeypatch, capsys)


@pytest.mark.parametrize(
    "name", [".hooks/release_tool.py", "features/release/PLAN.md"], ids=["code", "plan"]
)
def test_a_same_change_rebase_with_a_new_line_after_it_still_gets_a_round(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    name: str,
) -> None:
    rebased_same_change(branch, [])
    write_parts(branch, {name: SAME_BRANCH[name] + "\nX = 1\n"})
    commit(branch, "one more line")
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    assert review_closing(branch, (head, point), "clean") != [DELTA_ROUND]
    assert not carries(branch, monkeypatch, capsys)


def moved_by_reset(branch: Path) -> str:
    """The reviewed branch `feature` rebuilt as one commit with the same tree on another branch, then moved there with `git branch -f`; the new head."""
    head = squash(branch)
    git(branch, "branch", "-f", "feature", head)
    git(branch, "switch", "-q", "feature")
    return head


def open_no_review(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> Path:
    code, shown = asked(branch, monkeypatch, capsys)
    head = git(branch, "rev-parse", "HEAD")
    assert code == 1
    assert f"Independent review at {head}: open, no review yet." in shown
    return challenge_host.request_file(branch, head)


def test_a_plan_only_commit_after_an_equal_tree_carry_onto_a_reset_branch_carries(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    old = reviewed(branch)
    rebuilt = moved_by_reset(branch)
    _, shown = asked(branch, monkeypatch, capsys)
    assert f"Carried across an equal tree from {old}" in shown
    write_parts(branch, {"features/task/PLAN.md": "# Task\n\nComplete.\n"})
    planned = commit(branch, "plan complete")
    assert carries(branch, monkeypatch, capsys)
    record = challenge_host.finished(branch, planned)
    assert (record["carried_from"], record["carried_reason"]) == (rebuilt, "plan-only")
    assert challenge_host.requests(branch) == []


def test_a_session_with_an_open_request_sees_a_later_carry_and_its_request_is_gone(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    old = reviewed(branch)
    saved = challenge.store(branch, old).with_suffix(".json")
    record = saved.read_text()
    saved.unlink()
    squash(branch)
    request = open_no_review(branch, monkeypatch, capsys)
    assert request.is_file()
    saved.write_text(record)
    code, shown = asked(branch, monkeypatch, capsys)
    assert code == 0
    assert f"Carried across an equal tree from {old}" in shown
    assert "open, no review yet" not in shown
    assert not request.exists()


def test_a_branch_made_from_the_base_with_no_review_gets_a_round(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    git(branch, "switch", "-q", "-c", "fresh", "main")
    write_parts(branch, {"extra.py": "value = 2\n"})
    commit(branch, "change")
    assert open_no_review(branch, monkeypatch, capsys).is_file()


def test_a_reset_onto_a_plain_findings_record_gets_a_round(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    finding = "extra.py:1 `must fix` the value is wrong\nVERDICT: findings"
    found = reviewed(branch, "findings", finding)
    git(branch, "switch", "-q", "-c", "side")
    git(branch, "branch", "-f", "feature", "main")
    git(branch, "branch", "-f", "feature", found)
    git(branch, "switch", "-q", "feature")
    write_parts(branch, {"features/task/PLAN.md": "# Task\n\nComplete.\n"})
    commit(branch, "plan complete")
    assert open_no_review(branch, monkeypatch, capsys).is_file()


def test_a_session_with_an_open_request_and_no_review_still_sees_it_open(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    write_parts(branch, {"extra.py": "value = 2\n"})
    commit(branch, "change")
    request = open_no_review(branch, monkeypatch, capsys)
    assert open_no_review(branch, monkeypatch, capsys) == request
    assert request.is_file()


@pytest.mark.parametrize(
    ("closing", "plans"),
    [([], 1), ([".hooks/release_tool.py:2"], 1), ([], 2)],
    ids=["open-round", "closing-round", "two-plan-commits"],
)
def test_a_plan_carry_then_a_rebase_onto_a_hook_change_carries_as_a_same_change_rebase(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    closing: list[str],
    plans: int,
) -> None:
    reviewed_release_tool(branch, closing)
    for number in range(plans):
        plan = SAME_BRANCH["features/release/PLAN.md"] + f"\nStep {number}.\n"
        write_parts(branch, {"features/release/PLAN.md": plan})
        planned = commit(branch, f"plan {number}")
        assert carries(branch, monkeypatch, capsys)
        assert challenge_host.finished(branch, planned)["carried_reason"] == "plan-only"
    on_main(branch, SAME_BASE, "sign-in")
    git(branch, "rebase", "-q", "main")
    assert carries(branch, monkeypatch, capsys)
    carries_as_a_same_change_rebase(branch)


def walked_shape(linked: Path, shape: str) -> str:
    """The move log of the branch `linked` in one shape; the revision that the walk is asked about."""
    write_parts(linked, {"extra.py": "value = 2\n"})
    first = commit(linked, "first")
    write_parts(linked, {"extra.py": "value = 3\n"})
    if shape.startswith("newest-reset"):
        git(linked, "switch", "-q", "--detach")
        rebuilt = commit(linked, "rebuilt")
        git(linked, "branch", "-f", "linked", rebuilt)
        git(linked, "switch", "-q", "linked")
        return rebuilt if shape == "newest-reset-is-asked" else first
    head = commit(linked, "second")
    if shape == "detached":
        git(linked, "switch", "-q", "--detach")
    return head


@pytest.mark.parametrize(
    ("shape", "limit"),
    [
        ("newest-reset-is-asked", 0),
        ("newest-reset-not-asked", 0),
        ("entries", 1),
        ("detached", 0),
    ],
)
def test_one_review_walk_in_a_linked_worktree_finds_the_review_folder_at_most_once(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    shape: str,
    limit: int,
) -> None:
    linked = tmp_path / "linked"
    git(branch, "worktree", "add", "-q", "-b", "linked", str(linked))
    asked = walked_shape(linked, shape)
    starts: list[list[str]] = []
    real: Callable[..., object] = subprocess.Popen

    def counting(args: object, *rest: object, **keywords: object) -> object:
        starts.append([str(part) for part in args] if isinstance(args, list) else [])
        return real(args, *rest, **keywords)

    monkeypatch.setattr(subprocess, "Popen", counting)
    walked = challenge_carry.last_completed_review(linked, asked)
    monkeypatch.setattr(subprocess, "Popen", real)
    folders = sum("--git-common-dir" in args for args in starts)
    assert (walked, folders) == (("", {}), limit)
