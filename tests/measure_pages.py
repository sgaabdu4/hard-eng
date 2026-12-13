"""Open a small page in the real browser, run `browser measure` on it and give back the record."""

import json
from collections.abc import Sequence
from pathlib import Path
from types import ModuleType
from typing import cast

from test_browser import plain_step, session

SCALE = (
    "---\nspacing:\n  xs: 4px\n  sm: 8px\n  md: 12px\n  lg: 16px\n  xl: 24px\n"
    "rounded:\n  sm: 4px\n  md: 8px\n  lg: 12px\n  full: 9999px\n---\n# Design\n"
)
BASE = "body{margin:0;font:16px/1.5 system-ui,sans-serif;color:#1d1d1f;background:#fff}main{padding:24px}"


def measure_html(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    css: str = "",
    *,
    width: int = 1280,
    design: str | None = SCALE,
    name: str = "t",
    steps: Sequence[Sequence[str]] = (),
) -> dict[str, object]:
    page = f"<!doctype html><html lang=en><title>T</title><style>{BASE}{css}</style><body><main>{body}</main></body>"
    return measure_page_text(
        tmp_path,
        site,
        browser,
        page,
        width=width,
        design=design,
        name=name,
        steps=steps,
    )


def measure_page_text(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    page: str,
    *,
    width: int = 1280,
    design: str | None = SCALE,
    name: str = "t",
    at: str = "",
    steps: Sequence[Sequence[str]] = (),
) -> dict[str, object]:
    (tmp_path / "pages" / f"{name}.html").write_text(page)
    if design is not None:
        (tmp_path / "DESIGN.md").write_text(design)
    tab = session()
    plain_step(tmp_path, tab, "set", "viewport", str(width), "900")
    plain_step(tmp_path, tab, "open", f"{site}{at or f'/{name}.html'}")
    try:
        for step in steps:
            plain_step(tmp_path, tab, *step)
        assert (
            browser.browser_command(
                tmp_path, ["measure", "--session", tab, "--name", name]
            )
            == 0
        )
    finally:
        plain_step(tmp_path, tab, "close")
    record: dict[str, object] = json.loads(
        (tmp_path / f".hard-eng/browser/{name}-{width}.json").read_text()
    )
    return record


def found(record: dict[str, object], rule: str) -> list[dict[str, object]]:
    items = cast(list[dict[str, object]], record["findings"])
    return [item for item in items if item["rule"] == rule]


REPRO_SCALE = (
    "---\nspacing:\n  s0: 0px\n  s1: 4px\n  s2: 8px\n  s3: 12px\n  s4: 16px\n  s6: 24px\n"
    "  s8: 32px\n  s12: 48px\n  s16: 64px\nrounded:\n  sm: 8px\n  md: 12px\n  lg: 16px\n---\n# Design\n"
)


def repro_page(body: str, css: str = "") -> str:
    """A whole page as the real-project repros were served: a serif body and no default text margins."""
    return (
        '<!doctype html><html lang="en"><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width,initial-scale=1"><title>Repro</title>'
        f"<style>body{{margin:0;font:16px/1.5 Georgia,serif;color:#111;background:#fff}}p,h1,h2{{margin:0}}{css}</style>"
        f"</head><body>{body}</body></html>"
    )


def near(record: dict[str, object]) -> list[list[int]]:
    return [cast(list[int], item["edges"]) for item in found(record, "near-edge")]


def repro_near(
    tmp_path: Path, site: str, browser: ModuleType, body: str, width: int = 390
) -> list[list[int]]:
    page = repro_page(body)
    return near(
        measure_page_text(
            tmp_path, site, browser, page, width=width, design=REPRO_SCALE
        )
    )
