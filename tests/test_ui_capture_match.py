"""An After image that several capture sets share is judged by the sets taken at the head, not by the first record that has its hash."""

import json
from pathlib import Path

import pytest
import shipping
import ui_plan_owner
import ui_proof
from test_shipping import patch_remote_tip
from test_ui_quality import full_ship, ready
from ui_proof import sha256

HEAD = "h" * 40
OLD = "o" * 40
IMAGE = b"same-screen-bytes"
WIDTHS = (390, 768, 1280)


def write_set(
    root: Path,
    stem: str,
    commit: str,
    findings: list[dict[str, object]] | None = None,
    route: str = "",
) -> None:
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    for width in WIDTHS:
        name = f"{stem}-{width}.png"
        data = IMAGE if width == WIDTHS[-1] else IMAGE + str(width).encode()
        (folder / name).write_bytes(data)
        (folder / f"{stem}-{width}.json").write_text(
            json.dumps(
                {
                    "image": name,
                    "sha256": sha256(data),
                    "width": width,
                    "findings": findings or [],
                    "commit": commit,
                    "dirty": False,
                    "route": route,
                }
            )
        )


def test_an_earlier_clean_capture_with_the_same_image_does_not_hide_findings(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "a-first", HEAD)
    write_set(tmp_path, "b-later", HEAD, [{"rule": "tap-size"}])
    problem = ui_proof.measured_problem(tmp_path, HEAD, [IMAGE])
    assert problem is not None and "tap-size" in problem


def test_a_capture_of_an_older_commit_with_the_same_image_does_not_refuse_the_current_one(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "a-old", OLD)
    write_set(tmp_path, "b-current", HEAD)
    assert ui_proof.measured_problem(tmp_path, HEAD, [IMAGE]) is None


def test_a_capture_of_an_older_commit_alone_is_still_refused(tmp_path: Path) -> None:
    write_set(tmp_path, "a-old", OLD)
    problem = ui_proof.measured_problem(tmp_path, HEAD, [IMAGE])
    assert problem is not None and "not taken at the head" in problem


def test_every_unmatched_after_image_is_named_in_one_message(tmp_path: Path) -> None:
    write_set(tmp_path, "a-current", HEAD)
    strays = [f"stray-{number}".encode() for number in range(8)]
    problem = ui_proof.measured_problem(tmp_path, HEAD, [IMAGE, *strays])
    assert problem is not None
    assert problem.startswith("8 After images")
    for stray in strays:
        assert sha256(stray)[:12] in problem
    assert sha256(IMAGE)[:12] not in problem


def test_one_unmatched_after_image_keeps_the_single_image_message(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "a-current", HEAD)
    problem = ui_proof.measured_problem(tmp_path, HEAD, [IMAGE, b"stray"])
    assert problem is not None
    assert problem.startswith(f"an After image (sha256 {sha256(b'stray')[:12]})")
    assert "matches no measured capture in .hard-eng/browser" in problem


def test_a_set_refreshed_at_one_width_with_a_finding_is_not_hidden_by_a_clean_set(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "a-part", OLD)
    refreshed = tmp_path / ".hard-eng/browser/a-part-390.json"
    record = json.loads(refreshed.read_text())
    refreshed.write_text(
        json.dumps({**record, "commit": HEAD, "findings": [{"rule": "tap-size"}]})
    )
    write_set(tmp_path, "b-current", HEAD)
    problem = ui_proof.measured_problem(tmp_path, HEAD, [IMAGE])
    assert problem is not None and "tap-size" in problem


def test_an_older_capture_with_the_same_bytes_does_not_hide_the_fresh_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = full_ship(tmp_path, monkeypatch)
    folder = fixture.root / ".hard-eng/browser"
    (folder / "aaa-390.png").write_bytes((folder / "after-390.png").read_bytes())
    stale = json.loads((folder / "after-390.json").read_text())
    (folder / "aaa-390.json").write_text(
        json.dumps({**stale, "image": "aaa-390.png", "commit": "0" * 40})
    )
    ready(fixture.root, fixture)


