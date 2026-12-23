"""Shared repository builders and parametrized fixtures for E2E cleanup, port and account-restoration tests."""

import json
from pathlib import Path

from conftest import init


def suite_files(files: dict[str, str], suffix: str) -> list[str]:
    return [name for name in files if name.endswith(suffix)]


def repo_with_files(root: Path, files: dict[str, str]) -> Path:
    init(root)
    (root / "README.md").write_text("app\n")
    (root / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [],
                "shared": [
                    {
                        "name": "suite",
                        "command": ["pytest", *suite_files(files, ".py")],
                    },
                    {
                        "name": "specs",
                        "command": ["vitest", "run", *suite_files(files, ".ts")],
                    },
                ],
                "e2e": {"leftovers": ["python3", "scripts/leftovers.py"]},
            }
        )
    )
    for rel, content in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)
    return root


def hosted_workflow(steps: str, extra: str = "") -> str:
    return (
        "name: Staging E2E\n"
        "on: [workflow_dispatch]\n"
        "jobs:\n"
        "  staging-e2e:\n"
        "    runs-on: ubuntu-latest\n"
        "    env:\n"
        "      E2E_BASE_URL: https://staging.example.test\n"
        "    steps:\n"
        "      - run: npx playwright test\n"
        f"{steps}{extra}"
    )


HOSTED_CLEAN_WORKFLOW = hosted_workflow(
    "      - if: always()\n        run: python3 .hooks/hard-eng.py e2e-cleanup\n"
)

ACCOUNT_RESTORE_CASES: list[tuple[dict[str, str], bool, str]] = [
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/staff-password.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("restores password in finally", async () => {\n'
                "  try {\n"
                '    await supabase.auth.admin.updateUserById(id, { password: "tmp" });\n'
                "  } finally {\n"
                '    await supabase.auth.admin.updateUserById(id, { password: "orig" });\n'
                "  }\n"
                "});\n"
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/staff-role.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test.afterAll(async () => { await updateRole(id, "staff"); });\n'
                'test("changes role", async () => { await updateRole(id, "admin"); });\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "cypress/e2e/role.cy.ts": (
                'describe("staff role", () => {\n'
                '  after(() => { cy.request("PATCH", "/api/users/1/role", { role: "staff" }); });\n'
                '  it("updates role", () => { cy.request("PATCH", "/api/users/1/role", { role: "admin" }); });\n'
                "});\n"
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/session.spec.ts": (
                'import { test } from "@playwright/test";\n'
                "test.afterEach(async () => { await signInAsStaff(); });\n"
                'test("revokes sessions", async () => { await account.deleteSessions(); });\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/test_staff.py": (
                "def test_password_reset() -> None:\n"
                "    try:\n"
                '        auth.update_password("staff", "tmp")\n'
                "    finally:\n"
                '        auth.update_password("staff", "orig")\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/login.spec.ts": (
                'import { test } from "@playwright/test";\n'
                "test.beforeEach(async ({ request }) => {\n"
                '  await request.post("/account/sessions/email", { data: { email, password } });\n'
                "});\n"
                'test("normal sign in", async ({ page }) => {\n'
                '  await page.getByLabel("Password").fill(process.env.STAFF_PW!);\n'
                '  await page.getByRole("button", { name: "Sign in" }).click();\n'
                "  await supabase.auth.signInWithPassword({ email, password });\n"
                "  // await auth.updatePassword(oldPw, newPw);\n"
                "});\n"
            ),
        },
        True,
        "",
    ),
    (
        {
            "e2e/local-password.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("local password", async () => { await auth.updatePassword("a", "b"); });\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/inline-restore.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("inline restore", async () => {\n'
                '  await auth.updatePassword("orig", "tmp");\n'
                '  await auth.updatePassword("tmp", "orig");\n'
                "});\n"
            ),
        },
        False,
        "password",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/catch-only.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("catch only", async () => {\n'
                '  try { await auth.updatePassword("orig", "tmp"); }\n'
                '  catch { await auth.updatePassword("tmp", "orig"); }\n'
                "});\n"
            ),
        },
        False,
        "password",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/unrelated-finally.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("unrelated finally", async ({ page }) => {\n'
                '  try { await auth.updatePassword("orig", "tmp"); }\n'
                "  finally { await page.close(); }\n"
                "});\n"
            ),
        },
        False,
        "password",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/sibling-describe.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test.describe("other", () => {\n'
                "  test.afterAll(async () => { await restorePassword(); });\n"
                '  test("noop", async () => {});\n'
                "});\n"
                'test.describe("mutates", () => {\n'
                '  test("changes password", async () => { await auth.updatePassword("a", "b"); });\n'
                "});\n"
            ),
        },
        False,
        "password",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/after-try.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("mutates after try", async () => {\n'
                "  try { await checkBanner(); }\n"
                "  finally { await restorePassword(); }\n"
                '  await auth.updatePassword("a", "b");\n'
                "});\n"
            ),
        },
        False,
        "password",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/partial-restore.spec.ts": (
                'import { test } from "@playwright/test";\n'
                'test("restores only password", async () => {\n'
                "  try {\n"
                '    await auth.updatePassword("orig", "tmp");\n'
                '    await updateRole(id, "admin");\n'
                "  } finally {\n"
                '    await auth.updatePassword("tmp", "orig");\n'
                "  }\n"
                "});\n"
            ),
        },
        False,
        "role",
    ),
]

