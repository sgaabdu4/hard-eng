"""A change that draws the same pixels as its base is not failed on the findings that its base already had, and the records of a tree that a history rewrite kept carry to the new commit."""

from pathlib import Path

import pytest
import ui_unchanged
from conftest import git
from test_capture_freshness import change, ui_repo, write_capture
from test_look_fail_fast import EXTRA_AXE, NEW_FINDINGS, OLD_AXE, SWAPPED_AXE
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
    assert ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base) is None


@pytest.mark.parametrize("new", NEW_FINDINGS)
def test_an_unchanged_pair_whose_after_has_a_finding_that_its_before_did_not_record_is_refused(
    tmp_path: Path, new: dict[str, object]
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", TOO_SMALL, image=same)
    change(root, {"src/App.tsx": "export const App = () => <p>Same</p>;\n"})
    write_capture(root, "after", [*TOO_SMALL, new], image=same)
    head = git(root, "rev-parse", "HEAD")
    problem = ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base)
    assert problem is not None and "did not record" in problem


def axe_pair(tmp_path: Path, after: list[dict[str, object]]) -> str | None:
    """The problem of an unchanged pair whose Before records the old axe finding and whose After records these."""
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", [OLD_AXE], image=same)
    change(root, {"src/App.tsx": "export const App = () => <p>Same</p>;\n"})
    write_capture(root, "after", after, image=same)
    head = git(root, "rev-parse", "HEAD")
    return ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base)


def test_an_unchanged_pair_keeps_an_axe_finding_old_after_a_class_swap(
    tmp_path: Path,
) -> None:
    assert axe_pair(tmp_path, [SWAPPED_AXE]) is None


@pytest.mark.parametrize("found", EXTRA_AXE)
def test_an_unchanged_pair_refuses_a_second_element_with_the_same_axe_check(
    tmp_path: Path, found: list[dict[str, object]]
) -> None:
    problem = axe_pair(tmp_path, found)
    assert problem is not None and "did not record" in problem


def test_an_unchanged_pair_whose_before_is_not_a_clean_capture_is_refused(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", TOO_SMALL, image=same, dirty=True)
    change(root, {"src/App.tsx": "export const App = () => <p>Same</p>;\n"})
    write_capture(root, "after", TOO_SMALL, image=same)
    head = git(root, "rev-parse", "HEAD")
    problem = ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base)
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
    problem = ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base)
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


def draw(
    root: Path, name: str, spacing: tuple[int, int], found: list[dict[str, object]]
) -> list[str]:
    """Give the captured page `name` these part lengths and findings; the digests of its records."""
    import json

    from test_ui_drift import two_parts

    paths = sorted((root / ".hard-eng/browser").glob(f"{name}-*.json"))
    saved = [
        json.loads(path.read_text())
        | {"measured": {"parts": two_parts(*spacing, "/account")}, "findings": found}
        for path in paths
    ]
    for path, data in zip(paths, saved, strict=True):
        path.write_text(json.dumps(data))
    return [str(data["sha256"]) for data in saved]


def test_old_pages_leave_the_drift_check_to_the_pages_that_the_change_drew(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_records
    from test_local_ui_proof import clear_ci, web_change_repo, write_clean_browser

    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy.\n")
    digests: dict[str, list[str]] = {}
    clean: list[dict[str, object]] = []
    for name, spacing, found in (
        ("a", (20, 20), TOO_SMALL),
        ("b", (12, 4), clean),
        ("c", (16, 12), clean),
    ):
        write_clean_browser(root, name=name, route="/account")
        digests[name] = draw(root, name, spacing, found)
    head = git(root, "rev-parse", "HEAD").strip()
    every = [digest for found in digests.values() for digest in found]
    old = set(digests["a"])
    verdict, text = look_records.measure_verdict(root, head, every, old, old)
    assert verdict == "Fail"
    assert "b-" in text and "c-" in text and "a-" not in text


def test_a_rebase_onto_a_base_with_only_neutral_changes_keeps_both_captures(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    old_base = git(root, "rev-parse", "HEAD")
    write_capture(root, "before", image=lambda width: f"same-{width}".encode())
    topic = change(root, {"tests/test_app.py": "def test_c() -> None: ...\n"})
    write_capture(root, "after", image=lambda width: f"same-{width}".encode())
    git(root, "switch", "-q", "-c", "rebased", old_base)
    base = change(root, {"PLAN.md": "# moved base\n"})
    git(root, "cherry-pick", topic)
    head = git(root, "rev-parse", "HEAD")
    assert head != topic
    assert ui_unchanged.unchanged_problem(root, UNCHANGED_UX, head, base) is None
