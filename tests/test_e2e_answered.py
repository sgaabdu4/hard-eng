"""An account change that an E2E test answers itself needs no restore; one that can reach the service does (#1715)."""

import subprocess
import sys

import e2e_answered
import pytest
from conftest import SOURCE
from e2e_accounts import hosted_spec_hits

FULFILL = "(route) => route.fulfill({ status: 200 })"
ROUTE = f'await page.route("**/api/password", {FULFILL});'
CHANGE = 'await page.getByLabel("New password").fill("tmp");'
REVOKE = 'await page.getByRole("button", { name: "Revoke all sessions" }).click();'
ROLE = 'await page.getByRole("button", { name: "Change role" }).click();'
PY_FULFILL = "lambda route: route.fulfill(status=200)"
PY_ROUTE = f'page.route("**/api/password", {PY_FULFILL})'
PY_CHANGE = 'page.get_by_label("New password").fill("tmp")'
PY_CHAIN = (
    '(\n        page.get_by_role("form")\n        .get_by_label("New password")\n'
    '        .fill("tmp")\n    )'
)


def js(*lines: str, takes: str = "{ page }") -> str:
    body = "".join(f"  {line}\n" for line in lines)
    return (
        'import { test } from "@playwright/test";\n'
        f'test("account", async ({takes}) => {{\n{body}}});\n'
    )


def py(*lines: str, takes: str = "page: Page", kind: str = "def") -> str:
    body = "".join(f"    {line}\n" for line in lines)
    return f"import playwright\n{kind} test_account({takes}) -> None:\n{body}"


def hits(text: str, spec: str = "") -> list[str]:
    plain = "e2e/test_account.py" if "def test_" in text else "e2e/account.spec.ts"
    name = spec or plain
    found = hosted_spec_hits({name: text}, hosted_all=True, hosted_dirs=set())
    for hit in found:
        assert hit.startswith(f"{name}:")
        assert hit.endswith(
            " in a hosted E2E spec without restoring it in finally, afterEach or afterAll"
        )
    return [
        hit.removeprefix(f"{name}:").partition(" in a hosted E2E spec")[0]
        for hit in found
    ]


