"""Hard Eng's worktree launcher never leaves a tracked hooks folder dirty."""

import json
import subprocess
import sys
from pathlib import Path
from unittest.mock import Mock

import change_size
import ci_setup
import debt
import debt_change
import hook_chain
import hook_launchers
import pytest
import update
import update_runner
from conftest import add_origin, commit, copy_product_docs, git, init
from project_files import keeping
from test_debt_schedule import recorded
from test_hook_chain import husky_shims
from test_scaffold_replay import release_now
from test_update_runner import SRC_PROJECT, add_src_package
from test_updates import select_release

OWNER_HOOK = "#!/bin/sh\necho owner hook\n"
LAUNCHER = ".githooks/post-checkout"
KEPT_COPY = ".githooks/post-checkout.project"


def short_status(project: Path) -> str:
    return subprocess.check_output(
        ["git", "status", "--short", "--untracked-files=all"], cwd=project, text=True
    )


def installed_project(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    hooks: str,
) -> Path:
    """A project installed before the worktree launcher, whose own hooks folder is tracked."""
    select_release(release[0], monkeypatch)
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    monkeypatch.setattr(update_runner.signal, "signal", Mock())
    project = release[0].parent / "project"
    init(project)
    (project / "uv.lock").touch()
    (project / "pyproject.toml").write_text(SRC_PROJECT)
    add_src_package(project, "mylib")
    (project / ".gitignore").write_text(".env\n")
    if hooks == ".husky":
        husky_shims(project)
        (project / ".husky/pre-push").write_text("echo owner hook\n")
    else:
        (project / hooks).mkdir(parents=True)
        (project / hooks / "pre-push").write_text(OWNER_HOOK)
        (project / hooks / "pre-push").chmod(0o755)
        git(project, "config", "core.hooksPath", hooks)
    commit(project, "project hooks")
    subprocess.run(
        [sys.executable, str(release[0] / "setup.py"), str(project)],
        check=True,
        capture_output=True,
    )
    copy_product_docs(project)
    for name in hook_chain.WORKTREE_HOOKS:
        git(project, "rm", "-q", "--ignore-unmatch", f"{hooks}/{name}")
    commit(project, "installed before the worktree launcher")
    add_origin(project)
    return project


