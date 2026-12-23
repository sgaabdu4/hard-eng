"""The `N/A — unchanged:` pair of a native project: two tracked pictures with equal bytes, the Before at the base and the After from the head (#1468)."""

from pathlib import Path

import local_ui_proof
import pytest
import ui_proof
from conftest import commit, git
from test_local_ui_proof import clear_ci, flutter_app_root
from test_ui_quality import GUIDELINE_TEST, NO_UX

BEFORE = "app/test/goldens/card.png"
AFTER = "shots/card-after.png"
PAIR = f"N/A — unchanged: ![Before]({BEFORE}) ![After]({AFTER}) — the card at rest"
CARD = "app/lib/ui/card.dart"
PIXELS = b"\x89PNG\r\n\x1a\ncard"


def write(root: Path, name: str, data: bytes | str) -> None:
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data.encode() if isinstance(data, str) else data)


def native_repo(tmp_path: Path, extra: dict[str, str] | None = None) -> Path:
    """A Flutter repository on a task branch whose base holds a golden picture, with the pair in its plan and one screen edit."""
    root = flutter_app_root(tmp_path)
    write(root, "app/test/card_test.dart", GUIDELINE_TEST)
    write(root, BEFORE, PIXELS)
    for name, text in (extra or {}).items():
        write(root, name, text)
    commit(root, "base")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "main"))
    write(root, "PLAN.md", (root / "PLAN.md").read_text().replace(NO_UX, PAIR))
    write(root, CARD, "Widget card() => Text('Old', key: null);\n")
    commit(root, "a screen edit")
    return root


def rendered(root: Path, name: str = AFTER, data: bytes = PIXELS) -> None:
    write(root, name, data)
    commit(root, "render the card")


def local(root: Path) -> str | None:
    return local_ui_proof.local_ui_proof_problem(root, "origin/main")


def shipped(root: Path) -> str | None:
    head = git(root, "rev-parse", "HEAD")
    names = git(root, "diff", "--name-only", "origin/main", head).splitlines()
    return ui_proof.ship_problem(
        root,
        head,
        PAIR,
        [{"filename": name, "status": "modified"} for name in names],
        ["app/**"],
        f"## ux_reference\n{PAIR}\n",
        [],
        "main",
    )


def test_a_native_pair_of_tracked_pictures_proves_an_unchanged_screen(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    assert local(root) is None
    assert shipped(root) is None


def test_a_stale_or_different_picture_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)

    problem = local(root) or ""
    assert f"After picture {AFTER}" in problem and "tracked" in problem
    write(root, AFTER, PIXELS)
    assert f"After picture {AFTER}" in (local(root) or "")

    rendered(root, data=PIXELS + b"moved")
    assert "differs" in (local(root) or "")
    assert "differs" in (shipped(root) or "")
    rendered(root)
    assert local(root) is None

    write(root, CARD, "Widget card() => Text('New');\n")
    assert "uncommitted" in (local(root) or "")
    commit(root, "a later screen edit")
    for problem in (local(root) or "", shipped(root) or ""):
        assert f"{AFTER} was committed before" in problem and CARD in problem
    rendered(root, "shots/card-again.png")
    plan = (root / "PLAN.md").read_text().replace(AFTER, "shots/card-again.png")
    write(root, "PLAN.md", plan)
    commit(root, "link the new picture")
    assert local(root) is None

    write(root, "PLAN.md", plan.replace("shots/card-again.png", BEFORE))
    commit(root, "one golden as both pictures")
    assert f"{BEFORE} was not written on this branch" in (local(root) or "")


@pytest.mark.parametrize(
    "web", ["app/web/index.html", "site/package.json", "site/styles.css"]
)
def test_a_project_with_web_code_keeps_the_browser_route(
    tmp_path: Path, web: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path, {web: "{}\n"})
    rendered(root)
    for problem in (local(root) or "", shipped(root) or ""):
        assert "must name captures in .hard-eng/browser" in problem
