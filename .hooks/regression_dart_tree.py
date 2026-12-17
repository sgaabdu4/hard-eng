"""What the pre-fix tree of a Dart regression test needs from the checkout: package files and generated code (#1474)."""

import json
import subprocess
from collections.abc import Callable
from pathlib import Path, PurePosixPath
from urllib.parse import unquote

from dart_test_report import start_error
from process_group import run_in_group
from regression_commands import git_env, test_env
from tool_setup import managed_command

type Copy = Callable[[str], None]

PACKAGE_FILES = ("package_config.json", "package_graph.json")


def _git_files(checkout: Path, *args: str) -> list[str]:
    done = subprocess.run(
        ["git", "-c", "core.quotepath=off", "ls-files", "-z", *args],
        cwd=checkout,
        env=git_env(),
        capture_output=True,
        text=True,
        errors="replace",
        check=False,
    )
    return [n for n in done.stdout.split("\0") if n] if done.returncode == 0 else []


def _same_l10n(root: Path, tree: Path, folder: PurePosixPath) -> bool:
    from ship_actions import _same_bytes

    spec = ("--", (folder / "l10n.yaml").as_posix(), (folder / "*.arb").as_posix())
    names = _git_files(root, *spec)
    return names == _git_files(tree, *spec) and all(
        _same_bytes(root / name, tree / name) for name in names
    )


def _generate(
    name: str, cmd: list[str], tree: Path, cwd: Path, timeout: float
) -> str | None:
    try:
        done = run_in_group(
            cmd,
            cwd=cwd,
            env=test_env(tree),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=timeout,
            errors="replace",
        )
    except subprocess.TimeoutExpired:
        return f"{name} did not finish within {timeout:.0f} s"
    except OSError as error:
        return f"{name} could not start: {error}"
    if not done.returncode:
        return None
    reason = start_error(done.stdout or "") or "no output"
    return f"{name} failed (exit {done.returncode}): {reason}"


def _build_runner(
    tree: Path, home: PurePosixPath, outputs: list[str]
) -> list[str] | str:
    from dart_pubspec import _load_pubspec_dicts

    pubspec = (home / "pubspec.yaml").as_posix()
    try:
        data = dict(_load_pubspec_dicts(tree, [pubspec])).get(pubspec, {})
    except RuntimeError as error:
        return f"`{pubspec}` could not be read: {error}"
    if not any(
        isinstance(deps := data.get(key), dict) and "build_runner" in deps
        for key in ("dev_dependencies", "dependencies")
    ):
        return f"`{outputs[0]}` needs build_runner, and `{pubspec}` lists none"
    top, current = tree.resolve(), (tree / home).resolve()
    while not (current / ".dart_tool/package_config.json").is_file():
        if current == top:
            return f"`{home}` has no `.dart_tool/package_config.json`"
        current = current.parent
    config = current / ".dart_tool/package_config.json"
    try:
        packages = json.loads(config.read_text())["packages"]
        uri = next(p["rootUri"] for p in packages if p["name"] == "build_runner")
    except (OSError, ValueError, LookupError, TypeError, StopIteration):
        uri = None
    if not isinstance(uri, str):
        return f"`{config.relative_to(top)}` has no build_runner"
    folder = config.parent / unquote(uri.removeprefix("file://"))
    filters = [f"--build-filter={PurePosixPath(o).relative_to(home)}" for o in outputs]
    script = folder / "bin/build_runner.dart"
    dart = managed_command(["dart"], tree / home)
    return [*dart, f"--packages={config}", str(script), "build", *filters]


def prepare_generated(
    root: Path, tree: Path, pkg: str, timeout: float, copy: Copy
) -> str | None:
    """Copy each ignored generated Dart file of `pkg` whose source matches the tree's and make the rest; return why the tree cannot be made."""
    from generated_marks import LocalizationOutput, localization_output
    from ship_actions import _same_bytes

    mains: dict[Path, LocalizationOutput] = {}
    l10n: dict[PurePosixPath, bool] = {}
    parts: list[str] = []
    stale: dict[PurePosixPath, list[str]] = {}
    pattern = (PurePosixPath(pkg) / "*.dart").as_posix()
    ignored = ("--others", "--ignored", "--exclude-standard", "--", pattern)
    for rel in _git_files(root, *ignored):
        path = PurePosixPath(rel)
        if (tree / rel).exists():
            continue
        package = localization_output(root, rel, mains)
        if package is not None:
            folder = PurePosixPath(package.relative_to(root).as_posix())
            if folder not in l10n:
                l10n[folder] = _same_l10n(root, tree, folder)
            if l10n[folder]:
                copy(rel)
            continue
        source = path.parent / f"{path.name.partition('.')[0]}.dart"
        if path.name.count(".") < 2 or not (root / source).is_file():
            continue
        if _same_bytes(root / source, tree / source):
            parts.append(rel)
        else:
            home = next(
                (p for p in path.parents if (tree / p / "pubspec.yaml").is_file()),
                PurePosixPath(),
            )
            stale.setdefault(home, []).append(rel)
    for folder, same in l10n.items():
        if same:
            continue
        cmd = [*managed_command(["flutter"], tree / folder), "gen-l10n"]
        if problem := _generate("flutter gen-l10n", cmd, tree, tree / folder, timeout):
            return problem
    for home, outputs in stale.items():
        cmd = _build_runner(tree, home, outputs)
        if isinstance(cmd, str):
            return cmd
        if problem := _generate("build_runner", cmd, tree, tree / home, timeout):
            return problem
    for rel in parts:
        copy(rel)
    return None


def copy_package_config(root: Path, root_pkg: Path, copy: Copy) -> None:
    root_resolved = root.resolve()
    current = root_pkg.resolve()
    while True:
        if (current / ".dart_tool/package_config.json").is_file():
            for name in PACKAGE_FILES:
                path = current / ".dart_tool" / name
                copy(path.relative_to(root_resolved).as_posix())
            return
        if current == root_resolved or current == current.parent:
            return
        current = current.parent
