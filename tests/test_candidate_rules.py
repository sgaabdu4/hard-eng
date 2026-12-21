"""The result of one join and the line of one member, from stand-in exit codes and from real `git merge` runs (#1401)."""

import itertools
import subprocess
from collections import Counter
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import git
from test_candidate import (
    FAILED,
    LIMIT,
    NO_HISTORY,
    _alpha_holds_other_root,
    _base_moves,
    _branch,
    _candidate,
    _loose,
    _orphan,
    _project,
    _text,
    _tip,
    _with_alpha,
)

SPLIT = (("d/a.txt", "x/a.txt"), ("d/b.txt", "y/b.txt"))
Merge = tuple[str, str, list[str]]


def _real_merge(oracle: Path, ours: str, member: str) -> Merge:
    git(oracle, "checkout", "-qf", "--detach", ours)
    done = subprocess.run(
        ["git", "merge", "-q", "--no-edit", member],
        cwd=oracle,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode == 0:
        return "joined", git(oracle, "rev-parse", "HEAD"), []
    files = git(oracle, "diff", "--name-only", "--diff-filter=U").splitlines()
    subprocess.run(["git", "merge", "--abort"], cwd=oracle, check=False)
    if done.returncode == 128 and "unrelated histories" in done.stderr:
        return "none", "", []
    assert done.returncode == 1, done.stderr
    return "conflict", "", files


def _files(names: list[str]) -> str:
    return f"Files: {', '.join(names)}." if names else "Git names no file."


def _real_lines(
    oracle: Path, tip: str, order: tuple[str, ...], merges: dict[tuple[str, ...], Merge]
) -> tuple[list[str], int]:
    head = tip
    joined: list[str] = []
    lines: list[str] = []
    for name in order:
        key = (*joined, name)
        if key not in merges:
            merges[key] = _real_merge(oracle, head, name)
        first, merged, files = merges[key]
        if first == "joined":
            head = merged
            joined.append(name)
            lines.append(f"{name}: joins.")
            continue
        if (name,) not in merges:
            merges[(name,)] = _real_merge(oracle, tip, name)
        skipped: Merge = ("none", "", [])
        second, _, base_files = skipped if first == "none" else merges[(name,)]
        if second == "none":
            lines.append(NO_HISTORY.format(name))
        elif second == "conflict":
            lines.append(
                f"{name}: does not join the base develop at {tip[:12]}; rebase it onto the base. {_files(base_files)}"
            )
        else:
            lines.append(
                f"{name}: does not join after {', '.join(joined)}. {_files(files)}"
            )
    tree = git(oracle, "rev-parse", f"{head}^{{tree}}")
    members = ", ".join(joined) or "none"
    lines += [f"Candidate: base {tip}, tree {tree}, members {members}.", LIMIT]
    return lines, 0 if len(joined) == len(order) else 1


def test_every_order_of_members_gives_the_line_of_a_real_git_merge(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    git(root, "config", "merge.directoryRenames", "conflict")
    _base_moves(root, {"d/a.txt": "a\n", "d/b.txt": "b\n"})
    _branch(root, "dual", {"app.txt": _text({3: "dual line"}), "notes.txt": "dual\n"})
    tip = _base_moves(root, {"app.txt": _text({3: "moved base line"})})
    _branch(root, "first", {"notes.txt": "first notes\n"})
    _orphan(root, "lonely", {"own.txt": "own\n"})
    _branch(root, "split", {}, moves=SPLIT)
    _branch(root, "add_in_d", {"d/c.txt": "c\n", "notes.txt": "add notes\n"})
    _branch(root, "lower", {"app.txt": _text({12: "lower line"})})
    upper: dict[str, str | None] = {
        "app.txt": _text({12: "lower line", 13: "upper line"})
    }
    _branch(root, "upper", upper, start="lower")
    _branch(root, "unrelated", {"unrelated.txt": "unrelated\n"})
    oracle = tmp_path / "oracle"
    subprocess.run(["git", "clone", "-q", str(root), str(oracle)], check=True)
    git(oracle, "config", "merge.directoryRenames", "conflict")
    git(oracle, "config", "user.name", "Oracle")
    git(oracle, "config", "user.email", "oracle@example.invalid")
    names = ("dual", "first", "lonely", "split", "add_in_d")
    for name in (*names, "lower", "upper", "unrelated"):
        git(oracle, "branch", "-q", name, f"origin/{name}")
    rows = [*itertools.permutations(names, 3), ("lower", "unrelated", "upper")]
    merges: dict[tuple[str, ...], Merge] = {}
    for order in rows:
        code, lines, errors = _candidate(root, monkeypatch, capsys, *order)
        expected, real_code = _real_lines(oracle, tip, order, merges)
        assert (lines, errors, code) == (expected, [], real_code), order
    assert len(rows) == 61


def test_a_folder_split_against_a_new_file_in_the_old_folder_does_not_join(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setenv("GIT_CONFIG_NOSYSTEM", "1")
    root = _project(tmp_path / "members")
    _base_moves(root, {"d/a.txt": "a\n", "d/b.txt": "b\n"})
    _branch(root, "split", {}, moves=SPLIT)
    _branch(root, "add_in_d", {"d/c.txt": "c\n"})
    code, lines, _ = _candidate(root, monkeypatch, capsys, "split", "add_in_d")
    assert (lines[:2], code) == (
        ["split: joins.", "add_in_d: does not join after split. Git names no file."],
        1,
    )
    git(root, "config", "merge.directoryRenames", "conflict")
    code, lines, _ = _candidate(root, monkeypatch, capsys, "add_in_d", "split")
    assert (lines[:2], code) == (
        ["add_in_d: joins.", "split: does not join after add_in_d. Git names no file."],
        1,
    )
    root = _project(tmp_path / "base")
    git(root, "config", "merge.directoryRenames", "conflict")
    _base_moves(root, {"d/a.txt": "a\n", "d/b.txt": "b\n"})
    _branch(root, "add_in_d", {"d/c.txt": "c\n"})
    _branch(root, "alpha", {"app.txt": _text({3: "alpha line"})})
    both: dict[str, str | None] = {"d/c.txt": "c\n", "app.txt": _text({3: "both line"})}
    _branch(root, "add_and_edit", both)
    tip = _base_moves(root, {}, SPLIT)
    base_line = f"does not join the base develop at {tip[:12]}; rebase it onto the base. Git names no file."
    code, lines, _ = _candidate(root, monkeypatch, capsys, "add_in_d")
    tree = git(root, "rev-parse", f"{tip}^{{tree}}")
    assert (lines, code) == (
        [
            f"add_in_d: {base_line}",
            f"Candidate: base {tip}, tree {tree}, members none.",
            LIMIT,
        ],
        1,
    )
    code, lines, _ = _candidate(root, monkeypatch, capsys, "alpha", "add_and_edit")
    assert (lines[:2], code) == (["alpha: joins.", f"add_and_edit: {base_line}"], 1)


Result = tuple[int, str]


def test_each_result_of_one_join_comes_from_the_exit_codes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _with_alpha(tmp_path)
    _branch(root, "gamma", {"notes.txt": "gamma notes\n"})
    _orphan(root, "lonely", {"own.txt": "own\n"})
    tip = _tip(root)
    tree = git(root, "rev-parse", f"{tip}^{{tree}}")
    stand_in: dict[str, list[Result | None]] = {}
    calls: Counter[str] = Counter()
    run: Callable[..., object] = subprocess.run

    def answer(command: object, *args: object, **kwargs: object) -> object:
        if isinstance(command, list) and command[1] in ("merge-tree", "merge-base"):
            word = str(command[1])
            calls[word] += 1
            given = stand_in[word].pop(0) if stand_in.get(word) else None
            if given is not None:
                return subprocess.CompletedProcess(command, given[0], given[1], "")
        return run(command, *args, **kwargs)

    base = f"does not join the base develop at {tip[:12]}; rebase it onto the base."
    lines_of: list[tuple[str, list[Result], list[Result], str, tuple[int, int]]] = [
        ("alpha", [], [], "alpha: joins.", (2, 0)),
        (
            "alpha",
            [(1, f"{tree}\0app.txt\0"), (0, f"{tree}\0")],
            [],
            "alpha: does not join after gamma. Files: app.txt.",
            (3, 0),
        ),
        (
            "alpha",
            [(1, f"{tree}\0"), (0, f"{tree}\0")],
            [],
            "alpha: does not join after gamma. Git names no file.",
            (3, 0),
        ),
        (
            "alpha",
            [(1, f"{tree}\0notes.txt\0"), (1, f"{tree}\0app.txt\0")],
            [],
            f"alpha: {base} Files: app.txt.",
            (3, 0),
        ),
        (
            "alpha",
            [(1, f"{tree}\0"), (1, f"{tree}\0")],
            [],
            f"alpha: {base} Git names no file.",
            (3, 0),
        ),
        (
            "alpha",
            [(1, f"{tree}\0app.txt\0"), (128, "")],
            [(1, "")],
            NO_HISTORY.format("alpha"),
            (3, 1),
        ),
        (
            "alpha",
            [(1, f"{tree}\0"), (128, "")],
            [(1, "")],
            NO_HISTORY.format("alpha"),
            (3, 1),
        ),
        ("lonely", [], [], NO_HISTORY.format("lonely"), (2, 1)),
    ]
    monkeypatch.setattr(subprocess, "run", answer)
    for member, trees, bases, line, counts in lines_of:
        stand_in.update({"merge-tree": [None, *trees], "merge-base": [*bases]})
        calls.clear()
        code, lines, errors = _candidate(root, monkeypatch, capsys, "gamma", member)
        assert (
            lines[:2],
            errors,
            code,
            (calls["merge-tree"], calls["merge-base"]),
        ) == (
            ["gamma: joins.", line],
            [],
            0 if line.endswith("joins.") else 1,
            counts,
        ), line
    failures: list[tuple[str, list[Result], list[Result], int, int]] = [
        ("alpha", [(128, "")], [], 128, 1),
        ("alpha", [(128, "")], [(1, f"{tip}\n")], 128, 1),
        ("alpha", [(128, "")], [(255, "")], 128, 1),
        ("alpha", [(128, "")], [(0, "")], 128, 1),
        ("alpha", [(129, "")], [], 129, 0),
        ("lonely", [(129, "")], [], 129, 0),
        ("alpha", [(0, "")], [], 0, 0),
        ("alpha", [(1, "\0app.txt\0")], [], 1, 0),
        ("alpha", [(2, f"{tree}\0")], [], 2, 0),
    ]
    for member, trees, bases, exit_code, merge_bases in failures:
        stand_in.update({"merge-tree": [None, *trees], "merge-base": [*bases]})
        calls.clear()
        code, lines, errors = _candidate(root, monkeypatch, capsys, "gamma", member)
        sha = git(root, "rev-parse", member)
        assert (code, lines, len(errors), calls["merge-base"]) == (
            2,
            [],
            1,
            merge_bases,
        )
        assert errors[0].startswith(FAILED), errors
        assert errors[0].endswith(f" {sha}` exited {exit_code}; nothing is claimed.")


def test_a_damaged_object_after_history_shared_through_an_earlier_member_exits_2(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    _alpha_holds_other_root(root)
    _branch(root, "beta", {"b.txt": "beta\n"}, start="other-root")
    code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha", "beta")
    assert (lines[:2], errors, code) == (["alpha: joins.", "beta: joins."], [], 0)
    beta = git(root, "rev-parse", "beta")
    damaged = _loose(root, "beta^{tree}")
    damaged.unlink()
    for _ in range(2):
        code, lines, errors = _candidate(root, monkeypatch, capsys, "alpha", "beta")
        assert (code, lines, len(errors)) == (2, [], 1)
        assert errors[0].startswith(FAILED), errors
        assert errors[0].endswith(f" {beta}` exited 128; nothing is claimed.")
        damaged.write_bytes(b"corrupt")
