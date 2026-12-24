"""A project's own pre-push hook is kept and runs before Hard Eng's."""

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import agent_hooks
import hook_chain
import hook_launchers
import pytest
import update
from conftest import SOURCE, commit, git, init
from shipping import ShippingPolicy
from test_basic_mode import go_project

PROJECT_HOOK = '#!/bin/sh\necho "$@" > project.args\ncat > project.stdin\nexit $(cat project.exit)\n'
STUB = (
    "import sys\n"
    "open('stub.args', 'w').write(' '.join(sys.argv[1:]))\n"
    "open('stub.stdin', 'w').write(sys.stdin.read())\n"
    "sys.exit(5)\n"
)


def install_over(
    installer: ModuleType, repository: Path, shipping_policy: ShippingPolicy, hook: str
) -> Path:
    go_project(repository)
    path = repository / ".git/hooks/pre-push"
    path.write_text(hook)
    path.chmod(0o755)
    config = installer.gate_config(repository)
    config["shipping"] = shipping_policy
    (repository / "hard-eng.gates.json").write_text(json.dumps(config))
    installer.install(repository)
    return path


def push(repository: Path, exit_code: int) -> subprocess.CompletedProcess[str]:
    (repository / "project.exit").write_text(f"{exit_code}\n")
    (repository / ".hooks/hard-eng.py").write_text(STUB)
    return subprocess.run(
        [str(repository / ".git/hooks/pre-push"), "origin", "https://example.test/r"],
        cwd=repository,
        input="refs/heads/a 1 refs/heads/a 0\n",
        capture_output=True,
        text=True,
        check=False,
    )


def test_setup_keeps_a_project_pre_push_hook_and_runs_it_first(
    installer: ModuleType,
    repository: Path,
    shipping_policy: ShippingPolicy,
    capsys: pytest.CaptureFixture[str],
) -> None:
    hook = install_over(installer, repository, shipping_policy, PROJECT_HOOK)
    assert hook_chain.KEPT in capsys.readouterr().out.splitlines()
    kept = hook_chain.project_copy(hook)
    assert kept.read_text() == PROJECT_HOOK
    assert kept.stat().st_mode & 0o111
    assert hook.read_text() == hook_launchers.CHAINED_LAUNCHER
    installer.install(repository)
    assert kept.read_text() == PROJECT_HOOK
    assert hook.read_text() == hook_launchers.CHAINED_LAUNCHER
    assert hook_chain.KEPT not in capsys.readouterr().out
    failed = push(repository, 3)
    assert failed.returncode == 3
    assert not (repository / "stub.args").exists()
    assert (
        repository / "project.args"
    ).read_text() == "origin https://example.test/r\n"
    passed = push(repository, 0)
    assert passed.returncode == 5
    assert (repository / "stub.args").read_text() == "pre-push"
    assert (repository / "stub.stdin").read_text() == "refs/heads/a 1 refs/heads/a 0\n"
    assert (
        repository / "project.stdin"
    ).read_text() == "refs/heads/a 1 refs/heads/a 0\n"


def linked_hook(
    installer: ModuleType, repository: Path, shipping_policy: ShippingPolicy
) -> tuple[Path, Path]:
    go_project(repository)
    real = repository / "tools/pre-push.sh"
    real.parent.mkdir()
    real.write_text(PROJECT_HOOK)
    real.chmod(0o755)
    path = repository / ".git/hooks/pre-push"
    path.symlink_to("../../tools/pre-push.sh")
    config = installer.gate_config(repository)
    config["shipping"] = shipping_policy
    (repository / "hard-eng.gates.json").write_text(json.dumps(config))
    installer.install(repository)
    return real, path


def test_a_linked_project_hook_stays_chained_while_its_target_is_missing(
    installer: ModuleType, repository: Path, shipping_policy: ShippingPolicy
) -> None:
    real, _ = linked_hook(installer, repository, shipping_policy)
    real.unlink()
    assert installer.prepare_hook(repository)[1] == hook_launchers.CHAINED_LAUNCHER


def test_a_linked_project_hook_stays_a_link(
    installer: ModuleType, repository: Path, shipping_policy: ShippingPolicy
) -> None:
    real, path = linked_hook(installer, repository, shipping_policy)
    kept = hook_chain.project_copy(path)
    assert kept.is_symlink()
    assert real.read_text() == PROJECT_HOOK
    real.write_text("#!/bin/sh\necho edited > edited.flag\n")
    subprocess.run(
        [str(kept), "origin", "https://example.test/r"],
        cwd=repository,
        input="",
        text=True,
        check=True,
    )
    assert (repository / "edited.flag").exists()


