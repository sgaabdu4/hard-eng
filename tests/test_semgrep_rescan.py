"""A Semgrep scan that ran out of time on named files runs again with Semgrep's own include option for each left file, and a file fails the gate only when every scan ran out of time on it."""

import json
import subprocess
import sys
from contextlib import nullcontext
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import IO, NamedTuple

import failed_gates
import pytest
from conftest import SOURCE, init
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
    at_limit: bool = False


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
        if step.at_limit:
            raise subprocess.TimeoutExpired(command, _timeout)
        return SimpleNamespace(returncode=step.code)

    gate: Gate = {
        "name": "security",
        "role": "security",
        "command": command,
        "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
    }
    group: Group = {"path": ".", "checks": [gate]}
    monkeypatch.setattr(runner, "run_projects", scan)
    monkeypatch.setattr(runner.gate_times, "STOPPED_AT_LIMIT", set())
    monkeypatch.setitem(runner.OUTPUTS, "./security", "")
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


# The status line of a real run of the pinned scanner with the gate's flags; `--quiet` prints none.
STATUS = "  Scanning 1500 files tracked by git with 1076 Code rules:\n"
STOPPED = "Hard Eng: Semgrep was stopped at its limit"


def timed_report() -> JsonObject:
    """A complete scan with a time-out on one file: file N ran N s and rule N matched for N s."""
    names = [f"f{index:02}.py" for index in range(1, 13)]
    document = json.loads(json.dumps(report(names, [timeout("f01.py")])))
    document["time"]["rules"] = [f"rule{index:02}" for index in range(1, 13)]
    for index, target in enumerate(document["time"]["targets"], 1):
        target["run_time"] = float(index)
        target["match_times"] = [
            index / 12 if rule == index else 0.0 for rule in range(1, 13)
        ]
    return document


