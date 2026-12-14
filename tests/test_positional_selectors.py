"""Positional selector checks in UI and E2E tests (#924)."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

import pytest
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
        """  await page.locator(`tr[data-payload='{"state":"ready"}']:nth-child(2)`).click();\n"""
        '  document.querySelector<HTMLElement>("li:nth-child(2)");\n'
        '  await page.click("li:nth-child(2)");\n'
        '  await page.hover("li:nth-child(2)");\n'
        '  cy.contains("li:nth-child(2)", "Paid");\n'
        '  cy.contains("td:nth-child(2)", 42);\n'
        '  cy.contains("td:nth-child(2)", -42);\n'
        '  cy.contains("td:nth-child(2)", label, options);\n'
        '  cy.get("table").contains("tr:nth-child(2)", "Paid");\n'
        '  cy.contains("li:nth-child(2)");\n'
        '  cy.contains("li:nth-child(2)", options);\n'
        '  cy.contains("li:nth-child(2)", /* opt */ { matchCase: false });\n'
        '  driver.findElement(By.css("li:nth-child(2)"));\n'
        '  driver.findElement(By.className("Button_root__a1b2c"));\n'
        "  await page.locator('[data-selector=\"li:nth-child(2)\"]').click();\n"
        "  await page.locator('[data-selector=\"table >> tr:nth-child(2)\"]').click();\n"
        "  await page.locator('[data-selector=\\'Bob\\\\\\'s li:nth-child(2)\\']').click();\n"
        "  await page.locator(String.raw`[data-selector='Bob\\'s li:nth-child(2)']`).click();\n"
        '  await page.locator("text=shop.price.x_discount__mutmut_1").click();\n'
        '  await page.locator("text=//cdn.example.test/reports/Q4[1].pdf").click();\n'
        '  await page.locator("text=Orders >> tr:nth-child(2)").click();\n'
        "  await page.click(\n"
        "    `li:nth-child(\n"
        "      ${\n"
        "        rowIndex + 1\n"
        "      }\n"
        "    )`\n"
        "  );\n"
        '  await page.locator("tr", { hasText: "li:nth-child(2)" }).click();\n'
        '  const css = "<style>tr:nth-child(2) { color: red; }</style>";\n'
        "  const tpl = `<style>tr:nth-child(${row}) { display: none }</style>`;\n"
        '  await page.getByLabel("CSS selector").fill("li:nth-child(2)");\n'
        '  // page.locator("li:nth-child(1)")\n'
        '  await page.getByRole("button", { name: "Save" }).click();\n'
        "  void css; void tpl;\n"
        "});\n"
    )
    found = _hits("tests/e2e/orders.spec.ts", ui_ts)
    assert [hit.split(" ")[0] for hit in found] == [
        "tests/e2e/orders.spec.ts:3",
        "tests/e2e/orders.spec.ts:4",
        "tests/e2e/orders.spec.ts:5",
        "tests/e2e/orders.spec.ts:6",
        "tests/e2e/orders.spec.ts:7",
        "tests/e2e/orders.spec.ts:8",
        "tests/e2e/orders.spec.ts:9",
        "tests/e2e/orders.spec.ts:10",
        "tests/e2e/orders.spec.ts:11",
        "tests/e2e/orders.spec.ts:12",
        "tests/e2e/orders.spec.ts:13",
        "tests/e2e/orders.spec.ts:14",
        "tests/e2e/orders.spec.ts:18",
        "tests/e2e/orders.spec.ts:19",
        "tests/e2e/orders.spec.ts:26",
        "tests/e2e/orders.spec.ts:28",
        "tests/e2e/orders.spec.ts:29",
        "tests/e2e/orders.spec.ts:30",
        "tests/e2e/orders.spec.ts:31",
        "tests/e2e/orders.spec.ts:32",
    ]
    assert "nth-child" in found[0]
    assert "use a role and accessible name, a label or a data attribute" in found[0]
    assert "nth-of-type" in found[1]

    fixture_py = (
        "def test_fixture_page(page, row: int) -> None:\n"
        '    page.locator(f"tr:nth-child({row})").click()\n'
        '    page.locator(r".Button_root__a1b2c").click()\n'
        '    page.click(selector="li:nth-child(2)")\n'
        '    page.hover(selector="li:nth-child(3)")\n'
        '    driver.find_element(By.CLASS_NAME, "Button_root__a1b2c")\n'
        '    driver.find_element(By.CLASS_NAME, "_card_9f8e7_14")\n'
        "    page.locator(r\"[data-selector='Bob\\'s li:nth-child(2)']\").click()\n"
        "    page.locator(\n"
        '        "tr:nth-child("\n'
        '        "2)"\n'
        "    ).click()\n"
        '    page.locator("tr", has_text="li:nth-child(2)").click()\n'
    )
    py_found = _hits("tests/test_checkout.py", fixture_py)
    assert [hit.split(" ")[0] for hit in py_found] == [
        "tests/test_checkout.py:2",
        "tests/test_checkout.py:3",
        "tests/test_checkout.py:4",
        "tests/test_checkout.py:5",
        "tests/test_checkout.py:6",
        "tests/test_checkout.py:7",
        "tests/test_checkout.py:10",
        "tests/test_checkout.py:11",
    ]

    dart_web = (
        "import 'package:flutter_test/flutter_test.dart';\n"
        "void main() {\n"
        "  testWidgets('web view', (tester) async {\n"
        "    web.document.querySelector('iframe:nth-child(2)');\n"
        "  });\n"
        "}\n"
    )
    assert [
        hit.split(" ")[0] for hit in _hits("test/widget/web_test.dart", dart_web)
    ] == ["test/widget/web_test.dart:4"]

    wdio_spec = (
        'describe("orders", () => {\n'
        '  it("opens", async () => {\n'
        "    await $('li:nth-child(2)').click();\n"
        "    await browser.$('tr:nth-child(3)').click();\n"
        "    await $('table').$('tr:nth-child(4)').click();\n"
        "    await browser.execute(() => { const $ = window.jQuery; return $; });\n"
        "    await $$('tr:nth-child(5)');\n"
        "  });\n"
        "});\n"
    )
    assert [
        hit.split(" ")[0] for hit in _hits("test/specs/orders.spec.ts", wdio_spec)
    ] == [
        "test/specs/orders.spec.ts:3",
        "test/specs/orders.spec.ts:4",
        "test/specs/orders.spec.ts:5",
        "test/specs/orders.spec.ts:7",
    ]

    cypress_global = (
        'describe("orders", () => {\n'
        '  it("finds row", () => {\n'
        '    cy.get("table").contains("tr:nth-child(2)", "Paid");\n'
        "  });\n"
        "});\n"
    )
    assert [
        hit.split(" ")[0] for hit in _hits("tests/orders.cy.ts", cypress_global)
    ] == ["tests/orders.cy.ts:3"]

    cypress_shared_label = (
        'import { externalSettings } from "./fixtures";\n'
        'describe("orders", () => {\n'
        '  it("checks row", () => {\n'
        '    const label = "Paid";\n'
        "    const cfg = { matchCase: false };\n"
        "    const settings = { contains: { matchCase: false } };\n"
        '    const fixtures = { shippingOptions: "Express" };\n'
        "    const { shippingOptions } = fixtures;\n"
        '    cy.contains("td:nth-child(2)", label);\n'
        '    cy.contains("td:nth-child(2)", shippingOptions);\n'
        '    cy.contains("li:nth-child(2)", cfg);\n'
        '    cy.contains("li:nth-child(2)", settings.contains);\n'
        '    cy.contains("li:nth-child(2)", externalSettings.contains);\n'
        "  });\n"
        "});\n"
    )
    assert [
        hit.split(" ")[0]
        for hit in _hits("tests/orders_label.cy.ts", cypress_shared_label)
    ] == [
        "tests/orders_label.cy.ts:9",
        "tests/orders_label.cy.ts:10",
    ]

    cheerio_unit = (
        'import { load } from "cheerio";\n'
        'const policy = load("<xml/>", { xml: true });\n'
        'policy.find("rule:nth-of-type(2)");\n'
        'const $ = load("<xml/>", { xml: true });\n'
        '$("invoice:nth-of-type(2)");\n'
    )
    assert _hits("tests/xml.test.ts", cheerio_unit) == []

    wdio_cheerio = (
        'import { load } from "cheerio";\n'
        'const $ = load("<div/>");\n'
        'describe("orders", () => {\n'
        '  it("opens", async () => {\n'
        "    await $$('tr:nth-child(2)');\n"
        "  });\n"
        "});\n"
    )
    assert [
        hit.split(" ")[0] for hit in _hits("test/specs/mixed.spec.ts", wdio_cheerio)
    ] == ["test/specs/mixed.spec.ts:5"]

    e2e_cheerio_load = (
        'import { load } from "cheerio";\n'
        'describe("orders", () => {\n'
        '  it("opens", async () => {\n'
        '    const doc = load("<div/>");\n'
        "    void doc;\n"
        "    await $('tr:nth-child(2)').click();\n"
        "    await $('table').$('tr:nth-child(2)').click();\n"
        "  });\n"
        '  it("parses fixture html", () => {\n'
        '    const $ = load("<div/>");\n'
        "    $('tr:nth-child(2)');\n"
        "  });\n"
        '  it("loops over fixture html", async () => {\n'
        "    for (const $ of fixtures.map((html) => load(html))) {\n"
        "      $('tr:nth-child(2)');\n"
        "    }\n"
        "    await $('tr:nth-child(2)').click();\n"
        "    await $('table').$('tr:nth-child(2)').click();\n"
        "  });\n"
        "});\n"
    )
    assert [
        hit.split(" ")[0]
        for hit in _hits("tests/e2e/orders_cheerio.spec.ts", e2e_cheerio_load)
    ] == [
        "tests/e2e/orders_cheerio.spec.ts:6",
        "tests/e2e/orders_cheerio.spec.ts:7",
        "tests/e2e/orders_cheerio.spec.ts:17",
        "tests/e2e/orders_cheerio.spec.ts:18",
    ]

    wdio_standalone = (
        'import { remote } from "webdriverio";\n'
        'test("standalone", async () => {\n'
        "  const session = await remote(config);\n"
        "  const $ = session.$.bind(session);\n"
        "  await $('tr:nth-child(2)').click();\n"
        "});\n"
    )
    assert [
        hit.split(" ")[0]
        for hit in _hits("test/specs/standalone.spec.ts", wdio_standalone)
    ] == ["test/specs/standalone.spec.ts:5"]

    xml_local_dollars = (
        "const xml = parse('<root/>');\n"
        "const $$ = selector => xml.querySelectorAll(selector);\n"
        '$$("invoice:nth-of-type(2)");\n'
    )
    assert _hits("tests/xml_output.test.ts", xml_local_dollars) == []

    wdio_globals = (
        'import { $, $$ } from "@wdio/globals";\n'
        'test("rows", async () => {\n'
        '  await $("tr:nth-child(2)").click();\n'
        '  await $$("li:nth-child(3)");\n'
        "});\n"
    )
    assert [
        hit.split(" ")[0] for hit in _hits("test/specs/globals.spec.ts", wdio_globals)
    ] == [
        "test/specs/globals.spec.ts:3",
        "test/specs/globals.spec.ts:4",
    ]

    commented_js_selector = (
        'import { test } from "@playwright/test";\n'
        'test("rows", async ({ page }) => {\n'
        "  await page.click(\n"
        "    `li:nth-child(\n"
        "      ${\n"
        "        // skip overview\n"
        "        rowIndex + 1\n"
        "      }\n"
        "    )`\n"
        "  );\n"
        "});\n"
    )
    assert [
        hit.split(" ")[0]
        for hit in _hits("tests/e2e/commented_js.spec.ts", commented_js_selector)
    ] == [
        "tests/e2e/commented_js.spec.ts:4",
        "tests/e2e/commented_js.spec.ts:5",
        "tests/e2e/commented_js.spec.ts:7",
        "tests/e2e/commented_js.spec.ts:8",
        "tests/e2e/commented_js.spec.ts:9",
    ]

    jquery_unit = (
        'import { JSDOM } from "jsdom";\n'
        'import $ from "jquery";\n'
        'test("dom", () => {\n'
        '  void JSDOM; $("li:nth-child(2)");\n'
        "});\n"
    )
    assert _hits("tests/dom.test.ts", jquery_unit) == []

    unit_ts = 'const selector = "li:nth-child(2)";\n'
    assert _hits("tests/parser.test.ts", unit_ts) == []

    sys.modules.pop("positional_selectors", None)
    clean_xpath_attr = (
        'import { expect, test } from "@playwright/test";\n'
        "// keep stable locators only\n"
        "const items = [1, 2];\n"
        'test("ok", async ({ page }) => {\n'
        '  await expect(page.locator("[data-xpath]")).toHaveText("Use XPATH to select nodes");\n'
        "  await page.evaluate(() => items[0]);\n"
        "});\n"
    )
    assert _hits("tests/e2e/clean_xpath_attr.spec.ts", clean_xpath_attr) == []
    assert "positional_selectors" not in sys.modules

    sys.modules.pop("positional_selector_js", None)
    locator_only = (
        'import { test } from "@playwright/test";\n'
        'test("row", async ({ page }) => {\n'
        '  await page.locator("tr:nth-child(2)").click();\n'
        "});\n"
    )
    assert [
        hit.split(" ")[0]
        for hit in _hits("tests/e2e/locator_only.spec.ts", locator_only)
    ] == ["tests/e2e/locator_only.spec.ts:3"]
    assert "positional_selector_js" not in sys.modules


@pytest.mark.parametrize(
    ("setup", "argument", "hits"),
    [
        ('const labels = { status: "Paid" }\nconst label = labels.status', "label", 1),
        ("const expectedCount = 1", "expectedCount + 1", 1),
        (
            (
                "type ContainsOptions = { matchCase?: boolean }\n"
                "const options: ContainsOptions & Record<string, unknown> "
                "= readContainsOptions()"
            ),
            "options",
            0,
        ),
    ],
)
def test_cypress_contains_distinguishes_local_content_and_options(
    setup: str, argument: str, hits: int
) -> None:
    spec = f'{setup}\ncy.contains("td:nth-child(2)", {argument})\n'
    assert len(_hits("tests/orders.cy.ts", spec)) == hits


def test_a_cheerio_member_alias_in_a_unit_test_passes() -> None:
    spec = (
        'import { load } from "cheerio";\n'
        'const fixture = { $: load("<invoice/>", { xml: true }) };\n'
        "const $ = fixture.$;\n"
        '$("invoice:nth-of-type(2)");\n'
    )
    assert _hits("tests/xml.test.ts", spec) == []


def test_a_local_attach_helper_is_not_a_webdriverio_selector() -> None:
    spec = (
        'import { load } from "cheerio";\n'
        "function attach(xml: string) { return load(xml, { xml: true }); }\n"
        'const $ = attach("<invoice/>");\n'
        '$("invoice:nth-of-type(2)");\n'
    )
    assert _hits("tests/xml.test.ts", spec) == []


def test_cypress_options_override_a_spread_content_property() -> None:
    spec = (
        'const defaults = { contains: "Paid" };\n'
        "function makeOptions() { return { matchCase: false }; }\n"
        "const settings = { ...defaults, contains: makeOptions() };\n"
        'cy.contains("li:nth-child(2)", settings.contains);\n'
    )
    assert _hits("tests/orders.cy.ts", spec) == []


@pytest.mark.parametrize(
    "setup",
    [
        (
            'import { load } from "cheerio";\n'
            "function attach(html: string) { return { $: load(html) }; }\n"
            'const session = attach("<table></table>");\n'
        ),
        (
            'import { load } from "cheerio";\n'
            'import { remote } from "webdriverio";\n'
            "const session = await remote(config);\n"
            'it("checks the fixture", () => {\n'
            'const session = { $: load("<table></table>") };\n'
        ),
    ],
)
def test_fixture_member_aliases_are_not_webdriverio_selectors(setup: str) -> None:
    lookup = 'const $ = session.$;\n$("tr:nth-child(2)");\n'
    suffix = "});\n" if "webdriverio" in setup else ""
    assert _hits("test/specs/orders.spec.ts", setup + lookup + suffix) == []


@pytest.mark.parametrize(
    ("setup", "override"),
    [
        (
            "function makeOverrides() { return { contains: { matchCase: false } }; }",
            "...makeOverrides()",
        ),
        ('import { contains } from "./fixtures";', "contains"),
    ],
)
def test_cypress_unknown_overrides_clear_spread_content(
    setup: str, override: str
) -> None:
    spec = (
        f"{setup}\n"
        'const defaults = { contains: "Paid" };\n'
        f"const settings = {{ ...defaults, {override} }};\n"
        'cy.contains("li:nth-child(2)", settings.contains);\n'
    )
    assert _hits("tests/orders.cy.ts", spec) == []


def test_loop_binding_covers_an_unbraced_conditional_body() -> None:
    spec = (
        'import { load } from "cheerio";\n'
        'it("checks fixture then browser rows", async () => {\n'
        "  for (const $ of fixtures.map((html) => load(html)))\n"
        "    if (includeFixture)\n"
        '      $("tr:nth-child(2)");\n'
        '  await $("tr:nth-child(3)").click();\n'
        "});\n"
    )
    assert [hit.split(" ")[0] for hit in _hits("test/specs/orders.spec.ts", spec)] == [
        "test/specs/orders.spec.ts:6"
    ]


def test_stable_selectors_skip_js_binding_resolution() -> None:
    sys.modules.pop("positional_selector_js", None)
    wdio = (
        'import { $, $$ } from "@wdio/globals";\n'
        'const fixturePath = path.join(__dirname, "table.html");\n'
        """await $('[data-testid="table"]').$('[data-testid="save"]').click();\n"""
    )
    cypress = (
        'const fixturePath = path.join(__dirname, "table.html");\n'
        'const label = "Save";\n'
        'cy.contains("button", label).click();\n'
    )
    assert _hits("test/specs/orders.spec.ts", wdio) == []
    assert _hits("tests/orders.cy.ts", cypress) == []
    assert "positional_selector_js" not in sys.modules


def test_indexed_xpath_fails_and_urls_or_unindexed_xpath_pass() -> None:
    ui_py = (
        "from playwright.sync_api import Page\n"
        "def test_table(page: Page) -> None:\n"
        '    page.locator("xpath=ancestor::section[1]").click()\n'
        '    page.locator("//table//tr[2]/td").click()\n'
        '    page.locator("(//button)[1]").click()\n'
        "    page.locator(\n"
        '        """xpath=//tr\n'
        "        [\n"
        "          2\n"
        '        ]"""\n'
        "    ).click()\n"
        '    page.goto("https://example.com/items[1]")\n'
        '    page.goto("//cdn.example.test/reports/Q4[1].pdf")\n'
        "    page.locator(\"xpath=//input[@name='items[1]']\").click()\n"
        "    page.locator(\"xpath=//section[@data-testid='orders']\").click()\n"
        '    driver.find_element(By.XPATH, "//tr[2]")\n'
        '    table.find_element(By.XPATH, ".//tr[2]")\n'
        '    table.find_element(By.XPATH, "./tbody/tr[2]")\n'
        "    page.locator(\n"
        '        "xpath=//tr["\n'
        '        "2]"\n'
        "    ).click()\n"
        '    driver.find_element(By.LINK_TEXT, "li:nth-child(2)")\n'
        '    # page.locator("//div[1]")\n'
    )
    found = _hits("tests/e2e/test_orders.py", ui_py)
    assert [hit.split(" ")[0] for hit in found] == [
        "tests/e2e/test_orders.py:3",
        "tests/e2e/test_orders.py:4",
        "tests/e2e/test_orders.py:5",
        "tests/e2e/test_orders.py:8",
        "tests/e2e/test_orders.py:9",
        "tests/e2e/test_orders.py:10",
        "tests/e2e/test_orders.py:16",
        "tests/e2e/test_orders.py:17",
        "tests/e2e/test_orders.py:18",
        "tests/e2e/test_orders.py:20",
        "tests/e2e/test_orders.py:21",
    ]
    assert all("indexed XPath" in hit for hit in found)

    dom_eval = "document.evaluate(\n  `\n//tr[2]`,\n  document, null, 0, null\n);\n"
    assert [hit.split(" ")[0] for hit in _hits("tests/e2e/eval.spec.ts", dom_eval)] == [
        "tests/e2e/eval.spec.ts:3"
    ]

    rel_dom_eval = (
        'import { test } from "@playwright/test";\n'
        'test("table", async ({ page }) => {\n'
        "  await page.evaluate((table) =>\n"
        '    document.evaluate("./tbody/tr[2]", table, null, 0, null),\n'
        "  );\n"
        "});\n"
    )
    assert [
        hit.split(" ")[0] for hit in _hits("tests/e2e/rel_eval.spec.ts", rel_dom_eval)
    ] == ["tests/e2e/rel_eval.spec.ts:4"]

    py_commented_xpath = (
        "def test_table(page) -> None:\n"
        "    page.locator(\n"
        '        "xpath=//tr["\n'
        "        # Skip the overview row\n"
        '        "2]"\n'
        "    ).click()\n"
    )
    assert [
        hit.split(" ")[0]
        for hit in _hits("tests/e2e/test_commented_xpath.py", py_commented_xpath)
    ] == [
        "tests/e2e/test_commented_xpath.py:3",
        "tests/e2e/test_commented_xpath.py:5",
    ]

    rel_literal = (
        "def test_rel(table) -> None:\n"
        '    table.find_element("xpath", "./tbody/tr[2]")\n'
    )
    assert [hit.split(" ")[0] for hit in _hits("tests/test_rel.py", rel_literal)] == [
        "tests/test_rel.py:2"
    ]

    rel_const = (
        "from helpers import XPATH\n"
        "def test_rel(table) -> None:\n"
        '    table.find_element(XPATH, "./tbody/tr[2]")\n'
    )
    assert [
        hit.split(" ")[0] for hit in _hits("tests/test_rel_const.py", rel_const)
    ] == ["tests/test_rel_const.py:3"]

    lxml_unit = (
        "from lxml import etree\n"
        "def test_xml() -> None:\n"
        '    root = etree.fromstring(b"<a/>")\n'
        '    assert root.xpath("//invoice[1]") == []\n'
    )
    assert _hits("tests/test_xml.py", lxml_unit) == []


