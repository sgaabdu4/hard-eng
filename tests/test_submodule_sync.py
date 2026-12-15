"""A branch change, a merge or a rebase that moves a submodule pointer syncs a clean submodule checkout, and leaves any other checkout alone."""

import shutil
import subprocess
from pathlib import Path

import hook_chain
import pytest
import submodules
import update_checkout
import update_pr
from conftest import SOURCE, commit, git, init

HOOKS = ("post-checkout", "post-merge", "post-rewrite")
MARK = "ran-sync"


def allow_file_protocol(monkeypatch: pytest.MonkeyPatch) -> None:
    for name, value in (
        ("GIT_CONFIG_COUNT", "1"),
        ("GIT_CONFIG_KEY_0", "protocol.file.allow"),
        ("GIT_CONFIG_VALUE_0", "always"),
    ):
        monkeypatch.setenv(name, value)


def install_hooks(project: Path) -> None:
    (project / ".hooks").mkdir()
    with (project / ".git/info/exclude").open("a") as exclude:
        exclude.write(".hooks/\n")
    for module in ("submodules.py", "process_group.py", "project_files.py"):
        shutil.copy(SOURCE / ".hooks" / module, project / ".hooks" / module)
    for name in HOOKS:
        hook = project / ".git/hooks" / name
        hook.write_text(hook_chain.WORKTREE_LAUNCHER)
        hook.chmod(0o755)


def two_pointers(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, *, recursive: bool = False
) -> tuple[Path, str, str]:
    """A project whose branch `main` pins the first commit of its submodule and whose branch `moved` pins the second."""
    allow_file_protocol(monkeypatch)
    library = tmp_path / "library"
    init(library)
    second_inner = ""
    if recursive:
        inner = tmp_path / "inner"
        init(inner)
        (inner / "first.txt").write_text("first")
        first_inner = commit(inner, "Initialize the inner submodule")
        (inner / "added.txt").write_text("new inner file")
        second_inner = commit(inner, "Advance the inner submodule")
        git(library, "submodule", "add", "-q", str(inner), "inner")
        git(library / "inner", "switch", "-q", "--detach", first_inner)
    (library / "a.txt").write_text("one")
    first = commit(library, "one")
    if second_inner:
        git(library / "inner", "switch", "-q", "--detach", second_inner)
    (library / "a.txt").write_text("two")
    (library / "added.txt").write_text("tracked in second")
    second = commit(library, "two")
    git(library, "checkout", "-q", first)
    project = tmp_path / "project"
    init(project)
    git(project, "branch", "-M", "main")
    git(project, "submodule", "add", "-q", library.as_uri(), "component")
    git(project, "-C", "component", "checkout", "-q", first)
    commit(project, "pin the first commit")
    git(project, "checkout", "-qb", "moved")
    git(project, "-C", "component", "checkout", "-q", second)
    commit(project, "pin the second commit")
    git(project, "checkout", "-q", "main")
    git(project, "submodule", "update", "-q")
    install_hooks(project)
    return project, first, second


def sub_head(project: Path) -> str:
    return git(project / "component", "rev-parse", "HEAD")


def run(project: Path, *arguments: str) -> str:
    done = subprocess.run(
        ["git", *arguments],
        cwd=project,
        capture_output=True,
        text=True,
        check=True,
    )
    return done.stdout + done.stderr


def move(project: Path, how: str) -> str:
    if how == "switch":
        return run(project, "switch", "-q", "moved")
    if how == "merge":
        return run(project, "merge", "--ff-only", "-q", "moved")
    if how == "rebase with nothing to replay":
        return run(project, "rebase", "-q", "moved")
    git(project, "checkout", "-qb", "topic")
    (project / "topic.txt").write_text("topic")
    commit(project, "topic")
    return run(project, "rebase", "-q", "moved")


MOVES = ["switch", "merge", "rebase", "rebase with nothing to replay"]


@pytest.mark.parametrize("how", MOVES)
def test_a_moved_pointer_syncs_a_clean_submodule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, how: str
) -> None:
    project, first, second = two_pointers(tmp_path, monkeypatch)
    assert sub_head(project) == first
    shown = move(project, how)
    assert sub_head(project) == second
    assert not git(project, "status", "--porcelain")
    assert "component" not in shown


