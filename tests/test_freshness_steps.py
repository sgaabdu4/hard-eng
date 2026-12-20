"""The steps that the freshness gate prints must run word for word."""

import json
import shlex
import sys
from pathlib import Path

import pytest
from freshness import BUMP_HINT, HOLD_HINT, repair_text
from test_freshness import (
    PUB_UPGRADE,
    PYPI,
    Registry,
    check,
    freshness_gate,
    moves,
    poetry_dry_run,
)

SPLIT_LOCK = (
    '[[package]]\nname = "pytest"\nversion = "8.4.2"\n'
    "markers = 'python_version == \"3.9\"'\n\n"
    '[[package]]\nname = "pytest"\nversion = "10.0.0"\n'
    "markers = 'python_version >= \"3.10\"'\n\n"
    '[[package]]\nname = "pyyaml"\nversion = "6.0.1"\n'
    "markers = 'python_version == \"3.9\"'\n\n"
    '[[package]]\nname = "pyyaml"\nversion = "6.0.3"\n'
    "markers = 'python_version >= \"3.10\"'\n"
)


def row(name: str, current: str, latest: str) -> str:
    return json.dumps([{"name": name, "version": current, "latest_version": latest}])


def added_entries(step: str) -> list[str]:
    command = step.split("`")[1]
    return shlex.split(command.partition("uvx poetry add ")[2])


