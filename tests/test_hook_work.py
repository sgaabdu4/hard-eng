"""`hook-work` runs the real hook command lines of a base tree, a head tree and a control, counts what they do and times them."""

import importlib.util
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from unittest import mock

import pytest
import update
from conftest import SOURCE, commit, git, init

import hook_work
import hook_work_case

FAKE_WORK = """
import json
import os
import re
import subprocess
import threading
from pathlib import Path

VERSION = "{version}"
BLOCK = {block}
EXIT = {exit_code}
REASON = "first line\\nlast reason line"


def work():
    {body}


def log(line):
    path = os.environ.get("FAKE_LOG")
    if path:
        with open(path, "a") as out:
            out.write(line + "\\n")


def reach_gates(root, words):
    if words[:1] not in (["stop"], ["pre-push"]) or os.environ.get("FAKE_SKIP_GATES"):
        return
    counted = "HOOK_WORK_OUT" in os.environ
    if os.environ.get("FAKE_TIMED_SKIP") and not counted:
        return
    missed = os.environ.get("FAKE_MISS_ONCE")
    if missed and counted and not Path(missed).exists():
        Path(missed).touch()
        return
    if not (Path(root) / "marker.txt").is_file():
        return
    store = os.environ.get("FAKE_NEEDS_STORE")
    if store:
        import tempfile

        if not (Path(tempfile.gettempdir()) / "hard-eng-tools" / store).is_file():
            print("Install missing native tools")
            return
    import gate_runner

    gate_runner.run_gates(() if os.environ.get("FAKE_ZERO_GATES") else ("security",))
    failing = os.environ.get("FAKE_GATE_FAIL")
    if os.environ.get("FAKE_GATE_FAIL_ON", VERSION) != VERSION:
        failing = None
    if os.environ.get("FAKE_TIMED_FAIL") and not counted:
        failing = os.environ["FAKE_TIMED_FAIL"]
    if failing and words[:1] == ["stop"]:
        print(json.dumps({{"decision": "block", "reason": "Failed gates: " + failing + "\\nFix the findings, then run the check again."}}))
        raise SystemExit(0)
    if failing:
        why = os.environ.get("FAKE_GATE_REASON")
        print("FAIL " + failing + (": " + why + ";" if why else " (exit 1;") + " elapsed 0.1s; limit 600s per command) @ .")
        raise SystemExit(1)
    if words[:1] == ["pre-push"]:
        print("PASS security (exit 0; elapsed 0.1s; limit 600s per command) @ .")
        if os.environ.get("FAKE_PACKAGES"):
            for package in ("apps/web", "apps/api")[0 if counted else 1 :]:
                print("PASS tests (exit 0; elapsed 0.1s; limit 600s per command) @ " + package)


def run(root, words, data):
    if os.environ.get("FAKE_TIMED_EXIT") in ("1", *words[:1]) and "HOOK_WORK_OUT" not in os.environ:
        return 1
    started = os.environ.get("FAKE_START_LOG")
    if started:
        with open(started, "a") as out:
            out.write(" ".join(words[:1]) + "\\n")
    work()
    reach_gates(root, words)
    where = os.environ.get("FAKE_TMP_LOG")
    if where:
        import tempfile

        with open(where, "a") as out:
            out.write(f"{{VERSION}} {{tempfile.gettempdir()}}\\n")
    head = os.environ.get("FAKE_ORIGIN_HEAD_LOG")
    if head:
        named = subprocess.run(
            ["git", "symbolic-ref", "refs/remotes/origin/HEAD"],
            cwd=root,
            capture_output=True,
            text=True,
        ).stdout.strip()
        with open(head, "a") as out:
            out.write(named + "\\n")
    remote = os.environ.get("FAKE_REMOTE_LOG")
    if remote:
        def sha(*words):
            return subprocess.run(
                ["git", *words], cwd=root, capture_output=True, text=True
            ).stdout.split()[:1]

        with open(remote, "a") as out:
            out.write(
                ("same" if sha("ls-remote", "origin", "develop") == sha("rev-parse", "develop") else "differs")
                + "\\n"
            )
    log(f"{{VERSION}} {{' '.join(words)}} tree={{Path(__file__).resolve().parents[1].name}} cwd={{Path.cwd().name}}")
    if words[:1] == ["stop"]:
        state = Path(root) / ".hard-eng" / "tick"
        state.parent.mkdir(exist_ok=True)
        before = state.read_text() if state.exists() else "none"
        log(f"stop-state {{before}}")
        state.write_text(before + "x")
        for label, reference in (("diff", "develop"), ("diff-remote", "origin/develop")):
            names = subprocess.run(
                ["git", "diff", "--name-only", reference + "..HEAD"],
                cwd=root,
                capture_output=True,
                text=True,
            ).stdout.split()
            log(label + " " + ",".join(sorted(names)))
        if BLOCK:
            print(json.dumps({{"decision": "block", "reason": REASON}}))
            return 0
        if not (Path(root) / "marker.txt").is_file():
            print("No changes since session base")
    if words[:1] == ["pre-push"]:
        for line in data.splitlines():
            assert len(line.split()) == 4, line
        if os.environ.get("FAKE_TIMED_LINE") and "HOOK_WORK_OUT" not in os.environ:
            print("No changes since session base")
        if os.environ.get("FAKE_RUN_TIME"):
            print(f"Pre-push verification: {{os.getpid()}}.5s")
        if os.environ.get("FAKE_OTHER_NUMBER"):
            print(f"{{3 if 'HOOK_WORK_OUT' in os.environ else 4}} findings")
    if words[:1] == ["session"]:
        return int(os.environ.get("FAKE_SESSION_EXIT", "0"))
    if EXIT:
        print("failing line one")
        print("failing last line")
    return EXIT
"""
FAKE_GATE_RUNNER = """def run_gate(name):
    return name


def run_gates(names):
    for name in names:
        run_gate(name)
"""
FAKE_DISPATCHER = """import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fakework

raise SystemExit(
    fakework.run(Path(__file__).resolve().parents[1], sys.argv[1:], sys.stdin.read())
)
"""
FAKE_GUARD = """import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fakework

json.load(sys.stdin)
fakework.work()
fakework.log("guard " + Path.cwd().name)
if fakework.os.environ.get("FAKE_GUARD_DENY"):
    print(json.dumps({"hookSpecificOutput": {"permissionDecision": "deny"}}))
"""
ADDED_WORK = {
    "calls": "len('x')",
    "imports": "import colorsys",
    "file opens": "open('marker.txt').close()",
    "process starts": "subprocess.run(['git', '--version'], capture_output=True)",
    "regex compiles": "re.compile('unique[0-9]+')",
}
CONTROL_NOISE = "if 'control' in os.getcwd():\n        import colorsys"
VERDICT = re.compile(
    r"^(\w[\w-]*): counts head <= base: (yes|no); CPU difference inside the control band: (yes|no)$"
)
OPTIONS = ("--samples", "2", "--runs", "1", "--count-runs", "2")


