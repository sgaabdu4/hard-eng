"""The full check keeps core docs true: no link to a missing file, no name of a file that the branch removed, no starter README."""

from pathlib import Path

import pytest
from conftest import commit, git, init
from whole_project import validate_whole_project

HEADER = "HE-LIVING-DOCS"


def project(tmp_path: Path, files: dict[str, str], name: str = "repo") -> Path:
    root = tmp_path / name
    tmp_path.mkdir(parents=True, exist_ok=True)
    init(root)
    for path, text in {"README.md": "fixture\n", **files}.items():
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text(text)
    commit(root, "baseline")
    return root


def refusal(root: Path) -> str:
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    return str(error.value)


def test_a_core_doc_that_links_a_missing_file_fails_check(tmp_path: Path) -> None:
    """HE-LIVING-DOCS: a core doc that links a file the project lacks fails, old links too."""
    files = {
        "README.md": (
            "# App\n\n[guide](docs/guide.md)\n[gone](docs/missing.md)\n"
            "![shot](docs/shot.png)\n[src](src/)\n[arch](docs/ARCHITECTURE.md)\n"
            "[web](https://example.test/x.md)\n[top](#top)\n[root](/docs/api)\n"
            "[named](docs/guide.md#part 'a title')\n\n"
            "```md\n[example](nowhere.md)\n```\n"
        ),
        "docs/guide.md": "[gone](../nope.md#part)\n",
        "docs/ARCHITECTURE.md": "[gone](./gone-too.md)\n[up](../README.md)\n",
        "src/app/main.py": "x = 1\n",
        "packages/web/README.md": "[gone](../../docs/missing-two.md)\n",
    }
    message = refusal(project(tmp_path, files))
    assert message.splitlines()[0].startswith(f"{HEADER}:")
    assert (
        "README.md:4 links docs/missing.md, which is no file of the project" in message
    )
    assert "README.md:5 links docs/shot.png, which is no file of the project" in message
    assert "docs/ARCHITECTURE.md:1 links docs/gone-too.md, which is no file" in message
    assert (
        "packages/web/README.md:1 links docs/missing-two.md, which is no file"
        in message
    )
    assert message.count(", which is no file") == 4
    assert "nope.md" not in message
    assert "nowhere.md" not in message


def test_a_link_into_an_ignored_folder_a_submodule_or_a_symlink_passes(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a link into a folder that Git ignores, a submodule or a symbolic link opens on a real checkout, so it passes."""
    library = tmp_path / "library"
    init(library)
    (library / "docs").mkdir()
    (library / "docs/guide.md").write_text("guide\n")
    commit(library, "library")
    links = (
        "[report](build/report.html)\n[notes](private/notes.md)\n"
        "[lib](vendor/lib/docs/guide.md)\n[shared](shared/guide.md)\n"
    )
    files = {
        ".gitignore": "build/\nprivate/\n",
        "README.md": links,
        "docs/guide.md": "guide\n",
    }
    root = project(tmp_path, files)
    (root / "shared").symlink_to("docs")
    git(
        root,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        str(library),
        "vendor/lib",
    )
    commit(root, "links")
    validate_whole_project(root)
    (root / "README.md").write_text(links + "[other](other/docs/x.md)\n")
    message = refusal(root)
    assert "README.md:5 links other/docs/x.md, which is no file" in message
    assert message.count(", which is no file") == 1
