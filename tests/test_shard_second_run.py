"""The second run of a changed test file has its own place in the split, and the join names a test file whose stored time is wrong."""

import json
import subprocess
import sys
from pathlib import Path

import pytest
import shards
from gate_config import Gate, Group
from test_shard_split_safe import (
    COMMAND,
    SIZES,
    TIMES,
    build,
    file_name,
    judge_against,
    watch_second_runs,
)
from test_shards import cov_json, keep_shard, pytest_group, shard_gate

SLOW = "tests/test_slow.py"
BIG = "tests/test_b_big.py"
STEADY = {f"tests/test_{job}{number}.py": 20 for job in "ab" for number in range(10)}

FEW = {f"tests/test_{job}{number}.py": 60 for job in "ab" for number in range(2)}


def jobs(
    root: Path, count: int = 3, command: list[str] = COMMAND
) -> dict[str, tuple[set[str], set[str]]]:
    """The test files of the first and of the second run in each job."""
    from zone_rerun import rerun_behind_utc

    found: dict[str, tuple[set[str], set[str]]] = {}
    with pytest.MonkeyPatch.context() as local:
        ran = watch_second_runs(local)
        for part in (str(number) for number in range(1, count + 1)):
            ran.clear()
            chosen = shards.shard_groups([pytest_group(".", [shard_gate(count)])], part)
            group, gate = chosen[0], chosen[0]["checks"][0]
            words, _ = shards.part_command(root, group, gate, command, None, 300)
            if words:
                rerun_behind_utc(root, group, gate, words, (lambda: 300, "main"))
            lists = [words, [word for words in ran for word in words]]
            first, second = (
                {Path(word).name for word in words if word.endswith(".py")}
                for words in lists
            )
            found[part] = (first, second)
    return found


def test_the_second_run_of_a_slow_changed_file_is_in_another_job(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, SIZES, TIMES)
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta")})
    assert jobs(tmp_path) == {
        "1": ({"test_alpha.py"}, set()),
        "2": ({"test_gamma.py"}, {"test_beta.py"}),
        "3": ({"test_beta.py", "test_delta.py", "test_epsilon.py"}, set()),
    }


def test_a_command_that_cannot_take_the_files_says_so_in_the_job_of_the_first_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    build(tmp_path, SIZES, TIMES)
    for name in SIZES:
        (tmp_path / file_name(name)).write_text("def test_one() -> None: ...\n")
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta")})
    ran = jobs(tmp_path, command=[*COMMAND, "--rootdir=."])
    assert sum("test_beta.py" in first for first, _ in ran.values()) == 1
    assert not any(second for _, second in ran.values())
    assert capsys.readouterr().out.count("ZONE-RERUN skipped for ./tests") == 1


def test_a_second_run_does_not_stand_alone_in_a_job(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, {"alpha": 900, "beta": 700}, {"alpha": 9000, "beta": 3000})
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta")})
    assert jobs(tmp_path) == {
        "1": ({"test_alpha.py"}, set()),
        "2": ({"test_beta.py"}, {"test_beta.py"}),
        "3": (set(), set()),
    }


@pytest.mark.parametrize("count", [2, 3, 5, 16])
@pytest.mark.parametrize("files", [1, 2, 3, 7, 40])
def test_each_changed_file_runs_two_times_and_no_job_has_only_a_second_run(
    files: int, count: int
) -> None:
    sizes = {f"tests/test_{n}.py": 1000 * (files - n) + 7 for n in range(files)}
    for changed in (set(sizes), set(list(sizes)[::2]), set[str]()):
        first, second = shards.split_runs(sizes, count, frozenset(changed))
        assert sorted(name for part in first for name in part) == sorted(sizes)
        assert sorted(name for part in second for name in part) == sorted(changed)
        assert all(own for own, again in zip(first, second, strict=True) if again)
        if files > count:
            assert all(first)


@pytest.mark.parametrize(
    ("sizes", "count", "changed"),
    [
        ({"slow": 100, "b": 10, "c": 10, "d": 10, "e": 10}, 3, {"slow"}),
        ({"a": 100, "b": 90, "c": 3}, 3, {"a", "b"}),
        ({"a": 100, "b": 99, "c": 2, "d": 1, "e": 1}, 4, {"a", "b", "c"}),
    ],
)
def test_no_job_runs_a_file_two_times_while_another_job_can_give_a_file(
    sizes: dict[str, int], count: int, changed: set[str]
) -> None:
    first, second = shards.split_runs(sizes, count, frozenset(changed))
    assert all(first) or len(sizes) < count
    assert not any(
        set(own) & set(again) for own, again in zip(first, second, strict=True)
    )
    assert sorted(name for part in second for name in part) == sorted(changed)


