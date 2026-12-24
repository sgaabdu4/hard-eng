"""With `browser.build_meta` set, a page that shows another build than the checkout's commit gives no image."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from conftest import commit, git, init
from test_browser import plain_step, session

SETTING: dict[str, object] = {"browser": {"build_meta": "app-build"}}
PAGE = "<!doctype html><html lang=en><title>Page</title>{}<body><h1>Notes</h1><p>Hello</p></body>"


def checkout(tmp_path: Path, settings: dict[str, object]) -> tuple[Path, str]:
    root = tmp_path / "work"
    init(root)
    (root / ".gitignore").write_text(".hard-eng/\n")
    (root / "hard-eng.gates.json").write_text(json.dumps({"version": 1, **settings}))
    commit(root, "base")
    return root, git(root, "rev-parse", "HEAD")


def page(tmp_path: Path, build: str | None) -> Path:
    path = tmp_path / "pages/app.html"
    path.parent.mkdir(exist_ok=True)
    meta = "" if build is None else f'<meta name="app-build" content="{build}">'
    path.write_text(PAGE.format(meta))
    return path


def captured(browser: ModuleType, root: Path, *target: str) -> list[str]:
    browser.browser_command(
        root, ["capture", *target, "--session", session(), "--name", "app"]
    )
    return sorted(path.name for path in (root / ".hard-eng/browser").glob("app-*"))


@pytest.mark.parametrize(
    "build",
    ["0" * 40, "{commit}-dirty", "{short}", None],
    ids=["another commit", "no commit id", "too short", "no tag"],
)
def test_a_page_of_another_build_gives_no_capture(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    build: str | None,
) -> None:
    root, head = checkout(tmp_path, SETTING)
    page(tmp_path, build and build.format(commit=head, short=head[:6]))
    assert captured(browser, root, f"{site}/app.html") == []
    error = capsys.readouterr().err
    assert "app-build" in error and head[:12] in error


def test_a_click_that_finds_no_control_on_another_build_keeps_no_absent_record(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    root, _ = checkout(tmp_path, SETTING)
    page(tmp_path, "0" * 40)
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps(
            [{"name": "app", "url": f"{site}/app.html", "steps": [["click", "#gone"]]}]
        )
    )
    browser.browser_command(
        root, ["capture", "--states", str(states), "--session", session()]
    )
    assert not list((root / ".hard-eng/browser").glob("app-*"))


@pytest.mark.parametrize(
    ("settings", "build"),
    [(SETTING, "{commit}"), (SETTING, "{short}"), ({}, "0" * 40), ({}, None)],
    ids=["commit", "short commit", "unset, another commit", "unset, no tag"],
)
def test_a_page_of_this_build_is_captured(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    settings: dict[str, object],
    build: str | None,
) -> None:
    root, head = checkout(tmp_path, settings)
    page(tmp_path, build and build.format(commit=head, short=head[:7].upper()))
    assert "app-390.json" in captured(browser, root, f"{site}/app.html")


@pytest.mark.parametrize("served", [False, True], ids=["file", "http"])
def test_only_a_file_page_may_show_no_build(
    tmp_path: Path, site: str, browser: ModuleType, served: bool
) -> None:
    root, _ = checkout(tmp_path, SETTING)
    mock = page(tmp_path, None)
    url = f"{site}/app.html" if served else mock.as_uri()
    # `measure` holds no data requests, so a slow machine cannot lose the hold of a file page.
    name = session()
    plain_step(root, name, "open", url)
    browser.browser_command(root, ["measure", "--session", name, "--name", "app"])
    records = list((root / ".hard-eng/browser").glob("app-*.json"))
    assert bool(records) is not served