def write_hooks(
    root: Path,
    version: str,
    body: str = "pass",
    exit_code: int = 0,
    block: bool = False,
) -> str:
    hooks = root / ".hooks"
    hooks.mkdir(exist_ok=True)
    (hooks / "fakework.py").write_text(
        FAKE_WORK.format(version=version, body=body, exit_code=exit_code, block=block)
    )
    (hooks / "hard-eng.py").write_text(FAKE_DISPATCHER)
    (hooks / "polling.py").write_text(FAKE_GUARD)
    (hooks / "gate_runner.py").write_text(FAKE_GATE_RUNNER)
    return commit(root, version)


def hooks_repository(
    tmp_path: Path,
    body: str = "pass",
    exit_code: int = 0,
    block: bool = False,
    base_body: str = "pass",
    base_exit_code: int = 0,
    base_block: bool = False,
) -> tuple[Path, str, str]:
    root = tmp_path / "hooks-repository"
    init(root)
    base = write_hooks(root, "base", base_body, base_exit_code, base_block)
    head = write_hooks(root, "head", body, exit_code, block)
    return root, base, head


def case_repository(tmp_path: Path) -> Path:
    root = tmp_path / "case-repository"
    init(root)
    (root / "readme.txt").write_text("one\n")
    commit(root, "one")
    git(root, "branch", "-M", "develop")
    git(root, "switch", "-q", "-c", "work")
    (root / "marker.txt").write_text("two\n")
    commit(root, "two")
    return root