ACCOUNT_RESTORE_IDS = [
    "ok-finally-password",
    "ok-afterall-role",
    "ok-cypress-after-role",
    "ok-aftereach-session",
    "ok-python-finally",
    "ok-normal-login-and-comment",
    "ok-local-only-suite",
    "miss-inline-restore",
    "miss-catch-only",
    "miss-unrelated-finally",
    "miss-sibling-describe",
    "miss-mutates-after-try",
    "miss-partial-restore",
]

PY_TEARDOWN_CASES: list[tuple[dict[str, str], bool, str]] = [
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/test_yield.py": (
                "import pytest\n"
                "@pytest.fixture\n"
                "def staff_password():\n"
                "    yield\n"
                '    auth.update_password("staff", "orig")\n'
                "def test_change(staff_password) -> None:\n"
                '    auth.update_password("staff", "tmp")\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/conftest.py": (
                "import pytest\n"
                "@pytest.fixture(autouse=True)\n"
                "def restore_staff():\n"
                "    yield\n"
                '    auth.update_password("staff", "orig")\n'
            ),
            "e2e/test_conftest.py": (
                'def test_change() -> None:\n    auth.update_password("staff", "tmp")\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/conftest.py": (
                "import pytest\n"
                "@pytest.fixture\n"
                "def role_guard():\n"
                "    yield\n"
                '    update_role("staff", "member")\n'
            ),
            "e2e/test_conftest_param.py": (
                "def test_role(role_guard) -> None:\n"
                '    update_role("staff", "admin")\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/test_finalizer.py": (
                "def _restore() -> None:\n"
                '    auth.update_password("staff", "orig")\n'
                "def test_change(request) -> None:\n"
                "    request.addfinalizer(_restore)\n"
                '    auth.update_password("staff", "tmp")\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/test_addcleanup.py": (
                "import unittest\n"
                "class StaffCase(unittest.TestCase):\n"
                "    def test_change(self) -> None:\n"
                '        self.addCleanup(auth.update_password, "staff", "orig")\n'
                '        auth.update_password("staff", "tmp")\n'
            ),
        },
        True,
        "",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/test_unused_fixture.py": (
                "import pytest\n"
                "@pytest.fixture\n"
                "def staff_password():\n"
                "    yield\n"
                '    auth.update_password("staff", "orig")\n'
                "def test_change() -> None:\n"
                '    auth.update_password("staff", "tmp")\n'
            ),
        },
        False,
        "password",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/test_setup_only_yield.py": (
                "import pytest\n"
                "@pytest.fixture\n"
                "def staff_password():\n"
                '    auth.update_password("staff", "orig")\n'
                "    yield\n"
                "    page.close()\n"
                "def test_change(staff_password) -> None:\n"
                '    auth.update_password("staff", "tmp")\n'
            ),
        },
        False,
        "password",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/test_unrelated_finalizer.py": (
                "def test_change(request) -> None:\n"
                "    request.addfinalizer(page.close)\n"
                '    auth.update_password("staff", "tmp")\n'
            ),
        },
        False,
        "password",
    ),
    (
        {
            ".github/workflows/e2e.yml": HOSTED_CLEAN_WORKFLOW,
            "e2e/test_unrelated_addcleanup.py": (
                "import unittest\n"
                "class StaffCase(unittest.TestCase):\n"
                "    def test_change(self) -> None:\n"
                "        self.addCleanup(page.close)\n"
                '        auth.update_password("staff", "tmp")\n'
            ),
        },
        False,
        "password",
    ),
]

PY_TEARDOWN_IDS = [
    "ok-yield-fixture",
    "ok-conftest-autouse",
    "ok-conftest-param",
    "ok-request-addfinalizer",
    "ok-unittest-addcleanup",
    "miss-unused-yield-fixture",
    "miss-setup-only-yield-fixture",
    "miss-unrelated-finalizer",
    "miss-unrelated-addcleanup",
]
