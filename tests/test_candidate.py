"""The candidate command joins ready branches onto the remote base tip in landing order and names what cannot go together (#1401)."""

import itertools
import subprocess
import sys
from collections import Counter
from collections.abc import Callable
from pathlib import Path

import gate_runner
import pytest
from conftest import commit, git, init

LIMIT = "Not checked: this joins text only; no check or test ran on the joined tree."
TEXT = "".join(f"line {number} of the text here\n" for number in range(1, 21))
HOOKS = Path(__file__).resolve().parents[1] / ".hooks"
APART = ("red", "green", "blue")


def _text(changes: dict[int, str]) -> str:
    lines = TEXT.splitlines(keepends=True)
    for number, line in changes.items():
        lines[number - 1] = line + "\n"
    return "".join(lines)


def _project(tmp_path: Path) -> Path:
    origin = tmp_path / "origin.git"
    subprocess.run(["git", "init", "-q", "--bare", str(origin)], check=True)
    root = tmp_path / "work"
    init(root)
    git(root, "symbolic-ref", "HEAD", "refs/heads/develop")
    (root / "app.txt").write_text(TEXT)
    (root / "notes.txt").write_text("notes\n")
    commit(root, "base")
    git(root, "remote", "add", "origin", str(origin))
    git(root, "push", "-q", "origin", "develop")
    return root


def _branch(
    root: Path,
    name: str,
    files: dict[str, str | None],
    *,
    start: str = "develop",
    moves: tuple[tuple[str, str], ...] = (),
) -> None:
    git(root, "switch", "-qc", name, start)
    for old, new in moves:
        git(root, "mv", old, new)
    for path, text in files.items():
        if text is None:
            (root / path).unlink()
        else:
            (root / path).write_text(text)
    commit(root, name)
    git(root, "switch", "-q", "develop")


def _state(root: Path) -> tuple[str, ...]:
    return (
        git(root, "for-each-ref", "--format=%(refname) %(objectname)"),
        git(root, "symbolic-ref", "HEAD"),
        git(root, "status", "--porcelain=v1", "--untracked-files=all"),
        git(root, "ls-files", "--stage"),
        git(root, "stash", "list"),
    )


def _candidate(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    *members: str,
) -> tuple[object, list[str], list[str]]:
    before = _state(root)
    monkeypatch.setattr(gate_runner, "ROOT", root)
    argv = ["hard-eng.py", "candidate", "--base", "origin/develop", *members]
    monkeypatch.setattr(sys, "argv", argv)
    capsys.readouterr()
    try:
        code: object = gate_runner.main()
    except SystemExit as stop:
        code = stop.code
    out, err = capsys.readouterr()
    assert _state(root) == before
    return code, out.splitlines(), err.splitlines()


def _tip(root: Path) -> str:
    return git(root, "ls-remote", "origin", "refs/heads/develop").split()[0]


def _merged_tree(root: Path, ours: str, theirs: str) -> str:
    return git(root, "merge-tree", "--write-tree", ours, theirs).splitlines()[0]


def _joins(root: Path, ours: str, theirs: str) -> bool:
    joined = ["git", "merge-tree", "--write-tree", ours, theirs]
    return (
        subprocess.run(joined, cwd=root, capture_output=True, check=False).returncode
        == 0
    )


def test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "alpha", {"app.txt": _text({3: "alpha line"})})
    _branch(root, "beta", {"app.txt": _text({3: "beta line"})})
    _branch(root, "gamma", {"notes.txt": "gamma notes\n"})
    tree = _merged_tree(root, "alpha", "gamma")
    code, lines, errors = _candidate(
        root, monkeypatch, capsys, "alpha", "beta", "gamma"
    )
    assert lines == [
        "alpha: joins.",
        "beta: does not join; it conflicts with alpha in app.txt.",
        "gamma: joins.",
        f"Candidate: base {_tip(root)}, tree {tree}, members alpha, gamma.",
        LIMIT,
    ]
    assert errors == []
    assert code == 1


def test_the_landing_order_decides_which_member_is_named(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "keep", {"app.txt": _text({3: "kept line"})})
    _branch(root, "drop", {"app.txt": None})
    code, lines, _ = _candidate(root, monkeypatch, capsys, "keep", "drop")
    assert lines[:2] == [
        "keep: joins.",
        "drop: does not join; it conflicts with keep in app.txt.",
    ]
    assert code == 1
    code, lines, _ = _candidate(root, monkeypatch, capsys, "drop", "keep")
    assert lines[:2] == [
        "drop: joins.",
        "keep: does not join; it conflicts with drop in app.txt.",
    ]
    assert lines[2].endswith(", members drop.")
    assert code == 1