def command_line(
    source: Path, case: Path, base: str, head: str, *words: str
) -> list[str]:
    return [
        "--source",
        str(source),
        "--case",
        str(case),
        "--base",
        base,
        "--head",
        head,
        *OPTIONS,
        *words,
    ]


def run_command(
    capsys: pytest.CaptureFixture[str],
    source: Path,
    case: Path,
    base: str,
    head: str,
    *words: str,
) -> list[str]:
    assert hook_work.main(command_line(source, case, base, head, *words)) == 0
    return capsys.readouterr().out.splitlines()


def entry_lines(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], entry: str
) -> list[str]:
    """The output of one entry on the default fake hooks and case."""
    source, base, head = hooks_repository(tmp_path)
    return run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", entry
    )


def logged_run(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    entry: str,
    variable: str = "FAKE_LOG",
    body: str = "pass",
) -> list[str]:
    """The lines that the fake hooks wrote to the log named by `variable`, over the three sides of one entry."""
    log = tmp_path / "fake.log"
    monkeypatch.setenv(variable, str(log))
    source, base, head = hooks_repository(tmp_path, body)
    run_command(capsys, source, case_repository(tmp_path), base, head, "--entry", entry)
    return log.read_text().splitlines()


def verdicts(lines: list[str]) -> dict[str, tuple[str, str]]:
    return {
        match.group(1): (match.group(2), match.group(3))
        for line in lines
        if (match := VERDICT.match(line))
    }


def count_table(lines: list[str], entry: str) -> dict[str, list[int]]:
    """Each count row of one entry: base, head, control and noise."""
    rows: dict[str, list[int]] = {}
    inside = False
    for line in lines:
        if re.match(r"^[\w-]+: ", line):
            inside = line.startswith(f"{entry}: exit codes")
            continue
        numbers = re.match(r"^  ([a-z ]+?)\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)$", line)
        if inside and numbers:
            rows[numbers.group(1)] = [int(numbers.group(i)) for i in range(2, 6)]
    return rows


def test_zero_timed_passes_give_one_line_of_help(tmp_path: Path) -> None:
    source, base, head = hooks_repository(tmp_path)
    words = command_line(
        source, case_repository(tmp_path), base, head, "--entry", "session", "--runs", "0"
    )
    done = subprocess.run(
        [sys.executable, str(SOURCE / "hook_work.py"), *words],
        capture_output=True,
        text=True,
        check=False,
    )
    assert done.returncode == 1
    assert done.stderr.splitlines() == ["Hard Eng: --runs must be at least 1"]


def test_a_tree_against_its_own_copy_does_no_more_work(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, _ = hooks_repository(tmp_path)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, base, "--entry", "session"
    )
    assert verdicts(lines)["session"][0] == "yes", lines
    assert "  file opens by path:" not in lines


@pytest.mark.parametrize("counter", sorted(ADDED_WORK))
def test_one_more_of_a_counted_kind_gives_no_and_raises_its_own_row(
    counter: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path, ADDED_WORK[counter])
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    base_count, head_count = count_table(lines, "session")[counter][:2]
    assert head_count > base_count, lines
    if counter != "calls":
        assert verdicts(lines)["session"][0] == "no", lines
    if counter == "file opens":
        assert head_count == base_count + 1, lines
        assert "    'marker.txt': base 0, head 1, control 0" in lines


