"""Xcode shell preparation expands unquoted tildes once, blocks traversal/symlinks/non-test actions, and emits pure quoted literals."""

import contextlib
import json
import os
import subprocess
import sys
import threading
from collections.abc import Generator
from pathlib import Path
from types import ModuleType

import performance_reports
import pytest
import suite_filters
from gate_config import Gate, Group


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
        suite_filters.reject_test_filters,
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
            suite_filters.reject_test_filters,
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
                suite_filters.reject_test_filters,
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
        (
            ["xcodebuild", "test", "-checkFirstLaunchStatus", "-scheme", "Perf"],
            "non-test flag '-checkFirstLaunchStatus'",
        ),
        (
            ["xcodebuild", "test", "-dry-run", "-scheme", "Perf"],
            "non-test flag '-dry-run'",
        ),
        (
            ["xcodebuild", "test", "-showdestinations", "-scheme", "Perf"],
            "non-test flag '-showdestinations'",
        ),
        (
            [
                "sh",
                "-c",
                "rm -ri coverage/Perf.xcresult && xcodebuild test -scheme Perf -resultBundlePath coverage/Perf.xcresult",
            ],
            "unsupported rm flag '-ri'",
        ),
        (
            [
                "sh",
                "-c",
                "rm -r coverage/Perf.xcresult && xcodebuild test -scheme Perf -resultBundlePath coverage/Perf.xcresult",
            ],
            "remove coverage/Perf.xcresult with `rm -rf`",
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
            suite_filters.reject_test_filters,
        )
    allowed = performance_reports.prepare_performance_gate(
        "performance-xcode",
        ["xcodebuild", "test-without-building", "-scheme", "Perf"],
        tmp_path,
        "swift",
        suite_filters.reject_test_filters,
    )
    assert allowed[1:] == ["test-without-building", "-scheme", "Perf"]


def test_prepare_cleans_a_stale_bundle(
    tmp_path: Path,
) -> None:
    stale = tmp_path / "coverage/Perf.xcresult"
    stale.mkdir(parents=True)
    (stale / "summary.json").write_text('{"result":"Passed"}')
    command = [
        "sh",
        "-c",
        (
            "rm -rf coverage/Perf.xcresult && "
            "xcodebuild test -scheme Perf -resultBundlePath coverage/Perf.xcresult && "
            "xcrun xcresulttool get test-results summary --path coverage/Perf.xcresult > coverage/perf.json"
        ),
    ]
    performance_reports.prepare_performance_gate(
        "performance-xcode",
        command,
        tmp_path,
        "swift",
        suite_filters.reject_test_filters,
    )
    assert not stale.exists()


def test_run_gate_cleans_stale_bundle_so_noop_xcodebuild_fails(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stale = tmp_path / "coverage/Perf.xcresult"
    stale.mkdir(parents=True)
    (stale / "summary.json").write_text(
        json.dumps(
            {
                "result": "Passed",
                "passedTests": 1,
                "failedTests": 0,
                "skippedTests": 0,
                "expectedFailures": 0,
            }
        )
    )
    stub_dir = tmp_path.parent / f"{tmp_path.name}-sysbin"
    stub_dir.mkdir()
    noop_xcodebuild = stub_dir / "xcodebuild"
    noop_xcodebuild.write_text("#!/bin/sh\nexit 0\n")
    noop_xcodebuild.chmod(0o755)
    noop_rm = stub_dir / "rm"
    noop_rm.write_text("#!/bin/sh\nexit 0\n")
    noop_rm.chmod(0o755)
    xcrun_stub = stub_dir / "xcrun"
    xcrun_stub.write_text(
        f"#!{sys.executable}\n"
        "import pathlib, sys\n"
        "bundle = pathlib.Path(sys.argv[sys.argv.index('--path') + 1])\n"
        "if not (bundle / 'summary.json').is_file():\n"
        "    sys.exit(1)\n"
        "print((bundle / 'summary.json').read_text())\n"
    )
    xcrun_stub.chmod(0o755)
    monkeypatch.setattr(
        performance_reports,
        "XCODE_SYSTEM_BINARIES",
        {
            "xcodebuild": str(noop_xcodebuild),
            "xcrun": str(xcrun_stub),
            "sh": "/bin/sh",
            "rm": str(noop_rm),
            "mkdir": "/bin/mkdir",
        },
    )
    gate: Gate = {
        "name": "performance",
        "role": "performance",
        "command": [
            "sh",
            "-c",
            (
                "rm -rf coverage/Perf.xcresult && "
                "xcodebuild test -scheme Perf -resultBundlePath coverage/Perf.xcresult && "
                "xcrun xcresulttool get test-results summary --path coverage/Perf.xcresult > coverage/perf.json"
            ),
        ],
        "report": {"type": "performance-xcode", "path": "coverage/perf.json"},
    }
    group: Group = {"path": ".", "language": "swift", "checks": [gate]}
    assert runner.run_gate(group, gate, 5, threading.Lock()) is True
    assert not stale.exists()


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
            suite_filters.reject_test_filters,
        )


