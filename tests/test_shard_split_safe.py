"""The split of the pytest tests over CI shards stays safe when test files are new, changed or run twice."""

import json
import random
import re
import socket
import subprocess
import sys
import time
from pathlib import Path

import ci_jobs
import gate_config
import pytest
import shards
from conftest import SOURCE
from project_files import KEPT
from test_shard_workflow import suite_config
from test_shards import pytest_group, shard_gate

COMMAND = [sys.executable, "-m", "pytest", "--junitxml=j.xml"]
SIZES = {"alpha": 900, "beta": 700, "gamma": 500, "delta": 300, "epsilon": 100}
TIMES = {"alpha": 9000, "beta": 3000, "gamma": 6000, "delta": 2000, "epsilon": 1000}
ONCE = {"1": ["alpha"], "2": ["gamma"], "3": ["beta", "delta", "epsilon"]}
BETA_TWICE = {
    "1": ["alpha"],
    "2": ["gamma", "beta again"],
    "3": ["beta", "delta", "epsilon"],
}
BYTES = {"1": ["alpha"], "2": ["beta", "epsilon"], "3": ["delta", "gamma"]}
NEW_FILE = {"1": ["alpha", "delta"], "2": ["epsilon", "zeta"], "3": ["beta", "gamma"]}
NESTED = "inner_pkg/nested"
ONE_BYTE = {"a": 124, "b": 1093, "c": 1306, "d": 1480, "e": 654, "f": 680, "g": 737}
ONE_BYTE_TIMES = {"d": 4000, "e": 2000, "f": 3000, "g": 4000}
FAMILIES = [
    pytest.param({}, TIMES, "", set(), ONCE, id="all files recorded"),
    pytest.param({"beta": 701}, TIMES, "", set(), ONCE, id="one grown file"),
    pytest.param(
        {}, {**TIMES, "gone": 4000}, "", set(), ONCE, id="a file that no longer exists"
    ),
    pytest.param({}, TIMES, "main", set(), ONCE, id="a base push, no file changed"),
    pytest.param(
        {}, TIMES, "", {"tests/test_beta.py"}, ONCE, id="a changed file, no base"
    ),
    pytest.param({}, None, "", set(), BYTES, id="no times file at all"),
    pytest.param({}, {"gone": 4000}, "", set(), BYTES, id="no recorded file left"),
    pytest.param({"zeta": 5000}, TIMES, "", set(), NEW_FILE, id="one new file"),
    pytest.param(
        {},
        TIMES,
        "main",
        {"tests/test_beta.py"},
        BETA_TWICE,
        id="a changed file after a base, on a branch or on a push",
    ),
]


def file_name(name: str) -> str:
    folder, _, leaf = name.rpartition("/")
    return f"tests/{folder + '/' if folder else ''}test_{leaf}.py"


def short_name(path: str) -> str:
    folder, _, leaf = path.removeprefix("tests/").removesuffix(".py").rpartition("/")
    return f"{folder + '/' if folder else ''}{leaf.removeprefix('test_')}"


TEN = {file_name(f"t{number:02d}"): number * 1000 for number in range(1, 11)}


