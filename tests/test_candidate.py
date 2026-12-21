"""The candidate command joins ready branches onto the remote base tip in landing order and names what cannot go together (#1401)."""

import itertools
import subprocess
import sys
import zlib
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
    base: str = "origin/develop",
) -> tuple[object, list[str], list[str]]:
    before = _state(root)
    monkeypatch.setattr(gate_runner, "ROOT", root)
    argv = ["hard-eng.py", "candidate", "--base", base, *members]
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


def test_one_run_finds_the_conflict_and_reports_the_third_as_joined(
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
        "beta: does not join after alpha. Files: app.txt.",
        "gamma: joins.",
        f"Candidate: base {_tip(root)}, tree {tree}, members alpha, gamma.",
        LIMIT,
    ]
    assert errors == []
    assert code == 1


def test_the_landing_order_decides_which_member_does_not_join(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "keep", {"app.txt": _text({3: "kept line"})})
    _branch(root, "drop", {"app.txt": None})
    code, lines, _ = _candidate(root, monkeypatch, capsys, "keep", "drop")
    assert lines[:2] == [
        "keep: joins.",
        "drop: does not join after keep. Files: app.txt.",
    ]
    assert code == 1
    code, lines, _ = _candidate(root, monkeypatch, capsys, "drop", "keep")
    assert lines[:2] == [
        "drop: joins.",
        "keep: does not join after drop. Files: app.txt.",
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
        "last: does not join after unlinked, move, middle. Files: app.txt.",
    ]
    assert code == 1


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
        "same: does not join after rename, elsewhere. Files: moved.txt.",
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
        calls["merge-base"],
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
        "import io, runpy\n"
        'sys.stdin = io.StringIO(\'{"tool_name": "Bash", "tool_input": {"command": "ls"}}\')\n'
        "try:\n"
        f"    runpy.run_path({str(HOOKS / 'polling.py')!r}, run_name='__main__')\n"
        "except SystemExit as stop:\n"
        "    print('guard', stop.code)\n"
        "print('module', 'candidate' in sys.modules)\n"
        "print('named', 'candidate' in deliver.DELIVER_COMMANDS)\n"
    )
    done = subprocess.run(
        [sys.executable, "-I", "-c", program],
        capture_output=True,
        text=True,
        check=True,
    )
    assert [line for line in done.stdout.splitlines() if line[:1] != "{"] == [
        "stop False",
        "session False",
        "pre-push False",
        "guard 0",
        "module False",
        "named True",
    ]


NO_HISTORY = (
    "{}: does not join; Git finds no history here that it shares with the base develop."
)
FAILED = "Hard Eng: Git gave no usable result: `git merge-tree --write-tree -z --name-only --no-messages "


def _base_moves(
    root: Path, files: dict[str, str | None], moves: tuple[tuple[str, str], ...] = ()
) -> str:
    for old, new in moves:
        git(root, "mv", old, new)
    for path, text in files.items():
        if text is None:
            git(root, "rm", "-q", path)
        else:
            (root / path).write_text(text)
    commit(root, "the base moves")
    git(root, "push", "-q", "origin", "develop")
    return _tip(root)


def _orphan(root: Path, name: str, files: dict[str, str]) -> None:
    git(root, "switch", "-q", "--orphan", name)
    for path, text in files.items():
        (root / path).write_text(text)
    commit(root, name)
    git(root, "switch", "-q", "develop")


def _rule_lines(order: tuple[str, ...], tip: str) -> tuple[list[str], list[str]]:
    lines: list[str] = []
    joined: list[str] = []
    for name in order:
        if name == "lonely":
            lines.append(NO_HISTORY.format(name))
        elif name == "stale":
            lines.append(
                f"stale: does not join the base develop at {tip[:12]}; rebase it onto the base. Files: app.txt."
            )
        elif name in ("first", "second") and {"first", "second"} & set(joined):
            lines.append(
                f"{name}: does not join after {', '.join(joined)}. Files: notes.txt."
            )
        else:
            joined.append(name)
            lines.append(f"{name}: joins.")
    return lines, joined


