"""Edits next to an update: a file that setup itself writes is no edit of the project, and each printed step that puts edits away also names whose they are and brings them back."""

import re
import shlex
import subprocess
from pathlib import Path
from unittest.mock import Mock

import debt_update
import hook_launchers
import pytest
import update_checkout
import update_gates
import update_pr
import update_runner
from conftest import commit, git
from debt import Record
from test_debt_update import NO_GATES, recorded_update
from test_printed_steps import merged, on_base, repairable, run_the_printed_setup
from test_submodule_sync import linked_submodule_checkout
from test_update_base import update_result
from test_update_pr import BRANCH, FakeGh, newer_release
from test_update_pr_hygiene import built, gh, remote_branch, world
from test_update_release_order import NO_NEWER, READY, ROWS, in_row
from test_update_runner import install_hook
from update_edit_texts import FORMATTER_EDITS, WAITING_RECORD

__all__ = ["built", "gh", "repairable", "world"]

SETUP = "`curl setup | sh`"
RERUN = (
    "then rerun `python3 .hooks/hard-eng.py update`, which leaves that checkout alone."
)
WHOSE = (
    "A person or an agent made these edits, or a Git hook of the project or a stopped "
    "update left them."
)
PASSES = "#!/bin/sh\nexit 0\n"
PRESENT = "these paths already had local changes: .husky/pre-push"


def stash(place: Path) -> str:
    return f"git -C {shlex.quote(str(place))} stash push --include-untracked"


def leave(holder: Path, checkout: Path) -> str:
    where = shlex.quote(str(holder))
    return (
        f"The checkout {checkout} has edits that are not committed. Leave {BRANCH} with "
        f"`git -C {where} -c core.hooksPath=/dev/null switch --detach`; the edits stay in "
        f"{checkout} with no branch checked out, {RERUN} {WHOSE}"
    )


def back(place: Path) -> str:
    where = shlex.quote(str(place))
    return f"git -C {where} -c core.hooksPath=/dev/null stash branch <branch>"


def follow(text: str) -> None:
    """Each printed Git command in its order, with a new name for the branch."""
    for step in re.findall(r"`(git [^`]+)`", text):
        command = step.replace("<branch>", "mine")
        done = subprocess.run(
            ["bash", "-c", command], capture_output=True, text=True, check=False
        )
        assert done.returncode == 0, (command, done.stderr)


def tracked_hooks(target: Path, hooks: dict[str, str], place: str = ".husky") -> None:
    """The base and the checkout keep the Git hooks of the project in a tracked folder."""
    folder = on_base(target, "hooks") / place
    folder.mkdir()
    for name, text in hooks.items():
        (folder / name).write_text(text)
        (folder / name).chmod(0o755)
    git(folder.parent, "add", place)
    git(folder.parent, "commit", "-q", "--no-verify", "-m", "The project hooks")
    merged(folder.parent)
    git(target, "merge", "-q", "--ff-only", "origin/main")
    git(target, "config", "core.hooksPath", place)


@pytest.mark.parametrize("ignored", [False, True], ids=["not ignored", "ignored"])
def test_setup_prepares_a_repair_that_adds_the_pre_push_of_a_tracked_hook_folder(
    repairable: tuple[Path, Path], gh: FakeGh, ignored: bool
) -> None:
    target, remote = repairable
    if ignored:
        place = on_base(target, "ignore")
        with (place / ".gitignore").open("a") as rules:
            rules.write("\n.husky/pre-push\n")
        commit(place, "Ignore the hook of setup")
        merged(place)
        git(target, "merge", "-q", "--ff-only", "origin/main")
    tracked_hooks(target, {"pre-commit": PASSES})
    for _ in range(2):
        assert READY in run_the_printed_setup(target, SETUP)
    assert git(target, "show", f"{BRANCH}:.husky/pre-push").startswith("#!")
    assert update_pr.publish(target) == 0
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)


@pytest.mark.parametrize(
    ("tracked", "says"),
    [
        (hook_launchers.PYTHON_LAUNCHER, READY),
        (hook_launchers.SHELL_LAUNCHER, PRESENT),
    ],
    ids=["the same hook", "another hook"],
)
def test_a_pre_push_that_the_project_removes_keeps_its_result(
    repairable: tuple[Path, Path], tracked: str, says: str
) -> None:
    """A hook of the project removes the tracked file in each new checkout; setup writes it again, and only a file that then differs is a local change."""
    target, _ = repairable
    removes = "#!/bin/sh\nrm -f .husky/pre-push\n"
    tracked_hooks(target, {"pre-push": tracked, "post-checkout": removes})
    assert says in update_runner.locked_update(target, repair=True)


