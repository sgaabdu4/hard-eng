"""Xcode shell preparation expands unquoted tildes once, blocks traversal/symlinks/non-test actions, and emits pure quoted literals."""

import json
import os
import subprocess
import sys
from pathlib import Path

import gate_runner
import performance_reports
import pytest


def test_inline_sh_expands_tildes_once_blocks_globs_and_keeps_fd_redirections(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub_dir = tmp_path / "sysbin"
    work = tmp_path / "work"
    home = tmp_path / "home"
    for folder in (
        stub_dir,
        work / "coverage",
        home / "src",
        home / "project/coverage",
    ):
        folder.mkdir(parents=True)
    # Filenames matching Xcode test-selection flags must never be expanded by `-*` or `~/src/-*`.
    (work / "-only-testing:RunnerTests").write_text("")
    (home / "src/-only-testing:HomeTests").write_text("")
    recorded_xcode = work / "xcode-argv.json"
    recorded_xcrun = work / "xcrun-argv.json"
    xcodebuild_stub = stub_dir / "xcodebuild"
    xcodebuild_stub.write_text(
        f"#!{sys.executable}\n"
        "import json, pathlib, sys\n"
        f"pathlib.Path({str(recorded_xcode)!r}).write_text(json.dumps(sys.argv[1:]))\n"
        "sys.stderr.write('xcode-stderr\\n')\n"
    )
    xcodebuild_stub.chmod(0o755)
    xcrun_stub = stub_dir / "xcrun"
    xcrun_stub.write_text(
        f"#!{sys.executable}\n"
        "import json, pathlib, sys\n"
        f"pathlib.Path({str(recorded_xcrun)!r}).write_text(json.dumps(sys.argv[1:]))\n"
        "print(json.dumps({'ok': True}))\n"
    )
    xcrun_stub.chmod(0o755)
    pinned_map = {
        "xcodebuild": str(xcodebuild_stub),
        "xcrun": str(xcrun_stub),
        "sh": "/bin/sh",
        "rm": "/bin/rm",
        "mkdir": "/bin/mkdir",
    }
    monkeypatch.setattr(performance_reports, "XCODE_SYSTEM_BINARIES", pinned_map)
    monkeypatch.setenv("HOME", str(home))

    script = (
        "rm -rf coverage/perf.xcresult && "
        "xcodebuild test -project ~/src/App.xcodeproj -scheme Perf "
        "-resultBundlePath coverage/perf.xcresult -* ~/src/-* 2>coverage/xcode.log && "
        "xcrun xcresulttool get test-results summary --path ~+/coverage/perf.xcresult > ~/project/coverage/perf.json"
    )
    pinned = performance_reports.prepare_performance_gate(
        "performance-xcode",
        ["sh", "-c", script],
        work,
        "swift",
        gate_runner.reject_test_filters,
    )
    assert pinned[:2] == ["/bin/sh", "-c"]
    assert "~" not in pinned[2]
    assert "'-*'" in pinned[2]
    assert f"'{home}/src/-*'" in pinned[2]
    assert "2>coverage/xcode.log" in pinned[2]
    assert f"> {home}/project/coverage/perf.json" in pinned[2]

    # Overriding HOME in the child proves /bin/sh does zero tilde expansion at runtime.
    run = subprocess.run(
        pinned,
        cwd=work,
        env={**os.environ, "HOME": "/nonexistent-home"},
        capture_output=True,
        text=True,
        check=True,
    )
    assert run.stderr == ""
    assert json.loads(recorded_xcode.read_text()) == [
        "test",
        "-project",
        f"{home}/src/App.xcodeproj",
        "-scheme",
        "Perf",
        "-resultBundlePath",
        "coverage/perf.xcresult",
        "-*",
        f"{home}/src/-*",
    ]
    assert json.loads(recorded_xcrun.read_text()) == [
        "xcresulttool",
        "get",
        "test-results",
        "summary",
        "--path",
        f"{work.resolve()}/coverage/perf.xcresult",
    ]
    assert (work / "coverage/xcode.log").read_text() == "xcode-stderr\n"
    assert json.loads((home / "project/coverage/perf.json").read_text()) == {"ok": True}


@pytest.mark.parametrize(
    ("script", "pattern"),
    [
        (
            (
                "rm -rf ~/Shared/Perf.xcresult && "
                "xcodebuild test -scheme Perf -resultBundlePath ~/Shared/Perf.xcresult && "
                "xcrun xcresulttool get test-results summary --path Shared/Perf.xcresult > out.json"
            ),
            "must match a prior xcodebuild -resultBundlePath",
        ),
        (
            (
                "rm -rf Shared/Perf.xcresult && "
                "xcodebuild test -scheme Perf -resultBundlePath ~/Shared/Perf.xcresult"
            ),
            "remove .*Shared/Perf.xcresult with `rm -rf`",
        ),
        (
            (
                "rm -rf ~/../Shared/Perf.xcresult && "
                "xcodebuild test -scheme Perf -resultBundlePath ~/../Shared/Perf.xcresult"
            ),
            "must not contain '\\.\\.'",
        ),
        (
            (
                "rm -rf coverage/latest/../Perf.xcresult && "
                "xcodebuild test -scheme Perf -resultBundlePath coverage/latest/../Perf.xcresult"
            ),
            "must not contain '\\.\\.'",
        ),
        (
            (
                "rm -rf ~-/coverage/perf.xcresult && "
                "xcodebuild test -scheme Perf -resultBundlePath ~-/coverage/perf.xcresult"
            ),
            "ambiguous unquoted `~-`",
        ),
    ],
)
def test_inline_sh_rejects_tilde_bundle_collisions_and_ambiguous_oldpwd(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, script: str, pattern: str
) -> None:
    home = tmp_path / "users/me"
    work = tmp_path / "repo"
    home.mkdir(parents=True)
    work.mkdir()
    monkeypatch.setenv("HOME", str(home))
    with pytest.raises(ValueError, match=pattern):
        performance_reports.prepare_performance_gate(
            "performance-xcode",
            ["sh", "-c", script],
            work,
            "swift",
            gate_runner.reject_test_filters,
        )


def test_inline_sh_rejects_symlinked_bundle_directories_and_targets(
    tmp_path: Path,
) -> None:
    work = tmp_path / "repo"
    archive = work / "coverage/archive/sub"
    archive.mkdir(parents=True)
    (work / "coverage/latest").symlink_to(archive)
    stale = work / "coverage/archive/Perf.xcresult"
    stale.mkdir()
    (work / "coverage/Perf.xcresult").symlink_to(stale)

    for script in (
        (
            "rm -rf coverage/latest/Perf.xcresult && "
            "xcodebuild test -scheme Perf -resultBundlePath coverage/latest/Perf.xcresult"
        ),
        (
            "rm -rf ~+/coverage/latest/Perf.xcresult && "
            "xcodebuild test -scheme Perf -resultBundlePath ~+/coverage/latest/Perf.xcresult"
        ),
        (
            "rm -rf coverage/Perf.xcresult && "
            "xcodebuild test -scheme Perf -resultBundlePath coverage/Perf.xcresult"
        ),
    ):
        with pytest.raises(ValueError, match="must not traverse symlink"):
            performance_reports.prepare_performance_gate(
                "performance-xcode",
                ["sh", "-c", script],
                work,
                "swift",
                gate_runner.reject_test_filters,
            )


@pytest.mark.parametrize(
    ("command", "pattern"),
    [
        (
            ["xcodebuild", "-version", "-resultBundlePath", "coverage/Perf.xcresult"],
            "non-test flag '-version'",
        ),
        (
            [
                "sh",
                "-c",
                "rm -rf coverage/Perf.xcresult && xcodebuild -version -resultBundlePath coverage/Perf.xcresult",
            ],
            "non-test flag '-version'",
        ),
        (
            ["sh", "-c", "xcodebuild test -version -scheme Perf"],
            "non-test flag '-version'",
        ),
        (
            ["xcodebuild", "-scheme", "test"],
            "must include a `test` or `test-without-building` action",
        ),
        (
            ["xcodebuild", "-scheme", "Perf", "build"],
            "must include a `test` or `test-without-building` action",
        ),
    ],
)
def test_xcodebuild_requires_test_action_and_rejects_non_test_flags(
    tmp_path: Path, command: list[str], pattern: str
) -> None:
    with pytest.raises(ValueError, match=pattern):
        performance_reports.prepare_performance_gate(
            "performance-xcode",
            command,
            tmp_path,
            "swift",
            gate_runner.reject_test_filters,
        )
    allowed = performance_reports.prepare_performance_gate(
        "performance-xcode",
        ["xcodebuild", "test-without-building", "-scheme", "Perf"],
        tmp_path,
        "swift",
        gate_runner.reject_test_filters,
    )
    assert allowed[1:] == ["test-without-building", "-scheme", "Perf"]


def test_inline_sh_rejects_unquoted_home_tilde_when_home_unset(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("HOME", raising=False)
    with pytest.raises(ValueError, match="HOME must be set"):
        performance_reports.prepare_performance_gate(
            "performance-xcode",
            ["sh", "-c", "xcodebuild test -project ~/src/App.xcodeproj"],
            tmp_path,
            "swift",
            gate_runner.reject_test_filters,
        )