def test_every_order_of_three_kinds_of_member_gives_the_line_of_the_rule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "stale", {"app.txt": _text({3: "stale line"})})
    tip = _base_moves(root, {"app.txt": _text({3: "moved base line"})})
    _branch(root, "joiner", {"joiner.txt": "joiner\n"})
    _branch(root, "first", {"notes.txt": "first notes\n"})
    _branch(root, "second", {"notes.txt": "second notes\n"})
    _orphan(root, "lonely", {"own.txt": "own\n"})
    rows = list(
        itertools.permutations(("joiner", "stale", "lonely", "first", "second"), 3)
    )
    for order in rows:
        code, lines, errors = _candidate(root, monkeypatch, capsys, *order)
        expected, joined = _rule_lines(order, tip)
        assert (lines[:3], errors) == (expected, []), order
        assert lines[3].endswith(f", members {', '.join(joined) or 'none'}."), order
        assert code == (0 if len(joined) == 3 else 1), order
    assert len(rows) == 60


def test_a_moved_base_names_only_what_the_real_join_finds(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    after = "beta: does not join after alpha, gamma. Files: notes.txt."
    forms: list[
        tuple[dict[str, str | None], tuple[tuple[str, str], ...], dict[str, str | None]]
    ] = [
        (
            {"app.txt": _text({3: "from-base"})},
            (),
            {"app.txt": _text({3: "beta line"})},
        ),
        ({"old.txt": None}, (), {"old.txt": "recreated\n"}),
        (
            {"moved.txt": _text({1: "renamed first"})},
            (("app.txt", "moved.txt"),),
            {"moved.txt": _text({1: "beta first"})},
        ),
    ]
    for number, (change, moves, beta) in enumerate(forms):
        root = _project(tmp_path / f"form{number}")
        (root / "old.txt").write_text("old\n")
        _base_moves(root, {})
        _branch(root, "alpha", dict(change), moves=moves)
        _base_moves(root, dict(change), moves)
        _branch(root, "gamma", {"notes.txt": "gamma notes\n"})
        _branch(root, "beta", {**beta, "notes.txt": "beta notes\n"})
        code, lines, _ = _candidate(root, monkeypatch, capsys, "alpha", "beta")
        assert (lines[:2], code) == (["alpha: joins.", "beta: joins."], 0)
        code, lines, _ = _candidate(root, monkeypatch, capsys, "alpha", "gamma", "beta")
        assert (lines[:3], code) == (["alpha: joins.", "gamma: joins.", after], 1)
    root = _project(tmp_path / "renamed")
    _branch(
        root,
        "alpha",
        {"app.txt": _text({n: f"alpha change {n}" for n in range(11, 15)})},
    )
    _branch(root, "beta", {"app.txt": _text({18: "beta change"})})
    first = {number: f"new first {number}" for number in range(1, 9)}
    _base_moves(root, {"moved.txt": _text(first)}, (("app.txt", "moved.txt"),))
    _branch(root, "unrelated", {"notes.txt": "unrelated notes\n"})
    code, lines, _ = _candidate(root, monkeypatch, capsys, "alpha", "beta")
    assert (lines[:2], code) == (
        ["alpha: joins.", "beta: does not join after alpha. Files: app.txt."],
        1,
    )
    code, lines, _ = _candidate(root, monkeypatch, capsys, "unrelated", "alpha", "beta")
    assert lines[2] == "beta: does not join after unrelated, alpha. Files: app.txt."
    root = _project(tmp_path / "two-roots")
    _branch(root, "alpha", {"shared.txt": "alpha shared\n"})
    _orphan(root, "other-root", {"o.txt": "other root\n"})
    git(root, "merge", "-q", "--allow-unrelated-histories", "--no-edit", "other-root")
    git(root, "push", "-q", "origin", "develop")
    _branch(root, "beta", {"shared.txt": "beta shared\n"}, start="other-root")
    _branch(root, "unrelated", {"notes.txt": "unrelated notes\n"})
    code, lines, _ = _candidate(root, monkeypatch, capsys, "unrelated", "alpha", "beta")
    assert (lines[2], code) == (
        "beta: does not join after unrelated, alpha. Files: shared.txt.",
        1,
    )


def test_a_file_touched_by_earlier_members_names_every_member_before(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    first = {number: f"new first {number}" for number in range(1, 9)}
    _branch(
        root, "move", {"moved.txt": _text(first)}, moves=(("app.txt", "moved.txt"),)
    )
    _branch(
        root,
        "middle",
        {"app.txt": _text({n: f"middle change {n}" for n in range(11, 15)})},
    )
    _branch(root, "last", {"app.txt": _text({18: "last change"})})
    _branch(root, "clean_app", {"app.txt": _text({20: "clean change"})})
    _branch(root, "clean1", {"app.txt": _text({16: "clean one"})})
    _branch(root, "clean2", {"app.txt": _text({20: "clean two"})})
    for before in (
        ("clean_app", "move", "middle"),
        ("clean1", "clean2", "move", "middle"),
    ):
        code, lines, _ = _candidate(root, monkeypatch, capsys, *before, "last")
        assert lines[: len(before)] == [f"{name}: joins." for name in before]
        assert (
            lines[len(before)]
            == f"last: does not join after {', '.join(before)}. Files: app.txt."
        )
        assert code == 1


def test_history_shared_only_through_an_earlier_member_is_no_history_with_the_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _orphan(root, "other-root", {"o.txt": "other root\n"})
    git(root, "switch", "-qc", "alpha", "develop")
    git(root, "merge", "-q", "--allow-unrelated-histories", "--no-edit", "other-root")
    git(root, "switch", "-q", "develop")
    _base_moves(root, {"x.txt": "base x\n"})
    _branch(root, "beta", {"x.txt": "beta x\n"}, start="other-root")
    _branch(root, "unrelated", {"notes.txt": "unrelated notes\n"})
    for before in (("alpha",), ("unrelated", "alpha"), ()):
        code, lines, _ = _candidate(root, monkeypatch, capsys, *before, "beta")
        assert lines[: len(before) + 1] == [f"{name}: joins." for name in before] + [
            NO_HISTORY.format("beta")
        ]
        assert code == 1


def _loose(root: Path, revision: str) -> Path:
    name = git(root, "rev-parse", revision)
    return root / ".git/objects" / name[:2] / name[2:]


def test_a_git_failure_that_is_not_a_conflict_exits_2_and_claims_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "alpha", {"app.txt": _text({3: "alpha line"})})
    _branch(root, "beta", {"beta.txt": "beta\n"})
    tip = _base_moves(root, {"notes.txt": "moved notes\n"})
    objects = root / ".git/objects"
    objects.chmod(0o555)
    try:
        code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha")
        written = _candidate(root, monkeypatch, capsys, "develop", "alpha")
    finally:
        objects.chmod(0o755)
    tree = git(root, "rev-parse", "develop^{tree}")
    commit_tree = f"`git commit-tree {tree} -p {tip} -p {tip} -m candidate` exited 1"
    assert written == (
        2,
        [],
        [f"Hard Eng: Git gave no usable result: {commit_tree}; nothing is claimed."],
    )
    alpha = git(root, "rev-parse", "alpha")
    assert (code, lines, errors) == (
        2,
        [],
        [f"{FAILED}{tip} {alpha}` exited 128; nothing is claimed."],
    )
    _loose(root, "alpha^{tree}").unlink()
    code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha")
    assert (code, lines, errors) == (
        2,
        [],
        [f"{FAILED}{tip} {alpha}` exited 128; nothing is claimed."],
    )
    beta_tree = _loose(root, "beta^{tree}")
    beta_tree.chmod(0o644)
    beta_tree.write_bytes(b"not an object")
    git(root, "branch", "-q", "clean", "develop")
    code, lines, errors = _candidate(root, monkeypatch, capsys, "clean", "beta")
    assert (code, lines, len(errors)) == (2, [], 1)
    assert errors[0].startswith(FAILED)
    assert errors[0].endswith(
        f" {git(root, 'rev-parse', 'beta')}` exited 128; nothing is claimed."
    )
    _branch(root, "parent", {"parent.txt": "parent\n"})
    _branch(root, "child", {"child.txt": "child\n"}, start="parent")
    broken = _loose(root, "parent")
    broken.chmod(0o644)
    body = b"not a commit body\n"
    broken.write_bytes(zlib.compress(b"commit %d\x00" % len(body) + body))
    code, lines, errors = _candidate(root, monkeypatch, capsys, "child")
    child = git(root, "rev-parse", "child")
    assert (code, lines, errors) == (
        2,
        [],
        [f"{FAILED}{tip} {child}` exited 128; nothing is claimed."],
    )


def test_a_join_that_gives_no_tree_exits_2(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "alpha", {"app.txt": _text({3: "alpha line"})})
    _orphan(root, "lonely", {"own.txt": "own\n"})
    run: Callable[..., object] = subprocess.run

    def empty(command: object, *args: object, **kwargs: object) -> object:
        if isinstance(command, list) and "merge-tree" in command:
            return subprocess.CompletedProcess(command, 0, "", "")
        return run(command, *args, **kwargs)

    monkeypatch.setattr(subprocess, "run", empty)
    code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha")
    lonely = _candidate(root, monkeypatch, capsys, "lonely")
    monkeypatch.setattr(subprocess, "run", run)
    for name, result in (("alpha", (code, lines, errors)), ("lonely", lonely)):
        sha = git(root, "rev-parse", name)
        assert result == (
            2,
            [],
            [f"{FAILED}{_tip(root)} {sha}` exited 0; nothing is claimed."],
        )


def test_a_clone_with_no_identity_still_joins(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _apart(tmp_path)
    git(root, "config", "--unset", "user.name")
    git(root, "config", "--unset", "user.email")
    git(root, "config", "user.useConfigOnly", "true")
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("GIT_CONFIG_GLOBAL", str(tmp_path / "no-global-config"))
    monkeypatch.setenv("GIT_CONFIG_NOSYSTEM", "1")
    for name in ("AUTHOR", "COMMITTER"):
        monkeypatch.delenv(f"GIT_{name}_NAME", raising=False)
        monkeypatch.delenv(f"GIT_{name}_EMAIL", raising=False)
    monkeypatch.delenv("EMAIL", raising=False)
    code, lines, errors = _candidate(root, monkeypatch, capsys, *APART)
    assert (code, lines[:3], errors) == (0, [f"{name}: joins." for name in APART], [])


def _refused(base: str) -> str:
    return f"Hard Eng: the base {ascii(base)} names no branch; nothing was joined."


def test_an_empty_base_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "alpha", {"app.txt": _text({3: "alpha line"})})
    _branch(root, "stale", {"app.txt": _text({3: "stale line"})})
    code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha", base="")
    assert (code, lines, errors) == (2, [], [_refused("")])
    git(root, "push", "-q", "origin", "develop:main")
    origin = tmp_path / "origin.git"
    git(origin, "symbolic-ref", "HEAD", "refs/heads/main")
    _base_moves(root, {"app.txt": _text({3: "moved base line"})})
    for member in ("alpha", "stale"):
        code, lines, errors = _candidate(
            root, monkeypatch, capsys, member, base="origin/"
        )
        assert (code, lines, errors) == (2, [], [_refused("origin/")])


def _unsafe(name: str) -> str:
    return f"Hard Eng: {ascii(name)} holds a control or line-break character; nothing was joined."


def test_a_name_with_a_control_or_line_break_character_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "alpha", {"app.txt": _text({3: "alpha line"})})
    alpha = git(root, "rev-parse", "alpha")
    probes = [
        ("alpha\r", "develop"),
        ("bad\rname", "alpha"),
        ("alpha\x0bname", "alpha"),
        ("alpha\u2028name", "alpha"),
        (f"x\r{alpha}\r", "nonexistent"),
    ]
    probes += [(f"al{char}pha", "develop") for char in "\x00\t\n\x1f\x7f\x85\u2029"]
    for members in probes:
        code, lines, errors = _candidate(root, monkeypatch, capsys, *members)
        assert (code, lines, errors) == (2, [], [_unsafe(members[0])]), members
    code, lines, errors = _candidate(
        root, monkeypatch, capsys, "alpha", base="develop\r"
    )
    assert (code, lines, errors) == (2, [], [_unsafe("develop\r")])
    code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha \u00e9", "alpha")
    assert (code, errors) == (
        2,
        ["Hard Eng: Git cannot resolve alpha \u00e9; nothing was joined."],
    )


def test_two_members_for_one_commit_are_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _branch(root, "move", {"moved.txt": TEXT}, moves=(("app.txt", "moved.txt"),))
    _branch(root, "middle", {"app.txt": _text({12: "middle change"})})
    move = git(root, "rev-parse", "move")
    code, lines, errors = _candidate(
        root, monkeypatch, capsys, "move", "move", "middle"
    )
    same = f"Hard Eng: move and move name the same commit {move}; nothing was joined."
    assert (code, lines, errors) == (2, [], [same])
    code, lines, errors = _candidate(root, monkeypatch, capsys, "middle", "move", move)
    same = f"Hard Eng: move and {move} name the same commit {move}; nothing was joined."
    assert (code, lines, errors) == (2, [], [same])
