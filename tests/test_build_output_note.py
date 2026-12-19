"""A failed build gate names an old build output folder that was in its package before the run (#1537)."""

from pathlib import Path

import pytest
import worktree_cleanup


@pytest.mark.parametrize(
    ("folder", "manifest", "regenerable"),
    [
        ("node_modules", "package.json", True),
        (".dart_tool", "pubspec.yaml", True),
        ("build", "pubspec.yaml", True),
        ("build", "build.gradle", True),
        ("build", "build.gradle.kts", True),
        (".gradle", "build.gradle", True),
        (".gradle", "build.gradle.kts", True),
        ("target", "Cargo.toml", True),
        ("Pods", "Podfile", True),
        ("vendor", "composer.json", True),
        ("web/.next", "web/package.json", True),
        (".next", "package.json", True),
        (".next", None, False),
        ("dist", "package.json", False),
        ("out", "package.json", False),
    ],
)
def test_ship_cleanup_still_judges_the_same_folders(
    tmp_path: Path, folder: str, manifest: str | None, regenerable: bool
) -> None:
    (tmp_path / folder).mkdir(parents=True)
    if manifest:
        (tmp_path / manifest).write_text("{}\n")
    assert worktree_cleanup.regenerable(tmp_path, f"{folder}/", []) is regenerable
