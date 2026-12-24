"""`hook-work` says no for a fault that its totals and whole-tree CPU hide: a steady rise inside the noise, a slower changed function and a loop in the hook's own process; it names files that two base copies do not share."""

import re
from pathlib import Path

import pytest
from test_hook_work import (
    case_repository,
    hooks_repository,
    run_command,
    verdicts,
)

NOISE = """def step():
        len('')

    runs = Path(os.environ['TMPDIR']) / 'runs'
    with runs.open('a') as out:
        out.write('.')
    for _ in range(40 * (runs.stat().st_size % 2)):
        step()
    for _ in range({rise}):
        abs(0)"""
NAMES = "names = ['a.md', 'b.txt'] * 100\n    "
LOOP = "sum(range({size}))"
CHILD = "subprocess.run([__import__('sys').executable, '-c', 'sum(range({size}))'])"
TIMES = re.compile(r"(\d+\.\d) head (\d+\.\d)")


def lines_of(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    base_body: str,
    body: str,
    entry: str = "session",
) -> list[str]:
    source, base, head = hooks_repository(tmp_path, body, base_body=base_body)
    case = case_repository(tmp_path)
    return run_command(capsys, source, case, base, head, "--entry", entry)


def rise_of(lines: list[str], start: str) -> float:
    """Head minus base on the first line that starts with `start`."""
    found = TIMES.search(next(line for line in lines if line.startswith(start)))
    assert found, lines
    return float(found[2]) - float(found[1])


def test_equal_totals_still_name_the_paths_that_the_base_copies_do_not_share(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    body = """side = 'two' if '-control-case' in os.getcwd() else 'one'
    open(os.environ['TMPDIR'] + '/shape-' + side, 'w').close()"""
    lines = lines_of(tmp_path, capsys, body, body)
    assert [line for line in lines if line.startswith("    ")] == [
        "    temp '/shape-one': base 1, control 0",
        "    temp '/shape-two': base 0, control 1",
    ]


def test_the_clone_folder_names_are_no_difference_between_the_base_copies(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    body = "open(os.getcwd() + '-note', 'w').close()"
    lines = lines_of(tmp_path, capsys, body, body)
    assert "  file opens by path:" not in lines


def test_a_steady_rise_inside_the_noise_reads_no_and_names_the_function(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lines = lines_of(tmp_path, capsys, NOISE.format(rise=0), NOISE.format(rise=5))
    assert verdicts(lines)["session"][0] == "yes", lines
    assert "session: steady calls head <= base: no (net +5)" in lines, lines
    assert (
        "  session steady .hooks/fakework.py:work -> abs: base 0/0 head 5/5" in lines
    ), lines


def test_a_changed_function_with_fewer_calls_and_more_time_reads_no(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = NAMES + "[name.endswith(('.md', '.yaml')) for name in names]"
    head = NAMES + (
        "[name[-3:] == '.md' or name[-5:] == '.yaml' for name in names]\n"
        "    for _ in range(400_000):\n        pass"
    )
    lines = lines_of(tmp_path, capsys, base, head)
    assert "session: changed function time head <= base: no" in lines, lines
    row = re.compile(
        r"  session changed \.hooks/fakework\.py:work: base worst \d+\.\d us, head best \d+\.\d us"
    )
    assert any(row.fullmatch(line) for line in lines), lines


def test_a_loop_in_the_hooks_own_process_reads_no_on_the_hook_cpu_line(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lines = lines_of(
        tmp_path,
        capsys,
        LOOP.format(size=0),
        LOOP.format(size=40_000_000),
        entry="guard",
    )
    assert (
        "guard: hook CPU without gate children inside the control band: no" in lines
    ), lines
    assert rise_of(lines, "  guard hook run 1:") > 200, lines


def test_a_gate_childs_cpu_stays_out_of_the_hook_cpu(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lines = lines_of(
        tmp_path,
        capsys,
        CHILD.format(size=0),
        CHILD.format(size=40_000_000),
        entry="guard",
    )
    assert rise_of(lines, "  guard run 1:") > 200, lines
    assert rise_of(lines, "  guard hook run 1:") < 200, lines
