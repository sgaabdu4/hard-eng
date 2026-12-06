"""A new user-facing route, screen or message flow needs a plan row that names it."""

from pathlib import Path

import pytest
from conftest import commit, git
from plan_order import order_problem
from test_plan_order import ASKED, PLAN, PROPOSED, ROW, plan, write


def branch(root: Path, new: str, row: str = "") -> str:
    write(root, "next.config.js", "module.exports = {};\n")
    base = commit(root, "a project that routes by file")
    text = plan().replace(ROW, f"{ROW}\n{row}") if row else plan()
    write(root, PLAN, text)
    commit(root, "plan")
    write(root, new, "export default function Screen() { return null; }\n")
    commit(root, "feature")
    return base


@pytest.mark.parametrize(
    ("new", "shown"),
    [
        ("app/settings/profile/page.tsx", "/settings/profile"),
        ("src/app/(account)/billing/page.tsx", "/billing"),
        ("app/(shop)/page.tsx", "/"),
        ("src/pages/orders/index.tsx", "/orders"),
        ("src/routes/reports/+page.svelte", "/reports"),
        ("lib/features/orders_screen.dart", "orders_screen.dart"),
        ("src/OrderHistoryPage.tsx", "OrderHistoryPage.tsx"),
        ("emails/welcome.tsx", "emails/welcome.tsx"),
    ],
)
def test_a_new_route_screen_or_message_with_no_plan_row_fails(
    repository: Path, new: str, shown: str
) -> None:
    base = branch(repository, new)
    with pytest.raises(ValueError, match=f"no plan row names the new .*{shown}"):
        order_problem(repository, base)


@pytest.mark.parametrize(
    ("new", "row"),
    [
        (
            "app/settings/profile/page.tsx",
            "- [ ] `/settings/profile` shows the name → N/A — fixture",
        ),
        (
            "src/pages/orders/index.tsx",
            "- [ ] The orders page lists orders → N/A — fixture",
        ),
        (
            "src/pages/orders/[id].tsx",
            "- [ ] The orders page opens one order → N/A — fixture",
        ),
        (
            "app/page.tsx",
            "- [ ] The home page at `/` greets the visitor → N/A — fixture",
        ),
        (
            "lib/features/orders_screen.dart",
            "- [ ] Orders screen lists orders → N/A — fixture",
        ),
        (
            "src/OrderHistoryPage.tsx",
            "- [ ] Order history shows past orders → N/A — fixture",
        ),
        (
            "emails/welcome.tsx",
            "- [ ] A new member gets the welcome email → N/A — fixture",
        ),
    ],
)
def test_a_new_route_screen_or_message_that_a_row_names_passes(
    repository: Path, new: str, row: str
) -> None:
    order_problem(repository, branch(repository, new, row))


@pytest.mark.parametrize(
    "new",
    [
        "src/components/Button.tsx",
        "app/api/orders/route.ts",
        "src/pages/_app.tsx",
        "tests/e2e/orders.page.ts",
        "lib/widgets/page_header.dart",
    ],
)
def test_a_new_part_that_is_no_route_screen_or_message_needs_no_row(
    repository: Path, new: str
) -> None:
    order_problem(repository, branch(repository, new))


def test_a_part_in_the_pages_folder_of_an_app_that_does_not_route_by_file_needs_no_row(
    repository: Path,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan())
    commit(repository, "plan")
    for part in ("src/pages/ShippingNote.tsx", "src/pages/account/useDraft.ts"):
        write(repository, part, "export const Part = () => null;\n")
    commit(repository, "parts that the screens import")
    order_problem(repository, base)


def screens_branch(root: Path, row: str = "", screen: str = "star-map") -> str:
    write(root, "hard-eng.gates.json", '{"shipping": {"ui_paths": ["web/**"]}}\n')
    write(root, "web/main.tsx", "export const Main = () => null;\n")
    base = commit(root, "an app whose router imports its screens")
    mocked = plan(PROPOSED, ASKED)
    write(root, PLAN, mocked.replace(ROW, f"{ROW}\n{row}") if row else mocked)
    commit(root, "plan")
    write(root, "web/views/sky/field-bits.tsx", "export const Bits = 1;\n")
    write(
        root,
        f"web/views/sky/{screen}.tsx",
        'import { Bits } from "./field-bits.tsx";\nexport default () => Bits;\n',
    )
    write(
        root,
        "web/main.tsx",
        f'const StarMap = lazy(() => import("./views/sky/{screen}.tsx"));\n',
    )
    commit(root, "a screen and a part it imports")
    return base


def test_a_new_screen_that_the_router_imports_from_a_screens_folder_fails(
    repository: Path,
) -> None:
    base = screens_branch(repository)
    with pytest.raises(ValueError) as found:
        order_problem(repository, base)
    assert "web/views/sky/star-map.tsx" in str(found.value)
    assert "field-bits" not in str(found.value)


@pytest.mark.parametrize("screen", ["star-map", "StarMapScreen"])
def test_a_screens_folder_screen_that_a_plan_names_passes(
    repository: Path, screen: str
) -> None:
    row = "- [ ] Star map shows each planet → N/A — fixture"
    base = screens_branch(repository, row, screen)
    order_problem(repository, base)


def test_a_screen_that_the_branch_only_moves_needs_no_row(repository: Path) -> None:
    screen = "export default function OrderScreen() { return null; }\n"
    write(repository, "src/OrderScreen.tsx", screen)
    base = commit(repository, "an existing screen")
    write(repository, PLAN, plan())
    commit(repository, "plan")
    (repository / "src/orders").mkdir()
    git(repository, "mv", "src/OrderScreen.tsx", "src/orders/OrderScreen.tsx")
    commit(repository, "move the screen")
    order_problem(repository, base)
