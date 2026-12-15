"""The update's private worktree goes away even when a git hook left a child that still writes in it."""

import json
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import pytest
import stale_updates
import tidy_guards
import update
import update_checkout as checkout_state
import update_pr
import update_runner
from conftest import SOURCE, add_origin, commit, git
from test_update_runner import install_hook, pushed_release
from test_updates import select_release

WRITER = (
    "( i=0; while [ $i -lt 20000 ]; do echo x > writer-$i.txt; i=$((i+1)); done )"
    " >/dev/null 2>&1 &\n"
)
WORKER = """
import sys
from pathlib import Path
sys.path.insert(0, {hooks!r})
import update, update_runner
update.latest_verified = lambda previous: {revision!r}
update_runner.update_command = lambda *options: [
    sys.executable, {me!r}, "apply" if options else "supervise"
]
root = Path.cwd()
if sys.argv[1] == "apply":
    raise SystemExit(update_runner.apply_update(root))
raise SystemExit(update_runner.run_update(root))
"""


def private_folders() -> list[Path]:
    return list(Path(tempfile.gettempdir()).glob("hard-eng-update-*"))


def workers_running(script: Path) -> bool:
    """Some process still runs the worker script: the supervisor, its update or the tidy that follows."""
    listing = subprocess.run(
        ["ps", "-axo", "command="], capture_output=True, text=True, check=True
    ).stdout
    return str(script) in listing


@pytest.mark.parametrize(
    ("scans", "seconds", "signals", "unread"),
    [
        (
            [[11], [11, 12], [12], []],
            3,
            [
                (11, signal.SIGTERM),
                (11, signal.SIGTERM),
                (12, signal.SIGTERM),
                (12, signal.SIGTERM),
            ],
            [],
        ),
        (
            [[11], [11], []],
            0,
            [(11, signal.SIGTERM), (11, signal.SIGKILL)],
            [[]],
        ),
    ],
    ids=["a child forked meanwhile", "a scan slower than the wait"],
)
def test_a_stop_signals_each_process_that_a_scan_found(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    scans: list[list[int]],
    seconds: float,
    signals: list[tuple[int, int]],
    unread: list[list[int]],
) -> None:
    inside = str(tmp_path / "f")
    listed = iter([[(pid, inside) for pid in scan] for scan in scans])
    sent: list[tuple[int, int]] = []

    def listing(own: bool = False) -> list[tuple[int, str]]:
        return next(listed, [])

    def kill(pid: int, signum: int) -> None:
        sent.append((pid, signum))

    monkeypatch.setattr(tidy_guards, "open_files", listing)
    monkeypatch.setattr(tidy_guards.os, "kill", kill)
    tidy_guards.stop_inside(tmp_path, seconds=seconds)
    assert sorted(sent) == sorted(signals)
    assert [[pid for pid, _ in rest] for rest in listed] == unread


