"""The root scan and the packages that scan themselves: what the root skips, what it keeps, and how often it reads the file list."""

import json
from collections.abc import Iterator
from pathlib import Path
from typing import override

import hot_paths
import pytest
from conftest import init
from gate_config import Gate, Group
from hot_paths import Reach


class CountingList(list[str]):
    passes = 0

    @override
    def __iter__(self) -> Iterator[str]:
        type(self).passes += 1
        return super().__iter__()


class CountingSet(set[str]):
    passes = 0

    @override
    def __iter__(self) -> Iterator[str]:
        type(self).passes += 1
        return super().__iter__()


def test_the_root_scan_layout_reads_the_file_list_and_the_shebang_candidates_once(
    tmp_path: Path,
) -> None:
    packages = [f"pkg{number}" for number in range(6)]
    reach = Reach()
    reach.names = CountingList(
        name
        for package in packages
        for name in (f"{package}/lib/main.dart", f"{package}/tool", f"{package}/a.py")
    )
    reach.heads = CountingSet(f"{package}/tool" for package in packages)
    reach.suffixes = {".dart", ".py", ""}
    for package in packages:
        (tmp_path / package).mkdir()
        (tmp_path / package / "tool").write_text("#!/usr/bin/env python3\n")
    covered = {tmp_path / package: frozenset({"p/python"}) for package in packages}
    CountingList.passes = CountingSet.passes = 0
    cuts = hot_paths._child_cuts(tmp_path, tmp_path, reach, covered, {"p/python"})
    assert CountingList.passes == 1
    assert CountingSet.passes <= 1
    assert set(cuts) == set(covered)
    assert all(cut is not None for cut in cuts.values())


SECURITY_RULES = ".agents/skills/he/security"


def security_gate(*configs: str) -> Gate:
    return {
        "name": "security",
        "role": "security",
        "command": [
            "semgrep",
            "scan",
            *[part for config in configs for part in ("--config", config)],
            "--json",
            ".",
        ],
    }


def dart_monorepo(root: Path) -> dict[str, Group]:
    init(root)
    for name in (
        "root_tool.ts",
        "app/lib/main.dart",
        "app/lib/deep/part.dart",
        "app/web/index.html",
        "app/pubspec.yaml",
        "pure/lib/main.dart",
        "pure/pubspec.yaml",
    ):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text("x\n")
    own = security_gate(f"../{SECURITY_RULES}")
    return {
        "root": {
            "path": ".",
            "checks": [security_gate("p/javascript", "p/typescript", SECURITY_RULES)],
        },
        "app": {"path": "app", "checks": [own]},
        "pure": {"path": "pure", "checks": [own]},
    }


def test_the_root_scan_skips_a_dart_package_that_scans_itself_and_keeps_its_web_files(
    tmp_path: Path,
) -> None:
    groups = dart_monorepo(tmp_path / "repo")
    root = tmp_path / "repo"
    every = list(groups.values())
    parent = groups["root"]["checks"][0]
    command = hot_paths.semgrep_options(
        root, groups["root"], parent, parent["command"], every=every, selected=every
    )
    excludes = [part for part in command if part.startswith("--exclude=")]
    assert excludes == ["--exclude=/app/**/*.dart", "--exclude=/pure/"]
    from test_push_check import git_starts

    def options(**more: list[Group]) -> int:
        assert hot_paths.semgrep_options(
            root, groups["root"], parent, parent["command"], **more
        )
        return 0

    with_children = git_starts(lambda: options(every=every, selected=every))
    without_children = git_starts(lambda: options())
    assert len(with_children) == len(without_children)


def test_the_root_scan_keeps_a_dart_package_that_a_base_check_did_not_select(
    tmp_path: Path,
) -> None:
    groups = dart_monorepo(tmp_path / "repo")
    parent = groups["root"]["checks"][0]
    command = hot_paths.semgrep_options(
        tmp_path / "repo",
        groups["root"],
        parent,
        parent["command"],
        every=list(groups.values()),
        selected=[groups["root"], groups["pure"]],
    )
    excludes = [part for part in command if part.startswith("--exclude=")]
    assert excludes == ["--exclude=/pure/"]


def root_excludes(
    repo: Path, groups: dict[str, Group], *extra: str, packs: str = "p/javascript"
) -> list[str]:
    gate = security_gate(packs, "p/typescript", SECURITY_RULES)
    gate["command"] = [*gate["command"][:-1], *extra, "."]
    groups["root"]["checks"] = [gate]
    every = list(groups.values())
    command = hot_paths.semgrep_options(
        repo, groups["root"], gate, gate["command"], every=every, selected=every
    )
    return [part for part in command if part.startswith("--exclude=")]


def test_the_root_scan_keeps_every_file_that_a_missing_pack_may_scan(
    tmp_path: Path,
) -> None:
    repo = tmp_path / "repo"
    groups = dart_monorepo(repo)
    assert root_excludes(repo, groups, "--config", "custom.yaml") == []
    assert root_excludes(repo, groups, "--no-git-ignore") == []
    (repo / "app/lib/helper.ts").write_text("x\n")
    assert root_excludes(repo, groups) == [
        "--exclude=/app/**/*.dart",
        "--exclude=/pure/",
    ]
    (repo / "app/tool").write_text("#!/usr/bin/env python3\n")
    (repo / "app/tool").chmod(0o755)
    (repo / "app/lib/helper.ts").unlink()
    assert root_excludes(repo, groups, "--config", "p/python") == [
        "--exclude=/app/**/*.dart",
        "--exclude=/pure/",
    ]
    (repo / "app/lib/legacy.py").write_text("x\n")
    assert root_excludes(repo, groups, "--config", "p/python") == [
        "--exclude=/app/**/*.dart",
        "--exclude=/pure/",
    ]