def test_a_pre_push_that_the_project_edits_is_refused(
    repairable: tuple[Path, Path],
) -> None:
    target, _ = repairable
    edits = "#!/bin/sh\necho '# mine' >> .husky/pre-push\n"
    tracked = hook_launchers.PYTHON_LAUNCHER
    tracked_hooks(target, {"pre-push": tracked, "post-checkout": edits})
    with pytest.raises(ValueError, match="Existing pre-push hook must be preserved"):
        update_runner.locked_update(target, repair=True)
    assert git(target, "branch", "--list", BRANCH) == ""


@pytest.mark.parametrize(
    ("hooks", "place", "held"),
    [
        (
            {"pre-commit": PASSES, "pre-push": hook_launchers.PYTHON_LAUNCHER},
            ".husky",
            [".husky/pre-commit", ".husky/pre-push"],
        ),
        ({"pre-commit": PASSES}, ".githooks", [".githooks/pre-commit"]),
    ],
    ids=["a person committed the hook", "a folder with another name"],
)
def test_a_hook_folder_that_setup_accepts_keeps_its_result(
    repairable: tuple[Path, Path], hooks: dict[str, str], place: str, held: list[str]
) -> None:
    target, _ = repairable
    tracked_hooks(target, hooks, place)
    for _ in range(2):
        assert READY in update_runner.locked_update(target, repair=True)
    listed = git(target, "ls-tree", "--name-only", BRANCH, f"{place}/")
    assert listed.splitlines() == held


def test_an_edit_of_another_hook_stays_out_of_the_repair(
    repairable: tuple[Path, Path],
) -> None:
    target, _ = repairable
    edits = "#!/bin/sh\necho '# mine' >> .husky/pre-commit\n"
    tracked_hooks(target, {"pre-commit": PASSES, "post-checkout": edits})
    assert READY in update_runner.locked_update(target, repair=True)
    assert git(target, "show", f"{BRANCH}:.husky/pre-push").startswith("#!")
    assert git(target, "show", f"{BRANCH}:.husky/pre-commit") == PASSES.strip()


def test_a_pre_push_of_a_person_is_refused(repairable: tuple[Path, Path]) -> None:
    target, _ = repairable
    tracked_hooks(target, {"pre-commit": PASSES})
    (target / ".husky/pre-push").write_text("#!/bin/sh\necho mine\n")
    with pytest.raises(ValueError, match="Existing pre-push hook must be preserved"):
        update_runner.locked_update(target, repair=True)
    assert git(target, "branch", "--list", BRANCH) == ""


@pytest.fixture
def holder(repository: Path, tmp_path: Path) -> Path:
    place = tmp_path / "update checkout"
    git(repository, "worktree", "add", "-q", "-b", BRANCH, str(place))
    return place


def next_release(repository: Path) -> str:
    (repository / "note.txt").write_text("The next release\n")
    (repository / "z.stop").write_text("The next release\n")
    return commit(repository, "The next release")


def leave_edits(repository: Path, holder: Path, owner: str, candidate: str) -> str:
    """The edits of one owner in the checkout; what `note.txt` then holds."""
    if owner == "a person":
        (holder / "note.txt").write_text("My edit\n")
        return "My edit\n"
    if owner == "a hook":
        install_hook(repository, "post-checkout", "echo 'Hook edit' > note.txt\n")
        git(holder, "switch", "-q", BRANCH)
        return "Hook edit\n"
    start = git(repository, "rev-parse", BRANCH)
    git(repository, "config", "filter.stop.smudge", "kill -TERM $PPID; sleep 1")
    attributes = repository / ".git/info/attributes"
    attributes.write_text("*.stop filter=stop\n")
    with pytest.raises(update_checkout.UpdateWorktreeBlocked, match="Fix the checkout"):
        update_checkout.land_prepared_update(repository, holder, candidate, start)
    attributes.unlink()
    return "The next release\n"