@pytest.mark.parametrize("place", ["checkout", "linked worktree"])
def test_a_rebase_of_a_branch_that_moved_the_pointer_keeps_its_recorded_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, place: str
) -> None:
    project, _, second = two_pointers(tmp_path, monkeypatch)
    (project / "note.txt").write_text("main moves on")
    commit(project, "main moves on")
    if place == "checkout":
        tree = project
        run(tree, "switch", "-q", "moved")
    else:
        tree = tmp_path / "linked"
        git(project, "worktree", "add", "-q", str(tree), "moved")
        shutil.copytree(project / ".hooks", tree / ".hooks")
        git(tree, "submodule", "update", "-q", "--init")
    assert sub_head(tree) == second
    shown = run(tree, "rebase", "-q", "main")
    assert sub_head(tree) == second
    assert not git(tree, "status", "--porcelain")
    assert "component" not in shown


@pytest.mark.parametrize("how", MOVES)
def test_a_submodule_with_a_local_edit_is_left_alone_with_one_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, how: str
) -> None:
    project, first, _ = two_pointers(tmp_path, monkeypatch)
    (project / "component/a.txt").write_text("my edit")
    shown = move(project, how)
    assert sub_head(project) == first
    assert (project / "component/a.txt").read_text() == "my edit"
    notices = [line for line in shown.splitlines() if "component" in line]
    assert len(notices) == 1
    assert "Hard Eng" in notices[0]


def test_a_submodule_with_a_commit_the_old_pointer_lacked_is_left_alone(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, _, _ = two_pointers(tmp_path, monkeypatch)
    (project / "component/b.txt").write_text("mine")
    git(project / "component", "add", "b.txt")
    git(
        project / "component",
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "-qm",
        "my own commit",
    )
    mine = sub_head(project)
    shown = run(project, "switch", "-q", "moved")
    assert sub_head(project) == mine
    assert len([line for line in shown.splitlines() if "component" in line]) == 1


@pytest.mark.parametrize(
    ("name", "dangling"),
    [("added.txt", False), ("ADDED.txt", False), ("ADDED.txt", True)],
)
def test_a_moved_submodule_keeps_an_ignored_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str, dangling: bool
) -> None:
    project, first, _ = two_pointers(tmp_path, monkeypatch)
    nested = project / "component"
    excludes = Path(
        git(nested, "rev-parse", "--path-format=absolute", "--git-path", "info/exclude")
    )
    with excludes.open("a") as handle:
        handle.write(f"\n{name}\n")
    local = nested / name
    if dangling:
        local.symlink_to("missing-target")
    else:
        local.write_text("keep the local file")

    incoming = nested / "added.txt"
    if incoming.exists() or incoming.is_symlink():
        with pytest.raises(
            update_checkout.UpdateWorktreeBlocked, match="(?i)added.txt"
        ):
            update_checkout.refuse_ignored_submodule_collision(project, "main", "moved")
    else:
        update_checkout.refuse_ignored_submodule_collision(project, "main", "moved")

    assert sub_head(project) == first
    if dangling:
        assert local.readlink() == Path("missing-target")
    else:
        assert local.read_text() == "keep the local file"


def linked_submodule_checkout(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, state: str
) -> tuple[Path, Path, str, str, str]:
    project, _, second = two_pointers(
        tmp_path, monkeypatch, recursive=state.startswith("nested")
    )
    tree = tmp_path / "update"
    git(project, "worktree", "add", "-q", "-b", "hard-eng/update", str(tree))
    shutil.copytree(project / ".hooks", tree / ".hooks")
    depth = ("--depth=1",) if state.startswith("nested-shallow") else ()
    git(tree, "submodule", "update", "-q", "--init", "--recursive", *depth)
    start = git(tree, "rev-parse", "HEAD")
    candidate = git(project, "rev-parse", "moved")
    return project, tree, start, candidate, second