def test_a_scan_stopped_at_the_limit_says_it_gave_no_times_and_names_the_file_count(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    failed, seen = gate_run(
        runner, monkeypatch, [Scan(None, log=STATUS, at_limit=True)]
    )
    printed = capsys.readouterr().out
    assert failed
    assert len(seen) == 1
    line = f"{STOPPED} and gave no times; it was scanning 1500 files\n"
    assert line in printed
    assert "FAIL security: " in printed
    assert line in failed_gates.failure_summary(printed)


def test_a_rescan_stopped_at_the_limit_names_the_slowest_rules_and_files(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first = Scan(timed_report(), log=STATUS + "Scan Summary\n")
    failed, seen = gate_run(
        runner, monkeypatch, [first, Scan(None, log=STATUS, at_limit=True)]
    )
    printed = capsys.readouterr().out
    assert failed
    assert len(seen) == 2
    files = ", ".join(f"f{index:02}.py ({index}.0 s)" for index in range(12, 2, -1))
    rules = ", ".join(
        f"rule{index:02} ({index / 12:.1f} s)" for index in range(12, 2, -1)
    )
    assert (
        f"{STOPPED}; slowest files of the complete scan before it: {files}\n" in printed
    )
    assert f"{STOPPED}; slowest rules of that scan: {rules}\n" in printed
    assert "gave no times" not in printed


def two_pass_report() -> JsonObject:
    """Semgrep lists a file one time for each pass over it; a.py takes 1.2 s in all and b.py 0.6 s."""
    passes = [("a.py", 1.2), ("b.py", 0.5), ("a.py", 0.0001), ("b.py", 0.1)]
    document = json.loads(json.dumps(report(BOTH, [timeout("a.py")])))
    document["time"]["targets"] = [
        {"path": name, "num_bytes": 10, "run_time": spent, "match_times": [spent / 2]}
        for name, spent in passes
    ]
    return document


def test_the_time_of_a_file_is_the_sum_of_its_passes(tmp_path: Path) -> None:
    from semgrep_report import scan_times, validate_semgrep

    path = tmp_path / "semgrep.json"
    path.write_text(json.dumps(two_pass_report()))
    assert scan_times(path) == pytest.approx({"a.py": 1.2001, "b.py": 0.6})
    with pytest.raises(ValueError, match=r"a\.py \(1\.2 s in the first scan\)"):
        validate_semgrep(path)


def test_a_stopped_rescan_ranks_each_file_by_the_sum_of_its_passes(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first = Scan(two_pass_report(), log=STATUS + "Scan Summary\n")
    failed, _ = gate_run(
        runner, monkeypatch, [first, Scan(None, log=STATUS, at_limit=True)]
    )
    printed = capsys.readouterr().out
    assert failed
    assert f"{STOPPED}; slowest files of the complete scan before it: " in printed
    assert "before it: a.py (1.2 s), b.py (0.6 s)\n" in printed
    assert f"{STOPPED}; slowest rules of that scan: rule (0.9 s)\n" in printed


TOO_LARGE = 10**400


def broken_times_report(broken: str) -> JsonObject:
    """A finished scan with one pass for each file, a time-out on a.py and one broken field of the times."""
    targets: list[JsonObject] = [
        {"path": name, "num_bytes": 10, "run_time": spent, "match_times": [spent / 2]}
        for name, spent in [("a.py", 1.2), ("b.py", 0.5)]
    ]
    document = json.loads(json.dumps(report(BOTH, [timeout("a.py")])))
    time = document["time"]
    time["targets"] = targets
    values: dict[str, JsonValue] = {
        "null-match-time": [None],
        "text-match-time": ["0.6"],
        "match-times-no-list": 0.6,
        "huge-match-time": [TOO_LARGE],
    }
    if broken == "no-rules-key":
        del time["rules"]
    elif broken == "null-rules":
        time["rules"] = None
    elif broken == "huge-run-time":
        targets[1]["run_time"] = TOO_LARGE
    else:
        targets[0]["match_times"] = values[broken]
    return document


OUT_OF_TIME = "Semgrep ran out of time on a.py (1.2 s in the first scan)."
AS_BEFORE = {
    "no-rules-key": "Semgrep report is incomplete or malformed; use --time",
    "null-rules": "Semgrep requires scanned files and executed rules (--time)",
    "null-match-time": OUT_OF_TIME,
    "text-match-time": OUT_OF_TIME,
    "match-times-no-list": OUT_OF_TIME,
}


@pytest.mark.parametrize("broken", AS_BEFORE)
def test_a_finished_scan_with_a_broken_time_field_fails_as_before(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    broken: str,
) -> None:
    script = [Scan(broken_times_report(broken)), LEFT_A, LEFT_A]
    failed, _ = gate_run(runner, monkeypatch, script)
    assert failed
    assert f"FAIL security: {AS_BEFORE[broken]}" in capsys.readouterr().out


@pytest.mark.parametrize("broken", AS_BEFORE)
def test_a_stopped_scan_with_a_broken_report_says_it_gave_no_times(
    tmp_path: Path, broken: str
) -> None:
    from semgrep_report import name_the_slow

    path = tmp_path / "semgrep.json"
    path.write_text(json.dumps(broken_times_report(broken)))
    with (tmp_path / "log").open("w+") as log:
        log.write(STATUS)
        name_the_slow(subprocess.TimeoutExpired(["uvx"], 60), SCAN, path, log)
        log.seek(0)
        assert log.read() == (
            f"{STATUS}{STOPPED} and gave no times; it was scanning 1500 files\n"
        )


def test_a_run_time_too_large_to_add_on_another_file_keeps_the_time_out_message(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    script = [Scan(broken_times_report("huge-run-time")), LEFT_A, LEFT_A]
    failed, _ = gate_run(runner, monkeypatch, script)
    assert failed
    assert f"FAIL security: {OUT_OF_TIME}" in capsys.readouterr().out


@pytest.mark.parametrize("broken", ["huge-match-time", "huge-run-time"])
def test_a_stopped_rescan_after_a_number_too_large_to_add_says_it_gave_no_times(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    broken: str,
) -> None:
    first = Scan(broken_times_report(broken), log=STATUS + "Scan Summary\n")
    failed, _ = gate_run(
        runner, monkeypatch, [first, Scan(None, log=STATUS, at_limit=True)]
    )
    printed = capsys.readouterr().out
    assert failed
    assert "FAIL security: Command " in printed
    assert " timed out after 60 seconds" in printed
    assert f"{STOPPED} and gave no times; it was scanning 1500 files\n" in printed


def untimed_report() -> JsonObject:
    return report(BOTH, [timeout("a.py")])


@pytest.mark.parametrize(
    ("script", "command", "line"),
    [
        pytest.param(
            [Scan(None, log="", at_limit=True)],
            SCAN,
            f"{STOPPED} and gave no times and no file count\n",
            id="a-quiet-scan",
        ),
        pytest.param(
            [
                Scan(untimed_report()),
                Scan(None, log="  Scanning 1 file with 2 rules:\n", at_limit=True),
            ],
            SCAN,
            f"{STOPPED} and gave no times; it was scanning 1 file\n",
            id="an-earlier-report-with-no-times",
        ),
        pytest.param(
            [Scan(None, log=STATUS, at_limit=True)],
            ["uv", "run", "semgrep", *SCAN[1:]],
            f"{STOPPED} and gave no times; it was scanning 1500 files\n",
            id="a-project-launcher",
        ),
        pytest.param(
            [Scan(None, log=STATUS, stops=True)], SCAN, None, id="not-the-limit"
        ),
    ],
)
def test_a_stopped_gate_names_only_what_its_facts_allow(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    script: list[Scan],
    command: list[str],
    line: str | None,
) -> None:
    failed, _ = gate_run(runner, monkeypatch, script, command)
    printed = capsys.readouterr().out
    assert failed
    assert (line in printed) if line else (STOPPED not in printed)


@pytest.mark.parametrize(
    "script",
    [
        pytest.param([Scan(None, log=STATUS, at_limit=True)], id="no-times"),
        pytest.param(
            [
                Scan(timed_report(), log=STATUS + "Scan Summary\n"),
                Scan(None, log=STATUS, at_limit=True),
            ],
            id="slow-names",
        ),
    ],
)
def test_the_debt_judge_does_not_count_the_lines_of_a_stopped_scan(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    script: list[Scan],
) -> None:
    import debt

    recorded = {"version": 1, "gates": {"./security": {"a.py:N an old finding": 1}}}
    (runner.ROOT / "hard-eng.debt.json").write_text(json.dumps(recorded))
    monkeypatch.setattr(debt, "RAN", {})
    failed, _ = gate_run(runner, monkeypatch, script)
    assert STOPPED in capsys.readouterr().out
    gate: Gate = {
        "name": "security",
        "role": "security",
        "command": SCAN,
        "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
    }
    group: Group = {"path": ".", "checks": [gate]}
    assert debt.judge(runner.ROOT, group, gate, failed, runner.OUTPUTS["./security"])
    judged = capsys.readouterr().out
    assert "findings beyond hard-eng.debt.json" in judged
    assert "Scanning 1500 files" in judged
    assert STOPPED not in judged


def test_a_fault_behind_the_limit_still_names_it_and_another_gate_prints_nothing(
    tmp_path: Path,
) -> None:
    from semgrep_report import name_the_slow

    hidden = OSError("Directory not empty")
    hidden.__context__ = subprocess.TimeoutExpired(["uvx"], 60)
    with (tmp_path / "log").open("w+") as log:
        log.write(STATUS)
        name_the_slow(hidden, ["uvx", "pyrefly@1.5.3", "check"], None, log)
        name_the_slow(OSError("disk"), ["uvx", "semgrep@1.187.0"], None, log)
        name_the_slow(hidden, ["uvx", "semgrep@1.187.0"], None, log)
        log.seek(0)
        assert log.read() == (
            f"{STATUS}{STOPPED} and gave no times; it was scanning 1500 files\n"
        )


@pytest.mark.parametrize(
    ("command", "semgrep"),
    [
        (["uvx", "semgrep@1.187.0", "scan"], True),
        (["uvx", "semgrep", "scan"], True),
        (["uvx", "semgrep==1.187.0", "scan"], True),
        (["uvx", "--offline", "--cache-dir", "d", "semgrep@latest"], True),
        (["uvx", "pysemgrep", "scan"], True),
        (["semgrep", "scan"], True),
        (["pysemgrep", "scan"], True),
        (["/opt/tools/bin/semgrep", "scan"], True),
        (["uvx", "--from", "semgrep==1.187.0", "semgrep", "scan"], False),
        (["uvx", "--from", "semgrep", "pysemgrep"], False),
        (["uvx", "--from", "semgrep", "python"], False),
        (["uvx", "--from", "semgrep==1.187.0", "python", "-c", "x"], False),
        (["uvx", "--quiet", "pyrefly@1.5.3", "check", "--from", "semgrep"], False),
        (["uv", "run", "semgrep", "scan"], False),
        (["uvx", "semgrep-core@1", "scan"], False),
        (["uvx", "semgrep_rules", "scan"], False),
        (["uvx", "semgrep2", "scan"], False),
        (["uvx", "ruff@0.17.8", "check", "semgrep"], False),
        (["uvx", "pyrefly@1.5.3", "check", "--from", "semgrep"], False),
        (["uvx", "--from", "ruff", "semgrep"], False),
        (["ruff", "check", "semgrep"], False),
        (["uvx"], False),
    ],
)
def test_only_the_launched_tool_makes_a_command_a_semgrep_run(
    command: list[str], semgrep: bool
) -> None:
    from semgrep_report import runs_semgrep

    assert runs_semgrep(command) == semgrep


FORM_PATTERNS = (
    "DART_DELAY",
    "DART_FORMS",
    "JS_FORMS",
    "JS_TIMEOUT",
    "PROMISE_TIMER_CJS",
    "PROMISE_TIMER_CJS_BINDING",
    "PROMISE_TIMER_ESM",
    "PROMISE_TIMER_ESM_BINDING",
    "SHORT_DURATION",
    "SHORT_NUMBER",
)
COMPILES = """
import re, sys
from pathlib import Path
from re import _compiler
sys.path.insert(0, sys.argv[1])
compiled = []
real = _compiler.compile
def counted(pattern, flags=0):
    frame = sys._getframe(1)
    while frame.f_code.co_filename == re.__file__:
        frame = frame.f_back
    if frame.f_code.co_filename.endswith("semgrep_report.py"):
        compiled.append(pattern)
    return real(pattern, flags)
_compiler.compile = counted
re.purge()
if sys.argv[2] == "gate_runner":
    import gate_runner
    gate_runner.ROOT = Path(sys.argv[3])
    gate = {"name": "lint", "role": "lint", "command": ["ruff", "check", "."]}
    assert gate_runner.prepare_command({"path": ".", "checks": [gate]}, gate, 5)
else:
    __import__(sys.argv[2])
report = sys.modules["semgrep_report"]
forms = [getattr(report, name).pattern for name in sys.argv[4:]]
print(sorted(compiled) == sorted(forms), len(compiled))
"""


@pytest.mark.parametrize("step", ["semgrep_report", "hot_paths", "gate_runner"])
def test_a_passing_run_compiles_only_the_form_patterns(
    step: str, tmp_path: Path
) -> None:
    done = subprocess.run(
        [
            sys.executable,
            "-c",
            COMPILES,
            str(SOURCE / ".hooks"),
            step,
            str(tmp_path),
            *FORM_PATTERNS,
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    assert done.stdout.split() == ["True", str(len(FORM_PATTERNS))]
