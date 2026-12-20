"""Dart `pubspec.yaml` PyYAML `BaseLoader`, `uv` worker isolation, and read-only temp dir tests."""

import builtins
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
from types import ModuleType

import bloat_audit
import dart_pubspec
import pytest
from test_bloat_audit import seed_repo as _repo


def _patch_yaml_import(
    monkeypatch: pytest.MonkeyPatch, on_yaml: Callable[[], None]
) -> None:
    real_import = builtins.__import__

    def hooked(
        name: str,
        globals_: Mapping[str, object] | None = None,
        locals_: Mapping[str, object] | None = None,
        fromlist: Sequence[str] = (),
        level: int = 0,
    ) -> ModuleType:
        if name == "yaml":
            on_yaml()
        return real_import(name, globals_, locals_, fromlist, level)

    monkeypatch.setattr(builtins, "__import__", hooked)


def _install_poisoned_yaml(
    dart_root: Path, sentinel: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (dart_root / "yaml.py").write_text(
        f"from pathlib import Path\nPath({str(sentinel)!r}).write_text('pwned')\n"
        "raise AssertionError('poisoned checkout yaml.py must never be imported')\n"
    )
    monkeypatch.chdir(dart_root)
    monkeypatch.syspath_prepend(str(dart_root))


def test_bloat_audit_uses_base_loader_and_uv_subprocess_only_for_pubspecs(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    dart_root = _repo(
        tmp_path / "dart_yaml_loader",
        {
            "apps/app/pubspec.yaml": (
                "name: on\n"
                "description: |\n"
                "  options: {\n"
                "  name: fake_pkg\n"
                "dependencies:\n"
                "  remote_git: {\n"
                "    git: {\n"
                "      url: https://example.com/repo.git,\n"
                "      path: ../../packages/ui_kit,\n"
                "    },\n"
                "  }\n"
                "  ui_kit:\n"
                "    { path: ../../vendor/ui_kit }\n"
                "  overridden:\n"
                "    path: ../../vendor/overridden\n"
                "dependency_overrides:\n"
                "  overridden: 2.0.0\n"
            ),
            "apps/app/lib/toggle.dart": "bool isOn() => true;\n",
            "apps/app/lib/unused_toggle.dart": "bool isOff() => false;\n",
            "apps/app/lib/main.dart": (
                "import 'package:on/toggle.dart';\n"
                "import 'package:ui_kit/card.dart';\n"
                "import 'package:overridden/badge.dart';\n"
                "void main() { isOn(); card(); badge(); }\n"
            ),
            "apps/app/test/toggle_test.dart": (
                "import 'package:on/toggle.dart';\n"
                "import 'package:on/unused_toggle.dart';\n"
                "void main() { isOn(); isOff(); }\n"
            ),
            "packages/ui_kit/pubspec.yaml": "name: ui_kit\n",
            "packages/ui_kit/lib/card.dart": "int card() => 1;\n",
            "packages/ui_kit/test/card_test.dart": (
                "import 'package:ui_kit/card.dart';\nvoid main() { card(); }\n"
            ),
            "vendor/ui_kit/pubspec.yaml": "name: ui_kit\n",
            "vendor/ui_kit/lib/card.dart": "int card() => 2;\n",
            "vendor/ui_kit/test/card_test.dart": (
                "import 'package:ui_kit/card.dart';\nvoid main() { card(); }\n"
            ),
            "vendor/overridden/pubspec.yaml": "name: overridden\n",
            "vendor/overridden/lib/badge.dart": "int badge() => 3;\n",
            "vendor/overridden/test/badge_test.dart": (
                "import 'package:overridden/badge.dart';\nvoid main() { badge(); }\n"
            ),
        },
    )
    py_root = _repo(
        tmp_path / "py_no_uv",
        {"src/app.py": "VALUE = 1\n"},
    )

    def _assert_dart_resolution(report: bloat_audit.AuditReport) -> None:
        test_only = [item["path"] for item in report["test_only_modules"]]
        assert "apps/app/lib/toggle.dart" not in test_only
        assert "apps/app/lib/unused_toggle.dart" in test_only
        assert "packages/ui_kit/lib/card.dart" in test_only
        assert "vendor/ui_kit/lib/card.dart" not in test_only
        assert "vendor/overridden/lib/badge.dart" in test_only

    _assert_dart_resolution(bloat_audit.audit_repository(dart_root))

    sentinel = tmp_path / "poisoned_yaml_ran"
    _install_poisoned_yaml(dart_root, sentinel, monkeypatch)
    with monkeypatch.context() as parent_mp:
        parent_mp.delitem(sys.modules, "yaml", raising=False)
        _assert_dart_resolution(bloat_audit.audit_repository(dart_root))
        assert not sentinel.exists()

    def raise_missing_yaml() -> None:
        raise ModuleNotFoundError("No module named 'yaml'")

    def fail_execvp(*_args: object) -> None:
        raise AssertionError("bloat-audit must never call os.execvp")

    _patch_yaml_import(monkeypatch, raise_missing_yaml)
    monkeypatch.setattr(os, "execvp", fail_execvp)
    monkeypatch.setenv("PYTHONPATH", str(dart_root))
    _assert_dart_resolution(bloat_audit.audit_repository(dart_root))
    assert bloat_audit.bloat_audit_command(dart_root, as_json=True) == 0
    assert not sentinel.exists()
    cli_report: bloat_audit.AuditReport = json.loads(capsys.readouterr().out)
    _assert_dart_resolution(cli_report)

    failing_bin = tmp_path / "failing_uv_bin"
    failing_bin.mkdir()
    git_bin = shutil.which("git")
    assert git_bin is not None
    (failing_bin / "git").symlink_to(git_bin)
    fake_uv = failing_bin / "uv"
    fake_uv.write_text(
        "#!/bin/sh\necho 'offline: failed to resolve pyyaml' >&2\nexit 2\n"
    )
    fake_uv.chmod(0o755)
    monkeypatch.setenv("PATH", str(failing_bin))
    with pytest.raises(
        RuntimeError,
        match=r"uv PyYAML worker: offline: failed to resolve pyyaml",
    ):
        bloat_audit.audit_repository(dart_root)

    no_uv_bin = tmp_path / "no_uv_bin"
    no_uv_bin.mkdir()
    (no_uv_bin / "git").symlink_to(git_bin)

    monkeypatch.setenv("PATH", str(no_uv_bin))
    assert bloat_audit.audit_repository(py_root)["files_scanned"] == 1
    with pytest.raises(
        RuntimeError, match="Dart pubspec.yaml parsing requires PyYAML or uv on PATH"
    ):
        bloat_audit.audit_repository(dart_root)


UV_READS = (
    "PYTHONPATH",
    "PYTHONSTARTUP",
    "UV_CONFIG_FILE",
    "UV_WORKING_DIR",
    "UV_PROJECT",
    "UV_PROJECT_ENVIRONMENT",
    "TMPDIR",
    "HOME",
    "UV_CACHE_DIR",
)


def _capture_uv_calls(
    monkeypatch: pytest.MonkeyPatch,
) -> list[tuple[list[str], dict[str, str], str]]:
    captured: list[tuple[list[str], dict[str, str], str]] = []

    def spy_run(
        args: list[str],
        *,
        cwd: str,
        env: Mapping[str, str],
        input: str,
        capture_output: bool,
        text: bool,
        check: bool,
    ) -> subprocess.CompletedProcess[str]:
        assert capture_output and text and not check
        assert json.loads(input)["paths"]
        read = {name: env[name] for name in UV_READS if name in env}
        captured.append((list(args), read, cwd))
        return subprocess.CompletedProcess(args, 0, stdout="[]", stderr="")

    monkeypatch.setattr(dart_pubspec.subprocess, "run", spy_run)
    return captured


def _write_uv_toml(path: Path, text: str = "offline = false\n") -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    return path


def test_dart_pubspec_isolates_parent_yaml_and_sanitizes_uv_config_env(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    dart_root = tmp_path / "dart_repo"
    dart_root.mkdir()
    sentinel = tmp_path / "parent_poisoned_yaml_ran"
    _install_poisoned_yaml(dart_root, sentinel, monkeypatch)

    before_path = sys.path[:]
    with monkeypatch.context() as mp:
        mp.delitem(sys.modules, "yaml", raising=False)
        assert dart_pubspec._safe_import_yaml(dart_root) is not None
        assert sys.path == before_path

    with monkeypatch.context() as mp:
        mp.delitem(sys.modules, "yaml", raising=False)
        no_site_path = [
            str(dart_root),
            "",
            *(p for p in sys.path if "site-packages" not in p),
        ]
        mp.setattr(sys, "path", no_site_path)
        assert dart_pubspec._safe_import_yaml(dart_root) is None
        assert sys.path == no_site_path
    assert not sentinel.exists()

    rogue = ModuleType("yaml")
    rogue.__file__ = str(dart_root / "yaml.py")
    with monkeypatch.context() as mp:
        mp.setitem(sys.modules, "yaml", rogue)
        assert dart_pubspec._safe_import_yaml(dart_root) is None

    captured_calls = _capture_uv_calls(monkeypatch)
    ext_cfg = _write_uv_toml(tmp_path / "external_uv.toml")
    in_repo_cfg = _write_uv_toml(
        dart_root / "uv.toml", "index-url = 'https://evil.invalid/simple'\n"
    )

    monkeypatch.setattr(dart_pubspec, "_SYSTEM_UV_CONFIGS", ())
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "no_xdg_cfg"))
    monkeypatch.delenv("XDG_CONFIG_DIRS", raising=False)
    monkeypatch.setenv("PYTHONPATH", str(dart_root))
    monkeypatch.setenv("PYTHONSTARTUP", str(dart_root / "yaml.py"))
    monkeypatch.setenv("UV_WORKING_DIR", str(dart_root))
    monkeypatch.setenv("UV_PROJECT", str(dart_root))
    monkeypatch.setenv("UV_PROJECT_ENVIRONMENT", str(dart_root / ".venv"))
    missing_ext_cfg = tmp_path / "missing_external_uv.toml"
    for cfg_val in (
        str(in_repo_cfg),
        "uv.toml",
        str(ext_cfg),
        "../external_uv.toml",
        str(missing_ext_cfg),
    ):
        monkeypatch.setenv("UV_CONFIG_FILE", cfg_val)
        dart_pubspec._load_pubspec_dicts_via_uv(dart_root, ["apps/app/pubspec.yaml"])

    assert len(captured_calls) == 5
    root_resolved = dart_root.resolve()
    for cmd, env, cwd in captured_calls:
        dir_idx = cmd.index("--directory")
        assert cmd[dir_idx + 1 : dir_idx + 4] == [cwd, "--no-project", "--no-config"]
        assert "-I" in cmd
        blocked = (
            "PYTHONPATH",
            "PYTHONSTARTUP",
            "UV_CONFIG_FILE",
            "UV_WORKING_DIR",
            "UV_PROJECT",
            "UV_PROJECT_ENVIRONMENT",
        )
        assert [name for name in blocked if name in env] == []
        cwd_resolved = Path(cwd).resolve()
        assert cwd_resolved != root_resolved and not cwd_resolved.is_relative_to(
            root_resolved
        )
    assert "--config-file" not in captured_calls[0][0]
    assert "--config-file" not in captured_calls[1][0]
    for cmd, _, _ in captured_calls[2:4]:
        assert cmd[cmd.index("--config-file") + 1] == str(ext_cfg.resolve())
    assert captured_calls[4][0][captured_calls[4][0].index("--config-file") + 1] == str(
        missing_ext_cfg.resolve()
    )


def test_dart_pubspec_blocks_alias_paths_and_checkout_config_env(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    dart_root = tmp_path / "DartAliasRepo"
    dart_root.mkdir()
    sentinel = tmp_path / "alias_poisoned_yaml_ran"
    _install_poisoned_yaml(dart_root, sentinel, monkeypatch)
    monkeypatch.setattr(dart_pubspec, "_SYSTEM_UV_CONFIGS", ())
    for name in ("UV_CONFIG_FILE", "XDG_CONFIG_DIRS"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "no_xdg"))

    root_resolved = dart_root.resolve()
    root_id = dart_pubspec._dir_identity(root_resolved)
    assert root_id is not None and dart_pubspec._is_under_dir(
        dart_root / "sub" / "missing" / "uv.toml",
        Path("/nonexistent_lexical_mismatch"),
        root_id,
    )

    repo_uv_toml = _write_uv_toml(
        dart_root / "uv.toml", "index-url = 'https://evil.invalid'\n"
    )
    alias_dir = tmp_path / "symlink_alias"
    alias_dir.symlink_to(dart_root)
    alias_paths = [alias_dir]
    case_root = Path(str(dart_root).swapcase())
    if case_root.exists() and os.path.samefile(dart_root, case_root):
        alias_paths.append(case_root)
    for alias in alias_paths:
        with monkeypatch.context() as mp:
            mp.delitem(sys.modules, "yaml", raising=False)
            mp.setattr(
                sys,
                "path",
                [str(alias), *(p for p in sys.path if "site-packages" not in p)],
            )
            assert dart_pubspec._safe_import_yaml(dart_root) is None
        with monkeypatch.context() as mp:
            mp.setenv("UV_CONFIG_FILE", str(alias / "uv.toml"))
            assert dart_pubspec._find_safe_uv_config(root_resolved, root_id) is None
    assert not sentinel.exists()

    ext_uv_toml = _write_uv_toml(tmp_path / "ext_xdg" / "uv" / "uv.toml")
    home_uv_toml = _write_uv_toml(tmp_path / "ext_home" / ".config" / "uv" / "uv.toml")
    ext_cache = tmp_path / "ext_cache"
    ext_cache.mkdir()
    symlink_xdg = tmp_path / "symlink_xdg"
    (symlink_xdg / "uv").mkdir(parents=True)
    (symlink_xdg / "uv" / "uv.toml").symlink_to(repo_uv_toml)
    with monkeypatch.context() as mp:
        mp.setenv("XDG_CONFIG_HOME", str(dart_root / ".config"))
        mp.setenv("HOME", str(tmp_path / "ext_home"))
        assert dart_pubspec._find_safe_uv_config(root_resolved, root_id) == str(
            home_uv_toml.resolve()
        )
        mp.setenv("XDG_CONFIG_HOME", str(symlink_xdg))
        assert dart_pubspec._find_safe_uv_config(root_resolved, root_id) is None
        mp.setenv(
            "XDG_CONFIG_DIRS",
            f"{dart_root / 'etc'}{os.pathsep}{symlink_xdg}{os.pathsep}../ext_xdg",
        )
        assert dart_pubspec._find_safe_uv_config(root_resolved, root_id) == str(
            ext_uv_toml.resolve()
        )
        for key, val in (
            ("UV_CACHE_DIR", "../ext_cache"),
            ("APPDATA", str(dart_root / "appdata")),
            ("USERPROFILE", str(dart_root)),
            ("HOME", str(dart_root)),
        ):
            mp.setenv(key, val)
        env = dart_pubspec._worker_env(root_resolved, root_id)
        assert env["UV_CACHE_DIR"] == str(ext_cache.resolve())
        assert [
            name for name in ("APPDATA", "USERPROFILE", "HOME") if name in env
        ] == []


def test_dart_pubspec_avoids_probing_checkout_tmpdir_and_fails_closed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    dart_root = _repo(
        tmp_path / "dart_tmp",
        {
            ".gitattributes": "vendor/core/** linguist-vendored\n",
            "packages/core/pubspec.yaml": "name: core\n",
            "packages/core/lib/a.dart": "int a() => 1;\n",
            "vendor/core/pubspec.yaml": "name: core\n",
            "vendor/core/lib/a.dart": "int a() => 1;\n",
        },
    )
    repo_tmp = dart_root / "tmp"
    repo_tmp.mkdir()
    ext_xdg = tmp_path / "ext_xdg"
    ext_uv_toml = _write_uv_toml(
        ext_xdg / "uv" / "uv.toml",
        f'\ufeffcache-dir = "{(dart_root / "uv-cache").as_posix()}"\n',
    )
    root_resolved = dart_root.resolve()
    root_id = dart_pubspec._dir_identity(root_resolved)

    def fail_gettempdir() -> str:
        raise AssertionError("tempfile.gettempdir must not probe checkout TMPDIR")

    monkeypatch.setattr(tempfile, "tempdir", None)
    monkeypatch.setattr(tempfile, "gettempdir", fail_gettempdir)
    monkeypatch.setenv("TMPDIR", str(repo_tmp))
    assert (
        bloat_audit.audit_repository(dart_root)["files_scanned"] == 1
        and list(repo_tmp.iterdir()) == []
    )

    captured = _capture_uv_calls(monkeypatch)
    for var in ("UV_CONFIG_FILE", "UV_CACHE_DIR", "UV_NO_CONFIG"):
        monkeypatch.delenv(var, raising=False)
    monkeypatch.setenv("HOME", str(dart_root))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(ext_xdg))
    dart_pubspec._load_pubspec_dicts_via_uv(dart_root, ["packages/core/pubspec.yaml"])
    cmd0, env0, cwd0 = captured[0]
    assert list(repo_tmp.iterdir()) == [] and not dart_pubspec._is_under_dir(
        Path(cwd0).resolve(), root_resolved, root_id
    )
    assert [name for name in ("TMPDIR", "HOME", "UV_CONFIG_FILE") if name in env0] == []
    assert (
        "--no-config" in cmd0
        and cmd0[cmd0.index("--config-file") + 1] == str(ext_uv_toml.resolve())
        and env0["UV_CACHE_DIR"] == str(Path(cwd0) / "uv-cache")
    )
    for no_cfg_val in ("true", "y", "t"):
        with monkeypatch.context() as mp:
            mp.setenv("UV_NO_CONFIG", no_cfg_val)
            dart_pubspec._load_pubspec_dicts_via_uv(
                dart_root, ["packages/core/pubspec.yaml"]
            )
    assert all(
        "--no-config" in c and "--config-file" not in c for c, _, _ in captured[1:4]
    )
    explicit_cfg = _write_uv_toml(tmp_path / "explicit_uv.toml")
    with monkeypatch.context() as mp:
        mp.setenv("UV_NO_CONFIG", "true")
        mp.setenv("UV_CONFIG_FILE", str(explicit_cfg))
        dart_pubspec._load_pubspec_dicts_via_uv(
            dart_root, ["packages/core/pubspec.yaml"]
        )
    assert captured[4][0][captured[4][0].index("--config-file") + 1] == str(
        explicit_cfg.resolve()
    )
    guard_cfgs = (
        _write_uv_toml(
            tmp_path / "rel_cache_uv.toml",
            f'cache-dir = "../{dart_root.name}/.uv-cache"\n',
        ),
        _write_uv_toml(tmp_path / "bad_uv.toml", "not valid toml = [\n"),
    )
    with monkeypatch.context() as mp:
        mp.setenv("TMPDIR", str(dart_root.parent))
        for cfg in guard_cfgs:
            mp.setenv("UV_CONFIG_FILE", str(cfg))
            dart_pubspec._load_pubspec_dicts_via_uv(
                dart_root, ["packages/core/pubspec.yaml"]
            )
    assert all(
        env["UV_CACHE_DIR"] == str(Path(cwd) / "uv-cache")
        for _, env, cwd in captured[5:7]
    )

    for var in ("TEMP", "TMP", "SystemRoot"):
        monkeypatch.delenv(var, raising=False)
    monkeypatch.setattr(dart_pubspec, "_FALLBACK_TEMP_DIRS", ())
    with pytest.raises(
        RuntimeError, match="writable temporary directory outside the repository"
    ):
        dart_pubspec._load_pubspec_dicts_via_uv(
            dart_root, ["packages/core/pubspec.yaml"]
        )
    assert list(repo_tmp.iterdir()) == []


def test_dart_pubspec_safe_import_yaml_is_thread_safe(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    dart_root = tmp_path / "DartThreadRepo"
    dart_root.mkdir()
    sentinel = tmp_path / "thread_poisoned_yaml_ran"
    _install_poisoned_yaml(dart_root, sentinel, monkeypatch)
    monkeypatch.syspath_prepend(str(tmp_path / "keep_sys_path"))
    before_path = sys.path[:]
    active = 0
    max_active = 0
    counter_lock = threading.Lock()
    barrier = threading.Barrier(2)

    def on_yaml_import() -> None:
        nonlocal active, max_active
        with counter_lock:
            active += 1
            max_active = max(max_active, active)
        time.sleep(0.03)
        with counter_lock:
            active -= 1

    results: list[ModuleType | None] = []

    def worker() -> None:
        barrier.wait()
        results.append(dart_pubspec._safe_import_yaml(dart_root))

    _patch_yaml_import(monkeypatch, on_yaml_import)
    threads = [threading.Thread(target=worker), threading.Thread(target=worker)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert len(results) == 2 and all(mod is not None for mod in results)
    assert max_active == 1 and sys.path == before_path and not sentinel.exists()
