"""A plan that names the `full` data state of a page needs a capture of the page with that data."""

from pathlib import Path

import local_ui_proof
import look
import pytest
from conftest import git
from test_local_ui_proof import (
    DESIGN,
    clear_ci,
    looked_at_clean_capture,
    write_clean_browser,
)
from test_look_prepare import fake_browser, fake_reviewer
from test_ui_quality import REAL_UX, WIDTHS, write_look

NATIVE = "Capture: Native browser test account.spec.ts passed"


def full_ux(words: str) -> str:
    return REAL_UX.replace(NATIVE, f"Capture: {words}; {NATIVE[9:]}")


def branch(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, words: str) -> Path:
    """A branch whose plan has these words on its Capture line, with a clean look at a clean capture of the normal data."""
    clear_ci(monkeypatch)
    root, _, _ = looked_at_clean_capture(tmp_path, design=DESIGN, ux=full_ux(words))
    return root


def refusal(root: Path) -> str | None:
    return local_ui_proof.local_ui_proof_problem(root, "origin/main")


@pytest.mark.parametrize(
    "words",
    [
        "full: /account, 400 rows",
        "`full`: `/account`",
        "the empty page and full: /account",
    ],
)
def test_the_full_state_that_a_plan_names_needs_its_own_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, words: str
) -> None:
    root = branch(tmp_path, monkeypatch, words)
    head = git(root, "rev-parse", "HEAD").strip()
    problem = refusal(root)
    assert problem is not None and problem.startswith("2 items are missing")
    assert "1. The full data state of /account (PLAN.md)" in problem
    assert "under one name, `account-full`" in problem
    assert (
        "browser capture <base url>/account --session <name> --name account-full"
        in problem
    )

    write_clean_browser(root, name="account-full", widths=WIDTHS[1:])
    problem = refusal(root)
    assert problem is not None
    assert "account-full has no measured record at 390 px" in problem

    write_clean_browser(root, name="account-full", route="/other")
    problem = refusal(root)
    assert problem is not None and "is of the page /other" in problem

    full = write_clean_browser(root, name="account-full")
    problem = refusal(root)
    assert problem is not None and "Look review" in problem
    write_look(root, head, full, design_doc=look.design_hash(root))
    problem = refusal(root)
    assert problem is None


def test_the_full_state_with_the_pictures_of_the_normal_data_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = branch(tmp_path, monkeypatch, "full: /account")
    write_clean_browser(root, name="account-full")
    folder = root / ".hard-eng/browser"
    for width in WIDTHS:
        for end in ("png", "json"):
            normal = (folder / f"after-{width}.{end}").read_bytes()
            (folder / f"account-full-{width}.{end}").write_bytes(
                normal.replace(b"after-", b"account-full-") if end == "json" else normal
            )
    problem = refusal(root)
    assert problem is not None
    assert "show the same pictures as `after`" in problem

    for path in folder.glob("after-*"):
        path.unlink()
    problem = refusal(root)
    assert problem is not None and "Route group /account" in problem
    assert "only the full data state has a clean capture" in problem


def test_a_full_state_of_a_route_that_the_surface_does_not_name_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = branch(tmp_path, monkeypatch, "full: /account and /orders")
    problem = refusal(root)
    assert problem is not None
    assert "names the full data state of /orders" in problem
    assert "the Surface line does not name that route" in problem


def test_look_prepare_does_not_take_the_full_state_with_the_normal_data(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = branch(tmp_path, monkeypatch, "full: /account")
    fake_reviewer(tmp_path, monkeypatch, 3)
    opened = fake_browser(tmp_path, monkeypatch)
    command = ["prepare", "--url", "http://127.0.0.1:9/", "--host", "claude"]
    assert look.look_main(root, command) == 1
    shown = capsys.readouterr().out
    assert "which only you can load" in shown
    assert (
        "browser capture http://127.0.0.1:9/account --session <name> --name account-full`"
        in shown
    )
    assert opened == []


@pytest.mark.parametrize(
    "words",
    [
        "the full: 400 rows",
        "the list in full, /account with 400 rows",
        "a seed that fills more than one screen (a full data state)",
        "successful: /orders",
    ],
)
def test_prose_with_the_word_full_names_no_state(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, words: str
) -> None:
    assert refusal(branch(tmp_path, monkeypatch, words)) is None