ANSWERED = {
    "route before the change": js(ROUTE, 'await page.goto("/account");', CHANGE),
    "route of the context": js(
        ROUTE.replace("page.", "context."), CHANGE, takes="{ page, context }"
    ),
    "handler with a block": js(
        'await page.route("**/account/change-password", async (route) => {\n'
        '    await route.fulfill({ json: { say: "continue();" } });\n'
        "  });",
        CHANGE,
    ),
    "a reply that the test waits for": js(
        ROUTE,
        'const saved = page.waitForResponse("**/api/password");',
        CHANGE,
        "const response = await saved;",
        'await expect(page).toHaveURL("/account");',
    ),
    "each request": js(f'await page.route("**/*", {FULFILL});', CHANGE),
    "two answered requests": js(
        f'await page.route("**/api/user", {FULFILL});', ROUTE, CHANGE
    ),
    "locator in a name": js(
        ROUTE,
        'const field = page.getByLabel("New password");',
        'await field.fill("x");',
    ),
    "role": js(
        f'await page.route("**/api/users/7/role", {FULFILL});',
        ROLE,
    ),
    "session": js(
        f'await page.route("**/api/auth/logout", {FULFILL});',
        'await page.getByRole("button", { name: "Sign out everywhere" }).click();',
    ),
    "sessions after a change word": js(
        f'await page.route("**/api/revoke-sessions", {FULFILL});', REVOKE
    ),
    "no semicolons": js(
        'await page.goto("/account")',
        f'await page.route("**/api/user", {FULFILL})',
        ROUTE.removesuffix(";"),
        CHANGE.removesuffix(";"),
        'await expect(page).toHaveURL("/account")',
    ),
    "no semicolons and a handler with a block": js(
        'await page.route("**/api/password", async (route) => {\n'
        "    await route.fulfill({ status: 200 })\n"
        "  })",
        CHANGE.removesuffix(";"),
    ),
    "a chain with each call on its own line": js(
        ROUTE,
        'await page\n    .getByRole("form", {\n      name: "Your (new) account",\n    })',
        '  .getByLabel("New password")\n    .fill("tmp");',
    ),
    "a chain that starts on the line of the page": js(
        ROUTE,
        'await page.getByRole("form")\n    .getByLabel("New password")\n    .fill("tmp");',
    ),
    **{
        f"no semicolon after {line}": js(
            line, ROUTE.removesuffix(";"), CHANGE.removesuffix(";")
        )
        for line in (
            'const next = "tmp"',
            "const next = `tmp`",
            "const next = 5",
            "const next = other.name",
            "const next = [1]",
            "let next",
        )
    },
    "python lambda": py(PY_ROUTE, 'page.goto("/account")', PY_CHANGE),
    "python function": py(
        "def answer(route: Route) -> None:\n        route.fulfill(status=200)",
        'page.route("**/api/password", answer)',
        PY_CHANGE,
    ),
    "python async": py(f"await {PY_ROUTE}", f"await {PY_CHANGE}", kind="async def"),
    "python locator in a name": py(
        PY_ROUTE, 'field = page.get_by_label("New password")', 'field.fill("x")'
    ),
    "python chain in brackets": py(PY_ROUTE, PY_CHAIN),
    "python async chain in brackets": py(
        f"await {PY_ROUTE}", f"await {PY_CHAIN}", kind="async def"
    ),
}
REAL = {
    "no route": js(CHANGE),
    "a chain of another object": js(
        ROUTE,
        'await other\n    .getByRole("form")\n    .getByLabel("New password")\n    .fill("tmp");',
    ),
    "a chain on what a call with the page gives": js(
        ROUTE,
        'await other(page.url())\n    .getByLabel("New password")\n    .fill("tmp");',
    ),
    "python chain of another object": py(PY_ROUTE, PY_CHAIN.replace("page.", "other.")),
    **{
        f"an open line before the route: {line}": js(line, ROUTE, CHANGE)
        for line in (
            "ready &&",
            "const next =",
            'if (next === "tmp")',
            "if (next) other()\n  else",
            "const next = async () =>",
            "typeof",
            'const next = "tmp" +',
        )
    },
    "route after the change": js(CHANGE, ROUTE),
    "another address": js(f'await page.route("**/api/user", {FULFILL});', CHANGE),
    "a part of the address": js(
        f'await page.route("**/api/password/hints", {FULFILL});', CHANGE
    ),
    "a forgot-password mail": js(
        f'await page.route("**/forgot-password", {FULFILL});', CHANGE
    ),
    "a built address": js(f"await page.route(`${{api}}/password`, {FULFILL});", CHANGE),
    "a regular expression": js(f"await page.route(/password/, {FULFILL});", CHANGE),
    "route.continue": js(
        ROUTE.replace("fulfill({ status: 200 })", "continue()"), CHANGE
    ),
    "route.fallback": js(
        ROUTE.replace("fulfill({ status: 200 })", "fallback()"), CHANGE
    ),
    "a condition": js(
        'await page.route("**/api/password", async (route) => {\n'
        "    if (ready) await route.fulfill({ status: 200 });\n"
        "    else await route.continue();\n"
        "  });",
        CHANGE,
    ),
    "a condition with no other act": js(
        'await page.route("**/api/password", async (route) => {\n'
        "    if (ready) await route.fulfill({ status: 200 });\n"
        "  });",
        CHANGE,
    ),
    "the real reply": js(
        'await page.route("**/api/password", async (route) => {\n'
        "    await route.fulfill({ response: await route.fetch() });\n"
        "  });",
        CHANGE,
    ),
    "a handler from elsewhere": js(
        'await page.route("**/api/password", answer);', CHANGE
    ),
    "a second route that the check cannot read": js(
        ROUTE, 'await page.route("**/api/**", answer);', CHANGE
    ),
    "a number of times": js(
        f'await page.route("**/api/password", {FULFILL}, {{ times: 1 }});', CHANGE
    ),
    "a route in a block": js(f"if (ready) {{ {ROUTE} }}", CHANGE),
    "a route in a bare condition": js(f"if (ready) {ROUTE}", CHANGE),
    "a route after a bare condition on its own line": js(
        f"if (ready)\n    {ROUTE.removesuffix(';')}", CHANGE.removesuffix(";")
    ),
    "a route after an open expression": js(
        f"ready &&\n    {ROUTE.removesuffix(';')}", CHANGE.removesuffix(";")
    ),
    "a test with a details argument": js(ROUTE, CHANGE).replace(
        '"account", ', '"account", { tag: "@slow" }, '
    ),
    "a route with no await": js(ROUTE.removeprefix("await "), CHANGE),
    "a route that ends": js(ROUTE, 'await page.unroute("**/api/password");', CHANGE),
    "a second real request": js(
        ROUTE, CHANGE, 'await page.request.put("/api/password", { data });'
    ),
    "a request fixture": js(ROUTE, CHANGE, takes="{ page, request }"),
    "a page of another fixture": js(
        ROUTE, CHANGE.replace("page.", "admin."), takes="{ page, admin }"
    ),
    "a page from outside": js(ROUTE, CHANGE.replace("page.", "adminPage.")),
    "a new page": js(
        ROUTE,
        "const other = await context.newPage();",
        CHANGE,
        takes="{ page, context }",
    ),
    "a page of a loop": js(
        ROUTE, f"for (const page of others) {{ {CHANGE} }}", takes="{ page, context }"
    ),
    "a page that a helper gets": js(ROUTE, "await openAccount(page);", CHANGE),
    "a name that a loop sets again": js(
        ROUTE,
        'const field = page.getByLabel("New password");',
        'for (const field of others) { await field.fill("x"); }',
    ),
    "a name of another page": js(
        ROUTE,
        'const field = other.getByLabel("New password");',
        'await field.fill("x");',
    ),
    "an admin client": js(ROUTE, 'await auth.updatePassword("old", "tmp");'),
    "a route in a hook": (
        'import { test } from "@playwright/test";\n'
        f"test.beforeEach(async ({{ page }}) => {{\n  {ROUTE}\n}});\n"
        f'test("account", async ({{ page }}) => {{\n  {CHANGE}\n}});\n'
    ),
    "a route in another test": js(ROUTE)
    + f'test("second", async ({{ page }}) => {{\n  {CHANGE}\n}});\n',
    "a route in a comment": js(f"// {ROUTE}", CHANGE),
    "cypress": (
        'it("account", () => {\n'
        '  cy.intercept("PUT", "/api/password", { statusCode: 200 });\n'
        '  cy.get("[name=new-password]").type("tmp");\n'
        "});\n"
    ),
    "python route after the change": py(PY_CHANGE, PY_ROUTE),
    "python another address": py(PY_ROUTE.replace("password", "user"), PY_CHANGE),
    "python continue": py(
        PY_ROUTE.replace("fulfill(status=200)", "continue_()"), PY_CHANGE
    ),
    "python fallback": py(
        PY_ROUTE.replace("fulfill(status=200)", "fallback()"), PY_CHANGE
    ),
    "python real reply": py(
        PY_ROUTE.replace("status=200", "response=route.fetch()"), PY_CHANGE
    ),
    "python handler from elsewhere": py(
        'page.route("**/api/password", answer)', PY_CHANGE
    ),
    "python handler with a condition": py(
        "def answer(route: Route) -> None:\n"
        "        if ready:\n            route.fulfill(status=200)",
        'page.route("**/api/password", answer)',
        PY_CHANGE,
    ),
    "python number of times": py(PY_ROUTE.removesuffix(")") + ", times=1)", PY_CHANGE),
    "python route in a block": py(f"if ready:\n        {PY_ROUTE}", PY_CHANGE),
    "python async with no await": py(PY_ROUTE, f"await {PY_CHANGE}", kind="async def"),
    "python second real request": py(
        PY_ROUTE, PY_CHANGE, 'page.request.put("/api/password", data={})'
    ),
    "python request fixture": py(
        PY_ROUTE, PY_CHANGE, takes="page: Page, api_request_context: Api"
    ),
    "python page from outside": py(PY_ROUTE, PY_CHANGE.replace("page.", "admin_page.")),
    "python new page": py(
        PY_ROUTE, "page = context.new_page()", PY_CHANGE, takes="page, context"
    ),
    "python admin client": py(PY_ROUTE, 'auth.update_password("staff", "tmp")'),
}
READS = {
    "a faked session read": ("session", "auth/session", REVOKE),
    "a faked session read before a sign-out": (
        "session",
        "auth/session",
        REVOKE.replace("Revoke all sessions", "Sign out everywhere"),
    ),
    "a faked session list": ("session", "sessions", REVOKE),
    "a faked logout before a revoke": ("session", "auth/logout", REVOKE),
    "a faked signout before a revoke": ("session", "signout", REVOKE),
    "a faked revoke before a sign-out": (
        "session",
        "revoke-sessions",
        REVOKE.replace("Revoke all sessions", "Sign out everywhere"),
    ),
    "a faked role list": ("role", "roles", ROLE),
    "a faked role read": ("role", "role", ROLE),
    "a faked role list of a user": ("role", "users/7/roles", ROLE),
    "a faked permission list": ("role", "permissions", ROLE),
    "a faked membership list": ("role", "memberships", ROLE),
    "a role beside a password route": ("role", "password", ROLE),
}


