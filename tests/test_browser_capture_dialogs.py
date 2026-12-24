"""A capture whose click steps opened a dialog at the first width keeps no picture when a later width shows neither that dialog nor its text."""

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
WIDE = "if (innerWidth > 1000)"
AWAY = "box.style.cssText = 'position:fixed;top:0;left:100%;width:300px';"
FADE = "box.style.transition = 'opacity 2.5s'; box.offsetWidth; box.style.opacity = 0;"
BOX = FORMS["role-dialog"]
IN_PLACE = "<section id=place hidden>Order <b>details</b></section>"
SHEET = (
    "<div id=box role=dialog hidden><p>Order details</p>"
    "<button>Close</button><a href='#help'>Help</a></div>"
)
ONE_LINK = (
    "<div id=box role=dialog hidden><button>Delete</button>"
    "<a href='#c'>Cancel</a></div><p>Cancelled orders</p>"
)
BANNER = (
    "<style>@media (width > 1000px) { #app { display: none } }</style>"
    "<div id=app role=dialog><p>Get our app</p><button>Open</button></div>"
)
TWO_TEXTS = (
    "<style>@media (width > 1000px) { #small { display: none } }"
    "@media (width < 1000px) { #large { display: none } }</style>"
)
ONE_BANNER = (
    f"{TWO_TEXTS}<div role=dialog><p id=small>Get our app</p>"
    "<p id=large>We use cookies</p></div>"
)
TWO_BANNERS = (
    f"{TWO_TEXTS}<div id=small role=dialog>Get our app</div>"
    "<div id=large role=dialog>We use cookies</div>"
)
ORDER = (
    "<ul><li>Order 12</li></ul><div id=box role=dialog hidden>"
    "<h2>Delete order 12?</h2><p>Order 12</p><button>Delete</button></div>"
)
ADDRESS = (
    "<p>Username</p><div id=box role=dialog hidden aria-labelledby=title>"
    "<p id=title>Edit address</p><p>Name</p><button>Save</button></div>"
)
MAIL = "Write to help@example.com"
CALL = "Call +44 20 7946 0958"
WIDE_BANNER = (
    "<style>@media (width < 1000px) {{ #app {{ display: none }} }}</style>"
    "<div id=app role=dialog><p>{}</p></div>"
)
LINKS = "<a href='#home'>Home</a><br><a href='#help'>Help</a>"
LOST_PAGES = {
    **{name: (box, f"{OPEN} {WIDE} {{ {SHUT} }}") for name, box in FORMS.items()},
    "moved-off-screen": (BOX, f"{OPEN} {WIDE} {{ {AWAY} }}"),
    "swapped-for-a-drawer-off-screen": (
        f"{SHEET}<aside style='position:fixed;top:0;left:100%'>Order details</aside>",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "fades-out-at-the-later-width": (BOX, f"{OPEN} {WIDE} {{ {FADE} }}"),
    "opened-below-the-first-screen": (
        f"<div style='height:2000px'></div>{BOX}",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "links-of-a-drawer-that-are-nowhere": (
        "<div id=box role=dialog hidden><a href='#help'>Help</a></div><p>Close</p>",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "one-link-beside-a-button": (
        ONE_LINK,
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "beside-a-phone-banner": (f"{BANNER}{BOX}", f"{OPEN} {WIDE} {{ {SHUT} }}"),
    "beside-a-banner-with-another-text-when-wide": (
        f"{ONE_BANNER}{BOX}",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "beside-another-banner-when-wide": (
        f"{TWO_BANNERS}{BOX}",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "beside-a-wide-banner-with-an-email": (
        f"{WIDE_BANNER.format(MAIL)}{BOX}",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "beside-a-wide-banner-with-a-phone-number": (
        f"{WIDE_BANNER.format(CALL)}{BOX}",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "links-of-a-titled-drawer-that-are-nowhere": (
        f"<div id=box role=dialog hidden><h2>Menu</h2>{LINKS}</div>",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "a-title-over-a-text-of-the-page": (ORDER, f"{OPEN} {WIDE} {{ {SHUT} }}"),
    "a-title-over-a-part-of-a-word-of-the-page": (
        ADDRESS,
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "a-title-and-a-button": (
        "<div id=box role=dialog hidden><h2>Delete it?</h2><button>Yes</button></div>",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "no-line-of-its-own": (
        "<div id=box role=dialog hidden><button>Close</button></div><p>Close</p>",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
}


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


@pytest.mark.parametrize(("box", "on_click"), LOST_PAGES.values(), ids=LOST_PAGES)
def test_a_dialog_that_is_lost_at_a_later_width_fails_the_capture(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    box: str,
    on_click: str,
) -> None:
    box_page(tmp_path, box, on_click)
    assert capture(browser, tmp_path, f"{site}/box.html", [["click", "#show"]]) == 1
    error = capsys.readouterr().err
    assert (
        "a dialog that was open at width 390 is not open at width 1280 after the same "
        "steps, so no image of this page was kept"
    ) in error
    assert kept(tmp_path) == []


def test_a_refused_page_keeps_no_image_of_an_earlier_capture(
    tmp_path: Path, site: str, browser: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    earlier = browser.output_folder(tmp_path) / "box-1280.png"
    earlier.write_bytes(b"earlier")
    earlier.with_suffix(".json").write_text("{}")
    box_page(tmp_path, BOX, f"if (innerWidth < 700) {{ {OPEN} }}")
    assert capture(browser, tmp_path, f"{site}/box.html", [["click", "#show"]]) == 1
    assert "is not open at width 768" in capsys.readouterr().err
    assert kept(tmp_path) == [] and not earlier.with_suffix(".json").exists()


LINKS_SHEET = (
    f"<div id=box role=dialog hidden><button>Close</button>{LINKS}</div>"
    f"<nav id=place hidden>{LINKS}</nav>"
)
TITLED = (
    "<div id=box role=dialog hidden aria-labelledby=title><h2>Filters</h2>"
    "<p id=title>Choose</p><p>Price range</p></div>"
    "<section id=place hidden>Price range</section>"
)
NAMES_ITSELF = TITLED.replace("=title", "=box").replace("<p id=box>Choose</p>", "")
NAMES_A_PARENT = f"<div id=wrap>{NAMES_ITSELF.replace('=box><h2', '=wrap><h2')}</div>"
TITLED_LINKS = LINKS_SHEET.replace("<button>Close</button>", "<h2>Menu</h2>")
HEADING_LINKS = (
    "<div id=box role=dialog hidden><h2><a href='#home'>Home</a></h2>"
    f"<h2><a href='#help'>Help</a></h2></div><nav id=place hidden>{LINKS}</nav>"
)
CHANGES_BESIDE_A_BANNER = (
    "<div role=dialog><h2>Our app</h2><p>Get it</p></div><p id=extra hidden>Get it</p>"
    f"{BOX}"
)
FINE = {
    "a-phone-banner-open-before-the-steps": (f"{BANNER}{BOX}", OPEN),
    "a-phone-banner-and-no-dialog-of-the-steps": (BANNER, ""),
    "a-phone-banner-with-an-email": (BANNER.replace("Get our app", MAIL), ""),
    "a-phone-banner-with-a-phone-number": (BANNER.replace("Get our app", CALL), ""),
    "a-phone-banner-whose-text-the-step-changes": (
        BANNER,
        "app.firstElementChild.textContent = 'Opened once'",
    ),
    "a-phone-banner-on-the-page-that-the-step-loads": (
        BANNER,
        "location.search = 'next'",
    ),
    "a-title-that-is-not-in-place": (
        TITLED,
        f"{WIDE} {{ place.hidden = false }} else {{ {OPEN} }}",
    ),
    "a-dialog-that-names-itself-as-its-title": (
        NAMES_ITSELF,
        f"{WIDE} {{ place.hidden = false }} else {{ {OPEN} }}",
    ),
    "a-dialog-that-names-a-parent-as-its-title": (
        NAMES_A_PARENT,
        f"{WIDE} {{ place.hidden = false }} else {{ {OPEN} }}",
    ),
    "a-banner-whose-text-the-step-adds-to-the-page": (
        CHANGES_BESIDE_A_BANNER,
        f"extra.hidden = false; {OPEN}",
    ),
    "another-banner-when-wide-and-an-open-dialog": (f"{TWO_BANNERS}{BOX}", OPEN),
    "open-at-each-width": (BOX, OPEN),
    "closed-again-at-each-width": (BOX, OPEN + SHUT),
    "only-hidden-at-the-first-width": (
        BOX.replace("hidden", "style=visibility:hidden"),
        f"{WIDE} box.remove();",
    ),
    "opens-only-at-a-later-width": (BOX, f"{WIDE} {{ {OPEN} }}"),
    "no-dialog": ("<p id=box>Details</p>", ""),
    "in-place": (
        SHEET + IN_PLACE,
        f"{WIDE} {{ place.hidden = false }} else {{ {OPEN} }}",
    ),
    "links-of-a-drawer-in-place": (
        LINKS_SHEET,
        f"{WIDE} {{ place.hidden = false }} else {{ {OPEN} }}",
    ),
    "links-of-a-titled-drawer-in-place": (
        TITLED_LINKS,
        f"{WIDE} {{ place.hidden = false }} else {{ {OPEN} }}",
    ),
    "links-of-a-titled-drawer-that-the-phone-page-shows-too": (
        f"{TITLED_LINKS}<footer>{LINKS}</footer>",
        f"{WIDE} {{ place.hidden = false }} else {{ {OPEN} }}",
    ),
    "links-in-the-headings-of-a-drawer-in-place": (
        HEADING_LINKS,
        f"{WIDE} {{ place.hidden = false }} else {{ {OPEN} }}",
    ),
    "in-place-further-down-a-part-that-scrolls": (
        SHEET
        + "<main style='height:300px;overflow:auto'>"
        + f"<div style='height:2000px'></div>{IN_PLACE}</main>",
        f"{WIDE} {{ place.hidden = false }} else {{ {OPEN} }}",
    ),
    "fades-out-at-the-first-width": (
        BOX,
        f"{OPEN} if (innerWidth < 700) {{ {FADE} }} else {{ {SHUT} }}",
    ),
    "closed-by-the-taps-of-the-fold-probe": (
        BOX + "<style>@media (width > 1000px) { #more { display: flex } }</style>"
        "<div id=more hidden><h2>More</h2><button aria-expanded=false>+</button></div><p>Text</p>",
        f"{OPEN} document.onclick = (at) => {{ box.hidden = at.target !== show }};",
    ),
    "hidden-from-readers-at-the-first-width": (
        f"<div aria-hidden=true>{BOX}</div>",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
    "inert-at-the-first-width": (
        f"<div inert>{BOX}</div>",
        f"{OPEN} {WIDE} {{ {SHUT} }}",
    ),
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
        ([["click", "#show"]], "", 2),
        ([["click", "#show"]], OPEN, 6),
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
