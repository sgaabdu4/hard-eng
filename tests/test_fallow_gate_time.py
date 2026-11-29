"""The Fallow settings are judged again when the Fallow gate starts, so a script that ran earlier cannot change them after the first judge."""

import contextlib
from pathlib import Path
from types import ModuleType

import pytest
from gate_config import Gate, Group
from resolved_settings import validate_resolved
from test_fallow_resolved import SCAN, gate, need_fallow, repo

LAX = '{"ignorePatterns": ["src/big.ts"], "rules": {"unused-files": "off"}}'


def test_an_untracked_fallow_config_is_refused(tmp_path: Path) -> None:
    """HE-NO-SWITCH-OFF: a Fallow config that Git does not track can be written by a script just before the run."""
    root = repo(
        tmp_path,
        {
            ".gitignore": ".fallowrc.json\n",
            ".fallowrc.json": "{}",
            "src/main.ts": "export {};\n",
        },
    )
    groups: list[Group] = [{"path": ".", "language": "javascript", "checks": [gate()]}]
    with pytest.raises(ValueError, match=r"\.fallowrc\.json is not tracked by Git"):
        validate_resolved(root, groups, 900)


def test_the_runner_judges_the_config_right_before_fallow_starts(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """A tests gate `pre` script writes the config after the first judge; the Fallow gate run judges it again and fails before Fallow starts."""
    need_fallow()
    (tmp_path / ".gitignore").write_text(".fallowrc.json\n")
    (tmp_path / ".fallowrc.json").write_text(LAX)
    (tmp_path / "src").mkdir()
    (tmp_path / "src/main.ts").write_text("export {};\n")

    def prepare(*_arguments: object) -> list[str]:
        return ["true"]

    monkeypatch.setattr(runner, "prepare_command", prepare)
    fallow: Gate = {
        "name": "fallow",
        "role": "dead-code-duplicates",
        "command": SCAN,
        "report": {"type": "fallow", "path": "coverage/fallow.json"},
    }
    group: Group = {"path": ".", "language": "javascript", "checks": [fallow]}
    failed = runner.run_limited_gate(
        group, fallow, 600, contextlib.nullcontext(), [group]
    )
    assert failed is True
    assert "not tracked by Git" in capsys.readouterr().out


def test_defer_gate_judges_skips_fallow_and_decimate_up_front_and_caches_defaults(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import os

    import resolved_settings
    from project_files import keeping

    calls: list[str] = []

    def record_fallow(*_a: object, **_k: object) -> list[object]:
        calls.append("fallow")
        return []

    def record_decimate(*_a: object, **_k: object) -> list[object]:
        calls.append("decimate")
        return []

    def record_ruff(*_a: object, **_k: object) -> list[object]:
        calls.append("ruff")
        return []

    monkeypatch.setattr(resolved_settings, "fallow_tasks", record_fallow)
    monkeypatch.setattr(resolved_settings, "decimate_tasks", record_decimate)
    monkeypatch.setattr(resolved_settings, "ruff_tasks", record_ruff)
    groups: list[Group] = [
        {
            "path": ".",
            "language": "javascript",
            "checks": [
                {"name": "fallow", "role": "dead-code-duplicates", "command": SCAN}
            ],
        }
    ]
    validate_resolved(tmp_path, groups, 60, defer_gate_judges=True)
    assert calls == ["ruff"]
    calls.clear()
    validate_resolved(tmp_path, groups, 60)
    assert calls == ["ruff", "fallow", "decimate"]

    fake_bin = tmp_path / "bin/fallow"
    fake_bin.parent.mkdir(parents=True)
    fake_bin.write_text("#!/bin/sh\nexit 0\n")
    fake_bin.chmod(0o755)
    monkeypatch.setenv("PATH", f"{fake_bin.parent}{os.pathsep}{os.environ['PATH']}")
    loads: list[float] = []

    def loader(timeout: float) -> dict[str, object]:
        loads.append(timeout)
        return {"rules": {"unused-files": "error"}}

    with keeping("freshness"):
        first = resolved_settings._cached_defaults("fallow", loader, 30)
        second = resolved_settings._cached_defaults("fallow", loader, 30)
        assert first == second and len(loads) == 1
        stat = fake_bin.stat()
        os.utime(fake_bin, ns=(stat.st_atime_ns, stat.st_mtime_ns + 1_000_000))
        resolved_settings._cached_defaults("fallow", loader, 30)
        assert len(loads) == 2

    judged_gates: list[str] = []

    def record_validate(
        _r: Path,
        _g: list[Group],
        _t: float,
        _e: list[Group] | None = None,
        only: Gate | None = None,
    ) -> None:
        judged_gates.append(only["name"] if only else "")

    monkeypatch.setattr(resolved_settings, "validate_resolved", record_validate)
    bun_fallow: Gate = {
        "name": "bun-fallow",
        "role": "dead-code-duplicates",
        "command": ["bun", "x", "fallow@latest", *SCAN[1:]],
    }
    resolved_settings.judge_before_run(
        tmp_path,
        {"path": ".", "language": "javascript", "checks": [bun_fallow]},
        bun_fallow,
        None,
        30,
    )
    assert judged_gates == ["bun-fallow"]