def test_a_relinked_project_hook_replaces_the_frozen_copy(
    installer: ModuleType, repository: Path, shipping_policy: ShippingPolicy
) -> None:
    hook = install_over(installer, repository, shipping_policy, PROJECT_HOOK)
    kept = hook_chain.project_copy(hook)
    assert not kept.is_symlink()
    real = repository / "tools/pre-push.sh"
    real.parent.mkdir()
    real.write_text(PROJECT_HOOK)
    real.chmod(0o755)
    hook.unlink()
    hook.symlink_to("../../tools/pre-push.sh")
    installer.install(repository)
    assert kept.is_symlink() and real.read_text() == PROJECT_HOOK
    assert hook.read_text() == hook_launchers.CHAINED_LAUNCHER


def test_setup_chains_a_husky_projects_own_pre_push_script(
    installer: ModuleType,
    repository: Path,
    shipping_policy: ShippingPolicy,
    capsys: pytest.CaptureFixture[str],
) -> None:
    go_project(repository)
    shim = repository / ".husky/_/pre-push"
    shim.parent.mkdir(parents=True)
    shim.write_text('#!/usr/bin/env sh\n. "$(dirname "$0")/h"')
    (shim.parent / "h").write_text(
        'n=$(basename "$0")\ns=$(dirname "$(dirname "$0")")/$n\nsh -e "$s" "$@"\n'
    )
    script = repository / ".husky/pre-push"
    script.write_text(PROJECT_HOOK.removeprefix("#!/bin/sh\n"))
    original = script.read_bytes()
    git(repository, "config", "core.hooksPath", ".husky/_")
    config = installer.gate_config(repository)
    config["shipping"] = shipping_policy
    (repository / "hard-eng.gates.json").write_text(json.dumps(config))
    installer.install(repository)
    assert hook_chain.KEPT in capsys.readouterr().out.splitlines()
    kept = repository / ".husky/pre-push.project"
    assert kept.read_bytes() == original
    assert script.read_text() == hook_launchers.HUSKY_CHAINED_LAUNCHER
    installer.install(repository)
    assert kept.read_bytes() == original
    assert script.read_text() == hook_launchers.HUSKY_CHAINED_LAUNCHER
    (repository / ".hooks/hard-eng.py").write_text(STUB)
    arguments = ["sh", str(shim), "origin", "https://example.test/r"]
    for code, expected, ran in ((3, 3, False), (0, 5, True)):
        (repository / "project.exit").write_text(f"{code}\n")
        (repository / "stub.args").unlink(missing_ok=True)
        result = subprocess.run(
            arguments,
            cwd=repository,
            input="refs/heads/a 1 refs/heads/a 0\n",
            capture_output=True,
            text=True,
            check=False,
        )
        assert result.returncode == expected
        assert (repository / "stub.args").exists() == ran
    assert (
        repository / "project.args"
    ).read_text() == "origin https://example.test/r\n"
    assert (
        repository / "project.stdin"
    ).read_text() == "refs/heads/a 1 refs/heads/a 0\n"
    assert (repository / "stub.stdin").read_text() == "refs/heads/a 1 refs/heads/a 0\n"
    (repository / "stub.args").unlink()
    kept.write_text("false\necho later > later.txt\n")
    result = subprocess.run(
        arguments, cwd=repository, input="", capture_output=True, check=False
    )
    assert result.returncode != 0
    assert not (repository / "later.txt").exists()
    assert not (repository / "stub.args").exists()