def test_a_member_that_conflicts_with_the_base_needs_a_rebase(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "stale", {"app.txt": _text({3: "stale line"})})
    _branch(root, "other", {"notes.txt": "other notes\n"})
    (root / "app.txt").write_text(_text({3: "moved base line"}))
    commit(root, "the base moves")
    git(root, "push", "-q", "origin", "develop")
    tip = _tip(root)
    needs = f"stale: does not join the base develop at {tip[:12]}; rebase it onto the base. Files: app.txt."
    code, lines, _ = _candidate(root, monkeypatch, capsys, "other", "stale")
    assert lines[:2] == ["other: joins.", needs]
    assert code == 1
    code, lines, _ = _candidate(root, monkeypatch, capsys, "stale")
    tree = git(root, "rev-parse", f"{tip}^{{tree}}")
    assert lines == [needs, f"Candidate: base {tip}, tree {tree}, members none.", LIMIT]
    assert code == 1


def test_a_member_that_fails_only_with_two_earlier_members_together(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "unlinked", {"notes.txt": "unlinked notes\n"})
    first = {number: f"new first {number}" for number in range(1, 9)}
    _branch(
        root, "move", {"moved.txt": _text(first)}, moves=(("app.txt", "moved.txt"),)
    )
    middle = {number: f"middle change {number}" for number in range(11, 15)}
    _branch(root, "middle", {"app.txt": _text(middle)})
    _branch(root, "last", {"app.txt": _text({18: "last change"})})
    assert all(
        _joins(root, earlier, "last") for earlier in ("unlinked", "move", "middle")
    )
    code, lines, _ = _candidate(
        root, monkeypatch, capsys, "unlinked", "move", "middle", "last"
    )
    assert lines[:4] == [
        "unlinked: joins.",
        "move: joins.",
        "middle: joins.",
        "last: does not join; it conflicts with move and middle together in app.txt.",
    ]
    assert code == 1
    from candidate import listed

    assert listed(["one", "two", "three"]) == "one, two and three"


def test_a_stacked_member_joins(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "lower", {"app.txt": _text({3: "lower line"})})
    _branch(
        root,
        "upper",
        {"app.txt": _text({3: "lower line", 4: "upper line"})},
        start="lower",
    )
    code, lines, _ = _candidate(root, monkeypatch, capsys, "lower", "upper")
    tree = git(root, "rev-parse", "upper^{tree}")
    assert lines == [
        "lower: joins.",
        "upper: joins.",
        f"Candidate: base {_tip(root)}, tree {tree}, members lower, upper.",
        LIMIT,
    ]
    assert code == 0