@pytest.mark.parametrize("owner", ["a person", "a hook", "a stopped update"])
def test_the_stash_step_brings_the_edits_back(
    repository: Path, holder: Path, owner: str
) -> None:
    start = git(repository, "rev-parse", "HEAD")
    candidate = next_release(repository)
    edit = leave_edits(repository, holder, owner, candidate)
    assert (holder / "note.txt").read_text() == edit
    refusal = str(update_checkout.save_worktree_edits(holder))
    assert refusal == leave(holder, holder)
    follow(refusal)
    assert (holder / "note.txt").read_text() == edit
    assert git(repository, "stash", "list") == ""
    assert git(holder, "branch", "--show-current") == ""
    assert update_checkout.update_checkout(repository) == (None, False)
    assert update_checkout.land_prepared_update(repository, None, candidate, start)


def test_the_stash_step_of_a_submodule_brings_the_edits_back(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, candidate, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, "dirty"
    )
    nested = tree / "component"
    (nested / "mine.txt").write_text("My edits\n")
    refusal = str(update_checkout.save_worktree_edits(tree))
    assert refusal == leave(tree, nested)
    follow(refusal)
    assert (nested / "mine.txt").read_text() == "My edits\n"
    assert update_checkout.update_checkout(project) == (None, False)
    assert update_checkout.land_prepared_update(project, None, candidate, start)


def test_the_restore_step_brings_the_edits_back(repository: Path, holder: Path) -> None:
    start = git(repository, "rev-parse", "HEAD")
    candidate = next_release(repository)
    refuses = "echo 'Hook edit' > note.txt\necho 'the hook refuses'\nexit 1\n"
    install_hook(repository, "post-checkout", refuses)
    with pytest.raises(update_checkout.UpdateWorktreeBlocked, match="the hook refuses"):
        update_checkout.land_prepared_update(repository, holder, candidate, start)
    with pytest.raises(update_checkout.UpdateWorktreeBlocked) as refused:
        update_checkout.read_update_checkout(repository)
    text = str(refused.value)
    assert text == (
        f"Run `{stash(holder)} && {update_checkout.attach_command(holder)}` to restore "
        "the update checkout, then put the edits back on a new branch of their own with "
        f"`{back(holder)}`, {RERUN} {WHOSE}"
    )
    follow(text)
    assert (holder / "note.txt").read_text() == "Hook edit\n"
    assert git(repository, "stash", "list") == ""
    assert update_checkout.read_update_checkout(repository) == (None, False, None)
    install_hook(repository, "post-checkout", "exit 0\n")
    assert update_checkout.land_prepared_update(repository, None, candidate, start)