def test_hashed_css_module_selectors_fail_and_bem_classes_pass() -> None:
    ui_tsx = (
        'import { render } from "@testing-library/react";\n'
        'test("card", () => {\n'
        "  const { container } = render(<div />);\n"
        '  container.querySelector(".Button_root__a1b2c");\n'
        '  container.querySelector("button.Button_root__QmZkp");\n'
        '  container.querySelector(".Card_card_title__a1b2c");\n'
        '  container.querySelector("div > ._card_9f8e7_14");\n'
        '  container.querySelector(".dialog._card_qmzpk_14");\n'
        '  container.querySelector("._Card_9f8e7_14");\n'
        '  container.querySelector("._card_title_9f8e7_14");\n'
        '  container.querySelector(".dd-hero__actions a");\n'
        '  container.querySelector(".grid__column-12");\n'
        "  container.querySelector(\"[data-testid='submit']\");\n"
        '  const mutmut = "shop.price.x_discount__mutmut_1";\n'
        "  void mutmut;\n"
        "});\n"
    )
    found = _hits("tests/card.test.tsx", ui_tsx)
    assert [hit.split(" ")[0] for hit in found] == [
        "tests/card.test.tsx:4",
        "tests/card.test.tsx:5",
        "tests/card.test.tsx:6",
        "tests/card.test.tsx:7",
        "tests/card.test.tsx:8",
        "tests/card.test.tsx:9",
        "tests/card.test.tsx:10",
    ]
    assert all("hashed CSS-module class" in hit for hit in found)


