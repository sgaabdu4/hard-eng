"""The command hook refuses a landing, a skipped hook or a kill by name also when its guards fail, are too slow or do not load, and lets other work pass."""

import ast
import builtins
import json
import py_compile
import shutil
import subprocess
import sys
import time
from collections.abc import Callable, Iterator
from importlib import import_module
from importlib.util import cache_from_source
from os import defpath
from pathlib import Path

import pytest
import test_hook_skip
import test_polling
from conftest import SOURCE
from test_merge_given_text import GIVEN, KEPT, gitlab
from test_merge_refusal import REFUSED

LAND = "gh pr merge 5 --admin"
HOST_KEY = "hookSpecificOutput"
SKIP = "git push --no-verify"
HARMLESS = [
    "ls -la products",
    "git status",
    "git add a.py",
    "git push origin HEAD",
    "git merge --abort",
    "git commit -m 'merge the lists'",
    "gh pr view 5",
    "gh pr list --search merged",
    "kill 1234",
    "pgrep -f vite",
    "npm run build",
]


def rows(test: object) -> Iterator[str]:
    """The first value of each row of a parametrized test, without the rows that pass."""
    for mark in getattr(test, "pytestmark", []):
        for row in mark.args[1]:
            values = getattr(row, "values", row)
            if values[-1]:
                yield values[0]


HARMFUL = [
    *REFUSED,
    *GIVEN.values(),
    *KEPT.values(),
    *map(gitlab, GIVEN.values()),
    *rows(test_hook_skip.test_a_command_that_skips_a_git_hook_is_refused),
    *rows(test_polling.test_killing_by_name_is_refused),
]


def may_do_harm(command: str) -> bool:
    return bool(import_module("command_guard").may_do_harm(command))


def failure_answer(text: str, error: BaseException) -> str | None:
    answer = import_module("guard_failure").failure_answer(text, error)
    return None if answer is None else str(answer)


def bash(command: str) -> dict[str, object]:
    return {"tool_name": "Bash", "tool_input": {"command": command}, "cwd": "."}


def antigravity(command: str) -> dict[str, object]:
    return {"toolCall": {"name": "run_command", "args": {"CommandLine": command}}}


def test_each_command_that_a_guard_refuses_holds_a_word_that_says_so() -> None:
    assert len(HARMFUL) > 200
    assert [command for command in HARMFUL if not may_do_harm(command)] == []


@pytest.mark.parametrize("command", HARMLESS)
def test_work_with_no_such_word_passes_when_the_guards_fail(command: str) -> None:
    assert not may_do_harm(command)
    assert failure_answer(json.dumps(bash(command)), SystemError()) is None


@pytest.mark.parametrize(
    ("name", "said"),
    [
        ("OutOfTimeError", "did not finish reading this command in time"),
        ("SystemError", "failed on this command (SystemError)"),
        ("ImportError", "failed on this command (ImportError)"),
    ],
)
def test_a_failure_names_its_cause_to_each_host(name: str, said: str) -> None:
    guard = import_module("command_guard")
    error = getattr(guard, name, None) or getattr(builtins, name)
    answer = json.loads(str(failure_answer(json.dumps(bash(LAND)), error())))
    assert said in answer["hookSpecificOutput"]["permissionDecisionReason"]
    answer = json.loads(str(failure_answer(json.dumps(antigravity(LAND)), error())))
    assert answer["decision"] == "deny" and said in answer["reason"]


@pytest.mark.parametrize(
    ("error", "command", "said"),
    [
        ("OutOfTimeError", LAND, "the machine is busy: run it again"),
        ("SystemError", LAND, "a file in .hooks is broken: restore it, or tell the"),
    ],
)
def test_a_refusal_names_the_way_on(error: str, command: str, said: str) -> None:
    guard = import_module("command_guard")
    kind = getattr(guard, error, None) or getattr(builtins, error)
    assert said in str(failure_answer(json.dumps(bash(command)), kind()))


