"""Keep package adaptation and the update plan to one Git inventory and one service scan."""

import re
from collections.abc import Iterator
from pathlib import Path
from types import ModuleType
from typing import override

import agent_hooks
import gate_config
import project_setup
import pytest
import supabase_setup
import swift_setup
from conftest import commit, init
from gate_config import GateConfig, Group


@pytest.fixture
def installed(installer: ModuleType, tmp_path: Path) -> Path:
    root = tmp_path / "installed"
    init(root)
    (root / "package.json").write_text('{"private":true}')
    (root / "bun.lock").write_text('{"lockfileVersion": 1}\n')
    (root / "app.ts").write_text("export const answer = 42;\n")
    installer.install(root)
    return root


def test_a_plan_run_computes_the_services_once(
    installer: ModuleType, installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    scans = 0
    scan = agent_hooks.integrated_services

    def counted(root: Path, *rest: list[Path]) -> list[str]:
        nonlocal scans
        scans += 1
        return scan(root, *rest)

    monkeypatch.setattr(agent_hooks, "integrated_services", counted)
    installer.plan_install(installed, installer.SOURCE)
    assert scans == 1


def test_a_plan_run_lists_the_repository_files_once(
    installer: ModuleType, installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    listed: list[Path] = []
    inventory = gate_config.regular_files

    def counted(
        root: Path, names: list[str] | None = None
    ) -> tuple[list[Path], list[str]]:
        listed.append(root)
        return inventory(root, names)

    monkeypatch.setattr(gate_config, "regular_files", counted)
    installer.plan_install(installed, installer.SOURCE)
    assert listed.count(installed) == 1


def test_a_file_with_a_backslash_and_no_supabase_name_skips_the_source_scan(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    spans = 0
    scan = supabase_setup.scanned_spans

    def counted(source: str, suffix: str) -> tuple[tuple[bool, int, int, bool], ...]:
        nonlocal spans
        spans += 1
        return scan(source, suffix)

    monkeypatch.setattr(supabase_setup, "scanned_spans", counted)
    source = "const digits = /\\d+/g;\nexport const line = 'a\\n';\n"
    assert not supabase_setup.uses_supabase(source, ".ts")
    assert spans == 0


def test_the_service_scan_passes_no_pattern_text_to_re(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    init(root)
    for name in ("app.py", "app.dart", "app.ts"):
        (root / name).write_text("import os\n")
    commit(root, "files")
    texts: list[str] = []

    class Spy:
        def __getattr__(self, name: str) -> object:
            return getattr(re, name)

        def search(self, pattern: str, text: str) -> re.Match[str] | None:
            texts.append(pattern)
            return re.search(pattern, text)

    monkeypatch.setattr(agent_hooks, "re", Spy())
    agent_hooks.integrated_services(root)
    assert texts == []


def test_package_adaptation_reads_inventory_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    count = 60
    config: GateConfig = {"packages": [], "shared": []}
    files = []
    for index in range(count):
        directory = tmp_path / str(index)
        directory.mkdir()
        (directory / "pyproject.toml").write_text('[project]\nname="example"\n')
        (directory / "uv.lock").touch()
        files.extend([directory / "app.py", directory / "uv.lock"])
        config["packages"].append(
            {"path": str(index), "language": "python", "sources": ["src"], "checks": []}
        )
    calls = 0

    def inventory(root: Path) -> list[Path]:
        nonlocal calls
        assert root == tmp_path
        calls += 1
        return files

    monkeypatch.setattr(project_setup, "repository_files", inventory)
    project_setup.adapt_packages(tmp_path, config)
    assert calls == 1
    assert len(config["packages"]) == count
    assert all(package["sources"] == ["app.py"] for package in config["packages"])


class PackageVisits(list[Group]):
    """Count sibling package visits, excluding filesystem timing noise."""

    visits: int = 0

    @override
    def __iter__(self) -> Iterator[Group]:
        for group in super().__iter__():
            self.visits += 1
            yield group


def test_baseline_validation_does_not_rescan_siblings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def inventory(root: Path) -> list[Path]:
        assert root == tmp_path
        return []

    monkeypatch.setattr(gate_config, "repository_files", inventory)
    # A late first load under the patch above would keep the fake for later tests.
    monkeypatch.setattr(swift_setup, "repository_files", inventory)
    visits = []
    for count in (8, 32):
        packages = PackageVisits()
        for index in range(count):
            (tmp_path / str(index)).mkdir(exist_ok=True)
            (tmp_path / str(index) / "uv.lock").touch()
            packages.append(
                {
                    "path": str(index),
                    "language": "python",
                    "sources": [],
                    "checks": [
                        {"name": role, "role": role, "command": ["true", role]}
                        for role in (
                            "lockfiles",
                            "vulnerabilities",
                            "freshness",
                            "security",
                        )
                    ],
                }
            )
        gate_config.validate_required_checks(
            tmp_path,
            {
                "packages": packages,
                "shared": [
                    {"name": role, "role": role, "command": ["true", role]}
                    for role in ("secrets-files", "secrets-history")
                ],
            },
        )
        visits.append(packages.visits)
    # An all-packages parent search makes visits grow faster than packages.
    assert visits[0] > 0
    assert visits[1] <= visits[0] * 4
