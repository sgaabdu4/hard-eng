"""Positional selectors in dollar calls, Cypress `contains` and XPath aliases (#924)."""

import pytest
from test_positional_selectors import _hits

NTH = "li:nth-child(2)"
TAIL = "use a role and accessible name, a label or a data attribute"


def spec(line: str) -> list[str]:
    return _hits(
        "tests/e2e/rows.spec.ts",
        'import { test } from "@playwright/test";\n'
        'test("row", async ({ page }) => {\n'
        f"  {line}\n"
        "});\n",
    )


def cypress(line: str) -> list[str]:
    return _hits("cypress/e2e/rows.cy.js", f'it("row", () => {{\n  {line}\n}});\n')


def python(line: str) -> list[str]:
    return _hits(
        "tests/e2e/test_rows.py", f"def test_row(driver) -> None:\n    {line}\n"
    )


def finding(name: str, line: int, label: str) -> str:
    return f"{name}:{line} uses a positional selector ({label}): {TAIL}"


@pytest.mark.parametrize(
    "call",
    [
        f"await page.$('{NTH}');",
        f"await page.$$('{NTH}');",
        f"await page.$eval('{NTH}', (row) => row.id);",
        f"await page.$$eval<string>('{NTH}', (rows) => rows.length);",
        f"await adminPage.$('{NTH}');",
        f"await frame.$('{NTH}');",
        f"await browser.$('{NTH}');",
        f"await browser.$$(`{NTH}`);",
        f"cy.$$('{NTH}');",
        f"Cypress.$('{NTH}');",
        f"await page?.$('{NTH}');",
        f"await page?.$$eval('{NTH}', (rows) => rows.length);",
    ],
)
def test_a_dollar_call_fails_only_with_a_position(call: str) -> None:
    assert spec(call) == [finding("tests/e2e/rows.spec.ts", 3, "nth-child")]
    assert spec(call.replace(NTH, ".name")) == []
    assert spec(call.replace(NTH, '[data-row="li:nth-child(2)"]')) == []


@pytest.mark.parametrize(
    "line",
    [
        f"$('{NTH}').addClass('on');",
        f"jQuery('{NTH}').addClass('on');",
        f"await page.$eval('.name', (row, text) => row.id === text, '{NTH}');",
        f"const note = \"page.$('{NTH}')\";",
        f"// page.$('{NTH}')",
        f"money.$('{NTH}');",
    ],
)
def test_a_dollar_that_is_no_page_call_with_a_position_passes(line: str) -> None:
    assert spec(line) == []


@pytest.mark.parametrize(
    "call",
    [
        f"cy.contains('{NTH}', 'Save');",
        f"cy.contains('{NTH}', /Save/);",
        f"cy.contains('{NTH}', name, {{ timeout: 1000 }});",
        f"cy.get('ul').contains('{NTH}', 'Save');",
    ],
)
def test_cypress_contains_fails_only_for_a_positional_selector_argument(
    call: str,
) -> None:
    assert cypress(call) == [finding("cypress/e2e/rows.cy.js", 2, "nth-child")]
    assert cypress(call.replace(NTH, "li")) == []


@pytest.mark.parametrize(
    "line",
    [
        "cy.contains('Save');",
        f"cy.contains('{NTH}');",
        f"cy.contains('{NTH}', {{ timeout: 1000 }});",
        f"cy.contains('li', '{NTH}');",
        "cy.get('ul').contains('Save');",
        "expect(row.classList.contains('Button_root__a1b2c')).to.equal(true);",
    ],
)
def test_cypress_contains_with_a_text_passes(line: str) -> None:
    assert cypress(line) == []


@pytest.mark.parametrize(
    "call",
    [
        "await page.$x('//tr[2]');",
        "await page.$x('./td[2]');",
        "await page.waitForXPath('//tr[2]');",
        "await page.waitForSelector('xpath///tr[2]');",
        "await page.$('xpath/.//tr[2]');",
        "await page.$('::-p-xpath(//tr[2])');",
        "await row.findElement('xpath', './td[2]');",
        "await driver.findElement({ xpath: '//tr[2]' });",
        "await row.findElements({ xpath: './td[2]' });",
        "await driver.findElement({ \"xpath\": '//tr[2]' });",
        "await driver.findElement({ 'xpath': '//tr[2]' });",
        "await driver.findElement({ using: 'xpath', value: '//tr[2]' });",
        "await driver.findElements({ value: './td[2]', 'using': 'xpath' });",
    ],
)
def test_an_xpath_alias_fails_only_with_an_index(call: str) -> None:
    assert spec(call) == [finding("tests/e2e/rows.spec.ts", 3, "indexed XPath")]
    assert spec(call.replace("[2]", "[@id]")) == []