@pytest.mark.parametrize(
    "state",
    [
        "clean",
        "nested",
        "nested-shallow",
        "nested-shallow-recurse",
        "nested-shallow-root-cache",
        "nested-shallow-inner-cache",
        "recursive-switch",
        "merge-mode",
        "no-launcher",
    ],
)
def test_a_clean_update_checkout_syncs_a_moved_submodule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, state: str
) -> None:
    project, tree, start, candidate, second = linked_submodule_checkout(
        tmp_path, monkeypatch, state
    )
    nested = tree / "component"
    if state in {"recursive-switch", "nested-shallow-recurse"}:
        git(project, "config", "submodule.recurse", "true")
    if state.startswith("nested-shallow"):
        with pytest.raises(subprocess.CalledProcessError):
            git(nested, "cat-file", "-e", f"{second}^{{commit}}")
    cache = None
    if state.endswith("-cache"):
        checkout = nested / "inner" if state.endswith("inner-cache") else nested
        excludes = (
            Path(git(checkout, "rev-parse", "--absolute-git-dir")) / "info/exclude"
        )
        excludes.parent.mkdir(exist_ok=True)
        excludes.write_text("cache.txt\n")
        cache = checkout / "cache.txt"
        cache.write_text("keep the local file")
    initial = sub_head(tree)
    if state == "merge-mode":
        git(nested, "switch", "-q", "-c", "preserved-pin")
        git(tree, "config", "submodule.component.update", "merge")
    if state == "no-launcher":
        (tree / ".githooks").mkdir()
        git(tree, "config", "core.hooksPath", ".githooks")
    assert update_checkout.land_prepared_update(project, tree, candidate, start)
    assert sub_head(tree) == second
    assert git(tree, "status", "--porcelain") == ""
    if cache is not None:
        assert cache.read_text() == "keep the local file"
    if state == "merge-mode":
        assert git(nested, "rev-parse", "preserved-pin") == initial


def test_a_failed_submodule_fetch_names_the_git_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, candidate, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, "nested-shallow"
    )
    git(
        tree / "component",
        "remote",
        "set-url",
        "origin",
        str(tmp_path / "missing-remote"),
    )
    with pytest.raises(update_checkout.UpdateWorktreeBlocked, match="missing-remote"):
        update_checkout.land_prepared_update(project, tree, candidate, start)
    assert git(tree, "branch", "--show-current") == "hard-eng/update"
    assert git(tree, "rev-parse", "HEAD") == start


