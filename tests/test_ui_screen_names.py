"""One pair shows one screen: which one, when its text names a file, and which changed files ask for no picture."""

from collections.abc import Mapping
from pathlib import Path

import look
import pytest
from conftest import commit, git
from test_local_ui_proof import (
    DESIGN,
    clear_ci,
    surface_ux,
    web_change_repo,
    write_clean_browser,
)
from test_ui_quality import WIDTHS, write_look
from test_ui_screens import (
    CARD,
    INVOICES,
    ORDERS,
    page,
    refusal,
    take_pair,
    unchanged_branch,
)

ORDERS_PAGE = "app/orders/page.tsx"
INVOICES_PAGE = "app/(money)/invoices/page.tsx"
SLUG_PAGE = "app/[slug]/page.tsx"
HOST_PAGE = "app/[domain]/page.tsx"
HOST_SETTINGS = "app/[domain]/settings/page.tsx"
SITE_SETTINGS = "app/sites/settings/page.tsx"
ROUTES = tuple(f"app/routes/{name}.tsx" for name in "abc")
FEATURES = tuple(f"src/features/{name}/{name}.tsx" for name in "abc")
SCREENS = tuple(f"src/screens/{name}.tsx" for name in "ABC")
ROUTER = "".join(f'import "./screens/{name}";\n' for name in "ABC") + CARD
Named = tuple[str, str, str]


def pages(*names: str) -> dict[str, str]:
    return {name: page() for name in names}


def judged(
    folder: Path,
    monkeypatch: pytest.MonkeyPatch,
    files: Mapping[str, str],
    pairs: tuple[Named, ...],
    edited: tuple[str, ...] = (),
) -> str | None:
    """The refusal of a branch that edits these files, or all files, under one unchanged plan."""
    root = unchanged_branch(folder, monkeypatch, edited or tuple(files), pairs, files)
    return refusal(root)


HOST_PAIR = ("s", "/settings", f"/settings, shows {HOST_SETTINGS}")


@pytest.mark.parametrize(
    "case",
    [
        (
            pages(SLUG_PAGE, ORDERS_PAGE),
            (
                ("a", "/about", "/about"),
                ("n", "/new-orders", f"/new-orders, shows {ORDERS_PAGE}"),
            ),
        ),
        (
            pages(HOST_PAGE, HOST_SETTINGS),
            (("h", "/", f"/, shows {HOST_PAGE}"), HOST_PAIR),
        ),
        (
            pages("app/settings/page.tsx", SITE_SETTINGS),
            (
                ("a", "/settings", "/settings"),
                ("s", "/settings", f"/settings, shows {SITE_SETTINGS}"),
            ),
        ),
    ],
    ids=["a-redirect", "a-host-rewrite", "two-hosts-with-one-address"],
)
def test_the_page_that_a_pair_names_decides_over_its_address(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    case: tuple[dict[str, str], tuple[Named, ...]],
) -> None:
    assert judged(tmp_path, monkeypatch, *case) is None


