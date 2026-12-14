"""A run limited to the changed packages still judges each package against every group."""

import json
import sys
from pathlib import Path
from types import ModuleType

import gitleaks_entries
import pytest
import resolved_settings
from conftest import SOURCE, commit, gate, git
from gate_config import Group


def nothing(*_arguments: object) -> None:
    return None


def never(*_arguments: object) -> bool:
    return False


def test_a_base_run_judges_the_changed_group_against_every_group(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The real runner, given `--base`, runs only the changed group, but the settings judge sees both."""
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.setattr(runner, "provision_tools", nothing)
    monkeypatch.setattr(runner, "run_gates", never)
    seen: list[list[str]] = []
    deferred: list[bool] = []

    def judge(
        _root: Path,
        groups: list[Group],
        _timeout: float,
        every: list[Group] | None = None,
        *,
        defer_gate_judges: bool = False,
    ) -> None:
        seen.append([group["path"] for group in groups])
        seen.append([group["path"] for group in every or []])
        deferred.append(defer_gate_judges)

    monkeypatch.setattr(resolved_settings, "validate_resolved", judge)
    monkeypatch.setattr(gitleaks_entries, "validate_entries", nothing)
    (tmp_path / ".gitignore").write_text(".hard-eng/\ncoverage/\n")
    for path in ("first", "second"):
        (tmp_path / path).mkdir(parents=True, exist_ok=True)
    extra = [
        gate("lock", "_ = 'lock'", role="lockfiles"),
        gate("osv", "_ = 'osv'", role="vulnerabilities"),
    ]
    shared = json.loads((SOURCE / "hard-eng.gates.json").read_text())["shared"]
    secrets = [g for g in shared if g["role"] in {"secrets-files", "secrets-history"}]
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [
                    {
                        "path": path,
                        "depends_on": [],
                        "checks": [gate("suite", "pass")],
                    }
                    for path in ("first", "second")
                ],
                "shared": [*extra, *secrets],
            }
        )
    )
    (tmp_path / "first/a.txt").write_text("one\n")
    (tmp_path / "second/b.txt").write_text("one\n")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    git(tmp_path, "config", "user.name", "Fixture")
    base = commit(tmp_path, "base")
    (tmp_path / "first/a.txt").write_text("two\n")
    commit(tmp_path, "change the parent only")
    assert runner.check(base=base) == 0
    assert "second" not in seen[0]
    assert {"first", "second"} <= set(seen[1])
    assert deferred == [True]


def test_run_gates_restores_configured_groups_for_later_production_file_calls(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """`run_gates` must restore `CONFIGURED` after returning or raising so later calls honor explicit `groups=`."""
    import gate_schedule

    app = tmp_path / "app"
    app.mkdir()
    pkg: Group = {
        "path": "app",
        "depends_on": [],
        "checks": [{"name": "suite", "command": [sys.executable, "-c", "pass"]}],
    }
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [pkg], "shared": []})
    )
    assert runner.run_gates([pkg], 60, None) is False

    nested_js = tmp_path / "nested-under-src"
    (nested_js / "src/functions").mkdir(parents=True)
    (nested_js / "src/web.ts").write_text("export const web = 1;\n")
    (nested_js / "src/functions/deno.json").write_text("{}\n")
    (nested_js / "src/functions/fn.ts").write_text("export const fn = 2;\n")
    js_group: Group = {
        "path": ".",
        "language": "javascript",
        "sources": ["src"],
        "checks": [],
    }
    deno_group: Group = {
        "path": "src/functions",
        "language": "deno",
        "sources": ["."],
        "checks": [],
    }
    monkeypatch.setattr(runner, "ROOT", nested_js)
    prod = runner.production_files(nested_js, js_group, groups=[js_group, deno_group])
    assert prod == {(nested_js / "src/web.ts").resolve()}
    assert runner.CONFIGURED == []

    monkeypatch.setattr(runner, "ROOT", tmp_path)
    prior: list[Group] = [deno_group]
    runner.CONFIGURED[:] = prior
    try:

        def boom(*_args: object, **_kwargs: object) -> bool:
            assert runner.CONFIGURED == [pkg]
            raise RuntimeError("boom")

        monkeypatch.setattr(gate_schedule, "run_checks", boom)
        with pytest.raises(RuntimeError, match="boom"):
            runner.run_gates([pkg], 60, None)
        assert runner.CONFIGURED == prior
    finally:
        runner.CONFIGURED.clear()
