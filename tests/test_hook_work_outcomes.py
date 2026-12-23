"""`hook-work` gives a verdict only from runs that did the hook's work: equal ends on every side, gate runs for the entries that run gates, and timed runs that end as the counted runs did."""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import gate_times
import pytest
import tool_setup
from conftest import SOURCE, commit, git, init
from test_hook_work import (
    CONTROL_NOISE,
    case_repository,
    command_line,
    count_table,
    entry_lines,
    hooks_repository,
    logged_run,
    run_command,
    verdicts,
)

import hook_work
import hook_work_case


@pytest.mark.parametrize(("exit_code", "block"), [(1, False), (0, True)])
def test_a_head_with_another_outcome_gets_no_verdict_and_its_last_line(
    exit_code: int,
    block: bool,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    source, base, head = hooks_repository(tmp_path, exit_code=exit_code, block=block)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "stop"
    )
    assert verdicts(lines) == {}
    assert any(
        line.startswith("stop: no verdict, the outcomes differ") for line in lines
    )
    expected = "failing last line" if exit_code else "last reason line"
    assert f"  head output ends: {expected}" in lines, lines


def test_a_crash_of_the_head_shows_the_last_line_of_its_traceback(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(tmp_path, "import no_such_module")
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    assert any(
        line.startswith("  head output ends: ModuleNotFoundError") for line in lines
    ), lines


STOP_ONLY = "if __import__('sys').argv[1:2] == ['stop']: "
TRACEBACK_REASON = "Traceback (most recent call last):\\nAttributeError: boom"


@pytest.mark.parametrize(
    ("body", "failing", "last_line"),
    [
        (STOP_ONLY + "raise RuntimeError('boom')", True, "RuntimeError: boom"),
        (
            STOP_ONLY + "print('CHECK progress'); raise RuntimeError('boom')",
            True,
            "RuntimeError: boom",
        ),
        (
            f"global REASON; REASON = '{TRACEBACK_REASON}'",
            False,
            "AttributeError: boom",
        ),
    ],
    ids=["exit-1", "progress-first", "block-reason"],
)
def test_a_head_that_crashes_where_the_base_ends_the_same_way_gets_no_verdict(
    body: str,
    failing: bool,
    last_line: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    source, base, head = hooks_repository(
        tmp_path,
        body,
        exit_code=int(failing),
        block=not failing,
        base_exit_code=int(failing),
        base_block=not failing,
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "stop"
    )
    assert verdicts(lines) == {}, lines
    assert any(
        line.startswith("stop: no verdict, the outcomes differ") for line in lines
    ), lines
    assert f"  head output ends: {last_line}" in lines, lines


def test_a_stop_that_finds_nothing_to_check_gets_no_verdict(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, _ = hooks_repository(tmp_path)
    case = case_repository(tmp_path)
    git(case, "rm", "-q", "marker.txt")
    git(case, "commit", "-qm", "no change")
    lines = run_command(capsys, source, case, base, base, "--entry", "stop")
    assert any(
        line.startswith("stop: no verdict, the runs did not reach the gates")
        for line in lines
    ), lines
    assert verdicts(lines) == {}


def test_two_copies_of_the_base_that_disagree_give_no_verdict(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, base, head = hooks_repository(
        tmp_path, CONTROL_NOISE, base_body=CONTROL_NOISE
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    assert any(
        line.startswith(
            "session: no verdict, two copies of the base disagree on imports"
        )
        for line in lines
    ), lines
    assert any("colorsys" in line and "base 0, control " in line for line in lines)


def test_refused_pre_push_still_names_control_opens(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("FAKE_GATE_FAIL", "security")
    body = "if '-control-case' in os.getcwd(): open('report', 'a').close()"
    source, base, head = hooks_repository(tmp_path, body, base_body=body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "pre-push"
    )
    assert no_verdict_line(lines, "pre-push", "the hook did not pass")
    assert "    'report': base 0, control 1" in lines


@pytest.mark.parametrize("phase", ["counted", "timed"])
def test_unlike_endings_still_name_head_opens(
    phase: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    change = """seen = Path(os.environ['TMPDIR']) / 'seen'
    if 'HOOK_WORK_OUT' in os.environ and not seen.exists():
        seen.mkdir()
        print('first count')"""
    if phase == "timed":
        change = "if 'HOOK_WORK_OUT' not in os.environ: print('timed')"
    source, base, head = hooks_repository(
        tmp_path, "open('extra', 'a').close()\n    " + change
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    reason = "the counted runs of head" if phase == "counted" else "a timed run of head"
    assert no_verdict_line(lines, "session", reason)
    assert "    'extra': base 0, head 1, control 0" in lines


def test_head_and_control_opens_both_print_when_base_copies_disagree(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    control = "if '-control-case' in os.getcwd(): open('report', 'a').close()"
    source, base, head = hooks_repository(
        tmp_path, "open('extra', 'a').close()", base_body=control
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    assert no_verdict_line(
        lines, "session", "two copies of the base disagree on file opens"
    )
    assert "    'report': base 0, control 1" in lines
    assert "    'extra': base 0, head 1, control 0" in lines


def test_base_disagreement_explains_only_the_lowest_runs(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    body = """if '-control-case' in os.getcwd():
        for index in range(22):
            open(f'added-{index:02}.log', 'a').close()
        seen = Path(os.environ['TMPDIR']) / 'seen'
        if 'HOOK_WORK_OUT' in os.environ and not seen.exists():
            seen.mkdir()
            for _ in range(6):
                open('higher-run-only.log', 'a').close()
    else:
        for _ in range(3):
            open('base-only.log', 'a').close()"""
    source, base, head = hooks_repository(tmp_path, body, base_body=body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    assert "  file opens by path:" in lines
    start = lines.index("  file opens by path:")
    assert lines[start + 1 : start + 22] == [
        "    'base-only.log': base 3, control 0",
        *(f"    'added-{index:02}.log': base 0, control 1" for index in range(19)),
        "    ... 3 more paths: base 0, control 3",
    ]


@pytest.mark.parametrize(
    ("recorded", "planted_ms"),
    [
        (
            {
                "base": [31.979, 35.766, 37.251, 35.502, 35.922, 39.286],
                "head": [37.177, 35.908, 38.477, 34.959, 34.167, 36.664],
                "control": [32.693, 33.741, 42.675, 36.240, 32.205, 36.996],
            },
            1.35,
        ),
        (
            {
                "base": [31.928, 34.613, 34.133, 34.399, 33.513, 31.964],
                "head": [34.607, 34.112, 36.501, 31.977, 38.467, 33.691],
                "control": [35.380, 33.879, 37.555, 33.164, 33.055, 35.860],
            },
            1.27,
        ),
    ],
)
def test_recorded_identical_cpu_and_planted_rise(
    recorded: dict[str, list[float]],
    planted_ms: float,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    clones = {
        side: hook_work.Clone(hook_work.ENTRIES["guard"], Path(side), Path(), Path())
        for side in hook_work.SIDES
    }

    def replay(rise: float) -> str:
        times = {side: iter([0.0, *values]) for side, values in recorded.items()}

        def once(clone: hook_work.Clone, count: bool) -> hook_work.Once:
            side = clone.path.name
            cpu = 0.0 if count else next(times[side])
            return hook_work.Once(
                0,
                "0",
                "",
                dict.fromkeys(hook_work.COUNTS, 0),
                cpu + (rise if side == "head" else 0.0),
                "",
                "0",
            )

        monkeypatch.setattr(hook_work.Clone, "once", once)
        measured = hook_work.measure(clones, samples=3, repeats=2, count_runs=5)
        return hook_work.verdict("guard", *measured[:2], measured.timed)

    assert replay(0.0).endswith("control band: yes")
    assert replay(planted_ms).endswith("control band: no")


def test_a_timed_run_that_ends_otherwise_gives_no_verdict(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("FAKE_TIMED_EXIT", "1")
    lines = entry_lines(tmp_path, capsys, "session")
    assert verdicts(lines) == {}, lines
    assert any(
        line.startswith("session: no verdict, a timed run of ") for line in lines
    ), lines


def test_a_timed_run_that_exits_alike_with_another_last_line_gives_no_verdict(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A passing pre-push and one that skips its gates both exit 0; only the last line tells the timed runs apart."""
    monkeypatch.setenv("FAKE_TIMED_LINE", "1")
    lines = entry_lines(tmp_path, capsys, "pre-push")
    assert verdicts(lines) == {}, lines
    assert any(
        line.startswith("pre-push: no verdict, a timed run of ") for line in lines
    ), lines


def test_a_timed_run_whose_last_line_differs_only_in_its_run_time_gets_a_verdict(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("FAKE_RUN_TIME", "1")
    lines = entry_lines(tmp_path, capsys, "pre-push")
    assert set(verdicts(lines)) == {"pre-push"}, lines


@pytest.mark.parametrize("entry", ["stop", "pre-push"])
def test_runs_that_stop_before_the_gates_give_no_verdict(
    entry: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """The escaped bug of #1338: every side stopped before its first gate, ended the same way, and still got a verdict. No timed run starts then, so a timed run that would end otherwise cannot replace the reason."""
    monkeypatch.setenv("FAKE_SKIP_GATES", "1")
    monkeypatch.setenv("FAKE_TIMED_EXIT", entry)
    lines = entry_lines(tmp_path, capsys, entry)
    assert verdicts(lines) == {}, lines
    ends = {
        side
        for side in ("base", "head", "control")
        for line in lines
        if line.startswith(f"  {side} output ends:")
    }
    assert ends == {"base", "head", "control"}, lines
    assert not any(line.endswith("output ends: ") for line in lines), lines
    assert any(
        line.startswith(f"{entry}: no verdict, the runs did not reach the gates")
        for line in lines
    ), lines


@pytest.fixture
def shared_store(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A shared tool folder that this test owns, found the way a real run on this machine finds it."""
    monkeypatch.delenv("RUNNER_TEMP", raising=False)
    monkeypatch.setenv("TMPDIR", str(tmp_path / "machine-temp"))
    monkeypatch.setattr(tempfile, "tempdir", None)
    (tmp_path / "machine-temp").mkdir()
    store = tool_setup.shared_tool_folder()
    assert store.is_relative_to(tmp_path), store
    store.mkdir()
    (store / "store-marker").write_text("tools\n")
    monkeypatch.setenv("FAKE_NEEDS_STORE", "store-marker")
    return store


@pytest.mark.parametrize("entry", ["stop", "pre-push"])
def test_a_clone_reaches_the_shared_tool_store_and_its_gates(
    entry: str,
    shared_store: Path,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    lines = entry_lines(tmp_path, capsys, entry)
    gate_runs = count_table(lines, entry).get("gate runs", [0, 0, 0, 0])
    assert min(gate_runs[:3]) >= 1, lines
    assert entry in verdicts(lines), lines


def test_the_scratch_removal_leaves_the_shared_tool_store(
    shared_store: Path, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    entry_lines(tmp_path, capsys, "stop")
    assert (shared_store / "store-marker").read_text() == "tools\n"
    assert not list(Path(tempfile.gettempdir()).glob("hook-work-*"))


@pytest.mark.parametrize("entry", ["stop", "pre-push"])
def test_a_gate_that_fails_on_every_side_gives_no_verdict_and_names_it(
    entry: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A sealed copy can send a gate down its failure path on every side, for example a lookup that needs the network; that path is not the hook's measured work, so no timed run starts."""
    monkeypatch.setenv("FAKE_GATE_FAIL", "security")
    monkeypatch.setenv("FAKE_TIMED_EXIT", entry)
    lines = entry_lines(tmp_path, capsys, entry)
    assert verdicts(lines) == {}, lines
    assert any(
        line.startswith(f"{entry}: no verdict, the hook did not pass")
        and line.endswith("failed gates: security")
        for line in lines
    ), lines


def test_a_pre_push_gate_that_fails_with_a_reason_is_named(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("FAKE_GATE_FAIL", "security")
    monkeypatch.setenv("FAKE_GATE_REASON", "Semgrep ran out of time")
    lines = entry_lines(tmp_path, capsys, "pre-push")
    assert any(line.endswith("failed gates: security") for line in lines), lines


def test_the_standard_case_takes_the_time_budgets_of_this_checkout(
    tmp_path: Path,
) -> None:
    """A small fixed budget stops a gate that passes at normal load when the machine is busy; the case keeps the budgets of the project it measures."""
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "shared": [
                    {
                        "role": "security",
                        "command": ["semgrep", "--config", "p/default"],
                    }
                ]
            }
        )
    )
    hook_work_case.offline_gates(tmp_path)
    shipping = json.loads((tmp_path / "hard-eng.gates.json").read_text())["shipping"]
    source = json.loads((SOURCE / "hard-eng.gates.json").read_text())["shipping"]
    budgets = ("ci_seconds", "pre_push_seconds")
    assert {key: shipping[key] for key in budgets} == {
        key: source[key] for key in budgets
    }


def test_the_standard_case_passes_a_real_stop_with_no_network(tmp_path: Path) -> None:
    """With no case named, hook work builds one that a real Stop of this checkout accepts behind the blocked network: no plan, look record or review is needed."""
    sealed = hook_work.environment(tmp_path / "case", None, tmp_path)
    case = hook_work_case.standard_case(tmp_path, sealed)
    assert (
        hook_work_case.git(case, "diff", "--name-only", "develop..HEAD") == "README.md"
    )
    gates = json.loads((case / "hard-eng.gates.json").read_text())
    assert gates["shipping"]["pre_push_checks"] == "local"

    def hook(*words: str, payload: dict[str, str]) -> str:
        return subprocess.run(
            [sys.executable, str(case / ".hooks/hard-eng.py"), *words],
            cwd=case,
            input=json.dumps(payload),
            capture_output=True,
            text=True,
            env=sealed,
            check=True,
        ).stdout

    # The test run's own tool folder starts empty; a real host already holds the tools.
    subprocess.run(
        [sys.executable, str(case / ".hooks/hard-eng.py"), "check", "--quick"],
        cwd=case,
        capture_output=True,
        env={k: v for k, v in os.environ.items() if not k.startswith("GIT_")},
        check=False,
    )
    hook_work_case.git(case, "switch", "-q", "develop")
    hook("session", "claude", payload={"session_id": "case", "cwd": str(case)})
    hook_work_case.git(case, "switch", "-q", "work")
    passes = gate_times.times_file(case)
    passes.unlink(missing_ok=True)
    said = json.loads(hook("stop", "claude", payload={"session_id": "case"}))
    assert said.get("decision") != "block", said.get("reason")
    assert "quick checks passed" in said["systemMessage"], said
    assert set(json.loads(passes.read_text())) == {"./secrets-files"}


def test_every_hook_run_uses_uv_offline(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Behind the blocked network, uv must read its cache instead of asking the package index again, which fails when the cached index is stale."""
    log = tmp_path / "uv.log"
    monkeypatch.setenv("FAKE_UV_LOG", str(log))
    source, base, head = hooks_repository(
        tmp_path,
        "open(os.environ['FAKE_UV_LOG'], 'a').write(os.environ.get('UV_OFFLINE', '') + '\\n')",
    )
    run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "stop"
    )
    assert set(log.read_text().splitlines()) == {"1"}


def no_verdict_line(lines: list[str], entry: str, reason: str) -> bool:
    return any(line.startswith(f"{entry}: no verdict, {reason}") for line in lines)


@pytest.mark.parametrize("entry", ["stop", "pre-push"])
def test_a_run_that_starts_the_gate_runner_with_no_gate_gives_no_verdict(
    entry: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A check can select zero gates, report `0 gates ran` and exit 0; gate evidence means at least one gate ran."""
    monkeypatch.setenv("FAKE_ZERO_GATES", "1")
    lines = entry_lines(tmp_path, capsys, entry)
    assert verdicts(lines) == {}, lines
    assert no_verdict_line(lines, entry, "the runs did not reach the gates"), lines


def test_one_counted_run_that_misses_its_gates_gives_no_verdict(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("FAKE_MISS_ONCE", str(tmp_path / "missed"))
    lines = entry_lines(tmp_path, capsys, "pre-push")
    assert (tmp_path / "missed").exists()
    assert verdicts(lines) == {}, lines
    assert no_verdict_line(lines, "pre-push", "the runs did not reach the gates"), lines


def test_a_real_refused_push_shows_the_refusal_as_each_side_last_line(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """A real Hard Eng refusal: the pushed commit's gates file has no shipping block, so the real pre-push stops before its gates on every side."""
    case = tmp_path / "case"
    init(case)
    (case / "readme.txt").write_text("one\n")
    commit(case, "one")
    (case / "hard-eng.gates.json").write_text('{"groups": []}\n')
    commit(case, "gates")
    git(case, "branch", "-M", "develop")
    git(case, "switch", "-q", "-c", "work")
    (case / "readme.txt").write_text("two\n")
    commit(case, "two")
    words = [
        "--source",
        str(SOURCE),
        "--case",
        str(case),
        "--base",
        "HEAD",
        "--head",
        "HEAD",
    ]
    assert (
        hook_work.main(
            [
                *words,
                "--samples",
                "1",
                "--runs",
                "1",
                "--count-runs",
                "1",
                "--entry",
                "pre-push",
            ]
        )
        == 0
    )
    lines = capsys.readouterr().out.splitlines()
    assert no_verdict_line(lines, "pre-push", "the runs did not reach the gates"), lines
    ends = [line for line in lines if " output ends: " in line]
    assert len(ends) == 3 and all("has no shipping policy" in line for line in ends), (
        lines
    )


def test_zero_timed_passes_give_one_line_of_help(tmp_path: Path) -> None:
    source, base, head = hooks_repository(tmp_path)
    words = command_line(
        source,
        case_repository(tmp_path),
        base,
        head,
        "--entry",
        "session",
        "--runs",
        "0",
    )
    done = subprocess.run(
        [sys.executable, str(SOURCE / "hook_work.py"), *words],
        capture_output=True,
        text=True,
        check=False,
    )
    assert done.returncode == 1
    assert done.stderr.splitlines() == ["Hard Eng: --runs must be at least 1"]


def test_a_timed_pre_push_that_skips_its_checks_with_the_same_footer_gives_no_verdict(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A real pre-push that skips its checks still prints its run-time footer, so the last line alone cannot tell it from a full run."""
    monkeypatch.setenv("FAKE_RUN_TIME", "1")
    monkeypatch.setenv("FAKE_TIMED_SKIP", "1")
    lines = entry_lines(tmp_path, capsys, "pre-push")
    assert verdicts(lines) == {}, lines
    assert no_verdict_line(lines, "pre-push", "a timed run of "), lines


def test_a_timed_run_with_another_number_in_its_last_line_gives_no_verdict(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Only the pre-push run-time footer is masked; another number that differs is another outcome."""
    monkeypatch.setenv("FAKE_OTHER_NUMBER", "1")
    lines = entry_lines(tmp_path, capsys, "pre-push")
    assert verdicts(lines) == {}, lines
    assert no_verdict_line(lines, "pre-push", "a timed run of "), lines


@pytest.mark.parametrize("withheld", ["FAKE_SKIP_GATES", "FAKE_GATE_FAIL"])
def test_no_timed_run_starts_when_the_verdict_is_withheld(
    withheld: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv(withheld, "security")
    runs = logged_run(tmp_path, capsys, monkeypatch, "pre-push", "FAKE_START_LOG")
    assert runs == ["pre-push"] * (3 + 3 * 2), runs


@pytest.mark.parametrize("entry", ["stop", "pre-push"])
def test_a_gate_entry_with_no_sample_count_takes_three_timed_runs_on_each_side(
    entry: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Every Stop and pre-push run runs real gates for seconds, so these entries take few timed runs by default."""
    log = tmp_path / "starts.log"
    monkeypatch.setenv("FAKE_START_LOG", str(log))
    source, base, head = hooks_repository(tmp_path)
    case = case_repository(tmp_path)
    words = ["--source", str(source), "--case", str(case), "--base", base]
    words += ["--head", head, "--runs", "1", "--count-runs", "1", "--entry", entry]
    assert hook_work.main(words) == 0
    assert verdicts(capsys.readouterr().out.splitlines()).keys() == {entry}
    assert log.read_text().splitlines().count(entry) == 3 * (1 + 1 + 3 + 1 + 1)


def test_a_gate_that_fails_on_one_side_is_named(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv("FAKE_GATE_FAIL", "security")
    monkeypatch.setenv("FAKE_GATE_FAIL_ON", "head")
    lines = entry_lines(tmp_path, capsys, "pre-push")
    assert any(
        line.startswith("pre-push: no verdict, the outcomes differ")
        and line.endswith("failed gates: security")
        for line in lines
    ), lines


@pytest.mark.parametrize(
    ("entry", "variable", "value"),
    [("session", "FAKE_SESSION_EXIT", "1"), ("guard", "FAKE_GUARD_DENY", "1")],
)
def test_a_refusal_on_every_side_of_session_or_guard_gives_no_verdict(
    entry: str,
    variable: str,
    value: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Session and guard end normally only with exit 0 or the guard's allow; the same refusal on every side is not their work."""
    monkeypatch.setenv(variable, value)
    lines = entry_lines(tmp_path, capsys, entry)
    assert verdicts(lines) == {}, lines
    assert no_verdict_line(lines, entry, "the hook did not end normally"), lines


def test_a_timed_stop_that_blocks_on_a_gate_names_it(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A real Stop block ends with guidance, so the diagnostic names the failed gate itself."""
    monkeypatch.setenv("FAKE_TIMED_FAIL", "security")
    lines = entry_lines(tmp_path, capsys, "stop")
    assert any(
        line.startswith("stop: no verdict, a timed run of ")
        and line.endswith("failed gates: security")
        for line in lines
    ), lines


def test_a_timed_run_that_skips_one_package_gate_gives_no_verdict(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Gate results are keyed by package and gate, as `gate_times.gate_key` keys them: `apps/web` `tests` skipped while `apps/api` `tests` passes is another end."""
    monkeypatch.setenv("FAKE_PACKAGES", "1")
    lines = entry_lines(tmp_path, capsys, "pre-push")
    assert verdicts(lines) == {}, lines
    assert no_verdict_line(lines, "pre-push", "a timed run of "), lines


def test_python_calls_may_differ_by_a_small_share_and_a_larger_rise_still_fails() -> (
    None
):
    base = {**dict.fromkeys(hook_work.COUNTS, 10), "calls": 2_072_320}

    def answer(**head: int) -> str:
        held = {"base": base, "head": {**base, **head}, "control": base}
        counted = {
            side: [{**counts, "exit": 0, "outcome": "0", "failed gates": ""}]
            for side, counts in held.items()
        }
        timing = hook_work.Timings([dict.fromkeys(hook_work.SIDES, 10.0)], 0.0)
        said = hook_work.verdict("session", counted, timing, None).split(";")[0]
        return said.removeprefix("session: counts head <= base: ")

    assert answer(calls=base["calls"] + 37) == "yes"
    assert answer(calls=base["calls"] + 1_000) == "no"
    for counter in ("imports", "file opens", "process starts", "regex compiles"):
        assert answer(**{counter: 11}) == "no"