def test_a_stale_fetch_refspec_does_not_block_an_advertised_pin(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, candidate, pin = linked_submodule_checkout(
        tmp_path, monkeypatch, "nested-shallow"
    )
    upstream = tmp_path / "library"
    git(upstream, "branch", "replacement", pin)
    checkout = tree / "component"
    git(
        checkout,
        "config",
        "--replace-all",
        "remote.origin.fetch",
        "+refs/heads/retired:refs/remotes/origin/retired",
    )

    assert update_checkout.land_prepared_update(project, tree, candidate, start)
    assert sub_head(tree) == pin


def test_placement_reads_each_level_of_changed_pins_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, candidate, pin = linked_submodule_checkout(
        tmp_path, monkeypatch, "nested"
    )
    walked = []
    read = submodules.moved_pointers

    def record(
        checkout: Path, old: str, new: str, *, include_ignored: bool = False
    ) -> list[submodules.MovedPin]:
        walked.append(checkout)
        return read(checkout, old, new, include_ignored=include_ignored)

    monkeypatch.setattr(submodules, "moved_pointers", record)
    assert update_checkout.land_prepared_update(project, tree, candidate, start)
    assert sub_head(tree) == pin
    assert git(tree, "status", "--porcelain") == ""
    assert walked == [tree, tree / "component"]


def test_a_new_submodule_url_is_named_when_the_old_remote_lacks_the_pin(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, _, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, "clean"
    )
    new_remote = tmp_path / "new library"
    init(new_remote)
    (new_remote / "new.txt").write_text("Available only from the new remote\n")
    pin = commit(new_remote, "Commit on the new remote")
    git(
        project,
        "config",
        "-f",
        ".gitmodules",
        "submodule.component.url",
        new_remote.as_uri(),
    )
    git(project, "add", ".gitmodules")
    git(project, "update-index", "--cacheinfo", f"160000,{pin},component")
    git(project, "commit", "-qm", "Use the new submodule remote")
    candidate = git(project, "rev-parse", "HEAD")

    with pytest.raises(
        update_checkout.UpdateWorktreeBlocked, match="remote set-url"
    ) as refused:
        update_checkout.land_prepared_update(project, tree, candidate, start)

    assert new_remote.as_uri() in str(refused.value)
    assert git(tree, "rev-parse", "HEAD") == start
    recovery = str(refused.value).split("`")[1]
    subprocess.run(["bash", "-c", recovery], capture_output=True, check=True)
    assert update_checkout.land_prepared_update(project, tree, candidate, start)
    assert sub_head(tree) == pin


def test_the_checkout_hook_reads_the_new_submodule_pin(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, candidate, second = linked_submodule_checkout(
        tmp_path, monkeypatch, "clean"
    )
    hook = project / ".git/hooks/post-checkout"
    hook.write_text(
        "#!/bin/sh\ngit submodule update --init || exit\ntest -f component/added.txt\n"
    )

    assert update_checkout.land_prepared_update(project, tree, candidate, start)
    assert sub_head(tree) == second


def test_hook_failure_restores_the_submodule_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, candidate, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, "clean"
    )
    nested = tree / "component"
    original = sub_head(tree)
    git(nested, "switch", "-qc", "saved-branch")
    hook = project / ".git/hooks/post-checkout"
    hook.write_text("#!/bin/sh\necho 'checkout hook failed' >&2\nexit 1\n")

    with pytest.raises(
        update_checkout.UpdateWorktreeBlocked, match="checkout hook failed"
    ):
        update_checkout.land_prepared_update(project, tree, candidate, start)

    assert git(tree, "rev-parse", "HEAD") == start
    assert sub_head(tree) == original
    assert git(nested, "branch", "--show-current") == "saved-branch"


def test_a_managed_update_runs_the_project_hook_once_on_the_update_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, candidate, second = linked_submodule_checkout(
        tmp_path, monkeypatch, "clean"
    )
    project_runs = tmp_path / "project-hook"
    hook = project / ".git/hooks/post-checkout.project"
    hook.write_text(
        "#!/bin/sh\n"
        'test "$(git branch --show-current)" = hard-eng/update || exit 1\n'
        f"printf '%s\\n' \"$@\" >> '{project_runs}'\n"
    )
    hook.chmod(0o755)
    assert update_checkout.land_prepared_update(project, tree, candidate, start)
    assert sub_head(tree) == second
    assert project_runs.read_text().splitlines() == [start, candidate, "1"]
    assert git(tree, "status", "--porcelain") == ""


@pytest.mark.parametrize("failed", [False, True], ids=["success", "failed-hook"])
def test_the_checkout_hook_can_initialize_a_new_submodule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, failed: bool
) -> None:
    project, tree, start, _, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, "clean"
    )
    git(project, "submodule", "add", "-q", (tmp_path / "library").as_uri(), "new")
    candidate = commit(project, "Add a new submodule")
    expected = git(project / "new", "rev-parse", "HEAD")
    hook = project / ".git/hooks/post-checkout"
    broken = 'if test -e new/.git; then echo "setup step failed" >&2; exit 1; fi\n'
    hook.write_text(
        "#!/bin/sh\ngit submodule update --init || exit\n" + (broken if failed else "")
    )
    new = tree / "new"
    if not failed:
        assert update_checkout.land_prepared_update(project, tree, candidate, start)
        assert (new / ".git").is_file()
        assert git(new, "rev-parse", "HEAD") == expected
        return
    with pytest.raises(
        update_checkout.UpdateWorktreeBlocked, match="setup step failed"
    ) as refused:
        update_checkout.land_prepared_update(project, tree, candidate, start)

    assert (new / ".git").is_file()
    saved = tmp_path / "saved new"
    new.rename(saved)
    step = str(refused.value).split("`")[-2]
    assert (
        "switch --no-overwrite-ignore --no-recurse-submodules hard-eng/update" in step
    )
    subprocess.run(["bash", "-c", step], capture_output=True, check=True)
    assert git(tree, "branch", "--show-current") == "hard-eng/update"
    assert git(tree, "status", "--porcelain") == ""
    assert (saved / "a.txt").is_file()


