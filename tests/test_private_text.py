"""An added line that holds a private path or ID is refused in documents, commit messages and plans (#1618, #1399)."""

from pathlib import Path

import pytest
from comments import validate_suppressions
from conftest import commit
from test_comments import switch_root

HOME = "/home/" + "sample/brief.md"
HOME_WORDS = "holds a home-folder path; write the path relative to the project, or as `~/…`"


def plan_refusal(root: Path, name: str, text: str, base: str = "HEAD") -> list[str]:
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    with pytest.raises(ValueError) as error:
        validate_suppressions(root, base)
    return str(error.value).splitlines()


@pytest.mark.parametrize("name", ["README.md", "docs/a.markdown", "docs/page.MDX"])
def test_a_home_path_in_a_markdown_document_is_refused(
    tmp_path: Path, name: str
) -> None:
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    text = f"Title\nBrief: {HOME}\n"
    assert plan_refusal(root, name, text) == [f"{name}:2 {HOME_WORDS}"]