def test_a_member_equal_to_the_base_joins(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    tip = _tip(root)
    code, lines, _ = _candidate(root, monkeypatch, capsys, tip)
    tree = git(root, "rev-parse", "develop^{tree}")
    assert lines == [
        f"{tip}: joins.",
        f"Candidate: base {tip}, tree {tree}, members {tip}.",
        LIMIT,
    ]
    assert code == 0


def test_a_rename_on_one_side_against_an_edit_on_the_other(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    moves = (("app.txt", "moved.txt"),)
    _branch(root, "rename", {"moved.txt": _text({1: "renamed line"})}, moves=moves)
    _branch(root, "elsewhere", {"app.txt": _text({15: "edited elsewhere"})})
    _branch(root, "same", {"app.txt": _text({1: "edited first"})})
    code, lines, _ = _candidate(
        root, monkeypatch, capsys, "rename", "elsewhere", "same"
    )
    assert lines[:3] == [
        "rename: joins.",
        "elsewhere: joins.",
        "same: does not join; it conflicts with rename in moved.txt.",
    ]
    tree = lines[3].split("tree ")[1].split(",")[0]
    assert (
        git(root, "show", f"{tree}:moved.txt")
        == _text({1: "renamed line", 15: "edited elsewhere"}).strip()
    )
    assert code == 1


def test_an_unknown_name_exits_2_and_changes_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "alpha", {"app.txt": _text({3: "alpha line"})})
    code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha", "missing")
    assert lines == []
    assert errors == ["Hard Eng: Git cannot resolve missing; nothing was joined."]
    assert code == 2


def test_a_base_that_cannot_be_reached_exits_2(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "alpha", {"app.txt": _text({3: "alpha line"})})
    git(root, "remote", "set-url", "origin", str(tmp_path / "gone.git"))
    code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha")
    assert lines == []
    assert len(errors) == 1
    assert errors[0].startswith("Hard Eng: cannot reach the base develop on origin: ")
    assert code == 2
    empty = tmp_path / "empty.git"
    subprocess.run(["git", "init", "-q", "--bare", str(empty)], check=True)
    git(root, "remote", "set-url", "origin", str(empty))
    code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha")
    assert lines == []
    assert errors == [
        "Hard Eng: cannot reach the base develop on origin: the remote has no branches."
    ]
    assert code == 2


def test_a_member_with_no_shared_history_does_not_join(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    git(root, "switch", "-q", "--orphan", "lonely")
    (root / "own.txt").write_text("own\n")
    commit(root, "lonely")
    git(root, "switch", "-q", "develop")
    _branch(root, "gamma", {"notes.txt": "gamma notes\n"})
    code, lines, _ = _candidate(root, monkeypatch, capsys, "lonely", "gamma")
    assert lines[:2] == [
        "lonely: does not join; Git finds no history here that it shares with the base develop.",
        "gamma: joins.",
    ]
    assert code == 1


def test_the_base_is_the_remote_tip_not_the_stale_tracking_ref(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "gamma", {"notes.txt": "gamma notes\n"})
    other = tmp_path / "other"
    subprocess.run(
        [
            "git",
            "clone",
            "-q",
            "-b",
            "develop",
            str(tmp_path / "origin.git"),
            str(other),
        ],
        check=True,
    )
    git(
        other,
        "-c",
        "user.name=Other",
        "-c",
        "user.email=other@example.invalid",
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "newer",
    )
    git(other, "push", "-q", "origin", "develop")
    newer = git(other, "rev-parse", "HEAD")
    assert git(root, "rev-parse", "origin/develop") != newer
    code, lines, _ = _candidate(root, monkeypatch, capsys, "gamma")
    assert lines[1].startswith(f"Candidate: base {newer}, tree ")
    assert code == 0


def _apart(tmp_path: Path) -> Path:
    root = _project(tmp_path)
    for name in APART:
        _branch(root, name, {f"{name}.txt": f"{name}\n"})
    return root


def test_members_that_share_no_file_join_in_every_order(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _apart(tmp_path)
    trees = set()
    for order in itertools.permutations(APART):
        code, lines, _ = _candidate(root, monkeypatch, capsys, *order)
        assert lines[:3] == [f"{name}: joins." for name in order]
        assert lines[3].endswith(f", members {', '.join(order)}.")
        assert lines[4] == LIMIT
        assert code == 0
        trees.add(lines[3].split("tree ")[1].split(",")[0])
    assert len(trees) == 1


def test_a_run_with_no_conflict_makes_one_merge_tree_call_for_each_member(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _apart(tmp_path)
    calls: Counter[str] = Counter()
    run: Callable[..., object] = subprocess.run

    def counted(command: object, *args: object, **kwargs: object) -> object:
        if isinstance(command, list) and command[:1] == ["git"]:
            words = [str(word) for word in command[1:]]
            calls[
                next(word for word in words if word[0] != "-" and "=" not in word)
            ] += 1
            calls["batch"] += any(word.startswith("--batch-check") for word in words)
        return run(command, *args, **kwargs)

    monkeypatch.setattr(subprocess, "run", counted)
    code, _, _ = _candidate(root, monkeypatch, capsys, *APART)
    monkeypatch.setattr(subprocess, "run", run)
    assert (
        calls["merge-tree"],
        calls["commit-tree"],
        calls["batch"],
        calls["diff"],
    ) == (3, 2, 1, 0)
    assert code == 0


def test_no_hook_entry_loads_the_candidate_module() -> None:
    program = (
        "import sys\n"
        f"sys.path.insert(0, {str(HOOKS)!r})\n"
        "from argparse import ArgumentParser\n"
        "import deliver\n"
        "for entry in ('stop', 'session', 'pre-push'):\n"
        "    sys.argv = ['hard-eng.py', entry]\n"
        "    commands = ArgumentParser().add_subparsers()\n"
        "    deliver.add_deliver_commands(commands.add_parser)\n"
        "    print(entry, 'candidate' in commands.choices)\n"
        "print('module', 'candidate' in sys.modules)\n"
        "print('named', 'candidate' in deliver.DELIVER_COMMANDS)\n"
    )
    done = subprocess.run(
        [sys.executable, "-I", "-c", program],
        capture_output=True,
        text=True,
        check=True,
    )
    assert done.stdout.splitlines() == [
        "stop False",
        "session False",
        "pre-push False",
        "module False",
        "named True",
    ]
