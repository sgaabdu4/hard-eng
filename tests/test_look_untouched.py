"""A change that draws the same pixels as its base is not failed on the findings that its base already had, and the records of a tree that a history rewrite kept carry to the new commit."""

from pathlib import Path

import pytest
import ui_proof
from conftest import git
from test_capture_freshness import change, ui_repo, write_capture
from test_ui_quality import UNCHANGED_UX

TOO_SMALL: list[dict[str, object]] = [{"rule": "text-size", "at": "DD-48230"}]


def same(width: int) -> bytes:
    return f"same-{width}".encode()


def swapped(tmp_path: Path, found: list[dict[str, object]]) -> tuple[Path, str, str]:
    """A repository whose Before is captured at the base and whose After is captured after a UI file changed, both with these findings and equal bytes."""
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", found, image=same)
    change(root, {"src/App.tsx": "export const App = () => <p>Same</p>;\n"})
    write_capture(root, "after", found, image=same)
    return root, base, git(root, "rev-parse", "HEAD")


def test_an_unchanged_pair_with_the_old_findings_of_its_base_is_accepted(
    tmp_path: Path,
) -> None:
    root, base, head = swapped(tmp_path, TOO_SMALL)
    assert ui_proof.unchanged_problem(root, UNCHANGED_UX, head, base) is None


def test_an_unchanged_pair_whose_before_is_not_a_clean_capture_is_refused(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", TOO_SMALL, image=same, dirty=True)
    change(root, {"src/App.tsx": "export const App = () => <p>Same</p>;\n"})
    write_capture(root, "after", TOO_SMALL, image=same)
    head = git(root, "rev-parse", "HEAD")
    problem = ui_proof.unchanged_problem(root, UNCHANGED_UX, head, base)
    assert problem is not None and "uncommitted changes" in problem


def test_an_unchanged_pair_whose_bytes_differ_is_refused_whatever_its_findings(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", TOO_SMALL, image=same)
    change(root, {"src/App.tsx": "export const App = () => <p>Other</p>;\n"})
    write_capture(
        root, "after", TOO_SMALL, image=lambda width: f"other-{width}".encode()
    )
    head = git(root, "rev-parse", "HEAD")
    problem = ui_proof.unchanged_problem(root, UNCHANGED_UX, head, base)
    assert problem is not None and "differs" in problem



def test_ship_ready_accepts_the_unchanged_line_when_the_pair_has_old_findings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    from test_ui_quality import ready, unchanged_ship, write_pair

    fixture, base = unchanged_ship(tmp_path, monkeypatch)
    write_pair(fixture.root, base, fixture.head)
    for path in (fixture.root / ".hard-eng/browser").glob("*.json"):
        saved = json.loads(path.read_text())
        path.write_text(json.dumps({**saved, "findings": TOO_SMALL}))
    ready(fixture.root, fixture)