def test_unchanged_pair_uses_pr_base_sha_after_merge(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from dataclasses import replace

    import shipping
    from test_shipping import _PR_URL, _UNDO, _check, _native, _patch_gh, _pull
    from test_ui_quality import UNCHANGED_NOTE, UNCHANGED_UX, ship_setup, write_pair

    fixture, fake = ship_setup(tmp_path, monkeypatch, ux=UNCHANGED_UX)
    base = _native(fixture.root, "rev-parse", "origin/main")
    (fixture.root / "src").mkdir(exist_ok=True)
    (fixture.root / "src/App.tsx").write_text("export const App = () => <p>Hi</p>;\n")
    (fixture.root / "PLAN.md").write_text(
        (fixture.root / "PLAN.md")
        .read_text()
        .replace("Delivery target: PR", "Delivery target: Merge")
    )
    _native(fixture.root, "add", "PLAN.md", "src/App.tsx")
    _native(fixture.root, "commit", "-q", "-m", "merge target")
    head = _native(fixture.root, "rev-parse", "HEAD")
    fixture = replace(fixture, head=head)
    write_pair(fixture.root, base, head)
    _native(fixture.root, "checkout", "-q", "main")
    (fixture.root / "BASE_MOVE.txt").write_text("base moved before merge\n")
    _native(fixture.root, "add", "BASE_MOVE.txt")
    _native(fixture.root, "commit", "-q", "-m", "advance main before merge")
    newer_base = _native(fixture.root, "rev-parse", "HEAD")
    assert newer_base != base
    _native(fixture.root, "merge", "-q", "--no-ff", head, "-m", "merge pr")
    merged_main = _native(fixture.root, "rev-parse", "HEAD")
    _native(fixture.root, "update-ref", "refs/remotes/origin/main", merged_main)
    _native(fixture.root, "checkout", "-q", "feature/shipping")
    pull = _pull(
        fixture,
        body=f"{UNCHANGED_NOTE}\n{_UNDO}",
        state="closed",
        merged=True,
        merged_at="2026-11-22T12:00:00Z",
        merge_commit_sha=merged_main,
    )
    base_obj = pull["base"]
    assert isinstance(base_obj, dict)
    pull["base"] = {**base_obj, "sha": newer_base}
    fake.pulls = [pull]
    fake.check_payload = [{"total_count": 1, "check_runs": [_check(merged_main)]}]
    _patch_gh(monkeypatch, fake)
    patch_remote_tip(monkeypatch, merged_main)
    shipment = shipping.verify(fixture.root, fixture.plan, _PR_URL, "delivered")
    assert shipment.merged_sha == merged_main

    pull_without_base_sha = dict(pull)
    pull_without_base_sha["base"] = {k: v for k, v in base_obj.items() if k != "sha"}
    fake.pulls = [pull_without_base_sha]
    with pytest.raises(shipping.ShippingError, match="Before taken at the base"):
        shipping.verify(fixture.root, fixture.plan, _PR_URL, "delivered")


SURFACES = [
    "/other, /account and /c/[id]",
    "/other, /account, and /c/[id]",
    "/other, /account, /c/[id]",
    "/other and /account",
]


def surface_ux(surface: str) -> str:
    from test_ui_quality import REAL_UX

    return REAL_UX.replace("Existing — /account,", f"Existing — {surface},")


@pytest.mark.parametrize("surface", SURFACES)
def test_an_after_capture_of_any_route_the_surface_lists_passes_ship(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, surface: str
) -> None:
    fixture, _, _ = full_ship(tmp_path, monkeypatch, ux=surface_ux(surface))
    ready(fixture.root, fixture)


def test_an_after_capture_of_a_route_the_surface_does_not_list_names_every_listed_route(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = full_ship(
        tmp_path, monkeypatch, ux=surface_ux("/one, /two and /c/[id]")
    )
    with pytest.raises(shipping.ShippingError) as refused:
        ready(fixture.root, fixture)
    assert "/account" in str(refused.value)
    assert all(route in str(refused.value) for route in ("/one", "/two", "/c/[id]"))


def test_a_one_route_surface_still_refuses_another_route(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = full_ship(tmp_path, monkeypatch, ux=surface_ux("/one"))
    with pytest.raises(shipping.ShippingError, match="names /one;"):
        ready(fixture.root, fixture)


def test_an_unclosed_backtick_in_surface_is_refused_by_ship(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture, _, _ = full_ship(tmp_path, monkeypatch, ux=surface_ux("/one, `/two"))
    with pytest.raises(shipping.ShippingError, match="unclosed backtick"):
        ready(fixture.root, fixture)


LONG_SURFACE = (
    "Surface: Existing — /work/calls, /work/people, /work/items/[itemId]/preview, "
    "/work/visits/[visitId], /work/leads/[leadId], /work/cases and /work/numbers, "
    "rendered by `app/src/components/work/Form.tsx`, `Box.tsx` and `Parts.tsx` in "
    "`app/src/components/work/`, `app/src/app/work/people/Row.tsx`."
)


def test_a_long_surface_line_returns_exactly_its_routes() -> None:
    plan = f"## ux_reference\n\nResult: Passed\n{LONG_SURFACE}\nBefore: none\n"
    assert ui_plan_owner.surface_routes_or_problem(plan) == (
        [
            "/work/calls",
            "/work/people",
            "/work/items/[itemId]/preview",
            "/work/visits/[visitId]",
            "/work/leads/[leadId]",
            "/work/cases",
            "/work/numbers",
        ],
        None,
    )


@pytest.mark.parametrize(
    ("surface", "routes"),
    [
        ("/work/a record panel, /work/b", ["/work/a", "/work/b"]),
        ("`/work/a`, `/work/b`", ["/work/a", "/work/b"]),
        ("`/work/a`, `/work/b`.", ["/work/a", "/work/b"]),
        ("`/work/a` record panel and `/c/[id]` card", ["/work/a", "/c/[id]"]),
        ("/settings", ["/settings"]),
        ("/settings.", ["/settings"]),
        ("/products;view=grid", ["/products;view=grid"]),
        ("/wiki/Paris_(Texas)", ["/wiki/Paris_(Texas)"]),
        ("/api/feed.xml", ["/api/feed.xml"]),
        ("`/reports?columns=name,date`", ["/reports?columns=name,date"]),
        ("`/search?q=label:`", ["/search?q=label:"]),
        (
            "/dashboard rendered by Dashboard, /settings rendered by Settings",
            ["/dashboard", "/settings"],
        ),
        ("`/settings", []),
        ("/account, `/settings", []),
        ("every `/console` route", []),
        ("the settings page, rendered by `/src/Settings.tsx`", []),
    ],
)
def test_a_surface_line_gives_every_route_after_a_description_and_inside_backticks(
    surface: str, routes: list[str]
) -> None:
    plan = f"## ux_reference\n\nResult: Passed\nSurface: Existing — {surface}\n"
    assert ui_plan_owner.surface_routes_or_problem(plan)[0] == routes


@pytest.mark.parametrize(
    ("surface", "routes"),
    [
        (
            "/a, rendered by app/a.tsx; /b, rendered by app/b.tsx; /c, rendered by app/c.tsx",
            ["/a", "/b", "/c"],
        ),
        (
            "`/a` panel, rendered by `A.tsx` and `B.tsx`; `/b?tab=c` list",
            ["/a", "/b?tab=c"],
        ),
        ("/a and /b, rendered by `A.tsx`; /b, the list in `B.tsx`", ["/a", "/b"]),
        ("/a, rendered by `A.tsx`; the list in `B.tsx`", ["/a"]),
        ("/a, rendered by `x;/b`", ["/a"]),
    ],
)
def test_a_surface_line_reads_a_route_after_each_rendered_by_part(
    surface: str, routes: list[str]
) -> None:
    plan = f"## ux_reference\n\nResult: Passed\nSurface: Existing — {surface}\n"
    assert ui_plan_owner.surface_routes_or_problem(plan) == (routes, None)


@pytest.mark.parametrize(
    ("surface", "routes"),
    [
        ("/a; the panel in `A.tsx`", ["/a"]),
        ("/a, /b; the panels in `B.tsx`", ["/a", "/b"]),
        ("/a;b", ["/a;b"]),
        ("/products;view=grid", ["/products;view=grid"]),
    ],
)
def test_a_route_token_that_ends_in_a_semicolon_is_read_without_it(
    surface: str, routes: list[str]
) -> None:
    plan = f"## ux_reference\n\nResult: Passed\nSurface: Existing — {surface}\n"
    assert ui_plan_owner.surface_routes_or_problem(plan) == (routes, None)


@pytest.mark.parametrize(
    ("surface", "routes", "unread"),
    [
        ("/a rendered by A; /b rendered by B", ["/a", "/b"], ""),
        ("/a; /b", ["/a", "/b"], ""),
        ("/a;/b", ["/a", "/b"], ""),
        ("/a, rendered by A;/b", ["/a", "/b"], ""),
        ("/products;view=grid", ["/products;view=grid"], ""),
        ("/a, rendered by `/src/A.tsx` and `/src/B.tsx`", ["/a"], ""),
        ("/a, rendered by A. /b, rendered by B", [], "/b"),
        ("/pricing, rendered by `A.tsx`, /", [], "/"),
        ("/pricing, rendered by `A.tsx`, /, rendered by `Home.tsx`", [], "/"),
        ("/settings/billing, rendered by `B.tsx`, /settings", [], "/settings"),
        ("/a, rendered by `A.tsx` at /", [], "/"),
        ("/a, rendered by `A.tsx` on /a", ["/a"], ""),
        (
            "/work/a and /work/b, rendered by `A.tsx` for each /work list",
            ["/work/a", "/work/b"],
            "",
        ),
        ("/a, rendered by app/a.tsx; also /b, rendered by app/b.tsx", [], "/b"),
        ("/a, rendered by app/a.tsx; the page /b, rendered by app/b.tsx", [], "/b"),
        ("/a, rendered by app/a.tsx; also /b", [], "/b"),
        ("/a, rendered by app/a.tsx; /b, rendered by app/b.tsx", ["/a", "/b"], ""),
        ("/a, rendered by A; the panel in /src/B.tsx", ["/a"], ""),
        ("/work/a, rendered by A; the /work list, rendered by B", ["/work/a"], ""),
        ("/a, rendered by A; /b, also /a, rendered by B", ["/a", "/b"], ""),
        (
            "/a, rendered by A; /products;view=grid, rendered by B",
            ["/a", "/products;view=grid"],
            "",
        ),
        ("/a rendered by X, also /b", [], "/b"),
        ("/a rendered by A; also /b", [], "/b"),
        ("/a rendered by A; the page /b, rendered by B", [], "/b"),
        ("/a rendered by A; the page /b rendered by B", [], "/b"),
        ("/a; /c rendered by C, also /b", [], "/b"),
        (
            "/a rendered by app/a.tsx; the detail view /b, rendered by app/b.tsx",
            [],
            "/b",
        ),
        ("/a rendered by A, /b rendered by B", ["/a", "/b"], ""),
    ],
)
def test_no_route_after_rendered_by_is_dropped_in_silence(
    surface: str, routes: list[str], unread: str
) -> None:
    plan = f"## ux_reference\n\nResult: Passed\nSurface: Existing — {surface}\n"
    found, problem = ui_plan_owner.surface_routes_or_problem(plan)
    assert found == routes
    if unread:
        assert problem is not None
        assert f"names {unread} after a `rendered by` part" in problem
    else:
        assert problem is None


def test_the_unchanged_plan_route_reader_returns_the_surface_refusal() -> None:
    from local_ui_proof import _unchanged_routes

    plan = "## ux_reference\n\nSurface: Existing — /a, rendered by A, /b\n"
    routes, problem = _unchanged_routes(plan, "N/A — unchanged: /a")
    assert routes == [] and problem is not None
    assert "names /b after a `rendered by` part" in problem


def test_a_route_item_after_rendered_by_is_refused_by_ship(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    surface = "/account, rendered by `src/App.tsx`, /two"
    plan = f"## ux_reference\n\nSurface: Existing — {surface}\n"
    routes, problem = ui_plan_owner.surface_routes_or_problem(plan)
    assert routes == [] and problem is not None
    assert "/two after a `rendered by` part" in problem
    assert "Surface: Existing — /a, /b and /c, rendered by" in problem
    fixture, _, _ = full_ship(tmp_path, monkeypatch, ux=surface_ux(surface))
    with pytest.raises(shipping.ShippingError, match="/two after a `rendered by` part"):
        ready(fixture.root, fixture)


@pytest.mark.parametrize(
    ("captured", "off"),
    [
        ("/work/items/abc/preview", False),
        ("/work/numbers", False),
        ("/work/visits/v-9?tab=notes", False),
        ("/work", True),
        ("/other", True),
        ("/work/items/preview", True),
        ("/work/items//preview", True),
    ],
)
def test_a_capture_of_a_listed_bracket_route_passes_and_others_are_refused(
    captured: str, off: bool
) -> None:
    plan = f"## ux_reference\n\n{LONG_SURFACE}\n"
    assert (
        ui_proof.off_surface(captured, ui_plan_owner.surface_routes_or_problem(plan)[0])
        is off
    )


@pytest.mark.parametrize(
    ("captured", "off"),
    [
        ("/#/orders", False),
        ("/?x=1#/orders", False),
        ("/#/", False),
        ("/#top", False),
        ("/#/users", True),
        ("/orders", True),
    ],
)
def test_a_capture_of_a_listed_hash_route_passes_and_other_hash_screens_are_refused(
    captured: str, off: bool
) -> None:
    plan = "## ux_reference\n\nSurface: Existing — / and /#/orders, rendered by `app/Home.tsx`.\n"
    assert (
        ui_proof.off_surface(captured, ui_plan_owner.surface_routes_or_problem(plan)[0])
        is off
    )


JWT = (
    "eyJhbGciOiAiSFMyNTYiLCAidHlwIjogIkpXVCJ9.eyJzdWIiOiAiMSJ9.c2lnbmF0dXJlc2lnbmF0dXJl"
)


@pytest.mark.parametrize(
    ("page", "route"),
    [
        ("/r?view=a&token=x", "/r?view=a"),
        ("/r?token=x", "/r"),
        ("/r?view=a&access_token=x&tab=2", "/r?view=a&tab=2"),
        ("/r?apiKey=x&Password=y", "/r"),
        (f"/r?t={JWT}&view=a", "/r?view=a"),
        ("/#/users?token=x&tab=2", "/#/users?tab=2"),
        ("/#access_token=x&state=y", "/#state=y"),
        (
            "/email/verify/1?expires=1700000000&signature=5f2b9c0d1e",
            "/email/verify/1?expires=1700000000",
        ),
        ("/invite?sig=abcd1234ef", "/invite"),
        ("/f?X-Amz-Signature=0a1b2c3d4e&X-Amz-Date=20261208", "/f?X-Amz-Date=20261208"),
        ("/r?view=a#section", "/r?view=a#section"),
        ("/u/ada@example.test?token=x", "/u/[hidden]"),
        ("/r", "/r"),
    ],
)
def test_the_recorded_route_drops_secret_pairs_and_keeps_the_rest(
    page: str, route: str
) -> None:
    from route_privacy import recorded_route

    assert recorded_route(page) == route


@pytest.mark.parametrize(
    ("captured", "route", "on"),
    [
        ("/", "/", True),
        ("/?x=1", "/", True),
        ("/#top", "/", True),
        ("/#/orders", "/", False),
        ("/#/", "/", True),
        ("/#/?tab=2", "/", True),
        ("/app#/", "/app", True),
        ("/#/", "/#/", True),
        ("/", "/#/", True),
        ("/#/orders", "/#/", False),
        ("/app#/orders", "/app#/", False),
        ("/?x=1#/orders", "/", False),
        ("/app#top", "/app", True),
        ("/app?view=a", "/app", True),
        ("/app#/orders", "/app", False),
        ("/app?x=1#/orders", "/app", False),
        ("/app/#/orders", "/app/", False),
        ("/#/orders", "/#/orders", True),
        ("/#/orders?tab=2", "/#/orders", True),
        ("/#/orders/5", "/#/orders", True),
        ("/#/orders", "/#/users", False),
        ("/c/abc#/notes", "/c/[id]", False),
        ("/c/abc#top", "/c/[id]", True),
        ("/?x=1#/orders", "/#/orders", True),
        ("/app/x#/orders", "/app#/orders", True),
        ("/appx#/orders", "/app#/orders", False),
        ("/c/abc#/notes", "/c/[id]#/notes", True),
        ("/c/abc#/notes", "/c/[id]#/users", False),
    ],
)
def test_a_hash_that_starts_with_a_slash_is_part_of_the_route(
    captured: str, route: str, on: bool
) -> None:
    assert ui_proof.on_route(captured, route) is on


@pytest.mark.parametrize(
    ("surface", "unread"),
    [
        ("/a, also /b, rendered by X", "/b"),
        ("the page /a, rendered by X", "/a"),
        ("/a also /b, rendered by X", "/b"),
        ("/a; also /b", "/b"),
        ("/a; the page /b, rendered by B", "/b"),
        ("/a; the page /b rendered by B", "/b"),
        ("the page `/a`, rendered by X", "/a"),
        ("`/a /b`, rendered by X", "/b"),
        ("/a, the page (/b), rendered by X", "/b"),
        ("/a, the change to /b, rendered by X", "/b"),
        ("/a, redirects to /login or /b, rendered by X", "/b"),
        ("/a, the home page /, rendered by X", "/"),
        ("every `/console` route", "/console"),
        ("/a, the change to the page /b, rendered by X", "/b"),
        ("/a, the tabs of /b/, rendered by X", "/b/"),
        ("/a, redirects the page /b, rendered by X", "/b"),
        ("/a, links to the new form on /b, rendered by X", "/b"),
    ],
)
def test_no_route_before_rendered_by_is_dropped_in_silence(
    surface: str, unread: str
) -> None:
    plan = f"## ux_reference\n\nResult: Passed\nSurface: Existing — {surface}\n"
    routes, problem = ui_plan_owner.surface_routes_or_problem(plan)
    assert routes == [] and problem is not None
    assert f"names {unread} where it is not read" in problem
    assert "Surface: Existing — /a, /b and /c, rendered by" in problem
    assert "`redirects to /login`" in problem
    for verb in ("redirects", "links", "leads", "navigates", "goes"):
        assert verb in problem.partition("follows one of ")[2]


@pytest.mark.parametrize(
    ("surface", "routes"),
    [
        ("/a, which redirects to /login, rendered by X", ["/a"]),
        ("/a, its menu Links to `/b`, rendered by X", ["/a"]),
        ("/a, the file /src/A.tsx, rendered by X", ["/a"]),
        ("the screen /a, /a, rendered by X", ["/a"]),
        ("/a, the tabs of /a, rendered by X", ["/a"]),
        ("/work/a, the /work list, rendered by X", ["/work/a"]),
        ("/a list / detail view, rendered by X", ["/a"]),
        ("/wiki/Paris_(Texas), a tab of /wiki/Paris_(Texas)", ["/wiki/Paris_(Texas)"]),
        ("`/search?q=label:` results, rendered by X", ["/search?q=label:"]),
        ("the settings page and/or panel, rendered by X", []),
        ("/a, which leads to /login, rendered by X", ["/a"]),
        ("/a, redirects to the /login page, rendered by X", ["/a"]),
        ("/a, redirects to the page /login, rendered by X", ["/a"]),
        ("/a, redirects to a /login page, rendered by X", ["/a"]),
        ("/a, redirects to login page (/login), rendered by X", ["/a"]),
        ("/a, redirects to: /login, rendered by X", ["/a"]),
        ("/a, `redirects to` /login, rendered by X", ["/a"]),
        ("/a, redirects back to /login, rendered by X", ["/a"]),
        ("/a, redirects signed-out users to /login, rendered by X", ["/a"]),
        ("/a (rendered by X for /b)", ["/a"]),
        ("/a, the tabs of /a/, rendered by X", ["/a"]),
        ("/a/, the tabs of /a, rendered by X", ["/a/"]),
    ],
)
def test_prose_before_rendered_by_stays_accepted(
    surface: str, routes: list[str]
) -> None:
    plan = f"## ux_reference\n\nResult: Passed\nSurface: Existing — {surface}\n"
    assert ui_plan_owner.surface_routes_or_problem(plan) == (routes, None)
