"""The full check skips the changed-file comment check and the added-line switch-off scan, so its whole-project pass must refuse every case they refuse."""

import re
from collections.abc import Callable
from pathlib import Path

import comments
import pytest
from conftest import commit, init

FINDING = re.compile(r"([^\s;]+:\d+) (?:adds|holds) ([^;\n]+)")


FORMS = [
    ("a.py", "x = 1  # no" + "qa\n"),
    ("a.ts", "// @ts-" + "ignore\nconst a = 1;\n"),
    ("a.md", "see gitleaks" + ":allow here\n"),
    ("a.yml", "key: x  # gitleaks" + ":allow\n"),
    ("a.json", '{"k": "gitleaks' + ':allow"}\n'),
    ("a.txt", "no" + "semgrep here\n"),
    ("a.py", "# first\n# second\nx = 1\n"),
    ("a.sh", "echo\n# first\n# second\n"),
    ("sub/.gitleaksignore", "abc:config.yml:generic-api-key:1\n"),
    (".semgrepignore", "src/\n"),
]


def refused_files(check: Callable[[], None]) -> set[str]:
    try:
        check()
    except ValueError as refused:
        return {place.rsplit(":", 1)[0] for place, _ in FINDING.findall(str(refused))}
    return set()


@pytest.mark.parametrize("folder", ["", ".hooks/", ".agents/", ".claude/", "gen/"])
@pytest.mark.parametrize(("name", "text"), FORMS)
def test_both_checks_refuse_the_same_files_in_owned_exempt_and_generated_folders(
    tmp_path: Path, folder: str, name: str, text: str
) -> None:
    """The exempt folders, generated output and files that are not source files get the same answer from both checks."""
    root = tmp_path / "repo"
    init(root)
    (root / "README.md").write_text("fixture\n")
    (root / ".gitattributes").write_text(
        "".join(f"gen/{name} linguist-generated=true\n" for name, _ in FORMS)
    )
    commit(root, "baseline")
    (root / folder / name).parent.mkdir(parents=True, exist_ok=True)
    (root / folder / name).write_text(text)

    def changed() -> None:
        comments.validate_comments(root, "HEAD")
        comments.validate_suppressions(root, "HEAD")

    def full() -> None:
        comments.validate_rules(root, "HEAD", True, True)

    assert refused_files(changed) == refused_files(full)
