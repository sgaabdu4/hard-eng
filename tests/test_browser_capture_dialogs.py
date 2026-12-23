"""A capture whose click steps opened a dialog at the first width keeps no picture when that dialog is not open at a later width."""

import json
import subprocess
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import page, session

LOST = "is not open at width 1280"
FORMS = {
    "role-dialog": "<div id=box role=dialog hidden>Details</div>",
    "role-alertdialog": "<div id=box role=alertdialog hidden>Details</div>",
    "dialog-element": "<dialog id=box>Details</dialog>",
}
OPEN = "box.hidden = false; if (box.show) box.show();"
SHUT = "box.hidden = true; if (box.close) box.close();"


def capture(browser: ModuleType, root: Path, url: str, steps: list[list[str]]) -> int:
    states = root / "states.json"
    states.write_text(json.dumps([{"name": "box", "url": url, "steps": steps}]))
    return int(
        browser.browser_command(
            root, ["capture", "--states", str(states), "--session", session()]
        )
    )


def box_page(root: Path, box: str, on_click: str) -> None:
    page(
        root,
        "box.html",
        "<button id=show style='width:60px;height:44px;font-size:16px' "
        f'onclick="{on_click}">Show</button>{box}',
    )


def kept(root: Path) -> list[str]:
    return sorted(
        image.name for image in (root / ".hard-eng/browser").glob("box-*.png")
    )


@pytest.mark.parametrize("box", FORMS.values(), ids=FORMS)
def test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    box: str,
) -> None:
    box_page(tmp_path, box, f"{OPEN} if (innerWidth > 1000) {{ {SHUT} }}")
    assert capture(browser, tmp_path, f"{site}/box.html", [["click", "#show"]]) == 1
    error = capsys.readouterr().err
    assert (
        "a dialog that was open at width 390 is not open at width 1280 after the same "
        "steps, so no image of this page was kept"
    ) in error
    assert kept(tmp_path) == []


BOX = FORMS["role-dialog"]
FINE = {
    "open-at-each-width": (BOX, OPEN),
    "closed-again-at-each-width": (BOX, OPEN + SHUT),
    "only-hidden-at-the-first-width": (
        BOX.replace("hidden", "style=visibility:hidden"),
        "if (innerWidth > 1000) box.remove();",
    ),
    "opens-only-at-a-later-width": (BOX, f"if (innerWidth > 1000) {{ {OPEN} }}"),
    "no-dialog": ("<p id=box>Details</p>", ""),
}


@pytest.mark.parametrize(("box", "on_click"), FINE.values(), ids=FINE)
def test_a_page_with_no_lost_dialog_passes(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    box: str,
    on_click: str,
) -> None:
    box_page(tmp_path, box, on_click)
    capture(browser, tmp_path, f"{site}/box.html", [["click", "#show"]])
    assert LOST not in capsys.readouterr().err
    assert kept(tmp_path) == ["box-1280.png", "box-390.png", "box-768.png"]


@pytest.mark.parametrize(
    ("steps", "on_click", "added"),
    [
        ([], OPEN, 0),
        ([["wait", "30"]], OPEN, 0),
        ([["click", "#show"]], "", 1),
        ([["click", "#show"]], OPEN, 3),
    ],
    ids=["no-steps", "wait-only", "click-with-no-dialog", "click-with-a-dialog"],
)
def test_the_dialog_check_adds_only_the_calls_it_needs(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    steps: list[list[str]],
    on_click: str,
    added: int,
) -> None:
    calls: list[str] = []
    run = browser.run_tool

    def record(
        tool: str, folder: Path, name: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        calls.append(" ".join([*arguments, text or ""]))
        done: subprocess.CompletedProcess[str] = run(
            tool, folder, name, *arguments, text=text
        )
        return done

    monkeypatch.setattr(browser, "run_tool", record)
    box_page(tmp_path, BOX, on_click)
    capture(browser, tmp_path, f"{site}/box.html", steps)
    asked = [call for call in calls if "[role=alertdialog],dialog[open]" in call]
    assert len(asked) == added
    assert len(kept(tmp_path)) == 3