@pytest.mark.parametrize(
    "bad_target",
    [
        ".",
        "coverage",
        "/tmp",
        "coverage/.xcresult",
        "coverage/..xcresult",
        "__PARENT__",
    ],
)
def test_rejects_unsafe_result_bundle_paths_without_deleting_checkout(
    tmp_path: Path, bad_target: str
) -> None:
    work = tmp_path / "repo"
    (work / "coverage").mkdir(parents=True)
    sentinel = work / "README.md"
    sentinel.write_text("keep")
    target = str(work.parent) if bad_target == "__PARENT__" else bad_target

    direct = ["xcodebuild", "test", "-scheme", "Perf", "-resultBundlePath", target]
    inline = [
        "sh",
        "-c",
        f"rm -rf {target} && xcodebuild test -scheme Perf -resultBundlePath {target}",
    ]
    with pytest.raises(ValueError, match="dedicated \\.xcresult bundle"):
        performance_reports.prepare_performance_gate(
            "performance-xcode",
            direct,
            work,
            "swift",
            suite_filters.reject_test_filters,
        )
    with pytest.raises(
        ValueError,
        match=r"dedicated \.xcresult bundle|must not point to the project, home, or an ancestor",
    ):
        performance_reports.prepare_performance_gate(
            "performance-xcode",
            inline,
            work,
            "swift",
            suite_filters.reject_test_filters,
        )
    assert sentinel.read_text() == "keep"
    assert (work / "coverage").is_dir()


def test_rejects_project_ancestor_and_git_dirs_even_when_named_xcresult(
    tmp_path: Path,
) -> None:
    ancestor = tmp_path / "checkout.xcresult"
    work = ancestor / "pkg"
    work.mkdir(parents=True)
    sentinel = work / "Package.swift"
    sentinel.write_text("// swift")
    other_repo = tmp_path / "other.xcresult"
    (other_repo / ".git").mkdir(parents=True)

    for target_dir, target_arg in (
        (ancestor, "."),
        (work, str(ancestor)),
        (work, str(other_repo)),
    ):
        for command in (
            ["xcodebuild", "test", "-scheme", "Perf", "-resultBundlePath", target_arg],
            [
                "sh",
                "-c",
                f"rm -rf {target_arg} && xcodebuild test -scheme Perf -resultBundlePath {target_arg}",
            ],
        ):
            with pytest.raises(
                ValueError, match="must not point to the project, home, or an ancestor"
            ):
                performance_reports.prepare_performance_gate(
                    "performance-xcode",
                    command,
                    target_dir,
                    "swift",
                    suite_filters.reject_test_filters,
                )
    with pytest.raises(
        ValueError, match="must not point to the project, home, or an ancestor"
    ):
        performance_reports._clean_xcode_bundles({str(ancestor.resolve())}, work)
    assert sentinel.read_text() == "// swift"
    assert (other_repo / ".git").is_dir()

    stale = work / "coverage/Perf.xcresult"
    stale.mkdir(parents=True)
    (stale / "Info.plist").write_text("stale")
    prepared = performance_reports.prepare_performance_gate(
        "performance-xcode",
        [
            "xcodebuild",
            "test",
            "-scheme",
            "Perf",
            "-resultBundlePath",
            "coverage/Perf.xcresult",
        ],
        work,
        "swift",
        suite_filters.reject_test_filters,
    )
    assert prepared[1:] == [
        "test",
        "-scheme",
        "Perf",
        "-resultBundlePath",
        "coverage/Perf.xcresult",
    ]
    assert not stale.exists()
    assert sentinel.read_text() == "// swift"