def test_a_host_that_cannot_list_processes_still_lets_the_removal_go_on(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def broken(own: bool = False) -> list[tuple[int, str]]:
        raise tidy_guards.TidyStop("`lsof` exited 2")

    monkeypatch.setattr(tidy_guards, "open_files", broken)
    tidy_guards.stop_inside(tmp_path)


def test_the_private_worktree_is_unlocked_only_after_its_processes_stop(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = pushed_release(release, monkeypatch)
    locked_when_stopped: list[bool] = []

    def stop(path: Path) -> None:
        records = git(target, "worktree", "list", "--porcelain").split("\n\n")
        locked_when_stopped.append(
            any("locked" in record for record in records if "candidate" in record)
        )

    monkeypatch.setattr(tidy_guards, "stop_inside", stop)
    with update_runner.candidate_worktree(target, "HEAD", claim=True):
        pass
    assert locked_when_stopped == [True]


def test_a_hook_child_in_the_private_worktree_does_not_fail_the_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = pushed_release(release, monkeypatch)
    install_hook(target, "post-commit", WRITER)
    assert update_runner.apply_update(target) == 0
    result = update_runner.last_result(target)
    assert "failed" not in result and "ready on hard-eng/update" in result
    assert private_folders() == []
    assert str(Path(tempfile.gettempdir())) not in git(target, "worktree", "list")


def test_the_check_of_the_update_branch_leaves_no_child_in_its_worktree(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target = pushed_release(release, monkeypatch)
    assert update_runner.apply_update(target) == 0
    install_hook(target, "post-checkout", WRITER)
    update_pr.tip_refusal(target, "main")
    assert private_folders() == []


@pytest.fixture
def linked_update_attempt(
    release: tuple[Path, Path, str], tmp_path: Path
) -> tuple[Path, Path, list[str], str]:
    source, target, _ = release
    add_origin(target)
    branch = update_runner.UPDATE_BRANCH
    start = git(target, "rev-parse", "HEAD")
    holder = tmp_path / "update checkout"
    git(target, "worktree", "add", "-q", "-b", branch, str(holder))
    git(holder, "switch", "-q", "--detach")
    marker = holder / update_runner.SOURCE_FILE
    previous = json.loads(marker.read_text())
    previous["revision"] = "a" * 40
    marker.write_text(json.dumps(previous) + "\n")
    (marker.parent / "legacy-guide.md").write_text("Prepared by the older release.\n")
    held = commit(holder, "Update Hard Eng to " + previous["revision"])
    git(target, "update-ref", update_runner.UPDATE_REF, held, start)
    git(holder, "switch", "-q", branch)
    (source / ".hooks/local_copy.py").write_text('NAME = "Release copy"\n')
    revision = commit(source, "verified update")
    script = tmp_path / "update-worker.py"
    script.write_text(
        WORKER.format(hooks=str(SOURCE / ".hooks"), revision=revision, me=str(script))
    )
    return target, holder, [sys.executable, str(script), "supervise"], revision


@pytest.mark.parametrize("dirty", [False, True], ids=["clean", "dirty"])
def test_the_updater_honors_the_checkout_that_holds_its_branch(
    linked_update_attempt: tuple[Path, Path, list[str], str], dirty: bool
) -> None:
    target, holder, command, revision = linked_update_attempt
    start, held = (git(tree, "rev-parse", "HEAD") for tree in (target, holder))
    branch = update_runner.UPDATE_BRANCH
    marker = holder / update_runner.SOURCE_FILE
    previous = marker.read_text()
    edit = holder / "notes.txt"
    if dirty:
        marker.write_text(previous + "\n")
        edit.write_text("Work in progress.\n")
    status = git(holder, "status", "--porcelain")
    overlap = target / ".hooks/local_copy.py"
    overlap.write_text('NAME = "Local copy"\n')
    done = subprocess.run(
        command,
        cwd=target,
        capture_output=True,
        text=True,
        check=False,
    )

    assert done.returncode == int(dirty), (done.stdout, done.stderr)
    assert git(target, "rev-parse", "HEAD") == start
    assert git(holder, "branch", "--show-current") == branch
    assert git(holder, "status", "--porcelain") == status
    if dirty:
        assert str(holder) in done.stdout
        assert "stash push --include-untracked" in done.stdout
        assert git(holder, "rev-parse", "HEAD") == held
        assert edit.read_text() == "Work in progress.\n"
        assert marker.read_text() == previous + "\n"
        git(holder, "stash", "push", "--include-untracked")
        assert edit.name in git(
            holder, "stash", "show", "--include-untracked", "--name-only"
        )
        done = subprocess.run(
            command, cwd=target, capture_output=True, text=True, check=True
        )
    assert f"ready on {branch}" in done.stdout
    assert json.loads(marker.read_text())["revision"] == revision
    assert overlap.read_text() == 'NAME = "Local copy"\n'
    assert (holder / ".hooks/local_copy.py").read_text() == 'NAME = "Release copy"\n'
    assert git(holder, "rev-list", "--count", "origin/main..HEAD") == "1"


def test_a_linked_update_preserves_ignored_files_in_the_invoking_checkout(
    linked_update_attempt: tuple[Path, Path, list[str], str],
) -> None:
    target, holder, command, _ = linked_update_attempt
    held = git(holder, "rev-parse", "HEAD")
    overlap = target / ".hooks/local_copy.py"
    overlap.write_text('NAME = "Local copy"\n')
    exclude = Path(
        git(target, "rev-parse", "--path-format=absolute", "--git-path", "info/exclude")
    )
    with exclude.open("a") as entries:
        entries.write("\n.hooks/local_copy.py\n")

    done = subprocess.run(
        command, cwd=target, capture_output=True, text=True, check=False
    )
    assert done.returncode == 1, (done.stdout, done.stderr)
    assert ".hooks/local_copy.py" in done.stdout
    assert git(holder, "rev-parse", "HEAD") == held
    assert overlap.read_text() == 'NAME = "Local copy"\n'


@pytest.fixture
def update_checkout(repository: Path, tmp_path: Path) -> Path:
    holder = tmp_path / "update checkout"
    git(
        repository,
        "worktree",
        "add",
        "-q",
        "-b",
        update_runner.UPDATE_BRANCH,
        str(holder),
    )
    return holder


@pytest.mark.parametrize("locked", [False, True], ids=["moved", "unmounted"])
def test_a_moved_update_checkout_recovers_its_staged_state(
    repository: Path, update_checkout: Path, locked: bool
) -> None:
    moved = update_checkout.with_name("moved checkout")
    note = update_checkout / "notes.txt"
    note.write_text("Staged version\n")
    git(update_checkout, "add", note.name)
    note.write_text("Unstaged version\n")
    if locked:
        git(repository, "worktree", "lock", str(update_checkout))
    update_checkout.rename(moved)
    git(repository, "config", "gc.worktreePruneExpire", "now")
    stale_updates.remove_stale_candidates(repository)
    with pytest.raises(
        checkout_state.UpdateWorktreeBlocked,
        match="Reconnect" if locked else "git worktree repair",
    ):
        checkout_state.update_checkout(repository)
    if locked:
        moved.rename(update_checkout)
    else:
        git(repository, "worktree", "repair", str(moved))
        update_checkout = moved
    assert checkout_state.update_checkout(repository) == (update_checkout, False)
    assert git(update_checkout, "show", ":notes.txt") == "Staged version"
    assert (update_checkout / note.name).read_text() == "Unstaged version\n"


@pytest.mark.parametrize("state", ["present", "locked-offline"])
def test_update_cleanup_prunes_an_unrelated_missing_checkout(
    repository: Path, update_checkout: Path, state: str
) -> None:
    gone = update_checkout.with_name("ordinary checkout")
    git(repository, "worktree", "add", "-qb", "ordinary", str(gone))
    gone.rename(gone.with_name("moved ordinary checkout"))
    git(repository, "config", "gc.worktreePruneExpire", "now")
    if state == "locked-offline":
        git(repository, "worktree", "lock", str(update_checkout))
    if state != "present":
        update_checkout.rename(update_checkout.with_name("offline update checkout"))
    stale_updates.remove_stale_candidates(repository)
    listed = git(repository, "worktree", "list", "--porcelain")
    assert "branch refs/heads/ordinary" not in listed
    assert "branch refs/heads/hard-eng/update" in listed


def test_update_cleanup_keeps_staged_work_in_two_moved_checkouts(
    repository: Path, update_checkout: Path
) -> None:
    task = update_checkout.with_name("project checkout")
    git(repository, "worktree", "add", "-qb", "project", str(task))
    (task / "notes.txt").write_text("Staged version\n")
    git(task, "add", "notes.txt")
    (task / "notes.txt").write_text("Unstaged version\n")
    moved = task.with_name("moved project checkout")
    task.rename(moved)
    update_checkout.rename(update_checkout.with_name("moved update checkout"))
    git(repository, "config", "gc.worktreePruneExpire", "now")

    stale_updates.remove_stale_candidates(repository)

    assert "branch refs/heads/project" in git(
        repository, "worktree", "list", "--porcelain"
    )
    git(repository, "worktree", "repair", str(moved))
    assert git(moved, "show", ":notes.txt") == "Staged version"
    assert (moved / "notes.txt").read_text() == "Unstaged version\n"


def test_update_recovery_preserves_intent_to_add_and_staged_edits(
    update_checkout: Path,
) -> None:
    name = "new [file].txt"
    (update_checkout / name).write_text("Save this text\n")
    git(update_checkout, "--literal-pathspecs", "add", "-N", "--", name)
    (update_checkout / "staged.txt").write_text("Keep this staged\n")
    git(update_checkout, "add", "staged.txt")
    refusal = str(checkout_state.save_worktree_edits(update_checkout))
    recovery = refusal.split("`")[1].replace("<branch>", "saved-edits")
    attempt = subprocess.run(
        ["bash", "-c", recovery], capture_output=True, text=True, check=False
    )
    assert attempt.returncode == 0, attempt.stderr
    assert git(update_checkout, "branch", "--show-current") == "saved-edits"
    assert (update_checkout / name).read_text() == "Save this text\n"
    assert git(update_checkout, "diff", "--diff-filter=A", "--name-only") == name
    assert git(update_checkout, "show", ":staged.txt") == "Keep this staged"


def test_a_deleted_update_checkout_has_a_targeted_removal_step(
    repository: Path, update_checkout: Path
) -> None:
    other = update_checkout.with_name("other checkout")
    git(repository, "worktree", "add", "-qb", "project", str(other))
    other.rename(other.with_name("moved project"))
    (update_checkout / ".git").unlink()
    update_checkout.rmdir()
    with pytest.raises(checkout_state.UpdateWorktreeBlocked) as refused:
        checkout_state.update_checkout(repository)
    remove = next(
        step for step in str(refused.value).split("`") if "worktree remove" in step
    )
    subprocess.run(["bash", "-c", remove], capture_output=True, check=True)
    assert checkout_state.update_checkout(repository) == (None, False)
    assert "branch refs/heads/project" in git(
        repository, "worktree", "list", "--porcelain"
    )


def test_a_stale_update_registration_cannot_select_the_enclosing_checkout(
    repository: Path,
) -> None:
    holder = repository / "update checkout"
    git(
        repository,
        "worktree",
        "add",
        "-q",
        "-b",
        update_runner.UPDATE_BRANCH,
        str(holder),
    )
    holder.rename(repository.with_name("moved update"))
    holder.mkdir()
    assert git(holder, "rev-parse", "--show-toplevel") == str(repository.resolve())

    with pytest.raises(
        checkout_state.UpdateWorktreeBlocked, match="git worktree repair"
    ):
        checkout_state.update_checkout(repository)


def test_a_prepared_update_keeps_an_ignored_file_in_its_checkout(
    repository: Path, update_checkout: Path
) -> None:
    holder = update_checkout
    start = git(holder, "rev-parse", "HEAD")
    name = "local-settings.json"
    (repository / name).write_text("{}\n")
    candidate = commit(repository, "Add scaffold settings")
    with (repository / ".git/info/exclude").open("a") as excludes:
        excludes.write(f"\n{name}\n")
    local = holder / name
    local.write_text('{"custom": true}\n')
    assert git(holder, "status", "--porcelain") == ""

    with pytest.raises(checkout_state.UpdateWorktreeBlocked, match=name):
        checkout_state.land_prepared_update(repository, holder, candidate, start)
    assert git(holder, "branch", "--show-current") == update_runner.UPDATE_BRANCH
    assert git(holder, "rev-parse", "HEAD") == start
    assert local.read_text() == '{"custom": true}\n'


def test_a_failed_post_checkout_still_leaves_the_update_attached(
    repository: Path, update_checkout: Path
) -> None:
    holder = update_checkout
    start = git(holder, "rev-parse", "HEAD")
    (repository / "updated.txt").write_text("new release\n")
    candidate = commit(repository, "Prepare update")
    install_hook(
        repository,
        "post-checkout",
        "echo 'project checkout refused'\nexit 1\n",
    )

    with pytest.raises(
        checkout_state.UpdateWorktreeBlocked, match="project checkout refused"
    ):
        checkout_state.land_prepared_update(repository, holder, candidate, start)
    assert git(holder, "branch", "--show-current") == update_runner.UPDATE_BRANCH
    assert git(holder, "rev-parse", "HEAD") == start


def test_update_does_not_report_ready_after_a_successful_hook_leaves_edits(
    repository: Path, update_checkout: Path
) -> None:
    start = git(update_checkout, "rev-parse", "HEAD")
    note = "release.txt"
    (repository / note).write_text("Release file\n")
    candidate = commit(repository, "Prepare the release")
    install_hook(
        repository,
        "post-checkout",
        'test -z "$(git branch --show-current)" || echo "Hook edit" >> release.txt\n',
    )

    with pytest.raises(checkout_state.UpdateWorktreeBlocked, match="stash push"):
        checkout_state.land_prepared_update(
            repository, update_checkout, candidate, start
        )

    assert (
        git(update_checkout, "branch", "--show-current") == update_runner.UPDATE_BRANCH
    )
    assert git(update_checkout, "rev-parse", "HEAD") == candidate
    assert (update_checkout / note).read_text() == "Release file\nHook edit\n"


def test_a_failed_hook_with_edits_leaves_the_update_available_for_retry(
    repository: Path, update_checkout: Path
) -> None:
    start = git(update_checkout, "rev-parse", "HEAD")
    (repository / "updated.txt").write_text("Prepared update\n")
    candidate = commit(repository, "Prepare the release")
    install_hook(
        repository,
        "post-checkout",
        "echo 'Keep the hook edit' > note.txt\necho 'project checkout refused'\nexit 1\n",
    )

    with pytest.raises(
        checkout_state.UpdateWorktreeBlocked, match="project checkout refused"
    ):
        checkout_state.land_prepared_update(
            repository, update_checkout, candidate, start
        )

    assert (update_checkout / "note.txt").read_text() == "Keep the hook edit\n"
    assert git(repository, "rev-parse", update_runner.UPDATE_REF) == start
    git(update_checkout, "stash", "push", "--include-untracked")
    install_hook(repository, "post-checkout", "exit 0\n")
    assert checkout_state.land_prepared_update(
        repository, update_checkout, candidate, start
    )


def test_the_failed_hook_recovery_command_saves_an_overlapping_edit(
    repository: Path, update_checkout: Path
) -> None:
    start = git(update_checkout, "rev-parse", "HEAD")
    (repository / "updated.txt").write_text("Prepared update\n")
    candidate = commit(repository, "Prepare the release")
    install_hook(
        repository,
        "post-checkout",
        "echo 'Keep the hook edit' > updated.txt\necho 'project checkout refused'\nexit 1\n",
    )

    with pytest.raises(
        checkout_state.UpdateWorktreeBlocked, match="project checkout refused"
    ) as refusal:
        checkout_state.land_prepared_update(
            repository, update_checkout, candidate, start
        )

    assert (update_checkout / "updated.txt").read_text() == "Keep the hook edit\n"
    assert git(repository, "rev-parse", update_runner.UPDATE_REF) == start
    recovery = next(
        step for step in str(refusal.value).split("`") if " switch " in step
    )
    with pytest.raises(checkout_state.UpdateWorktreeBlocked, match="restore"):
        checkout_state.read_update_checkout(repository)
    attempt = subprocess.run(
        ["bash", "-c", recovery], capture_output=True, text=True, check=False
    )
    assert attempt.returncode == 0, attempt.stderr
    assert git(update_checkout, "show", "stash@{0}:updated.txt") == "Keep the hook edit"
    assert checkout_state.read_update_checkout(repository) == (
        update_checkout,
        False,
        None,
    )
    install_hook(repository, "post-checkout", "exit 0\n")
    assert checkout_state.land_prepared_update(
        repository, update_checkout, candidate, start
    )


def test_unfinished_update_commits_are_checked_before_the_release_query(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tip = git(repository, "rev-parse", "HEAD")
    git(repository, "switch", "--quiet", "--create", update_runner.UPDATE_BRANCH)
    (repository / "project.txt").write_text("Project fix\n")
    commit(repository, "Project fix")
    git(repository, "switch", "--quiet", "--detach", tip)

    def unavailable(_root: Path, _tip: str) -> bool:
        raise AssertionError("Release service queried with unfinished update commits")

    monkeypatch.setattr(update_runner, "branch_current", unavailable)
    assert "unfinished work" in (
        update_runner.existing_update(repository, tip, None, False) or ""
    )


def test_linked_project_work_is_rejected_before_querying_the_release(
    repository: Path, update_checkout: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tip = git(repository, "rev-parse", "HEAD")
    (update_checkout / "project.txt").write_text("Project fix\n")
    commit(update_checkout, "Project fix")

    def unavailable(_root: Path, _tip: str) -> bool:
        raise AssertionError("Release queried before checking for project work")

    monkeypatch.setattr(update_runner, "branch_current", unavailable)
    with pytest.raises(
        checkout_state.UpdateWorktreeBlocked, match="holds unfinished work"
    ):
        update_runner.existing_update(repository, tip, update_checkout, False)


def test_a_missing_update_checkout_does_not_prevent_reading_the_published_tip(
    repository: Path, update_checkout: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tip = git(repository, "rev-parse", "HEAD")
    moved = update_checkout.with_name("moved checkout")
    update_checkout.rename(moved)

    assert not update_pr.unfinished_update(repository, tip)

    def scan(checkout: Path, _branch: str) -> bool:
        (checkout / update_pr.DEBT_FILE).write_text("{}\n")
        return True

    monkeypatch.setattr(update_pr, "scan_update", scan)
    assert not update_pr.record_waiting(repository, "old debt", stale=True)
    git(repository, "worktree", "repair", str(moved))
    assert git(moved, "status", "--porcelain") == ""
    assert update_pr.record_waiting(repository, "old debt", stale=True)
    assert git(repository, "show", f"hard-eng/update:{update_pr.DEBT_FILE}") == "{}"


@pytest.mark.parametrize("offline", [False, True], ids=["present", "offline"])
def test_an_already_current_update_needs_no_local_preparation_record(
    repository: Path,
    update_checkout: Path,
    monkeypatch: pytest.MonkeyPatch,
    offline: bool,
) -> None:
    tip = git(repository, "rev-parse", "HEAD")
    marker = update_checkout / update_runner.SOURCE_FILE
    marker.parent.mkdir(exist_ok=True)
    marker.write_text(json.dumps({"revision": "a" * 40}))
    current = commit(update_checkout, "Update Hard Eng to " + "a" * 40)

    def already_current(_root: Path, _base: str) -> bool:
        return True

    def fetched(_root: Path, _base: str) -> str:
        return tip

    monkeypatch.setattr(update_runner, "branch_current", already_current)
    monkeypatch.setattr(update_runner, "fetch_base", fetched)
    if offline:
        git(repository, "worktree", "lock", str(update_checkout))
        update_checkout.rename(update_checkout.with_name("offline update checkout"))

    result = update_runner.build_update(repository, "main", False)
    assert "ready on hard-eng/update" in result
    assert git(repository, "rev-parse", update_runner.UPDATE_REF) == current


def test_a_generated_update_in_the_primary_checkout_only_needs_a_branch_switch(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tip = git(repository, "rev-parse", "HEAD")
    git(repository, "switch", "-qc", update_runner.UPDATE_BRANCH)
    marker = repository / update_runner.SOURCE_FILE
    marker.parent.mkdir(exist_ok=True)
    marker.write_text(json.dumps({"revision": "a" * 40}))
    commit(repository, "Update Hard Eng to " + "a" * 40)

    def newer_release_available(_root: Path, _tip: str) -> bool:
        return False

    monkeypatch.setattr(update_runner, "branch_current", newer_release_available)
    with pytest.raises(
        checkout_state.UpdateWorktreeBlocked, match="switch the main checkout"
    ):
        update_runner.existing_update(repository, tip, repository, True)


def test_updating_from_the_target_checkout_names_the_main_checkout(
    repository: Path, update_checkout: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tip = git(repository, "rev-parse", "HEAD")

    def newer_release_available(_root: Path, _tip: str) -> bool:
        return False

    monkeypatch.setattr(update_runner, "branch_current", newer_release_available)
    with pytest.raises(checkout_state.UpdateWorktreeBlocked) as refused:
        update_runner.existing_update(update_checkout, tip, update_checkout, False)
    assert str(repository) in str(refused.value)
    assert git(update_checkout, "rev-parse", "HEAD") == tip


def test_replacing_a_clean_linked_update_reads_its_history_once(
    repository: Path, update_checkout: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tip = git(repository, "rev-parse", "HEAD")
    read = update_pr.git_lines
    history: list[Path] = []

    def count_history(cwd: Path, *arguments: str) -> list[str] | None:
        if arguments[0] == "log":
            history.append(cwd)
        return read(cwd, *arguments)

    def newer_release_available(_root: Path, _tip: str) -> bool:
        return False

    monkeypatch.setattr(update_pr, "git_lines", count_history)
    monkeypatch.setattr(update_runner, "branch_current", newer_release_available)
    assert (
        update_runner.existing_update(repository, tip, update_checkout, False) is None
    )
    assert history == [repository]


def test_a_squash_merged_update_checks_its_tree_once(
    repository: Path, update_checkout: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for version in ("first", "second"):
        (update_checkout / "project.txt").write_text(version)
        commit(update_checkout, f"Project work: {version}")
    git(repository, "merge", "--squash", update_runner.UPDATE_BRANCH)
    tip = commit(repository, "Squash the update")
    compared: list[str] = []
    landed = update_runner.landed

    def compare(root: Path, base: str, branch: str) -> bool:
        compared.append(branch)
        return landed(root, base, branch)

    def newer_release_available(_root: Path, _tip: str) -> bool:
        return False

    monkeypatch.setattr(update_pr, "landed", compare)
    monkeypatch.setattr(update_runner, "landed", compare)
    monkeypatch.setattr(update_runner, "branch_current", newer_release_available)
    assert (
        update_runner.existing_update(repository, tip, update_checkout, False) is None
    )
    assert compared == [update_runner.UPDATE_REF]


def test_a_branch_selected_during_preflight_stays_attached(
    repository: Path, update_checkout: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    start = git(update_checkout, "rev-parse", "HEAD")
    (repository / "next.txt").write_text("Next release\n")
    candidate = commit(repository, "Prepare the next release")

    def switch_during_preflight(
        tree: Path, _before: str, _after: str
    ) -> list[checkout_state.PinChanges]:
        git(tree, "switch", "-qc", "project-work")
        return []

    monkeypatch.setattr(
        checkout_state, "refuse_ignored_submodule_collision", switch_during_preflight
    )
    assert not checkout_state.land_prepared_update(
        repository, update_checkout, candidate, start
    )
    assert git(update_checkout, "branch", "--show-current") == "project-work"
    assert git(repository, "rev-parse", update_runner.UPDATE_REF) == start


@pytest.mark.parametrize("phase", ["sync", "restore", "rollback"])
def test_a_branch_selected_during_update_placement_stays_attached(
    repository: Path, update_checkout: Path, monkeypatch: pytest.MonkeyPatch, phase: str
) -> None:
    start = git(update_checkout, "rev-parse", "HEAD")
    (repository / "next.txt").write_text("Next release\n")
    candidate = commit(repository, "Prepare the next release")
    place = checkout_state.set_update_branch
    restore = checkout_state.restore_update_checkout
    interrupted = False

    def during_sync(_pins: list[checkout_state.PinChanges]) -> None:
        git(update_checkout, "switch", "-qc", "project-work")

    def after_ref_write(root: Path, commit: str, expected: str) -> bool:
        moved = place(root, commit, expected)
        git(update_checkout, "switch", "-qc", "project-work")
        return moved

    def during_restore(root: Path, tree: Path) -> None:
        nonlocal interrupted
        if interrupted:
            restore(root, tree)
            return
        interrupted = True
        git(tree, "switch", "-qc", "project-work")
        raise checkout_state.UpdateWorktreeBlocked("The restore was interrupted")

    if phase == "sync":
        monkeypatch.setattr(checkout_state, "sync_update_submodules", during_sync)
    elif phase == "restore":
        monkeypatch.setattr(checkout_state, "set_update_branch", after_ref_write)
    else:
        monkeypatch.setattr(checkout_state, "restore_update_checkout", during_restore)

    if phase == "rollback":
        with pytest.raises(checkout_state.UpdateWorktreeBlocked, match="interrupted"):
            checkout_state.land_prepared_update(
                repository, update_checkout, candidate, start
            )
    else:
        assert not checkout_state.land_prepared_update(
            repository, update_checkout, candidate, start
        )
    assert git(update_checkout, "branch", "--show-current") == "project-work"
    assert git(update_checkout, "rev-parse", "HEAD") == candidate
    if phase == "sync":
        assert git(repository, "rev-parse", update_runner.UPDATE_REF) == start


def test_a_conflicted_update_checkout_names_the_resolution_step(
    repository: Path, update_checkout: Path
) -> None:
    (repository / "settings.txt").write_text("base version\n")
    commit(repository, "Change the base setting")
    (update_checkout / "settings.txt").write_text("update version\n")
    commit(update_checkout, "Change the update setting")
    with pytest.raises(subprocess.CalledProcessError):
        git(update_checkout, "merge", git(repository, "rev-parse", "HEAD"))

    assert str(update_checkout) in str(
        checkout_state.save_worktree_edits(update_checkout)
    )
    assert "Resolve the conflicts" in str(
        checkout_state.save_worktree_edits(update_checkout)
    )
    resolved = update_checkout / "settings.txt"
    resolved.write_text("resolved setting\n")
    git(update_checkout, "add", resolved.name)
    assert "Finish the Git operation" in str(
        checkout_state.save_worktree_edits(update_checkout)
    )
    resolved_tip = commit(update_checkout, "Resolve the settings conflict")
    git(repository, "branch", "preserved-settings", resolved_tip)
    assert not checkout_state.update_worktree_dirty(update_checkout)
    assert not local_update_work(repository, git(repository, "rev-parse", "HEAD"))


def test_the_update_reattachment_command_protects_ignored_files(
    repository: Path, update_checkout: Path
) -> None:
    ignored = update_checkout / "local.txt"
    ignored.write_text("Tracked on the update branch\n")
    commit(update_checkout, "Track local file in the update")
    (repository / ".gitignore").write_text(f"{ignored.name}\n")
    candidate = commit(repository, "Ignore local file in the candidate")
    git(update_checkout, "switch", "--detach", candidate)
    ignored.write_text("Keep the ignored file\n")

    with pytest.raises(checkout_state.UpdateWorktreeBlocked) as refused:
        checkout_state.restore_update_checkout(repository, update_checkout)

    recovery = str(refused.value).split("`")[1]
    attempt = subprocess.run(
        ["bash", "-c", recovery], capture_output=True, text=True, check=False
    )
    assert attempt.returncode != 0
    assert ignored.read_text() == "Keep the ignored file\n"


def local_update_work(root: Path, base: str) -> bool:
    commits = update_pr.local_update_commits(root, base)
    if update_pr.generated_update(commits):
        return update_pr.unrecorded_update(root, base, commits)
    return not update_runner.landed(root, base, update_runner.UPDATE_REF)


@pytest.mark.parametrize("published", [False, True], ids=["prepared", "published"])
def test_an_amended_update_keeps_work_the_base_does_not_hold(
    repository: Path, update_checkout: Path, published: bool
) -> None:
    branch = update_runner.UPDATE_BRANCH
    base = git(repository, "rev-parse", "HEAD")
    git(update_checkout, "switch", "-q", "--detach")
    marker = update_checkout / update_runner.SOURCE_FILE
    marker.parent.mkdir(exist_ok=True)
    marker.write_text(json.dumps({"revision": "a" * 40}))
    prepared = commit(update_checkout, "Update Hard Eng to " + "a" * 40)
    if published:
        git(repository, "update-ref", f"refs/remotes/origin/{branch}", prepared)
        git(repository, "branch", "--delete", "--force", branch)
        git(repository, "branch", branch, f"origin/{branch}")
    else:
        assert checkout_state.set_update_branch(repository, prepared, base)
    git(update_checkout, "switch", "-q", branch)
    if published:
        git(repository, "update-ref", f"refs/remotes/origin/{branch}", base)
    assert local_update_work(repository, base) == published

    project_file = update_checkout / ("hard-eng.gates.json" if published else "fix.txt")
    project_file.write_text("Project fix\n")
    git(update_checkout, "add", project_file.name)
    git(update_checkout, "commit", "--amend", "--no-edit", "--quiet")
    (repository / "base.txt").write_text("Base moved\n")
    base = commit(repository, "Move the base")
    if published:
        amended = git(update_checkout, "rev-parse", "HEAD")
        git(repository, "update-ref", f"refs/remotes/origin/{branch}", amended)
        assert local_update_work(repository, base)
    git(update_checkout, "rebase", base)

    assert local_update_work(repository, base)


def test_a_manually_rebased_update_requires_preservation(
    repository: Path, update_checkout: Path
) -> None:
    rules = (
        "Old managed instruction\n"
        + "\nOther project rules\n" * 4
        + "Old project rule\n"
    )
    (repository / "AGENTS.md").write_text(rules)
    base = commit(repository, "Add project rules")
    git(update_checkout, "merge", "--ff-only", base)
    git(update_checkout, "switch", "--quiet", "--detach")
    marker = update_checkout / update_runner.SOURCE_FILE
    marker.parent.mkdir(exist_ok=True)
    marker.write_text(json.dumps({"revision": "a" * 40}))
    (update_checkout / "AGENTS.md").write_text(
        rules.replace("Old managed", "New managed")
    )
    prepared = commit(update_checkout, "Prepare update")
    assert checkout_state.set_update_branch(repository, prepared, base)
    git(update_checkout, "switch", "--quiet", update_runner.UPDATE_BRANCH)
    (repository / "AGENTS.md").write_text(rules.replace("Old project", "New project"))
    tip = commit(repository, "Advance the base")
    git(update_checkout, "rebase", tip)

    assert local_update_work(repository, tip)


def test_a_prepared_tip_proves_only_the_commit_the_updater_wrote(
    repository: Path,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    original = git(repository, "branch", "--show-current")
    branch = update_runner.UPDATE_BRANCH
    git(repository, "branch", branch, base)
    (repository / "prepared.txt").write_text("prepared release\n")
    prepared = commit(repository, "Prepare release")
    assert checkout_state.set_update_branch(repository, prepared, base)
    assert checkout_state.prepared_update_tip(repository, prepared)

    git(repository, "switch", "-q", branch)
    (repository / "hard-eng.debt.json").write_text("{}\n")
    git(repository, "add", "hard-eng.debt.json")
    git(
        repository,
        "commit",
        "--amend",
        "--no-edit",
        "--quiet",
        "--only",
        "--",
        "hard-eng.debt.json",
    )
    debt = git(repository, "rev-parse", "HEAD")
    assert checkout_state.prepared_update_tip(repository, debt)
    git(repository, "switch", "-q", original)

    (repository / "local.txt").write_text("project edit\n")
    amended = commit(repository, "Keep project work")
    git(
        repository,
        "update-ref",
        "-m",
        "rebased the update",
        update_runner.UPDATE_REF,
        amended,
        debt,
    )

    assert not checkout_state.prepared_update_tip(repository, amended)


def test_two_session_starts_together_run_one_update_and_print_no_failure(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    source, target, _ = release
    add_origin(target)
    select_release(source, monkeypatch)
    revision = update.latest_verified("x")
    assert isinstance(revision, str)
    install_hook(target, "post-commit", WRITER)
    script = tmp_path / "worker.py"
    script.write_text(
        WORKER.format(hooks=str(SOURCE / ".hooks"), revision=revision, me=str(script))
    )

    def command(*options: str) -> list[str]:
        return [sys.executable, str(script), "apply" if options else "supervise"]

    monkeypatch.setattr(update_runner, "update_command", command)
    other = tmp_path / "other"
    git(target, "worktree", "add", "-q", "--detach", str(other))
    roots = [target, other]
    gate = threading.Barrier(2)

    def start(root: Path) -> None:
        gate.wait()
        update_runner.start_update(root)

    threads = [threading.Thread(target=start, args=(root,)) for root in roots]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    deadline = time.monotonic() + 240
    while workers_running(script):
        assert time.monotonic() < deadline, "the update did not end"
        time.sleep(0.2)
    results = [update_runner.last_result(root) for root in roots]
    assert not any("failed" in result for result in results), results
    assert any("ready on hard-eng/update" in result for result in results)
    assert git(target, "rev-list", "--count", "origin/main..hard-eng/update") == "1"
    assert private_folders() == []
