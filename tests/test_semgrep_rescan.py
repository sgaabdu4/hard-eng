"""A Semgrep scan that ran out of time on named files runs again with Semgrep's own include option for each left file, and a file fails the gate only when every scan ran out of time on it."""

import json
from contextlib import nullcontext
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import IO, NamedTuple

import pytest
from conftest import init
from gate_config import Gate, Group, JsonObject, JsonValue

SCAN = [
    "semgrep",
    "scan",
    "--config",
    "p/default",
    "--jobs",
    "2",
    "--error",
    "--strict",
    "--time",
    "--json",
    "--output",
    "coverage/semgrep.json",
    ".",
]
FINDING: JsonObject = {
    "check_id": "rule",
    "path": "a.py",
    "start": {"line": 3},
    "extra": {"message": "Compile this constant regex"},
}


def report(
    scanned: list[str],
    timed_out: list[JsonValue] | None = None,
    results: list[JsonValue] | None = None,
    errors: list[JsonValue] | None = None,
    skipped_rules: list[JsonValue] | None = None,
    directory: Path | None = None,
) -> JsonObject:
    return {
        "results": results or [],
        "errors": errors or [],
        "skipped_rules": skipped_rules or [],
        "paths": {"scanned": [name for name in scanned]},
        "time": {
            "rules": ["rule"],
            "targets": [
                {
                    "path": name,
                    "num_bytes": (directory / name).stat().st_size if directory else 10,
                }
                for name in scanned
            ],
            "fixpoint_timeouts": timed_out or [],
        },
    }


def timeout(name: str | None) -> JsonObject:
    return {"error_type": "Fixpoint timeout", "location": {"path": name}}


class Scan(NamedTuple):
    """What the stand-in for Semgrep does in one scan: the report that it writes, or None for no report, its exit code and its log."""

    document: JsonObject | None
    code: int = 0
    log: str = "Scan Status\nScan Summary\n"
    stops: bool = False


def gate_run(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    script: list[Scan],
    command: list[str] = SCAN,
) -> tuple[bool, list[list[str]]]:
    """Run the security gate with a stand-in for Semgrep that answers each scan from the script."""
    seen: list[list[str]] = []

    def scan(
        _group: Group,
        _gate: Gate,
        command: list[str],
        directory: Path,
        _timeout: float,
        _stdout: object,
        log: IO[str],
    ) -> object:
        seen.append(command)
        step = script[len(seen) - 1]
        if step.stops:
            raise TimeoutError
        if step.document is not None:
            path = directory / command[command.index("--output") + 1]
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(step.document))
        log.write(step.log)
        return SimpleNamespace(returncode=step.code)

    gate: Gate = {
        "name": "security",
        "role": "security",
        "command": command,
        "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
    }
    group: Group = {"path": ".", "checks": [gate]}
    monkeypatch.setattr(runner, "run_projects", scan)
    return runner.run_limited_gate(group, gate, 60, nullcontext(), [group]), seen


def kept_timeouts(runner: ModuleType) -> JsonValue:
    kept = json.loads((runner.ROOT / "coverage/semgrep.json").read_text())
    return kept["time"]["fixpoint_timeouts"]


BOTH = ["a.py", "b.py"]
ON_A = Scan(report(BOTH, [timeout("a.py")]))
LEFT_A = Scan(report(["a.py"], [timeout("a.py")]))
CLEAN_A = Scan(report(["a.py"]))