def test_a_failed_fetch_keeps_earlier_submodules_on_their_branches(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, _, pin = two_pointers(tmp_path, monkeypatch)
    library = (tmp_path / "library").as_uri()
    git(project, "submodule", "add", "-q", library, "second")
    start = commit(project, "Add another submodule")
    tree = tmp_path / "update"
    git(project, "worktree", "add", "-qb", "hard-eng/update", str(tree))
    git(tree, "submodule", "update", "-q", "--init", "--depth=1")
    git(tree / "component", "switch", "-qc", "keep-pin")
    git(
        tree / "second", "remote", "set-url", "origin", str(tmp_path / "missing-remote")
    )
    for path in ("component", "second"):
        git(project, "update-index", "--cacheinfo", f"160000,{pin},{path}")
    git(project, "commit", "-qm", "Advance both pointers")
    candidate = git(project, "rev-parse", "HEAD")

    with pytest.raises(update_checkout.UpdateWorktreeBlocked, match="missing-remote"):
        update_checkout.land_prepared_update(project, tree, candidate, start)
    assert git(tree / "component", "branch", "--show-current") == "keep-pin"
    assert git(tree, "rev-parse", "HEAD") == start


def test_fetching_a_missing_pin_keeps_a_full_submodule_full(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, _, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, "clean"
    )
    upstream = tmp_path / "library"
    (upstream / "next.txt").write_text("Next release\n")
    pin = commit(upstream, "Add the next file")
    git(project, "update-index", "--cacheinfo", f"160000,{pin},component")
    git(project, "commit", "-qm", "Advance the submodule pin")
    candidate = git(project, "rev-parse", "HEAD")
    nested = tree / "component"
    with pytest.raises(subprocess.CalledProcessError):
        git(nested, "cat-file", "-e", f"{pin}^{{commit}}")

    assert update_checkout.land_prepared_update(project, tree, candidate, start)
    assert git(nested, "rev-parse", "--is-shallow-repository") == "false"
    assert sub_head(tree) == pin


def test_a_full_submodule_fetch_can_reach_a_pin_through_a_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, _, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, "clean"
    )
    upstream = tmp_path / "library"
    git(upstream, "switch", "-qc", "release")
    (upstream / "older.txt").write_text("Pinned file\n")
    pin = commit(upstream, "Publish the pinned commit")
    (upstream / "newer.txt").write_text("Newer file\n")
    commit(upstream, "Advance the advertised branch")
    git(project, "update-index", "--cacheinfo", f"160000,{pin},component")
    git(project, "commit", "-qm", "Use the older commit")
    candidate = git(project, "rev-parse", "HEAD")
    real_git = submodules.run_update_git

    def fetch_branch_only(
        tree: Path, args: list[str], action: str, *, env: dict[str, str] | None = None
    ) -> str | None:
        if args[0] == "fetch" and args[-1] == pin:
            return "The server fetches advertised refs only"
        return real_git(tree, args, action, env=env)

    monkeypatch.setattr(submodules, "run_update_git", fetch_branch_only)
    assert update_checkout.land_prepared_update(project, tree, candidate, start)
    assert sub_head(tree) == pin


def test_missing_pin_fetches_do_not_reset_submodule_depth(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _, tree, _, _, pin = linked_submodule_checkout(
        tmp_path, monkeypatch, "nested-shallow"
    )
    nested = tree / "component"
    assert git(nested, "rev-parse", "--is-shallow-repository") == "true"
    real_git = submodules.run_update_git

    def preserve_depth(checkout: Path, args: list[str], action: str) -> str | None:
        assert not any(word.startswith("--depth") for word in args)
        return real_git(checkout, args, action)

    monkeypatch.setattr(submodules, "run_update_git", preserve_depth)
    update_checkout.fetch_submodule_pin(nested, pin)
    assert git(nested, "cat-file", "-t", pin) == "commit"


def test_update_debt_recording_honors_submodule_status_settings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, _, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, "clean"
    )
    local = tree / "component/cache.txt"
    local.write_text("keep local data")
    git(tree, "config", "submodule.component.ignore", "untracked")

    def scan(checkout: Path, _branch: str) -> bool:
        (checkout / "hard-eng.debt.json").write_text("{}\n")
        return True

    monkeypatch.setattr(update_pr, "scan_update", scan)
    assert update_pr.record_waiting(project, "old debt", stale=True)
    assert not update_pr.unfinished_update(project, start)
    assert local.read_text() == "keep local data"


@pytest.mark.parametrize(
    "state", ["nested-shallow-none", "update-none", "worktree-none"]
)
def test_submodule_update_policy_refusal_keeps_the_branch_attached(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, state: str
) -> None:
    project, tree, start, candidate, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, state
    )
    nested = tree / "component"
    inner = nested / "inner"
    initial = ""
    if state == "nested-shallow-none":
        initial = git(inner, "rev-parse", "HEAD")
        git(nested, "config", "submodule.inner.update", "none")
    elif state == "worktree-none":
        git(project, "config", "extensions.worktreeConfig", "true")
        git(tree, "config", "--worktree", "submodule.component.update", "none")
    else:
        git(project, "config", "submodule.component.update", "none")
    with pytest.raises(
        update_checkout.UpdateWorktreeBlocked, match="update policy"
    ) as refused:
        update_checkout.land_prepared_update(project, tree, candidate, start)
    assert git(tree, "branch", "--show-current") == "hard-eng/update"
    assert git(tree, "rev-parse", "HEAD") == start
    if initial:
        assert git(inner, "rev-parse", "HEAD") == initial
    step = str(refused.value).split("`")[1]
    subprocess.run(["bash", "-c", step], capture_output=True, check=True)
    assert update_checkout.land_prepared_update(project, tree, candidate, start)