def test_coordinate_clicks_fail_and_semantic_locators_pass() -> None:
    ui_ts = (
        'import { test } from "@playwright/test";\n'
        'test("click", async ({ page }) => {\n'
        "  await page.mouse.click(120, 45);\n"
        "  const { mouse } = page;\n"
        "  await mouse.click(15, 25);\n"
        "  await page.mouse\n"
        "    .click(220, 45);\n"
        "  await page.mouse.click(\n"
        "    canvasLeft +\n"
        "    /* comment on its own line */\n"
        "    120,\n"
        "    // y\n"
        "    45,\n"
        "  );\n"
        '  const mouseTab = page.getByRole("tab", { name: "Mouse" });\n'
        "  await mouseTab.click();\n"
        '  const note = "page.mouse.click(10, 20)";\n'
        "  // page.mouse.click(10, 20)\n"
        '  await page.getByLabel("Email").click();\n'
        "  void note;\n"
        "});\n"
    )
    ts_found = _hits("tests/e2e/login.spec.ts", ui_ts)
    assert [hit.split(" ")[0] for hit in ts_found] == [
        "tests/e2e/login.spec.ts:3",
        "tests/e2e/login.spec.ts:5",
        "tests/e2e/login.spec.ts:7",
        "tests/e2e/login.spec.ts:9",
        "tests/e2e/login.spec.ts:11",
        "tests/e2e/login.spec.ts:13",
    ]
    assert all("mouse.click" in hit for hit in ts_found)

    kw_mouse_py = (
        "def test_kw(tab) -> None:\n"
        "    tab.mouse.click(\n"
        '        button="left",\n'
        "        x=120,\n"
        "        y=45,\n"
        "    )\n"
    )
    assert [
        hit.split(" ")[0] for hit in _hits("tests/test_canvas.py", kw_mouse_py)
    ] == [
        "tests/test_canvas.py:4",
        "tests/test_canvas.py:5",
    ]

    semantic_mouse = (
        'import { test } from "@playwright/test";\n'
        'test("tab", async ({ page }) => {\n'
        '  const mouse = page.getByRole("tab", { name: "Mouse" });\n'
        "  await mouse.click();\n"
        "});\n"
    )
    assert _hits("tests/e2e/tab.spec.ts", semantic_mouse) == []

    fixture_mouse = "def test_draw(tab) -> None:\n    tab.mouse.click(120, 45)\n"
    assert [
        hit.split(" ")[0] for hit in _hits("tests/test_canvas.py", fixture_mouse)
    ] == ["tests/test_canvas.py:2"]

    multiline_comment_click = (
        'import { test } from "@playwright/test";\n'
        'test("click", async ({ page }) => {\n'
        "  await page.mouse.click(\n"
        "    canvasLeft + /*\n"
        "      offset from left\n"
        "    */ 120,\n"
        "    45,\n"
        "  );\n"
        "});\n"
    )
    assert [
        hit.split(" ")[0]
        for hit in _hits("tests/e2e/multiline_comment.spec.ts", multiline_comment_click)
    ] == [
        "tests/e2e/multiline_comment.spec.ts:4",
        "tests/e2e/multiline_comment.spec.ts:6",
        "tests/e2e/multiline_comment.spec.ts:7",
    ]

    ui_dart = (
        "import 'package:flutter_test/flutter_test.dart';\n"
        "void main() {\n"
        "  testWidgets('tap', (tester) async {\n"
        "    await tester.tapAt(const Offset(120, 45));\n"
        "    await tester.tapAt(Offset(10, 20));\n"
        "    await tester.tapAt(\n"
        "      const Offset(\n"
        "        30,\n"
        "        40,\n"
        "      ),\n"
        "    );\n"
        "    // await tester.tapAt(const Offset(1, 2));\n"
        "    await tester.tap(find.byKey(const Key('save')));\n"
        "  });\n"
        "}\n"
    )
    dart_found = _hits("test/widget/login_test.dart", ui_dart)
    assert [hit.split(" ")[0] for hit in dart_found] == [
        "test/widget/login_test.dart:4",
        "test/widget/login_test.dart:5",
        "test/widget/login_test.dart:8",
        "test/widget/login_test.dart:9",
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