@pytest.mark.parametrize("case", ANSWERED)
def test_a_change_that_the_test_answers_itself_needs_no_restore(case: str) -> None:
    assert hits(ANSWERED[case]) == []


@pytest.mark.parametrize("case", REAL)
def test_a_change_that_can_reach_the_service_keeps_the_finding(case: str) -> None:
    found = hits(REAL[case])
    assert found
    assert all(hit.endswith(" mutates password") for hit in found)


@pytest.mark.parametrize("case", READS)
def test_a_faked_read_never_hides_a_change(case: str) -> None:
    kind, address, change = READS[case]
    route = f'await page.route("**/api/{address}", {FULFILL});'
    python = f'page.route("**/api/{address}", {PY_FULFILL})'
    named = change.removeprefix("await ").replace("getByRole", "get_by_role")
    named = named.replace("{ name: ", "name=").replace(" }", "").removesuffix(";")
    assert hits(js(route, change)) == [f"4 mutates {kind}"]
    assert hits(py(python, named)) == [f"4 mutates {kind}"]


@pytest.mark.parametrize(
    ("label", "address", "found"),
    [
        ("Revoke all sessions", "revoke-sessions", []),
        ("Revoke all sessions", "logout", ["5 mutates session"]),
        ("btn_revoke_all_sessions", "revoke-sessions", []),
        ("btn_revoke_all_sessions", "logout", ["5 mutates session"]),
        ("Log out all devices", "logout", []),
        ("Log out all devices", "revoke-sessions", ["5 mutates session"]),
    ],
)
def test_a_button_in_a_name_is_answered_only_by_the_address_of_its_label(
    label: str, address: str, found: list[str]
) -> None:
    route = f'await page.route("**/api/{address}", {FULFILL});'
    button = f'const control = page.getByRole("button", {{ name: "{label}" }});'
    assert hits(js(route, button, "await control.click();")) == found


