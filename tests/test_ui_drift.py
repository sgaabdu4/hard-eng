"""Drift between screens: one repeated part that two captured screens draw with different padding fails the proof, and a change to the shared library needs two captured routes."""

import json
import re
from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
import ui_drift
from measure_pages import measure_html, measure_page_text
from test_local_ui_proof import clear_ci, web_change_repo, write_clean_browser
from test_ui_quality import REAL_UX
from ui_proof import on_route

ROWS = (
    ".row{display:flex;align-items:center;gap:8px;border-bottom:1px solid #ddd;padding:{pad}px}"
    "ul{list-style:none;margin:0;padding:0}"
)
LIST = "<ul>{rows}</ul>"
ROW = "<li class=row><span>Name {n}</span><span>Role</span></li>"


def list_page(
    tmp_path: Path, site: str, browser: ModuleType, name: str, pad: int, region: str
) -> dict[str, object]:
    rows = "".join(ROW.format(n=n) for n in range(3))
    body = LIST.format(rows=rows)
    if region != "main":
        body = f"<nav>{body}</nav>"
    return measure_html(
        tmp_path, site, browser, body, ROWS.replace("{pad}", str(pad)), name=name
    )


def test_two_screens_with_different_row_padding_fail(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = list_page(tmp_path, site, browser, "one", 12, "main")
    second = list_page(tmp_path, site, browser, "two", 16, "main")
    [problem] = ui_drift.drift_problem([first, second])
    assert "one-1280.png" in problem
    assert "two-1280.png" in problem
    assert "padding" in problem


def test_a_nav_list_and_a_main_list_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = list_page(tmp_path, site, browser, "one", 12, "main")
    second = list_page(tmp_path, site, browser, "two", 16, "nav")
    assert ui_drift.drift_problem([first, second]) == []


def test_the_same_screen_twice_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = list_page(tmp_path, site, browser, "one", 12, "main")
    second = list_page(tmp_path, site, browser, "two", 12, "main")
    assert ui_drift.drift_problem([first, second]) == []


FIGURES = (
    ".figures{display:flex;border-top:1px solid #ddd}"
    ".figures>figure{margin:0;padding:16px 24px;border-left:1px solid #ddd}"
    ".figures>figure:first-child{border-left:0;padding-left:{first}px}"
    ".figures>figure+figure{padding-left:{rest}px}"
)
FIGURE = "<figure><strong>{n}</strong><figcaption>Sold</figcaption></figure>"


def figure_row(
    tmp_path: Path, site: str, browser: ModuleType, name: str, first: int, rest: int
) -> dict[str, object]:
    css = FIGURES.replace("{first}", str(first)).replace("{rest}", str(rest))
    body = f"<div class=figures>{''.join(FIGURE.format(n=n) for n in range(3))}</div>"
    return measure_html(tmp_path, site, browser, body, css, name=name)


def test_a_figure_row_whose_first_cell_has_no_left_padding_passes_on_two_screens(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = figure_row(tmp_path, site, browser, "one", 0, 24)
    second = figure_row(tmp_path, site, browser, "two", 0, 24)
    lefts = {
        cast(list[int], part["padding"])[3] for part in ui_drift.measured_parts(first)
    }
    assert lefts == {0, 24}
    assert ui_drift.drift_problem([first, second]) == []


def test_a_figure_row_with_every_cell_at_0_on_one_screen_and_24_on_the_other_fails(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = figure_row(tmp_path, site, browser, "one", 0, 0)
    second = figure_row(tmp_path, site, browser, "two", 24, 24)
    [problem] = ui_drift.drift_problem([first, second])
    assert "padding 0 against 24" in problem


def screen(
    name: str, parts: list[dict[str, object]], width: int = 1280
) -> dict[str, object]:
    return {
        "image": f"{name}-{width}.png",
        "width": width,
        "measured": {"parts": parts},
    }


def drift_records(
    first: tuple[int, ...], second: tuple[int, ...]
) -> list[dict[str, object]]:
    return [
        screen(name, [part(pad, "/") for pad in pads])
        for name, pads in (("one", first), ("two", second))
    ]


def test_a_part_with_padding_16_on_one_screen_and_24_on_the_other_fails() -> None:
    [problem] = ui_drift.drift_problem(drift_records((16,), (24,)))
    assert "one-1280.png and two-1280.png" in problem
    assert "padding 16 against 24" in problem


@pytest.mark.parametrize(
    ("first", "second"),
    [((0, 24), (24,)), ((0,), (0, 24))],
    ids=["first-cell-on-one-screen-only", "one-cell-against-three"],
)
def test_a_screen_whose_paddings_all_appear_on_the_other_screen_passes(
    first: tuple[int, ...], second: tuple[int, ...]
) -> None:
    assert ui_drift.drift_problem(drift_records(first, second)) == []


def test_paddings_that_each_screen_alone_holds_fail() -> None:
    [problem] = ui_drift.drift_problem(drift_records((16, 24), (0, 24)))
    assert "padding 16 against 24" in problem


SAME = "one-1280.png and two-1280.png draw the same part"
FIX = (
    "use one part on both screens, or give one of them a different region or structure"
)


def test_two_drifted_parts_at_one_width_give_two_lines() -> None:
    records = [
        screen("one", two_parts(8, 4, "/")),
        screen("two", two_parts(16, 12, "/")),
    ]
    assert ui_drift.drift_problem(records) == [
        f"{SAME} (Name) with padding 8 against 16 at 1280 px; {FIX}",
        f"{SAME} (Total) with gap 4 against 12 at 1280 px; {FIX}",
    ]


def test_a_part_whose_padding_and_gap_both_drift_gives_one_line_naming_both() -> None:
    records = [
        screen("one", [part(8, "/", gap=4)]),
        screen("two", [part(16, "/", gap=12)]),
    ]
    assert ui_drift.drift_problem(records) == [
        f"{SAME} (Name) with padding 8 against 16 and gap 4 against 12 at 1280 px; {FIX}"
    ]


def test_a_part_that_drifts_at_two_widths_gives_one_line_for_each_width() -> None:
    records = [
        screen(name, [part(pad, "/")], width)
        for width in (390, 1280)
        for name, pad in (("one", 8), ("two", 16))
    ]
    assert ui_drift.drift_problem(records) == [
        f"{SAME} (Name) with padding 8 against 16 at 1280 px; {FIX}",
        f"{SAME.replace('1280', '390')} (Name) with padding 8 against 16 at 390 px; {FIX}",
    ]


def test_three_screens_where_one_differs_give_one_line_for_the_part() -> None:
    records = drift_records((8,), (16,))
    records.append({**records[1], "image": "three-1280.png"})
    assert ui_drift.drift_problem(records) == [
        f"{SAME} (Name) with padding 8 against 16 at 1280 px; {FIX}"
    ]


BOXES = ".boxes{display:grid;grid-template-columns:repeat(4,60px);gap:8px}.boxes>*{display:block;height:24px;background:#eee;border:0;padding:{pad}px}"


def boxes_page(
    tmp_path: Path, site: str, browser: ModuleType, name: str, box: str, pad: int
) -> dict[str, object]:
    body = f"<div class=boxes>{box * 4}</div>"
    return measure_html(
        tmp_path, site, browser, body, BOXES.replace("{pad}", str(pad)), name=name
    )


def test_empty_repeated_boxes_with_different_padding_on_two_routes_pass(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    first = boxes_page(tmp_path, site, browser, "one", "<div></div>", 2)
    second = boxes_page(tmp_path, site, browser, "two", "<div></div>", 0)
    assert ui_drift.drift_problem([first, second]) == []


@pytest.mark.parametrize(
    "box",
    [
        "<div>7</div>",
        "<input aria-label=Day>",
        '<div><img alt="" width=12 height=12 src="data:image/svg+xml,%3Csvg xmlns=%22http://www.w3.org/2000/svg%22/%3E"></div>',
        "<div><svg width=12 height=12 aria-hidden=true><rect width=12 height=12 /></svg></div>",
    ],
    ids=["filled-cell", "input", "picture-cell", "icon-cell"],
)
def test_filled_cells_and_inputs_with_different_padding_on_two_routes_fail(
    tmp_path: Path, site: str, browser: ModuleType, box: str
) -> None:
    first = boxes_page(tmp_path, site, browser, "one", box, 2)
    second = boxes_page(tmp_path, site, browser, "two", box, 8)
    [problem] = ui_drift.drift_problem([first, second])
    assert "padding 2 against 8" in problem


def view_record(
    tmp_path: Path, site: str, browser: ModuleType, name: str, at: str
) -> dict[str, object]:
    page = "<!doctype html><html lang=en><title>Reports</title><body><main><p>Reports</p></main></body>"
    (tmp_path / "pages/reports.html").write_text(page)
    return measure_page_text(tmp_path, site, browser, page, name=name, at=at)


@pytest.mark.parametrize(
    "views",
    [("?view=a", "?view=b"), ("#/users", "#/orders")],
    ids=["query", "hash"],
)
def test_two_views_of_one_page_each_meet_the_library_rule(
    tmp_path: Path, site: str, browser: ModuleType, views: tuple[str, str]
) -> None:
    routes = [f"/reports.html{view}" for view in views]
    records = [
        view_record(tmp_path, site, browser, name, route)
        for name, route in zip(("one", "two"), routes, strict=True)
    ]
    assert ui_drift.library_problem("src/ui/Button.tsx", routes, records) is None


@pytest.mark.parametrize(
    ("captured", "missing"),
    [(("/", "/#/orders"), None), (("/#/orders",), "/"), (("/",), "/#/orders")],
    ids=["one-capture-each", "hash-capture-only", "home-capture-only"],
)
def test_a_home_route_and_a_hash_route_each_need_their_own_capture(
    captured: tuple[str, ...], missing: str | None
) -> None:
    records = [{"route": route} for route in captured]
    problem = ui_drift.library_problem("src/ui/Button.tsx", ["/", "/#/orders"], records)
    if missing is None:
        assert problem is None
    else:
        assert problem is not None
        assert f"no capture shows the route {missing};" in problem


def test_one_capture_of_a_page_with_no_query_meets_neither_query_route(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    record = view_record(tmp_path, site, browser, "one", "/reports.html")
    for view in ("a", "b"):
        assert not on_route(str(record["route"]), f"/reports.html?view={view}")
        problem = ui_drift.library_problem(
            "src/ui/Button.tsx",
            [f"/reports.html?view={view}", "/reports.html"],
            [record],
        )
        assert problem is not None
        assert f"no capture shows the route /reports.html?view={view}" in problem


def test_a_secret_query_or_hash_value_never_reaches_the_record(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    at = "/reports.html?view=a&token=k3pt0ut1#state=open&access_token=k3pt0ut2"
    record = view_record(tmp_path, site, browser, "one", at)
    assert record["route"] == "/reports.html?view=a#state=open"
    assert on_route(str(record["route"]), "/reports.html?view=a")
    stored = (tmp_path / ".hard-eng/browser/one-1280.json").read_text()
    assert "k3pt0ut" not in stored


def library_repo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, ux: str) -> Path:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, ux=ux, design="# Design\n\n## Overview\nNavy.\n")
    (root / "src/ui/Button.tsx").write_text(
        "export const Button = () => <button>Stop</button>;\n"
    )
    return root


def test_a_library_change_with_one_route_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from conftest import commit

    root = library_repo(tmp_path, monkeypatch, REAL_UX)
    commit(root, "library change")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    assert "src/ui/Button.tsx" in problem
    assert "2 or more routes" in problem


def test_a_screen_only_change_with_one_route_passes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof

    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy.\n")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is None or "2 or more routes" not in problem


def test_a_library_change_under_a_plan_with_no_surface_route_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from conftest import commit

    ux = REAL_UX.replace("/account, rendered", "the account page, rendered")
    root = library_repo(tmp_path, monkeypatch, ux)
    commit(root, "library change")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "2 or more routes" in problem


def test_a_small_library_change_with_no_plan_needs_no_surface_routes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from conftest import commit, git

    root = library_repo(tmp_path, monkeypatch, REAL_UX)
    git(root, "checkout", "HEAD~1", "--", "PLAN.md")
    commit(root, "library change with no plan")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and problem.startswith("Look review: no record")


def test_a_one_route_screen_change_beside_a_library_test_and_helper_passes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from conftest import commit

    clear_ci(monkeypatch)
    root = web_change_repo(
        tmp_path, design="# Design\n\n## Overview\nNavy.\n", commit_work=False
    )
    (root / "src/ui/Button.test.tsx").write_text("export const seen = 1;\n")
    (root / "src/ui/format.ts").write_text(
        "export const twice = (n: number) => n * 2;\n"
    )
    commit(root, "screen change with a library test and helper")
    write_clean_browser(root, route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and problem.startswith("Look review: no record")


LIBRARY_FILE: dict[str, object] = {
    "filename": "src/ui/Button.tsx",
    "patch": "+export const Button = () => <button>Stop</button>;",
}


def ship_library(root: Path, plan_text: str, after: bytes) -> str | None:
    import ui_proof
    from conftest import git

    head = git(root, "rev-parse", "HEAD").strip()
    url = "https://example.test/after.png"
    return ui_proof.ship_problem(
        root,
        head,
        "",
        [LIBRARY_FILE],
        ["src/**", "app/**"],
        plan_text,
        [url],
        "main",
        downloaded={url: after},
    )


def test_ship_judges_the_surface_routes_only_under_a_visual_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from conftest import commit

    root = library_repo(tmp_path, monkeypatch, REAL_UX)
    commit(root, "library change")
    after = write_clean_browser(root, route="/account")
    planned = ship_library(root, (root / "PLAN.md").read_text(), after)
    assert planned is not None and "2 or more routes" in planned
    unplanned = ship_library(root, "", after)
    assert unplanned is not None and unplanned.startswith("Look review: no record")


def test_ship_needs_no_surface_routes_beside_an_unchanged_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from conftest import commit, git
    from test_ui_quality import UNCHANGED_UX, write_pair

    root = library_repo(tmp_path, monkeypatch, UNCHANGED_UX)
    commit(root, "library change shown unchanged")
    base = git(root, "rev-parse", "origin/main").strip()
    write_pair(root, base, git(root, "rev-parse", "HEAD").strip())
    after = (root / ".hard-eng/browser/after-390.png").read_bytes()
    unchanged = ship_library(root, (root / "PLAN.md").read_text(), after)
    assert unchanged is not None and unchanged.startswith("Look review: no record")


def part(
    pad: int, route: str, *, gap: int = 8, lines: int = 1, at: str = "Name"
) -> dict[str, object]:
    return {
        "key": ["main", "li", "", "ul", 0, lines, 0],
        "at": at,
        "padding": [pad, pad, pad, pad],
        "gap": gap,
        "radius": 0,
        "offset": 0,
        "route": route,
    }


def two_parts(pad: int, gap: int, route: str) -> list[dict[str, object]]:
    return [part(8, route, gap=gap, lines=2, at="Total"), part(pad, route)]


BOTH = r"a-\d+\.png and b-\d+\.png draw the same part "


def test_ship_refuses_drift_between_two_captured_screens(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof

    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy.\n")
    folder = root / ".hard-eng/browser"
    write_clean_browser(root, name="a", route="/account")
    write_clean_browser(root, name="b", route="/account")
    for name, pad, gap in (("a", 12, 4), ("b", 16, 12)):
        for path in folder.glob(f"{name}-*.json"):
            data = json.loads(path.read_text())
            data["measured"] = {"parts": two_parts(pad, gap, "/account")}
            path.write_text(json.dumps(data))
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    assert re.search(BOTH + r"\(Name\) with padding 12 against 16", problem)
    assert re.search(BOTH + r"\(Total\) with gap 4 against 12", problem)


def test_the_measured_verdict_fails_on_drift_and_names_both_images(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_proof
    from conftest import git

    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy.\n")
    folder = root / ".hard-eng/browser"
    digests = []
    for name, pad, gap in (("a", 12, 4), ("b", 16, 12)):
        write_clean_browser(root, name=name, route="/account")
        for path in folder.glob(f"{name}-*.json"):
            data = json.loads(path.read_text())
            data["measured"] = {"parts": two_parts(pad, gap, "/account")}
            path.write_text(json.dumps(data))
            digests.append(data["sha256"])
    head = git(root, "rev-parse", "HEAD").strip()
    verdict, text = ui_proof.measure_verdict(root, head, digests)
    assert verdict == "Fail"
    assert re.search(BOTH + r"\(Name\) with padding 12 against 16", text)
    assert re.search(BOTH + r"\(Total\) with gap 4 against 12", text)
    assert "\n" not in text