def test_the_control_names_a_temp_path_without_changing_counts(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    body = (
        "path = os.environ['TMPDIR'] + '/opened twice'\n"
        "    for _ in range(2 if '-control-case' in os.getcwd() else 1):\n"
        "        open(path, 'a').close()"
    )
    source, base, head = hooks_repository(tmp_path, body, base_body=body)
    case = case_repository(tmp_path)
    lines = run_command(capsys, source, case, base, head, "--entry", "session")
    assert "    temp '/opened twice': base 1, control 2" in lines
    unrecorded = hook_work.COUNTER.replace(
        "            _opened.append(args[0])", "            pass"
    )
    assert unrecorded != hook_work.COUNTER
    monkeypatch.setattr(hook_work, "COUNTER", unrecorded)
    bare = run_command(capsys, source, case, base, head, "--entry", "session")
    assert "  file opens by path:" not in bare
    assert count_table(lines, "session") == count_table(bare, "session")


def counts_answer(head: dict[str, int]) -> str:
    """`yes` or `no`: the counts verdict for a head of these counts against a base and a control of ten each."""
    counts = dict.fromkeys(hook_work.COUNTS, 10)
    held = {"base": [counts] * 2, "head": [head] * 2, "control": [counts] * 2}
    counted = {
        side: [{**run, "exit": 0, "outcome": "0", "failed gates": ""} for run in runs]
        for side, runs in held.items()
    }
    timing = hook_work.Timings([dict.fromkeys(hook_work.SIDES, 10.0)], 0.0)
    said = hook_work.verdict("session", counted, timing, None).split(";")[0]
    return "yes" if said.endswith("yes") else "no"


@pytest.mark.parametrize(
    "counter", ["imports", "file opens", "process starts", "regex compiles"]
)
def test_the_verdict_allows_no_extra_of_a_strict_counter(counter: str) -> None:
    counts = dict.fromkeys(hook_work.COUNTS, 10)
    assert counts_answer(counts) == "yes"
    assert counts_answer({**counts, counter: 11}) == "no"


def test_a_git_start_in_place_of_another_start_is_no_more_work() -> None:
    counts = dict.fromkeys(hook_work.COUNTS, 10)
    assert counts_answer({**counts, "git starts": 11}) == "yes"


def test_calls_may_differ_inside_the_spread_of_two_copies_of_the_base() -> None:
    def runs(*numbers: int) -> list[dict[str, int | str]]:
        return [
            {
                **dict.fromkeys(hook_work.COUNTS, 5),
                "calls": number,
                "exit": 0,
                "outcome": "0",
                "failed gates": "",
            }
            for number in numbers
        ]

    timing = hook_work.Timings([dict.fromkeys(hook_work.SIDES, 1.0)], 0.0)
    inside = {"base": runs(100, 160), "head": runs(130, 170), "control": runs(110, 150)}
    outside = {
        "base": runs(100, 110),
        "head": runs(400, 410),
        "control": runs(100, 112),
    }
    assert (
        hook_work.verdict("session", inside, timing, None).split(";")[0].endswith("yes")
    )
    assert (
        hook_work.verdict("session", outside, timing, None).split(";")[0].endswith("no")
    )


def test_a_module_imported_twice_counts_once(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    body = "import colorsys\n    del __import__('sys').modules['colorsys']\n    import colorsys"
    source, base, head = hooks_repository(tmp_path, body, base_body="import colorsys")
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    row = count_table(lines, "session")["imports"]
    assert row[0] == row[1], lines


def test_an_import_that_the_counter_itself_makes_still_counts(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path, "import atexit")
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    row = count_table(lines, "session")["imports"]
    assert row[1] == row[0] + 1, lines


def test_work_in_a_worker_thread_is_counted(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    body = "threading.Thread(target=lambda: [len('x') for _ in range(300)]).start()"
    source, base, head = hooks_repository(tmp_path, body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    base_calls, head_calls = count_table(lines, "session")["calls"][:2]
    assert head_calls - base_calls >= 300, lines


def test_work_in_a_child_python_process_is_counted(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    def child(code: str) -> str:
        return f"subprocess.run([__import__('sys').executable, '-c', '{code}'], check=True)"

    source, base, head = hooks_repository(
        tmp_path, child("import colorsys"), base_body=child("pass")
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    table = count_table(lines, "session")
    assert table["process starts"][1] == table["process starts"][0], lines
    assert table["imports"][1] == table["imports"][0] + 1, lines


def test_the_case_repository_is_left_as_it_was(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path)
    case = case_repository(tmp_path)

    def snapshot() -> tuple[list[tuple[str, int]], str]:
        files = sorted(
            (str(path), path.stat().st_mtime_ns)
            for path in case.rglob("*")
            if ".git" not in path.relative_to(case).parts
        )
        return files, git(case, "for-each-ref")

    before = snapshot()
    run_command(capsys, source, case, base, head, "--entry", "stop")
    assert snapshot() == before
    assert git(case, "status", "--porcelain") == ""


@pytest.mark.parametrize(
    ("entry", "line"),
    [
        ("session", "session claude"),
        ("stop", "stop claude"),
        ("pre-push", "pre-push"),
        ("guard", "guard"),
        ("guard-sibling", "guard"),
    ],
)
def test_each_entry_runs_the_command_line_of_the_hook_settings(
    entry: str,
    line: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    lines = logged_run(tmp_path, capsys, monkeypatch, entry)
    commands = {
        item.partition(" ")[2].split(" tree=")[0] for item in lines if " tree=" in item
    }
    guards = [item for item in lines if item.startswith("guard ")]
    allowed = {line} | ({"session claude"} if entry == "stop" else set())
    assert commands <= allowed, commands
    assert line in commands or guards, lines


def test_each_entry_names_a_command_line_that_the_hook_settings_or_launcher_holds() -> (
    None
):
    settings = json.loads((SOURCE / ".claude/settings.json").read_text())
    held = (
        "\n".join(
            hook["command"]
            for groups in settings["hooks"].values()
            for group in groups
            for hook in group["hooks"]
        )
        + (SOURCE / ".hooks/hook_launchers.py").read_text()
    )
    for name, entry in hook_work.ENTRIES.items():
        script, *arguments = entry.words
        assert f'{script}"{"".join(f" {word}" for word in arguments)}' in held, name


def test_the_hooks_run_from_the_tree_installed_in_their_own_clone(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    seen = {}
    for item in logged_run(tmp_path, capsys, monkeypatch, "session"):
        version, _, rest = item.partition(" ")
        tree = rest.split("tree=")[1].split(" ")[0]
        folder = rest.split("cwd=")[1]
        assert tree == folder, item
        seen.setdefault(version, set()).add(folder)
    assert set(seen) == {"base", "head"}
    assert all(name.endswith("-case") for names in seen.values() for name in names)


def test_every_clone_sees_the_same_changed_files_as_the_case(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    lines = logged_run(tmp_path, capsys, monkeypatch, "stop", body=ADDED_WORK["calls"])
    diffs = {item for item in lines if item.startswith("diff")}
    assert diffs == {"diff marker.txt", "diff-remote marker.txt"}


def test_the_session_folder_is_restored_before_each_run(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    lines = logged_run(tmp_path, capsys, monkeypatch, "stop")
    states = {item for item in lines if item.startswith("stop-state")}
    assert states == {"stop-state none"}, states


def test_each_clone_has_its_own_temp_folder(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    seen: dict[str, set[str]] = {}
    for item in logged_run(tmp_path, capsys, monkeypatch, "session", "FAKE_TMP_LOG"):
        version, _, folder = item.partition(" ")
        seen.setdefault(version, set()).add(folder)
    folders = [name for names in seen.values() for name in names]
    assert tempfile.gettempdir() not in folders, seen
    assert len(folders) == len(set(folders)) == 3, seen


def test_the_default_branch_of_every_clone_is_the_branch_of_the_install(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    lines = logged_run(tmp_path, capsys, monkeypatch, "session", "FAKE_ORIGIN_HEAD_LOG")
    assert set(lines) == {"refs/remotes/origin/develop"}


def test_the_remote_of_every_clone_holds_the_install_as_its_default_branch(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    lines = logged_run(tmp_path, capsys, monkeypatch, "session", "FAKE_REMOTE_LOG")
    assert set(lines) == {"same"}


def test_the_clone_path_holds_no_link(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    linked = tmp_path / "linked-temp"
    (tmp_path / "real-temp").mkdir()
    linked.symlink_to(tmp_path / "real-temp")
    monkeypatch.setenv("TMPDIR", str(linked))
    monkeypatch.setattr(tempfile, "tempdir", None)
    source, base, head = hooks_repository(tmp_path)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "stop"
    )
    assert "stop: exit codes base 0 head 0 control 0" in lines, lines


def test_uncommitted_hook_edits_are_not_measured(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, _, head = hooks_repository(tmp_path)
    edited = source / ".hooks/fakework.py"
    edited.write_text(
        edited.read_text().replace("    pass", "    open(__file__).close()")
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), head, "HEAD", "--entry", "session"
    )
    assert verdicts(lines)["session"][0] == "yes", lines


@pytest.mark.parametrize("entry", sorted(hook_work.ENTRIES))
def test_every_entry_runs_on_all_sides_with_the_same_outcome(
    entry: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lines = entry_lines(tmp_path, capsys, entry)
    assert verdicts(lines)[entry][0] == "yes", lines
    assert f"{entry}: exit codes base 0 head 0 control 0" in lines


@pytest.mark.parametrize(
    ("bases", "heads", "controls", "inside"),
    [
        ([10.0], [9.0], [10.2], True),
        ([10.0], [11.5], [11.9], True),
        ([10.0], [12.0], [11.9], False),
        ([10.0, 10.4], [10.1, 10.6], [10.2, 9.9], True),
        ([10.0, 10.4], [12.0, 12.3], [10.2, 9.9], False),
    ],
)
def test_the_cpu_difference_is_inside_the_band_of_two_copies_of_the_base(
    bases: list[float], heads: list[float], controls: list[float], inside: bool
) -> None:
    bests = [
        dict(zip(hook_work.SIDES, values, strict=True))
        for values in zip(bases, heads, controls, strict=True)
    ]
    band = hook_work.control_band(bases + controls, samples=1)
    assert hook_work.inside_band(hook_work.Timings(bests, band)) is inside


@pytest.mark.parametrize(("entry", "printed"), [("session", True), ("stop", False)])
def test_a_session_without_the_source_marker_says_that_the_update_start_was_not_measured(
    entry: str,
    printed: bool,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    lines = entry_lines(tmp_path, capsys, entry)
    said = [
        line
        for line in lines
        if line.startswith("  the background update start was not measured")
    ]
    assert len(said) == int(printed), lines
    assert not said or (
        ".hooks/hard-eng-source.json" in said[0] and "api.github.com" in said[0]
    ), said


def test_the_output_is_counts_then_cpu_then_one_verdict_line_per_entry(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path)
    lines = run_command(
        capsys,
        source,
        case_repository(tmp_path),
        base,
        head,
        "--entry",
        "session",
        "--entry",
        "stop",
    )
    first_count = next(
        i for i, line in enumerate(lines) if line.strip().startswith("calls")
    )
    first_cpu = next(i for i, line in enumerate(lines) if line.startswith("CPU"))
    first_verdict = next(i for i, line in enumerate(lines) if VERDICT.match(line))
    assert first_count < first_cpu < first_verdict
    assert [line.split(":")[0] for line in lines if VERDICT.match(line)] == [
        "session",
        "stop",
    ]


def test_a_module_file_added_to_the_hooks_folder_adds_no_call(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, _ = hooks_repository(tmp_path)
    (source / ".hooks/spare_one.py").write_text("")
    (source / ".hooks/spare_two.py").write_text("")
    head = commit(source, "two more modules")
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    base_calls, head_calls = count_table(lines, "session")["calls"][:2]
    assert head_calls == base_calls, lines
    assert verdicts(lines)["session"][0] == "yes", lines


def test_each_run_is_one_fresh_process_and_the_sides_take_turns(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    lines = logged_run(tmp_path, capsys, monkeypatch, "session")
    sides = [
        "control" if "control" in line.split("cwd=")[1] else line.split(" ")[0]
        for line in lines
    ]
    first, second, *_ = (hook_work.turn(number) for number in range(2))
    assert sides == [
        *hook_work.SIDES,
        *first,
        *second,
        *first,
        *second,
    ], sides


def test_the_installed_hook_modules_keep_their_compiled_files_valid(
    tmp_path: Path,
) -> None:
    source, base, _ = hooks_repository(tmp_path)
    tree, clone = tmp_path / "tree", tmp_path / "clone"
    init(clone)
    (clone / "readme.txt").write_text("one\n")
    commit(clone, "one")
    hook_work_case.extract_tree(source, base, tree)
    hook_work_case.install(clone, tree)
    script = clone / ".hooks/fakework.py"
    compiled = Path(importlib.util.cache_from_source(str(script)))
    stamp = int.from_bytes(compiled.read_bytes()[8:12], "little")
    assert stamp == int(script.stat().st_mtime)


@pytest.mark.parametrize(("entry", "kept"), [("pre-push", True), ("session", False)])
def test_a_pre_push_clone_keeps_the_source_marker_of_the_case(
    entry: str, kept: bool, tmp_path: Path
) -> None:
    source, base, _ = hooks_repository(tmp_path)
    case = case_repository(tmp_path)
    git(case, "switch", "-q", "develop")
    (case / ".hooks").mkdir()
    record = '{"revision": "case", "skills": ["kept"]}\n'
    (case / hook_work.SOURCE_MARKER).write_text(record)
    head = commit(case, "install")
    tree, clone = tmp_path / "tree", tmp_path / "clone"
    hook_work_case.extract_tree(source, base, tree)
    for skill in ("kept", "left"):
        (tree / ".agents/skills" / skill).mkdir(parents=True)
        (tree / ".agents/skills" / skill / "SKILL.md").write_text(f"# {skill}\n")
    hook_work_case.build_clone(
        case,
        tree,
        clone,
        "develop",
        head,
        head,
        None,
        hook_work.ENTRIES[entry].keeps_marker,
    )
    marker = clone / hook_work.SOURCE_MARKER
    assert marker.is_file() is kept
    assert not kept or marker.read_text() == record
    assert (clone / ".agents/skills/kept/SKILL.md").is_file()
    assert (clone / ".agents/skills/left").exists() is not kept


def test_each_tree_gets_an_empty_file_for_an_installed_path_only_the_other_holds(
    tmp_path: Path,
) -> None:
    base, head = tmp_path / "base", tmp_path / "head"
    files = {
        base: [".hooks/kept.py", ".agents/skills/he/old.md"],
        head: [".hooks/kept.py", ".hooks/added.py", ".agents/models.json"],
    }
    for tree, names in files.items():
        for name in names:
            (tree / name).parent.mkdir(parents=True, exist_ok=True)
            (tree / name).write_text("VALUE = 1\n")
    (head / ".hooks/__pycache__").mkdir()
    (head / ".hooks/__pycache__/kept.cpython.pyc").write_bytes(b"")
    hook_work_case.equal_installed_paths(base, head, hook_work.INSTALLED)
    assert (base / ".hooks/added.py").read_text() == ""
    assert Path(
        importlib.util.cache_from_source(str(base / ".hooks/added.py"))
    ).is_file()
    assert (head / ".agents/skills/he/old.md").read_text() == ""
    assert (head / ".hooks/kept.py").read_text() == "VALUE = 1\n"
    assert not (base / ".agents/models.json").exists()
    assert not (base / ".hooks/__pycache__/kept.cpython.pyc").exists()
    installed = hook_work.INSTALLED
    assert hook_work_case.installed_paths(
        base, installed
    ) == hook_work_case.installed_paths(head, installed)


def test_the_session_tree_gets_empty_hook_files_but_no_new_skill_folder(
    tmp_path: Path,
) -> None:
    root = tmp_path / "hooks-repository"
    init(root)
    base = write_hooks(root, "base")
    (root / ".hooks/added.py").write_text("VALUE = 1\n")
    (root / ".agents/skills/new").mkdir(parents=True)
    (root / ".agents/skills/new/SKILL.md").write_text("# new\n")
    head = commit(root, "head")
    scratch = tmp_path / "scratch"
    scratch.mkdir()
    hook_work.prepare_trees(root, {"base": base, "head": head}, scratch, ["session"])
    assert (scratch / "base-tree-hooks/.hooks/added.py").read_text() == ""
    assert not (scratch / "base-tree-hooks/.agents/skills/new").exists()


def test_a_skill_folder_that_became_a_link_gets_no_empty_file(tmp_path: Path) -> None:
    base, head = tmp_path / "base", tmp_path / "head"
    (base / ".agents/skills/x").mkdir(parents=True)
    (base / ".agents/skills/x/SKILL.md").write_text("# x\n")
    (head / ".agents/skills").mkdir(parents=True)
    (head / ".agents/skills/x").symlink_to("../skill-sources/x")
    hook_work_case.equal_installed_paths(base, head, hook_work.INSTALLED)
    assert (head / ".agents/skills/x").is_symlink()
    assert not (head / ".agents/skill-sources").exists()
    assert (base / ".agents/skills/x/SKILL.md").read_text() == "# x\n"


def test_a_submodule_skill_is_filled_from_the_source_checkout(tmp_path: Path) -> None:
    skill = tmp_path / "skill"
    init(skill)
    (skill / "skills/skill").mkdir(parents=True)
    (skill / "skills/skill/SKILL.md").write_text("# skill\n")
    (skill / "hooks").mkdir()
    (skill / "hooks/gate.sh").write_text("exit 0\n")
    commit(skill, "skill")
    source, _, _ = hooks_repository(tmp_path)
    git(
        source,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        str(skill),
        ".agents/skill-sources/skill",
    )
    (source / ".agents/skills").mkdir(parents=True)
    (source / ".agents/skills/skill").symlink_to("../skill-sources/skill/skills/skill")
    head = commit(source, "a submodule skill")
    tree = tmp_path / "tree"
    hook_work_case.extract_tree(source, head, tree)
    assert not (tree / ".agents/skills/skill").is_symlink()
    assert (tree / ".agents/skills/skill/SKILL.md").read_text() == "# skill\n"
    assert list(tree.rglob("gate.sh")) == []


@pytest.mark.parametrize("initialized", [True, False])
def test_a_missing_submodule_commit_names_the_step_that_gets_it(
    tmp_path: Path, initialized: bool
) -> None:
    source, _, _ = hooks_repository(tmp_path)
    folder = source if initialized else source / ".agents/skill-sources/empty"
    folder.mkdir(parents=True, exist_ok=True)
    missing = "1" * 40
    step = (
        f"git -C {folder} fetch origin {missing}"
        if initialized
        else "git submodule update --init"
    )
    with pytest.raises(ValueError, match=re.escape(step)):
        hook_work_case.unpack(folder, f"{missing}:skills/x", [], tmp_path / "tree")


def temp_folders(folder: Path) -> list[Path]:
    return sorted(folder.glob("hook-work-*"))


def test_a_run_that_fails_part_way_leaves_no_temp_folder(
    tmp_path: Path, own_temporary: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path)
    (source / ".hooks/broken.py").write_text("def broken(:\n")
    head = commit(source, "a module that does not compile")
    code = hook_work.main(
        command_line(
            source, case_repository(tmp_path), base, head, "--entry", "session"
        )
    )
    assert code == 1, capsys.readouterr()
    assert temp_folders(own_temporary) == []


def test_a_folder_that_does_not_vanish_at_the_first_try_is_removed_on_a_later_try(
    tmp_path: Path, own_temporary: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tries: list[object] = []

    def first_try_does_nothing(*arguments: object, **_options: object) -> object:
        tries.append(arguments)
        return None if len(tries) == 1 else mock.DEFAULT

    monkeypatch.setattr(
        shutil,
        "rmtree",
        mock.Mock(side_effect=first_try_does_nothing, wraps=shutil.rmtree),
    )
    source, base, head = hooks_repository(tmp_path)
    (source / ".hooks/broken.py").write_text("def broken(:\n")
    head = commit(source, "a module that does not compile")
    hook_work.main(
        command_line(
            source, case_repository(tmp_path), base, head, "--entry", "session"
        )
    )
    assert len(tries) > 1
    assert temp_folders(own_temporary) == []


@pytest.mark.parametrize(
    "stopper", [signal.SIGTERM, signal.SIGHUP, signal.SIGALRM, signal.SIGINT]
)
def test_a_run_that_is_stopped_by_a_signal_leaves_no_temp_folder(
    stopper: signal.Signals, tmp_path: Path
) -> None:
    temp = tmp_path / "temp"
    temp.mkdir()
    source, base, head = hooks_repository(tmp_path, body="import time; time.sleep(60)")
    run = subprocess.Popen(
        [
            sys.executable,
            "hook_work.py",
            *command_line(
                source, case_repository(tmp_path), base, head, "--entry", "session"
            ),
        ],
        cwd=SOURCE,
        env={**os.environ, "TMPDIR": str(temp)},
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    deadline = time.monotonic() + 120
    while not list(temp.glob("hook-work-*/session-head-case")):
        assert run.poll() is None and time.monotonic() < deadline
        time.sleep(0.2)
    os.kill(run.pid, stopper)
    run.wait(timeout=60)
    assert run.returncode != 0
    assert temp_folders(temp) == []


def test_no_shipped_hook_file_is_the_hook_work_command() -> None:
    shipped = update.scaffold_files(SOURCE)
    assert not {name for name in shipped if name.endswith("hook_work.py")}
    assert (SOURCE / "hook_work.py").is_file()


def test_the_command_runs_from_the_repository_root(tmp_path: Path) -> None:
    source, base, head = hooks_repository(tmp_path)
    result = subprocess.run(
        [
            sys.executable,
            "hook_work.py",
            *command_line(
                source, case_repository(tmp_path), base, head, "--entry", "session"
            ),
        ],
        capture_output=True,
        text=True,
        check=False,
        cwd=SOURCE,
    )
    assert result.returncode == 0, result.stderr
    assert verdicts(result.stdout.splitlines())["session"][0] == "yes"
