"""O(depth) Dart `pubspec.yaml` indexing using PyYAML `BaseLoader` (in-process or via `uv`)."""

import json
import os
import site
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from types import ModuleType

from python_package_layout import ancestor_dirs

_PUBSPEC_KEYS = ("name", "dependencies", "dev_dependencies", "dependency_overrides")
_MISSING_YAML_MSG = "Dart pubspec.yaml parsing requires PyYAML or uv on PATH"
_STRIP_ENV = frozenset({"PYTHONPATH", "PYTHONSTARTUP"})
_PUBSPEC_LOADER_SCRIPT = (
    "import json, pathlib, sys, yaml\n"
    "payload = json.loads(sys.stdin.read())\n"
    "root = pathlib.Path(payload['root'])\n"
    "keys = ('name', 'dependencies', 'dev_dependencies', 'dependency_overrides')\n"
    "out = []\n"
    "for rel in payload['paths']:\n"
    "    try:\n"
    "        data = yaml.load((root / rel).read_text(errors='replace'), Loader=yaml.BaseLoader)\n"
    "    except (OSError, yaml.YAMLError):\n"
    "        continue\n"
    "    if isinstance(data, dict):\n"
    "        out.append([rel, {k: data[k] for k in keys if k in data}])\n"
    "json.dump(out, sys.stdout, default=str)\n"
)


@dataclass(frozen=True)
class _PubspecInfo:
    name: str | None
    path_deps: dict[str, str | None]


@dataclass(frozen=True)
class DartIndex:
    packages: dict[str, list[str]]
    by_dir: dict[str, _PubspecInfo]


def _norm_dart_dir(parent_dir: str, rel_path: str) -> str | None:
    base = PurePosixPath(parent_dir) if parent_dir else PurePosixPath(".")
    joined = os.path.normpath((base / rel_path).as_posix())
    if joined == ".." or joined.startswith("../"):
        return None
    return "" if joined == "." else joined.rstrip("/")


def _local_dep_dir(spec: object, parent_dir: str) -> str | None:
    if (
        isinstance(spec, dict)
        and "git" not in spec
        and isinstance(raw_path := spec.get("path"), str)
    ):
        return _norm_dart_dir(parent_dir, raw_path)
    return None


def _collect_dep_section(
    section: object, parent_dir: str, raw_deps: dict[str, str | None]
) -> None:
    if not isinstance(section, dict):
        return
    for dep_name, spec in section.items():
        if not isinstance(dep_name, str) or not isinstance(spec, dict):
            continue
        if "git" in spec:
            raw_deps[dep_name] = None
        elif (norm := _local_dep_dir(spec, parent_dir)) is not None:
            raw_deps[dep_name] = norm


def _extract_pubspec_deps(
    data: dict[object, object], parent_dir: str
) -> dict[str, str | None]:
    raw_deps: dict[str, str | None] = {}
    _collect_dep_section(data.get("dependencies"), parent_dir, raw_deps)
    _collect_dep_section(data.get("dev_dependencies"), parent_dir, raw_deps)
    overrides = data.get("dependency_overrides")
    if isinstance(overrides, dict):
        for dep_name, spec in overrides.items():
            if isinstance(dep_name, str):
                raw_deps[dep_name] = _local_dep_dir(spec, parent_dir)
    return raw_deps


def _parse_worker_json(stdout: str) -> list[tuple[str, dict[object, object]]]:
    try:
        parsed = json.loads(stdout)
    except ValueError as error:
        raise RuntimeError(
            f"Dart pubspec.yaml audit received invalid JSON from uv PyYAML worker: {error}"
        ) from error
    if not isinstance(parsed, list):
        return []
    return [
        (rel, data)
        for item in parsed
        if isinstance(item, list)
        and len(item) == 2
        and isinstance(rel := item[0], str)
        and isinstance(data := item[1], dict)
    ]


def _trusted_site_dirs() -> tuple[Path, ...]:
    dirs: list[Path] = []
    for entry in site.getsitepackages():
        try:
            dirs.append(Path(entry).resolve())
        except OSError:
            continue
    return tuple(dirs)


def _is_untrusted_checkout_path(
    path: Path, root_resolved: Path, site_dirs: tuple[Path, ...]
) -> bool:
    try:
        resolved = path.resolve()
    except OSError:
        return True
    if resolved != root_resolved and not resolved.is_relative_to(root_resolved):
        return False
    return not any(
        resolved == site_dir or resolved.is_relative_to(site_dir)
        for site_dir in site_dirs
    )


def _module_is_untrusted(
    mod: ModuleType, root_resolved: Path, site_dirs: tuple[Path, ...]
) -> bool:
    mod_file = getattr(mod, "__file__", None)
    if isinstance(mod_file, str) and _is_untrusted_checkout_path(
        Path(mod_file), root_resolved, site_dirs
    ):
        return True
    mod_paths = getattr(mod, "__path__", None)
    if mod_paths is not None:
        return any(
            isinstance(entry, str)
            and _is_untrusted_checkout_path(Path(entry), root_resolved, site_dirs)
            for entry in mod_paths
        )
    return False


