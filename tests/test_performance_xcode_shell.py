"""Shell reconstruction for performance-xcode blocks glob expansion while keeping redirections."""

import json
import os
import subprocess
import sys
from pathlib import Path

import gate_runner
import performance_reports
import pytest


def test_inline_sh_quotes_globs_and_preserves_tilde_and_fd_redirections(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub_dir = tmp_path / "sysbin"
    work = tmp_path / "work"
    home = tmp_path / "home"
    for folder in (stub_dir, work / "coverage", home / "project/coverage"):
        folder.mkdir(parents=True)
    # A file whose name matches an Xcode test-selection flag must never be expanded by `-*`.
    (work / "-only-testing:RunnerTests").write_text("")
    recorded = work / "argv.json"
    xcodebuild_stub = stub_dir / "xcodebuild"
    xcodebuild_stub.write_text(
        f"#!{sys.executable}\n"
        "import json, pathlib, sys\n"
        f"pathlib.Path({str(recorded)!r}).write_text(json.dumps(sys.argv[1:]))\n"
        "sys.stderr.write('xcode-stderr\\n')\n"
    )
    xcodebuild_stub.chmod(0o755)
    xcrun_stub = stub_dir / "xcrun"
    xcrun_stub.write_text("#!/bin/sh\necho '{\"ok\":true}'\n")
    xcrun_stub.chmod(0o755)
    pinned_map = {
        "xcodebuild": str(xcodebuild_stub),
        "xcrun": str(xcrun_stub),
        "sh": "/bin/sh",
        "rm": "/bin/rm",
        "mkdir": "/bin/mkdir",
    }
    monkeypatch.setattr(performance_reports, "XCODE_SYSTEM_BINARIES", pinned_map)

    script = (
        "rm -rf coverage/perf.xcresult && "
        "xcodebuild test -scheme Perf -resultBundlePath coverage/perf.xcresult -* 2>coverage/xcode.log && "
        "xcrun xcresulttool get test-results summary --path coverage/perf.xcresult > ~/project/coverage/perf.json"
    )
    pinned = performance_reports.prepare_performance_gate(
        "performance-xcode",
        ["sh", "-c", script],
        work,
        "swift",
        gate_runner.reject_test_filters,
    )
    assert pinned[:2] == ["/bin/sh", "-c"]
    assert "'-*'" in pinned[2]
    assert "2>coverage/xcode.log" in pinned[2]
    assert "> ~/project/coverage/perf.json" in pinned[2]

    run = subprocess.run(
        pinned,
        cwd=work,
        env={**os.environ, "HOME": str(home)},
        capture_output=True,
        text=True,
        check=True,
    )
    assert run.stderr == ""
    assert json.loads(recorded.read_text()) == [
        "test",
        "-scheme",
        "Perf",
        "-resultBundlePath",
        "coverage/perf.xcresult",
        "-*",
    ]
    assert (work / "coverage/xcode.log").read_text() == "xcode-stderr\n"
    assert json.loads((home / "project/coverage/perf.json").read_text()) == {"ok": True}