def test_the_root_scan_keeps_a_named_git_ignored_file_inside_a_dart_package(
    tmp_path: Path,
) -> None:
    repo = tmp_path / "repo"
    groups = dart_monorepo(repo)
    (repo / ".gitignore").write_text("ios/\n")
    (repo / "pure/ios").mkdir()
    (repo / "pure/ios/Runner.swift").write_text("x\n")
    every = list(groups.values())
    for layout in ("with other files", "only Dart packages"):
        if layout == "only Dart packages":
            for name in ("root_tool.ts", "app/web/index.html", ".gitignore"):
                (repo / name).unlink()
            (repo / ".git/info/exclude").write_text("ios/\n")
        for targets in (["pure/ios/Runner.swift"], ["pure/ios/Runner.swift", "."]):
            gate = security_gate("p/javascript", SECURITY_RULES)
            gate["command"] = [*gate["command"][:-1], *targets]
            command = hot_paths.semgrep_options(
                repo, groups["root"], gate, gate["command"], every=every, selected=every
            )
            assert command, (layout, targets)
            assert "--exclude=/pure/" not in command, (layout, targets)


def test_the_root_scan_keeps_a_named_git_ignored_file_inside_a_package_that_scans_itself(
    tmp_path: Path,
) -> None:
    repo = tmp_path / "repo"
    init(repo)
    for name in ("root_tool.ts", "web/lib/main.ts", "web/gen/out.ts"):
        (repo / name).parent.mkdir(parents=True, exist_ok=True)
        (repo / name).write_text("x\n")
    (repo / ".gitignore").write_text("gen/\n")
    groups: list[Group] = [
        {"path": ".", "checks": []},
        {
            "path": "web",
            "checks": [security_gate("p/javascript", f"../{SECURITY_RULES}")],
        },
    ]
    for targets, kept in (
        (["."], False),
        (["web/gen/out.ts"], True),
        (["web/gen/out.ts", "."], True),
    ):
        gate = security_gate("p/javascript", SECURITY_RULES)
        gate["command"] = [*gate["command"][:-1], *targets]
        groups[0]["checks"] = [gate]
        command = hot_paths.semgrep_options(
            repo, groups[0], gate, gate["command"], every=groups, selected=groups
        )
        assert ("--exclude=/web/" not in command) is kept, targets


def test_the_root_scan_keeps_an_extensionless_executable_that_a_missing_pack_scans(
    tmp_path: Path,
) -> None:
    repo = tmp_path / "repo"
    groups = dart_monorepo(repo)
    for name in ("root_tool.ts", "app/web/index.html"):
        (repo / name).unlink()
    (repo / "app/tool").write_text("#!/usr/bin/env python3\n")
    (repo / "app/tool").chmod(0o755)
    gate = security_gate("p/python", SECURITY_RULES)
    groups["root"]["checks"] = [gate]
    every = list(groups.values())

    def scan(config: Gate) -> list[str]:
        return hot_paths.semgrep_options(
            repo, groups["root"], config, config["command"], every=every, selected=every
        )

    command = scan(gate)
    assert [part for part in command if part.startswith("--exclude=")] == [
        "--exclude=/app/**/*.dart",
        "--exclude=/pure/",
    ]
    assert scan(security_gate("p/javascript", SECURITY_RULES)) == []


@pytest.mark.scan
def test_real_semgrep_scans_the_web_files_of_a_dart_package_that_the_root_keeps(
    tmp_path: Path,
) -> None:
    import subprocess

    from tool_setup import command_uv_env, managed_command

    repo = tmp_path / "repo"
    excludes = root_excludes(repo, dart_monorepo(repo))
    rule = {
        "id": "any",
        "severity": "ERROR",
        "message": "any",
        "pattern-regex": "(?s).+",
    }
    (repo / "rules.yaml").write_text(
        json.dumps(
            {
                "rules": [
                    {**rule, "id": "dart", "languages": ["dart"]},
                    {**rule, "id": "ts", "languages": ["typescript"]},
                    {
                        **rule,
                        "id": "html",
                        "languages": ["generic"],
                        "paths": {"include": ["*.html"]},
                    },
                ]
            }
        )
    )
    subprocess.run(["git", "add", "."], cwd=repo, check=True)
    command = managed_command(["semgrep", "scan", "--config", "rules.yaml"])
    done = subprocess.run(
        [*command, "--metrics=off", "--json", "--output", "out.json", *excludes, "."],
        cwd=repo,
        env=command_uv_env(command),
        capture_output=True,
        text=True,
        check=False,
    )
    assert done.returncode == 0, done.stderr
    found = {
        item["path"] for item in json.loads((repo / "out.json").read_text())["results"]
    }
    assert found == {"root_tool.ts", "app/web/index.html"}