def test_the_poetry_step_is_the_add_its_dry_run_proved(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (tmp_path / "pyproject.toml").write_text(
        '[project]\nrequires-python = ">=3.9"\n'
        '[dependency-groups]\ndev = ["pytest~=7.2"]\n'
    )
    log = poetry_dry_run(
        tmp_path, monkeypatch, "  - Installing pytest (9.2.0)\n", status=0
    )
    with pytest.raises(ValueError, match="baseline repair") as failure:
        check(tmp_path, "poetry", row("pytest", "7.4.4", "9.2.0"))
    asked = log.read_text().split(" age=")[0].split()
    assert added_entries(str(failure.value)) == asked[asked.index("--group") :]
    assert added_entries(str(failure.value)) == ["--group", "dev", "pytest>=7.4.4"]


def test_a_split_lock_floors_each_entry_at_its_oldest_locked_version(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (tmp_path / "pyproject.toml").write_text(
        '[dependency-groups]\ndev = ["pytest>=8"]\n'
    )
    (tmp_path / "poetry.lock").write_text(SPLIT_LOCK)
    log = poetry_dry_run(tmp_path, monkeypatch, moves(("pytest", "10.0.0", "10.1.0")))
    with pytest.raises(ValueError, match="baseline repair") as failure:
        check(tmp_path, "poetry", row("pytest", "10.0.0", "10.1.0"))
    assert "pytest>=8.4.2 age=" in log.read_text()
    assert added_entries(str(failure.value)) == ["--group", "dev", "pytest>=8.4.2"]


def test_a_capitalised_name_finds_its_entry_on_a_split_lock(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (tmp_path / "pyproject.toml").write_text('[dependency-groups]\ndev = ["PyYAML"]\n')
    (tmp_path / "poetry.lock").write_text(SPLIT_LOCK)
    log = poetry_dry_run(tmp_path, monkeypatch, moves(("PyYAML", "6.0.3", "6.0.4")))
    with pytest.raises(ValueError, match="baseline repair") as failure:
        check(tmp_path, "poetry", row("PyYAML", "6.0.3", "6.0.4"))
    assert "PyYAML>=6.0.1 age=" in log.read_text()
    assert added_entries(str(failure.value)) == ["--group", "dev", "PyYAML>=6.0.1"]


def uv_registry(*versions: tuple[str, str]) -> Registry:
    upload = [{"upload_time_iso_8601": "2020-01-01T00:00:00.000000Z"}]
    return Registry(
        {
            f"{PYPI}{name}/json": json.dumps({"releases": {latest: upload}})
            for name, latest in versions
        }
    )


def uv_failure(tmp_path: Path, tree: str, *versions: tuple[str, str]) -> str:
    with pytest.raises(ValueError, match="baseline repair") as failure:
        check(tmp_path, "uv", tree, uv_registry(*versions))
    return str(failure.value)


def test_the_uv_step_raises_each_entry_in_its_package_and_section(
    tmp_path: Path,
) -> None:
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "mcp"\n')
    tree = (
        "mcp-simple-tool v0.1.0\n"
        "├── anyio v4.14.2 (latest: v4.16.0)\n"
        "└── pytest v9.1.1 (group: dev) (latest: v9.2.0)\n"
        "mcp v1.0.0\n"
        "├── typer v0.17.4 (extra: cli) (latest: v0.29.1)\n"
        "├── coverage[toml] v7.13.0 (group: dev) (latest: v7.17.2)\n"
        "└── httpx v0.27.0 (latest: v0.28.1)\n"
    )
    step = uv_failure(
        tmp_path,
        tree,
        ("anyio", "4.16.0"),
        ("pytest", "9.2.0"),
        ("typer", "0.29.1"),
        ("coverage", "7.17.2"),
        ("httpx", "0.28.1"),
    )
    assert (
        step.removesuffix(BUMP_HINT)
        .removesuffix(HOLD_HINT)
        .endswith(
            ". Run `uv add --package mcp-simple-tool 'anyio>=4.16.0'`, then "
            "`uv add --package mcp-simple-tool --group dev 'pytest>=9.2.0'`, then "
            "`uv add --package mcp --optional cli 'typer>=0.29.1'`, then "
            "`uv add --package mcp --group dev 'coverage[toml]>=7.17.2'`, then "
            "`uv add --package mcp 'httpx>=0.28.1'` in a separate PR first (baseline repair)."
        )
    )


def test_a_dynamic_dependency_list_gets_the_hand_step(tmp_path: Path) -> None:
    (tmp_path / "pyproject.toml").write_text(
        '[project]\nname = "app"\n[tool.uv.workspace]\nmembers = ["packages/*"]\n'
    )
    library = tmp_path / "packages/lib"
    library.mkdir(parents=True)
    (library / "pyproject.toml").write_text(
        '[project]\nname = "lib"\ndynamic = ["version", "dependencies"]\n'
    )
    tree = (
        "app v0.1.0\n"
        "└── httpx v0.27.0 (latest: v0.28.1)\n"
        "lib v0.1.0\n"
        "├── jsonschema v4.25.1 (latest: v4.26.0)\n"
        "└── pytest v9.1.1 (group: dev) (latest: v9.2.0)\n"
    )
    step = uv_failure(
        tmp_path,
        tree,
        ("httpx", "0.28.1"),
        ("jsonschema", "4.26.0"),
        ("pytest", "9.2.0"),
    )
    assert "`uv add --package app 'httpx>=0.28.1'`, then " in step
    assert "`uv add --package lib --group dev 'pytest>=9.2.0'`" in step
    assert (
        "Raise jsonschema to 4.26.0 by hand where lib declares its dynamic "
        "dependencies, then run `uv lock`."
    ) in step
    assert "uv add --package lib 'jsonschema" not in step
    assert "dependency_bump" not in step


def test_a_single_uv_project_gets_a_command_it_can_run_as_printed(
    tmp_path: Path,
) -> None:
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "demo"\n')
    step = uv_failure(
        tmp_path,
        "demo v0.1.0\n└── httpx v0.27.0 (latest: v0.28.1)\n",
        ("httpx", "0.28.1"),
    )
    assert "Run `uv add 'httpx>=0.28.1'` in a separate PR first" in step
    assert "<group>" not in step
    assert "--package" not in step


def test_a_stale_dependency_names_the_hold_beside_the_separate_pr(
    tmp_path: Path,
) -> None:
    (tmp_path / "pyproject.toml").write_text('[project]\nname = "demo"\n')
    step = uv_failure(
        tmp_path,
        "demo v0.1.0\n└── httpx v0.27.0 (latest: v0.28.1)\n",
        ("httpx", "0.28.1"),
    )
    assert step.removesuffix(BUMP_HINT).endswith(
        " Or, while a release cannot be taken yet, add a hold to this freshness "
        "check's `holds` in hard-eng.gates.json: package, version (the target "
        "above, or its series such as 5.*), reason, and until (at most 14 days ahead)."
    )


def test_the_uv_step_keeps_the_marker_and_the_extras_of_the_declared_entry(
    tmp_path: Path,
) -> None:
    (tmp_path / "pyproject.toml").write_text(
        '[project]\nname = "demo"\n'
        "dependencies = [\"requests>=2.20; sys_platform != 'win32'\","
        ' "rich[jupyter]>=10", "httpx[http2]>=0.20; python_version >= \'3.10\'"]\n'
        "[dependency-groups]\ndev = [\"pytest>=8; os_name == 'posix'\"]\n"
        "[project.optional-dependencies]\ncli = [\"click>=7; sys_platform != 'win32'\"]\n"
    )
    tree = (
        "demo v0.1.0\n"
        "├── requests v2.20.0 (latest: v2.34.2)\n"
        "├── rich v10.0.0 (latest: v14.0.0)\n"
        "├── httpx v0.20.0 (latest: v0.28.1)\n"
        "├── pytest v8.0.0 (group: dev) (latest: v9.2.0)\n"
        "└── click v7.0.0 (extra: cli) (latest: v8.1.0)\n"
    )
    step = uv_failure(
        tmp_path,
        tree,
        ("requests", "2.34.2"),
        ("rich", "14.0.0"),
        ("httpx", "0.28.1"),
        ("pytest", "9.2.0"),
        ("click", "8.1.0"),
    )
    commands = [
        part.split("`")[0] for part in step.split("Run `")[1].split("`, then `")
    ]
    asked = [shlex.split(command.removeprefix("uv add ")) for command in commands]
    assert asked == [
        [
            "requests>=2.34.2; sys_platform != 'win32'",
            "rich[jupyter]>=14.0.0",
            "httpx[http2]>=0.28.1; python_version >= '3.10'",
        ],
        ["--group", "dev", "pytest>=9.2.0; os_name == 'posix'"],
        ["--optional", "cli", "click>=8.1.0; sys_platform != 'win32'"],
    ]


NUMPY_LOCK = (
    '[[package]]\nname = "numpy"\nversion = "1.26.4"\n'
    "markers = 'python_version < \"3.10\"'\n\n"
    '[[package]]\nname = "numpy"\nversion = "2.1.0"\n'
    "markers = 'python_version >= \"3.10\"'\n"
)


@pytest.mark.parametrize(
    ("declaration", "entry"),
    [
        (
            "[project]\ndependencies = [\"numpy>=2.1; python_version >= '3.10'\"]\n",
            "numpy>=2.1; python_version >= '3.10'",
        ),
        (
            '[dependency-groups]\ndev = ["numpy~=2.1.0"]\n',
            "numpy>=2.1.0",
        ),
        (
            '[tool.poetry.dependencies]\nnumpy = "^2.1"\n',
            "numpy>=2.1",
        ),
        (
            '[project]\ndependencies = ["numpy<3"]\n',
            "numpy>=1.26.4",
        ),
        (
            '[project]\ndependencies = ["numpy"]\n',
            "numpy>=1.26.4",
        ),
    ],
)
def test_the_poetry_floor_is_never_below_the_declared_lower_bound(
    tmp_path: Path, declaration: str, entry: str
) -> None:
    from poetry_freshness import poetry_steps

    (tmp_path / "pyproject.toml").write_text(declaration)
    (tmp_path / "poetry.lock").write_text(NUMPY_LOCK)
    step = poetry_steps(tmp_path, [("numpy", "2.1.0", "2.3.0")], True)
    assert entry in added_entries(step)


def test_behind_deduplicates_and_fetches_in_parallel_and_caches_registry_json(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import io
    import json
    import threading
    from contextlib import nullcontext

    import freshness
    import https_open
    from project_files import keeping

    barrier = threading.Barrier(2, timeout=2)
    seen: list[str] = []
    lock = threading.Lock()

    def eligible(name: str) -> str:
        with lock:
            seen.append(name)
        barrier.wait()
        return "2.0.0"

    stale = freshness.behind([("a", "1.0.0"), ("b", "1.0.0"), ("a", "1.5.0")], eligible)
    assert stale == [
        ("a", "1.0.0", "2.0.0"),
        ("b", "1.0.0", "2.0.0"),
        ("a", "1.5.0", "2.0.0"),
    ]
    assert sorted(seen) == ["a", "b"]

    hits = 0

    def fake_open(_req: object, timeout: int = 60) -> object:
        nonlocal hits
        hits += 1
        return nullcontext(io.BytesIO(json.dumps({"ok": True}).encode()))

    monkeypatch.setattr(https_open, "open_https", fake_open)
    with keeping("freshness"):
        assert freshness.fetch_json("https://pypi.org/pypi/demo/json") == {"ok": True}
        assert freshness.fetch_json("https://pypi.org/pypi/demo/json") == {"ok": True}
    assert hits == 1


def test_run_gates_caches_shared_registry_fetch_across_groups(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import io
    import json
    import sys
    from contextlib import nullcontext

    import gate_runner
    import https_open
    from conftest import init
    from gate_config import Group

    root = tmp_path / "repo"
    init(root)
    payload = {
        "releases": {
            "2.0.0": [{"upload_time_iso_8601": "2020-01-01T00:00:00Z", "yanked": False}]
        }
    }
    tree_out = "app v0.1.0\n└── demo v2.0.0 (latest: v2.0.0)\n"
    groups: list[Group] = []
    for name in ("pkg_a", "pkg_b"):
        (root / name).mkdir()
        groups.append(
            {
                "name": name,
                "path": name,
                "language": "python",
                "sources": ["."],
                "depends_on": [],
                "checks": [
                    {
                        "name": "freshness",
                        "role": "freshness",
                        "parallel": True,
                        "command": [
                            sys.executable,
                            "-c",
                            f"print({tree_out!r}, end='')",
                        ],
                        "report": {
                            "type": "freshness",
                            "path": "coverage/freshness.txt",
                            "stdout": True,
                        },
                    }
                ],
            }
        )
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"version": 1, "packages": groups, "shared": []})
    )
    hits = 0

    def fake_open(_req: object, timeout: int = 60) -> object:
        nonlocal hits
        hits += 1
        return nullcontext(io.BytesIO(json.dumps(payload).encode()))

    monkeypatch.setattr(https_open, "open_https", fake_open)
    monkeypatch.setattr(gate_runner, "ROOT", root)
    assert gate_runner.run_gates(groups, 60, None) is False
    assert hits == 1


def test_fetch_json_caches_failures_across_concurrent_callers(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import threading
    from concurrent.futures import ThreadPoolExecutor

    import freshness
    import https_open
    from project_files import keeping

    entered = threading.Event()
    release = threading.Event()
    hits = 0

    def slow_timeout(_req: object, timeout: int = 60) -> object:
        nonlocal hits
        hits += 1
        entered.set()
        release.wait(timeout=2)
        raise TimeoutError("registry timed out")

    monkeypatch.setattr(https_open, "open_https", slow_timeout)
    url = "https://pypi.org/pypi/slow-fail/json"

    def call() -> BaseException | None:
        try:
            freshness.fetch_json(url)
        except TimeoutError as err:
            return err
        return None

    with keeping("freshness"), ThreadPoolExecutor(max_workers=4) as pool:
        first = pool.submit(call)
        assert entered.wait(timeout=2)
        others = [pool.submit(call) for _ in range(3)]
        release.set()
        results = [first.result(), *(f.result() for f in others)]
    assert hits == 1
    assert all(isinstance(err, TimeoutError) for err in results)


IOS_REFRESH = "`flutter build ios --config-only`"


@pytest.mark.parametrize("platform", ["darwin", "linux"])
@pytest.mark.parametrize("ios", [True, False], ids=["ios", "no-ios"])
def test_the_flutter_update_step_refreshes_the_ios_lock_files_only_with_an_ios_folder(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, ios: bool, platform: str
) -> None:
    """A Flutter update that leaves the iOS lock files stale fails CI's iOS job; a project with no iOS folder keeps the plain step, and away from a Mac the refresh is named as a Mac step."""
    monkeypatch.setattr(sys, "platform", platform)
    if ios:
        (tmp_path / "ios").mkdir()
    stale = [("build_runner", "2.16.2", "2.17.1")]
    gate = freshness_gate("flutter")
    step = repair_text("flutter", gate, tmp_path / "r", tmp_path, (stale, False))
    upgrade = f"Run `flutter {PUB_UPGRADE} build_runner`"
    expected = {
        False: f"{upgrade} in this PR.",
        True: f"{upgrade}, then {IOS_REFRESH} in this PR."
        if platform == "darwin"
        else f"{upgrade} in this PR. Then, on a Mac, run {IOS_REFRESH} "
        "to refresh the iOS lock files.",
    }
    assert step == expected[ios]