def test_a_restore_beside_an_answered_change_still_passes() -> None:
    restore = 'await auth.updatePassword("tmp", "old");'
    assert hits(js(f"try {{ {CHANGE} }} finally {{ {restore} }}")) == []
    assert hits(js(ROUTE, f"try {{ {CHANGE} }} finally {{ {restore} }}")) == []


def test_only_the_real_change_of_a_mixed_test_keeps_its_finding() -> None:
    text = js(ROUTE, CHANGE, 'await auth.updatePassword("old", "tmp");')
    assert hits(text) == ["5 mutates password"]


@pytest.mark.parametrize(("case", "loaded"), [("no route", 0), ("another address", 1)])
def test_the_reader_loads_only_for_a_test_with_a_route(case: str, loaded: int) -> None:
    script = (
        "import sys; sys.path.insert(0, sys.argv[1]); "
        "from e2e_accounts import hosted_spec_hits; "
        "hosted_spec_hits({'e2e/a.spec.ts': sys.argv[2]}, hosted_all=True, hosted_dirs=set()); "
        "print(int('e2e_answered' in sys.modules))"
    )
    done = subprocess.run(
        [sys.executable, "-c", script, str(SOURCE / ".hooks"), REAL[case]],
        capture_output=True,
        text=True,
        check=True,
    )
    assert done.stdout.strip() == str(loaded)


