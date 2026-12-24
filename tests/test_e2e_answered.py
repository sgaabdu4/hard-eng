"""An account change that an E2E test answers itself needs no restore; one that can reach the service does (#1715)."""

import subprocess
import sys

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


def hits(text: str) -> list[str]:
    name = "e2e/test_account.py" if "def test_" in text else "e2e/account.spec.ts"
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