def build(
    root: Path, sizes: dict[str, int], times: dict[str, int] | None = None
) -> None:
    (root / "pyproject.toml").write_text(
        '[tool.pytest.ini_options]\ntestpaths = ["tests"]\n'
    )
    for name, size in sizes.items():
        path = root / file_name(name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("#" * size)
    if times is not None:
        (root / shards.SHARD_TIMES_FILE).write_text(
            json.dumps({file_name(name): ms for name, ms in times.items()})
        )


def lists(
    root: Path, count: int = 3, command: list[str] = COMMAND
) -> dict[str, list[str]]:
    group = pytest_group(".", [shard_gate(count)])
    found: dict[str, list[str]] = {}
    for part in (str(number) for number in range(1, count + 1)):
        chosen = shards.shard_groups([group], part)[0]
        shards.part_command(root, chosen, chosen["checks"][0], command, None, 300)
        listed = (root / "coverage/shards" / part / "shard-files.txt").read_text()
        again = shards.SECOND_RUNS[(str(root), ".", "tests")]
        found[part] = [short_name(line) for line in listed.splitlines()]
        found[part] += [f"{short_name(name)} again" for name in again]
    return found


def plain_settings(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("PYTEST_ADDOPTS", "COVERAGE_RCFILE"):
        monkeypatch.delenv(name, raising=False)


def judge_against(
    monkeypatch: pytest.MonkeyPatch, root: Path, base: str, changed: set[str]
) -> None:
    def listing(_root: Path, _base: str) -> set[str]:
        return changed

    plain_settings(monkeypatch)
    monkeypatch.setitem(KEPT, "references", {("freshness base",): (root, base)})
    monkeypatch.setattr(gate_config, "changed_files", listing)


def test_a_changed_test_file_counts_twice_on_a_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, SIZES, TIMES)
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta")})
    assert lists(tmp_path) == BETA_TWICE
    judge_against(monkeypatch, tmp_path, "main", set())
    assert lists(tmp_path) == ONCE
    judge_against(monkeypatch, tmp_path, "", {file_name("beta")})
    assert lists(tmp_path) == ONCE


def test_a_file_the_second_run_leaves_out_counts_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, {**SIZES, NESTED: 400}, {**TIMES, NESTED: 3000})
    (tmp_path / "tests/inner_pkg/pyproject.toml").write_text("")
    left_out = {"lib.py", "tests/test_gone.py", file_name(NESTED)}
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta"), *left_out})
    assert lists(tmp_path) == {
        "1": ["alpha"],
        "2": ["gamma", "beta again"],
        "3": [NESTED, "beta", "delta", "epsilon"],
    }


def test_a_command_the_second_run_cannot_narrow_counts_each_file_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    build(tmp_path, SIZES, TIMES)
    for name in SIZES:
        (tmp_path / file_name(name)).write_text("def test_it() -> None:\n    pass\n")
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta")})
    assert lists(tmp_path) == BETA_TWICE
    assert lists(tmp_path, command=[*COMMAND, "--rootdir=."]) == ONCE


def test_the_split_and_the_second_run_read_the_change_list_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from zone_rerun import changed_test_files

    plain_settings(monkeypatch)
    build(tmp_path, SIZES, TIMES)
    asked: list[str] = []

    def listing(_root: Path, base: str) -> set[str]:
        asked.append(base)
        return {file_name("beta")}

    monkeypatch.setitem(KEPT, "references", {("freshness base",): (tmp_path, "main")})
    monkeypatch.setattr(gate_config, "changed_files", listing)
    assert lists(tmp_path) == BETA_TWICE
    group = pytest_group(".", [shard_gate(3)])
    assert changed_test_files(tmp_path, group, "main", tmp_path, "python-tests") == [
        file_name("beta")
    ]
    assert asked == ["main"]


def test_a_file_with_no_recorded_time_weighs_the_90th_percentile(
    tmp_path: Path,
) -> None:
    (tmp_path / shards.SHARD_TIMES_FILE).write_text(json.dumps(TEN))
    for size in (1, 10**6):
        sizes = {name: 100 for name in TEN} | {file_name("new"): size}
        weights = shards.shard_weights(tmp_path, pytest_group(".", []), tmp_path, sizes)
        assert weights[file_name("new")] == 9000
        assert weights[file_name("t05")] == 5000


def test_a_deleted_file_with_a_slow_time_does_not_move_the_weight_of_a_new_file(
    tmp_path: Path,
) -> None:
    gone = {**TEN, file_name("gone"): 999999}
    (tmp_path / shards.SHARD_TIMES_FILE).write_text(json.dumps(gone))
    sizes = {name: 100 for name in TEN} | {file_name("new"): 1}
    weights = shards.shard_weights(tmp_path, pytest_group(".", []), tmp_path, sizes)
    assert weights[file_name("new")] == 9000


def test_one_changed_byte_moves_no_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for base, changed in (("", set()), ("main", {file_name("d")})):
        judge_against(monkeypatch, tmp_path, base, changed)
        build(tmp_path, ONE_BYTE, ONE_BYTE_TIMES)
        held = lists(tmp_path)
        for name, size in ONE_BYTE.items():
            build(tmp_path, {**ONE_BYTE, name: size + 1}, ONE_BYTE_TIMES)
            assert lists(tmp_path) == held, name


def refuse(*_: object, **__: object) -> None:
    raise AssertionError("the split reads no clock, network or random source")