ACT = 'page.getByRole("button", { name: "Change password" }).click()'
WAIT = 'page.waitForResponse("**/api/password")'


@pytest.mark.parametrize(
    "lines",
    [
        (
            'const password = page.getByLabel("New password");',
            'await password.fill("tmp");',
        ),
        (f"await Promise.all([{WAIT}, {ACT}]);",),
        (f"await Promise.all([{ACT}, {WAIT}]);",),
        (f"const [reply] = await Promise.all([{WAIT}, {ACT}]);",),
        ("await Promise.all([", f"  {WAIT},", f"  {ACT},", "]);"),
        (
            "await Promise.all([",
            f"  {WAIT},",
            "  page",
            '    .getByRole("button", { name: "Change password" })',
            "    .click(),",
            "]);",
        ),
    ],
)
def test_a_locator_with_the_word_of_its_label_and_an_act_in_a_list_need_no_restore(
    lines: tuple[str, ...],
) -> None:
    assert hits(js(ROUTE, *lines)) == []
    assert len(hits(js(*lines))) == 1


POPUP = f'page.waitForEvent("popup").then((popup) => popup{ACT[4:]})'


@pytest.mark.parametrize(
    "lines",
    [
        (f"await Promise.all([{WAIT}, other.{ACT.removeprefix('page.')}]);",),
        ("await Promise.all([", f"  {WAIT},", f"  other{ACT[4:]},", "]);"),
        (
            'const password = other.getByLabel("New password");',
            'await password.fill("tmp");',
        ),
        (
            'const password = page.getByLabel("New password");',
            'await other.password.fill("tmp");',
        ),
        (f"await Promise.all([{WAIT}, {POPUP}]);",),
        (
            "await Promise.all([",
            f"  {WAIT},",
            '  page.waitForEvent("popup").then((popup) =>',
            f"    popup{ACT[4:]}),",
            "]);",
        ),
        (f"await Promise.all([{WAIT}, page.ready && other{ACT[4:]}]);",),
        (f"await Promise.all([{WAIT}, page.ready ? other{ACT[4:]} : 1]);",),
        (f"await Promise.all([{WAIT}, (page.reload(), other{ACT[4:]})]);",),
        (f"await Promise.all([{WAIT}, page.evaluate(other{ACT[4:]})]);",),
        (f"await settle([{WAIT}, {ACT}]);",),
        (f"await {POPUP};",),
    ],
)
def test_an_act_in_a_list_or_on_a_name_that_is_not_of_the_page_keeps_the_finding(
    lines: tuple[str, ...],
) -> None:
    assert len(hits(js(ROUTE, *lines))) == 1


CY_NAME = "cypress/e2e/account.cy.ts"
REPLY = 'cy.intercept("PUT", "/api/password", { statusCode: 200 });'
SAVE = """cy.get('[aria-label="Update password"]').click();"""
REVOKE_ALL = 'cy.contains("button", "Revoke all sessions").click();'
SIGN_OUT_ALL = 'cy.contains("button", "Sign out everywhere").click();'