def _safe_import_yaml(root: Path) -> ModuleType | None:
    root_resolved = root.resolve()
    site_dirs = _trusted_site_dirs()
    existing = sys.modules.get("yaml")
    if existing is not None and _module_is_untrusted(
        existing, root_resolved, site_dirs
    ):
        return None
    saved = sys.path[:]
    sys.path[:] = [
        entry
        for entry in saved
        if not _is_untrusted_checkout_path(Path(entry or "."), root_resolved, site_dirs)
    ]
    try:
        import yaml
    except ModuleNotFoundError:
        return None
    finally:
        sys.path[:] = saved
    if _module_is_untrusted(yaml, root_resolved, site_dirs):
        return None
    return yaml


def _worker_env(root_resolved: Path) -> dict[str, str]:
    env = {k: v for k, v in os.environ.items() if k not in _STRIP_ENV}
    raw_cfg = env.get("UV_CONFIG_FILE")
    if raw_cfg:
        try:
            cfg_path = Path(raw_cfg).expanduser().resolve()
        except OSError:
            env.pop("UV_CONFIG_FILE", None)
        else:
            if cfg_path == root_resolved or cfg_path.is_relative_to(root_resolved):
                env.pop("UV_CONFIG_FILE", None)
            else:
                env["UV_CONFIG_FILE"] = str(cfg_path)
    return env


def _load_pubspec_dicts_via_uv(
    root: Path, ordered: list[str]
) -> list[tuple[str, dict[object, object]]]:
    root_resolved = root.resolve()
    command = [
        "uv",
        "run",
        "--no-project",
        "--with",
        "pyyaml",
        "--python",
        sys.executable,
        "python",
        "-I",
        "-c",
        _PUBSPEC_LOADER_SCRIPT,
    ]
    worker_env = _worker_env(root_resolved)
    try:
        with tempfile.TemporaryDirectory() as empty_cwd:
            done = subprocess.run(
                command,
                cwd=empty_cwd,
                env=worker_env,
                input=json.dumps({"root": str(root_resolved), "paths": ordered}),
                capture_output=True,
                text=True,
                check=False,
            )
    except FileNotFoundError as error:
        raise RuntimeError(_MISSING_YAML_MSG) from error
    except (OSError, subprocess.SubprocessError) as error:
        raise RuntimeError(
            f"Dart pubspec.yaml audit failed while running uv PyYAML worker: {error}"
        ) from error
    if done.returncode != 0:
        detail = (done.stderr or done.stdout).strip()
        suffix = f": {detail}" if detail else f" (exit {done.returncode})"
        raise RuntimeError(
            f"Dart pubspec.yaml audit failed while running uv PyYAML worker{suffix}"
        )
    return _parse_worker_json(done.stdout)


def _load_pubspec_dicts(
    root: Path, ordered: list[str]
) -> list[tuple[str, dict[object, object]]]:
    if _safe_import_yaml(root) is None:
        return _load_pubspec_dicts_via_uv(root, ordered)
    import yaml

    loaded: list[tuple[str, dict[object, object]]] = []
    for rel in ordered:
        try:
            data = yaml.load(
                (root / rel).read_text(errors="replace"), Loader=yaml.BaseLoader
            )
        except (OSError, yaml.YAMLError):
            continue
        if isinstance(data, dict):
            loaded.append((rel, {k: data[k] for k in _PUBSPEC_KEYS if k in data}))
    return loaded


def load_dart_index(root: Path, pubspecs: list[str]) -> DartIndex:
    """Index tracked Dart packages and local `path:` deps for O(depth) lookup."""
    if not pubspecs:
        return DartIndex(packages={}, by_dir={})
    packages: dict[str, list[str]] = {}
    dir_to_name: dict[str, str] = {}
    raw_by_dir: dict[str, dict[str, str | None]] = {}
    ordered = sorted(pubspecs, key=lambda rel: (len(PurePosixPath(rel).parts), rel))
    for rel, loaded in _load_pubspec_dicts(root, ordered):
        parent = PurePosixPath(rel).parent.as_posix()
        parent_dir = "" if parent == "." else parent
        prefix = "" if not parent_dir else f"{parent_dir}/"
        pkg_name = loaded.get("name")
        if isinstance(pkg_name, str) and pkg_name:
            dir_to_name[parent_dir] = pkg_name
            bucket = packages.setdefault(pkg_name, [])
            if prefix not in bucket:
                bucket.append(prefix)
        raw_by_dir[parent_dir] = _extract_pubspec_deps(loaded, parent_dir)
    by_dir: dict[str, _PubspecInfo] = {}
    for parent_dir, deps in raw_by_dir.items():
        verified: dict[str, str | None] = {
            dep: ("" if not target else f"{target}/")
            if target is not None and dir_to_name.get(target) == dep
            else None
            for dep, target in deps.items()
        }
        by_dir[parent_dir] = _PubspecInfo(
            name=dir_to_name.get(parent_dir), path_deps=verified
        )
    return DartIndex(packages=packages, by_dir=by_dir)


def resolve_dart_package(rel: str, pkg: str, dart: DartIndex) -> str | None:
    checked_deps = False
    for anc in ancestor_dirs(rel):
        if info := dart.by_dir.get(anc):
            if not checked_deps:
                checked_deps = True
                if pkg in info.path_deps:
                    return info.path_deps[pkg]
            if info.name == pkg:
                return "" if not anc else f"{anc}/"
    prefixes = dart.packages.get(pkg)
    return prefixes[0] if prefixes else None
