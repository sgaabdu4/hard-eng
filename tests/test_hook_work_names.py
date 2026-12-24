import os
import tempfile
from collections import Counter
from pathlib import Path
from unittest.mock import patch

import pytest
from conftest import commit, init
from test_hook_work import (
    case_repository,
    count_table,
    hooks_repository,
    quiet_calls,
    run_command,
    verdicts,
    write_hooks,
)

import hook_work


def test_head_only_names_opens_above_both_base_copies(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base_body = """if '-control-case' in os.getcwd():
        open('control-only', 'a').close()
    else:
        open('base-only', 'a').close()"""
    head_body = """open('control-only', 'a').close()
    (Path.cwd() / 'head-only').open('a').close()"""
    source, base, head = hooks_repository(tmp_path, head_body, base_body=base_body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    paths = [line for line in lines if line.startswith("    ")]
    assert paths == ["    clone '/head-only': base 0, head 1, control 0"]


def test_open_diagnostics_mask_home_and_source_checkout_prefixes(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    home = tmp_path / "private-home"
    home.mkdir()
    log = home / "example.log"
    log.write_text("example")
    monkeypatch.setenv("HOME", str(home))
    source_hook = tmp_path / "hooks-repository/.hooks/fakework.py"
    body = f"open({str(log)!r}).close()\n    open({str(source_hook)!r}).close()"
    source, base, head = hooks_repository(tmp_path, body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    paths = {line for line in lines if line.startswith("    ")}
    assert paths == {
        "    '~/example.log': base 0, head 1, control 0",
        "    source '/.hooks/fakework.py': base 0, head 1, control 0",
    }


def test_open_diagnostics_mask_a_linked_home_and_its_target(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    home = tmp_path / "home"
    home.symlink_to(tmp_path / "target", target_is_directory=True)
    home.resolve().mkdir()
    monkeypatch.setenv("HOME", str(home))
    body = (
        f"open({str(home / 'one')!r}, 'a').close()\n"
        f"    open({str(home.resolve() / 'two')!r}, 'a').close()"
    )
    source, base, head = hooks_repository(tmp_path, body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    assert {line for line in lines if line.startswith("    ")} == {
        "    '~/one': base 0, head 1, control 0",
        "    '~/two': base 0, head 1, control 0",
    }


def test_count_diagnostics_group_random_folders_and_pid_files(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    body = """control = '-control-case' in os.getcwd()
    part = 'abcdefgh' if control else 'ijklmnop'
    import tempfile
    root = Path(tempfile.gettempdir())
    temporary = root / f'hard-eng-pushes-{os.getuid()}' / f'hard-eng-push-{part}'
    temporary.mkdir(parents=True, exist_ok=True)
    for _ in range(2 if control else 1):
        (temporary / 'result.log').open('a').close()
        (root / f'hard-eng-gate-times.json.{os.getpid()}.tmp').open('a').close()"""
    source, base, head = hooks_repository(tmp_path, body, base_body=body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    paths = [line for line in lines if line.startswith("    ")]
    assert paths == [
        "    temp '/hard-eng-gate-times.json.<pid>.tmp': base 1, control 2",
        f"    temp '/hard-eng-pushes-{os.getuid()}/hard-eng-push-<id>/result.log': base 1, control 2",
    ]


@pytest.mark.parametrize("word", ["entries", "jscpd", "fallow", "mutation", "gate"])
def test_generated_report_folders_leave_only_the_extra_tracked_open(
    word: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    case = case_repository(tmp_path)
    tracked = case / "hard-eng-reports" / "extra"
    tracked.parent.mkdir()
    tracked.write_text("tracked")
    commit(case, "add a tracked report")
    body = f"""import tempfile
    with tempfile.TemporaryDirectory(prefix='hard-eng-{word}-') as folder:
        report = Path(folder) / 'current.json'
        report.write_text('{{}}')
        report.read_text()"""
    source, base, head = hooks_repository(
        tmp_path, body + "\n    open('hard-eng-reports/extra').close()", base_body=body
    )
    lines = run_command(capsys, source, case, base, head, "--entry", "session")
    assert [line for line in lines if line.startswith("    ")] == [
        "    'hard-eng-reports/extra': base 0, head 1, control 0"
    ]


def test_temporary_dart_parser_files_leave_only_the_extra_open(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    body = """import tempfile
    with tempfile.TemporaryDirectory(prefix='hard-eng-dart-parser-') as folder:
        for name in ('pubspec.yaml', 'pubspec.lock', 'classify.dart'):
            (Path(folder) / name).write_text('parser')"""
    source, base, head = hooks_repository(
        tmp_path, body + "\n    open('marker.txt').close()", base_body=body
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    assert [line for line in lines if line.startswith("    ")] == [
        "    'marker.txt': base 0, head 1, control 0"
    ]


def test_tracked_plan_folders_keep_separate_open_counts(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    case = case_repository(tmp_path)
    for word in ("workflow", "coverage"):
        plan = case / "features" / f"hard-eng-ci-{word}" / "PLAN.md"
        plan.parent.mkdir(parents=True)
        plan.write_text(word)
    commit(case, "add two tracked plans")
    body = """for word in ('workflow', 'coverage'):
        plan = Path('features') / f'hard-eng-ci-{word}' / 'PLAN.md'
        plan.read_text()
        plan.absolute().read_text()"""
    source, base, head = hooks_repository(tmp_path, body)
    lines = run_command(capsys, source, case, base, head, "--entry", "session")
    assert [line for line in lines if line.startswith("    ")] == [
        "    'features/hard-eng-ci-coverage/PLAN.md': base 0, head 1, control 0",
        "    'features/hard-eng-ci-workflow/PLAN.md': base 0, head 1, control 0",
        "    clone '/features/hard-eng-ci-coverage/PLAN.md': base 0, head 1, control 0",
        "    clone '/features/hard-eng-ci-workflow/PLAN.md': base 0, head 1, control 0",
    ]


def test_pre_push_names_only_the_extra_tracked_plan(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    quiet_calls(monkeypatch)
    monkeypatch.setenv("PYTHONPATH", str(hook_work.SOURCE / ".hooks"))
    case = case_repository(tmp_path)
    for word in ("workflow", "coverage"):
        plan = case / "features" / f"hard-eng-ci-{word}" / "PLAN.md"
        plan.parent.mkdir(parents=True)
        plan.write_text(word)
    commit(case, "add two plans to the push")
    body = """if 'pre-push' in os.sys.argv:
        from ship_actions import snapshot
        with snapshot(Path.cwd(), 'HEAD', os.environ.copy(), prepare=False) as project:
            workflow = project / 'features/hard-eng-ci-workflow/PLAN.md'
            workflow.read_text()
            (project / 'features/hard-eng-ci-coverage/PLAN.md').read_text()"""
    source, base, head = hooks_repository(
        tmp_path, body + "\n            workflow.read_text()", base_body=body
    )
    lines = run_command(capsys, source, case, base, head, "--entry", "pre-push")
    path = f"/hard-eng-pushes-{os.getuid()}/hard-eng-push-<id>/project/features/hard-eng-ci-workflow/PLAN.md"
    assert [line for line in lines if line.startswith("    ")] == [
        f"    temp {path!r}: base 1, head 2, control 1"
    ]


def test_pre_push_groups_project_imports_but_keeps_literal_reads(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    quiet_calls(monkeypatch)
    monkeypatch.setenv("PYTHONPATH", str(hook_work.SOURCE / ".hooks"))
    case = case_repository(tmp_path)
    source_dir = case / "src"
    source_dir.mkdir()
    (source_dir / "app.py").write_text("value = 42\n")
    (source_dir / "early.py").write_text("value = 17\n")
    commit(case, "add a project module")
    body = """if 'pre-push' in os.sys.argv:
        from ship_actions import snapshot
        with snapshot(Path.cwd(), 'HEAD', os.environ.copy(), prepare=False) as project:
            subprocess.run([os.sys.executable, '-c', 'import early'], cwd=project / 'src', check=True)
            os.sys.path.insert(0, str(project / 'src'))
            import app
            cache = Path(app.__spec__.cached)
            assert app.value == 42 and cache.is_file()
            literal = cache.parent / 'other.cpython-314.pyc.12345'
            (project / 'marker.txt').rename(literal)
            literal.read_bytes()"""
    source, base, head = hooks_repository(
        tmp_path, body + "\n            literal.read_bytes()", base_body=body
    )
    lines = run_command(capsys, source, case, base, head, "--entry", "pre-push")
    path = f"/hard-eng-pushes-{os.getuid()}/hard-eng-push-<id>/project/src/__pycache__/other.cpython-314.pyc.12345"
    assert [line for line in lines if line.startswith("    ")] == [
        f"    temp {path!r}: base 1, head 2, control 1"
    ]


@pytest.mark.parametrize("mode", ["normal", "-O", "-OO", "hidden", "plain"])
def test_pre_push_groups_pytest_writes_and_keeps_the_extra_read(
    mode: str,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    quiet_calls(monkeypatch)
    monkeypatch.setenv("PYTHONPATH", str(hook_work.SOURCE / ".hooks"))
    if mode == "hidden":
        hidden = tmp_path / ".cache/tmp"
        hidden.mkdir(parents=True)
        monkeypatch.setenv("TMPDIR", str(hidden))
        monkeypatch.setattr(tempfile, "tempdir", None)
    case = case_repository(tmp_path)
    (case / "app.py").write_text("value = 42\n")
    (case / "test_case.py").write_text(
        "from app import value\n"
        "def test_result(tmp_path):\n"
        "    path = tmp_path / 'result'\n"
        "    path.write_text(str(value))\n"
        "    assert path.read_text() == '42'\n"
    )
    commit(case, "add a test with temporary output")
    flags = [mode] if mode in ("-O", "-OO") else []
    action = f"subprocess.run([os.sys.executable, *{flags!r}, '-m', 'pytest', '-q', 'test_case.py'], cwd=project, check=True)"
    if mode == "plain":
        action = """import tempfile
            def write_cache(root):
                folder = Path(tempfile.mkdtemp(prefix='pytest-cache-files-', dir=root))
                (folder / 'README.md').write_bytes(b'cache')
                open(os.fsencode(folder / '.gitignore'), 'wb').close()
                os.close(os.open(folder / 'CACHEDIR.TAG', os.O_CREAT | os.O_RDWR))
            for root in (project, Path.cwd(), Path(os.environ['TMPDIR'])):
                write_cache(root)"""
    body = f"""if 'pre-push' in os.sys.argv:
        from ship_actions import snapshot
        with snapshot(Path.cwd(), 'HEAD', os.environ.copy(), prepare=False) as project:
            {action}"""
    source, base, head = hooks_repository(
        tmp_path, body + "\n            open('marker.txt').close()", base_body=body
    )
    with patch.object(hook_work, "count_lines", wraps=hook_work.count_lines) as report:
        lines = run_command(capsys, source, case, base, head, "--entry", "pre-push")
    measured = report.call_args.args[1]
    assert "pre-push: exit codes base 0 head 0 control 0" in lines
    groups = {
        side: hook_work.open_groups(paths, source)
        for side, paths in measured.opened.items()
    }
    assert groups["base"] == groups["control"]
    assert groups["head"] == groups["base"] + Counter({("", "marker.txt"): 1})
    assert [line for line in lines if line.startswith("    ")] == [
        "    'marker.txt': base 0, head 1, control 0"
    ]


def test_measure_ignores_the_callers_gate_store(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    store = tmp_path / "gate-store"
    store.mkdir()
    monkeypatch.setenv("HARD_ENG_GATE_STORE", str(store))
    monkeypatch.setenv("PYTHONPATH", str(hook_work.SOURCE / ".hooks"))
    body = """if 'pre-push' in os.sys.argv:
        from gate_times import record_gate_time
        record_gate_time(Path.cwd(), 'test', 1.0)"""
    source, base, head = hooks_repository(
        tmp_path, body + "\n        open('marker.txt').close()", base_body=body
    )
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "pre-push"
    )
    paths = [line for line in lines if line.startswith("    ")]
    env = hook_work.environment(source, None, tmp_path)
    assert (paths, list(store.iterdir()), "HARD_ENG_GATE_STORE" in env) == (
        ["    'marker.txt': base 0, head 1, control 0"],
        [],
        False,
    )


@pytest.mark.parametrize(
    "pattern",
    [
        pytest.param(
            "/hard-eng-pushes-42/hard-eng-push-<id>/project/features/workflow",
            id="tidy_guards.py:563+ship_actions.py:455",
        ),
        pytest.param("/hard-eng-entries-<id>/report", id="gitleaks_entries.py:157"),
        pytest.param("/hard-eng-gitleaks-<id>/report", id="gitleaks_scan.py:333"),
        pytest.param("/hard-eng-gate-<id>/report", id="gitleaks_scan.py:412"),
        pytest.param("/hard-eng-jscpd-<id>/report", id="reports.py:730"),
        pytest.param("/hard-eng-fallow-<id>/report", id="fallow_resolved.py:121"),
        pytest.param("/hard-eng-mutation-<id>/report", id="mutation.py:542"),
        pytest.param(
            "/hard-eng-dart-parser-<id>/classify.dart", id="dart_coverage.py:108"
        ),
        pytest.param("/tmp<id>/pipe", id="semgrep/commands/scan.py:1067"),
        pytest.param("/tmp<id>.txt", id="dependency_bump.py:67"),
        pytest.param("/tmp<id>.json", id="semgrep/core_runner.py:980"),
        pytest.param("/tmp<id>.yaml", id="semgrep/core_runner.py:1435"),
        pytest.param("/semgrep-<id>.yaml", id="semgrep/rule_lang.py:739"),
        pytest.param("/semgrep-<id>.json", id="semgrep/rule_lang.py:778"),
        pytest.param("/.semgrep/settings<id>.yml", id="semgrep/settings.py:123"),
        pytest.param("/hard-eng-gate-times.json.<pid>.tmp", id="gate_times.py:222"),
        pytest.param("/module.pyc.<id>", id="importlib/_bootstrap_external.py:205"),
        pytest.param(
            "/pytest-of-user/pytest-<id>/test_write0/result",
            id="_pytest/tmpdir.py:206+254",
        ),
        pytest.param(
            "/hard-eng-pushes-42/hard-eng-push-<id>/project/.git/hard-eng/gate-cache/hard-eng-gate-times.json.<pid>.tmp",
            id="ship_actions.py:458+gate_times.py:222",
        ),
    ],
)
def test_known_temporary_places_compare_equal(pattern: str) -> None:
    records: hook_work.OpenCounts = Counter(
        ("temp ", pattern.replace("<id>", number).replace("<pid>", number))
        for number in ("12345678", "87654321")
    )
    assert hook_work.open_groups(records) == {("temp ", pattern): 2}


@pytest.mark.parametrize(
    ("name", "expected"),
    [
        pytest.param(
            "/src/sub/__pycache__/app.cpython-314.pyc.12345",
            "/src/sub/__pycache__/app.cpython-314.pyc.<id>",
            id="importlib/_bootstrap_external.py:307+205",
        ),
        pytest.param(
            "/tests/__pycache__/test_app.cpython-314-pytest-9.2.0.pyc.12345",
            "/tests/__pycache__/test_app.cpython-314-pytest-9.2.0.pyc.<pid>",
            id="_pytest/assertion/rewrite.py:315",
        ),
        pytest.param(
            "/pkg/pytest-cache-files-abcdefgh/.gitignore",
            "/pkg/pytest-cache-files-<id>/.gitignore",
            id="_pytest/cacheprovider.py:67+76",
        ),
        ("/src/app.cpython-314.pyc.12345", None),
        ("/src/__pycache__/app.cpython-314.opt-3.pyc.12345", None),
        ("/src/__pycache__/app.cpython-314.opt-1.pyc.12345.bak", None),
        ("/src/__pycache__/app.cpython-314.pyo.12345", None),
        ("/tests/__pycache__/test_app.cpython-314-pytest-9.2.0.pyo.12345.bak", None),
        ("/src/__pycache__/app.cpython-314.pyc.bak", None),
        ("/tests/test_app.cpython-314-pytest-9.2.0.pyc.12345", None),
        ("/pkg/pytest-cache-files-abcdefgh/tracked", None),
    ],
)
def test_cache_writers_keep_other_names_and_reads(
    name: str, expected: str | None
) -> None:
    assert hook_work.grouped_open_name("clone ", name) == name
    assert hook_work.grouped_open_name("clone ", name, writing=True) == (
        expected or name
    )


def test_pytest_cleanup_groups_only_the_generated_directory() -> None:
    root = "/pytest-of-user/garbage-"
    names = (
        "f6546a02-0917-40f0-a3ec-012345678901",
        "01234567-89ab-4cde-8f00-012345678901",
    )
    records: hook_work.OpenCounts = Counter(("temp ", root + name) for name in names)
    assert hook_work.open_groups(records) == {("temp ", root + "<id>"): 2}


@pytest.mark.parametrize(
    "name",
    [
        "/abcdefgh",
        "/abcdefgh/report",
        "/hard-eng-sample-abcdefgh/report",
        "/hard-eng-push-abcdefgh/project/report",
        "/elsewhere/hard-eng-entries-abcdefgh/report",
        "/hard-eng-pushes-X/hard-eng-push-abcdefgh/project/report",
        "/elsewhere/module.pyc.12345",
        "/elsewhere/__pycache__/agent_hooks.cpython-314.pyc.12345",
        "/src/app.cpython-314.pyc.12345",
        "/src/__pycache__/app.cpython-314.pyc.bak",
        "/.hooks/__pycache__/agent_hooks.cpython-314.pyc.12345",
        "/.hooks/__pycache__/tracked.pyc.12345",
        "/tests/__pycache__/test_app.cpython-314-pytest-9.2.0.pyc.12345",
        "/pytest-cache-files-abcdefgh/README.md",
        "/pytest-of-user/pytest-current/result",
        "/elsewhere/pytest-42/result",
        "/pytest-of-user/garbage-abcdefgh",
        "/elsewhere/garbage-f6546a02-0917-40f0-a3ec-012345678901",
        "/elsewhere/hard-eng-gate-times.json.123.tmp",
        "/tmpabcdefgh.unknown",
        "/semgrep-abcdefgh.unknown",
    ],
)
def test_other_names_stay_literal(name: str) -> None:
    push = "/hard-eng-pushes-42/hard-eng-push-abcdefgh/project"
    records: hook_work.OpenCounts = Counter(
        {("temp ", name): 1, ("temp ", push + name): 2}
    )
    assert hook_work.open_groups(records) == {
        ("temp ", name): 1,
        ("temp ", "/hard-eng-pushes-42/hard-eng-push-<id>/project" + name): 2,
    }


def test_groups_temporary_bytecode_settings_and_directory_probes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("TMPDIR", str(tmp_path))
    records: hook_work.OpenCounts = Counter(
        {
            ("temp ", "/module.pyc.123456"): 1,
            ("temp ", "/module.pyc.678901"): 1,
            ("", str(tmp_path / ".semgrep/settings43byy43l.yml")): 1,
            ("", str(tmp_path / ".semgrep/settingsdk76hm0r.yml")): 1,
            ("", "/tmp/other-prefix-abcdefgh/report"): 1,
            ("", "/tmp/other-prefix-ijklmnop/report"): 1,
            ("clone ", "/coverage"): 1,
        }
    )
    assert hook_work.open_groups(records) == {
        ("temp ", "/module.pyc.<id>"): 2,
        ("temp ", "/.semgrep/settings<id>.yml"): 2,
        ("temp ", "/other-prefix-abcdefgh/report"): 1,
        ("temp ", "/other-prefix-ijklmnop/report"): 1,
        ("clone ", "/coverage"): 1,
    }


def test_temporary_gate_and_semgrep_files_keep_tracked_names_literal() -> None:
    cache = "/.git/hard-eng/gate-cache/hard-eng-gate-times.json."
    settings = "/.semgrep/settings"
    records: hook_work.OpenCounts = Counter(
        {
            ("clone ", cache + "123.tmp"): 3,
            ("clone ", cache + "456.tmp"): 3,
            ("~", settings + "abcdefgh.yml"): 1,
            ("~", settings + "ijklmnop.yml"): 1,
            ("clone ", settings + "abcdefgh.yml"): 1,
            ("clone ", "/hard-eng-gate-times.json.123.tmp"): 1,
        }
    )
    assert hook_work.open_groups(records) == {
        ("clone ", cache + "<pid>.tmp"): 6,
        ("~", settings + "<id>.yml"): 2,
        ("clone ", settings + "abcdefgh.yml"): 1,
        ("clone ", "/hard-eng-gate-times.json.123.tmp"): 1,
    }


def test_file_open_records_add_up_with_child_pipes_and_exec(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    after_exec = "open('child-after-exec', 'a').close()"
    child = (
        "import os, sys\nopen('child-before-exec', 'a').close()\n"
        f"os.execv(sys.executable, [sys.executable, '-c', {after_exec!r}])"
    )
    body = (
        "open('parent-open', 'a').close()\n"
        f"    subprocess.run([os.sys.executable, '-c', {child!r}], "
        "capture_output=True, check=True)"
    )
    source, base, head = hooks_repository(tmp_path, body, base_body=body)
    counted_runs = hook_work.counted_runs

    def verify_counts(
        clones: dict[str, hook_work.Clone], count_runs: int
    ) -> tuple[hook_work.Counted, dict[str, str], dict[str, hook_work.OpenCounts]]:
        counted, last_lines, opened = counted_runs(clones, count_runs)
        for side, low in hook_work.lows(counted, hook_work.FILE_OPENS).items():
            paths = opened[side]
            for path in ("parent-open", "child-before-exec", "child-after-exec"):
                assert paths["", path] == 1
            assert paths.total() == low
        return counted, last_lines, opened

    monkeypatch.setattr(hook_work, "counted_runs", verify_counts)
    run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )


@pytest.mark.parametrize("module", ["gate_memory", "another_reader"])
def test_only_stat_reads_under_the_memory_sampler_get_their_own_count(
    module: str, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    paths = [tmp_path / name for name in ("123/stat", "worker/stat", "123/status")]
    for path in paths:
        path.parent.mkdir(exist_ok=True)
        path.touch()
    source = tmp_path / "hooks-repository"
    init(source)
    (source / ".hooks").mkdir()
    (source / ".hooks" / f"{module}.py").write_text(
        "import os\n\n"
        "def read_one(path):\n    open(path).close()\n\n"
        "def resident_by_session(paths):\n"
        "    try:\n        read_one(f'/proc/{os.getpid()}/stat')\n"
        "    except FileNotFoundError:\n        pass\n"
        "    for path in paths:\n        read_one(path)\n"
    )
    body = (
        f"import {module}\n    {module}.resident_by_session({tuple(map(str, paths))!r})"
    )
    base = write_hooks(source, "base", body)
    head = write_hooks(source, "head", body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    rows = count_table(lines, "session")
    reads = int(module == "gate_memory")
    assert rows.get("sampler reads") == [reads, reads, reads, 0]
    assert rows["sampler scans"] == [reads, reads, reads, 0]
    assert verdicts(lines)["session"][0] == "yes"


def test_a_stat_open_outside_the_sampler_still_fails_the_strict_count(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    if Path("/proc/self/stat").is_file():
        body = "open(f'/proc/{os.getpid()}/stat').close()"
        path = "/proc/<pid>/stat"
    else:
        body = """Path('fixture/123').mkdir(parents=True, exist_ok=True)
    open('fixture/123/stat', 'a').close()"""
        path = "fixture/123/stat"
    source, base, head = hooks_repository(tmp_path, body)
    lines = run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    rows = count_table(lines, "session")
    base_opens, head_opens, control_opens, _ = rows["file opens"]
    assert (head_opens, control_opens) == (base_opens + 1, base_opens)
    assert rows.get("sampler reads") == [0, 0, 0, 0]
    assert verdicts(lines)["session"][0] == "no"
    assert f"    {path!r}: base 0, head 1, control 0" in lines


def sampler_runs(*samples: tuple[int, int]) -> hook_work.Runs:
    return [
        {
            **dict.fromkeys(hook_work.COUNTS, 10),
            "sampler reads": reads,
            "sampler scans": scans,
            "exit": 0,
            "outcome": "0",
            "failed gates": "",
        }
        for reads, scans in samples
    ]


@pytest.mark.parametrize(
    ("head_reads", "control_scans", "expected"),
    [
        (27, 13, "yes"),
        (30, 13, "yes"),
        (31, 13, "no"),
        (39, 13, "no"),
        (39, 26, "yes"),
        (40, 26, "no"),
    ],
)
def test_sampler_rate_allows_the_larger_measured_spread(
    head_reads: int, control_scans: int, expected: str
) -> None:
    counted = {
        "base": sampler_runs((26, 13), (30, 14)),
        "head": sampler_runs((head_reads, 13)),
        "control": sampler_runs((26, control_scans)),
    }
    timing = hook_work.Timings([dict.fromkeys(hook_work.SIDES, 1.0)], 0.0)
    assert hook_work.noise(counted, "sampler reads") == 4
    line = hook_work.verdict("pre-push", counted, timing, None)
    assert f"counts head <= base: {expected}" in line
    assert ("sampler reads per scan above the allowed spread" in line) == (
        expected == "no"
    )


def test_sampler_verdict_uses_the_counts_in_the_table(tmp_path: Path) -> None:
    counted = {
        "base": sampler_runs((27, 13)) * 5,
        "head": sampler_runs((26, 13)) + sampler_runs((29, 13)) * 4,
        "control": sampler_runs((26, 13)) + sampler_runs((30, 15)) * 4,
    }
    timing = hook_work.Timings([dict.fromkeys(hook_work.SIDES, 1.0)], 0.0)
    measured = hook_work.Measured(counted, timing, {}, {})
    lines = hook_work.count_lines("pre-push", measured, tmp_path)
    rows = count_table(lines, "pre-push")
    assert rows["sampler reads"] == [27, 26, 26, 4]
    assert rows["sampler scans"] == [13, 13, 13, 2]
    line = hook_work.verdict("pre-push", counted, timing, None)
    assert "sampler reads" not in line
    assert "counts head <= base: yes" in line


@pytest.mark.parametrize(
    ("base", "head", "control", "expected"),
    [
        ((32, 16), (1000, 16), (32, 16), "no"),
        ((32, 16), (1000, 500), (32, 16), "yes"),
        ((32, 16), (34, 16), (30, 16), "yes"),
        ((32, 16), (35, 16), (30, 16), "no"),
        ((0, 0), (0, 0), (0, 0), "yes"),
        ((0, 0), (1, 0), (0, 0), "no"),
    ],
)
def test_verdict_judges_sampler_reads_per_scan(
    base: tuple[int, int],
    head: tuple[int, int],
    control: tuple[int, int],
    expected: str,
) -> None:
    counted = {
        "base": sampler_runs(base),
        "head": sampler_runs(head),
        "control": sampler_runs(control),
    }
    timing = hook_work.Timings([dict.fromkeys(hook_work.SIDES, 1.0)], 0.0)
    line = hook_work.verdict("session", counted, timing, None)
    assert f"counts head <= base: {expected}" in line
    assert ("sampler reads" in line) == (expected == "no")