def cy(*lines: str, hook: str = "", test: str = "it") -> str:
    body = "".join(f"    {line}\n" for line in lines)
    before = f"  beforeEach(() => {{\n    {hook}\n  }});\n" if hook else ""
    return (
        f'describe("account", () => {{\n{before}'
        f'  {test}("changes", () => {{\n{body}  }});\n}});\n'
    )


def reply(*args: str) -> str:
    return f"cy.intercept({', '.join(args)});"


STATIC = "{ statusCode: 200 }"
PATH = '"/api/password"'
CY_ANSWERED = {
    "method and address": cy('cy.visit("/account");', REPLY, SAVE),
    "address alone": cy(reply(PATH, STATIC), SAVE),
    "a body": cy(reply('"**/api/password"', "{ body: { ok: true } }"), SAVE),
    "a fixture": cy(reply(PATH, '{ fixture: "reply.json" }'), SAVE),
    "quoted keys": cy(reply(PATH, '{ "statusCode": 200, "delay": 10 }'), SAVE),
    "an object over lines": cy(
        'cy.intercept("POST", "/api/password", {\n'
        "      statusCode: 201,\n"
        "      headers: { a: `b` },\n"
        "      body: [1, 2],\n"
        "    });",
        SAVE,
    ),
    "a lower-case method": cy(reply('"patch"', PATH, STATIC), SAVE),
    "a name for the reply": cy(REPLY.removesuffix(";") + '.as("save");', SAVE),
    "no semicolons": cy(
        'cy.visit("/account")', REPLY.removesuffix(";"), SAVE.removesuffix(";")
    ),
    "each request": cy(reply('"**"', STATIC), SAVE),
    "two replies": cy(reply('"/api/user"', "{ body: {} }"), REPLY, SAVE),
    "specify": cy(REPLY, SAVE, test="specify"),
    "only": cy(REPLY, SAVE, test="it.only"),
    "other steps of Cypress": cy(
        "cy.viewport(400, 800);",
        'cy.visit("/account");',
        REPLY,
        "cy.findByRole(`form`).within(() => { cy.get(`input`).first().clear(); });",
        "cy.get(`form`).should(`be.visible`).then(($form) => { "
        "expect($form.length).to.equal(1); });",
        SAVE,
        "cy.contains(`Saved`).should(`exist`);",
    ),
    "plain values and functions written in place": cy(
        REPLY,
        'cy.contains("li", /saved/i, { timeout: 9000, log: false }).click({ force: true });',
        'cy.get("li").each(async (row, index) => { expect(row).to.contain(index); });',
        "cy.wrap([1, -2.5, null]).then({ timeout: 9 }, function (all) {});",
        SAVE,
    ),
    "a typed field": cy(
        REPLY, """cy.get('[aria-label="New password"]').type("tmp");"""
    ),
    "a reply that the test waits for": cy(
        REPLY.removesuffix(";") + '.as("save");', SAVE, 'cy.wait("@save");'
    ),
}
CY_REAL = {
    "no reply": cy(SAVE),
    "a spy": cy(reply(PATH), SAVE),
    "a spy with a method": cy(reply('"PUT"', PATH), SAVE),
    "a handler": cy(reply(PATH, "(req) => req.continue()"), SAVE),
    "a handler that replies": cy(
        reply(PATH, "(req) => req.reply({ statusCode: 200 })"), SAVE
    ),
    "a handler with a name": cy(reply(PATH, "answer"), SAVE),
    "a later handler": cy(REPLY, reply(PATH, "(req) => req.continue()"), SAVE),
    "a later spy": cy(REPLY, reply(PATH), SAVE),
    "a handler after the reply": cy(reply(PATH, STATIC, "answer"), SAVE),
    "a function in the object": cy(
        reply(PATH, "{ body: (req) => req.continue() }"), SAVE
    ),
    "a spread": cy(reply(PATH, "{ statusCode: 200, ...rest }"), SAVE),
    "another key": cy(reply(PATH, "{ statusCode: 200, times: 1 }"), SAVE),
    "no reply key": cy(reply(PATH, "{ headers: { a: `b` } }"), SAVE),
    "a route matcher": cy(
        reply('{ method: "PUT", url: "/api/password" }', STATIC), SAVE
    ),
    "a GET reply": cy(reply('"GET"', PATH, STATIC), SAVE),
    "another address": cy(reply('"/api/user"', STATIC), SAVE),
    "a built address": cy(reply("`${api}/password`", STATIC), SAVE),
    "a reply after the change": cy(SAVE, REPLY),
    "a reply in a hook": cy(SAVE, hook=REPLY),
    "a reply in a block": cy(f"if (ready) {{ {REPLY} }}", SAVE),
    "a reply in a bare condition": cy(f"if (ready) {REPLY}", SAVE),
    "a reply in a callback": cy(f"cy.wrap(1).then(() => {{ {REPLY} }});", SAVE),
    "a reply with a chain": cy(REPLY.removesuffix(";") + ".then(send);", SAVE),
    "a middleware in a hook": cy(
        REPLY,
        SAVE,
        hook="cy.intercept({ url: `**`, middleware: true }, (req) => req.continue());",
    ),
    "a second real request": cy(
        REPLY, SAVE, 'cy.request("PUT", "/api/user", { a: 1 });'
    ),
    "a task": cy(REPLY, SAVE, 'cy.task("seed");'),
    "a command of the shell": cy(REPLY, SAVE, 'cy.exec("seed");'),
    "a call of the window": cy(REPLY, "cy.window().invoke(`send`);", SAVE),
    "a command of the project": cy(REPLY, "cy.apiSave();", SAVE),
    "a command of the project before the act": cy(
        REPLY, """cy.apiSave().get('[aria-label="Update password"]').click();"""
    ),
    "a command of the project after a query": cy(
        REPLY, "cy.get(`form`).saveNow();", SAVE
    ),
    "a function of the file": cy(REPLY, "savePassword();", SAVE),
    "a function of a helper": cy(REPLY, "api.savePassword();", SAVE),
    "a helper with the name of a step": cy(REPLY, "api.submit();", SAVE),
    "a function with the name of a step": cy(REPLY, "submit();", SAVE),
    "a function in a callback": cy(
        REPLY, "cy.get(`form`).then(() => { savePassword(); });", SAVE
    ),
    "a function by its name": cy(REPLY, "cy.get(`form`).then(savePassword);", SAVE),
    "a function by its key": cy(REPLY, 'api["save"]();', SAVE),
    "a function in a text": cy(REPLY, "cy.visit(`/x/${savePassword()}`);", SAVE),
    "a function in the text of a step": cy(
        REPLY, "cy.contains(`Saved ${savePassword()}`);", SAVE
    ),
    "a function with a tag": cy(REPLY, "send`/api/password`;", SAVE),
    "a new object": cy(REPLY, "new Saver;", SAVE),
    "a reply in a comment": cy(f"// {REPLY}", SAVE),
    "a locator in a name": cy(
        REPLY, 'const field = cy.get("[name=new-password]");', 'field.type("tmp");'
    ),
}