def test_a_payload_that_cannot_be_read_is_judged_by_its_text() -> None:
    assert failure_answer("[" * 100_000 + LAND, RecursionError())
    assert failure_answer("[" * 100_000, RecursionError()) is None
    cut = json.dumps({"toolCall": {"args": {"CommandLine": f"cd x\n{LAND}"}}})[:-1]
    assert json.loads(str(failure_answer(cut, ValueError())))["decision"] == "deny"


CALL = json.dumps(bash(f"cd x\n{LAND}")).encode()
UNREADABLE = {
    "cut off": CALL[:-1],
    "more text": CALL + b" x",
    "a byte order mark": b"\xef\xbb\xbf" + CALL,
    "a long number": CALL[:-1] + b', "n": ' + b"1" * 5000 + b"}",
    "a byte that is no text": CALL[:-1] + b', "n": "\xff"}',
    "quotes of a text": CALL.replace(b"cd x", b"echo \xe2\x80\x9d"),
    "a tab between words": CALL[:-1].replace(b" ", rb"\t"),
    "letters as numbers": CALL[:-1].replace(b"merge", rb"m\u0065rge"),
    "two bytes a letter": CALL.decode().encode("utf-16-le"),
    "four bytes a letter": CALL.decode().encode("utf-32-le"),
}


@pytest.mark.parametrize("text", UNREADABLE.values(), ids=UNREADABLE)
@pytest.mark.parametrize("encoding", ["utf-8:strict", "cp1252"])
def test_a_call_that_cannot_be_decoded_is_refused(text: bytes, encoding: str) -> None:
    done = subprocess.run(
        [sys.executable, str(SOURCE / ".hooks" / "polling.py")],
        input=text,
        capture_output=True,
        env={"PATH": defpath, "PYTHONIOENCODING": encoding},
        check=False,
        timeout=20,
    )
    assert b'"deny"' in done.stdout


@pytest.mark.parametrize("encoding", ["utf-8", "utf-16-le", "utf-16-be", "utf-32-le"])
def test_a_call_that_cannot_be_read_gets_the_answer_form_of_its_host(
    encoding: str,
) -> None:
    for call, form in ((antigravity(LAND), "decision"), (bash(LAND), HOST_KEY)):
        text = json.dumps(call)[:-1].encode(encoding).decode("utf-8", "replace")
        assert next(iter(json.loads(str(failure_answer(text, ValueError()))))) == form


@pytest.mark.parametrize("command", HARMLESS)
def test_a_cut_call_of_harmless_work_passes(command: str) -> None:
    for call in (bash(command), antigravity(command)):
        for cut in (json.dumps(call)[:-1], json.dumps(call, indent=1)[:-1]):
            assert failure_answer(cut, ValueError()) is None


@pytest.mark.parametrize(
    "command", ["gh pr {mer,}ge 5", "gh pr $x 5", 'gh pr {"x",y} 5']
)
def test_a_shell_mark_in_a_cut_call_still_counts(command: str) -> None:
    for call in (bash(command), antigravity(command)):
        assert failure_answer(json.dumps(call)[:-1], ValueError())


def test_a_call_that_is_cut_off_blames_no_file() -> None:
    cut = json.dumps(bash(LAND))[:-1]
    with pytest.raises(json.JSONDecodeError) as caught:
        json.loads(cut)
    said = str(failure_answer(cut, caught.value))
    assert "could not read this call" in said and "is broken" not in said


@pytest.fixture
def hooks(tmp_path: Path) -> Path:
    folder = tmp_path / ".hooks"
    shutil.copytree(
        SOURCE / ".hooks", folder, ignore=shutil.ignore_patterns("__pycache__")
    )
    return folder


def ask(hooks: Path, command: str, agy: bool = False) -> str:
    done = subprocess.run(
        [sys.executable, str(hooks / "polling.py")],
        input=json.dumps(antigravity(command) if agy else bash(command)),
        capture_output=True,
        text=True,
        check=False,
        timeout=20,
    )
    if not done.stdout:
        return ""
    answer = json.loads(done.stdout)
    if agy:
        assert answer["decision"] == "deny"
        return str(answer["reason"])
    return str(answer[HOST_KEY]["permissionDecisionReason"])