def test_the_retry_is_the_first_command_plus_one_include_for_each_left_file(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    from semgrep_report import semgrep_complete

    failed, seen = gate_run(runner, monkeypatch, [ON_A, CLEAN_A])
    printed = capsys.readouterr().out
    assert not failed
    first, retry = seen
    scan = first.index("scan") + 1
    assert retry == [*first[:scan], "--include=/a.py", *first[scan:]]
    assert "Semgrep ran out of time on a.py; scan 2 of 3" in printed
    assert printed.count("Scan Summary") == 1
    scanned, timeouts = semgrep_complete(runner.ROOT / "coverage/semgrep.json")
    assert scanned == set(BOTH)
    assert timeouts == []


def test_a_gate_with_its_own_include_retries_unchanged_because_semgrep_joins_includes(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import hot_paths

    asked: list[Path] = []
    real = hot_paths.show_prefix

    def spy(directory: Path) -> str | None:
        asked.append(directory)
        return real(directory)

    monkeypatch.setattr(hot_paths, "show_prefix", spy)
    command = [*SCAN[:-1], "--include=*.py", "."]
    failed, seen = gate_run(runner, monkeypatch, [ON_A, CLEAN_A], command)
    assert not failed
    assert seen[1] == seen[0]
    assert len(asked) == 1


def test_the_merged_report_keeps_the_scope_and_every_field_of_the_first_scan(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    first = json.loads(json.dumps(report(BOTH, [timeout("a.py")])))
    first["time"]["targets"][1]["num_bytes"] = 77
    first["version"] = "1.187.0"
    first["time"]["total_bytes"] = 87
    gate_run(runner, monkeypatch, [Scan(first), CLEAN_A])
    kept = json.loads((runner.ROOT / "coverage/semgrep.json").read_text())
    assert kept == {**first, "time": {**first["time"], "fixpoint_timeouts": []}}


def test_a_retry_changes_only_the_files_that_it_was_asked_for(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    other = {**FINDING, "path": "b.py"}
    wide = report(BOTH, [timeout("a.py"), timeout("b.py")], [FINDING, other])
    first = Scan(report(BOTH, [timeout("a.py")]))
    failed, _ = gate_run(runner, monkeypatch, [first, Scan(wide)])
    assert failed
    assert kept_timeouts(runner) == [timeout("a.py")]
    kept = json.loads((runner.ROOT / "coverage/semgrep.json").read_text())
    assert [item["path"] for item in kept["results"]] == ["a.py"]


def retry_without_timing() -> JsonObject:
    document = json.loads(json.dumps(report(["a.py"])))
    document["time"]["targets"] = []
    return document


@pytest.mark.parametrize(
    "retry",
    [
        pytest.param(Scan(retry_without_timing()), id="no-timing-for-the-file"),
        pytest.param(Scan(report(["a.py"]), 1), id="a-failed-retry"),
        pytest.param(Scan(report(["a.py"]), log=""), id="a-log-with-no-summary"),
        pytest.param(Scan(report(["b.py"])), id="a-retry-that-skipped-the-file"),
    ],
)
def test_a_retry_that_does_not_cover_the_file_clears_no_timeout(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, retry: Scan
) -> None:
    failed, _ = gate_run(runner, monkeypatch, [ON_A, retry, retry])
    assert failed
    assert kept_timeouts(runner) == [timeout("a.py")]


def test_a_retry_that_hits_the_time_limit_puts_the_first_report_back(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    failed, _ = gate_run(runner, monkeypatch, [ON_A, Scan(None, stops=True)])
    assert failed
    kept = (runner.ROOT / "coverage/semgrep.json").read_text()
    assert kept == json.dumps(ON_A.document)


def test_the_errors_of_a_full_retry_for_other_files_stay_in_the_report(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    error: JsonObject = {"type": "Timeout", "path": "b.py"}
    full = Scan(report(BOTH, errors=[error]))
    failed, _ = gate_run(runner, monkeypatch, [ON_A, full])
    assert failed
    kept = json.loads((runner.ROOT / "coverage/semgrep.json").read_text())
    assert kept["errors"] == [error]


def test_a_warning_that_both_scans_report_is_kept_once(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    place: JsonObject = {"path": "a.py", "start": {"line": 2}, "end": {"line": 2}}
    gap: JsonObject = {"type": ["PartialParsing", [place]]}
    first = Scan(report(BOTH, [timeout("a.py")], errors=[gap]))
    failed, seen = gate_run(
        runner, monkeypatch, [first, Scan(report(["a.py"], errors=[gap]))]
    )
    assert not failed
    assert len(seen) == 2
    kept = json.loads((runner.ROOT / "coverage/semgrep.json").read_text())
    assert kept["errors"] == [gap]


def test_a_file_that_every_scan_ran_out_of_time_on_fails_and_the_message_counts_the_scans(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    failed, seen = gate_run(runner, monkeypatch, [ON_A, LEFT_A, LEFT_A])
    assert failed
    assert [command.count("--include=/a.py") for command in seen] == [0, 1, 1]
    assert kept_timeouts(runner) == [timeout("a.py")]
    assert "Semgrep ran out of time on a.py in all 3 scans" in capsys.readouterr().out


def test_a_first_scan_that_ran_out_of_time_on_every_file_settles_in_the_rescans(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    every = Scan(report(BOTH, [timeout("a.py"), timeout("b.py")]))
    script = [every, Scan(report(BOTH, [timeout("a.py")])), CLEAN_A]
    failed, seen = gate_run(runner, monkeypatch, script)
    assert not failed
    assert [[word for word in command if "--include" in word] for command in seen] == [
        [],
        ["--include=/a.py", "--include=/b.py"],
        ["--include=/a.py"],
    ]
    assert kept_timeouts(runner) == []


def test_a_file_that_no_rescan_scanned_is_not_settled(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    other = Scan(report(["b.py"]))
    failed, seen = gate_run(runner, monkeypatch, [ON_A, other, other])
    assert failed
    assert len(seen) == 3
    assert kept_timeouts(runner) == [timeout("a.py")]


def test_a_finding_in_the_rescan_fails_the_gate_with_that_finding(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    found = Scan(report(["a.py"], results=[FINDING]), 1)
    failed, seen = gate_run(runner, monkeypatch, [ON_A, found])
    assert failed
    assert len(seen) == 2
    assert "a.py:3 rule Compile this constant regex" in capsys.readouterr().out


@pytest.mark.parametrize(
    ("command", "expected"),
    [
        pytest.param(
            ["semgrep", "scan", "--config", "p/x", "."],
            ["semgrep", "scan", "--include=/a.py", "--config", "p/x", "."],
            id="semgrep",
        ),
        pytest.param(
            ["uvx", "semgrep@1.187.0", "scan", "--output", "o.json", "--", "."],
            [
                "uvx",
                "semgrep@1.187.0",
                "scan",
                "--include=/a.py",
                "--output",
                "o.json",
                "--",
                ".",
            ],
            id="uvx-keeps-its-executable",
        ),
        pytest.param(
            ["semgrep", "scan", "--max-memory", "0", "-ofile.json", "."],
            [
                "semgrep",
                "scan",
                "--include=/a.py",
                "--max-memory",
                "0",
                "-ofile.json",
                ".",
            ],
            id="no-option-is-read",
        ),
        pytest.param(
            ["semgrep", "scan", "--include", "*.py", "."],
            ["semgrep", "scan", "--include", "*.py", "."],
            id="own-include",
        ),
        pytest.param(
            ["semgrep", "scan", "--project-root", ".", "."],
            ["semgrep", "scan", "--project-root", ".", "."],
            id="own-project-root",
        ),
        pytest.param(
            ["env", "--", "semgrep", "scan", "--project-root=.", "."],
            ["env", "--", "semgrep", "scan", "--project-root=.", "."],
            id="own-project-root-behind-a-wrapper",
        ),
        pytest.param(
            ["semgrep", "scan", "--", "--include"],
            ["semgrep", "scan", "--include=/a.py", "--", "--include"],
            id="a-target-named-include",
        ),
        pytest.param(
            ["env", "--", "semgrep", "scan", "--include=*.py", "."],
            ["env", "--", "semgrep", "scan", "--include=*.py", "."],
            id="own-include-behind-a-wrapper",
        ),
        pytest.param(
            ["env", "--", "semgrep", "scan", "."],
            ["env", "--", "semgrep", "scan", "--include=/a.py", "."],
            id="a-wrapper",
        ),
        pytest.param(["ruff", "check"], ["ruff", "check"], id="no-semgrep"),
    ],
)
def test_the_retry_command_only_adds_an_include_for_each_left_file(
    command: list[str], expected: list[str], tmp_path: Path
) -> None:
    from hot_paths import semgrep_retry_command

    assert (
        semgrep_retry_command(command, {"a.py"}, git_folder(tmp_path, ".")) == expected
    )


def git_folder(tmp_path: Path, folder: str) -> Path:
    init(tmp_path / "repo")
    (tmp_path / "repo" / folder).mkdir(parents=True, exist_ok=True)
    return tmp_path / "repo" / folder


def test_each_include_is_anchored_at_the_project_root_below_the_package_folder(
    tmp_path: Path,
) -> None:
    from hot_paths import semgrep_retry_command

    directory = git_folder(tmp_path, "pkg/sub")
    command = semgrep_retry_command(["semgrep", "scan", "."], {"a.py"}, directory)
    assert command == ["semgrep", "scan", "--include=/pkg/sub/a.py", "."]


def test_a_report_path_outside_the_package_folder_gets_the_include_from_the_project_root(
    tmp_path: Path,
) -> None:
    from hot_paths import semgrep_retry_command

    directory = git_folder(tmp_path, "tests")
    (directory.parent / ".hooks").mkdir()
    left = {"../.hooks/x.py", str(directory.parent / ".hooks/y.py"), "./z.py"}
    command = semgrep_retry_command(["semgrep", "scan", "../.hooks"], left, directory)
    assert sorted(command[2:5]) == [
        "--include=/.hooks/x.py",
        "--include=/.hooks/y.py",
        "--include=/tests/z.py",
    ]


def test_a_left_file_name_with_glob_characters_is_escaped(tmp_path: Path) -> None:
    from hot_paths import semgrep_retry_command

    directory = git_folder(tmp_path, "we[i]rd")
    command = semgrep_retry_command(
        ["semgrep", "scan", "."], {"we[i]rd/b*.py"}, directory.parent
    )
    assert command[2] == "--include=/we\\[i\\]rd/b\\*.py"


def test_a_file_in_a_nested_repository_gets_the_include_from_its_own_root(
    tmp_path: Path,
) -> None:
    from hot_paths import semgrep_retry_command

    directory = git_folder(tmp_path, "pkg")
    init(directory.parent / "tool")
    command = semgrep_retry_command(
        ["semgrep", "scan", "../tool"], {"../tool/x.py"}, directory
    )
    assert command[2] == "--include=/x.py"


def test_an_absolute_report_path_through_a_link_gets_the_include_from_git(
    tmp_path: Path,
) -> None:
    from hot_paths import semgrep_retry_command

    directory = git_folder(tmp_path, "pkg")
    (directory.parent / ".hooks").mkdir()
    link = tmp_path / "link"
    link.symlink_to(directory.parent)
    command = semgrep_retry_command(
        ["semgrep", "scan", str(link / ".hooks")],
        {str(link / ".hooks/y.py")},
        directory,
    )
    assert command[2] == "--include=/.hooks/y.py"


def test_a_scan_folder_that_git_cannot_read_retries_unchanged(
    tmp_path: Path,
) -> None:
    from hot_paths import semgrep_retry_command

    command = ["semgrep", "scan", "."]
    assert semgrep_retry_command(command, {"a.py"}, tmp_path) == command


def test_an_unreadable_retry_report_leaves_the_first_report_unchanged(
    tmp_path: Path,
) -> None:
    from semgrep_report import merge_retry

    main = tmp_path / "semgrep.json"
    main.write_text("{not json")
    first = json.dumps(report(BOTH, [timeout("a.py")]), indent=2) + "\n"
    assert first != json.dumps(json.loads(first))
    merge_retry(main, first, {"a.py"}, True)
    assert main.read_text() == first


ON_A_ONLY: list[JsonValue] = [timeout("a.py")]


@pytest.mark.parametrize(
    "first",
    [
        pytest.param(Scan(report(BOTH, [timeout(None)])), id="a-timeout-with-no-file"),
        pytest.param(Scan(report(BOTH, ON_A_ONLY, [FINDING]), 1), id="a-finding-too"),
        pytest.param(Scan(report(BOTH, ON_A_ONLY), 2), id="a-scan-that-failed"),
        pytest.param(
            Scan(
                report(
                    BOTH, ON_A_ONLY, errors=[{"type": "OutOfMemory", "path": "b.py"}]
                )
            ),
            id="a-scan-error-too",
        ),
        pytest.param(
            Scan(report(BOTH, ON_A_ONLY, skipped_rules=["rule"])),
            id="a-skipped-rule-too",
        ),
        pytest.param(Scan(report(BOTH, ON_A_ONLY), log=""), id="a-log-with-no-summary"),
    ],
)
def test_a_scan_that_one_more_scan_cannot_settle_fails_with_no_second_scan(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, first: Scan
) -> None:
    failed, seen = gate_run(runner, monkeypatch, [first])
    assert failed
    assert len(seen) == 1


def test_a_rescan_that_stops_early_leaves_a_report_that_still_names_the_timeout_and_no_log_of_the_scan_before(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    failed, seen = gate_run(runner, monkeypatch, [ON_A, Scan(None, 2, "crash\n")])
    assert failed
    assert len(seen) == 2
    assert kept_timeouts(runner) == [timeout("a.py")]
    assert "Scan Summary" not in capsys.readouterr().out


def test_a_scan_with_no_timeout_runs_once(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    failed, seen = gate_run(runner, monkeypatch, [Scan(report(BOTH))])
    assert not failed
    assert len(seen) == 1
