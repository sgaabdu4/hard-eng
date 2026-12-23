"""An update counts a package script gate as changed when Hard Eng runs that script as a pinned tool that moved (#1422)."""

import json
from pathlib import Path

import pytest
import update_gates
from conftest import commit, git

OLD = {"fallow": "3.53.0", "gitleaks": "8.29.0", "react-doctor": "0.9.1"}
UNUSED = ["bun", "run", "unused"]


def project(
    root: Path, scripts: dict[str, str], commands: dict[str, list[str]], *moved: str
) -> str:
    """A project whose release moved the pins of the named tools and nothing else."""
    git(root, "init", "-q", "-b", "main")
    git(root, "config", "user.name", "Fixture")
    git(root, "config", "user.email", "fixture@example.invalid")
    app = root / "app"
    app.mkdir()
    (app / "package.json").write_text(json.dumps({"scripts": scripts}))
    checks = [{"name": name, "command": words} for name, words in commands.items()]
    config = {
        "version": 1,
        "shared": [],
        "packages": [{"path": "app", "language": "javascript", "checks": checks}],
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    pins = root / ".hooks/tool_setup.py"
    pins.parent.mkdir()
    pins.write_text(f"TOOL_VERSIONS: dict[str, str] = {OLD!r}\n")
    base = commit(root, "before the release")
    new = OLD | dict.fromkeys(moved, "99.0.0")
    pins.write_text(f"TOOL_VERSIONS: dict[str, str] = {new!r}\n")
    commit(root, "release")
    return base


def changed(
    root: Path, scripts: dict[str, str], command: list[str], *moved: str
) -> bool:
    base = project(root, scripts, {"gate": command}, *moved)
    return update_gates.changed_gate_keys(root, base) == {"app/gate"}


@pytest.mark.parametrize(
    ("script", "tool"),
    [
        ("fallow dead-code --format json", "fallow"),
        ("bunx fallow@3.53.0 dead-code", "fallow"),
        ("gitleaks dir .", "gitleaks"),
        ("react-doctor . --json", "react-doctor"),
    ],
)
@pytest.mark.parametrize("command", [UNUSED, ["bun", "unused"]])
def test_a_script_that_hard_eng_runs_as_a_pinned_tool_is_changed_when_that_pin_moved(
    tmp_path: Path, script: str, tool: str, command: list[str]
) -> None:
    assert changed(tmp_path, {"unused": script}, command, tool)


@pytest.mark.parametrize(
    ("script", "moved"),
    [
        ("fallow dead-code --format json", "gitleaks"),
        ("gitleaks dir .", "fallow"),
        ("vitest run", "fallow"),
    ],
)
def test_a_script_whose_tool_pin_did_not_move_is_not_changed(
    tmp_path: Path, script: str, moved: str
) -> None:
    assert not changed(tmp_path, {"unused": script}, UNUSED, moved)


@pytest.mark.parametrize(
    "script",
    [
        "react-doctor . && fallow dead-code",
        "env MODE=ci fallow dead-code",
        "sh -c 'fallow dead-code'",
        "eslint . --rule fallow",
        "node scripts/unused.mjs fallow",
        "bun run other",
        "bun x fallow@3.53.0 dead-code",
    ],
)
def test_each_form_outside_the_accepted_list_keeps_the_result_of_the_gate_words(
    tmp_path: Path, script: str
) -> None:
    scripts = {"unused": script, "other": "fallow dead-code"}
    assert not changed(tmp_path, scripts, UNUSED, "fallow", "react-doctor")


def test_a_script_that_does_not_exist_is_not_changed_and_does_not_raise(
    tmp_path: Path,
) -> None:
    assert not changed(tmp_path, {"other": "fallow"}, UNUSED, "fallow")


def test_a_folder_with_no_package_file_is_not_changed_and_does_not_raise(
    tmp_path: Path,
) -> None:
    base = project(tmp_path, {}, {"gate": UNUSED}, "fallow")
    (tmp_path / "app/package.json").unlink()
    assert update_gates.changed_gate_keys(tmp_path, base) == set()


def test_each_package_file_is_read_one_time_for_all_its_script_gates(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    scripts = {"unused": "fallow dead-code", "copies": "fallow dupes", "t": "vitest"}
    commands = {name: ["bun", "run", name] for name in scripts}
    base = project(tmp_path, scripts, commands, "fallow")
    reads: list[Path] = []
    plain = Path.read_text

    def counted(
        path: Path,
        encoding: str | None = None,
        errors: str | None = None,
        newline: str | None = None,
    ) -> str:
        if path.name == "package.json":
            reads.append(path)
        return plain(path, encoding, errors, newline)

    monkeypatch.setattr(Path, "read_text", counted)
    found = update_gates.changed_gate_keys(tmp_path, base)
    assert found == {"app/unused", "app/copies"}
    assert reads == [tmp_path / "app/package.json"]