ERRORS = {
    "an error with no handler": ("raise SystemError('x')", "(SystemError)"),
    "a value error": ("raise ValueError('x')", "(ValueError)"),
    "too deep": ("raise RecursionError", "(RecursionError)"),
    "a missing name": ("from typing import nothing_here", "(ImportError)"),
    "text that is no code": ("<<<<<<< HEAD", ".hooks/merge_guard.py is broken"),
    "no end": ("while True: pass", "in time"),
}


@pytest.mark.parametrize(("line", "said"), ERRORS.values(), ids=ERRORS)
def test_a_guard_that_fails_refuses_the_command(
    hooks: Path, line: str, said: str
) -> None:
    for name in ("merge_guard.py", "hook_skip.py"):
        (hooks / name).write_text(f"{line}\n")
    started = time.monotonic()
    assert said in ask(hooks, LAND)
    assert time.monotonic() - started < 4.8
    assert ask(hooks, "git status") == ""


@pytest.mark.parametrize(
    ("line", "command", "refused"),
    [
        ("OLD: nothing_here | None = None", LAND, True),
        ("OLD: nothing_here | None = None", "pkill node", True),
        ("OLD: nothing_here | None = None", "gh pr view 5", False),
        ("import nothing_here", LAND, True),
        ("import nothing_here", "IFS=$'\\n'; ls", True),
        ("import nothing_here", SKIP, True),
        ("import nothing_here", "git merge --abort", False),
    ],
)
def test_guards_that_do_not_load_refuse_the_command_and_name_the_python(
    hooks: Path, line: str, command: str, refused: bool
) -> None:
    entry = hooks / "hard-eng.py"
    entry.write_text(entry.read_text().replace("(3, 12)", "(3, 99)", 1))
    with (hooks / "command_guard.py").open("a") as guard:
        guard.write(f"\n{line}\n")
    said = ask(hooks, command)
    assert ("needs Python 3.99 or later" in said) is refused
    assert bool(said) is refused
    assert ("for this app and restart it" in said) is refused
    assert ("Write it without" in said) is ("$'" in command)


def cut_before(mark: str) -> Callable[[Path], None]:
    def cut(hooks: Path) -> None:
        guard = hooks / "command_guard.py"
        guard.write_text(guard.read_text().partition(mark)[0])

    return cut


def cut_compiled(hooks: Path) -> None:
    guard = str(hooks / "command_guard.py")
    py_compile.compile(guard, doraise=True)
    compiled = Path(cache_from_source(guard))
    compiled.write_bytes(compiled.read_bytes()[:2000])


def raising(line: str, names: tuple[str, ...]) -> Callable[[Path], None]:
    def fail(hooks: Path) -> None:
        for name in names:
            with (hooks / name).open("a") as guard:
                guard.write(f"\n{line}\n")

    return fail


def older_guard(hooks: Path) -> None:
    """A command guard with no list of harmful words beside a guard that does not load."""
    guard = hooks / "command_guard.py"
    guard.write_text(guard.read_text().replace("def may_do_harm", "def older"))
    raising("raise SystemError", ("merge_guard.py", "production_scan.py"))(hooks)


LOAD = ("command_guard.py",)
BROKEN: dict[str, tuple[Callable[[Path], None], str]] = {
    "an empty guard module": (cut_before('"""'), ".hooks/command_guard.py is broken"),
    "a guard module that ends early": (
        cut_before("def may_do_harm"),
        ".hooks/command_guard.py is broken",
    ),
    "an older guard module": (older_guard, "(SystemError)"),
    "a cut compiled file": (cut_compiled, "remove the folder .hooks/__pycache__"),
    "a system error at the load": (raising("raise SystemError", LOAD), "(SystemError)"),
    "a file error at the load": (raising("raise OSError", LOAD), "(OSError)"),
    "an attribute error at the load": (raising("str.x", LOAD), "(AttributeError)"),
    "no memory at the load": (raising("raise MemoryError", LOAD), "(MemoryError)"),
    "a stop at the load": (
        raising("raise KeyboardInterrupt", LOAD),
        "(KeyboardInterrupt)",
    ),
    "an exit at the load": (raising("raise SystemExit", LOAD), "(SystemExit)"),
    "an exit in a guard": (
        raising("raise SystemExit", ("merge_guard.py",)),
        "(SystemExit)",
    ),
}