def test_an_xpath_alias_of_cypress_and_python_fails_only_with_an_index() -> None:
    for path in ("//tr[2]", "./td[2]"):
        named = path.replace("[2]", "[@id]")
        assert cypress(f"cy.xpath('{path}');") == [
            finding("cypress/e2e/rows.cy.js", 2, "indexed XPath")
        ]
        assert cypress(f"cy.xpath('{named}');") == []
        for call in ("find_element_by_xpath", "find_elements_by_xpath"):
            assert python(f"driver.{call}('{path}')") == [
                finding("tests/e2e/test_rows.py", 2, "indexed XPath")
            ]
            assert python(f"driver.{call}('{named}')") == []


PLAIN_CLASSES = (".main_nav__items", ".mui_button__label", ".card_title__primary")
HASHED_CLASSES = (".Button_root__a1b2_c", ".nav_item__xYzAb", "._row_a1b2c_12")


@pytest.mark.parametrize("name", PLAIN_CLASSES)
def test_a_plain_class_with_two_underscores_passes_in_the_new_calls(name: str) -> None:
    assert spec(f"await page.$('{name}');") == []
    assert spec(f"await page.$$eval('ul {name} li', (rows) => rows.length);") == []
    assert cypress(f"cy.contains('{name}', 'Save');") == []
    assert cypress(f"cy.$$('{name}');") == []


@pytest.mark.parametrize("name", HASHED_CLASSES)
def test_a_hashed_class_fails_in_the_new_calls(name: str) -> None:
    label = "hashed CSS-module class"
    assert spec(f"await page.$('{name}');") == [
        finding("tests/e2e/rows.spec.ts", 3, label)
    ]
    assert cypress(f"cy.contains('{name}', 'Save');") == [
        finding("cypress/e2e/rows.cy.js", 2, label)
    ]


@pytest.mark.parametrize("name", PLAIN_CLASSES + HASHED_CLASSES)
def test_the_calls_of_before_keep_their_result_for_each_class(name: str) -> None:
    label = "hashed CSS-module class"
    assert spec(f"await page.locator('{name}').focus();") == [
        finding("tests/e2e/rows.spec.ts", 3, label)
    ]
    assert cypress(f"cy.get('{name}');") == [
        finding("cypress/e2e/rows.cy.js", 2, label)
    ]


WDIO_IMPORTS = (
    'import { $, $$ } from "@wdio/globals";',
    'import { remote } from "webdriverio";',
    "const { browser } = require('@wdio/globals');",
    'const wdio = await import("webdriverio");',
)


def wdio(line: str, head: str = WDIO_IMPORTS[0]) -> list[str]:
    return _hits(
        "tests/e2e/rows.e2e.ts",
        f'{head}\nit("row", async () => {{\n  {line}\n}});\n',
    )


@pytest.mark.parametrize("head", WDIO_IMPORTS)
@pytest.mark.parametrize(
    "call",
    [
        f"await $('{NTH}').click();",
        f"await $$(`{NTH}`);",
        f"const rows = [...$$('{NTH}')];",
        f"await $<boolean>('{NTH}');",
    ],
)
def test_a_bare_dollar_of_webdriverio_fails_with_a_position(
    head: str, call: str
) -> None:
    assert wdio(call, head) == [finding("tests/e2e/rows.e2e.ts", 3, "nth-child")]
    assert wdio(call.replace(NTH, ".name"), head) == []


def test_a_bare_dollar_of_webdriverio_reads_an_indexed_xpath() -> None:
    assert wdio("await $('//tr[2]');") == [
        finding("tests/e2e/rows.e2e.ts", 3, "indexed XPath")
    ]
    assert wdio("await $('//tr[@id]');") == []