def test_inline_sh_allows_extra_rm_rf_operands_like_derived_data(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    stub_dir = tmp_path / "sysbin"
    work = tmp_path / "work"
    stale_bundle = work / "coverage/Perf.xcresult"
    derived = work / ".build/perf-derived-data"
    for folder in (stub_dir, stale_bundle, derived):
        folder.mkdir(parents=True)
    (stale_bundle / "stale.txt").write_text("old")
    (derived / "cache.bin").write_text("old-derived")
    xcodebuild_stub = stub_dir / "xcodebuild"
    xcodebuild_stub.write_text(
        f"#!{sys.executable}\n"
        "import pathlib, sys\n"
        "bundle = pathlib.Path(sys.argv[sys.argv.index('-resultBundlePath') + 1])\n"
        "bundle.mkdir(parents=True, exist_ok=True)\n"
        "(bundle / 'fresh.txt').write_text('new')\n"
    )
    xcodebuild_stub.chmod(0o755)
    xcrun_stub = stub_dir / "xcrun"
    xcrun_stub.write_text(
        f"#!{sys.executable}\n"
        "import json, pathlib, sys\n"
        "bundle = pathlib.Path(sys.argv[sys.argv.index('--path') + 1])\n"
        "print(json.dumps({'fresh': (bundle / 'fresh.txt').read_text()}))\n"
    )
    xcrun_stub.chmod(0o755)
    monkeypatch.setattr(
        performance_reports,
        "XCODE_SYSTEM_BINARIES",
        {
            "xcodebuild": str(xcodebuild_stub),
            "xcrun": str(xcrun_stub),
            "sh": "/bin/sh",
            "rm": "/bin/rm",
            "mkdir": "/bin/mkdir",
        },
    )

    script = (
        "rm -rf coverage/Perf.xcresult .build/perf-derived-data && "
        "xcodebuild test -scheme Perf -derivedDataPath .build/perf-derived-data "
        "-resultBundlePath coverage/Perf.xcresult && "
        "xcrun xcresulttool get test-results summary --path coverage/Perf.xcresult > coverage/perf.json"
    )
    pinned = performance_reports.prepare_performance_gate(
        "performance-xcode",
        ["sh", "-c", script],
        work,
        "swift",
        suite_filters.reject_test_filters,
    )
    assert not stale_bundle.exists()
    assert derived.exists()
    subprocess.run(pinned, cwd=work, check=True)
    assert not derived.exists()
    assert json.loads((work / "coverage/perf.json").read_text()) == {"fresh": "new"}

    outside = tmp_path / "outside"
    outside.mkdir()
    (outside / "keep.txt").write_text("keep")
    (work / ".build/link").symlink_to(outside)
    stale_bundle.mkdir(parents=True, exist_ok=True)
    (stale_bundle / "stale.txt").write_text("still-here")

    for unsafe, pattern in (
        (".", r"must not point"),
        ("..", r"must not contain '\.\.'"),
        ("/tmp", r"must not point"),
        (".git", r"must not point"),
        (".GIT", r"must not point"),
        (".Git/hooks", r"must not point"),
        (".build/link", r"must not traverse symlink"),
    ):
        with pytest.raises(ValueError, match=pattern):
            performance_reports.prepare_performance_gate(
                "performance-xcode",
                [
                    "sh",
                    "-c",
                    (
                        f"rm -rf coverage/Perf.xcresult {unsafe} && "
                        "xcodebuild test -scheme Perf -resultBundlePath coverage/Perf.xcresult"
                    ),
                ],
                work,
                "swift",
                suite_filters.reject_test_filters,
            )
    with pytest.raises(ValueError, match=r"dedicated \.xcresult bundle"):
        performance_reports.prepare_performance_gate(
            "performance-xcode",
            [
                "sh",
                "-c",
                (
                    "rm -rf coverage/Perf.xcresult .build/perf-derived-data && "
                    "xcodebuild test -scheme Perf -resultBundlePath coverage/Perf.xcresult && "
                    "xcrun xcresulttool get test-results summary --path .build/perf-derived-data > coverage/perf.json"
                ),
            ],
            work,
            "swift",
            suite_filters.reject_test_filters,
        )
    assert (outside / "keep.txt").read_text() == "keep"
    assert (stale_bundle / "stale.txt").read_text() == "still-here"


def _init_tracked_fixture_repo(tmp_path: Path) -> tuple[Path, Path, Path, Path, Path]:
    repo = tmp_path / "repo"
    fixture = repo / "Tests/Fixtures/Passing.xcresult"
    tracked_file = repo / "Tests/Fixtures/Single.xcresult"
    base_json = repo / "Tests/Fixtures/base.json"
    untracked = repo / "coverage/Perf.xcresult"
    fixture.mkdir(parents=True)
    untracked.mkdir(parents=True)
    (repo / ".gitignore").write_text("coverage/\n")
    (fixture / "Info.plist").write_text("tracked-fixture")
    tracked_file.write_text("tracked-file")
    base_json.write_text('{"fixture": true}')
    (untracked / "Info.plist").write_text("stale-untracked")
    subprocess.run(["git", "-C", str(repo), "init", "-q"], check=True)
    subprocess.run(
        [
            "git",
            "-C",
            str(repo),
            "add",
            ".gitignore",
            "Tests/Fixtures/Passing.xcresult/Info.plist",
            "Tests/Fixtures/Single.xcresult",
            "Tests/Fixtures/base.json",
        ],
        check=True,
    )
    return repo, fixture, tracked_file, base_json, untracked


def test_prepare_refuses_to_delete_git_tracked_xcresult_fixture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, fixture, tracked_file, _, untracked = _init_tracked_fixture_repo(tmp_path)
    monkeypatch.setenv("GIT_DIR", ".git")

    for target in ("Tests/Fixtures/Passing.xcresult", "Tests/Fixtures/Single.xcresult"):
        for command in (
            ["xcodebuild", "test", "-scheme", "Perf", "-resultBundlePath", target],
            [
                "sh",
                "-c",
                f"rm -rf {target} && xcodebuild test -scheme Perf -resultBundlePath {target}",
            ],
        ):
            with pytest.raises(
                ValueError, match="refusing to delete git-tracked bundle"
            ):
                performance_reports.prepare_performance_gate(
                    "performance-xcode",
                    command,
                    repo,
                    "swift",
                    suite_filters.reject_test_filters,
                )
    with pytest.raises(ValueError, match="refusing to delete git-tracked bundle"):
        performance_reports._clean_xcode_bundles(
            {str(untracked.resolve()), str(fixture.resolve())}, repo
        )
    assert (fixture / "Info.plist").read_text() == "tracked-fixture"
    assert tracked_file.read_text() == "tracked-file"
    assert (untracked / "Info.plist").read_text() == "stale-untracked"

    performance_reports.prepare_performance_gate(
        "performance-xcode",
        [
            "xcodebuild",
            "test",
            "-scheme",
            "Perf",
            "-resultBundlePath",
            "coverage/Perf.xcresult",
        ],
        repo,
        "swift",
        suite_filters.reject_test_filters,
    )
    assert not untracked.exists()
    assert (fixture / "Info.plist").read_text() == "tracked-fixture"
    assert tracked_file.read_text() == "tracked-file"


def test_prepare_refuses_case_insensitive_git_tracked_bundle(tmp_path: Path) -> None:
    repo, fixture, _, _, _ = _init_tracked_fixture_repo(tmp_path)
    glob_untracked = repo / "Tests/Fixtures/Singl?.xcresult"
    glob_untracked.write_text("untracked-glob-name")

    for target in (
        "Tests/Fixtures/passing.xcresult",
        "tests/fixtures/passing.xcresult",
    ):
        with pytest.raises(ValueError, match="refusing to delete git-tracked bundle"):
            performance_reports.prepare_performance_gate(
                "performance-xcode",
                ["xcodebuild", "test", "-scheme", "Perf", "-resultBundlePath", target],
                repo,
                "swift",
                suite_filters.reject_test_filters,
            )
    assert (fixture / "Info.plist").read_text() == "tracked-fixture"

    performance_reports.prepare_performance_gate(
        "performance-xcode",
        [
            "xcodebuild",
            "test",
            "-scheme",
            "Perf",
            "-resultBundlePath",
            "Tests/Fixtures/Singl?.xcresult",
        ],
        repo,
        "swift",
        suite_filters.reject_test_filters,
    )
    assert not glob_untracked.exists()


def test_prepare_refuses_extra_rm_rf_operand_with_tracked_files(tmp_path: Path) -> None:
    repo, _, _, base_json, untracked = _init_tracked_fixture_repo(tmp_path)

    for extra in ("Tests/Fixtures", "tests/fixtures"):
        with pytest.raises(ValueError, match="refusing to delete git-tracked bundle"):
            performance_reports.prepare_performance_gate(
                "performance-xcode",
                [
                    "sh",
                    "-c",
                    (
                        f"rm -rf coverage/Perf.xcresult {extra} && "
                        "xcodebuild test -scheme Perf -resultBundlePath coverage/Perf.xcresult"
                    ),
                ],
                repo,
                "swift",
                suite_filters.reject_test_filters,
            )
    assert base_json.read_text() == '{"fixture": true}'
    assert (untracked / "Info.plist").read_text() == "stale-untracked"


def test_prepare_refuses_tracked_bundle_when_git_literal_pathspecs_set(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, fixture, _, _, _ = _init_tracked_fixture_repo(tmp_path)
    monkeypatch.setenv("GIT_LITERAL_PATHSPECS", "1")
    with pytest.raises(ValueError, match="refusing to delete git-tracked bundle"):
        performance_reports.prepare_performance_gate(
            "performance-xcode",
            [
                "xcodebuild",
                "test",
                "-scheme",
                "Perf",
                "-resultBundlePath",
                "Tests/Fixtures/Passing.xcresult",
            ],
            repo,
            "swift",
            suite_filters.reject_test_filters,
        )
    assert (fixture / "Info.plist").read_text() == "tracked-fixture"


def test_a_one_path_lstat_fake_is_undone_before_tmp_path_is_removed(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    real_lstat = os.lstat
    (tmp_path / "left").mkdir()

    def _one_path(target: str) -> os.stat_result:
        return real_lstat(target)

    monkeypatch.setattr(os, "lstat", _one_path)
    assert os.lstat(str(tmp_path)).st_ino == real_lstat(tmp_path).st_ino


def test_prepare_refuses_unicode_alias_of_git_tracked_directory(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, _, _, _, untracked = _init_tracked_fixture_repo(tmp_path)
    tracked = repo / "Tracked"
    tracked.mkdir()
    (tracked / "file.txt").write_text("tracked-content")
    subprocess.run(["git", "-C", str(repo), "add", "Tracked/file.txt"], check=True)
    kelvin = repo / "Trac\u212aed"
    if not kelvin.exists():
        real_lstat = os.lstat
        tracked_stat = real_lstat(tracked)

        def _fold_kelvin(
            target: str | bytes | os.PathLike[str] | os.PathLike[bytes],
        ) -> os.stat_result:
            return (
                tracked_stat
                if os.fsdecode(target) == str(kelvin)
                else real_lstat(target)
            )

        monkeypatch.setattr(os, "lstat", _fold_kelvin)

    with pytest.raises(ValueError, match="refusing to delete git-tracked bundle"):
        performance_reports.prepare_performance_gate(
            "performance-xcode",
            [
                "sh",
                "-c",
                (
                    "rm -rf coverage/Perf.xcresult Trac\u212aed && "
                    "xcodebuild test -scheme Perf -resultBundlePath coverage/Perf.xcresult"
                ),
            ],
            repo,
            "swift",
            suite_filters.reject_test_filters,
        )
    assert (tracked / "file.txt").read_text() == "tracked-content"
    assert (untracked / "Info.plist").read_text() == "stale-untracked"


def test_prepare_preserves_git_config_safe_directory_while_stripping_overrides(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, _, _, _, untracked = _init_tracked_fixture_repo(tmp_path)
    monkeypatch.setenv("GIT_CONFIG_COUNT", "1")
    monkeypatch.setenv("GIT_CONFIG_KEY_0", "safe.directory")
    monkeypatch.setenv("GIT_CONFIG_VALUE_0", "*")
    monkeypatch.setenv("GIT_LITERAL_PATHSPECS", "1")
    monkeypatch.setenv("GIT_DIR", ".git")
    captured: list[dict[str, str | None]] = []
    kept = ("GIT_CONFIG_COUNT", "GIT_CONFIG_KEY_0", "GIT_CONFIG_VALUE_0")
    stripped = ("GIT_LITERAL_PATHSPECS", "GIT_DIR")
    real_run = subprocess.run

    def _record_run(
        cmd: list[str],
        *,
        capture_output: bool = False,
        text: bool = False,
        check: bool = False,
        env: dict[str, str] | None = None,
    ) -> subprocess.CompletedProcess[str]:
        if env is not None:
            seen: dict[str, str | None] = {n: None for n in stripped if n in env}
            captured.append(seen | {name: env[name] for name in kept if name in env})
        return real_run(
            cmd, capture_output=capture_output, text=text, check=check, env=env
        )

    monkeypatch.setattr(subprocess, "run", _record_run)
    performance_reports.prepare_performance_gate(
        "performance-xcode",
        [
            "xcodebuild",
            "test",
            "-scheme",
            "Perf",
            "-resultBundlePath",
            "coverage/Perf.xcresult",
        ],
        repo,
        "swift",
        suite_filters.reject_test_filters,
    )
    assert not untracked.exists()
    assert len(captured) == 1
    assert captured[0]["GIT_CONFIG_COUNT"] == "1"
    assert captured[0]["GIT_CONFIG_KEY_0"] == "safe.directory"
    assert captured[0]["GIT_CONFIG_VALUE_0"] == "*"
    assert [
        name for name in ("GIT_LITERAL_PATHSPECS", "GIT_DIR") if name in captured[0]
    ] == []


def test_prepare_refuses_tracked_file_even_with_untracked_hardlink_sibling(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, _, tracked_file, _, _ = _init_tracked_fixture_repo(tmp_path)
    early_alias = repo / "Tests/Fixtures/000-alias.xcresult"
    os.link(tracked_file, early_alias)
    real_scandir = os.scandir

    @contextlib.contextmanager
    def _alias_first_scandir(
        path: str | bytes | os.PathLike[str] | os.PathLike[bytes],
    ) -> Generator[list[os.DirEntry[str]]]:
        with real_scandir(os.fsdecode(path)) as entries:
            yield sorted(entries, key=lambda entry: entry.name)

    with monkeypatch.context() as patch:
        patch.setattr(os, "scandir", _alias_first_scandir)
        for target in (
            "Tests/Fixtures/Single.xcresult",
            "Tests/Fixtures/single.xcresult",
            "Tests/Fixtures/000-alias.xcresult",
        ):
            with pytest.raises(
                ValueError, match="refusing to delete git-tracked bundle"
            ):
                performance_reports.prepare_performance_gate(
                    "performance-xcode",
                    [
                        "xcodebuild",
                        "test",
                        "-scheme",
                        "Perf",
                        "-resultBundlePath",
                        target,
                    ],
                    repo,
                    "swift",
                    suite_filters.reject_test_filters,
                )
    assert tracked_file.read_text() == "tracked-file"
    assert early_alias.read_text() == "tracked-file"