def test_the_steps_of_update_end_with_the_edits_in_the_tree(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    """From the refusal of `update` to its next run, with no other step."""
    _, target, _ = feature
    in_row(feature, monkeypatch, ROWS["1"])
    built = git(target, "rev-parse", BRANCH)
    git(target, "branch", "-qD", BRANCH)
    assert update_checkout.set_update_branch(target, built, "")
    linked = target.parent / "linked"
    git(target, "worktree", "add", "-q", str(linked), BRANCH)
    (linked / "project.txt").write_text("an edit\n")
    assert update_runner.apply_update(target) == 0
    follow(update_result(target))
    assert update_runner.apply_update(target) == 0
    assert NO_NEWER in update_result(target)
    assert (linked / "project.txt").read_text() == "an edit\n"


@pytest.mark.parametrize("name", ["11", "12"])
def test_the_step_for_edits_never_drops_a_commit_of_a_person(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, name: str
) -> None:
    """A person has a commit on the update branch and one more edit; after the printed step the next run still sees the commit."""
    _, target, _ = feature
    in_row(feature, monkeypatch, ROWS[name])
    linked = target.parent / "linked"
    git(target, "worktree", "add", "-q", str(linked), BRANCH)
    (linked / "project.txt").write_text("an edit\n")
    kept = git(target, "rev-parse", BRANCH)
    assert update_runner.apply_update(target) == 0
    follow(update_result(target))
    assert update_runner.apply_update(target) == 0
    assert ROWS[name].says in update_result(target)
    assert git(target, "rev-parse", BRANCH) == kept
    assert (linked / "project.txt").read_text() == "an edit\n"


@pytest.mark.parametrize("checkout", ["linked", "main"])
def test_edits_beside_an_amended_update_commit_never_drop_it(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    checkout: str,
) -> None:
    """A person amends a fix into the update commit and leaves one more edit; each run keeps the commit on a branch."""
    source, target, _ = feature
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    holder = target
    if checkout == "linked":
        holder = target.parent / "linked"
        git(target, "worktree", "add", "-q", str(holder), BRANCH)
    else:
        git(target, "switch", "-q", BRANCH)
    (holder / "fix.txt").write_text("a fix\n")
    git(holder, "add", "fix.txt")
    git(holder, "commit", "-q", "--no-verify", "--amend", "--no-edit")
    kept = git(target, "rev-parse", BRANCH)
    (holder / "project.txt").write_text("an edit\n")
    newer_release(source, monkeypatch, "second update")
    assert update_runner.apply_update(target) == 0
    printed = update_result(target)
    assert git(target, "rev-parse", BRANCH) == kept
    assert f"{holder} holds unfinished work. Preserve its commits" in printed
    git(target, "branch", "keep", BRANCH)
    for _ in range(3):
        follow(printed.replace("`python3 .hooks/hard-eng.py update`", ""))
        assert update_runner.apply_update(target) == 0
        printed = update_result(target)
        if "ready on" in printed:
            break
    assert "ready on" in printed
    assert git(target, "rev-parse", "keep") == kept
    assert (holder / "project.txt").read_text() == "an edit\n"


@pytest.mark.parametrize("text", [FORMATTER_EDITS, WAITING_RECORD])
@pytest.mark.parametrize("detached", [False, True])
def test_the_printed_way_back_works_from_a_branch_and_from_a_commit(
    repository: Path, text: str, detached: bool
) -> None:
    if detached:
        git(repository, "switch", "-q", "--detach")
    start = git(repository, "rev-parse", "HEAD")
    branch = git(repository, "branch", "--show-current")
    git(repository, "switch", "-q", "-c", "mine")
    next_release(repository)
    (step,) = re.findall(r"go back with `([^`]+)`", text)
    subprocess.run(["bash", "-c", step], cwd=repository, check=True)
    assert git(repository, "rev-parse", "HEAD") == start
    assert git(repository, "branch", "--show-current") == branch


def test_the_stash_step_of_a_waiting_record_brings_the_edits_back(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    target, base = recorded_update(
        release, monkeypatch, Record({}, {}, [], "main").text()
    )
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    changed = Mock(return_value={"lint"})
    monkeypatch.setattr(update_gates, "changed_gate_keys", changed)
    with pytest.raises(ValueError, match="records no old finding of lint") as refused:
        debt_update.judge_update(target, base, NO_GATES, (set(), {}))
    text = str(refused.value)
    assert WAITING_RECORD in text
    remote = tmp_path / "remote.git"
    git(target, "clone", "-q", "--bare", str(target), str(remote))
    git(target, "remote", "add", "origin", str(remote))
    git(target, "push", "-q", "--no-verify", "origin", f"HEAD:refs/heads/{BRANCH}")
    (target / "project.txt").write_text("an edit\n")
    with monkeypatch.context() as inside:
        inside.chdir(target)
        follow(text)
    assert (target / "project.txt").read_text() == "an edit\n"
    assert git(target, "stash", "list") == ""


def test_the_step_of_the_formatter_refusal_keeps_the_edits(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (repository / "app.ts").write_text("one\n")
    commit(repository, "base")
    tree = tmp_path / "tree"
    git(repository, "worktree", "add", "-q", "--detach", str(tree))
    (tree / "app.ts").write_text("formatted\n")
    (repository / "app.ts").write_text("an edit\n")
    with pytest.raises(ValueError, match="would overwrite local changes") as refused:
        update_gates.formatted_changes(tree, repository, {"app.ts"}, legacy=False)
    assert str(refused.value) == FORMATTER_EDITS
    git(repository, "switch", "-q", "-c", "mine")
    kept = commit(repository, "My edit")
    with monkeypatch.context() as inside:
        inside.chdir(repository)
        follow(str(refused.value))
    assert update_gates.formatted_changes(
        tree, repository, {"app.ts"}, legacy=False
    ) == {"app.ts": "formatted\n"}
    assert git(repository, "show", f"{kept}:app.ts") == "an edit"