# Each statement can call a function, or send a request, that this file does not show at the call.
CY_UNREAD = (
    "cy.wrap(1).then({ timeout: 9 }, savePassword);",
    'cy.wrap(1).then(api["save"]);',
    "cy.wrap(1).then(api.save);",
    "cy.wrap(1).then(ready ? savePassword : other);",
    "cy.wrap(1).then((savePassword));",
    "cy.wrap(1).then(savePassword as any);",
    "cy.wrap(1).then(api.save!);",
    "cy.wrap(1).then(...steps);",
    "cy.get(`li`).each(savePassword);",
    "cy.get(`form`).within({ log: false }, savePassword);",
    "cy.get(`form`).should(savePassword).and(savePassword);",
    "cy.get(`form`).click({ save: savePassword });",
    "cy.get(`form`).click({ savePassword });",
    'cy.visit("/", { onBeforeLoad: savePassword });',
    'cy.visit({ url: "/api/password", method: "POST", body: { a: 1 } });',
    "cy.visit(address);",
    'window.location.href = "/api/password/reset";',
    'window["location"] = "/api/password/reset";',
    'location = "/api/password/reset";',
    "form.onsubmit = savePassword;",
    "(api).submit();",
    "api.cy.submit();",
    "api.not.submit();",
    'cy.request<User>("PUT", "/api/password", { a: 1 });',
    'cy.request<User>({ method: "PUT", url: "/api/password" });',
    'cy.task<void>("setPassword", "tmp");',
    'savePassword<User>("tmp");',
    'cy.apiSave<Reply<User>>("tmp");',
    'api.save!("tmp");',
    "cy.wrap(1).then<void>(savePassword);",
    "cy.wrap(1).then(ändern);",
)


