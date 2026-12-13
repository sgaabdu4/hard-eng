"""Positional selector checks in UI and E2E tests (#924)."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path

import real_clock
import whole_project


def _hits(name: str, text: str) -> list[str]:
    blocks = real_clock.real_clock_kinds({name: text}, [name])
    return [
        hit
        for header, found in blocks
        if header == real_clock.POSITIONAL_SELECTOR_HEADER
        for hit in found
    ]


def test_nth_selectors_fail_in_ui_tests_and_pass_in_css_blocks_or_unit_tests() -> None:
    ui_ts = (
        'import { test } from "@playwright/test";\n'
        'test("row", async ({ page }) => {\n'
        '  await page.locator("tbody tr:nth-child(2) td").click();\n'
        '  await page.locator("section:nth-of-type(3) button").click();\n'
        "  await page.locator(`tr:nth-child(${idx})`).click();\n"
        '  const css = "<style>tr:nth-child(2) { color: red; }</style>";\n'
        '  // page.locator("li:nth-child(1)")\n'
        '  await page.getByRole("button", { name: "Save" }).click();\n'
        "});\n"
    )
    found = _hits("tests/e2e/orders.spec.ts", ui_ts)
    assert len(found) == 3
    assert found[0].startswith("tests/e2e/orders.spec.ts:3 uses a positional selector")
    assert "nth-child" in found[0]
    assert "use a role and accessible name, a label or a data attribute" in found[0]
    assert found[1].startswith("tests/e2e/orders.spec.ts:4 uses a positional selector")
    assert "nth-of-type" in found[1]
    assert found[2].startswith("tests/e2e/orders.spec.ts:5 uses a positional selector")
    assert "nth-child" in found[2]

    unit_ts = 'const selector = "li:nth-child(2)";\n'
    assert _hits("tests/parser.test.ts", unit_ts) == []


def test_indexed_xpath_fails_and_urls_or_unindexed_xpath_pass() -> None:
    ui_py = (
        "from playwright.sync_api import Page\n"
        "def test_table(page: Page) -> None:\n"
        '    page.locator("xpath=ancestor::section[1]").click()\n'
        '    page.locator("//table//tr[2]/td").click()\n'
        '    page.locator("(//button)[1]").click()\n'
        '    page.goto("https://example.com/items[1]")\n'
        "    page.locator(\"xpath=//section[@data-testid='orders']\").click()\n"
        '    # page.locator("//div[1]")\n'
    )
    found = _hits("tests/e2e/test_orders.py", ui_py)
    assert [hit.split(" ")[0] for hit in found] == [
        "tests/e2e/test_orders.py:3",
        "tests/e2e/test_orders.py:4",
        "tests/e2e/test_orders.py:5",
    ]
    assert all("indexed XPath" in hit for hit in found)


def test_hashed_css_module_selectors_fail_and_bem_classes_pass() -> None:
    ui_tsx = (
        'import { render } from "@testing-library/react";\n'
        'test("card", () => {\n'
        "  const { container } = render(<div />);\n"
        '  container.querySelector(".Button_root__a1b2c");\n'
        '  container.querySelector("div > ._card_9f8e7_14");\n'
        '  container.querySelector(".dd-hero__actions a");\n'
        "  container.querySelector(\"[data-testid='submit']\");\n"
        '  const mutmut = "shop.price.x_discount__mutmut_1";\n'
        "  void mutmut;\n"
        "});\n"
    )
    found = _hits("tests/card.test.tsx", ui_tsx)
    assert [hit.split(" ")[0] for hit in found] == [
        "tests/card.test.tsx:4",
        "tests/card.test.tsx:5",
    ]
    assert all("hashed CSS-module class" in hit for hit in found)


def test_coordinate_clicks_fail_and_semantic_locators_pass() -> None:
    ui_ts = (
        'import { test } from "@playwright/test";\n'
        'test("click", async ({ page }) => {\n'
        "  await page.mouse.click(120, 45);\n"
        '  const note = "page.mouse.click(10, 20)";\n'
        "  // page.mouse.click(10, 20)\n"
        '  await page.getByLabel("Email").click();\n'
        "  void note;\n"
        "});\n"
    )
    ts_found = _hits("tests/e2e/login.spec.ts", ui_ts)
    assert len(ts_found) == 1
    assert ts_found[0].startswith(
        "tests/e2e/login.spec.ts:3 uses a positional selector"
    )
    assert "mouse.click" in ts_found[0]

    ui_dart = (
        "import 'package:flutter_test/flutter_test.dart';\n"
        "void main() {\n"
        "  testWidgets('tap', (tester) async {\n"
        "    await tester.tapAt(const Offset(120, 45));\n"
        "    await tester.tapAt(Offset(10, 20));\n"
        "    // await tester.tapAt(const Offset(1, 2));\n"
        "    await tester.tap(find.byKey(const Key('save')));\n"
        "  });\n"
        "}\n"
    )
    dart_found = _hits("test/widget/login_test.dart", ui_dart)
    assert [hit.split(" ")[0] for hit in dart_found] == [
        "test/widget/login_test.dart:4",
        "test/widget/login_test.dart:5",
    ]
    assert all("tapAt(Offset)" in hit for hit in dart_found)


def test_whole_blocks_formats_positional_selector_findings_and_respects_debt(
    tmp_path: Path,
) -> None:
    root = tmp_path / "repo"
    root.mkdir()
    subprocess.run(["git", "-C", str(root), "init", "-q"], check=True)
    test_file = root / "tests/e2e/nav.spec.ts"
    test_file.parent.mkdir(parents=True)
    test_file.write_text(
        'import { test } from "@playwright/test";\n'
        'test("nav", async ({ page }) => {\n'
        '  await page.locator("nav li:nth-child(2)").click();\n'
        "});\n"
    )
    subprocess.run(["git", "-C", str(root), "add", "-A"], check=True)
    subprocess.run(
        [
            "git",
            "-C",
            str(root),
            "-c",
            "user.name=Test",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-q",
            "-m",
            "base",
        ],
        check=True,
    )

    blocks = whole_project.whole_blocks(root)
    assert any(
        "Positional selectors in tests:" in block
        and "tests/e2e/nav.spec.ts:3 uses a positional selector" in block
        and "use a role and accessible name, a label or a data attribute" in block
        for block in blocks
    )

    import debt_rules

    recorded = debt_rules.rule_lines(root, None)
    (root / "hard-eng.debt.json").write_text(
        json.dumps(
            {
                "version": 1,
                "gates": {},
                "rules": {
                    key: dict(counter)
                    for key, counter in recorded.items()
                    if key == debt_rules.rule_key(real_clock.POSITIONAL_SELECTOR_HEADER)
                },
            }
        )
    )
    after_debt = whole_project.whole_blocks(root)
    assert not any("Positional selectors in tests:" in block for block in after_debt)
    added = {
        "tests/e2e/nav.spec.ts": [
            (3, '  await page.locator("nav li:nth-child(2)").click();')
        ]
    }
    with_new_line = whole_project.whole_blocks(root, added=added)
    assert any("Positional selectors in tests:" in block for block in with_new_line)
