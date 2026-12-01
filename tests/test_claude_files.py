"""Which CLAUDE files setup takes for rules of the project: every tracked one, and an untracked one unless its folder is ignored."""

from pathlib import Path

import agent_hooks
import pytest
from conftest import SOURCE, git

REFUSED = "Repository CLAUDE instructions prevent native AGENTS.md loading"
SHIPPED = ".cache/store/package/CLAUDE.md"


def package_file(repository: Path, ignore: str) -> Path:
    """A CLAUDE.md that a package ships in a cache folder, in a project with this `.gitignore`."""
    (repository / ".gitignore").write_text(ignore)
    shipped = repository / SHIPPED
    shipped.parent.mkdir(parents=True)
    shipped.write_text("Package guidance\n")
    return shipped


@pytest.mark.parametrize(
    ("owner", "ignore"),
    [
        (".gitignore", ".cache/\n"),
        (".gitignore", ".cache/*\n"),
        (".cache/.gitignore", "*\n"),
    ],
    ids=["the folder", "all that the folder holds", "the folder's own ignore file"],
)
def test_a_claude_file_in_an_ignored_folder_is_no_rule_of_the_project(
    repository: Path, owner: str, ignore: str
) -> None:
    shipped = package_file(repository, "")
    (repository / owner).write_text(ignore)
    agent_hooks.configure_instructions(repository, SOURCE, None, {})
    assert shipped.read_text() == "Package guidance\n"


@pytest.mark.parametrize(
    ("name", "ignore_files"),
    [
        ("docs/CLAUDE.md", {".gitignore": "docs/*\n!docs/CLAUDE.md\n"}),
        ("apps/web/CLAUDE.md", {"apps/web/.gitignore": "*\n!.gitignore\n!CLAUDE.md\n"}),
        (
            "apps/web/CLAUDE.md",
            {".gitignore": "*\n!.gitignore\n!apps/\n!apps/web/\n!apps/web/CLAUDE.md\n"},
        ),
        (
            "apps/web/CLAUDE.local.md",
            {".gitignore": "*\n!.gitignore\n!apps/\n!apps/web/\nCLAUDE.local.md\n"},
        ),
    ],
    ids=[
        "an exception to a wildcard",
        "an exception in the folder's own ignore file",
        "an allow list",
        "ignored by its own name in a folder that an allow list keeps",
    ],
)
def test_a_claude_file_that_an_ignore_rule_keeps_in_the_project_is_still_refused(
    repository: Path, name: str, ignore_files: dict[str, str]
) -> None:
    for written, text in {**ignore_files, name: "Project rules\n"}.items():
        (repository / written).parent.mkdir(parents=True, exist_ok=True)
        (repository / written).write_text(text)
    with pytest.raises(ValueError, match=REFUSED) as refused:
        agent_hooks.configure_instructions(repository, SOURCE, None, {})
    assert name in str(refused.value)


@pytest.mark.parametrize(
    ("ignore", "tracked"),
    [("", False), ("CLAUDE.md\n", False), (".cache/\n", True)],
    ids=["not ignored", "ignored by its own name", "tracked in an ignored folder"],
)
def test_a_claude_file_that_claude_loads_with_the_project_is_still_refused(
    repository: Path, ignore: str, tracked: bool
) -> None:
    shipped = package_file(repository, ignore)
    if tracked:
        git(repository, "add", "--force", str(shipped))
    with pytest.raises(ValueError, match=REFUSED) as refused:
        agent_hooks.configure_instructions(repository, SOURCE, None, {})
    assert SHIPPED in str(refused.value)
