"""A plan that says nothing changes on screen needs an equal pair of each changed screen, not of one."""

import json
from collections.abc import Mapping
from pathlib import Path

import local_ui_proof
import pytest
import ui_unchanged
from conftest import commit, git
from test_format_only_ui import commit_base
from test_local_ui_proof import clear_ci
from test_shipping import _fixture as fixture
from test_ui_quality import NO_UX, WIDTHS, sha_of

LAYOUT = 'import "./globals.css";\nexport default ({ children }) => <body>Old{children}</body>;\n'
CARD = "export const Card = () => <p>Old</p>;\n"


Case = tuple[tuple[str, ...], tuple[str, str, str]]


def page(*imports: str) -> str:
    return "".join(imports) + "export default () => <main>Old</main>;\n"


APP = {
    "app/layout.tsx": LAYOUT,
    "app/orders/page.tsx": page('import { List } from "../../src/list";\n'),
    "app/orders/[id]/page.tsx": page('import { Card } from "@/card";\n'),
    "app/(money)/invoices/page.tsx": page('import { List } from "@/list";\n'),
    "app/docs/[[...slug]]/page.tsx": page(),
    "src/list.tsx": 'import { Card } from "./card";\n' + CARD,
    "src/card.tsx": CARD,
    "src/screens/Spare.tsx": CARD,
    "src/router.tsx": 'import { Spare } from "./screens/Spare";\n' + CARD,
    "src/menu.tsx": CARD,
    "app/globals.css": "main { content: 'Old'; }\n",
}


def pairs_line(*pairs: tuple[str, str]) -> str:
    folder = ".hard-eng/browser"
    return "N/A — unchanged: " + "; ".join(
        f"![Before]({folder}/{name}-before-390.png) ![After]({folder}/{name}-after-390.png) — {text}"
        for name, text in pairs
    )


def take_pair(root: Path, name: str, route: str, after: bytes = b"same") -> None:
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    for side, ref, data in (("before", "main", b"same"), ("after", "HEAD", after)):
        for width in WIDTHS:
            image = folder / f"{name}-{side}-{width}.png"
            image.write_bytes(data)
            record: dict[str, object] = {
                "image": image.name,
                "sha256": sha_of(data),
                "width": width,
                "route": route,
                "findings": [],
                "commit": git(root, "rev-parse", ref).strip(),
                "dirty": False,
            }
            image.with_suffix(".json").write_text(json.dumps(record))


def unchanged_branch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    edited: tuple[str, ...],
    pairs: tuple[tuple[str, str, str], ...],
    files: Mapping[str, str] = APP,
) -> Path:
    """A branch that edits these files under one unchanged plan, with an equal pair for each (name, route, text)."""
    clear_ci(monkeypatch)
    tmp_path.mkdir(exist_ok=True)
    root = fixture(tmp_path, ui_paths=["src/**", "app/**"]).root
    (root / ".git/info/exclude").write_text(".hard-eng/\n")
    commit_base(root, files)
    for name in edited:
        (root / name).write_text(files[name].replace("Old", "New"))
    plan = root / "PLAN.md"
    line = pairs_line(*((name, text) for name, _, text in pairs))
    plan.write_text(plan.read_text().replace(NO_UX, line))
    commit(root, "no visual change")
    for name, route, _ in pairs:
        take_pair(root, name, route)
    return root


def refusal(root: Path) -> str | None:
    return local_ui_proof.local_ui_proof_problem(root, "origin/main")


def assert_passes(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: Case) -> None:
    edited, pair = case
    assert refusal(unchanged_branch(tmp_path, monkeypatch, edited, (pair,))) is None


ORDERS = ("orders", "/orders", "/orders")
ORDER = ("order", "/orders/7", "one order")
INVOICES = ("invoices", "/invoices", "/invoices")