@pytest.mark.parametrize("line", CY_UNREAD)
def test_a_cypress_step_with_a_value_that_the_test_does_not_show_keeps_the_finding(
    line: str,
) -> None:
    assert hits(cy(REPLY, line, SAVE), CY_NAME) == ["5 mutates password"]


def test_a_step_that_the_file_replaces_keeps_the_finding() -> None:
    own = 'Cypress.Commands.overwrite("click", (click, row) => api.save(row));\n'
    assert hits(own + cy(REPLY, SAVE), CY_NAME) == ["5 mutates password"]


@pytest.mark.parametrize("case", CY_ANSWERED)
def test_a_cypress_change_that_a_static_reply_answers_needs_no_restore(
    case: str,
) -> None:
    assert hits(CY_ANSWERED[case], CY_NAME) == []
    assert hits(CY_ANSWERED[case], "cypress/integration/account.spec.js") == []


@pytest.mark.parametrize("case", CY_REAL)
def test_a_cypress_change_that_can_reach_the_service_keeps_the_finding(
    case: str,
) -> None:
    found = hits(CY_REAL[case], CY_NAME)
    assert found
    assert all(hit.endswith(" mutates password") for hit in found)


@pytest.mark.parametrize(
    ("change", "address", "found"),
    [
        (REVOKE_ALL, "revoke-sessions", []),
        (REVOKE_ALL, "logout", ["4 mutates session"]),
        (REVOKE_ALL, "sessions", ["4 mutates session"]),
        (SIGN_OUT_ALL, "logout", []),
        (SIGN_OUT_ALL, "revoke-sessions", ["4 mutates session"]),
        ('cy.contains("Change role").click();', "users/7/role", []),
        ('cy.contains("Change role").click();', "roles", ["4 mutates role"]),
        ('cy.contains("Change role").click();', "password", ["4 mutates role"]),
    ],
)
def test_a_cypress_reply_answers_only_the_change_of_its_address(
    change: str, address: str, found: list[str]
) -> None:
    assert hits(cy(reply(f'"**/api/{address}"', STATIC), change), CY_NAME) == found


def test_a_reply_with_a_function_keeps_the_finding() -> None:
    call = 'cy.intercept("PUT", "/api/password", { body: (send) => send });'
    assert hits(cy(call, SAVE), CY_NAME) == ["4 mutates password"]


def test_a_long_file_has_its_texts_read_once(monkeypatch: pytest.MonkeyPatch) -> None:
    read = e2e_answered._string_literal_spans
    seen: list[str] = []

    def counted(text: str, suffix: str) -> tuple[tuple[int, int], ...]:
        seen.append(suffix)
        return read(text, suffix)

    monkeypatch.setattr(e2e_answered, "_string_literal_spans", counted)
    tests = cy(REPLY, SAVE) + cy("cy.get(`form`).submit();") * 30
    assert hits(tests, CY_NAME) == []
    assert len(seen) == 1
