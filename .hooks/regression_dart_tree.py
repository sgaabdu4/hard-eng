"""What the pre-fix tree of a Dart regression test needs from the checkout: package files and generated code (#1474)."""

from collections.abc import Callable
from pathlib import Path

type Copy = Callable[[str], None]

PACKAGE_FILES = ("package_config.json", "package_graph.json")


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