@pytest.mark.parametrize("state", ["added", "dirty", "moved", "staged"])
def test_recovering_a_dirty_update_submodule_preserves_the_work(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, state: str
) -> None:
    project, tree, start, candidate, second = linked_submodule_checkout(
        tmp_path, monkeypatch, state
    )
    nested = tree / "component"
    if state == "added":
        git(tree, "submodule", "add", "-q", (tmp_path / "library").as_uri(), "added")
        assert "switch -c" in str(update_checkout.save_worktree_edits(tree))
        assert not update_checkout.land_prepared_update(project, tree, candidate, start)
        assert (tree / "added/.git").exists()
        git(tree, "switch", "-q", "-c", "preserve-submodule")
        assert update_checkout.land_prepared_update(project, None, candidate, start)
        assert (tree / "added/.git").exists()
        assert "added" in git(tree, "diff", "--cached", "--name-only")
        return
    if state == "dirty":
        git(project, "config", "submodule.component.ignore", "all")
        (nested / "mine.txt").write_text("My edits\n")
        assert str(nested) in str(update_checkout.save_worktree_edits(tree))
        assert update_checkout.update_worktree_dirty(tree)
        assert not update_checkout.land_prepared_update(project, tree, candidate, start)
        assert (nested / "mine.txt").read_text() == "My edits\n"
        git(nested, "stash", "push", "--include-untracked")
        assert "mine.txt" in git(
            nested, "stash", "show", "--include-untracked", "--name-only"
        )
        assert update_checkout.land_prepared_update(project, tree, candidate, start)
        return
    if state in {"moved", "staged"}:
        git(nested, "switch", "--quiet", "--detach", second)
        if state == "staged":
            git(project, "config", "submodule.component.ignore", "all")
            git(tree, "add", "component")
            assert "switch -c" in str(update_checkout.save_worktree_edits(tree))
            git(tree, "switch", "-q", "-c", "preserve-staged-pin")
            assert update_checkout.land_prepared_update(project, None, candidate, start)
            assert git(tree, "rev-parse", ":component") == second
            assert sub_head(tree) == second
            return
        assert f"Save the commit in {nested}" in str(
            update_checkout.save_worktree_edits(tree)
        )
        assert not update_checkout.land_prepared_update(project, tree, candidate, start)
        assert sub_head(tree) == second
        git(nested, "branch", "preserve-pin", "HEAD")
        git(tree, "submodule", "update", "--checkout", "--", "component")
        assert update_checkout.land_prepared_update(project, tree, candidate, start)
        assert git(nested, "rev-parse", "preserve-pin") == second
        return


def test_removing_a_submodule_preserves_its_checkout_before_advancing_the_ref(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, tree, start, _, _ = linked_submodule_checkout(
        tmp_path, monkeypatch, "clean"
    )
    git(project, "update-index", "--force-remove", "component")
    git(project, "commit", "-qm", "Remove the submodule")
    candidate = git(project, "rev-parse", "HEAD")

    nested = tree / "component"
    ignore = Path(git(nested, "rev-parse", "--absolute-git-dir")) / "info/exclude"
    ignore.parent.mkdir(exist_ok=True)
    ignore.write_text("cache.txt\n")
    cache = nested / "cache.txt"
    cache.write_text("local data")

    with pytest.raises(update_checkout.UpdateWorktreeBlocked, match="switch -c"):
        update_checkout.land_prepared_update(project, tree, candidate, start)
    assert git(tree, "rev-parse", "HEAD") == start
    assert git(tree, "branch", "--show-current") == "hard-eng/update"
    git(tree, "switch", "-qc", "keep-submodule")
    assert update_checkout.land_prepared_update(project, None, candidate, start)
    assert (nested / "a.txt").read_text() == "one"
    assert cache.read_text() == "local data"


def test_no_pointer_change_starts_no_submodule_work(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    project, _, _ = two_pointers(tmp_path, monkeypatch)
    (project / ".hooks/submodules.py").write_text(
        f"from pathlib import Path\nPath({str(project / MARK)!r}).write_text('x')\n"
    )
    git(project, "checkout", "-qb", "same")
    (project / "note.txt").write_text("a note")
    commit(project, "no pointer change")
    run(project, "switch", "-q", "main")
    run(project, "switch", "-q", "same")
    assert not (project / MARK).exists()
    run(project, "switch", "-q", "moved")
    assert (project / MARK).exists()
