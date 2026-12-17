"""What the pre-fix tree of a Dart regression test needs from the checkout: package files and generated code (#1474)."""

import subprocess
from collections.abc import Callable
from pathlib import Path, PurePosixPath

from regression_commands import git_env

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


def prepare_generated(root: Path, tree: Path, pkg: str, copy: Copy) -> str | None:
    """Copy each ignored generated Dart file of `pkg` whose source matches the tree's; return why the tree cannot be made."""
    from ship_actions import LocalizationOutput, _same_bytes, localization_output

    mains: dict[Path, LocalizationOutput] = {}
    l10n: dict[PurePosixPath, bool] = {}
    parts: list[str] = []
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
        if path.name.count(".") > 1 and _same_bytes(root / source, tree / source):
            parts.append(rel)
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