def test_session_notes_a_replaced_launcher_and_says_how_to_restore(
    installer: ModuleType,
    repository: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    hook = install_over(installer, repository, shipping_policy, PROJECT_HOOK)
    monkeypatch.setattr("update_runner.start_update", Mock(return_value=""))
    assert hook_chain.RESTORE not in agent_hooks.session_context(repository, {})
    hook.write_text("#!/bin/sh\nexec lefthook run pre-push\n")
    message = agent_hooks.session_context(repository, {})
    assert hook_chain.RESTORE in message.splitlines()[:2]
    assert "Rerun setup" in message
    hook.unlink()
    assert hook_chain.restore_note(repository) == hook_chain.RESTORE


def test_replaced_launcher_with_another_project_hook_asks_for_a_merge(
    installer: ModuleType, repository: Path, shipping_policy: ShippingPolicy
) -> None:
    hook = install_over(installer, repository, shipping_policy, PROJECT_HOOK)
    hook.write_text("#!/bin/sh\nexit 0\n")
    with pytest.raises(ValueError, match="merge them into pre-push.project"):
        installer.prepare_hook(repository)
    assert hook_chain.project_copy(hook).read_text() == PROJECT_HOOK
    git(repository, "status", "--short")


LEFTHOOK_HOOK = '#!/bin/sh\nif [ "$LEFTHOOK" = "0" ]; then exit 0; fi\n# {version}\nexec lefthook run pre-push\n'


def test_a_hook_manager_reinstalling_its_own_hook_replaces_the_kept_copy(
    installer: ModuleType, repository: Path, shipping_policy: ShippingPolicy
) -> None:
    older = LEFTHOOK_HOOK.format(version="1.0")
    hook = install_over(installer, repository, shipping_policy, older)
    assert hook_chain.project_copy(hook).read_text() == older
    newer = LEFTHOOK_HOOK.format(version="2.0")
    hook.write_text(newer)
    hook.chmod(0o755)
    installer.install(repository)
    assert hook_chain.project_copy(hook).read_text() == newer
    assert hook.read_text() == hook_launchers.CHAINED_LAUNCHER
    hook.write_text("#!/bin/sh\nexit 0\n")
    with pytest.raises(ValueError, match="merge them into pre-push.project"):
        installer.prepare_hook(repository)
    assert hook_chain.project_copy(hook).read_text() == newer


@pytest.mark.parametrize(
    ("copied", "own"),
    [
        (".githooks", ".githooks"),
        ("{root}/.githooks", ".githooks"),
        ("{root}/.git/hooks", "{root}/.git/hooks"),
        ("{out}", "{out}"),
    ],
    ids=["relative", "checkout", "shared", "outside"],
)
def test_update_candidate_runs_its_own_copy_of_the_inherited_hooks_path(
    repository: Path, copied: str, own: str
) -> None:
    git(repository, "config", "extensions.worktreeConfig", "true")
    candidate = repository.parent / "candidate"
    git(repository, "worktree", "add", "-q", "--detach", str(candidate), "HEAD")
    paths = {"root": repository, "out": repository.parent / "global-hooks"}
    git(candidate, "config", "--worktree", "core.hooksPath", copied.format(**paths))
    hook_chain.use_own_hooks(repository, candidate)
    assert git(candidate, "config", "core.hooksPath") == own.format(**paths)


LOCAL_FILES = (
    ".env",
    "app/.env.local",
    ".claude/settings.local.json",
    "CLAUDE.local.md",
)


def husky_shims(repository: Path) -> Path:
    shims = repository / ".husky/_"
    shims.mkdir(parents=True)
    for name in ("pre-push", "post-checkout"):
        (shims / name).write_text('#!/usr/bin/env sh\n. "$(dirname "$0")/h"')
        (shims / name).chmod(0o755)
    (shims / "h").write_text(
        'n=$(basename "$0")\ns=$(dirname "$(dirname "$0")")/$n\nsh -e "$s" "$@"\n'
    )
    (shims / ".gitignore").write_text("*\n")
    git(repository, "config", "core.hooksPath", ".husky/_")
    return repository / ".husky/post-checkout"


@pytest.mark.parametrize("husky", [False, True], ids=["git-hooks", "husky"])
def test_a_new_worktree_matches_the_main_checkout(
    installer: ModuleType,
    repository: Path,
    shipping_policy: ShippingPolicy,
    husky: bool,
) -> None:
    go_project(repository)
    project_hook = repository / ".git/hooks/post-checkout"
    if husky:
        project_hook = husky_shims(repository)
    project_hook.parent.mkdir(parents=True, exist_ok=True)
    project_hook.write_text('#!/bin/sh\necho "$1" > project.args\n')
    project_hook.chmod(0o755)
    config = installer.gate_config(repository)
    config["shipping"] = shipping_policy
    (repository / "hard-eng.gates.json").write_text(json.dumps(config))
    installer.install(repository)
    with (repository / ".gitignore").open("a") as ignores:
        ignores.write(".env*\n.claude/settings.local.json\nCLAUDE.local.md\n")
        ignores.write("dist/\nproject.args\n")
    (repository / "app").mkdir()
    (repository / "app/page.txt").write_text("committed\n")
    commit(repository, "ignore local files")
    for name in LOCAL_FILES:
        (repository / name).write_text(f"{name} stays on this machine\n")
    (repository / "dist").mkdir()
    (repository / "dist/bundle.js").write_text("build output\n")
    linked = repository.parent / "linked"
    git(repository, "worktree", "add", "-q", str(linked))
    for name in LOCAL_FILES:
        assert (linked / name).is_symlink()
        assert (linked / name).resolve() == (repository / name).resolve()
    assert not (linked / "dist").exists()
    assert set((linked / "project.args").read_text().strip()) == {"0"}
    hook, target = hook_chain.locate(linked)
    assert hook.is_file()
    assert hook_chain.is_own(linked, target)
    for skill in (linked / ".claude/skills").iterdir():
        assert skill.resolve() == linked / ".agents/skills" / skill.name
    assert git(linked, "status", "--porcelain") == ""
    installed = hook_chain.worktree_hook(repository)[0]
    installed.unlink()
    message = update.repair_current_hook(repository, "unused")
    assert message.endswith("; installed the worktree hook.")
    assert hook_chain.is_own(repository, installed)
    git(repository, "switch", "-q", "-c", "untrusted")
    (repository / ".hooks/ship_actions.py").write_text("open('ran', 'w')\n")
    commit(repository, "branch code")
    git(repository, "switch", "-q", "-")
    review = repository.parent / "review"
    git(repository, "worktree", "add", "-q", str(review), "untrusted")
    assert not (review / "ran").exists()
    assert (review / ".env").resolve() == (repository / ".env").resolve()


def test_a_linked_hook_is_own_when_the_checkout_is_reached_through_a_linked_folder(
    tmp_path: Path,
) -> None:
    """On macOS the temporary folder of an update is reached through a link (`/var` for `/private/var`)."""
    checkout = tmp_path / "real/checkout"
    (checkout / ".hooks").mkdir(parents=True)
    (checkout / ".hooks/hard-eng.py").write_text("")
    (checkout / "pre-push").symlink_to(".hooks/hard-eng.py")
    (tmp_path / "linked").symlink_to(tmp_path / "real", target_is_directory=True)
    reached = tmp_path / "linked/checkout"
    assert hook_chain.is_own(reached, reached / "pre-push")
    assert not hook_chain.is_own(reached, reached / ".hooks/hard-eng.py")


def test_a_hook_file_has_one_identity_in_each_spelling_of_its_folder(
    repository: Path, tmp_path: Path
) -> None:
    """The links above a hook are followed; the hook's own link is not, since a caller asks about that link."""
    alias = tmp_path / "alias"
    alias.symlink_to(repository.parent, target_is_directory=True)
    reached = alias / repository.name
    shims = husky_shims(repository)
    git(repository, "config", "core.hooksPath", str(repository / ".husky/_"))
    target, launcher = hook_chain.worktree_hook(reached)
    assert target == reached / ".husky/post-checkout"
    assert launcher == hook_launchers.HUSKY_WORKTREE_LAUNCHER
    (repository / ".husky/post-merge").write_text(PROJECT_HOOK)
    commit(repository, "A tracked project hook")
    planned = hook_chain.chain_one_hook(reached, None, "post-merge")
    assert planned.keys() == {".husky/post-merge", ".husky/post-merge.project"}

    link = shims.with_name("linked")
    link.symlink_to(shims)
    spelled = {
        hook_launchers.hook_identity(path)
        for path in (link, f"{link}/", reached / ".husky/linked", f"{shims}/../linked")
    }
    assert spelled == {str(link.resolve().parent / "linked")}


@pytest.mark.parametrize("option", ["--help", "-h"])
def test_pre_push_help_prints_the_help(tmp_path: Path, option: str) -> None:
    root = tmp_path / "repo"
    init(root)
    outcome = subprocess.run(
        [sys.executable, str(SOURCE / ".hooks/hard-eng.py"), "pre-push", option],
        cwd=root,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        check=False,
        timeout=120,
    )
    assert outcome.returncode == 0
    assert outcome.stdout.startswith("usage:")
    assert "pre-push" in outcome.stdout


def test_an_untracked_project_post_checkout_hook_is_not_chained_for_a_commit(
    repository: Path,
) -> None:
    hook = repository / ".git/hooks/post-checkout"
    hook.write_text("#!/bin/sh\necho owner\n")
    git(repository, "config", "core.hooksPath", "hooks-here")
    (repository / "hooks-here").mkdir()
    (repository / "hooks-here/post-checkout").write_text("#!/bin/sh\necho owner\n")
    assert hook_chain.chain_worktree_hook(repository) == {}
    assert not (repository / "hooks-here/post-checkout.project").exists()


@pytest.fixture
def spelled(repository: Path, tmp_path: Path) -> Path:
    """The repository through a linked parent folder; it tracks a project hook in `hooks-here`."""
    folder = repository / "hooks-here"
    folder.mkdir()
    (folder / "post-merge").write_text(PROJECT_HOOK)
    (repository / "linked-hooks").symlink_to("hooks-here")
    commit(repository, "A tracked project hook")
    alias = tmp_path / "alias"
    alias.symlink_to(repository.parent, target_is_directory=True)
    return alias / repository.name


def test_a_project_hook_is_chained_in_each_spelling_of_its_folder(
    repository: Path, spelled: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Regression #1721: a hook folder and a root that spell one place in two ways dropped the hook with no message."""
    monkeypatch.chdir(repository.parent)
    wanted = {
        "hooks-here/post-merge": hook_launchers.WORKTREE_LAUNCHER,
        "hooks-here/post-merge.project": PROJECT_HOOK,
    }
    for root, setting in (
        (repository, "hooks-here"),
        (repository, str(repository / "hooks-here")),
        (repository, str(spelled / "hooks-here")),
        (spelled, str(repository / "hooks-here")),
        (spelled, str(spelled / "hooks-here")),
        (Path(repository.name), str(repository / "hooks-here")),
        (repository, "linked-hooks"),
        (spelled, str(repository / "linked-hooks")),
    ):
        git(repository, "config", "core.hooksPath", setting)
        found = hook_chain.chain_one_hook(root, None, "post-merge")
        assert (str(root), setting, found) == (str(root), setting, wanted)


def test_the_committed_hook_names_are_real_places_in_the_work_tree(
    repository: Path, spelled: Path
) -> None:
    hooks = [
        (repository / "hooks-here/post-merge", True),
        (spelled / "hooks-here/post-merge", False),
        (repository / "linked-hooks/post-merge", False),
        (repository / ".git/hooks/post-merge", True),
    ]
    wanted = ["hooks-here/post-merge", "hooks-here/post-merge.project"]
    wanted += ["hooks-here/post-merge"] * 2
    for root in (repository, spelled):
        assert hook_chain.committed_hook_names(root, hooks) == wanted
    (repository / ".gitignore").write_text("hooks-here/\n")
    git(repository, "rm", "-q", "--cached", "hooks-here/post-merge")
    assert hook_chain.committed_hook_names(spelled, hooks) == []


def test_a_hook_folder_outside_the_repository_is_not_chained(
    repository: Path, spelled: Path, tmp_path: Path
) -> None:
    outside = tmp_path / "outside"
    outside.mkdir()
    (outside / "post-merge").write_text(PROJECT_HOOK)
    beside = repository.with_name(repository.name + "-more")
    beside.mkdir()
    (beside / "post-merge").write_text(PROJECT_HOOK)
    (repository / "leaves").symlink_to(outside)
    commit(repository, "A link that leaves the repository")
    for root in (repository, spelled):
        for setting in (str(outside), str(beside), "leaves"):
            git(repository, "config", "core.hooksPath", setting)
            assert hook_chain.chain_one_hook(root, None, "post-merge") == {}
            hook = root / setting / "post-merge"
            assert hook_chain.committed_hook_names(root, [(hook, True)]) == []


def test_the_husky_hook_is_the_file_that_husky_runs(
    repository: Path, tmp_path: Path
) -> None:
    """Regression #1721: the leaf name of the folder ended the check before the two files were compared; each row is run by git with Husky's own two-step lookup."""
    shims = husky_shims(repository).with_name("_")
    project = repository / ".husky/post-checkout"
    project.write_text("echo ran > ran.txt\n")
    (repository / ".husky/linked").symlink_to("_")
    (repository / "hk").symlink_to(".husky/_")
    (tmp_path / "alias").symlink_to(repository.parent, target_is_directory=True)
    (shims / "h").write_text(
        'n=$(basename "$0")\ns=$(dirname "$(dirname "$0")")/$n\n'
        '[ ! -f "$s" ] && exit 0\nsh -e "$s" "$@"\n'
    )
    other = tmp_path / "other/.husky/_"
    shutil.copytree(shims, other)
    for setting, runs in (
        (".husky/_", True),
        (".husky/_/.", True),
        (".husky/_/", True),
        (".husky//_", True),
        (".husky/linked", True),
        (".husky/linked/.", True),
        (str(tmp_path / "alias" / repository.name / ".husky/linked"), True),
        ("hk", False),
        (str(other), False),
    ):
        git(repository, "config", "core.hooksPath", setting)
        (repository / "ran.txt").unlink(missing_ok=True)
        git(repository, "checkout", "-q", "HEAD")
        assert (setting, (repository / "ran.txt").exists()) == (setting, runs)
        hook = os.path.join(repository, setting, "post-checkout")
        found = hook_launchers.project_hook(repository, repository, hook)
        assert (setting, found) == (setting, str(project) if runs else hook)
