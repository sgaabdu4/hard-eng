"""#1458: the sweep knows each temporary folder that the hooks make, and takes only those that no run holds."""

import ast
import fcntl
import os
from pathlib import Path

import pytest
import stale_updates
from conftest import OLD, SOURCE, commit, git, init

KEPT = {"hard-eng-live-change-"}
BESIDE_THEIR_TARGET = {
    "browser_engine.py",
    "browser_signin.py",
    "sandbox_uv_cache.py",
    "text_readers.py",
    "tool_setup.py",
    "bun_reach.py",
}
WORDS = [
    "challenge",
    "critique",
    "dart-parser",
    "debt-base",
    "decimate",
    "dispute",
    "entries",
    "fallow",
    "fold",
    "format",
    "gate",
    "gitleaks",
    "head",
    "join",
    "jscpd",
    "look",
    "look-fix",
    "merge",
    "mutation",
    "pubspec",
    "push",
    "red",
    "rev-update",
    "rules",
    "scaffold-check",
    "seal",
    "seal-4242",
    "tidy",
    "tidy-code",
    "update",
    "workflow-check",
    "zone",
]


def made_folders() -> list[tuple[str, str]]:
    """The file and the name start of each temporary folder that a hook makes; an empty start when it gives none."""
    found: list[tuple[str, str]] = []
    for path in sorted((SOURCE / ".hooks").glob("*.py")):
        for node in ast.walk(ast.parse(path.read_text())):
            if not isinstance(node, ast.Call):
                continue
            called = node.func
            name = called.attr if isinstance(called, ast.Attribute) else ""
            name = called.id if isinstance(called, ast.Name) else name
            if name not in {"TemporaryDirectory", "mkdtemp"}:
                continue
            given = {word.arg: word.value for word in node.keywords}
            start = given.get("prefix")
            text = start.value if isinstance(start, ast.Constant) else ""
            found.append((path.name, str(text)))
    return found


def folder(root: Path, name: str) -> Path:
    made = root / name
    (made / "inner").mkdir(parents=True)
    os.utime(made, (OLD, OLD))
    return made


def test_each_temporary_folder_of_the_hooks_has_a_name_that_the_sweep_knows(
    own_temporary: Path,
) -> None:
    made = [
        (file, start)
        for file, start in made_folders()
        if file not in BESIDE_THEIR_TARGET or start.startswith("hard-eng-")
    ]
    assert len(made) > 25
    assert [file for file, start in made if not start.startswith("hard-eng-")] == []
    starts = {start for _, start in made}
    for start in starts:
        folder(own_temporary, f"{start}abcd_123")
    stale_updates.sweep_temporary()
    left = {start for start in starts if (own_temporary / f"{start}abcd_123").exists()}
    assert left == KEPT


def test_the_sweep_takes_only_old_folders_of_this_account_that_no_run_holds(
    tmp_path: Path, own_temporary: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    old = [folder(own_temporary, f"hard-eng-{word}-abcd_123") for word in WORDS]
    named = [
        folder(own_temporary, name)
        for name in (
            "hard-eng-live-change-abcd_123",
            "hard-eng-unknown-abcd_123",
            "hard-eng-red-abcd",
            "hard-eng-red-abcd_1234",
            "hard-eng-red-WXYZ_123",
            "hard-eng-join-handover",
            "hard-eng-look-fix-pictures",
            "hard-eng-merge-20261224",
            "my-hard-eng-red-abcd_123",
            "hard-eng-tools",
            "hard-eng-pushes-12345678",
            "tmpabcd_123",
        )
    ]
    young = folder(own_temporary, "hard-eng-red-young_01")
    os.utime(young)
    nested = folder(own_temporary / "mine", "hard-eng-red-nested01")
    target = folder(tmp_path, "target")
    link = own_temporary / "hard-eng-red-linked01"
    link.symlink_to(target, target_is_directory=True)
    file = own_temporary / "hard-eng-red-file0001"
    file.write_text("text")
    os.utime(file, (OLD, OLD))
    held = folder(own_temporary, "hard-eng-red-locked01")
    account = os.getuid()
    with (held / "owner.lock").open("w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        os.utime(held, (OLD, OLD))
        monkeypatch.setattr(os, "getuid", lambda: account + 1)
        stale_updates.sweep_temporary()
        assert [path.name for path in old if not path.exists()] == []
        monkeypatch.setattr(os, "getuid", lambda: account)
        stale_updates.sweep_temporary()
    assert [path.name for path in old if path.exists()] == []
    kept = [*named, young, nested, target / "inner", link, file, held]
    assert [path.name for path in kept if not path.exists()] == []


def test_the_sweep_keeps_a_checkout_that_a_person_made_and_takes_the_debt_copy(
    tmp_path: Path, own_temporary: Path
) -> None:
    root = tmp_path / "root"
    init(root)
    (root / "file").write_text("one\n")
    commit(root, "one")
    work = own_temporary / "hard-eng-merge-worktree"
    git(root, "worktree", "add", "-q", "--detach", str(work))
    clone = own_temporary / "hard-eng-update-examples"
    git(root, "clone", "-q", str(root), str(clone))
    copy = own_temporary / "hard-eng-debt-base-abcd_123"
    git(root, "clone", "-q", str(root), str(copy))
    for path in (work, clone, copy):
        (path / "unsaved").write_text("text\n")
        os.utime(path, (OLD, OLD))
    stale_updates.sweep_temporary()
    assert (work / "unsaved").is_file() and (clone / "unsaved").is_file()
    assert not copy.exists()


def test_a_swept_red_proof_tree_leaves_no_worktree_entry(
    tmp_path: Path, own_temporary: Path
) -> None:
    root = tmp_path / "root"
    init(root)
    (root / "file").write_text("one\n")
    commit(root, "one")
    work = tmp_path / "work"
    git(root, "worktree", "add", "-q", "--detach", str(work))
    (work / "unsaved").write_text("text\n")
    swept = own_temporary / "hard-eng-red-abcd_123"
    git(root, "worktree", "add", "-q", "--detach", str(swept / "tree"))
    (swept / "tree" / "file").write_text("test\n")
    killed = own_temporary / "hard-eng-red-killed01"
    git(
        root, "worktree", "add", "-q", "--no-checkout", "--detach", str(killed / "tree")
    )
    # Git leaves this lock when it is killed during a checkout.
    git(root, "worktree", "lock", "--reason", "initializing", str(killed / "tree"))
    linked = own_temporary / "hard-eng-red-linked01"
    linked.mkdir()
    (linked / "tree").symlink_to(work, target_is_directory=True)
    gone = own_temporary / "hard-eng-red-norepo01"
    (gone / "tree").mkdir(parents=True)
    (gone / "tree" / ".git").write_text(f"gitdir: {tmp_path}/nowhere\n")
    for path in (swept, killed, linked, gone):
        os.utime(path, (OLD, OLD))
    stale_updates.sweep_temporary()
    assert [path.name for path in (swept, killed, linked, gone) if path.exists()] == []
    listed = git(root, "worktree", "list", "--porcelain")
    assert "hard-eng-red" not in listed
    assert str(work) in listed and (work / "unsaved").is_file()