def test_a_named_page_drops_the_page_that_the_address_would_open(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = pages(HOST_PAGE, HOST_SETTINGS)
    problem = judged(tmp_path, monkeypatch, files, (HOST_PAIR,))
    assert problem is not None and f"{HOST_PAGE}: no pair shows" in problem
    assert f"{HOST_SETTINGS}:" not in problem


@pytest.mark.parametrize(
    ("names", "text", "lacking"),
    [
        (ROUTES, "/a, shows app/routes/", ROUTES),
        (FEATURES, f"/a, shows {', '.join(FEATURES)}", FEATURES[1:]),
    ],
    ids=["a-folder", "a-list"],
)
def test_a_folder_or_a_list_of_files_proves_not_many_screens(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    names: tuple[str, ...],
    text: str,
    lacking: tuple[str, ...],
) -> None:
    files = pages(*names)
    problem = judged(tmp_path / "one", monkeypatch, files, (("a", "/a", text),))
    assert problem is not None
    assert [name for name in names if f"{name}: its route" in problem] == list(lacking)
    assert "any number of" not in problem
    each = tuple(
        (name, f"/{name}", f"/{name}, shows {file}")
        for name, file in zip("abc", names, strict=True)
    )
    assert judged(tmp_path / "each", monkeypatch, files, each) is None


def test_a_folder_beside_a_named_file_shows_its_parts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = pages("src/parts/a.tsx", "src/parts/b.tsx", "src/Orders.tsx")
    pair = ("o", "/orders", "/orders, shows src/Orders.tsx and src/parts/")
    edited = ("src/parts/a.tsx", "src/parts/b.tsx")
    assert judged(tmp_path, monkeypatch, files, (pair,), edited) is None


def test_one_capture_set_linked_at_three_widths_shows_one_screen(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = {name: CARD for name in SCREENS} | {"src/router.tsx": ROUTER}
    first = ("a", "/a", f"/a, shows {SCREENS[0]}")
    root = unchanged_branch(tmp_path, monkeypatch, SCREENS, (first,), files)
    plan = root / "PLAN.md"
    text = plan.read_text()
    old = next(line for line in text.splitlines() if line.startswith("N/A — unchanged"))
    capture = ".hard-eng/browser/a"
    links = "; ".join(
        f"![Before]({capture}-before-{width}.png) ![After]({capture}-after-{width}.png) — /a, shows {name}"
        for width, name in zip(WIDTHS, SCREENS, strict=True)
    )
    plan.write_text(text.replace(old, f"N/A — unchanged: {links}"))
    commit(root, "link three widths")
    take_pair(root, "a", "/a")
    problem = refusal(root)
    assert problem is not None
    assert sum(f"{name}: its route" in problem for name in SCREENS) == 2


@pytest.mark.parametrize(
    "start", ["", "N/A — unchanged: ", "- "], ids=["pair", "line", "list"]
)
def test_pairs_on_more_lines_are_all_read(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, start: str
) -> None:
    files = pages(ORDERS_PAGE, INVOICES_PAGE)
    root = unchanged_branch(
        tmp_path, monkeypatch, tuple(files), (ORDERS, INVOICES), files
    )
    plan = root / "PLAN.md"
    plan.write_text(plan.read_text().replace("; ![Before]", f"\n{start}![Before]"))
    commit(root, "two lines")
    for name, route, _ in (ORDERS, INVOICES):
        take_pair(root, name, route)
    assert refusal(root) is None


ALIASED = '{"compilerOptions": {"paths": {"#kit/*": ["src/components/*"]}}}\n'


@pytest.mark.parametrize(
    ("files", "text"),
    [
        (
            {
                "src/lib/Card.svelte": "<p>Old</p>\n",
                "src/routes/orders/+page.svelte": '<script>import Card from "$lib/Card.svelte";</script>\n<p>Old</p>\n',
            },
            "/orders",
        ),
        (
            {
                "src/components/Card.tsx": CARD,
                ORDERS_PAGE: page('import { Card } from "#kit/Card";\n'),
                "tsconfig.json": ALIASED,
            },
            "/orders",
        ),
        (
            {
                "src/card.stories.tsx": 'import { Card } from "./card";\n' + CARD,
                "app/feed/route.tsx": 'export const GET = () => new Response("Old");\n',
                "src/emails/Hello.tsx": CARD,
                ORDERS_PAGE: page(),
            },
            "/orders",
        ),
        (
            {name: CARD for name in SCREENS[:1]} | {"src/router.tsx": ROUTER},
            f"/a, shows ./{SCREENS[0]} and ./src/router.tsx",
        ),
        (
            {
                "src/styles/tokens.css": ":root { --name: Old; }\n",
                "mockups/orders.scss": "main { content: 'Old'; }\n",
                "src/auth/sign-in.ts": 'export const label = "Old";\n',
                ORDERS_PAGE: page(),
            },
            "/orders",
        ),
        (
            {
                "index.html": '<title>Old</title><script type="module" src="/src/main.tsx"></script>\n',
                "src/main.tsx": 'createRoot(document.body).render(<App title="Old" />);\n',
                ORDERS_PAGE: page(),
            },
            "/orders",
        ),
        (
            {
                "lib/theme/tokens.dart": 'const name = "Old";\n',
                "src/locales/en.json": '{"title": "Old"}\n',
                ORDERS_PAGE: page(),
            },
            "/orders",
        ),
    ],
    ids=[
        "lib",
        "tsconfig",
        "no-screens",
        "dot-slash",
        "styles-and-helpers",
        "start-files",
        "dart-styles-and-texts",
    ],
)
def test_files_that_need_no_pair_of_their_own_stay_accepted(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, files: dict[str, str], text: str
) -> None:
    pair = ("o", text.partition(",")[0], text)
    edited = tuple(name for name in files if name != "tsconfig.json")
    assert judged(tmp_path, monkeypatch, files, (pair,), edited) is None


def visual_refusal(
    folder: Path,
    monkeypatch: pytest.MonkeyPatch,
    files: Mapping[str, str],
    surface: str,
) -> str | None:
    """The refusal of a plan with a real Surface line and captures of its routes, on a branch that adds these files."""
    clear_ci(monkeypatch)
    root = web_change_repo(folder, ux=surface_ux(surface), design=DESIGN)
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "more screens")
    after = write_clean_browser(root, route=surface.partition(",")[0])
    head = git(root, "rev-parse", "HEAD").strip()
    write_look(root, head, after, design_doc=look.design_hash(root))
    return refusal(root)


def test_a_changed_page_that_no_surface_route_shows_is_refused_by_name(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = pages("app/account/page.tsx", ORDERS_PAGE, INVOICES_PAGE)
    problem = visual_refusal(tmp_path, monkeypatch, files, "/account")
    assert problem is not None
    for name, route in ((ORDERS_PAGE, "/orders"), (INVOICES_PAGE, "/invoices")):
        assert (
            f"{name}: this page changed, but no Surface route and no capture shows {route}"
            in problem
        )
    assert "app/account/page.tsx" not in problem
    assert "add the route to the Surface line" in problem


@pytest.mark.parametrize(
    ("files", "surface"),
    [
        (pages("app/account/page.tsx", ORDERS_PAGE), "/account, /orders"),
        (pages("app/account/page.tsx", SLUG_PAGE), "/account"),
        (pages(ORDERS_PAGE), "/new-orders"),
        (
            pages("app/account/page.tsx")
            | {
                "app/old/page.tsx": 'import { redirect } from "next/navigation";\nexport default () => redirect("/account");\n'
            },
            "/account",
        ),
    ],
    ids=["listed", "a-name-part", "an-unknown-address", "only-a-redirect"],
)
def test_a_page_in_doubt_or_on_the_surface_line_is_not_refused(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    files: dict[str, str],
    surface: str,
) -> None:
    assert visual_refusal(tmp_path, monkeypatch, files, surface) is None


def test_a_script_file_that_draws_a_screen_is_still_asked_for(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = {"src/views/Panel.js": CARD, ORDERS_PAGE: page()}
    pair = ("o", "/orders", "/orders")
    problem = judged(tmp_path, monkeypatch, files, (pair,))
    assert problem is not None
    assert "src/views/Panel.js: its route cannot be read" in problem


@pytest.mark.parametrize(
    ("files", "pairs", "lacking"),
    [
        (
            {
                ORDERS_PAGE: page(),
                INVOICES_PAGE: 'import { jsPDF } from "jspdf";\nconst save = () => new jsPDF().save("a.pdf");\n'
                + page(),
            },
            (("o", "/orders", "/orders"),),
            INVOICES_PAGE,
        ),
        (
            {
                "app/emails/page.tsx": page('import { List } from "./EmailList";\n'),
                "app/emails/EmailList.tsx": CARD,
                ORDERS_PAGE: page(),
            },
            (("o", "/orders", "/orders"),),
            "app/emails/EmailList.tsx",
        ),
        (
            pages("app/page.tsx", ORDERS_PAGE),
            (("h", "/", "/"), ("o", "/", f"/, shows {ORDERS_PAGE}")),
            ORDERS_PAGE,
        ),
    ],
    ids=["a-page-that-saves-a-pdf", "a-part-of-a-mail-page", "a-second-home-picture"],
)
def test_a_screen_that_no_pair_shows_is_named(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    files: dict[str, str],
    pairs: tuple[Named, ...],
    lacking: str,
) -> None:
    problem = judged(tmp_path, monkeypatch, files, pairs)
    assert problem is not None and f"{lacking}: no pair shows" in problem
