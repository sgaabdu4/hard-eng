"""A history rewrite that keeps the tree keeps the review, look and capture records of the commit that held it."""

import json
import subprocess
from collections.abc import Callable
from pathlib import Path

import challenge
import challenge_host
import look
import look_branch
import look_passes
import look_records
import push_text
import pytest
from conftest import commit, git
from project_files import keeping
from test_challenge_carry import asked, carries, reviewed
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