@pytest.mark.parametrize(
    "head",
    [
        'import { test } from "@playwright/test";',
        'import $ from "jquery";',
        'import { expect } from "expect-webdriverio";',
        'import type { Config } from "@wdio/types";',
        'import type { Browser } from "webdriverio";',
        'import type Wdio from "webdriverio";',
        'import { type Browser, type Element as Row } from "webdriverio";',
        'export type { Browser } from "webdriverio";',
        'import  type  { Browser } from "webdriverio";',
        'import { type Browser /* one */ } from "webdriverio";',
        'import {} from "webdriverio";',
        'import "webdriverio";',
        'setup(require("webdriverio"));',
        'let one: import("webdriverio").Browser;',
        'type Wdio = typeof import("webdriverio");',
        '/// <reference types="@wdio/globals/types" />',
        "// import { $ } from '@wdio/globals';",
        "const note = \"import { $ } from '@wdio/globals'\";",
        "const note = `require('webdriverio')`;",
    ],
)
def test_a_bare_dollar_with_no_webdriverio_import_passes(head: str) -> None:
    assert wdio(f"$('{NTH}').addClass('on');", head) == []


@pytest.mark.parametrize(
    "bound",
    [
        'import $ from "jquery";',
        'import * as $ from "jquery";',
        'import { load as $ } from "cheerio";',
        "const $ = cheerio.load(html);",
        "let $ = require('jquery');",
        "const { $ } = helpers;",
        "function $(name) { return document.querySelector(name); }",
        "rows.each(($) => $('tr'));",
        "$.ajax('/x');",
        "const $$ = window.$$;",
        'import "jquery";',
        "declare const list: JQuery;",
        "await browser.execute(hideRows, 1);",
        "await browser.addInitScript(hideRows);",
    ],
)
def test_a_dollar_that_the_file_binds_itself_is_not_read_as_webdriverio(
    bound: str,
) -> None:
    head = 'import { remote } from "webdriverio";'
    assert wdio(f"$('{NTH}').addClass('on');", f"{head} {bound}") == []


@pytest.mark.parametrize(
    "head",
    [
        'import { browser, $, $$ } from "@wdio/globals";',
        'import { $ as $, type Browser } from "@wdio/globals";',
        "const { $, $$ } = require('@wdio/globals');",
        "const { $ } = await import('@wdio/globals');",
        'import type { Browser } from "webdriverio"; import { $ } from "@wdio/globals";',
        'import { remote } from "webdriverio"; const cost = `$${sum}`; const end = /x$/;',
        'import wdio, { type Browser } from "webdriverio";',
    ],
)
def test_a_dollar_of_webdriverio_itself_is_read(head: str) -> None:
    assert wdio(f"await $('{NTH}').click();", head) == [
        finding("tests/e2e/rows.e2e.ts", 3, "nth-child")
    ]


@pytest.mark.parametrize(
    "head",
    [
        'const $ = require("jquery"), { remote } = require("webdriverio");',
        'const { remote } = require("webdriverio"), $ = require("cheerio");',
        'import $ from "./rows"; import "webdriverio";',
        'import $ from "./rows"; await import("webdriverio");',
        'import $ from "./rows"; setup(require("webdriverio"));',
        'import $ from "./rows"; import { remote } from "webdriverio";',
    ],
)
def test_a_dollar_bound_beside_a_webdriverio_import_is_not_read(head: str) -> None:
    assert wdio(f"$('{NTH}').addClass('on');", head) == []


@pytest.mark.parametrize(
    "call",
    [
        "browser.execute",
        "browser.executeAsync",
        "browser.execute<void, []>",
        "browser?.execute?.",
        "browser.execute<string, [(row: string) => void]>",
        "browser.addInitScript",
        "page.evaluate",
    ],
)
def test_a_dollar_in_a_script_of_the_page_is_not_read_as_webdriverio(call: str) -> None:
    script = f"await {call}(() => {{ $('{NTH}').hide(); }})"
    assert wdio(f"{script};") == []
    assert wdio(f"{script}; await $('{NTH}').click();") == [
        finding("tests/e2e/rows.e2e.ts", 3, "nth-child")
    ]


@pytest.mark.parametrize(
    "line",
    [
        f"await run(\"echo $('{NTH}')\");",
        f"// $('{NTH}')",
        f"await element.$('{NTH}');",
        f"const text = `${{'{NTH}'}}`;",
        f"my$('{NTH}');",
    ],
)
def test_a_dollar_that_is_no_bare_call_passes_beside_webdriverio(line: str) -> None:
    assert wdio(line) == []