@pytest.mark.parametrize(("break_it", "said"), BROKEN.values(), ids=BROKEN)
@pytest.mark.parametrize("agy", [False, True], ids=["claude", "antigravity"])
def test_a_guard_module_that_is_broken_in_any_way_refuses_the_command(
    hooks: Path, break_it: Callable[[Path], None], said: str, agy: bool
) -> None:
    break_it(hooks)
    for command in (LAND, SKIP):
        assert said in ask(hooks, command, agy)
    assert ask(hooks, "git status", agy) == ""


@pytest.mark.parametrize("name", ["command_guard.py", "merge_guard.py"])
def test_a_missing_entry_file_does_not_end_the_answer(hooks: Path, name: str) -> None:
    (hooks / "hard-eng.py").unlink()
    raising("raise SystemError", (name,))(hooks)
    for command in (LAND, SKIP):
        assert f".hooks/{name} is broken" in ask(hooks, command)
    assert ask(hooks, "git status") == ""


def slow_answer(hooks: Path) -> None:
    """The clock would run out while the hook writes its answer."""
    guard = hooks / "command_guard.py"
    text = guard.read_text().replace("TIME_LIMIT = 3.5", "TIME_LIMIT = 0.3")
    later = (
        "\ndef deny(*given, plain=deny):\n    import time\n\n"
        "    time.sleep(0.6)\n    return plain(*given)\n"
    )
    guard.write_text(text + later)


def test_the_clock_does_not_end_the_answer_of_a_failure(hooks: Path) -> None:
    slow_answer(hooks)
    (hooks / "merge_guard.py").write_text("raise SystemError\n")
    assert "(SystemError)" in ask(hooks, LAND)


def test_the_clock_does_not_end_the_answer_of_the_worktree_guard(hooks: Path) -> None:
    slow_answer(hooks)
    (hooks / "worktree_guard.py").write_text(
        "def judge(*given):\n    raise SystemError\n"
    )
    assert "Worktree guard failed" in ask(hooks, "cd x && ls " + "a " * 1500)


def test_a_slow_command_is_refused_before_the_host_stops_the_hook() -> None:
    started = time.monotonic()
    assert "in time" in ask(SOURCE / ".hooks", "gh -a " * 16_000 + f"create; {LAND}")
    assert time.monotonic() - started < 4.8


@pytest.mark.parametrize("name", ["polling", "command_guard", "guard_failure"])
def test_the_modules_that_answer_an_old_python_load_there(name: str) -> None:
    """Python 3.9 reads an annotation when it loads a module, and it knows no `|` between types."""
    tree = ast.parse(
        (SOURCE / ".hooks" / f"{name}.py").read_text(), feature_version=(3, 9)
    )
    if any(
        isinstance(node, ast.ImportFrom) and node.module == "__future__"
        for node in tree.body
    ):
        return
    notes = [node.annotation for node in tree.body if isinstance(node, ast.AnnAssign)]
    for node in ast.walk(tree):
        if isinstance(node, ast.FunctionDef):
            given = [node.returns, *(each.annotation for each in node.args.args)]
            notes += [note for note in given if note is not None]
    assert not [
        part.lineno
        for note in notes
        for part in ast.walk(note)
        if isinstance(part, ast.BinOp)
    ]


def test_a_guard_module_that_does_not_load_leaves_a_short_list_of_words(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setitem(sys.modules, "command_guard", None)

    def refused(command: str) -> bool:
        return failure_answer(json.dumps(bash(command)), ImportError()) is not None

    assert [command for command in HARMFUL if not refused(command)] == []
    assert [command for command in HARMLESS if refused(command)] == []
    call = {"tool_input": {"command": "ls", "description": "run the glab tests"}}
    assert failure_answer(json.dumps(call), ImportError()) is None