def test_an_unchanged_plan_needs_a_pair_of_each_changed_screen(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    edited = (
        "app/orders/page.tsx",
        "app/orders/[id]/page.tsx",
        "app/(money)/invoices/page.tsx",
    )
    first = unchanged_branch(tmp_path / "one", monkeypatch, edited, (ORDERS,))
    problem = refusal(first)
    assert problem is not None
    assert "app/orders/[id]/page.tsx: no pair shows /orders/[id]" in problem
    assert "app/(money)/invoices/page.tsx: no pair shows /invoices" in problem
    assert "app/orders/page.tsx:" not in problem
    assert "PLAN.md" in problem
    assert problem.count("the unchanged line can hold more pairs") == 1

    # A page below the list page is another screen, so it proves nothing for the list.
    below = unchanged_branch(tmp_path / "below", monkeypatch, edited[:2], (ORDER,))
    problem = refusal(below)
    assert problem is not None
    assert "app/orders/page.tsx: no pair shows /orders" in problem
    assert "app/orders/[id]/page.tsx:" not in problem

    every = unchanged_branch(
        tmp_path / "all", monkeypatch, edited, (ORDERS, ORDER, INVOICES)
    )
    assert refusal(every) is None


def test_each_pair_of_the_unchanged_line_is_compared(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    edited = ("app/orders/page.tsx", "app/(money)/invoices/page.tsx")
    root = unchanged_branch(tmp_path, monkeypatch, edited, (ORDERS, INVOICES))
    take_pair(root, "invoices", "/invoices", after=b"another picture")
    problem = refusal(root)
    assert problem is not None and "the unchanged pair differs at 390 px" in problem

    take_pair(root, "invoices", "/orders/7")
    problem = refusal(root)
    assert problem is not None
    assert "is of the page /orders/7, but the plan names /invoices" in problem


def test_a_pair_that_an_editor_wrapped_is_compared(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = unchanged_branch(tmp_path, monkeypatch, ("app/orders/page.tsx",), (ORDERS,))
    plan = root / "PLAN.md"
    text = plan.read_text()
    wrapped = text.replace("![After]", "![After at\n390 px]")
    assert wrapped != text
    plan.write_text(wrapped)
    commit(root, "wrap the line")
    take_pair(root, "orders", "/orders")
    assert refusal(root) is None
    take_pair(root, "orders", "/orders", after=b"another picture")
    problem = refusal(root)
    assert problem is not None and "the unchanged pair differs at 390 px" in problem


def test_an_unchanged_line_with_no_readable_pair_is_refused(tmp_path: Path) -> None:
    line = "N/A — unchanged: ![Before](a.png) ![After\n\nat 390 px](b.png) — /orders"
    problem = ui_unchanged.unchanged_problem(tmp_path, line, "HEAD", "HEAD")
    assert problem is not None and "no pair can be read" in problem


def test_a_screen_with_no_readable_route_is_named_and_can_be_named_on_the_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = {
        "src/router.tsx": 'import "./screens/Orders";\nimport "./screens/Invoices";\n'
        + CARD,
        "src/screens/Orders.tsx": 'import { Row } from "../parts/row";\n' + CARD,
        "src/screens/Invoices.tsx": CARD,
        "src/parts/row.tsx": CARD,
        "src/parts/menu.tsx": CARD,
        "src/parts/side panel.tsx": CARD,
    }
    edited = tuple(name for name in files if name != "src/router.tsx")
    no_names = (("orders", "/orders", "/orders"),)
    problem = refusal(
        unchanged_branch(tmp_path / "none", monkeypatch, edited, no_names, files)
    )
    assert problem is not None
    for name in edited:
        assert f"{name}: its route cannot be read" in problem
    assert "end the text of a pair with the path of the file that it shows" in problem

    both = "/orders, shows src/screens/Orders.tsx, src/screens/Invoices.tsx, src/parts/side panel.tsx and src/parts/menu.tsx"
    problem = refusal(
        unchanged_branch(
            tmp_path / "both", monkeypatch, edited, (("o", "/orders", both),), files
        )
    )
    assert problem is not None
    assert "src/screens/Invoices.tsx: its route cannot be read" in problem
    assert "one pair shows one screen file" in problem
    assert "src/screens/Orders.tsx:" not in problem
    assert "src/parts/" not in problem

    named = (
        ("o", "/orders", "/orders, shows src/screens/Orders.tsx and src/parts/"),
        ("i", "/invoices", "/invoices, shows src/screens/Invoices.tsx"),
    )
    assert (
        refusal(unchanged_branch(tmp_path / "each", monkeypatch, edited, named, files))
        is None
    )


@pytest.mark.parametrize(
    "case",
    [
        (("src/card.tsx", "src/list.tsx"), ORDERS),
        (("src/card.tsx", "app/orders/page.tsx"), ORDERS),
        (("src/card.tsx", "app/layout.tsx"), INVOICES),
        (("app/globals.css", "src/list.tsx"), INVOICES),
        (("app/layout.tsx", "app/docs/[[...slug]]/page.tsx"), ("d", "/docs/a/b", "d")),
    ],
    ids=[
        "two-parts",
        "a-part-and-its-page",
        "a-layout",
        "a-stylesheet",
        "an-optional-part",
    ],
)
def test_one_pair_is_enough_for_a_part_that_screens_share(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: Case
) -> None:
    assert_passes(tmp_path, monkeypatch, case)


def test_a_shared_part_needs_a_pair_of_a_screen_that_shows_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = unchanged_branch(
        tmp_path,
        monkeypatch,
        ("src/card.tsx", "app/docs/[[...slug]]/page.tsx"),
        (("docs", "/docs", "/docs"),),
    )
    problem = refusal(root)
    assert problem is not None
    assert (
        "src/card.tsx: no pair shows one of /invoices, /orders, /orders/[id]" in problem
    )
    assert "app/docs" not in problem


@pytest.mark.parametrize(
    "case",
    [
        (("src/menu.tsx",), ("menu", "/anything", "the open menu")),
        (("src/screens/Spare.tsx",), ("spare", "/spare", "the spare screen")),
        (("app/orders/page.tsx",), ("base", "/shop/orders", "a base path")),
        (("app/orders/page.tsx",), ("query", "/orders/?tab=new#top", "a query")),
        (
            ("app/orders/page.tsx",),
            ("moved", "/new-orders", "a redirect, shows app/orders/page.tsx"),
        ),
    ],
    ids=["one-part", "one-screen", "a-base-path", "a-query", "a-named-page"],
)
def test_changes_that_one_pair_proves_stay_accepted(
    tmp_path: Path, case: Case, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert_passes(tmp_path, monkeypatch, case)


def test_a_pair_of_a_changed_page_cannot_name_another_page(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    invoices = "app/(money)/invoices/page.tsx"
    pair = ("orders", "/orders", f"/orders, shows {invoices}")
    edited = ("app/orders/page.tsx", invoices)
    problem = refusal(unchanged_branch(tmp_path, monkeypatch, edited, (pair,)))
    assert problem is not None and f"{invoices}: no pair shows /invoices" in problem


def test_a_screen_that_a_pair_names_beside_another_proves_none_of_its_parts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = {
        "src/OrdersPage.tsx": CARD,
        "src/InvoicesPage.tsx": 'import { Row } from "./row";\n' + CARD,
        "src/row.tsx": CARD,
    }
    pair = ("orders", "/orders", "/orders, shows src/OrdersPage.tsx")
    both = (*pair[:2], f"{pair[2]} and src/InvoicesPage.tsx")
    for name, taken in (("one", pair), ("both", both)):
        root = unchanged_branch(
            tmp_path / name, monkeypatch, tuple(files), (taken,), files
        )
        problem = refusal(root)
        assert problem is not None and "OrdersPage.tsx:" not in problem
        assert "src/InvoicesPage.tsx: its route cannot be read" in problem
        assert "src/row.tsx: its route cannot be read" in problem


def test_a_deleted_screen_asks_for_no_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    edited = ("app/orders/page.tsx",)
    root = unchanged_branch(tmp_path, monkeypatch, edited, (ORDERS,))
    (root / "app/(money)/invoices/page.tsx").unlink()
    commit(root, "delete a screen")
    take_pair(root, "orders", "/orders")
    assert refusal(root) is None


def test_files_and_routes_of_another_visual_plan_need_no_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_needs

    edited = ("app/orders/page.tsx", "app/(money)/invoices/page.tsx")
    root = unchanged_branch(tmp_path, monkeypatch, edited, (ORDERS,))
    text = (root / "PLAN.md").read_text()
    unchanged, _ = ui_needs._unchanged_plans({"features/a/PLAN.md": text})
    plan = {"features/a/PLAN.md": text + "\nOwners: app/orders/page.tsx\n"}
    other = {"features/b/PLAN.md": "Owners: `app/(money)/invoices/page.tsx`\n"}
    from ui_screens import screens_problem

    def problems(texts: dict[str, str], routes: tuple[str, ...]) -> list[str]:
        found = screens_problem(root, root, unchanged, texts, list(edited), routes)
        return [problem.sentence for problem in found]

    assert problems({**plan, **other}, ("/other",)) == []
    both = {name: f"{body}\nOwners: app/\n" for name, body in plan.items()}
    asked = problems({**both, "features/b/PLAN.md": ""}, ("/other",))
    assert len(asked) == 1 and "/invoices" in asked[0]
    assert problems({**both, "features/b/PLAN.md": ""}, ("/invoices",)) == []