def git(folder: Path, *words: str) -> str:
    identity = ["-c", "user.name=Test", "-c", "user.email=test@example.com"]
    return subprocess.run(
        ["git", *identity, *words],
        cwd=folder,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()


def test_two_runs_on_one_commit_give_equal_lists_on_every_shard(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    plain_settings(monkeypatch)
    for name in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"):
        monkeypatch.delenv(name, raising=False)
    first, second = tmp_path / "first", tmp_path / "second"
    first.mkdir()
    build(first, SIZES, TIMES)
    for words in (
        ("init", "-q", "-b", "main"),
        ("add", "-A"),
        ("commit", "-qm", "one"),
    ):
        git(first, *words)
    git(tmp_path, "clone", "-q", str(first), str(second))
    found = []
    for folder in (first, second):
        (folder / file_name("beta")).write_text("#" * 701)
        monkeypatch.setitem(KEPT, "references", {("freshness base",): (folder, "HEAD")})
        with monkeypatch.context() as stopped:
            stopped.setattr(time, "time", refuse)
            stopped.setattr(random, "random", refuse)
            stopped.setattr(socket, "socket", refuse)
            found.append(lists(folder))
    assert found == [BETA_TWICE, BETA_TWICE]


def test_every_test_file_of_this_repository_is_in_one_shard() -> None:
    config = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    group = config["packages"][0]
    base, sizes = shards.discover_test_files(SOURCE, group, config["packages"])
    weights = shards.shard_weights(SOURCE, group, base, sizes)
    parts = shards.split_runs(weights, shards.shard_count(config))[0]
    on_disk = sorted(
        path.relative_to(SOURCE).as_posix()
        for path in (SOURCE / "tests").rglob("test_*.py")
    )
    assert len(on_disk) > 600
    assert sorted(name for part in parts for name in part) == on_disk


@pytest.mark.parametrize(("sizes", "times", "base", "changed", "expected"), FAMILIES)
def test_unchanged_families_keep_the_lists_of_the_base_branch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    sizes: dict[str, int],
    times: dict[str, int] | None,
    base: str,
    changed: set[str],
    expected: dict[str, list[str]],
) -> None:
    build(tmp_path, {**SIZES, **sizes}, times)
    judge_against(monkeypatch, tmp_path, base, changed)
    assert lists(tmp_path) == expected


NAMES = (
    "{} test file(s) have no recorded time; give shard-times a CI run that ran them:\n"
)


def times_project(root: Path, previous: dict[str, int]) -> None:
    (root / "hard-eng.gates.json").write_text(json.dumps(suite_config(2)))
    (root / "tests").mkdir()
    for name, size in (("a", 100), ("b", 100), ("c", 300)):
        (root / f"tests/test_{name}.py").write_text("x" * size)
    (root / shards.SHARD_TIMES_FILE).write_text(json.dumps(previous))


def test_shard_times_names_each_file_with_no_recorded_time(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    times_project(tmp_path, {"tests/test_a.py": 9, "tests/test_gone.py": 9})
    run = tmp_path / "run"
    run.mkdir()
    (run / "j.xml").write_text(
        '<testsuites><testsuite name="pytest">'
        '<testcase classname="tests.test_a" name="one" time="5.0"/>'
        "</testsuite></testsuites>"
    )
    assert shards.shard_times_command(tmp_path, [run]) == 0
    assert capsys.readouterr().out == (
        f"Wrote 1 weights to {shards.SHARD_TIMES_FILE}: 1 from the runs, 0 kept, "
        "1 removed.\nThe times come from one run only, and runner speed differs a lot "
        "between runs; give shard-times the folders of three or more CI runs.\n"
        + NAMES.format(2)
        + "  tests/test_b.py\n  tests/test_c.py\n"
    )
    written = json.loads((tmp_path / shards.SHARD_TIMES_FILE).read_text())
    assert written == {"tests/test_a.py": 5000}


def test_shard_times_asked_with_no_run_names_each_file(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    times_project(
        tmp_path,
        {"tests/test_a.py": 9000, "tests/test_b.py": 4000, "tests/test_gone.py": 9},
    )
    assert shards.shard_times_command(tmp_path, []) == 0
    assert capsys.readouterr().out == (
        f"Wrote 2 weights to {shards.SHARD_TIMES_FILE}: 0 from the runs, 2 kept, "
        "1 removed.\n" + NAMES.format(1) + "  tests/test_c.py\n"
    )
    written = json.loads((tmp_path / shards.SHARD_TIMES_FILE).read_text())
    assert written == {"tests/test_a.py": 9000, "tests/test_b.py": 4000}


def test_shard_times_names_nothing_when_every_file_has_a_time(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    times_project(
        tmp_path,
        {"tests/test_a.py": 9, "tests/test_b.py": 9, "tests/test_c.py": 9},
    )
    assert shards.shard_times_command(tmp_path, []) == 0
    assert capsys.readouterr().out == (
        f"Wrote 3 weights to {shards.SHARD_TIMES_FILE}: 0 from the runs, 3 kept, "
        "0 removed.\n"
    )


def watch_repeated(monkeypatch: pytest.MonkeyPatch) -> list[frozenset[str]]:
    counted: list[frozenset[str]] = []
    real_files = shards.second_run_files

    def spy(
        root: Path,
        group: gate_config.Group,
        gate: gate_config.Gate,
        command: list[str],
        base: Path,
        sizes: dict[str, int],
    ) -> frozenset[str]:
        counted.append(real_files(root, group, gate, command, base, sizes))
        return counted[-1]

    monkeypatch.setattr(shards, "second_run_files", spy)
    return counted


def watch_second_runs(monkeypatch: pytest.MonkeyPatch) -> list[list[str]]:
    import gitleaks_scan

    ran: list[list[str]] = []

    def stand_in(
        _role: str, command: list[str], *_: object, **__: object
    ) -> subprocess.CompletedProcess[bytes]:
        ran.append(command)
        return subprocess.CompletedProcess(command, 0)

    monkeypatch.setattr(gitleaks_scan, "run_gate_command", stand_in)
    return ran


def dart_project(root: Path) -> gate_config.Group:
    build(root, SIZES, TIMES)
    (root / "uv.lock").write_text("")
    (root / ".hooks").mkdir()
    (root / ".hooks/dart_declarations.pubspec.lock").write_text("packages: {}\n")
    (root / file_name("beta")).write_text("import dart_coverage\n")
    group = pytest_group(".", [shard_gate(3)])
    group["checks"][0]["command"] = ["uv", "run", "pytest"]
    return group


def dart_parts(root: Path, group: gate_config.Group, *base: str) -> list[str]:
    import ci_setup

    return [
        part
        for part in ("1", "2", "3")
        if "dart@latest"
        in ci_setup.impact_tools(
            root, shards.shard_groups([group], part), [group], *base
        )
    ]


def test_the_dart_check_of_a_shard_follows_the_list_that_the_shard_runs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    group = dart_project(tmp_path)
    judge_against(monkeypatch, tmp_path, "", set())
    assert dart_parts(tmp_path, group) == ["3"]
    judge_against(monkeypatch, tmp_path, "main", {file_name("beta")})
    assert dart_parts(tmp_path, group) == ["2", "3"]
    monkeypatch.setitem(KEPT, "references", {})
    assert dart_parts(tmp_path, group, "main") == ["2", "3"]


def test_a_repository_reached_through_a_link_gets_the_answers_of_its_real_path(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    real, link = tmp_path / "real", tmp_path / "link"
    real.mkdir()
    link.symlink_to(real)
    group = dart_project(real)
    counted = watch_repeated(monkeypatch)
    seen = {}
    for root in (real, link):
        counted.clear()
        judge_against(monkeypatch, root, "main", {file_name("beta")})
        seen[root.name] = (lists(root), dart_parts(root, group), set(counted))
    twice = {frozenset({file_name("beta")})}
    assert seen == {
        "real": (BETA_TWICE, ["2", "3"], twice),
        "link": (BETA_TWICE, ["2", "3"], twice),
    }


def monorepo(real: Path, path: str) -> gate_config.Group:
    folder = real / path
    folder.mkdir(parents=True, exist_ok=True)
    build(folder, SIZES)
    prefix = "" if path == "." else f"{path}/"
    if prefix:
        (folder / "pyproject.toml").unlink()
        (real / "pyproject.toml").write_text(
            f'[tool.pytest.ini_options]\ntestpaths = ["{prefix}tests"]\n'
        )
    (real / shards.SHARD_TIMES_FILE).write_text(
        json.dumps({prefix + file_name(name): ms for name, ms in TIMES.items()})
    )
    (real / "uv.lock").write_text("")
    (real / ".hooks").mkdir()
    (real / ".hooks/dart_declarations.pubspec.lock").write_text("packages: {}\n")
    (folder / file_name("beta")).write_text("import dart_coverage\n")
    group = pytest_group(path, [shard_gate(3)])
    group["checks"][0]["command"] = ["uv", "run", "pytest"]
    return group


def observe(
    monkeypatch: pytest.MonkeyPatch, root: Path, group: gate_config.Group
) -> tuple[set[str], list[str], list[str]]:
    from zone_rerun import rerun_behind_utc

    prefix = "" if group["path"] == "." else f"{group['path']}/"

    def collect(
        _root: Path, folder: gate_config.Group, *_: object
    ) -> tuple[Path, dict[str, int]]:
        found = (root / folder["path"]).rglob("test_*.py")
        return root, {
            path.relative_to(root).as_posix(): path.stat().st_size for path in found
        }

    with monkeypatch.context() as local:
        ran = watch_second_runs(local)
        local.setattr(shards, "collected", collect)
        judge_against(local, root, "main", {prefix + file_name("beta")})
        counted = watch_repeated(local)
        for part in ("1", "2", "3"):
            chosen = shards.shard_groups([group], part)[0]
            gate = chosen["checks"][0]
            command, _ = shards.part_command(root, chosen, gate, COMMAND, None, 300)
            rerun_behind_utc(root, chosen, gate, command, (lambda: 300, "main"))
        twice = {Path(name).name for names in counted for name in names}
        counted.clear()
        dart = dart_parts(root, group)
    files = [Path(word).name for command in ran for word in command]
    tests = {Path(file_name(name)).name for name in SIZES}
    return twice, dart, [name for name in files if name in tests]


@pytest.mark.parametrize(
    "path", [".", "packages/api"], ids=["own settings", "ancestor"]
)
def test_every_form_of_the_repository_path_gets_the_answer_of_its_real_path(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, path: str
) -> None:
    real = tmp_path / "outer" / "repo"
    real.mkdir(parents=True)
    group = monorepo(real, path)
    (real / "elsewhere").mkdir()
    (tmp_path / "middle").symlink_to(tmp_path / "outer")
    (tmp_path / "at_root").symlink_to(real)
    forms = {
        "real": real,
        "link at the root": tmp_path / "at_root",
        "link in the middle": tmp_path / "middle" / "repo",
    }
    if path == ".":
        forms |= {"with ..": real / "elsewhere" / "..", "relative .": Path(".")}
    answers = {}
    for name, root in forms.items():
        with monkeypatch.context() as local:
            local.chdir(real)
            answers[name] = observe(local, root, group)
    expected = ({"test_beta.py"}, ["2", "3"], ["test_beta.py"])
    assert answers == dict.fromkeys(forms, expected)


class Starts:
    counting = False
    count = 0


STARTS = Starts()
BASE_STARTS = {"none": 4, "source": 3, "test": 3, "both": 3}
CHANGES: dict[str, dict[str, str]] = {
    "none": {},
    "source": {"app.py": "A = 2\n"},
    "test": {file_name("beta"): "import dart_coverage\n" + "#" * 800},
    "both": {
        "app.py": "A = 2\n",
        file_name("beta"): "import dart_coverage\n" + "#" * 800,
    },
}
OUTPUT_LINE = re.compile(r"[a-z_]+=\S.*")


def count_starts(event: str, _arguments: tuple[object, ...]) -> None:
    if STARTS.counting and event == "subprocess.Popen":
        STARTS.count += 1


sys.addaudithook(count_starts)


def never_proven(*_: object, **__: object) -> bool:
    return False


def impact_project(root: Path, lock: bool, monkeypatch: pytest.MonkeyPatch) -> str:
    for name in (
        "GITHUB_ACTIONS",
        "GITHUB_EVENT_NAME",
        "GITHUB_JOB",
        "CI_NODE_INDEX",
        "CI_JOB_NAME",
        "GITLAB_CI",
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
    ):
        monkeypatch.delenv(name, raising=False)
    plain_settings(monkeypatch)
    build(root, SIZES, TIMES)
    (root / "hard-eng.gates.json").write_text(json.dumps(suite_config(3)))
    (root / "uv.lock").write_text("")
    (root / "app.py").write_text("A = 1\n")
    if lock:
        (root / ".hooks").mkdir()
        (root / ".hooks/dart_declarations.pubspec.lock").write_text("packages: {}\n")
    for words in (
        ("init", "-q", "-b", "main"),
        ("add", "-A"),
        ("commit", "-qm", "one"),
    ):
        git(root, *words)
    return git(root, "rev-parse", "HEAD")


@pytest.mark.parametrize("kind", ["present", "unknown", "empty", "zero"])
def test_impact_prints_only_output_lines_for_every_base(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    kind: str,
) -> None:
    first = impact_project(tmp_path, True, monkeypatch)
    base = {"present": first, "unknown": "deadbeef" * 5, "empty": "", "zero": "0" * 40}
    for name, text in CHANGES["both"].items():
        (tmp_path / name).write_text(text)
    capsys.readouterr()
    for job in ("1", "rest", None):
        assert (
            ci_jobs.impact_outputs(
                tmp_path, base[kind], never_proven, ci_jobs.NO_LANGUAGES, job
            )
            == 0
        )
        lines = capsys.readouterr().out.splitlines()
        assert [line.partition("=")[0] for line in lines] == [
            "docs_only",
            "tools",
            "runner",
            "apple",
        ], job
        assert all(OUTPUT_LINE.fullmatch(line) for line in lines), job


@pytest.mark.parametrize("lock", [True, False], ids=["with the lock", "without it"])
def test_impact_starts_no_more_processes_than_the_base(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    lock: bool,
) -> None:
    base = impact_project(tmp_path, lock, monkeypatch)
    over = {}
    for change, edits in CHANGES.items():
        (tmp_path / "app.py").write_text("A = 1\n")
        (tmp_path / file_name("beta")).write_text("#" * SIZES["beta"])
        for name, text in edits.items():
            (tmp_path / name).write_text(text)
        for job in ("1", "rest", None):
            STARTS.count = 0
            STARTS.counting = True
            ci_jobs.impact_outputs(
                tmp_path, base, never_proven, ci_jobs.NO_LANGUAGES, job
            )
            STARTS.counting = False
            capsys.readouterr()
            if STARTS.count > BASE_STARTS[change]:
                over[f"{job} / {change}"] = (STARTS.count, BASE_STARTS[change])
    assert over == {}


@pytest.mark.parametrize("base", ["0123456789abcdef0123456789abcdef01234567", "main"])
def test_the_split_counts_twice_the_files_that_the_second_run_runs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, base: str
) -> None:
    from zone_rerun import rerun_behind_utc

    build(tmp_path, SIZES, TIMES)
    changed = {file_name("beta"), file_name("delta"), "lib.py"}
    judge_against(monkeypatch, tmp_path, base, changed)
    group = pytest_group(".", [shard_gate(3)])
    counted = watch_repeated(monkeypatch)
    ran = watch_second_runs(monkeypatch)
    for part in ("1", "2", "3"):
        chosen = shards.shard_groups([group], part)[0]
        gate = chosen["checks"][0]
        command, _ = shards.part_command(tmp_path, chosen, gate, COMMAND, None, 300)
        rerun_behind_utc(tmp_path, chosen, gate, command, (lambda: 300, base))
    names = {file_name(name) for name in SIZES}
    second_run = {word for command in ran for word in command if word in names}
    assert second_run == {file_name("beta"), file_name("delta")}
    assert set().union(*counted) == second_run


def test_a_test_file_that_changes_while_the_gate_runs_is_left_to_the_next_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from zone_rerun import changed_test_files

    plain_settings(monkeypatch)
    for name in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"):
        monkeypatch.delenv(name, raising=False)
    build(tmp_path, SIZES, TIMES)
    for words in (
        ("init", "-q", "-b", "main"),
        ("add", "-A"),
        ("commit", "-qm", "one"),
    ):
        git(tmp_path, *words)
    group = pytest_group(".", [shard_gate(3)])
    monkeypatch.setitem(KEPT, "references", {("freshness base",): (tmp_path, "HEAD")})
    assert lists(tmp_path) == ONCE
    (tmp_path / file_name("beta")).write_text("#" * 701)
    assert changed_test_files(tmp_path, group, "HEAD", tmp_path, "python-tests") == []
    monkeypatch.setitem(KEPT, "references", {})
    assert changed_test_files(tmp_path, group, "HEAD", tmp_path, "python-tests") == [
        file_name("beta")
    ]