def tracked_hooks_project(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> Path:
    return installed_project(release, monkeypatch, ".githooks")


def husky_project(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> Path:
    return installed_project(release, monkeypatch, ".husky")


def launcher_left_by_a_rerun(project: Path) -> None:
    path = project / LAUNCHER
    path.write_text(hook_chain.WORKTREE_LAUNCHER)
    path.chmod(0o755)


def shell_gate_lists(project: Path, name: str) -> None:
    gates = project / "hard-eng.gates.json"
    config = json.loads(gates.read_text())
    shell = next(gate for gate in config["shared"] if gate.get("role") == "shell")
    shell["command"].append(name)
    gates.write_text(json.dumps(config, indent=2) + "\n")


def owner_post_checkout(project: Path) -> None:
    path = project / LAUNCHER
    path.write_text(OWNER_HOOK)
    path.chmod(0o755)
    shell_gate_lists(project, LAUNCHER)
    commit(project, "the project's own post-checkout hook")
    git(project, "push", "-q", "--no-verify", "origin", "main")


def a_linked_worktree_shares_the_env_file(project: Path) -> Path:
    (project / ".env").write_text("SECRET=local\n")
    linked = project.parent / "linked"
    git(project, "worktree", "add", "-q", "--detach", str(linked))
    assert (linked / ".env").resolve() == (project / ".env").resolve()
    return linked


def assert_clean_and_small(project: Path) -> None:
    assert short_status(project) == ""
    assert change_size.size_verdict(project) == (True, change_size.NO_CHANGE)


def test_a_setup_rerun_keeps_the_worktree_launcher_out_of_a_tracked_hooks_folder_status(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    update_runner.locked_update(project, repair=True)
    assert_clean_and_small(project)
    assert hook_chain.is_own(project, project / LAUNCHER)
    a_linked_worktree_shares_the_env_file(project)


def test_the_background_update_clears_a_worktree_launcher_that_a_rerun_left_untracked(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    launcher_left_by_a_rerun(project)
    assert update_runner.apply_update(project) == 0
    assert_clean_and_small(project)
    assert hook_chain.is_own(project, project / LAUNCHER)


def test_the_background_update_drops_a_launcher_entry_that_a_rerun_added_to_the_shell_gate(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    launcher_left_by_a_rerun(project)
    shell_gate_lists(project, LAUNCHER)
    assert update_runner.apply_update(project) == 0
    assert_clean_and_small(project)


def test_the_background_update_gives_back_the_projects_tracked_post_checkout_hook(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    owner_post_checkout(project)
    (project / KEPT_COPY).write_text(OWNER_HOOK)
    (project / KEPT_COPY).chmod(0o755)
    launcher_left_by_a_rerun(project)
    assert update_runner.apply_update(project) == 0
    assert_clean_and_small(project)
    assert (project / LAUNCHER).read_text() == OWNER_HOOK


def test_a_kept_copy_the_owner_changed_stays_as_it_is(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    owner_post_checkout(project)
    (project / KEPT_COPY).write_text(OWNER_HOOK + "echo edited\n")
    launcher_left_by_a_rerun(project)
    assert update_runner.apply_update(project) == 0
    assert short_status(project) == f" M {LAUNCHER}\n?? {KEPT_COPY}\n"


def test_a_setup_rerun_leaves_a_tracked_project_post_checkout_hook_alone(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    owner_post_checkout(project)
    update_runner.locked_update(project, repair=True)
    assert_clean_and_small(project)
    assert (project / LAUNCHER).read_text() == OWNER_HOOK


def test_the_background_update_keeps_its_launcher_in_a_hooks_folder_named_by_an_absolute_path_out_of_the_status(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    git(project, "config", "core.hooksPath", str(project / ".githooks"))
    assert update_runner.apply_update(project) == 0
    assert_clean_and_small(project)
    assert hook_chain.is_own(project, project / LAUNCHER)


def test_the_merged_update_and_the_pull_leave_the_default_branch_clean(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source = release[0]
    project = tracked_hooks_project(release, monkeypatch)
    launcher_left_by_a_rerun(project)
    reference = source / ".agents/skills/he/references/workflow.md"
    reference.write_text(reference.read_text() + "\nnewer release\n")
    select_release(source, monkeypatch)
    assert update_runner.apply_update(project) == 0
    branch = update_runner.UPDATE_BRANCH
    git(project, "push", "-q", "--no-verify", "origin", f"{branch}:main")
    git(project, "pull", "-q", "--ff-only", "origin", "main")
    assert_clean_and_small(project)


LISTS_LAUNCHERS = (
    "        and str(path.relative_to(root)) not in listed\n"
    "        and not is_own(root, path)\n"
)


def test_a_rerun_planned_by_a_release_that_lists_launchers_leaves_the_gates_file_alone(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    rules = release[0] / ".hooks/project_setup.py"
    text = rules.read_text()
    assert LISTS_LAUNCHERS in text
    rules.write_text(
        text.replace(LISTS_LAUNCHERS, LISTS_LAUNCHERS.partition("        and not")[0])
    )
    project = tracked_hooks_project(release, monkeypatch)
    update_runner.locked_update(project, repair=True)
    assert_clean_and_small(project)


def test_a_setup_rerun_keeps_the_husky_worktree_launcher_out_of_the_status(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = husky_project(release, monkeypatch)
    update_runner.locked_update(project, repair=True)
    assert_clean_and_small(project)
    linked = a_linked_worktree_shares_the_env_file(project)
    assert (linked / ".husky/_/pre-push").is_file()


def exclude_text(project: Path) -> str:
    exclude = project / ".git/info/exclude"
    return exclude.read_text() if exclude.is_file() else ""


@pytest.mark.parametrize("rerun", [False, True], ids=["background", "rerun"])
def test_a_task_worktree_inside_the_main_checkout_gets_no_launcher_and_no_exclude_line(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, rerun: bool
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    linked = project / ".claude/worktrees/task"
    git(project, "worktree", "add", "-q", "--detach", str(linked))
    before = exclude_text(project)
    if rerun:
        update_runner.locked_update(linked, repair=True)
    else:
        assert update_runner.apply_update(linked) == 0
    assert short_status(project) == ""
    assert short_status(linked) == ""
    assert exclude_text(project) == before


def test_an_ignored_hooks_folder_still_chains_the_projects_post_checkout_hook(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    with (project / ".git/info/exclude").open("a") as exclude:
        exclude.write("/.localhooks/\n")
    hooks = project / ".localhooks"
    hooks.mkdir()
    (hooks / "post-checkout").write_text(OWNER_HOOK)
    (hooks / "post-checkout").chmod(0o755)
    git(project, "config", "core.hooksPath", ".localhooks")
    update_runner.locked_update(project, repair=True)
    assert short_status(project) == ""
    assert hook_chain.is_own(project, hooks / "post-checkout")
    assert (hooks / "post-checkout.project").read_text() == OWNER_HOOK


def test_the_background_update_gives_back_a_husky_hook_with_its_committed_mode(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = husky_project(release, monkeypatch)
    hook = project / ".husky/post-checkout"
    hook.write_text("echo owner hook\n")
    hook.chmod(0o644)
    commit(project, "the project's own husky post-checkout hook")
    git(project, "push", "-q", "--no-verify", "origin", "main")
    copy = hook_chain.project_copy(hook)
    copy.write_text("echo owner hook\n")
    copy.chmod(0o644)
    hook.write_text(hook_chain.HUSKY_WORKTREE_LAUNCHER)
    hook.chmod(0o755)
    assert update_runner.apply_update(project) == 0
    assert_clean_and_small(project)


def test_a_launcher_waiting_for_the_install_commit_stays_in_the_status(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    git(project, "rm", "-q", "--cached", update.SOURCE_FILE)
    git(project, "commit", "-qm", "install not committed yet")
    launcher_left_by_a_rerun(project)
    assert update_runner.apply_update(project) == 0
    assert f"?? {LAUNCHER}\n" in short_status(project)


def test_an_owner_hook_that_replaces_the_hidden_launcher_shows_again(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    update_runner.locked_update(project, repair=True)
    assert short_status(project) == ""
    (project / LAUNCHER).write_text(OWNER_HOOK)
    assert update_runner.apply_update(project) == 0
    assert short_status(project) == f"?? {LAUNCHER}\n"


def test_a_session_in_a_task_worktree_clears_the_launcher_of_the_main_checkout(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    launcher_left_by_a_rerun(project)
    linked = project / ".claude/worktrees/task"
    git(project, "worktree", "add", "-q", "--detach", str(linked))
    assert update_runner.apply_update(linked) == 0
    assert_clean_and_small(project)
    assert short_status(linked) == ""


def test_a_gates_change_of_the_owner_beside_the_launcher_entry_stays(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    launcher_left_by_a_rerun(project)
    shell_gate_lists(project, LAUNCHER)
    gates = project / "hard-eng.gates.json"
    config = json.loads(gates.read_text())
    config["owner_note"] = "kept"
    gates.write_text(json.dumps(config, indent=2) + "\n")
    before = gates.read_bytes()
    assert update_runner.apply_update(project) == 0
    assert gates.read_bytes() == before
    assert short_status(project) == " M hard-eng.gates.json\n"


def test_a_tracked_hook_the_owner_changed_after_the_rerun_stays_as_it_is(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    owner_post_checkout(project)
    (project / KEPT_COPY).write_text(OWNER_HOOK)
    (project / LAUNCHER).write_text(OWNER_HOOK + "echo edited\n")
    assert update_runner.apply_update(project) == 0
    assert (project / LAUNCHER).read_text() == OWNER_HOOK + "echo edited\n"
    assert (project / KEPT_COPY).read_text() == OWNER_HOOK


def test_an_exclude_line_the_owner_wrote_stays_when_their_hook_replaces_the_launcher(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    with (project / ".git/info/exclude").open("a") as exclude:
        exclude.write(f"/{LAUNCHER}\n")
    (project / LAUNCHER).write_text(OWNER_HOOK)
    assert update_runner.apply_update(project) == 0
    assert f"/{LAUNCHER}\n" in exclude_text(project)


def test_a_committed_kept_copy_is_never_deleted_when_the_hook_is_given_back(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    owner_post_checkout(project)
    (project / KEPT_COPY).write_text(OWNER_HOOK)
    commit(project, "the project's own copy")
    launcher_left_by_a_rerun(project)
    assert update_runner.apply_update(project) == 0
    assert (project / KEPT_COPY).read_text() == OWNER_HOOK
    assert " D " not in short_status(project)


OWNER_MARKER = '#!/bin/sh\necho "$1" > owner.ran\n'
HUSKY_MARKER = 'echo "$1" > owner.ran\n'


def track_owner_hook(project: Path, hook: str, text: str, mode: int) -> Path:
    path = project / hook
    path.write_text(text)
    path.chmod(mode)
    commit(project, "the project's own post-checkout hook")
    git(project, "push", "-q", "--no-verify", "origin", "main")
    return path


def newer_release(source: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    reference = source / ".agents/skills/he/references/workflow.md"
    reference.write_text(reference.read_text() + "\nnewer release\n")
    select_release(source, monkeypatch)


def update_paths(project: Path) -> list[str]:
    branch = update_runner.UPDATE_BRANCH
    return git(project, "diff", "--name-only", "main", branch).splitlines()


def land_update(project: Path) -> None:
    branch = update_runner.UPDATE_BRANCH
    git(project, "push", "-q", "--no-verify", "origin", f"{branch}:main")
    git(project, "pull", "-q", "--ff-only", "origin", "main")


def a_new_worktree_runs_both_hooks(project: Path) -> None:
    linked = a_linked_worktree_shares_the_env_file(project)
    assert (linked / "owner.ran").is_file()


def settled(project: Path) -> tuple[str, str, str]:
    branch = update_runner.UPDATE_BRANCH
    return (
        git(project, "rev-parse", "HEAD"),
        git(project, "rev-parse", branch),
        short_status(project),
    )


@pytest.mark.parametrize(
    ("hooks", "hook", "launcher", "text"),
    [
        (".githooks", LAUNCHER, hook_chain.WORKTREE_LAUNCHER, OWNER_MARKER),
        (
            ".husky",
            ".husky/post-checkout",
            hook_chain.HUSKY_WORKTREE_LAUNCHER,
            HUSKY_MARKER,
        ),
    ],
    ids=["git-hooks", "husky"],
)
def test_the_update_commit_chains_a_tracked_project_post_checkout_hook(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    hooks: str,
    hook: str,
    launcher: str,
    text: str,
) -> None:
    project = installed_project(release, monkeypatch, hooks)
    track_owner_hook(project, hook, text, 0o755)
    newer_release(release[0], monkeypatch)
    assert update_runner.apply_update(project) == 0
    branch = update_runner.UPDATE_BRANCH
    assert {hook, f"{hook}.project"} <= set(update_paths(project))
    assert git(project, "show", f"{branch}:{hook}") == launcher.strip()
    assert git(project, "show", f"{branch}:{hook}.project") == text.strip()
    assert git(project, "ls-tree", branch, "--", f"{hook}.project").startswith("100755")
    land_update(project)
    assert short_status(project) == ""
    a_new_worktree_runs_both_hooks(project)
    before = settled(project)
    assert update_runner.apply_update(project) == 0
    assert settled(project) == before


def test_a_project_without_its_own_post_checkout_hook_gets_no_hook_in_the_update_commit(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    newer_release(release[0], monkeypatch)
    assert update_runner.apply_update(project) == 0
    assert update_paths(project)
    assert not [name for name in update_paths(project) if "post-checkout" in name]


def test_a_tracked_hook_that_is_already_the_launcher_stays_out_of_the_update_commit(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    track_owner_hook(project, LAUNCHER, hook_chain.WORKTREE_LAUNCHER, 0o755)
    newer_release(release[0], monkeypatch)
    assert update_runner.apply_update(project) == 0
    assert update_paths(project)
    assert not [name for name in update_paths(project) if "post-checkout" in name]


def test_a_kept_copy_that_matches_the_tracked_hook_gets_only_the_launcher(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    (project / KEPT_COPY).write_text(OWNER_MARKER)
    (project / KEPT_COPY).chmod(0o755)
    track_owner_hook(project, LAUNCHER, OWNER_MARKER, 0o755)
    newer_release(release[0], monkeypatch)
    assert update_runner.apply_update(project) == 0
    assert LAUNCHER in update_paths(project)
    assert KEPT_COPY not in update_paths(project)


def test_a_kept_copy_that_differs_from_the_tracked_hook_refuses_the_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    (project / KEPT_COPY).write_text(OWNER_HOOK)
    (project / KEPT_COPY).chmod(0o755)
    track_owner_hook(project, LAUNCHER, OWNER_MARKER, 0o755)
    newer_release(release[0], monkeypatch)
    with pytest.raises(ValueError, match="merge them into post-checkout.project"):
        update_runner.prepare_update(project)
    assert update_runner.update_branch_tip(project) == ""


def old_updater_release(source: Path) -> None:
    chain = source / ".hooks/hook_chain.py"
    text = chain.read_text()
    assert "def keep_copy_mode(" in text
    chain.write_text(text.replace("def keep_copy_mode(", "def keep_the_mode("))


def new_updater_release(source: Path) -> None:
    chain = source / ".hooks/hook_chain.py"
    chain.write_text(
        chain.read_text().replace("def keep_the_mode(", "def keep_copy_mode(")
    )


@pytest.mark.parametrize(
    ("hooks", "hook", "text", "chained"),
    [
        (".githooks", LAUNCHER, OWNER_MARKER, False),
        (".husky", ".husky/post-checkout", HUSKY_MARKER, True),
    ],
    ids=["git-hooks", "husky"],
)
def test_an_installed_updater_that_gives_a_new_copy_no_mode_chains_only_a_hook_that_needs_none(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    hooks: str,
    hook: str,
    text: str,
    chained: bool,
) -> None:
    old_updater_release(release[0])
    project = installed_project(release, monkeypatch, hooks)
    track_owner_hook(project, hook, text, 0o755)
    new_updater_release(release[0])
    newer_release(release[0], monkeypatch)
    assert update_runner.apply_update(project) == 0
    assert (hook in update_paths(project)) == chained
    assert (f"{hook}.project" in update_paths(project)) == chained


def test_an_untracked_kept_copy_of_the_owner_stops_the_update_that_would_replace_it(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    project = tracked_hooks_project(release, monkeypatch)
    track_owner_hook(project, LAUNCHER, OWNER_MARKER, 0o755)
    (project / KEPT_COPY).write_text(OWNER_HOOK)
    newer_release(release[0], monkeypatch)
    with pytest.raises(ValueError, match="replace local files that Git does not track"):
        update_runner.prepare_update(project)
    assert update_runner.update_branch_tip(project) == ""


def test_an_update_that_chains_a_tracked_worktree_hook_stays_update_only(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_scaffold_replay import release_now

    project = tracked_hooks_project(release, monkeypatch)
    owner_post_checkout(project)
    base = git(project, "rev-parse", "HEAD")
    release_now(release[0], monkeypatch, "a newer release")
    update.update(project)
    names = set(git(project, "diff", "--name-only", base).splitlines())
    assert {LAUNCHER, KEPT_COPY} <= names
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    assert change_size.update_only(project, base, names)
    assert update.check_scaffold_update(project, base)


OLD_L, NEW_L = hook_chain.OLD_WORKTREE_LAUNCHER, hook_chain.WORKTREE_LAUNCHER
PRE_L = hook_launchers.PYTHON_LAUNCHER
OTHER, FX = "other-hooks/post-checkout", "tests/fixtures/post-checkout"
FX_PRE = "tests/fixtures/pre-push"
VALID_CASES = {
    "githooks-old-launcher": (".githooks", OLD_L),
    "githooks-chained": (".githooks", OWNER_MARKER),
    "nested-dir": ("scripts/hooks", OLD_L),
    "husky": (".husky", HUSKY_MARKER),
}
TAMPER_CASES: dict[str, tuple[dict[str, str], dict[str, str]]] = {
    "untracked-dir": ({"fake/other.txt": "note\n"}, {"fake/post-checkout": NEW_L}),
    "unrelated-file": ({}, {"fake/other.txt": "extra\n"}),
    "multiple-dirs": ({LAUNCHER: OLD_L, OTHER: OLD_L}, {OTHER: NEW_L}),
    "tampered": ({LAUNCHER: OLD_L}, {LAUNCHER: NEW_L + "# tampered\n"}),
    "fixture-hook": ({FX: OLD_L, FX_PRE: PRE_L}, {FX: NEW_L}),
    "crlf": ({LAUNCHER: OLD_L}, {LAUNCHER: NEW_L.replace("\n", "\r\n")}),
}


def clone_ci_update(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    hooks: str,
    before: dict[str, str],
    after: dict[str, str] | None = None,
) -> tuple[Path, Path, str, set[str]]:
    project = installed_project(release, monkeypatch, hooks)
    for rel, text in before.items():
        (project / rel).parent.mkdir(parents=True, exist_ok=True)
        track_owner_hook(project, rel, text, 0o644 if rel == FX_PRE else 0o755)
    base = git(project, "rev-parse", "HEAD")
    release_now(release[0], monkeypatch, "a newer release")
    update.update(project)
    for rel, text in (after or {}).items():
        (project / rel).parent.mkdir(parents=True, exist_ok=True)
        (project / rel).write_text(text)
    recorded(project, 2, 2, 0)
    commit(project, "record first debt file")
    names = set(git(project, "diff", "--name-only", base).splitlines())
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    git(project, "clone", "--quiet", str(project), str(ci := project.parent / "ci"))
    return project, ci, base, names - {debt.DEBT_FILE}


@pytest.mark.parametrize("kind", VALID_CASES)
def test_a_fresh_clone_without_hooks_path_recognizes_a_tracked_worktree_hook_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, kind: str
) -> None:
    hooks, initial = VALID_CASES[kind]
    hook = f"{hooks}/post-checkout"
    one = {hook: initial}
    project, ci, base, names = clone_ci_update(release, monkeypatch, hooks, one)
    assert hook in names and debt_change.first_record_kind(project, base) == "sole"
    debt.require_shrink(project, base, full=False)
    cfg = ["git", "config", "core.hooksPath"]
    assert subprocess.run(cfg, cwd=ci, check=False).returncode
    assert hooks != ".husky" or not (ci / ".husky/_").exists()
    found = update.update_since(ci, base)
    assert found is not None
    sources = update.shared_sources(*found)
    with keeping("references", "listings"):
        ci_setup.setup_written(ci, base, {"hard-eng.gates.json"}, sources)
        assert debt_change.first_record_kind(
            ci, base
        ) == "sole" and change_size.update_only(ci, base, names)
        assert update.check_scaffold_update(ci, base)
        debt.require_shrink(ci, base, full=False)
        debt.require_shrink(ci, base, full=True)
    git(ci, "config", "core.hooksPath", str(ci.parent / "runner-hooks"))
    want = ".husky/_" if hooks == ".husky" else hooks
    assert debt_change.first_record_kind(ci, base) == "sole"
    assert hook_chain.tracked_hooks_path(ci, base, names | {"a/pre-push"}) == want
    if hooks != ".husky":
        (ci / hook).chmod(0o644)
        assert debt_change.first_record_kind(ci, base) != "sole"


@pytest.mark.parametrize("kind", TAMPER_CASES)
def test_a_fresh_clone_without_hooks_path_still_refuses_untracked_multiple_or_tampered_hooks(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, kind: str
) -> None:
    before, after = TAMPER_CASES[kind]
    _, ci, base, _ = clone_ci_update(release, monkeypatch, ".githooks", before, after)
    assert debt_change.first_record_kind(
        ci, base
    ) != "sole" and not update.check_scaffold_update(ci, base)
    for full in (False, True):
        with pytest.raises(ValueError, match="holds the Hard Eng update alone"):
            debt.require_shrink(ci, base, full=full)