def test_a_failed_second_run_names_this_job_for_a_file_that_first_ran_here(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import run_recap
    from zone_rerun import failed_rerun

    group = pytest_group(".", [shard_gate(3)])
    gate = shards.shard_groups([group], "1")[0]["checks"][0]
    jobs_of = {"./tests/test_a.py": None, "./tests/test_b.py": 3}

    def other(*words: object) -> int | None:
        return jobs_of[str(words[3])]

    monkeypatch.setattr(run_recap, "other_shard", other)
    names = ["tests/test_a.py", "tests/test_b.py"]
    text = failed_rerun(tmp_path, group, gate, names, 1.0)
    assert (
        "tests/test_a.py first ran in this job; tests/test_b.py first ran in job 3"
        in text
    )


def test_a_failed_second_run_names_the_job_of_the_first_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gitleaks_scan
    from zone_rerun import rerun_behind_utc

    build(tmp_path, SIZES, TIMES)
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta")})
    chosen = shards.shard_groups([pytest_group(".", [shard_gate(3)])], "2")[0]
    gate = chosen["checks"][0]
    command, _ = shards.part_command(tmp_path, chosen, gate, COMMAND, None, 300)

    def fails(
        _role: str, words: list[str], *_: object, **__: object
    ) -> subprocess.CompletedProcess[bytes]:
        return subprocess.CompletedProcess(words, 1)

    monkeypatch.setattr(gitleaks_scan, "run_gate_command", fails)
    with pytest.raises(ValueError, match=r"fail at TZ=Etc/GMT\+12") as raised:
        rerun_behind_utc(tmp_path, chosen, gate, command, (lambda: 300, "main"))
    assert "tests/test_beta.py first ran in job 3" in str(raised.value)
    assert "changed tests passed at UTC+14" not in str(raised.value)


def joined(
    root: Path,
    stored: dict[str, int] | None,
    measured: dict[str, int],
    pace: float = 1.0,
) -> None:
    """Join two jobs whose reports hold these seconds; the second job runs at `pace` times them."""
    check: Gate = {
        "name": "tests",
        "role": "tests",
        "shards": 2,
        "command": [sys.executable, "-m", "pytest"],
        "report": {"type": "python-tests", "tests": "j.xml", "coverage": "c.json"},
    }
    group: Group = pytest_group(".", [check])
    (root / "pyproject.toml").write_text("")
    if stored is not None:
        (root / shards.SHARD_TIMES_FILE).write_text(json.dumps(stored))
    for number, job in enumerate("ab", 1):
        names = [n for n in measured if ("test_b" in n) == (job == "b")]
        speed = pace if job == "b" else 1.0
        cases = "".join(
            f'<testcase classname="{name[:-3].replace("/", ".")}" name="one" time="{measured[name] * speed}"/>'
            for name in names
        )
        report = f"<testsuite>{cases}</testsuite>"
        keep_shard(root, number, ".", names, (report, cov_json({1})))
    shards.merge_reports(root, group, check, check["command"])


@pytest.mark.parametrize("stored", [60_000, None], ids=["old time", "no time"])
def test_the_join_names_a_slow_file_with_the_number_to_store(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    stored: int | None,
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    times = {name: seconds * 1000 for name, seconds in STEADY.items()}
    if stored:
        times[SLOW] = stored
    joined(tmp_path, times, {**STEADY, SLOW: 200})
    printed = capsys.readouterr().out
    assert f'  "{SLOW}": 200000' in printed
    assert "test_a1.py" not in printed
    assert ("60 s" if stored else "no stored time") in printed
    assert "::warning" not in printed
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    joined(tmp_path, times, {**STEADY, SLOW: 200})
    lines = capsys.readouterr().out.splitlines()
    assert [line.startswith("::warning title=") for line in lines] == [True]
    assert f'"{SLOW}": 200000' in lines[0]


@pytest.mark.parametrize(
    ("stored", "measured", "pace"),
    [
        pytest.param({**STEADY, BIG: 60}, {**STEADY, BIG: 60}, 2.0, id="slow runner"),
        pytest.param(FEW, FEW, 1.6, id="slow runner with few files"),
        pytest.param({**STEADY, SLOW: 60}, {**STEADY, SLOW: 75}, 1.0, id="small extra"),
        pytest.param(
            dict.fromkeys(STEADY, 1), {**dict.fromkeys(STEADY, 1), SLOW: 9}, 1.0, id="s"
        ),
        pytest.param(None, {**STEADY, SLOW: 200}, 1.0, id="no stored times"),
        pytest.param(dict.fromkeys(STEADY, 20), STEADY, 0.0, id="a job with no time"),
    ],
)
def test_the_join_is_silent_when_the_stored_times_hold(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    stored: dict[str, int] | None,
    measured: dict[str, int],
    pace: float,
) -> None:
    times = stored and {name: seconds * 1000 for name, seconds in stored.items()}
    joined(tmp_path, times, measured, pace)
    assert capsys.readouterr().out == ""
